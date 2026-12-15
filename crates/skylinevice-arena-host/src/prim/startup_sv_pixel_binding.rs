//! Host bind contract for sv-shader modules at graphics pipeline build sites
//! (r51-s9; handoff-r49-int.md "Parent decisions" 2).
//!
//! `sv_shader::Options::single_sample_adjust_ballot` (r49-p3, `quadadj`) erases
//! the proven `SampleId & 1` quad ballot of an `_a` sampler's dword 3. The
//! result is exact only when `rasterizationSamples == 1`, and the lowerer
//! reports it through `Lowered::single_sample_contract`. The arena host has no
//! single bind choke point, so every graphics pipeline build site names the
//! origin of its modules ([`ShaderOrigin`]) and calls [`check_rasterization`]
//! (or [`check_create_info`]) next to its multisample state. A per-program
//! hand lowerer carries no contract. An sv-shader module is checked against the
//! exact sample count of the pipeline it is bound to. That pipeline must not
//! leave `rasterizationSamples` dynamic.
//!
//! Lowering policy ([`lower_stage_input`]): the stock options run first,
//! and their output is exact for any sample count. The single-sample variant
//! is tried only when the stock lowering refuses a pixel stage. Quad-control
//! retries come last and require both features enabled on the logical device.
//!
//! [`HAND_LOWERED`] and [`shadow_lower`] are the audit of the passes that still
//! use per-program hand lowerers. The audit runs only on the CPU, off the
//! frame path. For each pass it lowers the same mounted stages through
//! sv-shader and reports the reflected ABI that a native binder would have to
//! fill. A pass whose stages lower here is routed through [`binder`] (r54-p5):
//! it joins each sv-shader `ResourcePath` (user dword, pointer chain, byte) to
//! the engine pass-table slot that writes those bytes. Proven from the stock
//! emitter 0008DF30: `SlotKey::dword` is the 8-byte field index inside the
//! block whose pointer the pass places at user dword `pass[+0x50+stage]`, and
//! every hardware stage reads the same user-data mirror (ctx+1E6A8). See
//! `target/handoff-r54-p5.md` (earlier: `target/handoff-r51-s9.md`).
#![allow(dead_code)]

#[path = "startup_sv_binder.rs"]
pub(crate) mod binder;

use anyhow::{Context, Result, anyhow, ensure};
use ash::vk;
use std::sync::Arc;
use sv_shader::{Lowered, Options, Stage, StageInput};

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::vk_device::EnabledShaderFeatures;

/// Where a pipeline's shader modules came from.
#[derive(Clone, Debug)]
pub(crate) enum ShaderOrigin {
    /// Per-program hand lowerer (named for the audit). No sv-shader contract.
    Hand(&'static str),
    /// sv-shader output; its `single_sample_contract` is enforced.
    SvShader(Arc<Lowered>),
}

impl ShaderOrigin {
    pub(crate) fn single_sample_contract(&self) -> bool {
        matches!(self, ShaderOrigin::SvShader(lowered) if lowered.single_sample_contract || lowered.requires_fragment_pixel_interlock())
    }
}

pub(crate) fn check_lowered_rasterization(lowered: &Lowered, samples: vk::SampleCountFlags) -> Result<()> {
    lowered.check_rasterization_samples(sample_count(samples)?)
}

/// `VkSampleCountFlagBits` -> sample count. Exactly one bit must be set.
pub(crate) fn sample_count(samples: vk::SampleCountFlags) -> Result<u32> {
    let raw = samples.as_raw();
    ensure!(
        raw.is_power_of_two() && raw <= vk::SampleCountFlags::TYPE_64.as_raw(),
        "rasterizationSamples {samples:?} is not a single sample count"
    );
    Ok(raw)
}

/// Enforce every sv-shader module's single-sample contract against the
/// pipeline's `rasterizationSamples`. Hand-lowered modules pass unchanged.
pub(crate) fn check_rasterization(origins: &[ShaderOrigin], samples: vk::SampleCountFlags) -> Result<()> {
    let count = sample_count(samples)?;
    for origin in origins {
        if let ShaderOrigin::SvShader(lowered) = origin {
            lowered.check_rasterization_samples(count)?;
        }
    }
    Ok(())
}

/// [`check_rasterization`] for a fully built create info. This also refuses a
/// contract module when `rasterizationSamples` is dynamic, because the
/// pipeline then fixes no sample count.
///
/// # Safety
/// The `p_multisample_state` and `p_dynamic_state` pointers in `info`, and the
/// dynamic-state array, must be valid or null.
pub(crate) unsafe fn check_create_info(origins: &[ShaderOrigin], info: &vk::GraphicsPipelineCreateInfo<'_>) -> Result<()> {
    if !info.p_dynamic_state.is_null() && origins.iter().any(ShaderOrigin::single_sample_contract) {
        let dynamic = unsafe { &*info.p_dynamic_state };
        let states = if dynamic.p_dynamic_states.is_null() || dynamic.dynamic_state_count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(dynamic.p_dynamic_states, dynamic.dynamic_state_count as usize) }
        };
        ensure!(
            !states.contains(&vk::DynamicState::RASTERIZATION_SAMPLES_EXT),
            "single-sample sv-shader module bound to a pipeline with dynamic rasterizationSamples"
        );
    }
    ensure!(!info.p_multisample_state.is_null(), "graphics pipeline without multisample state");
    let samples = unsafe { (*info.p_multisample_state).rasterization_samples };
    check_rasterization(origins, samples)
}

/// Portable lowering for sites that have not acquired a logical device.
pub(crate) fn lower_stage_input(input: &StageInput<'_>, options: &Options) -> Result<Lowered> {
    lower_stage(input, options, EnabledShaderFeatures::default(), sv_shader::lower)
}

/// Shared policy for stages with an engine-proven typed descriptor contract.
pub(crate) fn lower_stage_with_reflection(
    input: &StageInput<'_>,
    options: &Options,
    reflection: &sv_shader::reflect::ReflectOptions,
    enabled: EnabledShaderFeatures,
) -> Result<Lowered> {
    lower_stage(input, options, enabled, |input, options| {
        sv_shader::lower_with_reflection(input, options, reflection)
    })
}

pub(crate) fn lower_stage<T>(
    input: &StageInput<'_>,
    options: &Options,
    enabled: EnabledShaderFeatures,
    lower: impl Fn(&StageInput<'_>, &Options) -> Result<T>,
) -> Result<T> {
    let mut options = Options { fragment_quad_control: false, ..options.clone() };
    let stock = match lower(input, &options) {
        Ok(lowered) => return Ok(lowered),
        Err(stock) if input.stage == Stage::Pixel => stock,
        Err(stock) => return Err(stock),
    };
    let mut error = format!("{stock:#}");
    if !options.single_sample_adjust_ballot {
        options.single_sample_adjust_ballot = true;
        match lower(input, &options) {
            Ok(lowered) => return Ok(lowered),
            Err(single) => error.push_str(&format!("; single-sample variant: {single:#}")),
        }
    }
    if enabled.fragment_quad_control() {
        options.fragment_quad_control = true;
        options.single_sample_adjust_ballot = false;
        match lower(input, &options) {
            Ok(lowered) => return Ok(lowered),
            Err(quad) => error.push_str(&format!("; fragment quad variant: {quad:#}")),
        }
        options.single_sample_adjust_ballot = true;
        return lower(input, &options)
            .map_err(|both| anyhow!("{error}; single-sample fragment quad variant: {both:#}"));
    }
    Err(anyhow!(error))
}

/// Lower one exact mounted stage, including the pixel pass's linked interpolants.
pub(crate) fn lower_pass_stage(readiness: &EffectReadiness, pass: &PassStages, id: StageId) -> Result<Lowered> {
    lower_pass_stage_with_features(readiness, pass, id, EnabledShaderFeatures::default())
}

pub(crate) fn lower_pass_stage_with_features(
    readiness: &EffectReadiness,
    pass: &PassStages,
    id: StageId,
    enabled: EnabledShaderFeatures,
) -> Result<Lowered> {
    lower_pass_stage_adjusted(readiness, pass, id, enabled, &|_| {})
}

/// [`lower_pass_stage_with_features`] with `adjust` applied to the stage's reflection hints after
/// its proven owner hints (a per-draw component signature, `binder::CompSignature::apply`).
/// An adjustment that adds nothing keeps the default lowering path.
pub(crate) fn lower_pass_stage_adjusted(
    readiness: &EffectReadiness,
    pass: &PassStages,
    id: StageId,
    enabled: EnabledShaderFeatures,
    adjust: &dyn Fn(&mut sv_shader::reflect::ReflectOptions),
) -> Result<Lowered> {
    let input = sv_shader::fxdb::pass_stage_input(readiness, pass, id)?;
    if let Some(expected) = water_raster_pair_hash(id) {
        ensure!(sv_shader::fnv1a64(input.code) == expected, "water raster VS{} code changed", id.ordinal);
        // 062DA2F4 publishes CS2909's culled R32G32_UINT pairs as A697.
        // VS6763 +90h and VS6764 +68h unpack both words with integer masks.
        let pair = sv_shader::ResourcePath::user(4, 0);
        let mut hints = sv_shader::reflect::ReflectOptions::default();
        hints.comp_hints.insert(pair.key(), sv_shader::Comp::Uint);
        adjust(&mut hints);
        let stage = lower_stage_with_reflection(&input, &Options::default(), &hints, enabled)?;
        let mut views = stage.descriptors.iter().filter(|d| d.source == pair);
        ensure!(views.next().is_some_and(|d| !d.writable && matches!(d.kind,
            sv_shader::DescKind::TexelBuffer { storage: false, comp: sv_shader::Comp::Uint }))
            && views.next().is_none(), "water raster VS{} needs one unsigned texel read at USER[4]+0", id.ordinal);
        return Ok(stage);
    }
    if id.family == 5 && (2903..=2906).contains(&id.ordinal)
        && water_patch_gather(id, sv_shader::fnv1a64(input.code))
    {
        let mut hints = sv_shader::reflect::ReflectOptions {
            integral_red_border_gather: true,
            ..Default::default()
        };
        // WMG_GeneratePatches PC 14h reads the packed work word masked
        // and shifted at 20h/28h. The 5B8h/5C0h loads fetch R32_UINT
        // planes as raw bits before the float operations at 5CCh.
        // 0386E65C selects 0x11 (R32G32_UINT) for the eight-byte
        // output records. Check the actual typed alias again at dispatch.
        for offset in [0x10, 0x30, 0x50, 0xb0] {
            hints.comp_hints.insert(sv_shader::ResourcePath::user(4, offset).key(), sv_shader::Comp::Uint);
        }
        adjust(&mut hints);
        return lower_stage_with_reflection(&input, &Options::default(), &hints, enabled);
    }
    if id.family == 5 && matches!(id.ordinal, 2908 | 2909) {
        ensure!(matches!((id.ordinal, sv_shader::fnv1a64(input.code)),
            (2908, 0x3bbd_ef59_d673_a91e) | (2909, 0xb603_ff6a_27e2_7aca)),
            "water cull stage changed");
        // WMG_CullPatches consumes and produces packed 8-byte patch pairs.
        // CS2909 1050..10C0 and CS2908 077C..07EC choose either
        // max(ceil(log2(size))-1,0) or one mip finer, clamped to 0.
        // The sampler and red mask are verified again in gather_integral_red.
        let mut hints = sv_shader::reflect::ReflectOptions {
            integral_red_border_gather: true,
            ..Default::default()
        };
        for offset in [0, 0x40, 0x60, 0xd0] {
            hints.comp_hints.insert(sv_shader::ResourcePath::user(2, offset).key(), sv_shader::Comp::Uint);
        }
        adjust(&mut hints);
        return lower_stage_with_reflection(&input, &Options::default(), &hints, enabled);
    }
    if (id.family,id.ordinal)==(5,2907) {
        ensure!(sv_shader::fnv1a64(input.code)==0x9ddc_8866_5cce_e5d1, "CS2907 code changed");
        // 062CE870 reuses the direct generator's R32G32_UINT output.
        let mut hints = sv_shader::reflect::ReflectOptions::default();
        hints.comp_hints.insert(sv_shader::ResourcePath::user(2, 0x10).key(), sv_shader::Comp::Uint);
        adjust(&mut hints);
        return lower_stage_with_reflection(&input, &Options::default(), &hints, enabled);
    }
    if let Some(mut hints) = meshlet_culling_hints(id, || sv_shader::fnv1a64(input.code)) {
        adjust(&mut hints);
        return lower_stage_with_reflection(&input, &Options::default(), &hints, enabled);
    }
    ensure!((id.family, id.ordinal) != (5, 674), "CS674 indirect producer hash changed");
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    adjust(&mut hints);
    if !hints.comp_hints.is_empty() || !hints.storage_formats.is_empty() {
        return lower_stage_with_reflection(&input, &Options::default(), &hints, enabled);
    }
    lower_stage(&input, &Options::default(), enabled, sv_shader::lower)
}

fn water_raster_pair_hash(id: StageId) -> Option<u64> {
    match (id.family, id.ordinal) {
        (0, 6763) => Some(0x057f_b137_d63c_7d0f),
        (0, 6764) => Some(0x9885_0f56_2155_e8f2),
        _ => None,
    }
}

#[test]
fn water_raster_pair_hints_are_limited_to_indirect_vertex_variants() {
    let id = StageId { family: 0, ordinal: 6763 };
    assert_eq!(water_raster_pair_hash(id), Some(0x057f_b137_d63c_7d0f));
    assert_eq!(water_raster_pair_hash(StageId { ordinal: 6764, ..id }), Some(0x9885_0f56_2155_e8f2));
    assert_eq!(water_raster_pair_hash(StageId { family: 1, ..id }), None);
    for ordinal in 6765..=6769 {
        assert_eq!(water_raster_pair_hash(StageId { ordinal, ..id }), None);
    }
}

// WMG_GeneratePatches. CS2903/4+B44..B58 and CS2905/6+B4C..B60
// choose max(0,ceil(log2(span))-2) or the coarser integral level when
// the footprint exceeds four. The emitter also verifies the exact border
// sampler, normalized 2D coordinates, red channel and signed offsets.
fn water_patch_gather(id: StageId, hash: u64) -> bool {
    matches!((id.family, id.ordinal, hash),
        (5, 2903, 0x9f0f_e56b_aa8d_5a5d) |
        (5, 2904, 0x9572_62cb_08e1_8261) |
        (5, 2905, 0xfe75_5220_2489_bc81) |
        (5, 2906, 0xa4b8_cdbf_6c70_f127))
}

#[test]
fn patch_gather_requires_the_exact_mounted_stage() {
    let hash = 0x9572_62cb_08e1_8261;
    let id = StageId { family: 5, ordinal: 2904 };
    assert!(water_patch_gather(id, hash));
    assert!(!water_patch_gather(id, hash ^ 1));
    assert!(!water_patch_gather(StageId { family: 0, ..id }, hash));
    assert!(!water_patch_gather(StageId { ordinal: 2903, ..id }, hash));
}

// 02994179 publishes E75C234D for the 2A0000h-word UINT pool. The
// material program writes packed words, not floating-point texels.
// Each mounted setup pass links 37C686A1 at the next 16-byte field for
// atomic reservation in the setup table. Keep that descriptor raw.
pub(crate) fn tessellation_material_output(id: StageId, hash: u64) -> Option<(u16, u32)> {
    if id.family != 5 { return None; }
    Some(match (id.ordinal, hash) {
        (116, 0x9c45_49b7_2430_a77d) => (2, 0x1780),
        (117, 0xa718_b599_c1a4_8aa5) => (2, 0x1160),
        (118, 0xef2b_1451_f466_51cf) => (2, 0xb20),
        (119, 0x2bdc_00e5_1f94_b57b) => (2, 0x1160),
        (419, 0x260d_e5be_a81d_b3f6) => (2, 0x1160),
        (420, 0x5ed5_e4a9_c826_4bba) => (2, 0x1780),
        (422, 0xb65f_3c5e_5da6_baa5) => (2, 0xb20),
        (1988, 0x0003_aa63_ae0f_af62) => (2, 0x1160),
        (1989, 0xabd5_a47c_29ac_0b4a) => (2, 0x1160),
        (1990, 0x00df_5ff6_ea12_4020) => (2, 0xb20),
        (1991, 0x4059_2ac8_67ba_7bf7) => (2, 0xb20),
        (2302, 0xedf4_33f3_3851_9631) => (2, 0x1160),
        (2303, 0x8c03_5e5f_f1d0_1aa3) => (2, 0x1780),
        (2309, 0x59a3_6de8_6ea5_6ca4) => (2, 0xb20),
        (2310, 0xd37c_20eb_3f6d_3413) => (2, 0x1160),
        (2311, 0xaea8_895a_845b_eaa9) => (2, 0x1780),
        (2312, 0x2da1_be57_c99c_f847) => (2, 0x1160),
        (2313, 0x4c00_f65b_dfd1_d07c) => (2, 0x1780),
        (2319, 0x59df_3c8b_4787_d1a8) => (2, 0xb20),
        (2320, 0xaffb_0b22_465b_1e14) => (2, 0x1160),
        (2321, 0xb98c_6684_e4a5_683c) => (2, 0x1780),
        (2322, 0xf19b_04de_81e7_7fa0) => (2, 0x1160),
        (2323, 0x999d_6e86_7694_8e4f) => (2, 0x1780),
        (2329, 0x5634_2088_e716_063f) => (2, 0xb20),
        (2330, 0x4435_f6e7_e98a_06c3) => (2, 0x1160),
        (2331, 0xbd7e_ad99_a627_fc26) => (2, 0x1780),
        (2367, 0x8d3e_5c71_9df7_6ca2) => (2, 0x1160),
        (2368, 0x6a09_395b_ddb7_e666) => (2, 0x1780),
        (2374, 0x4e45_6a98_6670_dc01) => (2, 0xb20),
        (2375, 0x5490_a75a_d8ea_6ce0) => (2, 0x1160),
        (2376, 0x638d_63fc_dd70_d84d) => (2, 0x1780),
        (2382, 0xf5b1_9ac1_1d1b_14b3) => (2, 0xb20),
        (2383, 0xe552_bf7b_9764_65f2) => (2, 0x1160),
        (2384, 0x0572_11f2_417e_9102) => (2, 0x1780),
        (2385, 0x7996_cafc_e19c_58d7) => (2, 0xb20),
        (2661, 0x50fd_e90b_4282_cacd) => (2, 0x1160),
        (2662, 0xedd4_971c_1812_6d77) => (0, 0xb20),
        (2678, 0x28d1_7a68_c64a_857b) => (2, 0x1160),
        (2679, 0xf2e5_0622_8cf4_abc8) => (2, 0x1780),
        (2680, 0xcc7b_0f60_fcca_bcf6) => (2, 0xb20),
        (2681, 0x9528_263a_ea37_e42f) => (2, 0x1160),
        (2682, 0x5f98_ed0e_41e0_bee0) => (2, 0x1780),
        (2683, 0xc88e_77b7_e6a8_031b) => (2, 0xb20),
        (2684, 0x892e_c3b5_9114_8b5c) => (2, 0x1160),
        (2685, 0x1a22_3773_a2b5_e44d) => (2, 0x1780),
        (2686, 0x6485_da25_fc12_6ce4) => (2, 0xb20),
        _ => return None,
    })
}

fn meshlet_culling_hints(id: StageId, code_hash: impl FnOnce() -> u64) -> Option<sv_shader::reflect::ReflectOptions> {
    // These passes use the +50 selection view packed as in 00936560 case 42.
    // Pass 12 (0634E710) reserves space atomically and writes the bit-31 tag.
    // Pass 13 PCs 48/D18 use raw UINT. 0299448B selects 6C7F3ADE and
    // 02994423 binds 2DF8A231, the 025D4490 selector-42 output at 0B3F5A50.
    // Pass 19 also reads the +68 row map with format 42 at 024A2E2A.
    let (expected, user, offsets): (u64, u16, &[u32]) = match (id.family, id.ordinal) {
        // 01319F00 binds the UINT meshlet queue. CS656 PC 1088 and
        // CS658 store packed IDs consumed by the model list as integers.
        (5, 656) => (0x0ae1_4dc0_592b_4a1b, 2, &[0x40]),
        (5, 658) => (0x84b5_154c_025c_ac5f, 2, &[0x40]),
        (5, 664) => (0x8cb4_7ba6_f3b3_0e62, 0, &[0x10]),
        (5, 665) => (0xa8fd_9592_9bab_9d49, 2, &[0, 0x50]),
        (5, 671) => (0x3a0c_4b9a_027a_1fca, 0, &[0, 0x10]),
        // 02994070 / 029940F6 select DD0BFCA7 and 75D581C9.
        (5, 673) => (0x4c28_5ce6_627f_4288, 0, &[0]),
        (5, 674) => (0xa9ab_d588_44e0_7f16, 0, &[0, 0x10]),
        (5, _) => {
            let (user, byte) = tessellation_material_output(id, code_hash())?;
            let mut hints = sv_shader::reflect::ReflectOptions::default();
            hints.comp_hints.insert(sv_shader::ResourcePath::user(user, byte).key(), sv_shader::Comp::Uint);
            return Some(hints);
        }
        _ => return None,
    };
    if code_hash() != expected {
        return None;
    }
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    // CS665 A18..A88 computes a nonnegative integral mip in v16 for the
    // red gathers at B34/B9C/C08/C6C. Only its exact mounted code qualifies.
    // CS656 D84..D94 sets v17=max(0,ceil(log2(span))-2). DF0
    // selects the coarser integral v10 when the rectangle exceeds 4.
    // E9C/F04/F70/FD4 use the same red channel and border sampler.
    hints.integral_red_border_gather = matches!(id.ordinal, 656 | 665);
    if id.ordinal == 674 {
        // 000AEA35..000AEA6B selects a 32-byte bin. The first 16 bytes
        // are still read by the title. Emit Vulkan XYZ in the unused tail.
        hints.mesh_tasks_export = Some(sv_shader::reflect::MeshTasksExport {
            pc: 0x1b0,
            instruction: [0xe078_1000, 0x8000_1506],
            source: sv_shader::ResourcePath::user(0, 0x20),
        });
    }
    for &offset in offsets {
        hints.comp_hints.insert(sv_shader::ResourcePath::user(user, offset).key(), sv_shader::Comp::Uint);
    }
    Some(hints)
}

/// Final check on the logical device that will own the module.
pub(crate) fn check_enabled_features(lowered: &Lowered, enabled: EnabledShaderFeatures) -> Result<()> {
    if lowered.requires_fragment_pixel_interlock() {
        enabled.check_fragment_pixel_interlock()?;
    }
    if lowered.requires_explicit_gather_lod() {
        enabled.check_explicit_gather_lod()?;
        // Unlike a device feature, this also needs a format query for the actual bound image.
        anyhow::bail!("{}: runtime-LOD gather needs a bound-image TextureLODGatherFormatPropertiesAMD proof", lowered.key);
    }
    ensure!(
        !lowered.requires_fragment_quad_control || enabled.fragment_quad_control(),
        "sv-shader fragment module needs enabled quad control and maximal reconvergence"
    );
    // OpCapability instructions precede every other instruction in a SPIR-V module.
    // RuntimeDescriptorArray and SampledImageArrayNonUniformIndexing are separate
    // Vulkan feature bits; the latter also governs arrays of standalone samplers.
    for words in lowered.spirv.get(5..).unwrap_or_default().chunks_exact(2) {
        if words[0] != ((2 << 16) | 17) {
            break;
        }
        match words[1] {
            35 => enabled.check_sample_rate_shading().with_context(|| lowered.key.to_string())?,
            42 => ensure!(enabled.shader_resource_min_lod(), "{} needs enabled shaderResourceMinLod", lowered.key),
            5302 => ensure!(enabled.runtime_descriptor_array(), "{} needs enabled runtimeDescriptorArray", lowered.key),
            // MeshShadingEXT: the fast-launch NGG mesh stage (`sv_shader::ngg::lower_mesh_stage`).
            5283 => {
                enabled.mesh_shader().with_context(|| format!("{} is a MeshEXT module", lowered.key))?;
            }
            5307 => ensure!(enabled.sampled_image_array_non_uniform_indexing(),
                "{} needs enabled shaderSampledImageArrayNonUniformIndexing", lowered.key),
            5309 => ensure!(enabled.storage_image_array_non_uniform_indexing(),
                "{} needs enabled shaderStorageImageArrayNonUniformIndexing", lowered.key),
            _ => {}
        }
    }
    if lowered.stage == Stage::Pixel && lowered.descriptors.iter().any(|d|
        d.writable && matches!(d.kind, sv_shader::DescKind::StorageImage { .. }))
    {
        ensure!(enabled.fragment_stores_and_atomics(),
            "{} needs enabled fragmentStoresAndAtomics for storage image writes", lowered.key);
    }
    Ok(())
}

// ------------------------------------------------------------------- audit

/// A pass whose live pipeline still uses a per-program hand lowerer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HandPass {
    /// Hand lowerer and the pipeline build site(s) that consume it.
    pub owner: &'static str,
    pub effect: &'static str,
    pub technique: &'static str,
    /// `(family, ordinal)` of the stages the hand lowerer replaces.
    pub stages: &'static [(u8, u32)],
    /// Reached by the current menu path (startup -> menu frame).
    pub menu_path: bool,
}

/// Families: 0 vertex/primitive, 1 pixel, 5 compute (`StageId::family`).
pub(crate) const HAND_LOWERED: &[HandPass] = &[
    HandPass { owner: "startup_ui_material::lower_ui_program (startup_ui_draw UiMaterialPipeline::create; startup_menu_providers Kind::SfSolid; startup_reader_pipelines Program::SfSolid)",
        effect: "scaleform_shaders_base_text", technique: "SF_Solid", stages: &[(0, 188), (1, 187)], menu_path: true },
    HandPass { owner: "startup_ui_material::lower_ui_program (startup_ui_draw; startup_menu_providers Kind::SfTex; startup_reader_pipelines Program::SfTex)",
        effect: "scaleform_shaders_base", technique: "SF_TexTG", stages: &[(0, 42), (1, 87)], menu_path: true },
    HandPass { owner: "startup_ui_menu_lower Variant::Vertex (startup_menu_providers Kind::SfVertex)",
        effect: "scaleform_shaders_base", technique: "SF_VertexEAlpha", stages: &[(0, 54), (1, 119)], menu_path: true },
    HandPass { owner: "startup_ui_menu_lower Variant::Batch (startup_menu_providers Kind::SfBatch)",
        effect: "scaleform_shaders_base2", technique: "SF_BatchVertexCxformEAlpha", stages: &[(0, 106), (1, 127)], menu_path: true },
    HandPass { owner: "startup_ui_menu_lower Variant::Dither (startup_menu_providers Kind::SfDither)",
        effect: "scaleform_shaders_base", technique: "SF_TexTGCxformEAlphaDither", stages: &[(0, 48), (1, 103)], menu_path: true },
    HandPass { owner: "sv_frame::startup_callback_render::lower_program (ProgressPipeline: startup_ui_composite fade, startup callback; startup_menu_providers Kind::Im; startup_reader_pipelines Program::ImDefaultPosCpv)",
        effect: "im", technique: "default_pos_cpv", stages: &[(0, 7), (1, 14)], menu_path: true },
    HandPass { owner: "startup_composition (technique 91 / pass 92, rect-list with VS positions in push constants)",
        effect: "im", technique: "#91", stages: &[(0, 3), (1, 74)], menu_path: true },
    HandPass { owner: "startup_ui_prepass_shader::lower_blit_colour (sv_frame startup_regular_blit, mode 15)",
        effect: "im", technique: "CS_BLIT_COLOUR", stages: &[(0, 4), (1, 33)], menu_path: true },
    HandPass { owner: "startup_weathering_fullscreen (VS_Common for Weathering #1/#2; the pixel stages already use sv-shader in startup_weathering_recipes)",
        effect: "weathering", technique: "Weathering", stages: &[(0, 303)], menu_path: false },
    HandPass { owner: "startup_ambient_sky (own RDNA2 decoder + SPIR-V; SkyClassified16/32/64/128)",
        effect: "ambient_map", technique: "SkyClassified", stages: &[(5, 20), (5, 21), (5, 22), (5, 23)], menu_path: false },
    HandPass { owner: "startup_shadow_depth_copy (computeDepthCopy variations 0/1)",
        effect: "shadowSmartBlit", technique: "computeDepthCopy", stages: &[(5, 1335), (5, 1336)], menu_path: false },
    HandPass { owner: "startup_weathering_args (generator 5-3147 / reset 5-3148)",
        effect: "weathering", technique: "Weathering", stages: &[(5, 3147), (5, 3148)], menu_path: false },
];

/// Reflected sv-shader ABI of one stage, as a native binder must fill it.
#[derive(Clone, Debug)]
pub(crate) struct ShadowAbi {
    pub stage: StageId,
    pub push_dwords: u32,
    /// `set:binding kind source` per descriptor.
    pub descriptors: Vec<String>,
    pub vertex_fetches: usize,
    pub single_sample_contract: bool,
    pub spirv_words: usize,
}

#[derive(Debug)]
pub(crate) struct ShadowRow {
    pub pass: HandPass,
    /// One result per hand-lowered stage, in `pass.stages` order.
    pub stages: Vec<Result<ShadowAbi, String>>,
}

impl ShadowRow {
    /// sv-shader lowers every stage the hand lowerer replaces.
    pub(crate) fn lowers(&self) -> bool {
        self.stages.iter().all(Result::is_ok)
    }
}

/// Find the mounted pass of `effect` that links `id`. The pixel stage's
/// interpolants are needed to lower it.
pub(crate) fn pass_of<'a>(readiness: &'a EffectReadiness, effect: &str, id: StageId) -> Result<&'a PassStages> {
    let entry = readiness.effect(effect).with_context(|| format!("effect {effect} is not mounted"))?;
    for technique in &entry.techniques {
        for variation in 0..technique.passes.len() {
            let Some(pass) = entry.pass(technique.ordinal, variation) else { continue };
            let links = match &pass.stages {
                PassStages::Graphics { vertex, fragment, .. } => *vertex == id || *fragment == Some(id),
                PassStages::Compute(stage) => *stage == id,
                PassStages::Unlowered(_) => false,
            };
            if links {
                return Ok(&pass.stages);
            }
        }
    }
    Err(anyhow!("no {effect} pass links stage {}-{}", id.family, id.ordinal))
}

fn shadow_stage(readiness: &EffectReadiness, effect: &str, id: StageId) -> Result<ShadowAbi> {
    let pass = pass_of(readiness, effect, id)?;
    let lowered = lower_pass_stage(readiness, pass, id)?;
    Ok(ShadowAbi {
        stage: id,
        push_dwords: lowered.push.dwords,
        descriptors: lowered
            .descriptors
            .iter()
            .map(|d| format!("{}:{} {:?} {}{}", d.set, d.binding, d.kind, d.source.key(), if d.writable { " rw" } else { "" }))
            .collect(),
        vertex_fetches: lowered.vertex_fetches.len(),
        single_sample_contract: lowered.single_sample_contract,
        spirv_words: lowered.spirv.len(),
    })
}

/// Lower every hand-lowered stage through sv-shader (CPU only). This is a
/// development census and is never called on the frame path.
pub(crate) fn shadow_lower(readiness: &EffectReadiness) -> Vec<ShadowRow> {
    HAND_LOWERED
        .iter()
        .map(|pass| ShadowRow {
            pass: *pass,
            stages: pass
                .stages
                .iter()
                .map(|&(family, ordinal)| {
                    shadow_stage(readiness, pass.effect, StageId { family, ordinal }).map_err(|e| format!("{e:#}"))
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
#[path = "startup_proxy_finalize_gpu_test.rs"]
mod proxy_finalize_gpu_test;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_image_indexing_and_pixel_writes_require_separate_enabled_features() -> Result<()> {
        let mut stage = Lowered {
            stage: Stage::Pixel, key: sv_shader::StageKey { family: 1, ordinal: 5197 },
            spirv: vec![0x0723_0203, 0x0001_0600, 0, 1, 0, (2 << 16) | 17, 5309],
            workgroup: None, wave: sv_shader::WaveModel::Subgroup, required_subgroup_size: None,
            descriptors: vec![sv_shader::Descriptor {
                set: 0, binding: 0, writable: false,
                kind: sv_shader::DescKind::StorageImage {
                    dim: sv_shader::ImageDim::D2, arrayed: false, comp: sv_shader::Comp::Uint,
                },
                source: sv_shader::ResourcePath::user(0, 0),
                detail: sv_shader::BindingDetail::Single,
            }],
            push: Default::default(), vertex_inputs: vec![], vertex_fetches: vec![],
            inputs: vec![], outputs: vec![], uses_lds_dwords: 0, fingerprint: 0,
            notes: vec![], single_sample_contract: false, requires_fragment_quad_control: false,
        };
        let disabled = EnabledShaderFeatures::default();
        let error = check_enabled_features(&stage, disabled).unwrap_err();
        assert!(error.to_string().contains("shaderStorageImageArrayNonUniformIndexing"));
        stage.spirv.truncate(5);
        check_enabled_features(&stage, disabled)?;
        stage.descriptors[0].writable = true;
        let error = check_enabled_features(&stage, disabled).unwrap_err();
        assert!(error.to_string().contains("fragmentStoresAndAtomics"));
        stage.stage = Stage::Compute;
        check_enabled_features(&stage, disabled)
    }

    #[test]
    fn mesh_tasks_export_is_specific_to_mounted_cs674() {
        let id = StageId { family: 5, ordinal: 674 };
        let hash = 0xa9ab_d588_44e0_7f16;
        let export = meshlet_culling_hints(id, || hash).unwrap().mesh_tasks_export.unwrap();
        assert_eq!(export.pc, 0x1b0);
        assert_eq!(export.instruction, [0xe078_1000, 0x8000_1506]);
        assert_eq!(export.source, sv_shader::ResourcePath::user(0, 0x20));
        assert!(meshlet_culling_hints(id, || hash ^ 1).is_none());
        assert!(meshlet_culling_hints(StageId { family: 4, ..id }, || hash).is_none());
        let sibling = StageId { ordinal: 673, ..id };
        assert!(meshlet_culling_hints(sibling, || 0x4c28_5ce6_627f_4288).unwrap().mesh_tasks_export.is_none());
    }

    #[test]
    fn meshlet_culling_hints_require_exact_stage_and_code() {
        let id = StageId { family: 5, ordinal: 671 };
        let hash = 0x3a0c_4b9a_027a_1fcau64;
        let hints = meshlet_culling_hints(id, || hash).unwrap();
        assert_eq!(hints.comp_hints.len(), 2);
        for offset in [0, 0x10] {
            let key = sv_shader::ResourcePath::user(0, offset).key();
            assert_eq!(hints.comp_hints.get(&key), Some(&sv_shader::Comp::Uint));
        }
        assert!(meshlet_culling_hints(id, || hash ^ 1).is_none());
        assert!(meshlet_culling_hints(StageId { family: 4, ..id }, || hash).is_none());
        assert!(meshlet_culling_hints(StageId { ordinal: 672, ..id }, || hash).is_none());
        let model = StageId { ordinal: 656, ..id };
        let model_hash = 0x0ae1_4dc0_592b_4a1b;
        let model_hints = meshlet_culling_hints(model, || model_hash).unwrap();
        assert!(model_hints.integral_red_border_gather);
        assert_eq!(model_hints.comp_hints.get("USER[2]+0x40"), Some(&sv_shader::Comp::Uint));
        assert!(meshlet_culling_hints(model, || model_hash ^ 1).is_none());
        let reserve = StageId { ordinal: 664, ..id };
        let reserve_hints = meshlet_culling_hints(reserve, || 0x8cb4_7ba6_f3b3_0e62).unwrap();
        assert_eq!(reserve_hints.comp_hints.len(), 1);
        assert!(!reserve_hints.integral_red_border_gather);
        assert_eq!(reserve_hints.comp_hints.get("USER[0]+0x10"), Some(&sv_shader::Comp::Uint));
        assert!(meshlet_culling_hints(reserve, || hash).is_none());
    }

    #[test]
    fn meshlet_flush_uint_hints_require_cs665_and_its_mounted_hash() {
        let id = StageId { family: 5, ordinal: 665 };
        let hash = 0xa8fd_9592_9bab_9d49;
        let hints = meshlet_culling_hints(id, || hash).unwrap();
        assert_eq!(hints.comp_hints.len(), 2);
        assert!(hints.integral_red_border_gather);
        for key in ["USER[2]+0x0", "USER[2]+0x50"] {
            assert_eq!(hints.comp_hints.get(key), Some(&sv_shader::Comp::Uint));
        }
        assert!(meshlet_culling_hints(id, || hash ^ 1).is_none());
        assert!(meshlet_culling_hints(StageId { family: 4, ..id }, || hash).is_none());
        assert!(meshlet_culling_hints(StageId { ordinal: 664, ..id }, || hash).is_none());
    }

    #[test]
    fn sample_count_accepts_single_bits_only() {
        assert_eq!(sample_count(vk::SampleCountFlags::TYPE_1).unwrap(), 1);
        assert_eq!(sample_count(vk::SampleCountFlags::TYPE_4).unwrap(), 4);
        assert!(sample_count(vk::SampleCountFlags::TYPE_1 | vk::SampleCountFlags::TYPE_4).is_err());
        assert!(sample_count(vk::SampleCountFlags::empty()).is_err());
    }

    #[test]
    fn hand_origins_carry_no_contract() {
        let hand = [ShaderOrigin::Hand("fixture")];
        assert!(check_rasterization(&hand, vk::SampleCountFlags::TYPE_8).is_ok());
        assert!(!hand[0].single_sample_contract());
    }

    #[test]
    fn audit_table_is_well_formed() {
        for pass in HAND_LOWERED {
            assert!(!pass.stages.is_empty(), "{}", pass.owner);
            assert!(pass.stages.iter().all(|&(family, _)| matches!(family, 0 | 1 | 5)), "{}", pass.owner);
        }
    }
}
