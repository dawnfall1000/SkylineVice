use crate::{CNT, DIRECTORY, ENCRYPTED, Error, Result, Stat, fih, inner, pfs, source::Source};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{BufReader, BufWriter, Read, Write},
    path::Path,
    time::UNIX_EPOCH,
};

const MAGIC: &[u8; 8] = b"SVIDX001";
const MAX_INDEX: u64 = 512 << 20;

pub(crate) fn identity(src: &Source) -> Result<[u8; 48]> {
    let mut id = [0; 48];
    let stamp = src
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::format("mtime before epoch"))?;
    let ns = u64::try_from(stamp.as_nanos()).map_err(|_| Error::format("mtime overflow"))?;
    id[..8].copy_from_slice(&src.len().to_le_bytes());
    id[8..16].copy_from_slice(&ns.to_le_bytes());
    id[16..].copy_from_slice(&Sha256::digest(src.read_vec(0x10000, 0)?));
    Ok(id)
}

#[derive(Clone, Copy)]
pub(crate) struct Block {
    pub logical: u64,
    pub outer: u64,
    pub size: u32,
    pub stored: u32,
    pub split: u32,
    pub flags: u32,
}
#[derive(Clone, Copy)]
pub(crate) enum Location {
    Directory,
    Direct,
    Image,
}
#[derive(Clone, Copy)]
pub(crate) struct Entry {
    pub stat: Stat,
    pub offset: u64,
    pub location: Location,
}
impl Entry {
    fn dir(mode: u32) -> Self {
        Self {
            stat: Stat {
                size: 0,
                attributes: DIRECTORY,
                mode,
            },
            offset: 0,
            location: Location::Directory,
        }
    }
}

pub(crate) struct Index {
    pub content_id: String,
    pub step: u64,
    pub outer: Vec<u64>,
    pub blocks: Vec<Block>,
    pub entries: BTreeMap<String, Entry>,
}

impl Index {
    pub fn build(src: &Source) -> Result<Self> {
        let fih = fih::Fih::read(src)?;
        let outer = pfs::OuterPfs::open(src, fih.pfs_offset, fih.pfs_size, fih.superblock_offset)?;
        let ina = |name| {
            outer
                .find(name)?
                .ok_or_else(|| Error::format(format!("outer PFS missing {name}")))
        };
        let naps = outer.file(ina("naps_pkg_layout.dat")?)?;
        if naps.size > 256 << 20 {
            return Err(Error::format("NAPS layout too large"));
        }
        let image = outer.file(ina("pfs_image.dat")?)?;
        let (step, map) = image.map()?;
        let inner = inner::InnerImage::open(image, &naps.read_all()?)?;
        let mut entries = BTreeMap::from([(String::new(), Entry::dir(0))]);
        for f in inner.files()? {
            let entry = if f.mode & 0xf000 == 0x4000 {
                Entry::dir(f.mode.into())
            } else {
                Entry {
                    stat: Stat {
                        size: f.size,
                        attributes: 0,
                        mode: f.mode.into(),
                    },
                    offset: f.logical,
                    location: Location::Image,
                }
            };
            if entries.insert(f.path, entry).is_some() {
                return Err(Error::format("duplicate PFS path"));
            }
        }
        let cnt = fih::Cnt::read(src, fih.cnt_offset)?;
        for f in cnt.files {
            let name = format!("sce_sys/{}", f.name);
            let mut parent = name.as_str();
            while let Some((head, _)) = parent.rsplit_once('/') {
                entries
                    .entry(head.to_owned())
                    .or_insert_with(|| Entry::dir(0));
                parent = head;
            }
            // A real inner file at the same path wins over the supplemental CNT.
            entries.entry(name).or_insert(Entry {
                stat: Stat {
                    size: f.size,
                    attributes: CNT | if f.encrypted { ENCRYPTED } else { 0 },
                    mode: f.flags,
                },
                offset: f.offset,
                location: Location::Direct,
            });
        }
        let blocks = inner
            .blocks()
            .iter()
            .map(|b| Block {
                logical: b.logical,
                outer: b.on_disk,
                size: b.uncomp,
                stored: b.comp,
                split: b.even_comp,
                flags: b.flags,
            })
            .collect();
        let result = Self {
            content_id: cnt.content_id,
            entries,
            step,
            outer: map,
            blocks,
        };
        result.validate(src.len())?;
        Ok(result)
    }

    fn validate(&self, len: u64) -> Result<()> {
        let err = || Error::format("out-of-range or inconsistent index mapping");
        if !(4096..=1 << 20).contains(&self.step)
            || !self.step.is_power_of_two()
            || self.outer.is_empty()
            || self.blocks.is_empty()
        {
            return Err(err());
        }
        if self
            .outer
            .iter()
            .any(|&x| x.checked_add(self.step).is_none_or(|end| end > len))
        {
            return Err(err());
        }
        let outer_len = self
            .step
            .checked_mul(self.outer.len() as u64)
            .ok_or_else(err)?;
        let mut logical = 0u64;
        for b in &self.blocks {
            if b.logical != logical
                || b.size == 0
                || b.size > 0x40000
                || b.stored > 0x40000
                || b.outer
                    .checked_add(b.stored.into())
                    .is_none_or(|e| e > outer_len)
            {
                return Err(err());
            }
            logical = logical.checked_add(b.size.into()).ok_or_else(err)?;
        }
        if self
            .entries
            .get("")
            .is_none_or(|e| e.stat.attributes != DIRECTORY)
        {
            return Err(err());
        }
        for (path, e) in &self.entries {
            if !path.is_empty() {
                if !fih::is_plain_relative_path(path) {
                    return Err(err());
                }
                let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
                if self
                    .entries
                    .get(parent)
                    .is_none_or(|e| e.stat.attributes != DIRECTORY)
                {
                    return Err(err());
                }
            }
            let (limit, mask) = match e.location {
                Location::Directory => (0, DIRECTORY),
                Location::Direct => (len, CNT | ENCRYPTED),
                Location::Image => (logical, 0),
            };
            if e.stat.attributes & !mask != 0
                || matches!(e.location, Location::Directory) != (e.stat.attributes == DIRECTORY)
                || e.offset
                    .checked_add(e.stat.size)
                    .is_none_or(|end| end > limit)
            {
                return Err(err());
            }
        }
        Ok(())
    }

    pub fn load(path: &Path, id: &[u8; 48], len: u64) -> Result<Self> {
        let io = Error::io("read .svidx");
        let f = File::open(path).map_err(&io)?;
        let slen = f.metadata().map_err(&io)?.len();
        if slen > MAX_INDEX {
            return Err(Error::format("sidecar too large"));
        }
        let mut r = BufReader::new(f);
        if &take::<8>(&mut r)? != MAGIC || &take::<48>(&mut r)? != id {
            return Err(Error::format("sidecar identity mismatch"));
        }
        let step = u64::from_le_bytes(take(&mut r)?);
        let outer_count = num(&mut r)?;
        let block_count = num(&mut r)?;
        let entry_count = num(&mut r)?;
        if u64::from(outer_count) * 8 + u64::from(block_count) * 32 + u64::from(entry_count) * 28
            > slen
            || entry_count > 1_000_000
        {
            return Err(Error::format("sidecar counts out of bounds"));
        }
        let content_id = text(&mut r)?;
        let mut outer = Vec::with_capacity(outer_count as usize);
        for _ in 0..outer_count {
            outer.push(u64::from_le_bytes(take(&mut r)?));
        }
        let mut blocks = Vec::with_capacity(block_count as usize);
        for _ in 0..block_count {
            blocks.push(Block {
                logical: u64::from_le_bytes(take(&mut r)?),
                outer: u64::from_le_bytes(take(&mut r)?),
                size: num(&mut r)?,
                stored: num(&mut r)?,
                split: num(&mut r)?,
                flags: num(&mut r)?,
            });
        }
        let mut entries = BTreeMap::new();
        for _ in 0..entry_count {
            let path = text(&mut r)?;
            let size = u64::from_le_bytes(take(&mut r)?);
            let offset = u64::from_le_bytes(take(&mut r)?);
            let attributes = num(&mut r)?;
            let mode = num(&mut r)?;
            let location = match num(&mut r)? {
                0 => Location::Directory,
                1 => Location::Direct,
                2 => Location::Image,
                _ => return Err(Error::format("unknown sidecar entry type")),
            };
            if entries
                .insert(
                    path,
                    Entry {
                        stat: Stat {
                            size,
                            attributes,
                            mode,
                        },
                        offset,
                        location,
                    },
                )
                .is_some()
            {
                return Err(Error::format("duplicate sidecar path"));
            }
        }
        if r.read(&mut [0]).map_err(&io)? != 0 {
            return Err(Error::format("extra sidecar data"));
        }
        let result = Self {
            content_id,
            step,
            outer,
            blocks,
            entries,
        };
        result.validate(len)?;
        Ok(result)
    }

    pub fn save(&self, path: &Path, id: &[u8; 48]) -> Result<()> {
        let io = Error::io("write .svidx");
        let mut name = path.as_os_str().to_owned();
        name.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let temp = Path::new(&name);
        let f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(temp)
            .map_err(&io)?;
        let result = (|| {
            let mut w = BufWriter::new(f);
            w.write_all(MAGIC).map_err(&io)?;
            w.write_all(id).map_err(&io)?;
            w.write_all(&self.step.to_le_bytes()).map_err(&io)?;
            for count in [self.outer.len(), self.blocks.len(), self.entries.len()] {
                put(
                    &mut w,
                    u32::try_from(count).map_err(|_| Error::format("too many sidecar records"))?,
                )?;
            }
            put_text(&mut w, &self.content_id)?;
            for x in &self.outer {
                w.write_all(&x.to_le_bytes()).map_err(&io)?;
            }
            for b in &self.blocks {
                w.write_all(&b.logical.to_le_bytes()).map_err(&io)?;
                w.write_all(&b.outer.to_le_bytes()).map_err(&io)?;
                for x in [b.size, b.stored, b.split, b.flags] {
                    put(&mut w, x)?;
                }
            }
            for (p, e) in &self.entries {
                put_text(&mut w, p)?;
                w.write_all(&e.stat.size.to_le_bytes()).map_err(&io)?;
                w.write_all(&e.offset.to_le_bytes()).map_err(&io)?;
                for x in [
                    e.stat.attributes,
                    e.stat.mode,
                    match e.location {
                        Location::Directory => 0,
                        Location::Direct => 1,
                        Location::Image => 2,
                    },
                ] {
                    put(&mut w, x)?;
                }
            }
            w.flush().map_err(&io)?;
            drop(w);
            std::fs::rename(temp, path).map_err(&io)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(temp);
        }
        result
    }
}

fn take<const N: usize>(r: &mut impl Read) -> Result<[u8; N]> {
    let mut b = [0; N];
    r.read_exact(&mut b).map_err(Error::io("read .svidx"))?;
    Ok(b)
}
fn num(r: &mut impl Read) -> Result<u32> {
    Ok(u32::from_le_bytes(take(r)?))
}
fn put(w: &mut impl Write, n: u32) -> Result<()> {
    w.write_all(&n.to_le_bytes())
        .map_err(Error::io("write .svidx"))
}
fn text(r: &mut impl Read) -> Result<String> {
    let len = num(r)?;
    if len > 8192 {
        return Err(Error::format("sidecar string too large"));
    }
    let mut b = vec![0; len as usize];
    r.read_exact(&mut b)
        .map_err(Error::io("read .svidx text"))?;
    String::from_utf8(b).map_err(|_| Error::format("invalid sidecar UTF-8"))
}
fn put_text(w: &mut impl Write, s: &str) -> Result<()> {
    put(w, s.len() as u32)?;
    w.write_all(s.as_bytes())
        .map_err(Error::io("write .svidx text"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_round_trip_rejects_stale_and_truncated_caches() -> Result<()> {
        let len = 0x30000;
        let index = Index {
            content_id: "fixture".into(),
            step: 0x10000,
            outer: vec![0x10000],
            blocks: vec![Block {
                logical: 0,
                outer: 0,
                size: 2,
                stored: 2,
                split: 0,
                flags: 0,
            }],
            entries: BTreeMap::from([
                (String::new(), Entry::dir(0)),
                (
                    "data".into(),
                    Entry {
                        stat: Stat {
                            size: 2,
                            attributes: 0,
                            mode: 0x816d,
                        },
                        offset: 0,
                        location: Location::Image,
                    },
                ),
            ]),
        };
        let path =
            std::env::temp_dir().join(format!("sv-pkgfs-index-{}.svidx", std::process::id()));
        let id = [1; 48];
        index.save(&path, &id)?;
        let loaded = Index::load(&path, &id, len)?;
        assert_eq!(loaded.entries["data"].stat, index.entries["data"].stat);
        assert!(Index::load(&path, &[2; 48], len).is_err());
        let f = OpenOptions::new()
            .write(true)
            .open(&path)
            .map_err(Error::io("open test sidecar"))?;
        f.set_len(80).map_err(Error::io("truncate test sidecar"))?;
        drop(f);
        assert!(Index::load(&path, &id, len).is_err());
        std::fs::remove_file(path).map_err(Error::io("remove test sidecar"))?;
        Ok(())
    }
}
