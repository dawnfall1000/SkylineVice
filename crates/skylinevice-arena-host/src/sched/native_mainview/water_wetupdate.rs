//! Type 82 at 03162AD3..03162B41 selects the row 181 waterTex effect
//! (0BF6D510) and the wetupdate variation with or without the extra input.
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_sv_pixel_binding::lower_stage_with_reflection;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use sv_shader::{Lowered, Options, Stage, reflect::ReflectOptions};

const EFFECT: &str = "waterTex";
const SELECTOR: usize = 1;
const GROUP: [u32; 3] = [8, 8, 1];

pub(super) fn lower(
    db: &EffectReadiness,
    extra: bool,
    enabled: EnabledShaderFeatures,
) -> Result<(Lowered, Vec<super::water_wet_bind::Input>)> {
    let effect = db.effect(EFFECT).context("missing mounted waterTex")?;
    ensure!(
        effect.ordinal == 845,
        "waterTex effect ordinal {}",
        effect.ordinal
    );
    let technique = effect
        .techniques
        .get(SELECTOR)
        .context("missing waterTex selector 1")?;
    let name = &db.catalog().bytes()[technique.name.clone()];
    ensure!(
        technique.ordinal == SELECTOR
            && name.eq_ignore_ascii_case(b"wetupdate")
            && sv_effects::startup_effect_db::name_hash(name) == 0x1f09_8f45,
        "waterTex selector 1 changed to {:?}",
        String::from_utf8_lossy(name)
    );
    let (variation, ordinal, expected) = if extra { (6, 22, 2901) } else { (5, 21, 2900) };
    let pass = effect
        .pass(SELECTOR, variation)
        .with_context(|| format!("missing wetupdate variation {variation}"))?;
    ensure!(
        pass.ordinal == ordinal,
        "wetupdate variation {variation} selected pass {}",
        pass.ordinal
    );
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("wetupdate pass {ordinal} is not compute");
    };
    ensure!(
        (id.family, id.ordinal) == (5, expected),
        "wetupdate pass {ordinal} selected {id:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    ensure!(
        input
            .compute
            .as_ref()
            .context("missing wetupdate workgroup")?
            .workgroup
            == GROUP,
        "wetupdate CS{expected} workgroup changed"
    );
    let lowered = lower_stage_with_reflection(
        &input,
        &Options::default(),
        &ReflectOptions::default(),
        enabled,
    )
    .with_context(|| format!("lower wetupdate CS{expected}"))?;
    ensure!(
        lowered.stage == Stage::Compute && lowered.workgroup == Some(GROUP),
        "wetupdate CS{expected} lowered stage or workgroup changed"
    );
    let inputs = super::water_wet_bind::plan(db, &lowered)?;
    Ok((lowered, inputs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_deferred_tiled_vk::TiledPipeline;
    use ash::vk;
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

    fn mounted(name: &str) -> Result<Option<EffectReadiness>> {
        if std::env::var_os("SKYLINEVICE_SHADERS_RPF").is_none_or(|s| s.is_empty()) {
            eprintln!("wetupdate fixture skipped without SKYLINEVICE_SHADERS_RPF");
            return Ok(None);
        }
        let mut file = sv_core::dump::open_shaders_rpf()?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?;
        Ok(Some(EffectReadiness::build_for_effect(
            Arc::new(catalog),
            false,
            name,
        )?))
    }

    fn both(db: &EffectReadiness, mut inspect: impl FnMut(&Lowered) -> Result<()>) -> Result<()> {
        let mut errors = Vec::new();
        for extra in [false, true] {
            let result = lower(db, extra, EnabledShaderFeatures::default()).and_then(|(shader, inputs)| {
                eprintln!(
                    "wetupdate extra={extra} {:?} workgroup={:?} push={:?} descriptors={:?} inputs={inputs:?}",
                    shader.key, shader.workgroup, shader.push, shader.descriptors
                );
                let report = sv_shader::harness::spvcheck::check_module(&shader.spirv);
                ensure!(report.ok(), "SPIR-V structure: {:?}", report.errors);
                inspect(&shader)
            });
            if let Err(error) = result {
                errors.push(format!("wetupdate extra={extra}: {error:#}"));
            }
        }
        ensure!(errors.is_empty(), "{}", errors.join("\n"));
        Ok(())
    }

    #[test]
    fn mounted_water_ortho_pairs() -> Result<()> {
        let Some(db) = mounted("water_micro_geom_renderer")? else { return Ok(()); };
        let mut errors = Vec::new();
        for variation in 0..15 {
            match super::super::water_ortho::lower(&db, variation, EnabledShaderFeatures::default()) {
                Ok((vs, ps)) => {
                    for shader in [vs, ps] {
                        let report = sv_shader::harness::spvcheck::check_module(&shader.spirv);
                        if !report.ok() {
                            errors.push(format!("variation {variation} {:?}: {:?}", shader.key, report.errors));
                        }
                        if variation == 9 {
                            eprintln!("water ortho {:?} outputs {:?} descriptors {:?} push {:?}",
                                shader.key, shader.outputs, shader.descriptors, shader.push);
                        }
                    }
                }
                Err(error) => {
                    let reason = format!("{error:#}");
                    // Preserve known generic lowering gaps independently of the live pair.
                    let known = match variation {
                        0 => reason.contains("VMEM byte address needs a proven aligned, in-object range"),
                        6..=8 => reason.contains("needs exact Wave64 lane semantics (v_cmp_le_u32)"),
                        _ => false,
                    };
                    if known { eprintln!("unresolved orthographic variation {variation}: {reason}"); }
                    else { errors.push(format!("variation {variation}: {reason}")); }
                }
            }
        }
        ensure!(errors.is_empty(), "{}", errors.join("\n"));
        Ok(())
    }

    #[test]
    fn mounted_water_raster_exports() -> Result<()> {
        let Some(db) = mounted("water_micro_geom_renderer")? else { return Ok(()); };
        let mut errors = Vec::new();
        for variation in 0..7 {
            let pass=db.effect("water_micro_geom_renderer").unwrap().pass(4,variation).unwrap();
            let PassStages::Graphics {vertex,..}=pass.stages else {anyhow::bail!("missing raster vertex")};
            match crate::startup_sv_pixel_binding::lower_pass_stage_with_features(&db,&pass.stages,vertex,EnabledShaderFeatures::default()) {
                Ok(shader)=>{
                    let report=sv_shader::harness::spvcheck::check_module(&shader.spirv);
                    ensure!(report.ok(),"water vertex structure {:?}",report.errors);
                    if let Some(dir)=std::env::var_os("SV_WATER_SPV_DIR") {
                        std::fs::write(std::path::Path::new(&dir).join(format!("vs-{variation}.spv")),
                            sv_shader::harness::spvcheck::bytes_from_words(&shader.spirv))?;
                    }
                }
                Err(e) => errors.push(format!("vertex variation {variation}: {e:#}")),
            }
            let result = super::super::water_raster::lower_pixel(&db, variation,
                [vk::Format::R16_UINT, vk::Format::R16G16_SFLOAT], EnabledShaderFeatures::default());
            match result {
                Ok(shader) => {
                    let report = sv_shader::harness::spvcheck::check_module(&shader.spirv);
                    if !report.ok() { errors.push(format!("variation {variation}: {:?}", report.errors)); }
                    eprintln!("WMG {variation} {:?} outputs {:?} descriptors {}",shader.key,shader.outputs,shader.descriptors.len());
                    if let Some(dir) = std::env::var_os("SV_WATER_SPV_DIR") {
                        std::fs::write(std::path::Path::new(&dir).join(format!("ps-{variation}.spv")),
                            sv_shader::harness::spvcheck::bytes_from_words(&shader.spirv))?;
                    }
                }
                Err(error) => errors.push(format!("variation {variation}: {error:#}")),
            }
        }
        ensure!(errors.is_empty(), "{}",errors.join("\n"));
        Ok(())
    }

    #[test]
    fn mounted_water_wetupdate_variations() -> Result<()> {
        let Some(db) = mounted(EFFECT)? else {
            return Ok(());
        };
        both(&db, |_| Ok(()))
    }

    #[test]
    #[ignore = "requires a Vulkan 1.3 compute device and local retail shader archive"]
    fn mounted_water_wetupdate_pipelines() -> Result<()> {
        let Some(db) = mounted(EFFECT)? else {
            return Ok(());
        };
        // The native lighting fixture uses a private device. This test only
        // creates pipelines and needs neither command buffers nor a surface.
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let info = vk::InstanceCreateInfo::default().application_info(&app);
        let instance = unsafe { entry.create_instance(&info, None)? };
        let result = (|| -> Result<()> {
            let (physical, family) = unsafe { instance.enumerate_physical_devices()? }
                .into_iter()
                .find_map(|physical| {
                    let props = unsafe { instance.get_physical_device_properties(physical) };
                    if props.api_version < vk::API_VERSION_1_3 {
                        return None;
                    }
                    unsafe { instance.get_physical_device_queue_family_properties(physical) }
                        .iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE))
                        .map(|family| (physical, family as u32))
                })
                .context("no Vulkan 1.3 compute device")?;
            let features = unsafe { instance.get_physical_device_features(physical) };
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let mut available = vk::PhysicalDeviceVulkan12Features::default();
            unsafe {
                instance.get_physical_device_features2(physical,
                    &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut available));
            }
            let mut indexing = vk::PhysicalDeviceVulkan12Features::default()
                .runtime_descriptor_array(available.runtime_descriptor_array != 0)
                .shader_sampled_image_array_non_uniform_indexing(
                    available.shader_sampled_image_array_non_uniform_indexing != 0);
            let capabilities = EnabledShaderFeatures::default().with_enabled_vulkan12(&indexing);
            let info = vk::DeviceCreateInfo::default()
                .push_next(&mut indexing)
                .queue_create_infos(&queues)
                .enabled_features(&features);
            let device = unsafe { instance.create_device(physical, &info, None)? };
            // The live renderer installs this physical device property before lowering.
            let mut fp = vk::PhysicalDeviceFloatControlsProperties::default();
            unsafe {
                instance.get_physical_device_properties2(
                    physical,
                    &mut vk::PhysicalDeviceProperties2::default().push_next(&mut fp),
                )
            };
            let old = sv_shader::builder::device_fp32_denorm_flush();
            sv_shader::builder::set_device_fp32_denorm_flush(
                fp.shader_denorm_flush_to_zero_float32 == vk::TRUE,
            );
            let build = |shader: &Lowered| -> Result<()> {
                let _pipeline = TiledPipeline::build(
                    &instance,
                    physical,
                    &device,
                    &features,
                    std::slice::from_ref(shader),
                    None,
                )?;
                eprintln!("water {:?} created Vulkan pipeline", shader.key);
                Ok(())
            };
            let mut errors = Vec::new();
            if let Err(e) = both(&db, build) {
                errors.push(format!("{e:#}"));
            }
            match mounted("OceanWaveSim") {
                Ok(Some(db)) => {
                    for i in 0..6 {
                        let result = super::super::water_ocean_bind::lower(
                            &db,
                            i,
                            EnabledShaderFeatures::default(),
                        )
                        .and_then(|(shader, plan)| {
                            eprintln!("OceanWaveSim {i} {plan:x?}");
                            build(&shader)
                        });
                        if let Err(e) = result {
                            errors.push(format!("OceanWaveSim {i}: {e:#}"));
                        }
                    }
                }
                Ok(None) => errors.push("missing OceanWaveSim catalog".into()),
                Err(e) => errors.push(format!("OceanWaveSim catalog: {e:#}")),
            }
            match mounted("ShallowWaterSim") {
                Ok(Some(db)) => {
                    for variation in super::super::water_shallow::COMPUTE {
                        let outcome = super::super::water_shallow::lower(
                            &db,
                            variation,
                            EnabledShaderFeatures::default(),
                        )
                        .and_then(|shader| {
                            // The runtime arrays need actual producer capacities.
                            if shader.key.ordinal == 1427 {
                                return Ok(());
                            }
                            if (41..=43).contains(&variation) {
                                super::super::water_surface_bind::inputs(variation, &shader)?;
                            }
                            build(&shader)
                        });
                        if let Err(e) = outcome {
                            errors.push(format!("ShallowWaterSim {variation}: {e:#}"));
                        }
                    }
                }
                Ok(None) => errors.push("missing ShallowWaterSim catalog".into()),
                Err(e) => errors.push(format!("ShallowWaterSim catalog: {e:#}")),
            }
            // 062CE2A4 resets even an empty work list. The direct and
            // indirect pair at 062CE751 and 062CEA4D share the flag at +48.
            // Keep both aliases of CS2907 in this check.
            let name = "water_micro_geom_renderer";
            match mounted(name) {
                Ok(Some(db)) => {
                    for (selector, variation, ordinal) in [
                        (0, 0, 2902), (1, 0, 2903), (1, 1, 2904), (1, 2, 2905),
                        (1, 3, 2906), (1, 4, 2907), (1, 5, 2907), (2, 0, 2908), (2, 1, 2909),
                    ] {
                        let outcome = (|| -> Result<()> {
                            let effect = db.effect(name).context("missing water patch effect")?;
                            let pass = effect.pass(selector, variation).context("missing patch pass")?;
                            let PassStages::Compute(id) = pass.stages else {
                                anyhow::bail!("patch pass is not compute");
                            };
                            ensure!(effect.ordinal == 850 && id.family == 5 && id.ordinal == ordinal,
                                    "water patch identity changed {id:?}");
                            let shader = if selector == 0 {
                                super::super::water_patch_program::lower(&db, capabilities)?
                            } else {
                                crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
                                    &db, &pass.stages, id, capabilities)?
                            };
                            ensure!(!shader.requires_explicit_gather_lod(), "patch LOD gather not portable");
                            if matches!(ordinal, 2908 | 2909) {
                                for offset in [0x40, 0x60] {
                                    ensure!(shader.descriptors.iter().any(|d| !d.writable
                                        && d.source == sv_shader::ResourcePath::user(2,offset)
                                        && d.kind==sv_shader::DescKind::SampledImage{dim:sv_shader::ImageDim::D2,
                                            arrayed:false,ms:false,comp:sv_shader::Comp::Uint}),
                                        "CS{ordinal} cull uint texture at {offset:x}");
                                }
                                for (offset, storage) in [(0,false),(0xd0,true)] {
                                    ensure!(shader.descriptors.iter().any(|d| d.writable==storage
                                        && d.source == sv_shader::ResourcePath::user(2,offset)
                                        && d.kind==sv_shader::DescKind::TexelBuffer{storage,comp:sv_shader::Comp::Uint}),
                                        "CS{ordinal} cull patch pair at {offset:x}");
                                }
                            }
                            if ordinal==2907 {
                                ensure!(shader.descriptors.iter().any(|d| d.writable
                                    && d.source == sv_shader::ResourcePath::user(2,16)
                                    && d.kind==sv_shader::DescKind::TexelBuffer{storage:true,comp:sv_shader::Comp::Uint}),
                                    "CS2907 must write the same unsigned pair as CS2904/6");
                            }
                            if (2903..=2906).contains(&ordinal) {
                                use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, ResourcePath};
                                let plane = |comp| DescKind::SampledImage {
                                    dim: ImageDim::D2, arrayed: false, ms: false, comp,
                                };
                                for (offset, kind) in [
                                    (0x10, DescKind::TexelBuffer { storage: false, comp: Comp::Uint }),
                                    (0x30, plane(Comp::Uint)),
                                    (0x50, plane(Comp::Uint)),
                                    (0x70, plane(Comp::Float)),
                                ] {
                                    let source = ResourcePath::user(4, offset);
                                    let mut found = shader.descriptors.iter().filter(|d| d.source == source);
                                    ensure!(found.next().is_some_and(|d| d.set == 0 && !d.writable
                                        && d.detail == BindingDetail::Single && d.kind == kind)
                                        && found.next().is_none(),
                                        "CS{ordinal} expected one read-only {kind:?} at {}", source.key());
                                }
                                ensure!(shader.descriptors.iter().any(|d|
                                    d.source == ResourcePath::user(4, 0xb0) && d.writable
                                    && d.kind == DescKind::TexelBuffer { storage: true, comp: Comp::Uint }
                                    // Full XYZW stores have no partial-channel constraint.
                                    && d.detail == BindingDetail::Single),
                                    "CS{ordinal} missing unsigned patch output");
                                ensure!(shader.descriptors.iter().any(|d|
                                    d.source.key() == "USER[0]{0x10}+0x0[]" && !d.writable
                                    && d.kind == plane(Comp::Float)
                                    && d.detail == BindingDetail::RuntimeSampledImageArray {
                                        entry_bytes: 32, dim: ImageDim::D2,
                                    }), "CS{ordinal} missing dynamic float texture bank");
                            }
                            // Test two entries per sampled array to exercise indexing.
                            // The live producer must supply its actual table widths.
                            let arrays = shader.descriptors.iter().filter(|d| matches!(
                                d.detail, sv_shader::BindingDetail::RuntimeSampledImageArray { .. }))
                                .map(|d| ((0, d.binding), 2)).collect();
                            let _pipeline = TiledPipeline::build_with_arrays(
                                &instance, physical, &device, &features, capabilities,
                                std::slice::from_ref(&shader), None, &arrays)?;
                            eprintln!("water patch {selector}/{variation} CS{ordinal} built arrays={arrays:?}");
                            Ok(())
                        })();
                        if let Err(e) = outcome {
                            errors.push(format!("water patches {selector}/{variation} CS{ordinal}: {e:#}"));
                        }
                    }
                }
                Ok(None) => errors.push("missing water patch catalog".into()),
                Err(e) => errors.push(format!("water patch catalog: {e:#}")),
            }
            match mounted("WaterSimMgr") {
                Ok(Some(db)) => {
                    for interpolate in [true, false] {
                        let result = super::super::water_sim_bind::lower(
                            &db,
                            interpolate,
                            EnabledShaderFeatures::default(),
                        )
                        .and_then(|(shader, _)| build(&shader));
                        if let Err(e) = result {
                            errors.push(format!("WaterSimMgr interpolate={interpolate}: {e:#}"));
                        }
                    }
                }
                Ok(None) => errors.push("missing WaterSimMgr catalog".into()),
                Err(e) => errors.push(format!("WaterSimMgr catalog: {e:#}")),
            }
            use super::super::water_fast_mips;
            match water_fast_mips::mounted() {
                Ok(Some(init)) => {
                    for variation in 0..16 {
                        let outcome = water_fast_mips::lower(
                            &init,
                            variation,
                            EnabledShaderFeatures::default(),
                        )
                        .and_then(|(shader, _)| build(&shader));
                        if let Err(e) = outcome {
                            errors.push(format!("FastMipMaps {variation}: {e:#}"));
                        }
                    }
                }
                Ok(None) => errors.push("missing init catalog".into()),
                Err(e) => errors.push(format!("init catalog: {e:#}")),
            }
            sv_shader::builder::set_device_fp32_denorm_flush(old);
            // All pipeline leases have been dropped and no work was submitted.
            unsafe { device.destroy_device(None) };
            ensure!(errors.is_empty(), "{}", errors.join("\n"));
            Ok(())
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
