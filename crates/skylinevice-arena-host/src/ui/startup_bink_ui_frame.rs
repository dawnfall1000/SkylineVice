//! Native owner of the UI video layer's frame-texture quad: the console half of
//! `DrawRetailBinkScriptTexturedQuad` (ELF `081A8A40`) and the engine state
//! producer that feeds it on the null-context path.
//!
//! Static map (original retail ELF VAs; PE RVA = VA + 0x10000; private IDA copy
//! of `retail.i64`; nothing here was observed live):
//!
//! * `05210900 DrawRetailUiVideoLayerRecord` (vtable `0A31D888` +0x30), non-direct
//!   arm (`record+0x90` bit 0, or no layer/payload): `05210AAF` reads TLS-0x28
//!   flag `+0x1222C`; when set it pushes the bound target (inline copy of
//!   `0648E6C0`) and continues at `05210B3C`, otherwise at `05210B64`. Both call
//!   `051D8D30` (state, movie update, plane pass), the dirty arm pops at
//!   `05210B5D`, then both tail-jump `051D9200`. The push/pop use the existing
//!   native thread render state (`startup_ui_composite.rs` ops 2/3).
//! * `051D8D30` writes the draw state into the absent context between `051D8DF5`
//!   and `051D8FD3`: raster `StartupRasterPreset2StateId` (`0E7691C6`), depth
//!   `ClearDisabledDepthStencilStateId` (`0E7BB7C0`), stencil reference 0xFF,
//!   blend `StartupBlendPreset2StateId` (`0E7691C8`), blend constants (1,1,1,1),
//!   per-target write masks all ones. `02D20AC0`/`089E0AB0` (plane pass, not
//!   this owner) do not write these fields, so they are the quad's state.
//! * `051D9200` builds a stack camera at `rbp-0x760` (ortho over the layer
//!   rectangle `record+0x18/+0x20`), activates it (TLS-0x20), selects the frame
//!   bank entry by hash `record+0x30` (`0BF14738`/`0BF15940`, stride 0x90):
//!   texture = entry+0x48, the *backing* (`0184DAF0` receives entry+8, so its
//!   `+0x40` store at `0184DE0A` lands at entry+0x48), unless `entry+0x75 & 0xC`;
//!   otherwise `entry+0x77 < 0` selects default colour `0BF189D0`/`0BF189D8`
//!   by `entry+0x78`. Alpha = min(255, trunc(record+0xC * 255)) << 24 | 0xFFFFFF,
//!   recipe selector = 9 + 4*record+0x90. Calls `081A8A40` at `051D993F`, then
//!   restores the previous camera at `051D994C`. Its context block at
//!   `051D95xx` (viewport from context `+0x12574`, the bound target extent) is
//!   skipped with the absent context; this owner applies the same viewport.
//! * `081A8A40`: source = `[backing+0x28]` (the backing's inline sampled view,
//!   R8G8B8A8_SRGB for the frame texture), class-0 semantic `0x08A94094`;
//!   recipe `0CD4CF00[v]` with `v |= 4` only when `v <= 3` and HDR + secondary
//!   output; pass `v & 3` of `bink_script_im`; four 24-byte vertices
//!   `{pos.xy, 0, colour, uv}` as a strip (primitive 5): (x0,y0)/(0,1),
//!   (x0,y1)/(0,0), (x1,y0)/(1,1), (x1,y1)/(1,0).
//! * Recipe keys (`02530430`): pass, vertex recipe `0E7BB878`, blend/depth/raster
//!   ids above, colour format byte +23 and depth format byte +31. Recipes 8..11
//!   are RGBA8 colour-only; 0..7 and 13 (`0CD4CF68`) carry depth format 0x14
//!   (D32S8); slot 12 (`0CD4CF60`) is never written.
//! * PS 1-84 (pass 1) samples one image (`+16`), multiplies by the vertex colour
//!   and encodes RGB to sRGB itself; VS 0-3 reads the camera transform
//!   (`0x1D970B17`) and projection (`0x07487391`, matrix at +0x160).

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use super::super::startup_ui_host::WORKER_CONTEXT;
use super::record_attachment_scope;
#[cfg(test)]
use super::{record_load_scope, rendering_attachment, reuse_attachment};
use crate::startup_ui_ingress::ordinary_targets;
use std::num::NonZeroUsize;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_frame_commands::FrameGeneration;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_reader_chokes::{ImageRole, ImageUse, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, NativeDraw, Table,
};
#[cfg(test)]
use crate::startup_regular_pass::AttachmentAccess;
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, FixedGraphics, PassUserData, SvRoute};
use crate::startup_ui_draw::ui_rectangles;
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::with_startup_device;

const SHIFT: usize = 0x1_0000;
pub(crate) const EFFECT: &str = "bink_script_utils";
pub(crate) const TECHNIQUE: &str = "bink_script_im";
/// Producer fields resolved by the stock FXDB link of `bink_script_im`.
const TRANSFORM: u16 = 1;
const SOURCE: u16 = 2;
const PROJECTION: u16 = 3;
const TRANSFORM_HASH: u32 = 0x1d97_0b17;
const SOURCE_HASH: u32 = 0x08a9_4094;
const PROJECTION_HASH: u32 = 0x0748_7391;
pub(crate) const VERTEX_STRIDE: usize = 24;
pub(crate) const VERTEX_COUNT: usize = 4;
/// TLS offsets below the guest TLS pointer (`TLS + 0x1340`).
const TLS_CONTEXT: usize = 0x28;
const TLS_CAMERA: usize = 0x20;
const TLS_DRAW_FLAG: usize = 0xA3C;
/// `051D9200` stack camera: `lea r15, [rbp-0x760]` before `00136AE0`.
const STACK_CAMERA: usize = 0x760;
const CAMERA_BLOCK: usize = 0x240;
const CAMERA_BLOCK_LEN: usize = 0x1d0;
/// Frame bank entries (`0BF14738`/`0BF15940`).
pub(crate) const BANK_STRIDE: usize = 0x90;

macro_rules! va {
    ($name:literal) => {
        sv_core::sym!($name)
    };
}

/// Operations of [`skylinevice_bink_ui_frame`].
pub(crate) mod op {
    /// `051D8DF5`: record the `051D8D30` draw state. p0 = guest TLS pointer.
    pub const STATE: u32 = 0;
    /// `081A8A40` entry. p0 = TLS pointer, p1 = saved GPRs, p2 = saved YMMs,
    /// p3 = `[caller RBP, caller R14]` pushed by the thunk.
    pub const DRAW: u32 = 1;
}

// ------------------------------------------------------------------ inputs

/// The engine's own call, read from the entry registers of `081A8A40`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QuadCall {
    /// EDI low byte: recipe index before the HDR bump.
    pub selector: u8,
    /// ESI: packed RGBA8 vertex colour.
    pub color: u32,
    /// RDX: engine texture backing.
    pub texture: usize,
    /// XMM0..XMM3 low lanes: (x0,y0), (x0,y1), (x1,y0), (x1,y1).
    pub corners: [[f32; 2]; 4],
    /// Return address as an ELF VA.
    pub return_elf: usize,
}

/// `081A8B6F..081A8B8B`: the HDR bump applies only to selectors 0..3.
pub(crate) fn effective_recipe(selector: u8, hdr: bool, secondary: bool) -> u8 {
    if selector <= 3 && hdr && secondary { selector | 4 } else { selector }
}

/// Index into the native 13-entry recipe bank for stock table slot `slot`.
/// Slot 12 (`0CD4CF60`) is the unwritten gap before the final recipe.
pub(crate) fn recipe_index(slot: u8) -> Result<usize> {
    match slot {
        0..=11 => Ok(usize::from(slot)),
        13 => Ok(12),
        12 => bail!("recipe slot 12 (0CD4CF60) is never written by 02530430"),
        _ => bail!("recipe slot {slot} is outside the 14-qword table at 0CD4CF00"),
    }
}

/// Depth attachment format the recipe keys at byte +31 (`02530430`).
pub(crate) fn recipe_depth_format(index: usize) -> Option<u8> {
    if (8..=11).contains(&index) { None } else { Some(0x14) }
}

/// r105: the recipe's keyed depth attachment (`02530430` byte +31, mapped through
/// the shared table's attachment mode) must equal the depth format of the bound
/// UI pass (`None` without depth). The engine keys its pipeline by the bound
/// attachment formats, so a mismatch means the pass is not the one stock drew in.
/// Returns the bound depth format (`UNDEFINED` without depth).
pub(crate) fn recipe_depth_agreement(recipe: u8, index: usize, bound: Option<vk::Format>) -> Result<vk::Format> {
    let keyed = match recipe_depth_format(index) {
        Some(code) => Some(
            crate::vk_formats::engine_depth_attachment_to_vk(code)
                .with_context(|| format!("recipe {recipe} keys unmapped depth format {code:#x}"))?
                .format,
        ),
        None => None,
    };
    ensure!(
        keyed == bound,
        "recipe {recipe} keys depth attachment {keyed:?} (engine {:?}) but the bound UI pass has depth {bound:?}",
        recipe_depth_format(index)
    );
    Ok(bound.unwrap_or(vk::Format::UNDEFINED))
}

/// r106: the quad draws into what the context holds; it must be the UI pass's
/// colour and depth (0 without). Names the binding's source on refusal.
pub(super) fn check_quad_target(
    target: (usize, usize),
    source: super::composite::BoundSource,
    color: usize,
    depth: usize,
) -> Result<()> {
    ensure!(
        target == (color, depth),
        "bound native target {:#x}/{:#x} ({}) is not the UI colour {color:#x} / depth {depth:#x}",
        target.0,
        target.1,
        source.describe()
    );
    Ok(())
}

/// Four 24-byte records exactly as `081A8CC3..081A8DF2` write them.
pub(crate) fn quad_vertices(corners: [[f32; 2]; 4], color: u32) -> [u8; VERTEX_STRIDE * VERTEX_COUNT] {
    const UV: [[f32; 2]; 4] = [[0.0, 1.0], [0.0, 0.0], [1.0, 1.0], [1.0, 0.0]];
    let mut bytes = [0u8; VERTEX_STRIDE * VERTEX_COUNT];
    for (index, record) in bytes.chunks_exact_mut(VERTEX_STRIDE).enumerate() {
        record[0..4].copy_from_slice(&corners[index][0].to_le_bytes());
        record[4..8].copy_from_slice(&corners[index][1].to_le_bytes());
        record[8..12].copy_from_slice(&0u32.to_le_bytes());
        record[12..16].copy_from_slice(&color.to_le_bytes());
        record[16..20].copy_from_slice(&UV[index][0].to_le_bytes());
        record[20..24].copy_from_slice(&UV[index][1].to_le_bytes());
    }
    bytes
}

/// `051D98EF..051D9939`: alpha byte from the layer opacity, RGB white.
pub(crate) fn layer_color(opacity: f32) -> u32 {
    // vcvttss2si saturates to i32::MIN on NaN/overflow; cmovl caps at 255 and
    // andn clears negatives.
    let scaled = opacity * 255.0;
    let truncated = if scaled.is_finite() && scaled >= i32::MIN as f32 && scaled < 2147483648.0 { scaled as i32 } else { i32::MIN };
    let alpha = truncated.min(255).max(0) as u32;
    (alpha << 24) | 0x00ff_ffff
}

/// One attribute of the `0252B410` packing:
/// `usage | index << 3 | fmt << 7 | offset << 13 | semantic << 26`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DeclElement {
    pub semantic: u8,
    pub engine_format: u8,
    pub offset: u32,
}

pub(crate) fn decode_declaration(words: &[u32]) -> Result<Vec<DeclElement>> {
    words
        .iter()
        .map(|&word| {
            let usage = word & 7;
            let index = (word >> 3) & 0xf;
            let semantic = (word >> 26) as u8;
            ensure!(
                u32::from(semantic) == usage * 4 + index,
                "vertex word {word:#010x}: semantic {semantic} != usage {usage} * 4 + index {index}"
            );
            Ok(DeclElement { semantic, engine_format: ((word >> 7) & 0x3f) as u8, offset: (word >> 13) & 0x1fff })
        })
        .collect()
}

/// Stock frame-bank selection of `051D9868..051D98ED` for `hash`.
/// `entries` yields `(entry address, bytes)` for the two banks in order.
pub(crate) fn select_texture(
    hash: u32,
    entries: impl IntoIterator<Item = (usize, [u8; BANK_STRIDE])>,
    defaults: [usize; 2],
) -> Option<(usize, usize)> {
    if hash == 0 {
        return None;
    }
    let (entry, bytes) = entries.into_iter().find(|(_, bytes)| u32::from_le_bytes(bytes[0..4].try_into().unwrap()) == hash)?;
    let texture = if bytes[0x75] & 0xc != 0 { 0 } else { usize::from_le_bytes(bytes[0x48..0x50].try_into().unwrap()) };
    if texture != 0 || (bytes[0x77] as i8) >= 0 {
        return (texture != 0).then_some((entry, texture));
    }
    let texture = match bytes[0x78] {
        1 => defaults[1],
        0 => defaults[0],
        _ => 0,
    };
    (texture != 0).then_some((entry, texture))
}

// --------------------------------------------------------------- draw state

/// `051D8D30`'s context writes, recorded natively for the following quad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UiVideoState {
    pub frame: FrameGeneration,
    pub raster: u8,
    pub depth: u16,
    pub stencil_reference: u32,
    pub blend: u16,
    pub blend_constants: [u32; 4],
    pub write_masks: u64,
}

thread_local! {
    static PENDING: RefCell<Option<UiVideoState>> = const { RefCell::new(None) };
}

/// The recorded state of the current `051D8D30` arm on this thread. The plane
/// pass (`02D20AC0`) runs under the same context state.
#[allow(dead_code, reason = "read by the 02D20AC0 plane-pass owner")]
pub(crate) fn pending_ui_video_state() -> Option<UiVideoState> {
    PENDING.with_borrow(|state| *state)
}

fn active_frame() -> Result<FrameGeneration> {
    WORKER_CONTEXT.with_borrow(|context| {
        let (owner, _) = context.binding.context("missing renderer binding")?;
        context.slot.cpu_state(owner)?;
        let frame = context.first_frame.as_ref().context("missing renderer frame")?;
        ensure!(frame.owner == owner, "frame belongs to another renderer");
        Ok(frame.commands.active().context("no active recording")?.key())
    })
}

unsafe fn record_state(image: *const u8, tls: *const u8) -> Result<u32> {
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let word = |va: usize| unsafe { image.add(va + SHIFT).cast::<u16>().read_unaligned() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    ensure!(!tls.is_null(), "missing title TLS");
    ensure!(unsafe { tls.sub(TLS_CONTEXT).cast::<usize>().read_unaligned() } == 0,
        "051D8DF5 reached the native arm with a live legacy context");
    // 051D8E30..051D8FC1 call through this hook between the stores; the cut skips them.
    ensure!(qword(va!("ThirdFinishWeakCell")) == 0, "renderer draw hook 0A3E9CC0 is armed");
    ensure!(unsafe { crate::startup_frame_admission::output_frame_admitted(image) }, "051D8D30 state outside the admitted regular frame");
    let state = UiVideoState {
        frame: active_frame()?,
        raster: byte(va!("StartupRasterPreset2StateId")),
        depth: word(va!("ClearDisabledDepthStencilStateId")),
        stencil_reference: 0xff,
        blend: word(va!("StartupBlendPreset2StateId")),
        blend_constants: [1.0f32.to_bits(); 4],
        write_masks: u64::MAX,
    };
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) || crate::startup_witness_trace::enabled() {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice bink_ui_video_state raster={} depth={} blend={} stencil_ref={:#x} recording={:?}",
            state.raster, state.depth, state.blend, state.stencil_reference, state.frame,
        ));
    }
    PENDING.with_borrow_mut(|pending| *pending = Some(state));
    Ok(1)
}

// -------------------------------------------------------------- pipeline route

/// (device, colour, depth, blend, constants, depth/stencil key, stencil reference).
type PipelineKey = (u64, vk::Format, vk::Format, [u32; 8], [u32; 4], [u8; 24], u32);

fn pipeline_key(
    device: u64,
    format: vk::Format,
    depth_format: vk::Format,
    blend: &vk::PipelineColorBlendAttachmentState,
    constants: [u32; 4],
    depth_key: [u8; 24],
    stencil_reference: u32,
) -> PipelineKey {
    (
        device,
        format,
        depth_format,
        [
            blend.blend_enable,
            blend.src_color_blend_factor.as_raw() as u32,
            blend.dst_color_blend_factor.as_raw() as u32,
            blend.color_blend_op.as_raw() as u32,
            blend.src_alpha_blend_factor.as_raw() as u32,
            blend.dst_alpha_blend_factor.as_raw() as u32,
            blend.alpha_blend_op.as_raw() as u32,
            blend.color_write_mask.as_raw(),
        ],
        constants,
        depth_key,
        stencil_reference,
    )
}

/// The lowered `bink_script_im` pass and its engine binding plan.
pub(crate) struct BinkScriptQuadRoute {
    pub variation: usize,
    plan: BindPlan,
    route: SvRoute<PipelineKey>,
    attrs: Vec<vk::VertexInputAttributeDescription>,
}

/// Inputs of one recorded quad, all resolved from engine producers.
pub(crate) struct QuadInputs<'a> {
    pub vertices: &'a [u8],
    pub transforms: &'a [u8],
    pub projection: &'a [u8],
    pub source: &'a NativeBinding,
    pub color_format: vk::Format,
    /// r105: the bound pass's depth attachment format (`UNDEFINED` without depth).
    pub depth_format: vk::Format,
    /// The engine depth/stencil key (state registry id at 051D8DF5) and the
    /// stencil reference, lowered as the Scaleform draw owner lowers them.
    pub depth_key: [u8; 24],
    pub stencil_reference: u32,
    pub blend: vk::PipelineColorBlendAttachmentState,
    pub blend_constants: [f32; 4],
    pub cull: vk::CullModeFlags,
    pub front_face: vk::FrontFace,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
}

impl BinkScriptQuadRoute {
    /// Link and lower pass `variation` of the mounted `bink_script_im`.
    /// Only pass 1 is admitted: both static callers select it. Passes 2/3 read a
    /// second image (class-0 `0x1A63E409`) that `081A8A40` never binds.
    pub(crate) fn prepare(ready: &EffectReadiness, variation: usize, vertex_words: &[u32]) -> Result<Self> {
        ensure!(variation == 1, "bink_script_im pass {variation} has no admitted caller (051D993F and 06E3A5AC select pass 1)");
        let entry = ready.effect(EFFECT).context("missing mounted bink_script_utils")?;
        let tech = ready.technique(entry, TECHNIQUE).context("missing bink_script_im")?;
        let pass = entry.pass(tech.ordinal, variation).context("missing bink_script_im pass")?;
        let (vertex, fragment) = match &pass.stages {
            PassStages::Graphics { vertex, fragment: Some(fragment), .. } => (*vertex, *fragment),
            _ => bail!("bink_script_im pass {variation} is not a graphics pair"),
        };
        ensure!(
            (vertex, fragment) == (StageId { family: 0, ordinal: 3 }, StageId { family: 1, ordinal: 84 }),
            "bink_script_im pass {variation} links {vertex:?}/{fragment:?}, audited VS 0-3 / PS 1-84"
        );
        // Byte 10 of the 24-byte pass record selects pass-level state overrides
        // that 081A8F0B.. restore after the draw. This pass carries none.
        let record = &ready.catalog().bytes()[pass.record.clone()];
        ensure!(record.len() == 24 && record[10] & 0xf == 0, "bink_script_im pass {variation} overrides draw state: {record:02x?}");
        let link = crate::startup_native_pass_slots::link_graphics_pass(ready, entry, EFFECT, pass.ordinal, &mut |class, hash| {
            let field = match (class, hash) {
                (0, TRANSFORM_HASH) => TRANSFORM,
                (0, SOURCE_HASH) => SOURCE,
                (3, PROJECTION_HASH) => PROJECTION,
                _ => return 0,
            };
            field << 2
        })?;
        ensure!(link.misses.is_empty(), "unresolved bink_script_im producer fields {:x?}", link.misses);
        crate::startup_menu_sv_routes::require_binder_route(EFFECT, TECHNIQUE, variation)?;
        let route = SvRoute::for_identity(
            ready,
            crate::startup_menu_sv_routes::PassIdentity::of_ordinal(ready, EFFECT, tech.ordinal, variation)?,
            Default::default(),
        )?;
        let user = PassUserData::from_link_bytes(link.user)?;
        let stages: Vec<_> = route.stages.iter().map(binder::LoweredStage::program).collect();
        let plan = binder::plan(&user, &link.keys(), &stages)?;
        plan.require_complete()?;
        let vs = &route
            .stages
            .iter()
            .find(|s| s.flags == vk::ShaderStageFlags::VERTEX)
            .context("no bink_script_im vertex stage")?
            .lowered;
        let extension = &ready.catalog().bytes()[ready.stage(vertex).context("missing VS 0-3")?.extension.clone()];
        use sv_shader::fetch::{self, DeclarationElement as E};
        let elements: Vec<E> = decode_declaration(vertex_words)?
            .into_iter()
            .map(|e| E { semantic: e.semantic, engine_format: e.engine_format, offset: e.offset, stream: 0 })
            .collect();
        let attrs = fetch::attributes(&fetch::resolve_slots(&vs.vertex_fetches, extension)?, &elements, &[VERTEX_STRIDE as u32])?
            .into_iter()
            .map(|attribute| -> Result<_> {
                Ok(vk::VertexInputAttributeDescription {
                    location: attribute.location,
                    binding: u32::from(attribute.binding),
                    format: crate::vk_formats::engine_format_to_vk(attribute.engine_format, 0)
                        .context("bink_script_im attribute format")?
                        .format,
                    offset: attribute.offset,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        binder::check_vertex_inputs(&route.stages, &attrs)?;
        ensure!(!attrs.is_empty(), "bink_script_im has no authored vertex fetch");
        Ok(Self { variation, plan, route, attrs })
    }

    /// Build the native draw. The caller records it in the active ordered
    /// recording; every buffer here is host-visible and written once.
    pub(crate) fn draw(
        &mut self,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        inputs: &QuadInputs<'_>,
    ) -> Result<NativeDraw> {
        ensure!(inputs.vertices.len() == VERTEX_STRIDE * VERTEX_COUNT, "bink_script_im vertex length");
        let upload = |data: &[u8], usage| -> Result<BufferSlice> {
            ensure!(!data.is_empty(), "empty bink_script_im input");
            let range = data.len() as u64;
            let mut buffer = unsafe {
                OwnedBuffer::allocate(device, memory, range, usage, vk::MemoryPropertyFlags::HOST_VISIBLE)?
            };
            unsafe { buffer.write_full(data)? };
            Ok(BufferSlice { buffer: buffer.handle(), offset: 0, range, lease: Arc::new(buffer) })
        };
        let mut writes = Vec::new();
        for binding in &self.plan.bindings {
            let Some(slot) = binding.slot else {
                ensure!(binding.immutable.is_some(), "unserved bink_script_im binding {binding:?}");
                continue;
            };
            let resource = match (slot.table, slot.slot, binding.ty) {
                (Table::A | Table::F, TRANSFORM, vk::DescriptorType::STORAGE_BUFFER) => {
                    DescriptorResource::Buffer(upload(inputs.transforms, vk::BufferUsageFlags::STORAGE_BUFFER)?)
                }
                (Table::A | Table::F, PROJECTION, vk::DescriptorType::STORAGE_BUFFER) => {
                    DescriptorResource::Buffer(upload(inputs.projection, vk::BufferUsageFlags::STORAGE_BUFFER)?)
                }
                (Table::B, SOURCE, vk::DescriptorType::SAMPLED_IMAGE) => {
                    binder::check_native(binding, inputs.source)?;
                    DescriptorResource::Image { binding: inputs.source.clone(), layout_use: ImageUse::Sampled }
                }
                _ => bail!("unexpected bink_script_im shader binding {binding:?}"),
            };
            writes.push(DescriptorWrite { set: 0, binding: binding.binding, ty: binding.ty, sampler: vk::Sampler::null(), resource });
        }
        // r105: dynamic rendering requires the pipeline's attachment formats to
        // equal the scope's views (VUID-vkCmdDraw-dynamicRenderingUnusedAttachments-08914
        // depth, -08917 stencil; -08916: no stencil view -> stencil format UNDEFINED).
        let depth = crate::startup_ui_menu_graphics::depth_stencil_state(inputs.depth_key, inputs.depth_format, inputs.stencil_reference)?;
        let stencil_format = if inputs.depth_format != vk::Format::UNDEFINED
            && crate::vk_formats::depth_aspects(inputs.depth_format).contains(vk::ImageAspectFlags::STENCIL)
        {
            inputs.depth_format
        } else {
            vk::Format::UNDEFINED
        };
        let fixed = FixedGraphics {
            vertex_bindings: &[vk::VertexInputBindingDescription {
                binding: 0,
                stride: VERTEX_STRIDE as u32,
                input_rate: vk::VertexInputRate::VERTEX,
            }],
            vertex_attributes: &self.attrs,
            topology: vk::PrimitiveTopology::TRIANGLE_STRIP,
            raster: FixedGraphics::fill(inputs.cull, inputs.front_face),
            blend: &[inputs.blend],
            blend_constants: inputs.blend_constants,
            depth: &depth,
            color_formats: &[inputs.color_format],
            depth_format: inputs.depth_format,
            stencil_format,
            samples: vk::SampleCountFlags::TYPE_1,
            overestimate: false,
        };
        let vertex = upload(inputs.vertices, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        let requested = self.route.identity().clone();
        let key = pipeline_key(
            vk::Handle::as_raw(device.handle()),
            inputs.color_format,
            inputs.depth_format,
            &inputs.blend,
            inputs.blend_constants.map(f32::to_bits),
            inputs.depth_key,
            inputs.stencil_reference,
        );
        let p = self.route.finish_pipeline(
            device,
            &requested,
            &key,
            &fixed,
            inputs.viewport,
            inputs.scissor,
            vec![(0, vertex)],
            self.plan.clone(),
            |_, _| None,
        )?;
        Ok(NativeDraw {
            pipeline: p.pipeline,
            layout: p.layout,
            set_layouts: p.set_layouts,
            immutable_samplers: p.immutable_samplers,
            descriptors: writes,
            vertex: p.extra_vertex,
            index: None,
            call: DrawCall::Auto { vertex_count: VERTEX_COUNT as u32, first_vertex: 0, instances: 1 },
            viewport: inputs.viewport,
            scissor: inputs.scissor,
            push: p.push,
            leases: vec![p.lease],
        })
    }
}

/// One route per device and mounted catalog, built on first use.
struct RouteCache {
    device: vk::Device,
    catalog: usize,
    route: BinkScriptQuadRoute,
}

static ROUTE: Mutex<Option<RouteCache>> = Mutex::new(None);

/// Drop the cached pipelines with their device (`retire_prim_owners`, device
/// idle). Returns whether this owner held pipelines.
pub(crate) fn retire_device() -> bool {
    let mut cache = ROUTE.lock().unwrap_or_else(|e| e.into_inner());
    let held = cache.as_mut().is_some_and(|cache| cache.route.route.retire_pipelines());
    *cache = None;
    held
}

// ------------------------------------------------------------------ the draw

/// Witness bookkeeping: the first draws and every change of the bound identity.
static WITNESS: Mutex<Option<(u64, String)>> = Mutex::new(None);

fn witness(line: String) {
    let traced = crate::startup_witness_trace::enabled();
    let mut last = WITNESS.lock().unwrap_or_else(|e| e.into_inner());
    let (count, previous) = last.get_or_insert((0, String::new()));
    *count += 1;
    // The recording key changes each frame; compare the rest of the identity.
    let identity = line.rsplit_once(" recording=").map_or(line.as_str(), |(head, _)| head).to_owned();
    if traced || *count <= 8 || identity != *previous {
        sv_core::startup_guard_log::log_now(&format!("SkylineVice {line} draws={count}"));
    }
    *previous = identity;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Caller {
    UiVideoLayer,
    ScriptDefaultTexture,
}

pub(crate) fn caller(return_elf: usize) -> Result<Caller> {
    if return_elf == va!("ReturnRetailUiVideoFrameTextureDraw") {
        Ok(Caller::UiVideoLayer)
    } else if return_elf == va!("ReturnRetailScriptDefaultTextureQuad") {
        Ok(Caller::ScriptDefaultTexture)
    } else {
        bail!("081A8A40 called from unmapped site {return_elf:#010x}")
    }
}

/// Offsets of the entry thunk's saved registers (`_SAVE`, from the spill
/// pointer it stores at +0x200): RDI +0x20, RSI +0x28, RDX +0x30, and the
/// return address at +0xD0 (9 GPRs, flags, the 0x80 red zone).
pub(crate) mod saved {
    pub const RDI: usize = 0x20;
    pub const RSI: usize = 0x28;
    pub const RDX: usize = 0x30;
    pub const RETURN: usize = 0xd0;
}

/// # Safety
/// `gprs`/`vectors` are the save areas of the byte-checked entry thunk.
pub(crate) unsafe fn read_call(image: *const u8, gprs: *const u64, vectors: *const u8) -> QuadCall {
    let gpr = |offset: usize| unsafe { gprs.byte_add(offset).read_unaligned() };
    let lane = |n: usize| unsafe { vectors.add(32 * n).cast::<[f32; 2]>().read_unaligned() };
    QuadCall {
        selector: gpr(saved::RDI) as u8,
        color: gpr(saved::RSI) as u32,
        texture: gpr(saved::RDX) as usize,
        corners: [lane(0), lane(1), lane(2), lane(3)],
        return_elf: (gpr(saved::RETURN) as usize).wrapping_sub(image as usize + SHIFT),
    }
}

/// # Safety
/// Byte-checked entry thunk of `081A8A40` with the documented operands.
unsafe fn draw_quad(image: *const u8, tls: *const u8, gprs: *const u64, vectors: *const u8, frame: *const usize) -> Result<u32> {
    ensure!(!tls.is_null() && !gprs.is_null() && !vectors.is_null() && !frame.is_null(), "missing 081A8A40 entry state");
    let (rbp, r14) = unsafe { (frame.read_unaligned(), frame.add(1).read_unaligned()) };
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    let call = unsafe { read_call(image, gprs, vectors) };
    let ctx = unsafe { tls.sub(TLS_CONTEXT).cast::<usize>().read_unaligned() };
    if ctx != 0 {
        // A live legacy context runs the stock body, which reads the guest
        // effect at 081A8B97; the native registration leaves that cell null.
        ensure!(qword(va!("g_retailBinkScriptGuestEffect")) != 0,
            "081A8A40 with a live legacy context and a null guest bink_script_utils effect (caller {:#010x})", call.return_elf);
        return Ok(0);
    }
    match caller(call.return_elf)? {
        Caller::UiVideoLayer => {}
        Caller::ScriptDefaultTexture => bail!(
            "06E3A5AC (06E38DB0 script quad over 0BF189D8/0BF189C8) is not served: its caller state lives in the absent context"
        ),
    }
    ensure!(unsafe { crate::startup_frame_admission::output_frame_admitted(image) }, "081A8A40 outside the admitted regular frame");
    ensure!(qword(va!("ThirdFinishWeakCell")) == 0, "renderer draw hook 0A3E9CC0 is armed");

    // 051D9200 provenance: the active camera is the caller's stack camera,
    // and the texture is the stock bank selection for the layer hash.
    let camera = unsafe { tls.sub(TLS_CAMERA).cast::<usize>().read_unaligned() };
    ensure!(camera != 0 && camera == rbp.wrapping_sub(STACK_CAMERA),
        "active camera {camera:#x} is not 051D9200's stack camera {:#x}", rbp.wrapping_sub(STACK_CAMERA));
    ensure!(unsafe { (camera as *const u8).add(0x716).read() } == 1, "051D9200 camera lost its projection mode");
    ensure!(r14 != 0, "051D9200 layer record is null");
    let hash = unsafe { (r14 as *const u8).add(0x30).cast::<u32>().read_unaligned() };
    let opacity = unsafe { (r14 as *const u8).add(0xc).cast::<f32>().read_unaligned() };
    ensure!(call.color == layer_color(opacity), "colour {:#010x} is not 051D9200's layer opacity {opacity}", call.color);
    let banks = [
        (va!("RetailUiVideoFrameBankA"), va!("RetailUiVideoFrameBankACount")),
        (va!("RetailUiVideoFrameBankB"), va!("RetailUiVideoFrameBankBCount")),
    ];
    let entries = banks.iter().flat_map(|&(base, count)| {
        let count = unsafe { image.add(count + SHIFT).cast::<u32>().read_unaligned() } as usize;
        (0..count).map(move |i| {
            let at = unsafe { image.add(base + SHIFT + i * BANK_STRIDE) };
            (at as usize, unsafe { at.cast::<[u8; BANK_STRIDE]>().read_unaligned() })
        })
    });
    let defaults = [qword(va!("ArenaAttachGlobal1071")), qword(va!("ArenaAttachGlobal1073"))];
    let (_, texture) = select_texture(hash, entries, defaults).context("layer hash selects no frame texture")?;
    ensure!(texture == call.texture, "081A8A40 texture {:#x} is not the bank selection {texture:#x} for {hash:#010x}", call.texture);

    // Recipe and pass (081A8B6F..081A8BE0) through the native registration.
    let recipe = effective_recipe(call.selector, byte(va!("RendererHdrOutputEnable")) == 1,
        byte(va!("RendererConfiguredSecondaryOutputEnable")) != 0);
    let index = recipe_index(recipe)?;
    let variation = usize::from(recipe & 3);
    let (readiness, recipe_key) = crate::startup_output::with_effect_owner(|archive, owner| {
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        ensure!(effects.renderer == owner, "effects belong to another renderer");
        let script = archive.composition.bink_script.as_ref().context("bink_script_utils was not registered natively")?;
        let recipe = *script.recipes().get(index).context("native recipe bank is short")?;
        Ok((Arc::clone(&effects.readiness), recipe))
    })?;
    ensure!(usize::from(recipe_key.pass_variation) == variation,
        "recipe {recipe} selects pass {} but 081A8BD5 binds pass {variation}", recipe_key.pass_variation);
    // r105: the recipe's keyed depth is checked against the bound pass below.

    // Draw state recorded at 051D8DF5 for this arm.
    let state = PENDING.with_borrow_mut(Option::take).context("no 051D8D30 state precedes this quad on this thread")?;
    let frame_key = active_frame()?;
    ensure!(state.frame == frame_key, "051D8D30 state belongs to {:?}, quad records {frame_key:?}", state.frame);
    let image_base = image as usize;
    let color = unsafe { crate::startup_state_registry::color_state(image_base, u32::from(state.blend))? }
        .with_context(|| format!("blend state id {} is not live", state.blend))?;
    let depth = unsafe { crate::startup_state_registry::depth_state(image_base, u32::from(state.depth))? }
        .with_context(|| format!("depth state id {} is not live", state.depth))?;
    let raster = unsafe { crate::startup_state_registry::raster_state(image_base, u32::from(state.raster))? }
        .with_context(|| format!("raster state id {} is not live", state.raster))?;
    // r105: depth bounds has no lowering here; test/write without a bound depth
    // is refused below once the pass is known.
    ensure!(!depth.depth_bounds, "depth state {} enables the depth-bounds test (not served)", state.depth);
    let depth_tests = depth.depth_test || depth.depth_write || depth.stencil_test;
    ensure!((state.depth as usize) < crate::startup_ui_menu_graphics::POOL_IDS, "depth state id {} outside the interner pool", state.depth);
    // The same raw key the Scaleform draw owner lowers (startup_sf_hal_draw).
    let depth_key: [u8; 24] = unsafe {
        image.add(SHIFT + crate::startup_ui_menu_graphics::DEPTH_TABLE + state.depth as usize * crate::startup_ui_menu_graphics::DEPTH_RECORD)
            .cast::<[u8; 24]>()
            .read_unaligned()
    };
    ensure!(raster.polygon_mode == vk::PolygonMode::FILL && raster.cull_mode == vk::CullModeFlags::NONE
        && !raster.bias_enabled() && !raster.conservative && !raster.overestimate,
        "raster state {} is outside the audited fill/no-cull/no-bias shape: {raster:?}", state.raster);
    ensure!(!color.dual_source, "blend state {} uses dual-source factors", state.blend);
    let mut blend = color.attachment(0);
    blend.color_write_mask &= vk::ColorComponentFlags::from_raw((state.write_masks & 0xf) as u32);

    // Source: the backing's inline sampled view, through the texfamily owner.
    let record = unsafe { (call.texture as *const u8).add(0x28).cast::<usize>().read_unaligned() };
    ensure!(record != 0, "backing {:#x} has no sampled view at +0x28", call.texture);
    ensure!(unsafe { (record as *const u8).add(8).cast::<usize>().read_unaligned() } == call.texture,
        "view {record:#x} does not reference backing {:#x}", call.texture);
    let source = crate::startup_reader_chokes::resolve_binding(image_base, record)?
        .with_context(|| format!("sampled view {record:#x} of backing {:#x} has no native owner", call.texture))?;
    let NativeBinding::Image { role, format: source_format, view: source_view, .. } = &source else {
        bail!("view {record:#x} resolves to a buffer");
    };
    ensure!(*role == ImageRole::Sampled, "view {record:#x} is a {role:?} view, not a sampled view");
    let (source_format, source_view) = (*source_format, *source_view);

    // Camera constants of the active (stack) camera.
    let camera_block = unsafe { (camera as *const u8).add(CAMERA_BLOCK).cast::<[u8; CAMERA_BLOCK_LEN]>().read_unaligned() };
    let (transforms, projection) = crate::startup_output::camera_constant_blocks(&camera_block);
    let vertices = quad_vertices(call.corners, call.color);

    // r106: the target the absent context holds: an explicit rebind this frame,
    // else the regular selection (the pass's colour/depth), which stock leaves in
    // [ctx+124D0]/[ctx+12510] for the ordered-UI draws.
    let selection = WORKER_CONTEXT.with_borrow(|context| -> Result<(usize, usize)> {
        let pass = context.first_frame.as_ref().and_then(|f| f.regular_pass.as_ref()).context("missing selected pass")?;
        let color = pass.color.as_ref().context("missing UI colour")?.0.binding().title;
        Ok((color, pass.depth.as_ref().map_or(0, |(t, _)| t.binding().title)))
    })?;
    let (target, target_source) = super::composite::effective_bound_target(selection.0, selection.1)?;
    let memory = with_startup_device(|instance, physical, _| Ok(unsafe { instance.get_physical_device_memory_properties(physical) }))?;
    let line = with_startup_device(|_, _, device| {
        let mut cache = ROUTE.lock().map_err(|_| anyhow::anyhow!("bink_script_im route lock poisoned"))?;
        let catalog = Arc::as_ptr(&readiness) as usize;
        if cache.as_ref().is_none_or(|c| c.device != device.handle() || c.catalog != catalog || c.route.variation != variation) {
            *cache = Some(RouteCache {
                device: device.handle(),
                catalog,
                route: BinkScriptQuadRoute::prepare(&readiness, variation, &crate::startup_output::startup_bink_script_effect::BINK_SCRIPT_VERTEX_WORDS)?,
            });
        }
        let route = &mut cache.as_mut().expect("bink_script_im route").route;
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context.first_frame.as_mut().context("missing UI video frame")?;
            let recording = frame.commands.active().context("no active recording")?;
            ensure!(recording.key() == frame_key, "recording changed during the quad");
            let scissor = frame.pending_scissor;
            let pass = frame.regular_pass.as_mut().context("missing selected pass")?;
            let ui = frame.regular_ui.as_ref().context("missing regular UI")?;
            // r105: the pass may carry the engine depth record (r82/r86); the quad
            // follows the bound pass instead of requiring colour only.
            ensure!(ui.frame == recording.key() && ui.frame == pass.frame && !ui.restored && ui.output.is_some()
                && !pass.color_is_primary,
                "UI video quad is outside the ordinary pre-restore UI pass");
            let bound_depth = pass.depth.as_ref().map(|(t, _)| (t.binding().format, t.binding().title));
            let depth_format = recipe_depth_agreement(recipe, index, bound_depth.map(|(f, _)| f))?;
            ensure!(!depth_tests || bound_depth.is_some(),
                "depth state {} tests or writes depth/stencil, but the UI pass has no depth attachment", state.depth);
            let (output, access) = pass.color.as_ref().context("missing UI colour")?;
            let binding = output.binding();
            let output_view = binding.title;
            let depth_view = bound_depth.map_or(0, |(_, title)| title);
            check_quad_target(target, target_source, output_view, depth_view)?;
            let recipe_format = crate::vk_formats::engine_format_to_vk(recipe_key.title_format, 0)
                .context("recipe colour format")?.format;
            ensure!(binding.format == recipe_format && binding.samples == vk::SampleCountFlags::TYPE_1,
                "UI colour {:?} does not match recipe {recipe} format {recipe_format:?}", binding.format);
            ensure!(access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, "UI colour is not an attachment");
            // 051D9200's context block: viewport (0,0,W,H,0,1) over the bound extent.
            let extent = binding.extent;
            let (viewport, scissor) = ui_rectangles(
                [0.0, 0.0, extent.width as f32, extent.height as f32, 0.0, 1.0],
                [scissor.offset.x, scissor.offset.y, i32::try_from(scissor.extent.width)?, i32::try_from(scissor.extent.height)?],
                extent,
                vk::Rect2D { offset: vk::Offset2D::default(), extent },
            )?;
            let draw = route.draw(device, &memory, &QuadInputs {
                vertices: &vertices,
                transforms: &transforms,
                projection: &projection,
                source: &source,
                color_format: binding.format,
                depth_format,
                depth_key,
                stencil_reference: state.stencil_reference,
                blend,
                blend_constants: state.blend_constants.map(f32::from_bits),
                cull: raster.cull_mode,
                front_face: raster.front_face,
                viewport,
                scissor,
            })?;
            let output_image = *binding.image;
            let output_format = binding.format;
            let mut retained: Vec<Lease> = vec![];
            {
                let mut rec = Recording {
                    device,
                    command: recording.command_buffer(),
                    frame: recording.key().generation(),
                    key: Some(recording.key()),
                    dynamic_rendering: true,
                    retain: &mut |lease| {
                        retained.push(lease);
                        Ok(())
                    },
                };
                unsafe { draws::prepare_reads(&mut rec, image_base, &draw)? };
                // The Scaleform draw owner's scope: colour plus the combined
                // depth/stencil view when the pass binds one.
                let color_title = NonZeroUsize::new(output_view).context("UI colour without a title identity")?;
                let targets = ordinary_targets(&frame.commands, pass, color_title, NonZeroUsize::new(depth_view),
                    vk::Rect2D { offset: vk::Offset2D::default(), extent })?;
                unsafe {
                    record_attachment_scope(device, &frame.commands, recording, pass, &targets,
                        || draws::record_in_scope(&mut rec, &draw))?;
                }
            }

            frame.commands.retain(recording.key(), Arc::new(retained))?;
            // The thunk owns 081A8A40's entry; the engine site is its caller's call
            // (051D9200's draw, return ReturnRetailUiVideoFrameTextureDraw).
            sv_core::svtrace::emit("native.draw", |e| {
                e.site(call.return_elf as u64 - 5)
                    .chain(&[call.return_elf as u64])
                    .owner("bink.ui_video_quad")
                    .u("count", VERTEX_COUNT as u64)
                    .target(vk::Handle::as_raw(output_image), output_format.as_raw(), extent.width, extent.height)
                    .u("depth_format", depth_format.as_raw() as u64)
                    .x("source_backing", call.texture as u64)
                    .x("movie", u64::from(hash))
                    .u("variation", variation as u64)
                    .u("recipe", u64::from(recipe))
                    .pipeline(vk::Handle::as_raw(draw.pipeline))
                    .generation(recording.key().generation());
            });
            Ok(format!(
                "bink_ui_frame_bind movie={hash:08x} source_backing={:#x} source_view={record:#x}/{source_view:?} format={source_format:?} variation={variation} recipe={recipe} output={output_view:#x}/{output_image:?} recording={:?}",
                call.texture, recording.key(),
            ))
        })
    })?;
    // Stock sets TLS-0xA3C to 1 at 081A8B65 and back to 0 before returning.
    unsafe { (tls.sub(TLS_DRAW_FLAG) as *mut u32).write_unaligned(0) };
    witness(line);
    Ok(1)
}

// ------------------------------------------------------------------ export

/// 0 = stock replay (live context with a guest effect), 1 = served natively,
/// 2 = refused (the thunk traps after this function logged the reason).
///
/// # Safety
/// Byte-checked thunks pass the mapped image and the documented operands.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_ui_frame(
    image: *const u8,
    operation: u32,
    tls: *const u8,
    gprs: *const u64,
    vectors: *const u8,
    frame: *const usize,
) -> u32 {
    effect_bridge_result("UI video frame-texture quad", std::panic::AssertUnwindSafe(|| {
        ensure!(!image.is_null(), "missing image");
        match operation {
            op::STATE => unsafe { record_state(image, tls) },
            op::DRAW => unsafe { draw_quad(image, tls, gprs, vectors, frame) },
            other => bail!("unknown operation {other}"),
        }
    }))
    .unwrap_or(2)
}

#[cfg(test)]
#[path = "startup_bink_ui_frame_tests.rs"]
mod tests;
