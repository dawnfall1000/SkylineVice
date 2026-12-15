//! MV-08 tiled portal draws (062F92EC..062FB4BF, contract AQ).
//!
//! Per selected portal record, in stock order:
//! 1. 062FB028..0A8 computes four float4 rows from the record and 062FB0A8 calls
//!    06557440, which stores them at `RetailFrameCameraProjectionConstants`
//!    (`0C032590`, five rows of 0x154 bytes) `+0xD0..0x110` and marks the frame-row
//!    dirty masks (`0C036A00/14/28`). These are title CPU effects other consumers read;
//!    [`publish`] replays them exactly.
//! 2. 062FB0F0 rechecks `+0x9F == 1`; only then the stream and draw follow.
//! 3. The draw at 062FB4BA consumes the patched row as `A96F368C` (Table A slot 285).
//!    The native draw uploads a snapshot of the selected row taken after the patch.
//! 4. `RendererDrawAuto(ctx, 60, first)`: one instance, triangle list, 16-byte stride.
use super::{
    interface::{FrameIdentity, SelectedPass},
    record::SelectedPipeline,
    stage_transform,
};
use crate::native_geometry::title_mem::{TitleMemory, tls};
use crate::startup_deferred_tiled_vk::{Binding, PreparedTiledBindings, ProxyRaster, Resource, StageBindings};
use crate::startup_reader_chokes::{self as chokes, ImageRole, NativeBinding, Recording};
use crate::startup_reader_draws::BufferSlice;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::resource_access::{AccessState, Want};

/// `RetailFrameCameraProjectionConstants`: five CPU rows.
pub(super) const ROWS: u32 = 0x0C03_2590;
pub(super) const ROW_BYTES: usize = 0x154;
pub(super) const ROW_COUNT: usize = 5;
/// 06557440 writes only `[row+0xD0, row+0x110)`.
pub(super) const PATCH: usize = 0xD0;
/// `RetailFrameDirtyPhaseMasks`: three banks of five dwords (`0C036A00/14/28`).
pub(super) const MASKS: u32 = 0x0C03_6A00;
const MASK_BANK: usize = 0x14;
/// `dword_09C7A330` (retail 4), broadcast into the first twelve mask dwords.
pub(super) const MASK_VALUE: u32 = 0x09C7_A330;
/// Constant loads of 062FAD5A..062FB08F.
const SIGN: u32 = 0x09C7_BE20;
const ONE: u32 = 0x09C7_A2DC;
const NEG_ONE: u32 = 0x09C7_B0AC;
const HALF: u32 = 0x09C7_B784;
const EPSILON: u32 = 0x09C7_B790;
/// `u32[portal+0x94]` value that keeps the sign of `half.x` (062FB028).
const KEEP_SIGN: u32 = 0xFFFC_FFFF;
/// `ctx+0x12218 = 8` at 062F92AA (dirty bit 25): the portal stencil reference.
const STENCIL_REFERENCE: u32 = 8;
/// `ReserveRetailTransientVertexStream(ctx, 60, 16, ..)` at 062FB1F6.
pub(super) const VERTICES: u32 = 60;
const STRIDE: u32 = 16;
/// `DeferredTiledPixelRenderConfigurations[0]` (062F91C2).
const RECIPE: usize = 0x0B3E_FC60;
/// Colour slot 0 and the read-only depth (062F9151/062F917D).
const COLOR_CELL: u32 = 0x0C04_2D10;
const DEPTH_CELL: u32 = 0x0D66_63E0;
/// `*(*([0BF1A428]+8)+0x28)`: the sampled depth record of `4CE94B63` (0C0369D0).
const SAMPLED_DEPTH_CELL: u32 = 0x0BF1_A428;

/// Image constants of the transform, read from the title (bit patterns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TransformConstants {
    pub sign: u32,
    pub one: f32,
    pub neg_one: f32,
    pub half: f32,
    pub epsilon: f32,
}

impl TransformConstants {
    pub(super) fn read(m: &dyn TitleMemory) -> Result<Self> {
        let f = |va| m.f32_at(m.global(va));
        Ok(Self {
            sign: m.u32_at(m.global(SIGN))?,
            one: f(ONE)?,
            neg_one: f(NEG_ONE)?,
            half: f(HALF)?,
            epsilon: f(EPSILON)?,
        })
    }
}

/// `vrcpps` on the host CPU, the same instruction the stock body executes.
#[cfg(target_arch = "x86_64")]
fn rcpps(d: f32) -> f32 {
    use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ps, _mm_set1_ps};
    // SAFETY: SSE is part of the x86_64 baseline.
    unsafe { _mm_cvtss_f32(_mm_rcp_ps(_mm_set1_ps(d))) }
}

/// 062FB046..04F: `r = vrcpps(d)`, `e = vfmsub213ps(d, r, one) = r*d - one`,
/// `r' = vfnmadd132ps(e, r, r) = -(e*r) + r`. Both FMAs are single-rounded.
#[cfg(target_arch = "x86_64")]
pub(super) fn refined_reciprocal(d: f32, one: f32) -> f32 {
    let r = rcpps(d);
    let e = r.mul_add(d, -one);
    (-e).mul_add(r, r)
}

/// `vmaxps a, b`: `a > b ? a : b` (the second operand when unordered).
fn maxps(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}
/// `vminss a, b`: `a < b ? a : b`.
fn minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// 062FADF8..AE26: `one / max(min(|a|, |b|), epsilon)` in SIMD operand order,
/// with `|x| = maxps(x ^ sign, x)` over the qword at `+0xA4`.
pub(super) fn inv_min(a: f32, b: f32, k: &TransformConstants) -> f32 {
    let neg = |x: f32| f32::from_bits(x.to_bits() ^ k.sign);
    let (a, b) = (maxps(neg(a), a), maxps(neg(b), b));
    let floor = maxps(minss(a, b), k.epsilon);
    k.one / floor
}

/// The record fields the transform reads (`+0x40/50/60` axes, `+0x70` half,
/// `+0x94` sign key, `+0xA4/A8` extents).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PortalRecord {
    pub axes: [[f32; 4]; 3],
    pub half: [f32; 4],
    pub sign_key: u32,
    pub extents: [f32; 2],
}

impl PortalRecord {
    pub(super) fn read(m: &dyn TitleMemory, base: usize) -> Result<Self> {
        let row = |at: usize| -> Result<[f32; 4]> {
            let mut v = [0.; 4];
            for (lane, value) in v.iter_mut().enumerate() {
                *value = m.f32_at(base + at + 4 * lane)?;
            }
            Ok(v)
        };
        Ok(Self {
            axes: [row(0x40)?, row(0x50)?, row(0x60)?],
            half: row(0x70)?,
            sign_key: m.u32_at(base + 0x94)?,
            extents: [m.f32_at(base + 0xa4)?, m.f32_at(base + 0xa8)?],
        })
    }
}

/// The four float4 arguments of 06557440 (xmm0..xmm3), bit-exact.
#[cfg(target_arch = "x86_64")]
pub(super) fn transform(r: &PortalRecord, k: &TransformConstants) -> [[f32; 4]; 4] {
    let mut rows = [[0.; 4]; 4];
    for (axis, out) in rows.iter_mut().take(3).enumerate() {
        let mut d = r.half[axis];
        // 062FB028..039: only the x row flips its denominator.
        if axis == 0 && r.sign_key != KEEP_SIGN {
            d = f32::from_bits(d.to_bits() ^ k.sign);
        }
        let s = refined_reciprocal(d, k.one);
        // vmulps dst, reciprocal, axis: all four lanes, including the record's fourth.
        *out = std::array::from_fn(|lane| s * r.axes[axis][lane]);
    }
    let inv = inv_min(r.extents[0], r.extents[1], k);
    // 062FB08F..0A4: unpcklps([-1, inv, ..], [0.5, inv, ..]).
    rows[3] = [k.neg_one, k.half, inv, inv];
    rows
}

/// Context invalidation for one vector: non-null `[fs:0]-0x28` / `-0x3F0` get bit 40 at `+0x20`.
fn invalidate(m: &mut dyn TitleMemory, tls_base: usize) -> Result<()> {
    for cell in [tls::CTX, tls::COMPANION] {
        let ctx = m.u64_at(tls_base - cell)? as usize;
        if ctx != 0 {
            m.or_u64(ctx + 0x20, 1 << 40)?;
        }
    }
    Ok(())
}

/// The mask update of one vector publication (selector re-read as stock does).
fn mark(m: &mut dyn TitleMemory, tls_base: usize, broadcast: u32) -> Result<()> {
    let masks = m.global(MASKS);
    if m.u8_at(tls_base - tls::STACK)? == 1 {
        for bank in 0..3 {
            let lane = usize::from(m.u8_at(tls_base - tls::LANE)?);
            let row = usize::from(m.u8_at(tls_base - tls::STACK)?) + lane;
            m.or_u8(masks + bank * MASK_BANK + 4 * row, 4)?;
        }
    } else {
        // vorps ymm/xmm with the broadcast dword, then the immediate tails.
        for i in 0..12 {
            m.or_u32(masks + 4 * i, broadcast)?;
        }
        m.or_u64(masks + 0x30, 0x4_0000_0004)?;
        m.or_u8(masks + 0x38, 4)?;
    }
    Ok(())
}

/// 06557440's title-visible stores for the four vectors, in stock order.
pub(super) fn publish(
    m: &mut dyn TitleMemory,
    tls_base: usize,
    rows: &[[f32; 4]; 4],
    broadcast: u32,
) -> Result<()> {
    let base = m.global(ROWS);
    for (v, row) in rows.iter().enumerate() {
        let offset = PATCH + 16 * v;
        let mut bytes = [0u8; 16];
        for (lane, value) in row.iter().enumerate() {
            bytes[4 * lane..4 * lane + 4].copy_from_slice(&value.to_bits().to_le_bytes());
        }
        if m.u8_at(tls_base - tls::STACK)? == 0 {
            // Selector 0 broadcasts the vector to all five rows.
            for index in 0..ROW_COUNT {
                invalidate(m, tls_base)?;
                mark(m, tls_base, broadcast)?;
                m.write(base + index * ROW_BYTES + offset, &bytes)?;
            }
        } else {
            invalidate(m, tls_base)?;
            mark(m, tls_base, broadcast)?;
            for (lane, value) in row.iter().enumerate() {
                let index = usize::from(m.u8_at(tls_base - tls::LANE)?)
                    + usize::from(m.u8_at(tls_base - tls::STACK)?);
                m.put_u32(base + index * ROW_BYTES + offset + 4 * lane, value.to_bits())?;
            }
        }
    }
    Ok(())
}

/// The A285 row the draw consumes, after the patch (semantic `0C036A9C`, lane + stack).
pub(super) fn row_snapshot(m: &dyn TitleMemory, tls_base: usize) -> Result<Vec<u8>> {
    use crate::startup_reader_draws::{SlotKey, SlotView, Table};
    let key = SlotKey { stage: 1, table: Table::A, slot: 285, dword: 0 };
    match crate::native_geometry::mesh_route::mesh_frame_row::resolve(m, tls_base, key)? {
        Some(SlotView::Cpu { ptr, len }) => {
            ensure!(len == ROW_BYTES, "A285 row is {len:#x} bytes, not {ROW_BYTES:#x}");
            let mut bytes = vec![0; len];
            m.read(ptr, &mut bytes)?;
            Ok(bytes)
        }
        other => bail!(
            "A96F368C: semantic [0C036A9C] does not publish Table A slot 285 ({other:?})"
        ),
    }
}

/// Native attachments and the sampled depth of the portal pass.
pub(super) struct PortalTargets {
    /// `None` when `[0C042D10]` is null: stock selects zero colour slots.
    pub color: Option<NativeBinding>,
    pub depth: NativeBinding,
    pub sampled: NativeBinding,
}

fn is_depth(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::D16_UNORM
            | vk::Format::X8_D24_UNORM_PACK32
            | vk::Format::D32_SFLOAT
            | vk::Format::D16_UNORM_S8_UINT
            | vk::Format::D24_UNORM_S8_UINT
            | vk::Format::D32_SFLOAT_S8_UINT
    )
}

fn has_stencil(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT
    )
}

/// Resolve every target; every missing one is reported in `missing`.
pub(super) fn targets(m: &dyn TitleMemory, image: usize, missing: &mut Vec<String>) -> Option<PortalTargets> {
    use sv_prim::startup_prim_keyedtarget as keyed;
    let attachment = |va: u32, depth: bool, missing: &mut Vec<String>| -> Option<NativeBinding> {
        let name = if depth { "depth11" } else { "colour0" };
        let result = (|| -> Result<NativeBinding> {
            let wrapper = m.global_ptr(va)?;
            ensure!(wrapper != 0, "[{va:08X}] is null");
            let binding = match chokes::resolve_attachment(image, wrapper) {
                Some(b) => b,
                None => {
                    let backing = m.u64_at(wrapper + 8)? as usize;
                    let keyed = if depth {
                        keyed::depth_attachment(image, backing, wrapper)?
                    } else {
                        keyed::color_attachment(image, backing, wrapper)?
                    };
                    keyed.with_context(|| {
                        format!("[{va:08X}] {wrapper:#x} backing {backing:#x} has no native attachment")
                    })?
                }
            };
            let NativeBinding::Image { role, format, usage, .. } = &binding else {
                bail!("[{va:08X}] resolved to a buffer")
            };
            let (want, flag) = if depth {
                (ImageRole::Depth, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            } else {
                (ImageRole::Color, vk::ImageUsageFlags::COLOR_ATTACHMENT)
            };
            ensure!(
                *role == want && is_depth(*format) == depth && usage.contains(flag),
                "[{va:08X}] is {binding:?} usage {usage:?}, not a {name} attachment"
            );
            Ok(binding)
        })();
        result.map_err(|e| missing.push(format!("{name}: {e:#}"))).ok()
    };
    let color = match m.global_ptr(COLOR_CELL) {
        Ok(0) => Some(None),
        Ok(_) => attachment(COLOR_CELL, false, missing).map(Some),
        Err(e) => {
            missing.push(format!("colour0 [{COLOR_CELL:08X}] unreadable: {e:#}"));
            None
        }
    };
    let depth = attachment(DEPTH_CELL, true, missing);
    let sampled = (|| -> Result<NativeBinding> {
        let wrapper = m.global_ptr(SAMPLED_DEPTH_CELL)?;
        ensure!(wrapper != 0, "[{SAMPLED_DEPTH_CELL:08X}] is null");
        let backing = m.u64_at(wrapper + 8)? as usize;
        ensure!(backing != 0, "wrapper {wrapper:#x} has no backing");
        let record = m.u64_at(backing + 0x28)? as usize;
        ensure!(record != 0, "backing {backing:#x} has no sampled record");
        let binding = match chokes::resolve_binding(image, record)? {
            Some(b) => b,
            None => keyed::sampled_wrapper(image, backing, wrapper, record)?
                .with_context(|| format!("record {record:#x} backing {backing:#x}: no native sampled view"))?,
        };
        let NativeBinding::Image { range, usage, format, .. } = &binding else {
            bail!("sampled depth record {record:#x} is a buffer")
        };
        ensure!(
            range.aspect_mask == vk::ImageAspectFlags::DEPTH
                && is_depth(*format)
                && usage.contains(vk::ImageUsageFlags::SAMPLED),
            "sampled depth {binding:?} is not a depth-aspect sampled view"
        );
        Ok(binding)
    })()
    .map_err(|e| missing.push(format!("4CE94B63 sampled depth: {e:#}")))
    .ok();
    Some(PortalTargets { color: color?, depth: depth?, sampled: sampled? })
}

/// Fixed state of recipe slot 0 (`0B3EFACE` DS, `0B3EFAD0` raster, `0B3EFAD2` blend).
pub(super) struct PortalState {
    pub depth: vk::PipelineDepthStencilStateCreateInfo<'static>,
    pub raster: vk::PipelineRasterizationStateCreateInfo<'static>,
    pub blend: vk::PipelineColorBlendAttachmentState,
}

pub(super) fn decode_state(ds: &[u8; 24], raster: &[u8; 16], blend: &[u8; 68]) -> Result<PortalState> {
    use sv_prim::startup_state_registry::{ColorBlendState, DepthStencilState, RasterState};
    let d = DepthStencilState::from_key(ds)?;
    ensure!(!d.depth_write && d.front.write_mask == 0 && (!d.two_sided || d.back.write_mask == 0),
        "portal depth/stencil key {ds:x?} writes the read-only depth");
    let r = RasterState::from_key(raster)?;
    ensure!(
        !r.conservative && !r.overestimate && !r.bias_enabled() && r.opaque_flags == 0,
        "unsupported portal raster key {raster:x?}"
    );
    let b = ColorBlendState::from_key(blend)?;
    ensure!(!b.dual_source, "portal blend key {blend:x?} is dual source");
    let mut depth = d.to_vk()?;
    depth.front.reference = STENCIL_REFERENCE;
    depth.back.reference = STENCIL_REFERENCE;
    Ok(PortalState { depth, raster: r.to_vk(), blend: b.attachment(0) })
}

/// The mounted pass `TiledPixelTechnique` variation 8 (VS161 / PS345).
pub(super) fn selection(db: &crate::startup_effect_readiness::EffectReadiness, selector: u16) -> Result<SelectedPass> {
    use crate::startup_effect_readiness::PassStages;
    let pass = db
        .effect("deferred_tiled")
        .context("deferred_tiled is not mounted")?
        .pass(usize::from(selector), 8)
        .context("missing deferred_tiled portal variation 8")?;
    let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else {
        bail!("incomplete deferred_tiled portal linkage")
    };
    let selected = SelectedPass {
        effect: "deferred_tiled".into(),
        mounted_publication: db as *const _ as u64,
        selector,
        variation: 8,
        stages: vec![stage_transform::checked_stage(db, *vertex)?, stage_transform::checked_stage(db, *pixel)?],
    };
    ensure!(
        selected.stages.iter().map(|s| (s.family, s.ordinal)).eq([(0, 161), (1, 345)]),
        "portal stage identities changed: {:?}",
        selected.stages
    );
    stage_transform::checked_pass(db, &selected)?;
    Ok(selected)
}

/// Pipeline identity: mounted pass, attachment formats and bound-view signature.
type PortalKey = (u64, u16, vk::Format, vk::Format, crate::startup_sv_pixel_binding::binder::CompSignature);
static PORTAL_PIPELINES: std::sync::Mutex<Option<std::collections::HashMap<PortalKey, Arc<SelectedPipeline>>>> =
    std::sync::Mutex::new(None);

/// The attachment/blend declaration of the portal pipeline: one colour slot or none.
pub(super) fn attachment_formats(
    color: Option<vk::Format>,
    blend: vk::PipelineColorBlendAttachmentState,
) -> (Vec<vk::Format>, Vec<vk::PipelineColorBlendAttachmentState>) {
    match color {
        Some(format) => (vec![format], vec![blend]),
        None => (vec![], vec![]),
    }
}

pub(super) fn pipeline(
    image: usize,
    db: &crate::startup_effect_readiness::EffectReadiness,
    color: Option<vk::Format>,
    depth_format: vk::Format,
    comps: crate::startup_sv_pixel_binding::binder::CompSignature,
) -> Result<Arc<SelectedPipeline>> {
    use crate::startup_deferred_cpu_recipes::FixedDescriptor;
    let recipe = crate::startup_deferred_tiled_cpu::tiled_recipe(image, RECIPE)?
        .context("missing mounted portal recipe 0B3EFC60")?;
    let fixed = &recipe.startup.fixed;
    ensure!(
        recipe.variation == 8
            && recipe.state.depth_stencil == fixed[3].id
            && recipe.state.rasterizer == fixed[4].id as u8
            && recipe.state.blend == fixed[5].id,
        "portal recipe selection changed"
    );
    let selector = u16::from(recipe.selector);
    let key = (db as *const _ as u64, selector, color.unwrap_or(vk::Format::UNDEFINED), depth_format, comps);
    if let Some(p) = PORTAL_PIPELINES
        .lock()
        .map_err(|_| anyhow::anyhow!("portal pipeline cache poisoned"))?
        .get_or_insert_with(Default::default)
        .get(&key)
        .cloned()
    {
        return Ok(p);
    }
    let (FixedDescriptor::DepthStencil(ds), FixedDescriptor::Rasterizer(rs), FixedDescriptor::Blend(bs)) =
        (&fixed[3].descriptor, &fixed[4].descriptor, &fixed[5].descriptor)
    else {
        bail!("portal fixed keys have the wrong classes")
    };
    let state = decode_state(ds, rs, bs)?;
    let selected = Arc::new(selection(db, selector)?);
    let hints = super::light_live::proxy_hints(&key.4)?;
    // The vertex declaration covers the lowered VS161 input (XYZ binary32 at offset 0).
    let features = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("portal renderer is absent")?
        .enabled_shader_features;
    let lowered = stage_transform::lower_selected_variant(db, &selected, &hints, features, false, false)?;
    let inputs: Vec<_> = lowered[0].inputs.iter().filter(|i| i.builtin.is_none()).collect();
    let [input] = inputs.as_slice() else {
        bail!("VS161 declares {} vertex inputs, stock streams one position", inputs.len())
    };
    let bindings = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: STRIDE,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    let attributes = [vk::VertexInputAttributeDescription {
        location: input.location,
        binding: 0,
        format: vk::Format::R32G32B32_SFLOAT,
        offset: 0,
    }];
    let (formats, blend) = attachment_formats(color, state.blend);
    let raster = ProxyRaster {
        formats: &formats,
        depth_format,
        stencil_format: if has_stencil(depth_format) { depth_format } else { vk::Format::UNDEFINED },
        vertex_bindings: &bindings,
        vertex_attributes: &attributes,
        overestimate: false,
        raster: state.raster,
        depth: state.depth,
        blend: &blend,
        sample_mask: u32::MAX,
    };
    let built = SelectedPipeline::build(db, selected, &hints, &Default::default(), Some(&raster), false)?;
    let mut cache = PORTAL_PIPELINES
        .lock()
        .map_err(|_| anyhow::anyhow!("portal pipeline cache poisoned"))?;
    Ok(cache.get_or_insert_with(Default::default).entry(key).or_insert(built).clone())
}

/// Frame-local buffer inputs of the four portal paths.
pub(super) struct PortalBuffers {
    /// `314B8C17` A286 projection row.
    pub projection: BufferSlice,
    /// `07487391` camera P block.
    pub camera: BufferSlice,
}

/// The descriptor source a reflected portal path names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PortalSource {
    /// PS `USER[0]+0x100`, `4CE94B63`.
    SampledDepth,
    /// PS `USER[2]+0x10`, `314B8C17`.
    Projection,
    /// VS+PS `USER[2][0x20]+0`, `07487391`.
    Camera,
    /// PS `USER[2]+0`, `A96F368C`.
    Row285,
}

pub(super) fn source(path: &sv_shader::ResourcePath) -> Option<PortalSource> {
    if path.dynamic {
        return None;
    }
    Some(match (path.user_sgpr, path.chain.as_slice(), path.byte) {
        (0, [], 0x100) => PortalSource::SampledDepth,
        (2, [], 0x10) => PortalSource::Projection,
        (2, [(0x20, false)], 0) => PortalSource::Camera,
        (2, [], 0) => PortalSource::Row285,
        _ => return None,
    })
}

/// Resolve both stages' bindings; every unresolved descriptor or scalar is reported.
pub(super) fn bindings(
    pipeline: &SelectedPipeline,
    targets: &PortalTargets,
    buffers: &PortalBuffers,
    row: &BufferSlice,
    failures: &mut Vec<String>,
) -> Vec<(Vec<Binding>, Vec<u32>)> {
    let sampled_layout = sampled_layout(targets);
    let mut stages = Vec::new();
    for stage in 0..2 {
        let mut list = Vec::new();
        for d in pipeline.descriptors(stage) {
            let buffer = |slice: &BufferSlice| Binding {
                source: d.source.clone(),
                binding: d.binding,
                resource: Resource::Buffer(vk::DescriptorBufferInfo {
                    buffer: slice.buffer,
                    offset: slice.offset,
                    range: slice.range,
                }),
                lease: slice.lease.clone(),
            };
            let resolved = match (source(&d.source), &d.kind) {
                (Some(PortalSource::SampledDepth), sv_shader::DescKind::SampledImage { .. }) if !d.writable => {
                    let NativeBinding::Image { view, format, range, lease, .. } = &targets.sampled else {
                        unreachable!("targets() admits only image views")
                    };
                    Ok(Binding {
                        source: d.source.clone(),
                        binding: d.binding,
                        resource: Resource::Image {
                            info: vk::DescriptorImageInfo {
                                sampler: vk::Sampler::null(),
                                image_view: *view,
                                image_layout: sampled_layout,
                            },
                            format: *format,
                            comp: crate::startup_sv_pixel_binding::binder::format_component(*format),
                            dim: sv_shader::ImageDim::D2,
                            arrayed: false,
                            multisampled: false,
                            storage: false,
                            mip_count: range.level_count,
                        },
                        lease: lease.clone(),
                    })
                }
                (Some(s), sv_shader::DescKind::StorageBuffer | sv_shader::DescKind::UniformBuffer)
                    if !d.writable && s != PortalSource::SampledDepth =>
                {
                    Ok(buffer(match s {
                        PortalSource::Projection => &buffers.projection,
                        PortalSource::Camera => &buffers.camera,
                        _ => row,
                    }))
                }
                (Some(s), kind) => Err(format!("{s:?} reflected as {kind:?} writable={}", d.writable)),
                (None, kind) => Err(format!("unowned portal path {kind:?}")),
            };
            match resolved {
                Ok(b) => list.push(b),
                Err(why) => {
                    let why = format!("stage {stage} binding {} {}: {why}", d.binding, d.source.key());
                    if !failures.contains(&why) {
                        failures.push(why);
                    }
                }
            }
        }
        // Only the console `user` dwords are consumed by descriptor resolution.
        let layout = pipeline.push_layout(stage);
        for field in layout.fields.iter().filter(|f| f.name != "user") {
            failures.push(format!("stage {stage} scalar {field:?} has no portal source"));
        }
        stages.push((list, vec![0; layout.dwords as usize]));
    }
    stages
}

/// The sampled depth shares the attachment's layout when it is the same image.
fn sampled_layout(targets: &PortalTargets) -> vk::ImageLayout {
    match (&targets.sampled, &targets.depth) {
        (NativeBinding::Image { image: s, .. }, NativeBinding::Image { image: d, .. }) if s == d => {
            vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL
        }
        _ => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    }
}

/// One prepared portal draw: its own descriptor sets (its own A285 snapshot).
pub(super) struct PreparedPortal {
    pub bindings: Arc<PreparedTiledBindings>,
    pub first_vertex: u32,
}

/// All portal draws of the frame on one rendering scope, in stock order.
pub(super) struct PortalBatch<'a> {
    pub image: usize,
    pub targets: &'a PortalTargets,
    pub stream: BufferSlice,
    pub extent: vk::Extent2D,
    pub draws: Vec<PreparedPortal>,
}

impl PortalBatch<'_> {
    pub(super) fn record(&self, rec: &mut Recording<'_>) -> Result<()> {
        ensure!(!self.draws.is_empty(), "no portal draws");
        let image = self.image;
        let NativeBinding::Image {
            image: depth_image, view: depth_view, format: depth_format, dimensions: depth_dims,
            extent: depth_extent, lease: depth_lease, ..
        } = &self.targets.depth
        else {
            bail!("portal depth is not an image")
        };
        let NativeBinding::Image {
            image: sampled_image, format: sampled_format, dimensions: sampled_dims, lease: sampled_lease, ..
        } = &self.targets.sampled
        else {
            bail!("portal sampled depth is not an image")
        };
        ensure!(
            depth_extent.width >= self.extent.width && depth_extent.height >= self.extent.height,
            "portal depth {depth_extent:?} is smaller than the render extent {:?}",
            self.extent
        );
        if let Some(NativeBinding::Image { extent, .. }) = &self.targets.color {
            ensure!(
                extent.width >= self.extent.width && extent.height >= self.extent.height,
                "portal colour {extent:?} is smaller than the render extent {:?}",
                self.extent
            );
        }
        for draw in &self.draws {
            draw.bindings.validate_recording(rec, true)?;
        }
        // The depth test reads existing depth/stencil contents; never initialise them here.
        chokes::drain_first_init_of(rec, image, *depth_image)?;
        ensure!(
            chokes::tracked_runs(image, *depth_image)?
                .iter()
                .any(|(_, mips, _, layers, state)| *mips > 0 && *layers > 0 && state.is_some_and(|l| l != vk::ImageLayout::UNDEFINED)),
            "portal read-only depth {depth_image:?} has no produced contents"
        );
        let same = sampled_image == depth_image;
        let mut depth_state = AccessState {
            layout: vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
            stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
        };
        if same {
            // Attached read-only and sampled in the same layout: no feedback write exists
            // (depth writes off, stencil write mask 0), so both reads share one state.
            depth_state.stage |= vk::PipelineStageFlags2::FRAGMENT_SHADER;
            depth_state.access |= vk::AccessFlags2::SHADER_SAMPLED_READ;
        } else {
            chokes::drain_first_init_of(rec, image, *sampled_image)?;
            chokes::apply_image_access(
                rec,
                image,
                *sampled_image,
                *sampled_format,
                Some(*sampled_dims),
                None,
                Want::State(AccessState {
                    layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                }),
                sampled_lease,
            )?;
        }
        chokes::apply_image_access(
            rec,
            image,
            *depth_image,
            *depth_format,
            Some(*depth_dims),
            None,
            Want::State(depth_state),
            depth_lease,
        )?;
        if let Some(color) = &self.targets.color {
            let NativeBinding::Image { image: color_image, .. } = color else { bail!("portal colour is not an image") };
            chokes::drain_first_init_of(rec, image, *color_image)?;
            chokes::begin_color_image_attachment(rec, image, color)?;
        }
        (rec.retain)(self.stream.lease.clone())?;
        for draw in &self.draws {
            (rec.retain)(draw.bindings.clone())?;
        }
        // Ring pages are host-written before submit; make them visible to the readers.
        let memory = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::HOST | vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::HOST_WRITE | vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(
                vk::PipelineStageFlags2::VERTEX_INPUT
                    | vk::PipelineStageFlags2::VERTEX_SHADER
                    | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            )
            .dst_access_mask(
                vk::AccessFlags2::VERTEX_ATTRIBUTE_READ
                    | vk::AccessFlags2::UNIFORM_READ
                    | vk::AccessFlags2::SHADER_STORAGE_READ,
            );
        let depth_attachment = vk::RenderingAttachmentInfo::default()
            .image_view(*depth_view)
            .image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::NONE);
        let colors: Vec<_> = self
            .targets
            .color
            .iter()
            .filter_map(|c| match c {
                NativeBinding::Image { view, .. } => Some(
                    vk::RenderingAttachmentInfo::default()
                        .image_view(*view)
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE),
                ),
                _ => None,
            })
            .collect();
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: self.extent };
        let info = vk::RenderingInfo::default()
            .render_area(area)
            .layer_count(1)
            .color_attachments(&colors)
            .depth_attachment(&depth_attachment);
        let info = if has_stencil(*depth_format) { info.stencil_attachment(&depth_attachment) } else { info };
        unsafe {
            rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&[memory]));
            rec.device.cmd_begin_rendering(rec.command, &info);
            rec.device.cmd_set_viewport(
                rec.command,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: self.extent.width as f32,
                    height: self.extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            rec.device.cmd_set_scissor(rec.command, 0, &[area]);
            rec.device.cmd_bind_vertex_buffers(rec.command, 0, &[self.stream.buffer], &[self.stream.offset]);
        }
        let mut result = Ok(());
        for draw in &self.draws {
            // SAFETY: compatible scope, viewport, scissor and the 16-byte stream are bound above.
            result = unsafe { draw.bindings.draw_vertices_from(rec, VERTICES, 1, draw.first_vertex) };
            if result.is_err() {
                break;
            }
        }
        unsafe { rec.device.cmd_end_rendering(rec.command) };
        result
    }
}

/// Validate a prepared portal set against the selected pass before recording.
pub(super) fn prepare(
    frame: FrameIdentity,
    pipeline: &Arc<SelectedPipeline>,
    stages: &[(Vec<Binding>, Vec<u32>)],
    first_vertex: u32,
) -> Result<PreparedPortal> {
    ensure!(
        pipeline.selection.effect == "deferred_tiled" && pipeline.selection.variation == 8,
        "portal draw on a different selected pass"
    );
    let sets: Vec<_> = stages.iter().map(|(b, p)| StageBindings { bindings: b, push: p }).collect();
    // SAFETY: no sampled arrays; every view and slice is leased by its binding.
    let bindings = unsafe { pipeline.prepare_bindings(frame, &sets, &[], None)? };
    Ok(PreparedPortal { bindings, first_vertex })
}

#[cfg(test)]
#[path = "portal_draw_tests.rs"]
mod tests;
