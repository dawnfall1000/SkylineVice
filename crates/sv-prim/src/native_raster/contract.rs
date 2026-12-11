//! Pure (device-free) validation of a [`PipelineDesc`] and of each [`DrawSpec`]
//! against the pipeline it was created for. Nothing here touches Vulkan, title
//! memory, an engine context or thread-local state.

use anyhow::{Context, Result, bail, ensure};
use ash::vk;

use super::spirv::{self, Stage};
use super::{DeviceCaps, DrawSpec, LayoutBinding, PipelineDesc};
use crate::startup_reader_chokes::{ImageUse, NativeBinding};
use crate::startup_reader_draws::{BufferSlice, DescriptorResource, DrawCall};

const RASTER_STAGES: vk::ShaderStageFlags = vk::ShaderStageFlags::from_raw(
    vk::ShaderStageFlags::VERTEX.as_raw() | vk::ShaderStageFlags::FRAGMENT.as_raw(),
);

/// Layout of one mandatory vertex format: its byte size and the alignment its
/// fetch address needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct VertexFormat {
    pub size: u32,
    /// Fixed-function vertex input: a packed format's address must be a multiple
    /// of its whole size, any other format's of its component size.
    pub align: u32,
}

/// The formats Vulkan requires to support `VERTEX_BUFFER` (formats chapter,
/// mandatory format support tables). Anything else needs a format-property
/// query the caller has not supplied, so it is refused.
pub(super) fn vertex_format(format: vk::Format) -> Option<VertexFormat> {
    use vk::Format as F;
    let (size, align) = match format {
        F::R8_UNORM | F::R8_SNORM | F::R8_UINT | F::R8_SINT => (1, 1),
        F::R8G8_UNORM | F::R8G8_SNORM | F::R8G8_UINT | F::R8G8_SINT => (2, 1),
        F::R8G8B8A8_UNORM | F::R8G8B8A8_SNORM | F::R8G8B8A8_UINT | F::R8G8B8A8_SINT => (4, 1),
        F::B8G8R8A8_UNORM => (4, 1),
        F::R16_UNORM | F::R16_SNORM | F::R16_UINT | F::R16_SINT | F::R16_SFLOAT => (2, 2),
        F::R16G16_UNORM | F::R16G16_SNORM | F::R16G16_UINT | F::R16G16_SINT | F::R16G16_SFLOAT => {
            (4, 2)
        }
        F::R16G16B16A16_UNORM
        | F::R16G16B16A16_SNORM
        | F::R16G16B16A16_UINT
        | F::R16G16B16A16_SINT
        | F::R16G16B16A16_SFLOAT => (8, 2),
        F::R32_UINT | F::R32_SINT | F::R32_SFLOAT => (4, 4),
        F::R32G32_UINT | F::R32G32_SINT | F::R32G32_SFLOAT => (8, 4),
        F::R32G32B32_UINT | F::R32G32B32_SINT | F::R32G32B32_SFLOAT => (12, 4),
        F::R32G32B32A32_UINT | F::R32G32B32A32_SINT | F::R32G32B32A32_SFLOAT => (16, 4),
        // Packed 32-bit formats: aligned to the whole 4-byte word.
        F::A8B8G8R8_UNORM_PACK32
        | F::A8B8G8R8_SNORM_PACK32
        | F::A8B8G8R8_UINT_PACK32
        | F::A8B8G8R8_SINT_PACK32 => (4, 4),
        F::A2B10G10R10_UNORM_PACK32 | F::A2B10G10R10_UINT_PACK32 => (4, 4),
        _ => return None,
    };
    Some(VertexFormat { size, align })
}

/// (has depth, has stencil) for depth/stencil attachment formats.
pub(super) fn depth_stencil_aspects(format: vk::Format) -> Option<(bool, bool)> {
    use vk::Format as F;
    Some(match format {
        F::D16_UNORM | F::X8_D24_UNORM_PACK32 | F::D32_SFLOAT => (true, false),
        F::S8_UINT => (false, true),
        F::D16_UNORM_S8_UINT | F::D24_UNORM_S8_UINT | F::D32_SFLOAT_S8_UINT => (true, true),
        _ => return None,
    })
}

fn is_dual_source_factor(f: vk::BlendFactor) -> bool {
    use vk::BlendFactor as B;
    matches!(
        f,
        B::SRC1_COLOR | B::ONE_MINUS_SRC1_COLOR | B::SRC1_ALPHA | B::ONE_MINUS_SRC1_ALPHA
    )
}

/// Any SRC1 factor, whether or not blending is enabled. Without `dualSrcBlend`
/// the factors themselves are invalid (VUID-VkPipelineColorBlendAttachmentState-
/// srcColorBlendFactor-00608 and siblings), even with `blendEnable = FALSE`.
fn names_dual_source(blend: &vk::PipelineColorBlendAttachmentState) -> bool {
    [
        blend.src_color_blend_factor,
        blend.dst_color_blend_factor,
        blend.src_alpha_blend_factor,
        blend.dst_alpha_blend_factor,
    ]
    .into_iter()
    .any(is_dual_source_factor)
}

/// Dual-source blending is in use: enabled blending with an SRC1 factor.
fn uses_dual_source(blend: &vk::PipelineColorBlendAttachmentState) -> bool {
    blend.blend_enable != 0 && names_dual_source(blend)
}

fn same_blend(
    a: &vk::PipelineColorBlendAttachmentState,
    b: &vk::PipelineColorBlendAttachmentState,
) -> bool {
    a.blend_enable == b.blend_enable
        && a.src_color_blend_factor == b.src_color_blend_factor
        && a.dst_color_blend_factor == b.dst_color_blend_factor
        && a.color_blend_op == b.color_blend_op
        && a.src_alpha_blend_factor == b.src_alpha_blend_factor
        && a.dst_alpha_blend_factor == b.dst_alpha_blend_factor
        && a.alpha_blend_op == b.alpha_blend_op
        && a.color_write_mask == b.color_write_mask
}

fn supported_descriptor(ty: vk::DescriptorType) -> bool {
    use vk::DescriptorType as D;
    matches!(
        ty,
        D::SAMPLER
            | D::COMBINED_IMAGE_SAMPLER
            | D::SAMPLED_IMAGE
            | D::STORAGE_IMAGE
            | D::UNIFORM_TEXEL_BUFFER
            | D::STORAGE_TEXEL_BUFFER
            | D::UNIFORM_BUFFER
            | D::STORAGE_BUFFER
    )
}

/// Descriptor types whose arrays the recorder can write (`SamplerArray`, `ImageArray`).
fn arrayable(ty: vk::DescriptorType) -> bool {
    matches!(
        ty,
        vk::DescriptorType::SAMPLER | vk::DescriptorType::SAMPLED_IMAGE
    )
}

#[derive(Clone, Copy, Debug)]
pub(super) struct VertexBinding {
    pub binding: u32,
    pub stride: u32,
    pub rate: vk::VertexInputRate,
    /// Highest `offset + format size` over the binding's attributes (0 = none:
    /// the binding is declared but never fetched, so no range is charged).
    pub attribute_end: u64,
    /// Largest fetch alignment over the binding's attributes (1 = none). All
    /// alignments are powers of two, so this is their least common multiple.
    pub align: u64,
}

/// The validated, device-free contract of one pipeline.
#[derive(Clone, Debug)]
pub(super) struct Interface {
    pub vertex: Vec<VertexBinding>,
    pub sets: Vec<Vec<LayoutBinding>>,
    pub push_ranges: Vec<vk::PushConstantRange>,
    pub caps: DeviceCaps,
}

impl Interface {
    pub fn new(desc: &PipelineDesc<'_>) -> Result<Self> {
        let caps = desc.caps;
        // Shaders.
        spirv::inspect(desc.vertex.spirv, Stage::Vertex, desc.vertex.entry)
            .context("vertex shader")?;
        if let Some(fs) = &desc.fragment {
            spirv::inspect(fs.spirv, Stage::Fragment, fs.entry).context("fragment shader")?;
        }

        // Topology: baseline point/line/triangle classic raster only.
        use vk::PrimitiveTopology as T;
        match desc.topology {
            T::POINT_LIST
            | T::LINE_LIST
            | T::LINE_STRIP
            | T::TRIANGLE_LIST
            | T::TRIANGLE_STRIP
            | T::TRIANGLE_FAN => {}
            T::PATCH_LIST => {
                bail!("PATCH_LIST needs tessellation, which is outside the baseline raster scope")
            }
            T::LINE_LIST_WITH_ADJACENCY
            | T::LINE_STRIP_WITH_ADJACENCY
            | T::TRIANGLE_LIST_WITH_ADJACENCY
            | T::TRIANGLE_STRIP_WITH_ADJACENCY => {
                bail!(
                    "{:?} needs a geometry shader, which is outside the baseline raster scope",
                    desc.topology
                )
            }
            other => bail!("unknown primitive topology {other:?}"),
        }
        if desc.primitive_restart {
            ensure!(
                matches!(
                    desc.topology,
                    T::LINE_STRIP | T::TRIANGLE_STRIP | T::TRIANGLE_FAN
                ),
                "primitive restart on list topology {:?} needs primitiveTopologyListRestart (not modelled)",
                desc.topology
            );
        }
        // Without maintenance5 the point size is undefined unless the vertex shader
        // *writes* PointSize; a declaration does not prove a write, and this module
        // does not reflect shader bodies. Refuse rather than trust a decoration.
        ensure!(
            desc.topology != T::POINT_LIST || caps.maintenance5,
            "POINT_LIST needs maintenance5 (a PointSize write cannot be proven from the SPIR-V)"
        );

        // Vertex input.
        ensure!(
            desc.vertex_bindings.len() <= caps.max_vertex_input_bindings as usize,
            "{} vertex bindings exceed maxVertexInputBindings {}",
            desc.vertex_bindings.len(),
            caps.max_vertex_input_bindings
        );
        ensure!(
            desc.vertex_attributes.len() <= caps.max_vertex_input_attributes as usize,
            "{} vertex attributes exceed maxVertexInputAttributes {}",
            desc.vertex_attributes.len(),
            caps.max_vertex_input_attributes
        );
        let mut vertex: Vec<VertexBinding> = Vec::with_capacity(desc.vertex_bindings.len());
        for b in desc.vertex_bindings {
            ensure!(
                b.binding < caps.max_vertex_input_bindings,
                "vertex binding {} >= maxVertexInputBindings",
                b.binding
            );
            ensure!(
                !vertex.iter().any(|v| v.binding == b.binding),
                "vertex binding {} declared twice",
                b.binding
            );
            ensure!(
                b.stride <= caps.max_vertex_input_binding_stride,
                "vertex binding {} stride {} > maxVertexInputBindingStride {}",
                b.binding,
                b.stride,
                caps.max_vertex_input_binding_stride
            );
            ensure!(
                matches!(
                    b.input_rate,
                    vk::VertexInputRate::VERTEX | vk::VertexInputRate::INSTANCE
                ),
                "vertex binding {} has input rate {:?}",
                b.binding,
                b.input_rate
            );
            vertex.push(VertexBinding {
                binding: b.binding,
                stride: b.stride,
                rate: b.input_rate,
                attribute_end: 0,
                align: 1,
            });
        }
        let mut locations = Vec::with_capacity(desc.vertex_attributes.len());
        for a in desc.vertex_attributes {
            ensure!(
                a.location < caps.max_vertex_input_attributes,
                "vertex attribute location {} >= maxVertexInputAttributes",
                a.location
            );
            ensure!(
                !locations.contains(&a.location),
                "vertex attribute location {} declared twice",
                a.location
            );
            locations.push(a.location);
            ensure!(
                a.offset <= caps.max_vertex_input_attribute_offset,
                "vertex attribute {} offset {} > maxVertexInputAttributeOffset {}",
                a.location,
                a.offset,
                caps.max_vertex_input_attribute_offset
            );
            let fmt = vertex_format(a.format).with_context(|| {
                format!(
                    "vertex attribute {} format {:?} is not a mandatory VERTEX_BUFFER format",
                    a.location, a.format
                )
            })?;
            let binding = vertex
                .iter_mut()
                .find(|v| v.binding == a.binding)
                .with_context(|| {
                    format!(
                        "vertex attribute {} reads undeclared binding {}",
                        a.location, a.binding
                    )
                })?;
            ensure!(
                a.offset % fmt.align == 0,
                "vertex attribute {} offset {} not aligned to {} ({:?})",
                a.location,
                a.offset,
                fmt.align,
                a.format
            );
            binding.attribute_end = binding
                .attribute_end
                .max(u64::from(a.offset) + u64::from(fmt.size));
            binding.align = binding.align.max(u64::from(fmt.align));
        }
        // Every element address is base + n * stride, so the stride must keep the
        // alignment of every attribute fetched through the binding.
        for v in &vertex {
            ensure!(
                u64::from(v.stride) % v.align == 0,
                "vertex binding {} stride {} not aligned to its attributes' {}",
                v.binding,
                v.stride,
                v.align
            );
        }

        // Attachments.
        ensure!(
            desc.color_formats.len() <= caps.max_color_attachments as usize,
            "{} colour attachments exceed maxColorAttachments {}",
            desc.color_formats.len(),
            caps.max_color_attachments
        );
        for (slot, &format) in desc.color_formats.iter().enumerate() {
            ensure!(
                depth_stencil_aspects(format).is_none(),
                "colour slot {slot} has depth/stencil format {format:?}"
            );
        }
        let any_color = desc
            .color_formats
            .iter()
            .any(|&f| f != vk::Format::UNDEFINED);
        ensure!(
            desc.blend.len() == desc.color_formats.len(),
            "{} blend states for {} colour attachments",
            desc.blend.len(),
            desc.color_formats.len()
        );
        for (slot, blend) in desc.blend.iter().enumerate() {
            ensure!(
                caps.dual_src_blend || !names_dual_source(blend),
                "colour slot {slot} names an SRC1 blend factor (dualSrcBlend not available; \
                 the factor is invalid even with blending disabled)"
            );
        }
        if desc.blend.iter().any(uses_dual_source) {
            ensure!(
                desc.color_formats.len() <= caps.max_fragment_dual_src_attachments as usize,
                "dual-source blending with {} colour attachments exceeds maxFragmentDualSrcAttachments {}",
                desc.color_formats.len(),
                caps.max_fragment_dual_src_attachments
            );
        }
        if !caps.independent_blend {
            if let Some(first) = desc.blend.first() {
                ensure!(
                    desc.blend.iter().all(|b| same_blend(first, b)),
                    "per-attachment blend states differ (independentBlend not available)"
                );
            }
        }
        ensure!(
            desc.blend_constants.iter().all(|c| c.is_finite()),
            "blend constants are not finite"
        );
        if desc.fragment.is_none() {
            ensure!(!any_color, "colour attachments without a fragment shader");
        }
        match &desc.depth_stencil {
            Some(ds) => {
                let (depth, stencil) = depth_stencil_aspects(ds.format).with_context(|| {
                    format!("{:?} is not a depth/stencil attachment format", ds.format)
                })?;
                ensure!(
                    depth || !(ds.depth_test || ds.depth_write),
                    "depth test/write on stencil-only format {:?}",
                    ds.format
                );
                ensure!(
                    stencil || ds.stencil.is_none(),
                    "stencil test on depth-only format {:?}",
                    ds.format
                );
            }
            None => ensure!(
                any_color,
                "pipeline has no colour or depth/stencil attachment"
            ),
        }
        if let Some(bias) = &desc.raster.depth_bias {
            ensure!(
                desc.depth_stencil.is_some(),
                "depth bias without a depth attachment"
            );
            ensure!(
                bias.constant.is_finite() && bias.slope.is_finite() && bias.clamp.is_finite(),
                "depth bias is not finite"
            );
            ensure!(
                bias.clamp == 0.0 || caps.depth_bias_clamp,
                "depth bias clamp {} needs depthBiasClamp",
                bias.clamp
            );
        }
        ensure!(
            matches!(
                desc.raster.front_face,
                vk::FrontFace::COUNTER_CLOCKWISE | vk::FrontFace::CLOCKWISE
            ),
            "front face {:?}",
            desc.raster.front_face
        );
        ensure!(
            vk::CullModeFlags::FRONT_AND_BACK.contains(desc.raster.cull),
            "cull mode {:?}",
            desc.raster.cull
        );

        // Descriptor set layouts.
        ensure!(
            desc.set_layouts.len() <= caps.max_bound_descriptor_sets as usize,
            "{} descriptor sets exceed maxBoundDescriptorSets {}",
            desc.set_layouts.len(),
            caps.max_bound_descriptor_sets
        );
        let mut per_stage = [StageCounts::default(); 2];
        let mut per_layout = StageCounts::default();
        for (set, bindings) in desc.set_layouts.iter().enumerate() {
            for (i, b) in bindings.iter().enumerate() {
                ensure!(
                    !bindings[..i].iter().any(|o| o.binding == b.binding),
                    "set {set} binding {} declared twice",
                    b.binding
                );
                ensure!(
                    supported_descriptor(b.ty),
                    "set {set} binding {}: descriptor type {:?} is not supported",
                    b.binding,
                    b.ty
                );
                if b.count == 0 {
                    continue;
                }
                ensure!(
                    b.count == 1 || arrayable(b.ty),
                    "set {set} binding {}: {:?} arrays are not supported",
                    b.binding,
                    b.ty
                );
                ensure!(
                    !b.stages.is_empty() && RASTER_STAGES.contains(b.stages),
                    "set {set} binding {}: stages {:?} outside vertex|fragment",
                    b.binding,
                    b.stages
                );
                for (slot, stage) in [vk::ShaderStageFlags::VERTEX, vk::ShaderStageFlags::FRAGMENT]
                    .into_iter()
                    .enumerate()
                {
                    if b.stages.contains(stage) {
                        per_stage[slot].add(b.ty, b.count);
                    }
                }
                // Layout totals count each binding once, across all stages.
                per_layout.add(b.ty, b.count);
            }
        }
        // maxPerStageResources: for the fragment stage the colour attachments
        // count too (every colorAttachmentCount slot, conservatively).
        let fragment_attachments = if desc.fragment.is_some() {
            desc.color_formats.len() as u64
        } else {
            0
        };
        for ((counts, name), extra) in per_stage
            .iter()
            .zip(["vertex", "fragment"])
            .zip([0, fragment_attachments])
        {
            counts
                .check_stage(&caps, extra)
                .with_context(|| format!("{name} stage descriptor limits"))?;
        }
        per_layout
            .check_layout(&caps)
            .context("pipeline layout descriptor totals")?;

        // Push constant ranges.
        for (i, r) in desc.push_ranges.iter().enumerate() {
            ensure!(
                !r.stage_flags.is_empty() && RASTER_STAGES.contains(r.stage_flags),
                "push range {i} stages {:?} outside vertex|fragment",
                r.stage_flags
            );
            ensure!(
                r.offset % 4 == 0 && r.size % 4 == 0 && r.size > 0,
                "push range {i} offset {} size {} not 4-byte multiples",
                r.offset,
                r.size
            );
            ensure!(
                r.offset < caps.max_push_constants_size
                    && r.size <= caps.max_push_constants_size - r.offset,
                "push range {i} [{}, +{}) exceeds maxPushConstantsSize {}",
                r.offset,
                r.size,
                caps.max_push_constants_size
            );
            ensure!(
                !desc.push_ranges[..i]
                    .iter()
                    .any(|o| o.stage_flags.intersects(r.stage_flags)),
                "push range {i}: a stage appears in more than one range"
            );
        }

        Ok(Self {
            vertex,
            sets: desc.set_layouts.iter().map(|s| s.to_vec()).collect(),
            push_ranges: desc.push_ranges.to_vec(),
            caps,
        })
    }

    /// Validate one draw against this pipeline. GPU-free.
    pub fn check_draw(&self, spec: &DrawSpec) -> Result<()> {
        self.check_call(spec)?;
        self.check_vertex(spec)?;
        self.check_descriptors(spec)?;
        self.check_push(spec)?;
        check_viewport(&spec.viewport, &self.caps)?;
        check_scissor(&spec.scissor)
    }

    fn check_call(&self, spec: &DrawSpec) -> Result<()> {
        match spec.call {
            DrawCall::Indexed {
                index_count,
                first_index,
                instances,
                ..
            } => {
                ensure!(
                    index_count > 0 && instances > 0,
                    "empty indexed draw ({index_count} indices x {instances})"
                );
                let (slice, ty) = spec
                    .index
                    .as_ref()
                    .context("indexed draw without an index buffer")?;
                let size: u64 = match *ty {
                    vk::IndexType::UINT16 => 2,
                    vk::IndexType::UINT32 => 4,
                    other => bail!("index type {other:?} is not UINT16/UINT32"),
                };
                check_slice(slice, "index buffer")?;
                ensure!(
                    slice.offset % size == 0,
                    "index buffer offset {} not aligned to {size}",
                    slice.offset
                );
                let end = (u64::from(first_index) + u64::from(index_count)) * size;
                ensure!(
                    end <= slice.range,
                    "indices [{first_index}, +{index_count}) x {size} B = {end} B exceed the index slice range {}",
                    slice.range
                );
            }
            DrawCall::Auto {
                vertex_count,
                instances,
                ..
            } => {
                ensure!(
                    vertex_count > 0 && instances > 0,
                    "empty draw ({vertex_count} vertices x {instances})"
                );
                ensure!(
                    spec.index.is_none(),
                    "non-indexed draw supplied an index buffer"
                );
            }
        }
        Ok(())
    }

    fn check_vertex(&self, spec: &DrawSpec) -> Result<()> {
        for (i, (binding, _)) in spec.vertex.iter().enumerate() {
            ensure!(
                self.vertex.iter().any(|v| v.binding == *binding),
                "vertex buffer for undeclared binding {binding}"
            );
            ensure!(
                !spec.vertex[..i].iter().any(|(b, _)| b == binding),
                "vertex binding {binding} supplied twice"
            );
        }
        let instances = match spec.call {
            DrawCall::Indexed { instances, .. } | DrawCall::Auto { instances, .. } => instances,
        };
        for v in &self.vertex {
            let (_, slice) = spec
                .vertex
                .iter()
                .find(|(b, _)| *b == v.binding)
                .with_context(|| format!("no vertex buffer for binding {}", v.binding))?;
            check_slice(slice, "vertex buffer")?;
            ensure!(
                slice.offset % v.align == 0,
                "vertex binding {} offset {} not aligned to its attributes' {}",
                v.binding,
                slice.offset,
                v.align
            );
            if v.attribute_end == 0 {
                // Declared but no attribute reads it: nothing is fetched.
                continue;
            }
            // Highest element index the draw can fetch, where it is knowable.
            let last: u64 = match (v.rate, spec.call) {
                (vk::VertexInputRate::INSTANCE, _) => u64::from(instances) - 1,
                (
                    _,
                    DrawCall::Auto {
                        vertex_count,
                        first_vertex,
                        ..
                    },
                ) => u64::from(first_vertex) + u64::from(vertex_count) - 1,
                // Indexed: index values are producer data; only one element is provable.
                (_, DrawCall::Indexed { .. }) => 0,
            };
            let need = last
                .checked_mul(u64::from(v.stride))
                .and_then(|n| n.checked_add(v.attribute_end))
                .context("vertex range overflows")?;
            ensure!(
                need <= slice.range,
                "vertex binding {} needs {need} B (element {last}, stride {}, attributes end {}) but the slice holds {}",
                v.binding,
                v.stride,
                v.attribute_end,
                slice.range
            );
        }
        Ok(())
    }

    fn layout_binding(&self, set: u32, binding: u32) -> Result<&LayoutBinding> {
        let bindings = self
            .sets
            .get(set as usize)
            .with_context(|| format!("descriptor set {set} outside the layout"))?;
        bindings
            .iter()
            .find(|b| b.binding == binding && b.count > 0)
            .with_context(|| format!("set {set} binding {binding} is not in the layout"))
    }

    fn check_descriptors(&self, spec: &DrawSpec) -> Result<()> {
        for (i, w) in spec.descriptors.iter().enumerate() {
            let at = || format!("set {} binding {}", w.set, w.binding);
            ensure!(
                !spec.descriptors[..i]
                    .iter()
                    .any(|o| o.set == w.set && o.binding == w.binding),
                "{} written twice",
                at()
            );
            let layout = self.layout_binding(w.set, w.binding)?;
            ensure!(
                w.ty == layout.ty,
                "{}: write type {:?} but layout declares {:?}",
                at(),
                w.ty,
                layout.ty
            );
            let count = self.check_resource(w).with_context(at)?;
            ensure!(
                count == layout.count,
                "{}: {count} descriptors written but layout declares {}",
                at(),
                layout.count
            );
        }
        check_image_uses(spec)?;
        for (set, bindings) in self.sets.iter().enumerate() {
            for b in bindings.iter().filter(|b| b.count > 0) {
                ensure!(
                    spec.descriptors
                        .iter()
                        .any(|w| w.set as usize == set && w.binding == b.binding),
                    "set {set} binding {} ({:?}) has no descriptor",
                    b.binding,
                    b.ty
                );
            }
        }
        Ok(())
    }

    /// Returns the number of array elements the resource writes.
    fn check_resource(&self, w: &crate::startup_reader_draws::DescriptorWrite) -> Result<u32> {
        use vk::DescriptorType as D;
        let image_usage = |binding: &NativeBinding, need: vk::ImageUsageFlags| -> Result<()> {
            let NativeBinding::Image { usage, view, .. } = binding else {
                bail!("buffer binding in an image descriptor")
            };
            ensure!(*view != vk::ImageView::null(), "null image view");
            ensure!(usage.contains(need), "image usage {usage:?} lacks {need:?}");
            Ok(())
        };
        Ok(match &w.resource {
            DescriptorResource::Image {
                binding,
                layout_use,
            } => {
                match (w.ty, layout_use) {
                    (D::SAMPLED_IMAGE, ImageUse::Sampled) => {
                        image_usage(binding, vk::ImageUsageFlags::SAMPLED)?
                    }
                    (D::COMBINED_IMAGE_SAMPLER, ImageUse::Sampled) => {
                        ensure!(
                            w.sampler != vk::Sampler::null(),
                            "combined image sampler without a sampler"
                        );
                        image_usage(binding, vk::ImageUsageFlags::SAMPLED)?
                    }
                    (D::STORAGE_IMAGE, ImageUse::Storage) => {
                        image_usage(binding, vk::ImageUsageFlags::STORAGE)?
                    }
                    (ty, layout_use) => {
                        bail!("image used as {layout_use:?} in a {ty:?} graphics descriptor")
                    }
                }
                1
            }
            DescriptorResource::Buffer(slice) => {
                check_slice(slice, "descriptor buffer")?;
                let (align, max) = match w.ty {
                    D::UNIFORM_BUFFER => (
                        self.caps.min_uniform_buffer_offset_alignment,
                        self.caps.max_uniform_buffer_range,
                    ),
                    D::STORAGE_BUFFER => (
                        self.caps.min_storage_buffer_offset_alignment,
                        self.caps.max_storage_buffer_range,
                    ),
                    ty => bail!("buffer slice in a {ty:?} descriptor"),
                };
                ensure!(
                    align != 0 && slice.offset % align == 0,
                    "buffer offset {} not aligned to {align}",
                    slice.offset
                );
                ensure!(
                    slice.range <= u64::from(max),
                    "buffer range {} exceeds the device maximum {max}",
                    slice.range
                );
                1
            }
            DescriptorResource::Sampler(_) => {
                ensure!(
                    w.ty == D::SAMPLER,
                    "standalone sampler in a {:?} descriptor",
                    w.ty
                );
                ensure!(w.sampler != vk::Sampler::null(), "null standalone sampler");
                1
            }
            DescriptorResource::SamplerArray(samplers) => {
                ensure!(
                    w.ty == D::SAMPLER,
                    "sampler array in a {:?} descriptor",
                    w.ty
                );
                ensure!(
                    samplers.iter().all(|&s| s != vk::Sampler::null()),
                    "null sampler array element"
                );
                u32::try_from(samplers.len())?
            }
            DescriptorResource::Texel(texel) => {
                ensure!(
                    matches!(w.ty, D::UNIFORM_TEXEL_BUFFER | D::STORAGE_TEXEL_BUFFER),
                    "texel view in a {:?} descriptor",
                    w.ty
                );
                ensure!(
                    texel.view != vk::BufferView::null(),
                    "null texel buffer view"
                );
                1
            }
            DescriptorResource::ImageArray(images) => {
                ensure!(
                    w.ty == D::SAMPLED_IMAGE,
                    "image array in a {:?} descriptor",
                    w.ty
                );
                for (i, binding) in images.iter().enumerate() {
                    image_usage(binding, vk::ImageUsageFlags::SAMPLED)
                        .with_context(|| format!("array element {i}"))?;
                }
                u32::try_from(images.len())?
            }
        })
    }

    fn check_push(&self, spec: &DrawSpec) -> Result<()> {
        for (i, p) in spec.push.iter().enumerate() {
            let size = u32::try_from(p.bytes.len()).context("push constant block size")?;
            ensure!(
                !p.stages.is_empty() && p.offset % 4 == 0 && size % 4 == 0 && size > 0,
                "push {i}: stages {:?} offset {} size {size} (need stages, 4-byte multiples, nonzero)",
                p.stages,
                p.offset
            );
            let end = p.offset.checked_add(size).context("push range overflows")?;
            // vkCmdPushConstants: every byte must lie in a range for each pushed stage, and
            // every range overlapping a byte must have all its stages pushed.
            for byte in (p.offset..end).step_by(4) {
                let hits: Vec<_> = self
                    .push_ranges
                    .iter()
                    .filter(|r| byte >= r.offset && byte - r.offset < r.size)
                    .collect();
                let covered = hits
                    .iter()
                    .fold(vk::ShaderStageFlags::empty(), |a, r| a | r.stage_flags);
                ensure!(
                    covered.contains(p.stages),
                    "push {i}: byte {byte} is outside the declared ranges for {:?}",
                    p.stages
                );
                for r in hits {
                    ensure!(
                        p.stages.contains(r.stage_flags),
                        "push {i}: byte {byte} overlaps range {:?} [{}, +{}) but pushes only {:?}",
                        r.stage_flags,
                        r.offset,
                        r.size,
                        p.stages
                    );
                }
            }
        }
        // Every declared byte is pushed by this draw: no state inherited from an earlier draw.
        for r in &self.push_ranges {
            for byte in (r.offset..r.offset + r.size).step_by(4) {
                ensure!(
                    spec.push.iter().any(|p| {
                        p.stages.contains(r.stage_flags)
                            && byte >= p.offset
                            && ((byte - p.offset) as usize) < p.bytes.len()
                    }),
                    "push range {:?} [{}, +{}) byte {byte} is not supplied",
                    r.stage_flags,
                    r.offset,
                    r.size
                );
            }
        }
        Ok(())
    }
}

/// One `VkImage` may appear in several descriptors (and array elements) of a
/// draw, but the image tracker keeps one layout per image: every use must agree.
fn check_image_uses(spec: &DrawSpec) -> Result<()> {
    let mut seen: Vec<(vk::Image, ImageUse, u32, u32)> = Vec::new();
    for w in &spec.descriptors {
        let uses: Vec<(&NativeBinding, ImageUse)> = match &w.resource {
            DescriptorResource::Image {
                binding,
                layout_use,
            } => vec![(binding, *layout_use)],
            // prepare_reads transitions every array element for Sampled.
            DescriptorResource::ImageArray(images) => {
                images.iter().map(|b| (b, ImageUse::Sampled)).collect()
            }
            _ => continue,
        };
        for (binding, layout_use) in uses {
            let NativeBinding::Image { image, .. } = binding else {
                continue; // refused by check_resource
            };
            match seen.iter().find(|(i, ..)| i == image) {
                Some(&(_, first, set, at)) => ensure!(
                    first == layout_use,
                    "image {image:?} is used as {first:?} (set {set} binding {at}) and as \
                     {layout_use:?} (set {} binding {}) in one draw; one image has one layout",
                    w.set,
                    w.binding
                ),
                None => seen.push((*image, layout_use, w.set, w.binding)),
            }
        }
    }
    Ok(())
}

/// Descriptor counts by limit class. Widened to `u64` so sums cannot wrap.
#[derive(Clone, Copy, Default)]
struct StageCounts {
    samplers: u64,
    uniform_buffers: u64,
    storage_buffers: u64,
    sampled_images: u64,
    storage_images: u64,
}

impl StageCounts {
    /// Classes per the descriptor-limit definitions: COMBINED_IMAGE_SAMPLER counts
    /// as both a sampler and a sampled image, UNIFORM_TEXEL_BUFFER as a sampled
    /// image, STORAGE_TEXEL_BUFFER as a storage image.
    fn add(&mut self, ty: vk::DescriptorType, count: u32) {
        use vk::DescriptorType as D;
        let n = u64::from(count);
        match ty {
            D::SAMPLER => self.samplers += n,
            D::COMBINED_IMAGE_SAMPLER => {
                self.samplers += n;
                self.sampled_images += n;
            }
            D::SAMPLED_IMAGE | D::UNIFORM_TEXEL_BUFFER => self.sampled_images += n,
            D::STORAGE_IMAGE | D::STORAGE_TEXEL_BUFFER => self.storage_images += n,
            D::UNIFORM_BUFFER => self.uniform_buffers += n,
            D::STORAGE_BUFFER => self.storage_buffers += n,
            _ => {}
        }
    }

    fn check_limits(&self, limits: [(u32, &str); 5]) -> Result<()> {
        let counts = [
            self.samplers,
            self.uniform_buffers,
            self.storage_buffers,
            self.sampled_images,
            self.storage_images,
        ];
        for (count, (max, name)) in counts.into_iter().zip(limits) {
            ensure!(count <= u64::from(max), "{count} > {name} {max}");
        }
        Ok(())
    }

    /// Per-stage limits. `attachments` is the fragment stage's colour attachment
    /// count, which `maxPerStageResources` includes.
    fn check_stage(&self, caps: &DeviceCaps, attachments: u64) -> Result<()> {
        self.check_limits([
            (
                caps.max_per_stage_descriptor_samplers,
                "maxPerStageDescriptorSamplers",
            ),
            (
                caps.max_per_stage_descriptor_uniform_buffers,
                "maxPerStageDescriptorUniformBuffers",
            ),
            (
                caps.max_per_stage_descriptor_storage_buffers,
                "maxPerStageDescriptorStorageBuffers",
            ),
            (
                caps.max_per_stage_descriptor_sampled_images,
                "maxPerStageDescriptorSampledImages",
            ),
            (
                caps.max_per_stage_descriptor_storage_images,
                "maxPerStageDescriptorStorageImages",
            ),
        ])?;
        // Standalone samplers are not resources.
        let total = self.uniform_buffers
            + self.storage_buffers
            + self.sampled_images
            + self.storage_images
            + attachments;
        ensure!(
            total <= u64::from(caps.max_per_stage_resources),
            "{total} resources (including {attachments} colour attachments) > maxPerStageResources {}",
            caps.max_per_stage_resources
        );
        Ok(())
    }

    /// Whole-pipeline-layout limits across all sets and stages.
    fn check_layout(&self, caps: &DeviceCaps) -> Result<()> {
        self.check_limits([
            (caps.max_descriptor_set_samplers, "maxDescriptorSetSamplers"),
            (
                caps.max_descriptor_set_uniform_buffers,
                "maxDescriptorSetUniformBuffers",
            ),
            (
                caps.max_descriptor_set_storage_buffers,
                "maxDescriptorSetStorageBuffers",
            ),
            (
                caps.max_descriptor_set_sampled_images,
                "maxDescriptorSetSampledImages",
            ),
            (
                caps.max_descriptor_set_storage_images,
                "maxDescriptorSetStorageImages",
            ),
        ])
    }
}

fn check_slice(slice: &BufferSlice, what: &str) -> Result<()> {
    ensure!(
        slice.buffer != vk::Buffer::null(),
        "{what} is a null buffer"
    );
    ensure!(
        slice.range != vk::WHOLE_SIZE && slice.range > 0,
        "{what} needs an explicit nonzero range"
    );
    ensure!(
        slice.offset.checked_add(slice.range).is_some(),
        "{what} offset + range overflows"
    );
    Ok(())
}

pub(super) fn check_viewport(v: &vk::Viewport, caps: &DeviceCaps) -> Result<()> {
    ensure!(
        [v.x, v.y, v.width, v.height, v.min_depth, v.max_depth]
            .iter()
            .all(|f| f.is_finite()),
        "viewport is not finite: {v:?}"
    );
    // Negative height (y-flip) is core since Vulkan 1.1.
    ensure!(v.width > 0.0 && v.height != 0.0, "empty viewport {v:?}");
    ensure!(
        v.width <= caps.max_viewport_dimensions[0] as f32
            && v.height.abs() <= caps.max_viewport_dimensions[1] as f32,
        "viewport {}x{} exceeds maxViewportDimensions {:?}",
        v.width,
        v.height,
        caps.max_viewport_dimensions
    );
    let [lo, hi] = caps.viewport_bounds_range;
    ensure!(
        v.x >= lo
            && v.x + v.width <= hi
            && v.y.min(v.y + v.height) >= lo
            && v.y.max(v.y + v.height) <= hi,
        "viewport {v:?} outside viewportBoundsRange [{lo}, {hi}]"
    );
    ensure!(
        (0.0..=1.0).contains(&v.min_depth) && (0.0..=1.0).contains(&v.max_depth),
        "viewport depth [{}, {}] outside [0, 1] (depthRangeUnrestricted not modelled)",
        v.min_depth,
        v.max_depth
    );
    Ok(())
}

pub(super) fn check_scissor(s: &vk::Rect2D) -> Result<()> {
    ensure!(
        s.offset.x >= 0 && s.offset.y >= 0,
        "scissor offset {:?} is negative",
        s.offset
    );
    ensure!(
        s.extent.width > 0 && s.extent.height > 0,
        "empty scissor {s:?}"
    );
    ensure!(
        s.offset.x.checked_add_unsigned(s.extent.width).is_some()
            && s.offset.y.checked_add_unsigned(s.extent.height).is_some(),
        "scissor {s:?} overflows i32"
    );
    Ok(())
}
