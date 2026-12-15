//! Stage entry/exit ABI and checked IO lowering. Console register words are
//! interpreted at this boundary, never exposed as SPIR-V locations wholesale.
use crate::api::{IoSlot, ResourcePath, Stage, StageInput, VertexInput};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program};
use crate::handlers::InstLower;
use anyhow::{Result, bail, ensure};

#[path = "io_mrt_r52.rs"]
mod mrt_packing;
use mrt_packing::Packing;

#[path = "io_clip.rs"]
mod clip;

pub struct Io;
pub static HANDLER: Io = Io;

pub(crate) const INPUT: u32 = 1;
const OUTPUT: u32 = 3;
const LOAD: u16 = 61;
const STORE: u16 = 62;
const ACCESS_CHAIN: u16 = 65;
const EXTRACT: u16 = 81;
const PS_INPUT_ENA: u32 = 0x1b3;
const PS_INPUT_ADDR: u32 = 0x1b4;
const SPI_BARYC_CNTL: u32 = 0x1b8;
const PS_COL_FORMAT: u32 = 0x1c5;
const CS_RSRC2: u32 = 0x213;

/// Consult the original stage register namespace, not a graphics program's
/// name prefix. A mounted binary-type-2 vertex-facing program is an NGG GS
/// and therefore uses the GS wave bit, not a standalone legacy VS value.
pub fn retail_wave32(
    binary_type: u8,
    dispatch_modifier: Option<u32>,
    ps_in_control: Option<u32>,
    stage_enable: Option<(u32, u32)>,
) -> Result<bool> {
    match binary_type {
        0 => Ok(dispatch_modifier
            .ok_or_else(|| anyhow::anyhow!("missing CS dispatch modifier"))?
            & (1 << 15)
            != 0),
        1 => Ok(
            ps_in_control.ok_or_else(|| anyhow::anyhow!("missing PS SPI_PS_IN_CONTROL"))?
                & (1 << 15)
                != 0,
        ),
        2 => match stage_enable {
            Some((0x2d5, value)) => Ok(value & (1 << 22) != 0),
            _ => bail!("missing NGG VGT_SHADER_STAGES_EN special register pair"),
        },
        _ => bail!("unverified retail stage binary type {binary_type} for wave-size selection"),
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Export {
    pub(crate) target: u32,
    pub(crate) mask: u32,
    pub(crate) compressed: bool,
    pub(crate) valid_mask: bool,
    pub(crate) src: [u32; 4],
}

pub(crate) fn export(i: &Inst) -> Export {
    let [a, b, _, _, _] = i.w;
    Export {
        target: a >> 4 & 63,
        mask: a & 15,
        compressed: a & (1 << 10) != 0,
        valid_mask: a & (1 << 12) != 0,
        src: [0, 8, 16, 24].map(|s| b >> s & 255),
    }
}

pub(crate) fn location(word: u32) -> u32 {
    word & 255
}
pub(crate) fn slot(location: u32, components: u8, builtin: Option<&'static str>) -> IoSlot {
    IoSlot {
        location,
        semantic: location,
        components,
        builtin,
        flat: false,
    }
}

/// One interface variable for each storage class and semantic location.
/// Ctx's generic input_var/output_var create a new declaration on each use;
/// cache here because individual PARAM/MRT/VINTRP instructions can repeat.
pub(crate) fn location_var(cx: &mut Ctx<'_>, storage: u32, slot: IoSlot, ty: u32) -> u32 {
    let key = format!("io:location:{storage}:{}", slot.location);
    let id = cx.b.ty_cached(&key, |b, id| {
        let ptr = b.ptr(storage, ty);
        crate::builder::put(&mut b.types, 59, &[ptr, id, storage]); // OpVariable
        b.decorate(id, 30, &[slot.location]); // Location
        if slot.flat {
            b.decorate(id, 14, &[]); // Flat
        }
    });
    if !cx.b.interface.contains(&id) {
        cx.b.interface.push(id);
        if storage == INPUT {
            cx.inputs.push(slot);
        } else {
            cx.outputs.push(slot);
        }
    }
    id
}

pub(crate) fn param_slot(input: &StageInput, target: u32) -> Result<IoSlot> {
    let all: Vec<u32> = input.outputs.iter().copied().filter(|w| (*w >> 8) & 255 == target).collect();
    let word = *all
        .first()
        .ok_or_else(|| anyhow::anyhow!("no FXDB semantic for PARAM{target}"))?;
    ensure!(
        all.len() == 1 && word >> 16 == 0,
        "ambiguous or flagged PARAM{target} semantic (FXDB words {:x?})",
        all
    );
    Ok(slot(location(word), 4, None))
}

/// FXDB output/input flag word bits 20-21 = `is_f16` = 3: the PARAM channel dwords hold two packed binary16
/// values (low half = first, high half = second; the VS builds them with `v_cvt_pkrtz_f16_f32`) and the PS reads
/// each half through `v_interp_p1ll_f16`/`v_interp_p2_f16` (rope_standard VS 2562 PARAM4 + PS 2882, FXDB
/// `0x300404` / `0x300004`). Natively each half is one f32 varying.
pub(crate) const F16_PAIR_FLAG: u32 = 0x30;

/// Locations of the low-half and high-half varyings of an `is_f16` semantic. Both stages derive them from the
/// semantic location alone, so a standalone VS and its PS agree. The high varying toggles location bit 3 (it
/// stays inside the 16 vec4 locations Vulkan guarantees); each stage refuses when its own interface already
/// uses that location.
pub(crate) fn f16_locations(location: u32) -> Result<(u32, u32)> {
    ensure!(location < 16, "is_f16 PARAM location {location} is outside the 16 guaranteed vec4 locations");
    Ok((location, location ^ 8))
}

pub(crate) fn f16_param(cx: &Ctx<'_>, target: u32) -> Result<Option<(IoSlot, Option<IoSlot>)>> {
    f16_slots(cx.input, target, |lo| crate::varying_link::half_location(cx, lo))
}

fn f16_slots(input: &StageInput, target: u32, remap: impl FnOnce(u32) -> Option<u32>) -> Result<Option<(IoSlot, Option<IoSlot>)>> {
    let all: Vec<u32> = input.outputs.iter().copied().filter(|w| (*w >> 8) & 255 == target).collect();
    let [word] = all[..] else { return Ok(None) };
    let low_only = word >> 16 == crate::interp16::F16_LOW_INPUT;
    if !low_only && word >> 16 != F16_PAIR_FLAG {
        return Ok(None);
    }
    let (lo, hi) = f16_locations(location(word))?;
    // MS1144 0904..0974 packs v2 for PARAM8.x (0x100808). Only the
    // low binary16 is linked, so location 0 remains available to PARAM0.
    if low_only {
        ensure!(input.outputs.iter().filter(|w| location(**w) == lo).count() == 1,
            "ambiguous low-only is_f16 PARAM{target} location {lo}");
        return Ok(Some((slot(lo, 4, None), None)));
    }
    let hi = remap(lo).unwrap_or(hi);
    ensure!(
        !input.outputs.iter().any(|w| *w != word && location(*w) == hi),
        "is_f16 PARAM{target} high-half location {hi} is already used by another output"
    );
    Ok(Some((slot(lo, 4, None), Some(slot(hi, 4, None)))))
}

pub(crate) fn pixel_enable(input: &StageInput) -> Result<u32> {
    Ok(pixel_profile(input)?.0)
}

fn pixel_profile(input: &StageInput) -> Result<(u32, Option<[u32; 2]>)> {
    let ena = input
        .register(PS_INPUT_ENA)
        .ok_or_else(|| anyhow::anyhow!("missing FXDB context SPI_PS_INPUT_ENA"))?;
    let addr = input
        .register(PS_INPUT_ADDR)
        .ok_or_else(|| anyhow::anyhow!("missing FXDB context SPI_PS_INPUT_ADDR"))?;
    ensure!(
        ena == addr && ena & !0x3f7f == 0,
        "unsupported PS input VGPR address/enable layout {addr:#x}/{ena:#x}"
    );
    let facing = if ena & (1 << 12) != 0 {
        let baryc = input.register(SPI_BARYC_CNTL)
            .ok_or_else(|| anyhow::anyhow!("missing FXDB context SPI_BARYC_CNTL for FrontFacing"))?;
        // PS4223 058C compares v5 with zero. FRONT_FACE_ALL_BITS establishes
        // nonzero front and zero back. The exact all-ones value for front is
        // inferred from AnyPS5's translation and has not been measured.
        Some(if baryc & (1 << 24) != 0 {
            [u32::MAX, 0]
        } else {
            [1.0f32.to_bits(), (-1.0f32).to_bits()]
        })
    } else {
        None
    };
    Ok((ena, facing))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Param {
    pub(crate) dst: u32,
    pub(crate) channel: u32,
    pub(crate) attr: usize,
    pub(crate) src: u32,
}

pub(crate) fn param(i: &Inst) -> Param {
    let a = i.w[0];
    Param {
        dst: a >> 18 & 255,
        channel: a >> 8 & 3,
        attr: (a >> 10 & 63) as usize,
        src: a & 255,
    }
}

// Only plain FLAT/GLOBAL loads have an exact footprint here; the general
// register model has no VDST write set for the other FLAT or DS forms.
pub(crate) fn interpolation_access(i: &Inst) -> Option<crate::regs::Access> {
    match i.enc {
        Enc::FLAT => crate::vs_inputs::plain_flat_load_access(i),
        Enc::DS => None,
        _ => crate::regs::access(i),
    }
}

/// The two hardware FMA phases fold to one SPIR-V Input load only if the intermediate (`p.dst` between P1 and P2)
/// is unobservable and both phases see the same EXEC and parameter-cache base. Walk from the phase toward its
/// partner across straight-line code: skipped instructions must neither read nor write `p.dst` or clobber P2's
/// barycentric source. Independent interpolation and ALU/memory work can interleave. Any branch landing between
/// the phases is refused.
fn interpolation_pair(prog: &Program, idx: usize, p1: bool) -> bool {
    use crate::decode::M0;
    let p = param(&prog.ins[idx]);
    let same = |q: Param| p.dst == q.dst && p.channel == q.channel && p.attr == q.attr;
    let partner = if p1 { "v_interp_p2_f32" } else { "v_interp_p1_f32" };
    let (begin, end) = if p1 { (idx + 1, prog.ins.len()) } else { (0, idx) };
    let mut steps = begin..end;
    let mut found = None;
    while let Some(j) = if p1 { steps.next() } else { steps.next_back() } {
        let i = &prog.ins[j];
        if i.enc == Enc::VINTRP && i.name == partner && same(param(i)) {
            found = Some(j);
            break;
        }
        if i.enc == Enc::SOPP
            && (matches!(i.name, "s_endpgm" | "s_trap" | "s_branch") || i.name.starts_with("s_cbranch"))
        {
            return false;
        }
        let Some(a) = interpolation_access(i) else { return false };
        // regs::Access::swrite describes *full* writes, not conditional writes.
        let conditional_special_write = matches!(i.enc, Enc::SOP1 | Enc::SOPK)
            && i.name.starts_with("s_cmov")
            && matches!(i.sdst7(), M0 | 126 | 127);
        if a.reads_v(p.dst) || a.writes_v(p.dst) || a.writes_s(M0)
            || a.writes_s(126) || a.writes_s(127) || conditional_special_write
        {
            return false;
        }
    }
    let Some(j) = found else { return false };
    let (a, b) = if p1 { (idx, j) } else { (j, idx) };
    let j_src = param(&prog.ins[b]).src;
    // A read may describe the old destination of a partial write. For
    // interleaved half interpolation the decoder identifies that destination
    // separately from the shared barycentric source (PS4814/4815 PC 320).
    if p.dst == j_src
        || prog.ins[a + 1..b].iter().any(|i| {
            interpolation_access(i).is_none_or(|access| {
                access.writes_v(j_src) || (i.enc != Enc::VINTRP && access.reads_v(j_src)
                    && crate::interp16::decode(i).is_none_or(|half| half.dst == j_src))
            })
        })
    {
        return false;
    }
    let begin = prog.ins[a].pc;
    let end = prog.ins[b].pc;
    !prog.ins.iter().any(|i| {
        i.enc == Enc::SOPP
            && (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
            && (begin < i.branch_target() && i.branch_target() <= end)
    })
}

pub(crate) const CENTER_CONTRACT: &str = "perspective-center requires the native rasterizer to evaluate this \
    undecorated input at pixel center; Vulkan does not guarantee that location";

fn pixel_param(cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
    if i.name == "v_interp_mov_f32" {
        return crate::ps_flat::lower_mov(cx, idx, i);
    }
    let p1 = i.name == "v_interp_p1_f32";
    let p = param(i);
    let ena = pixel_enable(cx.input).map_err(|e| cx.unsupported(idx, e.to_string()))?;
    // Only the perspective-center I/J pair is lowered here. No centroid,
    // sample, linear, pull-model or P0/P10/P20 interpolation is implied.
    if cx.input.stage != Stage::Pixel
        || ena & 0x7f != 2
        || p.src != u32::from(!p1)
        || !matches!(i.name, "v_interp_p1_f32" | "v_interp_p2_f32")
        || !interpolation_pair(cx.prog, idx, p1)
    {
        return Err(cx.unsupported(
            idx,
            "unpaired/non-center VINTRP or raw LDS parameter access",
        ));
    }
    let Some(&word) = cx.input.inputs.get(p.attr) else {
        return Err(cx.unsupported(idx, "VINTRP attribute has no FXDB semantic"));
    };
    let mut links = cx.input.interpolants.iter().filter(|(ps, _)| *ps == word);
    let Some((_, Some(vs))) = links.next() else {
        return Err(cx.unsupported(
            idx,
            "VINTRP semantic has no matched VS output (default/interpolator routing required)",
        ));
    };
    if links.next().is_some() || word >> 8 != 0 || vs >> 16 != 0 || location(word) != location(*vs)
    {
        return Err(cx.unsupported(idx, "ambiguous or flagged interpolant"));
    }
    let (loc, channel) = match crate::varying_link::packed(cx, location(word)) {
        Some(m) if m.source_channel == p.channel => (m.location, m.channel),
        Some(_) => return Err(cx.unsupported(idx, "unexpected smooth channel after mesh varying packing")),
        None => (location(word), p.channel),
    };
    if cx.inputs.iter().any(|s| s.flat && s.builtin.is_none() && s.location == loc) {
        return Err(cx.unsupported(idx, crate::varying_link::MIXED_VARYING_REFUSAL));
    }
    if !p1 {
        if !cx.notes.iter().any(|note| note == CENTER_CONTRACT) {
            cx.note(CENTER_CONTRACT);
        }
        let ty = cx.b.vec(cx.b.t_f32, 4);
        let ptr = location_var(cx, INPUT, slot(loc, 4, None), ty);
        let vec = cx.b.emit(LOAD, ty, &[ptr]);
        let val = cx.b.emit(EXTRACT, cx.b.t_f32, &[vec, channel]);
        let bits = cx.b.tu(val);
        cx.set_v(p.dst, bits);
    }
    Ok(())
}

/// Keep the latest VM export's coverage, even for EXP NULL. Deferred discard
/// leaves the invocation available for derivatives and converged lane reads.
fn pixel_valid_var(cx: &mut Ctx<'_>) -> u32 {
    cx.b.ty_cached("io:private:pixel_valid", |b, id| {
        let ty = b.t_u32;
        let ptr = b.ptr(6, ty); // Private
        let one = b.ku(1);
        crate::builder::put(&mut b.types, 59, &[ptr, id, 6, one]); // OpVariable
    })
}

fn pixel_export(cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
    let e = export(i);
    if e.valid_mask {
        let ptr = pixel_valid_var(cx);
        let active = cx.lane_active();
        let active = cx.b.bool_u(active);
        cx.b.emit_void(STORE, &[ptr, active]);
    }
    // PS6826..6829 use a compressed MRT0 VM+DONE with no channels
    // on the empty path. It updates coverage above and stores no color.
    if (e.target == 9 && e.mask == 0) || (i.nw == 2 && i.w[..2] == [0xf800_1c00, 0]) {
        return Ok(());
    }
    if e.target == 8 {
        if e.compressed || e.mask != 1 {
            return Err(cx.unsupported(
                idx,
                "MRTZ export includes stencil/sample mask or unsupported packing",
            ));
        }
        let f = cx.b.t_f32;
        let ptr = cx.builtin_var(22, OUTPUT, f);
        if !cx.outputs.iter().any(|o| o.builtin == Some("FragDepth")) {
            cx.outputs.push(slot(0, 1, Some("FragDepth")));
        }
        return cx.if_active(|cx| {
            let bits = cx.v(e.src[0]);
            let val = cx.b.tf(bits);
            cx.b.emit_void(STORE, &[ptr, val]);
            Ok(())
        });
    }
    if e.target > 7 || e.mask == 0 {
        return Err(cx.unsupported(idx, "unsupported fragment export target or empty MRT mask"));
    }
    let Some(fmt) = cx
        .input
        .register(PS_COL_FORMAT)
        .map(|w| (w >> (4 * e.target)) & 15)
    else {
        return Err(cx.unsupported(idx, "missing SPI_SHADER_COL_FORMAT for MRT"));
    };
    let target = 1u8 << e.target;
    let uint16 = cx.reflection_options.uint16_color_targets & target != 0;
    // PS6175 04AA0 exports a full VGPR to the R32_UINT secondary attachment.
    // SPI_SHADER_COL_FORMAT alone cannot distinguish that view from R32_SFLOAT.
    let packing = if cx.reflection_options.uint32_color_targets & target != 0 {
        if uint16 || e.compressed || fmt != 1 || e.mask != 1 {
            return Err(cx.unsupported(idx, format!(
                "MRT{} R32_UINT requires exclusive uncompressed 32_R X packing (format {fmt}, mask {:#x}, compressed {}, uint16 {uint16})",
                e.target, e.mask, e.compressed
            )));
        }
        Packing::Uint32
    } else {
        match (e.compressed, fmt, e.mask) {
            (false, 1..=3 | 9, _) => Packing::Raw,
            (true, 4, 0x3 | 0xc | 0xf) => Packing::F16,
            (true, 5, 0x3 | 0xc | 0xf) => Packing::Unorm16,
            (true, 7, 0x3 | 0xc | 0xf) if uint16 => Packing::Uint16,
            _ => return Err(cx.unsupported(
                idx,
                format!("MRT{}/format {fmt}/mask {:#x} packing", e.target, e.mask),
            )),
        }
    };
    output_vec(cx, e, slot(e.target, 4, None), None, packing)
}

fn output_vec(cx: &mut Ctx, e: Export, slot: IoSlot, builtin: Option<u32>, packing: Packing) -> Result<()> {
    let uint = matches!(packing, Packing::Uint16 | Packing::Uint32);
    let scalar = if uint { cx.b.t_u32 } else { cx.b.t_f32 };
    let vec = cx.b.vec(scalar, 4);
    let var = match builtin {
        Some(id) => {
            if !cx.outputs.iter().any(|o| o.builtin == slot.builtin) {
                cx.outputs.push(slot);
            }
            cx.builtin_var(id, OUTPUT, vec)
        }
        None => location_var(cx, OUTPUT, slot, vec),
    };
    cx.if_active(|cx| {
        for c in 0..4 {
            if e.mask & (1 << c) == 0 {
                continue;
            }
            let bits = mrt_packing::component(cx, e.src, c, packing);
            let v = if uint { bits } else { cx.b.tf(bits) };
            let idx = cx.b.ku(c as u32);
            let pty = cx.b.ptr(OUTPUT, scalar);
            let ptr = cx.b.emit(ACCESS_CHAIN, pty, &[var, idx]);
            cx.b.emit_void(STORE, &[ptr, v]);
        }
        Ok(())
    })
}

/// Unpack an `is_f16` PARAM export: channel `c`'s low half goes to component `c` of `lo`, its high half to
/// component `c` of `hi` when present (exact binary16 -> f32 conversions).
fn output_vec_f16(cx: &mut Ctx, e: Export, lo: IoSlot, hi: Option<IoSlot>) -> Result<()> {
    let f = cx.b.t_f32;
    let vec = cx.b.vec(f, 4);
    let lo_var = location_var(cx, OUTPUT, lo, vec);
    let hi_var = hi.map(|s| location_var(cx, OUTPUT, s, vec));
    store_f16_param(cx, e, lo_var, hi_var, None)
}

/// Mesh outputs add a vertex index before the component. Both producers
/// use the same binary16 conversion, channel mask and active-lane guard.
pub(crate) fn store_f16_param(
    cx: &mut Ctx, e: Export, lo_var: u32, hi_var: Option<u32>, vertex: Option<u32>,
) -> Result<()> {
    let f = cx.b.t_f32;
    cx.if_active(|cx| {
        for c in 0..4 {
            if e.mask & (1 << c) == 0 {
                continue;
            }
            let word = cx.v(e.src[c]);
            let high = hi_var.map(|var| {
                let sixteen = cx.b.ku(16);
                (var, crate::sem::Be::shr(&mut cx.b, word, sixteen))
            });
            let idx = cx.b.ku(c as u32);
            for (var, half) in std::iter::once((lo_var, word)).chain(high) {
                let bits = crate::sem::f16_to_f32(&mut cx.b, half);
                let v = cx.b.tf(bits);
                let ptr = match vertex {
                    Some(lane) => cx.b.ptr_to(OUTPUT, f, var, &[lane, idx]),
                    None => cx.b.ptr_to(OUTPUT, f, var, &[idx]),
                };
                cx.b.emit_void(STORE, &[ptr, v]);
            }
        }
        Ok(())
    })
}

fn vertex_export(cx: &mut Ctx, idx: usize, e: Export) -> Result<()> {
    match e.target {
        12 if !e.compressed && e.mask == 15 => {
            output_vec(cx, e, slot(0, 4, Some("Position")), Some(0), Packing::Raw)
        }
        32..=63 if !e.compressed && e.mask != 0 => {
            if let Some((lo, hi)) = f16_param(cx, e.target - 32).map_err(|e| cx.unsupported(idx, e.to_string()))? {
                ensure!(
                    crate::varying_link::mirror(cx, lo.semantic).is_none(),
                    "PARAM{} is_f16 semantic is also read flat (P0)",
                    e.target - 32
                );
                return output_vec_f16(cx, e, lo, hi);
            }
            let s = param_slot(cx.input, e.target - 32)
                .map_err(|e| cx.unsupported(idx, e.to_string()))?;
            output_vec(cx, e, s.clone(), None, Packing::Raw)?;
            if let Some(m) = crate::varying_link::mirror(cx, s.semantic) {
                ensure!(e.mask & m.channels == m.channels, "PARAM{} export omits a P0 mirror channel", e.target - 32);
                output_vec(cx, e, IoSlot { location: m.location, flat: true, ..s }, None, Packing::Raw)?;
            }
            Ok(())
        }
        13 | 14 if e.mask != 0 => clip::export_clip(cx, idx, e),
        _ => Err(cx.unsupported(
            idx,
            "unsupported position sideband, clip/cull distance or primitive connectivity export",
        )),
    }
}

fn compute_entry(cx: &mut Ctx) -> Result<()> {
    let Some(meta) = cx.input.compute.as_ref() else {
        bail!("missing compute stage IO metadata")
    };
    let tid = meta.workitem_id_components;
    ensure!(
        (1..=3).contains(&tid),
        "invalid compute TIDIG_COMP_CNT or packed workitem layout"
    );
    ensure!(
        cx.input
            .register(CS_RSRC2)
            .is_none_or(|rsrc2| rsrc2 & (1 << 10) == 0),
        "CS TG_SIZE SGPR is not modeled"
    );
    // Ctx has already installed WorkgroupId after user SGPRs and
    // LocalInvocationId in the enabled VGPRs. Do not initialize twice.
    if let Some(rsrc2) = cx.input.register(CS_RSRC2) {
        ensure!(
            (rsrc2 >> 11) & 3 == u32::from(tid - 1),
            "CS local-id metadata disagrees with RSRC2"
        );
        ensure!(
            [7, 8, 9].map(|i| rsrc2 & (1 << i) != 0) == meta.workgroup_id,
            "CS workgroup-id metadata disagrees with RSRC2"
        );
    }
    Ok(())
}

/// VGPR count of each `SPI_PS_INPUT_ADDR` bit, in hardware allocation order: PERSP sample/center/centroid (2 each),
/// PERSP pull-model (3: P0, P10, P20), LINEAR sample/center/centroid (2 each), line stipple, POS X/Y/Z/W, front face,
/// ancillary, sample coverage, fixed-point position (1 each). Cross-checked against the Darner and KytyPS5
/// pixel-entry tables (semantics only).
const PS_VGPR_COUNT: [u32; 16] = [2, 2, 2, 3, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1];

/// First VGPR of input bit `bit`: the sum of the sizes of every lower enabled bit.
fn ps_vgpr_base(ena: u32, bit: usize) -> u32 {
    (0..bit).filter(|b| ena >> b & 1 == 1).map(|b| PS_VGPR_COUNT[b]).sum()
}

/// The ancillary VGPR holds SampleId in bits [11:8] and the render-target layer in bits [26:16] (field layout from the
/// KytyPS5 ancillary lowering, semantics only). Only SampleId is provided natively: every reader of the VGPR must be
/// a `v_bfe_u32` with inline-constant offset/width wholly inside [8, 12), so no other bit is ever observed.
fn ancillary_samples_only(prog: &Program, reg: u32) -> Result<()> {
    crate::quadadj::ancillary_samples_only(prog, reg, None)
}

fn pixel_entry(cx: &mut Ctx) -> Result<()> {
    let (ena, facing) = pixel_profile(cx.input)?;
    let pos = (ena >> 8) & 15;
    let ancillary = ena >> 13 & 1 == 1;
    if pos == 0 && facing.is_none() && !ancillary {
        return Ok(());
    }
    // AMD allocates the enabled inputs in bit order. The line-stipple VGPR sits before position and is not provided.
    ensure!(
        ena & 0x80 == 0,
        "PS line-stipple VGPR affects the position VGPR base"
    );
    let f = cx.b.t_f32;
    if pos != 0 {
        let mut r = ps_vgpr_base(ena, 8);
        let ty = cx.b.vec(f, 4);
        let var = cx.builtin_var(15, INPUT, ty);
        cx.inputs.push(slot(0, 4, Some("FragCoord")));
        let coord = cx.b.emit(LOAD, ty, &[var]);
        for c in 0..4 {
            if pos & (1 << c) != 0 {
                let v = cx.b.emit(EXTRACT, f, &[coord, c]);
                let bits = cx.b.tu(v);
                cx.set_v_unmasked(r, bits);
                r += 1;
            }
        }
    }
    if let Some([front, back]) = facing {
        let var = cx.builtin_var(17, INPUT, cx.b.t_bool);
        cx.inputs.push(slot(0, 1, Some("FrontFacing")));
        let cond = cx.b.emit(LOAD, cx.b.t_bool, &[var]);
        let front = cx.b.ku(front);
        let back = cx.b.ku(back);
        let bits = cx.b.emit(crate::builder::op::SELECT, cx.b.t_u32, &[cond, front, back]);
        cx.set_v_unmasked(ps_vgpr_base(ena, 12), bits);
    }
    if ancillary {
        let reg = ps_vgpr_base(ena, 13);
        if cx.has_wave32_wqm() {
            let plan = cx.exec_plan().ok_or_else(|| anyhow::anyhow!("missing Wave32 EXEC plan"))?;
            crate::quadadj::ancillary_samples_only(cx.prog, reg, Some(&plan.covered_banks))?;
        } else {
            ancillary_samples_only(cx.prog, reg)?;
        }
        // OpCapability SampleRateShading: SampleId makes the pipeline shade per sample, which is what the hardware
        // ancillary-enable bit requests.
        cx.b.capability(35);
        let u = cx.b.t_u32;
        let var = cx.builtin_var(18, INPUT, u);
        if !cx.inputs.iter().any(|s| s.builtin == Some("SampleId")) {
            cx.inputs.push(slot(0, 1, Some("SampleId")));
        }
        let id = cx.b.emit(LOAD, u, &[var]);
        let mask = cx.b.ku(15);
        let id = cx.b.bin(crate::builder::op::BITWISE_AND, id, mask);
        let sh = cx.b.ku(8);
        let bits = cx.b.bin(crate::builder::op::SHIFT_LEFT, id, sh);
        cx.set_v_unmasked(reg, bits);
    }
    Ok(())
}

/// Lower an already-proven fixed-format fetch into a native vertex interface.
/// This does not discover V# provenance: the caller must prove the descriptor
/// root, constant byte offset, format and vertex/instance rate, and reflect
/// `attribute` in the same pipeline key. No speculative descriptor load.
pub fn lower_vertex_fetch(cx: &mut Ctx, attribute: &VertexInput, dst: u32) -> Result<()> {
    let n = u32::from(attribute.components);
    ensure!(
        cx.input.stage == Stage::Vertex && (1..=4).contains(&n) && dst < 257 - n,
        "invalid vertex fetch"
    );
    ensure!(
        !attribute.source.dynamic,
        "dynamic V# fetch requires shader buffer lowering"
    );
    ensure!(
        matches!(attribute.nfmt, 0..=2 | 4..=7),
        "unsupported vertex conversion"
    );
    let scalar = match attribute.nfmt {
        4 => cx.b.t_u32, // UINT
        5 => cx.b.t_i32, // SINT
        _ => cx.b.t_f32,
    };
    let ty = if n == 1 { scalar } else { cx.b.vec(scalar, n) };
    if let Some(prior) = cx
        .vertex_inputs
        .iter()
        .find(|a| a.location == attribute.location)
    {
        ensure!(
            prior == attribute,
            "conflicting vertex fetches for Location {}",
            attribute.location
        );
    } else {
        cx.vertex_inputs.push(attribute.clone());
    }
    let ptr = location_var(
        cx,
        INPUT,
        slot(attribute.location, attribute.components, None),
        ty,
    );
    let value = cx.b.emit(LOAD, ty, &[ptr]);
    for c in 0..n {
        let v = if n == 1 {
            value
        } else {
            cx.b.emit(EXTRACT, scalar, &[value, c])
        };
        let bits = if scalar == cx.b.t_u32 { v } else { cx.b.tu(v) };
        cx.set_v(dst + c, bits);
    }
    Ok(())
}

/// Build the reflection key for a fixed inline V# selected from the direct
/// vertex-resource table, after proving its index and format from metadata.
pub fn direct_vertex_source(root_sgpr: u16, index: u32) -> Option<ResourcePath> {
    Some(ResourcePath {
        user_sgpr: root_sgpr,
        chain: vec![],
        byte: index.checked_mul(16)?,
        dynamic: false,
    })
}

/// Consume one (one- or two-component) chunk of a native formatted fetch.
/// The vertex declaration supplies the VkFormat, binding and offset. Only
/// formats whose post-conversion component order matches the input are admitted.
fn lower_retail_vertex_fetch(cx: &mut Ctx<'_>, i: &Inst) -> Result<()> {
    let [word, location, count, first, len] = i.w;
    let dst = (word >> 17) & 0xff;
    let f = cx.b.t_f32;
    let ty = if count == 1 { f } else { cx.b.vec(f, count) };
    let ptr = location_var(cx, INPUT, slot(location, count as u8, None), ty);
    let value = cx.b.load(ty, ptr);
    for c in 0..len {
        let component = if count == 1 { value } else { cx.b.emit(EXTRACT, f, &[value, first + c]) };
        let bits = cx.b.tu(component);
        cx.set_v(dst + c, bits);
    }
    Ok(())
}

impl InstLower for Io {
    fn name(&self) -> &'static str {
        "io"
    }

    fn claims(&self, i: &Inst) -> bool {
        crate::fetch::is_component(i) || matches!(i.enc, Enc::EXP | Enc::VINTRP) || i.name == "s_swappc_b64"
    }

    fn prepare(&self, cx: &mut Ctx<'_>, _prog: &Program) -> Result<()> {
        match cx.input.stage {
            Stage::Compute => compute_entry(cx)?,
            Stage::Pixel => pixel_entry(cx)?,
            _ => {}
        }
        Ok(())
    }

    fn at_end(&self, cx: &mut Ctx<'_>) -> Result<()> {
        if (cx.input.stage == Stage::Vertex
            || (cx.input.stage == Stage::Primitive && crate::ngg::is_ngg(cx.input)))
            && !crate::ngg::mesh_lower::is_mesh(cx.input)
        {
            clip::check_program(cx)?;
        }
        if cx.input.stage == Stage::Pixel
            && cx
                .prog
                .ins
                .iter()
                .any(|i| i.enc == Enc::EXP && export(i).valid_mask)
        {
            let ptr = pixel_valid_var(cx);
            let valid = cx.b.emit(LOAD, cx.b.t_u32, &[ptr]);
            let valid = cx.b.to_bool(valid);
            let (discard, merge) = (cx.b.id(), cx.b.id());
            cx.b.selection_merge(merge);
            cx.b.cond_branch(valid, merge, discard);
            cx.b.label(discard);
            cx.b.emit_void(252, &[]); // OpKill terminates this branch
            cx.b.label(merge);
        }
        Ok(())
    }

    fn lower(&self, cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
        if crate::fetch::is_component(i) {
            return lower_retail_vertex_fetch(cx, i);
        }
        match i.enc {
            Enc::VINTRP => pixel_param(cx, idx, i),
            Enc::EXP if cx.input.stage == Stage::Pixel => pixel_export(cx, idx, i),
            // r66: fast-launch NGG mesh stage (derived compute-shaped input); the prim export is claimed by `ngg`
            Enc::EXP if crate::ngg::mesh_lower::is_mesh(cx.input) => crate::ngg::mesh_lower::export(cx, idx, export(i)),
            // NGG passthrough (Primitive) stages export POS/PARAM exactly like a vertex stage; their primitive
            // export is consumed by `ngg` before this handler (r34-a1)
            Enc::EXP
                if cx.input.stage == Stage::Vertex
                    || (cx.input.stage == Stage::Primitive && crate::ngg::is_ngg(cx.input)) =>
            {
                vertex_export(cx, idx, export(i))
            }
            Enc::EXP => {
                Err(cx.unsupported(idx, "stage-specific geometry/primitive export not proven"))
            }
            _ => Err(cx.unsupported(
                idx,
                "unresolved indirect fetch subroutine; need target, V# provenance and rate",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::StageKey;

    fn uint_export(first: u32, sources: u32, targets: u8) -> Result<(u32, usize)> {
        use crate::builder::{Builder, op};
        let code = [first, sources, 0xbf81_0000].map(u32::to_le_bytes).concat();
        let prog = crate::decode::decode_program_general(&code)?;
        let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        input.shader_registers.push((PS_COL_FORMAT, 0x77));
        let mut cx = Ctx::new(Builder::new(), &input, &prog, crate::api::WaveModel::Subgroup);
        cx.reflection_options.uint16_color_targets = targets;
        HANDLER.lower(&mut cx, 0, &prog.ins[0])?;
        let valid = pixel_valid_var(&mut cx);
        let scalar = cx.b.t_u32;
        let ptr = cx.b.ptr(OUTPUT, scalar);
        let mask = cx.b.ku(0xffff);
        let channels = [0, 1, 2, 3].map(|c| cx.b.ku(c));
        let mut written = 0;
        let mut updates = 0;
        let mut extracted = None;
        let mut component = None;
        let mut body = cx.b.body.as_slice();
        while !body.is_empty() {
            let (i, rest) = body.split_at((body[0] >> 16) as usize);
            match i[0] as u16 {
                op::BITWISE_AND if i[4] == mask => extracted = Some(i[2]),
                ACCESS_CHAIN if i[1] == ptr => {
                    component = Some((i[2], channels.iter().position(|&id| id == i[4]).unwrap()));
                }
                STORE if i[1] == valid => updates += 1,
                STORE if component.is_some_and(|(p, _)| p == i[1]) => {
                    assert_eq!(Some(i[2]), extracted.take());
                    written |= 1 << component.take().unwrap().1;
                }
                _ => {}
            }
            body = rest;
        }
        assert_eq!(cx.outputs.len(), usize::from(written != 0));
        Ok((written, updates))
    }

    #[test]
    fn raw_mrt1_uint32_preserves_the_vgpr_and_default_float_type() -> Result<()> {
        use crate::builder::{Builder, op};
        // PS6175 04AA0. Select a nonzero VGPR so an accidental v0 read fails.
        let code = [0xf800_0811, 5, 0xbf81_0000].map(u32::to_le_bytes).concat();
        let prog = crate::decode::decode_program_general(&code)?;
        let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &code);
        input.shader_registers.push((PS_COL_FORMAT, 0x17));
        for (u16_mask, u32_mask, unsigned) in [(0, 0, false), (0, 1, false), (0, 2, true), (1, 2, true)] {
            let mut cx = Ctx::new(Builder::new(), &input, &prog, crate::api::WaveModel::Subgroup);
            cx.reflection_options.uint16_color_targets = u16_mask;
            cx.reflection_options.uint32_color_targets = u32_mask;
            cx.v(5);
            let source = *cx.b.body.last().unwrap(); // address operand of OpLoad
            let start = cx.b.body.len();
            HANDLER.lower(&mut cx, 0, &prog.ins[0])?;
            assert_eq!(cx.outputs.len(), 1);
            assert_eq!(cx.outputs[0].location, 1);
            let scalar = if unsigned { cx.b.t_u32 } else { cx.b.t_f32 };
            let vector = cx.b.vec(scalar, 4);
            let output_ptr = cx.b.ptr(OUTPUT, vector);
            let component_ptr = cx.b.ptr(OUTPUT, scalar);
            let x = cx.b.ku(0);
            let mut types = cx.b.types.as_slice();
            let mut output = None;
            while !types.is_empty() {
                let (i, rest) = types.split_at((types[0] >> 16) as usize);
                if i[0] as u16 == op::VARIABLE && i[3] == OUTPUT {
                    assert_eq!(i[1], output_ptr);
                    assert!(output.replace(i[2]).is_none());
                }
                types = rest;
            }
            let output = output.expect("MRT1 output variable");
            let mut body = &cx.b.body[start..];
            let (mut raw, mut float, mut dst) = (None, None, None);
            let mut stores = 0;
            while !body.is_empty() {
                let (i, rest) = body.split_at((body[0] >> 16) as usize);
                match i[0] as u16 {
                    LOAD if i[3] == source && i[1] == cx.b.t_u32 => raw = Some(i[2]),
                    op::BITCAST if Some(i[3]) == raw && i[1] == cx.b.t_f32 => float = Some(i[2]),
                    ACCESS_CHAIN if i[3] == output => {
                        assert_eq!((i[1], i[4]), (component_ptr, x));
                        dst = Some(i[2]);
                    }
                    STORE if Some(i[1]) == dst => {
                        assert_eq!(Some(i[2]), if unsigned { raw } else { float });
                        stores += 1;
                    }
                    _ => {}
                }
                body = rest;
            }
            assert_eq!(stores, 1);
        }
        Ok(())
    }

    #[test]
    fn uint32_mrt_rejects_conflicting_packing() -> Result<()> {
        for (fmt, exp, u16_mask) in [
            (1, 0xf800_0811, 2), // same target requested as both widths
            (1, 0xf800_0813, 0), // XY
            (1, 0xf800_0812, 0), // Y only
            (2, 0xf800_0811, 0), // 32_GR
            (4, 0xf800_0c13, 0), // FP16
            (7, 0xf800_0c13, 2), // UINT16
        ] {
            let code = [exp, 0, 0xbf81_0000].map(u32::to_le_bytes).concat();
            let prog = crate::decode::decode_program_general(&code)?;
            let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &code);
            input.shader_registers.push((PS_COL_FORMAT, fmt << 4));
            let mut cx = Ctx::new(crate::builder::Builder::new(), &input, &prog, crate::api::WaveModel::Subgroup);
            cx.reflection_options.uint16_color_targets = u16_mask;
            cx.reflection_options.uint32_color_targets = 2;
            assert!(HANDLER.lower(&mut cx, 0, &prog.ins[0]).unwrap_err().to_string().contains("R32_UINT"));
            assert!(cx.outputs.is_empty());
        }
        Ok(())
    }

    #[test]
    fn uint16_mrt_writes_only_enabled_paired_channels_without_float_conversion() -> Result<()> {
        for mask in [3, 12, 15] {
            assert_eq!(uint_export(0xf800_1c00 | mask, 0x0302, 1)?, (mask, 1));
        }
        assert!(uint_export(0xf800_1c03, 0, 0).is_err());
        assert!(uint_export(0xf800_1c03, 0, 2).is_err());
        assert!(uint_export(0xf800_1803, 0, 1).is_err());
        assert!(uint_export(0xf800_1c05, 0, 1).is_err());
        Ok(())
    }

    #[test]
    fn empty_mrt0_done_keeps_vm_without_declaring_color() -> Result<()> {
        assert_eq!(uint_export(0xf800_1c00, 0, 1)?, (0, 1));
        assert!(uint_export(0xf800_1c00, 1, 1).is_err());
        for word in [0xf800_0c00, 0xf800_1400, 0xf800_1800, 0xf800_1c10] {
            assert!(uint_export(word, 0, 3).is_err());
        }
        Ok(())
    }

    #[test]
    fn front_facing_uses_the_baryc_encoding_and_hardware_vgpr_order() -> Result<()> {
        use crate::builder::{Builder, op};
        let code = 0xbf81_0000u32.to_le_bytes();
        let prog = crate::decode::decode_program_general(&code)?;
        for (ena, baryc, reg, front, back) in [
            (0x1b02, 0x0100_0000, 5, u32::MAX, 0),
            (0x1000, 0, 0, 0x3f80_0000, 0xbf80_0000),
            (0x3b02, 0x0100_0000, 5, u32::MAX, 0),
        ] {
            let mut input = StageInput::new(StageKey::default(), Stage::Pixel, &code);
            input.shader_registers.extend([(PS_INPUT_ENA, ena), (PS_INPUT_ADDR, ena)]);
            assert!(pixel_enable(&input).unwrap_err().to_string().contains("SPI_BARYC_CNTL"));
            input.shader_registers.push((SPI_BARYC_CNTL, baryc));
            let mut cx = Ctx::new(Builder::new(), &input, &prog, crate::api::WaveModel::Subgroup);
            pixel_entry(&mut cx)?;
            assert!(cx.inputs.iter().any(|s| s.builtin == Some("FrontFacing")));
            let var = cx.builtin_var(17, INPUT, cx.b.t_bool);
            let (front, back) = (cx.b.ku(front), cx.b.ku(back));
            let read = cx.v(reg);
            let mut body = cx.b.body.as_slice();
            let (mut cond, mut bits, mut dst) = (None, None, None);
            while !body.is_empty() {
                let (i, rest) = body.split_at((body[0] >> 16) as usize);
                match i[0] as u16 {
                    LOAD if i[3] == var && i[1] == cx.b.t_bool => cond = Some(i[2]),
                    op::SELECT if Some(i[3]) == cond && i[4..] == [front, back] => bits = Some(i[2]),
                    STORE if Some(i[2]) == bits => dst = Some(i[1]),
                    LOAD if i[2] == read => assert_eq!(dst, Some(i[3])),
                    _ => {}
                }
                body = rest;
            }
            assert!(dst.is_some());
            if ena & (1 << 13) != 0 {
                assert_eq!(ps_vgpr_base(ena, 13), 6);
                assert!(cx.inputs.iter().any(|s| s.builtin == Some("SampleId")));
            }
        }
        Ok(())
    }

    #[test]
    fn vintrp_pair_checks_real_flat_operands() {
        // P1/P2 v2, attr0.x, I=v0/J=v1. GLOBAL address = s[2:3]+v4,
        // unused VDATA = 0, actual destination = v4:v7.
        let check = |mem: [u32; 2]| {
            let code: Vec<_> = [0xc808_0000, mem[0], mem[1], 0xc809_0001, 0xbf81_0000u32]
                .into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            (interpolation_pair(&prog, 0, true), interpolation_pair(&prog, 2, false))
        };
        assert_eq!(check([0xdc38_8000, 0x0402_0004]), (true, true));
        assert_eq!(check([0xdc38_8000, 0x0202_0004]), (false, false)); // writes v2
        assert_eq!(check([0xdc38_8000, 0x0402_0002]), (false, false)); // reads v2
    }

    #[test]
    fn vintrp_pair_allows_half_interpolation_reading_j_but_not_overwriting_it() {
        // PS4814/4815 PCs 308, 320, 334. Both P2 phases read v1.
        let check = |half: u32| {
            let code: Vec<_> = [0xc870_1500, half, 0x041a_0287, 0xc871_1501, 0xbf81_0000]
                .into_iter().flat_map(u32::to_le_bytes).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            (interpolation_pair(&prog, 0, true), interpolation_pair(&prog, 2, false))
        };
        assert_eq!(check(0xd75a_001f), (true, true)); // writes a half of v31
        assert_eq!(check(0xd75a_0001), (false, false)); // writes a half of J
        assert_eq!(check(0xd75a_001c), (false, false)); // writes a half of P1's v28
    }

    #[test]
    fn vintrp_pair_cannot_cross_parameter_base_change_or_read_accumulator() {
        let check = |words: &[u32]| {
            let code: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let prog = crate::decode::decode_program_general(&code).unwrap();
            interpolation_pair(&prog, 0, true)
        };
        assert!(!check(&[0xc808_0000, 0xbefc_0304, 0xc809_0001, 0xbf81_0000])); // m0 write
        assert!(!check(&[0xc808_0000, 0xc810_0002, 0xc809_0001, 0xbf81_0000])); // reads v2
        assert!(!check(&[0xc804_0000, 0xc805_0001, 0xbf81_0000])); // P1 clobbers J
        assert!(!check(&[0xc808_0000, 0x7e02_0280, 0xc809_0001, 0xbf81_0000])); // writes J
        assert!(!check(&[0xc808_0000, 0xbefe_0480, 0xc809_0001, 0xbf81_0000])); // writes EXEC
        // The later branch can run P2 without executing P1.
        assert!(!check(&[0xc808_0000, 0xc809_0001, 0xbf85_fffe, 0xbf81_0000]));
    }

    #[test]
    fn f16_param_requires_exact_flags_and_a_free_high_location() -> Result<()> {
        let mut input = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        input.outputs = vec![0x300404];
        let (lo, hi) = f16_slots(&input, 4, |_| None)?.unwrap();
        assert_eq!((lo.location, hi.unwrap().location), (4, 12));
        input.outputs.push(0x050c);
        assert!(f16_slots(&input, 4, |_| None).is_err());
        for word in [0x200404, 0x310404] {
            input.outputs = vec![word];
            assert!(f16_slots(&input, 4, |_| None)?.is_none());
            assert!(param_slot(&input, 4).is_err());
        }
        Ok(())
    }

    #[test]
    fn low_only_f16_param_leaves_the_other_location_free() -> Result<()> {
        let mut input = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        input.outputs = vec![0, 0x100808];
        let (lo, hi) = f16_slots(&input, 8, |_| panic!("unexpected high remap"))?.unwrap();
        assert_eq!(lo.location, 8);
        assert!(hi.is_none());
        input.outputs.push(0x0908);
        assert!(f16_slots(&input, 8, |_| None).is_err());
        input.outputs = vec![0x100808, 0x100809];
        assert!(f16_slots(&input, 8, |_| None)?.is_none());
        assert!(param_slot(&input, 8).is_err());
        Ok(())
    }

    #[test]
    fn export_fields_and_semantic_mapping_are_separate() {
        let i = Inst {
            pc: 0,
            enc: Enc::EXP,
            op: 0,
            name: "exp",
            w: [
                0xf8000000 | (5 << 4) | 15 | (1 << 10) | (1 << 12),
                0x05040302,
                0,
                0,
                0,
            ],
            nw: 2,
        };
        let exp = export(&i);
        assert_eq!((exp.target, exp.mask, exp.src), (5, 15, [2, 3, 4, 5]));
        assert!(exp.compressed && exp.valid_mask);
        let mut input = StageInput::new(StageKey::default(), Stage::Vertex, &[]);
        input.outputs.push(0x0207);
        assert_eq!(param_slot(&input, 2).unwrap().location, 7);
        assert!(param_slot(&input, 7).is_err());
    }
}

/// Dev probe (r42-h4): the static PS-input obligations of `prog` without lowering: one line per VINTRP phase
/// (is its P1/P2 partner fold-provable) and one for the ancillary VGPR check of `ena` (the SPI_PS_INPUT_ENA value).
pub fn pixel_static_probe(prog: &Program, ena: u32) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, i) in prog.ins.iter().enumerate() {
        if i.enc == Enc::VINTRP && matches!(i.name, "v_interp_p1_f32" | "v_interp_p2_f32") {
            let p = param(i);
            out.push(format!(
                "{:#x} {} dst=v{} attr{}.{} src=v{} pair={}",
                i.pc,
                i.name,
                p.dst,
                p.attr,
                p.channel,
                p.src,
                interpolation_pair(prog, idx, i.name == "v_interp_p1_f32")
            ));
        }
    }
    if ena >> 13 & 1 == 1 {
        let reg = ps_vgpr_base(ena, 13);
        out.push(format!("ancillary v{reg}: {:?}", ancillary_samples_only(prog, reg).map_err(|e| e.to_string())));
    }
    out
}
