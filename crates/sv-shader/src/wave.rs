//! Logical RDNA lane instructions, separate from the native subgroup transport.
//! Keep all exchanges converged: title EXEC predicates writes, not the exchange.
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::handlers::InstLower;
use crate::sem::{self, Be};
use anyhow::Result;

mod projection;
pub(crate) mod reduce;
mod spill;
mod uniform;
mod waterfall;
pub use projection::exec_summary_public as exec_summary;
pub use projection::exec_trace_public as exec_trace;
pub use projection::prove_shape_why_public as prove_why;
pub(crate) use projection::{Projection, derivative_free_sample, prove_shape, prove_shape_why, spill_slot, wqm_span};
pub(crate) use spill::{SpillPlan, relative_preheaders};
pub(crate) use waterfall::{dead_waterfall_and, normalize_remaining, waterfall_compare, waterfall_read};
pub(crate) use uniform::proven_for_planner as uniform_read_proven;
pub(crate) use uniform::lane_function;
#[allow(unused_imports)]
pub(crate) use uniform::prove_same_epoch as uniform_same_epoch;
pub(crate) use uniform::prove_same_epoch_for_wave as uniform_same_epoch_sel;

/// Dev-tool entry (`exec_probe`, r388): enable the per-invocation scalar model on this thread (the lowering's last
/// retry; see `exec::plan::per_invocation_scalars`).
pub fn set_per_invocation_scalars(on: bool) {
    std::mem::forget(crate::exec::PerInvocationScalars::enable(on));
}
/// EXEC narrowing/widening classifier and VGPR may-write runs (shared with the EXEC model, r35-b3).
#[allow(unused_imports)]
pub(crate) use spill::{ExecEffect, bank_access, exec_effect, vgpr_writes};

/// Dev-tool entry (`exec_probe`, r388): rewrite the Wave64 reduction idioms of `prog` as the lowering's retry does
/// (`reduce`), returning its notes or the refused candidate.
pub fn reduce_rewrite(prog: &mut Program) -> Result<Vec<String>> {
    reduce::rewrite(prog)
}

/// Dev-tool entry (`exec_probe`, r38-e1): spill banks the CFG proof refuses, as `bank@pc: reason`.
pub fn spill_refusals(stage: crate::api::Stage, prog: &Program) -> Vec<String> {
    let Ok(cfg) = crate::cfg::build(prog) else { return vec!["cfg does not build".into()] };
    let covered = prog.ins.iter().position(|i| i.name == "s_endpgm").map_or_else(Default::default, |end| {
        let banks: std::collections::BTreeSet<u32> = prog.ins[..=end].iter().filter_map(|i| spill_slot(i, false).map(|s| s.0)).collect();
        crate::exec::spill_cover(prog, end, projection::wqm_span(stage, prog, end), stage != crate::api::Stage::Pixel, &banks)
    });
    let plan = spill::prove_with(prog, &cfg, false, &covered);
    plan.refused.iter().map(|(b, (at, why))| format!("v{b}@{:#x}: {why}", prog.ins[*at].pc)).collect()
}

/// r42-h2 (reflection): proven constant-lane spill ops of `prog`, instruction index -> (bank, slot). The same CFG
/// proof and EXEC lane-set cover as [`spill_refusals`]; reflection forwards SGPR provenance through these slots.
pub(crate) fn proven_spill_ops(stage: crate::api::Stage, prog: &Program, wave32: bool) -> std::collections::BTreeMap<usize, (u32, u32)> {
    spill_proof(stage, prog, wave32).ops
}

/// The full proof behind [`proven_spill_ops`], including the refused banks and their reasons (r63-desc:
/// reflection names the unproven bank when a descriptor operand is a reload from it).
pub(crate) fn spill_proof(stage: crate::api::Stage, prog: &Program, wave32: bool) -> SpillPlan {
    if !prog.ins.iter().any(projection::exchange) {
        return Default::default();
    }
    let Ok(cfg) = crate::cfg::build(prog) else { return Default::default() };
    let covered = prog.ins.iter().position(|i| i.name == "s_endpgm").map_or_else(Default::default, |end| {
        let banks: std::collections::BTreeSet<u32> = prog.ins[..=end].iter().filter_map(|i| spill_slot(i, wave32).map(|s| s.0)).collect();
        crate::exec::spill_cover(prog, end, projection::wqm_span(stage, prog, end), stage != crate::api::Stage::Pixel, &banks)
    });
    spill::prove_with(prog, &cfg, wave32, &covered)
}

fn spill_plan<'c>(cx: &'c Ctx<'_>) -> Option<&'c SpillPlan> {
    cx.scratch.get(spill::KEY).and_then(|v| v.downcast_ref::<SpillPlan>())
}

fn proven_spill(cx: &Ctx<'_>, idx: usize) -> Option<(u32, u32)> {
    spill_plan(cx).and_then(|p| p.ops.get(&idx).copied())
}

/// The CFG proof permits ordinary VGPR reuse of this spill bank in disjoint live ranges.
pub(crate) fn proven_spill_bank(cx: &Ctx<'_>, bank: u32) -> bool {
    spill_plan(cx).is_some_and(|p| p.banks.contains(&bank))
}

fn lower_spill(cx: &mut Ctx<'_>, idx: usize, i: &Inst, bank: u32, slot: u32) -> Result<()> {
    if i.name == "v_readlane_b32" {
        cx.spill_read_into(bank, slot, i.w[0] & 255);
    } else {
        let raw = i.vop3_src_raw(0);
        if let Ok(Src::S(r)) = src9(raw, i.lit()) {
            if cx.spill_mask_word(bank, slot, r) {
                return Ok(());
            }
        }
        let value = operand(cx, idx, i, raw, true)?;
        cx.set_spill(bank, slot, value);
    }
    Ok(())
}

/// Exact reason a lane instruction still needs the Wave64 model (appended to the `require_workgroup_wave` why).
fn wave64_reason(cx: &Ctx<'_>, prog: &Program, idx: usize) -> String {
    let i = &prog.ins[idx];
    match i.name {
        "v_readfirstlane_b32" => {
            let vertex = matches!(cx.input.stage, crate::api::Stage::Vertex | crate::api::Stage::Primitive);
            let why = if cx.input.stage == crate::api::Stage::Pixel && prog.ins.iter().any(|x| x.name == "s_wqm_b64") {
                "pixel stage (helper lanes)".to_string()
            } else {
                uniform::prove_first_lane(prog, uniform::entry_start(prog, vertex), idx).err().unwrap_or_else(|| "uniform value, but the rest of the program is not lane-local".into())
            };
            format!("{} at {:#x}: {why}", i.name, i.pc)
        }
        "v_writelane_b32" | "v_readlane_b32" => {
            let bank = if i.name == "v_writelane_b32" { i.w[0] & 0xff } else { i.vop3_src_raw(0).wrapping_sub(256) };
            match spill_plan(cx).and_then(|p| p.refused.get(&bank)) {
                Some((at, why)) => format!("{} at {:#x}: spill bank v{bank} not proven at {:#x}: {why}", i.name, i.pc, prog.ins[*at].pc),
                None => format!("{} at {:#x}: not a constant-lane scalar spill", i.name, i.pc),
            }
        }
        // r44-k3: the lane-local projection's own refusal (first instruction it could not prove), not just the mnemonic
        n => match projection::prove_shape_why(cx.input.stage, cx.input.wave32, prog, cx.allow_quad_loops) {
            Err((at, why)) => format!("{n}: lane-local projection refused at {:#x}: {why}", prog.ins.get(at).map_or(0, |i| i.pc)),
            Ok(_) => n.to_string(),
        },
    }
}

pub struct Wave;
pub static HANDLER: Wave = Wave;

fn operand(cx: &mut Ctx, idx: usize, i: &Inst, raw: u32, scalar: bool) -> Result<u32> {
    let src = src9(raw, i.lit()).map_err(|e| cx.unsupported(idx, e.to_string()))?;
    if scalar && matches!(src, Src::V(_)) {
        return Err(cx.unsupported(idx, "lane selector/value must be wave-uniform"));
    }
    Ok(cx.src(src))
}

fn read_vgpr(cx: &mut Ctx, idx: usize, raw: u32) -> Result<u32> {
    if !(256..512).contains(&raw) {
        return Err(cx.unsupported(idx, "lane exchange requires a VGPR; LDS-direct is separate"));
    }
    Ok(cx.v(raw - 256))
}

/// The two halves must be kept separate. The low contribution saturates at
/// 32 for lanes >= 32; high is identically zero for Wave32.
fn mbcnt<B: Be>(b: &mut B, high: bool, lane: B::V, mask: B::V, seed: B::V) -> B::V {
    let zero = b.k(0);
    let all = b.k(u32::MAX);
    let thirty_two = b.k(32);
    let lower_half = b.ult(lane, thirty_two);
    let rem = b.sub(lane, thirty_two);
    let count = if high {
        b.sel(lower_half, zero, rem)
    } else {
        lane
    };
    let one = b.k(1);
    let shift = b.shl(one, count);
    let prefix = b.sub(shift, one);
    let prefix = if high {
        prefix
    } else {
        b.sel(lower_half, prefix, all)
    };
    let bits = b.and(mask, prefix);
    let n = b.popc(bits);
    b.add(seed, n)
}

fn same_row<B: Be>(b: &mut B, lo: B::V, hi: B::V, lane: B::V) -> B::V {
    let k7 = b.k(7);
    let k8 = b.k(8);
    let k15 = b.k(15);
    let k2 = b.k(2);
    let row_mask = b.k(!15);
    let index = b.and(lane, k15);
    let is_low = b.ult(index, k8);
    let word = b.sel(is_low, lo, hi);
    let within = b.and(index, k7);
    let shift = b.shl(within, k2);
    let nibble = b.shr(word, shift);
    let nibble = b.and(nibble, k15);
    let row = b.and(lane, row_mask);
    b.or(row, nibble)
}

fn swizzle<B: Be>(b: &mut B, lane: B::V, pattern: u16) -> B::V {
    if pattern & 0xe000 == 0xe000 {
        let mask = u32::from(pattern & 31);
        let keep = b.k(!31 | mask);
        let kept = b.and(lane, keep);
        if mask == 31 {
            return kept;
        }
        let shift = b.k(27 + mask.count_ones());
        let reversed = b.brev(lane);
        let low = b.shr(reversed, shift);
        b.or(kept, low)
    } else if pattern & 0xc000 == 0xc000 {
        let mask = u32::from(pattern & 31);
        let rotate = u32::from(pattern >> 5 & 31);
        let delta = if pattern & (1 << 10) != 0 {
            (32 - rotate) & 31
        } else {
            rotate
        };
        let amount = b.k(delta);
        let keep = b.k(!31 | mask);
        let mov = b.k(!mask & 31);
        let kept = b.and(lane, keep);
        let shifted = b.add(lane, amount);
        let moved = b.and(shifted, mov);
        b.or(kept, moved)
    } else if pattern & 0x8000 != 0 {
        let k1 = b.k(1);
        let k3 = b.k(3);
        let keep = b.k(!3);
        let table = b.k(u32::from(pattern & 0xff));
        let within = b.and(lane, k3);
        let shift = b.shl(within, k1); // two bits per selector
        let select = b.shr(table, shift);
        let select = b.and(select, k3);
        let base = b.and(lane, keep);
        b.or(base, select)
    } else {
        let and = b.k(u32::from(pattern & 31));
        let or = b.k(u32::from((pattern >> 5) & 31));
        let xor = b.k(u32::from((pattern >> 10) & 31));
        let keep = b.k(!31);
        let v = b.and(lane, and);
        let v = b.or(v, or);
        let v = b.xor(v, xor);
        let base = b.and(lane, keep);
        b.or(base, v)
    }
}

impl InstLower for Wave {
    fn name(&self) -> &'static str {
        "wave"
    }

    fn claims(&self, i: &Inst) -> bool {
        matches!(
            i.name,
            "v_readlane_b32"
                | "v_writelane_b32"
                | "v_readfirstlane_b32"
                | "v_mbcnt_lo_u32_b32"
                | "v_mbcnt_hi_u32_b32"
                | "v_permlane16_b32"
                | "v_permlanex16_b32"
                | "ds_swizzle_b32"
                | "s_wqm_b32"
                | reduce::NAME
        )
    }

    fn prepare(&self, cx: &mut Ctx<'_>, prog: &Program) -> Result<()> {
        if let Some(plan) = cx.exec_plan() {
            if !(plan.preds.is_empty() && plan.kill_exits.is_empty() && plan.quad_any.is_empty() && plan.word_copies.is_empty()) {
                let s = plan.summary();
                cx.note(s);
            }
        }
        // Constant-lane SGPR spills are private scalars in every wave model (see `spill`).
        if prog.ins.iter().any(projection::exchange) {
            let cfg = crate::cfg::build(prog)?;
            let covered = cx.exec_plan().map(|p| p.covered_banks.clone()).unwrap_or_default();
            let plan = spill::prove_with(prog, &cfg, cx.wave32, &covered);
            if !plan.banks.is_empty() {
                cx.note(format!(
                    "scalar spill banks {:?}: {} constant-lane v_writelane/v_readlane lowered as private scalars",
                    plan.banks,
                    plan.ops.len()
                ));
            }
            cx.scratch.insert(spill::KEY, Box::new(plan));
        }
        if cx.wave == crate::api::WaveModel::Workgroup
            && cx.compute_lanes() < crate::wave64::width(cx.wave32)
        {
            let cfg = crate::cfg::build(prog)?;
            crate::wave64::validate_readlanes(cx, &cfg, |cx, idx| proven_spill(cx, idx).is_some())?;
        }
        if !cx.input.wave32 {
            for (idx, i) in prog.ins.iter().enumerate() {
                if proven_spill(cx, idx).is_some() || i.name == reduce::NAME {
                    // r388: the synthetic wave reduction is lowered natively in every non-Workgroup model
                    continue;
                }
                // Compare/carry operations ballot their lane bits as well.
                if (self.claims(i) || projection::mask_producer(i)) && !cx.projects_wave() {
                    let reason = wave64_reason(cx, prog, idx);
                    cx.require_workgroup_wave(i.name)
                        .map_err(|e| cx.unsupported(idx, format!("{e}; {reason}")))?;
                    break;
                }
            }
        }
        if let Some((idx, _)) = prog.ins.iter().enumerate().find(|(_, i)| i.name == "s_wqm_b32" && !cx.has_wave32_wqm()) {
            let why = if cx.input.stage == crate::api::Stage::Pixel && cx.wave32 {
                projection::prove_shape_why_public(cx.input.stage, true, prog).err()
                    .unwrap_or_else(|| "Wave32 WQM needs the projected fragment wave model".into())
            } else {
                "s_wqm_b32 is only lowered in a proven Wave32 fragment quad".into()
            };
            return Err(cx.unsupported(idx, why));
        }
        if cx.input.stage == crate::api::Stage::Pixel && !cx.projects_wave() {
            if let Some((idx, _)) = prog.ins.iter().enumerate().find(|(_, i)| i.name == "s_wqm_b64") {
                return Err(cx.unsupported(idx, "fragment WQM needs a proven straight-line exact/whole/exact helper region"));
            }
        }
        Ok(())
    }

    fn finish(&self, cx: &mut Ctx<'_>) -> Result<()> {
        cx.verify_wave_projection()
    }

    fn lower(&self, cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
        let dst = i.w[0] & 255;
        if let Some((bank, slot)) = proven_spill(cx, idx) {
            // SGPR spill slot: a private scalar, EXEC-independent like the hardware lane write/read.
            return lower_spill(cx, idx, i, bank, slot);
        }
        match i.name {
            reduce::NAME => return reduce::lower(cx, idx, i),
            "v_readfirstlane_b32" if i.enc == Enc::VOP1 && i.nw == 1 => {
                let value = read_vgpr(cx, idx, i.w[0] & 511)?;
                let first = if cx.projects_wave() {
                    // Proven wave-uniform (`uniform`): every invocation was active at each definition and
                    // holds the first active lane's value itself.
                    if !cx.projected_uniform_read(idx) {
                        return Err(cx.unsupported(idx, "readfirstlane in a lane-local projection without a uniformity proof"));
                    }
                    value
                } else {
                    cx.read_first_lane(value)
                };
                cx.set_s((i.w[0] >> 17) & 127, first);
            }
            "v_readlane_b32" | "v_writelane_b32" if i.enc == Enc::VOP3 => {
                let read = i.name == "v_readlane_b32";
                if i.w[0] & 0xff00 != 0 || i.w[1] >> 27 != 0 || (read && dst >= 128) {
                    return Err(cx.unsupported(idx, "readlane/writelane modifiers or destination"));
                }
                if cx.projects_wave() {
                    let (bank, slot) = projection::spill_slot(i, cx.wave32)
                        .ok_or_else(|| cx.unsupported(idx, "unproven scalar spill lane"))?;
                    return lower_spill(cx, idx, i, bank, slot);
                }
                if read && crate::wave64::proven_zero_readlane(cx, idx) {
                    let zero = cx.b.k(0);
                    cx.set_s(dst, zero);
                    return Ok(());
                }
                let selector = operand(cx, idx, i, i.vop3_src_raw(1), true)?;
                let mask = cx.b.k(if cx.input.wave32 { 31 } else { 63 });
                let selected = cx.b.and(selector, mask);
                if read {
                    let value = read_vgpr(cx, idx, i.vop3_src_raw(0))?;
                    let value = cx.read_lane(value, selected);
                    cx.set_s(dst, value);
                } else {
                    let value = operand(cx, idx, i, i.vop3_src_raw(0), true)?;
                    let lane = cx.lane_id();
                    let is_target = cx.b.eq(lane, selected);
                    let old = cx.v(dst);
                    let value = cx.b.sel(is_target, value, old);
                    cx.set_v_unmasked(dst, value);
                }
            }
            "v_mbcnt_lo_u32_b32" | "v_mbcnt_hi_u32_b32" if i.enc == Enc::VOP3 => {
                if i.w[0] & 0xff00 != 0 || i.w[1] >> 27 != 0 {
                    return Err(cx.unsupported(idx, "modified mbcnt"));
                }
                let a = operand(cx, idx, i, i.vop3_src_raw(0), false)?;
                let seed = operand(cx, idx, i, i.vop3_src_raw(1), false)?;
                let lane = cx.lane_id();
                let value = mbcnt(&mut cx.b, i.name == "v_mbcnt_hi_u32_b32", lane, a, seed);
                cx.set_v(dst, value);
            }
            "v_permlane16_b32" | "v_permlanex16_b32" if i.enc == Enc::VOP3 => {
                if i.w[0] & 0xe7_00 != 0 || i.w[1] >> 27 != 0 {
                    return Err(cx.unsupported(idx, "modified permlane"));
                }
                let fi = i.w[0] & (1 << 11) != 0;
                let bound = i.w[0] & (1 << 12) != 0;
                let value = read_vgpr(cx, idx, i.vop3_src_raw(0))?;
                let lo = operand(cx, idx, i, i.vop3_src_raw(1), true)?;
                let hi = operand(cx, idx, i, i.vop3_src_raw(2), true)?;
                let lane = cx.lane_id();
                let (lo_exec, hi_exec) = cx.s64(126);
                let (source, valid, write) = if i.name == "v_permlanex16_b32" {
                    let x = sem::permlanex16_resolve(
                        &mut cx.b,
                        lo,
                        hi,
                        fi,
                        bound,
                        lane,
                        [lo_exec, hi_exec],
                    );
                    (x.src, x.valid, x.wen)
                } else {
                    let src = same_row(&mut cx.b, lo, hi, lane);
                    let enabled = sem::exec_bit(&mut cx.b, [lo_exec, hi_exec], src);
                    let valid = if fi { cx.b.k(1) } else { enabled };
                    let write = if bound { cx.b.k(1) } else { valid };
                    (src, valid, write)
                };
                let shuffled = cx.read_lane(value, source);
                let zero = cx.b.k(0);
                let result = cx.b.sel(valid, shuffled, zero);
                let old = cx.v(dst);
                let result = cx.b.sel(write, result, old);
                cx.set_v(dst, result);
            }
            "ds_swizzle_b32" if i.enc == Enc::DS => {
                let pattern = i.w[0] as u16;
                if i.w[0] & (1 << 17) != 0 {
                    return Err(cx.unsupported(idx, "GDS is not a DS swizzle target"));
                }
                let lane = cx.lane_id();
                let source = swizzle(&mut cx.b, lane, pattern);
                let value = cx.v(i.w[1] & 255);
                let (lo, hi) = cx.s64(126);
                let active = sem::exec_bit(&mut cx.b, [lo, hi], source);
                let shuffled = cx.read_lane(value, source);
                let zero = cx.b.k(0);
                let result = cx.b.sel(active, shuffled, zero);
                cx.set_v(i.w[1] >> 24, result);
            }
            _ => return Err(cx.unsupported(idx, "unsupported lane instruction encoding")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu::Cpu;

    #[test]
    fn mask_count_never_wraps_at_half_boundary() {
        let mut b = Cpu;
        let lo = 0x80000001;
        let hi = 0x80000001;
        for (lane, rank) in [(0, 0), (1, 1), (31, 1), (32, 2), (33, 3), (63, 3)] {
            let n = mbcnt(&mut b, false, lane, lo, u32::MAX);
            let total = mbcnt(&mut b, true, lane, hi, n);
            assert_eq!(total, u32::MAX.wrapping_add(rank));
        }
    }

    #[test]
    fn swizzle_stays_inside_physical_half() {
        let mut b = Cpu;
        for lane in 0..64 {
            assert_eq!(swizzle(&mut b, lane, 31), lane); // identity bit mask
            assert_eq!(swizzle(&mut b, lane, 0x801b), lane ^ 3); // reverse quad
            assert_eq!(
                swizzle(&mut b, lane, 0xc020),
                (lane & 32) | ((lane + 1) & 31)
            );
            assert_eq!(swizzle(&mut b, lane, 0xe01f), lane); // reverse zero bits
        }
    }
}
