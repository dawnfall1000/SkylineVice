//! r49 p3: the per-quad ballot written into the reserved bits of an `image_sample_*_a` sampler dword 3.
//!
//! Retail pixel shaders build `S#.w = (s_quadmask(v_cmp(..)) << 12) [| base]` and hand the S# to an `_a`
//! ("adjust") sample. Bits [12, 27] of S# dword 3 are reserved in the plain S# (LOD bias, aniso, filters,
//! border pointer/type all live elsewhere), the Vulkan sampler has no counterpart for them, and no
//! reference (AnyPS5 `docs/dev/debt/shader.md`, KytyPS5 `CanonicalizeSampleAdjustDword3`) defines what the
//! console does with them. So the ballot can never be *dropped* on its own authority.
//!
//! What can be proven here:
//! * [`analyze`] classifies every `s_quadmask` of a pixel program (r51 t3: any SGPR mask source written by a
//!   VOPC or VOP3 `v_cmp_eq_u32`, any SGPR ballot destination): the compare that feeds it, and whether
//!   the result reaches *only* S# dword 3 of `_a` samples (a sink-only dataflow proof; any other consumer
//!   refuses the chain).
//! * A chain whose compare is `v_cmp_eq_u32 vcc, 1, v` of `v = v_bfe_u32(ancillary, 8, 1)` is `SampleId & 1`.
//!   With one rasterization sample the hardware SampleId is 0, so the ballot is 0 and the reserved bits are
//!   0 (S# dword 3 equals the base S#). [`erase_single_sample`] rewrites exactly that chain to the value it
//!   has at one sample (zero the ballot and, for b64 only, the matching compare), keeping every pc; it is only correct under that contract, so the
//!   caller records [`SINGLE_SAMPLE_CONTRACT`] and the host must not bind the variant to a multisampled
//!   target. Every other chain (float compares etc.) stays refused: their meaning is unknown.
use crate::decode::{Enc, Inst, Program, Src, decode_program_general, src9};
use crate::mem::model::{ImageKind, MemInst};
use crate::regs;
use anyhow::{Result, bail};
use std::collections::BTreeSet;

/// Contract attached to a variant lowered with [`erase_single_sample`].
pub const SINGLE_SAMPLE_CONTRACT: &str = "adjust-ballot-single-sample: the shader's quad ballot is SampleId&1 \
(S# dword 3 reserved bits); bind only to a single-sample rasterization (SampleId == 0, ballot == 0)";

/// PS input VGPR count per `SPI_PS_INPUT_ENA` bit (same table as `io::PS_VGPR_COUNT`).
const PS_VGPR_COUNT: [u32; 16] = [2, 2, 2, 3, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1];
const VCC_LO: u32 = 106;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Class {
    /// Ballot of `SampleId & 1`, reaching only `_a` S# dword 3.
    SampleIdParity,
    /// Anything else: reason names the first unproven link.
    Refused(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    /// Index of the `s_quadmask`.
    pub quadmask: usize,
    /// Index of the feeding `v_cmp_eq_u32` when proven.
    pub cmp: Option<usize>,
    /// pcs of the `_a` samples that read the ballot.
    pub sinks: Vec<u32>,
    pub class: Class,
    /// Index of the `v_bfe_u32` SampleId extract when proven.
    pub extract: Option<usize>,
    /// Earlier writers of the ancillary VGPR (in program order before the extract). The extract reads the entry
    /// value only if no invocation enabled at it was enabled at one of these: [`erase_single_sample`] proves that
    /// with the EXEC planner's lane sets (the retail if/else that extracts in place in one arm and from the
    /// untouched entry register in the other, water_shading_surface_detail PS 1-6865).
    pub earlier_writes: Vec<usize>,
    /// Source SGPR of the quadmask (the compare's lane mask: vcc for VOPC, the VOP3 SGPR destination otherwise).
    pub mask_reg: u32,
    /// Destination SGPR of the quadmask (the ballot word).
    pub ballot_reg: u32,
}

fn src_reg(raw: u32) -> Option<u32> {
    match src9(raw, None) {
        Ok(Src::S(r)) => Some(r),
        _ => None,
    }
}

fn ancillary_vgpr(ena: u32) -> Option<u32> {
    (ena >> 13 & 1 == 1).then(|| (0..13).filter(|b| ena >> b & 1 == 1).map(|b| PS_VGPR_COUNT[b]).sum())
}

fn is_branch(i: &Inst) -> bool {
    i.enc == Enc::SOPP && i.name.contains("branch")
}

/// Classify every `s_quadmask_b32/b64` of a Pixel program. `ena` = `SPI_PS_INPUT_ENA`.
pub fn analyze(prog: &Program, ena: u32) -> Vec<Chain> {
    let anc = ancillary_vgpr(ena);
    let targets: BTreeSet<u32> = prog.ins.iter().filter(|i| is_branch(i)).map(|i| i.branch_target()).collect();
    let backward: Vec<(u32, u32)> =
        prog.ins.iter().filter(|i| is_branch(i) && i.branch_target() <= i.pc).map(|i| (i.branch_target(), i.pc)).collect();
    let mut out = vec![];
    for (q, i) in prog.ins.iter().enumerate() {
        if !matches!(i.name, "s_quadmask_b32" | "s_quadmask_b64") {
            continue;
        }
        let mut chain = Chain { quadmask: q, cmp: None, sinks: vec![], class: Class::SampleIdParity, extract: None, earlier_writes: vec![], mask_reg: VCC_LO, ballot_reg: VCC_LO };
        if let Err(why) = classify(prog, q, anc, &targets, &backward, &mut chain) {
            chain.class = Class::Refused(why);
        }
        out.push(chain);
    }
    out
}

fn classify(
    prog: &Program, q: usize, anc: Option<u32>, targets: &BTreeSet<u32>, backward: &[(u32, u32)], chain: &mut Chain,
) -> std::result::Result<(), String> {
    let ins = &prog.ins;
    let qi = &ins[q];
    if backward.iter().any(|&(t, b)| t <= qi.pc && qi.pc <= b) {
        return Err("quadmask inside a loop".into());
    }
    // quadmask D, X: X is the compare's lane mask (VOPC vcc, or the VOP3 compare's SGPR destination; r51 t3: the
    // retail `v_cmp_eq_u32 s[12:13], 1, v` / `s_quadmask_b64 vcc, s[12:13]` and `s_quadmask_b64 s0, s0` forms)
    // The width belongs to the scalar instruction, not the wave. In particular b32 can
    // consume just the low word of a two-word compare and leaves the adjacent SGPR alone.
    let width = if qi.name == "s_quadmask_b64" { 2u32 } else { 1 };
    let Some(x) = src_reg(qi.w[0] & 0xff).filter(|&x| x < VCC_LO || x == VCC_LO) else {
        return Err(format!("{} source {:#x} is not an SGPR/vcc mask", qi.name, qi.w[0] & 0xff));
    };
    if width == 2 && x % 2 != 0 {
        return Err(format!("{} source s{x} is not an aligned SGPR pair", qi.name));
    }
    let d = qi.sdst7();
    if !(d < VCC_LO || d == VCC_LO) || (width == 2 && d % 2 != 0) {
        return Err(format!("{} destination s{d} is not an aligned SGPR/vcc", qi.name));
    }
    chain.mask_reg = x;
    chain.ballot_reg = d;
    // ---- producer: last write of any source bit before the quadmask. Readers of X in between are allowed: the
    // erasure keeps the b32 producer intact or writes the exact b64 single-sample compare result.
    let acc = |i: &Inst| regs::access(i).ok_or_else(|| format!("register model does not know {} at {:#x}", i.name, i.pc));
    let x_bits = ((1u128 << width) - 1) << x;
    let d_bits = ((1u128 << width) - 1) << d;
    let mut cmp = None;
    for j in (0..q).rev() {
        let a = acc(&ins[j])?;
        if a.swrite & x_bits != 0 {
            cmp = Some(j);
            break;
        }
    }
    let Some(c) = cmp else { return Err("no mask producer before the quadmask".into()) };
    let ci = &ins[c];
    let straight = |from: usize, to: usize| -> bool {
        // no branch and no branch target strictly inside (from, to]
        ins[from + 1..=to].iter().all(|i| !is_branch(i) && !targets.contains(&i.pc))
    };
    if !straight(c, q) {
        return Err("control flow between the compare and the quadmask".into());
    }
    if acc(ci)?.swrite & x_bits != x_bits {
        return Err(format!("{} at {:#x} writes only part of the quadmask source s{x}", ci.name, ci.pc));
    }
    let vn = if ci.enc == Enc::VOPC && x == VCC_LO && ci.name == "v_cmp_eq_u32" && ci.w[0] & 0x1ff == 129 && ci.nw == 1 {
        (ci.w[0] >> 9) & 0xff
    } else if ci.enc == Enc::VOPC && ci.name == "v_cmp_eq_u32" && ci.w[0] & 0x1ff == 249 && ci.nw == 2 {
        // SDWA VOPC (gfx10: SRC0[7:0], SDST[14:8], SD[15], SRC0_SEL[18:16], SRC0_SEXT/NEG/ABS[21:19], S0[23],
        // SRC1_SEL[26:24], SRC1_SEXT/NEG/ABS[29:27], S1[31]): retail `v_cmp_eq_u32_sdwa s[12:13], 1, v8` with
        // both selects DWORD and no modifiers is the plain compare with an SGPR destination.
        let d = ci.w[1];
        let sdst = if (d >> 15) & 1 == 1 { (d >> 8) & 0x7f } else { VCC_LO };
        let plain = (d >> 16) & 7 == 6 && (d >> 19) & 7 == 0 && (d >> 24) & 7 == 6 && (d >> 27) & 7 == 0 && (d >> 31) & 1 == 0;
        if !(plain && sdst == x && (d >> 23) & 1 == 1 && d & 0xff == 129) {
            return Err(format!("quad ballot of SDWA {} at {:#x} (sdwa {d:#010x}), not `v_cmp_eq_u32 s, 1, v` with DWORD selects", ci.name, ci.pc));
        }
        (ci.w[0] >> 9) & 0xff
    } else if ci.enc == Enc::VOP3
        && ci.name == "v_cmp_eq_u32"
        && ci.w[0] & 0xff == x
        && (ci.w[0] >> 8) & 0xff == 0 // abs, opsel, clamp
        && (ci.w[1] >> 29) & 7 == 0 // neg
        && ci.nw == 2
    {
        match (ci.vop3_src_raw(0), ci.vop3_src_raw(1)) {
            (129, v) | (v, 129) if (256..512).contains(&v) => v - 256,
            _ => return Err(format!("quad ballot of {} at {:#x}, not `v_cmp_eq_u32 s, 1, v`: meaning of the per-quad bit unknown", ci.name, ci.pc)),
        }
    } else {
        return Err(format!("quad ballot of {} at {:#x}, not `v_cmp_eq_u32 vcc, 1, v`: meaning of the per-quad bit unknown", ci.name, ci.pc));
    };
    let Some(anc) = anc else { return Err("pixel ancillary VGPR not enabled".into()) };
    // ---- vn = v_bfe_u32(ancillary, 8, 1)
    let mut bfe = None;
    for j in (0..c).rev() {
        let a = acc(&ins[j])?;
        if a.writes_v(vn) {
            bfe = Some(j);
            break;
        }
    }
    let Some(b) = bfe else { return Err(format!("v{vn} has no producer before the compare")) };
    let bi = &ins[b];
    if !(bi.enc == Enc::VOP3
        && bi.name == "v_bfe_u32"
        && bi.vop3_src_raw(0) == 256 + anc
        && bi.vop3_src_raw(1) == 128 + 8
        && bi.vop3_src_raw(2) == 128 + 1
        && (bi.w[0] >> 8) & 7 == 0
        && (bi.w[1] >> 29) & 7 == 0)
    {
        return Err(format!("v{vn} is not v_bfe_u32(ancillary, 8, 1) ({} at {:#x}): not SampleId bit 0", bi.name, bi.pc));
    }
    // the extract must read the entry value of the ancillary VGPR: no earlier instruction writes it, and (forward
    // flow only) every path to the extract runs through lower pcs alone
    if backward.iter().any(|&(t, bp)| t <= bi.pc && bi.pc <= bp) {
        return Err("SampleId extract inside a loop".into());
    }
    // An earlier writer is an obligation for the lane-set proof (`erase_single_sample`), not a refusal here.
    for (k, i) in ins[..b].iter().enumerate() {
        if acc(i)?.writes_v(anc) {
            chain.earlier_writes.push(k);
        }
    }
    chain.extract = Some(b);
    if !straight(b, c) {
        return Err("control flow between the SampleId extract and the compare".into());
    }
    // ---- consumers: the ballot may only reach S# dword 3 of `_a` samples. Forward dataflow over the real
    // control flow (taint = SGPRs that may hold ballot bits, scc_open = SCC not yet rewritten on some path);
    // a kill only removes the taint on the paths it dominates, joins take the union.
    use std::collections::HashMap;
    let index: HashMap<u32, usize> = ins.iter().enumerate().map(|(k, i)| (i.pc, k)).collect();
    let mut state: Vec<Option<(u128, bool)>> = vec![None; ins.len()];
    let mut work: Vec<usize> = vec![];
    let merge = |state: &mut Vec<Option<(u128, bool)>>, work: &mut Vec<usize>, to: usize, st: (u128, bool)| {
        let new = match state[to] {
            None => st,
            Some(old) => (old.0 | st.0, old.1 | st.1),
        };
        if state[to] != Some(new) {
            state[to] = Some(new);
            work.push(to);
        }
    };
    if q + 1 < ins.len() {
        merge(&mut state, &mut work, q + 1, (d_bits, true));
    }
    let mut sinks = BTreeSet::new();
    while let Some(k) = work.pop() {
        let Some((mut taint, mut scc_open)) = state[k] else { continue };
        let i = &ins[k];
        let a = acc(i)?;
        if scc_open && a.scc_read {
            return Err(format!("{} at {:#x} reads SCC between the quadmask and its next write", i.name, i.pc));
        }
        if a.scc_write {
            scc_open = false;
        }
        let reads = a.sread & taint;
        let mut add: Option<u32> = None;
        if reads != 0 {
            let w0 = i.w[0];
            match i.name {
                "s_lshl_b32" if i.enc == Enc::SOP1 || i.enc == Enc::SOP2 => {
                    let (s0, s1) = (w0 & 0xff, (w0 >> 8) & 0xff);
                    let ok = src_reg(s0).is_some_and(|r| taint >> r & 1 == 1)
                        && src_reg(s1).is_none()
                        && matches!(src9(s1, i.lit()), Ok(Src::K(12, _)));
                    if !ok {
                        return Err(format!("{} at {:#x} shifts the ballot by something other than 12", i.name, i.pc));
                    }
                    add = Some(i.sdst7());
                }
                "s_or_b32" => {
                    let (s0, s1) = (src_reg(w0 & 0xff), src_reg((w0 >> 8) & 0xff));
                    let t = |r: Option<u32>| r.is_some_and(|r| taint >> r & 1 == 1);
                    if t(s0) == t(s1) {
                        return Err(format!("s_or_b32 at {:#x} merges two ballot words", i.pc));
                    }
                    add = Some(i.sdst7());
                }
                _ if i.enc == Enc::MIMG => {
                    let Some(Ok((MemInst::Image(img), _))) = MemInst::decode_at(&i.w[..i.nw as usize], 0) else {
                        return Err(format!("undecodable MIMG at {:#x} reads the ballot", i.pc));
                    };
                    let adjust = matches!(img.kind, ImageKind::Sample(m) | ImageKind::Gather4(m) if m.adjust);
                    let Some(sm) = img.ssamp else { return Err(format!("{} at {:#x} has no sampler", i.name, i.pc)) };
                    if !adjust || reads != 1u128 << (sm + 3) {
                        return Err(format!("{} at {:#x} reads the ballot outside S# dword 3 of an `_a` sample", i.name, i.pc));
                    }
                    sinks.insert(i.pc);
                }
                _ => return Err(format!("{} at {:#x} consumes the ballot numerically", i.name, i.pc)),
            }
        }
        if is_branch(i) && i.name.contains("vcc") && taint & (3u128 << VCC_LO) != 0 {
            return Err(format!("{} at {:#x} branches on the ballot register vcc", i.name, i.pc));
        }
        taint &= !a.swrite;
        if let Some(d) = add {
            taint |= 1u128 << d;
        }
        // GETPC writes an SGPR pair and falls through; the normal taint
        // transfer above already killed the written registers.
        if matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64") {
            return Err(format!("indirect control flow {} at {:#x} after the ballot", i.name, i.pc));
        }
        let st = (taint, scc_open);
        if is_branch(i) {
            if let Some(&t) = index.get(&i.branch_target()) {
                merge(&mut state, &mut work, t, st);
            } else {
                return Err(format!("branch at {:#x} leaves the program", i.pc));
            }
            if i.name != "s_branch" && k + 1 < ins.len() {
                merge(&mut state, &mut work, k + 1, st);
            }
        } else if i.name != "s_endpgm" && k + 1 < ins.len() {
            merge(&mut state, &mut work, k + 1, st);
        }
    }
    chain.sinks = sinks.into_iter().collect();
    if chain.sinks.is_empty() {
        return Err("the ballot reaches no `_a` sample".into());
    }
    chain.cmp = Some(c);
    Ok(())
}

/// Flow-aware replacement for the register scan of `io::ancillary_samples_only` (r49 p3).
///
/// The ancillary VGPR holds SampleId in bits [11:8] and the render-target layer in [26:16]; only SampleId is
/// provided natively, so every read that can still see the *entry* value must be a `v_bfe_u32` of constant
/// bits inside [8, 12). A register reused after a full overwrite holds another value: retail shaders extract
/// SampleId in place (`v_bfe_u32 v4, v4, 8, 1`) and reuse the register. The overwrite only kills the entry
/// value when EXEC at the write still covers every entry lane: the only EXEC write allowed before it is
/// `s_wqm exec, exec` (a superset of the entry mask); any other EXEC write keeps the entry value alive
/// everywhere after it (conservative). Joins take the union of live values.
pub(crate) fn ancillary_samples_only(prog: &Program, reg: u32, wave32_banks: Option<&BTreeSet<u32>>) -> Result<()> {
    use std::collections::HashMap;
    let inline = |raw: u32| (128..=192).contains(&raw).then(|| raw - 128);
    let ins = &prog.ins;
    let index: HashMap<u32, usize> = ins.iter().enumerate().map(|(k, i)| (i.pc, k)).collect();
    // (entry value may be live, every EXEC write so far was an s_wqm of EXEC)
    let mut state: Vec<Option<(bool, bool)>> = vec![None; ins.len()];
    let mut work = vec![];
    let put = |state: &mut Vec<Option<(bool, bool)>>, work: &mut Vec<usize>, to: usize, st: (bool, bool)| {
        let new = match state[to] {
            None => st,
            Some(o) => (o.0 | st.0, o.1 & st.1),
        };
        if state[to] != Some(new) {
            state[to] = Some(new);
            work.push(to);
        }
    };
    if !ins.is_empty() {
        put(&mut state, &mut work, 0, (true, true));
    }
    // reads the register flow cannot clear; each must then be covered lane by lane by an earlier full overwrite
    let mut open: BTreeSet<usize> = BTreeSet::new();
    while let Some(k) = work.pop() {
        let Some((mut live, mut clean)) = state[k] else { continue };
        let i = &ins[k];
        let a = regs::access(i).ok_or_else(|| anyhow::anyhow!("register model does not know {} at {:#x}", i.name, i.pc))?;
        if live && a.reads_v(reg) {
            let ok = i.enc == Enc::VOP3
                && i.name == "v_bfe_u32"
                && i.vop3_src_raw(0) == 256 + reg
                && matches!((inline(i.vop3_src_raw(1)), inline(i.vop3_src_raw(2))), (Some(o), Some(n)) if n != 0 && o >= 8 && o + n <= 12);
            if !ok {
                open.insert(k);
            }
        }
        if a.writes_v(reg) && clean {
            live = false;
        }
        if a.swrite & (3u128 << 126) != 0 {
            let wqm = matches!(i.name, "s_wqm_b64" | "s_wqm_b32") && i.sdst7() == 126 && src_reg(i.w[0] & 0xff) == Some(126);
            if !wqm {
                clean = false;
            }
        }
        let st = (live, clean);
        if is_branch(i) {
            if let Some(&t) = index.get(&i.branch_target()) {
                put(&mut state, &mut work, t, st);
            }
            if i.name != "s_branch" && k + 1 < ins.len() {
                put(&mut state, &mut work, k + 1, st);
            }
        } else if !matches!(i.name, "s_endpgm" | "s_setpc_b64") && k + 1 < ins.len() {
            put(&mut state, &mut work, k + 1, st);
        }
    }
    if open.is_empty() {
        return Ok(());
    }
    // r49 integration: a read after an in-place extract under a narrowed EXEC (PS 1-6865 extracts SampleId into
    // its ancillary VGPR inside one arm of an if/else and then uses the register as an ordinary value). It holds
    // no entry value when every invocation enabled at the read was enabled, on its own path, at some earlier full
    // 32-bit overwrite of the register (EXEC planner lane sets, `LaneFacts::covered_by_any`; the arms of an
    // if/else that each overwrite it together cover the join).
    let refuse = |k: usize| {
        anyhow::anyhow!(
            "PS ancillary VGPR v{reg} is read by {} at {:#x} outside a constant v_bfe_u32 of SampleId bits [11:8]",
            ins[k].name, ins[k].pc
        )
    };
    let first = *open.iter().next().unwrap();
    let Some(end) = ins.iter().position(|i| i.name == "s_endpgm") else { return Err(refuse(first)) };
    // PS3117 reuses v5 at 0290 under narrowed, re-expanded Wave32 EXEC.
    // Keep the static probe and Wave64 callers on their original proof.
    let mut facts = if let Some(banks) = wave32_banks {
        crate::exec::lane_facts_wave32(prog, end, banks)
    } else {
        let span = crate::wave::wqm_span(crate::api::Stage::Pixel, prog, end);
        crate::exec::lane_facts(prog, end, span, false)
    }.map_err(|_| refuse(first))?;
    let writers: Vec<usize> = ins[..end].iter().enumerate().filter(|(_, i)| full_vgpr_write(i, reg)).map(|(k, _)| k).collect();
    let cfg = std::cell::OnceCell::new();
    let preheaders = std::cell::OnceCell::new();
    for &r in &open {
        match facts.covered_by_any(r, &writers) {
            Some(true) => {}
            None if wave32_banks.is_some() && r < end => {
                let graph = cfg.get_or_init(|| crate::cfg::build(prog).ok())
                    .as_ref().ok_or_else(|| refuse(r))?;
                // In a gather waterfall every iteration takes a subset of
                // the pending mask saved before the first partition.
                let gather = ins[r].name == "v_movrels_b32" && preheaders
                    .get_or_init(|| crate::wave::relative_preheaders(prog, graph))
                    .get(&r).is_some_and(|&save| facts.covered_by_any(save, &writers) == Some(true));
                if !gather && !facts.loop_read_covered(graph, r, &writers) {
                    return Err(refuse(r));
                }
            }
            _ => return Err(refuse(r)),
        }
    }
    Ok(())
}

/// `i` overwrites all 32 bits of VGPR `reg` in every enabled lane with a full VALU or image result.
fn full_vgpr_write(i: &Inst, reg: u32) -> bool {
    let Some(a) = regs::access(i) else { return false };
    if i.enc == Enc::MIMG {
        // mimg_vgprs reports definite writes only for modeled full-dword
        // results. Stores, atomics, D16 and unknown layouts never qualify.
        return a.writes_v(reg);
    }
    if !a.writes_v(reg) || !matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P) {
        return false;
    }
    // SDWA writes a full dword only with dst_sel = DWORD (6); any other select merges into the old value. (r66-cascade:
    // PS 1-39 @0x22c `v_mul_f32 v2, 0.5, v0` is an SDWA DWORD write.)
    if i.dpp_sdwa().is_some_and(|(tag, w1)| tag == 249 && (w1 >> 8) & 7 != 6) {
        return false;
    }
    // `v_pk_*` and the `v_cvt_pk*` packing conversions (r51-t3: `v_cvt_pkrtz_f16_f32`) write both halves
    let half = ["_f16", "_i16", "_u16", "_b16"].iter().any(|t| i.name.contains(t))
        && !i.name.starts_with("v_pk_")
        && !regs::PACK_FULL_WRITE.contains(&i.name);
    !half && !i.name.starts_with("v_interp_")
}

fn mk(words: &[u32], pc: u32) -> Result<Inst> {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut p = decode_program_general(&bytes)?;
    let mut i = p.ins.remove(0);
    i.pc = pc;
    Ok(i)
}

/// Rewrite every proven `SampleId & 1` ballot to a zero move of the original scalar width.
/// SCC has no reader before its next write. Refuse if any chain is not a proven SampleId chain.
pub fn erase_single_sample(prog: &mut Program, ena: u32) -> Result<usize> {
    let chains = analyze(prog, ena);
    if chains.is_empty() {
        return Ok(0);
    }
    for c in &chains {
        if let Class::Refused(why) = &c.class {
            bail!("adjust ballot at {:#x}: {why}", prog.ins[c.quadmask].pc);
        }
    }
    for c in &chains {
        let (cmp, q) = (c.cmp.unwrap_or(c.quadmask), c.quadmask);
        if prog.ins[q].name == "s_quadmask_b32" {
            // The producer can write a live high word. Replacing it with a narrow move
            // would leave that word stale, and widening the ballot would clobber its
            // neighbour. Keep the compare, including any independent mask readers.
            prog.ins[q] = mk(&[0xbe80_0380 | (c.ballot_reg << 16)], prog.ins[q].pc)?;
            continue;
        }
        let (op, name) = (4, "s_mov_b64");
        // The compare becomes its exact single-sample value (every enabled lane compares SampleId 0 against 1, and
        // a compare writes 0 for disabled lanes: the whole mask is 0): `s_mov X, 0`, so readers of X before or
        // after the quadmask see the value they see at one sample. The byte length is kept so every following pc
        // is unchanged: inline 0 for a VOPC (4 bytes), a literal 0 for an SDWA/VOP3 compare (8 bytes).
        let x = c.mask_reg;
        let repl = if prog.ins[cmp].nw == 2 {
            mk(&[0xbe80_0000 | (x << 16) | (op << 8) | 255, 0], prog.ins[cmp].pc)?
        } else {
            mk(&[0xbe80_0000 | (x << 16) | (op << 8) | 128], prog.ins[cmp].pc)?
        };
        debug_assert_eq!(repl.nw, prog.ins[cmp].nw);
        let mov = mk(&[0xbe80_0000 | (c.ballot_reg << 16) | (op << 8) | 128], prog.ins[q].pc)?;
        debug_assert_eq!(mov.name, name);
        prog.ins[cmp] = repl;
        prog.ins[q] = mov;
    }
    // Earlier writers of the ancillary VGPR: prove on the rewritten program that no invocation enabled at the
    // extract was enabled at any of them, so every enabled invocation extracts from its entry (SampleId) value.
    // The rewrite preserves compare results and changes no EXEC. The quadmask result reaches
    // only the S# word chain, so the planner's lane sets are the original program's.
    if chains.iter().any(|c| !c.earlier_writes.is_empty()) {
        let anc = ancillary_vgpr(ena).unwrap_or_default();
        let Some(end) = prog.ins.iter().position(|i| i.name == "s_endpgm") else { bail!("no s_endpgm") };
        let span = crate::wave::wqm_span(crate::api::Stage::Pixel, prog, end);
        let mut facts = crate::exec::lane_facts(prog, end, span, false).map_err(|(k, why)| {
            anyhow::anyhow!(
                "ancillary v{anc} is written before a SampleId extract and the EXEC planner cannot walk the program for the lane-set proof: {why} at {:#x}",
                prog.ins.get(k).map_or(0, |i| i.pc)
            )
        })?;
        for c in &chains {
            let Some(b) = c.extract else { continue };
            for &w in &c.earlier_writes {
                if facts.disjoint(w, b) != Some(true) {
                    bail!(
                        "adjust ballot at {:#x}: ancillary v{anc} is written at {:#x} under an EXEC not proven disjoint from the SampleId extract at {:#x}",
                        prog.ins[c.quadmask].pc, prog.ins[w].pc, prog.ins[b].pc
                    );
                }
            }
        }
    }
    Ok(chains.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(ws: &[u32]) -> Program {
        let bytes: Vec<u8> = ws.iter().flat_map(|w| w.to_le_bytes()).collect();
        decode_program_general(&bytes).unwrap()
    }

    #[test]
    fn wave32_loop_reads_require_dominating_full_coverage() {
        let banks = BTreeSet::new();
        let check = |code: &[u32]| ancillary_samples_only(&words(code), 5, Some(&banks));
        let mut code = [
            0xbe87_037e, 0xbefe_097e, 0x7d84_0081, 0x8a08_6a07, 0xbefe_0908,
            0x100a_5c31, // v5 overwritten after narrowing
            0xbe80_0380, // s0 = 0
            0x8100_8100, 0x7e06_0305, // loop: ++s0, read v5
            0xbf04_8800, 0xbf85_fffc, 0xbf81_0000,
        ];
        check(&code).unwrap();
        code[6] = 0xbefe_0907; // widen to entry WQM
        assert!(check(&code).is_err());
        code[6] = 0xbe80_0380;
        code[5] = 0xbf80_0000;
        assert!(check(&code).is_err());
    }

    #[test]
    fn wave32_relative_source_reads_only_saved_lanes() {
        let banks = BTreeSet::new();
        let check = |code: &[u32]| ancillary_samples_only(&words(code), 5, Some(&banks));
        let mut code = [
            0xbe87_037e, 0xbefe_097e, 0x7d84_0081, 0x8a08_6a07, 0xbefe_0908,
            0x100a_5c31, 0xbee4_037e, 0xbee5_037e, 0x7e2c_0280,
            0x7e24_0516, 0x7da4_2c12, 0xbefc_0312,
            0x7e26_8704, 0x7e34_8705, 0x7e24_8706,
            0x8a65_7e65, 0xbefe_0365, 0xbf85_fff7, 0xbefe_0364, 0xbf81_0000,
        ];
        check(&code).unwrap();
        code[5] = 0xbf80_0000;
        assert!(check(&code).is_err());
    }

    #[test]
    fn wave32_ancillary_requires_full_overwrite_covering_read_exec() {
        let mut code = [
            0xbe87_037e, 0xbefe_097e, // save s7 and expand entry EXEC
            0x7d84_0081, 0x8a08_6a07, // s8 = s7 & !vcc_lo
            0xbefe_0908, // s_wqm_b32 exec_lo, s8
            0x1004_00f9, 0x8686_06f0, // full SDWA write to v2
            0xbf80_0000, // s_nop
            0x7e06_0302, // v_mov_b32 v3, v2
            0xbf81_0000,
        ];
        let banks = BTreeSet::new();
        let check = |code: &[u32]| ancillary_samples_only(&words(code), 2, Some(&banks));
        check(&code).unwrap();
        code[7] = 0xbefe_0907; // widen to entry WQM before the read
        assert!(check(&code).is_err());
        code[7] = 0xbf80_0000;
        code[6] = 0x8686_04f0; // WORD_0 leaves the upper half intact
        assert!(check(&code).is_err());
    }

    #[test]
    fn image_overwrite_covers_only_full_result_registers_and_enabled_lanes() {
        let mut code = [
            0xbe87_037e, 0xbefe_097e, 0x7d84_0081, 0x8a08_6a07, 0xbefe_0908,
            0xf080_0b09, 0x0267_060d, // PS1134 01F0 image_sample_a dmask B -> v6..8
            0xbf80_0000, 0x7e06_0306, // s_nop; v_mov_b32 v3, v6
            0xbf81_0000,
        ];
        let p = words(&code);
        for r in 5..=9 {
            assert_eq!(full_vgpr_write(&p.ins[5], r), (6..=8).contains(&r));
        }
        let banks = BTreeSet::new();
        ancillary_samples_only(&p, 6, Some(&banks)).unwrap();
        code[7] = 0xbefe_0907; // widen to entry WQM before reading v6
        assert!(ancillary_samples_only(&words(&code), 6, Some(&banks)).is_err());
        for (a, b) in [
            (0xf080_0b09, 0x8267_060d), // D16
            (0xf020_0108, 0x0007_060d), // image_store
            (0xf044_0108, 0x0007_060d), // image_atomic_add
        ] {
            let p = words(&[a, b, 0xbf81_0000]);
            assert!(!full_vgpr_write(&p.ins[0], 6));
        }
    }

    #[test]
    fn sdwa_dword_destination_is_a_full_write_other_selects_are_not() {
        // PS 1-39 @0x22c: v_mul_f32 v2, 0.5, v0 with SDWA dst_sel = DWORD (6)
        let p = words(&[0x1004_00f9, 0x8686_06f0, 0xbf81_0000]);
        assert!(full_vgpr_write(&p.ins[0], 2));
        // dst_sel = WORD_0 (4) merges into the old value
        let p = words(&[0x1004_00f9, 0x8686_04f0, 0xbf81_0000]);
        assert!(!full_vgpr_write(&p.ins[0], 2));
    }

    #[test]
    fn mk_decodes_the_replacements() {
        assert_eq!(mk(&[0xbf80_0000], 8).unwrap().name, "s_nop");
        let m = mk(&[0xbe80_0000 | (106 << 16) | (4 << 8) | 128], 4).unwrap();
        assert_eq!((m.name, m.pc, m.sdst7()), ("s_mov_b64", 4, 106));
        assert_eq!(mk(&[0xbe80_0000 | (106 << 16) | (3 << 8) | 128], 0).unwrap().name, "s_mov_b32");
    }

    /// r51-t3: retail `v_cmp_eq_u32_sdwa s[12:13], 1, v0` (DWORD selects) feeding `s_quadmask_b64 vcc, s[12:13]`
    /// (postfx_footage PS 1-423 and 56 siblings): the mask source is an SGPR pair, the compare becomes
    /// `s_mov_b64 s[12:13], 0` with a literal (same 8 bytes) and the quadmask `s_mov_b64 vcc, 0`.
    #[test]
    fn sdwa_compare_into_an_sgpr_mask_is_a_sample_id_chain() {
        let ws = [
            0xd548_0000, 0x0205_1102, // v_bfe_u32 v0, v2 (ancillary at ena 0x2002), 8, 1
            0x7d84_00f9, 0x0686_8c81, // v_cmp_eq_u32_sdwa s[12:13], 1, v0
            0xbe80_0000 | (106 << 16) | (0x2d << 8) | 12, // s_quadmask_b64 vcc, s[12:13]
            0x8f6a_8c6a, // s_lshl_b32 vcc_lo, vcc_lo, 12 (SOP2 op 30)
            0x880b_6a0b, // s_or_b32 s11, s11, vcc_lo (SOP2 op 16)
            0xf080_0709, 0x0040_0000, // image_sample_a v[0:2], v0, s[0:7], s[8:11]
            0xbf81_0000,
        ];
        let p = words(&ws);
        let c = analyze(&p, 0x2002);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].class, Class::SampleIdParity, "{c:?}");
        assert_eq!((c[0].mask_reg, c[0].ballot_reg), (12, 106));
        let mut q = words(&ws);
        assert_eq!(erase_single_sample(&mut q, 0x2002).unwrap(), 1);
        assert_eq!((q.ins[1].name, q.ins[1].nw, q.ins[1].sdst7(), q.ins[1].lit()), ("s_mov_b64", 2, 12, Some(0)));
        assert_eq!((q.ins[2].name, q.ins[2].sdst7()), ("s_mov_b64", 106));
    }

    /// r51-t3: `v_cvt_pkrtz_f16_f32` writes the whole destination dword (PS 1-414 reuses the ancillary VGPR as its
    /// destination); the register model must not report a read of it.
    #[test]
    fn pack_conversion_does_not_read_its_destination() {
        let p = words(&[0x5e04_0903, 0xbf81_0000]); // v_cvt_pkrtz_f16_f32 v2, v3, v4
        assert_eq!(p.ins[0].name, "v_cvt_pkrtz_f16_f32");
        let a = regs::access(&p.ins[0]).unwrap();
        assert!(a.writes_v(2) && !a.reads_v(2) && a.reads_v(3) && a.reads_v(4));
        assert!(full_vgpr_write(&p.ins[0], 2));
    }

    #[test]
    fn narrow_ballot_preserves_compare_and_adjacent_live_words() {
        let mut p = words(&[
            0xd548_0000, 0x0205_1102, // v_bfe_u32 v0, v2, 8, 1
            0x7d84_00f9, 0x0686_8c81, // v_cmp_eq_u32_sdwa s[12:13], 1, v0
            0xbeea_2c0c, // s_quadmask_b32 vcc_lo, s12
            0xbe94_030d, // s_mov_b32 s20, s13
            0xbe95_036b, // s_mov_b32 s21, vcc_hi
            0x8f6a_8c6a, 0x880b_6a0b, // shift by 12, OR into s11
            0xf080_0709, 0x0040_0000, 0xbf81_0000,
        ]);
        let original: Vec<_> = p.ins.iter().map(|i| (i.pc, i.w)).collect();
        assert_eq!(erase_single_sample(&mut p, 0x2002).unwrap(), 1);
        for (k, i) in p.ins.iter().enumerate() {
            if k == 2 {
                assert_eq!((i.pc, i.name, i.sdst7(), i.w[0] & 255), (16, "s_mov_b32", VCC_LO, 128));
                assert_eq!(regs::access(i).unwrap().swrite, 1u128 << VCC_LO);
            } else {
                assert_eq!((i.pc, i.w), original[k]);
            }
        }
    }

    #[test]
    fn narrow_ballot_still_requires_parity_and_adjust_only_consumers() {
        let mut ws = [
            0xd548_0000, 0x0205_1102, 0x7d84_0081, // extract, compare into vcc
            0xbeea_2c6a, // s_quadmask_b32 vcc_lo, vcc_lo
            0xbe94_036a, // s_mov_b32 s20, vcc_lo consumes the ballot numerically
            0x8f6a_8c6a, 0x880b_6a0b, 0xf080_0709, 0x0040_0000, 0xbf81_0000,
        ];
        assert!(erase_single_sample(&mut words(&ws), 0x2002).unwrap_err().to_string().contains("numerically"));
        ws[4] = 0xbf80_0000; // s_nop
        assert_eq!(erase_single_sample(&mut words(&ws), 0x2002).unwrap(), 1);
        assert!(erase_single_sample(&mut words(&ws), 0x0002).is_err());
        ws[2] = 0x7d84_0080; // equality with 0 instead of 1
        assert!(erase_single_sample(&mut words(&ws), 0x2002).is_err());
    }

    #[test]
    fn lone_quadmask_without_a_producer_is_refused() {
        // s_quadmask_b64 vcc, vcc
        let p = words(&[0xbe80_0000 | (106 << 16) | (0x2d << 8) | 106, 0xbf81_0000]);
        let c = analyze(&p, 0x2002);
        assert_eq!(c.len(), 1);
        assert!(matches!(&c[0].class, Class::Refused(_)));
    }
}
