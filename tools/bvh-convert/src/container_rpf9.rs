//! Bounded RPF9 TOC reader for already-decrypted TOCs. Cipher/key acquisition is
//! intentionally outside this module; no keys or title bytes are embedded.
use std::io::{self, Read, Seek, SeekFrom};

const FILE: u64 = 0x33f70dfaf2c50989;
const NAME: u64 = 0x73bcb72dce74f11f;
const NAME32: u64 = 0xb7076b6245d35fb5;

fn at(b: &[u8], p: usize, n: usize) -> Option<&[u8]> {
    b.get(p..p.checked_add(n)?)
}
fn read<const N: usize>(b: &[u8], p: usize) -> Option<[u8; N]> {
    at(b, p, N)?.try_into().ok()
}
fn u16(b: &[u8], p: usize) -> Option<u16> {
    Some(u16::from_le_bytes(read(b, p)?))
}
fn u32(b: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_le_bytes(read(b, p)?))
}
fn u64(b: &[u8], p: usize) -> Option<u64> {
    Some(u64::from_le_bytes(read(b, p)?))
}
fn round(p: usize, a: usize) -> Option<usize> {
    Some(p.checked_add(a - 1)? & !(a - 1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileEntry {
    pub offset: u64,
    pub stored_len: u64,
    pub output_len: u64,
    pub extension: u8,
    pub flags: u32,
}

impl FileEntry {
    /// A concat member is another archive (extension ID zero), stored verbatim.
    /// Check the child header, not just equality of stored and output sizes.
    pub fn nested_toc(self, parent: &mut (impl Read + Seek), cap: usize) -> io::Result<Vec<u8>> {
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "not a bounded stored nested RPF9",
            )
        };
        if self.extension != 0 || self.stored_len != self.output_len || self.stored_len < 0x40 {
            return Err(invalid());
        }
        let end = parent.seek(SeekFrom::End(0))?;
        if self
            .offset
            .checked_add(self.stored_len)
            .is_none_or(|x| x > end)
        {
            return Err(invalid());
        }
        parent.seek(SeekFrom::Start(self.offset))?;
        let mut h = [0; 0x40];
        parent.read_exact(&mut h)?;
        let n = u32(&h, 4).ok_or_else(invalid)? as usize;
        if &h[..4] != b"9FPR" || n < h.len() || n > cap || n as u64 > self.stored_len {
            return Err(invalid());
        }
        let mut bytes = vec![0; n];
        bytes[..h.len()].copy_from_slice(&h);
        parent.read_exact(&mut bytes[h.len()..])?;
        Ok(bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceEntry {
    pub virtual_len_flags: u32,
    pub physical_len_flags: u32,
    pub stored_len: u64,
    pub offset: u64,
    pub version_and_extension: u32,
}
impl ResourceEntry {
    pub fn virtual_len(self) -> u32 {
        self.virtual_len_flags & !15
    }
    pub fn physical_len(self) -> u32 {
        self.physical_len_flags & !15
    }
    pub fn extension(self) -> u8 {
        (self.version_and_extension) as u8
    }
    /// Bounded read of raw member, including its 16-byte resource prefix.
    pub fn read(
        self,
        parent: &mut (impl Read + Seek),
        base: u64,
        extent: u64,
        cap: usize,
    ) -> io::Result<Vec<u8>> {
        let bad = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "resource range outside archive or cap",
            )
        };
        let n = usize::try_from(self.stored_len).map_err(|_| bad())?;
        if !(16..=cap).contains(&n)
            || self
                .offset
                .checked_add(self.stored_len)
                .is_none_or(|x| x > extent)
        {
            return Err(bad());
        }
        let start = base.checked_add(self.offset).ok_or_else(bad)?;
        if start.checked_add(self.stored_len).ok_or_else(bad)? > parent.seek(SeekFrom::End(0))? {
            return Err(bad());
        }
        parent.seek(SeekFrom::Start(start))?;
        let mut data = vec![0; n];
        parent.read_exact(&mut data)?;
        Ok(data)
    }
    /// Unpack only the witnessed single-stream resource envelope. The caller
    /// chooses the codec and supplies raw RFC 1951 inflate, reporting bytes
    /// consumed through end-of-stream. Unknown/multistream records must be
    /// handled separately, not silently interpreted as stored bytes.
    pub fn unpack_single(
        self,
        stored: &[u8],
        codec: SingleResourceCodec,
        output_cap: usize,
        inflate_raw: impl FnOnce(&[u8], usize) -> io::Result<(Vec<u8>, usize)>,
    ) -> io::Result<Vec<u8>> {
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "invalid single-stream resource");
        let out = (self.virtual_len() as usize)
            .checked_add(self.physical_len() as usize)
            .filter(|&n| n <= output_cap)
            .ok_or_else(bad)?;
        let body = stored.strip_prefix(&[0; 16]).ok_or_else(bad)?;
        if stored.len() as u64 != self.stored_len {
            return Err(bad());
        }
        let (decoded, consumed) = match codec {
            SingleResourceCodec::Stored => (body.get(..out).ok_or_else(bad)?.to_vec(), out),
            SingleResourceCodec::RawDeflate => inflate_raw(body, out)?,
        };
        let pad = body.get(consumed..).ok_or_else(bad)?;
        if decoded.len() != out || pad.len() > 15 || pad.iter().any(|&b| b != 0) {
            return Err(bad());
        }
        Ok(decoded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleResourceCodec {
    Stored,
    RawDeflate,
}

pub struct Toc<'a> {
    data: &'a [u8],
    desc: usize,
    cols: usize,
    main_cols: usize,
    rows: usize,
    width: usize,
    main_idx: usize,
    main_data: usize,
    lookup_idx: usize,
    lookup_data: usize,
}

impl<'a> Toc<'a> {
    pub fn parse(b: &'a [u8]) -> Option<Self> {
        if at(b, 0, 4)? != b"9FPR" {
            return None;
        }
        let b = b.get(..u32(b, 4)? as usize)?;
        let lookup_idx = u32(b, 8)? as usize;
        let desc = 0x40 + round(usize::from(u16(b, 0x1a)?) * 8, 16)? + u32(b, 0x1c)? as usize;
        let cols = usize::from(u16(b, 0x20)?);
        let lookup_cols = usize::from(u16(b, 0x22)?);
        let main_cols = cols.checked_sub(lookup_cols)?;
        let rows = u32(b, 0x24)? as usize;
        let width = usize::from(*b.get(0x2c)?);
        if !matches!(width, 1 | 2 | 4) || cols == 0 {
            return None;
        }
        let main_idx = desc.checked_add(cols * 24)?;
        let main_data = round(
            main_idx.checked_add(rows.checked_mul(main_cols)?.checked_mul(width)?)?,
            8,
        )?;
        let lookup_data = lookup_idx.checked_add(round(
            rows.checked_mul(lookup_cols)?.checked_mul(width)?,
            16,
        )?)?;
        if main_data > lookup_idx || lookup_data > b.len() {
            return None;
        }
        Some(Self {
            data: b,
            desc,
            cols,
            main_cols,
            rows,
            width,
            main_idx,
            main_data,
            lookup_idx,
            lookup_data,
        })
    }
    pub fn rows(&self) -> usize {
        self.rows
    }
    pub fn column(&self, row: usize, hash: u64) -> Option<&'a [u8]> {
        if row >= self.rows {
            return None;
        }
        let i = (0..self.cols).find(|i| u64(self.data, self.desc + i * 24) == Some(hash))?;
        let p = self.desc + i * 24;
        let in_lookup = i >= self.main_cols;
        let (index, store) = if in_lookup {
            (
                self.lookup_idx
                    + (row * (self.cols - self.main_cols) + (i - self.main_cols)) * self.width,
                self.lookup_data,
            )
        } else {
            (
                self.main_idx + (row * self.main_cols + i) * self.width,
                self.main_data,
            )
        };
        let key = at(self.data, index, self.width)?;
        if key.iter().all(|&b| b == 0xff) {
            return None;
        }
        let k = key
            .iter()
            .rev()
            .fold(0usize, |n, &b| (n << 8) | usize::from(b));
        if k >= u32(self.data, p + 8)? as usize {
            return None;
        }
        let raw_len = u32(self.data, p + 16)?;
        let stride = (raw_len & 0xffff) as usize;
        if stride == 0 || (raw_len >> 16 != 0) != in_lookup {
            return None;
        }
        let start = store
            .checked_add(u32(self.data, p + 12)? as usize)?
            .checked_add(k.checked_mul(stride)?)?;
        if !in_lookup && start.checked_add(stride)? > self.lookup_idx {
            return None;
        }
        at(self.data, start, stride)
    }
    pub fn name(&self, row: usize) -> Option<u64> {
        u64(self.column(row, NAME)?, 0)
    }
    pub fn name32(&self, row: usize) -> Option<u32> {
        u32(self.column(row, NAME32)?, 0)
    }
    pub fn file(&self, row: usize) -> Option<FileEntry> {
        let b = self.column(row, FILE)?;
        let flags = u32(b, 4)?;
        Some(FileEntry {
            offset: (u64::from(u32(b, 0)?) | ((u64::from(flags) & 255) << 32)) * 16,
            stored_len: u64(b, 8)?.checked_mul(16)?,
            output_len: u64(b, 16)?,
            extension: (flags >> 8) as u8,
            flags,
        })
    }
    pub fn resource(&self, row: usize) -> Option<ResourceEntry> {
        let b = self.column(row, RESOURCE)?;
        Some(ResourceEntry {
            virtual_len_flags: u32(b, 0)?,
            physical_len_flags: u32(b, 4)?,
            stored_len: u64::from(u32(b, 8)?) * 16,
            offset: u64::from(u32(b, 12)?) * 16,
            version_and_extension: u32(b, 16)?,
        })
    }
}

// Resource column identity from the observed nested tables.
const RESOURCE: u64 = 0xba180afb232d1b4b;
