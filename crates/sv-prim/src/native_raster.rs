//! Context-independent native raster pipelines and prepared draws.
//!
//! A producer that already holds native Vulkan inputs (SPIR-V from the
//! `sv_shader` lowerer or a fixture compiler, [`BufferSlice`] leases, native
//! image/sampler bindings) builds a [`RasterPipeline`] once and turns each draw
//! into a validated [`NativeDraw`] with [`RasterPipeline::prepare`]. Nothing in
//! this module reads title memory, an engine context, the bound pass tables or
//! thread-local state: every input is an argument.
//!
//! Recording stays with the existing reader recorder: the caller owns the
//! targets and the active [`Recording`](crate::startup_reader_chokes::Recording),
//! calls [`prepare_reads`](crate::startup_reader_draws::prepare_reads) before
//! its rendering scope, opens a dynamic-rendering scope whose attachment
//! formats equal the pipeline's, and calls
//! [`record_in_scope`](crate::startup_reader_draws::record_in_scope) inside it.
//! The recorder allocates descriptor sets, issues the buffer read barrier and
//! retains every lease (including the pipeline itself) to the recording fence.
//!
//! Image state: `prepare_reads` looks images up in the image tracker under the
//! `image` key it is given. An image the tracker has never seen is treated as
//! unwritten and *initialised* (cleared to its binding's clear value) before the
//! read. A producer that wrote an image outside the tracker (an upload) must
//! therefore register that write under the **same key** before
//! `prepare_reads` runs: either record the copy after
//! `startup_reader_chokes::use_image(rec, key, &binding, ImageUse::TransferDst)`
//! in the same recording, or call
//! `startup_reader_chokes::adopt_layout(key, image, layout, stage, access)`
//! with the layout and write it left the image in.
//!
//! Scope: baseline vertex + optional fragment classic raster (points, lines,
//! triangles), one sample, dynamic rendering, dynamic viewport/scissor. Tessellation,
//! geometry, mesh/task and ray tracing are refused. See `native_raster/API.md`.

mod contract;
pub mod record;
mod spirv;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result};
use ash::{Device, vk};
use std::ffi::CStr;
use std::sync::Arc;

pub use crate::startup_reader_chokes::{ImageUse, Lease, NativeBinding};
pub use crate::startup_reader_draws::{
    BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, NativeDraw,
};

/// One shader stage: a complete SPIR-V module and its entry-point name.
#[derive(Clone, Copy, Debug)]
pub struct ShaderStage<'a> {
    pub spirv: &'a [u32],
    pub entry: &'a CStr,
}

/// One descriptor set layout binding. `count == 0` reserves the binding number.
/// Arrays (`count > 1`) are accepted for `SAMPLER` and `SAMPLED_IMAGE` only;
/// immutable samplers are not supported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutBinding {
    pub binding: u32,
    pub ty: vk::DescriptorType,
    pub count: u32,
    pub stages: vk::ShaderStageFlags,
}

#[derive(Clone, Copy, Debug)]
pub struct StencilState {
    pub front: vk::StencilOpState,
    pub back: vk::StencilOpState,
}

/// Depth/stencil attachment format and state. The pipeline's depth and stencil
/// rendering formats are both set from `format` according to its aspects.
#[derive(Clone, Copy, Debug)]
pub struct DepthStencil {
    pub format: vk::Format,
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_compare: vk::CompareOp,
    /// `None` disables the stencil test.
    pub stencil: Option<StencilState>,
}

#[derive(Clone, Copy, Debug)]
pub struct DepthBias {
    pub constant: f32,
    pub slope: f32,
    /// Must be 0.0 unless [`DeviceCaps::depth_bias_clamp`].
    pub clamp: f32,
}

/// Fixed rasterization state. Polygon mode is FILL and line width 1.0.
#[derive(Clone, Copy, Debug)]
pub struct Raster {
    pub cull: vk::CullModeFlags,
    pub front_face: vk::FrontFace,
    pub depth_bias: Option<DepthBias>,
}

/// Device limits and features the checks depend on. Supplied by the caller from
/// the physical device it created `device` on; nothing here is assumed.
#[derive(Clone, Copy, Debug)]
pub struct DeviceCaps {
    pub max_bound_descriptor_sets: u32,
    pub max_per_stage_descriptor_samplers: u32,
    pub max_per_stage_descriptor_uniform_buffers: u32,
    pub max_per_stage_descriptor_storage_buffers: u32,
    pub max_per_stage_descriptor_sampled_images: u32,
    pub max_per_stage_descriptor_storage_images: u32,
    pub max_per_stage_resources: u32,
    /// Pipeline-layout totals across all sets and stages (each binding counted
    /// once however many stages see it).
    pub max_descriptor_set_samplers: u32,
    pub max_descriptor_set_uniform_buffers: u32,
    pub max_descriptor_set_storage_buffers: u32,
    pub max_descriptor_set_sampled_images: u32,
    pub max_descriptor_set_storage_images: u32,
    pub max_push_constants_size: u32,
    pub max_vertex_input_bindings: u32,
    pub max_vertex_input_attributes: u32,
    pub max_vertex_input_binding_stride: u32,
    pub max_vertex_input_attribute_offset: u32,
    pub max_color_attachments: u32,
    /// Colour attachments a fragment shader may write while dual-source blending is enabled.
    pub max_fragment_dual_src_attachments: u32,
    pub max_viewport_dimensions: [u32; 2],
    pub viewport_bounds_range: [f32; 2],
    pub max_uniform_buffer_range: u32,
    pub max_storage_buffer_range: u32,
    pub min_uniform_buffer_offset_alignment: vk::DeviceSize,
    pub min_storage_buffer_offset_alignment: vk::DeviceSize,
    pub independent_blend: bool,
    pub dual_src_blend: bool,
    pub depth_bias_clamp: bool,
    /// `maintenance5` enabled. POINT_LIST is refused without it: the point size
    /// would be undefined unless the shader *writes* PointSize, which a
    /// declaration-only inspection cannot prove.
    pub maintenance5: bool,
}

impl DeviceCaps {
    /// Limits and the *enabled* core features of the logical device.
    /// `maintenance5` starts false; set it when that feature is enabled.
    pub fn new(limits: &vk::PhysicalDeviceLimits, enabled: &vk::PhysicalDeviceFeatures) -> Self {
        Self {
            max_bound_descriptor_sets: limits.max_bound_descriptor_sets,
            max_per_stage_descriptor_samplers: limits.max_per_stage_descriptor_samplers,
            max_per_stage_descriptor_uniform_buffers: limits
                .max_per_stage_descriptor_uniform_buffers,
            max_per_stage_descriptor_storage_buffers: limits
                .max_per_stage_descriptor_storage_buffers,
            max_per_stage_descriptor_sampled_images: limits.max_per_stage_descriptor_sampled_images,
            max_per_stage_descriptor_storage_images: limits.max_per_stage_descriptor_storage_images,
            max_per_stage_resources: limits.max_per_stage_resources,
            max_descriptor_set_samplers: limits.max_descriptor_set_samplers,
            max_descriptor_set_uniform_buffers: limits.max_descriptor_set_uniform_buffers,
            max_descriptor_set_storage_buffers: limits.max_descriptor_set_storage_buffers,
            max_descriptor_set_sampled_images: limits.max_descriptor_set_sampled_images,
            max_descriptor_set_storage_images: limits.max_descriptor_set_storage_images,
            max_push_constants_size: limits.max_push_constants_size,
            max_vertex_input_bindings: limits.max_vertex_input_bindings,
            max_vertex_input_attributes: limits.max_vertex_input_attributes,
            max_vertex_input_binding_stride: limits.max_vertex_input_binding_stride,
            max_vertex_input_attribute_offset: limits.max_vertex_input_attribute_offset,
            max_color_attachments: limits.max_color_attachments,
            max_fragment_dual_src_attachments: limits.max_fragment_dual_src_attachments,
            max_viewport_dimensions: limits.max_viewport_dimensions,
            viewport_bounds_range: limits.viewport_bounds_range,
            max_uniform_buffer_range: limits.max_uniform_buffer_range,
            max_storage_buffer_range: limits.max_storage_buffer_range,
            min_uniform_buffer_offset_alignment: limits.min_uniform_buffer_offset_alignment,
            min_storage_buffer_offset_alignment: limits.min_storage_buffer_offset_alignment,
            independent_blend: enabled.independent_blend != 0,
            dual_src_blend: enabled.dual_src_blend != 0,
            depth_bias_clamp: enabled.depth_bias_clamp != 0,
            maintenance5: false,
        }
    }
}

/// Everything needed to create one raster pipeline.
#[derive(Clone, Copy)]
pub struct PipelineDesc<'a> {
    pub vertex: ShaderStage<'a>,
    /// `None` only for depth/stencil-only pipelines (all colour formats UNDEFINED).
    pub fragment: Option<ShaderStage<'a>>,
    pub vertex_bindings: &'a [vk::VertexInputBindingDescription],
    pub vertex_attributes: &'a [vk::VertexInputAttributeDescription],
    pub topology: vk::PrimitiveTopology,
    /// Strip/fan topologies only.
    pub primitive_restart: bool,
    /// Dynamic-rendering colour formats by attachment slot (UNDEFINED = unused slot).
    pub color_formats: &'a [vk::Format],
    /// One blend state per colour slot.
    pub blend: &'a [vk::PipelineColorBlendAttachmentState],
    pub blend_constants: [f32; 4],
    pub depth_stencil: Option<DepthStencil>,
    pub raster: Raster,
    /// Set layouts by set index; each lists its bindings.
    pub set_layouts: &'a [&'a [LayoutBinding]],
    pub push_ranges: &'a [vk::PushConstantRange],
    pub caps: DeviceCaps,
}

/// One `vkCmdPushConstants` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushConstants {
    pub stages: vk::ShaderStageFlags,
    pub offset: u32,
    pub bytes: Vec<u8>,
}

/// One draw for a [`RasterPipeline`]. Vertex/index slices, image bindings,
/// texel views and `DescriptorResource::Sampler` carry their own leases;
/// `leases` adds anything else the draw needs alive to the recording fence.
///
/// Raw handles the recorder does **not** lease, which the producer must keep
/// alive until the recording's fence has signalled, either by putting their
/// owner in `leases` or by an owner (registry) that only destroys them after
/// that fence / device idle:
/// - `DescriptorWrite::sampler` of a `COMBINED_IMAGE_SAMPLER` (and of a
///   `SAMPLER` write beyond its `Sampler(lease)`);
/// - every element of a `DescriptorResource::SamplerArray`.
///
/// Images: all descriptors of one draw that name the same `VkImage` must use
/// the same [`ImageUse`] (the tracker holds one layout per image); prepare
/// refuses a mix. No descriptor may name an image that is a colour/depth
/// attachment of the rendering scope the draw is recorded in (no attachment
/// feedback loops; scope ownership is the caller's).
///
/// Indexed draws: index *values* and `vertex_offset` are producer data this
/// API cannot see. The producer must guarantee every fetched vertex lies in
/// the bound vertex slices (robustBufferAccess is not assumed); prepare only
/// proves the index range itself, offset/stride alignment and that each vertex
/// slice holds one element.
#[derive(Clone)]
pub struct DrawSpec {
    /// Vertex buffers by binding number; exactly the pipeline's declared bindings.
    pub vertex: Vec<(u32, BufferSlice)>,
    pub index: Option<(BufferSlice, vk::IndexType)>,
    /// Exactly one write per nonzero-count layout binding, written from array element 0.
    pub descriptors: Vec<DescriptorWrite>,
    /// Must cover every declared push constant byte.
    pub push: Vec<PushConstants>,
    pub call: DrawCall,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
    pub leases: Vec<Lease>,
}

/// A created raster pipeline. Owns the pipeline, its layout and set layouts and
/// destroys them on drop; every prepared draw holds it as a [`Lease`], so the
/// handles outlive all recordings that use them.
pub struct RasterPipeline {
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    set_layouts: Vec<vk::DescriptorSetLayout>,
    contract: contract::Interface,
    color_formats: Vec<vk::Format>,
    depth_format: Option<vk::Format>,
}

impl std::fmt::Debug for RasterPipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RasterPipeline")
            .field("pipeline", &self.pipeline)
            .field("layout", &self.layout)
            .field("set_layouts", &self.set_layouts)
            .finish_non_exhaustive()
    }
}

impl Drop for RasterPipeline {
    fn drop(&mut self) {
        // SAFETY: the handles were created on `device` and are owned solely by this
        // value; prepared draws lease `Arc<Self>`, so no recording still uses them.
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.layout, None);
            }
            for &set in &self.set_layouts {
                self.device.destroy_descriptor_set_layout(set, None);
            }
        }
    }
}

/// Temporary shader modules, destroyed on every exit path.
struct Modules<'d> {
    device: &'d Device,
    modules: Vec<vk::ShaderModule>,
}

impl Modules<'_> {
    fn create(&mut self, code: &[u32]) -> Result<vk::ShaderModule> {
        // SAFETY: `code` passed header/instruction-stream inspection; the module is
        // destroyed when `self` drops.
        let module = unsafe {
            self.device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)
        }
        .context("create raster shader module")?;
        self.modules.push(module);
        Ok(module)
    }
}

impl Drop for Modules<'_> {
    fn drop(&mut self) {
        for &module in &self.modules {
            // SAFETY: created on `device`; pipeline creation has returned.
            unsafe { self.device.destroy_shader_module(module, None) };
        }
    }
}

impl RasterPipeline {
    /// Validate `desc` and create its pipeline. Every Vulkan object created on a
    /// failing path is destroyed before the error returns.
    ///
    /// # Safety
    ///
    /// [`PipelineDesc`] validation only checks the SPIR-V header, the entry
    /// point and an out-of-scope capability list, and the limits/features in
    /// `desc.caps`. The caller guarantees what it cannot check:
    /// - `desc.vertex.spirv` and `desc.fragment` are *valid* SPIR-V (as by
    ///   `spirv-val --target-env vulkan1.3`) for the Vulkan environment of
    ///   `device`;
    /// - `device` was created with the Vulkan 1.3 `dynamicRendering` and
    ///   `synchronization2` features enabled (the recorder uses both);
    /// - every capability, extension, storage class and built-in the shader
    ///   interface uses is supported and enabled on `device` (for example
    ///   `fragmentStoresAndAtomics` / `vertexPipelineStoresAndAtomics` for
    ///   storage writes, `shaderImageGatherExtended` for ImageGatherExtended),
    ///   and the interface matches `desc` (input locations/formats, descriptor
    ///   set/binding/types, push block, colour outputs);
    /// - `desc.caps` holds the limits and *enabled* features of `device`;
    /// - `device` outlives the returned pipeline and every [`Lease`] of it
    ///   (every [`NativeDraw`] prepared from it and every recording that
    ///   retained one): `Drop` destroys the handles through `device`.
    pub unsafe fn create(device: &Device, desc: &PipelineDesc<'_>) -> Result<Arc<RasterPipeline>> {
        let contract = contract::Interface::new(desc)?;
        let mut this = RasterPipeline {
            device: device.clone(),
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            set_layouts: Vec::with_capacity(desc.set_layouts.len()),
            contract,
            color_formats: desc.color_formats.to_vec(),
            depth_format: desc.depth_stencil.map(|ds| ds.format),
        };
        for (set, bindings) in desc.set_layouts.iter().enumerate() {
            let vk_bindings: Vec<_> = bindings
                .iter()
                .map(|b| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(b.binding)
                        .descriptor_type(b.ty)
                        .descriptor_count(b.count)
                        .stage_flags(b.stages)
                })
                .collect();
            // SAFETY: plain create on a valid device; owned by `this` (dropped on error).
            let layout = unsafe {
                device.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&vk_bindings),
                    None,
                )
            }
            .with_context(|| format!("create raster descriptor set layout {set}"))?;
            this.set_layouts.push(layout);
        }
        // SAFETY: as above.
        this.layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&this.set_layouts)
                    .push_constant_ranges(desc.push_ranges),
                None,
            )
        }
        .context("create raster pipeline layout")?;

        let mut modules = Modules {
            device,
            modules: Vec::with_capacity(2),
        };
        let mut stages = vec![
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(modules.create(desc.vertex.spirv)?)
                .name(desc.vertex.entry),
        ];
        if let Some(fs) = &desc.fragment {
            stages.push(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(modules.create(fs.spirv)?)
                    .name(fs.entry),
            );
        }
        let vertex = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(desc.vertex_bindings)
            .vertex_attribute_descriptions(desc.vertex_attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(desc.topology)
            .primitive_restart_enable(desc.primitive_restart);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let bias = desc.raster.depth_bias;
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(desc.raster.cull)
            .front_face(desc.raster.front_face)
            .depth_bias_enable(bias.is_some())
            .depth_bias_constant_factor(bias.map_or(0.0, |b| b.constant))
            .depth_bias_slope_factor(bias.map_or(0.0, |b| b.slope))
            .depth_bias_clamp(bias.map_or(0.0, |b| b.clamp))
            .line_width(1.0);
        let sample_mask = [u32::MAX];
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1)
            .sample_mask(&sample_mask);
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(desc.blend)
            .blend_constants(desc.blend_constants);
        let (depth_format, stencil_format, depth_state) = match &desc.depth_stencil {
            Some(ds) => {
                let (depth, stencil) =
                    contract::depth_stencil_aspects(ds.format).context("depth/stencil format")?;
                let mut state = vk::PipelineDepthStencilStateCreateInfo::default()
                    .depth_test_enable(ds.depth_test)
                    .depth_write_enable(ds.depth_write)
                    .depth_compare_op(ds.depth_compare)
                    .max_depth_bounds(1.0);
                if let Some(s) = ds.stencil {
                    state = state.stencil_test_enable(true).front(s.front).back(s.back);
                }
                (
                    if depth {
                        ds.format
                    } else {
                        vk::Format::UNDEFINED
                    },
                    if stencil {
                        ds.format
                    } else {
                        vk::Format::UNDEFINED
                    },
                    state,
                )
            }
            None => (
                vk::Format::UNDEFINED,
                vk::Format::UNDEFINED,
                vk::PipelineDepthStencilStateCreateInfo::default(),
            ),
        };
        let dynamic = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(desc.color_formats)
            .depth_attachment_format(depth_format)
            .stencil_attachment_format(stencil_format);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth_state)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic)
            .layout(this.layout)
            .push_next(&mut rendering);
        // SAFETY: every referenced state struct lives to the end of this call.
        let created =
            unsafe { device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None) };
        drop(modules);
        match created {
            Ok(pipelines) => {
                this.pipeline = pipelines
                    .into_iter()
                    .next()
                    .context("no pipeline returned")?;
                Ok(Arc::new(this))
            }
            Err((partial, error)) => {
                for pipeline in partial.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                    // SAFETY: a partially created pipeline from the failed call above.
                    unsafe { device.destroy_pipeline(pipeline, None) };
                }
                Err(error).context("create raster pipeline")
            }
        }
    }

    /// Exact dynamic-rendering attachment formats used when this pipeline was created.
    pub fn color_formats(&self) -> &[vk::Format] {
        &self.color_formats
    }

    pub fn depth_format(&self) -> Option<vk::Format> {
        self.depth_format
    }

    pub fn pipeline(&self) -> vk::Pipeline {
        self.pipeline
    }

    pub fn layout(&self) -> vk::PipelineLayout {
        self.layout
    }

    pub fn set_layouts(&self) -> &[vk::DescriptorSetLayout] {
        &self.set_layouts
    }

    /// Validate `spec` against this pipeline (GPU-free) without building a draw.
    pub fn check(&self, spec: &DrawSpec) -> Result<()> {
        self.contract.check_draw(spec)
    }

    /// Validate `spec` and turn it into a [`NativeDraw`] for
    /// `prepare_reads` + `record_in_scope`. The draw leases this pipeline.
    pub fn prepare(self: &Arc<Self>, spec: DrawSpec) -> Result<NativeDraw> {
        self.contract.check_draw(&spec)?;
        let mut leases = spec.leases;
        leases.push(self.clone() as Lease);
        Ok(NativeDraw {
            pipeline: self.pipeline,
            layout: self.layout,
            set_layouts: self.set_layouts.clone(),
            immutable_samplers: 0,
            descriptors: spec.descriptors,
            vertex: spec.vertex,
            index: spec.index,
            call: spec.call,
            viewport: spec.viewport,
            scissor: spec.scissor,
            push: spec
                .push
                .into_iter()
                .map(|p| (p.stages, p.offset, p.bytes))
                .collect(),
            leases,
        })
    }
}
