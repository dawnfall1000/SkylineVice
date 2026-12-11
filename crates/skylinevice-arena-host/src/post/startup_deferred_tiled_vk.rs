//! Native Vulkan backend of the retail `deferred_tiled` pass producer.
//!
//! The producer supplies engine-owned resources by reflected path, not AGC
//! descriptor bytes. The Vulkan set and push ABI comes from the actual lower.
//! Keep the stock cuts guarded until their producers can supply every binding.
#![allow(dead_code)] // Not all title pass producers are armed.

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_menu_emitters::DirectCompute;
use crate::startup_reader_chokes::{Lease, Recording};
use crate::startup_sv_pixel_binding;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use sv_shader::{
    BindingDetail, Comp, DescKind, Descriptor, ImageDim, Lowered, Options, ResourcePath, Stage,
};

const EFFECT: &str = "deferred_tiled";
const PIXEL: &[u8] = b"TiledPixelTechnique";
const CLASSIFY: &[u8] = b"ComputeClassificationTechnique";
const PORTAL_STAGES: [(u8, u32); 2] = [(0, 161), (1, 345)];
const PORTAL_VERTEX_COUNT: u32 = 0x3c;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum TiledPass {
    Proxy(u8),
    Classification(u8),
}

/// The exact pass relationship is checked in the mounted FXDB, not reconstructed
/// by hashing a stage name or selecting the first successfully lowered stage.
pub(crate) fn lower_pass(db: &EffectReadiness, pass: TiledPass) -> Result<Vec<Lowered>> {
    lower_pass_with_features(db, pass, EnabledShaderFeatures::default())
}

pub(crate) fn lower_pass_with_features(
    db: &EffectReadiness,
    pass: TiledPass,
    enabled: EnabledShaderFeatures,
) -> Result<Vec<Lowered>> {
    let (technique, variation, expected): (&[u8], u8, &[(u8, u32)]) = match pass {
        TiledPass::Proxy(variation @ 0..=7) => {
            const PROXY: [[(u8, u32); 2]; 8] = [
                [(0, 153), (1, 343)],
                [(0, 154), (1, 344)],
                [(0, 155), (1, 343)],
                [(0, 156), (1, 344)],
                [(0, 157), (1, 343)],
                [(0, 158), (1, 344)],
                [(0, 159), (1, 343)],
                [(0, 160), (1, 344)],
            ];
            (PIXEL, variation, &PROXY[usize::from(variation)])
        }
        TiledPass::Proxy(8) => (PIXEL, 8, &PORTAL_STAGES),
        TiledPass::Classification(8..=11) => {
            bail!("deferred tiled laser/closest-depth needs native scene ray tracing")
        }
        TiledPass::Classification(variation @ 0..=14) => {
            const COMPUTE: [[(u8, u32); 1]; 15] = [
                [(5, 275)],
                [(5, 276)],
                [(5, 277)],
                [(5, 278)],
                [(5, 279)],
                [(5, 280)],
                [(5, 281)],
                [(5, 282)],
                [(5, 283)],
                [(5, 284)],
                [(5, 285)],
                [(5, 286)],
                [(5, 287)],
                [(5, 288)],
                [(5, 289)],
            ];
            (CLASSIFY, variation, &COMPUTE[usize::from(variation)])
        }
        _ => bail!("unknown deferred tiled pass {pass:?}"),
    };
    let effect = db
        .effect(EFFECT)
        .context("missing mounted deferred_tiled")?;
    let selector = effect
        .techniques
        .iter()
        .position(|t| {
            db.catalog()
                .bytes()
                .get(t.name.clone())
                .is_some_and(|s| s.strip_suffix(&[0]).unwrap_or(s) == technique)
        })
        .context("missing deferred tiled technique")?;
    let picked = effect
        .pass(selector, usize::from(variation))
        .context("missing exact deferred tiled variation")?;
    let actual = match picked.stages {
        PassStages::Graphics {
            vertex,
            fragment: Some(pixel),
            ..
        } => vec![vertex, pixel],
        PassStages::Compute(compute) => vec![compute],
        PassStages::Unlowered(why) => bail!("deferred tiled {pass:?}: {why}"),
        _ => bail!("incomplete deferred tiled stages for {pass:?}"),
    };
    ensure!(
        actual
            .iter()
            .map(|id| (id.family, id.ordinal))
            .eq(expected.iter().copied()),
        "deferred tiled {pass:?} stage identities changed: {actual:?}"
    );
    actual
        .into_iter()
        .map(|id: StageId| {
            let input = sv_shader::fxdb::pass_stage_input(db, &picked.stages, id)?;
            let mut hints = sv_shader::reflect::ReflectOptions::default();
            if id.family == 5 && id.ordinal == 277 {
                // 062F8FAB..062F9056 supplies the three full aliases at B9AAB00/08/10.
                // 041FD1AF/22D/2A1 build R32_UINT, not the offline default Float.
                for offset in [0, 0x10, 0x20] {
                    hints
                        .comp_hints
                        .insert(ResourcePath::user(0, offset).key(), Comp::Uint);
                }
            }
            let decoded = sv_shader::decode::decode_program_general(input.code)?;
            let reflected = sv_shader::reflect::reflect(&decoded, &input, &hints)?;
            ensure!(reflected.bindings.iter().all(|b| b.sampler.is_none() || !(b.compare || b.unnormalized)),
                "deferred tiled {pass:?} requires an unported comparison/unnormalized static sampler");
            startup_sv_pixel_binding::lower_stage_with_reflection(&input, &Options::default(), &hints, enabled)
                .with_context(|| format!("lower deferred tiled {pass:?} stage {id:?}"))
        })
        .collect()
}

fn ty(kind: &DescKind) -> vk::DescriptorType {
    vk::DescriptorType::from_raw(sv_shader::reflect::vk_descriptor_type(kind))
}

fn flags(stage: Stage) -> Result<vk::ShaderStageFlags> {
    Ok(match stage {
        Stage::Compute => vk::ShaderStageFlags::COMPUTE,
        Stage::Vertex => vk::ShaderStageFlags::VERTEX,
        Stage::Pixel => vk::ShaderStageFlags::FRAGMENT,
        _ => bail!("unsupported tiled stage {stage:?}"),
    })
}

/// The lowerer names every stage's first set 0 and starts its push block at 0.
/// Keep stage-local binding numbers (which include path/type aliases) and put
/// the PS block in a disjoint range, so push updates don't overwrite VS data.
fn relocate(stage: &Lowered, set: u32, push_offset: u32) -> Result<Vec<u32>> {
    ensure!(
        stage.spirv.get(..5).is_some_and(|h| h[0] == 0x0723_0203),
        "tiled SPIR-V header"
    );
    let mut words = stage.spirv.clone();
    let mut pointers = BTreeMap::new();
    let mut push_ptr = None;
    let mut seen = BTreeSet::new();
    for i in instruction_offsets(&words)? {
        match (words[i] & 0xffff, words[i] >> 16) {
            // OpTypePointer / OpVariable ; PushConstant storage class = 9.
            (32, 4) if words[i + 2] == 9 => {
                pointers.insert(words[i + 1], words[i + 3]);
            }
            (59, 4) if words[i + 3] == 9 => {
                ensure!(
                    push_ptr.replace(words[i + 1]).is_none(),
                    "multiple tiled push blocks"
                );
            }
            // OpDecorate DescriptorSet.
            (71, 4) if words[i + 2] == 34 => {
                ensure!(
                    words[i + 3] == 0 && seen.insert(words[i + 1]),
                    "unexpected tiled descriptor set"
                );
                words[i + 3] = set;
            }
            _ => {}
        }
    }
    ensure!(
        seen.len() == stage.descriptors.len(),
        "tiled descriptor reflection differs from module"
    );
    if stage.push.dwords != 0 {
        let block = pointers
            .get(&push_ptr.context("missing tiled push variable")?)
            .context("missing tiled push pointer type")?;
        let mut members = BTreeSet::new();
        for i in instruction_offsets(&words)? {
            // OpMemberDecorate Offset.
            if words[i] == ((5 << 16) | 72) && words[i + 1] == *block && words[i + 3] == 35 {
                ensure!(members.insert(words[i + 2]), "duplicate tiled push member");
                words[i + 4] = words[i + 4]
                    .checked_add(push_offset)
                    .context("tiled push offset overflow")?;
            }
        }
        ensure!(!members.is_empty(), "missing tiled push member offsets");
    } else {
        ensure!(push_ptr.is_none(), "unreflected tiled push block");
    }
    Ok(words)
}

fn instruction_offsets(words: &[u32]) -> Result<Vec<usize>> {
    let mut positions = Vec::new();
    let mut i = 5;
    while i < words.len() {
        let length = (words[i] >> 16) as usize;
        ensure!(
            length > 0 && length <= words.len() - i,
            "malformed tiled SPIR-V instruction"
        );
        positions.push(i);
        i += length;
    }
    Ok(positions)
}

/// Fixed state is the engine-owned render recipe selected by the upper cut.
/// This backend deliberately does not choose default cull/depth/blend state.
pub(crate) struct ProxyRaster<'a> {
    pub formats: &'a [vk::Format],
    pub depth_format: vk::Format,
    pub stencil_format: vk::Format,
    pub vertex_bindings: &'a [vk::VertexInputBindingDescription],
    pub vertex_attributes: &'a [vk::VertexInputAttributeDescription],
    pub raster: vk::PipelineRasterizationStateCreateInfo<'a>,
    pub depth: vk::PipelineDepthStencilStateCreateInfo<'a>,
    pub blend: &'a [vk::PipelineColorBlendAttachmentState],
    pub sample_mask: u32,
}

pub(crate) struct TiledPipeline {
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    stages: Vec<LayoutStage>,
    limits: vk::PhysicalDeviceLimits,
    point: vk::PipelineBindPoint,
    portal: bool,
}

struct LayoutStage {
    set: vk::DescriptorSetLayout,
    flags: vk::ShaderStageFlags,
    offset: u32,
    push: sv_shader::PushLayout,
    bindings: Vec<Descriptor>,
    samplers: BTreeMap<u32, vk::Sampler>,
}

impl Drop for TiledPipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            for stage in &self.stages {
                self.device.destroy_descriptor_set_layout(stage.set, None);
                for &sampler in stage.samplers.values() {
                    self.device.destroy_sampler(sampler, None);
                }
            }
        }
    }
}

fn check_device(
    stage: &Lowered,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    enabled: &vk::PhysicalDeviceFeatures,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    let mut float = vk::PhysicalDeviceFloatControlsProperties::default();
    let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
    unsafe {
        instance.get_physical_device_properties2(
            physical,
            &mut vk::PhysicalDeviceProperties2::default()
                .push_next(&mut float)
                .push_next(&mut subgroup),
        );
    }
    let mut subgroup_ops = vk::SubgroupFeatureFlags::empty();
    for i in instruction_offsets(&stage.spirv)? {
        if stage.spirv[i] != ((2 << 16) | 17) {
            continue;
        }
        match stage.spirv[i + 1] {
            1 | 46 | 47 | 50 => {} // Shader, SampledBuffer, ImageBuffer, ImageQuery.
            55 => ensure!(
                enabled.shader_storage_image_read_without_format != 0,
                "tiled stage needs shaderStorageImageReadWithoutFormat"
            ),
            56 => ensure!(
                enabled.shader_storage_image_write_without_format != 0,
                "tiled stage needs shaderStorageImageWriteWithoutFormat"
            ),
            61 => subgroup_ops |= vk::SubgroupFeatureFlags::BASIC,
            64 => subgroup_ops |= vk::SubgroupFeatureFlags::BALLOT,
            4465 => ensure!(
                float.shader_denorm_flush_to_zero_float32 != 0,
                "tiled stage needs float32 denorm flush"
            ),
            4466 => ensure!(
                float.shader_signed_zero_inf_nan_preserve_float32 != 0,
                "tiled stage needs float32 signed zero/Inf/NaN preservation"
            ),
            // build_with_features already checked the module against the
            // *enabled* feature pair on the device creating this pipeline.
            5087 if stage.requires_fragment_quad_control => {} // QuadControlKHR
            cap => bail!("unadmitted tiled SPIR-V capability {cap}"),
        }
    }
    if !subgroup_ops.is_empty() || stage.required_subgroup_size.is_some() {
        ensure!(
            subgroup.supported_stages.contains(flags(stage.stage)?)
                && subgroup.supported_operations.contains(subgroup_ops)
                && stage
                    .required_subgroup_size
                    .is_none_or(|size| subgroup.subgroup_size == size),
            "tiled subgroup policy not supported on current device"
        );
    }
    if stage.stage == Stage::Pixel && stage.descriptors.iter().any(|d| d.writable) {
        ensure!(
            enabled.fragment_stores_and_atomics != 0,
            "tiled proxy requires enabled fragmentStoresAndAtomics"
        );
    }
    if let Some(local) = stage.workgroup {
        ensure!(
            local
                .into_iter()
                .zip(limits.max_compute_work_group_size)
                .all(|(n, max)| n != 0 && n <= max)
                && local
                    .into_iter()
                    .try_fold(1u32, u32::checked_mul)
                    .is_some_and(|n| n <= limits.max_compute_work_group_invocations)
                && stage.uses_lds_dwords <= limits.max_compute_shared_memory_size / 4,
            "tiled workgroup exceeds device limits"
        );
    }
    Ok(())
}

fn static_sampler(device: &Device, words: [u32; 4]) -> Result<vk::Sampler> {
    // These are the exact fixed S# words used by the admitted depth/cone/water
    // stages. Refuse when an FXDB update needs reduced/compare/aniso sampling.
    let p = sv_shader::reflect::SamplerDesc::from_words(words).params(false, false);
    ensure!(
        !p.approximate
            && !p.unnormalized
            && p.anisotropy.is_none()
            && p.reduction == 0
            && [83_886_080, 173_015_040, 105_906_176].contains(&words[2])
            && [words[0], words[1], words[3]] == [146, 16_773_120, 0],
        "unadmitted tiled static sampler {words:08x?}"
    );
    Ok(unsafe {
        device.create_sampler(
            &vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::from_raw(p.mag_filter))
                .min_filter(vk::Filter::from_raw(p.min_filter))
                .mipmap_mode(vk::SamplerMipmapMode::from_raw(p.mipmap_mode))
                .address_mode_u(vk::SamplerAddressMode::from_raw(p.address[0]))
                .address_mode_v(vk::SamplerAddressMode::from_raw(p.address[1]))
                .address_mode_w(vk::SamplerAddressMode::from_raw(p.address[2]))
                .mip_lod_bias(p.mip_lod_bias)
                .min_lod(p.min_lod)
                .max_lod(p.max_lod),
            None,
        )?
    })
}

impl TiledPipeline {
    /// Call before first use while the engine owns the attachments and the
    /// fixed recipe. Store the resulting lease in the renderer generation.
    pub(crate) fn build(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        enabled: &vk::PhysicalDeviceFeatures,
        stages: &[Lowered],
        proxy: Option<&ProxyRaster<'_>>,
    ) -> Result<Arc<Self>> {
        Self::build_with_features(instance, physical, device, enabled, Default::default(), stages, proxy)
    }

    pub(crate) fn build_with_features(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        enabled: &vk::PhysicalDeviceFeatures,
        enabled_shader_features: EnabledShaderFeatures,
        stages: &[Lowered],
        proxy: Option<&ProxyRaster<'_>>,
    ) -> Result<Arc<Self>> {
        for stage in stages {
            startup_sv_pixel_binding::check_enabled_features(stage, enabled_shader_features)?;
        }
        let point = match (stages, proxy) {
            ([cs], None) if cs.stage == Stage::Compute && cs.workgroup.is_some() => {
                vk::PipelineBindPoint::COMPUTE
            }
            ([vs, ps], Some(_)) if vs.stage == Stage::Vertex && ps.stage == Stage::Pixel => {
                for input in ps.inputs.iter().filter(|s| s.builtin.is_none()) {
                    ensure!(
                        vs.outputs.iter().any(|o| o.builtin.is_none()
                            && o.location == input.location
                            && o.semantic == input.semantic
                            && o.components == input.components),
                        "tiled VS/PS interface mismatch for {input:?}"
                    );
                }
                vk::PipelineBindPoint::GRAPHICS
            }
            _ => bail!("wrong tiled pipeline stage combination"),
        };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            stages.len() <= limits.max_bound_descriptor_sets as usize,
            "tiled descriptor set limit"
        );
        let mut this = Self {
            device: device.clone(),
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            stages: Vec::new(),
            limits,
            point,
            portal: stages
                .iter()
                .map(|s| (s.key.family, s.key.ordinal))
                .eq(PORTAL_STAGES),
        };
        let mut next = 0u32;
        let mut push_ranges = Vec::new();
        let mut modules = Modules {
            device,
            list: Vec::new(),
        };
        for (index, stage) in stages.iter().enumerate() {
            check_device(stage, instance, physical, enabled, &limits)?;
            let flags = flags(stage.stage)?;
            let size = stage
                .push
                .dwords
                .checked_mul(4)
                .context("tiled push size overflow")?;
            ensure!(
                next.checked_add(size)
                    .is_some_and(|end| end <= limits.max_push_constants_size),
                "tiled push size exceeds maxPushConstantsSize"
            );
            let mut used = BTreeSet::new();
            for d in &stage.descriptors {
                ensure!(
                    d.set == 0 && used.insert(d.binding) && !d.source.dynamic,
                    "unexpected tiled descriptor identity {d:?}"
                );
                ensure!(
                    matches!(
                        d.detail,
                        BindingDetail::Single
                            | BindingDetail::AtomicImageR32Uint
                            | BindingDetail::TexelStoreChannels { .. }
                    ),
                    "unported tiled descriptor detail {d:?}"
                );
            }
            let spirv = relocate(stage, index as u32, next)?;
            let bindings: Vec<_> = stage
                .descriptors
                .iter()
                .map(|d| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(d.binding)
                        .descriptor_count(1)
                        .descriptor_type(ty(&d.kind))
                        .stage_flags(flags)
                })
                .collect();
            let set = unsafe {
                device.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )?
            };
            this.stages.push(LayoutStage {
                set,
                flags,
                offset: next,
                push: stage.push.clone(),
                bindings: stage.descriptors.clone(),
                samplers: BTreeMap::new(),
            });
            for d in &stage.descriptors {
                if let DescKind::Sampler {
                    static_words: Some(words),
                } = d.kind
                {
                    this.stages[index]
                        .samplers
                        .insert(d.binding, static_sampler(device, words)?);
                }
            }
            if size != 0 {
                push_ranges.push(
                    vk::PushConstantRange::default()
                        .stage_flags(flags)
                        .offset(next)
                        .size(size),
                );
            }
            next += size;
            modules.list.push(unsafe {
                device.create_shader_module(
                    &vk::ShaderModuleCreateInfo::default().code(&spirv),
                    None,
                )?
            });
        }
        let layouts: Vec<_> = this.stages.iter().map(|s| s.set).collect();
        this.layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&push_ranges),
                None,
            )?
        };
        let stage_infos: Vec<_> = this
            .stages
            .iter()
            .zip(&modules.list)
            .map(|(s, &m)| {
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(s.flags)
                    .module(m)
                    .name(c"main")
            })
            .collect();
        let result = if let Some(p) = proxy {
            ensure!(
                p.formats.len() == p.blend.len()
                    && p.formats.len() <= limits.max_color_attachments as usize,
                "tiled proxy attachment/blend mismatch"
            );
            ensure!(
                p.raster.rasterizer_discard_enable == 0,
                "proxy must rasterize even without color writes"
            );
            for s in stages {
                startup_sv_pixel_binding::check_lowered_rasterization(s, vk::SampleCountFlags::TYPE_1)?;
            }
            let attributes: BTreeSet<_> = p.vertex_attributes.iter().map(|a| a.location).collect();
            let expected: BTreeSet<_> = stages[0]
                .inputs
                .iter()
                .filter(|i| i.builtin.is_none())
                .map(|i| i.location)
                .collect();
            ensure!(
                attributes.len() == p.vertex_attributes.len() && attributes == expected,
                "tiled proxy native vertex declaration does not cover the lowered input locations"
            );
            let input = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(p.vertex_bindings)
                .vertex_attribute_descriptions(p.vertex_attributes);
            let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let viewport = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let dynamic = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
            let mask = [p.sample_mask];
            let ms = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1)
                .sample_mask(&mask);
            let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(p.blend);
            let mut rendering = vk::PipelineRenderingCreateInfo::default()
                .color_attachment_formats(p.formats)
                .depth_attachment_format(p.depth_format)
                .stencil_attachment_format(p.stencil_format);
            let info = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stage_infos)
                .layout(this.layout)
                .vertex_input_state(&input)
                .input_assembly_state(&assembly)
                .viewport_state(&viewport)
                .dynamic_state(&dynamic)
                .rasterization_state(&p.raster)
                .multisample_state(&ms)
                .depth_stencil_state(&p.depth)
                .color_blend_state(&blend)
                .push_next(&mut rendering);
            unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
        } else {
            unsafe {
                device.create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default()
                        .stage(stage_infos[0])
                        .layout(this.layout)],
                    None,
                )
            }
        };
        this.pipeline = match result {
            Ok(v) => v[0],
            Err((partial, error)) => {
                for handle in partial {
                    unsafe { device.destroy_pipeline(handle, None) };
                }
                return Err(error).context("build deferred tiled Vulkan pipeline");
            }
        };
        Ok(Arc::new(this))
    }

    pub(crate) fn descriptors(&self, stage: usize) -> &[Descriptor] {
        &self.stages[stage].bindings
    }
    pub(crate) fn push_layout(&self, stage: usize) -> &sv_shader::PushLayout {
        &self.stages[stage].push
    }
}

struct Modules<'a> {
    device: &'a Device,
    list: Vec<vk::ShaderModule>,
}
impl Drop for Modules<'_> {
    fn drop(&mut self) {
        for &m in &self.list {
            unsafe { self.device.destroy_shader_module(m, None) };
        }
    }
}

/// The producer resolves a path through native owners and supplies actual
/// view facts. `VkImageView` alone cannot communicate numeric class or usage.
#[derive(Clone, Copy)]
pub(crate) enum Resource {
    Buffer(vk::DescriptorBufferInfo),
    Texel {
        view: vk::BufferView,
        format: vk::Format,
        comp: Comp,
        components: u8,
        storage: bool,
    },
    Image {
        info: vk::DescriptorImageInfo,
        format: vk::Format,
        comp: Comp,
        dim: ImageDim,
        arrayed: bool,
        multisampled: bool,
        storage: bool,
        mip_count: u32,
    },
    Sampler(vk::Sampler),
}

pub(crate) struct Binding {
    pub(crate) source: ResourcePath,
    pub(crate) binding: u32,
    pub(crate) resource: Resource,
    pub(crate) lease: Lease,
}

pub(crate) struct StageBindings<'a> {
    pub(crate) bindings: &'a [Binding],
    /// Packed by `push_layout`: native scalar values and `buffer_stride_N`.
    /// Non-live console pointer words must not be interpreted by the host.
    pub(crate) push: &'a [u32],
}

struct BoundPass {
    pipeline: Arc<TiledPipeline>,
    pool: vk::DescriptorPool,
    sets: Vec<vk::DescriptorSet>,
    _leases: Vec<Lease>,
}
impl Drop for BoundPass {
    fn drop(&mut self) {
        unsafe {
            self.pipeline
                .device
                .destroy_descriptor_pool(self.pool, None)
        };
    }
}

fn check_resource(
    d: &Descriptor,
    resource: Resource,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    match (&d.kind, resource) {
        (DescKind::StorageBuffer | DescKind::UniformBuffer, Resource::Buffer(b)) => {
            let (align, max) = if d.kind == DescKind::StorageBuffer {
                (
                    limits.min_storage_buffer_offset_alignment,
                    limits.max_storage_buffer_range,
                )
            } else {
                (
                    limits.min_uniform_buffer_offset_alignment,
                    limits.max_uniform_buffer_range,
                )
            };
            ensure!(
                b.buffer != vk::Buffer::null()
                    && b.range != 0
                    && b.range <= u64::from(max)
                    && b.offset.is_multiple_of(align.max(1))
                    && b.offset.checked_add(b.range).is_some(),
                "invalid tiled buffer range"
            );
        }
        (
            DescKind::TexelBuffer { storage, comp },
            Resource::Texel {
                view,
                format,
                comp: actual,
                components,
                storage: is_storage,
            },
        ) => {
            ensure!(
                view != vk::BufferView::null()
                    && format != vk::Format::UNDEFINED
                    && *storage == is_storage
                    && *comp == actual,
                "tiled texel type does not match reflection"
            );
            if let BindingDetail::TexelStoreChannels { channels } = d.detail {
                ensure!(
                    (1..=channels).contains(&components),
                    "tiled texel store would overwrite channels absent from the PS5 write"
                );
            }
        }
        (
            DescKind::SampledImage {
                dim,
                arrayed,
                ms,
                comp,
            },
            Resource::Image {
                info,
                format,
                dim: actual_dim,
                arrayed: actual_arr,
                multisampled,
                comp: actual_comp,
                storage: false,
                ..
            },
        ) => {
            ensure!(
                info.image_view != vk::ImageView::null()
                    && format != vk::Format::UNDEFINED
                    && (*dim, *arrayed, *ms, *comp)
                        == (actual_dim, actual_arr, multisampled, actual_comp)
                    && matches!(
                        info.image_layout,
                        vk::ImageLayout::GENERAL
                            | vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                            | vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL
                            | vk::ImageLayout::DEPTH_READ_ONLY_OPTIMAL
                    ),
                "tiled sampled image does not match reflection"
            );
        }
        (
            DescKind::StorageImage { dim, arrayed, comp },
            Resource::Image {
                info,
                format,
                dim: actual_dim,
                arrayed: actual_arr,
                multisampled: false,
                comp: actual_comp,
                storage: true,
                mip_count,
            },
        ) => {
            ensure!(
                info.image_view != vk::ImageView::null()
                    && format != vk::Format::UNDEFINED
                    && info.image_layout == vk::ImageLayout::GENERAL
                    && (*dim, *arrayed, *comp) == (actual_dim, actual_arr, actual_comp)
                    && mip_count == 1,
                "tiled storage image does not match reflection"
            );
            if d.detail == BindingDetail::AtomicImageR32Uint {
                ensure!(
                    format == vk::Format::R32_UINT,
                    "tiled image atomics need R32_UINT"
                );
            }
        }
        (DescKind::Sampler { .. }, Resource::Sampler(sampler)) => {
            ensure!(sampler != vk::Sampler::null(), "missing tiled sampler")
        }
        _ => bail!("resource kind differs from tiled descriptor reflection"),
    }
    Ok(())
}

fn write(device: &Device, set: vk::DescriptorSet, d: &Descriptor, resource: Resource) {
    let write = vk::WriteDescriptorSet::default()
        .dst_set(set)
        .dst_binding(d.binding)
        .descriptor_type(ty(&d.kind));
    unsafe {
        match resource {
            Resource::Buffer(b) => device.update_descriptor_sets(&[write.buffer_info(&[b])], &[]),
            Resource::Texel { view, .. } => {
                device.update_descriptor_sets(&[write.texel_buffer_view(&[view])], &[])
            }
            Resource::Image { info, .. } => {
                device.update_descriptor_sets(&[write.image_info(&[info])], &[])
            }
            Resource::Sampler(sampler) => device.update_descriptor_sets(
                &[write.image_info(&[vk::DescriptorImageInfo::default().sampler(sampler)])],
                &[],
            ),
        }
    }
}

impl TiledPipeline {
    fn bind(self: &Arc<Self>, updates: &[StageBindings<'_>]) -> Result<Arc<BoundPass>> {
        ensure!(
            updates.len() == self.stages.len(),
            "incomplete tiled pass stage bindings"
        );
        let mut totals: BTreeMap<i32, u32> = BTreeMap::new();
        let mut writes = Vec::new();
        let mut leases = Vec::new();
        for (i, (stage, update)) in self.stages.iter().zip(updates).enumerate() {
            ensure!(
                update.push.len() == stage.push.dwords as usize,
                "tiled stage {i} push size differs from reflection"
            );
            ensure!(
                update.bindings.len() + stage.samplers.len() == stage.bindings.len(),
                "wrong tiled stage {i} resource count"
            );
            for d in &stage.bindings {
                *totals.entry(ty(&d.kind).as_raw()).or_default() += 1;
                let resource = if let Some(&sampler) = stage.samplers.get(&d.binding) {
                    Resource::Sampler(sampler)
                } else {
                    let mut matches = update
                        .bindings
                        .iter()
                        .filter(|b| b.binding == d.binding && b.source == d.source);
                    let b = matches.next().with_context(|| {
                        format!(
                            "missing tiled stage {i} binding {} ({})",
                            d.binding,
                            d.source.key()
                        )
                    })?;
                    ensure!(
                        matches.next().is_none(),
                        "duplicate tiled descriptor binding"
                    );
                    leases.push(b.lease.clone());
                    b.resource
                };
                check_resource(d, resource, &self.limits).with_context(|| {
                    format!("tiled stage {i} binding {} {}", d.binding, d.source.key())
                })?;
                writes.push((i, d, resource));
            }
        }
        let sizes: Vec<_> = totals
            .into_iter()
            .map(|(raw, n)| {
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::from_raw(raw))
                    .descriptor_count(n)
            })
            .collect();
        let device = &self.device;
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(self.stages.len() as u32)
                    .pool_sizes(&sizes),
                None,
            )?
        };
        let mut bound = BoundPass {
            pipeline: self.clone(),
            pool,
            sets: Vec::new(),
            _leases: leases,
        };
        let layouts: Vec<_> = self.stages.iter().map(|s| s.set).collect();
        bound.sets = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&layouts),
            )?
        };
        for (i, d, r) in writes {
            write(device, bound.sets[i], d, r);
        }
        Ok(Arc::new(bound))
    }

    /// # Safety
    /// Call outside rendering on the owning graphics/compute command buffer.
    /// The producer supplies the exact grid, scalar inputs, valid Vulkan view
    /// facts (including format features), and transitions/dependencies for this
    /// pass. This method retains immutable sets and all leases to retirement.
    pub(crate) unsafe fn dispatch(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        bindings: &StageBindings<'_>,
        groups: [u32; 3],
    ) -> Result<()> {
        // `Recording::dynamic_rendering` describes device capability, not an
        // open rendering scope (the active frame recorder sets it to true).
        // Scope exclusion is the unsafe caller's contract above: the frame
        // owner closes native raster scopes before returning across a guest
        // cut or invoking the next context-free pass. Testing this capability
        // flag here incorrectly refused every compute dispatch on that owner.
        ensure!(
            self.point == vk::PipelineBindPoint::COMPUTE
                && rec.device.handle() == self.device.handle(),
            "tiled dispatch is not on its owning compute recording"
        );
        let bound = self.bind(std::slice::from_ref(bindings))?;
        let push: Vec<_> = bindings.push.iter().flat_map(|x| x.to_le_bytes()).collect();
        let work = DirectCompute {
            pipeline: self.pipeline,
            layout: self.layout,
            sets: &bound.sets,
            push: &push,
            limits: self.limits.max_compute_work_group_count,
        };
        work.validate(rec.command, groups)?;
        (rec.retain)(bound.clone())?;
        unsafe { work.encode(rec.device, rec.command, groups) };
        Ok(())
    }

    fn encode_graphics_bindings(
        &self,
        rec: &Recording<'_>,
        bound: &BoundPass,
        bindings: &[StageBindings<'_>; 2],
    ) {
        let cmd = rec.command;
        let device = rec.device;
        unsafe {
            device.cmd_bind_pipeline(cmd, self.point, self.pipeline);
            device.cmd_bind_descriptor_sets(cmd, self.point, self.layout, 0, &bound.sets, &[]);
            for (s, u) in self.stages.iter().zip(bindings) {
                if !u.push.is_empty() {
                    let push: Vec<_> = u.push.iter().flat_map(|x| x.to_le_bytes()).collect();
                    device.cmd_push_constants(cmd, self.layout, s.flags, s.offset, &push);
                }
            }
        }
    }

    /// Engine portal draw at ELF 062FB4BA: non-indexed, 0x3c vertices, live
    /// instance count from the portal producer. This is only the draw;
    /// the pre-gate bind, stream generation and attachment work are separate.
    ///
    /// # Safety
    /// The caller must provide the exact compatible render scope, viewport,
    /// scissor and native vertex bindings; `stream` must own the bound slice.
    /// Descriptor input, attachment and stream synchronization must already
    /// belong to this recorder. Never call this below a stock console bind.
    pub(crate) unsafe fn draw_portal(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        bindings: &[StageBindings<'_>; 2],
        stream: Lease,
        instances: u32,
    ) -> Result<()> {
        ensure!(
            self.portal
                && self.point == vk::PipelineBindPoint::GRAPHICS
                && rec.dynamic_rendering
                && rec.device.handle() == self.device.handle()
                && rec.command != vk::CommandBuffer::null()
                && instances != 0,
            "wrong deferred portal pipeline/recording or no admitted instances"
        );
        let bound = self.bind(bindings)?;
        (rec.retain)(bound.clone())?;
        (rec.retain)(stream)?;
        self.encode_graphics_bindings(rec, &bound, bindings);
        unsafe {
            rec.device.cmd_draw(rec.command, PORTAL_VERTEX_COUNT, instances, 0, 0);
        }
        Ok(())
    }

    /// # Safety
    /// The producer must open compatible single-sample rendering, set exact
    /// viewport/scissor and bind any reflected vertex buffers before the draw.
    /// All writable fragment resources and their dependencies must be real
    /// engine resources; the index lease is held until GPU completion.
    pub(crate) unsafe fn draw_proxy(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        bindings: &[StageBindings<'_>; 2],
        index: crate::startup_reader_draws::BufferSlice,
        indices: u32,
        instances: u32,
    ) -> Result<()> {
        if indices == 0 || instances == 0 {
            return Ok(());
        }
        ensure!(
            !self.portal
                && self.point == vk::PipelineBindPoint::GRAPHICS
                && rec.device.handle() == self.device.handle()
                && rec.command != vk::CommandBuffer::null(),
            "wrong tiled proxy recording"
        );
        ensure!(
            index.buffer != vk::Buffer::null()
                && index.offset.is_multiple_of(2)
                && u64::from(indices) * 2 <= index.range,
            "invalid tiled proxy UINT16 index slice"
        );
        let bound = self.bind(bindings)?;
        (rec.retain)(bound.clone())?;
        (rec.retain)(index.lease)?;
        self.encode_graphics_bindings(rec, &bound, bindings);
        let cmd = rec.command;
        let device = rec.device;
        unsafe {
            device.cmd_bind_index_buffer(cmd, index.buffer, index.offset, vk::IndexType::UINT16);
            device.cmd_draw_indexed(cmd, indices, instances, 0, 0, 0);
        }
        Ok(())
    }
}
