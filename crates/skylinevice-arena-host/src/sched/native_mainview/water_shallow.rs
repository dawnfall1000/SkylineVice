//! Mounted ShallowWaterSim selector 0. Six graphics passes interrupt
//! the consecutive CS1396..1436 programs in the retail pass table.
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_sv_pixel_binding::lower_stage_with_reflection;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use sv_effects::startup_effect_db::name_hash;
use sv_shader::{BindingDetail, Comp, DescKind, Lowered, Options, Stage, reflect::ReflectOptions};

pub(super) const COMPUTE: [u32; 41] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 21, 22, 23, 24, 25, 26, 28, 29,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 40, 41, 42, 43, 45, 46,
];

const INDEX_PATH: &str = "USER[0]{0x20}+0x0[]";

pub(super) fn lower(
    db: &EffectReadiness,
    variation: u32,
    enabled: EnabledShaderFeatures,
) -> Result<Lowered> {
    let expected = 1396
        + COMPUTE.binary_search(&variation).map_err(|_| {
            anyhow::anyhow!("ShallowWaterSim variation {variation} is outside the compute map")
        })? as u32;
    let effect = db
        .effect("ShallowWaterSim")
        .context("missing mounted ShallowWaterSim")?;
    let technique = effect
        .techniques
        .first()
        .context("missing ShallowWaterSim selector 0")?;
    let name = &db.catalog().bytes()[technique.name.clone()];
    ensure!(
        technique.ordinal == 0
            && technique.passes == (0..47)
            && name.eq_ignore_ascii_case(b"shallowWaterSim")
            && name_hash(name) == 0xf26c_5b5a,
        "ShallowWaterSim selector 0 changed to {:?} passes {:?}",
        String::from_utf8_lossy(name),
        technique.passes
    );
    let pass = effect
        .pass(0, variation as usize)
        .with_context(|| format!("missing shallowWaterSim variation {variation}"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("shallowWaterSim variation {variation} is not compute");
    };
    ensure!(
        pass.ordinal == variation as usize && (id.family, id.ordinal) == (5, expected),
        "shallowWaterSim variation {variation} selected pass {} stage {id:?}",
        pass.ordinal
    );
    let stage = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let group = stage
        .compute
        .as_ref()
        .context("missing shallowWaterSim workgroup")?
        .workgroup;
    let mut reflection = ReflectOptions::default();
    if expected == 1432 {
        // Scene+2D238 is R32_UINT. ISA +2F0 tests bit 2 of the loaded word.
        reflection
            .comp_hints
            .insert("USER[0]+0x80".into(), Comp::Uint);
    }
    if expected == 1427 {
        // CS1427 +1B0/+1B8/+1C4 load formatted X values. +1D0/+1E0/+1E8
        // shift them left four bits for raw dwordx2 byte addresses. The binder
        // must still verify the V# source type, generation and live slot count.
        reflection
            .runtime_typed_vsharp
            .insert(INDEX_PATH.into(), Comp::Uint);
    }
    let shader = lower_stage_with_reflection(&stage, &Options::default(), &reflection, enabled)
        .with_context(|| format!("lower shallowWaterSim variation {variation} CS{expected}"))?;
    ensure!(
        shader.stage == Stage::Compute
            && shader.workgroup == Some(group)
            && (shader.key.family, shader.key.ordinal) == (id.family, id.ordinal),
        "shallowWaterSim CS{expected} lowered stage or workgroup changed"
    );
    if expected == 1427 {
        let mut arrays = shader.descriptors.iter().filter(|d| {
            d.source.key() == INDEX_PATH
                && matches!(d.detail, BindingDetail::RuntimeUniformTexelArray { .. })
        });
        let array = arrays.next().context("CS1427 missing typed index array")?;
        ensure!(
            arrays.next().is_none()
                && !array.writable
                && array.kind
                    == (DescKind::TexelBuffer {
                        storage: false,
                        comp: Comp::Uint
                    })
                && array.detail == (BindingDetail::RuntimeUniformTexelArray { entry_bytes: 16 })
                && shader.descriptors.iter().any(|d| {
                    d.source == array.source
                        && d.set == array.set
                        && !d.writable
                        && d.kind == DescKind::StorageBuffer
                        && d.detail
                            == (BindingDetail::RuntimeUniformTexelCount {
                                array_binding: array.binding,
                            })
                }),
            "CS1427 invalid typed index array or count for {INDEX_PATH}"
        );
    }
    Ok(shader)
}
