//! Scalar spill banks: `v_writelane_b32 vB, sX, K` / `v_readlane_b32 sY, vB, K` with a constant lane `K` and
//! a scalar value are the compiler's SGPR spill to VGPR lanes. Like SALU, both ignore EXEC and move one scalar,
//! so under the 32-lane subgroup model (and every other wave model) slot `(B, K)` is exactly a private scalar
//! (an extra SGPR of the invocation), independent of the title's wave partition.
//!
//! The bank register can also carry ordinary per-lane values in other live ranges (the register allocator
//! reuses it), so the proof is a forward dataflow over the CFG per bank:
//! * each slot tracks which definitions may reach it: entry value, a spill write, or an ordinary vector write
//!   (which may overwrite lane `K` while it is active). A spill read is exact only when every reaching
//!   definition is a spill write to that slot.
//! * the vector view tracks whether an active lane may hold a spill value: a spill write taints it, a full
//!   ordinary write cleans the active lanes, an EXEC write that is not a pure narrowing re-taints (lanes that
//!   were inactive at the cleaning write may still hold spills). An ordinary read must not see a taint, and
//!   a cross-lane read is refused unless a block-local rewrite and same-epoch uniformity prove a plain
//!   readfirstlane is equivalent to an ordinary active-lane read.
//!
//! Anything the model does not know (unknown register access, indexed VGPR moves) refuses every bank.
#[path = "spill_relative.rs"]
mod relative;

use crate::cfg::Cfg;
use crate::decode::{Enc, Inst, Program};
use crate::regs;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const KEY: &str = "wave.spill";

/// Wave32 relative read index -> proven capture of the pending EXEC mask.
pub(crate) fn relative_preheaders(prog: &Program, cfg: &Cfg) -> BTreeMap<usize, usize> {
    relative::preheaders(prog, cfg)
}

/// Proven spill instructions of one program.
#[derive(Clone, Debug, Default)]
pub(crate) struct SpillPlan {
    /// Instruction index -> (bank VGPR, slot).
    pub ops: BTreeMap<usize, (u32, u32)>,
    pub banks: BTreeSet<u32>,
    /// Candidate banks that were not proven: bank -> (instruction index, exact reason).
    pub refused: BTreeMap<u32, (usize, String)>,
}

/// `(bank, slot)` of a constant-lane scalar spill form, `None` for any other lane exchange.
pub(crate) fn spill_form(i: &Inst, wave32: bool) -> Option<(u32, u32)> {
    super::projection::spill_slot(i, wave32)
}

fn wide(n: &str) -> bool {
    n.ends_with("_b64") || n.ends_with("_u64") || n.ends_with("_i64") || n.ends_with("_f64") || n.starts_with("v_mad_u64") || n.starts_with("v_mad_i64")
}

/// VGPR runs `(first, count)` the instruction may write (over-approximation). `None` = unknown (may touch any
/// VGPR, e.g. M0-indexed moves).
pub(crate) fn vgpr_writes(i: &Inst) -> Option<Vec<(u32, u32)>> {
    let n = i.name;
    let (w0, w1) = (i.w[0], i.w[1]);
    // `v_movrels_b32` is source-relative only: it writes exactly its fixed VOP1 destination (its relative
    // *reads* are modelled by `regs::access`). The other relative forms may write any VGPR.
    if n == "v_movrels_b32" && i.enc == Enc::VOP1 && i.nw == 1 {
        return Some(vec![((w0 >> 17) & 0xff, 1)]);
    }
    if n.starts_with("v_movrel") || n.starts_with("v_swaprel") {
        return None;
    }
    let count = if wide(n) { 2 } else { 1 };
    Some(match i.enc {
        Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SOPP | Enc::SMEM | Enc::EXP | Enc::VOPC => vec![],
        Enc::VOP1 | Enc::VOP2 => {
            if n == "v_readfirstlane_b32" {
                vec![]
            } else {
                vec![((w0 >> 17) & 0xff, count)]
            }
        }
        Enc::VOP3 => {
            if i.op < 0x100 || matches!(n, "v_readlane_b32" | "v_readfirstlane_b32") {
                vec![]
            } else {
                vec![(w0 & 0xff, count)]
            }
        }
        Enc::VOP3P => vec![(w0 & 0xff, 1)],
        Enc::VINTRP => vec![((w0 >> 18) & 0xff, 1)],
        Enc::MIMG => {
            use crate::mem::model::{MemEnc, MemInst};
            let vdata = (w1 >> 8) & 0xff;
            let returns = match MemInst::decode(MemEnc::Mimg, &i.w[..usize::from(i.nw).min(5)]) {
                Ok(MemInst::Image(img)) => {
                    let store = n.starts_with("image_store");
                    let atomic_no_ret = n.starts_with("image_atomic") && (w0 >> 13) & 1 == 0;
                    (!store && !atomic_no_ret).then(|| img.result_dwords().max(1))
                }
                _ => Some(5),
            };
            returns.map_or(vec![], |c| vec![(vdata, c)])
        }
        Enc::MUBUF | Enc::MTBUF => {
            let glc = (w0 >> 14) & 1 == 1;
            let ret = n.contains("load") || (n.contains("atomic") && glc);
            // r43 j2: the element count of the mnemonic (plus the TFE status dword) bounds the written run; the
            // flat 5 made a buffer_load_dword into v3 "define" v6 (ps_light_proxy 0x98 before the 0xa0 read).
            let lds = i.enc == Enc::MUBUF && (w0 >> 16) & 1 == 1;
            let tfe = (w1 >> 23) & 1;
            let cnt = if n.contains("cmpswap") { 2 } else { mubuf_elems(n) };
            if ret && !lds { vec![((w1 >> 8) & 0xff, cnt + tfe)] } else { vec![] }
        }
        Enc::DS => {
            let ret = ["read", "load", "_rtn", "swizzle", "permute", "append", "consume", "ordered_count"].iter().any(|p| n.contains(p));
            // PS6192 42B0..42C0 restores v0, v3 and v1 separately. The
            // scalar conversion in v2 at 42AC still reaches the multiply.
            if ret { vec![(w1 >> 24, load_dwords(i).unwrap_or(4))] } else { vec![] }
        }
        Enc::FLAT => {
            let glc = (w0 >> 16) & 1 == 1;
            let ret = n.contains("load") || (n.contains("atomic") && glc);
            // PS6186 0x5dc writes v38:39. A four-register bound also kills
            // v40's spill slot 29 before the read at 0x2998.
            let width = match n {
                "flat_load_dword" | "flat_load_dwordx2" | "flat_load_dwordx3" | "flat_load_dwordx4" => load_dwords(i).unwrap_or(4),
                _ => 4,
            };
            if ret { vec![(w1 >> 24, width)] } else { vec![] }
        }
    })
}

/// Result dwords of a MUBUF/MTBUF load or returning atomic by mnemonic (over-approximation: unknown = 4).
fn mubuf_elems(n: &str) -> u32 {
    for (suf, c) in [("_xyzw", 4), ("_xyz", 3), ("_xy", 2), ("_x", 1), ("dwordx4", 4), ("dwordx3", 3), ("dwordx2", 2), ("dword", 1), ("_x2", 2)] {
        if n.ends_with(suf) {
            return c;
        }
    }
    if n.contains("byte") || n.contains("short") || n.starts_with("buffer_atomic") {
        return 1;
    }
    4
}

fn covers(runs: &[(u32, u32)], r: u32) -> bool {
    runs.iter().any(|&(f, c)| (f..f.saturating_add(c)).contains(&r))
}

/// Whether `i` reads other lanes of `bank` (the cross-lane source operand, not a lane-local destination merge).
fn cross_source(i: &Inst, bank: u32) -> bool {
    let width = if wide(i.name) { 2 } else { 1 };
    if let Some((tag, w1)) = i.dpp_sdwa() {
        if tag != 249 {
            return (w1 & 0xff..(w1 & 0xff) + width).contains(&bank);
        }
    }
    match i.name {
        "v_readlane_b32" | "v_permlane16_b32" | "v_permlanex16_b32" => i.enc == Enc::VOP3 && i.vop3_src_raw(0) == 256 + bank,
        "v_readfirstlane_b32" => match i.enc {
            Enc::VOP1 => i.w[0] & 0x1ff == 256 + bank,
            _ => i.vop3_src_raw(0) == 256 + bank,
        },
        "ds_swizzle_b32" | "ds_permute_b32" | "ds_bpermute_b32" => (i.w[1] >> 8) & 0xff == bank,
        _ => false,
    }
}

/// DPP16 with all rows and banks enabled and `bound_ctrl`: every active lane is written (an invalid source lane
/// yields 0), so the destination is a full definition rather than a merge.
fn dpp_full_write(i: &Inst) -> bool {
    matches!(i.dpp_sdwa(), Some((250, w1)) if w1 >> 24 == 0xff && (w1 >> 19) & 1 == 1)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ExecEffect {
    None,
    /// New EXEC is a subset of the old one.
    Narrow,
    /// Anything else that writes EXEC (lanes may become active).
    Widen,
}

const EXEC: u32 = 126;

pub(crate) fn exec_effect(i: &Inst) -> ExecEffect {
    let Some(a) = regs::access(i) else {
        // VINTRP/indexed moves never write SGPRs; anything else unknown is treated as a widening
        return if i.enc == Enc::VINTRP || i.name.starts_with("v_movrel") { ExecEffect::None } else { ExecEffect::Widen };
    };
    if !(a.writes_s(EXEC) || a.writes_s(EXEC + 1)) {
        return ExecEffect::None;
    }
    let n = i.name;
    if n.starts_with("v_cmpx") {
        return ExecEffect::Narrow; // EXEC := cmp & EXEC
    }
    if i.enc == Enc::SOP1 {
        // SAVED = EXEC; EXEC := S0 & EXEC  /  ~S0 & EXEC
        if matches!(
            n,
            "s_and_saveexec_b64" | "s_and_saveexec_b32" | "s_andn1_saveexec_b64" | "s_andn1_saveexec_b32" | "s_andn1_wrexec_b64" | "s_andn1_wrexec_b32"
        ) {
            return ExecEffect::Narrow;
        }
        if matches!(n, "s_mov_b64" | "s_mov_b32") && i.sdst7() == EXEC && i.w[0] & 0xff == EXEC {
            return ExecEffect::Narrow; // identity
        }
        return ExecEffect::Widen;
    }
    if i.enc == Enc::SOP2 && i.sdst7() == EXEC {
        let (s0, s1) = (i.w[0] & 0xff, (i.w[0] >> 8) & 0xff);
        if matches!(n, "s_and_b64" | "s_and_b32") && (s0 == EXEC || s1 == EXEC) {
            return ExecEffect::Narrow;
        }
        if matches!(n, "s_andn2_b64" | "s_andn2_b32") && s0 == EXEC {
            return ExecEffect::Narrow; // EXEC & ~S1
        }
    }
    ExecEffect::Widen
}

const E: u8 = 1; // entry value
const W: u8 = 2; // spill write of this slot
const O: u8 = 4; // ordinary vector write (may reach the slot's lane)

const CLEAN: u8 = 0;
const ACTIVE_CLEAN: u8 = 1;
const TAINT: u8 = 2;

#[derive(Clone, PartialEq, Eq)]
struct State {
    slots: [u8; 64],
    vec: u8,
}

impl State {
    fn join(&mut self, o: &State) -> bool {
        let before = self.clone();
        for k in 0..64 {
            self.slots[k] |= o.slots[k];
        }
        self.vec = self.vec.max(o.vec);
        *self != before
    }
}

enum Step {
    SpillWrite(u32),
    SpillRead(u32),
    Other { reads: bool, full_write: bool, may_write: bool, exec: ExecEffect, cross: bool },
}

fn classify(i: &Inst, bank: u32, plan_ops: &BTreeMap<usize, (u32, u32)>, idx: usize) -> Result<Step, String> {
    if let Some(&(b, slot)) = plan_ops.get(&idx) {
        if b == bank {
            return Ok(if i.name == "v_writelane_b32" { Step::SpillWrite(slot) } else { Step::SpillRead(slot) });
        }
    }
    let writes = vgpr_writes(i).ok_or_else(|| format!("{} may write any VGPR", i.name))?;
    let may_write = covers(&writes, bank);
    let (reads, full_write) = match i.enc {
        Enc::MIMG => image_access(i, bank)?,
        Enc::DS | Enc::FLAT => {
            let a = regs::access(i).ok_or_else(|| format!("register model does not know {}", i.name))?;
            let full = load_dwords(i).is_some_and(|c| (i.w[1] >> 24..(i.w[1] >> 24) + c).contains(&bank));
            (a.reads_v(bank), full)
        }
        Enc::VOP1 | Enc::VOP2 if dpp_full_write(i) => {
            let width = if wide(i.name) { 2 } else { 1 };
            let run = |f: u32| (f..f + width).contains(&bank);
            let src = run(i.w[1] & 0xff) || (i.enc == Enc::VOP2 && run((i.w[0] >> 9) & 0xff));
            (src, may_write)
        }
        _ => match regs::access(i) {
            Some(a) => (a.reads_v(bank), a.writes_v(bank)),
            None if i.enc == Enc::VINTRP => (i.w[0] & 0xff == bank || may_write, false),
            None => return Err(format!("register model does not know {}", i.name)),
        },
    };
    // A LOD derivative reads other lanes even when the query's local lane is clean. The ordinary spill proof
    // only establishes clean values for EXEC-active lanes, not for the neighboring lanes used by the footprint.
    let cross = cross_source(i, bank) || (i.name == "image_get_lod" && reads);
    Ok(Step::Other { reads, full_write, may_write, exec: exec_effect(i), cross })
}

/// Exact result dwords of a DS/FLAT load (every active lane fully written), `None` when partial or unknown.
fn load_dwords(i: &Inst) -> Option<u32> {
    let n = i.name;
    if n.contains("d16") || !(n.contains("read") || n.contains("load")) || n.contains("_rtn") {
        return None;
    }
    let table: &[(&str, u32)] = &[
        ("read2st64_b64", 4),
        ("read2_b64", 4),
        ("read2st64_b32", 2),
        ("read2_b32", 2),
        ("_b128", 4),
        ("_b96", 3),
        ("_b64", 2),
        ("_b32", 1),
        ("_u8", 1),
        ("_i8", 1),
        ("_u16", 1),
        ("_i16", 1),
        ("dwordx4", 4),
        ("dwordx3", 3),
        ("dwordx2", 2),
        ("dword", 1),
        ("ubyte", 1),
        ("sbyte", 1),
        ("ushort", 1),
        ("sshort", 1),
    ];
    table.iter().find(|(s, _)| n.ends_with(s)).map(|&(_, c)| c)
}

/// (reads, fully writes) of `bank` by an image instruction, from its exact address layout.
fn image_access(i: &Inst, bank: u32) -> Result<(bool, bool), String> {
    use crate::mem::model::{ImageKind, MemEnc, MemInst};
    let Ok(MemInst::Image(img)) = MemInst::decode(MemEnc::Mimg, &i.w[..usize::from(i.nw).min(5)]) else {
        return Err(format!("image instruction {} does not decode", i.name));
    };
    let addr: Vec<u32> = match img.addr_layout() {
        Ok(l) => (0..l.len()).map(|k| img.addr_vgpr(k)).collect(),
        Err(_) => (img.vaddr0..img.vaddr0 + 13).collect(),
    };
    let data = img.data_dwords();
    let store_like = matches!(img.kind, ImageKind::Store { .. } | ImageKind::Atomic(_));
    let partial = img.d16 || img.tfe || img.lwe;
    let reads = addr.contains(&bank)
        || (store_like && (img.vdata..img.vdata + data).contains(&bank))
        || (partial && (img.vdata..img.vdata + img.result_dwords()).contains(&bank));
    let returns = !matches!(img.kind, ImageKind::Store { .. }) && !(matches!(img.kind, ImageKind::Atomic(_)) && !img.cache.glc);
    let full = returns && !partial && (img.vdata..img.vdata + img.result_dwords()).contains(&bank);
    Ok((reads, full))
}

fn transfer(s: &mut State, step: &Step) {
    match *step {
        Step::SpillWrite(k) => {
            s.slots[k as usize] = W;
            s.vec = TAINT;
        }
        Step::SpillRead(_) => {}
        Step::Other { full_write, may_write, exec, .. } => {
            if may_write {
                for slot in s.slots.iter_mut() {
                    *slot |= O;
                }
                if full_write && s.vec == TAINT {
                    s.vec = ACTIVE_CLEAN;
                }
            }
            if exec == ExecEffect::Widen && s.vec == ACTIVE_CLEAN {
                s.vec = TAINT;
            }
        }
    }
}

/// Ordinary access of `bank` by `i` for the lane-set proof in `exec::plan` (r38-e1): (reads, fully writes every
/// enabled lane, may write, reads other lanes). `None` for a constant-lane spill form of the bank.
pub(crate) fn bank_access(i: &Inst, bank: u32) -> Result<Option<(bool, bool, bool, bool)>, String> {
    if spill_form(i, false).is_some_and(|(b, _)| b == bank) {
        return Ok(None);
    }
    match classify(i, bank, &BTreeMap::new(), usize::MAX)? {
        Step::Other { reads, full_write, may_write, cross, .. } => Ok(Some((reads, full_write, may_write, cross))),
        _ => Ok(None),
    }
}

fn check(s: &State, step: &Step, lane_covered: bool) -> Result<(), String> {
    match *step {
        Step::SpillRead(k) => {
            let d = s.slots[k as usize];
            if d != W {
                let what = if d & E != 0 { "its entry value" } else { "an ordinary vector write" };
                return Err(format!("spill slot {k} may still hold {what} (no dominating spill write on every path)"));
            }
            Ok(())
        }
        Step::Other { reads, cross, .. } => {
            // PS6122 exchanges v98 at 2608 before the first spill at 42E8.
            // CLEAN means no path (including loop back edges) has written
            // a spill lane. ACTIVE_CLEAN is insufficient for a neighbour.
            if cross && s.vec != CLEAN {
                return Err("bank is read across lanes by an ordinary instruction".into());
            }
            // `lane_covered`: the EXEC lane-set proof (`exec::plan`) showed every lane enabled at each ordinary
            // read was fully rewritten by an ordinary write since the last spill write
            if reads && s.vec == TAINT && !lane_covered {
                return Err("ordinary read of the bank may observe a spill lane".into());
            }
            Ok(())
        }
        Step::SpillWrite(_) => Ok(()),
    }
}

fn prove_bank(prog: &Program, cfg: &Cfg, bank: u32, ops: &BTreeMap<usize, (u32, u32)>, lane_covered: bool, relative_sources: &relative::Sources) -> Result<(), (usize, String)> {
    let nb = cfg.blocks.len();
    let mut steps: Vec<Vec<(usize, Step)>> = Vec::with_capacity(nb);
    for b in &cfg.blocks {
        let mut v = vec![];
        let mut rewritten = false;
        for idx in b.first..=b.last {
            let i = &prog.ins[idx];
            let mut step = classify(i, bank, ops, idx).map_err(|e| (idx, e))?;
            if let (Step::Other { reads, .. }, Some(sources)) = (&mut step, relative_sources.get(&idx)) {
                *reads = sources.contains(&bank);
            }
            // PS6184: after restoring EXEC at 4F58, v_mul_f32 at 4F78 redefines v15 for all
            // active lanes before 4F94 reads the first one. Keep the ordinary taint check and
            // the EXEC planner's independent first-lane obligations. Never carry this witness
            // across a block boundary or even a narrowing of EXEC.
            match &mut step {
                Step::SpillWrite(_) => rewritten = false,
                Step::SpillRead(_) => {}
                Step::Other { cross, full_write, may_write, exec, .. } => {
                    if *cross && rewritten && i.enc == Enc::VOP1 && i.nw == 1 && i.name == "v_readfirstlane_b32"
                        && i.w[0] & 0x1ff == 256 + bank && super::uniform::prove_same_epoch(prog, idx).is_ok()
                    {
                        *cross = false;
                    }
                    if *exec != ExecEffect::None {
                        rewritten = false;
                    } else if *may_write {
                        rewritten = *full_write;
                    }
                }
            }
            v.push((idx, step));
        }
        steps.push(v);
    }
    let entry = cfg.rpo.first().copied().unwrap_or(0);
    let mut inn: Vec<Option<State>> = vec![None; nb];
    inn[entry] = Some(State { slots: [E; 64], vec: CLEAN });
    let mut changed = true;
    let mut rounds = 0;
    while changed {
        changed = false;
        rounds += 1;
        if rounds > 4 * nb + 16 {
            return Err((cfg.blocks[entry].first, "spill dataflow did not converge".into()));
        }
        for &b in &cfg.rpo {
            let Some(mut s) = inn[b].clone() else { continue };
            for (_, st) in &steps[b] {
                transfer(&mut s, st);
            }
            for &succ in &cfg.blocks[b].succ {
                match &mut inn[succ] {
                    Some(t) => changed |= t.join(&s),
                    slot @ None => {
                        *slot = Some(s.clone());
                        changed = true;
                    }
                }
            }
        }
    }
    for &b in &cfg.rpo {
        let Some(mut s) = inn[b].clone() else { continue };
        for (idx, st) in &steps[b] {
            check(&s, st, lane_covered).map_err(|e| (*idx, e))?;
            transfer(&mut s, st);
        }
    }
    Ok(())
}

/// Prove the spill banks of `prog`. Pure and deterministic.
pub(crate) fn prove(prog: &Program, cfg: &Cfg, wave32: bool) -> SpillPlan {
    prove_with(prog, cfg, wave32, &BTreeSet::new())
}

/// As `prove`; banks in `lane_covered` have their ordinary reads proven by the EXEC lane-set algebra of
/// `exec::plan` (every lane enabled at a read was ordinarily rewritten since the last spill write).
pub(crate) fn prove_with(prog: &Program, cfg: &Cfg, wave32: bool, lane_covered: &BTreeSet<u32>) -> SpillPlan {
    let mut plan = SpillPlan::default();
    let reachable: BTreeSet<usize> = cfg.blocks.iter().flat_map(|b| b.first..=b.last).collect();
    let mut candidates: BTreeMap<u32, BTreeMap<usize, (u32, u32)>> = BTreeMap::new();
    let mut spoiled: BTreeMap<u32, (usize, String)> = BTreeMap::new();
    for &idx in &reachable {
        let i = &prog.ins[idx];
        if !super::projection::exchange(i) {
            continue;
        }
        let bank = if i.name == "v_writelane_b32" { i.w[0] & 0xff } else { i.vop3_src_raw(0).wrapping_sub(256) };
        match spill_form(i, wave32) {
            Some((b, slot)) => {
                candidates.entry(b).or_default().insert(idx, (b, slot));
            }
            None if bank < 256 => {
                spoiled.entry(bank).or_insert((idx, format!("{} is not a constant-lane scalar spill form", i.name)));
            }
            None => {}
        }
    }
    let relative_sources = if candidates.is_empty() { relative::Sources::new() } else { relative::prove(prog, cfg, wave32) };
    for (bank, ops) in candidates {
        if let Some(r) = spoiled.get(&bank) {
            plan.refused.insert(bank, r.clone());
            continue;
        }
        match prove_bank(prog, cfg, bank, &ops, lane_covered.contains(&bank), &relative_sources) {
            Ok(()) => {
                plan.banks.insert(bank);
                plan.ops.extend(ops);
            }
            Err(r) => {
                plan.refused.insert(bank, r);
            }
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    const WRITE_V48_L32_S1: [u32; 2] = [0xd761_0030, 0x0001_4001]; // v_writelane_b32 v48, s1, 32
    const READ_S2_V48_L32: [u32; 2] = [0xd760_0002, 0x0001_4130]; // v_readlane_b32 s2, v48, 32
    const END: u32 = 0xbf81_0000;

    fn plan(words: &[u32]) -> SpillPlan {
        let p = prog(words);
        let cfg = crate::cfg::build(&p).unwrap();
        prove(&p, &cfg, false)
    }

    #[test]
    fn straight_spill_is_a_private_scalar() {
        let pl = plan(&[WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], READ_S2_V48_L32[0], READ_S2_V48_L32[1], END]);
        assert!(pl.banks.contains(&48) && pl.ops.len() == 2, "{:?}", pl.refused);
    }

    #[test]
    fn flat_dword_loads_write_only_the_decoded_destination_run() {
        for (opcode, width) in [(0xdc30_8010, 1), (0xdc34_8010, 2), (0xdc3c_8010, 3), (0xdc38_8010, 4)] {
            let p = prog(&[opcode, 0x266a_0000, END]);
            assert_eq!(vgpr_writes(&p.ins[0]), Some(vec![(38, width)]));
        }
        let mut p = prog(&[0xdc34_8010, 0x266a_0000, END]);
        let i = &mut p.ins[0];
        i.name = "flat_load_unknown";
        assert_eq!(vgpr_writes(i), Some(vec![(38, 4)]));
        i.name = "flat_atomic_add";
        assert_eq!(vgpr_writes(i), Some(vec![]));
        i.w[0] |= 1 << 16;
        assert_eq!(vgpr_writes(i), Some(vec![(38, 4)]));
    }

    #[test]
    fn flat_load_pair_preserves_adjacent_spill_but_refuses_overlap() {
        // PS6186 0x5dc and the same instruction shifted one register into v40.
        let v40 = |dst| plan(&[0xd761_0028, 0x0001_3a01, 0xdc34_8010, dst, 0xd760_0002, 0x0001_3b28, END]);
        let p = v40(0x266a_0000);
        assert_eq!(p.ops.get(&0), Some(&(40, 29)), "{:?}", p.refused);
        assert_eq!(p.ops.get(&2), Some(&(40, 29)));
        let overlap = v40(0x276a_0000);
        assert!(overlap.refused[&40].1.contains("ordinary vector write"));

        let v48 = |dst| plan(&[
            WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], 0xdc34_8010, dst, READ_S2_V48_L32[0], READ_S2_V48_L32[1], END,
        ]);
        let p = v48(0x2e6a_0000);
        assert!(p.banks.contains(&48) && p.ops.len() == 2, "{:?}", p.refused);
        assert!(v48(0x2f6a_0000).refused[&48].1.contains("ordinary vector write"));
    }

    /// r63-desc: `v_movrels_b32` writes only its fixed destination; its relative source window
    /// (`regs::access`: v0 and base..v255) is an ordinary read of every bank inside it.
    #[test]
    fn source_relative_move_writes_one_vgpr_and_reads_its_window() {
        const MOVRELS_V15_V4: u32 = 0x7e1e_8704; // v_movrels_b32 v15, v4
        const MOVRELS_V15_V60: u32 = 0x7e1e_873c; // v_movrels_b32 v15, v60
        assert_eq!(vgpr_writes(&prog(&[MOVRELS_V15_V4, END]).ins[0]), Some(vec![(15, 1)]));
        // bank v48 is inside the window v4..v255 while it holds a spill lane: refused for the read, not
        // for an unknown write
        let pl = plan(&[WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], MOVRELS_V15_V4, READ_S2_V48_L32[0], READ_S2_V48_L32[1], END]);
        let (_, why) = pl.refused.get(&48).expect("bank in the relative window");
        assert!(why.contains("ordinary read of the bank may observe a spill lane"), "{why}");
        // bank v48 below the window base v60 is untouched by the move
        let pl = plan(&[WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], MOVRELS_V15_V60, READ_S2_V48_L32[0], READ_S2_V48_L32[1], END]);
        assert!(pl.banks.contains(&48), "{:?}", pl.refused);
    }

    #[test]
    fn read_before_write_is_refused() {
        let pl = plan(&[READ_S2_V48_L32[0], READ_S2_V48_L32[1], WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], END]);
        assert!(pl.banks.is_empty() && pl.refused.contains_key(&48));
    }

    #[test]
    fn ordinary_reuse_after_full_definition_is_allowed_but_read_of_spill_is_not() {
        // spill, reload, then v_mov_b32 v48, 0 and v_mov_b32 v0, v48 (ordinary live range)
        let pl = plan(&[
            WRITE_V48_L32_S1[0],
            WRITE_V48_L32_S1[1],
            READ_S2_V48_L32[0],
            READ_S2_V48_L32[1],
            0x7e60_0280, // v_mov_b32 v48, 0
            0x7e00_0330, // v_mov_b32 v0, v48
            END,
        ]);
        assert!(pl.banks.contains(&48), "{:?}", pl.refused);
        // reading v48 as a vector right after the spill write observes a spill lane
        let pl = plan(&[WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], 0x7e00_0330, END]);
        assert!(pl.banks.is_empty());
        // an ordinary write between spill write and reload may clobber the slot
        let pl = plan(&[WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], 0x7e60_0280, READ_S2_V48_L32[0], READ_S2_V48_L32[1], END]);
        assert!(pl.banks.is_empty());
    }

    #[test]
    fn addtid_does_not_clobber_adjacent_scalar_conversion() {
        let p = prog(&[
            0x7e04_020b, // v2 = s11
            0xdac4_0600, 0x0000_0000, // ds_read_addtid_b32 v0
            0xdac4_0680, 0x0300_0000, // v3
            0xdac4_0700, 0x0100_0000, // v1
            0x1000_04ff, 0x3b80_8081, // v0 = literal * v2
            0x7e00_0500, END,
        ]);
        for (i, dst) in p.ins[1..4].iter().zip([0, 3, 1]) {
            assert_eq!(vgpr_writes(i), Some(vec![(dst, 1)]));
        }
        assert!(super::super::uniform::prove_same_epoch(&p, 5).is_ok());
        let mut alias = p;
        alias.ins[3].w[1] = 0x0200_0000;
        assert!(super::super::uniform::prove_same_epoch(&alias, 5).is_err());
    }

    #[test]
    fn firstlane_after_same_epoch_uniform_bank_rewrite() {
        let pl = plan(&[
            WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], READ_S2_V48_L32[0], READ_S2_V48_L32[1],
            0xbefe_0404, // s_mov_b64 exec, s[4:5]
            0x7e0c_0c09, // v_cvt_f32_u32 v6, s9
            0x1060_0cff, 0x4f7f_fffe, // v_mul_f32 v48, 0x4f7ffffe, v6
            0xbf80_0000, // s_nop
            0x7e0e_0530, // v_readfirstlane_b32 s7, v48
            END,
        ]);
        assert!(pl.banks.contains(&48) && pl.ops.len() == 2, "{:?}", pl.refused);
    }

    #[test]
    fn cross_read_must_precede_all_spill_paths() {
        let mut words = vec![0x7e0e_0530]; // readfirstlane s7, v48
        words.extend(WRITE_V48_L32_S1);
        words.push(END);
        assert!(plan(&words).banks.contains(&48));
        // A later trip through the same instruction can observe the spill.
        words.insert(3, 0xbf85_fffc);
        assert!(plan(&words).refused[&48].1.contains("across lanes"));
    }

    #[test]
    fn firstlane_refuses_stale_or_nonuniform_bank_values() {
        const REWRITE: u32 = 0x7e60_0280; // v_mov_b32 v48, 0
        let cases: &[&[u32]] = &[
            &[],
            &[0x7e60_0300], // v_mov_b32 v48, v0 (lane input)
            &[REWRITE, 0x87fe_7e6a], // narrow EXEC
            &[REWRITE, 0xbefe_0404], // restore EXEC
            &[REWRITE, 0xbf82_0000], // next basic block
            &[REWRITE, WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1]],
        ];
        for &middle in cases {
            let mut words = WRITE_V48_L32_S1.to_vec();
            words.extend_from_slice(middle);
            words.extend([0x7e0e_0530, END]);
            let pl = plan(&words);
            assert!(pl.refused.get(&48).is_some_and(|(_, why)| why.contains("across lanes")), "{words:x?} {:?}", pl.refused);
        }
    }

    #[test]
    fn exec_narrowing_and_widening() {
        assert_eq!(exec_effect(&prog(&[0x7c38_0080, END]).ins[0]), ExecEffect::Narrow); // v_cmpx
        assert_eq!(exec_effect(&prog(&[0x87fe_7e6a, END]).ins[0]), ExecEffect::Narrow); // s_and_b64 exec, vcc, exec
        assert_eq!(exec_effect(&prog(&[0x8afe_7e30, END]).ins[0]), ExecEffect::Widen); // s_andn2_b64 exec, s48, exec
        assert_eq!(exec_effect(&prog(&[0xbefe_0430, END]).ins[0]), ExecEffect::Widen); // s_mov_b64 exec, s48
        assert_eq!(exec_effect(&prog(&[0xbeb0_246a, END]).ins[0]), ExecEffect::Narrow); // s_and_saveexec_b64
    }

    #[test]
    fn spill_bank_reuse_covered_by_both_exec_halves() {
        // v_writelane v48, s1, 32 (spill); v_cmp_lt_f32 vcc, 1.0, v0; s_and_saveexec s[4:5], vcc; v_mov v48, 0;
        // s_andn2_b64 exec, s[4:5], exec; v_mov v48, 0; s_mov_b64 exec, s[4:5]; v_mov v0, v48; s_endpgm
        let w = [
            WRITE_V48_L32_S1[0], WRITE_V48_L32_S1[1], 0x7c02_00ff, 0x3f80_0000, 0xbe84_246a, 0x7e60_0280, 0x8afe_7e04, 0x7e60_0280,
            0xbefe_0404, 0x7e00_0330, END,
        ];
        let p = prog(&w);
        let end = p.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        let covered = crate::exec::spill_cover(&p, end, None, false, &BTreeSet::from([48]));
        assert!(covered.contains(&48));
        let cfg = crate::cfg::build(&p).unwrap();
        // the lane-set-free dataflow refuses the bank (EXEC widening after a partial clean) ...
        assert!(prove(&p, &cfg, false).refused.contains_key(&48));
        // ... the EXEC lane-set cover (then-half | else-half = saved EXEC) proves it
        assert!(prove_with(&p, &cfg, false, &covered).banks.contains(&48));
        // reading after only one half was rewritten stays refused
        let mut w2 = w.to_vec();
        w2[7] = 0xbf80_0000; // s_nop instead of the second v_mov v48, 0
        let p2 = prog(&w2);
        let end2 = p2.ins.iter().position(|i| i.name == "s_endpgm").unwrap();
        assert!(crate::exec::spill_cover(&p2, end2, None, false, &BTreeSet::from([48])).is_empty());
    }
}
