//! Pure clip-distance exports (POS1/POS2) of the legacy/NGG-passthrough vertex stage, driven only by the original
//! `PA_CL_VS_OUT_CNTL` metadata. Distance `i` travels in POS1 (`i < 4`, EXP target 13) or POS2 (`i >= 4`, target 14)
//! component `i % 4`; it is a native `BuiltIn ClipDistance` `float[n]` output (`n` = highest enabled distance + 1).
//! Any other meaning of POS1/POS2 (cull distances, point size, edge flag, layer, viewport, kill, misc vector, side bus,
//! VRS) is refused, never approximated.
use crate::builder::{builtin, sc};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program};
use crate::io::{Export, export};
use anyhow::{Result, bail, ensure};

/// Context register offset of `PA_CL_VS_OUT_CNTL`.
const PA_CL_VS_OUT_CNTL: u32 = 0x207;
const CLIP_DISTANCE_CAPABILITY: u32 = 32;
/// CLIP_DIST_ENA_0..7 (bits 0..7) and CCDIST0/1_VEC_ENA (bits 22/23): the only bits with a modelled meaning.
const ALLOWED: u32 = 0xff | (3 << 22);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ClipLayout {
    /// Enabled distances, bit i = distance i.
    pub(crate) enabled: u32,
    /// Enabled vectors, bit 0 = POS1, bit 1 = POS2.
    pub(crate) vecs: u32,
    /// Array length: highest enabled distance + 1.
    pub(crate) n: u32,
}

/// Exact pure-clip layout of a `PA_CL_VS_OUT_CNTL` word, or the reason it is not one.
pub(crate) fn layout_from_word(c: u32) -> Result<ClipLayout> {
    ensure!(c & !ALLOWED == 0, "PA_CL_VS_OUT_CNTL {c:#x} has sideband/cull/other bits {:#x}; only pure clip distances are modelled", c & !ALLOWED);
    let enabled = c & 0xff;
    let vecs = c >> 22 & 3;
    ensure!(enabled != 0, "PA_CL_VS_OUT_CNTL {c:#x} enables no clip distance");
    // Native correctness refusal: with CCDIST0 disabled, CCDIST1 is densely placed in POS1, not in fixed POS2.
    // Only the verified fixed mapping (CCDIST0 enabled) is modelled.
    ensure!(vecs & 1 == 1, "PA_CL_VS_OUT_CNTL {c:#x}: upper-only CCDIST1 is densely placed in POS1, not fixed POS2; unmodelled layout");
    for d in 0..8 {
        ensure!(enabled >> d & 1 == 0 || vecs >> (d / 4) & 1 == 1, "clip distance {d} is enabled but its POS{} vector is not", d / 4 + 1);
    }
    // A vector enabled without any enabled distance is an ambiguous sideband vector.
    for v in 0..2 {
        ensure!(vecs >> v & 1 == 0 || enabled >> (v * 4) & 15 != 0, "POS{} vector enabled without a clip distance", v + 1);
    }
    Ok(ClipLayout { enabled, vecs, n: 32 - enabled.leading_zeros() })
}

/// Per-array-element store plan of one POS1/POS2 export: `(distance, Some(component))` stores the exported register,
/// `(distance, None)` stores +1.0 for a distance whose plane is disabled (never clips). An enabled distance whose
/// component is not exported is refused.
pub(crate) fn plan(l: ClipLayout, target: u32, mask: u32) -> Result<Vec<(u32, Option<u32>)>> {
    ensure!(matches!(target, 13 | 14), "EXP target {target} is not POS1/POS2");
    let vec = target - 13;
    ensure!(l.vecs >> vec & 1 == 1, "POS{} export of a disabled clip-distance vector", vec + 1);
    let mut out = vec![];
    for c in 0..4 {
        let d = vec * 4 + c;
        if d >= l.n {
            break;
        }
        if l.enabled >> d & 1 == 1 {
            ensure!(mask >> c & 1 == 1, "clip distance {d} is enabled but POS{} component {c} is not exported", vec + 1);
            out.push((d, Some(c)));
        } else {
            out.push((d, None));
        }
    }
    Ok(out)
}

/// The vectors (bit 0 = POS1, bit 1 = POS2) that carry at least one enabled distance.
fn needed_vectors(l: ClipLayout) -> u32 {
    (l.enabled & 15 != 0) as u32 | ((l.enabled >> 4 & 15 != 0) as u32) << 1
}

fn layout(cx: &Ctx<'_>) -> Result<ClipLayout> {
    let c = cx.input.register(PA_CL_VS_OUT_CNTL).ok_or_else(|| anyhow::anyhow!("missing PA_CL_VS_OUT_CNTL"))?;
    layout_from_word(c)
}

pub(crate) fn export_clip(cx: &mut Ctx<'_>, idx: usize, e: Export) -> Result<()> {
    if e.compressed || e.valid_mask {
        return Err(cx.unsupported(idx, "compressed/valid-mask clip-distance export"));
    }
    let steps = layout(cx).and_then(|l| plan(l, e.target, e.mask).map(|p| (l, p))).map_err(|x| cx.unsupported(idx, x.to_string()))?;
    let (l, steps) = steps;
    let f = cx.b.t_f32;
    let arr = cx.b.array(f, l.n, None);
    if !cx.outputs.iter().any(|o| o.builtin == Some("ClipDistance")) {
        cx.outputs.push(crate::io::slot(0, l.n as u8, Some("ClipDistance")));
    }
    cx.b.capability(CLIP_DISTANCE_CAPABILITY);
    let var = cx.builtin_var(builtin::CLIP_DISTANCE, sc::OUTPUT, arr);
    let one = cx.b.kf(1.0);
    let mut vals = vec![];
    for (d, c) in steps {
        let v = match c {
            Some(c) => {
                let bits = cx.v(e.src[c as usize]);
                cx.b.tf(bits)
            }
            None => one,
        };
        vals.push((d, v));
    }
    cx.if_active(|cx| {
        for (d, v) in vals {
            let k = cx.b.ku(d);
            let ptr = cx.b.ptr_to(sc::OUTPUT, f, var, &[k]);
            cx.b.store(ptr, v);
        }
        Ok(())
    })
}

/// Instruction that may write EXEC (fully, conditionally, or through a wide/relative scalar destination), or that
/// leaves straight-line order. `regs::access().swrite` under-approximates writes, so this is deliberately broad.
fn breaks_straight_line_full_exec(i: &Inst) -> Option<&'static str> {
    let n = i.name;
    if i.enc == Enc::SOPP {
        return match n {
            "s_endpgm" => Some("s_endpgm inside body"),
            _ if n == "s_branch" || n.starts_with("s_cbranch") => Some("branch"),
            _ if n.starts_with("s_trap") || n.contains("halt") || n.contains("rfe") => Some("trap/halt/return control flow"),
            _ => None,
        };
    }
    if n.contains("setpc") || n.contains("swappc") || n.contains("getpc") || n.contains("call") || n.contains("loop") || n.contains("rfe") {
        return Some("indirect/call/loop control flow");
    }
    if n.contains("exec") || n.contains("cmpx") || n.contains("wqm") || n.contains("movrel") || n.contains("readlane") || n.contains("readfirstlane") {
        return Some("potential EXEC write");
    }
    // Scalar destination field covering EXEC (126/127) in any 64..512-bit overlap, conditional or not.
    let sdst = match i.enc {
        Enc::SOP1 | Enc::SOP2 | Enc::SOPK => Some(i.sdst7()),
        Enc::SMEM => Some(i.w[0] >> 6 & 0x7f),
        _ => None,
    };
    if sdst.is_some_and(|d| d >= 112) {
        return Some("scalar destination may overlap EXEC");
    }
    // VOP3 scalar-destination forms (compare, carry-out, div_scale, 64-bit mad).
    if i.enc == Enc::VOP3
        && (n.contains("cmp") || n.contains("_co_") || n.contains("div_scale") || n.contains("mad_u64") || n.contains("mad_i64"))
        && ((i.w[0] & 0xff) >= 112 || (i.w[0] >> 8 & 0x7f) >= 112)
    {
        return Some("VOP3 scalar destination may overlap EXEC");
    }
    match crate::regs::access(i) {
        None => Some("unmodelled instruction"),
        Some(a) if a.writes_s(126) || a.writes_s(127) => Some("EXEC write"),
        Some(_) => None,
    }
}

/// Straight-line FULL-live-EXEC proof: `prog.ins[start..end]` (`end` = first `s_endpgm`) is one basic block with no
/// branch, call or possible EXEC write, so every export in it is executed by exactly the live vertex lanes entering
/// at `start`, independent of order. Position 0 and every enabled clip vector must be exported in that body; exports
/// after `s_endpgm` are ignored. Arbitrary CFG closure is not claimed.
pub(crate) fn prove_body(prog: &Program, start: usize, l: ClipLayout) -> Result<()> {
    ensure!(start <= prog.ins.len(), "clip-distance body start {start} is past the program");
    let end = prog.ins[start..]
        .iter()
        .position(|i| i.enc == Enc::SOPP && i.name == "s_endpgm")
        .map(|p| start + p)
        .ok_or_else(|| anyhow::anyhow!("no straight-line s_endpgm reachable from instruction {start}"))?;
    let (mut seen, mut pos0) = (0u32, false);
    for (k, i) in prog.ins[start..end].iter().enumerate() {
        if let Some(why) = breaks_straight_line_full_exec(i) {
            bail!("clip-distance program is not a straight-line full-EXEC body: {why} at instruction {} ({})", start + k, i.name);
        }
        if i.enc == Enc::EXP {
            let e = export(i);
            if e.mask == 0 || e.compressed {
                continue;
            }
            match e.target {
                12 => pos0 = true,
                13 | 14 => seen |= 1 << (e.target - 13),
                _ => {}
            }
        }
    }
    ensure!(pos0, "clip-distance program has no POS0 export in its straight-line body");
    let need = needed_vectors(l);
    ensure!(need & !seen == 0, "clip distances need vector mask {need:#x} but the straight-line body exports only {seen:#x}");
    Ok(())
}

/// When the metadata declares pure clip distances, prove that the straight-line body exports POS0 and every enabled
/// clip vector for the same live lanes; otherwise the native array would be partly undefined or masked differently
/// from Position. Layout errors other than an absent register or no clip-enable byte are propagated.
pub(crate) fn check_program(cx: &Ctx<'_>) -> Result<()> {
    let Some(c) = cx.input.register(PA_CL_VS_OUT_CNTL) else { return Ok(()) };
    if c & 0xff == 0 {
        return Ok(());
    }
    let l = layout_from_word(c)?;
    let start = if crate::ngg::is_ngg(cx.input) {
        crate::ngg_forms::projected_entry(cx.prog).ok_or_else(|| anyhow::anyhow!("NGG clip-distance program has no proven projected entry"))?
    } else {
        0
    };
    prove_body(cx.prog, start, l).map_err(|e| anyhow::anyhow!("PA_CL_VS_OUT_CNTL {c:#x}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footage_vs322_layout_is_two_pure_clip_distances() {
        let l = layout_from_word(0x40_0003).unwrap();
        assert_eq!(l, ClipLayout { enabled: 3, vecs: 1, n: 2 });
        // PC150 EXP target13 mask3 src v13/v14
        assert_eq!(plan(l, 13, 3).unwrap(), vec![(0, Some(0)), (1, Some(1))]);
        assert_eq!(needed_vectors(l), 1);
    }

    #[test]
    fn layout_refuses_sideband_cull_and_ambiguous_vectors() {
        for w in [0x41_0003u32, 0x40_0103, 0x42_0003, 0x44_0003, 0x50_0003, 0x4000_0003, 0, 0x40_0000, 0x40_0030, 0x80_0003, 0xc0_0003 | 0x1_0000] {
            assert!(layout_from_word(w).is_err(), "{w:#x}");
        }
        assert_eq!(layout_from_word(0xc0_00ff).unwrap().n, 8);
        assert_eq!(layout_from_word(0xc0_0011).unwrap().n, 5);
    }

    #[test]
    fn upper_only_ccdist1_is_refused_not_mapped_to_fixed_pos2() {
        // CCDIST1 without CCDIST0 is densely placed in POS1; only the fixed CCDIST0-enabled mapping is modelled.
        for w in [0x80_0010u32, 0x80_00f0, 0x80_0030] {
            let e = layout_from_word(w).unwrap_err().to_string();
            assert!(e.contains("upper-only"), "{w:#x}: {e}");
        }
        assert!(layout_from_word(0xc0_0011).is_ok());
    }

    fn decode(words: &[u32]) -> Program {
        crate::decode::decode_program_general(&words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).unwrap()
    }

    const POS0: [u32; 2] = [0xf800_00cf, 0];
    const CLIP0: [u32; 2] = [0xf800_00d3, 0x0000_0d0e];
    const ENDPGM: u32 = 0xbf81_0000;
    const NOP: u32 = 0xbf80_0000;

    fn body(parts: &[&[u32]]) -> Program {
        decode(&parts.iter().flat_map(|p| p.iter().copied()).collect::<Vec<_>>())
    }

    #[test]
    fn straight_line_body_with_pos0_and_clip_is_proven() {
        let l = layout_from_word(0x40_0003).unwrap();
        assert!(prove_body(&body(&[&[NOP], &CLIP0, &POS0, &[ENDPGM]]), 0, l).is_ok());
        assert!(prove_body(&body(&[&CLIP0, &POS0, &[ENDPGM]]), 0, l).is_ok());
    }

    #[test]
    fn branch_around_clip_export_is_refused() {
        let l = layout_from_word(0x40_0003).unwrap();
        // s_cbranch_scc1 +2 skips the two-dword clip export
        let p = body(&[&[0xbf85_0002], &CLIP0, &POS0, &[ENDPGM]]);
        assert!(prove_body(&p, 0, l).unwrap_err().to_string().contains("branch"));
    }

    #[test]
    fn exec_masked_clip_export_is_refused() {
        let l = layout_from_word(0x40_0003).unwrap();
        // s_mov_b64 exec, s[0:1]; s_mov_b32 exec_lo, s0 (any scalar write of EXEC masks the export)
        for w in [0xbefe_0400u32, 0xbefe_0300] {
            let p = body(&[&[w], &CLIP0, &POS0, &[ENDPGM]]);
            assert!(prove_body(&p, 0, l).is_err(), "{w:#x}");
        }
    }

    #[test]
    fn exports_after_endpgm_do_not_count() {
        let l = layout_from_word(0x40_0003).unwrap();
        let p = body(&[&POS0, &[ENDPGM], &CLIP0]);
        assert!(prove_body(&p, 0, l).is_err());
        let p = body(&[&CLIP0, &[ENDPGM], &POS0]);
        assert!(prove_body(&p, 0, l).is_err());
    }

    #[test]
    fn missing_pos0_or_start_past_prologue_is_refused() {
        let l = layout_from_word(0x40_0003).unwrap();
        assert!(prove_body(&body(&[&CLIP0, &[ENDPGM]]), 0, l).is_err());
        // an export before `start` is not in the proven body
        let p = body(&[&CLIP0, &[NOP], &POS0, &[ENDPGM]]);
        assert!(prove_body(&p, 3, l).is_err());
    }

    #[test]
    fn clip_plus_cull_metadata_is_refused_even_for_pos0_only_programs() {
        // clip 0..1 + cull distance bit 10 (0x40_0403): layout refusal must propagate, not be swallowed
        let e = layout_from_word(0x40_0403).unwrap_err().to_string();
        assert!(e.contains("cull"), "{e}");
    }

    #[test]
    fn plan_refuses_missing_components_and_disabled_vectors() {
        let l = layout_from_word(0x40_0003).unwrap();
        assert!(plan(l, 13, 1).is_err());
        assert!(plan(l, 14, 15).is_err());
        assert!(plan(l, 12, 15).is_err());
        // extra exported components beyond the enabled distances are ignored, not stored
        assert_eq!(plan(l, 13, 15).unwrap(), vec![(0, Some(0)), (1, Some(1))]);
    }

    #[test]
    fn disabled_planes_inside_the_array_store_non_clipping_one() {
        let l = layout_from_word(0xc0_0015).unwrap(); // distances 0, 2, 4
        assert_eq!(l.n, 5);
        assert_eq!(plan(l, 13, 5).unwrap(), vec![(0, Some(0)), (1, None), (2, Some(2)), (3, None)]);
        assert_eq!(plan(l, 14, 1).unwrap(), vec![(4, Some(0))]);
        assert!(plan(l, 14, 0).is_err());
    }
}
