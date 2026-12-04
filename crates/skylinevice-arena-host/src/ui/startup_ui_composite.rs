//! Package 12 (continued): the title's absent per-thread legacy render state
//! (`TLS-0x28`), the full-screen fade (`08C10070`) and the HDR composite
//! (`018E484E`) on the ordered menu path.
//!
//! Evidence (static, private IDA copy of `retail.i64`; nothing observed live):
//! * `TLS-0x28` is the legacy command/state context. Its fields read here are
//!   `+8` current command range, `+0x1222C` "bound color needs flush", the
//!   bound color list `+0x124D0/+0x1251C`, depth `+0x12510`, and the saved
//!   render-target stack `BF18A50 + 648*ctx[+0x12110]` pushed by `0648E6C0` and
//!   popped by `011DA9C0`. Every one of them is CPU bookkeeping for console
//!   command emission. The native frame does not own such a context.
//! * `018E4750..018E4764` admits the post-range path only when the low
//!   byte of the walker argument is zero and `(0E7BBBB4 | 0E7BBAAC) & 1`.
//!   `018E4826..018E4830` adds the UI predicate and clear cached secondary
//!   bit. Both output flags are zero on the retained single-output SDR path.
//!   For stable boolean flags on the primary route, arrival at `018E484E`
//!   into `02F5F0C0` implies its `0E7BBBB4 == 1` branch. That branch draws
//!   `SetRetailImDrawModeAndInputs(.., 5, ..)`, and the late-im selector byte 5
//!   is `CS_BLIT_UI_SDR_TO_BACKBUFFER` (technique 28, pass 28, VS 0:4,
//!   PS 1:23, side record 36), the HDR output blit. The SDR composite of the
//!   regular frame (`0113D213`) is `default_pos_cpv_tex` and is a different
//!   pass. This module therefore does not route `018E484E` to it.
//! * `08C10070` is a four-vertex `default_pos_cpv` rectangle strip (selector
//!   `RetailEarlyImDefaultPosCpvTechnique`, pass 0) over the whole bound color
//!   target. Its blend id is `HIWORD(0AF0AD80)`, the id the map warmup stores
//!   at `0363B432` for the SRC_ALPHA / ONE_MINUS_SRC_ALPHA recipe.

use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
    thread::ThreadId,
};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use super::super::super::{
    WORKER_CONTEXT, effect_bridge_result, regular_frame_admitted, with_effect_owner,
    with_startup_device,
};
use super::{record_load_scope, rendering_attachment, reuse_attachment};
use crate::startup_regular_pass::AttachmentAccess;
use crate::startup_callback_render::{
    PROGRESS_VERTEX_BYTES, PROGRESS_VERTEX_COUNT, ProgressPipeline, ProgressState,
    ProgressTransforms, ProgressVertices,
};
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameGeneration, RecordingFrame};
use crate::startup_ui_draw::ui_rectangles;

const SHIFT: usize = 0x1_0000;
// Guest globals, ELF VA (PE RVA = VA + SHIFT).
const FADE_VALUE: usize = 0x0AF0_AD7C; // f32, fade alpha in [0,1]
const FADE_RGB: usize = 0x0AF0_AD78; // u32, low 24 bits R | G << 8 | B << 16
const FADE_STATE: usize = 0x0AF0_AD80; // high word = blend id (byte 1 is the caller's gate)
const FADE_INIT_BLEND_ID: u16 = 0x01FF; // initializer 035990CB, not a registered id
const HDR_OUTPUT: usize = 0x0E7B_BBB4;
const SECONDARY_OUTPUT: usize = 0x0E7B_BAAC;
const SELECTED_OUTPUT_INDEX: usize = 0x0E7B_B968;
const ALTERNATE_OUTPUT_ARRAY: usize = 0x0E7B_BB68;
const SCENE_COLOR_VALID: usize = 0x0BF1_A5B8; // byte
const SCENE_COLOR: usize = 0x0BF1_A5C0; // qword, engine target object
const TRANSIENT_FLAG: usize = 0x0E7B_BBB3;
const TRANSIENT_MODE: usize = 0x0E38_4158;

/// Operations of the single export. The thunk supplies the exact stock site;
/// `p0..p3` are documented per operation.
pub(crate) mod op {
    /// `011F5120(ctx, range)`: p0 = range id.
    pub const RANGE: u32 = 0;
    /// Inline `if (flag == 1) flag = 0`. Returns the previous flag (0/1).
    pub const TAKE_DIRTY: u32 = 1;
    /// Inline test of `+0x1222C`, then `0648E6C0` push when set. Returns the
    /// previous flag (0/1).
    pub const PEEK_PUSH: u32 = 2;
    /// `011DA9C0(ctx)` restore of the pushed binding. Returns 0.
    pub const POP: u32 = 3;
    /// `053084E0` / `011EBD40 + 011EB9D0 + flag stores`: p0 = pointer to the
    /// color slot (may be null), p1 = depth object, p2 bit 0 = has color,
    /// bit 1 = request prepare, bit 2 = mark the target dirty. Returns 0.
    pub const BIND: u32 = 4;
    /// `08C10070`: p0 = title TLS pointer (`TLS + 0x1340`). Returns 0.
    pub const FADE: u32 = 5;
    /// `018E484E`: p0 = stock source, p1 = stock destination, p2 = TLS pointer.
    /// Currently always refuses after resolving the engine selection.
    pub const COMPOSITE_ALTERNATE: u32 = 6;
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Bound {
    color: usize,
    depth: usize,
}

/// Native replacement for the CPU fields of the absent legacy context.
#[derive(Debug, Default)]
struct ThreadRenderState {
    thread: Option<ThreadId>,
    frame: Option<FrameGeneration>,
    range: Option<u32>,
    dirty: bool,
    bound: Bound,
    saved: Vec<(Bound, bool)>,
}

impl ThreadRenderState {
    fn reset_for(&mut self, frame: FrameGeneration) -> Result<()> {
        if self.frame != Some(frame) {
            ensure!(
                self.saved.is_empty(),
                "native thread render state: unbalanced saved binding at frame change"
            );
            *self = Self {
                thread: self.thread,
                frame: Some(frame),
                ..Self::default()
            };
        }
        Ok(())
    }

    fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// `0648E6C0`: clear the flag and remember the old binding and flag.
    fn push(&mut self) {
        let old = self.take_dirty();
        self.saved.push((self.bound, old));
    }

    /// `011DA9C0`: restore the binding and the flag saved by the push.
    fn pop(&mut self) -> Result<()> {
        let (bound, dirty) = self
            .saved
            .pop()
            .context("restore without a saved render-target binding")?;
        self.bound = bound;
        self.dirty = dirty;
        Ok(())
    }

    fn bind(&mut self, color: usize, depth: usize, dirty: bool) {
        self.bound = Bound { color, depth };
        self.dirty |= dirty;
    }
}

thread_local! {
    static STATE: RefCell<ThreadRenderState> = RefCell::new(ThreadRenderState::default());
}

fn active_frame() -> Result<FrameGeneration> {
    WORKER_CONTEXT.with_borrow(|context| {
        let (owner, _) = context.binding.context("missing renderer binding")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_ref()
            .context("missing renderer frame")?;
        let active = frame.commands.active().context("no active recording")?;
        ensure!(frame.owner == owner, "frame belongs to another renderer");
        Ok(active.key())
    })
}

fn with_state<T>(work: impl FnOnce(&mut ThreadRenderState) -> Result<T>) -> Result<T> {
    let frame = active_frame()?;
    STATE.with_borrow_mut(|state| {
        let thread = std::thread::current().id();
        ensure!(
            state.thread.is_none_or(|owner| owner == thread),
            "native thread render state moved between threads"
        );
        state.thread = Some(thread);
        state.reset_for(frame)?;
        work(state)
    })
}

/// Windows TLS pointer is `TLS + 0x1340`; `TLS-0x28` is the legacy context.
unsafe fn context_absent(tls: *const u8) -> Result<()> {
    ensure!(!tls.is_null(), "missing title TLS");
    ensure!(
        unsafe { tls.sub(0x28).cast::<usize>().read_unaligned() } == 0,
        "a live legacy thread context exists"
    );
    Ok(())
}

/// # Safety
/// Byte-checked thunks call this with the exact stock-site operands. `image`
/// is the mapped retail image. `p0..p3` are documented per [`op`]. The result is
/// 0/1 for success (see each operation) or 2 for a refusal, which the thunk
/// turns into the focused trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_thread_render_state(
    image: *const u8,
    operation: u32,
    p0: usize,
    p1: usize,
    p2: usize,
    p3: usize,
) -> u32 {
    effect_bridge_result("native thread render state", || {
        ensure!(!image.is_null(), "missing image");
        unsafe { dispatch(image, operation, [p0, p1, p2, p3]) }
    })
    .unwrap_or(2)
}

unsafe fn dispatch(image: *const u8, operation: u32, p: [usize; 4]) -> Result<u32> {
    match operation {
        op::RANGE => with_state(|state| {
            state.range = Some(u32::try_from(p[0]).context("range id")?);
            Ok(0)
        }),
        op::TAKE_DIRTY => with_state(|state| Ok(u32::from(state.take_dirty()))),
        op::PEEK_PUSH => with_state(|state| {
            let dirty = state.dirty;
            if dirty {
                state.push();
            }
            Ok(u32::from(dirty))
        }),
        op::POP => with_state(|state| state.pop().map(|()| 0)),
        op::BIND => {
            let color = if p[2] & 1 != 0 && p[0] != 0 {
                unsafe { (p[0] as *const usize).read_unaligned() }
            } else {
                0
            };
            with_state(|state| {
                state.bind(color, p[1], p[2] & 4 != 0);
                Ok(0)
            })
        }
        op::FADE => {
            unsafe { context_absent(p[0] as *const u8)? };
            unsafe { record_fade(image) }?;
            Ok(0)
        }
        op::COMPOSITE_ALTERNATE => {
            unsafe { context_absent(p[2] as *const u8)? };
            unsafe { refuse_alternate_composite(image, p[0], p[1], p[2] as *const u8) }
        }
        _ => bail!("unknown thread render state operation {operation}"),
    }
}

// ---------------------------------------------------------------------------
// 018E484E: engine selection, then a precise refusal.
// ---------------------------------------------------------------------------

/// Engine choice at `018E4832..018E48B5`, from the live guest globals only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AlternateSource {
    /// `RendererAlternateOutputTargetArray[RendererSelectedOutputIndex]`
    /// when the secondary output is enabled. Unreachable at `018E484E`.
    SecondaryArray(u32),
    /// `BF1A5C0`, the selected scene color.
    SceneColor(usize),
    Null,
}

pub(crate) fn alternate_source(
    secondary: bool,
    scene_valid: bool,
    transient_flag: u8,
    transient_mode: u8,
    scene_color: usize,
    index: u32,
) -> AlternateSource {
    if secondary {
        AlternateSource::SecondaryArray(index)
    } else if scene_valid && (transient_flag != 1 || transient_mode == 1) {
        AlternateSource::SceneColor(scene_color)
    } else {
        AlternateSource::Null
    }
}

unsafe fn refuse_alternate_composite(
    image: *const u8,
    stock_source: usize,
    stock_destination: usize,
    tls: *const u8,
) -> Result<u32> {
    let byte = |va: usize| unsafe { image.add(va + SHIFT).read() };
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<usize>().read_unaligned() };
    let word = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    ensure!(
        unsafe { regular_frame_admitted(image) },
        "alternate composite outside an admitted regular frame"
    );
    // Native admission is deliberately narrower than the stock call site:
    // only the primary-route HDR case with no secondary output is diagnosed here.
    ensure!(
        byte(HDR_OUTPUT) & 1 == 1 && byte(SECONDARY_OUTPUT) & 1 == 0,
        "018E484E reached without the HDR output flag"
    );
    ensure!(
        stock_destination == 0,
        "alternate composite supplies a destination"
    );
    let source = alternate_source(
        false,
        byte(SCENE_COLOR_VALID) == 1,
        byte(TRANSIENT_FLAG),
        byte(TRANSIENT_MODE),
        qword(SCENE_COLOR),
        word(SELECTED_OUTPUT_INDEX),
    );
    ensure!(
        source == AlternateSource::SceneColor(stock_source),
        "stock composite source {stock_source:#x} disagrees with the engine selection {source:?}"
    );
    // Destination selection at 02F5F23C..02F5F264: HDR flag and transient mode
    // choose the scene-mode color when TLS-0x418 is set, else the primary table.
    let scene_mode_slot = unsafe { tls.sub(0x418).cast::<usize>().read_unaligned() };
    let destination = if byte(TRANSIENT_MODE) == 1 && scene_mode_slot != 0 {
        "scene-mode selected color"
    } else {
        "primary lease by title slot"
    };
    let _ = ALTERNATE_OUTPUT_ARRAY;
    bail!(
        "HDR composite at 018E484E is not lowered: source {stock_source:#x} -> {destination}; \
         late-im selector 5 is CS_BLIT_UI_SDR_TO_BACKBUFFER (technique 28, pass 28, VS 0:4, \
         PS 1:23, side 36) and its pixel program needs a lowering and HDR payload plumbing"
    )
}

// ---------------------------------------------------------------------------
// 08C10070: full-target fade rectangle.
// ---------------------------------------------------------------------------

/// Stock `08C10070` entry gate: no work unless the fade value is positive.
fn fade_alpha(fade: f32) -> Option<u8> {
    // ucomiss/jbe: NaN and values <= 0 return before any state is touched.
    (fade > 0.0).then(|| (fade * 255.0 + 0.5) as i32 as u32 as u8)
}

/// Four corners of the whole target in clip space, as a triangle strip. The
/// remaining records repeat the last corner: the extra strip triangles are
/// degenerate and rasterize nothing (the shared pipeline draws a fixed eight).
fn fade_vertices(rgb: u32, alpha: u8) -> [u8; PROGRESS_VERTEX_BYTES] {
    let rgba = (rgb & 0x00FF_FFFF) | (u32::from(alpha) << 24);
    let corners = [[-1.0f32, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
    let mut bytes = [0u8; PROGRESS_VERTEX_BYTES];
    for index in 0..PROGRESS_VERTEX_COUNT as usize {
        let [x, y] = corners[index.min(3)];
        let record = &mut bytes[index * 24..(index + 1) * 24];
        record[0..4].copy_from_slice(&x.to_le_bytes());
        record[4..8].copy_from_slice(&y.to_le_bytes());
        // z = 0 (stock writes zero at +8), color at +12, unused uv at +16.
        record[12..16].copy_from_slice(&rgba.to_le_bytes());
    }
    bytes
}

fn identity_transforms() -> ProgressTransforms {
    let mut a = [0u8; 64];
    for diagonal in 0..4 {
        a[(diagonal * 5) * 4..(diagonal * 5) * 4 + 4].copy_from_slice(&1.0f32.to_le_bytes());
    }
    ProgressTransforms { a, b: a }
}

/// SRC_ALPHA / ONE_MINUS_SRC_ALPHA colour and ONE / ZERO alpha, the recipe
/// the map warmup registers for this rectangle (`09C82920`, `09C961E8`).
pub(crate) fn fade_pipeline_state(
    attachment: &[vk::PipelineColorBlendAttachmentState; 1],
) -> vk::PipelineColorBlendStateCreateInfo<'_> {
    vk::PipelineColorBlendStateCreateInfo::default().attachments(attachment)
}

pub(crate) fn fade_blend_attachment() -> vk::PipelineColorBlendAttachmentState {
    vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)
}

pub(crate) fn build_fade_pipeline(
    device: &Device,
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    format: vk::Format,
) -> Result<ProgressPipeline> {
    if crate::startup_witness_trace::enabled() && crate::startup_witness_trace::first("fade_pipeline_format", format.as_raw() as u64) {
        crate::startup_witness_trace::emit("g11", 0, "fade_pipeline_format", format_args!("format={format:?}"));
    }
    let attachment = [fade_blend_attachment()];
    let blend = fade_pipeline_state(&attachment);
    // Raster preset 1: fill, no culling, no depth clamp (startup_output RETAIL_RASTER_DEFAULTS[1]).
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    // r51-s9: ProgressPipeline lowers im/default_pos_cpv by hand (sv-frame);
    // keep the build site on the shared sv-shader sample-contract rule.
    crate::startup_sv_pixel_binding::check_rasterization(
        &[crate::startup_sv_pixel_binding::ShaderOrigin::Hand("startup_callback_render::lower_program")],
        multisample.rasterization_samples,
    )?;
    unsafe {
        ProgressPipeline::new(
            device,
            readiness,
            &ProgressState {
                color_format: format,
                raster,
                multisample,
                blend,
            },
        )
    }
}

struct FadeBacking {
    _pipeline: Arc<ProgressPipeline>,
    _vertices: OwnedBuffer,
}

static FADE_PIPELINE: Mutex<Option<(vk::Device, Arc<ProgressPipeline>)>> = Mutex::new(None);

/// Build the fade pipeline before the first frame records it. The fade target
/// is statically the selected RGBA8 single-sample scene color (the recorder
/// refuses anything else), so the pipeline's only varying input is known.
/// Idempotent per device.
pub(crate) fn prebuild_fade_pipeline(
    device: &Device,
    readiness: &crate::startup_effect_readiness::EffectReadiness,
) -> Result<()> {
    let mut cache = FADE_PIPELINE
        .lock()
        .map_err(|_| anyhow::anyhow!("fade pipeline cache poisoned"))?;
    if cache.as_ref().is_none_or(|(owner, _)| *owner != device.handle()) {
        *cache = Some((
            device.handle(),
            Arc::new(build_fade_pipeline(device, readiness, vk::Format::R8G8B8A8_UNORM)?),
        ));
    }
    Ok(())
}

/// Record one fade rectangle into the already-open load/store scope's color.
///
/// # Safety
/// Outside rendering on `frame`; `image`/`view` are the single-sample RGBA8
/// color whose tracked access is `access`. The returned backing must be kept
/// until the frame's fence (or reset).
pub(crate) unsafe fn record_fade_quad(
    device: &Device,
    pipeline: &ProgressPipeline,
    frame: RecordingFrame,
    image: vk::Image,
    view: vk::ImageView,
    range: vk::ImageSubresourceRange,
    extent: vk::Extent2D,
    access: &mut AttachmentAccess,
    vertices: ProgressVertices,
    viewport: vk::Viewport,
    scissor: vk::Rect2D,
) -> Result<()> {
    let next = AttachmentAccess {
        layout: access.layout,
        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
    };
    ensure!(
        access.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        "fade color is not an attachment"
    );
    let attachment = [rendering_attachment(view, next.layout)];
    let scope = vk::RenderingInfo::default()
        .layer_count(1)
        .render_area(vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent,
        })
        .color_attachments(&attachment);
    unsafe {
        record_load_scope(
            device,
            frame.command_buffer(),
            &[reuse_attachment(image, range, *access, next)],
            &scope,
            || pipeline.record(frame, vertices, &identity_transforms(), viewport, scissor),
        )?;
    }
    *access = next;
    Ok(())
}

unsafe fn record_fade(image: *const u8) -> Result<()> {
    let qword = |va: usize| unsafe { image.add(va + SHIFT).cast::<u32>().read_unaligned() };
    ensure!(
        unsafe { regular_frame_admitted(image) },
        "fade outside an admitted regular frame"
    );
    let fade = f32::from_bits(qword(FADE_VALUE));
    let Some(alpha) = fade_alpha(fade) else {
        return Ok(()); // stock: jbe 08C10CC4, nothing drawn or touched
    };
    let state = qword(FADE_STATE);
    let blend_id = (state >> 16) as u16;
    ensure!(
        blend_id != FADE_INIT_BLEND_ID,
        "fade blend id {blend_id:#06x} was never registered by the map warmup"
    );
    let scene = unsafe {
        image
            .add(SCENE_COLOR + SHIFT)
            .cast::<usize>()
            .read_unaligned()
    };
    let bound = STATE.with_borrow(|state| state.bound);
    ensure!(
        bound.color != 0 && bound.depth == 0 && bound.color == scene,
        "fade target {:#x} is not the engine's selected scene color {scene:#x}",
        bound.color
    );
    let rgb = qword(FADE_RGB);

    let memory = with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
    })?;
    let readiness = with_effect_owner(|archive, owner| {
        let effects = archive
            .composition.effects
            .as_ref()
            .context("missing mounted effects")?;
        ensure!(
            effects.renderer == owner,
            "effects belong to another renderer"
        );
        Ok(Arc::clone(&effects.readiness))
    })?;
    with_startup_device(|_, _, device| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context.first_frame.as_mut().context("missing fade frame")?;
            let recording = frame.commands.active().context("no active recording")?;
            let scissor = frame.pending_scissor;
            let pass = frame
                .regular_pass
                .as_mut()
                .context("missing selected pass")?;
            let ui = frame.regular_ui.as_ref().context("missing regular UI")?;
            ensure!(
                ui.frame == recording.key()
                    && ui.frame == pass.frame
                    && !ui.restored
                    && ui.output.is_some()
                    && !pass.color_is_primary,
                "fade is outside the ordinary pre-restore UI pass"
            );
            let (target, access) = pass.color.as_mut().context("missing fade color")?;
            let binding = target.binding();
            ensure!(
                std::ptr::from_ref(binding.view).addr() == bound.color
                    && binding.format == vk::Format::R8G8B8A8_UNORM
                    && binding.samples == vk::SampleCountFlags::TYPE_1,
                "fade bound color is not the selected RGBA8 target"
            );
            let (viewport, scissor) = ui_rectangles(
                [
                    0.0,
                    0.0,
                    binding.extent.width as f32,
                    binding.extent.height as f32,
                    0.0,
                    1.0,
                ],
                [
                    scissor.offset.x,
                    scissor.offset.y,
                    i32::try_from(scissor.extent.width)?,
                    i32::try_from(scissor.extent.height)?,
                ],
                binding.extent,
                vk::Rect2D {
                    offset: vk::Offset2D::default(),
                    extent: binding.extent,
                },
            )?;
            let pipeline = {
                let mut cache = FADE_PIPELINE
                    .lock()
                    .map_err(|_| anyhow::anyhow!("fade pipeline cache poisoned"))?;
                if cache
                    .as_ref()
                    .is_none_or(|(owner, _)| *owner != device.handle())
                {
                    *cache = Some((
                        device.handle(),
                        Arc::new(build_fade_pipeline(device, &readiness, binding.format)?),
                    ));
                }
                Arc::clone(&cache.as_ref().expect("fade pipeline").1)
            };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    PROGRESS_VERTEX_BYTES as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?
            };
            unsafe { buffer.write_full(&fade_vertices(rgb, alpha))? };
            let slice = ProgressVertices {
                buffer: buffer.handle(),
                offset: 0,
                size: PROGRESS_VERTEX_BYTES as u64,
            };
            unsafe {
                record_fade_quad(
                    device,
                    &pipeline,
                    recording,
                    *binding.image,
                    *binding.view,
                    binding.range,
                    binding.extent,
                    access,
                    slice,
                    viewport,
                    scissor,
                )?;
            }
            // Stock 08C10070 ends with the legacy target marked dirty by its caller;
            // the native binding already is, and the vertex buffer lives to the fence.
            frame.commands.retain(
                recording.key(),
                Arc::new(FadeBacking {
                    _pipeline: pipeline,
                    _vertices: buffer,
                }),
            )?;
            Ok(())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_pop_restores_binding_and_flag() {
        let mut state = ThreadRenderState::default();
        state.bind(0x10, 0, true);
        assert!(state.dirty);
        state.push(); // 0648E6C0 clears the flag and saves the old one
        assert!(!state.dirty);
        state.bind(0x20, 0, true);
        state.pop().unwrap(); // 011DA9C0
        assert_eq!(
            state.bound,
            Bound {
                color: 0x10,
                depth: 0
            }
        );
        assert!(state.dirty);
        assert!(state.pop().is_err(), "restore without push must refuse");
    }

    #[test]
    fn take_dirty_matches_inline_flag_clear() {
        let mut state = ThreadRenderState::default();
        assert!(!state.take_dirty());
        state.bind(1, 0, true);
        assert!(state.take_dirty());
        assert!(!state.take_dirty());
    }

    #[test]
    fn fade_gate_and_alpha_follow_stock() {
        assert_eq!(fade_alpha(0.0), None);
        assert_eq!(fade_alpha(-1.0), None);
        assert_eq!(fade_alpha(f32::NAN), None);
        assert_eq!(fade_alpha(1.0), Some(255));
        assert_eq!(fade_alpha(0.5), Some(128)); // 127.5 + 0.5 = 128.0
        assert_eq!(fade_alpha(0.001), Some(0));
    }

    #[test]
    fn fade_vertices_are_a_quad_plus_degenerate_padding() {
        let bytes = fade_vertices(0xFF_8040_20, 0x80);
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let color = |index: usize| {
            u32::from_le_bytes(bytes[index * 24 + 12..index * 24 + 16].try_into().unwrap())
        };
        assert_eq!([float(0), float(4)], [-1.0, -1.0]);
        assert_eq!([float(24), float(28)], [1.0, -1.0]);
        assert_eq!([float(48), float(52)], [-1.0, 1.0]);
        for index in 3..8 {
            assert_eq!([float(index * 24), float(index * 24 + 4)], [1.0, 1.0]);
        }
        // Only the low 24 color bits and the computed alpha are used.
        assert_eq!(color(0), 0x80_80_40_20);
    }

    #[test]
    fn alternate_source_follows_018e4832() {
        use AlternateSource::*;
        assert_eq!(alternate_source(true, true, 0, 0, 7, 3), SecondaryArray(3));
        assert_eq!(alternate_source(false, true, 0, 0, 7, 3), SceneColor(7));
        assert_eq!(alternate_source(false, true, 1, 0, 7, 3), Null);
        assert_eq!(alternate_source(false, true, 1, 1, 7, 3), SceneColor(7));
        assert_eq!(alternate_source(false, false, 0, 1, 7, 3), Null);
    }

    struct Gpu {
        instance: ash::Instance,
        device: Option<Device>,
        image: vk::Image,
        view: vk::ImageView,
        image_memory: vk::DeviceMemory,
        buffer: vk::Buffer,
        buffer_memory: vk::DeviceMemory,
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    device.destroy_buffer(self.buffer, None);
                    device.free_memory(self.buffer_memory, None);
                    device.destroy_image_view(self.view, None);
                    device.destroy_image(self.image, None);
                    device.free_memory(self.image_memory, None);
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    /// RTX fixture: the real `default_pos_cpv` pair lowered from the mounted
    /// FXDB, the real fade recorder, pixel readback. Needs
    /// SKYLINEVICE_UI_FIXTURE_FXDB (the mounted `sga_ps5_final_init.fxdb`).
    #[test]
    fn fade_rectangle_blends_and_respects_scissor_on_the_real_device() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_zero};
        use crate::startup_effect_readiness::EffectReadiness;
        let Some(path) = std::env::var_os("SKYLINEVICE_UI_FIXTURE_FXDB") else {
            eprintln!("fade fixture skipped: SKYLINEVICE_UI_FIXTURE_FXDB is not set");
            return Ok(());
        };
        let bytes = std::fs::read(path)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = decode_mode_zero(
            MountedMember {
                expected_path: name,
                opened_path: name,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?;
        let readiness = EffectReadiness::build_for_effect(Arc::new(catalog), false, "im")?;
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let mut gpu = Gpu {
                instance: entry.create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )?,
                device: None,
                image: vk::Image::null(),
                view: vk::ImageView::null(),
                image_memory: vk::DeviceMemory::null(),
                buffer: vk::Buffer::null(),
                buffer_memory: vk::DeviceMemory::null(),
            };
            let instance = &gpu.instance;
            let (physical, family) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|p| {
                    instance
                        .get_physical_device_queue_family_properties(p)
                        .iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                        .map(|family| (p, family as u32))
                })
                .context("no Vulkan graphics device")?;
            eprintln!(
                "fade Vulkan fixture: {}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()?
                    .to_string_lossy()
            );
            let mem = instance.get_physical_device_memory_properties(physical);
            let mut features = vk::PhysicalDeviceVulkan13Features::default()
                .dynamic_rendering(true)
                .synchronization2(true);
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            gpu.device = Some(
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut features),
                    None,
                )?,
            );
            let device = gpu.device.as_ref().unwrap();
            let choose = |req: vk::MemoryRequirements, flags| -> Result<_> {
                let index = (0..mem.memory_type_count)
                    .find(|&i| {
                        req.memory_type_bits & (1 << i) != 0
                            && mem.memory_types[i as usize].property_flags.contains(flags)
                    })
                    .context("fixture memory type unavailable")?;
                Ok(device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )?)
            };
            let format = vk::Format::R8G8B8A8_UNORM;
            let extent = vk::Extent2D {
                width: 3,
                height: 1,
            };
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            gpu.image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: 3,
                        height: 1,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(
                        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                    ),
                None,
            )?;
            gpu.image_memory = choose(
                device.get_image_memory_requirements(gpu.image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            device.bind_image_memory(gpu.image, gpu.image_memory, 0)?;
            gpu.view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(gpu.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(range),
                None,
            )?;
            gpu.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(12)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            gpu.buffer_memory = choose(
                device.get_buffer_memory_requirements(gpu.buffer),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(gpu.buffer, gpu.buffer_memory, 0)?;

            let pipeline = Arc::new(build_fade_pipeline(device, &readiness, format)?);
            let mut commands = crate::startup_frame_commands::FrameCommands::new(
                device,
                device.get_device_queue(family, 0),
                family,
            )?;
            let frame = commands.begin(8)?.context("fixture recording busy")?;
            let command = frame.command_buffer();
            let color = AttachmentAccess {
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access: vk::AccessFlags2::COLOR_ATTACHMENT_READ
                    | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            };
            let area = vk::Rect2D::default().extent(extent);
            // Engine-owned prior content: opaque blue.
            let init = [rendering_attachment(gpu.view, color.layout)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.0, 0.0, 1.0, 1.0],
                    },
                })];
            let init_scope = vk::RenderingInfo::default()
                .layer_count(1)
                .render_area(area)
                .color_attachments(&init);
            let undefined = AttachmentAccess {
                layout: vk::ImageLayout::UNDEFINED,
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
            };
            record_load_scope(
                device,
                command,
                &[reuse_attachment(gpu.image, range, undefined, color)],
                &init_scope,
                || Ok(()),
            )?;
            let mut access = color;
            let mut backing = Vec::new();
            for (rgb, alpha, scissor) in [
                // red at alpha 0x80 over the first two pixels
                (
                    0x0000_00FFu32,
                    0x80u8,
                    vk::Rect2D {
                        offset: vk::Offset2D { x: 0, y: 0 },
                        extent: vk::Extent2D {
                            width: 2,
                            height: 1,
                        },
                    },
                ),
                // opaque green on the last pixel only
                (
                    0x0000_FF00u32,
                    0xFFu8,
                    vk::Rect2D {
                        offset: vk::Offset2D { x: 2, y: 0 },
                        extent: vk::Extent2D {
                            width: 1,
                            height: 1,
                        },
                    },
                ),
            ] {
                let mut buffer = OwnedBuffer::allocate(
                    device,
                    &mem,
                    PROGRESS_VERTEX_BYTES as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                buffer.write_full(&fade_vertices(rgb, alpha))?;
                let slice = ProgressVertices {
                    buffer: buffer.handle(),
                    offset: 0,
                    size: PROGRESS_VERTEX_BYTES as u64,
                };
                let viewport = vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: 3.0,
                    height: 1.0,
                    min_depth: 0.0,
                    max_depth: 1.0,
                };
                record_fade_quad(
                    device,
                    &pipeline,
                    frame,
                    gpu.image,
                    gpu.view,
                    range,
                    extent,
                    &mut access,
                    slice,
                    viewport,
                    scissor,
                )?;
                backing.push(buffer);
            }
            let copy = AttachmentAccess {
                layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                stage: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_READ,
            };
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&[reuse_attachment(gpu.image, range, access, copy)]),
            );
            device.cmd_copy_image_to_buffer(
                command,
                gpu.image,
                copy.layout,
                gpu.buffer,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: 3,
                        height: 1,
                        depth: 1,
                    })],
            );
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COPY)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)]),
            );
            let submitted = commands.submit(frame.key(), vk::SubmitInfo::default())?;
            ensure!(
                commands.wait_complete(submitted, u64::MAX)?,
                "fixture GPU did not complete"
            );
            let mapped =
                device.map_memory(gpu.buffer_memory, 0, 12, vk::MemoryMapFlags::empty())?;
            let pixels = mapped.cast::<[u8; 12]>().read();
            device.unmap_memory(gpu.buffer_memory);
            drop(backing);
            eprintln!("fade Vulkan readback: {pixels:?}");
            let near = |got: u8, want: u8| got.abs_diff(want) <= 1;
            // SRC_ALPHA / ONE_MINUS_SRC_ALPHA, alpha = ONE / ZERO.
            assert!(
                near(pixels[0], 128)
                    && pixels[1] == 0
                    && near(pixels[2], 127)
                    && near(pixels[3], 128),
                "{pixels:?}"
            );
            assert!(
                near(pixels[4], 128)
                    && pixels[5] == 0
                    && near(pixels[6], 127)
                    && near(pixels[7], 128),
                "{pixels:?}"
            );
            // Scissor: the third pixel took only the later opaque green.
            assert_eq!(&pixels[8..12], &[0, 255, 0, 255]);
            Ok(())
        }
    }
}
