//! Mode 15 / CS_BLIT_COLOUR, from the verified regular callback producer.

use super::{
    AttachmentAccess, COLOR, FrameCommands, FrameGeneration, RecordedRegularPass, RegularTargetView,
    color_access, image_dependency,
};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use sv_effects::startup_effect_semantics::EffectSemantics;
use sv_vkcore::vk_buffers::OwnedBuffer;
use crate::startup_regular_blit_state::{
    BLIT_COLOUR_VERTEX_STRIDE, UiRetailBlend, UiRetailRaster, blit_colour_attributes,
    blit_colour_constants, blit_colour_range, ui_rectangles,
};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

const VERTEX_BYTES: usize = BLIT_COLOUR_VERTEX_STRIDE as usize;

#[derive(Clone, Copy)]
pub struct RegularBlitSelection {
    /// 0x03946366.. and 0x011ECA02. Nonzero selects a null texture write.
    pub texture_semantic: Option<u16>,
    /// 0x039463.. and 0x011ECC48. Nonzero selects the 0x60-byte block.
    pub constant_semantic: Option<u16>,
    /// Selected VS ShaderSpecialRegs+0x18, before hardware draw encoding.
    draw_modifier: u64,
}

impl RegularBlitSelection {
    pub fn draw_enabled(self) -> bool {
        self.draw_modifier & 0xE000_0000 != 0
    }

    pub fn draw_modifier(self) -> u64 {
        self.draw_modifier
    }
}

pub fn resolve_regular_blit(
    readiness: &EffectReadiness,
    semantics: &EffectSemantics,
) -> Result<RegularBlitSelection> {
    let owner = readiness
        .effect("im")
        .context("missing mounted im effect")?;
    let technique = readiness
        .technique(owner, "CS_BLIT_COLOUR")
        .context("missing mode-15 technique")?;
    let pass = owner
        .pass(technique.ordinal, 0)
        .context("missing mode-15 variation")?;
    let vertex = StageId {
        family: 0,
        ordinal: 4,
    };
    let pixel = StageId {
        family: 1,
        ordinal: 33,
    };
    let bytes = readiness.catalog().bytes();
    ensure!(
        technique.ordinal == 38
            && pass.ordinal == 0x26
            && pass.side_indices == [None, Some(9), None, None]
            && bytes[pass.record.start + 0x0A] & 0x0F == 0
            && matches!(&pass.stages, PassStages::Graphics {
                vertex: vs, fragment: Some(ps), ..
            } if *vs == vertex && *ps == pixel),
        "unexpected mode-15 pass selection or fixed-state override"
    );
    let Some(SideSource::Inline(side)) = owner.side_records.get(9) else {
        bail!("missing selected mode-15 program binding recipe");
    };
    let side = &bytes[side.clone()];
    ensure!(
        side.len() == 0x20 && side[0x18..0x20] == [0xB6, 0xE9, 0x6F, 0x7E, 0, 4, 0, 0],
        "changed mode-15 constant mapping"
    );
    let stage = readiness
        .stage(vertex)
        .and_then(|stage| stage.program.as_ref())
        .context("missing mode-15 vertex program")?;
    let specials = &bytes[stage.reflection.specials.clone()];
    let modifier = specials
        .get(0x18..0x20)
        .context("missing mode-15 draw modifier")?;
    let lookup = |class, hash| semantics.lookup(class, hash).map(|id| id.value());
    Ok(RegularBlitSelection {
        texture_semantic: lookup(0, 0x2124_69A4),
        constant_semantic: lookup(3, 0x7E6F_E9B6),
        draw_modifier: u64::from_le_bytes(modifier.try_into()?),
    })
}

/// The guarded 0x0113CF60–0x0113CF6D zero stores and the literal loads at
/// 0x0113D0A3–0x0113D102. The caller must take the original mode-15 branch.
pub fn stock_regular_blit_inputs() -> ([u8; 0x60], [u8; 3 * VERTEX_BYTES]) {
    const WORDS: [u32; 18] = [
        0xBF80_0000,
        0x3F80_0000,
        0,
        u32::MAX,
        0,
        0,
        0xBF80_0000,
        0xBF80_0000,
        0,
        u32::MAX,
        0,
        0x3F80_0000,
        0x3F80_0000,
        0xBF80_0000,
        0,
        u32::MAX,
        0x3F80_0000,
        0x3F80_0000,
    ];
    let mut vertices = [0; 3 * VERTEX_BYTES];
    for (dst, word) in vertices.chunks_exact_mut(4).zip(WORDS) {
        dst.copy_from_slice(&word.to_le_bytes());
    }
    ([0; 0x60], vertices)
}

pub type RegularBlitShaders<'a> = &'a [Vec<u32>; 2];

pub struct RegularBlitDraw<'a> {
    pub selection: RegularBlitSelection,
    /// Producer-selected block (including an explicitly resolved prior binding
    /// if the title omitted a transfer). The 96-byte copy precedes the draw.
    pub constants: Option<&'a [u8; 0x60]>,
    pub vertices: &'a [u8; 3 * VERTEX_BYTES],
    pub title_color: usize,
    pub title_depth: usize,
    /// Live logical state after the color/depth rebind. The mode sets depth
    /// and stencil off and inherits these other controls from the context.
    pub viewport: [f32; 6],
    pub scissor: [i32; 4],
    pub blend: UiRetailBlend,
    pub blend_constants: [f32; 4],
    pub raster: UiRetailRaster,
    pub sample_mask: u32,
}

#[must_use = "retain through the recorded frame's fence or successful command buffer reset"]
pub struct RecordedRegularBlit {
    pub frame: FrameGeneration,
    _lease: Arc<dyn Send + Sync>,
}

/// Mode-15 pipelines keyed by everything `BlitPipeline::create` bakes in:
/// device, target format, sample mask, the retail blend recipe and a digest of
/// the lowered stage pair. The state is retail-constant on the menu path, so the
/// first draw builds once and every later draw reuses the pipeline instead of
/// compiling inside the frame. Recordings retain their `Arc` through the fence.
#[derive(Clone, PartialEq, Eq, Hash)]
struct BlitKey {
    device: u64,
    format: vk::Format,
    sample_mask: u32,
    blend: UiRetailBlend,
    shaders: u64,
}

static BLIT_PIPELINES: Mutex<Option<HashMap<BlitKey, Arc<BlitPipeline>>>> = Mutex::new(None);

fn shader_digest(shaders: RegularBlitShaders<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for code in shaders {
        code.hash(&mut hasher);
    }
    hasher.finish()
}

/// Drop the cached pipelines. Call while the device is idle, before destroying it.
pub fn retire_blit_pipelines() -> bool {
    BLIT_PIPELINES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some_and(|m| !m.is_empty())
}

/// The pipeline-affecting subset of [`RegularBlitDraw`].
#[derive(Clone, Copy)]
pub struct RegularBlitState {
    pub blend: UiRetailBlend,
    pub raster: UiRetailRaster,
    pub sample_mask: u32,
}

impl RegularBlitState {
    /// The retail mode-15 recipe at 0x0113CF82..: slot-zero blend off with
    /// write mask 15, raster preset [3,3,1,..] (fill, no cull for RECT_LIST) and
    /// the writer's inherited sample mask (`u64::MAX` truncated, the frame default).
    pub fn retail(sample_mask: u32) -> Self {
        Self {
            blend: UiRetailBlend { slot: [0, 0, 0, 0, 0, 0, 0, 15], context_mask: 15 },
            raster: UiRetailRaster([3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
            sample_mask,
        }
    }
}

impl RegularBlitDraw<'_> {
    pub fn pipeline_state(&self) -> RegularBlitState {
        RegularBlitState { blend: self.blend, raster: self.raster, sample_mask: self.sample_mask }
    }
}

unsafe fn blit_pipeline(
    device: &Device,
    format: vk::Format,
    shaders: RegularBlitShaders<'_>,
    draw: &RegularBlitState,
) -> Result<Arc<BlitPipeline>> {
    use ash::vk::Handle;
    let key = BlitKey {
        device: device.handle().as_raw(),
        format,
        sample_mask: draw.sample_mask,
        blend: draw.blend,
        shaders: shader_digest(shaders),
    };
    if let Some(hit) = BLIT_PIPELINES
        .lock()
        .map_err(|_| anyhow::anyhow!("mode-15 pipeline cache poisoned"))?
        .as_ref()
        .and_then(|m| m.get(&key))
    {
        return Ok(Arc::clone(hit));
    }
    // Build outside the lock; a racing builder's duplicate is dropped.
    // Round-25 witness (diagnostic, SKYLINEVICE_TRACE_WITNESS=1): the live key that
    // a prebuild_regular_blit caller must reproduce. Cache misses only.
    if std::env::var_os("SKYLINEVICE_TRACE_WITNESS").is_some_and(|v| v == "1") {
        use std::io::Write;
        let line = format!(
            "R25W pkg=g11 site=00000000 tag=regular_blit_pipeline_key src=native key=format={:?} sample_mask={:#x} blend_slot={:02x?} blend_mask={:#x} shaders={:#x}\n",
            key.format, key.sample_mask, key.blend.slot, key.blend.context_mask, key.shaders
        );
        let _ = std::io::stderr().lock().write_all(line.as_bytes());
    }
    let built = Arc::new(unsafe { BlitPipeline::create(device, format, shaders, draw)? });
    let mut guard = BLIT_PIPELINES
        .lock()
        .map_err(|_| anyhow::anyhow!("mode-15 pipeline cache poisoned"))?;
    Ok(Arc::clone(
        guard.get_or_insert_with(HashMap::new).entry(key).or_insert(built),
    ))
}

/// Build the mode-15 pipeline for the retail state before the first frame
/// records it (shader pair from `resolve_regular_blit` lowering, live blend and
/// sample-mask recipe from the context). Idempotent.
///
/// # Safety
/// `device` must be the live device the recorder will use.
pub unsafe fn prebuild_regular_blit(
    device: &Device,
    format: vk::Format,
    shaders: RegularBlitShaders<'_>,
    draw: &RegularBlitState,
) -> Result<()> {
    unsafe { blit_pipeline(device, format, shaders, draw) }.map(drop)
}


/// Optional native shader binder for the same validated mode-15 producer.
/// Called within the attachment scope with the typed constants and expanded
/// rectangle. Return everything that must outlive the recording.
pub type BlitRecorder<'a> = dyn FnMut(
    &Device, &vk::PhysicalDeviceMemoryProperties, super::RecordingFrame,
    vk::Format, vk::Viewport, vk::Rect2D, &RegularBlitDraw<'_>, &[u8], &[u8; 0x60],
) -> Result<Arc<dyn Send + Sync>> + 'a;

impl RegularTargetView<'_> {
    /// Record the verified offscreen mode-15 pass outside another rendering
    /// scope. None is the original disabled-draw arm. It touches no image.
    ///
    /// # Safety
    /// The caller owns this frame's graphics queue order and passes actual
    /// titled rebinds and resolved inherited state. The original mode-15
    /// depth/stencil disable and no-resolve/single-sample branch must hold.
    /// Keep the attachment pass and returned resources until fence retirement
    /// or command buffer reset, and publish final image state only on submit.
    pub unsafe fn record_regular_blit(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        memory: &vk::PhysicalDeviceMemoryProperties,
        shaders: Option<RegularBlitShaders<'_>>,
        draw: &RegularBlitDraw<'_>,
    ) -> Result<Option<RecordedRegularBlit>> {
        unsafe { self.record_regular_blit_with(commands, pass, memory, shaders, draw, None) }
    }

    /// Same checks and attachment effects with an optional shader backend.
    /// # Safety
    /// The caller and recorder satisfy `record_regular_blit`'s contract.
    pub unsafe fn record_regular_blit_with(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        memory: &vk::PhysicalDeviceMemoryProperties,
        shaders: Option<RegularBlitShaders<'_>>,
        draw: &RegularBlitDraw<'_>,
        mut recorder: Option<&mut BlitRecorder<'_>>,
    ) -> Result<Option<RecordedRegularBlit>> {
        pass.validate_rebind(commands, draw.title_color, draw.title_depth)?;
        if !draw.selection.draw_enabled() {
            return Ok(None);
        }
        let source = draw
            .constants
            .context("unresolved mode-15 constant binding")?;
        let vertices = rectangle_vertices(draw.vertices)?;
        let frame = commands.active().context("missing mode-15 recording")?;
        let command = frame.command_buffer();
        ensure!(
            !pass.color_is_primary,
            "mode 15 expects independent offscreen color"
        );
        let (owner, previous) = pass.color.as_mut().context("missing mode-15 color lease")?;
        owner.sync_access(previous)?;
        let target = owner.binding();
        ensure!(
            target.format == vk::Format::R8G8B8A8_UNORM
                && target.samples == vk::SampleCountFlags::TYPE_1
                && previous.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            "unsupported mode-15 color view or layout"
        );
        let render_area = vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: target.extent,
        };
        let (viewport, scissor) =
            ui_rectangles(draw.viewport, draw.scissor, target.extent, render_area)?;
        ensure!(
            draw.blend_constants.iter().all(|v| v.is_finite()),
            "invalid mode-15 blend constants"
        );
        let hand = if recorder.is_none() {
            let shaders = shaders.context("missing lowered mode-15 stage pair")?;
            let pipeline = unsafe { blit_pipeline(self.device, target.format, shaders, &draw.pipeline_state())? };
            let mut buffer = unsafe { OwnedBuffer::allocate(
                self.device, memory, vertices.len() as u64,
                vk::BufferUsageFlags::VERTEX_BUFFER, vk::MemoryPropertyFlags::HOST_VISIBLE,
            )? };
            unsafe { buffer.write_full(&vertices)? };
            Some(Arc::new((pipeline, buffer)))
        } else {
            None
        };
        // Depth/stencil was disabled at 0x0113CF82; its binding and lease
        // remain on the parent pass. It incurs no load, store or transition.
        let access = AttachmentAccess {
            layout: previous.layout,
            stage: COLOR,
            access: color_access(),
        };
        let color = vk::RenderingAttachmentInfo::default()
            .image_view(*target.view)
            .image_layout(access.layout)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE);
        let scope = vk::RenderingInfo::default()
            .render_area(render_area)
            .layer_count(1)
            .color_attachments(std::slice::from_ref(&color));
        unsafe {
            image_dependency(
                self.device,
                command,
                *target.image,
                target.range,
                *previous,
                access,
            );
            self.device.cmd_begin_rendering(command, &scope);
            let lease: Result<Arc<dyn Send + Sync>> = if let Some(record) = recorder.as_mut() {
                record(self.device, memory, frame, target.format, viewport, scissor, draw, &vertices, source)
            } else {
                let resources = hand.context("missing selected hand blit pipeline")?;
                let (pipeline, buffer) = &*resources;
                self.device.cmd_bind_pipeline(
                    command,
                    vk::PipelineBindPoint::GRAPHICS,
                    pipeline.pipeline,
                );
                self.device.cmd_set_viewport(command, 0, &[viewport]);
                self.device.cmd_set_scissor(command, 0, &[scissor]);
                self.device
                    .cmd_set_blend_constants(command, &draw.blend_constants);
                self.device.cmd_push_constants(
                    command,
                    pipeline.layout,
                    vk::ShaderStageFlags::FRAGMENT,
                    0,
                    blit_colour_constants(source),
                );
                self.device
                    .cmd_bind_vertex_buffers(command, 0, &[buffer.handle()], &[0]);
                self.device.cmd_draw(command, 6, 1, 0, 0);
                Ok(resources)
            };
            self.device.cmd_end_rendering(command);
            let lease = lease?;
            // Leave the selected color in attachment layout. Make the native
            // writes visible to an ensuing attachment scope on this recording.
            image_dependency(
                self.device,
                command,
                *target.image,
                target.range,
                access,
                access,
            );
            owner.record_access(previous, access)?;
            Ok(Some(RecordedRegularBlit { frame: frame.key(), _lease: lease }))
        }
    }
}

/// Expand the verified axis-aligned three-corner VGT RECT_LIST geometry,
/// whose only read interpolant is constant RGBA. Corner 1 is the shared
/// axis-aligned corner in this producer's order.
fn rectangle_vertices(input: &[u8; 3 * VERTEX_BYTES]) -> Result<[u8; 6 * VERTEX_BYTES]> {
    let (vertices, _) = input.as_chunks::<VERTEX_BYTES>();
    let scalar = |vertex: usize, offset: usize| {
        f32::from_le_bytes(vertices[vertex][offset..offset + 4].try_into().unwrap())
    };
    let xy = [0, 1, 2].map(|i| [scalar(i, 0), scalar(i, 4)]);
    ensure!(
        xy.iter().flatten().all(|v| v.is_finite())
            && xy[0][0] == xy[1][0]
            && xy[1][1] == xy[2][1]
            && xy[0][1] > xy[1][1]
            && xy[2][0] > xy[1][0]
            && (0..3).all(|i| scalar(i, 8).is_finite() && vertices[i][8..16] == vertices[0][8..16]),
        "unsupported mode-15 rectangle position, depth or color interpolation"
    );
    let mut corner = vertices[0];
    corner[..4].copy_from_slice(&xy[2][0].to_le_bytes());
    for off in [16, 20] {
        let v = scalar(0, off) + scalar(2, off) - scalar(1, off);
        ensure!(v.is_finite(), "unsupported mode-15 rectangle UV");
        corner[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    let mut expanded = [0; 6 * VERTEX_BYTES];
    for (dst, src) in expanded.chunks_exact_mut(VERTEX_BYTES).zip([
        &vertices[0],
        &vertices[1],
        &vertices[2],
        &vertices[0],
        &vertices[2],
        &corner,
    ]) {
        dst.copy_from_slice(src);
    }
    Ok(expanded)
}

struct BlitPipeline {
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
}

impl BlitPipeline {
    unsafe fn create(
        device: &Device,
        format: vk::Format,
        shaders: RegularBlitShaders<'_>,
        draw: &RegularBlitState,
    ) -> Result<Self> {
        // Validate the inherited filled raster key even though RECT_LIST
        // coverage is independent of triangle face culling. The pinned
        // reference also disables culling for RECT_LIST with a back-face key.
        draw.raster.cull()?;
        let blend = [draw.blend.attachment()?];
        let mut result = Self {
            device: device.clone(),
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
        };
        result.layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .push_constant_ranges(&[blit_colour_range()]),
                None,
            )
        }?;
        let binding = [vk::VertexInputBindingDescription::default()
            .stride(BLIT_COLOUR_VERTEX_STRIDE)
            .input_rate(vk::VertexInputRate::VERTEX)];
        let attributes = blit_colour_attributes();
        let vertex = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&binding)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let mask = [draw.sample_mask];
        let samples = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1)
            .sample_mask(&mask);
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[
            vk::DynamicState::VIEWPORT,
            vk::DynamicState::SCISSOR,
            vk::DynamicState::BLEND_CONSTANTS,
        ]);
        let formats = [format];
        let mut rendering =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let mut modules = ShaderModules {
            device,
            handles: [vk::ShaderModule::null(); 2],
        };
        for (dst, code) in modules.handles.iter_mut().zip(shaders) {
            *dst = unsafe {
                device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)
            }?;
        }
        let stages = [vk::ShaderStageFlags::VERTEX, vk::ShaderStageFlags::FRAGMENT].map(|stage| {
            let index = usize::from(stage == vk::ShaderStageFlags::FRAGMENT);
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .module(modules.handles[index])
                .name(c"main")
        });
        let info = vk::GraphicsPipelineCreateInfo::default()
            .layout(result.layout)
            .stages(&stages)
            .vertex_input_state(&vertex)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&samples)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .push_next(&mut rendering);
        result.pipeline = match unsafe {
            device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None)
        } {
            Ok(pipelines) => pipelines[0],
            Err((pipelines, err)) => {
                for pipeline in pipelines {
                    unsafe { device.destroy_pipeline(pipeline, None) };
                }
                return Err(err).context("create mode-15 blit pipeline");
            }
        };
        Ok(result)
    }
}

impl Drop for BlitPipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

struct ShaderModules<'a> {
    device: &'a Device,
    handles: [vk::ShaderModule; 2],
}

impl Drop for ShaderModules<'_> {
    fn drop(&mut self) {
        for handle in self.handles {
            unsafe { self.device.destroy_shader_module(handle, None) };
        }
    }
}
