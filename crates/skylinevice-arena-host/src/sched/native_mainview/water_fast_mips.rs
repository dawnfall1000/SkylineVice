//! 064D754A..064D7729 resolves FastMipMaps in the INIT im effect.
//! 03163000..03163063 selects (components - 1) * 4 + levels - 1.
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_sv_pixel_binding::lower_stage_with_reflection;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use sv_shader::{Lowered, Options, Stage, reflect::ReflectOptions};

const EFFECT: &str = "im";
const SELECTOR: usize = 107;

pub(super) fn lower(
    db: &EffectReadiness,
    variation: u32,
    enabled: EnabledShaderFeatures,
) -> Result<(Lowered, Vec<super::water_mip_bind::Input>)> {
    ensure!(
        variation < 16,
        "FastMipMaps variation {variation} outside 0..16"
    );
    let effect = db.effect(EFFECT).context("missing mounted INIT im")?;
    let bytes = db.catalog().bytes();
    ensure!(
        bytes[effect.name.clone()].eq_ignore_ascii_case(b"im"),
        "wrong FastMipMaps effect"
    );
    let technique = effect
        .techniques
        .get(SELECTOR)
        .context("missing im selector 107")?;
    let name = &bytes[technique.name.clone()];
    ensure!(
        technique.ordinal == SELECTOR
            && name.eq_ignore_ascii_case(b"FastMipMaps")
            && sv_effects::startup_effect_db::name_hash(name) == 0x8cbe_a8c4
            && technique.passes == (123..139),
        "im selector 107 changed to {:?} passes {:?}",
        String::from_utf8_lossy(name),
        technique.passes
    );
    let pass = effect
        .pass(SELECTOR, variation as usize)
        .with_context(|| format!("missing FastMipMaps variation {variation}"))?;
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("FastMipMaps pass {} is not compute", pass.ordinal);
    };
    ensure!(
        pass.ordinal == 123 + variation as usize && (id.family, id.ordinal) == (5, 16 + variation),
        "FastMipMaps variation {variation} selected pass {} stage {id:?}",
        pass.ordinal
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let group = input
        .compute
        .as_ref()
        .context("missing FastMipMaps workgroup")?
        .workgroup;
    let lowered = lower_stage_with_reflection(
        &input,
        &Options::default(),
        &ReflectOptions::default(),
        enabled,
    )
    .with_context(|| format!("lower FastMipMaps CS{}", id.ordinal))?;
    ensure!(
        lowered.stage == Stage::Compute && lowered.workgroup == Some(group),
        "FastMipMaps CS{} lowered stage or workgroup changed",
        id.ordinal
    );
    let inputs = super::water_mip_bind::plan(db, &lowered)?;
    Ok((lowered, inputs))
}

#[cfg(test)]
pub(super) fn mounted() -> Result<Option<EffectReadiness>> {
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_zero};

    if std::env::var_os("SKYLINEVICE_SHADERS_RPF").is_none_or(|s| s.is_empty()) {
        eprintln!("FastMipMaps fixture skipped without SKYLINEVICE_SHADERS_RPF");
        return Ok(None);
    }
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x0e98_0000))?;
    let mut bytes = vec![0; 0x1a433c];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let catalog = decode_mode_zero(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes.into(),
    )?;
    Ok(Some(EffectReadiness::build_for_effect(
        Arc::new(catalog),
        false,
        EFFECT,
    )?))
}

#[test]
fn mounted_water_fast_mips_variations() -> Result<()> {
    let Some(db) = mounted()? else { return Ok(()) };
    let mut errors = Vec::new();
    for variation in 0..16 {
        let result = lower(&db, variation, EnabledShaderFeatures::default()).and_then(|(shader, inputs)| {
            eprintln!(
                "FastMipMaps variation={variation} components={} levels={} {:?} workgroup={:?} push={:?} descriptors={:?} inputs={inputs:?}",
                variation / 4 + 1, variation % 4 + 1, shader.key, shader.workgroup, shader.push, shader.descriptors
            );
            let report = sv_shader::harness::spvcheck::check_module(&shader.spirv);
            ensure!(report.ok(), "SPIR-V structure: {:?}", report.errors);
            Ok(())
        });
        if let Err(error) = result {
            errors.push(format!("FastMipMaps variation={variation}: {error:#}"));
        }
    }
    ensure!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}
