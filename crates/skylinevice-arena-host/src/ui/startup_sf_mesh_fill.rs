//! EmitScaleformMeshCacheIndexedFills, after CPU material, plane and uniform setup.
//! The caller keeps its cache iteration and post-draw counters.
use super::*;
use crate::startup_boundary_ui_constants as constants;

// 08EE825B..828F. The BT instruction uses the low six bits of the mode.
fn colour_index(mode: u32, enabled: bool, base: u32, alternate: bool) -> usize {
    if 0x9cu64 & (1u64 << (mode & 63)) != 0 {
        40
    } else {
        let selection = if enabled { base } else { 0 };
        selection.wrapping_add(if alternate { 20 } else { 0 }) as usize
    }
}

fn range(base: u64, total: u32, start: u32, count: u32) -> Result<u32> {
    ensure!(
        start <= total && count <= total - start,
        "mesh fill indices outside cache entry"
    );
    let first = u32::try_from(base)?
        .checked_add(start)
        .context("mesh fill first index overflow")?;
    first
        .checked_add(count)
        .context("mesh fill index end overflow")?;
    Ok(first)
}

// SAFETY: invoked at 08D063B2 with the live 08D05900 frame. The item and
// associated cache entry remain owned by the emitter through 08D063D1.
pub(super) unsafe fn record_fill(image: usize, frame: usize, interface: usize) -> Result<()> {
    unsafe {
        let hal = interface
            .checked_sub(0x1248)
            .context("invalid mesh fill interface")?;
        ensure!(
            hal != 0
                && rd::<usize>(frame - 0x68) == interface
                && rd::<usize>(hal + HAL_CONTEXT) == 0,
            "mesh fill interface or context changed"
        );
        let entry: usize = rd(frame - 0x98);
        let fill: usize = rd(frame - 0x78);
        ensure!(entry != 0 && fill != 0, "missing mesh fill or cache entry");
        let base: u64 = rd(frame - 0x100);
        ensure!(
            base == rd::<u64>(entry + ENTRY_INDEX_OFFSET) >> 1,
            "mesh fill index allocation changed"
        );
        let count = rd::<u32>(fill + 0x1c);
        let first = range(base, rd(entry + ENTRY_INDEX_COUNT), rd(fill + 0x18), count)?;
        let ranges = constants::collect(interface)?;
        let declaration = constants::apply_cpu_stores(interface)?;
        STATE.with_borrow_mut(|state| {
            let shadow = state.shadows.entry(hal).or_default();
            if declaration != 0 {
                shadow.declaration = declaration;
            }
            for (stage, span) in [(0, ranges.a), (1, ranges.b)] {
                if let Some(span) = span {
                    shadow
                        .constants
                        .insert((stage, span.slot_word >> 2), Arc::new(span.bytes.to_vec()));
                }
            }
        });
        if count == 0 {
            return Ok(());
        }
        let mut material = super::super::child_material::unbatched_material(image, hal, frame)?;
        let parent = super::super::child_material::draw_parent(image, frame)?;
        let enabled: u8 = rd(hal + 0x212);
        if enabled != material.blend_enabled {
            let index = colour_index(
                rd(hal + 0x1f8),
                enabled != 0,
                rd(hal + 0x20c),
                rd::<u8>(hal + 0x210) != 0,
            );
            ensure!(index <= 40, "mesh fill colour outside HAL table");
            let colour: u16 = rd(hal + 0x9f02 + 2 * index);
            child_begin::with_begun(image, hal, parent, |state, slot| {
                state.colour = colour;
                material.state.colour = colour;
                material.blend_enabled = enabled;
                *slot = Some(material);
                Ok(())
            })?;
        }
        let format: usize = rd(fill + 8);
        ensure!(format != 0, "missing mesh fill format");
        let stride: u32 = rd(format);
        let offset: u64 = rd(fill + 0x20);
        ensure!(
            stride != 0
                && offset
                    .checked_add(u64::from(stride))
                    .is_some_and(|end| end <= rd::<u64>(entry + 0x78)),
            "mesh fill vertex outside cache entry"
        );
        let page = |field| -> Result<usize> {
            let p = rd::<usize>(entry + field);
            ensure!(p != 0, "missing mesh cache page");
            let record = rd::<usize>(p + PAGE_RECORD);
            ensure!(record != 0, "missing mesh page record");
            Ok(record)
        };
        let streams = Streams {
            draw_rbp: frame,
            batch: fill,
            entry,
            vertex_record: page(ENTRY_VERTEX_PAGE)?,
            index_record: page(ENTRY_INDEX_PAGE)?,
            vertex_offset: rd::<u64>(entry + ENTRY_VERTEX_OFFSET)
                .checked_add(offset)
                .context("mesh fill vertex offset overflow")?,
            stride,
        };
        submit_indexed(image, hal, streams, count, first, material, parent, true)?;
        sv_core::startup_guard_log::observe_once("Scaleform mesh fill recorded", 0x08d063cc, || {
            format!("08D063CC indexed mesh fill recorded entry={entry:#x} count={count} first={first} stride={stride}")
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blend_selects_mask_or_bank() {
        assert_eq!(colour_index(2, false, 3, false), 40);
        assert_eq!(colour_index(71, true, 3, true), 40);
        assert_eq!(colour_index(0, true, 3, true), 23);
        assert_eq!(colour_index(0, false, 3, true), 20);
        assert_eq!(colour_index(0, true, 3, false), 3);
    }

    #[test]
    fn indexed_subranges_are_relative_to_the_cache_entry() -> Result<()> {
        assert_eq!(range(512, 16, 5, 11)?, 517);
        assert_eq!(range(512, 16, 16, 0)?, 528);
        assert!(range(512, 16, 6, 11).is_err());
        assert!(range(512, 16, u32::MAX, 2).is_err());
        assert!(range(u32::MAX.into(), 16, 0, 3).is_err());
        Ok(())
    }
}
