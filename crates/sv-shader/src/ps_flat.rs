//! Flat (`v_interp_mov_f32 P0`) fragment inputs (r43 j2).
//!
//! Title evidence: `ps_light_proxy` (1-343) at 0x78 `c80e0002` = `v_interp_mov_f32 v3, p0, attr0.x` and
//! `ps_light_proxy_conservative` (1-344) at 0x20 `c8220002` = `v_interp_mov_f32 v8, p0, attr0.x`. Their linked
//! vertex stages (`vs_*_light_proxy*`) export PARAM0.x = v8, the NGG InstanceID (`exp param0 v8` with mask 1), so
//! the attribute is constant over each primitive: the light index of the instanced proxy draw.
//!
//! RDNA2 `v_interp_mov_f32` with VSRC = 2 (P0) copies the attribute word of the primitive's parameter-cache vertex
//! 0 with no barycentric input (RDNA 2 ISA, VINTRP). The native counterpart is a `Flat` fragment input at the
//! linked VS output location, which Vulkan takes from the provoking vertex. The two agree when the console
//! provoking vertex is the first vertex (PA_SU_SC_MODE_CNTL.PROVOKING_VTX_LAST = 0, the reset value) or when the
//! value is primitive-constant; the contract is carried in `Lowered::notes`. P10/P20 moves (raw differences) are
//! refused. A mixed flat/smooth semantic needs a matched VS mirror (`lower_graphics_pair`).
use crate::ctx::Ctx;
use crate::decode::Inst;
use crate::io::{INPUT, location, location_var, param, pixel_enable, slot};
use anyhow::Result;

const LOAD: u16 = 61;
const FLAT_SHADED: u32 = 1 << 22;
const EXTRACT: u16 = 81;

pub(crate) fn lower_mov(cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
    let p = param(i);
    if cx.input.stage != crate::api::Stage::Pixel {
        return Err(cx.unsupported(idx, "v_interp_mov_f32 outside a pixel stage"));
    }
    if p.src != 2 {
        return Err(cx.unsupported(idx, format!("v_interp_mov_f32 P{} (raw parameter difference) is not lowered", if p.src == 0 { "10" } else { "20" })));
    }
    pixel_enable(cx.input).map_err(|e| cx.unsupported(idx, e.to_string()))?;
    let Some(&word) = cx.input.inputs.get(p.attr) else {
        return Err(cx.unsupported(idx, "VINTRP attribute has no FXDB semantic"));
    };
    let mut links = cx.input.interpolants.iter().filter(|(ps, _)| *ps == word);
    let Some((_, Some(vs))) = links.next() else {
        return Err(cx.unsupported(idx, "VINTRP semantic has no matched VS output (default/interpolator routing required)"));
    };
    // Semantic word (AGC shader metadata; field layout cross-checked with KytyPS5 `ShaderSemantic`, reference only):
    // semantic 7:0, hardware mapping 15:8, size 19:16, is_f16 21:20, is_flat_shaded 22. Accept a plain or a
    // flat-flagged 32-bit attribute without hardware remapping.
    if links.next().is_some() || word & !(FLAT_SHADED | 0xff) != 0 || vs >> 16 != 0 || location(word) != location(*vs) {
        return Err(cx.unsupported(idx, format!("ambiguous or flagged interpolant (fragment word {word:#x}, vertex word {vs:#x})")));
    }
    let semantic = location(word);
    let loc = crate::varying_link::mirror(cx, semantic).map_or(semantic, |m| m.location);
    if cx.inputs.iter().any(|s| s.builtin.is_none() && s.location == loc && !s.flat) {
        return Err(cx.unsupported(idx, crate::varying_link::MIXED_VARYING_REFUSAL));
    }
    let mut s = slot(loc, 4, None);
    s.semantic = semantic;
    s.flat = true;
    let ty = cx.b.vec(cx.b.t_f32, 4);
    let first = !cx.inputs.iter().any(|x| x.builtin.is_none() && x.location == loc);
    let ptr = location_var(cx, INPUT, s, ty);
    if first {
        cx.note(format!(
            "flat input location {loc} (v_interp_mov_f32 P0): native provoking vertex must be the console P0 vertex \
             (first vertex; console PROVOKING_VTX_LAST = 0) unless the attribute is primitive-constant"
        ));
    }
    let vec = cx.b.emit(LOAD, ty, &[ptr]);
    let val = cx.b.emit(EXTRACT, cx.b.t_f32, &[vec, p.channel]);
    let bits = cx.b.tu(val);
    cx.set_v(p.dst, bits);
    Ok(())
}
