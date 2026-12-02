//! Ordinary prepared UI draws. The caller follows the title's original pass
//! ordering and resolves the original resource identities before recording.

use std::{any::Any, collections::HashMap, num::NonZeroUsize, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame, SubmittedFrame};
use crate::startup_ui_material::{
    UiMaterial, UiMaterialBindings, UiMaterialInput, UiMaterialPipeline, lower_ui_program,
    resolve_ui_material,
};
use crate::startup_ui_mesh::{UiIndexedDraw, UiMeshCacheEntry, UiMeshFrame, UiVertexLayout};

/// Recipe at batch +0x30. Read stride at +0 and the terminated offset/code
/// array through +8, as 0x0222a6f0 does. `fetch_format` is the matched live
/// position declaration, whose numeric conversion must agree with the bytes.
pub(crate) struct UiRetailVertex<'a> {
    pub stride: u32,
    pub rows: &'a [[u32; 2]],
    pub fetch_format: vk::Format,
}

impl UiRetailVertex<'_> {
    fn position(&self) -> Result<(vk::Format, u32)> {
        ensure!(
            self.rows.last().is_some_and(|row| row[1] == 0)
                && self.rows[..self.rows.len() - 1]
                    .iter()
                    .all(|row| row[1] != 0),
            "invalid UI vertex recipe terminator"
        );
        let mut positions = self.rows.iter().filter(|row| row[1] & 0xff00 == 0x100);
        let &[offset, code] = positions.next().context("UI recipe lacks position")?;
        ensure!(positions.next().is_none(), "ambiguous UI position field");
        // 0x0222a970 sign-extends 0x132 to two float32 values for 0x162.
        // Keep the declaration check on both arms because a signed fetch
        // must pass unnormalized values to the float2 shader input.
        let (format, size, alignment) = match code {
            0x162 => (vk::Format::R32G32_SFLOAT, 8, 4),
            0x132 => (vk::Format::R16G16_SSCALED, 4, 2),
            _ => bail!("unsupported UI position code {code:#x}"),
        };
        ensure!(
            self.fetch_format == format
                && offset % alignment == 0
                && self.stride % alignment == 0
                && offset
                    .checked_add(size)
                    .is_some_and(|end| end <= self.stride),
            "UI position fetch does not match packed bytes"
        );
        Ok((format, offset))
    }
}

/// Slot-zero logical recipe from 0x0135d470 (+4..+0xb), after selection by
/// the render owner and linked pass. `context_mask` is the target-zero nibble
/// of the independent write enable at context +0x12210.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct UiRetailBlend {
    pub slot: [u8; 8],
    pub context_mask: u8,
}

impl UiRetailBlend {
    pub(crate) fn attachment(self) -> Result<vk::PipelineColorBlendAttachmentState> {
        let [enable, src, dst, op, src_a, dst_a, op_a, mask] = self.slot;
        ensure!(
            enable <= 1 && (self.context_mask | mask) <= 15,
            "invalid UI blend enable or write mask"
        );
        let state = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(
                mask & self.context_mask,
            )))
            .blend_enable(enable == 1);
        if enable == 0 {
            return Ok(state);
        }
        let factor = |raw| -> Result<_> {
            use vk::BlendFactor as F;
            Ok(match raw {
                1 | 12 | 13 => F::ZERO,
                2 => F::ONE,
                3 => F::SRC_COLOR,
                4 => F::ONE_MINUS_SRC_COLOR,
                5 => F::SRC_ALPHA,
                6 => F::ONE_MINUS_SRC_ALPHA,
                7 => F::DST_ALPHA,
                8 => F::ONE_MINUS_DST_ALPHA,
                9 => F::DST_COLOR,
                10 => F::ONE_MINUS_DST_COLOR,
                11 => F::SRC_ALPHA_SATURATE,
                14 => F::CONSTANT_COLOR,
                15 => F::ONE_MINUS_CONSTANT_COLOR,
                _ => bail!("unsupported UI blend factor {raw}"),
            })
        };
        let operation = |raw| -> Result<_> {
            use vk::BlendOp as O;
            Ok(match raw {
                1 => O::ADD,
                2 => O::SUBTRACT,
                3 => O::REVERSE_SUBTRACT,
                4 => O::MIN,
                5 => O::MAX,
                _ => bail!("unsupported UI blend op {raw}"),
            })
        };
        Ok(state
            .src_color_blend_factor(factor(src)?)
            .dst_color_blend_factor(factor(dst)?)
            .color_blend_op(operation(op)?)
            .src_alpha_blend_factor(factor(src_a)?)
            .dst_alpha_blend_factor(factor(dst_a)?)
            .alpha_blend_op(operation(op_a)?))
    }
}

/// Key passed to 0x02f34470 plus the independently published test reference
/// from context +0x12218. The key stays scoped to the real selected target.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct UiRetailDepthStencil(pub [u8; 24]);

impl UiRetailDepthStencil {
    fn state(
        self,
        depth: vk::Format,
        stencil: vk::Format,
    ) -> Result<vk::PipelineDepthStencilStateCreateInfo<'static>> {
        let k = self.0;
        ensure!(
            k[..2].iter().all(|&b| b <= 1)
                && k[3] <= 1
                && k[14] == 0
                && k[15] == 0
                && k[16..22] == [0; 6],
            "unsupported UI depth/stencil key"
        );
        ensure!(
            depth != vk::Format::UNDEFINED || k[..2] == [0, 0],
            "UI depth operation lacks a depth view"
        );
        ensure!(
            stencil != vk::Format::UNDEFINED || k[3] == 0,
            "UI stencil test lacks a stencil view"
        );
        let compare = |value: u8| -> Result<_> {
            ensure!(
                (1..=8).contains(&value),
                "unsupported UI compare code {value}"
            );
            Ok(vk::CompareOp::from_raw(i32::from(value) - 1))
        };
        let mut state = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(k[0] != 0)
            .depth_write_enable(k[1] != 0)
            .stencil_test_enable(k[3] != 0);
        if k[0] != 0 {
            state = state.depth_compare_op(compare(k[2])?);
        }
        if k[3] != 0 {
            let op = |code| -> Result<_> {
                Ok(match code {
                    1 => vk::StencilOp::KEEP,
                    3 => vk::StencilOp::REPLACE,
                    _ => bail!("unsupported UI stencil opcode {code}"),
                })
            };
            let face = vk::StencilOpState::default()
                .compare_mask(u32::from(k[4]))
                .write_mask(u32::from(k[5]))
                .fail_op(op(k[6])?)
                .depth_fail_op(op(k[7])?)
                .pass_op(op(k[8])?)
                .compare_op(compare(k[9])?);
            state = state.front(face).back(face);
        }
        Ok(state)
    }
}

/// Selected logical raster key passed to 0x02f35760. Accept the two verified
/// filled presets with unclamped depth, zero bias and first provoking vertex.
pub(crate) struct UiRetailRaster(pub [u8; 16]);

impl UiRetailRaster {
    pub(crate) fn cull(&self) -> Result<vk::CullModeFlags> {
        match self.0 {
            [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::NONE),
            [3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::BACK),
            _ => bail!("unsupported UI raster key"),
        }
    }
}

/// Pass scope and lifetime already selected by the render graph. The view and
/// format are the exact active attachments, including any depth/stencil view.
pub(crate) struct UiPassTargets {
    pub title_color: NonZeroUsize,
    pub title_depth_stencil: Option<NonZeroUsize>,
    pub color_image: vk::Image,
    pub color: vk::ImageView,
    pub color_format: vk::Format,
    pub depth: vk::ImageView,
    pub depth_format: vk::Format,
    pub stencil: vk::ImageView,
    pub stencil_format: vk::Format,
    pub depth_stencil_image: vk::Image,
    pub extent: vk::Extent2D,
    pub samples: vk::SampleCountFlags,
    pub render_area: vk::Rect2D,
    pub keep_alive: Arc<dyn Any>,
}

/// Resolve fill +0x20 and the effective sampler selected using fill +0x24.
/// The native image view must preserve the format/routing and sample semantics.
pub(crate) struct UiSampledView {
    pub title_texture: NonZeroUsize,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub sampler: vk::Sampler,
    pub layout: vk::ImageLayout,
    pub view_type: vk::ImageViewType,
    pub aspect: vk::ImageAspectFlags,
    pub samples: vk::SampleCountFlags,
    /// Validate from the same native image/sampler creation records.
    pub float_sampled: bool,
    pub unnormalized_coordinates: bool,
    pub compare_sampler: bool,
    pub keep_alive: Arc<dyn Any>,
}

pub(crate) struct UiDrawState<'a> {
    pub vertex: UiRetailVertex<'a>,
    pub blend: UiRetailBlend,
    pub blend_constants: [f32; 4],
    pub depth_stencil: UiRetailDepthStencil,
    pub stencil_reference: u32,
    pub raster: UiRetailRaster,
    pub topology: vk::PrimitiveTopology,
    pub primitive_restart: bool,
    pub sample_mask: u32,
    pub alpha_to_coverage: bool,
    pub alpha_to_one: bool,
    pub sample_shading: bool,
    /// Pending origin, size, min/max depth at context +0x121e8.
    pub viewport: [f32; 6],
    /// Pending x/y/width/height at context +0x12200.
    pub scissor: [i32; 4],
    pub title_color: NonZeroUsize,
    pub title_depth_stencil: Option<NonZeroUsize>,
    pub title_texture: Option<NonZeroUsize>,
}

impl UiDrawState<'_> {
    fn rectangles(&self, targets: &UiPassTargets) -> Result<(vk::Viewport, vk::Rect2D)> {
        ui_rectangles(
            self.viewport,
            self.scissor,
            targets.extent,
            targets.render_area,
        )
    }
}

pub(crate) fn ui_rectangles(
    pending_viewport: [f32; 6],
    pending_scissor: [i32; 4],
    extent: vk::Extent2D,
    area: vk::Rect2D,
) -> Result<(vk::Viewport, vk::Rect2D)> {
    let [x, y, width, height, min_depth, max_depth] = pending_viewport;
    ensure!(
        pending_viewport.iter().all(|x| x.is_finite())
            && x >= 0.0
            && y >= 0.0
            && (0.0..=1.0).contains(&min_depth)
            && (0.0..=1.0).contains(&max_depth),
        "unsupported UI viewport"
    );
    // 0x0012a87e rounds the nonnegative origin and extent independently.
    let [x, y, width, height] = [x, y, width, height].map(|v| (v + 0.5).trunc());
    ensure!(
        width > 0.0
            && height > 0.0
            && x + width <= extent.width as f32
            && y + height <= extent.height as f32,
        "UI viewport exceeds target extent"
    );
    let viewport = vk::Viewport {
        x,
        y: y + height,
        width,
        height: -height,
        min_depth,
        max_depth,
    };
    let [sx, sy, sw, sh] = pending_scissor;
    let left = i64::from(area.offset.x);
    let top = i64::from(area.offset.y);
    let right = left + i64::from(area.extent.width);
    let bottom = top + i64::from(area.extent.height);
    ensure!(
        left >= 0
            && top >= 0
            && right <= i64::from(extent.width)
            && bottom <= i64::from(extent.height)
            && sw >= 0
            && sh >= 0,
        "invalid UI scissor or render area"
    );
    let x = i64::from(sx).clamp(left, right);
    let y = i64::from(sy).clamp(top, bottom);
    let right = (i64::from(sx) + i64::from(sw)).clamp(x, right);
    let bottom = (i64::from(sy) + i64::from(sh)).clamp(y, bottom);
    Ok((
        viewport,
        vk::Rect2D {
            offset: vk::Offset2D {
                x: x as i32,
                y: y as i32,
            },
            extent: vk::Extent2D {
                width: (right - x) as u32,
                height: (bottom - y) as u32,
            },
        },
    ))
}

#[derive(Eq, Hash, PartialEq)]
struct PipelineKey {
    textured: bool,
    stride: u32,
    position: (vk::Format, u32),
    blend: UiRetailBlend,
    depth_stencil: UiRetailDepthStencil,
    cull: vk::CullModeFlags,
    topology: vk::PrimitiveTopology,
    formats: [vk::Format; 3],
    samples: vk::SampleCountFlags,
    sample_mask: u32,
}

struct Pipeline {
    device: Device,
    pipeline: Option<UiMaterialPipeline>,
    layout: vk::PipelineLayout,
    sampler_layout: vk::DescriptorSetLayout,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.pipeline.take();
        unsafe {
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.sampler_layout, None);
        }
    }
}

pub(crate) struct UiDrawPipelines {
    device: Device,
    entries: HashMap<PipelineKey, Arc<Pipeline>>,
}

impl UiDrawPipelines {
    pub(crate) fn new(device: &Device) -> Self {
        Self {
            device: device.clone(),
            entries: HashMap::new(),
        }
    }

    unsafe fn prepare(
        &mut self,
        key: PipelineKey,
        material: &UiMaterial<'_, Arc<UiSampledView>>,
        vertex: &UiVertexLayout<'_>,
        blend: vk::PipelineColorBlendAttachmentState,
        depth: &vk::PipelineDepthStencilStateCreateInfo<'_>,
    ) -> Result<Arc<Pipeline>> {
        if let Some(entry) = self.entries.get(&key) {
            return Ok(Arc::clone(entry));
        }
        let device = &self.device;
        let mut result = Pipeline {
            device: device.clone(),
            pipeline: None,
            layout: vk::PipelineLayout::null(),
            sampler_layout: vk::DescriptorSetLayout::null(),
        };
        let sampler = vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_count(1)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT);
        if key.textured {
            result.sampler_layout = unsafe {
                device.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&[sampler]),
                    None,
                )
            }?;
        }
        let sets = key.textured.then_some(result.sampler_layout);
        let push: Vec<_> = material.push_constant_ranges().collect();
        result.layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(sets.as_slice())
                    .push_constant_ranges(&push),
                None,
            )
        }?;

        let vertex_state = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(std::slice::from_ref(&vertex.binding))
            .vertex_attribute_descriptions(vertex.attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(key.topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(key.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let sample_mask = [key.sample_mask];
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(key.samples)
            .sample_mask(&sample_mask);
        let blend = [blend];
        let color = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[
            vk::DynamicState::VIEWPORT,
            vk::DynamicState::SCISSOR,
            vk::DynamicState::BLEND_CONSTANTS,
            vk::DynamicState::STENCIL_REFERENCE,
        ]);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&key.formats[..1])
            .depth_attachment_format(key.formats[1])
            .stencil_attachment_format(key.formats[2]);
        let state = vk::GraphicsPipelineCreateInfo::default()
            .layout(result.layout)
            .vertex_input_state(&vertex_state)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(depth)
            .color_blend_state(&color)
            .dynamic_state(&dynamic)
            .push_next(&mut rendering);
        result.pipeline = Some(unsafe {
            UiMaterialPipeline::create(
                device,
                vk::PipelineCache::null(),
                state,
                &material.program,
                lower_ui_program,
            )
        }?);
        let result = Arc::new(result);
        self.entries.insert(key, Arc::clone(&result));
        Ok(result)
    }
}

struct SampledSet {
    device: Device,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    _view: Arc<UiSampledView>,
}

impl SampledSet {
    unsafe fn create(pipeline: &Pipeline, view: Arc<UiSampledView>) -> Result<Self> {
        let size = vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1);
        let device = &pipeline.device;
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&[size]),
                None,
            )
        }?;
        let mut result = Self {
            device: device.clone(),
            pool,
            set: vk::DescriptorSet::null(),
            _view: view,
        };
        result.set = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&[pipeline.sampler_layout]),
            )
        }?[0];
        let image = vk::DescriptorImageInfo::default()
            .image_view(result._view.view)
            .sampler(result._view.sampler)
            .image_layout(result._view.layout);
        unsafe {
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(result.set)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&[image])],
                &[],
            )
        };
        Ok(result)
    }
}

impl Drop for SampledSet {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

type SampledKey = (
    vk::DescriptorSetLayout,
    vk::ImageView,
    vk::Sampler,
    vk::ImageLayout,
);

/// One active recording's owned UI pipeline, descriptors, attachments and mesh leases.
pub(crate) struct UiDrawFrame {
    meshes: UiMeshFrame,
    descriptors: HashMap<SampledKey, SampledSet>,
    resources: Vec<(Arc<Pipeline>, Arc<UiPassTargets>)>,
}

impl UiDrawFrame {
    pub(crate) fn new(frame: RecordingFrame) -> Self {
        Self {
            meshes: UiMeshFrame::new(frame),
            descriptors: HashMap::new(),
            resources: Vec::new(),
        }
    }

    /// Record one original ordinary indexed draw inside its active rendering
    /// scope. Callers keep target/mask scopes and viewport orientation ordered.
    ///
    /// # Safety
    /// The resolved views and effective sampler must refer to the current
    /// title resources and live Vulkan device. The caller supplies real format
    /// capabilities, clip/raster/sample state and ordering, including layout
    /// transitions and resource dependencies. This path requires ordinary
    /// fill raster, no depth clamp or bias, one viewport, no resolve changes,
    /// and one color attachment. Keep this owner until retire succeeds or
    /// the recording has been reset by a confirmed abort.
    pub(crate) unsafe fn record(
        &mut self,
        commands: &FrameCommands,
        pipelines: &mut UiDrawPipelines,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        readiness: &EffectReadiness,
        mesh: &UiMeshCacheEntry,
        targets: Arc<UiPassTargets>,
        state: &UiDrawState<'_>,
        input: UiMaterialInput<Arc<UiSampledView>>,
        draw: UiIndexedDraw,
    ) -> Result<()> {
        let material = resolve_ui_material(readiness, input)?;
        ensure!(
            targets.title_color == state.title_color
                && targets.title_depth_stencil == state.title_depth_stencil
                && targets.color_image != vk::Image::null()
                && targets.color != vk::ImageView::null()
                && targets.color_format != vk::Format::UNDEFINED
                && (targets.depth == vk::ImageView::null())
                    == (targets.depth_format == vk::Format::UNDEFINED)
                && (targets.stencil == vk::ImageView::null())
                    == (targets.stencil_format == vk::Format::UNDEFINED)
                && (targets.depth_stencil_image != vk::Image::null())
                    == state.title_depth_stencil.is_some()
                && (targets.depth != vk::ImageView::null()
                    || targets.stencil != vk::ImageView::null())
                    == state.title_depth_stencil.is_some()
                && (targets.depth == vk::ImageView::null()
                    || targets.stencil == vk::ImageView::null()
                    || targets.depth == targets.stencil),
            "UI target identity or attachment view changed"
        );
        ensure!(
            matches!(
                targets.samples,
                vk::SampleCountFlags::TYPE_1
                    | vk::SampleCountFlags::TYPE_2
                    | vk::SampleCountFlags::TYPE_4
                    | vk::SampleCountFlags::TYPE_8
            ) && matches!(
                state.topology,
                vk::PrimitiveTopology::TRIANGLE_LIST | vk::PrimitiveTopology::TRIANGLE_STRIP
            ) && !state.primitive_restart
                && !state.alpha_to_coverage
                && !state.alpha_to_one
                && !state.sample_shading
                && state.blend_constants.iter().all(|x| x.is_finite()),
            "unsupported UI raster state"
        );
        let sampled = match &material.bindings {
            UiMaterialBindings::Solid { .. } => {
                ensure!(
                    state.title_texture.is_none(),
                    "solid UI draw has a texture binding"
                );
                None
            }
            UiMaterialBindings::SingleTexture { sampled, .. } => {
                ensure!(
                    state.title_texture == Some(sampled.title_texture)
                        && sampled.view != vk::ImageView::null()
                        && sampled.image != vk::Image::null()
                        && sampled.sampler != vk::Sampler::null()
                        && sampled.view_type == vk::ImageViewType::TYPE_2D
                        && sampled.aspect == vk::ImageAspectFlags::COLOR
                        && sampled.samples == vk::SampleCountFlags::TYPE_1
                        && sampled.float_sampled
                        && !sampled.unnormalized_coordinates
                        && !sampled.compare_sampler
                        && matches!(
                            sampled.layout,
                            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                                | vk::ImageLayout::READ_ONLY_OPTIMAL
                                | vk::ImageLayout::GENERAL
                        ),
                    "unresolved UI sampled view"
                );
                ensure!(
                    sampled.image != targets.color_image
                        && sampled.image != targets.depth_stencil_image,
                    "UI attachment feedback requires its own ordering"
                );
                Some(Arc::clone(sampled))
            }
        };
        let (format, offset) = state.vertex.position()?;
        let props = unsafe { instance.get_physical_device_format_properties(physical, format) };
        ensure!(
            props
                .buffer_features
                .contains(vk::FormatFeatureFlags::VERTEX_BUFFER),
            "UI vertex format unsupported on this device"
        );
        let device = pipelines.device.clone();
        let (viewport, scissor) = state.rectangles(&targets)?;
        let blend = state.blend.attachment()?;
        let cull = state.raster.cull()?;
        let depth = state
            .depth_stencil
            .state(targets.depth_format, targets.stencil_format)?;
        let attributes = [vk::VertexInputAttributeDescription::default()
            .format(format)
            .offset(offset)];
        let vertex = UiVertexLayout {
            binding: vk::VertexInputBindingDescription::default()
                .input_rate(vk::VertexInputRate::VERTEX)
                .stride(state.vertex.stride),
            attributes: &attributes,
        };
        let key = PipelineKey {
            textured: sampled.is_some(),
            stride: state.vertex.stride,
            position: (format, offset),
            blend: state.blend,
            depth_stencil: state.depth_stencil,
            cull,
            topology: state.topology,
            formats: [
                targets.color_format,
                targets.depth_format,
                targets.stencil_format,
            ],
            samples: targets.samples,
            sample_mask: state.sample_mask,
        };
        let pipeline = unsafe { pipelines.prepare(key, &material, &vertex, blend, &depth) }?;
        let descriptor = if let Some(view) = sampled {
            let key = (
                pipeline.sampler_layout,
                view.view,
                view.sampler,
                view.layout,
            );
            self.descriptors
                .try_reserve(1)
                .context("retain UI sampled binding")?;
            let entry = match self.descriptors.entry(key) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(unsafe { SampledSet::create(&pipeline, view) }?)
                }
            };
            Some(entry.set)
        } else {
            None
        };
        self.resources
            .try_reserve(1)
            .context("retain UI draw resources")?;
        self.resources.push((pipeline, targets));
        let (pipeline, _) = self.resources.last().unwrap();
        let result = unsafe {
            self.meshes.record_indexed_with(
                commands,
                mesh,
                &vertex,
                pipeline.pipeline.as_ref().unwrap().handle(),
                draw,
                |command| {
                    device.cmd_set_viewport(command, 0, &[viewport]);
                    device.cmd_set_scissor(command, 0, &[scissor]);
                    device.cmd_set_blend_constants(command, &state.blend_constants);
                    device.cmd_set_stencil_reference(
                        command,
                        vk::StencilFaceFlags::FRONT_AND_BACK,
                        state.stencil_reference & 0xff,
                    );
                    if let Some(descriptor) = descriptor {
                        device.cmd_bind_descriptor_sets(
                            command,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipeline.layout,
                            0,
                            &[descriptor],
                            &[],
                        );
                    }
                    material.record_push_constants(&device, command, pipeline.layout);
                },
            )
        };
        if result.is_err() {
            self.resources.pop();
        }
        result
    }

    pub(crate) fn retire(
        &mut self,
        commands: &mut FrameCommands,
        submitted: SubmittedFrame,
    ) -> Result<bool> {
        if !self.meshes.retire(commands, submitted)? {
            return Ok(false);
        }
        self.descriptors.clear();
        self.resources.clear();
        Ok(true)
    }
}
