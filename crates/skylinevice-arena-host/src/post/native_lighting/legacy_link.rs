//! Main FXDB ripple techniques selected by child +7FF4..+7FF8 at 019850A0.
use crate::{
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_native_pass_slots::{USER_LAYOUT_BYTES, engine_semantic_id, link_graphics_pass},
    startup_output::startup_row180_passtables::selected_pass,
    startup_sv_pixel_binding::{
        binder::{self, BindPlan, PassUserData},
        lower_stage,
    },
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_shader::{Options, fxdb::pass_stage_input};

const NAME: &str = "deferred_lighting";
const RIPPLE: [(&str, u32, u32); 5] = [
    ("WindRippleTechnique", 144, 295),
    ("RippleTechnique", 145, 296),
    ("FootRippleTechnique", 146, 297),
    ("VehicleRippleTechnique", 147, 298),
    ("ClearRippleTechnique", 148, 299),
];

fn lower(
    db: &EffectReadiness,
    selector: usize,
    enabled: EnabledShaderFeatures,
) -> Result<Vec<binder::LoweredStage>> {
    let &(name, vs, ps) = RIPPLE.get(selector).context("unknown ripple selector")?;
    let effect = db.effect(NAME).context("missing deferred lighting")?;
    let technique = effect
        .techniques
        .get(selector)
        .context("missing ripple technique")?;
    ensure!(
        effect.ordinal == 42 && &db.catalog().bytes()[technique.name.clone()] == name.as_bytes(),
        "unexpected mounted ripple technique for {selector}"
    );
    let pass = effect.pass(selector, 0).context("missing ripple pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = pass.stages
    else {
        bail!("{name} needs a graphics pair")
    };
    ensure!(
        pass.ordinal == selector
            && (vertex.family, vertex.ordinal) == (0, vs)
            && (pixel.family, pixel.ordinal) == (1, ps),
        "unexpected {name} pass {} pair {vertex:?} {pixel:?}",
        pass.ordinal
    );
    let v = pass_stage_input(db, &pass.stages, vertex)?;
    let p = pass_stage_input(db, &pass.stages, pixel)?;
    let defaults = Options::default();
    let (vs, ps) = lower_stage(&p, &defaults, enabled, |pixel, opts| {
        sv_shader::lower_graphics_pair(&v, pixel, &defaults, opts)
    })
    .with_context(|| format!("{name} VS{vs} PS{ps}"))?;
    let mut stages = Vec::with_capacity(2);
    for (id, flags, shader) in [
        (vertex, vk::ShaderStageFlags::VERTEX, vs),
        (pixel, vk::ShaderStageFlags::FRAGMENT, ps),
    ] {
        let reflection = &db
            .stage(id)
            .and_then(|stage| stage.program.as_ref())
            .with_context(|| format!("missing {name} header {id:?}"))?
            .reflection;
        stages.push(binder::LoweredStage {
            flags,
            lowered: Arc::new(shader),
            user_end: reflection.user_data_dwords.end,
            vertex_tables: [8usize, 10]
                .iter()
                .filter_map(|&k| reflection.direct_user_dwords[k])
                .collect(),
        });
    }
    Ok(stages)
}

pub(super) struct Prepared {
    pub(super) plan: BindPlan,
    pub(super) stages: Vec<binder::LoweredStage>,
    pub(super) users: [u8; USER_LAYOUT_BYTES],
}

pub(super) fn plan(
    image: usize,
    effect_ptr: usize,
    selector: usize,
    enabled: EnabledShaderFeatures,
) -> Result<Prepared> {
    let (db, effect_id, ordinal) = selected_pass(image, effect_ptr, selector, 0)
        .with_context(|| format!("missing ripple selection {selector} at {effect_ptr:#x}"))?;
    ensure!(
        effect_id == 42 && ordinal == selector,
        "unexpected ripple selector {selector} effect {effect_id} pass {ordinal}"
    );
    let stages = lower(&db, selector, enabled)?;
    let effect = db.effect(NAME).context("missing deferred lighting")?;
    let link = link_graphics_pass(&db, effect, NAME, ordinal, &mut |class, hash| {
        engine_semantic_id(image, class, hash)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let programs = stages
        .iter()
        .map(binder::LoweredStage::program)
        .collect::<Vec<_>>();
    let plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
    Ok(Prepared {
        plan,
        stages,
        users: link.user,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom};
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

    #[test]
    fn mounted_legacy_ripple_pairs() -> Result<()> {
        if std::env::var_os("SKYLINEVICE_SHADERS_RPF").is_none_or(|s| s.is_empty()) {
            eprintln!("ripple fixture skipped without SKYLINEVICE_SHADERS_RPF");
            return Ok(());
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
        let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, NAME)?;
        let mut errors = Vec::new();
        for (selector, &(name, _, _)) in RIPPLE.iter().enumerate() {
            match lower(&db, selector, EnabledShaderFeatures::default()) {
                Ok(stages) => {
                    for stage in stages {
                        let shader = stage.lowered;
                        eprintln!(
                            "{name} {:?} fetches {:?} descriptors {:?} push {:?}",
                            shader.key, shader.vertex_fetches, shader.descriptors, shader.push
                        );
                        let report = sv_shader::harness::spvcheck::check_module(&shader.spirv);
                        if !report.ok() {
                            errors.push(format!("{name} {:?} {:?}", shader.key, report.errors));
                        }
                    }
                }
                Err(error) => errors.push(format!("{name} {error:#}")),
            }
        }
        ensure!(errors.is_empty(), "{}", errors.join("\n"));
        Ok(())
    }
}
