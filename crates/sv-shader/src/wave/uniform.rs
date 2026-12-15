//! `v_readfirstlane_b32` of a provably wave-uniform VGPR (scalarization).
//!
//! Title evidence (r35-b1 census, `target/census/r35-gates-b1.tsv`): every one of the 64 weathering NGG vertex
//! stages reads the first lane of the LLVM unsigned-division reciprocal estimate of the scalar divisor `s9`
//! (`v_cvt_f32_u32 v, s9; v_rcp_iflag_f32; v_mul_f32 0x4f7ffffe; v_cvt_u32_f32; v_readfirstlane_b32`). The VGPR
//! is a lane-local function of wave-uniform scalars only, so every lane that executed the chain holds the same
//! value.
//!
//! Proof obligations (all static, all required):
//! * the read VGPR's backward definition slice consists of lane-local VALU instructions (no DPP, no implicit
//!   mask operand, no lane id, no memory, no interpolation); every leaf is a scalar or a constant, never a
//!   hardware-initialised per-lane VGPR;
//! * no instruction between the stage's entry EXEC (after the NGG passthrough prologue, which leaves EXEC = the
//!   live vertex lanes) and the read writes EXEC and no branch intervenes, so every invocation of the native
//!   stage is active at each definition and at the read;
//! * not a pixel stage (helper lanes start inactive and their stale scalar could feed WQM-region derivatives).
//!
//! Under these, the first active lane's value equals the reading invocation's own value for every invocation,
//! for any partition of title lanes into native subgroups (the hardware result is lane-0-of-EXEC, and EXEC is
//! nonempty whenever the invocation exists). No subgroup operation is needed.
use super::spill::{ExecEffect, exec_effect, vgpr_writes};
use crate::decode::{Enc, Inst, Program};
use crate::regs;
use std::collections::BTreeSet;

mod invariant;

/// Lane-local VALU forms whose result is a pure function of their explicit operands.
fn lane_local(i: &Inst) -> bool {
    if !matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P) {
        return false;
    }
    if i.dpp_sdwa().is_some_and(|(tag, _)| tag != 249) || (i.enc == Enc::VOP3 && i.op < 0x100) {
        return false;
    }
    const DENY: &[&str] = &[
        "v_cndmask",
        "v_addc",
        "v_subb",
        "v_add_co_ci",
        "v_sub_co_ci",
        "v_subrev_co_ci",
        "v_div_fmas",
        "v_mbcnt",
        "v_readlane",
        "v_readfirstlane",
        "v_writelane",
        "v_permlane",
        "v_movrel",
        "v_swaprel",
        "v_interp",
        "v_cmp",
        "v_nop",
    ];
    !DENY.iter().any(|p| i.name.starts_with(p))
}

/// r47-n1: lane-local VALU forms whose VGPR result is a pure function of their explicit operands and, for the
/// mask-reading forms (`v_cndmask`, carry-in, `v_div_fmas`), of this lane's bit of the mask operand. The caller
/// proves the operands (the mask included) uniform.
pub(crate) fn lane_function(i: &Inst) -> bool {
    if lane_local(i) {
        return true;
    }
    if !matches!(i.enc, Enc::VOP2 | Enc::VOP3) || i.dpp_sdwa().is_some_and(|(tag, _)| tag != 249) || (i.enc == Enc::VOP3 && i.op < 0x100) {
        return false;
    }
    const MASK_READERS: &[&str] = &["v_cndmask", "v_addc", "v_subb", "v_add_co_ci", "v_sub_co_ci", "v_subrev_co_ci", "v_div_fmas"];
    MASK_READERS.iter().any(|p| i.name.starts_with(p))
}

fn covers(runs: &[(u32, u32)], r: u32) -> bool {
    runs.iter().any(|&(f, c)| (f..f.saturating_add(c)).contains(&r))
}

/// r388 (per-invocation scalar model): `v_cndmask_b32` at `j` selects on a lane mask built in the same epoch
/// (`start..j`) from `v_cmp*` (not cmpx) results and scalar mask algebra over them, EXEC and constants (gg
/// 0x4ec/0x4f4 compares, 0x51c `s_or_b32 vcc_lo, vcc_hi, vcc_lo`, 0x528 SDWA `v_cndmask_b32 v5, 0, 1`). Every lane
/// active in the epoch sees the same mask bit when the compares' operands are uniform (checked by the caller on the
/// returned compare indices), so it takes the same side.
fn uniform_select(prog: &Program, start: usize, j: usize, wave32: bool) -> Result<Vec<usize>, String> {
    let d = &prog.ins[j];
    let mask = match d.enc {
        Enc::VOP2 if d.dpp_sdwa().is_none_or(|(t, _)| t == 249) => crate::ctx::VCC,
        Enc::VOP3 if d.w[0] & 0xff00 == 0 && d.w[1] >> 29 == 0 => d.vop3_src_raw(2),
        _ => return Err(format!("{} at {:#x}: unsupported select form", d.name, d.pc)),
    };
    let mut out = vec![];
    uniform_mask(prog, start, j, mask, 0, &mut out, wave32).map_err(|e| format!("select of {} at {:#x}: {e}", d.name, d.pc))?;
    Ok(out)
}

/// PS6119 0560 writes VCC_LO only in Wave32. The stage-independent register
/// model marks the pair, hiding the previous explicit s107 compare at 0550.
/// Ignore only the high word of an identified compare destination pair.
fn compare_high_word(i: &Inst, mask: u32, writes: u128) -> bool {
    if !i.name.starts_with("v_cmp_") || crate::decode::mnemonic_general(i.enc, i.op) != Some(i.name) {
        return false;
    }
    let dst = match i.enc {
        Enc::VOPC => match i.dpp_sdwa() {
            Some((249, control)) if i.nw == 2 && control & 0x8000 != 0 => (control >> 8) & 127,
            Some((249, _)) if i.nw == 2 => crate::ctx::VCC,
            None => crate::ctx::VCC,
            _ => return false,
        },
        Enc::VOP3 if i.op < 0x100 => i.w[0] & 255,
        _ => return false,
    };
    dst < 127 && mask == dst + 1 && writes == 3u128 << dst
}

/// Lane mask SGPR `mask` read at `at`: defined in `start..at` by compares and mask algebra (see `uniform_select`).
fn uniform_mask(prog: &Program, start: usize, at: usize, mask: u32, depth: u32, out: &mut Vec<usize>, wave32: bool) -> Result<(), String> {
    if mask == crate::ctx::EXEC {
        return Ok(()); // all-ones over the lanes active in the epoch
    }
    if mask > crate::ctx::VCC + 1 || depth > 16 {
        return Err(format!("mask s{mask} is not an SGPR mask of the epoch"));
    }
    let Some(k) = (start..at).rev().find(|&k| {
        let i = &prog.ins[k];
        regs::access(i).is_none_or(|a| a.writes_s(mask) && !(wave32 && compare_high_word(i, mask, a.swrite)))
    }) else {
        return Err(format!("mask s{mask} is not defined in the read's EXEC epoch"));
    };
    let c = &prog.ins[k];
    if c.name.starts_with("v_cmp_") && matches!(c.enc, Enc::VOPC | Enc::VOP3) && c.dpp_sdwa().is_none_or(|(t, _)| t == 249) {
        out.push(k);
        return Ok(());
    }
    let algebra = matches!(c.enc, Enc::SOP2)
        && ["s_and_b", "s_or_b", "s_xor_b", "s_andn2_b", "s_orn2_b", "s_nand_b", "s_nor_b", "s_xnor_b"].iter().any(|p| c.name.starts_with(p))
        || matches!(c.enc, Enc::SOP1) && ["s_not_b", "s_mov_b"].iter().any(|p| c.name.starts_with(p));
    if !algebra {
        return Err(format!("mask s{mask} is written by {} at {:#x}, not a lane compare or mask algebra", c.name, c.pc));
    }
    let srcs: &[u32] = if c.enc == Enc::SOP2 { &[c.w[0] & 0xff, (c.w[0] >> 8) & 0xff] } else { &[c.w[0] & 0xff] };
    for &raw in srcs {
        match crate::decode::src9(raw, c.lit()) {
            Ok(crate::decode::Src::S(r)) => uniform_mask(prog, start, k, r, depth + 1, out, wave32)?,
            Ok(crate::decode::Src::K(..)) => {}
            _ => return Err(format!("mask operand of {} at {:#x} is not a mask SGPR or constant", c.name, c.pc)),
        }
    }
    Ok(())
}

fn uniform(prog: &Program, start: usize, at: usize, reg: u32, depth: u32, seen: &mut BTreeSet<(usize, u32)>) -> Result<(), String> {
    uniform_sel(prog, Epoch { start, invariant: None }, at, reg, depth, seen, false)
}

#[derive(Clone, Copy)]
struct Epoch {
    start: usize,
    invariant: Option<u32>,
}

fn uniform_sel(prog: &Program, epoch: Epoch, at: usize, reg: u32, depth: u32, seen: &mut BTreeSet<(usize, u32)>, select: bool) -> Result<(), String> {
    uniform_sel_wave(prog, epoch, at, reg, depth, seen, select, false)
}

fn uniform_sel_wave(prog: &Program, epoch: Epoch, at: usize, reg: u32, depth: u32, seen: &mut BTreeSet<(usize, u32)>, select: bool, wave32: bool) -> Result<(), String> {
    let start = epoch.start;
    if !seen.insert((at, reg)) {
        return Ok(());
    }
    if depth > 64 {
        return Err("definition slice deeper than 64".into());
    }
    let def = (start..at).rev().find(|&j| vgpr_writes(&prog.ins[j]).is_none_or(|w| covers(&w, reg)));
    let Some(j) = def else {
        if epoch.invariant == Some(reg) {
            return Ok(());
        }
        // PS6185 2A6C: the multiply's v8 operand reaches the 2A4C join via
        // either scalar path. Prove the missing operand at its use, leaving
        // the multiply's other operands subject to their own checks. Both
        // arms of each join proof disable select, so joins cannot nest.
        if select && (uniform_forward_join(prog, start, at, reg) || restored_scc_join(prog, start, reg, wave32)
            || (wave32 && scalar_copy_join(prog, start, reg))) {
            return Ok(());
        }
        if start > 0 {
            // r388 follow-up 5: the epoch floor stops at EXEC writes, branches and branch targets (a loop header)
            return Err(format!(
                "v{reg} has no definition in the read's EXEC epoch / loop iteration (reached across an EXEC write, branch or back edge before {:#x})",
                prog.ins[start].pc
            ));
        }
        return Err(format!("v{reg} reaches the read from the stage entry (per-lane hardware input)"));
    };
    let d = &prog.ins[j];
    let mut compare = vec![];
    if select && d.name == "v_cndmask_b32" {
        compare = uniform_select(prog, start, j, wave32)?;
    } else if !lane_local(d) {
        return Err(format!("v{reg} is defined by {} at {:#x}, not a lane-local function of explicit operands", d.name, d.pc));
    }
    let a = regs::access(d).ok_or_else(|| format!("register model does not know {} at {:#x}", d.name, d.pc))?;
    for r in 0..256 {
        if a.reads_v(r) {
            uniform_sel_wave(prog, epoch, j, r, depth + 1, seen, select, wave32)?;
        }
    }
    for k in compare {
        let c = regs::access(&prog.ins[k]).ok_or_else(|| "register model does not know the compare".to_string())?;
        for r in 0..256 {
            if c.reads_v(r) {
                uniform_sel_wave(prog, epoch, k, r, depth + 1, seen, select, wave32)?;
            }
        }
    }
    Ok(())
}

/// First instruction index after the NGG passthrough prologue (0 for other stages).
pub(crate) fn entry_start(prog: &Program, vertex: bool) -> usize {
    if vertex { crate::ngg::prologue(prog).map_or(0, |(_, last)| last + 1) } else { 0 }
}

/// The `v_readfirstlane_b32` proof as the EXEC planner needs it (no stage at hand): after the first `s_wqm_b64`
/// (`expand`) of a fragment program, else after the NGG prologue (none for other stages). Same obligations as
/// `wave::projection` applies (r44-k3).
pub(crate) fn proven_for_planner(prog: &Program, expand: Option<usize>, at: usize) -> bool {
    let start = match expand {
        Some(w) if at > w => w + 1,
        Some(_) => return false,
        None => entry_start(prog, true),
    };
    prove_first_lane(prog, start, at).is_ok()
}

/// r388 same-epoch rule (orchestrator diagnosis, TL_PS_PBR_MATERIAL_STANDARD 0x384..0x3c4): the read VGPR's
/// backward slice is lane-local VALU with scalar/constant leaves (SDWA with S0/S1 SGPR sources included), and every
/// definition of the slice lies in the read's EXEC epoch: after the last EXEC write, branch and branch target
/// (label) before the read. Every lane active at the read was active at each definition and computed the same
/// value from the same wave-uniform scalars, so the first active lane's value is each active invocation's own
/// value (any lane partition). The old rule (`prove_first_lane` from the stage entry) is the special case of an
/// epoch that starts at the entry. Invocations INACTIVE at the read would keep a stale VGPR in the projected
/// model, so the callers (EXEC planners) additionally require every invocation active at the read.
pub(crate) fn prove_same_epoch(prog: &Program, at: usize) -> Result<(), String> {
    prove_same_epoch_sel(prog, at, false)
}

/// As [`prove_same_epoch`]; `select` (per-invocation scalar model only) also admits `v_cndmask_b32` whose lane
/// mask is a compare of the same epoch over scalars/constants/uniform VGPRs (tl 0x438 / 0x454 / 0x458),
/// and operands with a proven forward SCC join at the epoch boundary.
pub(crate) fn prove_same_epoch_sel(prog: &Program, at: usize, select: bool) -> Result<(), String> {
    prove_same_epoch_for_wave(prog, at, select, false)
}

pub(crate) fn prove_same_epoch_for_wave(prog: &Program, at: usize, select: bool, wave32: bool) -> Result<(), String> {
    let i = &prog.ins[at];
    if i.name != "v_readfirstlane_b32" || i.enc != Enc::VOP1 || i.nw != 1 {
        return Err("only the plain VOP1 v_readfirstlane_b32 form is proven".into());
    }
    let src = i.w[0] & 0x1ff;
    if src < 256 {
        return Err("source is not a VGPR".into());
    }
    let mut floor = 0;
    for (j, x) in prog.ins.iter().enumerate() {
        let branch = x.enc == Enc::SOPP && (x.name.starts_with("s_cbranch") || x.name == "s_branch");
        if branch {
            if j < at {
                floor = floor.max(j + 1);
            }
            if let Some(t) = prog.index_of(x.branch_target()).filter(|&t| t <= at) {
                floor = floor.max(t);
            }
        }
        if j < at && (matches!(x.name, "s_setpc_b64" | "s_swappc_b64") || exec_effect(x) != ExecEffect::None) {
            floor = floor.max(j + 1);
        }
    }
    // The loop invariant and optional forward SCC join are checked at each missing definition.
    let epoch = Epoch { start: floor, invariant: invariant::divisor(prog, floor, at) };
    let result = uniform_sel_wave(prog, epoch, at, src - 256, 0, &mut BTreeSet::new(), select, wave32);
    result.map_err(|e| format!("{e} (same-epoch slice from {:#x})", prog.ins.get(floor).map_or(0, |x| x.pc)))
}

/// PS6184 2620..26C4. One forward SCC branch can skip a scalar-only
/// replacement of a previously uniform value. SCC chooses one path for
/// the whole original wave. Prove each definition independently and
/// exclude any other edge into the replacement or join. The caller still
/// requires all reaching invocations active and excludes waterfall heads.
fn uniform_forward_join(prog: &Program, join: usize, at: usize, reg: u32) -> bool {
    if join == 0 || prog.ins[join..at].iter().any(|i| vgpr_writes(i).is_none_or(|w| covers(&w, reg))) {
        return false;
    }
    let tail = masked_copy_tail(prog, join, reg);
    let end = tail.unwrap_or(join);
    let mut branch = None;
    let mut start = 0;
    for (j, i) in prog.ins.iter().enumerate() {
        if i.enc == Enc::SOPP && (i.name.starts_with("s_cbranch") || i.name == "s_branch") {
            let Some(target) = prog.index_of(i.branch_target()) else { return false };
            if tail.is_some() && j == end + 1 {
                continue; // Only the verified EXECZ straight to the restore.
            }
            if target == join {
                if j >= end || !matches!(i.name, "s_cbranch_scc0" | "s_cbranch_scc1") || branch.replace(j).is_some() {
                    return false;
                }
            } else {
                if target < join {
                    start = start.max(target);
                }
                if j < join {
                    start = start.max(j + 1);
                }
            }
        }
        if j < end && (matches!(i.name, "s_setpc_b64" | "s_swappc_b64") || exec_effect(i) != ExecEffect::None) {
            start = start.max(j + 1);
        }
    }
    let Some(j) = branch.filter(|&j| j > start) else { return false };
    let prove = |start, end| uniform_sel(prog, Epoch { start, invariant: None }, end, reg, 0, &mut BTreeSet::new(), false).is_ok();
    prove(start, j) && prove(j + 1, end)
}

/// PS6195 2CC8..2EF4. SCC1 skips a complete EXEC split. The skipped path
/// carries the scalar copy just before the branch. On fallthrough, both
/// halves may overwrite the VGPR, but a new definition *after* restoring
/// EXEC must reach the join. The caller has already ruled out intervening
/// writes between the join and the operand's use.
fn restored_scc_join(prog: &Program, join: usize, reg: u32, wave32: bool) -> bool {
    let ins = &prog.ins;
    let Some(branch) = (1..join).rev().find(|&j| {
        ins[j].name == "s_cbranch_scc1" && ins[j].branch_target() == ins[join].pc
    }) else { return false };
    let mut changes = (branch + 1..join).filter(|&j| exec_effect(&ins[j]) != ExecEffect::None);
    let (Some(save), Some(flip), Some(restore)) = (changes.next(), changes.next(), changes.next()) else {
        return false;
    };
    let tail = match (changes.next(), changes.next(), changes.next()) {
        (None, None, None) => None,
        (Some(second), Some(last), None) if wave32 && last + 1 == join => Some(second),
        _ => return false,
    };
    // VCC_LO = EXEC_LO, EXEC_LO &= s0. Then EXEC_LO = VCC_LO & ~EXEC_LO.
    // PS6196 36C4 targets the scalar spill reload at 36F0 immediately
    // before the restore. Both paths execute it and it cannot touch EXEC,
    // the saved mask or a vector result. Spill legality is checked separately.
    let skip = |from: usize, to: usize| {
        if from + 1 >= to || ins[from + 1].name != "s_cbranch_execz" { return false; }
        let target = ins[from + 1].branch_target();
        target == ins[to].pc || (wave32 && to == restore && from + 2 < to
            && target == ins[to - 1].pc && ins[to - 1].name == "v_readlane_b32"
            && regs::access(&ins[to - 1]).is_some_and(|a| a.swrite == 1))
    };
    if ins[save].name != "s_and_saveexec_b32" || ins[save].sdst7() != 106 || ins[save].w[0] & 255 != 0
        || !skip(save, flip)
        || ins[flip].name != "s_andn2_b32" || ins[flip].sdst7() != 126 || ins[flip].w[0] & 0xffff != 0x7e6a
        || !skip(flip, restore)
        || ins[restore].name != "s_mov_b32" || ins[restore].sdst7() != 126 || ins[restore].w[0] & 255 != 106
        || ins[save + 1..restore].iter().any(|i| regs::access(i).is_none_or(|a| a.writes_s(106)))
    {
        return false;
    }
    // Validate the extra edge now. Prove the repeated value after
    // establishing the incoming block's straight-line bounds.
    if tail.is_some_and(|second| !skip(second, join - 1)) {
        return false;
    }
    // PS6225 1A1C and PS6196 35BC supply the skipped path's value
    // earlier in the preceding block. Do not follow a predecessor edge.
    let mut start = branch.saturating_sub(if wave32 { 48 } else { 1 });
    for (j, i) in ins.iter().enumerate() {
        if matches!(i.name, "s_swappc_b64" | "s_setpc_b64" | "s_rfe_b64" | "s_call_b64") {
            return false;
        }
        if wave32 && (start..branch).contains(&j) && (exec_effect(i) != ExecEffect::None
            || (i.enc == Enc::SOPP && !matches!(i.name, "s_waitcnt" | "s_nop"))
            || i.name.starts_with("s_cmov"))
        {
            start = j + 1;
        }
        // Access::swrite describes definite writes. Conditional scalar
        // destinations can destroy the saved mask without appearing there.
        if (branch..join).contains(&j) && ![save, flip, restore].contains(&j) && tail != Some(j) {
            match i.enc {
                Enc::SOP1 | Enc::SOP2 | Enc::SOPK if !matches!(i.name, "s_mov_b32" | "s_movk_i32") => return false,
                Enc::SMEM if i.name != "s_load_dwordx8" => return false,
                _ => {}
            }
        }
        if j == branch || j == save + 1 || j == flip + 1 || tail.is_some_and(|s| j == s + 1) {
            continue;
        }
        if i.name == "s_branch" || i.name.starts_with("s_cbranch") {
            let Some(target) = prog.index_of(i.branch_target()) else { return false };
            if (branch..=join).contains(&target) || (branch..join).contains(&j) {
                return false;
            }
            if wave32 && target < branch {
                start = start.max(target);
            }
        }
        if (branch..join).contains(&j) && i.enc == Enc::SOPP && !matches!(i.name, "s_waitcnt" | "s_nop") {
            return false;
        }
    }
    let prove = |start, end| uniform_sel(prog, Epoch { start, invariant: None }, end, reg, 0, &mut BTreeSet::new(), false).is_ok();
    if tail.is_some() || (start < branch - 1 && !prove(branch - 1, branch)) {
        let Some(i) = ins[start..branch].iter().rev().find(|i| vgpr_writes(i).is_none_or(|w| covers(&w, reg))) else { return false };
        // The extra reach is for a plain scalar or inline constant only,
        // never a projected EXEC/VCC word or a per-lane VGPR.
        if i.enc != Enc::VOP1 || i.name != "v_mov_b32" || i.nw != 1
            || !matches!(i.w[0] & 511, 0..=105 | 128..=192)
        {
            return false;
        }
        if let Some(second) = tail {
            // PS6196 365C defines s107 on fallthrough. PS6313 3448
            // defines s1 before the SCC branch, with zero on the skipped
            // path. In either case the scalar must survive both splits.
            if !repeated_scalar_copy(prog, branch + 1..save, restore + 1..second, join - 1, reg, 107)
                && !(i.w[0] & 511 == 128 && repeated_scalar_copy(prog, start..branch, restore + 1..second, join - 1, reg, 1))
            {
                return false;
            }
        }
    }
    prove(start, branch) && prove(restore + 1, tail.unwrap_or(join))
}

/// PS6301 2C00..2C64 skips both v1 = s1 copies. Unlike PS6196 the
/// numeric scalarization precedes the SCC branch and there is no split
/// before the full copy. The skipped path carries v1 = 0 from 2B8C.
fn scalar_copy_join(prog: &Program, join: usize, reg: u32) -> bool {
    let ins = &prog.ins;
    let Some(last) = join.checked_sub(1) else { return false };
    if ins[last].name != "s_mov_b32" || ins[last].sdst7() != 126 {
        return false;
    }
    let Some(save) = (last.saturating_sub(32)..last).rev().find(|&j| exec_effect(&ins[j]) != ExecEffect::None) else { return false };
    if save + 1 >= last || ins[save + 1].name != "s_cbranch_execz" || ins[save + 1].branch_target() != ins[last].pc {
        return false;
    }
    let Some(branch) = (save.saturating_sub(32)..save).rev().find(|&j| {
        ins[j].name == "s_cbranch_scc1" && ins[j].branch_target() == ins[join].pc
    }) else { return false };
    let mut start = branch.saturating_sub(48);
    for (j, i) in ins.iter().enumerate() {
        if matches!(i.name, "s_swappc_b64" | "s_setpc_b64" | "s_rfe_b64" | "s_call_b64") {
            return false;
        }
        if j == branch || j == save || j == save + 1 {
            continue;
        }
        if i.name == "s_branch" || i.name.starts_with("s_cbranch") {
            let Some(target) = prog.index_of(i.branch_target()) else { return false };
            if (branch..=join).contains(&target) || (branch..join).contains(&j) {
                return false;
            }
            if target < branch {
                start = start.max(target);
            }
        }
        if (start..last).contains(&j) && (exec_effect(i) != ExecEffect::None || i.name.starts_with("s_cmov")
            || (i.enc == Enc::SOPP && !matches!(i.name, "s_waitcnt" | "s_nop")))
        {
            if j > branch {
                return false;
            }
            start = j + 1;
        }
    }
    let Some(initial) = ins[start..branch].iter().rev().find(|i| vgpr_writes(i).is_none_or(|w| covers(&w, reg))) else { return false };
    initial.enc == Enc::VOP1 && initial.name == "v_mov_b32" && initial.nw == 1 && initial.w[0] & 511 == 128
        && uniform(prog, start, branch, reg, 0, &mut BTreeSet::new()).is_ok()
        && uniform(prog, branch + 1, save, reg, 0, &mut BTreeSet::new()).is_ok()
        && repeated_scalar_copy(prog, start..branch, branch + 1..save, last, reg, 1)
}

/// PS6196 365C reads the scalar arithmetic result into s107. PS6301
/// 2BE0 and PS6313 3448 use s1. The planner checks that read independently. Require its
/// straight-line slice too, so no projected mask can stand in for it.
fn repeated_scalar_copy(prog: &Program, producer: std::ops::Range<usize>, full: std::ops::Range<usize>, last: usize, reg: u32, scalar: u32) -> bool {
    let ins = &prog.ins;
    let second = full.end;
    if ins[second].name != "s_and_saveexec_b32" || ins[second].sdst7() != 106 || ins[second].w[0] & 255 != 0
        || ins[last].name != "s_mov_b32" || ins[last].sdst7() != 126 || ins[last].w[0] & 255 != 106
        || ins[second + 1..last].iter().any(|i| regs::access(i).is_none_or(|a| a.writes_s(106)))
    {
        return false;
    }
    let start = producer.start;
    let Some(read) = producer.rev().find(|&j| regs::access(&ins[j]).is_none_or(|a| a.writes_s(scalar))) else { return false };
    let source = &ins[read];
    let src = source.w[0] & 511;
    if source.enc != Enc::VOP1 || source.name != "v_readfirstlane_b32" || source.nw != 1
        || (source.w[0] >> 17) & 255 != scalar || src < 256
        || uniform(prog, start, read, src - 256, 0, &mut BTreeSet::new()).is_err()
    {
        return false;
    }
    // 3630 and 364C convert the high byte of s11 and scale it by
    // 1/255. Require those exact numeric operands, not an EXEC copy.
    let mut defs = ins[start..read].iter().rev().filter(|i| vgpr_writes(i).is_none_or(|w| covers(&w, src - 256)));
    let (Some(mul), Some(cvt)) = (defs.next(), defs.next()) else { return false };
    if mul.enc != Enc::VOP2 || mul.name != "v_mul_f32" || mul.nw != 2
        || mul.w[0] & 511 != 255 || (mul.w[0] >> 9) & 255 != src - 256 || mul.w[1] != 0x3b80_8081
        || cvt.enc != Enc::VOP1 || cvt.name != "v_cvt_f32_ubyte3" || cvt.nw != 1 || cvt.w[0] & 511 != 11
    {
        return false;
    }
    let last_copy = |body: std::ops::Range<usize>, unique: bool| {
        let mut writes = body.rev().filter(|&j| vgpr_writes(&ins[j]).is_none_or(|w| covers(&w, reg)));
        let j = writes.next()?;
        let i = &ins[j];
        (i.enc == Enc::VOP1 && i.name == "v_mov_b32" && i.nw == 1
            && i.w[0] & 511 == scalar && (!unique || writes.next().is_none())).then_some(j)
    };
    // PS6196 uses v0 as scratch at 370C before replacing it at 3724.
    // Both stretches are straight-line with constant EXEC. Only the last
    // definition on each active set reaches the read.
    let Some(copy) = last_copy(second + 2..last, true) else { return false };
    // PS6302 31D0 finishes reading s107 into v6. The 31D4 scalar
    // overwrite is dead to this copy. The saved EXEC word and v6 still
    // have to survive to 31F0, as checked above.
    last_copy(full, false).is_some() && ins[read + 1..=copy].iter().all(|i| {
        !i.name.starts_with("s_cmov") && regs::access(i).is_some_and(|a| !a.writes_s(scalar))
    })
}

/// PS6295 27D8..2840. The value in v0 is uniform before narrowing
/// (checked separately by the caller). The active subset merely copies
/// its own value back from s107. Inactive lanes keep the same bits.
/// Require an unmodified saved mask and an exact scalar round trip.
fn masked_copy_tail(prog: &Program, join: usize, reg: u32) -> Option<usize> {
    let ins = &prog.ins;
    let restore = join.checked_sub(1)?;
    let last = &ins[restore];
    if last.name != "s_mov_b32" || last.sdst7() != 126 || last.w[0] & 255 != 106 {
        return None;
    }
    let save = (0..restore).rev().find(|&k| exec_effect(&ins[k]) != ExecEffect::None)?;
    let branch = &ins[save + 1];
    if ins[save].name != "s_and_saveexec_b32" || ins[save].sdst7() != 106
        || branch.name != "s_cbranch_execz" || branch.branch_target() != last.pc
    {
        return None;
    }
    let untouched = |i: &Inst| matches!(i.name, "v_mul_f32" | "v_mac_f32" | "v_mad_f32" | "v_max_f32" | "v_sqrt_f32")
        && lane_local(i) && vgpr_writes(i).is_some_and(|w| !covers(&w, reg))
        && regs::access(i).is_some_and(|a| a.swrite == 0);
    let read = (0..save).rev().find(|&k| !untouched(&ins[k]))?;
    let src = &ins[read];
    if src.enc != Enc::VOP1 || src.name != "v_readfirstlane_b32" || src.nw != 1
        || (src.w[0] >> 17) & 255 != 107 || src.w[0] & 511 != reg + 256
    {
        return None;
    }
    let mut copied = false;
    for i in &ins[save + 2..restore] {
        if !copied && i.enc == Enc::VOP1 && i.name == "v_mov_b32" && i.nw == 1
            && (i.w[0] >> 17) & 255 == reg && i.w[0] & 511 == 107
        {
            copied = true;
        } else if !(untouched(i) || (copied && i.name == "s_mov_b32" && i.sdst7() == 107)) {
            return None;
        }
    }
    copied.then_some(save)
}

/// Prove that `v_readfirstlane_b32` at `at` reads a wave-uniform value that every invocation holds. `Err` is
/// the exact refusal.
pub(crate) fn prove_first_lane(prog: &Program, start: usize, at: usize) -> Result<(), String> {
    let i = &prog.ins[at];
    if i.enc != Enc::VOP1 || i.nw != 1 {
        return Err("only the plain VOP1 v_readfirstlane_b32 form is proven".into());
    }
    let src = i.w[0] & 0x1ff;
    if src < 256 {
        return Err("source is not a VGPR".into());
    }
    if start > at {
        return Err("read inside the NGG prologue".into());
    }
    for j in start..at {
        let x = &prog.ins[j];
        if x.enc == Enc::SOPP && (x.name.starts_with("s_cbranch") || x.name == "s_branch") || matches!(x.name, "s_setpc_b64" | "s_swappc_b64") {
            return Err(format!("{} at {:#x} precedes the read: definitions may be skipped", x.name, x.pc));
        }
        if exec_effect(x) != ExecEffect::None {
            return Err(format!("{} at {:#x} changes EXEC before the read: not every invocation is active", x.name, x.pc));
        }
    }
    uniform(prog, start, at, src - 256, 0, &mut BTreeSet::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    pub(super) fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn scalar_replacement_across_forward_scc_join() {
        let read = 0x7e00_0501;
        let end = 0xbf81_0000;
        // v1 = s0, branch over v1 = s1, readfirstlane s0, v1.
        let mut words = [0x7e02_0200, 0xbf85_0001, 0x7e02_0201, read, end];
        let prove = |words: &[u32]| prove_same_epoch_sel(&prog(words), 3, true);
        assert!(prove(&words).is_ok());
        assert!(prove_same_epoch(&prog(&words), 3).is_err());
        for pos in [0, 2] {
            let mut varying = words;
            varying[pos] = 0x7e02_0302; // v1 = v2
            assert!(prove(&varying).is_err());
        }
        words[2] = 0xbefe_036a; // change EXEC on one path
        assert!(prove(&words).is_err());
        let extra = [0xbf85_0002, 0x7e02_0200, 0xbf85_0001, 0x7e02_0201, read, end];
        assert!(prove_same_epoch_sel(&prog(&extra), 4, true).is_err());
    }

    #[test]
    fn scalar_replacement_after_restoring_both_exec_halves() {
        let words = [
            0x7e0e_0200, // v7 = s0
            0xbf85_0008, // SCC1 to join
            0xbeea_3c00, // save EXEC in vcc_lo and narrow by s0
            0xbf88_0001, // EXECZ to complement
            0x7e0e_0301, // varying writes in either half are dead
            0x8a7e_7e6a, // exec_lo = vcc_lo & ~exec_lo
            0xbf88_0001, // EXECZ to restore
            0x7e0e_0302,
            0xbefe_036a, // exec_lo = vcc_lo
            0x7e0e_0206, // v7 = s6 under restored EXEC
            0xbf80_0000, // join
            0x7e0e_0507, // readfirstlane s7, v7
            0xbf81_0000,
        ];
        let check = |w: &[u32]| prove_same_epoch_sel(&prog(w), 11, true);
        assert_eq!(check(&words), Ok(()));
        assert!(prove_same_epoch(&prog(&words), 11).is_err());
        for (k, bad) in [
            (0, 0x7e0e_0302), (9, 0x7e0e_0302), // varying definition on either path
            (9, 0xbf80_0000), // no post-restore definition
            (3, 0xbf88_0002), (6, 0xbf88_0002), // incorrect skip targets
            (4, 0xbeea_0301), (7, 0xbeea_0301), // clobber vcc_lo
            (4, 0xbeea_0402), // s_mov_b64 vcc, s[2:3] overlaps the saved mask
            (4, 0xbefe_0301), (7, 0xbf85_0000), // extra EXEC write or branch
            (5, 0x8a7e_6a7e), (8, 0xbefe_036b), // wrong complement or restore
        ] {
            let mut changed = words;
            changed[k] = bad;
            assert!(check(&changed).is_err(), "accepted invalid instruction {k}");
        }
        // A separate entry into either half or the restore bypasses the mask save.
        for target in [1, 4, 5, 7, 8, 9, 10] {
            let mut extra = vec![0xbf85_0000 | target];
            extra.extend(words);
            assert!(prove_same_epoch_sel(&prog(&extra), 12, true).is_err(), "accepted incoming edge to {target}");
        }
    }

    #[test]
    fn wave32_restored_join_skip_stops_at_the_preceding_epoch() {
        let words = [
            0x7e0e_0200, 0xbf0b_806b, // v7 = s0, compare s107 with zero
            0xbf85_0008, // SCC1 to join
            0xbeea_3c00, 0xbf88_0001, 0x7e0e_0301,
            0x8a7e_7e6a, 0xbf88_0001, 0x7e0e_0302,
            0xbefe_036a, 0x7e0e_0206, // restore, v7 = s6
            0x7e0e_0507, 0xbf81_0000,
        ];
        let check = |w: &[u32]| prove_same_epoch_for_wave(&prog(w), w.len() - 2, true, true);
        assert_eq!(check(&words), Ok(()));
        assert!(prove_same_epoch_sel(&prog(&words), 11, true).is_err());
        for (k, bad) in [(0, 0x7e0e_027e), (0, 0x7e0e_0301), (1, 0xbefe_036a), (1, 0xbf85_0000)] {
            let mut changed = words;
            changed[k] = bad;
            assert!(check(&changed).is_err());
        }
        let mut extra = vec![0xbf85_0001]; // bypass the v7 definition
        extra.extend(words);
        assert!(check(&extra).is_err());
        let mut distant = words.to_vec();
        distant.splice(1..1, [0xbf80_0000; 46]);
        assert_eq!(check(&distant), Ok(()));
        distant.insert(1, 0xbf80_0000);
        assert!(check(&distant).is_err());
    }

    #[test]
    fn wave32_restored_join_repeats_the_same_scalar_in_a_second_narrow() {
        let words = [
            0x7e00_0280, 0xbf0b_806b, // v0 = 0, compare
            0xbf85_0012, // skip to word 21
            0x7e02_280b, 0x1002_02ff, 0x3b80_8081, // v1 = ubyte3(s11) / 255
            0x7ed6_0501, // s107 = readfirstlane(v1)
            0xbeea_3c00, 0xbf88_0001, 0x7e00_0302,
            0x8a7e_7e6a, 0xbf88_0001, 0x7e00_0303,
            0xbefe_036a, 0x7e00_026b, // restore, v0 = s107
            0xbeea_3c00, 0xbf88_0003, // second narrow, skip to word 20
            0xbe80_0380, 0x7e00_026b, 0x7e02_0200,
            0xbefe_036a, 0x7e00_0500, 0xbf81_0000,
        ];
        let check = |w: &[u32]| prove_same_epoch_for_wave(&prog(w), w.len() - 3, true, true);
        assert_eq!(check(&words), Ok(()));
        // PS6302 reuses s107 immediately after the final copy into v6.
        let mut reuse = words;
        reuse[0] = 0x7e0c_0280;
        reuse[14] = 0x7e0c_026b;
        reuse[18] = 0x7e0c_026b;
        reuse[19] = 0xbeeb_0380;
        reuse[21] = 0x7e00_0506;
        assert_eq!(check(&reuse), Ok(()));
        for (k, bad) in [
            (17, 0xbeeb_0380), // s107 changed before the final copy
            (19, 0xbeea_0380), // saved EXEC still live
            (19, 0x7e0c_0301), // v6 still live
        ] {
            let mut changed = reuse;
            changed[k] = bad;
            assert!(check(&changed).is_err(), "accepted invalid word {k}: {bad:#x}");
        }
        let mut scratch = words.to_vec();
        scratch.insert(14, 0x1001_0381);
        scratch[2] += 1;
        assert_eq!(check(&scratch), Ok(()));
        // The second EXECZ lands on a two-word reload into s0.
        scratch.splice(13..13, [0xd760_0000, 0x0001_1932]);
        scratch[2] += 2;
        let reload = |w: &[u32]| prove_same_epoch_for_wave(&prog(w), w.len() - 4, true, true);
        assert_eq!(reload(&scratch), Ok(()));
        scratch[13] |= 106;
        assert!(reload(&scratch).is_err());
        assert!(prove_same_epoch_sel(&prog(&words), 20, true).is_err());
        assert!(prove_same_epoch_for_wave(&prog(&words), 20, false, true).is_err());
        for (k, bad) in [
            (3, 0x7e02_287e), (6, 0x7ed6_0502), // projected mask or varying source
            (9, 0xbeeb_0380), (14, 0x7e00_026a), // clobbered s107 or wrong full copy
            (15, 0xbeea_3c01), (16, 0xbf88_0002), // wrong narrow or skip
            (17, 0xbeea_0380), (17, 0xbeeb_0380), // saved EXEC or numeric scalar clobber
            (17, 0xbefe_036a), (17, 0xbf85_0000), // alternate EXEC or branch
            (18, 0x7e00_026a), (19, 0x7e00_026b), (20, 0xbefe_036b),
        ] {
            let mut changed = words;
            changed[k] = bad;
            assert!(check(&changed).is_err(), "accepted invalid word {k}: {bad:#x}");
        }
        for target in [1, 6, 14, 15, 18, 20, 21] {
            let mut extra = vec![0xbf85_0000 | target];
            extra.extend(words);
            assert!(check(&extra).is_err(), "accepted incoming edge to word {target}");
        }
    }

    #[test]
    fn wave32_restored_join_preserves_prebranch_s1_through_both_splits() {
        let words = [
            0x7e02_0280, // v1 = 0
            0x7e00_280b, 0x1000_00ff, 0x3b80_8081, // v0 = ubyte3(s11) / 255
            0x7e02_0500, 0xbf0b_806b, 0xbf85_0010, // s1 = firstlane(v0), SCC1 to word 23
            0xbeea_3c00, 0xbf88_0001, 0x7e02_0302,
            0x8a7e_7e6a, 0xbf88_0001, 0x7e02_0303,
            0xd760_0000, 0x0001_1932, // reload s0 just before restore
            0xbefe_036a, 0x7e02_0201, // restore, v1 = s1
            0xbeea_3c00, 0xbf88_0003, // second narrow, skip to word 22
            0xbeeb_0380, 0x7e02_0201, 0x7e00_0302,
            0xbefe_036a, 0x7e50_0501, 0xbf81_0000,
        ];
        let check = |w: &[u32]| prove_same_epoch_for_wave(&prog(w), w.len() - 4, true, true);
        assert_eq!(check(&words), Ok(()));
        assert!(prove_same_epoch_sel(&prog(&words), 21, true).is_err());
        assert!(prove_same_epoch_for_wave(&prog(&words), 21, false, true).is_err());
        for (k, bad) in [
            (0, 0x7e02_0302), (1, 0x7e00_287e), (4, 0x7e02_0502), // varying or projected
            (5, 0xbe81_0380), (9, 0xbe81_0380), (12, 0xbe81_0380), // s1 clobber before or inside split
            (9, 0xbeea_0380), (13, 0xd760_0001), // saved EXEC or reload destination
            (16, 0x7e02_026b), (18, 0xbf88_0002), // wrong full copy or skip
            (19, 0xbe81_0380), (19, 0xbeea_0380), // scalar or saved EXEC clobber
            (20, 0x7e02_026b), (22, 0xbefe_036b),
        ] {
            let mut changed = words;
            changed[k] = bad;
            assert!(check(&changed).is_err(), "accepted invalid word {k}: {bad:#x}");
        }
        for target in [1, 4, 6, 9, 13, 16, 20, 22, 23] {
            let mut extra = vec![0xbf85_0000 | target];
            extra.extend(words);
            assert!(check(&extra).is_err(), "accepted incoming edge to word {target}");
        }
    }

    #[test]
    fn wave32_forward_join_repeats_a_prebranch_numeric_read() {
        let words = [
            0x7e02_0280, // v1 = 0
            0x7e00_280b, 0xbf0b_806b, // v0 = ubyte3(s11), set SCC
            0x1000_00ff, 0x3b80_8081, 0x7e02_0500, // v0 *= 1/255, s1 = readfirstlane(v0)
            0xbf80_0000, 0xbf85_0009, // SCC1 to word 17
            0x7e02_0201, 0x7e00_0302, // v1 = s1, scratch v0
            0xbeea_3c00, 0xbf88_0004, // narrow, EXECZ to restore
            0xbeeb_0380, 0x7e02_0201, 0x7e00_0302, 0xbf80_0000,
            0xbefe_036a, 0xbf80_0000, 0x7e26_0501, 0xbf81_0000,
        ];
        let check = |w: &[u32]| prove_same_epoch_for_wave(&prog(w), w.len() - 3, true, true);
        assert_eq!(check(&words), Ok(()));
        assert!(prove_same_epoch_sel(&prog(&words), 17, true).is_err());
        assert!(prove_same_epoch_for_wave(&prog(&words), 17, false, true).is_err());
        for (k, bad) in [
            (0, 0x7e02_0302), (1, 0x7e00_287e), (5, 0x7e02_0502), // varying or projected
            (6, 0xbe81_0380), (6, 0xbefe_036a), // clobber s1 or change EXEC before SCC
            (8, 0x7e02_0202), (9, 0x7e02_0302), // wrong or overwritten full copy
            (10, 0xbeea_3c01), (11, 0xbf88_0003), // wrong narrow or skip
            (12, 0xbeea_0380), (12, 0xbe81_0380), // saved EXEC or scalar clobber
            (13, 0x7e02_026a), (14, 0x7e02_0302), // wrong or overwritten masked copy
            (15, 0xbf85_0000), (16, 0xbefe_036b), // extra branch or wrong restore
        ] {
            let mut changed = words;
            changed[k] = bad;
            assert!(check(&changed).is_err(), "accepted invalid word {k}: {bad:#x}");
        }
        for target in [1, 5, 7, 8, 10, 13, 16, 17] {
            let mut extra = vec![0xbf85_0000 | target];
            extra.extend(words);
            assert!(check(&extra).is_err(), "accepted incoming edge to word {target}");
        }
    }

    #[test]
    fn masked_copy_preserves_only_the_same_uniform_bits() {
        let words = [
            0x7e00_0280, // v0 = 0
            0xbf85_0006, // skip to final read
            0x7e00_0201, // v0 = s1
            0x7ed6_0500, // readfirstlane s107, v0
            0xbeea_3c00, // and_saveexec_b32 s106, s0
            0xbf88_0001, // execz to restore
            0x7e00_026b, // v0 = s107
            0xbefe_036a, // restore EXEC from s106
            0x7e00_0500, 0xbf81_0000,
        ];
        let check = |w: &[u32]| prove_same_epoch_sel(&prog(w), 8, true);
        assert_eq!(check(&words), Ok(()));
        for (k, bad) in [(0, 0x7e00_0302), (2, 0x7e00_0302), (3, 0x7ed6_0501),
                         (5, 0xbf88_0002), (6, 0x7e00_026a), (7, 0xbefe_036b)] {
            let mut changed = words;
            changed[k] = bad;
            assert!(check(&changed).is_err(), "accepted invalid instruction {k}");
        }
    }

    #[test]
    fn forward_scc_join_can_supply_a_multiply_operand() {
        let words = [
            0x7e10_0200, // v8 = s0
            0xbf84_0001, // s_cbranch_scc0 skips replacement
            0x7e10_0201, // v8 = s1
            0x7e02_0202, // v1 = s2
            0x100c_1101, // v_mul_f32 v6, v1, v8
            0x7eca_0506, // v_readfirstlane_b32 s101, v6
            0xbf81_0000,
        ];
        let p = prog(&words);
        assert_eq!(p.ins[4].name, "v_mul_f32");
        assert_eq!(prove_same_epoch_sel(&p, 5, true), Ok(()));
        assert!(prove_same_epoch(&p, 5).is_err());
        // Neither incoming definition nor the sibling operand may depend on v2.
        for (pos, varying) in [(0, 0x7e10_0302), (2, 0x7e10_0302), (3, 0x7e02_0302)] {
            let mut bad = words;
            bad[pos] = varying;
            assert!(prove_same_epoch_sel(&prog(&bad), 5, true).is_err(), "varying definition at {pos}");
        }
    }

    #[test]
    fn reciprocal_of_scalar_divisor_is_uniform() {
        // weathering VS 0-6954 @0x7c..0xac: v6 = cvt(s9); rcp_iflag; mul 0x4f7ffffe; cvt_u32; readfirstlane
        let p = prog(&[0x7e0c_0c09, 0x7e0c_5706, 0x100c_0cff, 0x4f7f_fffe, 0x7e0c_0f06, 0x7ed6_0506, 0xbf81_0000]);
        assert_eq!(prove_first_lane(&p, 0, 4), Ok(()));
    }

    /// TL_PS_PBR_MATERIAL_STANDARD_01f53428 (dis/tl.bin) 0x384..0x3c4 verbatim: `s_mov_b32 exec_lo, vcc_lo`;
    /// v56 = 0; s_buffer_load s[62:63]; v5 = s63 - s62 and v0 = s62 * s63 (SDWA, S0/S1 SGPR sources); ...;
    /// v_readfirstlane s63, v0; v_readfirstlane s72, v5.
    const TL_EPOCH: [u32; 15] = [
        0xbefe036a, 0x7e700280, 0xf4240fa4, 0xfa000034, 0xbf8cc07f, 0x080a7cf9, 0x8686063f, 0x10007ef9, 0x8686063e,
        0xbe86037c, 0xb07c0000, 0xf4041a82, 0xfa000128, 0xd5410106, 0x00fa0b37,
    ];

    fn tl_epoch(extra: &[u32]) -> Program {
        let mut w = TL_EPOCH.to_vec();
        w.extend_from_slice(extra);
        w.extend([0xbf81_0000]);
        prog(&w)
    }

    #[test]
    fn tiled_lighting_same_epoch_scalar_sdwa_reads_are_uniform() {
        // + 0x3c0 v_readfirstlane_b32 s63, v0; 0x3c4 v_readfirstlane_b32 s72, v5 (the words of tl.bin)
        let p = tl_epoch(&[0x7e7e0500, 0x7e900505]);
        let (r0, r1) = (p.ins.len() - 3, p.ins.len() - 2);
        assert_eq!(p.ins[r1].name, "v_readfirstlane_b32");
        assert_eq!(prove_same_epoch(&p, r0), Ok(()));
        assert_eq!(prove_same_epoch(&p, r1), Ok(()));
        // the old entry rule refuses: the EXEC write at 0x384 precedes the read
        assert!(prove_first_lane(&p, 0, r1).unwrap_err().contains("EXEC"));
    }

    #[test]
    fn same_epoch_refuses_exec_write_between_definition_and_read() {
        // s_mov_b32 exec_lo, vcc_lo between the SDWA definitions and the read
        let p = tl_epoch(&[0xbefe036a, 0x7e900505]);
        assert!(prove_same_epoch(&p, p.ins.len() - 2).unwrap_err().contains("same-epoch"));
        // a per-lane VGPR leaf (v_mov_b32 v5, v1 instead of the SDWA scalar subtract) stays refused
        let mut w = TL_EPOCH.to_vec();
        w[5] = 0x7e0a_0301;
        w[6] = 0x7e00_0000; // v_nop (keeps the word count)
        w.extend([0x7e900505, 0xbf81_0000]);
        let p = prog(&w);
        assert!(prove_same_epoch(&p, p.ins.len() - 2).is_err());
    }

    /// TL 0x400..0x458 (the arm body after the 0x3fc execz skip): the slice of `v_readfirstlane_b32 s7, v6` goes
    /// through `v_cndmask_b32 v6, s107, v6` selecting on the SDWA compare `v_cmp_neq_f32 vcc, -1, s7` (0x438).
    #[test]
    fn select_on_a_scalar_compare_is_uniform_only_with_select() {
        let p = prog(&[
            0x7e0002ff, 0xc47a0000, 0xf40c0201, 0xfa000780, 0xf40c0401, 0xfa0011a0, 0xbf8cc07f, 0xf0000108, 0x00020414,
            0xf0000108, 0x00040514, 0xf40001de, 0xfa000930, 0xbf8cc07f, 0x7c1a0ef9, 0x868600f3, 0x7e0c0207, 0xf4001ade,
            0xfa00074c, 0xbe86037e, 0xbf8cc07f, 0x020c0c6b, 0x7e0e0506, 0xbf810000,
        ]);
        let at = p.ins.len() - 2;
        assert_eq!(p.ins[at].name, "v_readfirstlane_b32");
        assert!(prove_same_epoch(&p, at).is_err(), "cndmask is not lane-local without the select rule");
        assert_eq!(prove_same_epoch_sel(&p, at, true), Ok(()));
    }

    #[test]
    fn wave32_mask_proof_keeps_the_adjacent_compare_result() {
        // PS6119 0528 and 0550 compare scalar operands into s12 and s107.
        // 0560 compares the per-lane input v4 into VCC_LO before the OR.
        let check = |middle: &[u32], wave32| {
            let mut words = vec![0x7c02_d4f9, 0x8686_8c06, 0x7c08_d4f9, 0x8686_eb07];
            words.extend_from_slice(middle);
            words.extend([
                0x886b_6b0c, // s_or_b32 s107, s12, s107
                0xd501_0004, 0x01ac_0cf2, // v_cndmask_b32 v4, 1, s6, s107
                0x7e76_0504, 0xbf81_0000, // v_readfirstlane_b32 s59, v4
            ]);
            let p = prog(&words);
            prove_same_epoch_for_wave(&p, p.ins.len() - 2, true, wave32)
        };
        for compare in [
            &[0x7c02_0880][..], // VOPC, implicit VCC
            &[0x7c02_d4f9, 0x8606_ea04], // SDWA, explicit s106
            &[0x7c02_d4f9, 0x8606_0c04], // SDWA, SD clear selects VCC
            &[0xd4e2_006a, 0x0002_0880], // VOP3 compare, s106
        ] {
            assert_eq!(check(compare, true), Ok(()));
            assert!(check(compare, false).is_err());
        }
        // A varying compare naming either actual operand must still win.
        for compare in [
            [0x7c02_d4f9, 0x8606_eb04], [0x7c02_d4f9, 0x8606_8c04],
            [0xd4e2_006b, 0x0002_0880], [0xd4e2_000c, 0x0002_0880],
        ] {
            assert!(check(&compare, true).is_err());
        }
        assert!(check(&[0xbeeb_0304], true).is_err()); // s_mov_b32 s107, s4 (unknown mask)
    }

    #[test]
    fn per_lane_input_or_exec_change_is_refused() {
        // v_readfirstlane_b32 s107, v6 with v6 never written: hardware per-lane input
        let p = prog(&[0x7ed6_0506, 0xbf81_0000]);
        assert!(prove_first_lane(&p, 0, 0).unwrap_err().contains("entry"));
        // v_cmpx before the read
        let p = prog(&[0x7e0c_0c09, 0x7c38_0080, 0x7ed6_0506, 0xbf81_0000]);
        assert!(prove_first_lane(&p, 0, 2).unwrap_err().contains("EXEC"));
    }
}
