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
    lower_pass_for(db, pass, enabled, &Default::default())
}

/// Engine-proven native view formats of integer tiled resources at lowering:
/// (family, ordinal, user root, byte offset, view format). The declared component
/// is `format_component` of the view (VUID-vkCmdDispatch-format-07753).
const OWNER_VIEW_FORMATS: &[(u8, u32, u16, u32, vk::Format)] = &[
    // CS277: 062F8FAB..062F9056 supplies the three full aliases at B9AAB00/08/10;
    // 041FD1AF/22D/2A1 build R32_UINT, not the offline default Float.
    (5, 277, 0, 0, vk::Format::R32_UINT),
    (5, 277, 0, 0x10, vk::Format::R32_UINT),
    (5, 277, 0, 0x20, vk::Format::R32_UINT),
    // CS280 job 82: 04249875..A8 supplies C15 (R8_UINT). The secondary bindings at
    // 0315F380/432 select D159 (R8_UINT) and D162 (R32_UINT).
    (5, 280, 0, 0x1230, vk::Format::R8_UINT),
    (5, 280, 2, 0x70, vk::Format::R8_UINT),
    (5, 280, 2, 0xf0, vk::Format::R32_UINT),
    // CS281: raw 32-bit tile masks, per-light flags and the derived output
    // (derived_clusters binds R32_UINT texel views).
    (5, 281, 0, 0x70, vk::Format::R32_UINT),
    (5, 281, 2, 0, vk::Format::R32_UINT),
    (5, 281, 2, 0x10, vk::Format::R32_UINT),
];

fn stage_flags(family: u8) -> Result<vk::ShaderStageFlags> {
    Ok(match family {
        0 => vk::ShaderStageFlags::VERTEX,
        1 => vk::ShaderStageFlags::FRAGMENT,
        5 => vk::ShaderStageFlags::COMPUTE,
        _ => bail!("deferred tiled stage family {family} has no Vulkan stage"),
    })
}

/// [`lower_pass_with_features`] for one bound-view component signature
/// (`binder::CompSignature`, stage flags per lowered stage). Owners that resolve
/// their views before lowering pass it here and keep it in their program/pipeline
/// key; the signature wins over [`OWNER_VIEW_FORMATS`] and adds typed storage formats.
pub(crate) fn lower_pass_for(
    db: &EffectReadiness,
    pass: TiledPass,
    enabled: EnabledShaderFeatures,
    comps: &crate::startup_sv_pixel_binding::binder::CompSignature,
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
            // AA3c: proven owner view formats give the component type; a bound-view
            // signature (below) overrides them and adds typed storage formats.
            for &(family, ordinal, user, offset, format) in OWNER_VIEW_FORMATS {
                if (id.family, id.ordinal) == (family, ordinal) {
                    hints.comp_hints.insert(
                        ResourcePath::user(user, offset).key(),
                        crate::startup_sv_pixel_binding::binder::format_component(format),
                    );
                }
            }
            if id.family == 1 && matches!(id.ordinal, 343 | 344) {
                // No proven view format at lowering: the MV-08 proxy owner lowers its
                // own bound-view signature (light_live PROXY_VARIANTS).
                hints.comp_hints.insert(ResourcePath::user(0, 0x20).key(), Comp::Uint);
            }
            comps.apply(&mut hints, stage_flags(id.family)?);
            let decoded = sv_shader::decode::decode_program_general(input.code)?;
            let reflected = sv_shader::reflect::reflect(&decoded, &input, &hints)?;
            ensure!(reflected.bindings.iter().all(|b| b.sampler.is_none() || !(b.compare || b.unnormalized)),
                "deferred tiled {pass:?} requires an unported comparison/unnormalized static sampler");
            startup_sv_pixel_binding::lower_stage_with_reflection(&input, &Options::default(), &hints, enabled)
                .with_context(|| format!("lower deferred tiled {pass:?} stage {id:?}"))
        })
        .collect()
}

/// Validate array shape before constructing any Vulkan object. A zero-entry table
/// still needs capacity for element zero. Only an explicit absent-texture
/// sentinel on a nullDescriptor device can replace a leased view there.
fn dynamic_source_supported(d: &Descriptor) -> bool {
    !d.source.dynamic
        || matches!(
            d.detail,
            BindingDetail::RuntimeSampledImageArray { .. }
                | BindingDetail::RuntimeSampledImageCount { .. }
        )
}
fn checked_array_count(bytes: &[u8], capacity: u32) -> Result<u32> {
    ensure!(
        bytes.len() == 4 && capacity > 0,
        "native sampled array count/capacity shape invalid"
    );
    let live = u32::from_le_bytes(bytes.try_into()?);
    ensure!(
        live <= capacity,
        "native sampled array live count exceeds allocated descriptor capacity"
    );
    Ok(live)
}
fn descriptor_counts(
    stage: usize,
    descriptors: &[Descriptor],
    arrays: &BTreeMap<(usize, u32), u32>,
) -> Result<BTreeMap<u32, u32>> {
    let mut counts = BTreeMap::new();
    for d in descriptors {
        let count = if matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }) {
            let n = *arrays
                .get(&(stage, d.binding))
                .context("missing finite sampled array capacity")?;
            ensure!(
                n > 0,
                "empty native sampled array (no dummy descriptor allowed)"
            );
            n
        } else {
            ensure!(
                !arrays.contains_key(&(stage, d.binding)),
                "capacity for non-array binding"
            );
            1
        };
        ensure!(
            counts.insert(d.binding, count).is_none(),
            "duplicate descriptor binding"
        );
        if let BindingDetail::RuntimeSampledImageCount { array_binding } = d.detail {
            ensure!(
                descriptors.iter().any(|a| a.binding == array_binding
                    && matches!(a.detail, BindingDetail::RuntimeSampledImageArray { .. })),
                "sampled count has no matching native array"
            );
        }
    }
    ensure!(
        arrays
            .keys()
            .filter(|(s, _)| *s == stage)
            .all(|(_, b)| counts.contains_key(b)),
        "capacity for unknown descriptor"
    );
    Ok(counts)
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
    pub overestimate: bool,
    pub raster: vk::PipelineRasterizationStateCreateInfo<'a>,
    pub depth: vk::PipelineDepthStencilStateCreateInfo<'a>,
    pub blend: &'a [vk::PipelineColorBlendAttachmentState],
    pub sample_mask: u32,
}

pub(crate) struct TiledPipeline {
    device: Device,
    null_descriptor: bool,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    stages: Vec<LayoutStage>,
    limits: vk::PhysicalDeviceLimits,
    point: vk::PipelineBindPoint,
    portal: bool,
    vertex_bindings: Vec<vk::VertexInputBindingDescription>,
}

struct LayoutStage {
    set: vk::DescriptorSetLayout,
    flags: vk::ShaderStageFlags,
    shader: (u8, u32),
    offset: u32,
    push: sv_shader::PushLayout,
    bindings: Vec<Descriptor>,
    samplers: BTreeMap<u32, vk::Sampler>,
    comparison_images: BTreeSet<u32>,
    depth_formats: BTreeSet<vk::Format>,
    counts: BTreeMap<u32, u32>,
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

/// SPIR-V capabilities gated by a core feature of the *enabled* device mask (the final
/// `VkDeviceCreateInfo::pEnabledFeatures`, not physical-device support).
fn check_core_feature_capability(cap: u32, enabled: &vk::PhysicalDeviceFeatures) -> Result<()> {
    match cap {
        // ImageGatherExtended: gathers with offsets (RDNA `image_gather4_lz_o`, CS131).
        25 => ensure!(
            enabled.shader_image_gather_extended != 0,
            "tiled stage declares ImageGatherExtended (25) and needs enabled shaderImageGatherExtended"
        ),
        55 => ensure!(
            enabled.shader_storage_image_read_without_format != 0,
            "tiled stage needs shaderStorageImageReadWithoutFormat"
        ),
        56 => ensure!(
            enabled.shader_storage_image_write_without_format != 0,
            "tiled stage needs shaderStorageImageWriteWithoutFormat"
        ),
        // StorageImageExtendedFormats: typed storage images of R8/R16/RG formats (MV-08 proxy
        // binding 14 USER[2]+0x70 as R8_UINT after the AA3b component variant).
        49 => ensure!(
            enabled.shader_storage_image_extended_formats != 0,
            "tiled stage declares StorageImageExtendedFormats (49) and needs enabled shaderStorageImageExtendedFormats"
        ),
        cap => bail!("capability {cap} has no core feature gate"),
    }
    Ok(())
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
            35 => ensure!(
                enabled.sample_rate_shading != 0,
                "tiled stage needs sampleRateShading (VUID-VkShaderModuleCreateInfo-pCode-08740)"
            ),
            1 | 43 | 46 | 47 | 50 => {} // Shader, SampledBuffer, ImageBuffer, ImageQuery.
            25 | 49 | 55 | 56 => check_core_feature_capability(stage.spirv[i + 1], enabled)?,
            61 => subgroup_ops |= vk::SubgroupFeatureFlags::BASIC,
            64 => subgroup_ops |= vk::SubgroupFeatureFlags::BALLOT,
            // FastMipMaps two-level variants exchange results between lanes.
            sv_shader::builder::cap::GROUP_NON_UNIFORM_SHUFFLE => subgroup_ops |= vk::SubgroupFeatureFlags::SHUFFLE,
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
            // CS1288 uses implicit LOD. build_with_arrays checks the enabled
            // linear derivative group feature before reaching this pass.
            sv_shader::builder::cap::COMPUTE_DERIVATIVE_GROUP_LINEAR_KHR
                if stage.stage == Stage::Compute => {}
            // ShaderNonUniform, RuntimeDescriptorArray, SampledImageArrayNonUniformIndexing:
            // checked against the enabled pair by check_enabled_features in build_with_arrays.
            5301 | 5302 | 5307 => {}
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

/// Pure admission rule for the fixed S# mapping: NEAREST/LINEAR filters and
/// mip mode, plain address modes, no reduction/aniso/unnormalized/approximation,
/// bounded LOD bias, and a non-inverted LOD range.
fn sampler_params_admitted(p: &sv_shader::reflect::SamplerParams, max_bias: f32) -> bool {
    !p.approximate
        && !p.unnormalized
        && p.anisotropy.is_none()
        && p.reduction == 0
        && p.address.into_iter().all(|a| (0..=3).contains(&a))
        && (!p.address.contains(&3) || matches!(p.border_color, 0 | 2 | 4))
        && p.mip_lod_bias.abs() <= max_bias
        && (0..=1).contains(&p.mag_filter)
        && (0..=1).contains(&p.min_filter)
        && (0..=1).contains(&p.mipmap_mode)
        && p.min_lod <= p.max_lod
}

/// All admitted border samplers use float color. Check actual OpSampledImage
/// constructions. OpImageFetch on a separate integer texture uses no sampler
/// (water patch CS2906 at 0x5b8 and 0x5c0). Conservatively require *every*
/// sampler pair in the mixed stage to be float until integer borders are owned.
fn require_float_sampling(words: &[u32]) -> Result<()> {
    use std::collections::BTreeSet;
    let mut floats = BTreeSet::new();
    let mut images = BTreeSet::new();
    let mut sampled = BTreeSet::new();
    ensure!(words.len() >= 5, "missing tiled SPIR-V header");
    for i in instruction_offsets(words)? {
        let n = (words[i] >> 16) as usize;
        match words[i] & 0xffff {
            22 => { // OpTypeFloat
                ensure!(n == 3, "invalid float type");
                floats.insert(words[i + 1]);
            }
            25 => { // OpTypeImage
                ensure!(n >= 9, "invalid image type");
                if floats.contains(&words[i + 2]) {
                    images.insert(words[i + 1]);
                }
            }
            27 => { // OpTypeSampledImage
                ensure!(n == 3, "invalid sampled image type");
                if images.contains(&words[i + 2]) {
                    sampled.insert(words[i + 1]);
                }
            }
            86 => ensure!(
                n == 5 && sampled.contains(&words[i + 1]),
                "tiled border sampler needs floating point sampled images"
            ),
            _ => {}
        }
    }
    Ok(())
}

#[path = "tiled_dref.rs"]
mod tiled_dref;

fn depth_comparison_formats(instance: &Instance, physical: vk::PhysicalDevice) -> BTreeSet<vk::Format> {
    [
        vk::Format::D16_UNORM, vk::Format::X8_D24_UNORM_PACK32, vk::Format::D32_SFLOAT,
        vk::Format::D16_UNORM_S8_UINT, vk::Format::D24_UNORM_S8_UINT, vk::Format::D32_SFLOAT_S8_UINT,
    ].into_iter().filter(|&format| {
        let mut flags = vk::FormatProperties3::default();
        let mut properties = vk::FormatProperties2::default().push_next(&mut flags);
        // SAFETY: this is the same instance and physical device used to create the pipeline.
        unsafe { instance.get_physical_device_format_properties2(physical, format, &mut properties) };
        flags.optimal_tiling_features.contains(vk::FormatFeatureFlags2::SAMPLED_IMAGE_DEPTH_COMPARISON)
    }).collect()
}

fn static_sampler(device: &Device, words: [u32; 4], detail: BindingDetail, max_bias: f32, stage: &Lowered) -> Result<vk::Sampler> {
    // These are the exact fixed S# words used by the admitted depth/cone/water
    // stages. Dref use selects comparison independently of the S# function bits.
    let p = sv_shader::reflect::SamplerDesc::from_words(words).params(false, false);
    ensure!(
        sampler_params_admitted(&p, max_bias),
        "unadmitted tiled static sampler {words:08x?}"
    );
    if p.address.contains(&3) {
        require_float_sampling(&stage.spirv)?;
    }
    startup_sv_pixel_binding::binder::ImmutableSampler::from_static(words, detail)?
        .create(device, None)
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
        Self::build_with_features(
            instance,
            physical,
            device,
            enabled,
            Default::default(),
            stages,
            proxy,
        )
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
        Self::build_with_arrays(
            instance,
            physical,
            device,
            enabled,
            enabled_shader_features,
            stages,
            proxy,
            &BTreeMap::new(),
        )
    }

    /// Finite, fully populated native arrays; counts are part of pipeline identity.
    /// No UPDATE_AFTER_BIND, partially-bound slots or descriptor-heap mirroring.
    pub(crate) fn build_with_arrays(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        enabled: &vk::PhysicalDeviceFeatures,
        enabled_shader_features: EnabledShaderFeatures,
        stages: &[Lowered],
        proxy: Option<&ProxyRaster<'_>>,
        arrays: &BTreeMap<(usize, u32), u32>,
    ) -> Result<Arc<Self>> {
        ensure!(
            arrays.keys().all(|(stage, _)| *stage < stages.len()),
            "array capacity for missing stage"
        );
        for stage in stages {
            startup_sv_pixel_binding::check_enabled_features(stage, enabled_shader_features)?;
            stage.check_compute_derivatives(enabled_shader_features.compute_derivative_group_linear())?;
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
            null_descriptor: enabled_shader_features.null_descriptor(),
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            stages: Vec::new(),
            limits,
            point,
            vertex_bindings: proxy.map_or_else(Vec::new, |p| p.vertex_bindings.to_vec()),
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
            let comparison_images = tiled_dref::comparison_images(&stage.spirv, &stage.descriptors)?;
            let depth_formats = if comparison_images.is_empty() {
                BTreeSet::new()
            } else {
                depth_comparison_formats(instance, physical)
            };
            let mut used = BTreeSet::new();
            for d in &stage.descriptors {
                ensure!(
                    d.set == 0 && used.insert(d.binding) && dynamic_source_supported(d),
                    "unexpected tiled descriptor identity {d:?}"
                );
                ensure!(
                    matches!(
                        d.detail,
                        BindingDetail::Single
                            | BindingDetail::ComparisonSampler
                            | BindingDetail::AtomicImageR32Uint
                            | BindingDetail::TexelStoreChannels { .. }
                            | BindingDetail::RuntimeSampledImageArray { .. }
                            | BindingDetail::RuntimeSampledImageCount { .. }
                    ),
                    "unported tiled descriptor detail {d:?}"
                );
            }
            let counts = descriptor_counts(index, &stage.descriptors, arrays)?;
            let sampled = stage
                .descriptors
                .iter()
                .filter(|d| matches!(d.kind, DescKind::SampledImage { .. }))
                .try_fold(0u32, |n, d| n.checked_add(counts[&d.binding]))
                .context("sampled descriptor count overflow")?;
            ensure!(
                sampled <= limits.max_per_stage_descriptor_sampled_images
                    && sampled <= limits.max_descriptor_set_sampled_images,
                "native sampled descriptor array exceeds enabled device layout limits"
            );
            let spirv = relocate(stage, index as u32, next)?;
            let bindings: Vec<_> = stage
                .descriptors
                .iter()
                .map(|d| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(d.binding)
                        .descriptor_count(counts[&d.binding])
                        .descriptor_type(ty(&d.kind))
                        .stage_flags(flags)
                })
                .collect();
            let layout_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
            let mut support = vk::DescriptorSetLayoutSupport::default();
            unsafe { device.get_descriptor_set_layout_support(&layout_info, &mut support) };
            ensure!(
                support.supported != 0,
                "tiled descriptor array layout unsupported"
            );
            let set = unsafe {
                device.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )?
            };
            this.stages.push(LayoutStage {
                set,
                flags,
                shader: (stage.key.family, stage.key.ordinal),
                offset: next,
                push: stage.push.clone(),
                bindings: stage.descriptors.clone(),
                samplers: BTreeMap::new(),
                comparison_images,
                depth_formats,
                counts,
            });
            for d in &stage.descriptors {
                if let DescKind::Sampler {
                    static_words: Some(words),
                } = d.kind
                {
                    this.stages[index].samplers.insert(
                        d.binding,
                        static_sampler(device, words, d.detail, limits.max_sampler_lod_bias, stage)?,
                    );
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
                startup_sv_pixel_binding::check_lowered_rasterization(
                    s,
                    vk::SampleCountFlags::TYPE_1,
                )?;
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
            let mut coverage = vk::PipelineRasterizationConservativeStateCreateInfoEXT::default()
                .conservative_rasterization_mode(vk::ConservativeRasterizationModeEXT::OVERESTIMATE);
            let mut raster = p.raster;
            if p.overestimate {
                ensure!(enabled_shader_features.conservative_rasterization,
                    "proxy requires VK_EXT_conservative_rasterization");
                raster = raster.push_next(&mut coverage);
            }
            let info = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stage_infos)
                .layout(this.layout)
                .vertex_input_state(&input)
                .input_assembly_state(&assembly)
                .viewport_state(&viewport)
                .dynamic_state(&dynamic)
                .rasterization_state(&raster)
                .multisample_state(&ms)
                .depth_stencil_state(&p.depth)
                .color_blend_state(&blend)
                .push_next(&mut rendering);
            unsafe { device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None) }
        } else {
            unsafe {
                device.create_compute_pipelines(
                    sv_vkcore::pipeline_cache::handle(&device),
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
    /// An engine-defined absent texture at sampled array index zero.
    NullSampledSlot,
    /// 0643AE32..0643AE48 publishes the absent auxiliary at +0x270.
    /// 08526A19 clears the corresponding descriptor for CS123.
    NullClassifierAux,
    /// Explicit null image records at 0643BDD9 and 0643C53D (City127).
    NullClassifierSample,
    NullClassifierStorage,
    /// Explicit zero A623/A624 records in the CS124 classifier context.
    NullClassifierBuffer,
    /// Zero planes at 0643BA40 / 0643D44B clear the read slot via 0009114B.
    NullPlaneBuffer,
    /// Uniform texel interpretation of the same absent plane publication.
    NullPlaneTexel,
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

#[derive(Clone)]
pub(crate) struct Binding {
    pub(crate) source: ResourcePath,
    pub(crate) binding: u32,
    pub(crate) resource: Resource,
    pub(crate) lease: Lease,
}

/// Immutable proof joining a native array's ordinal order and its actual GPU
/// count-buffer bytes. This is frame-local transport, not a second registry.
pub(crate) struct SampledArrayProof {
    pub stage: usize,
    pub binding: u32,
    pub ordered_views: Vec<vk::ImageView>,
    pub count: sv_prim::bind_tables::RingSlice,
}

pub(crate) struct StageBindings<'a> {
    pub(crate) bindings: &'a [Binding],
    /// Packed by `push_layout`: native scalar values and `buffer_stride_N`.
    /// Non-live console pointer words must not be interpreted by the host.
    pub(crate) push: &'a [u32],
}

pub(crate) struct PreparedTiledBindings {
    pipeline: Arc<TiledPipeline>,
    pool: vk::DescriptorPool,
    sets: Vec<vk::DescriptorSet>,
    _leases: Vec<Lease>,
    resources: Vec<Vec<Binding>>,
    pushes: Vec<Vec<u32>>,
}
impl Drop for PreparedTiledBindings {
    fn drop(&mut self) {
        unsafe {
            self.pipeline
                .device
                .destroy_descriptor_pool(self.pool, None)
        };
    }
}

fn check_null_sampled_slot(
    d: &Descriptor,
    element: u32,
    enabled: bool,
    first_view: Option<vk::ImageView>,
) -> Result<()> {
    ensure!(enabled, "null sampled slot requires enabled nullDescriptor");
    ensure!(
        element == 0 && first_view == Some(vk::ImageView::null()),
        "absent texture must be proven at sampled array element zero"
    );
    ensure!(
        !d.writable && d.source.dynamic && matches!((&d.kind, d.detail),
            (DescKind::SampledImage { dim, .. }, BindingDetail::RuntimeSampledImageArray { dim: array_dim, .. })
                if *dim == array_dim),
        "null slot requires a read-only runtime sampled image array"
    );
    Ok(())
}

fn check_null_classifier_aux(
    shader: (u8, u32),
    d: &Descriptor,
    element: u32,
    count: u32,
    enabled: bool,
) -> Result<()> {
    ensure!(enabled, "null classifier auxiliary requires enabled nullDescriptor");
    ensure!(
        shader == (5, 123) && d.source == ResourcePath::user(2, 0x110),
        "null classifier auxiliary requires CS123 USER2+0x110"
    );
    ensure!(
        element == 0 && count == 1 && !d.writable && d.detail == BindingDetail::Single
            && matches!(d.kind, DescKind::SampledImage {
                dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
            }),
        "null classifier auxiliary requires one read-only float 2D sampled image"
    );
    Ok(())
}

fn check_null_classifier_image(
    shader: (u8, u32),
    d: &Descriptor,
    resource: Resource,
    element: u32,
    count: u32,
    enabled: bool,
) -> Result<()> {
    ensure!(enabled, "null classifier image requires enabled nullDescriptor");
    ensure!(
        element == 0 && count == 1 && d.detail == BindingDetail::Single,
        "null classifier image requires a single descriptor"
    );
    let at = |user, byte| d.source == ResourcePath::user(user, byte);
    let selected = match (shader, resource) {
        ((5, 123), Resource::NullClassifierSample) => at(2, 0x70),
        ((5, 124), Resource::NullClassifierSample) => at(4, 0xb0) || at(4, 0x130),
        ((5, 123), Resource::NullClassifierStorage) => at(2, 0xf0),
        ((5, 124), Resource::NullClassifierStorage) => at(4, 0x220),
        _ => false,
    };
    ensure!(selected, "unverified null classifier image at {shader:?} {}", d.source.key());
    ensure!(
        matches!((resource, d.writable, &d.kind),
            (Resource::NullClassifierSample, false, DescKind::SampledImage {
                dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
            }) | (Resource::NullClassifierStorage, true, DescKind::StorageImage {
                dim: ImageDim::D2, arrayed: false, comp: Comp::Float,
            })
        ),
        "null classifier image access or type differs from reflection"
    );
    Ok(())
}

fn null_image_info(resource: Resource) -> vk::DescriptorImageInfo {
    let layout = if matches!(resource, Resource::NullClassifierStorage) {
        vk::ImageLayout::GENERAL
    } else {
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
    };
    vk::DescriptorImageInfo::default().image_view(vk::ImageView::null()).image_layout(layout)
}

fn check_null_classifier_buffer(
    shader: (u8, u32),
    d: &Descriptor,
    element: u32,
    count: u32,
    enabled: bool,
) -> Result<()> {
    ensure!(enabled, "null classifier buffer requires enabled nullDescriptor");
    ensure!(
        shader == (5, 124)
            && (d.source == ResourcePath::user(4, 0x20) || d.source == ResourcePath::user(4, 0x30)),
        "null classifier buffer requires CS124 USER4+0x20 or USER4+0x30"
    );
    ensure!(
        element == 0 && count == 1 && d.detail == BindingDetail::Single
            && !d.writable && d.kind == DescKind::StorageBuffer,
        "null classifier buffer requires one read-only storage buffer"
    );
    Ok(())
}

fn check_null_plane(
    d: &Descriptor,
    resource: Resource,
    element: u32,
    count: u32,
    enabled: bool,
) -> Result<()> {
    ensure!(enabled, "null shadow plane requires enabled nullDescriptor");
    ensure!(
        count == 1 && element == 0 && !d.writable && d.detail == BindingDetail::Single,
        "null shadow plane requires a single read-only descriptor"
    );
    ensure!(
        d.source == ResourcePath::user(2, 0x10) || d.source == ResourcePath::user(4, 0x30),
        "null shadow plane outside the two classifier plane slots"
    );
    ensure!(
        matches!(
            (resource, &d.kind),
            (Resource::NullPlaneBuffer, DescKind::StorageBuffer)
                | (Resource::NullPlaneTexel, DescKind::TexelBuffer { storage: false, comp: Comp::Float })
        ),
        "null shadow plane differs from reflected descriptor kind"
    );
    Ok(())
}

fn null_buffer_info() -> vk::DescriptorBufferInfo {
    vk::DescriptorBufferInfo::default()
        .buffer(vk::Buffer::null())
        .offset(0)
        .range(vk::WHOLE_SIZE)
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

fn write(
    device: &Device,
    set: vk::DescriptorSet,
    d: &Descriptor,
    element: u32,
    resource: Resource,
) {
    let write = vk::WriteDescriptorSet::default()
        .dst_set(set)
        .dst_binding(d.binding)
        .dst_array_element(element)
        .descriptor_type(ty(&d.kind));
    unsafe {
        match resource {
            Resource::NullSampledSlot | Resource::NullClassifierAux
            | Resource::NullClassifierSample | Resource::NullClassifierStorage => {
                let info = null_image_info(resource);
                device.update_descriptor_sets(&[write.image_info(&[info])], &[])
            }
            Resource::NullPlaneBuffer | Resource::NullClassifierBuffer => {
                device.update_descriptor_sets(&[write.buffer_info(&[null_buffer_info()])], &[])
            }
            Resource::NullPlaneTexel => {
                device.update_descriptor_sets(&[write.texel_buffer_view(&[vk::BufferView::null()])], &[])
            }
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
    pub(crate) fn prepare_bindings(
        self: &Arc<Self>,
        updates: &[StageBindings<'_>],
    ) -> Result<Arc<PreparedTiledBindings>> {
        ensure!(
            self.stages
                .iter()
                .flat_map(|s| &s.bindings)
                .all(|d| !matches!(
                    d.detail,
                    BindingDetail::RuntimeSampledImageArray { .. }
                        | BindingDetail::RuntimeSampledImageCount { .. }
                )),
            "sampled arrays require checked immutable count/order proofs via prepare_array_bindings"
        );
        self.prepare_bindings_inner(updates, &[])
    }

    /// # Safety
    /// Count ring slices are immutable copy-at-publish data for this complete
    /// prepared pass. `ordered_views` is the dense/source slot order used by its
    /// shader/remap producer. A null first view certifies the engine reserves
    /// slot zero for absence (CS2904/6 test the ID before any texture fetch).
    /// Every other entry must name a leased view.
    pub(crate) unsafe fn prepare_array_bindings(
        self: &Arc<Self>,
        updates: &[StageBindings<'_>],
        proofs: &[SampledArrayProof],
    ) -> Result<Arc<PreparedTiledBindings>> {
        let expected = self
            .stages
            .iter()
            .flat_map(|s| &s.bindings)
            .filter(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }))
            .count();
        ensure!(
            proofs.len() == expected,
            "missing/excess native sampled array proofs"
        );
        for (stage_index, stage) in self.stages.iter().enumerate() {
            for array in stage
                .bindings
                .iter()
                .filter(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. }))
            {
                let mut matching = proofs
                    .iter()
                    .filter(|p| p.stage == stage_index && p.binding == array.binding);
                let proof = matching.next().context("missing sampled array proof")?;
                ensure!(matching.next().is_none(), "duplicate sampled array proof");
                let capacity = stage.counts[&array.binding];
                ensure!(
                    proof.ordered_views.len() == capacity as usize && proof.count.range == 4,
                    "native sampled array capacity/count range differs from pipeline identity"
                );
                checked_array_count(unsafe { proof.count.bytes() }, capacity)?;
                let update = updates
                    .get(stage_index)
                    .context("missing sampled array stage")?;
                let actual: Vec<_> = update
                    .bindings
                    .iter()
                    .filter(|b| b.binding == array.binding && b.source == array.source)
                    .map(|b| match b.resource {
                        Resource::NullSampledSlot => Some(vk::ImageView::null()),
                        Resource::Image { info, .. } => Some(info.image_view),
                        _ => None,
                    })
                    .collect();
                ensure!(
                    actual.len() == proof.ordered_views.len()
                        && actual
                            .iter()
                            .zip(&proof.ordered_views)
                            .all(|(a, b)| *a == Some(*b)),
                    "sampled descriptor element order differs from native ordinal producer"
                );
                let count = stage
                    .bindings
                    .iter()
                    .find(|d| {
                        d.detail
                            == BindingDetail::RuntimeSampledImageCount {
                                array_binding: array.binding,
                            }
                    })
                    .context("sampled array count reflection missing")?;
                let count_binding = update
                    .bindings
                    .iter()
                    .find(|b| b.binding == count.binding && b.source == count.source)
                    .context("sampled count binding missing")?;
                ensure!(
                    matches!(count_binding.resource,Resource::Buffer(info) if info.buffer==proof.count.buffer
                    && info.offset==proof.count.offset && info.range==4)
                        && Arc::ptr_eq(&count_binding.lease, &proof.count.lease),
                    "sampled count descriptor does not name checked immutable count slice"
                );
            }
        }
        self.prepare_bindings_inner(updates, proofs)
    }

    fn prepare_bindings_inner(
        self: &Arc<Self>,
        updates: &[StageBindings<'_>],
        proofs: &[SampledArrayProof],
    ) -> Result<Arc<PreparedTiledBindings>> {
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
                update.bindings.len() + stage.samplers.len()
                    == stage.counts.values().map(|n| *n as usize).sum::<usize>(),
                "wrong tiled stage {i} resource count"
            );
            for d in &stage.bindings {
                let count = stage.counts[&d.binding];
                let total = totals.entry(ty(&d.kind).as_raw()).or_default();
                *total = total
                    .checked_add(count)
                    .context("tiled descriptor pool total overflow")?;
                let mut matches = update
                    .bindings
                    .iter()
                    .filter(|b| b.binding == d.binding && b.source == d.source);
                for element in 0..count {
                    let resource = if let Some(&sampler) = stage.samplers.get(&d.binding) {
                        Resource::Sampler(sampler)
                    } else {
                        let b = matches.next().with_context(|| {
                            format!(
                                "missing tiled stage {i} binding {} ({})",
                                d.binding,
                                d.source.key()
                            )
                        })?;
                        leases.push(b.lease.clone());
                        b.resource
                    };
                    if stage.comparison_images.contains(&d.binding) {
                        ensure!(matches!(resource, Resource::Image {
                            format, comp: Comp::Float, storage: false, multisampled: false, ..
                        } if stage.depth_formats.contains(&format)),
                            "tiled stage {i} Dref binding {} {} requires a comparison-capable depth view",
                            d.binding, d.source.key());
                    }
                    let checked = if matches!(resource, Resource::NullSampledSlot) {
                        let first_view = proofs.iter()
                            .find(|p| p.stage == i && p.binding == d.binding)
                            .and_then(|p| p.ordered_views.first().copied());
                        check_null_sampled_slot(d, element, self.null_descriptor, first_view)
                    } else if matches!(resource, Resource::NullClassifierAux) {
                        check_null_classifier_aux(stage.shader, d, element, count, self.null_descriptor)
                    } else if matches!(resource, Resource::NullClassifierSample | Resource::NullClassifierStorage) {
                        check_null_classifier_image(stage.shader, d, resource, element, count, self.null_descriptor)
                    } else if matches!(resource, Resource::NullClassifierBuffer) {
                        check_null_classifier_buffer(stage.shader, d, element, count, self.null_descriptor)
                    } else if matches!(resource, Resource::NullPlaneBuffer | Resource::NullPlaneTexel) {
                        check_null_plane(d, resource, element, count, self.null_descriptor)
                    } else {
                        check_resource(d, resource, &self.limits)
                    };
                    checked.with_context(|| {
                        format!("tiled stage {i} binding {} {}", d.binding, d.source.key())
                    })?;
                    writes.push((i, d, element, resource));
                }
                ensure!(matches.next().is_none(), "excess tiled array elements");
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
        let mut bound = PreparedTiledBindings {
            pipeline: self.clone(),
            pool,
            sets: Vec::new(),
            _leases: leases,
            resources: updates.iter().map(|s| s.bindings.to_vec()).collect(),
            pushes: updates.iter().map(|u| u.push.to_vec()).collect(),
        };
        let layouts: Vec<_> = self.stages.iter().map(|s| s.set).collect();
        bound.sets = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&layouts),
            )?
        };
        for (i, d, element, r) in writes {
            write(device, bound.sets[i], d, element, r);
        }
        Ok(Arc::new(bound))
    }

    /// Pipeline kind is immutable, used by full-plan admission.
    pub(crate) fn is_compute(&self) -> bool {
        self.point == vk::PipelineBindPoint::COMPUTE
    }
    pub(crate) fn stage_count(&self) -> usize {
        self.stages.len()
    }
    pub(crate) fn vertex_bindings(&self) -> &[vk::VertexInputBindingDescription] {
        &self.vertex_bindings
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
        let bound = self.prepare_bindings(std::slice::from_ref(bindings))?;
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
        bound: &PreparedTiledBindings,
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
        let bound = self.prepare_bindings(bindings)?;
        (rec.retain)(bound.clone())?;
        (rec.retain)(stream)?;
        self.encode_graphics_bindings(rec, &bound, bindings);
        unsafe {
            rec.device
                .cmd_draw(rec.command, PORTAL_VERTEX_COUNT, instances, 0, 0);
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
        let bound = self.prepare_bindings(bindings)?;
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

fn validate_indirect_span(
    arguments: &crate::startup_reader_draws::BufferSlice,
    usage: vk::BufferUsageFlags,
    byte_offset: u64,
) -> Result<()> {
    ensure!(
        usage
            .contains(vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER),
        "indirect producer allocation lacks STORAGE_BUFFER|INDIRECT_BUFFER usage"
    );
    ensure!(
        arguments.buffer != vk::Buffer::null()
            && arguments.range != vk::WHOLE_SIZE
            && arguments.offset.checked_add(arguments.range).is_some()
            && arguments
                .offset
                .checked_add(byte_offset)
                .is_some_and(|o| o.is_multiple_of(4))
            && byte_offset
                .checked_add(12)
                .is_some_and(|end| end <= arguments.range),
        "invalid selected indirect argument range"
    );
    Ok(())
}

impl PreparedTiledBindings {
    pub(crate) fn resources(&self, stage: usize) -> &[Binding] {
        &self.resources[stage]
    }
    pub(crate) fn validate_dispatch(&self, rec: &Recording<'_>, groups: [u32; 3]) -> Result<()> {
        self.validate_recording(rec, false)?;
        self.validate_grid(groups)
    }
    pub(crate) fn validate_indirect(
        &self,
        rec: &Recording<'_>,
        arguments: &crate::startup_reader_draws::BufferSlice,
        usage: vk::BufferUsageFlags,
        byte_offset: u64,
    ) -> Result<()> {
        self.validate_recording(rec, false)?;
        validate_indirect_span(arguments, usage, byte_offset)
    }
    pub(crate) fn is_compute(&self) -> bool {
        self.pipeline.is_compute()
    }

    pub(crate) fn validate_recording(&self, rec: &Recording<'_>, graphics: bool) -> Result<()> {
        ensure!(
            rec.device.handle() == self.pipeline.device.handle()
                && rec.command != vk::CommandBuffer::null(),
            "foreign or absent tiled recording"
        );
        ensure!(
            graphics != self.pipeline.is_compute(),
            "tiled pipeline kind mismatch"
        );
        Ok(())
    }

    pub(crate) fn validate_grid(&self, groups: [u32; 3]) -> Result<()> {
        ensure!(
            self.is_compute()
                && groups
                    .into_iter()
                    .zip(self.pipeline.limits.max_compute_work_group_count)
                    .all(|(n, limit)| n > 0 && n <= limit),
            "empty/oversized selected dispatch"
        );
        Ok(())
    }

    /// # Safety
    /// Compatible source-selected rendering scope and vertex streams are open.
    pub(crate) unsafe fn draw_vertices(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        vertices: u32,
        instances: u32,
    ) -> Result<()> {
        unsafe { self.draw_vertices_from(rec, vertices, instances, 0) }
    }

    /// [`Self::draw_vertices`] from `first_vertex` of the bound stream (the stock
    /// `RendererDrawAuto` first-vertex register, e.g. the 062FB4BA portal reserve).
    ///
    /// # Safety
    /// As [`Self::draw_vertices`]; the bound stream covers `first_vertex + vertices`.
    pub(crate) unsafe fn draw_vertices_from(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        vertices: u32,
        instances: u32,
        first_vertex: u32,
    ) -> Result<()> {
        self.validate_recording(rec, true)?;
        ensure!(vertices > 0 && instances > 0, "empty selected raster draw");
        ensure!(first_vertex.checked_add(vertices).is_some(), "selected raster vertex range overflows");
        (rec.retain)(self.clone())?;
        self.encode(rec);
        unsafe { rec.device.cmd_draw(rec.command, vertices, instances, first_vertex, 0) };
        Ok(())
    }

    fn encode(&self, rec: &Recording<'_>) {
        unsafe {
            rec.device
                .cmd_bind_pipeline(rec.command, self.pipeline.point, self.pipeline.pipeline);
            rec.device.cmd_bind_descriptor_sets(
                rec.command,
                self.pipeline.point,
                self.pipeline.layout,
                0,
                &self.sets,
                &[],
            );
            for (s, push) in self.pipeline.stages.iter().zip(&self.pushes) {
                if !push.is_empty() {
                    let bytes: Vec<_> = push.iter().flat_map(|x| x.to_le_bytes()).collect();
                    rec.device.cmd_push_constants(
                        rec.command,
                        self.pipeline.layout,
                        s.flags,
                        s.offset,
                        &bytes,
                    );
                }
            }
        }
    }

    /// # Safety
    /// The caller owns an OUTSIDE-rendering scope, synchronized resources and
    /// same-queue producer dependencies. `dynamic_rendering` in older adapters
    /// means device capability, not scope state, and is intentionally not used.
    pub(crate) unsafe fn dispatch(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        groups: [u32; 3],
    ) -> Result<()> {
        self.validate_recording(rec, false)?;
        self.validate_grid(groups)?;
        (rec.retain)(self.clone())?;
        self.encode(rec);
        unsafe {
            rec.device
                .cmd_dispatch(rec.command, groups[0], groups[1], groups[2])
        };
        Ok(())
    }

    /// # Safety
    /// As `dispatch`, plus INDIRECT_BUFFER usage, initialized valid XYZ counts
    /// and storage-write -> DRAW_INDIRECT/INDIRECT_COMMAND_READ visibility.
    /// `byte_offset` is relative to the leased argument slice, not its buffer.
    pub(crate) unsafe fn dispatch_indirect(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        arguments: crate::startup_reader_draws::BufferSlice,
        usage: vk::BufferUsageFlags,
        byte_offset: u64,
    ) -> Result<()> {
        self.validate_indirect(rec, &arguments, usage, byte_offset)?;
        (rec.retain)(self.clone())?;
        (rec.retain)(arguments.lease)?;
        let barrier = vk::BufferMemoryBarrier2::default()
            .buffer(arguments.buffer)
            .offset(arguments.offset + byte_offset)
            .size(12)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::DRAW_INDIRECT)
            .dst_access_mask(vk::AccessFlags2::INDIRECT_COMMAND_READ);
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
            );
        }
        self.encode(rec);
        unsafe {
            rec.device.cmd_dispatch_indirect(
                rec.command,
                arguments.buffer,
                arguments.offset + byte_offset,
            )
        };
        Ok(())
    }

    /// # Safety
    /// Called within the producer's compatible attachmentless rendering scope.
    /// Its viewport/scissor and exact vertex stream are already bound.
    pub(crate) unsafe fn draw_indexed(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        index: crate::startup_reader_draws::BufferSlice,
        indices: u32,
        instances: u32,
    ) -> Result<()> {
        self.validate_recording(rec, true)?;
        ensure!(
            indices > 0
                && instances > 0
                && index.buffer != vk::Buffer::null()
                && index.offset.is_multiple_of(2)
                && u64::from(indices) * 2 <= index.range,
            "empty or invalid selected proxy draw"
        );
        (rec.retain)(self.clone())?;
        (rec.retain)(index.lease)?;
        self.encode(rec);
        unsafe {
            rec.device.cmd_bind_index_buffer(
                rec.command,
                index.buffer,
                index.offset,
                vk::IndexType::UINT16,
            );
            rec.device
                .cmd_draw_indexed(rec.command, indices, instances, 0, 0, 0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounted_cs280_integer_storage_views() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_one};
        use std::io::{Read, Seek, SeekFrom};

        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember {
                expected_path: member,
                opened_path: member,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?;
        let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, EFFECT)?;
        let lowered = lower_pass(&db, TiledPass::Classification(5))?;
        let [cs] = lowered.as_slice() else {
            bail!("expected a single depth processing stage")
        };
        let image = |comp| DescKind::StorageImage { dim: ImageDim::D2, arrayed: false, comp };
        for (binding, user, offset, expected) in [
            (9, 0, 0x1230, DescKind::TexelBuffer { storage: true, comp: Comp::Uint }),
            (15, 2, 0xf0, image(Comp::Uint)),
            (16, 2, 0x70, image(Comp::Uint)),
            (10, 2, 0x130, image(Comp::Float)),
        ] {
            let d = cs.descriptors.iter().find(|d| d.binding == binding)
                .with_context(|| format!("missing CS280 binding {binding}"))?;
            assert!(d.writable);
            assert_eq!(d.source, ResourcePath::user(user, offset));
            assert_eq!(d.kind, expected, "CS280 binding {binding}");
        }
        Ok(())
    }

    #[test]
    fn image_gather_extended_admitted_only_with_enabled_feature() {
        let off = vk::PhysicalDeviceFeatures::default();
        let error = check_core_feature_capability(25, &off).unwrap_err().to_string();
        assert!(error.contains("ImageGatherExtended (25)"), "{error}");
        assert!(error.contains("shaderImageGatherExtended"), "{error}");
        let on = vk::PhysicalDeviceFeatures::default().shader_image_gather_extended(true);
        assert!(check_core_feature_capability(25, &on).is_ok());
        // The gather gate does not admit the formatless storage capabilities.
        assert!(check_core_feature_capability(55, &on).is_err());
        assert!(check_core_feature_capability(56, &on).is_err());
        assert!(check_core_feature_capability(24, &on).is_err());
    }

    #[test]
    fn border_sampling_checks_pairs_in_mixed_stages() {
        let mut words = vec![0x07230203, 0, 0, 10, 0,
            3 << 16 | 22, 1, 32,
            4 << 16 | 21, 2, 32, 0,
            9 << 16 | 25, 3, 1, 1, 0, 0, 0, 1, 0,
            9 << 16 | 25, 4, 2, 1, 0, 0, 0, 1, 0,
            3 << 16 | 27, 5, 3,
            3 << 16 | 27, 6, 4,
            5 << 16 | 86, 5, 7, 8, 9];
        require_float_sampling(&words).unwrap();
        let ty = words.len() - 4;
        words[ty] = 6;
        assert!(require_float_sampling(&words).is_err());
        words[ty] = 99;
        assert!(require_float_sampling(&words).is_err());
    }

    #[test]
    fn tiled_indirect_span_usage_alignment_and_overflow() {
        use ash::vk::Handle;
        let mut a = crate::startup_reader_draws::BufferSlice {
            buffer: vk::Buffer::from_raw(1),
            offset: 0,
            range: 800,
            lease: Arc::new(()),
        };
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER;
        assert!(validate_indirect_span(&a, usage, 17 * 32).is_ok());
        assert!(validate_indirect_span(&a, usage, 17 * 32 + 2).is_err());
        assert!(validate_indirect_span(&a, usage, 800).is_err());
        assert!(validate_indirect_span(&a, vk::BufferUsageFlags::STORAGE_BUFFER, 0).is_err());
        assert!(validate_indirect_span(&a, vk::BufferUsageFlags::INDIRECT_BUFFER, 0).is_err());
        a.offset = u64::MAX - 4;
        a.range = 8;
        assert!(validate_indirect_span(&a, usage, 0).is_err());
    }
    use sv_shader::reflect::SamplerParams;

    fn path(byte: u32, dynamic: bool) -> ResourcePath {
        ResourcePath {
            user_sgpr: 0,
            chain: vec![],
            byte,
            dynamic,
        }
    }

    fn scalar(binding: u32) -> Descriptor {
        Descriptor {
            set: 0,
            binding,
            kind: DescKind::StorageBuffer,
            source: path(0x10 * binding, false),
            writable: false,
            detail: BindingDetail::Single,
        }
    }

    fn array(binding: u32) -> Descriptor {
        Descriptor {
            set: 0,
            binding,
            kind: DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            source: path(0x100, true),
            writable: false,
            detail: BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            },
        }
    }

    fn count(binding: u32, array_binding: u32) -> Descriptor {
        Descriptor {
            set: 0,
            binding,
            kind: DescKind::StorageBuffer,
            source: path(0x200, false),
            writable: false,
            detail: BindingDetail::RuntimeSampledImageCount { array_binding },
        }
    }

    #[test]
    fn null_classifier_buffer_only_accepts_both_static_cs124_read_slots() {
        use super::check_null_classifier_buffer as check;
        let shader = (5, 124);
        for byte in [0x20, 0x30] {
            let d = Descriptor { source: ResourcePath::user(4, byte), ..scalar(1) };
            assert!(check(shader, &d, 0, 1, true).is_ok());
            assert!(check(shader, &d, 0, 1, false).is_err());
            assert!(check(shader, &d, 1, 1, true).is_err());
            assert!(check(shader, &d, 0, 2, true).is_err());
            assert!(check((1, 124), &d, 0, 1, true).is_err());
            assert!(check((5, 123), &d, 0, 1, true).is_err());
            assert!(check_null_plane(&d, Resource::NullClassifierBuffer, 0, 1, true).is_err());
            let mut dynamic = d.source.clone();
            dynamic.dynamic = true;
            let mut indirect = d.source.clone();
            indirect.chain.push((0x40, false));
            for invalid in [
                Descriptor { source: dynamic, ..d.clone() },
                Descriptor { source: indirect, ..d.clone() },
                Descriptor { source: ResourcePath::user(2, byte), ..d.clone() },
                Descriptor { source: ResourcePath::user(4, 0x40), ..d.clone() },
                Descriptor { writable: true, ..d.clone() },
                Descriptor { detail: count(2, 1).detail, ..d.clone() },
                Descriptor { kind: DescKind::UniformBuffer, ..d.clone() },
                Descriptor { kind: DescKind::TexelBuffer { storage: false, comp: Comp::Float }, ..d.clone() },
            ] {
                assert!(check(shader, &invalid, 0, 1, true).is_err());
            }
        }
        let info = null_buffer_info();
        assert_eq!((info.buffer, info.offset, info.range), (vk::Buffer::null(), 0, vk::WHOLE_SIZE));
    }

    #[test]
    fn null_classifier_images_require_the_observed_shader_path_and_access() {
        use super::check_null_classifier_image as check;
        use Resource::{NullClassifierSample as Sample, NullClassifierStorage as Storage};
        for (ordinal, user, byte, resource) in [
            (123, 2, 0x70, Sample),
            (124, 4, 0xb0, Sample),
            (124, 4, 0x130, Sample),
            (123, 2, 0xf0, Storage),
            (124, 4, 0x220, Storage),
        ] {
            let shader = (5, ordinal);
            let writable = matches!(resource, Storage);
            let kind = if writable {
                DescKind::StorageImage { dim: ImageDim::D2, arrayed: false, comp: Comp::Float }
            } else {
                array(1).kind
            };
            let d = Descriptor { source: ResourcePath::user(user, byte), kind, writable, ..scalar(1) };
            assert!(check(shader, &d, resource, 0, 1, true).is_ok());
            assert!(check(shader, &d, resource, 0, 1, false).is_err());
            assert!(check(shader, &d, resource, 1, 1, true).is_err());
            assert!(check(shader, &d, resource, 0, 2, true).is_err());
            assert!(check((1, ordinal), &d, resource, 0, 1, true).is_err());
            assert!(check((5, if ordinal == 123 { 124 } else { 123 }), &d, resource, 0, 1, true).is_err());
            assert!(check(shader, &d, if writable { Sample } else { Storage }, 0, 1, true).is_err());
            assert!(check_null_classifier_aux(shader, &d, 0, 1, true).is_err());
            let mut dynamic = d.source.clone();
            dynamic.dynamic = true;
            let mut indirect = d.source.clone();
            indirect.chain.push((0x40, false));
            for invalid in [
                Descriptor { source: dynamic, ..d.clone() },
                Descriptor { source: indirect, ..d.clone() },
                Descriptor { source: ResourcePath::user(0, byte), ..d.clone() },
                Descriptor { source: ResourcePath::user(user, 0x110), ..d.clone() },
                Descriptor { writable: !writable, ..d.clone() },
                Descriptor { detail: array(1).detail, ..d.clone() },
                Descriptor { kind: DescKind::StorageBuffer, ..d.clone() },
                Descriptor { kind: DescKind::SampledImage {
                    dim: ImageDim::D2, arrayed: false, ms: true, comp: Comp::Float,
                }, ..d.clone() },
            ] {
                assert!(check(shader, &invalid, resource, 0, 1, true).is_err());
            }
            for (dim, arrayed, comp) in [
                (ImageDim::Cube, false, Comp::Float),
                (ImageDim::D2, true, Comp::Float),
                (ImageDim::D2, false, Comp::Uint),
            ] {
                let kind = if writable {
                    DescKind::StorageImage { dim, arrayed, comp }
                } else {
                    DescKind::SampledImage { dim, arrayed, ms: false, comp }
                };
                let invalid = Descriptor { kind, ..d.clone() };
                assert!(check(shader, &invalid, resource, 0, 1, true).is_err());
            }
            let info = null_image_info(resource);
            assert_eq!(info.image_view, vk::ImageView::null());
            assert_eq!(info.image_layout, if writable {
                vk::ImageLayout::GENERAL
            } else {
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
            });
        }
    }

    #[test]
    fn null_classifier_aux_requires_cs123_single_static_float_read() {
        let d = Descriptor {
            source: ResourcePath::user(2, 0x110),
            kind: array(1).kind,
            ..scalar(1)
        };
        let shader = (5, 123);
        assert!(check_null_classifier_aux(shader, &d, 0, 1, true).is_ok());
        assert!(check_null_classifier_aux(shader, &d, 0, 1, false).is_err());
        assert!(check_null_classifier_aux(shader, &d, 1, 1, true).is_err());
        assert!(check_null_classifier_aux(shader, &d, 0, 2, true).is_err());
        assert!(check_null_classifier_aux((1, 123), &d, 0, 1, true).is_err());
        assert!(check_null_classifier_aux((5, 124), &d, 0, 1, true).is_err());
        assert!(check_resource(&d, Resource::NullClassifierAux, &vk::PhysicalDeviceLimits::default()).is_err());
        assert!(check_null_sampled_slot(&d, 0, true, Some(vk::ImageView::null())).is_err());
        assert!(check_null_plane(&d, Resource::NullClassifierAux, 0, 1, true).is_err());
        let mut dynamic = d.source.clone();
        dynamic.dynamic = true;
        let mut indirect = d.source.clone();
        indirect.chain.push((0x40, false));
        for invalid in [
            Descriptor { source: dynamic, ..d.clone() },
            Descriptor { source: indirect, ..d.clone() },
            Descriptor { source: ResourcePath::user(0, 0x110), ..d.clone() },
            Descriptor { source: ResourcePath::user(2, 0x10), ..d.clone() },
            Descriptor { writable: true, ..d.clone() },
            Descriptor { detail: array(1).detail, ..d.clone() },
            Descriptor { kind: DescKind::StorageBuffer, ..d.clone() },
        ] {
            assert!(check_null_classifier_aux(shader, &invalid, 0, 1, true).is_err());
        }
        for (dim, arrayed, ms, comp) in [
            (ImageDim::Cube, false, false, Comp::Float),
            (ImageDim::D2, true, false, Comp::Float),
            (ImageDim::D2, false, true, Comp::Float),
            (ImageDim::D2, false, false, Comp::Uint),
        ] {
            let invalid = Descriptor {
                kind: DescKind::SampledImage { dim, arrayed, ms, comp },
                ..d.clone()
            };
            assert!(check_null_classifier_aux(shader, &invalid, 0, 1, true).is_err());
        }
    }

    #[test]
    fn null_plane_requires_feature_and_single_read_only_classifier_slot() {
        for source in [ResourcePath::user(2, 0x10), ResourcePath::user(4, 0x30)] {
            for (resource, kind) in [
                (Resource::NullPlaneBuffer, DescKind::StorageBuffer),
                (Resource::NullPlaneTexel, DescKind::TexelBuffer { storage: false, comp: Comp::Float }),
            ] {
                let d = Descriptor { source: source.clone(), kind, ..scalar(1) };
                assert!(check_null_plane(&d, resource, 0, 1, true).is_ok());
                assert!(check_resource(&d, resource, &vk::PhysicalDeviceLimits::default()).is_err());
                assert!(check_null_plane(&d, resource, 0, 1, false).is_err());
                assert!(check_null_plane(&d, resource, 1, 1, true).is_err());
                assert!(check_null_plane(&d, resource, 0, 2, true).is_err());
                let mut dynamic = source.clone();
                dynamic.dynamic = true;
                let mut indirect = source.clone();
                indirect.chain.push((0x40, false));
                for invalid in [
                    Descriptor { source: dynamic, ..d.clone() },
                    Descriptor { source: indirect, ..d.clone() },
                    Descriptor { source: ResourcePath::user(2, 0x30), ..d.clone() },
                    Descriptor { source: ResourcePath::user(4, 0x10), ..d.clone() },
                    Descriptor { writable: true, ..d.clone() },
                    Descriptor { detail: array(1).detail, ..d.clone() },
                    Descriptor { detail: count(2, 1).detail, ..d.clone() },
                ] {
                    assert!(check_null_plane(&invalid, resource, 0, 1, true).is_err());
                }
            }
        }
    }

    #[test]
    fn null_plane_requires_the_exact_descriptor_kind_and_null_buffer_range() {
        let d = Descriptor { source: ResourcePath::user(2, 0x10), ..scalar(1) };
        assert!(check_null_plane(&d, Resource::NullPlaneTexel, 0, 1, true).is_err());
        for kind in [
            DescKind::UniformBuffer,
            DescKind::TexelBuffer { storage: false, comp: Comp::Uint },
            DescKind::TexelBuffer { storage: true, comp: Comp::Float },
        ] {
            let invalid = Descriptor { kind, ..d.clone() };
            for r in [Resource::NullPlaneBuffer, Resource::NullPlaneTexel] {
                assert!(check_null_plane(&invalid, r, 0, 1, true).is_err());
            }
        }
        let texel = Descriptor { kind: DescKind::TexelBuffer { storage: false, comp: Comp::Float }, ..d };
        assert!(check_null_plane(&texel, Resource::NullPlaneBuffer, 0, 1, true).is_err());
        let info = null_buffer_info();
        assert_eq!((info.buffer, info.offset, info.range), (vk::Buffer::null(), 0, vk::WHOLE_SIZE));
    }

    #[test]
    fn null_sampled_slot_requires_capability_shape_and_proven_zero() {
        use ash::vk::Handle;
        let d = array(1);
        let zero = Some(vk::ImageView::null());
        assert!(check_null_sampled_slot(&d, 0, true, zero).is_ok());
        assert!(check_null_sampled_slot(&d, 0, false, zero).is_err());
        assert!(check_null_sampled_slot(&d, 1, true, zero).is_err());
        assert!(check_null_sampled_slot(&d, 0, true, None).is_err());
        assert!(check_null_sampled_slot(&d, 0, true, Some(vk::ImageView::from_raw(1))).is_err());
        for invalid in [
            Descriptor { writable: true, ..d.clone() },
            Descriptor { detail: BindingDetail::Single, ..d.clone() },
            Descriptor { source: path(0x100, false), ..d.clone() },
            Descriptor { kind: DescKind::StorageBuffer, ..d.clone() },
            Descriptor { kind: DescKind::StorageImage {
                dim: ImageDim::D2, arrayed: false, comp: Comp::Float,
            }, ..d.clone() },
            Descriptor { detail: BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32, dim: ImageDim::Cube,
            }, ..d.clone() },
        ] {
            assert!(check_null_sampled_slot(&invalid, 0, true, zero).is_err());
        }
        let image = Resource::Image {
            info: vk::DescriptorImageInfo::default().image_layout(vk::ImageLayout::GENERAL),
            format: vk::Format::R32_SFLOAT, dim: ImageDim::D2, arrayed: false,
            multisampled: false, comp: Comp::Float, storage: false, mip_count: 1,
        };
        assert!(check_resource(&d, image, &vk::PhysicalDeviceLimits::default()).is_err());
    }

    #[test]
    fn tiled_descriptor_counts_associate_arrays_and_scalars() {
        let descriptors = [scalar(0), array(1), count(2, 1)];
        let arrays = BTreeMap::from([((0usize, 1u32), 4u32)]);
        let counts = descriptor_counts(0, &descriptors, &arrays).unwrap();
        assert_eq!(counts, BTreeMap::from([(0, 1), (1, 4), (2, 1)]));
    }

    #[test]
    fn tiled_descriptor_counts_reject_missing_zero_and_unknown_capacity() {
        // Array without a capacity.
        assert!(descriptor_counts(0, &[array(1)], &BTreeMap::new()).is_err());
        // Zero-entry array: no dummy descriptor allowed.
        let zero = BTreeMap::from([((0usize, 1u32), 0u32)]);
        assert!(descriptor_counts(0, &[array(1)], &zero).is_err());
        // Capacity supplied for a non-array binding.
        let scalar_cap = BTreeMap::from([((0usize, 0u32), 2u32)]);
        assert!(descriptor_counts(0, &[scalar(0)], &scalar_cap).is_err());
        // Capacity for a binding the stage does not declare.
        let unknown = BTreeMap::from([((0usize, 1u32), 2u32), ((0usize, 7u32), 2u32)]);
        assert!(descriptor_counts(0, &[array(1)], &unknown).is_err());
        // Capacity for another stage is not this stage's unknown binding.
        let other_stage = BTreeMap::from([((0usize, 1u32), 2u32), ((1usize, 7u32), 2u32)]);
        assert!(descriptor_counts(0, &[array(1)], &other_stage).is_ok());
        // Count without a matching native array.
        assert!(descriptor_counts(0, &[count(2, 9)], &BTreeMap::new()).is_err());
        // Duplicate binding.
        assert!(descriptor_counts(0, &[scalar(0), scalar(0)], &BTreeMap::new()).is_err());
    }

    #[test]
    fn tiled_dynamic_source_requires_native_array_detail() {
        // Static source: always supported.
        assert!(dynamic_source_supported(&scalar(0)));
        // Dynamic source with a plain detail: refused.
        let mut dynamic_scalar = scalar(0);
        dynamic_scalar.source = path(0, true);
        assert!(!dynamic_source_supported(&dynamic_scalar));
        // Dynamic source on native array and count details: supported.
        assert!(dynamic_source_supported(&array(1)));
        assert!(dynamic_source_supported(&count(2, 1)));
    }

    #[test]
    fn tiled_array_count_shape_and_overflow() {
        assert_eq!(checked_array_count(&7u32.to_le_bytes(), 8).unwrap(), 7);
        // Zero live entries is valid.
        assert_eq!(checked_array_count(&0u32.to_le_bytes(), 1).unwrap(), 0);
        // Wrong byte lengths.
        assert!(checked_array_count(&[1, 2, 3], 8).is_err());
        assert!(checked_array_count(&[0, 0, 0, 0, 0], 8).is_err());
        // Zero capacity.
        assert!(checked_array_count(&0u32.to_le_bytes(), 0).is_err());
        // Live count above capacity.
        assert!(checked_array_count(&9u32.to_le_bytes(), 8).is_err());
        // Largest u32 count: accepted only at u32::MAX capacity.
        assert_eq!(
            checked_array_count(&u32::MAX.to_le_bytes(), u32::MAX).unwrap(),
            u32::MAX
        );
        assert!(checked_array_count(&u32::MAX.to_le_bytes(), u32::MAX - 1).is_err());
    }

    #[test]
    fn tiled_static_sampler_params_admit_only_nearest_linear_ranges() {
        let base = SamplerParams {
            mag_filter: 1,
            min_filter: 1,
            mipmap_mode: 1,
            address: [0, 1, 2],
            mip_lod_bias: 0.0,
            anisotropy: None,
            compare_op: 0,
            min_lod: 0.0,
            max_lod: 4.0,
            border_color: 0,
            unnormalized: false,
            reduction: 0,
            approximate: false,
        };
        let max_bias = 15.0;
        let border = sv_shader::reflect::SamplerDesc::from_words(
            [0x1b6, 0x00fff000, 0x0a500000, 0]).params(false, false);
        assert_eq!(border.address, [3; 3]);
        assert_eq!(border.border_color, 0);
        assert!(sampler_params_admitted(&border, max_bias));
        assert!(!sampler_params_admitted(&SamplerParams { approximate: true, ..border }, max_bias));
        assert!(!sampler_params_admitted(&SamplerParams { border_color: 1, ..border }, max_bias));
        assert!(sampler_params_admitted(&base, max_bias));
        // Equal LOD bounds are a valid range.
        assert!(sampler_params_admitted(
            &SamplerParams {
                min_lod: 2.0,
                max_lod: 2.0,
                ..base
            },
            max_bias
        ));
        assert!(!sampler_params_admitted(
            &SamplerParams {
                mag_filter: 2,
                ..base
            },
            max_bias
        ));
        assert!(!sampler_params_admitted(
            &SamplerParams {
                min_filter: -1,
                ..base
            },
            max_bias
        ));
        assert!(!sampler_params_admitted(
            &SamplerParams {
                mipmap_mode: 2,
                ..base
            },
            max_bias
        ));
        assert!(!sampler_params_admitted(
            &SamplerParams {
                min_lod: 3.0,
                max_lod: 2.0,
                ..base
            },
            max_bias
        ));
        assert!(!sampler_params_admitted(
            &SamplerParams {
                mip_lod_bias: 16.0,
                ..base
            },
            max_bias
        ));
        assert!(!sampler_params_admitted(
            &SamplerParams {
                address: [4, 0, 0],
                ..base
            },
            max_bias
        ));
    }
}
