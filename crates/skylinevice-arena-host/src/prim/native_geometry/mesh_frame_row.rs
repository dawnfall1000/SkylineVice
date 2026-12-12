//! Class 3 A6D779F9. The bit 5 arms at 0654A126 and 0654BA4C select
//! the same CPU row for table F. PS5996 reads it through USER[4]+60h.
use crate::native_geometry::title_mem::{LaneSlot, TitleMemory, tls};
use crate::startup_reader_draws as draws;
use anyhow::{Result, ensure};

const SEMANTIC: u32 = 0x0C03_6B24;
const ROWS: u32 = 0x0C03_5430;
const ROW_BYTES: usize = 0x290;

/// For an empty read-only slot. The draw builder copies the selected bytes
/// into its frame upload before the title thread resumes.
pub(super) fn resolve(
    mem: &dyn TitleMemory,
    tls_base: usize,
    key: draws::SlotKey,
) -> Result<Option<draws::SlotView>> {
    if key.table != draws::Table::F {
        return Ok(None);
    }
    let id = mem.u16_at(mem.global(SEMANTIC))?;
    if id == 0 || id >> 2 != key.slot {
        return Ok(None);
    }

    ensure!(
        tls_base >= tls::STACK,
        "missing TLS for frame semantic A6D779F9"
    );
    let index = LaneSlot::read(mem, tls_base)?.slot();
    ensure!(index < 5, "A6D779F9 row {index} exceeds the five CPU rows");
    let ptr = mem.global(ROWS) + index * ROW_BYTES;
    sv_core::startup_guard_log::observe_once(
        "mesh frame row A6D779F9",
        (u64::from(id) << 8) | index as u64,
        || format!("row={index} slot=F{} id={id:#x} source={ptr:#x}", key.slot),
    );
    Ok(Some(draws::SlotView::Cpu {
        ptr,
        len: ROW_BYTES,
    }))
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
        mem.write(mem.g(SEMANTIC), &(23u16 << 2).to_le_bytes())?;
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
        mem.write(mem.g(SEMANTIC), &(KEY.slot << 2).to_le_bytes())?;
        assert!(resolve(&mem, 0, KEY).is_err());
        mem.put_u8(BASE - tls::STACK, 1)?;
        for lane in [4, 255] {
            mem.put_u8(BASE - tls::LANE, lane)?;
            assert!(resolve(&mem, BASE, KEY).is_err());
        }
        Ok(())
    }
}
