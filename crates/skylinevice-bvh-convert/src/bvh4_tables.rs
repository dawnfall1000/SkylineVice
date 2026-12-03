//! PSR_BVHL (PS5 BVH4 `zbdr` physical segment) table decoder: header counts, primitive-list tail and
//! the invariants recovered in `target/handoff-bvh4-tables.md`. Standalone: not wired into main.rs.
//! Offsets are relative to the physical base (the `PSR_BVHL` magic, file offset 0xd0 in a `zbdr`).
//! Evidence tags are in the handoff; nothing here claims to decode tree topology or fan ids.
//!
//! Build/test without touching the crate root:
//!   rustc --test --edition=2021 tools/bvh-convert/src/bvh4_tables.rs -o target/wk-bvh4b/target/bvh4_tables.exe

#![allow(dead_code)]

pub const PHYS_BASE: usize = 0xd0;

#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub size_a: u64,   // +0x10 bytes in use
    pub flags: u32,    // +0x18
    pub size_b: u64,   // +0x28 end of non-zero payload
    pub cnt_sum: u32,  // +0x58 primitive-list entries (8 B each)
    pub qwords: u64,   // +0x60 == size_b / 8
    pub cnt_a: u32,    // +0x68 A-list entries (one per leaf fan group)
    pub geoms: u32,    // +0x6c geometry count
    pub cnt_b: u32,    // +0x7c B-list entries
    pub list_bytes: u32, // +0x8c == 8*cnt_sum
    pub tris_c0: u32,  // +0x90
    pub tris_c1: u32,  // +0x94
    pub bounds: [f32; 6], // +0x98 min xyz, max xyz
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub d0: u32, // value word; NOT a primitive id (see handoff: heavy small-value skew, max >> triangle count)
    pub d1: u32, // bit0 = live, bit1 = alternating pair/parity bit, upper bits always 0
}

impl Entry {
    pub fn live(self) -> bool { self.d1 & 1 != 0 }
    pub fn pair_bit(self) -> bool { self.d1 & 2 != 0 }
}

#[derive(Debug)]
pub struct Tables {
    pub header: Header,
    pub a: Vec<Entry>,
    pub b: Vec<Entry>,
    pub list_off: usize,
}

fn u32le(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or_else(|| format!("eof at {o:#x}"))
}
fn u64le(b: &[u8], o: usize) -> Result<u64, String> {
    b.get(o..o + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap())).ok_or_else(|| format!("eof at {o:#x}"))
}

/// `phys` = physical segment starting at the `PSR_BVHL` magic.
pub fn decode(phys: &[u8]) -> Result<Tables, String> {
    if phys.get(..8) != Some(b"PSR_BVHL") { return Err("bad magic".into()); }
    let mut bounds = [0f32; 6];
    for (i, v) in bounds.iter_mut().enumerate() { *v = f32::from_bits(u32le(phys, 0x98 + 4 * i)?); }
    let h = Header {
        size_a: u64le(phys, 0x10)?, flags: u32le(phys, 0x18)?, size_b: u64le(phys, 0x28)?,
        cnt_sum: u32le(phys, 0x58)?, qwords: u64le(phys, 0x60)?, cnt_a: u32le(phys, 0x68)?,
        geoms: u32le(phys, 0x6c)?, cnt_b: u32le(phys, 0x7c)?, list_bytes: u32le(phys, 0x8c)?,
        tris_c0: u32le(phys, 0x90)?, tris_c1: u32le(phys, 0x94)?, bounds,
    };
    if h.qwords * 8 != h.size_b { return Err("size_b != 8*qwords(+0x60)".into()); }
    if h.cnt_sum != h.cnt_a + h.cnt_b { return Err("cnt_sum != cnt_a+cnt_b".into()); }
    if h.list_bytes as u64 != 8 * h.cnt_sum as u64 { return Err("+0x8c != 8*cnt_sum".into()); }
    if h.cnt_b < h.tris_c0 + h.tris_c1 + 4 || h.cnt_b > h.tris_c0 + h.tris_c1 + 8 {
        return Err("cnt_b not in (+0x90 + +0x94) + 4..=8".into());
    }
    let list = 8 * h.cnt_sum as u64;
    if list > h.size_b || h.size_b as usize > phys.len() { return Err("list/size out of range".into()); }
    let list_off = (h.size_b - list) as usize;
    let mut all = Vec::with_capacity(h.cnt_sum as usize);
    for i in 0..h.cnt_sum as usize {
        all.push(Entry { d0: u32le(phys, list_off + 8 * i)?, d1: u32le(phys, list_off + 8 * i + 4)? });
    }
    if all.iter().any(|e| e.d1 > 3) { return Err("entry word1 has bits above 1".into()); }
    let b = all.split_off(h.cnt_a as usize);
    Ok(Tables { header: h, a: all, b, list_off })
}

impl Tables {
    /// Triangle count claimed by the header (`+0x90 + +0x94`).
    pub fn triangles(&self) -> u32 { self.header.tris_c0 + self.header.tris_c1 }
    /// B entries beyond the triangle count (4 in 17 of 18 samples, 5 in m09).
    pub fn b_overhead(&self) -> u32 {
        self.header.cnt_b - self.triangles()
    }
    pub fn live_b(&self) -> usize { self.b.iter().filter(|e| e.live()).count() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn samples() -> Vec<(String, Vec<u8>)> {
        let mut v = vec![];
        for dir in ["target/wk-bvh/samples/mg", "target/wk-bvh8/samples"] {
            let Ok(rd) = std::fs::read_dir(Path::new("D:/SkylineVice").join(dir)) else { continue };
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let ok = (dir.ends_with("mg") && n.starts_with('m') && n.ends_with(".bin"))
                    || (n.starts_with("shared_minigame000_bvh4-e15-") && n.ends_with(".bin"));
                if ok { if let Ok(b) = std::fs::read(e.path()) { v.push((n, b)); } }
            }
        }
        v
    }

    #[test]
    fn invariants_hold_on_all_local_samples() {
        let s = samples();
        if s.is_empty() { eprintln!("no local samples; skipped"); return; }
        for (n, b) in &s {
            let t = decode(&b[PHYS_BASE..]).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert_eq!(t.a.len() as u32, t.header.cnt_a, "{n}");
            assert_eq!(t.b.len() as u32, t.header.cnt_b, "{n}");
        }
        eprintln!("{} samples ok", s.len());
    }

    #[test]
    fn single_quad_is_two_triangles() {
        let s = samples();
        let Some((_, b)) = s.iter().find(|(n, _)| n.contains("05356ac4c67f3d5c")) else { return };
        let t = decode(&b[PHYS_BASE..]).unwrap();
        assert_eq!(t.triangles(), 2);
        assert_eq!((t.header.cnt_a, t.header.cnt_b, t.header.geoms), (1, 6, 1));
        assert_eq!(t.header.bounds, [-0.5, -0.5, 0.0, 0.5, 0.5, 0.0]);
        assert_eq!(t.list_off, 0x1d0 - 56);
        assert_eq!(t.live_b(), 2);
        assert_eq!(t.b[4], Entry { d0: 0, d1: 1 });
        assert_eq!(t.b[5], Entry { d0: 2, d1: 3 });
    }
}
