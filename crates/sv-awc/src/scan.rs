//! Raw scan of an archive for AWC containers. The RPF9 TOC is encrypted, so
//! this finds containers by their plaintext header, not by name. Identity of a
//! named bank (e.g. `menu_music_om7_rev2.awc`, TOC hash 0x32AE91A2 =
//! joaat("menu_music_om7_rev2.awc")) still needs a TOC or a runtime receipt.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

use crate::awc::Header;

#[derive(Debug, Clone)]
pub struct Found {
    pub offset: u64,
    pub header: Header,
}

/// Scan `[start, end)` of `path` for valid AWC headers (engine rules).
pub fn scan(path: &str, start: u64, end: Option<u64>) -> io::Result<Vec<Found>> {
    const CHUNK: usize = 64 << 20;
    const OVERLAP: usize = 64;
    let mut f = File::open(path)?;
    let len = f.seek(SeekFrom::End(0))?;
    let end = end.map_or(len, |e| e.min(len));
    let mut buf = vec![0u8; CHUNK + OVERLAP];
    let mut out = Vec::new();
    let mut pos = start;
    while pos < end {
        f.seek(SeekFrom::Start(pos))?;
        let want = ((end - pos) as usize).min(CHUNK) + OVERLAP;
        let mut got = 0;
        while got < want {
            let n = f.read(&mut buf[got..want])?;
            if n == 0 {
                break;
            }
            got += n;
        }
        let limit = got.min(CHUNK);
        let mut i = 0;
        while i + 4 <= limit {
            if &buf[i..i + 4] == b"ADAT"
                && let Ok(h) = header_at(&mut f, pos + i as u64)
            {
                out.push(Found { offset: pos + i as u64, header: h });
            }
            i += 1;
        }
        pos += CHUNK as u64;
    }
    Ok(out)
}

/// Read and parse the header at `offset`.
pub fn header_at(f: &mut File, offset: u64) -> io::Result<Header> {
    let keep = f.stream_position()?;
    f.seek(SeekFrom::Start(offset))?;
    let mut h = [0u8; 16];
    f.read_exact(&mut h)?;
    let end = u32::from_le_bytes(h[12..16].try_into().unwrap()) as usize;
    if !(16..=1 << 20).contains(&end) {
        f.seek(SeekFrom::Start(keep))?;
        return Err(io::Error::new(io::ErrorKind::InvalidData, "header end"));
    }
    let mut b = vec![0u8; end];
    b[..16].copy_from_slice(&h);
    f.read_exact(&mut b[16..])?;
    f.seek(SeekFrom::Start(keep))?;
    Header::parse(&b).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

/// Read a whole multichannel container (header + data chunk extent).
pub fn read_container(path: &str, offset: u64) -> io::Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let h = header_at(&mut f, offset)?;
    let extent = h
        .streams
        .iter()
        .flat_map(|s| s.chunks.iter())
        .map(|c| c.offset as u64 + c.size as u64)
        .max()
        .unwrap_or(h.header_end as u64)
        .max(h.header_end as u64);
    if extent > 1 << 31 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "container extent"));
    }
    f.seek(SeekFrom::Start(offset))?;
    let mut b = vec![0u8; extent as usize];
    f.read_exact(&mut b)?;
    Ok(b)
}
