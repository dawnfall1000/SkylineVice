//! MainView 036B40CA and 036B440E. The B9AAAF2 selector supplies
//! tiled_lighting variations 4 and 5, writing the auxiliary R8 planes.
use crate::{
    startup_effect_readiness::{EffectReadiness, PassStages, StageId},
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result, bail, ensure};
use sv_shader::{
    BindingDetail, Comp, DescKind, ImageDim, Lowered, ResourcePath,
    reflect::{ReflectOptions, StorageImageFormat},
};

pub(super) fn select(
    db: &EffectReadiness,
    selector: usize,
    reduced: bool,
) -> Result<(&PassStages, StageId)> {
    let (variation, ordinal, hash) = if reduced {
        (5, 2708, 0xefe6_e59a_8583_8159)
    } else {
        (4, 2707, 0x1c08_2afa_7d97_659b)
    };
    let pass = db
        .effect("tiled_lighting")
        .and_then(|effect| effect.pass(selector, variation))
        .with_context(|| {
            format!("missing tiled_lighting selector {selector} variation {variation}")
        })?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("tiled_lighting variation {variation} is not compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, ordinal),
        "expected CS{ordinal}, got {id:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    ensure!(
        sv_shader::fnv1a64(input.code) == hash,
        "CS{ordinal} code changed"
    );
    Ok((&pass.stages, id))
}

pub(super) fn adjust(hints: &mut ReflectOptions, reduced: bool) {
    // 041FE140 / 041FE3FB select engine format 0x3D for both planes.
    let key = ResourcePath::user(2, if reduced { 0x20 } else { 0x10 }).key();
    hints.comp_hints.insert(key.clone(), Comp::Float);
    hints
        .storage_formats
        .insert(key, StorageImageFormat::R8Unorm);
}

pub(super) fn verify(shader: &Lowered, reduced: bool) -> Result<()> {
    let ordinal = if reduced { 2708 } else { 2707 };
    ensure!(
        (shader.key.family, shader.key.ordinal) == (5, ordinal)
            && shader.workgroup == Some([8, 8, 1])
            && shader.push.dwords == 4
            && matches!(shader.push.fields.as_slice(), [f] if f.name == "user" && f.at == 0 && f.dwords == 4),
        "CS{ordinal} unexpected stage {:?}, group {:?} or push fields {:?}",
        shader.key,
        shader.workgroup,
        shader.push.fields
    );
    let sampled = DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed: false,
        ms: false,
        comp: Comp::Float,
    };
    let storage = DescKind::StorageImage {
        dim: ImageDim::D2,
        arrayed: false,
        comp: Comp::Float,
    };
    let constants = ResourcePath {
        chain: vec![(0x1288, false)],
        ..ResourcePath::user(0, 0)
    };
    let expected = if reduced {
        vec![
            (constants, DescKind::StorageBuffer, false),
            (ResourcePath::user(2, 0), sampled, false),
            (ResourcePath::user(2, 0x20), storage, true),
        ]
    } else {
        vec![
            (ResourcePath::user(2, 0), DescKind::StorageBuffer, false),
            (ResourcePath::user(0, 0xca0), sampled.clone(), false),
            (ResourcePath::user(0, 0x900), sampled, false),
            (constants, DescKind::StorageBuffer, false),
            (ResourcePath::user(2, 0x10), storage, true),
            (
                ResourcePath {
                    chain: vec![(u32::MAX, false)],
                    ..ResourcePath::user(u16::MAX, 0)
                },
                DescKind::Sampler {
                    static_words: Some([0x92, 0xfff000, 0x05000000, 0]),
                },
                false,
            ),
        ]
    };
    ensure!(
        shader.descriptors.len() == expected.len(),
        "CS{ordinal} descriptor count {}",
        shader.descriptors.len()
    );
    for (binding, (path, kind, write)) in expected.iter().enumerate() {
        let d = shader
            .descriptors
            .iter()
            .find(|d| d.binding as usize == binding)
            .with_context(|| format!("CS{ordinal} missing binding {binding}"))?;
        ensure!(
            d.set == 0
                && d.detail == BindingDetail::Single
                && &d.source == path
                && &d.kind == kind
                && d.writable == *write,
            "CS{ordinal} expected {} {kind:?} writable={write}, got {d:?}",
            path.key()
        );
    }
    Ok(())
}

pub(super) fn program(
    db: &EffectReadiness,
    selector: usize,
    reduced: bool,
    enabled: EnabledShaderFeatures,
) -> Result<Lowered> {
    let (stages, id) = select(db, selector, reduced)?;
    let shader = crate::startup_sv_pixel_binding::lower_pass_stage_adjusted(
        db,
        stages,
        id,
        enabled,
        &|hints| adjust(hints, reduced),
    )?;
    verify(&shader, reduced)?;
    Ok(shader)
}

#[cfg(test)]
#[test]
#[ignore = "reads the mounted PS5 FXDB and lowers both auxiliary tile stages"]
fn mounted_auxiliary_tile_programs() -> Result<()> {
    let db = super::tile_formats::retail::mounted_effect()?;
    for (reduced, offset) in [(false, 0x10), (true, 0x20)] {
        let (stages, id) = select(&db, 1, reduced)?;
        let input = sv_shader::fxdb::pass_stage_input(&db, stages, id)?;
        let mut hints = ReflectOptions::default();
        adjust(&mut hints, reduced);
        assert_eq!(hints.storage_formats.len(), 1);
        assert_eq!(
            hints.storage_formats[&ResourcePath::user(2, offset).key()],
            StorageImageFormat::R8Unorm
        );
        let mut shader = sv_shader::lower_with_reflection(&input, &Default::default(), &hints)?;
        verify(&shader, reduced)?;
        shader
            .descriptors
            .iter_mut()
            .find(|d| d.writable)
            .unwrap()
            .writable = false;
        assert!(verify(&shader, reduced).is_err());
    }
    Ok(())
}
