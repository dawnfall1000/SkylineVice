//! BilateralGrid CS57. Return slots in producer order even when shader
//! reflection visits the constants and exposure buffer between image loads.
use super::compute::{ComputeProgram, ComputeSelection, select_compute_pass};
use crate::{
    startup_native_pass_slots::{engine_semantic_id, semantic_class},
    startup_output::startup_bilateral_grid::BilateralGrid,
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, ensure};
use ash::vk::DescriptorType as Ty;
use std::sync::Arc;

// Stage, table, byte offset, semantic and Vulkan descriptor type.
const SLOTS: [(u8, Table, u16, u32, Ty); 6] = [
    (0, Table::A, 0x40, 0xdaaf_2ac8, Ty::STORAGE_BUFFER),
    (1, Table::B, 0, 0xe867_6fc2, Ty::SAMPLED_IMAGE),
    (1, Table::B, 0x20, 0x978f_d5dd, Ty::SAMPLED_IMAGE),
    (1, Table::B, 0x40, 0x8c7d_cc95, Ty::SAMPLED_IMAGE),
    (1, Table::D, 0x60, 0x65e2_ff90, Ty::STORAGE_IMAGE),
    (1, Table::F, 0x80, 0xcf4e_9150, Ty::STORAGE_BUFFER),
];

fn join(
    required: impl Iterator<Item = (SlotKey, Ty, bool)>,
    ids: [u16; 6],
    values: usize,
    samplers: usize,
    write_only: impl Fn(SlotKey) -> bool,
) -> Result<[SlotKey; 6]> {
    let required: Vec<_> = required.collect();
    let mut errors = Vec::new();
    if required.len() != SLOTS.len() || values != 0 || samplers != 0 {
        errors.push(format!(
            "{} slots, {values} values, {samplers} dynamic samplers",
            required.len()
        ));
    }
    let keys = std::array::from_fn(|i| {
        let (stage, table, byte, hash, ty) = SLOTS[i];
        let key = SlotKey {
            stage,
            table,
            slot: ids[i] >> 2,
            dword: byte / 8,
        };
        let writable = table == Table::D;
        if ids[i] == 0
            || required
                .iter()
                .filter(|r| **r == (key, ty, writable))
                .count()
                != 1
        {
            errors.push(format!(
                "expected {hash:08X} id {:#x} {key:?} {ty:?} writable={writable}",
                ids[i]
            ));
        } else if writable && !write_only(key) {
            errors.push(format!("grid target {key:?} can read prior contents"));
        }
        key
    });
    ensure!(
        errors.is_empty(),
        "BilateralGrid CS57 {errors:?} reflected {required:?}"
    );
    Ok(keys)
}

pub(super) fn prepare(
    image: usize,
    owner: &BilateralGrid,
) -> Result<(Arc<ComputeProgram>, [SlotKey; 6])> {
    let (readiness, technique_ordinal) = owner.selection()?;
    let selection = ComputeSelection {
        effect: "BilateralGrid",
        technique_ordinal,
        technique_hash: Some(0xe243_3728),
        relative_pass: 0,
    };
    let effect = readiness
        .effect(selection.effect)
        .context("missing mounted BilateralGrid")?;
    let selected = select_compute_pass(effect, readiness.catalog().bytes(), &selection)?;
    ensure!(
        (selected.stage.family, selected.stage.ordinal) == (5, 57),
        "unexpected BilateralGrid stage {selected:?}"
    );
    let device = super::live_env::live_device()?;
    let mut semantic = |class, hash| engine_semantic_id(image, class, hash);
    let program = ComputeProgram::prepare(
        &selection,
        readiness,
        image,
        device.as_ref().clone(),
        &mut semantic,
    )?;
    let actual = program.identity();
    ensure!(
        actual.effect == selection.effect
            && actual.technique_ordinal == technique_ordinal
            && actual.technique_hash == selected.technique_hash
            && actual.relative_pass == selection.relative_pass
            && actual.absolute_pass == selected.absolute_pass
            && actual.stage == selected.stage,
        "BilateralGrid program {actual:?} disagrees with {selection:?} {selected:?}"
    );
    let ids = SLOTS.map(|(_, table, _, hash, _)| semantic(semantic_class(table), hash));
    let keys = join(
        program.slots(),
        ids,
        program.value_dwords().len(),
        program.dynamic_samplers().len(),
        |key| program.storage_write_only(key),
    )?;
    Ok((program, keys))
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [u16; 6] = [41, 46, 51, 52, 57, 62];
    fn reflected() -> [(SlotKey, Ty, bool); 6] {
        let key = |stage, table, slot, dword| SlotKey {
            stage,
            table,
            slot,
            dword,
        };
        [
            (key(1, Table::B, 11, 0), Ty::SAMPLED_IMAGE, false),
            (key(1, Table::F, 15, 16), Ty::STORAGE_BUFFER, false),
            (key(1, Table::B, 12, 4), Ty::SAMPLED_IMAGE, false),
            (key(1, Table::B, 13, 8), Ty::SAMPLED_IMAGE, false),
            (key(0, Table::A, 10, 8), Ty::STORAGE_BUFFER, false),
            (key(1, Table::D, 14, 12), Ty::STORAGE_IMAGE, true),
        ]
    }

    #[test]
    fn orders_the_six_sources_by_publication() -> Result<()> {
        let slots = reflected();
        let keys = join(slots.into_iter(), IDS, 0, 0, |k| k == slots[5].0)?;
        assert_eq!(keys, [4, 0, 2, 3, 5, 1].map(|i| slots[i].0));
        Ok(())
    }

    #[test]
    fn refuses_ambiguous_or_incomplete_contracts() {
        let slots = reflected();
        let mut bad = slots;
        bad[0] = bad[2];
        bad[1].0.stage = 0;
        bad[3].0.dword += 1;
        bad[4].1 = Ty::UNIFORM_BUFFER;
        bad[5].2 = false;
        let error = join(bad.into_iter(), IDS, 0, 0, |_| true)
            .unwrap_err()
            .to_string();
        for (_, _, _, hash, _) in SLOTS {
            assert!(error.contains(&format!("{hash:08X}")), "{error}");
        }
        assert!(join(slots.into_iter(), IDS, 0, 0, |_| false).is_err());
        assert!(join(slots.into_iter(), IDS, 0, 1, |_| true).is_err());
        assert!(join(slots.into_iter(), IDS, 1, 0, |_| true).is_err());
        assert!(join(slots.into_iter().chain([slots[0]]), IDS, 0, 0, |_| true).is_err());
        let mut missing = IDS;
        missing[0] = 0;
        let mut zero = slots;
        zero[4].0.slot = 0;
        assert!(join(zero.into_iter(), missing, 0, 0, |_| true).is_err());
    }
}
