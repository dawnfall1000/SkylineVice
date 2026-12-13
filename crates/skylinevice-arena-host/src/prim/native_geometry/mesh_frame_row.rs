//! CPU frame rows for the mesh draw's read-only table A and F bindings.
use crate::native_geometry::title_mem::{LaneSlot, TitleMemory, tls};
use crate::startup_reader_draws as draws;
use anyhow::{Result, ensure};

// ELF semantic cell, first row and size. Each size is also the row stride.
const A_ROWS: &[(u32, u32, usize)] = &[
    (0x0C03_6A98, 0x0C03_21B0, 0x80),  // E688861E, also used by depth
    (0x0C03_6A9A, 0x0C03_2430, 0x44),  // 065494C6, 06549543/48 and 0654AE02
    (0x0C03_6A9C, 0x0C03_2590, 0x154), // 065495F2, 0654966D/72 and 0654AF2C
    (0x0C03_6A9E, 0x0C03_6140, 0x120), // 314B8C17 projection, 00136D07/15/27
    (0x0C03_6A96, 0x0C03_2C40, 0x7FC), // 0048742C, also used by depth
];
// Bit 5 at 0654A126 and 0654BA4C. PS5996 reads A6D779F9 via USER[4]+60h.
const F_ROWS: &[(u32, u32, usize)] = &[(0x0C03_6B24, 0x0C03_5430, 0x290)];

/// For an empty read-only slot. The draw builder copies the selected bytes
/// into its frame upload before the title thread resumes.
pub(in crate::native_geometry) fn resolve(
    mem: &dyn TitleMemory,
    tls_base: usize,
    key: draws::SlotKey,
) -> Result<Option<draws::SlotView>> {
    let rows = match key.table {
        draws::Table::A => A_ROWS,
        draws::Table::F => F_ROWS,
        _ => return Ok(None),
    };
    for &(semantic, source, len) in rows {
        let id = mem.u16_at(mem.global(semantic))?;
        if id == 0 || id >> 2 != key.slot {
            continue;
        }

        ensure!(
            tls_base >= tls::STACK,
            "missing TLS for frame semantic at {semantic:#x}"
        );
        let index = LaneSlot::read(mem, tls_base)?.slot();
        ensure!(
            index < 5,
            "frame semantic at {semantic:#x} row {index} exceeds the five CPU rows"
        );
        let ptr = mem.global(source) + index * len;
        sv_core::startup_guard_log::observe_once(
            if key.table == draws::Table::F {
                "mesh frame row A6D779F9"
            } else {
                "mesh frame row A"
            },
            (u64::from(semantic) << 24) | (u64::from(id) << 8) | index as u64,
            || {
                format!(
                    "row={index} slot={:?}{} id={id:#x} source={ptr:#x} bytes={len:#x}",
                    key.table, key.slot
                )
            },
        );
        return Ok(Some(draws::SlotView::Cpu { ptr, len }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const BASE: usize = 0x20000;
    const KEY: draws::SlotKey = draws::SlotKey {
        stage: 1,
        table: draws::Table::F,
        slot: 75,
        dword: 12,
    };

    #[test]
    fn selects_all_five_rows_by_lane_plus_stack() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0C03_6B24), &((75u16 << 2) | 3).to_le_bytes())?;
        for (index, (lane, stack)) in [(0, 0), (1, 0), (0, 2), (2, 1), (1, 3)]
            .into_iter()
            .enumerate()
        {
            mem.put_u8(BASE - tls::LANE, lane)?;
            mem.put_u8(BASE - tls::STACK, stack)?;
            let before = mem.bytes.clone();
            let Some(draws::SlotView::Cpu { ptr, len }) = resolve(&mem, BASE, KEY)? else {
                panic!("expected CPU row {index}");
            };
            assert_eq!(ptr, mem.g(0x0C03_5430) + index * 0x290);
            assert_eq!(len, 0x290);
            assert_eq!(mem.bytes, before);
        }
        Ok(())
    }

    #[test]
    fn follows_the_live_semantic_across_pass_fields() -> Result<()> {
        let mut mem = FakeMemory::default();
        let other = draws::SlotKey {
            stage: 0,
            slot: 23,
            dword: 5,
            ..KEY
        };
        assert!(resolve(&mem, 0, draws::SlotKey { slot: 0, ..KEY })?.is_none());
        mem.write(mem.g(0x0C03_6B24), &(23u16 << 2).to_le_bytes())?;
        assert!(resolve(&mem, 0, KEY)?.is_none());
        let wrong = draws::SlotKey {
            table: draws::Table::A,
            ..other
        };
        assert!(resolve(&mem, 0, wrong)?.is_none());
        assert!(matches!(
            resolve(&mem, BASE, other)?,
            Some(draws::SlotView::Cpu { .. })
        ));
        Ok(())
    }

    #[test]
    fn rejects_missing_tls_and_out_of_range_rows() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0C03_6B24), &(KEY.slot << 2).to_le_bytes())?;
        assert!(resolve(&mem, 0, KEY).is_err());
        mem.put_u8(BASE - tls::STACK, 1)?;
        for lane in [4, 255] {
            mem.put_u8(BASE - tls::LANE, lane)?;
            assert!(resolve(&mem, BASE, KEY).is_err());
        }
        Ok(())
    }

    #[test]
    fn table_a_uses_each_live_row_stride_and_size() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u8(BASE - tls::LANE, 1)?;
        mem.put_u8(BASE - tls::STACK, 2)?;
        for (semantic, slot, source, stride) in [
            (0x0C03_6A98, 283u16, 0x0C03_21B0, 0x80),
            (0x0C03_6A9A, 284, 0x0C03_2430, 0x44),
            (0x0C03_6A9C, 285, 0x0C03_2590, 0x154),
            (0x0C03_6A9E, 286, 0x0C03_6140, 0x120),
            (0x0C03_6A96, 144, 0x0C03_2C40, 0x7FC),
        ] {
            let key = draws::SlotKey {
                table: draws::Table::A,
                slot,
                ..KEY
            };
            mem.write(mem.g(semantic), &((slot << 2) | 2).to_le_bytes())?;
            let Some(draws::SlotView::Cpu { ptr, len }) = resolve(&mem, BASE, key)? else {
                panic!("expected CPU row for A{slot}");
            };
            assert_eq!((ptr, len), (mem.g(source) + 3 * stride, stride));
            mem.write(mem.g(semantic), &(99u16 << 2).to_le_bytes())?;
            assert!(resolve(&mem, BASE, key)?.is_none());
            mem.write(mem.g(semantic), &0u16.to_le_bytes())?;
        }
        Ok(())
    }

    #[test]
    fn job69_projection_uses_live_pass_18_and_19_semantic() -> Result<()> {
        let mut mem = FakeMemory::default();
        let key = draws::SlotKey {
            stage: 1,
            table: draws::Table::A,
            slot: 286,
            dword: 10,
        };
        mem.write(mem.g(0x0C03_6A9E), &0x479u16.to_le_bytes())?;
        mem.put_u8(BASE - tls::LANE, 1)?;
        mem.put_u8(BASE - tls::STACK, 3)?;
        assert!(matches!(resolve(&mem, BASE, key)?,
            Some(draws::SlotView::Cpu { ptr, len: 0x120 }) if ptr == mem.g(0x0C03_6140) + 4 * 0x120));
        Ok(())
    }

    #[test]
    fn same_slot_in_two_tables_uses_independent_semantics() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0C03_6B24), &(KEY.slot << 2).to_le_bytes())?;
        mem.write(mem.g(0x0C03_6A9A), &(KEY.slot << 2).to_le_bytes())?;
        let a = draws::SlotKey {
            table: draws::Table::A,
            ..KEY
        };
        assert!(matches!(resolve(&mem, BASE, a)?,
            Some(draws::SlotView::Cpu {ptr, len: 0x44}) if ptr == mem.g(0x0C03_2430)));
        assert!(matches!(resolve(&mem, BASE, KEY)?,
            Some(draws::SlotView::Cpu {ptr, len: 0x290}) if ptr == mem.g(0x0C03_5430)));
        mem.put_u8(BASE - tls::LANE, 5)?;
        assert!(resolve(&mem, BASE, a).is_err());
        Ok(())
    }
}
