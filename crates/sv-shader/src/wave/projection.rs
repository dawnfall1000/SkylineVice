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

impl Wqm {
    pub(crate) fn contains(self, idx: usize) -> bool {
        if self.restore == self.expand {
            idx > self.expand
        } else {
            (self.expand + 1..self.restore).contains(&idx)
        }
    }
}

pub(crate) struct Projection {
    pub(crate) wqm: Option<Wqm>,
    pub(crate) spills: BTreeSet<u32>,
    pub(crate) erase_exec_skips: bool,
    /// `v_readfirstlane_b32` instruction indices proven to read a wave-uniform value every invocation holds
    /// (`super::uniform`): lowered as the invocation's own value.
    pub(crate) uniform_reads: BTreeSet<usize>,
    /// Branch plan (erased skips, predicated arms, kill exits; `crate::exec::plan`), when the program branches.
    pub(crate) exec: Option<crate::exec::ExecPlan>,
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
                | "v_mad_u64_u32"
                | "v_subrev_co_ci_u32"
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
    // r44-k3: the exact EXEC is commonly saved in VCC (`s_mov_b64 vcc, exec`), a lane-mask pair like any SGPR pair
    if (saved > 104 && saved != crate::ctx::VCC) || saved & 1 != 0 {
        return None;
    }
    // Later re-expansions must be `s_wqm_b64 exec, saved`; the proof (`exec::prove`) additionally requires `saved`
    // to still equal the entry EXEC there. Several expansions force the whole-quad-to-the-end form.
    // r49-p1: or `s_wqm_b64 exec, exec` (LLVM's nested strict-WQM entry `s_mov_b64 X, exec; s_wqm_b64 exec, exec; ..;
    // s_mov_b64 exec, X` inside the whole-quad program); `exec::plan` lowers it only where it is an identity (the
    // current EXEC is all-ones in every invocation) or the quad OR of a proven mask outside per-lane arms.
    if later.iter().any(|i| i.sdst7() != EXEC || (i.w[0] & 255 != saved && i.w[0] & 255 != EXEC)) {
        return None;
    }
    let restore = (expand + 1..ins.len()).find(|&j| later.is_empty() && {
        let i = &ins[j];
        mov64(i) && i.sdst7() == EXEC && i.w[0] & 255 == saved
    });
    // The title's helper inputs must come from the rasterizer or from code
    // inside the WQM region, not from stale predicated VGPR definitions.
    // r65-wave: with whole-quad-to-the-end (no restore), an exact-only pre-WQM MRT color export and the exact-only
    // VALU writes feeding it are admitted when every VGPR they write is fully redefined under the whole-quad EXEC
    // before its first read (`pre_wqm_dead_for_helpers`): helper invocations then never observe the stale value, and
    // the export publishes under the entry mask (a helper's bit is 0).
    let to_end = later.is_empty() && restore.is_none();
    let exact_only_prefix = |i: &Inst| -> bool {
        if !to_end {
            return false;
        }
        let Some(a) = access(i) else { return false };
        if a.writes_s(EXEC) || a.writes_s(EXEC + 1) || a.swrite != 0 {
            return false;
        }
        if i.enc == Enc::EXP {
            // MRT color export only, and the program has no second export after the expansion
            return (i.w[0] >> 4) & 0x3f < 8 && !ins[expand + 1..].iter().any(|x| x.enc == Enc::EXP);
        }
        matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3)
            && !i.name.starts_with("v_cmp")
            && !i.name.contains("interp")
            && !exchange(i)
            && !matches!(i.name, "v_readlane_b32" | "v_readfirstlane_b32" | "v_writelane_b32")
            && (0..256u32).all(|r| !a.writes_v(r) || pre_wqm_dead_for_helpers(ins, expand, r))
    };
    if ins[..expand].iter().any(|i| {
        let null_export = i.enc == Enc::EXP && i.w[0] & 0xf == 0 && (i.w[0] >> 4) & 0x3f == 9;
        if exact_only_prefix(i) {
            return false;
        }
        // constant-lane scalar spills move one SGPR, ignore EXEC and write no VGPR lane the region reads (r38-e1)
        let scalar_spill = exchange(i) && spill_slot(i, false).is_some();
        !(null_export
            || scalar_spill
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
            || (i.enc == Enc::MIMG && !i.name.starts_with("image_sample") && !matches!(i.name, "image_load" | "image_get_lod"))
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

/// r65-wave: VGPR `r`, written under the entry (exact) EXEC before `s_wqm_b64`, is dead for helper lanes: along the
/// straight-line code after the expansion (up to the first branch, EXEC write or further expansion, i.e. while EXEC
/// is the whole-quad mask) its first access is a full write, never a read.
fn pre_wqm_dead_for_helpers(ins: &[Inst], expand: usize, r: u32) -> bool {
    for i in &ins[expand + 1..] {
        let Some(a) = access(i) else { return false };
        if a.reads_v(r) {
            return false;
        }
        if a.writes_v(r) {
            return true;
        }
        if i.name.starts_with("s_cbranch") || i.name == "s_branch" || a.writes_s(EXEC) || a.writes_s(EXEC + 1) || i.name.starts_with("v_cmpx") || i.name == "s_wqm_b64" {
            return false;
        }
    }
    false
}

/// DPP16 quad permutation with full row/bank masks in a fragment shader: every invocation of the Vulkan quad (helpers
/// included) executes the straight-line projected program, so the native quad exchange sees the whole quad.
fn fragment_quad_dpp(tag: u32, ctl: u32) -> bool {
    tag == 250 && (ctl >> 8) & 511 <= 0xff && (ctl >> 24) & 0xf == 0xf && (ctl >> 28) & 0xf == 0xf
}

/// Image sampling whose result does not depend on quad derivatives (explicit LOD / gradients).
pub(crate) fn derivative_free_sample(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("image_sample").or_else(|| name.strip_prefix("image_gather4")) else {
        return false;
    };
    rest.split('_').any(|t| matches!(t, "lz" | "l" | "d" | "cd"))
}

pub(crate) fn prove_shape(stage: Stage, wave32: bool, prog: &Program) -> Option<Projection> {
    prove_shape_why(stage, wave32, prog, false).ok()
}

/// As `prove_shape`, with the exact refusal (instruction index, reason).
pub(crate) fn prove_shape_why(stage: Stage, wave32: bool, prog: &Program, allow_quad_loops: bool) -> Result<Projection, (usize, String)> {
    let none = |idx: usize, why: &str| -> Result<Projection, (usize, String)> { Err((idx, why.to_string())) };
    // The register audit only uses lexical instruction order. Erased skips are proven in `exec`.
    let Some(end) = prog.ins.iter().position(|i| i.name == "s_endpgm") else {
        return none(0, "no s_endpgm");
    };
    let ins = &prog.ins[..=end];
    let wave32_wqm = stage == Stage::Pixel && wave32 && ins.iter().any(|i| i.name == "s_wqm_b32");
    let mut spills = BTreeSet::new();
    let mut written = BTreeSet::new();
    let mut wanted = false;
    let mut erase_exec_skips = false;
    let mut uniform_reads = BTreeSet::new();
    let mut waterfall_pending: std::collections::BTreeMap<usize, String> = Default::default();
    // r47-n1: reads the straight-line proof refuses; the EXEC planner's walk may prove the source VGPR uniform
    let mut uniform_pending: std::collections::BTreeMap<usize, String> = Default::default();
    // The NGG passthrough prologue (GS_ALLOC_REQ, primitive export, EXEC := live vertex lanes) is lowered to
    // nothing by `ngg` once proven; any other s_sendmsg is refused there.
    let vertex = matches!(stage, Stage::Vertex | Stage::Primitive);
    let body_entry = vertex.then(|| crate::ngg_forms::projected_entry(prog)).flatten().filter(|&idx| idx <= end);
    let prologue = if vertex { crate::ngg::prologue(prog) } else { None };
    let start = super::uniform::entry_start(prog, vertex);
    for (idx, i) in ins.iter().enumerate() {
        if prologue.is_some_and(|(first, last)| (first..=last).contains(&idx)) {
            continue;
        }
        if i.name == "v_readfirstlane_b32" && !wave32_wqm {
            // r43 j2: a fragment program without a WQM region runs every native invocation (helpers included)
            // through the same straight-line uniform chain; the proven value is a function of wave-uniform
            // scalars only, so a helper holds the value the live lanes hold. Keep the refusal where WQM exists.
            // r44-k3: in a fragment program with WQM the helper lanes start inactive, so a definition executed before
            // the first `s_wqm_b64` is not seen by them. The proof therefore starts after that instruction: every
            // definition of the uniform chain then ran with the whole-quad EXEC, and no later instruction changes
            // EXEC before the read, so each invocation (helpers included) holds the value the first lane read.
            let first_wqm = (stage == Stage::Pixel).then(|| ins.iter().position(|x| x.name == "s_wqm_b64")).flatten();
            let uniform = match first_wqm {
                Some(w) if idx <= w => Err("pixel stage: the read precedes the whole-quad EXEC (helper lanes have not executed the chain)".to_string()),
                Some(w) => super::uniform::prove_first_lane(prog, w + 1, idx),
                None => super::uniform::prove_first_lane(prog, start, idx),
            };
            match uniform {
                Ok(()) => {
                    uniform_reads.insert(idx);
                }
                Err(why) => {
                    // r44-k3: the head of a waterfall loop reads its own value in the lane-local projection; the EXEC
                    // planner proves it lies in a per-lane loop (`wave::waterfall`)
                    if stage != Stage::Compute && super::waterfall::waterfall_read(prog, idx) {
                        waterfall_pending.insert(idx, why);
                    } else if stage != Stage::Compute {
                        uniform_pending.insert(idx, why);
                    } else {
                        return Err((idx, format!("v_readfirstlane_b32: {why}")));
                    }
                }
            }
            wanted = true;
            continue;
        }
        if i.name.starts_with("s_cbranch") {
            erase_exec_skips = true;
        }
        if wave32_wqm && i.dpp_sdwa().is_some_and(|(tag, ext)| crate::wave32_dpp::is_row(tag, ext)) {
            return none(idx, crate::wave32_dpp::PIXEL_ROW_REFUSAL);
        }
        if matches!(
            i.name,
            "s_setpc_b64" | "s_swappc_b64" | "s_sendmsg"
        )
            || i.dpp_sdwa().is_some_and(|(tag, ctl)| tag != 249 && !(stage == Stage::Pixel && (!wave32 || wave32_wqm) && fragment_quad_dpp(tag, ctl)))
            || matches!(
                i.name,
                "v_permlane16_b32"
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
    if wave32_wqm {
        let Some(span) = crate::exec::wqm32::span(ins) else {
            return none(0, "Wave32 fragment WQM lacks a straight-line rasterizer entry EXEC proof");
        };
        let exec = crate::exec::plan_wave32(prog, end, span, &spills)?;
        uniform_reads.extend(exec.word_uniform_reads.iter().chain(&exec.waterfall_reads));
        let wqm = Wqm { save: span.save, expand: span.expand, restore: span.restore, saved: ins[span.save].sdst7() };
        return Ok(Projection { wqm: Some(wqm), spills, erase_exec_skips: true, uniform_reads, exec: Some(exec) });
    }
    let wqm = fragment_wqm(stage, ins);
    if let Some(w) = wqm {
        // The extended EXEC proof and lowering both model Wave64 mask pairs.
        if wave32 && (w.restore == w.expand || erase_exec_skips) {
            return none(w.expand, "Wave32 fragment WQM requires a straight-line exact/whole/exact region");
        }
    }
    let reexpands = wqm.is_some_and(|w| ins[w.expand + 1..].iter().any(|i| i.name == "s_wqm_b64"));
    let mut exec = None;
    // r47-n1: every invocation of a non-pixel stage starts active (helper lanes start inactive in a pixel stage)
    let entry_all = stage != Stage::Pixel;
    let span = wqm.map(|w| crate::exec::WqmSpan { save: w.save, expand: w.expand, restore: w.restore });
    if erase_exec_skips || reexpands || !waterfall_pending.is_empty() || ins.iter().any(|i| i.name == "s_branch") {
        exec = Some(if let Some(entry) = body_entry {
            crate::exec::plan_after_ngg(prog, end, entry, &spills)?
        } else {
            crate::exec::plan(prog, end, span, stage != Stage::Compute, entry_all, allow_quad_loops)?
        });
    }
    if !uniform_pending.is_empty() {
        // the walk's uniform VGPR set (also when every skip is erasable, which skips the walk in `exec::plan`)
        let walked = match exec.as_ref() {
            Some(e) if e.uniform_reads.is_superset(&uniform_pending.keys().copied().collect()) => e.uniform_reads.clone(),
            _ if body_entry.is_some() => body_entry.and_then(|entry| crate::exec::plan_after_ngg(prog, end, entry, &spills).ok()).map(|p| p.uniform_reads).unwrap_or_default(),
            _ => crate::exec::plan_walk(prog, end, span, entry_all).map(|p| p.uniform_reads).unwrap_or_default(),
        };
        for (idx, why) in &uniform_pending {
            if walked.contains(idx) {
                uniform_reads.insert(*idx);
            } else {
                return Err((*idx, format!("v_readfirstlane_b32: {why} (and the planner walk does not prove the source VGPR uniform)")));
            }
        }
    }
    for (idx, why) in &waterfall_pending {
        if exec.as_ref().is_some_and(|e| e.waterfall_reads.contains(idx)) {
            uniform_reads.insert(*idx);
        } else {
            return Err((*idx, format!("v_readfirstlane_b32: {why} (and not the head of a proven per-lane waterfall loop)")));
        }
    }
    if !spills.is_empty() {
        if let Some(entry) = body_entry {
            if exec.is_none() {
                exec = Some(crate::exec::plan_after_ngg(prog, end, entry, &spills)?);
            }
        } else {
            // r38-e1: lane-set proof of the spill banks' ordinary reads (consumed by `wave::spill::prove_with`)
            let covered = crate::exec::spill_cover(prog, end, span, entry_all, &spills);
            exec.get_or_insert_with(|| crate::exec::ExecPlan::erase_all(prog, end)).covered_banks = covered;
        }
    }
    if stage == Stage::Pixel && wqm.is_none() && ins.iter().any(|i| i.name == "s_wqm_b64") {
        return none(0, "fragment WQM is not the proven straight-line exact/whole/exact region");
    }
    if stage == Stage::Pixel {
        if let Some((idx, i)) = ins.iter().enumerate().find(|(idx, i)| {
            (i.name.starts_with("image_sample") || i.name.starts_with("image_gather") || i.name == "image_get_lod")
                && !derivative_free_sample(i.name)
                && !wqm.is_some_and(|w| w.contains(*idx))
        }) {
            return none(idx, &format!("{}: implicit-derivative sample outside the WQM region", i.name));
        }
    }
    if wanted || wqm.is_some() {
        Ok(Projection { wqm, spills, erase_exec_skips, uniform_reads, exec })
    } else {
        none(0, "no wave instruction to project")
    }
}

/// Dev-tool entry (`exec_probe`, r38-e1): the EXEC planner's trace of predicated branches.
pub fn exec_trace_public(stage: Stage, prog: &Program) -> Vec<String> {
    let Some(end) = prog.ins.iter().position(|i| i.name == "s_endpgm") else { return vec![] };
    crate::exec::plan_trace(prog, end, wqm_span(stage, prog, end), stage != Stage::Pixel)
}

/// Dev-tool entry (`exec_probe`, r38-e1): summary of the proven projection's branch plan and spill-bank cover.
pub fn exec_summary_public(stage: Stage, prog: &Program) -> Option<String> {
    let p = prove_shape_why(stage, false, prog, true).ok()?;
    let e = p.exec.as_ref()?;
    Some(format!("{}; lane-covered spill banks {:?}", e.summary(), e.covered_banks))
}

/// The fragment WQM span of `prog` (first `s_endpgm` at `end`) in the EXEC prover's form.
pub(crate) fn wqm_span(stage: Stage, prog: &Program, end: usize) -> Option<crate::exec::WqmSpan> {
    fragment_wqm(stage, &prog.ins[..=end]).map(|w| crate::exec::WqmSpan { save: w.save, expand: w.expand, restore: w.restore })
}

/// Dev-tool entry (`exec_probe`): the projection verdict for a decoded program, as a plain string.
pub fn prove_shape_why_public(stage: Stage, wave32: bool, prog: &Program) -> Result<(), String> {
    prove_shape_why(stage, wave32, prog, true)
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
    fn quad_derivative_loop_requires_opt_in_and_keeps_exited_coordinates() {
        let mut words = [
            0xbe8c_047e, 0xbefe_0a7e, // save EXEC; expand to WQM
            0x7e04_0300, 0x7e06_0301, // initialize v2, v3 in every quad lane
            0x7da8_0285, 0xbf88_0004, // header: narrow EXEC; leave when EXEC=0
            0x4a02_0281, 0xf080_0f09, 0x0040_0402, // increment; sample v[2:3]
            0xbf82_fffa, 0xbefe_040c, 0xbf81_0000, // back edge; restore; end
        ];
        let p = shape(&words);
        assert!(prove_shape(Stage::Pixel, false, &p).is_none());
        let plan = prove_shape_why(Stage::Pixel, false, &p, true).unwrap().exec.unwrap();
        assert!(plan.loops[&4].quad_convergent);
        words[3] = 0xbf80_0000; // the never-active neighbour would not have a known v3
        let reason = prove_shape_why(Stage::Pixel, false, &shape(&words), true).err().unwrap().1;
        assert!(reason.contains("coordinate v3 has no proven full-quad definition"), "{reason}");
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

    #[test]
    fn fragment_wqm_admits_exact_only_prefix_dead_for_helpers() {
        // r65-wave (trailmap PS 1-6362 shape): v_mov v4, 0 under the entry EXEC, then s_mov s2, exec; s_wqm exec.
        let (pre, save, expand, end) = (0x7e08_0280, 0xbe82_047e, 0xbefe_0a7e, 0xbf81_0000);
        let redefine = 0x7e08_02f2; // v_mov_b32 v4, 1.0 under the whole-quad EXEC
        let read = 0x060a_0904; // v_add_f32 v5, v4, v4
        let plan = prove_shape(Stage::Pixel, false, &shape(&[pre, save, expand, redefine, read, end]))
            .expect("v4 is fully redefined before its first read");
        assert_eq!(plan.wqm.map(|w| (w.expand, w.restore)), Some((2, 2)));
        // a helper lane would read the stale exact-only v4
        assert!(prove_shape(Stage::Pixel, false, &shape(&[pre, save, expand, read, redefine, end])).is_none());
        // never redefined at all
        assert!(prove_shape(Stage::Pixel, false, &shape(&[pre, save, expand, end])).is_none());
    }

    #[test]
    fn nested_strict_wqm_of_the_whole_quad_exec_is_an_identity() {
        // r49-p1 (Scaleform BlurFilters PS 1-29 / AnimImgFilter 1-3 shape): s_mov_b64 s[4:5], exec;
        // s_wqm_b64 exec, exec; s_mov_b64 vcc, exec; s_wqm_b64 exec, exec; s_mov_b64 exec, vcc;
        // s_mov_b64 exec, s[4:5]; s_endpgm
        let w = [0xbe84_047e, 0xbefe_0a7e, 0xbeea_047e, 0xbefe_0a7e, 0xbefe_046a, 0xbefe_0404, 0xbf81_0000];
        let plan = prove_shape(Stage::Pixel, false, &shape(&w)).expect("nested strict WQM projected");
        let exec = plan.exec.expect("re-expansion needs the branch plan");
        assert!(!exec.quad_any.contains(&3), "identity, not a quad OR");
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
    fn fragment_wqm_erases_only_proven_zero_mask_kill_before_restore() {
        let mut words = [
            0xbe84_047e, 0xbefe_0a7e, // save EXEC; expand entry quads
            0x7d84_0081, 0x8a84_6a04, // compare; exact &= ~VCC
            0xbf84_0004, // branch on zero exact mask to the null export
            0xbefe_0404, 0xf800_1890, 0, 0xbf81_0000, // restore, exp null done vm, end
            0xbefe_0480, 0xf800_1890, 0, 0xbf81_0000, // kill tail: exec=0, exp null done vm, end
        ];
        let proj = prove_shape_why(Stage::Pixel, false, &shape(&words), false)
            .unwrap_or_else(|(_, reason)| panic!("{reason}"));
        assert_eq!(proj.wqm.unwrap().restore, 5);
        let plan = proj.exec.unwrap();
        assert!(plan.kill_exits.contains(&4) && !plan.preds.contains_key(&4));
        pixel(&words).expect("kill test cannot introduce a native branch through WQM");

        let mut no_coverage = words;
        no_coverage[6] &= !0x1000; // the continuation no longer updates valid-mask coverage
        let reason = prove_shape_why(Stage::Pixel, false, &shape(&no_coverage), false).err().unwrap().1;
        assert!(reason.contains("terminal VM export"), "{reason}");

        words[3] = 0x8aea_6a04; // put exact & ~VCC in VCC; restore the *unfiltered* exact mask
        let reason = prove_shape_why(Stage::Pixel, false, &shape(&words), false).err().unwrap().1;
        assert!(reason.contains("kill exit"), "{reason}");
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
        // r38-e1: a live scalar written in the skipped region makes the skip a per-lane predicated arm; the
        // per-invocation s0/s1 may feed lane-local reads ...
        let live = pixel(&[CMPX, EXECZ_NEXT_PLUS_ONE, MOV_S0_ZERO, READ_S0, END]);
        assert!(live.is_ok(), "{live:?}");
        // The strict proof must reject a varying s0 as an SMEM base. The
        // driver retries with per-invocation scalars after that refusal.
        let words = [CMPX, EXECZ_NEXT_PLUS_ONE, MOV_S0_ZERO, 0xf400_0080, 0xfa00_0000, END];
        let err = prove_shape_why_public(Stage::Pixel, false, &shape(&words)).unwrap_err();
        assert!(err.contains("wave-uniform operand s0"), "{err}");
        let retried = pixel(&words).unwrap();
        assert!(retried.notes.iter().any(|n| n.contains("1 predicated branches")), "{:?}", retried.notes);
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
        let refusal = err.downcast_ref::<crate::Unsupported>().expect("typed spill refusal");
        assert_eq!((refusal.pc, refusal.mnemonic), (8, "v_mov_b32"));
        assert!(refusal.reason.contains("spill bank v48 not proven: ordinary read of the bank may observe a spill lane"));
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
