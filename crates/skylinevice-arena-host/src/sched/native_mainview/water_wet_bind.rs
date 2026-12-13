//! Link the 03162A1A..03162B41 wetupdate publications to the mounted
//! compute descriptors. CS2901 reads its sampled views out of table order.
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_native_pass_slots::link_compute_stage;
use crate::startup_reader_draws::Table;
use anyhow::{Context, Result, bail, ensure};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, ResourcePath, Stage};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Input {
    Source,
    Extra,
    Output,
    Constants,
}

// 02996AE0 resolves the class and name hash. The IDs here are local to
// the link and label its keys without consulting the live renderer tables.
fn semantic(class: u8, hash: u32) -> u16 {
    match (class, hash) {
        (0, 0xc537_243e) => 4,  // 0B3D3B40
        (1, 0xb338_67db) => 8,  // 0B3D3B42
        (0, 0x61fb_715e) => 12, // 0B3D3B44
        (3, 0x2dfb_421d) => 16, // 0B3D3B46
        _ => 0,
    }
}

pub(super) fn plan(db: &EffectReadiness, shader: &Lowered) -> Result<Vec<Input>> {
    let id = StageId {
        family: shader.key.family,
        ordinal: shader.key.ordinal,
    };
    ensure!(
        shader.stage == Stage::Compute && id.family == 5 && shader.workgroup == Some([8, 8, 1]),
        "invalid wetupdate compute stage {id:?}"
    );
    let (variation, output_byte) = match id.ordinal {
        2900 => (5, 32),
        2901 => (6, 64),
        _ => bail!("unknown wetupdate compute stage {id:?}"),
    };
    let effect = db.effect("waterTex").context("missing mounted waterTex")?;
    let pass = effect
        .pass(1, variation)
        .context("missing wetupdate variation")?;
    ensure!(
        matches!(pass.stages, PassStages::Compute(selected) if selected == id),
        "waterTex selector 1 variation {variation} does not select {id:?}"
    );
    ensure!(
        shader.push.dwords == 2
            && matches!(shader.push.fields.as_slice(),
        [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
        "unexpected wetupdate push layout {:?}",
        shader.push
    );

    let link = link_compute_stage(db, effect, "waterTex", id, &mut semantic)?;
    ensure!(
        link.misses.is_empty(),
        "unknown wetupdate semantics {:?}",
        link.misses
    );
    let keys = link.keys();
    let expected = if id.ordinal == 2901 { 4 } else { 3 };
    ensure!(
        keys.len() == expected && shader.descriptors.len() == expected,
        "wetupdate {id:?} has {} linked fields and {} descriptors",
        keys.len(),
        shader.descriptors.len()
    );
    let mut fields = Vec::with_capacity(expected);
    for key in keys {
        let user = u16::from(link.user[usize::from(key.stage)]);
        ensure!(
            user == 0,
            "wetupdate {key:?} has unexpected table root USER[{user}]"
        );
        let byte = u32::from(key.dword) * 8;
        let input = match (key.table, key.slot) {
            (Table::B, 1) => Input::Source,
            (Table::D, 2) if byte == output_byte => Input::Output,
            (Table::B, 3) if id.ordinal == 2901 => Input::Extra,
            (Table::F, 4) if byte == output_byte + 32 => Input::Constants,
            _ => bail!("unexpected wetupdate field {key:?}"),
        };
        let path = match input {
            Input::Constants => ResourcePath {
                user_sgpr: user,
                chain: vec![(byte, false)],
                byte: 0,
                dynamic: false,
            },
            Input::Source | Input::Extra => {
                ensure!(
                    byte < output_byte && byte % 32 == 0,
                    "invalid wetupdate sampled field {key:?}"
                );
                ResourcePath::user(user, byte)
            }
            Input::Output => ResourcePath::user(user, byte),
        };
        ensure!(
            !fields
                .iter()
                .any(|(role, source)| *role == input || *source == path),
            "duplicate wetupdate field {input:?} at {path:?}"
        );
        fields.push((input, path));
    }

    let mut inputs = Vec::with_capacity(expected);
    for (index, d) in shader.descriptors.iter().enumerate() {
        let at = fields
            .iter()
            .position(|(_, source)| *source == d.source)
            .with_context(|| format!("unmatched wetupdate descriptor {d:?}"))?;
        let (input, _) = fields.swap_remove(at);
        let kind = match input {
            Input::Constants => DescKind::StorageBuffer,
            Input::Source | Input::Extra => DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            Input::Output => DescKind::StorageImage {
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
                && d.writable == (input == Input::Output),
            "wetupdate {input:?} descriptor mismatch {d:?}"
        );
        inputs.push(input);
    }
    Ok(inputs)
}
