//! WaterSimMgrFx selector 0 (041CD0C9..041CD106). The interpolation and
//! clear calls at 0249D068 and 0249CE63 use different USER table roots.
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

const EFFECT: &str = "WaterSimMgr";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Input {
    Constants,
    First,
    Second,
    Primary,
    Extra,
}

// Local IDs represent the engine's publications at 0249CF9E..0249D02D.
// 041CD257 and 041CD40A construct the two keyframe names.
fn semantic(class: u8, hash: u32) -> u16 {
    match (class, hash) {
        (3, 0x44da_fc0a) => 4, // 0B3BDCC4
        (0, h) if h == name_hash(b"DeepOcean_Variation0_KeyFrame0_Sim0") => 8, // 0B3BDC94
        (0, h) if h == name_hash(b"DeepOcean_Variation0_KeyFrame1_Sim0") => 12, // 0B3BDC9A
        (1, 0x735b_4e5e) => 16, // 0B3BDC80
        (1, 0x7e19_872d) => 20, // 0B3BDC84
        _ => 0,
    }
}

pub(super) fn lower(
    db: &EffectReadiness,
    interpolate: bool,
    enabled: EnabledShaderFeatures,
) -> Result<(Lowered, Vec<Input>)> {
    let effect = db.effect(EFFECT).context("missing mounted WaterSimMgr")?;
    let technique = effect
        .techniques
        .first()
        .context("missing WaterSimMgr selector 0")?;
    let name = &db.catalog().bytes()[technique.name.clone()];
    ensure!(
        technique.ordinal == 0
            && name.eq_ignore_ascii_case(b"WaterSimMgrFx")
            && name_hash(name) == 0x2691_613e,
        "WaterSimMgr selector 0 changed to {:?}",
        String::from_utf8_lossy(name)
    );
    let (variation, expected, group, root, count) = if interpolate {
        (9, 1446, [64, 1, 1], 2, 5)
    } else {
        (10, 1447, [8, 8, 1], 0, 1)
    };
    let pass = effect
        .pass(0, variation)
        .with_context(|| format!("missing WaterSimMgrFx variation {variation}"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("WaterSimMgrFx variation {variation} is not compute");
    };
    ensure!(
        pass.ordinal == variation && (id.family, id.ordinal) == (5, expected),
        "WaterSimMgrFx variation {variation} selected pass {} stage {id:?}",
        pass.ordinal
    );
    let stage = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    ensure!(
        stage.compute.as_ref().is_some_and(|c| c.workgroup == group),
        "WaterSimMgrFx CS{expected} workgroup changed"
    );
    let shader = lower_stage_with_reflection(
        &stage,
        &Options::default(),
        &ReflectOptions::default(),
        enabled,
    )
    .with_context(|| format!("lower WaterSimMgrFx CS{expected}"))?;
    ensure!(
        shader.stage == Stage::Compute
            && shader.workgroup == Some(group)
            && (shader.key.family, shader.key.ordinal) == (id.family, id.ordinal),
        "WaterSimMgrFx CS{expected} lowered stage or workgroup changed"
    );
    let words = if interpolate { 4 } else { 2 };
    ensure!(
        shader.push.dwords == words
            && matches!(shader.push.fields.as_slice(),
            [field] if field.name == "user" && field.at == 0 && field.dwords == words),
        "WaterSimMgrFx CS{expected} unexpected push layout {:?}",
        shader.push
    );

    // CS1446 shares a larger side table with other simulation passes.
    // Assign distinct local keys to every declaration, including those
    // outside this entry point. Match live fields by full reflected path.
    let mut ids = std::collections::BTreeMap::new();
    let link = link_compute_stage(db, effect, EFFECT, id, &mut |class, hash| {
        let known = semantic(class, hash);
        if known != 0 {
            return known;
        }
        let next = ids.len() + 6;
        *ids.entry((class, hash)).or_insert_with(|| {
            u16::try_from(next)
                .ok()
                .and_then(|n| n.checked_mul(4))
                .unwrap_or(0)
        })
    })?;
    ensure!(
        link.misses.is_empty() && shader.descriptors.len() == count,
        "WaterSimMgrFx CS{expected} invalid link {:?}, descriptors {}",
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
        ensure!(
            user == root,
            "WaterSimMgrFx CS{expected} {key:?} uses USER[{user}]"
        );
        let input = match (interpolate, key.table, key.slot, byte) {
            (true, Table::F, 1, 128) => Input::Constants,
            (true, Table::B, 2, 0 | 32) => Input::First,
            (true, Table::B, 3, 0 | 32) => Input::Second,
            (true, Table::D, 4, 64 | 96) => Input::Primary,
            (true, Table::D, 5, 64 | 96) | (false, Table::D, 5, 0) => Input::Extra,
            _ => bail!(
                "WaterSimMgrFx CS{expected} unexpected semantic {key:?} declarations={ids:x?}"
            ),
        };
        ensure!(
            !fields
                .iter()
                .any(|(role, source)| *role == input || *source == path),
            "WaterSimMgrFx CS{expected} duplicate field {input:?} at {path:?}"
        );
        fields.push((input, path));
    }
    let mut inputs = Vec::with_capacity(count);
    for (index, d) in shader.descriptors.iter().enumerate() {
        let at = fields
            .iter()
            .position(|(_, source)| *source == d.source)
            .with_context(|| format!("WaterSimMgrFx CS{expected} unmatched descriptor {d:?}"))?;
        let (input, _) = fields.swap_remove(at);
        let kind = match input {
            Input::Constants => DescKind::StorageBuffer,
            Input::First | Input::Second => DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            Input::Primary | Input::Extra => DescKind::StorageImage {
                dim: ImageDim::D2,
                arrayed: false,
                comp: Comp::Float,
            },
        };
        ensure!(
            d.set == 0
                && d.binding as usize == index
                && d.detail == BindingDetail::Single
                && d.kind == kind
                && d.writable == matches!(input, Input::Primary | Input::Extra),
            "WaterSimMgrFx CS{expected} {input:?} descriptor mismatch {d:?}"
        );
        inputs.push(input);
    }
    Ok((shader, inputs))
}
