//! Single-blob Trinity `.zbdr` view and a lossless, non-renderable BVHN v1 cache entry.
use crate::{
    bvh8_tables::{self, Tables},
    sha256::sha256,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    SegmentSize,
    TooLarge,
    Tables(bvh8_tables::Error),
}

/// Proposed BVHN v1 source kind; keep distinct from 1 (PS5 original `.zbdr`).
pub const TRINITY_ZBDR: u8 = 2;

pub struct Blob<'a> {
    raw: &'a [u8],
    virtual_section: &'a [u8],
    physical_section: &'a [u8],
    tables: Tables<'a>,
}

impl<'a> Blob<'a> {
    /// Call with the resource's independently validated RPF9 section lengths.
    /// Dictionary and fragment wrappers must be resolved separately.
    pub fn parse(raw: &'a [u8], virtual_len: usize, physical_len: usize) -> Result<Self, Error> {
        if virtual_len.checked_add(physical_len) != Some(raw.len()) || virtual_len == 0 {
            return Err(Error::SegmentSize);
        }
        let (virtual_section, physical_section) = raw.split_at(virtual_len);
        let tables = Tables::parse(physical_section).map_err(Error::Tables)?;
        Ok(Self {
            raw,
            virtual_section,
            physical_section,
            tables,
        })
    }

    pub fn tables(&self) -> &Tables<'a> {
        &self.tables
    }

    /// BVHN v1, status 1 for raw bytes, 2 for decoded fields, 0 for absent.
    /// `VHDR` + `RAWP` reproduce the complete resource including opaque tail.
    /// `NODE`/`PRIM`/`FANV`/`OPAQ`/`INST`/`GEOR`/`TRIS` cannot be used to build a BLAS.
    pub fn cache_entry(&self, label: &str) -> Result<Vec<u8>, Error> {
        const HDR: usize = 96;
        const ENTRY: usize = 32;
        let bounds: Vec<_> = self
            .tables
            .bounds
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        let node_start =
            self.physical_section.len() - self.tables.tail.len() - self.tables.slots.len();
        let meta = format!(
            "format=ps5-trinity\nflags={:#x}\nexpansion_bytes={}\nslot_start={}\nslot_count={}\nslot_stride=64\n",
            self.tables.flags, self.tables.expansion_bytes, node_start, self.tables.slot_count
        );
        let sections: [(&[u8; 4], u32, &[u8], u32); 12] = [
            (b"META", 2, meta.as_bytes(), 1),
            (b"BNDS", 2, &bounds, 24),
            (b"XFRM", 0, &[], 0),
            (b"VHDR", 1, self.virtual_section, 1),
            (b"RAWP", 1, self.physical_section, 1),
            (b"NODE", 0, &[], 0),
            (b"PRIM", 0, &[], 0),
            (b"FANV", 0, &[], 0),
            (b"OPAQ", 0, &[], 0),
            (b"INST", 0, &[], 0),
            (b"GEOR", 0, &[], 0),
            (b"TRIS", 0, &[], 0),
        ];
        let label_len = u32::try_from(label.len()).map_err(|_| Error::TooLarge)?;
        let table = HDR.checked_add(label.len()).ok_or(Error::TooLarge)?;
        let prefix = table
            .checked_add(ENTRY * sections.len())
            .ok_or(Error::TooLarge)?;
        let mut out = vec![0; prefix];
        out[0..4].copy_from_slice(b"BVHN");
        out[4..6].copy_from_slice(&1u16.to_le_bytes());
        out[6..8].copy_from_slice(&(HDR as u16).to_le_bytes());
        out[8..16].copy_from_slice(&(self.raw.len() as u64).to_le_bytes());
        out[16..48].copy_from_slice(&sha256(self.raw));
        out[48] = TRINITY_ZBDR;
        out[56..60].copy_from_slice(&(sections.len() as u32).to_le_bytes());
        out[60..64].copy_from_slice(&label_len.to_le_bytes());
        out[HDR..table].copy_from_slice(label.as_bytes());
        for (i, (tag, status, bytes, stride)) in sections.into_iter().enumerate() {
            let count = if stride == 0 {
                0
            } else {
                u32::try_from(bytes.len() / stride as usize).map_err(|_| Error::TooLarge)?
            };
            let off = if bytes.is_empty() {
                0
            } else {
                let a = out.len().checked_add(7).ok_or(Error::TooLarge)? & !7;
                out.resize(a, 0);
                out.extend_from_slice(bytes);
                a as u64
            };
            let at = table + ENTRY * i;
            out[at..at + 4].copy_from_slice(tag);
            out[at + 4..at + 8].copy_from_slice(&status.to_le_bytes());
            out[at + 8..at + 16].copy_from_slice(&off.to_le_bytes());
            out[at + 16..at + 24].copy_from_slice(&(bytes.len() as u64).to_le_bytes());
            out[at + 24..at + 28].copy_from_slice(&stride.to_le_bytes());
            out[at + 28..at + 32].copy_from_slice(&count.to_le_bytes());
        }
        out.resize(out.len().checked_add(7).ok_or(Error::TooLarge)? & !7, 0);
        let digest = sha256(&out);
        out.extend_from_slice(&digest);
        Ok(out)
    }
}
