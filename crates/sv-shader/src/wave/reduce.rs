//! r388: the Wave64 scalarization reduction idiom (LLVM's whole-wave reduction feeding a scalar loop):
//!
//! ```text
//! s_orn2_saveexec_b64 d, exec          ; SAVE := exec, exec := all 64 lanes
//! v_cndmask_b32 acc, ID, X             ; lanes in SAVE get X, the others the identity ID
//! v_op acc, acc, acc row_shr:1/2/4/8   ; DPP16 row prefix, full row/bank masks
//! v_permlanex16_b32 P, acc, -1, -1     ; lane 15 of the other row of the half
//! v_op acc, acc, P
//! s_mov_b64 exec, d                    ; restore SAVE
//! v_readlane_b32 sA, acc, 31 ; v_readlane_b32 sB, acc, 63
//! s_op sR, sA, sB                      ; sR = op over the SAVE lanes of X (ID when SAVE is empty)
//! ```
//!
//! Unrelated scalar instructions may be interleaved (no vector instruction inside the whole-wave window); the
//! readlanes may follow the EXEC restore with unrelated instructions between them.
//!
//! The consumers (orchestrator diagnosis, PS_TexturedLit_5c439494 / tiled_lighting_*) only scalarize a loop whose
//! per-lane effect depends on the lane's own value, so any reduction over a lane set that contains the lane gives
//! the same per-lane result. The idiom is therefore lowered as ONE native subgroup reduction of the selected value
//! (`OpGroupNonUniform{UMin,UMax,SMin,SMax,BitwiseAnd,BitwiseOr} Reduce`) for a subgroup of any size: the program
//! is rewritten before lowering so the DPP chain, the permlane and the combine become `s_nop`, and both readlanes
//! become the synthetic [`NAME`] instruction (same words, reduction kind in `w[4]`), which the wave handler lowers.
//! The cndmask keeps its stock meaning (lanes outside SAVE contribute the identity). Only idempotent ops are
//! admitted (an add reduction is partition-dependent and refused by name).
//!
//! The idiom temporaries (the reduction VGPR, the permlane destination and the two readlane SGPRs) must be dead
//! after the idiom (every CFG path writes them before any read); otherwise the instance is refused with a reason.
use crate::builder::{cap, op};
use crate::cfg::Cfg;
use crate::ctx::{Ctx, EXEC};
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::regs::access;
use anyhow::Result;

/// Synthetic instruction replacing each readlane of a recognized idiom (`v_readlane_b32` words).
pub(crate) const NAME: &str = "sv_wave_reduce_b32";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RedOp {
    UMin,
    UMax,
    SMin,
    SMax,
    And,
    Or,
}

impl RedOp {
    const ALL: [RedOp; 6] = [RedOp::UMin, RedOp::UMax, RedOp::SMin, RedOp::SMax, RedOp::And, RedOp::Or];

    fn of_vector(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.vector() == name)
    }
    fn vector(self) -> &'static str {
        match self {
            RedOp::UMin => "v_min_u32",
            RedOp::UMax => "v_max_u32",
            RedOp::SMin => "v_min_i32",
            RedOp::SMax => "v_max_i32",
            RedOp::And => "v_and_b32",
            RedOp::Or => "v_or_b32",
        }
    }
    fn scalar(self) -> &'static str {
        match self {
            RedOp::UMin => "s_min_u32",
            RedOp::UMax => "s_max_u32",
            RedOp::SMin => "s_min_i32",
            RedOp::SMax => "s_max_i32",
            RedOp::And => "s_and_b32",
            RedOp::Or => "s_or_b32",
        }
    }
    pub(crate) fn identity(self) -> u32 {
        match self {
            RedOp::UMin | RedOp::And => u32::MAX,
            RedOp::UMax | RedOp::Or => 0,
            RedOp::SMin => i32::MAX as u32,
            RedOp::SMax => i32::MIN as u32,
        }
    }
    fn spirv(self) -> u16 {
        match self {
            RedOp::SMin => 353,
            RedOp::UMin => 354,
            RedOp::SMax => 356,
            RedOp::UMax => 357,
            RedOp::And => 359,
            RedOp::Or => 360,
        }
    }
    fn label(self) -> &'static str {
        match self {
            RedOp::UMin => "UMin",
            RedOp::UMax => "UMax",
            RedOp::SMin => "SMin",
            RedOp::SMax => "SMax",
            RedOp::And => "BitwiseAnd",
            RedOp::Or => "BitwiseOr",
        }
    }
    fn code(self) -> u32 {
        0x5245_4400 | Self::ALL.iter().position(|&o| o == self).unwrap() as u32
    }
    fn from_code(c: u32) -> Option<Self> {
        (c & !0xff == 0x5245_4400).then(|| Self::ALL.get((c & 0xff) as usize).copied()).flatten()
    }
    /// CPU model of one combine step (unit tests and the reference fold).
    #[cfg(test)]
    fn apply(self, a: u32, b: u32) -> u32 {
        match self {
            RedOp::UMin => a.min(b),
            RedOp::UMax => a.max(b),
            RedOp::SMin => (a as i32).min(b as i32) as u32,
            RedOp::SMax => (a as i32).max(b as i32) as u32,
            RedOp::And => a & b,
            RedOp::Or => a | b,
        }
    }
}

/// One recognized instance (instruction indices into the program).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Idiom {
    pub save: usize,
    pub select: usize,
    pub steps: [usize; 4],
    /// Wave64 only: the permlanex16 and the half combine (Wave32 reads lanes 15/31 of the row results).
    pub perm: Option<usize>,
    pub combine: Option<usize>,
    pub restore: usize,
    pub reads: [usize; 2],
    pub sop: usize,
    pub op: RedOp,
    pub acc: u32,
    pub sdst: [u32; 2],
    /// Lane mask of the select. The diagnosed form selects on the saved EXEC (`d`): R = op over SAVE. Another
    /// mask M (tiled_lighting: whole-quad EXEC & exact mask) makes R = op over SAVE & M: lanes in M still see a set
    /// containing themselves; lanes in SAVE & !M (helper lanes there) see a partition-dependent R (reported).
    pub mask: u32,
    pub wave32: bool,
}

type Refusal = (usize, String);

fn neutral_scalar(i: &Inst, save_dst: u32, w32: bool) -> bool {
    if matches!(i.name, "s_waitcnt" | "s_waitcnt_vscnt" | "s_waitcnt_vmcnt" | "s_waitcnt_lgkmcnt" | "s_waitcnt_expcnt" | "s_nop") {
        return true;
    }
    if !matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SMEM) {
        return false;
    }
    let Some(a) = access(i) else { return false };
    // the saved mask may be read (TL underwater 0x2898 `s_and_b32 s15, vcc_lo, s15` builds the next idiom's select
    // mask from SAVE); it must not be written, and EXEC (the whole wave inside the window) is neither read nor written
    let (saved, exec): (&[u32], &[u32]) = if w32 { (&[save_dst], &[EXEC]) } else { (&[save_dst, save_dst + 1], &[EXEC, EXEC + 1]) };
    !saved.iter().any(|&r| a.writes_s(r)) && !exec.iter().any(|&r| a.reads_s(r) || a.writes_s(r))
}

fn vgpr(raw: u32) -> Option<u32> {
    (256..512).contains(&raw).then(|| raw - 256)
}

fn constant(i: &Inst, raw: u32) -> Option<u32> {
    match src9(raw, i.lit()).ok()? {
        Src::K(lo, _) => Some(lo),
        _ => None,
    }
}

/// `v_op acc, acc, acc row_shr:n` (DPP16, full row/bank masks, no source modifiers).
fn dpp_step(i: &Inst, op: RedOp, acc: u32, shift: u32) -> Result<(), String> {
    if i.name != op.vector() || i.enc != Enc::VOP2 || i.w[0] & 0x1ff != 250 {
        return Err(format!("expected {} dpp row_shr:{shift}, found {}", op.vector(), i.name));
    }
    let (w0, w1) = (i.w[0], i.w[1]);
    if (w0 >> 17) & 0xff != acc || (w0 >> 9) & 0xff != acc || w1 & 0xff != acc {
        return Err(format!("dpp step does not chain v{acc}"));
    }
    if (w1 >> 8) & 0x1ff != 0x110 + shift {
        return Err(format!("dpp control {:#x} is not row_shr:{shift}", (w1 >> 8) & 0x1ff));
    }
    if w1 >> 24 != 0xff {
        return Err("dpp row/bank masks are not full".into());
    }
    if (w1 >> 20) & 0xf != 0 {
        return Err("dpp source modifiers".into());
    }
    // bound_ctrl reads 0 for an out-of-row source: equal to keeping the old value only for a zero identity
    if (w1 >> 19) & 1 == 1 && op.identity() != 0 {
        return Err("dpp bound_ctrl with a nonzero identity".into());
    }
    Ok(())
}

fn successors(cfg: &Cfg, block_of: &[usize], prog: &Program, idx: usize) -> Vec<usize> {
    if prog.ins[idx].name == "s_endpgm" {
        return vec![];
    }
    let b = &cfg.blocks[block_of[idx]];
    if idx < b.last {
        vec![idx + 1]
    } else {
        b.succ.iter().map(|&s| cfg.blocks[s].first).collect()
    }
}

/// `regs::access` reads a VOP lane-mask operand as an SGPR pair; in a Wave32 program the mask is one SGPR, so the
/// high register (`m + 1`, VCC_HI for the implicit VCC) is not read by it.
fn wave32_mask_high_only(i: &Inst, r: u32) -> bool {
    if i.name != "v_cndmask_b32" || r == 0 {
        return false;
    }
    let mask = match i.enc {
        Enc::VOP2 => crate::ctx::VCC,
        Enc::VOP3 => i.vop3_src_raw(2),
        _ => return false,
    };
    let other = |k: usize| i.enc == Enc::VOP3 && i.vop3_src_raw(k) == r;
    mask + 1 == r && !other(0) && !other(1) && !(i.enc == Enc::VOP2 && i.w[0] & 0x1ff == r)
}

/// Every CFG path from `from` (inclusive) overwrites each lane of `r` before reading that lane, or ends.
fn dead_from(prog: &Program, cfg: &Cfg, block_of: &[usize], from: Vec<usize>, vector: bool, r: u32, w32: bool) -> Result<(), usize> {
    // A bit means the pre-rewrite accumulator value can still reach this instruction.
    // Union incoming paths so a bypassed spill cannot hide behind an earlier visit.
    // Scalar and Wave64 walks keep the whole mask and visit each instruction once.
    let mut seen = std::collections::HashMap::<usize, u32>::new();
    let mut work: Vec<_> = from.into_iter().map(|idx| (idx, u32::MAX)).collect();
    while let Some((idx, mut live)) = work.pop() {
        if idx >= prog.ins.len() || block_of[idx] == usize::MAX {
            continue;
        }
        let reached = seen.entry(idx).or_default();
        if live & !*reached == 0 {
            continue;
        }
        *reached |= live;
        live = *reached;
        let i = &prog.ins[idx];
        let Some(a) = access(i) else { return Err(idx) };
        let (reads, writes) = if vector { (a.reads_v(r), a.writes_v(r)) } else { (a.reads_s(r), a.writes_s(r)) };
        if vector && w32 && reads && matches!(i.name, "v_writelane_b32" | "v_readlane_b32") {
            // regs::access counts the preserved destination of WRITELANE as a read.
            // Only a plain scalar write with a constant slot can ignore that read.
            // spill_slot rejects vector write data, dynamic indices and modifiers.
            let Some((bank, slot)) = crate::wave::spill_slot(i, true) else { return Err(idx) };
            if bank != r {
                return Err(idx);
            }
            let bit = 1u32 << slot;
            if i.name == "v_writelane_b32" {
                live &= !bit;
            } else if live & bit != 0 {
                return Err(idx);
            }
        } else {
            if reads && !(w32 && !vector && wave32_mask_high_only(i, r)) {
                return Err(idx);
            }
            if writes {
                continue;
            }
        }
        if live != 0 {
            work.extend(successors(cfg, block_of, prog, idx).into_iter().map(|next| (next, live)));
        }
    }
    Ok(())
}

fn block_map(prog: &Program, cfg: &Cfg) -> Vec<usize> {
    let mut m = vec![usize::MAX; prog.ins.len()];
    for (bi, b) in cfg.blocks.iter().enumerate() {
        for x in &mut m[b.first..=b.last] {
            *x = bi;
        }
    }
    m
}

/// Wave size of a saveexec that starts the idiom: `Some(true)` = Wave32 (`_b32`), `Some(false)` = Wave64.
fn saveexec_form(i: &Inst) -> Option<bool> {
    match (i.name, i.enc) {
        ("s_orn2_saveexec_b64", Enc::SOP1) => Some(false),
        ("s_orn2_saveexec_b32", Enc::SOP1) => Some(true),
        _ => None,
    }
}

/// The saveexec source makes EXEC all lanes: `exec | ~exec`, or `S | ~exec` where S holds the current EXEC: the
/// last write of EXEC or S in the block is `s_mov exec, S` (the previous idiom's restore `s_mov exec, vcc`, or
/// `s_mov_b32 exec_lo, vcc_hi` / `s_mov_b64 exec, s[12:13]` in PSSpotLightAtmosphericVolumetric / FogCompositeTemporal).
fn whole_wave_source(prog: &Program, block_first: usize, save: usize, _d: u32) -> bool {
    let src = prog.ins[save].w[0] & 0xff;
    if src == EXEC {
        return true;
    }
    if src >= 106 && src != crate::ctx::VCC && src != crate::ctx::VCC + 1 {
        return false;
    }
    let wide = prog.ins[save].name.ends_with("_b64");
    for k in (block_first..save).rev() {
        let i = &prog.ins[k];
        let Some(a) = access(i) else { return false };
        if a.writes_s(EXEC) || a.writes_s(src) || (wide && a.writes_s(src + 1)) {
            let mov = if wide { "s_mov_b64" } else { "s_mov_b32" };
            return i.name == mov && i.enc == Enc::SOP1 && i.sdst7() == EXEC && i.w[0] & 0xff == src;
        }
    }
    false
}

/// All idiom candidates of `prog`: `Ok` = recognized and proven, `Err((idx, why))` = it starts like the idiom
/// (whole-wave saveexec, select, DPP row_shr:1) but some part is not the proven shape.
pub(crate) fn find(prog: &Program, cfg: &Cfg) -> Vec<Result<Idiom, Refusal>> {
    let block_of = block_map(prog, cfg);
    let mut out = vec![];
    for (save, i) in prog.ins.iter().enumerate() {
        let Some(w32) = saveexec_form(i) else { continue };
        if block_of[save] == usize::MAX {
            continue;
        }
        let d = i.sdst7();
        // candidate: the next vector instruction is a cndmask and the one after it a row_shr:1 DPP op
        let block = &cfg.blocks[block_of[save]];
        let Some(select) = (save + 1..=block.last).find(|&k| !neutral_scalar(&prog.ins[k], d, w32) && !foreign_readlane(&prog.ins[k], u32::MAX, d)) else { continue };
        let sel = &prog.ins[select];
        let acc = if sel.enc == Enc::VOP3 { sel.w[0] & 0xff } else { (sel.w[0] >> 17) & 0xff };
        let Some(step0) = (select + 1..=block.last).find(|&k| !neutral_scalar(&prog.ins[k], d, w32) && !foreign_readlane(&prog.ins[k], acc, d)) else { continue };
        let s0 = &prog.ins[step0];
        let looks = prog.ins[select].name == "v_cndmask_b32"
            && RedOp::of_vector(s0.name).is_some()
            && s0.enc == Enc::VOP2
            && s0.w[0] & 0x1ff == 250
            && (s0.w[1] >> 8) & 0x1ff == 0x111;
        if !looks {
            continue;
        }
        let m = if whole_wave_source(prog, block.first, save, d) {
            match_at(prog, cfg, &block_of, save, select, w32)
        } else {
            Err((save, "saveexec source does not make EXEC the whole wave".to_string()))
        };
        out.push(m.map_err(|(at, why)| (at, format!("wave reduction idiom @{:#x}: {why}", prog.ins[save].pc))));
    }
    out
}

/// A constant-lane exchange of another VGPR inside this idiom's whole-wave window: a previous idiom's
/// `v_readlane_b32` (Wave32 tiled_lighting interleaving) or a scalar spill `v_writelane_b32` (tiled_lighting
/// 0x2100..0x2110). Both ignore EXEC, so the whole-wave EXEC does not change them; they touch neither acc, the
/// saved mask nor EXEC.
fn foreign_readlane(i: &Inst, acc: u32, d: u32) -> bool {
    if i.enc != Enc::VOP3 || i.w[0] & 0xff00 != 0 || i.w[1] >> 27 != 0 || constant(i, i.vop3_src_raw(1)).is_none() {
        return false;
    }
    match i.name {
        "v_readlane_b32" => {
            i.vop3_src_raw(0) != 256 + acc && vgpr(i.vop3_src_raw(0)).is_some() && i.w[0] & 0xff != d && i.w[0] & 0xff < 106
        }
        "v_writelane_b32" => {
            i.w[0] & 0xff != acc && matches!(src9(i.vop3_src_raw(0), i.lit()), Ok(Src::S(s)) if s != d && s < 106)
        }
        _ => false,
    }
}

fn match_at(prog: &Program, cfg: &Cfg, block_of: &[usize], save: usize, select: usize, w32: bool) -> Result<Idiom, Refusal> {
    let ins = &prog.ins;
    let d = ins[save].sdst7();
    if w32 {
        if d > 107 {
            return Err((save, format!("saved mask s{d} is not an SGPR")));
        }
    } else if d % 2 != 0 || d > 106 {
        return Err((save, format!("saved mask s{d} is not an SGPR pair")));
    }
    let block_end = cfg.blocks[block_of[save]].last;
    // select
    let sel = &ins[select];
    let mask_ok = |m: u32| if w32 { m <= 107 } else { m % 2 == 0 && m <= crate::ctx::VCC };
    let (identity_raw, x_raw, acc, mask) = match sel.enc {
        Enc::VOP2 => (sel.w[0] & 0x1ff, 256 + ((sel.w[0] >> 9) & 0xff), (sel.w[0] >> 17) & 0xff, crate::ctx::VCC),
        // r388: the tiled_lighting / cable form selects on another lane mask (`s_and M, exec, live`, i.e. the
        // non-helper lanes of the whole-quad EXEC) instead of the saved EXEC; see `Idiom::mask`
        Enc::VOP3 if sel.w[0] & 0xff00 == 0 && sel.w[1] >> 29 == 0 && mask_ok(sel.vop3_src_raw(2)) => {
            (sel.vop3_src_raw(0), sel.vop3_src_raw(1), sel.w[0] & 0xff, sel.vop3_src_raw(2))
        }
        _ => return Err((select, "select is not v_cndmask_b32 acc, ID, X on an SGPR lane mask".to_string())),
    };
    // ---- whole-wave window: save .. restore, only idiom vector instructions, neutral scalars and other idioms'
    // constant-lane readlanes
    let mut window = (select + 1..=block_end).filter(|&k| !neutral_scalar(&ins[k], d, w32) && !foreign_readlane(&ins[k], acc, d));
    let Some(identity) = constant(sel, identity_raw) else {
        return Err((select, "select identity is not a constant".into()));
    };
    if vgpr(x_raw).is_none() {
        return Err((select, "selected value is not a VGPR".into()));
    }
    let mut steps = [0; 4];
    let mut op = None;
    for (k, shift) in [1u32, 2, 4, 8].into_iter().enumerate() {
        let Some(at) = window.next() else { return Err((block_end, "DPP chain leaves the block".into())) };
        let o = *op.get_or_insert_with(|| RedOp::of_vector(ins[at].name).unwrap_or(RedOp::Or));
        dpp_step(&ins[at], o, acc, shift).map_err(|why| (at, why))?;
        steps[k] = at;
    }
    let op = op.unwrap();
    if identity != op.identity() {
        return Err((select, format!("select identity {identity:#x} is not the {} identity {:#x}", op.label(), op.identity())));
    }
    // Wave64: the two 16-lane rows of each half meet through permlanex16 + combine; Wave32: lanes 15 and 31
    // already hold the two row results
    let mut cross = None;
    if !w32 {
        let Some(perm) = window.next() else { return Err((block_end, "no permlanex16".into())) };
        let p = &ins[perm];
        let perm_dst = p.w[0] & 0xff;
        if p.name != "v_permlanex16_b32" || p.enc != Enc::VOP3 || p.w[0] & 0xe700 != 0 || p.w[1] >> 27 != 0
            || p.vop3_src_raw(0) != 256 + acc
            || constant(p, p.vop3_src_raw(1)) != Some(u32::MAX)
            || constant(p, p.vop3_src_raw(2)) != Some(u32::MAX)
            || perm_dst == acc
        {
            return Err((perm, format!("expected v_permlanex16_b32 P, v{acc}, -1, -1")));
        }
        let Some(combine) = window.next() else { return Err((block_end, "no half combine".into())) };
        let c = &ins[combine];
        let srcs = match c.enc {
            Enc::VOP2 if c.w[0] & 0x1ff < 512 && c.w[0] & 0x1ff != 250 && c.w[0] & 0x1ff != 249 => Some(((c.w[0] & 0x1ff), 256 + ((c.w[0] >> 9) & 0xff), (c.w[0] >> 17) & 0xff)),
            Enc::VOP3 if c.w[0] & 0xff00 == 0 && c.w[1] >> 29 == 0 => Some((c.vop3_src_raw(0), c.vop3_src_raw(1), c.w[0] & 0xff)),
            _ => None,
        };
        let ok = c.name == op.vector()
            && srcs.is_some_and(|(a, b, dst)| dst == acc && ((a == 256 + acc && b == 256 + perm_dst) || (b == 256 + acc && a == 256 + perm_dst)));
        if !ok {
            return Err((combine, format!("expected {} v{acc}, v{acc}, v{perm_dst}", op.vector())));
        }
        cross = Some((perm, combine, perm_dst));
    }
    let Some(restore) = window.next() else { return Err((block_end, "EXEC is not restored in the block".into())) };
    let r = &ins[restore];
    let mov = if w32 { "s_mov_b32" } else { "s_mov_b64" };
    if !(r.name == mov && r.enc == Enc::SOP1 && r.sdst7() == EXEC && r.w[0] & 0xff == d) {
        return Err((restore, format!("vector instruction inside the whole-wave window (expected {mov} exec, s{d})")));
    }
    // ---- readlanes of the two half/row results (any order w.r.t. the restore), matched by data flow: nothing
    // else touches acc or the read SGPRs meanwhile (a following idiom may be interleaved)
    let lanes = if w32 { [15, 31] } else { [31, 63] };
    let chain_end = cross.map_or(steps[3], |c| c.1);
    let mut reads = [usize::MAX; 2];
    let mut sdst = [0u32; 2];
    let mut at = chain_end + 1;
    while reads.contains(&usize::MAX) {
        if at > block_end {
            return Err((block_end, format!("readlanes {}/{} of v{acc} not found in the block", lanes[0], lanes[1])));
        }
        let i = &ins[at];
        if i.name == "v_readlane_b32" && i.enc == Enc::VOP3 && i.vop3_src_raw(0) == 256 + acc {
            let lane = constant(i, i.vop3_src_raw(1));
            let Some(slot) = lane.and_then(|l| lanes.iter().position(|&x| x == l)) else {
                return Err((at, format!("readlane of v{acc} at lane {lane:?}, not {}/{}", lanes[0], lanes[1])));
            };
            if i.w[0] & 0xff00 != 0 || i.w[1] >> 27 != 0 || i.w[0] & 0xff > 105 || reads[slot] != usize::MAX {
                return Err((at, "readlane modifiers, destination or repeated lane".into()));
            }
            reads[slot] = at;
            sdst[slot] = i.w[0] & 0xff;
        } else if at != restore {
            let Some(a) = access(i) else { return Err((at, "unmodelled instruction inside the idiom".into())) };
            if a.reads_v(acc) || a.writes_v(acc) {
                return Err((at, format!("v{acc} is accessed between the reduction and its readlanes")));
            }
            if sdst.iter().zip(reads).any(|(&s, r)| r != usize::MAX && (a.reads_s(s) || a.writes_s(s))) {
                return Err((at, "readlane result touched before the scalar combine".into()));
            }
        }
        at += 1;
    }
    if sdst[0] == sdst[1] {
        return Err((reads[1], "both readlanes write the same SGPR".into()));
    }
    // ---- the scalar combine of the two halves
    let last_read = reads[0].max(reads[1]);
    let sop = (last_read + 1..=block_end)
        // PS6127 4568 selects with s17 while s18 holds half of the min.
        // The Wave32 select never reads the adjacent high mask word.
        .find(|&k| access(&ins[k]).is_none_or(|a| sdst.iter().any(|&s| {
            a.writes_s(s) || (a.reads_s(s) && !(w32 && wave32_mask_high_only(&ins[k], s)))
        })))
        .ok_or((block_end, "the readlane SGPRs are not combined in the block".to_string()))?;
    let s = &ins[sop];
    let (s0, s1) = (s.w[0] & 0xff, (s.w[0] >> 8) & 0xff);
    if !(s.name == op.scalar() && s.enc == Enc::SOP2 && ((s0, s1) == (sdst[0], sdst[1]) || (s0, s1) == (sdst[1], sdst[0]))) {
        return Err((sop, format!("readlane SGPRs s{}/s{} are consumed by {} instead of {} s{}, s{}", sdst[0], sdst[1], s.name, op.scalar(), sdst[0], sdst[1])));
    }
    // ---- the idiom temporaries are dead afterwards
    let after = |k: usize| successors(cfg, block_of, prog, k);
    let fold = s.sdst7();
    for &sr in &sdst {
        if sr != fold {
            dead_from(prog, cfg, block_of, after(sop), false, sr, w32)
                .map_err(|k| (k, format!("readlane SGPR s{sr} is read after the combine at {:#x}", ins[k].pc)))?;
        }
    }
    dead_from(prog, cfg, block_of, after(last_read), true, acc, w32)
        .map_err(|k| (k, format!("reduction VGPR v{acc} is read after the readlanes at {:#x}", ins[k].pc)))?;
    if let Some((_, combine, perm_dst)) = cross {
        // the permlane destination (often the selected value's register) holds a cross-lane value afterwards
        dead_from(prog, cfg, block_of, after(combine), true, perm_dst, w32)
            .map_err(|k| (k, format!("permlane destination v{perm_dst} is read after the idiom at {:#x}", ins[k].pc)))?;
    }
    Ok(Idiom { save, select, steps, perm: cross.map(|c| c.0), combine: cross.map(|c| c.1), restore, reads, sop, op, acc, sdst, mask, wave32: w32 })
}

/// Rewrite every recognized idiom of `prog` (see the module docs). Returns the notes, or the first refused
/// candidate as a typed refusal. Called only when the unrewritten program does not lower.
pub(crate) fn rewrite(prog: &mut Program) -> Result<Vec<String>> {
    // a program whose CFG does not build is refused by the lowering itself, with its own reason
    let Ok(cfg) = crate::cfg::build(prog) else { return Ok(vec![]) };
    let found = find(prog, &cfg);
    let mut notes = vec![];
    for f in &found {
        if let Err((at, why)) = f {
            let i = &prog.ins[*at];
            return Err(anyhow::Error::new(crate::api::Unsupported { pc: i.pc, enc: Some(i.enc), mnemonic: i.name, reason: why.clone() }));
        }
    }
    for f in found {
        let m = f.unwrap();
        for k in m.steps.into_iter().chain(m.perm).chain(m.combine) {
            let i = prog.ins[k];
            prog.ins[k] = crate::decode::Inst { pc: i.pc, enc: Enc::SOPP, op: 0, nw: i.nw, name: "s_nop", w: [0xbf80_0000, 0, 0, 0, 0] };
        }
        for k in m.reads {
            let i = &mut prog.ins[k];
            i.name = NAME;
            i.w[4] = m.op.code();
        }
        let d = prog.ins[m.save].sdst7();
        // orchestrator (r388 follow-up): M = exec & the pre-WQM live mask (spilled projected mask) is the
        // non-helper active set; the projected EXEC model computes that bit per invocation
        let over = if m.mask == d { String::new() } else { format!(", select mask s{} instead of the saved EXEC s{d}: reduction over SAVE & s{}", m.mask, m.mask) };
        notes.push(format!(
            "wave reduction idiom @{:#x}{} {} -> subgroup {} Reduce of v{} into s{}/s{} (partition-independent consumer at {:#x}{over})",
            prog.ins[m.save].pc,
            if m.wave32 { " (Wave32)" } else { "" },
            m.op.vector(),
            m.op.label(),
            m.acc,
            m.sdst[0],
            m.sdst[1],
            prog.ins[m.sop].pc
        ));
    }
    Ok(notes)
}

/// The program contains a recognizer candidate (cheap pre-check for the retry in `driver`).
pub(crate) fn has_candidate(prog: &Program) -> bool {
    prog.ins.iter().any(|i| saveexec_form(i).is_some())
        && prog.ins.iter().any(|i| i.dpp_sdwa().is_some_and(|(tag, ctl)| tag == 250 && (ctl >> 8) & 0x1ff == 0x111))
}

/// Lower one synthetic readlane: SGPR := subgroup reduction of the selected value. Every invocation running the
/// projected straight-line program executes it; invocations outside the current predicated arm (whose saved EXEC
/// bit is 0) contribute the identity, like the stock cndmask.
pub(crate) fn lower(cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()> {
    let Some(red) = RedOp::from_code(i.w[4]) else {
        return Err(cx.unsupported(idx, "synthetic wave reduction without a reduction kind"));
    };
    if cx.wave == crate::api::WaveModel::Workgroup {
        return Err(cx.unsupported(idx, "wave reduction idiom in the Workgroup wave model (the exact Wave64 transport has no native reduction)"));
    }
    let acc = vgpr(i.vop3_src_raw(0)).ok_or_else(|| cx.unsupported(idx, "wave reduction source is not a VGPR"))?;
    let dst = i.w[0] & 0xff;
    let value = cx.v(acc);
    let t = cx.b.t_u32;
    let identity = cx.b.ku(red.identity());
    let value = match cx.current_arm() {
        Some(arm) => cx.b.emit(op::SELECT, t, &[arm, value, identity]),
        None => value,
    };
    cx.b.capability(cap::GROUP_NON_UNIFORM);
    cx.b.capability(cap::GROUP_NON_UNIFORM_ARITHMETIC);
    let scope = cx.b.ku(3); // Subgroup
    let reduced = cx.b.emit(red.spirv(), t, &[scope, 0 /* GroupOperation Reduce */, value]);
    cx.set_s(dst, reduced);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;

    fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    // Encodings (RDNA2) of the PS_TexturedLit_5c439494 windows.
    const ORN2_SAVEEXEC_VCC: u32 = 0xbeea_287e; // s_orn2_saveexec_b64 vcc, exec (SOP1 op 0x28, sdst 106, src exec)
    const MOV_EXEC_VCC: u32 = 0xbefe_046a; // s_mov_b64 exec, vcc
    const END: u32 = 0xbf81_0000;
    const WAITCNT: u32 = 0xbf8c_3f70;

    fn vop2(opc: u32, dst: u32, src0: u32, vsrc1: u32) -> u32 {
        (opc << 25) | (dst << 17) | (vsrc1 << 9) | src0
    }
    fn dpp(opc: u32, acc: u32, ctrl: u32) -> [u32; 2] {
        [vop2(opc, acc, 250, acc), 0xff00_0000 | (ctrl << 8) | acc]
    }
    /// VOP3 `op` with three 9-bit sources.
    fn vop3(opc: u32, dst: u32, s: [u32; 3]) -> [u32; 2] {
        [0xd400_0000 | (opc << 16) | dst, s[0] | (s[1] << 9) | (s[2] << 18)]
    }
    fn readlane(sdst: u32, acc: u32, lane: u32) -> [u32; 2] {
        vop3(0x360, sdst, [256 + acc, 128 + lane, 0])
    }
    fn sop2(opc: u32, dst: u32, a: u32, b: u32) -> u32 {
        0x8000_0000 | (opc << 23) | (dst << 16) | (b << 8) | a
    }

    // VOP2 opcodes: v_cndmask_b32 1, v_min_u32 0x13, v_max_u32 0x14, v_or_b32 0x1c; SOP2: s_min_u32 7,
    // s_max_u32 9, s_or_b32 0x10.
    fn idiom(vop: u32, sop: u32, identity_raw: u32, x: u32, acc: u32, perm: u32, sa: u32, sb: u32, fold: u32, tail: &[u32]) -> Vec<u32> {
        let mut w = vec![ORN2_SAVEEXEC_VCC, WAITCNT, vop2(1, acc, identity_raw, x)];
        for c in [0x111, 0x112, 0x114, 0x118] {
            w.extend(dpp(vop, acc, c));
        }
        w.extend(vop3(0x378, perm, [256 + acc, 0xc1, 0xc1])); // v_permlanex16_b32 perm, acc, -1, -1
        w.push(vop2(vop, acc, 256 + acc, perm));
        w.push(MOV_EXEC_VCC);
        w.extend(readlane(sa, acc, 31));
        w.push(0x7e00_0280 | (perm << 17)); // v_mov_b32 perm, 0: kills the permlane destination
        w.extend(readlane(sb, acc, 63));
        w.push(sop2(sop, fold, sa, sb));
        w.push(0x7e00_0280 | (acc << 17)); // v_mov_b32 acc, 0
        w.extend_from_slice(tail);
        w.push(END);
        w
    }

    fn recognized(words: &[u32]) -> Vec<Result<Idiom, Refusal>> {
        let p = prog(words);
        let cfg = crate::cfg::build(&p).unwrap();
        find(&p, &cfg)
    }

    #[test]
    fn texturedlit_min_window_is_recognized() {
        // 0x618..0x680: X = v0, acc = v34, P = v0, s40/s41 -> s77
        let w = idiom(0x13, 7, 0xc1, 0, 34, 0, 40, 41, 77, &[]);
        let found = recognized(&w);
        assert_eq!(found.len(), 1);
        let m = found[0].as_ref().unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((m.op, m.acc, m.sdst), (RedOp::UMin, 34, [40, 41]));
    }

    #[test]
    fn texturedlit_max_and_or_windows_are_recognized() {
        let w = idiom(0x14, 9, 0x80, 1, 36, 1, 48, 49, 50, &[]);
        assert_eq!(recognized(&w)[0].as_ref().unwrap().op, RedOp::UMax);
        let w = idiom(0x1c, 0x10, 0x80, 1, 28, 0, 4, 5, 8, &[]);
        assert_eq!(recognized(&w)[0].as_ref().unwrap().op, RedOp::Or);
    }

    /// TL_PS_PBR_MATERIAL_STANDARD_01f53428 (dis/tl.bin) 0x1fb0..0x2088, verbatim: two interleaved Wave32 idioms
    /// (UMin of v8 on s10 = exec & live, UMax of v5 on s11 started by `s_orn2_saveexec_b32 vcc_lo, vcc_lo` while
    /// the first idiom's readlanes 15/31 and s_min_u32 s16 run inside its whole-wave window).
    const TL_MINMAX: [u32; 55] = [
        0x870a0b7e, 0x870b0b7e, 0x02000300, 0xbeea407e, 0xb03c01b6, 0xd5010008, 0x002a08c1, 0x923d8c8c, 0xf4081100,
        0xfa000010, 0xf4081201, 0xfa000000, 0xf4081301, 0xfa0000a0, 0x261010fa, 0xff011108, 0xf4081401, 0xfa0001b0,
        0xf4081501, 0xfa0001e0, 0xf4081602, 0xfa000030, 0x261010fa, 0xff011208, 0x261010fa, 0xff011408, 0x261010fa,
        0xff011808, 0xbefe036a, 0xbf800000, 0xbeea406a, 0xd5010005, 0x002e0a80, 0xd7600000, 0x00011f08, 0xd7600001,
        0x00013f08, 0x280a0afa, 0xff011105, 0x83900100, 0x280a0afa, 0xff011205, 0x280a0afa, 0xff011405, 0x280a0afa,
        0xff011805, 0xbefe036a, 0x7d86005f, 0x4a020008, 0xd7600006, 0x00011f05, 0xd7600007, 0x00013f05, 0x02760300,
        0x84890706,
    ];
    /// Same program 0x20f4..0x2158: Wave32 Or idiom with scalar spill writelanes inside the whole-wave window.
    const TL_OR: [u32; 26] = [
        0x8706007e, 0xbeea407e, 0x8f008510, 0xd761001a, 0x00012200, 0xd761001a, 0x00010a2c, 0xd761001a, 0x00012001,
        0xbf8c3f70, 0xd5010004, 0x001a7880, 0x380808fa, 0xff011104, 0x380808fa, 0xff011204, 0x380808fa, 0xff011404,
        0x380808fa, 0xff011804, 0xbefe036a, 0xd7600000, 0x00011f04, 0xd7600001, 0x00013f04, 0x88060100,
    ];

    #[test]
    fn tiled_lighting_wave32_interleaved_windows_are_recognized() {
        let mut w = TL_MINMAX.to_vec();
        w.push(END);
        let found = recognized(&w);
        assert_eq!(found.len(), 2, "{found:?}");
        let a = found[0].as_ref().unwrap_or_else(|e| panic!("{e:?}"));
        let b = found[1].as_ref().unwrap_or_else(|e| panic!("{e:?}"));
        assert!(a.wave32 && b.wave32 && a.perm.is_none());
        assert_eq!((a.op, a.acc, a.sdst, a.mask), (RedOp::UMin, 8, [0, 1], 10));
        assert_eq!((b.op, b.acc, b.sdst, b.mask), (RedOp::UMax, 5, [6, 7], 11));
        let mut p = prog(&w);
        let notes = rewrite(&mut p).unwrap();
        assert!(notes.iter().all(|n| n.contains("(Wave32)")), "{notes:?}");
        assert_eq!(p.ins.iter().filter(|i| i.name == NAME).count(), 4);
        assert!(!p.ins.iter().any(|i| i.dpp_sdwa().is_some()));
    }

    #[test]
    fn tiled_lighting_wave32_or_with_spill_writelanes_is_recognized() {
        let mut w = TL_OR.to_vec();
        w.push(END);
        let found = recognized(&w);
        let m = found[0].as_ref().unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((m.op, m.acc, m.sdst, m.mask), (RedOp::Or, 4, [0, 1], 6));
    }

    #[test]
    fn wave32_select_between_readlanes_and_combine_only_reads_low_mask() {
        let mut words = TL_OR[..25].to_vec();
        words[21] = 0xd760_0012;
        words[23] = 0xd760_0013;
        words.extend(vop3(0x101, 2, [128, 264, 17]));
        words.extend([0x8806_1312, END]);
        assert!(recognized(&words)[0].is_ok());
        for src in [[18, 264, 17], [128, 264, 18]] {
            words[25..27].copy_from_slice(&vop3(0x101, 2, src));
            assert!(recognized(&words)[0].is_err());
        }
    }

    #[test]
    fn wave32_accumulator_reuse_only_kills_the_written_lane() {
        let write = vop3(0x361, 4, [6, 128 + 7, 0]);
        let mut words = TL_OR.to_vec();
        words.extend(write);
        words.extend(readlane(2, 4, 7));
        words.push(END);
        assert!(recognized(&words)[0].is_ok());

        for read in [readlane(2, 4, 8), vop3(0x360, 2, [256 + 4, 9, 0])] {
            let mut words = TL_OR.to_vec();
            words.extend(write);
            words.extend(read);
            words.push(END);
            assert!(recognized(&words)[0].as_ref().unwrap_err().1.contains("reduction VGPR v4"));
        }
        // A whole-vector read is still unsafe even after a valid scalar reload.
        words.pop();
        words.extend([0x7e02_0304, END]); // v_mov_b32 v1, v4
        assert!(recognized(&words)[0].is_err());
    }

    #[test]
    fn wave32_lane_reuse_requires_the_same_slot_on_every_path() {
        // Branch to the second write, or write then jump to the common read.
        let diamond = |first: [u32; 2], second: [u32; 2]| {
            let mut words = vec![0xbf84_0003];
            words.extend(first);
            words.push(0xbf82_0002);
            words.extend(second);
            words.extend(readlane(2, 90, 7));
            words.push(END);
            let p = prog(&words);
            let cfg = crate::cfg::build(&p).unwrap();
            dead_from(&p, &cfg, &block_map(&p, &cfg), vec![0], true, 90, true)
        };
        let write = vop3(0x361, 90, [6, 128 + 7, 0]);
        let other = vop3(0x361, 90, [8, 128 + 8, 0]);
        let bypass = [WAITCNT, WAITCNT];
        assert_eq!(diamond(write, vop3(0x361, 90, [8, 128 + 7, 0])), Ok(()));
        assert_eq!(diamond(write, other), Err(4));
        assert_eq!(diamond(other, write), Err(4));
        assert_eq!(diamond(write, bypass), Err(5));
        assert_eq!(diamond(bypass, write), Err(5));
    }

    #[test]
    fn accumulator_spill_requires_plain_wave32_operands() {
        let check = |write: [u32; 2], wave32| {
            let p = prog(&[write[0], write[1], END]);
            let cfg = crate::cfg::build(&p).unwrap();
            dead_from(&p, &cfg, &block_map(&p, &cfg), vec![0], true, 40, wave32)
        };
        let plain = vop3(0x361, 40, [9, 128 + 7, 0]);
        assert_eq!(check(plain, true), Ok(()));
        assert_eq!(check(plain, false), Err(0));
        for src in [[256 + 40, 135, 0], [256 + 1, 135, 0], [9, 256 + 40, 0], [9, 10, 0]] {
            assert_eq!(check(vop3(0x361, 40, src), true), Err(0));
        }
        assert_eq!(check([plain[0] | 0x100, plain[1]], true), Err(0));
        assert_eq!(check([plain[0], plain[1] | (1 << 29)], true), Err(0));
    }

    #[test]
    fn saveexec_source_must_hold_the_current_exec() {
        // second idiom's `s_orn2_saveexec_b32 vcc_lo, vcc_lo` without the preceding `s_mov_b32 exec_lo, vcc_lo`
        let mut w = TL_MINMAX.to_vec();
        w[28] = 0xbf80_0000; // restore of the first idiom -> s_nop: both idioms now refused
        w.push(END);
        let found = recognized(&w);
        assert!(found.iter().any(|f| f.as_ref().is_err_and(|e| e.1.contains("does not make EXEC the whole wave"))), "{found:?}");
    }

    #[test]
    fn cable_select_on_another_mask_is_recognized_and_flagged() {
        // PS_Cable 0xff4..0x1060: v_cndmask_b32 v12, -1, v5, s[36:37] (VOP3 0x101; s36 = exec & exact mask)
        let mut w = idiom(0x13, 7, 0xc1, 5, 12, 5, 32, 33, 0, &[]);
        let sel = vop3(0x101, 12, [0xc1, 256 + 5, 36]);
        w.splice(2..3, sel);
        let found = recognized(&w);
        let m = found[0].as_ref().unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((m.op, m.mask), (RedOp::UMin, 36));
        let notes = rewrite(&mut prog(&w)).unwrap();
        assert!(notes[0].contains("select mask s36 instead of the saved EXEC s106"), "{}", notes[0]);
    }

    #[test]
    fn wrong_identity_or_scalar_op_or_live_temporary_is_refused() {
        // umin with identity 0
        let w = idiom(0x13, 7, 0x80, 0, 34, 0, 40, 41, 77, &[]);
        assert!(recognized(&w)[0].as_ref().unwrap_err().1.contains("identity"));
        // v_min chain folded with s_max
        let w = idiom(0x13, 9, 0xc1, 0, 34, 0, 40, 41, 77, &[]);
        assert!(recognized(&w)[0].as_ref().unwrap_err().1.contains("consumed by"));
        // s40 (half reduction) read after the fold: s_mov_b32 s2, s40
        let w = idiom(0x13, 7, 0xc1, 0, 34, 0, 40, 41, 77, &[0xbe82_0328]);
        assert!(recognized(&w)[0].as_ref().unwrap_err().1.contains("read after the combine"));
    }

    #[test]
    fn rewrite_replaces_chain_and_readlanes() {
        let w = idiom(0x13, 7, 0xc1, 0, 34, 0, 40, 41, 77, &[]);
        let mut p = prog(&w);
        let notes = rewrite(&mut p).unwrap();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("subgroup UMin"));
        assert_eq!(p.ins.iter().filter(|i| i.name == NAME).count(), 2);
        assert!(!p.ins.iter().any(|i| i.name == "v_permlanex16_b32" || i.dpp_sdwa().is_some()));
        let a = access(p.ins.iter().find(|i| i.name == NAME).unwrap()).unwrap();
        assert!(a.reads_v(34) && a.writes_s(40) && !a.writes_v(40));
    }

    #[test]
    fn partition_independence_of_the_reduction_model() {
        // The consumer tests a lane's own value against the reduction (word range [min>>5, max>>5], own bit of the
        // OR). For every idempotent op, the reduction over ANY lane set containing the lane absorbs the lane's own
        // value exactly as the 64-lane stock fold does, so the per-lane effect is partition-independent.
        let xs: Vec<u32> = (0..64u32).map(|l| l.wrapping_mul(2654435761) >> 7).collect();
        let save: u64 = 0xf0f0_3c3c_aaaa_0001;
        for op in RedOp::ALL {
            let sel = |l: usize| if save >> l & 1 == 1 { xs[l] } else { op.identity() };
            let wave = (0..64).map(sel).fold(op.identity(), |a, b| op.apply(a, b));
            assert_eq!(op.apply(wave, wave), wave);
            for part in [8usize, 16, 32, 64] {
                for l in (0..64).filter(|l| save >> l & 1 == 1) {
                    let base = l / part * part;
                    let sub = (base..base + part).map(sel).fold(op.identity(), |a, b| op.apply(a, b));
                    assert_eq!(op.apply(sub, xs[l]), sub, "{op:?} part {part} lane {l}");
                    assert_eq!(op.apply(wave, xs[l]), wave);
                }
            }
        }
    }
}
