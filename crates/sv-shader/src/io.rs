//! Stage entry/exit ABI and checked IO lowering. Console register words are
//! interpreted at this boundary, never exposed as SPIR-V locations wholesale.
use crate::api::{IoSlot, ResourcePath, Stage, StageInput, VertexInput};
use crate::ctx::Ctx;
use crate::decode::{Enc, Inst, Program};
use crate::handlers::InstLower;
use crate::sem::{self, Be};
use anyhow::{Result, bail, ensure};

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
struct Export {
    target: u32,
    mask: u32,
    compressed: bool,
    valid_mask: bool,
    src: [u32; 4],
}

fn export(i: &Inst) -> Export {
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

fn param_slot(input: &StageInput, target: u32) -> Result<IoSlot> {
    let mut matching = input.outputs.iter().filter(|w| (*w >> 8) & 255 == target);
    let word = *matching
        .next()
        .ok_or_else(|| anyhow::anyhow!("no FXDB semantic for PARAM{target}"))?;
    ensure!(
        matching.next().is_none() && word >> 16 == 0,
        "ambiguous or flagged PARAM{target} semantic"
    );
    Ok(slot(location(word), 4, None))
}

pub(crate) fn pixel_enable(input: &StageInput) -> Result<u32> {
    let ena = input
        .register(PS_INPUT_ENA)
        .ok_or_else(|| anyhow::anyhow!("missing FXDB context SPI_PS_INPUT_ENA"))?;
    let addr = input
        .register(PS_INPUT_ADDR)
        .ok_or_else(|| anyhow::anyhow!("missing FXDB context SPI_PS_INPUT_ADDR"))?;
    ensure!(
        ena == addr && ena & !0x2f7f == 0,
        "unsupported PS input VGPR address/enable layout {addr:#x}/{ena:#x}"
    );
    Ok(ena)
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

/// The two hardware FMA phases fold to one SPIR-V Input load only if the intermediate (`p.dst` between P1 and P2)
/// is unobservable and both phases see the same EXEC. Walk from the phase toward its partner across the straight-line
/// code between them: every skipped instruction must be modelled by `regs`, must neither read nor write `p.dst`, and
/// must not write EXEC. Independent VINTRPs (other dst) and unrelated ALU/memory work interleave freely, as the
/// Scaleform shaders do. Any branch landing between the phases is refused.
fn interpolation_pair(prog: &Program, idx: usize, p1: bool) -> bool {
    use crate::regs;
    let p = param(&prog.ins[idx]);
    let same = |q: Param| p.dst == q.dst && p.channel == q.channel && p.attr == q.attr;
    let partner = if p1 { "v_interp_p2_f32" } else { "v_interp_p1_f32" };
    let order: Vec<usize> = if p1 {
        (idx + 1..prog.ins.len()).collect()
    } else {
        (0..idx).rev().collect()
    };
    let mut found = None;
    for j in order {
        let i = &prog.ins[j];
        if i.enc == Enc::VINTRP {
            let q = param(i);
            if i.name == partner && same(q) {
                found = Some(j);
                break;
            }
            // VINTRP reads its destination in P2 and writes it in both phases.
            if q.dst == p.dst {
                return false;
            }
            continue;
        }
        let Some(a) = regs::access(i) else { return false };
        if a.reads_v(p.dst) || a.writes_v(p.dst) || a.writes_s(126) || a.writes_s(127) {
            return false;
        }
        if i.enc == Enc::SOPP && (i.name == "s_endpgm" || i.name == "s_branch" || i.name.starts_with("s_cbranch")) {
            return false;
        }
    }
    let Some(j) = found else { return false };
    let (a, b) = if p1 { (idx, j) } else { (j, idx) };
    let begin = prog.ins[a].pc;
    let end = prog.ins[b].pc;
    !prog.ins.iter().any(|i| {
        i.enc == Enc::SOPP
            && (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
            && (begin < i.branch_target() && i.branch_target() <= end)
    })
}

fn pixel_param(cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
    if i.name == "v_interp_mov_f32" {
        return crate::ps_flat::lower_mov(cx, idx, i);
    }
    let p1 = i.name == "v_interp_p1_f32";
    let p = param(i);
    let ena = pixel_enable(cx.input).map_err(|e| cx.unsupported(idx, e.to_string()))?;
    if cx.inputs.iter().any(|s| s.flat && s.builtin.is_none() && cx.input.inputs.get(p.attr).is_some_and(|w| location(*w) == s.location)) {
        return Err(cx.unsupported(idx, "attribute is read both flat (P0) and interpolated"));
    }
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
    if !p1 {
        let ty = cx.b.vec(cx.b.t_f32, 4);
        let ptr = location_var(cx, INPUT, slot(location(word), 4, None), ty);
        let vec = cx.b.emit(LOAD, ty, &[ptr]);
        let val = cx.b.emit(EXTRACT, cx.b.t_f32, &[vec, p.channel]);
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

fn pixel_export(cx: &mut Ctx, idx: usize, e: Export) -> Result<()> {
    if e.valid_mask {
        let ptr = pixel_valid_var(cx);
        let active = cx.lane_active();
        let active = cx.b.bool_u(active);
        cx.b.emit_void(STORE, &[ptr, active]);
    }
    if e.target == 9 && e.mask == 0 {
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
    // Native float attachments accept raw f32 exports or the shader's own
    // packed half bits. Integer and normalized packed exports are distinct.
    if (e.compressed && (fmt != 4 || !matches!(e.mask, 0x3 | 0xc | 0xf))) || (!e.compressed && !matches!(fmt, 1..=3 | 9))
    {
        return Err(cx.unsupported(
            idx,
            format!("MRT{}/format {fmt}/mask {:#x} packing", e.target, e.mask),
        ));
    }
    output_vec(cx, e, slot(e.target, 4, None), None)
}

fn output_vec(cx: &mut Ctx, e: Export, slot: IoSlot, builtin: Option<u32>) -> Result<()> {
    let f = cx.b.t_f32;
    let vec = cx.b.vec(f, 4);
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
            let bits = if e.compressed {
                let mut packed = cx.v(e.src[c / 2]);
                if c % 2 != 0 {
                    let half = cx.b.k(16);
                    packed = cx.b.shr(packed, half);
                }
                sem::f16_to_f32(&mut cx.b, packed)
            } else {
                cx.v(e.src[c])
            };
            let v = cx.b.tf(bits);
            let idx = cx.b.ku(c as u32);
            let pty = cx.b.ptr(OUTPUT, f);
            let ptr = cx.b.emit(ACCESS_CHAIN, pty, &[var, idx]);
            cx.b.emit_void(STORE, &[ptr, v]);
        }
        Ok(())
    })
}

fn vertex_export(cx: &mut Ctx, idx: usize, e: Export) -> Result<()> {
    match e.target {
        12 if !e.compressed && e.mask == 15 => {
            output_vec(cx, e, slot(0, 4, Some("Position")), Some(0))
        }
        32..=63 if !e.compressed && e.mask != 0 => {
            let s = param_slot(cx.input, e.target - 32)
                .map_err(|e| cx.unsupported(idx, e.to_string()))?;
            output_vec(cx, e, s, None)
        }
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
    let inline = |raw: u32| (128..=192).contains(&raw).then(|| raw - 128);
    for i in &prog.ins {
        let a = crate::regs::access(i)
            .ok_or_else(|| anyhow::anyhow!("register model does not know {} at {:#x}", i.name, i.pc))?;
        if !a.reads_v(reg) {
            continue;
        }
        let ok = i.enc == Enc::VOP3
            && i.name == "v_bfe_u32"
            && i.vop3_src_raw(0) == 256 + reg
            && matches!(
                (inline(i.vop3_src_raw(1)), inline(i.vop3_src_raw(2))),
                (Some(o), Some(n)) if n != 0 && o >= 8 && o + n <= 12
            );
        ensure!(
            ok,
            "PS ancillary VGPR v{reg} is read by {} at {:#x} outside a constant v_bfe_u32 of SampleId bits [11:8]",
            i.name,
            i.pc
        );
    }
    Ok(())
}

fn pixel_entry(cx: &mut Ctx) -> Result<()> {
    let ena = pixel_enable(cx.input)?;
    let pos = (ena >> 8) & 15;
    let ancillary = ena >> 13 & 1 == 1;
    if pos == 0 && !ancillary {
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
    if ancillary {
        let reg = ps_vgpr_base(ena, 13);
        ancillary_samples_only(cx.prog, reg)?;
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
            Enc::EXP if cx.input.stage == Stage::Pixel => pixel_export(cx, idx, export(i)),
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
