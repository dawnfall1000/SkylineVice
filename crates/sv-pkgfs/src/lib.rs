//! Read-only access to the game tree and CNT metadata of plaintext PS5 packages.
mod bytes;
mod error;
mod ffi;
mod fih;
mod index;
mod inner;
mod kraken;
mod naps;
mod pfs;
mod source;

pub use error::{Error, Result};
use index::{Block, Index, Location};
use source::Source;
use std::{collections::VecDeque, path::Path, sync::Mutex};

pub const DIRECTORY: u32 = 1;
pub const CNT: u32 = 2;
pub const ENCRYPTED: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Stat {
    pub size: u64,
    pub attributes: u32,
    /// PFS Unix mode, or CNT flags1 for metadata.
    pub mode: u32,
}

pub struct Package {
    source: Source,
    index: Index,
    cache: Mutex<VecDeque<(usize, std::sync::Arc<[u8]>)>>,
}

impl Package {
    /// Opens without writing a sidecar.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_cached(path, None)
    }

    /// Use an explicit sidecar path; missing/stale/corrupt caches are rebuilt.
    pub fn open_cached(path: impl AsRef<Path>, sidecar: Option<&Path>) -> Result<Self> {
        let path = path.as_ref();
        let source = Source::open(path)?;
        let index = if let Some(sidecar) = sidecar {
            if sidecar.extension().is_none_or(|ext| ext != "svidx")
                || (sidecar.exists()
                    && std::fs::canonicalize(sidecar).ok() == std::fs::canonicalize(path).ok())
            {
                return Err(Error::run("cache must be a separate .svidx path"));
            }
            let id = index::identity(&source)?;
            fih::Fih::read(&source)?;
            match Index::load(sidecar, &id, source.len()) {
                Ok(index) => index,
                Err(_) => {
                    let index = Index::build(&source)?;
                    if index::identity(&source)? != id {
                        return Err(Error::run("package changed during indexing"));
                    }
                    index.save(sidecar, &id)?;
                    index
                }
            }
        } else {
            Index::build(&source)?
        };
        Ok(Self {
            source,
            index,
            cache: Mutex::new(VecDeque::new()),
        })
    }

    pub fn content_id(&self) -> &str {
        &self.index.content_id
    }
    pub fn entries(&self) -> impl Iterator<Item = (&str, Stat)> {
        self.index
            .entries
            .iter()
            .map(|(path, e)| (path.as_str(), e.stat))
    }
    pub fn stat(&self, path: &str) -> Result<Stat> {
        self.index
            .entries
            .get(path)
            .map(|e| e.stat)
            .ok_or_else(|| Error::not_found(path))
    }
    pub fn list_dir(&self, path: &str) -> Result<impl Iterator<Item = (&str, Stat)>> {
        if self.stat(path)?.attributes & DIRECTORY == 0 {
            return Err(Error::run("not a directory"));
        }
        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{path}/")
        };
        Ok(self
            .index
            .entries
            .range(prefix.clone()..)
            .take_while(move |(key, _)| key.starts_with(&prefix))
            .filter(move |(key, _)| !key.is_empty() && !key[path_prefix_len(path)..].contains('/'))
            .map(|(key, e)| (key.as_str(), e.stat)))
    }

    /// Reads into caller-owned memory; returns a short count at EOF (or 0 beyond EOF).
    pub fn read(&self, path: &str, offset: u64, out: &mut [u8]) -> Result<usize> {
        let e = self
            .index
            .entries
            .get(path)
            .ok_or_else(|| Error::not_found(path))?;
        if e.stat.attributes & DIRECTORY != 0 {
            return Err(Error::run("cannot read a directory"));
        }
        if e.stat.attributes & ENCRYPTED != 0 {
            return Err(Error::unsupported(
                "encrypted CNT entry requires its entry key",
            ));
        }
        let n = (out.len() as u64).min(e.stat.size.saturating_sub(offset)) as usize;
        if n == 0 {
            return Ok(0);
        }
        let pos = e.offset + offset;
        match e.location {
            Location::Direct => self.source.read_exact_at(&mut out[..n], pos)?,
            Location::Image => self.read_image(pos, &mut out[..n])?,
            Location::Directory => return Err(Error::run("cannot read a directory")),
        }
        Ok(n)
    }

    fn read_image(&self, pos: u64, mut out: &mut [u8]) -> Result<()> {
        let mut i = self
            .index
            .blocks
            .partition_point(|b| b.logical + u64::from(b.size) <= pos);
        let mut pos = pos;
        while !out.is_empty() {
            let b = *self
                .index
                .blocks
                .get(i)
                .ok_or_else(|| Error::format("missing inner block"))?;
            let within = (pos - b.logical) as usize;
            let n = (b.size as usize - within).min(out.len());
            if b.stored == 0 {
                out[..n].fill(0);
            } else if b.stored == b.size {
                self.read_outer(b.outer + within as u64, &mut out[..n])?;
            } else {
                out[..n].copy_from_slice(&self.block(i, b)?[within..within + n]);
            }
            out = &mut out[n..];
            pos += n as u64;
            i += 1;
        }
        Ok(())
    }

    fn block(&self, i: usize, b: Block) -> Result<std::sync::Arc<[u8]>> {
        let lock = || {
            self.cache
                .lock()
                .map_err(|_| Error::run("block cache lock poisoned"))
        };
        {
            let mut cache = lock()?;
            if let Some(at) = cache.iter().position(|(id, _)| *id == i) {
                let item = cache
                    .remove(at)
                    .ok_or_else(|| Error::run("missing cache item"))?;
                let bytes = item.1.clone();
                cache.push_front(item);
                return Ok(bytes);
            }
        }
        let mut src = vec![0; b.stored as usize];
        self.read_outer(b.outer, &mut src)?;
        let mut dst = vec![0; b.size as usize];
        decode_kraken(&src, b.flags, b.split, &mut dst)?;
        let bytes: std::sync::Arc<[u8]> = dst.into();
        let mut cache = lock()?;
        if !cache.iter().any(|(id, _)| *id == i) {
            if cache.len() == 8 {
                cache.pop_back();
            }
            cache.push_front((i, bytes.clone()));
        }
        Ok(bytes)
    }

    fn read_outer(&self, mut pos: u64, mut out: &mut [u8]) -> Result<()> {
        let step = self.index.step;
        while !out.is_empty() {
            let i = (pos / step) as usize;
            let within = pos % step;
            let base = self.index.outer[i];
            let mut run = 1;
            while (run as u64) * step - within < out.len() as u64
                && self
                    .index
                    .outer
                    .get(i + run)
                    .is_some_and(|&o| o == base + (run as u64) * step)
            {
                run += 1;
            }
            let n = out.len().min(((run as u64) * step - within) as usize);
            self.source.read_exact_at(&mut out[..n], base + within)?;
            out = &mut out[n..];
            pos += n as u64;
        }
        Ok(())
    }
}

fn decode_kraken(src: &[u8], flags: u32, split: u32, dst: &mut [u8]) -> Result<()> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        kraken::decode_block(src, flags, split, dst)
    }))
    .map_err(|_| Error::format("malformed Kraken entropy table"))?;
    result.map_err(|error| match error {
        kraken::Status::Malformed => Error::format(error.to_string()),
        kraken::Status::UnsupportedEntropy(_) => Error::unsupported(error.to_string()),
    })
}

fn path_prefix_len(path: &str) -> usize {
    path.len() + usize::from(!path.is_empty())
}
