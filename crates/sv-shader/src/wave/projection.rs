//! A proof boundary for wave instructions whose results are observed by one
//! invocation at a time. This is not a general Wave64-to-Wave32 ballot cast.
use crate::api::Stage;
use crate::ctx::EXEC;
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::regs::access;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(crate) struct Wqm {
    pub save: usize,
    pub expand: usize,
    pub restore: usize,
    pub saved: u32,
}

pub(crate) struct Projection {
    pub(crate) wqm: Option<Wqm>,
    pub(crate) spills: BTreeSet<u32>,
    pub(crate) erase_exec_skips: bool,
    /// `v_readfirstlane_b32` instruction indices proven to read a wave-uniform value every invocation holds
    /// (`super::uniform`): lowered as the invocation's own value.
    pub(crate) uniform_reads: BTreeSet<usize>,
}

pub(super) fn exchange(i: &Inst) -> bool {
    matches!(i.name, "v_readlane_b32" | "v_writelane_b32")
}

pub(super) fn mask_producer(i: &Inst) -> bool {
    i.name.starts_with("v_cmp")
        || matches!(
            i.name,
            "v_add_co_u32"
                | "v_addc_co_u32"
                | "v_sub_co_u32"
                | "v_subrev_co_u32"
                | "v_subb_co_u32"
                | "v_addc_u32"
                | "v_subb_u32"
        )
}

pub(crate) fn spill_slot(i: &Inst, wave32: bool) -> Option<(u32, u32)> {
    if i.enc != Enc::VOP3 || i.w[0] & 0xff00 != 0 || i.w[1] >> 18 != 0 {
        return None;
    }
    let Src::K(lane, _) = src9(i.vop3_src_raw(1), i.lit()).ok()? else {
        return None;
    };
    let value = src9(i.vop3_src_raw(0), i.lit()).ok()?;
    let dst = i.w[0] & 255;
    let bank = match (i.name, value) {
        ("v_readlane_b32", Src::V(bank)) if dst <= 105 => bank,
        ("v_writelane_b32", Src::V(_)) => return None,
        ("v_writelane_b32", _) => dst,
        _ => return None,
    };
    Some((bank, lane & if wave32 { 31 } else { 63 }))
}

fn fragment_wqm(stage: Stage, ins: &[Inst]) -> Option<Wqm> {
    if stage != Stage::Pixel {
        return None;
    }
    let mut expands = ins
        .iter()
        .enumerate()
        .filter(|(_, i)| i.name == "s_wqm_b64");
    let (expand, i) = expands.next()?;
    if i.w[0] & 255 != EXEC || i.sdst7() != EXEC {
        return None;
    }
    let later: Vec<&Inst> = expands.map(|(_, i)| i).collect();
    let mov64 = |i: &Inst| i.name == "s_mov_b64" && i.enc == Enc::SOP1;
    let (save, i) = ins[..expand]
        .iter()
        .enumerate()
        .rfind(|(_, i)| mov64(i) && i.w[0] & 255 == EXEC)?;
    let saved = i.sdst7();
    if saved > 104 || saved & 1 != 0 {
        return None;
    }
    // Later re-expansions must be `s_wqm_b64 exec, saved`; the proof (`exec::prove`) additionally requires `saved`
    // to still equal the entry EXEC there. Several expansions force the whole-quad-to-the-end form.
    if later.iter().any(|i| i.sdst7() != EXEC || i.w[0] & 255 != saved) {
        return None;
    }
    let restore = (expand + 1..ins.len()).find(|&j| later.is_empty() && {
        let i = &ins[j];
        mov64(i) && i.sdst7() == EXEC && i.w[0] & 255 == saved
    });
    // The title's helper inputs must come from the rasterizer or from code
    // inside the WQM region, not from stale predicated VGPR definitions.
    if ins[..expand].iter().any(|i| {
        let null_export = i.enc == Enc::EXP && i.w[0] & 0xf == 0 && (i.w[0] >> 4) & 0x3f == 9;
        !(null_export
            || matches!(
                i.enc,
                Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC | Enc::SOPP | Enc::SMEM
            ))
            || (!null_export && access(i).is_none_or(|a| a.writes_s(EXEC) || a.writes_s(EXEC + 1)))
    }) {
        return None;
    }
    let Some(restore) = restore.filter(|_| later.is_empty()) else {
        // Whole-quad EXEC for the rest of the program (the title re-masks later with `s_and exec, m, saved`).
        // Every Vulkan invocation of the quad runs the straight-line projected program, so the whole-quad EXEC
        // bit is 1 for every invocation, and narrowing afterwards is ordinary lane-local mask algebra.
        // Encoded as restore == expand (empty exact/whole/exact region).
        return Some(Wqm { save, expand, restore: expand, saved });
    };
    // Admit only an exact->whole->exact, straight-line, read-only region. In
    // particular, WQM-to-CMPX can leave a subset of helpers active: it cannot
    // be represented by an unconditional native derivative group.
    if ins[expand + 1..restore].iter().any(|i| {
        i.name.starts_with("v_cmpx")
            || matches!(i.enc, Enc::EXP | Enc::DS | Enc::FLAT)
            || (i.enc == Enc::MIMG && !i.name.starts_with("image_sample") && i.name != "image_load")
            || (matches!(i.enc, Enc::MUBUF | Enc::MTBUF) && !i.name.contains("load"))
    }) {
        // Not the exact/whole/exact shape: still lane-local, with the whole-quad EXEC kept to the end.
        return Some(Wqm { save, expand, restore: expand, saved });
    }
    Some(Wqm {
        save,
        expand,
        restore,
        saved,
    })
}

fn exec_skip_has_no_observable_false_arm(prog: &Program, idx: usize, end: usize) -> bool {
    let branch = &prog.ins[idx];
    if branch.name != "s_cbranch_execz" {
        return false;
    }
    let Some(target) = prog.index_of(branch.branch_target()) else {
        return false;
    };
    if target <= idx || target > end {
        return false;
    }
    // At EXEC==0 these instructions leave both scalar and vector state alone.
    // No implicit derivatives, unpredicated lane ops, wave observations,
    // memory operations, control edges, or SCC/EXEC changes in the interval.
    prog.ins[idx + 1..target].iter().all(|i| {
        (matches!(
            i.enc,
            Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VINTRP
        ) && !mask_producer(i)
            && !exchange(i)
            && !i.name.starts_with("v_read"))
            || matches!(i.name, "s_nop" | "s_waitcnt")
    })
}

/// DPP16 quad permutation with full row/bank masks in a fragment shader: every invocation of the Vulkan quad (helpers
/// included) executes the straight-line projected program, so the native quad exchange sees the whole quad.
fn fragment_quad_dpp(tag: u32, ctl: u32) -> bool {
    tag == 250 && (ctl >> 8) & 511 <= 0xff && (ctl >> 24) & 0xf == 0xf && (ctl >> 28) & 0xf == 0xf
}

/// Image sampling whose result does not depend on quad derivatives (explicit LOD / gradients).
fn derivative_free_sample(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("image_sample").or_else(|| name.strip_prefix("image_gather4")) else {
        return false;
    };
    rest.split('_').any(|t| matches!(t, "lz" | "l" | "d" | "cd"))
}

pub(crate) fn prove_shape(stage: Stage, wave32: bool, prog: &Program) -> Option<Projection> {
    prove_shape_why(stage, wave32, prog).ok()
}

/// As `prove_shape`, with the exact refusal (instruction index, reason).
pub(crate) fn prove_shape_why(stage: Stage, wave32: bool, prog: &Program) -> Result<Projection, (usize, String)> {
    let none = |idx: usize, why: &str| -> Result<Projection, (usize, String)> { Err((idx, why.to_string())) };
    // The register audit only uses lexical instruction order. Erased skips are proven in `exec`.
    let Some(end) = prog.ins.iter().position(|i| i.name == "s_endpgm") else {
        return none(0, "no s_endpgm");
    };
    let ins = &prog.ins[..=end];
    let mut spills = BTreeSet::new();
    let mut written = BTreeSet::new();
    let mut wanted = false;
    let mut erase_exec_skips = false;
    let mut uniform_reads = BTreeSet::new();
    // The NGG passthrough prologue (GS_ALLOC_REQ, primitive export, EXEC := live vertex lanes) is lowered to
    // nothing by `ngg` once proven; any other s_sendmsg is refused there.
    let vertex = matches!(stage, Stage::Vertex | Stage::Primitive);
    let prologue = if vertex { crate::ngg::prologue(prog) } else { None };
    let start = super::uniform::entry_start(prog, vertex);
    for (idx, i) in ins.iter().enumerate() {
        if prologue.is_some_and(|(first, last)| (first..=last).contains(&idx)) {
            continue;
        }
        if i.name == "v_readfirstlane_b32" {
            if stage == Stage::Pixel || super::uniform::prove_first_lane(prog, start, idx).is_err() {
                return None;
            }
            uniform_reads.insert(idx);
            wanted = true;
            continue;
        }
        if i.name.starts_with("s_cbranch") {
            erase_exec_skips = true;
        }
        if matches!(
            i.name,
            "s_setpc_b64" | "s_swappc_b64" | "s_sendmsg"
        )
            || i.dpp_sdwa().is_some_and(|(tag, ctl)| tag != 249 && !(stage == Stage::Pixel && !wave32 && fragment_quad_dpp(tag, ctl)))
            || matches!(
                i.name,
                "v_readfirstlane_b32"
                    | "v_permlane16_b32"
                    | "v_permlanex16_b32"
                    | "ds_swizzle_b32"
                    | "v_mbcnt_lo_u32_b32"
                    | "v_mbcnt_hi_u32_b32"
            )
        {
            return none(idx, &format!("{}: needs exact Wave64 lane semantics", i.name));
        }
        if exchange(i) {
            let Some((bank, slot)) = spill_slot(i, wave32) else {
                return none(idx, "lane exchange is not a scalar spill slot");
            };
            if i.name == "v_writelane_b32" {
                written.insert((bank, slot));
            } else if !written.contains(&(bank, slot)) {
                return none(idx, "readlane of a slot never written");
            }
            spills.insert(bank);
            wanted = true;
        }
        wanted |= mask_producer(i);
    }
    let wqm = fragment_wqm(stage, ins);
    if erase_exec_skips || ins.iter().any(|i| i.name == "s_branch") {
        let span = wqm.map(|w| crate::exec::WqmSpan { save: w.save, expand: w.expand, restore: w.restore });
        crate::exec::prove(prog, end, span)?;
    }
    if stage == Stage::Pixel && wqm.is_none() && ins.iter().any(|i| i.name == "s_wqm_b64") {
        return none(0, "fragment WQM is not the proven straight-line exact/whole/exact region");
    }
    if stage == Stage::Pixel {
        if let Some((idx, i)) = ins.iter().enumerate().find(|(idx, i)| {
            (i.name.starts_with("image_sample") || i.name.starts_with("image_gather") || i.name == "image_get_lod")
                && !derivative_free_sample(i.name)
                && !wqm.is_some_and(|w| if w.restore == w.expand { *idx > w.expand } else { (w.expand + 1..w.restore).contains(idx) })
        }) {
            return none(idx, &format!("{}: implicit-derivative sample outside the WQM region", i.name));
        }
    }
    (wanted || wqm.is_some()).then_some(Projection {
        wqm,
        spills,
        erase_exec_skips,
        uniform_reads,
    })
    if wanted || wqm.is_some() {
        Ok(Projection { wqm, spills, erase_exec_skips })
    } else {
        none(0, "no wave instruction to project")
    }
}

/// Dev-tool entry (`exec_probe`): the projection verdict for a decoded program, as a plain string.
pub fn prove_shape_why_public(stage: Stage, wave32: bool, prog: &Program) -> Result<(), String> {
    prove_shape_why(stage, wave32, prog)
        .map(|_| ())
        .map_err(|(idx, why)| format!("{:#x}: {why}", prog.ins.get(idx).map_or(0, |i| i.pc)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::decode_program_general;
    use crate::{Options, StageInput, StageKey};

    fn shape(words: &[u32]) -> Program {
        decode_program_general(
            &words
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    #[test]
    fn spill_selector_keeps_all_six_bits_and_requires_a_writer() {
        let write = [0xd761_0030, 0x0001_4001]; // v48[32] <- s1
        let read = [0xd760_0002, 0x0001_4130]; // s2 <- v48[32]
        let p = shape(&[write[0], write[1], read[0], read[1], 0xbf81_0000]);
        assert_eq!(spill_slot(&p.ins[0], false), Some((48, 32)));
        assert_eq!(spill_slot(&p.ins[0], true), Some((48, 0)));
        assert!(prove_shape(Stage::Pixel, false, &p).is_some());
        let p = shape(&[read[0], read[1], 0xbf81_0000]);
        assert!(prove_shape(Stage::Pixel, false, &p).is_none());
    }

    #[test]
    fn ngg_vertex_uniform_readfirstlane_is_projected() {
        let mut w = vec![0xbfa0_0003u32];
        for (a, b) in crate::ngg::PROLOGUE {
            w.push(a);
            w.extend(b);
        }
        let prologue_len = w.len();
        // weathering VS 0-6954: v6 = cvt(s9); rcp_iflag; mul 0x4f7ffffe; cvt_u32; s107 = readfirstlane v6
        w.extend([0x7e0c_0c09, 0x7e0c_5706, 0x100c_0cff, 0x4f7f_fffe, 0x7e0c_0f06, 0x7ed6_0506, 0xbf81_0000]);
        let plan = prove_shape(Stage::Vertex, false, &shape(&w)).expect("uniform scalarization projects");
        assert_eq!(plan.uniform_reads.len(), 1);
        // s107 = readfirstlane v5 (VertexID, a per-lane input) stays refused
        w.truncate(prologue_len);
        w.extend([0x7ed6_0505, 0xbf81_0000]);
        assert!(prove_shape(Stage::Vertex, false, &shape(&w)).is_none());
    }

    #[test]
    fn fragment_wqm_requires_saved_exact_and_no_cmpx_inside() {
        let (save, expand, restore, end) = (0xbe84_047e, 0xbefe_0a7e, 0xbefe_0404, 0xbf81_0000);
        assert!(prove_shape(Stage::Pixel, false, &shape(&[save, expand, restore, end])).is_some());
        // a compare that narrows EXEC inside the region is not the exact/whole/exact shape; it is lowered as the
        // whole-quad EXEC kept to the end (restore == expand) instead
        let plan = prove_shape(Stage::Pixel, false, &shape(&[save, expand, 0x7c38_0080, restore, end])).unwrap();
        assert_eq!(plan.wqm.map(|w| (w.expand, w.restore)), Some((1, 1)));
    }

    fn pixel(words: &[u32]) -> anyhow::Result<crate::Lowered> {
        let code = words
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect::<Vec<_>>();
        let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        input.shader_registers.extend([(0x1b3, 0), (0x1b4, 0)]);
        crate::lower(&input, &Options::default())
    }

    #[test]
    fn projection_exec_skip_only_erases_predicated_vector_updates() {
        const CMPX: u32 = 0x7c38_0080;
        const EXECZ_NEXT_PLUS_ONE: u32 = 0xbf88_0001;
        const MOV_V0_ZERO: u32 = 0x7e00_0280;
        const MOV_S0_ZERO: u32 = 0xbe80_0380;
        const END: u32 = 0xbf81_0000;
        let good = pixel(&[CMPX, EXECZ_NEXT_PLUS_ONE, MOV_V0_ZERO, END]).unwrap();
        assert!(
            good.notes
                .iter()
                .any(|n| n.contains("lane-local wave projection"))
        );
        const READ_S0: u32 = 0xbe81_0300; // s_mov_b32 s1, s0: the skipped scalar write is live
        let dead = pixel(&[CMPX, EXECZ_NEXT_PLUS_ONE, MOV_S0_ZERO, END]);
        assert!(dead.is_ok(), "a dead scalar write inside a skip is erasable: {dead:?}");
        let err = pixel(&[CMPX, EXECZ_NEXT_PLUS_ONE, MOV_S0_ZERO, READ_S0, END]).unwrap_err();
        assert!(format!("{err:#}").contains("needs exact Wave64"));
    }

    #[test]
    fn projection_spill_refuses_ordinary_vgpr_alias_and_numeric_mask_read() {
        let spill = [
            0xd761_0030,
            0x0001_4001,
            0xd760_0002,
            0x0001_4130,
            0xbf81_0000,
        ];
        assert!(pixel(&spill).is_ok());
        let mut bad = spill.to_vec();
        bad.insert(2, 0x7e00_0330); // v_mov_b32 v0, v48
        let err = pixel(&bad).unwrap_err();
        assert!(format!("{err:#}").contains("ordinary VGPR"));
        let err = pixel(&[0x7d84_0080, 0xbe81_036a, 0xbf81_0000]).unwrap_err();
        assert!(format!("{err:#}").contains("numeric read of projected wave-mask word s106"));
    }

    #[test]
    fn fragment_wqm_handles_helper_builtin_without_a_ballot() {
        let lowered = pixel(&[
            0xbe84_047e,
            0xbefe_0a7e,
            0xbe80_0380,
            0x7e00_0280,
            0xbefe_0404,
            0xbf81_0000,
        ])
        .unwrap();
        let decorate = crate::builder::op::DECORATE;
        let mut at = 5;
        let mut helper_builtin = false;
        while at < lowered.spirv.len() {
            let header = lowered.spirv[at];
            let n = (header >> 16) as usize;
            let op = header as u16;
            assert_ne!(op, crate::builder::op::GROUP_NON_UNIFORM_BALLOT);
            if op == decorate && lowered.spirv[at + 2..at + n] == [11, 23] {
                helper_builtin = true;
            }
            at += n;
        }
        assert!(helper_builtin);
    }
}
