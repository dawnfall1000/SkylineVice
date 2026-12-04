//! `s_getpc_b64`-relative constant tables: a program builds a V# over bytes of its own code object (after the
//! final `s_endpgm`) and reads them with `s_buffer_load_dword*`. The program bytes are known at transform time,
//! so such a load becomes a lookup in a SPIR-V constant array.
//!
//! Recognised form (menu stage 5-3145, `weathering:CS_Accumulate`, table at code +0x820 = {pi, pi/2, 0, -pi/2}):
//! ```text
//! s_getpc_b64  s[d:d+1]                 ; address of the next instruction
//! s_add_u32    s[d], K, s[d]            ; (immediately following)
//! s_addc_u32   s[d+1], 0, s[d+1]        ; (immediately following)
//! s_mov_b32    s[d+2], NUM_RECORDS      ; constants, anywhere before the use
//! s_mov_b32    s[d+3], WORD3
//! s_buffer_load_dword s[x], s[d:d+3], soffset   ; same basic block, before any other write of s[d..d+3]
//! ```
//! Proof obligations (refused otherwise): the code address pair is read by nothing but the add/addc pair and
//! the recognised loads anywhere in the reachable program; the SCC produced by the add/addc carry is redefined
//! before any read; word 3 is a buffer (TYPE 0) without ADD_TID; the table lies inside the code object; the load
//! is a single dword and NUM_RECORDS is a multiple of 4.
//!
//! Semantics: base = code + pc(getpc) + 4 + K. A GPU virtual address is below 2^48, so the high dword of the
//! pair is the address high part with V# STRIDE = 0 and swizzle off. The scalar buffer load reads the dword at
//! `(imm + soffset) & !3` (SMEM ignores the two low offset bits) and returns 0 when that offset is not below
//! NUM_RECORDS (raw buffer range check, RDNA2 ISA; with NUM_RECORDS % 4 == 0 and a dword-aligned offset this
//! equals "the dword fits"). The emitted SGPR values of the pair are `pc + 4 + K` and 0 (code base 0); they are
//! proven unobserved.
use crate::builder::{op, put, sc};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::regs;
use anyhow::{Result, bail, ensure};
use std::collections::BTreeSet;

pub const KEY: &str = "pcrel";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub getpc: usize,
    pub dst: u32,
    /// Byte offset of the table in the code object.
    pub byte: u32,
    pub num_records: u32,
    pub word3: u32,
    /// Instruction indices of the `s_buffer_load_dword` uses.
    pub sites: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub tables: Vec<Table>,
}

impl Plan {
    pub fn site(&self, idx: usize) -> Option<&Table> {
        self.tables.iter().find(|t| t.sites.contains(&idx))
    }
}

fn konst(i: &Inst, raw: u32) -> Option<u32> {
    match src9(raw, i.lit()).ok()? {
        Src::K(lo, _) => Some(lo),
        _ => None,
    }
}

fn sop2_srcs(i: &Inst) -> (u32, u32) {
    (i.w[0] & 0xff, (i.w[0] >> 8) & 0xff)
}

fn sdst(i: &Inst) -> u32 {
    (i.w[0] >> 16) & 0x7f
}

/// Prove every `s_getpc_b64` of `prog`. `Ok(None)` = the program has none.
pub fn plan(prog: &Program) -> Result<Option<Plan>> {
    let getpcs: Vec<usize> = (0..prog.ins.len()).filter(|&k| prog.ins[k].enc == Enc::SOP1 && prog.ins[k].name == "s_getpc_b64").collect();
    if getpcs.is_empty() {
        return Ok(None);
    }
    let cfg = crate::cfg::build(prog)?;
    let mut tables = vec![];
    for g in getpcs {
        let Some(blk) = cfg.blocks.iter().find(|b| b.first <= g && g <= b.last) else { continue };
        let gi = &prog.ins[g];
        let d = sdst(gi);
        ensure!(d % 2 == 0 && d + 3 < 106, "s_getpc_b64 at {:#x}: destination s{d} is not a usable V# base", gi.pc);
        let (Some(add), Some(addc)) = (prog.ins.get(g + 1), prog.ins.get(g + 2)) else {
            bail!("s_getpc_b64 at {:#x} without the add/addc address pair", gi.pc)
        };
        ensure!(g + 2 <= blk.last, "s_getpc_b64 at {:#x}: address arithmetic crosses a block", gi.pc);
        ensure!(add.enc == Enc::SOP2 && add.name == "s_add_u32" && sdst(add) == d, "s_getpc_b64 at {:#x}: no s_add_u32 s{d} follows", gi.pc);
        let (a0, a1) = sop2_srcs(add);
        let k = match (a0 == d, a1 == d) {
            (false, true) => konst(add, a0),
            (true, false) => konst(add, a1),
            _ => None,
        };
        let Some(k) = k else { bail!("s_getpc_b64 at {:#x}: address offset is not a constant", gi.pc) };
        let (c0, c1) = sop2_srcs(addc);
        ensure!(
            addc.enc == Enc::SOP2 && addc.name == "s_addc_u32" && sdst(addc) == d + 1
                && ((c0 == d + 1 && konst(addc, c1) == Some(0)) || (c1 == d + 1 && konst(addc, c0) == Some(0))),
            "s_getpc_b64 at {:#x}: no s_addc_u32 s{}, 0 carry follows",
            gi.pc,
            d + 1
        );
        let byte = gi.pc.checked_add(4).and_then(|x| x.checked_add(k)).ok_or_else(|| anyhow::anyhow!("table offset overflows"))?;
        // walk the block: constants for d+2/d+3 and the load sites, until the address pair is redefined
        let (mut nr, mut w3): (Option<u32>, Option<u32>) = (None, None);
        // whether d+2 / d+3 were written in this block after the getpc (then only the in-block value counts)
        let (mut t2, mut t3) = (false, false);
        let mut sites = vec![];
        let mut desc: Option<(u32, u32)> = None;
        for idx in g + 3..=blk.last {
            let i = &prog.ins[idx];
            let a = regs::access(i).ok_or_else(|| anyhow::anyhow!("register model does not know {}", i.name))?;
            // s_buffer_load_dword / _dwordx2 / x4 / x8 / x16 (SMEM 0x08..=0x0c; r44 k1 adds the multi-dword forms)
            let is_site = i.enc == Enc::SMEM && (i.w[0] & 0x3f) * 2 == d && (0x08..=0x0c).contains(&((i.w[0] >> 18) & 0xff));
            if is_site {
                // r44 k1: a word not written in this block may come from constant definitions reaching it from
                // earlier blocks (scattering_transmittance_system 5-1206: s91 = 0x10005004 at 0xf0, s90 = 0x7c at 0x164)
                let nr = nr.or_else(|| (!t2).then(|| sole_const_def(prog, &cfg, d + 2, idx)).flatten());
                let w3 = w3.or_else(|| (!t3).then(|| sole_const_def(prog, &cfg, d + 3, idx)).flatten());
                let (Some(nr), Some(w3)) = (nr, w3) else {
                    bail!("pc-relative load at {:#x}: NUM_RECORDS/word 3 are not constants", i.pc)
                };
                ensure!(nr % 4 == 0, "pc-relative V# NUM_RECORDS {nr} is not a dword multiple");
                ensure!(w3 >> 30 == 0 && w3 & (1 << 23) == 0, "pc-relative V# word 3 {w3:#x} is not a plain buffer");
                byte.checked_add(nr).ok_or_else(|| anyhow::anyhow!("table extent overflows"))?;
                ensure!(desc.is_none_or(|x| x == (nr, w3)), "pc-relative loads at {:#x} see two different V#s", i.pc);
                ensure!(((i.w[1] & 0x1f_ffff) as i32) << 11 >> 11 >= 0, "pc-relative load at {:#x} with a negative immediate offset", i.pc);
                desc = Some((nr, w3));
                sites.push(idx);
            } else if a.reads_s(d) || a.reads_s(d + 1) {
                bail!("code address s[{d}:{}] is read by {} at {:#x}", d + 1, i.name, i.pc);
            }
            t2 |= a.writes_s(d + 2);
            t3 |= a.writes_s(d + 3);
            let movk = i.enc == Enc::SOPK && i.name == "s_movk_i32";
            if (movk || (i.enc == Enc::SOP1 && i.name == "s_mov_b32")) && (sdst(i) == d + 2 || sdst(i) == d + 3) {
                // r44 k1: `s_movk_i32` (SIMM16 sign-extended) is a constant definition too (5-1210 0x1a8)
                let v = if movk { Some(i.simm16() as u16 as i16 as i32 as u32) } else { konst(i, i.w[0] & 0xff) };
                if sdst(i) == d + 2 { nr = v } else { w3 = v }
            } else {
                if a.writes_s(d + 2) {
                    nr = None;
                }
                if a.writes_s(d + 3) {
                    w3 = None;
                }
            }
            if a.writes_s(d) || a.writes_s(d + 1) {
                break;
            }
        }
        ensure!(!sites.is_empty(), "s_getpc_b64 at {:#x}: no pc-relative scalar buffer load uses it", gi.pc);
        unobserved(prog, &cfg, g, d, &sites)?;
        let (num_records, word3) = desc.unwrap_or_default();
        // the table bytes themselves are read (and bounds-checked against the code object) at emission
        tables.push(Table { getpc: g, dst: d, byte, num_records, word3, sites });
    }
    Ok(Some(Plan { tables }))
}

/// The constant held by SGPR `r` at instruction `use_idx`, by reaching definitions over the CFG: every definition
/// of `r` that reaches the use is `s_mov_b32 r, K` or `s_movk_i32 r, K` (SIMM16 sign-extended) with the same K, and
/// the entry value of `r` (user data) does not reach it. Any other write of `r` (e.g. scattering_transmittance_system
/// 5-1206 reloads s[88:95] by `s_buffer_load_dwordx8` at 0x924), and any instruction the register model does not
/// know except the VGPR-only `v_movrel*`, counts as an unknown value.
fn sole_const_def(prog: &Program, cfg: &crate::cfg::Cfg, r: u32, use_idx: usize) -> Option<u32> {
    const ENTRY: usize = usize::MAX;
    let def_of = |idx: usize| -> bool {
        let i = &prog.ins[idx];
        match regs::access(i) {
            Some(a) => a.writes_s(r),
            None => !(i.enc == Enc::VOP1 && i.name.starts_with("v_movrel")),
        }
    };
    let value = |idx: usize| -> Option<u32> {
        if idx == ENTRY {
            return None;
        }
        let i = &prog.ins[idx];
        match (i.enc, i.name) {
            (Enc::SOP1, "s_mov_b32") if sdst(i) == r => konst(i, i.w[0] & 0xff),
            (Enc::SOPK, "s_movk_i32") if sdst(i) == r => Some(i.simm16() as u16 as i16 as i32 as u32),
            _ => None,
        }
    };
    let nb = cfg.blocks.len();
    let last_def: Vec<Option<usize>> =
        cfg.blocks.iter().map(|b| (b.first..=b.last).rev().find(|&k| def_of(k))).collect();
    let entry = *cfg.rpo.first()?;
    let mut ins_: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); nb];
    ins_[entry].insert(ENTRY);
    let mut changed = true;
    while changed {
        changed = false;
        for &b in &cfg.rpo {
            let mut inb: BTreeSet<usize> = if b == entry { BTreeSet::from([ENTRY]) } else { BTreeSet::new() };
            for &p in &cfg.blocks[b].pred {
                match last_def[p] {
                    Some(k) => {
                        inb.insert(k);
                    }
                    None => inb.extend(ins_[p].iter().copied()),
                }
            }
            if inb != ins_[b] {
                ins_[b] = inb;
                changed = true;
            }
        }
    }
    let ub = cfg.blocks.iter().position(|b| b.first <= use_idx && use_idx <= b.last)?;
    let reach = match (cfg.blocks[ub].first..use_idx).rev().find(|&k| def_of(k)) {
        Some(k) => BTreeSet::from([k]),
        None => ins_[ub].clone(),
    };
    let mut v = None;
    for d in reach {
        let x = value(d)?;
        if v.is_some_and(|y| y != x) {
            return None;
        }
        v = Some(x);
    }
    v
}

/// Forward "may hold a code-base-dependent value" dataflow over the CFG: the address pair from `g` (kept by its
/// add/addc), and the SCC carry of that pair. Only the add/addc and the recognised `sites` may read them; any
/// other read on any path (loops included) before a definite redefinition refuses.
fn unobserved(prog: &Program, cfg: &crate::cfg::Cfg, g: usize, d: u32, sites: &[usize]) -> Result<()> {
    let pair: u128 = 0b11 << d;
    let nb = cfg.blocks.len();
    let mut state_in: Vec<Option<(u128, bool)>> = vec![None; nb];
    let gb = cfg.blocks.iter().position(|b| b.first <= g && g <= b.last).ok_or_else(|| anyhow::anyhow!("unreachable s_getpc_b64"))?;
    state_in[gb] = Some((0, false));
    let mut work = vec![gb];
    while let Some(b) = work.pop() {
        let (mut s, mut scc) = state_in[b].unwrap_or((0, false));
        for idx in cfg.blocks[b].first..=cfg.blocks[b].last {
            let i = &prog.ins[idx];
            let a = match regs::access(i) {
                Some(a) => a,
                None if s == 0 && !scc => continue,
                // r44 k1: v_movrels/v_movreld/v_movrelsd move VGPRs relative to M0 and touch no other SGPR or SCC
                None if i.enc == Enc::VOP1 && i.name.starts_with("v_movrel") => continue,
                None => bail!("register model does not know {} at {:#x} (code address may be live)", i.name, i.pc),
            };
            let allowed = idx == g + 1 || idx == g + 2 || sites.contains(&idx);
            if !allowed && a.sread & s != 0 {
                bail!("code address s[{d}:{}] is read by {} at {:#x}", d + 1, i.name, i.pc);
            }
            if a.scc_read && scc && idx != g + 2 {
                bail!("SCC of the code-address carry is read by {} at {:#x}", i.name, i.pc);
            }
            s &= !a.swrite;
            if a.scc_write {
                scc = false;
            }
            if idx == g {
                s |= pair;
            } else if idx == g + 1 || idx == g + 2 {
                s |= 1 << (d + (idx - g - 1) as u32);
                scc = true;
            }
        }
        for &n in &cfg.blocks[b].succ {
            let next = match state_in[n] {
                None => Some((s, scc)),
                Some((ps, pscc)) if ps | s != ps || (scc && !pscc) => Some((ps | s, pscc || scc)),
                Some(_) => None,
            };
            if let Some(st) = next {
                state_in[n] = Some(st);
                work.push(n);
            }
        }
    }
    Ok(())
}

/// Instruction indices whose scalar buffer load reads a pc-relative table (pure; for reflection).
pub fn code_sites(prog: &Program) -> BTreeSet<usize> {
    match plan(prog) {
        Ok(Some(p)) => p.tables.iter().flat_map(|t| t.sites.iter().copied()).collect(),
        _ => BTreeSet::new(),
    }
}

fn get_plan(cx: &Ctx<'_>) -> Option<Plan> {
    cx.scratch.get(KEY).and_then(|v| v.downcast_ref::<Plan>()).cloned()
}

pub fn lower_getpc(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
    let Some(t) = get_plan(cx).and_then(|p| p.tables.into_iter().find(|t| t.getpc == idx)) else {
        return Err(cx.unsupported(idx, "s_getpc_b64 whose code address is not a proven constant-table base"));
    };
    let lo = cx.b.ku(i.pc + 4);
    let hi = cx.b.ku(0);
    cx.set_s(t.dst, lo);
    cx.set_s(t.dst + 1, hi);
    Ok(())
}

/// Lower `i` if it is a proven pc-relative table load (`None` = not one; the memory handler lowers it).
pub fn try_lower_site(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Option<Result<()>> {
    let t = get_plan(cx)?.site(idx)?.clone();
    Some(lower_site(cx, idx, i, &t))
}

fn lower_site(cx: &mut Ctx<'_>, idx: usize, i: &Inst, t: &Table) -> Result<()> {
    let n = t.num_records / 4;
    ensure!(n > 0, "empty pc-relative table");
    let words: Option<Vec<u32>> = (0..n).map(|k| cx.code_dword(t.byte + 4 * k)).collect();
    let Some(words) = words else {
        return Err(cx.unsupported(idx, "pc-relative table leaves the code object"));
    };
    let (w0, w1) = (i.w[0], i.w[1]);
    let sdata = (w0 >> 6) & 0x7f;
    let count = 1u32 << (((w0 >> 18) & 0xff) - 0x08);
    ensure!(sdata + count <= 106, "pc-relative load at {:#x} writes past the SGPR file", i.pc);
    let imm = (((w1 & 0x1f_ffff) as i32) << 11 >> 11) as u32;
    let soff = (w1 >> 25) & 0x7f;
    let ty = cx.b.t_u32;
    let arr = cx.b.array(ty, n, None);
    let key = format!("pcrel:table:{}:{}", t.byte, n);
    let elems: Vec<u32> = words.iter().map(|w| cx.b.ku(*w)).collect();
    let var = cx.b.ty_cached(&key, |b, id| {
        let c = b.id();
        let mut ops = vec![arr, c];
        ops.extend(&elems);
        put(&mut b.types, op::CONSTANT_COMPOSITE, &ops);
        let p = b.ptr(sc::PRIVATE, arr);
        put(&mut b.types, op::VARIABLE, &[p, id, sc::PRIVATE, c]);
    });
    let mut off = cx.b.ku(imm);
    if soff != 125 {
        let s = cx.s(soff);
        off = cx.b.bin(op::I_ADD, off, s);
    }
    let mask = cx.b.ku(!3);
    let off = cx.b.bin(op::BITWISE_AND, off, mask);
    let k2 = cx.b.ku(2);
    let word0 = cx.b.bin(op::SHIFT_RIGHT_LOGICAL, off, k2);
    let last = cx.b.ku(n - 1);
    let z = cx.b.ku(0);
    // Dword j of an x2..x16 load reads (offset & !3) + 4j and is range-checked on its own: a dword not wholly below
    // NUM_RECORDS reads 0 (measured for s_buffer_load_dword/_dwordx4 on RDNA2 gfx1036, AnyPS5 docs/dev/debt/
    // shader.md "Scalar buffer descriptors"; gfx1013 not measured). `off < NUM_RECORDS - 4j` avoids the wrap of
    // `off + 4j`; NUM_RECORDS is a dword multiple.
    for j in 0..count {
        let v = if 4 * j < t.num_records {
            let limit = cx.b.ku(t.num_records - 4 * j);
            let inside = cx.b.ucmp(op::U_LESS_THAN, off, limit);
            let kj = cx.b.ku(j);
            let word = cx.b.bin(op::I_ADD, word0, kj);
            let clamped = cx.b.emit(op::SELECT, ty, &[inside, word, last]);
            let p = cx.b.ptr_to(sc::PRIVATE, ty, var, &[clamped]);
            let v = cx.b.load(ty, p);
            cx.b.emit(op::SELECT, ty, &[inside, v, z])
        } else {
            z
        };
        cx.set_s(sdata + j, v);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5-3145 shape: getpc s36, add 0x674, addc, s_load (unrelated), s_and vcc_lo (redefines SCC), movs,
    /// s_buffer_load_dword s56, s[36:39], vcc_lo; end; table.
    fn code() -> Vec<u32> {
        vec![
            0xbea4_1f00,              // 0x00 s_getpc_b64 s[36:37]
            0x8024_24ff, 0x0000_0028, // 0x04 s_add_u32 s36, 0x28, s36
            0x8225_2580,              // 0x0c s_addc_u32 s37, 0, s37
            0x876a_8337,              // 0x10 s_and_b32 vcc_lo, s55, 3
            0xbea6_0390,              // 0x14 s_mov_b32 s38, 16
            0xbea7_03ff, 0x1000_5004, // 0x18 s_mov_b32 s39, 0x10005004
            0xf420_0e12, 0xd400_0000, // 0x20 s_buffer_load_dword s56, s[36:39], vcc_lo
            0xbf81_0000,              // 0x28 s_endpgm
            0x4049_0fdb, 0x3fc9_0fdb, 0, 0xbfc9_0fdb, // 0x2c table (= getpc pc 0 + 4 + 0x28)
        ]
    }

    #[test]
    fn getpc_table_is_proven() {
        let b: Vec<u8> = code().iter().flat_map(|w| w.to_le_bytes()).collect();
        let prog = crate::decode::decode_program_general(&b).unwrap();
        let p = plan(&prog).unwrap().unwrap();
        assert_eq!(p.tables.len(), 1);
        let t = &p.tables[0];
        assert_eq!((t.dst, t.byte, t.num_records, t.word3, t.sites.clone()), (36, 0x2c, 16, 0x1000_5004, vec![6]));
        assert_eq!(code_sites(&prog).into_iter().collect::<Vec<_>>(), vec![6]);
    }

    #[test]
    fn getpc_table_lowers_to_a_constant_array() {
        use crate::{ComputeIn, Stage, StageInput, StageKey};
        let b: Vec<u8> = code().iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut input = StageInput::new(StageKey { family: 5, ordinal: 3145 }, Stage::Compute, &b);
        input.compute = Some(ComputeIn { workgroup: [64, 1, 1], workitem_id_components: 1, ..Default::default() });
        let l = crate::lower(&input, &crate::Options::default()).unwrap();
        assert!(l.descriptors.is_empty(), "a pc-relative table needs no descriptor: {:?}", l.descriptors);
        let rep = crate::harness::spvcheck::check_module(&l.spirv);
        assert!(rep.ok(), "{:?}", rep.errors);
    }

    #[test]
    fn other_reads_of_the_code_address_are_refused() {
        let mut c = code();
        c[4] = 0x876a_8324; // s_and_b32 vcc_lo, s36, 3: reads the fake address
        let b: Vec<u8> = c.iter().flat_map(|w| w.to_le_bytes()).collect();
        let prog = crate::decode::decode_program_general(&b).unwrap();
        assert!(plan(&prog).is_err());
    }

    /// r44 k1 (scattering_transmittance_system 5-1210 shape): V# words set before the getpc (s_mov_b32) and by
    /// s_movk_i32, an x4 load.
    fn code_x4() -> Vec<u32> {
        vec![
            0xbea7_03ff, 0x1000_5004, // 0x00 s_mov_b32 s39, 0x10005004 (before the getpc)
            0xbea4_1f00,              // 0x08 s_getpc_b64 s[36:37]
            0x8024_24ff, 0x0000_0020, // 0x0c s_add_u32 s36, 0x20, s36
            0x8225_2580,              // 0x14 s_addc_u32 s37, 0, s37
            0xb026_0010,              // 0x18 s_movk_i32 s38, 0x10
            0x876a_8337,              // 0x1c s_and_b32 vcc_lo, s55, 3
            0xf428_0e12, 0xd400_0000, // 0x20 s_buffer_load_dwordx4 s[56:59], s[36:39], vcc_lo
            0xbf81_0000,              // 0x28 s_endpgm
            0x4049_0fdb, 0x3fc9_0fdb, 0, 0xbfc9_0fdb, // 0x2c table (= 0x08 + 4 + 0x20)
        ]
    }

    #[test]
    fn x4_table_with_reaching_constant_words_is_proven() {
        let b: Vec<u8> = code_x4().iter().flat_map(|w| w.to_le_bytes()).collect();
        let prog = crate::decode::decode_program_general(&b).unwrap();
        let p = plan(&prog).unwrap().unwrap();
        let t = &p.tables[0];
        assert_eq!((t.dst, t.byte, t.num_records, t.word3), (36, 0x2c, 16, 0x1000_5004));
    }

    #[test]
    fn a_second_reaching_definition_is_refused() {
        let mut c = code_x4();
        // 0x1c: s_mov_b32 s39, s55 instead of the vcc_lo mask: a second, unknown definition of word 3
        c[6] = 0xbea7_0337;
        let b: Vec<u8> = c.iter().flat_map(|w| w.to_le_bytes()).collect();
        let prog = crate::decode::decode_program_general(&b).unwrap();
        assert!(plan(&prog).is_err());
    }
}
