//! Reader for the `sgaProg` stage container of the local FXDB (`shaders.rpf`), and the stage-family map.
//!
//! Layout (verified against `tools/census/r30_w4_programs.py::stage_meta`): `"sgaProg\0"`, `u32 header_len`,
//! `u32 code_len`, header bytes, code bytes. Compute (family 5) headers carry a register table:
//! `u64` at header+0x20 is a relative offset (from +0x20) to `header[0x5c]` pairs `(reg, value)`;
//! regs 0x207/0x208/0x209 are the workgroup dimensions (COMPUTE_NUM_THREAD_X/Y/Z).
//! Payload bytes are read from the local dump at run time and never committed.
use anyhow::{Result, bail, ensure};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Vs,
    Ps,
    Cs,
    /// Families 2..4 (not yet identified from engine data; carried numerically).
    Other(u8),
}

impl Stage {
    /// Families 0/1/5 are established by the r30-w4 inventory (VS_Common=0, copyDepthBlit 0-2596/1-2910 = VS/PS,
    /// computeDepthCopy = 5). 2..=4 stay `Other` until x1's reflection identifies them.
    pub fn from_family(f: u8) -> Stage {
        match f {
            0 => Stage::Vs,
            1 => Stage::Ps,
            5 => Stage::Cs,
            n => Stage::Other(n),
        }
    }
    pub fn tag(self) -> String {
        match self {
            Stage::Vs => "VS".into(),
            Stage::Ps => "PS".into(),
            Stage::Cs => "CS".into(),
            Stage::Other(n) => format!("F{n}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sga<'a> {
    pub header: &'a [u8],
    pub code: &'a [u8],
}

impl<'a> Sga<'a> {
    pub fn parse(blob: &'a [u8]) -> Result<Sga<'a>> {
        ensure!(blob.len() >= 16 && &blob[..8] == b"sgaProg\0", "not an sgaProg blob");
        let hl = u32::from_le_bytes(blob[8..12].try_into().unwrap()) as usize;
        let cl = u32::from_le_bytes(blob[12..16].try_into().unwrap()) as usize;
        let Some(end) = 16usize.checked_add(hl).and_then(|x| x.checked_add(cl)) else { bail!("length overflow") };
        ensure!(end <= blob.len(), "truncated sgaProg: need {end}, have {}", blob.len());
        Ok(Sga { header: &blob[16..16 + hl], code: &blob[16 + hl..end] })
    }

    /// Compute register table (reg -> value). Empty when the header has none or is malformed.
    pub fn regs(&self) -> Vec<(u32, u32)> {
        let h = self.header;
        if h.len() < 0x60 {
            return vec![];
        }
        let rel = u64::from_le_bytes(h[0x20..0x28].try_into().unwrap()) as usize;
        let at = 0x20usize.saturating_add(rel);
        (0..h[0x5c] as usize)
            .filter_map(|i| {
                let o = at.checked_add(i * 8)?;
                let b = h.get(o..o + 8)?;
                Some((u32::from_le_bytes(b[..4].try_into().unwrap()), u32::from_le_bytes(b[4..].try_into().unwrap())))
            })
            .collect()
    }

    pub fn workgroup(&self) -> Option<[u32; 3]> {
        let r = self.regs();
        let g = |k| r.iter().find(|x| x.0 == k).map(|x| x.1);
        Some([g(0x207)?, g(0x208)?, g(0x209)?])
    }
}

pub fn fnv64(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
