//! PS5197/5198 terrain heap references in the 0091F1A0 producer's buffers.
use anyhow::{Context, Result, ensure};
use ash::vk::ImageViewType;
use std::collections::hash_map::{Entry, HashMap};

const CONSTANT_BYTES: usize = 0x174;
const ROW_BYTES: usize = 0x80;
const MAX_INDEX: usize = 0x168;
const FLAT: [usize; 6] = [0x144, 0x14C, 0x140, 0x150, 0x154, 0x15C];
const ROW_FIELDS: [usize; 3] = [0x78, 0x70, 0x74];

/// Append to the material banks, rewriting only private upload copies. The
/// caller must seed flat slot zero with stock T32[0] before material remapping.
/// A zero from an out-of-range tile load must still select that same view.
pub(super) fn append<T>(
    constants: &mut [u8],
    rows: &mut [u8],
    banks: &mut [Vec<T>; 2],
    mut resolve: impl FnMut(u32, ImageViewType) -> Result<T>,
) -> Result<()> {
    ensure!(constants.len() == CONSTANT_BYTES, "terrain constants length {:#x}", constants.len());
    ensure!(!rows.is_empty() && rows.len() % ROW_BYTES == 0, "terrain row bytes {:#x}", rows.len());
    ensure!(!banks[0].is_empty(), "missing flat terrain T32[0] seed");
    let max = u32::from_le_bytes(constants[MAX_INDEX..MAX_INDEX + 4].try_into()?) as usize;
    ensure!(max < 16, "terrain table index {max} exceeds sixteen entries");

    let mut indices = [HashMap::from([(0u32, 0u32)]), HashMap::new()];
    let mut patch = |block: &mut [u8], offset: usize, bank: usize| -> Result<()> {
        let word = &mut block[offset..offset + 4];
        let id = u32::from_le_bytes(word[..].try_into()?);
        let index = match indices[bank].entry(id) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let ty = [ImageViewType::TYPE_2D, ImageViewType::TYPE_2D_ARRAY][bank];
                let index = u32::try_from(banks[bank].len())?;
                let view = resolve(id, ty)
                    .with_context(|| format!("terrain +{offset:#x} T32 {id:#x} {ty:?}"))?;
                banks[bank].push(view);
                *entry.insert(index)
            }
        };
        word.copy_from_slice(&index.to_le_bytes());
        Ok(())
    };

    // USER[4]+10h. Only +164h feeds the array sample (PS5197 29B0..2A80).
    for offset in FLAT {
        patch(constants, offset, 0)?;
    }
    patch(constants, 0x164, 1)?;
    // 203C..205C clamp to the inclusive maximum. The fourth table also
    // branches on zero at 2128, so no nonzero ID may map to flat index 0.
    for base in [0x40, 0x80, 0xC0, 0x100] {
        for i in 0..=max {
            patch(constants, base + 4 * i, 0)?;
        }
    }
    // USER[4]+70h uses the same tile fields as startup_terrain_bank.
    for row in rows.chunks_exact_mut(ROW_BYTES) {
        for offset in ROW_FIELDS {
            patch(row, offset, 0)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(bytes: &mut [u8], offset: usize, word: u32) {
        bytes[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }

    #[test]
    fn appends_after_material_and_only_changes_reachable_words() -> Result<()> {
        let mut constants = [0xAB; CONSTANT_BYTES];
        let mut rows = [0xCD; ROW_BYTES * 2];
        put(&mut constants, MAX_INDEX, 1);
        let mut expected = constants;
        let mut expected_rows = rows;
        for offset in FLAT {
            put(&mut constants, offset, 42);
            put(&mut expected, offset, 2);
        }
        put(&mut constants, 0x164, 42);
        put(&mut expected, 0x164, 1);
        for base in [0x40, 0x80, 0xC0, 0x100] {
            put(&mut constants, base, 0);
            put(&mut expected, base, 0);
            put(&mut constants, base + 4, 79);
            put(&mut expected, base + 4, 3);
        }
        for (i, offset) in [0x78, 0x70, 0x74].into_iter().enumerate() {
            put(&mut rows, offset, [79, 0, 42][i]);
            put(&mut expected_rows, offset, [3, 0, 2][i]);
            put(&mut rows, ROW_BYTES + offset, 55);
            put(&mut expected_rows, ROW_BYTES + offset, 4);
        }
        let mut banks = [vec![0, 88], vec![99]];
        let mut calls = Vec::new();
        append(&mut constants, &mut rows, &mut banks, |id, ty| {
            calls.push((id, ty));
            Ok(id)
        })?;
        assert_eq!(calls, [
            (42, ImageViewType::TYPE_2D), (42, ImageViewType::TYPE_2D_ARRAY),
            (79, ImageViewType::TYPE_2D), (55, ImageViewType::TYPE_2D),
        ]);
        assert_eq!(banks, [vec![0, 88, 42, 79, 55], vec![99, 42]]);
        assert_eq!(constants, expected);
        assert_eq!(rows, expected_rows);
        Ok(())
    }

    #[test]
    fn final_optional_entry_stays_nonzero_and_array_zero_is_independent() -> Result<()> {
        let mut constants = [0; CONSTANT_BYTES];
        put(&mut constants, MAX_INDEX, 15);
        put(&mut constants, 0x13C, 72);
        let mut banks = [vec![0], vec![3]];
        append(&mut constants, &mut [0; ROW_BYTES], &mut banks, |id, _| Ok(id))?;
        assert_eq!(banks, [vec![0, 72], vec![3, 0]]);
        let mut expected = [0; CONSTANT_BYTES];
        put(&mut expected, MAX_INDEX, 15);
        put(&mut expected, 0x13C, 1);
        put(&mut expected, 0x164, 1);
        assert_eq!(constants, expected);
        Ok(())
    }

    #[test]
    fn invalid_layout_or_missing_seed_fails_before_resolution() {
        for (size, bytes, max, seed) in [
            (0x173, 128, 0, true), (0x175, 128, 0, true),
            (0x174, 0, 0, true), (0x174, 129, 0, true),
            (0x174, 128, 16, true), (0x174, 128, 0, false),
        ] {
            let mut constants = vec![0; size];
            put(&mut constants, MAX_INDEX, max);
            let mut banks = [vec![0; usize::from(seed)], vec![]];
            assert!(append(&mut constants, &mut vec![0; bytes], &mut banks, |_, _| panic!("invalid input")).is_err());
        }
    }
}
