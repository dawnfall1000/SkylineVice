//! CFG and static binding plan for a decoded SR program.
//!
//! The console shader reaches its resources through the shader record table: `s[0:1]` is the engine table
//! (region 0), `s[2:3]` the SRT (region 1), pointer loads from a region open a child region, and 4/8-dword
//! scalar loads produce resource descriptors (V#/T#/S#). On PC none of those console words exist: every
//! region and every descriptor *identity* (region path + byte offset) becomes one Vulkan binding. This module
//! recovers that identity by a forward dataflow over SGPR origins (reaching definitions through the CFG),
//! and refuses programs where an origin is ambiguous.
use super::decode::{Enc, Inst, Program, SGPR_NULL, Src, src9};
use super::sem::{self, SIn};
use anyhow::{Result, bail};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Origin {
    pub region: usize,
    pub byte: u32,
    /// Instruction index of the scalar load whose SGPR `soffset` (runtime value, uniform) indexes an array of
    /// elements at this origin; None for a static origin.
    pub dyn_load: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sym {
    Undef,
    /// user SGPR `k` (engine-provided).
    Usr(u8),
    Const(u32),
    /// dword `k` of the scalar load at instruction index `id`.
    Ld(u32, u8),
    Other,
}

#[derive(Clone, Debug)]
pub(crate) struct Region {
    /// (parent region, byte offset of the pointer in the parent). None for a root.
    pub parent: Option<(usize, u32)>,
    /// First user SGPR of a root region (pointer pair).
    pub user: Option<u32>,
    /// Contents of a buffer (V#) rather than pointed-to memory.
    pub buffer: bool,
    /// A numeric scalar load reads this region at runtime.
    pub numeric: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Site {
    None,
    /// `s_load`: base region, byte offset.
    SLoad { region: usize, byte: u32, numeric: bool, soffset: Option<u32> },
    /// Buffer instruction resource.
    Buf { origin: Origin },
    /// Image instruction: resource, optional sampler.
    Img { origin: Origin, samp: Option<SampSrc> },
    /// `global_load_*` with an SGPR base (`saddr`) recovered as a region pointer and a 32-bit VGPR offset.
    Flat { region: usize },
}

pub(crate) struct Block {
    pub first: usize,
    pub last: usize,
    pub succ: Vec<usize>,
}

pub(crate) struct Plan {
    pub blocks: Vec<Block>,
    pub regions: Vec<Region>,
    pub sites: Vec<Site>,
    /// User SGPRs read as numeric values (push constants).
    pub user_numeric: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SampSrc {
    /// Sampler words assembled in the shader from constants (static sampler).
    Const([u32; 4]),
    Desc(Origin),
}

impl Plan {
    pub(crate) fn path(&self, r: usize) -> String {
        match self.regions[r].parent {
            None => format!("USER[{}]", self.regions[r].user.unwrap_or(0)),
            Some((p, b)) if self.regions[r].buffer => format!("{}{{{:#x}}}", self.path(p), b),
            Some((p, b)) => format!("{}[{:#x}]", self.path(p), b),
        }
    }
    pub(crate) fn origin_path(&self, o: Origin) -> String {
        format!("{}+{:#x}{}", self.path(o.region), o.byte, if o.dyn_load.is_some() { "[]" } else { "" })
    }
}

/// SMEM dword count of a scalar load/buffer-load mnemonic.
pub(crate) fn smem_dwords(name: &str) -> Option<u8> {
    let t = name.strip_prefix("s_buffer_load_").or_else(|| name.strip_prefix("s_load_"))?;
    Some(match t {
        "dword" => 1,
        "dwordx2" => 2,
        "dwordx4" => 4,
        "dwordx8" => 8,
        "dwordx16" => 16,
        _ => return None,
    })
}

pub(crate) fn smem_fields(i: &Inst) -> (u32, u32, i32, u32) {
    // (sbase sgpr, sdata sgpr, imm offset (signed 21 bit), soffset sgpr)
    let w = i.w[0];
    let sbase = (w & 0x3f) * 2;
    let sdata = (w >> 6) & 0x7f;
    let off = ((i.w[1] & 0x1f_ffff) as i32) << 11 >> 11;
    let soff = (i.w[1] >> 25) & 0x7f;
    (sbase, sdata, off, soff)
}

pub(crate) fn mubuf_srsrc(i: &Inst) -> u32 {
    ((i.w[1] >> 16) & 0x1f) * 4
}
pub(crate) fn mimg_srsrc(i: &Inst) -> u32 {
    ((i.w[1] >> 16) & 0x1f) * 4
}
pub(crate) fn mimg_ssamp(i: &Inst) -> u32 {
    ((i.w[1] >> 21) & 0x1f) * 4
}

fn is_cbranch(n: &str) -> bool {
    n.starts_with("s_cbranch")
}

pub(crate) fn build_cfg(p: &Program, end_pc: u32) -> Vec<Block> {
    let n = p.ins.iter().take_while(|i| i.pc < end_pc).count();
    let mut leader = vec![false; n + 1];
    leader[0] = true;
    for (k, i) in p.ins[..n].iter().enumerate() {
        if i.enc == Enc::SOPP && (i.name == "s_branch" || is_cbranch(i.name)) {
            if let Some(t) = p.index_of(i.branch_target()).filter(|&t| t < n) {
                leader[t] = true;
            }
            leader[k + 1] = true;
        } else if i.name == "s_endpgm" || i.name == "s_trap" {
            leader[k + 1] = true;
        }
    }
    let starts: Vec<usize> = (0..n).filter(|&k| leader[k]).collect();
    let mut blocks = Vec::new();
    for (bi, &s) in starts.iter().enumerate() {
        let e = starts.get(bi + 1).copied().unwrap_or(n) - 1;
        blocks.push(Block { first: s, last: e, succ: vec![] });
    }
    let find = |idx: usize| starts.binary_search(&idx).ok();
    for bi in 0..blocks.len() {
        let last = &p.ins[blocks[bi].last];
        let mut succ = vec![];
        if last.enc == Enc::SOPP && last.name == "s_branch" {
            succ.extend(p.index_of(last.branch_target()).filter(|&t| t < n).and_then(find));
        } else if last.enc == Enc::SOPP && is_cbranch(last.name) {
            succ.extend(p.index_of(last.branch_target()).filter(|&t| t < n).and_then(find));
            succ.extend(find(blocks[bi].last + 1).filter(|_| blocks[bi].last + 1 < n));
        } else if last.name != "s_endpgm" && last.name != "s_trap" && blocks[bi].last + 1 < n {
            succ.extend(find(blocks[bi].last + 1));
        }
        blocks[bi].succ = succ;
    }
    blocks
}

type State = [Sym; 128];

fn join(a: &mut State, b: &State) -> bool {
    let mut ch = false;
    for k in 0..128 {
        let n = match (a[k], b[k]) {
            (x, y) if x == y => x,
            (Sym::Undef, y) => y,
            (x, Sym::Undef) => x,
            _ => Sym::Other,
        };
        if n != a[k] {
            a[k] = n;
            ch = true;
        }
    }
    ch
}

/// SGPRs written by `i` (first, count).
/// `wave32`: lane masks (compare results, carries, EXEC) are one dword instead of a pair.
pub(crate) fn sgpr_writes(i: &Inst, wave32: bool) -> Option<(u32, u32)> {
    let w = i.w[0];
    let m = if wave32 { 1 } else { 2 };
    match i.enc {
        Enc::SOP1 | Enc::SOP2 | Enc::SOPK => {
            let d = (w >> 16) & 0x7f;
            let wide = i.name.ends_with("_b64") || i.name.ends_with("_u64");
            Some((d, if wide { 2 } else { 1 }))
        }
        Enc::SMEM => {
            let (_, sd, _, _) = smem_fields(i);
            smem_dwords(i.name).map(|n| (sd, u32::from(n)))
        }
        Enc::VOP1 if i.name == "v_readfirstlane_b32" => Some(((i.w[0] >> 17) & 0xff, 1)),
        Enc::VOPC => {
            if i.name.starts_with("v_cmpx") {
                Some((126, m)) // writes EXEC, not VCC
            } else if i.w[0] & 0x1ff == 249 && (i.w[1] >> 15) & 1 == 1 {
                Some(((i.w[1] >> 8) & 0x7f, m)) // SDWA scalar destination
            } else {
                Some((106, m))
            }
        }
        Enc::VOP3 => {
            if i.name == "v_readlane_b32" {
                Some((i.w[0] & 0xff, 1))
            } else if i.name.starts_with("v_cmpx") {
                Some((126, m))
            } else if i.name.starts_with("v_cmp") {
                Some((i.w[0] & 0xff, m))
            } else if i.name == "v_addc_u32" || i.name == "v_add_co_u32" {
                Some(((i.w[0] >> 8) & 0x7f, m))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn is_wide(name: &str) -> bool {
    name.ends_with("_b64") || name.ends_with("_u64")
}

/// SGPR sources read as values by `i`.
pub(crate) fn sgpr_reads(i: &Inst, out: &mut Vec<u32>) {
    let w = i.w[0];
    let mut push = |r: u32, n: u32| {
        for k in 0..n {
            if r + k < 128 {
                out.push(r + k);
            }
        }
    };
    match i.enc {
        Enc::SOP1 => push(w & 0xff, if is_wide(i.name) { 2 } else { 1 }),
        Enc::SOP2 | Enc::SOPC => {
            if i.name.contains("lsh") && is_wide(i.name) {
                push(w & 0xff, 2);
                push((w >> 8) & 0xff, 1);
            } else {
                let n = if is_wide(i.name) { 2 } else { 1 };
                push(w & 0xff, n);
                push((w >> 8) & 0xff, n);
            }
        }
        Enc::SOPK => push((w >> 16) & 0x7f, 1),
        Enc::VOP1 | Enc::VOP2 | Enc::VOPC => {
            let s0 = w & 0x1ff;
            if s0 < 128 {
                push(s0, 1);
            } else if s0 == 249 {
                // SDWA: the scalar flags live in the extra dword
                let d = i.w[1];
                if (d >> 23) & 1 == 1 {
                    push(d & 0xff, 1);
                }
                if i.enc != Enc::VOP1 && (d >> 31) & 1 == 1 {
                    push((w >> 9) & 0xff, 1);
                }
            }
        }
        Enc::VOP3 | Enc::VOP3P => {
            for k in 0..3 {
                let s = i.vop3_src_raw(k);
                if s < 128 {
                    push(s, 1);
                }
            }
        }
        Enc::SMEM => {
            let (_, _, _, soff) = smem_fields(i);
            if soff < 128 {
                push(soff, 1);
            }
        }
        Enc::MUBUF | Enc::MTBUF => push((i.w[1] >> 24) & 0xff, 1),
        _ => {}
    }
}

fn sym_of_src(st: &State, s: Src, hi: bool) -> Option<u32> {
    match s {
        Src::K(lo, h) => Some(if hi { h } else { lo }),
        Src::S(r) if r < 106 => {
            let r = r as usize + usize::from(hi);
            match st[r] {
                Sym::Const(c) => Some(c),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Try to constant-fold a scalar ALU instruction: returns (lo, hi, dwords).
fn fold_salu(st: &State, i: &Inst) -> Option<([u32; 2], u8)> {
    use super::cpu::Cpu;
    let w = i.w[0];
    let lit = i.lit();
    let (a, b): (Src, Src) = match i.enc {
        Enc::SOP1 => (src9(w & 0xff, lit).ok()?, Src::K(0, 0)),
        Enc::SOP2 => (src9(w & 0xff, lit).ok()?, src9((w >> 8) & 0xff, lit).ok()?),
        Enc::SOPK => {
            let imm = i.simm16() as u16 as i16 as i32 as u32;
            (Src::K(imm, if imm >> 31 != 0 { u32::MAX } else { 0 }), Src::K(0, 0))
        }
        _ => return None,
    };
    let (a, b) = if i.enc == Enc::SOPK && i.name == "s_mulk_i32" || i.name == "s_addk_i32" {
        // dst op imm
        let d = ((w >> 16) & 0x7f) as usize;
        let Sym::Const(old) = st[d] else { return None };
        (Src::K(old, 0), a)
    } else {
        (a, b)
    };
    let a0 = sym_of_src(st, a, false)?;
    let b0 = sym_of_src(st, b, false)?;
    let (a1, b1) = (sym_of_src(st, a, true).unwrap_or(0), sym_of_src(st, b, true).unwrap_or(0));
    let d = ((w >> 16) & 0x7f) as usize;
    let old = [
        match st[d.min(127)] {
            Sym::Const(c) => c,
            _ => 0,
        },
        0,
    ];
    let out = sem::salu(
        &mut Cpu,
        i.name,
        SIn { a: [a0, a1], b: [b0, b1], scc: 0, old, exec: [0, 0] },
    )
    .ok()??;
    if out.exec.is_some() || out.dwords == 0 {
        return None;
    }
    if i.name == "s_cselect_b32" || i.name == "s_cselect_b64" || i.name.contains("addc") || i.name.contains("subb") {
        return None; // depends on SCC
    }
    Some((out.d, out.dwords))
}

fn step(st: &mut State, idx: usize, i: &Inst, wave32: bool) {
    let w = i.w[0];
    if i.enc == Enc::SOP1 && (i.name == "s_mov_b32" || i.name == "s_mov_b64") {
        let d = ((w >> 16) & 0x7f) as usize;
        let s = (w & 0xff) as usize;
        let n = if i.name == "s_mov_b64" { 2 } else { 1 };
        if s < 106 && d + n <= 106 {
            for k in 0..n {
                st[d + k] = st[s + k];
            }
            return;
        }
    }
    if matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK) {
        if let Some(([lo, hi], n)) = fold_salu(st, i) {
            let d = ((w >> 16) & 0x7f) as usize;
            if d + usize::from(n) <= 106 {
                st[d] = Sym::Const(lo);
                if n == 2 {
                    st[d + 1] = Sym::Const(hi);
                }
                return;
            }
        }
    }
    if let Some((first, cnt)) = sgpr_writes(i, wave32) {
        let ld = i.enc == Enc::SMEM;
        for k in 0..cnt {
            let r = (first + k) as usize;
            if r < 128 {
                st[r] = if ld { Sym::Ld(idx as u32, k as u8) } else { Sym::Other };
            }
        }
    }
}

fn sym_origin(st: &State, base: u32, n: u8, ctx: &str, pc: u32) -> Result<Option<(u32, u8)>> {
    // The `n` consecutive SGPRs starting at `base` must be dwords k..k+n of one load.
    let mut first: Option<(u32, u8)> = None;
    for k in 0..n {
        match st[(base + u32::from(k)) as usize] {
            Sym::Ld(id, kk) => match first {
                None => first = Some((id, kk)),
                Some((fid, fk)) => {
                    if fid != id || kk != fk + k {
                        bail!("{ctx} at {pc:#x}: descriptor dwords come from different loads");
                    }
                }
            },
            Sym::Undef => bail!("{ctx} at {pc:#x}: s{} is undefined", base + u32::from(k)),
            other => bail!("{ctx} at {pc:#x}: s{} is {:?}, not a scalar-load dword", base + u32::from(k), other),
        }
    }
    Ok(first)
}

#[derive(Clone, Copy)]
enum Base {
    Region(usize),
}

pub(crate) fn plan(p: &Program, end_pc: u32, user_dwords: u32, wave32: bool) -> Result<Plan> {
    let blocks = build_cfg(p, end_pc);
    let nb = blocks.len();
    let mut init = [Sym::Other; 128];
    for k in 0..user_dwords.min(16) as usize {
        init[k] = Sym::Usr(k as u8);
    }
    let mut state_in: Vec<Option<State>> = vec![None; nb];
    state_in[0] = Some(init);
    let mut work = vec![0usize];
    while let Some(b) = work.pop() {
        let mut st = state_in[b].unwrap();
        for idx in blocks[b].first..=blocks[b].last {
            step(&mut st, idx, &p.ins[idx], wave32);
        }
        for &s in &blocks[b].succ {
            match &mut state_in[s] {
                None => {
                    state_in[s] = Some(st);
                    work.push(s);
                }
                Some(t) => {
                    if join(t, &st) {
                        work.push(s);
                    }
                }
            }
        }
    }
    let mut regions: Vec<Region> = vec![];
    let mut root_of: BTreeMap<u32, usize> = BTreeMap::new();
    let mut child_of: BTreeMap<(usize, u32), usize> = BTreeMap::new();
    // load instruction index -> (region, static byte, dynamic soffset)
    let mut ld_info: BTreeMap<u32, (usize, u32, bool)> = BTreeMap::new();
    let mut resolved = vec![false; p.ins.len()];
    let mut flat_region: BTreeMap<usize, usize> = BTreeMap::new();
    let mut guard = 0;
    let mut changed = true;
    let mut user_numeric: BTreeSet<u32> = BTreeSet::new();
    while changed {
        changed = false;
        guard += 1;
        if guard > 64 {
            bail!("region resolution did not converge");
        }
        for b in 0..nb {
            let Some(mut st) = state_in[b] else { continue };
            for idx in blocks[b].first..=blocks[b].last {
                let i = &p.ins[idx];
                if i.enc == Enc::SMEM && !resolved[idx] {
                    let (sbase, _sd, off, soff) = smem_fields(i);
                    let (dynamic, extra) = match soff {
                        SGPR_NULL | 128 => (false, 0),
                        r if r < 128 => match st[r as usize] {
                            Sym::Const(c) => (false, c),
                            _ => (true, 0),
                        },
                        _ => bail!("scalar load with soffset {soff} at {:#x}", i.pc),
                    };
                    let region = if i.name.starts_with("s_buffer_load_") {
                        // base = V# quad (a descriptor loaded from a region): the buffer contents are a region
                        match sym_origin(&st, sbase, 4, "s_buffer_load", i.pc)? {
                            Some((id, k)) => ld_info.get(&id).map(|&(r, by, _)| {
                                let key = (r, by + 4 * u32::from(k));
                                *child_of.entry(key).or_insert_with(|| {
                                    regions.push(Region { parent: Some(key), user: None, numeric: false, buffer: true });
                                    regions.len() - 1
                                })
                            }),
                            None => None,
                        }
                    } else {
                        match (st[sbase as usize], st[sbase as usize + 1]) {
                            (Sym::Usr(a), Sym::Usr(b2)) if b2 == a + 1 => {
                                let r = *root_of.entry(u32::from(a)).or_insert_with(|| {
                                    regions.push(Region { parent: None, user: Some(u32::from(a)), numeric: false, buffer: false });
                                    regions.len() - 1
                                });
                                Some(r)
                            }
                            (Sym::Ld(a, ka), Sym::Ld(b2, kb)) if a == b2 && kb == ka + 1 => ld_info.get(&a).map(|&(r, by, _)| {
                                let key = (r, by + 4 * u32::from(ka));
                                *child_of.entry(key).or_insert_with(|| {
                                    regions.push(Region { parent: Some(key), user: None, numeric: false, buffer: false });
                                    regions.len() - 1
                                })
                            }),
                            (Sym::Other, _) | (_, Sym::Other) | (Sym::Const(_), _) | (_, Sym::Const(_)) => {
                                bail!("s_load base s{sbase} is not a recovered pointer at {:#x}", i.pc)
                            }
                            _ => None,
                        }
                    };
                    if let Some(r) = region {
                        ld_info.insert(idx as u32, (r, (off as u32).wrapping_add(extra), dynamic));
                        resolved[idx] = true;
                        changed = true;
                    }
                }
                if i.enc == Enc::FLAT && !resolved[idx] {
                    let saddr = ((i.w[1] >> 16) & 0x7f) as usize;
                    ensure_flat(i)?;
                    let region = match (st[saddr], st[saddr + 1]) {
                        (Sym::Usr(a), Sym::Usr(b2)) if b2 == a + 1 => {
                            let r = *root_of.entry(u32::from(a)).or_insert_with(|| {
                                regions.push(Region { parent: None, user: Some(u32::from(a)), numeric: false, buffer: false });
                                regions.len() - 1
                            });
                            Some(r)
                        }
                        (Sym::Ld(a, ka), Sym::Ld(b2, kb)) if a == b2 && kb == ka + 1 => ld_info.get(&a).map(|&(r, by, _)| {
                            let key = (r, by + 4 * u32::from(ka));
                            *child_of.entry(key).or_insert_with(|| {
                                regions.push(Region { parent: Some(key), user: None, numeric: false, buffer: false });
                                regions.len() - 1
                            })
                        }),
                        (Sym::Other, _) | (_, Sym::Other) | (Sym::Const(_), _) | (_, Sym::Const(_)) => {
                            bail!("flat saddr s{saddr} is not a recovered pointer at {:#x}", i.pc)
                        }
                        _ => None,
                    };
                    if let Some(r) = region {
                        flat_region.insert(idx, r);
                        resolved[idx] = true;
                        changed = true;
                    }
                }
                step(&mut st, idx, i, wave32);
            }
        }
    }
    let mut sites = vec![Site::None; p.ins.len()];
    for b in 0..nb {
        let Some(mut st) = state_in[b] else { continue };
        for idx in blocks[b].first..=blocks[b].last {
            let i = &p.ins[idx];
            let origin = |base: u32, n: u8, ctx: &str| -> Result<Origin> {
                match sym_origin(&st, base, n, ctx, i.pc)? {
                    Some((id, k)) => {
                        let (r, by, dy) = *ld_info
                            .get(&id)
                            .ok_or_else(|| anyhow::anyhow!("{ctx} at {:#x}: unresolved producing load", i.pc))?;
                        Ok(Origin { region: r, byte: by + 4 * u32::from(k), dyn_load: dy.then_some(id) })
                    }
                    None => bail!("{ctx} at {:#x}: resource descriptor is not a recovered load", i.pc),
                }
            };
            match i.enc {
                Enc::SMEM => {
                    if let Some(&(r, by, dy)) = ld_info.get(&(idx as u32)) {
                        let (_, _, _, soff) = smem_fields(i);
                        sites[idx] = Site::SLoad { region: r, byte: by, numeric: false, soffset: dy.then_some(soff) };
                    }
                }
                Enc::FLAT => {
                    let region = *flat_region.get(&idx).ok_or_else(|| anyhow::anyhow!("flat access at {:#x}: unresolved base", i.pc))?;
                    sites[idx] = Site::Flat { region };
                }
                Enc::MUBUF | Enc::MTBUF => {
                    sites[idx] = Site::Buf { origin: origin(mubuf_srsrc(i), 4, "buffer rsrc")? };
                }
                Enc::MIMG => {
                    if i.name.contains("bvh") {
                        bail!("BVH intersection is replaced at the producer (ray query), not lowered");
                    }
                    let o = origin(mimg_srsrc(i), 8, "image rsrc").or_else(|_| origin(mimg_srsrc(i), 4, "image rsrc"))?;
                    let samp = if i.name.contains("sample") || i.name.contains("gather") {
                        let sb = mimg_ssamp(i);
                        let mut words = [0u32; 4];
                        let mut all_const = true;
                        for (k, w) in words.iter_mut().enumerate() {
                            match st[sb as usize + k] {
                                Sym::Const(c) => *w = c,
                                _ => all_const = false,
                            }
                        }
                        Some(if all_const { SampSrc::Const(words) } else { SampSrc::Desc(origin(sb, 4, "sampler")?) })
                    } else {
                        None
                    };
                    sites[idx] = Site::Img { origin: o, samp };
                }
                _ => {}
            }
            let mut rd = vec![];
            sgpr_reads(i, &mut rd);
            for r in rd {
                match st[r as usize] {
                    Sym::Ld(id, _) => {
                        if let Site::SLoad { numeric, .. } = &mut sites[id as usize] {
                            *numeric = true;
                        }
                    }
                    Sym::Usr(k) => {
                        user_numeric.insert(u32::from(k));
                    }
                    _ => {}
                }
            }
            step(&mut st, idx, i, wave32);
        }
    }
    for s in &sites {
        match s {
            Site::SLoad { region, numeric: true, .. } | Site::Flat { region } => regions[*region].numeric = true,
            _ => {}
        }
    }
    let _ = Base::Region(0);
    Ok(Plan { blocks, regions, sites, user_numeric: user_numeric.into_iter().collect() })
}

/// Flat accesses the lowering implements: global loads with an SGPR base and a 32-bit VGPR offset.
pub(crate) fn ensure_flat(i: &Inst) -> Result<()> {
    let seg = (i.w[0] >> 14) & 3;
    let saddr = (i.w[1] >> 16) & 0x7f;
    if !matches!(i.name, "flat_load_dword" | "flat_load_dwordx2" | "flat_load_dwordx3" | "flat_load_dwordx4") {
        bail!("{}: only flat/global dword loads are lowered", i.name);
    }
    if seg != 2 || saddr == 0x7f {
        bail!("{}: flat access through a 64-bit console GPU virtual address (segment {seg})", i.name);
    }
    Ok(())
}

pub(crate) fn flat_dwords(name: &str) -> usize {
    match name {
        "flat_load_dwordx2" => 2,
        "flat_load_dwordx3" => 3,
        "flat_load_dwordx4" => 4,
        _ => 1,
    }
}

/// Signed byte offset of a global access (12-bit signed immediate on gfx10).
pub(crate) fn flat_offset(i: &Inst) -> i32 {
    (((i.w[0] & 0xfff) << 20) as i32) >> 20
}
