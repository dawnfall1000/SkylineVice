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

fn uniform(prog: &Program, start: usize, at: usize, reg: u32, depth: u32, seen: &mut BTreeSet<(usize, u32)>) -> Result<(), String> {
    if !seen.insert((at, reg)) {
        return Ok(());
    }
    if depth > 64 {
        return Err("definition slice deeper than 64".into());
    }
    let def = (start..at).rev().find(|&j| vgpr_writes(&prog.ins[j]).is_none_or(|w| covers(&w, reg)));
    let Some(j) = def else {
        return Err(format!("v{reg} reaches the read from the stage entry (per-lane hardware input)"));
    };
    let d = &prog.ins[j];
    if !lane_local(d) {
        return Err(format!("v{reg} is defined by {} at {:#x}, not a lane-local function of explicit operands", d.name, d.pc));
    }
    let a = regs::access(d).ok_or_else(|| format!("register model does not know {} at {:#x}", d.name, d.pc))?;
    for r in 0..256 {
        if a.reads_v(r) {
            uniform(prog, start, j, r, depth + 1, seen)?;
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
    uniform(prog, floor, at, src - 256, 0, &mut BTreeSet::new())
        .map_err(|e| format!("{e} (same-epoch slice from {:#x})", prog.ins.get(floor).map_or(0, |x| x.pc)))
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

    fn prog(words: &[u32]) -> Program {
        decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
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
