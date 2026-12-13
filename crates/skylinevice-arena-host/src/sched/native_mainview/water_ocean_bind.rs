//! OceanWaveSim for 061545E0 and 00226870. Link the mounted compute
//! descriptors to semantic globals published by the 0299AA44 selector.
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_native_pass_slots::link_compute_stage;
use crate::startup_reader_draws::Table;
use crate::startup_sv_pixel_binding::lower_stage_with_reflection;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use sv_effects::startup_effect_db::name_hash;
use sv_shader::{
    BindingDetail, Comp, DescKind, ImageDim, Lowered, Options, ResourcePath, Stage,
    reflect::ReflectOptions,
};

const EFFECT: &str = "OceanWaveSim";
// One u16 semantic per global starting at 0B177572. The constants at
// 0B17757E separate the sampled and storage image declarations.
const HASHES: [u32; 13] = [
    0x75d2_e1ce,
    0x05d3_d09a,
    0x4943_2c57,
    0x5ea2_87dd,
    0x8585_9f54,
    0xa998_b5f4,
    0x706b_7d48,
    0x3d3c_0eaa,
    0x4a93_656f,
    0x9a51_5e74,
    0xd40c_04a8,
    0xe883_7163,
    0x8ad0_69b9,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Input {
    Sampled(u32),
    Storage(u32),
    Constants,
    StaticSampler,
}

pub(super) fn lower(
    db: &EffectReadiness,
    variation: usize,
    enabled: EnabledShaderFeatures,
) -> Result<(Lowered, Vec<Input>)> {
    // Number of consecutive 32-byte sampled and storage entries, followed
    // by an optional constants pointer. CS727 and CS729 read out of order.
    let (group, sampled, storage, constants, sampler) = match variation {
        0 => ([16, 16, 1], 1, 1, true, false),
        1 => ([256, 1, 1], 1, 2, true, false),
        2 => ([1, 256, 1], 2, 2, false, false),
        3 => ([16, 16, 1], 2, 1, true, true),
        4 => ([16, 16, 1], 1, 2, true, true),
        5 => ([16, 16, 1], 1, 1, false, false),
        _ => bail!("OceanWaveSim variation {variation} outside 0..6"),
    };
    let expected = 725 + variation as u32;
    let effect = db.effect(EFFECT).context("missing mounted OceanWaveSim")?;
    let technique = effect
        .techniques
        .first()
        .context("missing OceanWaveSim selector 0")?;
    let name = &db.catalog().bytes()[technique.name.clone()];
    ensure!(
        technique.ordinal == 0
            && name.eq_ignore_ascii_case(b"oceanWaveSim")
            && name_hash(name) == 0x6065_42f0,
        "OceanWaveSim selector 0 changed to {:?}",
        String::from_utf8_lossy(name)
    );
    let pass = effect
        .pass(0, variation)
        .with_context(|| format!("missing OceanWaveSim variation {variation}"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("OceanWaveSim variation {variation} is not compute");
    };
    ensure!(
        pass.ordinal == variation && (id.family, id.ordinal) == (5, expected),
        "OceanWaveSim variation {variation} selected pass {} stage {id:?}",
        pass.ordinal
    );
    let stage = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    ensure!(
        stage.compute.as_ref().is_some_and(|c| c.workgroup == group),
        "OceanWaveSim CS{expected} workgroup changed"
    );
    let shader = lower_stage_with_reflection(
        &stage,
        &Options::default(),
        &ReflectOptions::default(),
        enabled,
    )
    .with_context(|| format!("lower OceanWaveSim CS{expected}"))?;
    ensure!(
        shader.stage == Stage::Compute
            && shader.workgroup == Some(group)
            && (shader.key.family, shader.key.ordinal) == (id.family, id.ordinal),
        "OceanWaveSim CS{expected} lowered stage or workgroup changed"
    );
    ensure!(
        shader.push.dwords == 2
            && matches!(shader.push.fields.as_slice(),
            [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
        "OceanWaveSim CS{expected} unexpected push layout {:?}",
        shader.push
    );

    // Shared side tables can contain fields from other entry points.
    // Give each declaration a local slot and recover its identity only
    // after matching the reflected path, including the USER root.
    let mut declarations = vec![(u8::MAX, 0u32)];
    let link = link_compute_stage(db, effect, EFFECT, id, &mut |class, hash| {
        let pair = (class, hash);
        let slot = declarations
            .iter()
            .position(|&p| p == pair)
            .unwrap_or_else(|| {
                declarations.push(pair);
                declarations.len() - 1
            });
        if slot <= 0x7ff { (slot as u16) << 2 } else { 0 }
    })?;
    let images: u32 = sampled + storage;
    let count = images as usize + usize::from(constants) + usize::from(sampler);
    ensure!(
        link.misses.is_empty() && shader.descriptors.len() == count,
        "OceanWaveSim CS{expected} invalid link {:?}, descriptors {}",
        link.misses,
        shader.descriptors.len()
    );
    let mut fields = Vec::with_capacity(count);
    for key in link.keys() {
        let user = u16::from(link.user[usize::from(key.stage)]);
        let byte = u32::from(key.dword) * 8;
        let path = if key.table == Table::F {
            ResourcePath {
                user_sgpr: user,
                chain: vec![(byte, false)],
                byte: 0,
                dynamic: false,
            }
        } else {
            ResourcePath::user(user, byte)
        };
        if !shader.descriptors.iter().any(|d| d.source == path) {
            continue;
        }
        let &(class, hash) = declarations
            .get(usize::from(key.slot))
            .context("invalid ocean slot")?;
        let index = HASHES.iter().position(|&h| h == hash).with_context(|| {
            format!("OceanWaveSim CS{expected} unknown class {class} hash {hash:08x} at {key:?}")
        })?;
        let global = 0x0b17_7572 + 2 * index as u32;
        ensure!(
            user == 0 && byte % 32 == 0,
            "OceanWaveSim CS{expected} invalid field {key:?}"
        );
        let input = match (key.table, class, index) {
            (Table::B, 0, 0..=5) if byte < sampled * 32 => Input::Sampled(global),
            (Table::F, 3, 6) if constants && byte == images * 32 => Input::Constants,
            (Table::D, 1, 7..=12) if (sampled * 32..images * 32).contains(&byte) => {
                Input::Storage(global)
            }
            _ => bail!(
                "OceanWaveSim CS{expected} unexpected semantic {key:?} class {class} hash {hash:08x}"
            ),
        };
        ensure!(
            !fields
                .iter()
                .any(|(role, source)| *role == input || *source == path),
            "OceanWaveSim CS{expected} duplicate field {input:?} at {path:?}"
        );
        fields.push((input, path));
    }
    if sampler {
        fields.push((
            Input::StaticSampler,
            ResourcePath {
                user_sgpr: u16::MAX,
                chain: vec![(u32::MAX, false)],
                byte: 0,
                dynamic: false,
            },
        ));
    }
    let mut inputs = Vec::with_capacity(count);
    for (index, d) in shader.descriptors.iter().enumerate() {
        let at = fields
            .iter()
            .position(|(_, source)| *source == d.source)
            .with_context(|| format!("OceanWaveSim CS{expected} unmatched descriptor {d:?}"))?;
        let (input, _) = fields.swap_remove(at);
        let kind = match input {
            Input::Constants => DescKind::StorageBuffer,
            Input::Sampled(_) => DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            Input::Storage(_) => DescKind::StorageImage {
                dim: ImageDim::D2,
                arrayed: false,
                comp: Comp::Float,
            },
            Input::StaticSampler => DescKind::Sampler {
                static_words: Some([0, 16773120, 173015040, 0]),
            },
        };
        ensure!(
            d.set == 0
                && d.binding as usize == index
                && d.detail == BindingDetail::Single
                && d.kind == kind
                && d.writable == matches!(input, Input::Storage(_)),
            "OceanWaveSim CS{expected} {input:?} descriptor mismatch {d:?}"
        );
        inputs.push(input);
    }
    Ok((shader, inputs))
}
