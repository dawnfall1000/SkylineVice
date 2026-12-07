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

pub const EXTENT_RAW: u32 = 0;
pub const EXTENT_KRAKEN: u32 = 1;
pub const EXTENT_SPARSE: u32 = 2;

/// One stored byte range of a member (see [`Package::extents`]).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Extent {
    /// First member byte covered.
    pub member_offset: u64,
    /// Absolute `.pkg` offset of the stored bytes; `u64::MAX` for sparse extents and for
    /// Kraken blocks whose stored bytes are not contiguous in the package.
    pub package_offset: u64,
    /// Member (decoded) bytes covered.
    pub length: u64,
    /// Stored package bytes: `length` for raw, the compressed block size for Kraken, 0 sparse.
    pub stored_length: u64,
    pub kind: u32,
    /// Kraken: NAPS codec flags (`svpkg_decode_kraken` `flags`).
    pub codec_flags: u32,
    /// Kraken: decoded bytes of the block that precede `member_offset`.
    pub block_skip: u32,
    /// Kraken: compressed length of the first chunk (`svpkg_decode_kraken` `split`).
    pub split: u32,
}

impl Extent {
    fn raw(member_offset: u64, package_offset: u64, length: u64) -> Self {
        Self {
            member_offset,
            package_offset,
            length,
            stored_length: length,
            kind: EXTENT_RAW,
            ..Self::default()
        }
    }
}

/// Block census of one member (see [`Package::layout`]).
#[derive(Clone, Debug, Default)]
pub struct MemberLayout<'a> {
    pub path: &'a str,
    pub size: u64,
    pub raw_blocks: u64,
    pub kraken_blocks: u64,
    pub sparse_blocks: u64,
    pub kraken_bytes: u64,
}

/// Decodes one header-stripped NAPS Kraken block (see [`Extent`]).
pub fn decode_kraken_block(src: &[u8], flags: u32, split: u32, dst: &mut [u8]) -> Result<()> {
    decode_kraken(src, flags, split, dst)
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

    /// Where each byte range of a file member is stored in the package file.
    ///
    /// Raw extents are split wherever the stored bytes stop being contiguous in the `.pkg`, so a
    /// raw extent can be read directly at `package_offset` with any host file API (for example an
    /// overlapped handle on the package). Kraken extents describe one NAPS block each; decode the
    /// `stored_length` bytes with [`decode_kraken_block`] and skip `block_skip` decoded bytes.
    pub fn extents(&self, path: &str) -> Result<Vec<Extent>> {
        let e = self
            .index
            .entries
            .get(path)
            .ok_or_else(|| Error::not_found(path))?;
        if e.stat.attributes & DIRECTORY != 0 {
            return Err(Error::run("a directory has no byte extents"));
        }
        if e.stat.attributes & ENCRYPTED != 0 {
            return Err(Error::unsupported(
                "encrypted CNT entry requires its entry key",
            ));
        }
        let size = e.stat.size;
        let mut out: Vec<Extent> = Vec::new();
        if size == 0 {
            return Ok(out);
        }
        let mut push = |x: Extent| {
            if let Some(last) = out.last_mut()
                && x.kind != EXTENT_KRAKEN
                && last.kind == x.kind
                && last.member_offset + last.length == x.member_offset
                && (x.kind == EXTENT_SPARSE
                    || last.package_offset + last.stored_length == x.package_offset)
            {
                last.length += x.length;
                last.stored_length += x.stored_length;
                return;
            }
            out.push(x);
        };
        match e.location {
            Location::Direct => push(Extent::raw(0, e.offset, size)),
            Location::Image => {
                let end = e.offset + size;
                let mut i = self
                    .index
                    .blocks
                    .partition_point(|b| b.logical + u64::from(b.size) <= e.offset);
                let mut pos = e.offset;
                while pos < end {
                    let b = *self
                        .index
                        .blocks
                        .get(i)
                        .ok_or_else(|| Error::format("missing inner block"))?;
                    if b.logical > pos {
                        return Err(Error::format("gap in inner block map"));
                    }
                    let stop = end.min(b.logical + u64::from(b.size));
                    let member = pos - e.offset;
                    if b.stored == 0 {
                        push(Extent {
                            member_offset: member,
                            package_offset: u64::MAX,
                            length: stop - pos,
                            kind: EXTENT_SPARSE,
                            ..Extent::default()
                        });
                    } else if b.stored == b.size {
                        let mut m = member;
                        self.for_outer_runs(b.outer + (pos - b.logical), stop - pos, |at, n| {
                            push(Extent::raw(m, at, n));
                            m += n;
                            Ok(())
                        })?;
                    } else {
                        let mut first = None;
                        let mut contiguous = true;
                        self.for_outer_runs(b.outer, u64::from(b.stored), |at, _| {
                            if first.is_some() {
                                contiguous = false;
                            } else {
                                first = Some(at);
                            }
                            Ok(())
                        })?;
                        push(Extent {
                            member_offset: member,
                            package_offset: if contiguous {
                                first.unwrap_or(u64::MAX)
                            } else {
                                u64::MAX
                            },
                            length: stop - pos,
                            stored_length: u64::from(b.stored),
                            kind: EXTENT_KRAKEN,
                            codec_flags: b.flags,
                            block_skip: (pos - b.logical) as u32,
                            split: b.split,
                        });
                    }
                    pos = stop;
                    i += 1;
                }
            }
            Location::Directory => return Err(Error::run("a directory has no byte extents")),
        }
        Ok(out)
    }

    /// `(package_offset, length)` when the whole member is stored raw and contiguous in the
    /// package file, so it can be read in place at that offset. `None` otherwise (compressed,
    /// sparse, fragmented or empty).
    pub fn package_range(&self, path: &str) -> Result<Option<(u64, u64)>> {
        let extents = self.extents(path)?;
        Ok(match extents.as_slice() {
            [x] if x.kind == EXTENT_RAW && x.member_offset == 0 => {
                Some((x.package_offset, x.length))
            }
            _ => None,
        })
    }

    /// Package byte ranges `(absolute offset, length)` of stored `pfs_image.dat` bytes.
    fn for_outer_runs(
        &self,
        mut pos: u64,
        mut len: u64,
        mut f: impl FnMut(u64, u64) -> Result<()>,
    ) -> Result<()> {
        let step = self.index.step;
        while len != 0 {
            let i = (pos / step) as usize;
            let within = pos % step;
            let base = *self
                .index
                .outer
                .get(i)
                .ok_or_else(|| Error::format("outer block out of range"))?;
            let mut run = 1;
            while (run as u64) * step - within < len
                && self
                    .index
                    .outer
                    .get(i + run)
                    .is_some_and(|&o| o == base + (run as u64) * step)
            {
                run += 1;
            }
            let n = len.min((run as u64) * step - within);
            f(base + within, n)?;
            len -= n;
            pos += n;
        }
        Ok(())
    }

    /// Inner-image block census for every file member: `(path, raw, kraken, sparse)` block
    /// counts and the decoded bytes in Kraken blocks. CNT members count as one raw block.
    pub fn layout(&self) -> Vec<MemberLayout<'_>> {
        let mut out = Vec::new();
        for (path, e) in &self.index.entries {
            if e.stat.attributes & DIRECTORY != 0 {
                continue;
            }
            let mut m = MemberLayout {
                path,
                size: e.stat.size,
                ..Default::default()
            };
            match e.location {
                Location::Image if e.stat.size != 0 => {
                    let end = e.offset + e.stat.size;
                    let first = self
                        .index
                        .blocks
                        .partition_point(|b| b.logical + u64::from(b.size) <= e.offset);
                    for b in self.index.blocks[first..]
                        .iter()
                        .take_while(|b| b.logical < end)
                    {
                        match b.stored {
                            0 => m.sparse_blocks += 1,
                            s if s == b.size => m.raw_blocks += 1,
                            _ => {
                                m.kraken_blocks += 1;
                                m.kraken_bytes += u64::from(b.size);
                            }
                        }
                    }
                }
                Location::Direct => m.raw_blocks = 1,
                _ => {}
            }
            out.push(m);
        }
        out
    }

    /// Decodes every Kraken block of the inner image (parallel; reads the whole compressed
    /// payload). Returns `(block index, member path, error)` for each block that fails, and
    /// calls `progress(done, total)` periodically.
    pub fn verify_compressed(
        &self,
        threads: usize,
        progress: &(dyn Fn(usize, usize) + Sync),
    ) -> Vec<(usize, String, String)> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let total = self.index.blocks.len();
        let next = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let bad = Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..threads.max(1) {
                s.spawn(|| {
                    let mut src = Vec::new();
                    let mut dst = Vec::new();
                    loop {
                        let start = next.fetch_add(256, Ordering::Relaxed);
                        if start >= total {
                            break;
                        }
                        for i in start..(start + 256).min(total) {
                            let b = self.index.blocks[i];
                            if b.stored == 0 || b.stored == b.size {
                                continue;
                            }
                            src.resize(b.stored as usize, 0);
                            dst.resize(b.size as usize, 0);
                            let r = self
                                .read_outer(b.outer, &mut src)
                                .and_then(|()| decode_kraken(&src, b.flags, b.split, &mut dst));
                            if let Err(err) = r {
                                if let Ok(mut bad) = bad.lock() {
                                    bad.push((i, self.member_at(b.logical), err.to_string()));
                                }
                            }
                        }
                        let n = done.fetch_add(256, Ordering::Relaxed) + 256;
                        if n % (256 * 1024) == 0 {
                            progress(n.min(total), total);
                        }
                    }
                });
            }
        });
        let mut bad = bad.into_inner().unwrap_or_default();
        bad.sort();
        bad
    }

    fn member_at(&self, logical: u64) -> String {
        self.index
            .entries
            .iter()
            .find(|(_, e)| {
                matches!(e.location, Location::Image)
                    && e.stat.attributes & DIRECTORY == 0
                    && e.offset <= logical
                    && logical < e.offset + e.stat.size
            })
            .map(|(p, _)| p.clone())
            .unwrap_or_else(|| format!("<inner metadata @{logical:#x}>"))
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

    fn read_outer(&self, pos: u64, mut out: &mut [u8]) -> Result<()> {
        self.for_outer_runs(pos, out.len() as u64, |at, n| {
            let (head, tail) = std::mem::take(&mut out).split_at_mut(n as usize);
            self.source.read_exact_at(head, at)?;
            out = tail;
            Ok(())
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Real package only: SKYLINEVICE_TEST_PKG (+ optional SKYLINEVICE_PKGFS_INDEX sidecar).
    fn real() -> Option<Package> {
        let pkg = std::env::var_os("SKYLINEVICE_TEST_PKG").filter(|v| !v.is_empty())?;
        let index = std::env::var_os("SKYLINEVICE_PKGFS_INDEX").filter(|v| !v.is_empty());
        Some(Package::open_cached(pkg, index.as_deref().map(Path::new)).unwrap())
    }

    #[test]
    fn extents_reproduce_member_bytes() {
        let Some(pkg) = real() else {
            eprintln!("skipped: set SKYLINEVICE_TEST_PKG");
            return;
        };
        let raw = Source::open(Path::new(&std::env::var_os("SKYLINEVICE_TEST_PKG").unwrap())).unwrap();
        let at = |off: u64, len: usize| {
            let mut buf = vec![0; len];
            raw.read_exact_at(&mut buf, off).unwrap();
            buf
        };
        // Raw, contiguous member: one extent, readable in place.
        let (off, len) = pkg.package_range("sce_module/libc.prx").unwrap().unwrap();
        assert_eq!(len, pkg.stat("sce_module/libc.prx").unwrap().size);
        let mut head = vec![0; 0x1000];
        pkg.read("sce_module/libc.prx", 0, &mut head).unwrap();
        assert_eq!(at(off, 0x1000), head);
        // Kraken member: extents tile the member and each block decodes to the read bytes.
        let x = pkg.extents("shaders.rpf").unwrap();
        assert_eq!(x.iter().map(|e| e.length).sum::<u64>(), pkg.stat("shaders.rpf").unwrap().size);
        assert!(x.windows(2).all(|w| w[0].member_offset + w[0].length == w[1].member_offset));
        assert!(pkg.package_range("shaders.rpf").unwrap().is_none());
        for e in x.iter().filter(|e| e.kind == EXTENT_KRAKEN && e.package_offset != u64::MAX).take(4) {
            let src = at(e.package_offset, e.stored_length as usize);
            let mut dst = vec![0; (e.block_skip as u64 + e.length) as usize];
            decode_kraken_block(&src, e.codec_flags, e.split, &mut dst).unwrap();
            let mut want = vec![0; e.length as usize];
            pkg.read("shaders.rpf", e.member_offset, &mut want).unwrap();
            assert_eq!(&dst[e.block_skip as usize..], &want[..]);
        }
        assert!(pkg.extents("sce_module").is_err());
    }
}
