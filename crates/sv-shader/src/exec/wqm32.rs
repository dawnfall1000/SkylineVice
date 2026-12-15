//! Wave32 fragment EXEC algebra for the whole-quad proof. The low EXEC word and
//! every proven mask SGPR holds one invocation bit, never a numeric packed word.
//! Unlike Wave64 masks, a mask register can be odd (including VCC_HI); its
//! neighboring SGPR can still hold an unrelated value.
use crate::ctx::{Ctx, EXEC};
use crate::decode::{Enc, Inst, Src, src9};

use super::super::{Alg, Bin, Kind, LaneBits, Opnd, Save, bit, eval};
use super::{Arm, FALSE, Scc, St, TRUE, Walker, Why};

pub(super) fn decode(i: &Inst) -> Option<(Kind, u32, Option<Opnd>, Option<Opnd>)> {
    let (k, enc) = match i.name {
        "s_mov_b32" => (Kind::Mov, Enc::SOP1),
        "s_not_b32" => (Kind::Not, Enc::SOP1),
        "s_and_b32" => (Kind::Bin(Bin::And), Enc::SOP2),
        "s_or_b32" => (Kind::Bin(Bin::Or), Enc::SOP2),
        "s_andn2_b32" => (Kind::Bin(Bin::AndN2), Enc::SOP2),
        "s_orn2_b32" => (Kind::Bin(Bin::OrN2), Enc::SOP2),
        "s_nand_b32" => (Kind::Bin(Bin::Nand), Enc::SOP2),
        "s_nor_b32" => (Kind::Bin(Bin::Nor), Enc::SOP2),
        "s_and_saveexec_b32" => (Kind::Save(Save::And), Enc::SOP1),
        "s_orn2_saveexec_b32" => (Kind::Save(Save::OrN2), Enc::SOP1),
        "s_andn1_saveexec_b32" => (Kind::Save(Save::AndN1), Enc::SOP1),
        "s_cselect_b32" => (Kind::CSelect, Enc::SOP2),
        _ => return None,
    };
    if i.enc != enc {
        return None;
    }
    let operand = |raw| match src9(raw, i.lit()).ok()? {
        Src::S(r) if r <= 107 || r == EXEC => Some(Opnd::Pair(r)),
        Src::K(0, _) => Some(Opnd::Const(false)),
        Src::K(u32::MAX, _) => Some(Opnd::Const(true)),
        _ => None,
    };
    let d = i.sdst7();
    if !(d <= 107 || d == EXEC && !matches!(k, Kind::Save(_))) {
        return None;
    }
    Some((
        k,
        d,
        operand(i.w[0] & 255),
        (enc == Enc::SOP2)
            .then(|| operand(i.w[0] >> 8 & 255))
            .flatten(),
    ))
}

/// The only unconditional helper expansion is that of entry coverage in a
/// rasterizer-created quad. Later expansions may also broadcast a narrowed mask.
/// Before expansion allow scalar lane spills but no ordinary VGPR operations.
/// Helpers must read rasterizer inputs or definitions made after expansion.
pub(crate) fn span(ins: &[Inst]) -> Option<crate::exec::WqmSpan> {
    let expand = ins.iter().position(|i| i.name == "s_wqm_b32")?;
    let i = &ins[expand];
    if i.enc != Enc::SOP1 || i.sdst7() != EXEC || i.w[0] & 255 != EXEC {
        return None;
    }
    let save = ins[..expand].iter().rposition(|i| {
        // PS5116 saves EXEC directly to a scalar spill slot. The walker
        // tracks its mask value through subsequent writes and reloads.
        (i.name == "s_mov_b32" && i.enc == Enc::SOP1 && i.sdst7() <= 107 && i.w[0] & 255 == EXEC)
            || (i.name == "v_writelane_b32"
                && crate::wave::spill_slot(i, true).is_some()
                && i.vop3_src_raw(0) == EXEC)
    })?;
    if ins[..expand].iter().any(|i| {
        let null_export = i.enc == Enc::EXP && i.w[0] & 0x3ff == 0x90;
        let spill = crate::wave::spill_slot(i, true).is_some();
        !(null_export
            || spill
            || matches!(
                i.enc,
                Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SOPP | Enc::SMEM
            ))
            || crate::regs::access(i).is_none_or(|a| a.writes_s(EXEC) || a.writes_s(EXEC + 1))
            || i.name.starts_with("s_cbranch")
            || i.name == "s_branch"
    }) {
        return None;
    }
    // Use the extended-WQM form: the planner follows each exact restore and
    // subsequent narrowing, rather than blindly executing a lexical interval.
    Some(crate::exec::WqmSpan {
        save,
        expand,
        restore: expand,
    })
}

pub(crate) fn lower(cx: &mut Ctx<'_>, i: &Inst) -> bool {
    let Some((k, d, x, y)) = decode(i) else {
        return false;
    };
    // Admission picks the operations; no lexical opcode-only guesses across
    // joins where an ordinary scalar can reuse the same SGPR.
    if !cx
        .exec_plan()
        .is_some_and(|p| p.word_masks.contains(&cx.cur))
    {
        return false;
    }
    let a = bit(cx, x);
    let b = bit(cx, y);
    let e = cx.mask_bit(EXEC);
    let sc = if k == Kind::CSelect {
        cx.scc()
    } else {
        cx.b.ku(0)
    };
    let out = eval(&mut LaneBits(cx), k, a, b, e, sc);
    cx.store_projected_mask(d, out.dst);
    if let Some(e) = out.exec {
        cx.store_projected_mask(EXEC, e);
    }
    if super::super::writes_scc(k) {
        cx.mark_scc_wave_wide();
    }
    true
}

/// Adapt the shared register model (which defaults to Wave64) only where
/// the Wave32 ISA writes a mask word. In particular implicit compare/carry
/// destinations write VCC_LO, not an unrelated scalar in VCC_HI.
pub(super) fn access(i: &Inst, a: &mut crate::regs::Access, per_half: bool) {
    // r388 follow-up 6 (per-invocation model only): a Wave32 lane-mask operand is ONE SGPR. The shared model reads
    // the pair (implicit VCC of VOP2 v_cndmask / carry-in / VOPC sources, the VOP3 mask src2, EXEC) on vector
    // instructions; the high word is not read unless it is also an explicit operand. Liveness (and so the class
    // check at loop headers / joins) then sees s106 and s107 separately.
    if per_half && super::is_vector(i.enc) {
        let mut explicit: Vec<u32> = vec![];
        let mut mask_src2 = None;
        match i.enc {
            Enc::VOP3 | Enc::VOP3P => {
                for k in 0..3 {
                    explicit.push(i.vop3_src_raw(k));
                }
                let mask_reader = ["v_cndmask", "v_addc", "v_subb", "v_add_co_ci", "v_sub_co_ci", "v_subrev_co_ci", "v_div_fmas"]
                    .iter()
                    .any(|p| i.name.starts_with(p));
                if mask_reader && i.enc == Enc::VOP3 {
                    // the mask operand itself is read (its low word); only its high neighbour is dropped
                    mask_src2 = Some(i.vop3_src_raw(2));
                }
            }
            Enc::VOP1 | Enc::VOP2 | Enc::VOPC => match i.dpp_sdwa() {
                Some((249, w1)) => {
                    if (w1 >> 23) & 1 == 1 {
                        explicit.push(w1 & 0xff);
                    }
                    if (w1 >> 31) & 1 == 1 {
                        explicit.push((i.w[0] >> 9) & 0xff);
                    }
                }
                Some(_) => {}
                None => explicit.push(i.w[0] & 0x1ff),
            },
            _ => {}
        }
        let mut highs = vec![crate::ctx::VCC + 1, EXEC + 1];
        if let Some(m) = mask_src2.filter(|&m| m < crate::ctx::VCC) {
            highs.push(m + 1);
        }
        for hi in highs {
            // an explicit operand (the VOP3 mask src2 included) naming this register itself keeps the read
            if !explicit.contains(&hi) {
                a.sread &= !(1u128 << hi);
            }
        }
    }
    if i.enc == Enc::SOP1 && i.name.ends_with("saveexec_b32") {
        a.sread &= !(1u128 << (EXEC + 1));
        a.swrite = 1u128 << EXEC | 1u128 << i.sdst7();
    }
    if super::is_vector(i.enc) && a.swrite.count_ones() == 2 {
        let d = a.swrite.trailing_zeros();
        if a.swrite == 3u128 << d {
            a.swrite = 1u128 << d;
        }
    }
    if i.name.starts_with("s_cbranch_vcc") {
        a.sread &= !(1u128 << (crate::ctx::VCC + 1));
    }
}

impl Walker<'_> {
    // Predicated diamonds emit selects, but actual loops introduce independently
    // executing dynamic instances. Keep exchanges out of and before any loop,
    // and after no trap/termination on the emitted path.
    pub(super) fn linear_prefix32(&self, idx: usize) -> bool {
        self.loop_back.range(..idx).all(|(&head, backs)| {
            backs.len() == 1 && backs[0] < idx && self.plan.waterfall_once.get(&head) == Some(&backs[0])
                && self.plan.erased.contains(&backs[0])
        }) && !self.ins[..idx].iter().any(|op| matches!(op.name, "s_trap" | "s_endpgm"))
    }

    fn quad_site32(&self, idx: usize, arm: Arm) -> bool {
        arm.id.is_none() && !arm.per_lane && self.loop_stack.is_empty()
            && self.linear_prefix32(idx)
    }

    // PS3302 33C..35C. Linearized arms run the broadcast in all four
    // invocations. pixel_quad broadcasts lane_active (EXEC and the arm
    // predicate) and applies the inactive-source and bound-control rules.
    // A uniform loop executes the same dynamic instance in every lane.
    // loop_attempt retries the walk without linear=true if any subsequent
    // exit or back edge proves varying. Never admit a single-trip waterfall
    // here, where a neighbour could be active on a different iteration.
    pub(super) fn predicated_quad32(&self, idx: usize, i: &Inst, arm: Arm) -> bool {
        // This also covers a partial EXEC after a merge (PS5197 6C84).
        // pixel_quad applies the source EXEC bit independently of arm_vars.
        self.wave32 && (arm.id.is_some() || (!arm.per_lane && self.plan.loops.range(..idx).next().is_some()))
            && self.wqm.is_some_and(|w| idx > w.expand)
            && crate::wave32_dpp::is_quad(i)
            && self.loop_stack.iter().all(|l| l.participants || (l.linear && !l.varying && l.once.is_none() && l.quad.is_none()))
            // Quad broadcasts after a structured merge see all neighbours
            // again. No branch in a planned loop can bypass its merge.
            && self.loop_back.range(..idx).all(|(&h, backs)| {
                backs.len() == 1 && ((backs[0] > idx && self.in_loop.contains(&h))
                    || (backs[0] < idx && (self.plan.waterfall_once.get(&h) == Some(&backs[0])
                    || (self.plan.loops.get(&h).is_some_and(|l| l.back == backs[0])
                        && self.plan.back_edges.get(&backs[0]) == Some(&h)))))
            })
            && !self.ins[..idx].iter().any(|op| matches!(op.name, "s_trap" | "s_endpgm"))
    }

    // PS3117 0260..02F8. quad_any broadcasts the same EXEC bit to all
    // four lanes of each quad. Different quads can still disagree, so keep
    // the projected mask intact and use this fact only for derivatives.
    fn reexpanded_quad32(&self, idx: usize, arm: Arm) -> bool {
        let Some(&expand) = self.plan.quad_any.range(..idx).next_back() else {
            return false;
        };
        let w = &self.ins[expand];
        if w.enc != Enc::SOP1 || w.name != "s_wqm_b32" || w.sdst7() != EXEC
            || !self.quad_site32(idx, arm)
        {
            return false;
        }
        // PS3117 03E0..05F4 branches rejoin before the sample at 069C.
        // Check both arms for writes below. Only internal forward jumps
        // can preserve the proof, and no outside edge may bypass the WQM.
        for (j, op) in self.ins.iter().enumerate() {
            if matches!(op.name, "s_setpc_b64" | "s_swappc_b64" | "s_rfe_b64" | "s_call_b64") {
                return false;
            }
            if op.name == "s_branch" || op.name.starts_with("s_cbranch") {
                let target = op.branch_target();
                if expand < j && j < idx {
                    if !self.prog.index_of(target).is_some_and(|t| j < t && t < idx) {
                        return false;
                    }
                } else if w.pc < target && target <= self.ins[idx].pc {
                    return false;
                }
            }
        }
        (expand + 1..idx).all(|j| {
            let op = &self.ins[j];
            // Access omits conditional destinations from definite writes.
            let cmov_exec = op.name.starts_with("s_cmov")
                && op.sdst7() + u32::from(op.name == "s_cmov_b64") >= EXEC;
            !cmov_exec
                && !matches!(op.name, "s_sendmsghalt" | "s_endpgm_saved" | "s_code_end" | "s_sethalt")
                && self.written[j] & (3u128 << EXEC) == 0
                && self.acc[j].is_some_and(|a| !a.writes_s(EXEC) && !a.writes_s(EXEC + 1))
        })
    }

    // PS3117 5AE0..5AF0. pixel_export saves lane_active at the first VM
    // export. The fragment epilogue applies that validity to every MRT.
    fn terminal_mrt_mask32(&self, idx: usize, arm: Arm) -> bool {
        const DONE: u32 = 1 << 11;
        if arm.id.is_some() || arm.per_lane || !self.loop_stack.is_empty()
            || idx + 1 != self.end || self.ins[self.end].name != "s_endpgm"
        {
            return false;
        }
        let mut first = idx;
        while first > 0 && self.ins[first - 1].enc == Enc::EXP {
            first -= 1;
        }
        if first == idx || !crate::io::export(&self.ins[first]).valid_mask {
            return false;
        }
        for j in first..=idx {
            let op = &self.ins[j];
            let e = crate::io::export(op);
            if e.target > 7 || e.mask == 0 || (op.w[0] & DONE != 0) != (j == idx)
                || self.plan.arm_of[j].is_some() || self.exec_at[j] != self.exec_at[idx]
            {
                return false;
            }
        }
        // No path can enter mid-sequence or skip the exports to the end.
        self.ins[..first].iter().all(|op| {
            if op.name == "s_branch" || op.name.starts_with("s_cbranch") {
                let target = op.branch_target();
                return target < self.ins[first].pc || target > self.ins[self.end].pc;
            }
            !matches!(op.name, "s_setpc_b64" | "s_swappc_b64" | "s_rfe_b64" | "s_call_b64")
                && !(op.enc == Enc::EXP && op.w[0] & DONE != 0)
        })
    }

    pub(super) fn check_quad32(
        &mut self,
        idx: usize,
        i: &Inst,
        st: &St,
        arm: Arm,
    ) -> Result<(), Why> {
        let n = i.name;
        let dpp = i.dpp_sdwa().is_some_and(|(tag, _)| tag != 249);
        let derivative = n == "image_get_lod"
            || (n.starts_with("image_sample") || n.starts_with("image_gather"))
                && !crate::wave::derivative_free_sample(n);
        if dpp {
            // Vulkan's Quad Group Operations rules guarantee helper spawning
            // for a statically executed quad broadcast. They do not guarantee
            // that a divergent or cross-quad subgroup operation sees helpers.
            if !self.predicated_quad32(idx, i, arm)
                && (!crate::wave32_dpp::is_quad(i) || st.exec != TRUE || !self.quad_site32(idx, arm)) {
                return Err((idx, format!("{n}: Wave32 fragment DPP needs a converged, whole-quad EXEC site")));
            }
            self.plan.whole_quad_at.insert(idx);
        }
        if derivative && !self.plan.arm_grads.contains_key(&idx) {
            // PS3690 005C..00B0. The planner propagates per_lane through
            // nested branches, so a uniform arm keeps the quad converged.
            // Require full EXEC here, even when a narrower mask was expanded.
            let whole_quad = if arm.id.is_some() {
                st.exec == TRUE && self.wqm.is_some_and(|w| idx > w.expand)
                    && self.loop_back.range(..idx).next().is_none()
                    && !self.ins[..idx].iter().any(|op| matches!(op.name, "s_trap" | "s_endpgm"))
            } else {
                st.exec == TRUE || self.reexpanded_quad32(idx, arm)
            };
            if !whole_quad || arm.per_lane || !self.loop_stack.is_empty() {
                return Err((
                    idx,
                    format!(
                        "{n}: implicit derivatives need a dominating whole-quad EXEC and converged control flow"
                    ),
                ));
            }
            self.plan.whole_quad_at.insert(idx);
        }
        if i.enc == Enc::DS && !matches!(n, "ds_read_addtid_b32" | "ds_write_addtid_b32") {
            return Err((
                idx,
                format!("{n}: fragment WQM cannot observe shared LDS between lanes"),
            ));
        }
        if super::side_effect(i) && i.enc != Enc::EXP {
            let helper = self.bdd.not(self.e0);
            if i.enc == Enc::SMEM || self.bdd.and(st.exec, helper) != FALSE {
                return Err((
                    idx,
                    format!("{n}: external memory effect does not exclude helpers"),
                ));
            }
        }
        if i.enc == Enc::EXP && i.w[0] & 15 != 0 && i.w[0] & (1 << 12) == 0 {
            let inactive = self.bdd.not(st.exec);
            if self.bdd.and(self.e0, inactive) != FALSE && !self.terminal_mrt_mask32(idx, arm) {
                return Err((idx, "fragment output without a valid-mask export can leave a covered lane without a value".into()));
            }
        }
        Ok(())
    }

    pub(super) fn uniform_read32(&self, idx: usize, st: &St, arm: Arm) -> bool {
        if st.exec != TRUE || arm.id.is_some() || !self.loop_stack.is_empty() {
            return false;
        }
        // Bound the backward slice to one basic block and stop at the most
        // recent EXEC write. The whole-quad fact at the use then also holds
        // at every definition in the slice. No lexical cross-branch proof.
        let i = self.ins[idx];
        if i.enc != Enc::VOP1 || i.nw != 1 || i.w[0] & 511 < 256 {
            return false;
        }
        let mut start = idx
            .saturating_sub(48)
            .max(self.wqm.map_or(0, |w| w.expand + 1));
        for (j, x) in self.ins.iter().enumerate() {
            if x.name == "s_branch" || x.name.starts_with("s_cbranch") {
                if j < idx {
                    start = start.max(j + 1);
                }
                if let Some(t) = self.prog.index_of(x.branch_target()).filter(|&t| t <= idx) {
                    start = start.max(t);
                }
            }
        }
        for j in start..idx {
            if self.acc[j].is_none_or(|a| a.writes_s(EXEC) || a.writes_s(EXEC + 1)) {
                start = j + 1;
            }
        }
        // Only the scalar-source VALU forms observed in this inverse-size /
        // reciprocal setup. Numeric leaves must already be uniform and not
        // have been overwritten between the definition and the lane read.
        fn pure(
            w: &Walker<'_>,
            st: &St,
            start: usize,
            at: usize,
            use_at: usize,
            reg: u32,
            budget: &mut u32,
        ) -> bool {
            let Some(left) = budget.checked_sub(1) else {
                return false;
            };
            *budget = left;
            let Some(j) = (start..at).rev().find(|&j| {
                crate::wave::vgpr_writes(&w.ins[j]).is_none_or(|runs| {
                    runs.iter()
                        .any(|&(first, count)| (first..first + count).contains(&reg))
                })
            }) else {
                return false;
            };
            let i = &w.ins[j];
            let Some(a) = w.acc[j] else {
                return false;
            };
            if !matches!(
                i.name,
                "v_mov_b32"
                    | "v_sub_f32"
                    | "v_mul_f32"
                    | "v_cvt_f32_u32"
                    | "v_rcp_iflag_f32"
                    | "v_cvt_u32_f32"
            ) || i.dpp_sdwa().is_some_and(|(tag, _)| tag != 249)
                || a.scc_read
                || !a.writes_v(reg)
            {
                return false;
            }
            let numeric = a.sread & !(3u128 << EXEC);
            for r in 0..EXEC {
                if numeric >> r & 1 == 1
                    && (st.words.contains_key(&r)
                        || st.varying.contains(&r)
                        || (j + 1..use_at).any(|k| w.acc[k].is_none_or(|b| b.writes_s(r))))
                {
                    return false;
                }
            }
            (0..256)
                .filter(|&r| a.reads_v(r))
                .all(|r| pure(w, st, start, j, use_at, r, budget))
        }
        pure(self, st, start, idx, idx, (i.w[0] & 511) - 256, &mut 96)
    }

    pub(super) fn word_mask_op(&mut self, idx: usize, i: &Inst, st: &mut St) -> Result<bool, Why> {
        let Some((k, d, x, y)) = decode(i) else {
            return Ok(false);
        };
        let projected = |o| matches!(o, Some(Opnd::Pair(r)) if st.projected.contains(&r));
        if !matches!(k, Kind::Save(_)) && d != EXEC && !projected(x) && !projected(y) {
            return Ok(false);
        }
        if k == Kind::CSelect && st.scc_kind != Scc::Numeric {
            return Err((
                idx,
                "s_cselect_b32 consumes an unproven wave-wide SCC".into(),
            ));
        }
        let mut get = |o| match o {
            Some(Opnd::Const(c)) => Ok(u32::from(c)),
            Some(Opnd::Pair(r)) if st.projected.contains(&r) => Ok(self.pair_val(st, r)),
            _ => Err((
                idx,
                format!("{} combines an EXEC mask with a non-mask scalar", i.name),
            )),
        };
        let a = get(x)?;
        let b = if i.enc == Enc::SOP2 { get(y)? } else { FALSE };
        let o = eval(&mut self.bdd, k, a, b, st.exec, st.scc);
        self.set_mask(st, d, o.dst);
        self.written[idx] |= 1u128 << d;
        if let Some(e) = o.exec {
            self.set_mask(st, EXEC, e);
            self.written[idx] |= 1u128 << EXEC;
        }
        if super::super::writes_scc(k) {
            let (pair, val) = o.exec.map_or((d, o.dst), |e| (EXEC, e));
            st.scc = self.bdd.fresh();
            st.scc_kind = Scc::Mask { pair, val };
            st.varying.remove(&(super::SCC_BIT as u32));
            self.scc_written[idx] = true;
        }
        self.plan.word_masks.insert(idx);
        if self.per_inv {
            // r388 follow-up 8: the walk claimed this mask algebra from its own state; the lowering's `Ctx::mask_bit`
            // trusts that claim (`mask_ops`) where a joined arm made an operand a number in other invocations
            self.plan.mask_ops.insert(idx);
        }
        Ok(true)
    }

    pub(super) fn wqm32_step(
        &mut self,
        idx: usize,
        i: &Inst,
        st: &mut St,
        arm: Arm,
    ) -> Result<(), Why> {
        let (_, expand) = self
            .wqm
            .map(|w| (w.save, w.expand))
            .ok_or_else(|| (idx, "no proven Wave32 fragment WQM entry".into()))?;
        let src = i.w[0] & 255;
        if arm.id.is_some()
            || arm.per_lane
            || !self.loop_stack.is_empty()
            || i.enc != Enc::SOP1
            || i.sdst7() != EXEC
            || !st.projected.contains(&src)
        {
            return Err((
                idx,
                "s_wqm_b32 needs a top-level quad-converged EXEC write from a proven mask".into(),
            ));
        }
        let v = self.pair_val(st, src);
        let out = if idx == expand {
            if v != self.e0 {
                return Err((
                    idx,
                    "first s_wqm_b32 does not expand rasterizer entry EXEC".into(),
                ));
            }
            TRUE
        } else if v == self.e0 || v == TRUE {
            TRUE
        } else if v == FALSE {
            FALSE
        } else if self.quad_site32(idx, arm) {
            // Every invocation executes the same broadcast, including helpers.
            // Its own set bit implies that its quad OR is set. Don't assume the
            // result is wave-uniform or enable any disconnected helper quad.
            let neighbors = self.bdd.fresh();
            self.plan.quad_any.insert(idx);
            self.bdd.or(v, neighbors)
        } else {
            return Err((idx, "s_wqm_b32 of a narrowed mask needs a converged native quad".into()));
        };
        if idx != expand && !self.plan.quad_any.contains(&idx) {
            self.plan.word_wqm.insert(idx, out == TRUE);
        }
        self.set_mask(st, EXEC, out);
        self.written[idx] |= 1u128 << EXEC;
        self.scc_written[idx] = true;
        st.scc = self.bdd.fresh();
        st.scc_kind = Scc::WaveWide;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE_ODD: u32 = 0xbe87_037e; // s_mov_b32 s7, exec_lo
    const EXPAND: u32 = 0xbefe_097e; // s_wqm_b32 exec_lo, exec_lo
    const RESTORE: u32 = 0xbefe_0307; // s_mov_b32 exec_lo, s7
    const EXPAND_SAVED: u32 = 0xbefe_0907;
    const END: u32 = 0xbf81_0000;

    fn plan(words: &[u32]) -> Result<super::super::ExecPlan, Why> {
        let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let p = crate::decode::decode_program_general(&code).unwrap();
        let span = span(&p.ins).ok_or((0, "not the proven WQM32 entry".into()))?;
        super::super::plan_wave32(&p, p.ins.len() - 1, span, &Default::default())
    }

    #[test]
    fn entry_exec_spill_reloads_the_exact_mask() {
        let mut words = [
            0xd761_0025, 0x0001_0a7e, // PS5116 EC: v_writelane_b32 v37, exec_lo, 5
            EXPAND, // F4
            0xd760_0007, 0x0001_0b25, // v_readlane_b32 s7, v37, 5
            RESTORE, END,
        ];
        let p = plan(&words).unwrap();
        assert!(p.mask_spills.contains(&0));
        assert!(p.word_masks.contains(&3));
        words[4] = 0x0001_0d25; // different lane, no mask proof
        assert!(plan(&words).is_err());
    }

    #[test]
    fn quad_exchange_only_before_spilling_keeps_later_lane_coverage() {
        let check = |before: bool| {
            let mut words = vec![SAVE_ODD, EXPAND];
            let quad = [0x7e02_02fa, 0xff00_b130]; // v1 reads v48 in its quad
            let spill = [0xd761_0030, 0x0001_0001]; // v48[0] = s1
            words.extend(if before { quad } else { spill });
            words.extend(if before { spill } else { quad });
            words.extend([0x7e60_0280, 0x7e00_0330, END]); // overwrite v48 then read it
            let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let p = crate::decode::decode_program_general(&code).unwrap();
            let plan = super::super::plan_wave32(&p, p.ins.len() - 1, span(&p.ins).unwrap(), &[48].into()).unwrap();
            plan.covered_banks.contains(&48)
        };
        assert!(check(true));
        assert!(!check(false));
    }

    #[test]
    fn ps6301_scc_diamond_reloads_mask_in_then_and_original_number_in_else() {
        // PS6301 reuses v33 lane 23. The two identical readlane words
        // have different reaching definitions on opposite sides of 3494.
        let words = [
            SAVE_ODD, EXPAND,
            0xd761_0021, 0x0001_2e00, // 2bcc spill numeric s0
            0x7d84_0081, // v_cmp_eq_u32 1, v0
            0xbf07_0880, // s_cmp_lg_u32 0, s8
            0xbf84_0007, // 3494 s_cbranch_scc0 ELSE
            0xbe80_3c6a, // 388c s_and_saveexec_b32 s0, vcc_lo
            0xd761_0021, 0x0001_2e00, // 3890 spill saved EXEC
            0xd760_0000, 0x0001_2f21, // 40e0 reload mask
            0xbefe_0300, // 40e8 restore EXEC from s0
            0xbf82_0003, // s_branch JOIN
            0xd760_0000, 0x0001_2f21, // ELSE 46fc reload original s0
            0x8005_8100, // s_add_u32 s5, s0, 1
            END, // JOIN
        ];
        let p = plan(&words).unwrap();
        assert_eq!(p.mask_spills, [7, 8].into_iter().collect());
        assert_eq!(p.numeric_spills, [2, 11].into_iter().collect());
        assert!(p.word_masks.contains(&9));
    }

    #[test]
    fn entry_spill_requires_direct_exec_and_a_valid_prefix() {
        for src in [
            0x0001_0a07, // s7 instead of EXEC
            0x0001_0b7e, // v126 shares the low byte of EXEC
            0x0000_0e7e, // dynamic lane s7
        ] {
            let err = plan(&[0xd761_0025, src, EXPAND, END]).unwrap_err();
            assert!(err.1.contains("not the proven WQM32 entry"));
        }
        let err = plan(&[0xd761_0025, 0x0001_0a7e, RESTORE, EXPAND, END]).unwrap_err();
        assert!(err.1.contains("not the proven WQM32 entry"));
    }

    #[test]
    fn save_restore_odd_mask_and_reexpand_are_proven() {
        let p = plan(&[SAVE_ODD, EXPAND, 0xbe86_0381, RESTORE, EXPAND_SAVED, END]).unwrap();
        assert_eq!(p.word_masks, [0, 3].into_iter().collect());
        assert_eq!(p.word_wqm.get(&4), Some(&true));
    }

    #[test]
    fn uniform_scc_arm_samples_only_with_full_wave32_exec() {
        let mut words = [
            SAVE_ODD, EXPAND,
            0x7d84_0081, 0x8a09_6a07, // s9 = s7 & !vcc_lo
            0xbf80_0000, // keep full EXEC
            0xbf07_0880, // PS3690 s_cmp_lg_u32 0, s8
            0xbf84_0002, // s_cbranch_scc0 past the sample
            0xf080_0109, 0x00c3_0908, // image_sample_a
            0xbf80_0000, END,
        ];
        let p = plan(&words).unwrap();
        assert!(p.arm_of[7].is_some());
        assert!(p.whole_quad_at.contains(&7));
        assert!(!p.arm_grads.contains_key(&7));
        for mask in [RESTORE, 0xbefe_0909] {
            words[4] = mask; // exact restore or re-expand narrowed s9
            assert!(plan(&words).unwrap_err().1.contains("implicit derivatives"));
        }
        words[4] = 0xbf80_0000;
        words[6] = 0xbf87_0002; // varying VCC branch
        words[7] = 0xf094_0109; // bias cannot use explicit gradient capture
        assert!(plan(&words).is_err());
    }

    #[test]
    fn derivative_accepts_narrowed_quad_broadcast_only_until_restore() {
        let mut words = [
            SAVE_ODD, EXPAND,
            0x7d84_0081, // v_cmp_eq_u32 1, v0
            0x8a08_6a07, // s_andn2_b32 s8, s7, vcc_lo
            0xbefe_0908, // s_wqm_b32 exec_lo, s8
            0xbf8c_c07f, // s_waitcnt
            0xf080_0f08, 0x0183_0811, END,
        ];
        let p = plan(&words).unwrap();
        assert!(p.quad_any.contains(&4));
        assert!(p.whole_quad_at.contains(&6));
        words[5] = RESTORE;
        assert!(plan(&words).unwrap_err().1.contains("implicit derivatives"));
    }

    #[test]
    fn derivative_reexpansion_requires_unchanged_exec_across_rejoined_arms() {
        let mut words = [
            SAVE_ODD, EXPAND, 0x7d84_0081, 0x8a08_6a07, 0xbefe_0908,
            0xbf88_0001, // s_cbranch_execz to s_waitcnt
            0x7e00_0280, // v_mov_b32 v0, 0
            0xbf8c_c07f, // s_waitcnt
            0xf080_0f08, 0x0183_0811, END,
        ];
        let p = plan(&words).unwrap();
        assert!(p.quad_any.contains(&4));
        assert!(p.whole_quad_at.contains(&8));
        words[6] = RESTORE;
        assert!(plan(&words).is_err());
    }

    #[test]
    fn derivative_reexpansion_refuses_branch_and_alternate_entry() {
        let mut words = [
            SAVE_ODD, EXPAND, 0x7d84_0081, 0x8a08_6a07,
            0xbf80_0000, 0xbefe_0908, 0xbf88_0000, // s_cbranch_execz to sample
            0xf080_0f08, 0x0183_0811, END,
        ];
        assert!(plan(&words).is_err());
        words[4] = 0xbf88_0002; // branch directly to sample over s_wqm_b32
        words[6] = 0xbf80_0000;
        assert!(plan(&words).is_err());
    }

    #[test]
    fn terminal_mrt_pair_shares_first_valid_mask_only_on_same_path() {
        let words = [
            SAVE_ODD, EXPAND, 0x7d84_0081, 0x8a00_6a07, // s0 = s7 & !vcc_lo
            0xbefe_0300, // PS3117 5ADC s_mov_b32 exec_lo, s0
            0xf800_140f, 0x0000_0301, // MRT0 VM
            0xf800_0c1f, 0x0000_0002, // MRT1 DONE
            END,
        ];
        plan(&words).unwrap();
        for (j, bit) in [(5, 12), (5, 11), (7, 11)] {
            let mut bad = words;
            bad[j] ^= 1 << bit; // missing VM, early DONE, missing DONE
            assert!(plan(&bad).unwrap_err().1.contains("valid-mask export"));
        }
        let mut changed = words.to_vec();
        changed.insert(7, 0xbefe_0380); // clear EXEC between exports
        assert!(plan(&changed).unwrap_err().1.contains("valid-mask export"));
        let mut bypass = words.to_vec();
        bypass.insert(5, 0xbf88_0002); // s_cbranch_execz to MRT1
        assert!(plan(&bypass).is_err());
        let mut later = words.to_vec();
        later.insert(9, 0xbf80_0000); // no immediate s_endpgm
        assert!(plan(&later).unwrap_err().1.contains("valid-mask export"));
    }

    #[test]
    fn refuses_derivatives_after_exact_restore_and_numeric_mask_reads() {
        // Sample operands do not matter to the whole-quad proof. The first
        // instruction of the pair is an ordinary implicit sampler opcode.
        let derivative = [SAVE_ODD, EXPAND, RESTORE, 0xf080_0f08, 0x0040_0002, END];
        assert!(
            plan(&derivative)
                .unwrap_err()
                .1
                .contains("implicit derivatives")
        );
        // s_add_u32 s0, s7, 0 is not a bitwise operation on EXEC.
        let numeric = [SAVE_ODD, EXPAND, 0x8000_8007, END];
        assert!(
            plan(&numeric)
                .unwrap_err()
                .1
                .contains("numeric read of projected")
        );
    }

    #[test]
    fn refuses_pre_expansion_vgpr_definition() {
        let p = plan(&[SAVE_ODD, 0x7e00_0280, EXPAND, RESTORE, END]);
        assert!(p.unwrap_err().1.contains("not the proven WQM32 entry"));
    }
}
