//! Join the mounted LUT pass to the final publications of 06492830.
//! A binding identifies a source only. The recorder still needs a ready
//! image or a published constant buffer for each of these sources.

use super::{ComputeProgram, LutBake, ResolvedBake};
use crate::startup_reader_draws::{SlotKey, Table};
use anyhow::{Result, bail, ensure};
use ash::vk::DescriptorType;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Source {
    /// Index into ResolvedBake.layers, not the original layer number.
    Layer(usize),
    Target,
    Record,
}

pub(crate) type Binding = (SlotKey, Source);
type Requirement = (SlotKey, DescriptorType, bool);

pub(super) fn bind(
    program: &ComputeProgram,
    bake: &LutBake,
    images: &ResolvedBake,
) -> Result<Vec<Binding>> {
    join(
        program.slots(),
        images.layers.iter().map(|(_, raw, _)| *raw),
        bake.target_slot,
        bake.record_slot,
    )
}

// 064928E5, 06492F86 and 06493233 use raw >> 2 for the context
// index. The low bits choose the dirty bit. Zero skips publication.
// Compare the entire index against the cooked 11-bit slot so an
// out-of-range receiver value cannot wrap to an unrelated owner.
fn matches_slot(raw: u16, key: SlotKey) -> bool {
    raw != 0 && raw >> 2 == key.slot
}

fn source(
    (key, ty, writable): Requirement,
    layers: impl Iterator<Item = u16>,
    target: u16,
    record: u16,
) -> Result<Source> {
    // Linked compute stage in the mounted postfx_lut passes (city4).
    ensure!(key.stage == 1, "unexpected LUT stage");
    match (key.table, ty, writable) {
        (Table::B, DescriptorType::SAMPLED_IMAGE, false) => {
            let mut candidates = layers
                .enumerate()
                .filter(|(_, raw)| matches_slot(*raw, key));
            let Some((index, _)) = candidates.next() else {
                bail!("missing bound layer");
            };
            ensure!(candidates.next().is_none(), "ambiguous bound layers");
            Ok(Source::Layer(index))
        }
        (Table::D, DescriptorType::STORAGE_IMAGE, true) => {
            ensure!(
                matches_slot(target, key),
                "missing target (raw {target:#x})"
            );
            Ok(Source::Target)
        }
        (Table::F, DescriptorType::STORAGE_BUFFER, false) => {
            ensure!(
                matches_slot(record, key),
                "missing record (raw {record:#x})"
            );
            Ok(Source::Record)
        }
        _ => bail!("unsupported LUT descriptor {ty:?} writable={writable}"),
    }
}

fn join(
    required: impl IntoIterator<Item = Requirement>,
    layers: impl Iterator<Item = u16> + Clone,
    target: u16,
    record: u16,
) -> Result<Vec<Binding>> {
    let mut bindings = Vec::new();
    let mut errors = Vec::new();
    for requirement in required {
        let key = requirement.0;
        match source(requirement, layers.clone(), target, record) {
            Ok(owner) => bindings.push((key, owner)),
            Err(error) => errors.push(format!("{key:?} {error}")),
        }
    }
    if !bindings.iter().any(|(_, owner)| *owner == Source::Target) {
        errors.push("no writable LUT target".into());
    }
    ensure!(errors.is_empty(), "{}", errors.join("; "));
    Ok(bindings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(table: Table, slot: u16, dword: u16) -> SlotKey {
        SlotKey {
            stage: 1,
            table,
            slot,
            dword,
        }
    }

    #[test]
    fn reflected_order_and_dwords_survive_the_layer_join() -> Result<()> {
        let target = key(Table::D, 350, 48);
        let record = key(Table::F, 134, 52);
        let base = key(Table::B, 854, 4);
        let first = key(Table::B, 846, 0);
        let alias = key(Table::B, 846, 12);
        let required = [
            (first, DescriptorType::SAMPLED_IMAGE, false),
            (base, DescriptorType::SAMPLED_IMAGE, false),
            (alias, DescriptorType::SAMPLED_IMAGE, false),
            (target, DescriptorType::STORAGE_IMAGE, true),
            (record, DescriptorType::STORAGE_BUFFER, false),
        ];
        // The last bind to the base slot has already replaced layer 15.
        let layers = [846 << 2 | 3, 847 << 2, 854 << 2 | 1];
        let bindings = join(required, layers.into_iter(), 350 << 2, 134 << 2 | 2)?;
        assert_eq!(
            bindings,
            [
                (first, Source::Layer(0)),
                (base, Source::Layer(2)),
                (alias, Source::Layer(0)),
                (target, Source::Target),
                (record, Source::Record),
            ]
        );
        Ok(())
    }

    #[test]
    fn identity_uses_only_the_required_target_and_record() -> Result<()> {
        let target = key(Table::D, 9, 0);
        let record = key(Table::F, 9, 4);
        let required = [
            (target, DescriptorType::STORAGE_IMAGE, true),
            (record, DescriptorType::STORAGE_BUFFER, false),
        ];
        let bindings = join(required, [36].into_iter(), 37, 38)?;
        assert_eq!(
            bindings,
            [(target, Source::Target), (record, Source::Record)]
        );
        Ok(())
    }

    #[test]
    fn mismatches_are_reported_together_without_a_partial_plan() {
        let required = [
            (key(Table::B, 0, 0), DescriptorType::SAMPLED_IMAGE, false),
            (key(Table::B, 1, 4), DescriptorType::SAMPLED_IMAGE, false),
            (key(Table::D, 2, 8), DescriptorType::STORAGE_IMAGE, true),
            (key(Table::F, 3, 12), DescriptorType::STORAGE_BUFFER, false),
        ];
        let error = join(required, [0, 4, 5].into_iter(), 0x2008, 0)
            .unwrap_err()
            .to_string();
        for reason in [
            "missing bound layer",
            "ambiguous bound layers",
            "missing target",
            "missing record",
        ] {
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn incompatible_stage_table_and_access_cannot_reuse_a_slot() {
        let sample = key(Table::B, 7, 0);
        for bad in [
            (
                SlotKey { stage: 0, ..sample },
                DescriptorType::SAMPLED_IMAGE,
                false,
            ),
            (key(Table::A, 7, 0), DescriptorType::SAMPLED_IMAGE, false),
            (sample, DescriptorType::STORAGE_IMAGE, false),
            (sample, DescriptorType::SAMPLED_IMAGE, true),
            (key(Table::D, 7, 0), DescriptorType::STORAGE_IMAGE, false),
            (key(Table::F, 7, 0), DescriptorType::STORAGE_BUFFER, true),
        ] {
            assert!(source(bad, [28].into_iter(), 28, 28).is_err());
        }
        assert!(join([], [28].into_iter(), 28, 28).is_err());
    }
}
