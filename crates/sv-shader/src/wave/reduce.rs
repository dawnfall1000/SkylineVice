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
    pub perm: usize,
    pub combine: usize,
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
}

type Refusal = (usize, String);

fn neutral_scalar(i: &Inst, save_dst: u32) -> bool {
    if matches!(i.name, "s_waitcnt" | "s_waitcnt_vscnt" | "s_waitcnt_vmcnt" | "s_waitcnt_lgkmcnt" | "s_waitcnt_expcnt" | "s_nop") {
        return true;
    }
    if !matches!(i.enc, Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SMEM) {
        return false;
    }
    let Some(a) = access(i) else { return false };
    ![save_dst, save_dst + 1, EXEC, EXEC + 1].iter().any(|&r| a.reads_s(r) || a.writes_s(r))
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

/// Every CFG path from `from` (inclusive) writes register `r` before reading it (or ends).
fn dead_from(prog: &Program, cfg: &Cfg, block_of: &[usize], from: Vec<usize>, vector: bool, r: u32) -> Result<(), usize> {
    let mut seen = std::collections::HashSet::new();
    let mut work = from;
    while let Some(idx) = work.pop() {
        if idx >= prog.ins.len() || block_of[idx] == usize::MAX || !seen.insert(idx) {
            continue;
        }
        let i = &prog.ins[idx];
        let Some(a) = access(i) else { return Err(idx) };
        let (mut reads, mut writes) = if vector { (a.reads_v(r), a.writes_v(r)) } else { (a.reads_s(r), a.writes_s(r)) };
        if vector && i.enc == Enc::DS && matches!(i.name, "ds_read_addtid_b32" | "ds_write_addtid_b32") {
            // `regs::access` reads every DS field; the addtid forms address by M0 + lane id (RDNA2 ISA): no ADDR
            // VGPR, the read writes VDST (one dword) and the write reads DATA0 only.
            let w1 = i.w[1];
            (reads, writes) = if i.name == "ds_read_addtid_b32" { (false, w1 >> 24 & 0xff == r) } else { (w1 >> 8 & 0xff == r, false) };
        }
        if reads {
            return Err(idx);
        }
        if writes {
            continue;
        }
        work.extend(successors(cfg, block_of, prog, idx));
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

/// All idiom candidates of `prog`: `Ok` = recognized and proven, `Err((idx, why))` = it starts like the idiom
/// (whole-wave saveexec, select, DPP row_shr:1) but some part is not the proven shape.
pub(crate) fn find(prog: &Program, cfg: &Cfg) -> Vec<Result<Idiom, Refusal>> {
    let block_of = block_map(prog, cfg);
    let mut out = vec![];
    for (save, i) in prog.ins.iter().enumerate() {
        if i.name != "s_orn2_saveexec_b64" || i.enc != Enc::SOP1 || i.w[0] & 0xff != EXEC || block_of[save] == usize::MAX {
            continue;
        }
        let d = i.sdst7();
        // candidate: the next vector instruction is a cndmask and the one after it a row_shr:1 DPP op
        let block_end = cfg.blocks[block_of[save]].last;
        let mut vec_ins = (save + 1..=block_end).filter(|&k| !neutral_scalar(&prog.ins[k], d));
        let (Some(select), Some(step0)) = (vec_ins.next(), vec_ins.next()) else { continue };
        let s0 = &prog.ins[step0];
        let looks = prog.ins[select].name == "v_cndmask_b32"
            && RedOp::of_vector(s0.name).is_some()
            && s0.enc == Enc::VOP2
            && s0.w[0] & 0x1ff == 250
            && (s0.w[1] >> 8) & 0x1ff == 0x111;
        if !looks {
            continue;
        }
        out.push(match_at(prog, cfg, &block_of, save, select).map_err(|(at, why)| (at, format!("wave reduction idiom @{:#x}: {why}", prog.ins[save].pc))));
    }
    out
}

fn match_at(prog: &Program, cfg: &Cfg, block_of: &[usize], save: usize, select: usize) -> Result<Idiom, Refusal> {
    let ins = &prog.ins;
    let d = ins[save].sdst7();
    if d % 2 != 0 || d > 106 {
        return Err((save, format!("saved mask s{d} is not an SGPR pair")));
    }
    let block_end = cfg.blocks[block_of[save]].last;
    // ---- whole-wave window: save .. restore, only idiom vector instructions and neutral scalars
    let mut window = (select..=block_end).filter(|&k| !neutral_scalar(&ins[k], d));
    // select
    let sel = &ins[select];
    let (identity_raw, x_raw, acc, mask) = match sel.enc {
        Enc::VOP2 => (sel.w[0] & 0x1ff, 256 + ((sel.w[0] >> 9) & 0xff), (sel.w[0] >> 17) & 0xff, crate::ctx::VCC),
        // r388: the tiled_lighting form selects on another lane-mask pair (`s_and_b64 M, exec, s[exact]`, i.e. the
        // non-helper lanes of the whole-quad EXEC) instead of the saved EXEC; see `Idiom::mask`
        Enc::VOP3 if sel.w[0] & 0xff00 == 0 && sel.w[1] >> 29 == 0 && sel.vop3_src_raw(2) % 2 == 0 && sel.vop3_src_raw(2) <= crate::ctx::VCC => {
            (sel.vop3_src_raw(0), sel.vop3_src_raw(1), sel.w[0] & 0xff, sel.vop3_src_raw(2))
        }
        _ => return Err((select, "select is not v_cndmask_b32 acc, ID, X on an SGPR-pair lane mask".to_string())),
    };
    let _ = window.next();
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
    let Some(restore) = window.next() else { return Err((block_end, "EXEC is not restored in the block".into())) };
    let r = &ins[restore];
    if !(r.name == "s_mov_b64" && r.enc == Enc::SOP1 && r.sdst7() == EXEC && r.w[0] & 0xff == d) {
        return Err((restore, format!("vector instruction inside the whole-wave window (expected s_mov_b64 exec, s{d})")));
    }
    // ---- readlanes of lanes 31 and 63 (any order w.r.t. the restore), nothing else touches acc meanwhile
    let mut reads = [usize::MAX; 2];
    let mut sdst = [0u32; 2];
    let mut at = combine + 1;
    while reads.contains(&usize::MAX) {
        if at > block_end {
            return Err((block_end, format!("readlanes 31/63 of v{acc} not found in the block")));
        }
        let i = &ins[at];
        if i.name == "v_readlane_b32" && i.enc == Enc::VOP3 && i.vop3_src_raw(0) == 256 + acc {
            let lane = constant(i, i.vop3_src_raw(1));
            let slot = match lane {
                Some(31) => 0,
                Some(63) => 1,
                _ => return Err((at, format!("readlane of v{acc} at lane {lane:?}, not 31/63"))),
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
        .find(|&k| access(&ins[k]).is_none_or(|a| sdst.iter().any(|&s| a.reads_s(s) || a.writes_s(s))))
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
            dead_from(prog, cfg, block_of, after(sop), false, sr)
                .map_err(|k| (k, format!("readlane SGPR s{sr} is read after the combine at {:#x}", ins[k].pc)))?;
        }
    }
    dead_from(prog, cfg, block_of, after(last_read), true, acc)
        .map_err(|k| (k, format!("reduction VGPR v{acc} is read after the readlanes at {:#x}", ins[k].pc)))?;
    // the permlane destination (often the selected value's register) holds a cross-lane value afterwards
    dead_from(prog, cfg, block_of, after(combine), true, perm_dst)
        .map_err(|k| (k, format!("permlane destination v{perm_dst} is read after the idiom at {:#x}", ins[k].pc)))?;
    Ok(Idiom { save, select, steps, perm, combine, restore, reads, sop, op, acc, sdst, mask })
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
        for k in m.steps.into_iter().chain([m.perm, m.combine]) {
            let i = prog.ins[k];
            prog.ins[k] = crate::decode::Inst { pc: i.pc, enc: Enc::SOPP, op: 0, nw: i.nw, name: "s_nop", w: [0xbf80_0000, 0, 0, 0, 0] };
        }
        for k in m.reads {
            let i = &mut prog.ins[k];
            i.name = NAME;
            i.w[4] = m.op.code();
        }
        let d = prog.ins[m.save].sdst7();
        let over = if m.mask == d { String::new() } else { format!(", select mask s{} is not the saved EXEC s{d}: lanes of SAVE outside it see a partition-dependent result", m.mask) };
        notes.push(format!(
            "wave reduction idiom @{:#x} {} -> subgroup {} Reduce of v{} into s{}/s{} (partition-independent consumer at {:#x}{over})",
            prog.ins[m.save].pc,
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
    prog.ins.iter().any(|i| i.name == "s_orn2_saveexec_b64")
        && prog.ins.iter().any(|i| i.name == "v_permlanex16_b32")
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
        assert!(notes[0].contains("select mask s36 is not the saved EXEC s106"), "{}", notes[0]);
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
