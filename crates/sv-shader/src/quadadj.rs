//! r49 p3: the per-quad ballot written into the reserved bits of an `image_sample_*_a` sampler dword 3.
//!
//! Retail pixel shaders build `S#.w = (s_quadmask(v_cmp(..)) << 12) [| base]` and hand the S# to an `_a`
//! ("adjust") sample. Bits [12, 27] of S# dword 3 are reserved in the plain S# (LOD bias, aniso, filters,
//! border pointer/type all live elsewhere), the Vulkan sampler has no counterpart for them, and no
//! reference (AnyPS5 `docs/dev/debt/shader.md`, KytyPS5 `CanonicalizeSampleAdjustDword3`) defines what the
//! console does with them. So the ballot can never be *dropped* on its own authority.
//!
//! What can be proven here:
//! * [`analyze`] classifies every `s_quadmask` of a pixel program: the compare that feeds it, and whether
//!   the result reaches *only* S# dword 3 of `_a` samples (a sink-only dataflow proof; any other consumer
//!   refuses the chain).
//! * A chain whose compare is `v_cmp_eq_u32 vcc, 1, v` of `v = v_bfe_u32(ancillary, 8, 1)` is `SampleId & 1`.
//!   With one rasterization sample the hardware SampleId is 0, so the ballot is 0 and the reserved bits are
//!   0 (S# dword 3 equals the base S#). [`erase_single_sample`] rewrites exactly that chain to the value it
//!   has at one sample (`s_mov vcc, 0`), keeping every pc; it is only correct under that contract, so the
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
        let mut chain = Chain { quadmask: q, cmp: None, sinks: vec![], class: Class::SampleIdParity, extract: None, earlier_writes: vec![] };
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
    // quadmask vcc, vcc
    if qi.sdst7() != VCC_LO || src_reg(qi.w[0] & 0xff) != Some(VCC_LO) {
        return Err(format!("{} does not read and write vcc (src {:#x}, dst s{})", qi.name, qi.w[0] & 0xff, qi.sdst7()));
    }
    // ---- producer: last vcc write before the quadmask
    let acc = |i: &Inst| regs::access(i).ok_or_else(|| format!("register model does not know {} at {:#x}", i.name, i.pc));
    let vcc_bits = 3u128 << VCC_LO;
    let mut cmp = None;
    for j in (0..q).rev() {
        let a = acc(&ins[j])?;
        if a.swrite & vcc_bits != 0 {
            cmp = Some(j);
            break;
        }
        if a.sread & vcc_bits != 0 {
            return Err(format!("vcc read at {:#x} between the compare and the quadmask", ins[j].pc));
        }
    }
    let Some(c) = cmp else { return Err("no vcc producer before the quadmask".into()) };
    let ci = &ins[c];
    let straight = |from: usize, to: usize| -> bool {
        // no branch and no branch target strictly inside (from, to]
        ins[from + 1..=to].iter().all(|i| !is_branch(i) && !targets.contains(&i.pc))
    };
    if !straight(c, q) {
        return Err("control flow between the compare and the quadmask".into());
    }
    if ci.enc != Enc::VOPC || ci.name != "v_cmp_eq_u32" || ci.w[0] & 0x1ff != 129 || ci.nw != 1 {
        return Err(format!("quad ballot of {} at {:#x}, not `v_cmp_eq_u32 vcc, 1, v`: meaning of the per-quad bit unknown", ci.name, ci.pc));
    }
    let vn = (ci.w[0] >> 9) & 0xff;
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
        merge(&mut state, &mut work, q + 1, (vcc_bits, true));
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
        if is_branch(i) && i.name.contains("vcc") && taint & vcc_bits != 0 {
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
pub(crate) fn ancillary_samples_only(prog: &Program, reg: u32) -> Result<()> {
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
    let span = crate::wave::wqm_span(crate::api::Stage::Pixel, prog, end);
    let Ok(mut facts) = crate::exec::lane_facts(prog, end, span, false) else { return Err(refuse(first)) };
    let writers: Vec<usize> = ins[..end].iter().enumerate().filter(|(_, i)| full_vgpr_write(i, reg)).map(|(k, _)| k).collect();
    for &r in &open {
        if facts.covered_by_any(r, &writers) != Some(true) {
            return Err(refuse(r));
        }
    }
    Ok(())
}

/// `i` overwrites all 32 bits of VGPR `reg` in every enabled lane: a VALU result without SDWA or 16-bit
/// destination forms (packed `v_pk_*` and `v_*_mix_f32` write full dwords).
fn full_vgpr_write(i: &Inst, reg: u32) -> bool {
    let Some(a) = regs::access(i) else { return false };
    if !a.writes_v(reg) || !matches!(i.enc, Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P) {
        return false;
    }
    if i.dpp_sdwa().is_some_and(|(tag, _)| tag == 249) {
        return false;
    }
    let half = ["_f16", "_i16", "_u16", "_b16"].iter().any(|t| i.name.contains(t)) && !i.name.starts_with("v_pk_");
    !half && !i.name.starts_with("v_interp_")
}

fn mk(words: &[u32], pc: u32) -> Result<Inst> {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut p = decode_program_general(&bytes)?;
    let mut i = p.ins.remove(0);
    i.pc = pc;
    Ok(i)
}

/// Rewrite every proven `SampleId & 1` chain to its single-sample value: the compare becomes `s_nop`, the
/// quadmask `s_mov vcc, 0` (SCC is rewritten by the unchanged `s_lshl` that follows; no reader in between
/// was proven). Returns the number of chains rewritten; refuses if any chain is not a proven SampleId chain.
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
        let nop = mk(&[0xbf80_0000], prog.ins[cmp].pc)?;
        let (op, name) = if prog.ins[q].name == "s_quadmask_b64" { (4, "s_mov_b64") } else { (3, "s_mov_b32") };
        let mov = mk(&[0xbe80_0000 | (VCC_LO << 16) | (op << 8) | 128], prog.ins[q].pc)?;
        debug_assert_eq!(mov.name, name);
        prog.ins[cmp] = nop;
        prog.ins[q] = mov;
    }
    // Earlier writers of the ancillary VGPR: prove on the rewritten program that no invocation enabled at the
    // extract was enabled at any of them, so every enabled invocation extracts from its entry (SampleId) value.
    // The rewrite changes no EXEC: the compare's VCC was consumed only by the quadmask (proven above), and the
    // quadmask result only by the S# word chain, so the planner's lane sets are the original program's.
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
    fn mk_decodes_the_replacements() {
        assert_eq!(mk(&[0xbf80_0000], 8).unwrap().name, "s_nop");
        let m = mk(&[0xbe80_0000 | (106 << 16) | (4 << 8) | 128], 4).unwrap();
        assert_eq!((m.name, m.pc, m.sdst7()), ("s_mov_b64", 4, 106));
        assert_eq!(mk(&[0xbe80_0000 | (106 << 16) | (3 << 8) | 128], 0).unwrap().name, "s_mov_b32");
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
