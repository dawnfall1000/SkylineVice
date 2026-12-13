//! 03162EF4..03162FF2 publishes FastMipMaps inputs by semantic. The
//! output level follows the registered name, independent of descriptor order.
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_native_pass_slots::link_compute_stage;
use crate::startup_reader_draws::Table;
use anyhow::{Context, Result, bail, ensure};
use sv_effects::startup_effect_db::name_hash;
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, ResourcePath, Stage};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Input {
    Constants,
    Sampled,
    Output(usize),
    StaticSampler,
}

pub(super) fn plan(db: &EffectReadiness, shader: &Lowered) -> Result<Vec<Input>> {
    let id = StageId {
        family: shader.key.family,
        ordinal: shader.key.ordinal,
    };
    ensure!(
        shader.stage == Stage::Compute
            && id.family == 5
            && (16..=31).contains(&id.ordinal)
            && shader.workgroup == Some([8, 8, 1]),
        "invalid FastMipMaps stage {id:?}"
    );
    ensure!(
        shader.push.dwords == 2
            && matches!(shader.push.fields.as_slice(),
        [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
        "unexpected FastMipMaps push layout {:?}",
        shader.push
    );
    let variation = (id.ordinal - 16) as usize;
    let effect = db.effect("im").context("missing mounted INIT im")?;
    let pass = effect
        .pass(107, variation)
        .context("missing FastMipMaps variation")?;
    ensure!(
        pass.ordinal == 123 + variation
            && matches!(pass.stages, PassStages::Compute(selected) if selected == id),
        "im selector 107 variation {variation} does not select {id:?}"
    );

    // 064D76EF..064D7861. Encode distinct local slots in the side-table
    // link so that each returned key identifies its exact class and hash.
    let levels = 1 + variation % 4;
    let suffix = ["R", "RG", "RGB", "RGBA"][variation / 4];
    let outputs: Vec<_> = (1..=levels)
        .map(|level| name_hash(format!("FastMip{level}OutputTexture{suffix}").as_bytes()))
        .collect();
    let link = link_compute_stage(db, effect, "im", id, &mut |class, hash| {
        match (class, hash) {
            (3, 0x7e6f_e9b6) => 4, // 0BF1A54A
            (0, 0x84e0_8dbc) => 8, // 0BF1A572
            (1, _) => outputs
                .iter()
                .position(|&h| h == hash)
                .map_or(0, |j| (3 + j as u16) << 2),
            _ => 0,
        }
    })?;
    ensure!(
        link.misses.is_empty(),
        "FastMipMaps CS{} unresolved semantics {:?}",
        id.ordinal,
        link.misses
    );
    let keys = link.keys();
    ensure!(
        keys.len() == levels + 2 && shader.descriptors.len() == levels + 3,
        "FastMipMaps CS{} has {} linked fields and {} descriptors",
        id.ordinal,
        keys.len(),
        shader.descriptors.len()
    );
    let constants_byte = (levels as u32 + 1) * 32;
    let mut fields = Vec::with_capacity(keys.len() + 1);
    for key in keys {
        let user = u16::from(link.user[usize::from(key.stage)]);
        ensure!(
            user == 0,
            "FastMipMaps {key:?} has unexpected root USER[{user}]"
        );
        let byte = u32::from(key.dword) * 8;
        let (input, path) = match (key.table, key.slot) {
            (Table::F, 1) if byte == constants_byte => (
                Input::Constants,
                ResourcePath {
                    user_sgpr: user,
                    chain: vec![(byte, false)],
                    byte: 0,
                    dynamic: false,
                },
            ),
            (Table::B, 2) if byte == 0 => (Input::Sampled, ResourcePath::user(user, byte)),
            (Table::D, slot)
                if slot >= 3
                    && usize::from(slot - 3) < levels
                    && byte != 0
                    && byte < constants_byte
                    && byte % 32 == 0 =>
            {
                (
                    Input::Output(usize::from(slot - 3)),
                    ResourcePath::user(user, byte),
                )
            }
            _ => bail!("unexpected FastMipMaps field {key:?}"),
        };
        ensure!(
            !fields
                .iter()
                .any(|(role, source)| *role == input || *source == path),
            "duplicate FastMipMaps field {input:?} at {path:?}"
        );
        fields.push((input, path));
    }
    // All sixteen programs assemble the same immutable sampler in registers.
    fields.push((
        Input::StaticSampler,
        ResourcePath {
            user_sgpr: u16::MAX,
            chain: vec![(u32::MAX, false)],
            byte: 0,
            dynamic: false,
        },
    ));

    let mut bindings = std::collections::BTreeSet::new();
    let mut inputs = Vec::with_capacity(fields.len());
    for descriptor in &shader.descriptors {
        let at = fields
            .iter()
            .position(|(_, source)| *source == descriptor.source)
            .with_context(|| format!("unmatched FastMipMaps descriptor {descriptor:?}"))?;
        let (input, _) = fields.swap_remove(at);
        let kind = match input {
            Input::Constants => DescKind::StorageBuffer,
            Input::Sampled => DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            Input::Output(_) => DescKind::StorageImage {
                dim: ImageDim::D2,
                arrayed: false,
                comp: Comp::Float,
            },
            Input::StaticSampler => DescKind::Sampler {
                static_words: Some([146, 16773120, 105906176, 0]),
            },
        };
        ensure!(
            descriptor.set == 0
                && bindings.insert(descriptor.binding)
                && descriptor.detail == BindingDetail::Single
                && descriptor.kind == kind
                && descriptor.writable == matches!(input, Input::Output(_)),
            "FastMipMaps {input:?} descriptor mismatch {descriptor:?}"
        );
        inputs.push(input);
    }
    Ok(inputs)
}
