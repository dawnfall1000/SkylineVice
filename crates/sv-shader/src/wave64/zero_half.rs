//! A half-width dispatch can explicitly enable its absent upper Wave64 half
//! for a register-only reduction. Prove that half's zero initialization and
//! row-local zero propagation instead of inventing invocations or reading a
//! different live lane. Anything outside this restricted shape stays refused.
use crate::cfg::Cfg;
use crate::decode::{Enc, Inst, Program, Src, src9};
use std::collections::BTreeSet;
use std::ops::Range;

pub(super) const KEY: &str = "wave64.proven_zero_reads";
const EXEC: u32 = 126;
const VCC: u32 = 106;

fn src(i: &Inst, field: u32) -> Option<Src> {
    src9(field, i.lit()).ok()
}

fn scalar(i: &Inst, name: &str, dst: u32) -> Option<u32> {
    (i.name == name && i.sdst7() == dst).then_some(i.w[0] & 255)
}

fn only_lanes_read(i: &Inst) -> Option<(u32, u32)> {
    if i.name != "v_readlane_b32" || i.enc != Enc::VOP3 || i.w[0] & 0xff00 != 0 || i.w[1] >> 27 != 0
    {
        return None;
    }
    let Src::V(bank) = src(i, i.vop3_src_raw(0))? else {
        return None;
    };
    let Src::K(k, _) = src(i, i.vop3_src_raw(1))? else {
        return None;
    };
    Some((bank, k & 63))
}

pub(super) fn prove(prog: &Program, cfg: &Cfg) -> Option<(Range<usize>, BTreeSet<usize>)> {
    let (bi, widen) = cfg.blocks.iter().enumerate().find_map(|(bi, b)| {
        (b.first..=b.last)
            .find(|&idx| scalar(&prog.ins[idx], "s_orn2_saveexec_b64", VCC).is_some())
            .map(|idx| (bi, idx))
    })?;
    let b = &cfg.blocks[bi];
    let saved = scalar(&prog.ins[widen], "s_orn2_saveexec_b64", VCC)?;
    if saved >= 104 || saved & 1 != 0 || cfg.loops.iter().any(|l| l.body.contains(&bi)) {
        return None;
    }
    // The block restores the saved entry mask *before* widening. There may
    // be several incoming CFG edges, but none can enter midway.
    let begin = (b.first..widen)
        .rev()
        .find(|&idx| prog.ins[idx].name != "s_nop")?;
    if scalar(&prog.ins[begin], "s_mov_b64", EXEC) != Some(saved) {
        return None;
    }
    let entry = &cfg.blocks[0];
    let save = (entry.first..=entry.last)
        .find(|&idx| scalar(&prog.ins[idx], "s_mov_b64", saved) == Some(EXEC))?;
    let writes = |idx: usize, mask: u128| {
        let i = &prog.ins[idx];
        let may_cmov = i.name.starts_with("s_cmov") && (mask & (3 << i.sdst7())) != 0;
        may_cmov || crate::regs::access(i).is_none_or(|a| a.swrite & mask != 0)
    };
    if (entry.first..save).any(|idx| writes(idx, 3 << EXEC)) {
        return None;
    }
    let mut preds = b.pred.clone();
    let mut visited = BTreeSet::new();
    while let Some(p) = preds.pop() {
        if p == bi {
            return None;
        }
        if !visited.insert(p) {
            continue;
        }
        let p = &cfg.blocks[p];
        if (p.first..=p.last).any(|idx| idx != save && writes(idx, 3 << saved)) {
            return None;
        }
        preds.extend_from_slice(&p.pred);
    }
    if !visited.contains(&0) || (b.first..widen).any(|idx| writes(idx, 3 << saved)) {
        return None;
    }

    let mut zero = BTreeSet::new();
    let mut restore = None;
    for idx in widen + 1..=b.last {
        let i = &prog.ins[idx];
        if scalar(i, "s_mov_b64", EXEC) == Some(VCC) {
            restore = Some(idx);
            break;
        }
        let dst = (i.w[0] >> 17) & 255;
        let v1 = (i.w[0] >> 9) & 255;
        let s0 = i.w[0] & 511;
        match (i.enc, i.name, i.dpp_sdwa()) {
            // VCC is the saved entry EXEC with all upper lanes clear.
            (Enc::VOP2, "v_cndmask_b32", None) if src(i, s0) == Some(Src::K(0, 0)) => {
                zero.insert(dst);
            }
            // An unmodified dword add propagates +0. DPP row shifts stay
            // within a 16-lane row; a suppressed write keeps a proven +0.
            (Enc::VOP2, "v_add_f32", None)
                if matches!(src(i, s0), Some(Src::V(v)) if zero.contains(&v))
                    && zero.contains(&v1) =>
            {
                zero.insert(dst);
            }
            (Enc::VOP2, "v_add_f32", Some((250, ext)))
                if (ext >> 8) & 0x1f0 == 0x110
                    && ext & 0x00f0_0000 == 0
                    && zero.contains(&(ext & 255))
                    && zero.contains(&v1)
                    && zero.contains(&dst) => {}
            // Row exchange preserves half identity and reads only known +0.
            (Enc::VOP3, "v_permlanex16_b32", None)
                if i.w[0] & 0xef00 == 0 // BC does not cross the half.
                    && i.w[1] >> 27 == 0
                    && matches!(src(i, i.vop3_src_raw(0)), Some(Src::V(v)) if zero.contains(&v)) =>
            {
                zero.insert(i.w[0] & 255);
            }
            _ => return None,
        }
    }
    let restore = restore?;
    let mut reads = BTreeSet::new();
    for idx in restore + 1..=b.last {
        let i = &prog.ins[idx];
        if let Some((bank, lane)) = only_lanes_read(i) {
            if (i.w[0] & 255) >= 104 {
                break;
            }
            if lane >= 32 && zero.contains(&bank) {
                reads.insert(idx);
            }
        } else if writes(idx, 3 << EXEC) || i.name == "v_writelane_b32" {
            break;
        }
    }
    (!reads.is_empty()).then_some((widen..restore + 1, reads))
}
