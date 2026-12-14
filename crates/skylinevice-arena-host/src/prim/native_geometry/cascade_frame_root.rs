//! Shadow components and wind casters share the model's first rotating root.
use crate::native_geometry::{depth_lists, mesh_route, title_mem::TitleMemory};
use crate::startup_reader_draws::{BufferSlice, SlotKey, Table};
use anyhow::Result;

fn matches_first(mem: &dyn TitleMemory, key: SlotKey) -> Result<bool> {
    Ok(key.table == Table::A && mesh_route::first_frame_slot(mem, true, false)? == Some(key.slot))
}

pub(super) fn resolve(mem: &dyn TitleMemory, key: SlotKey) -> Result<Option<BufferSlice>> {
    if !matches_first(mem, key)? {
        return Ok(None);
    }
    // The calling worker selects the current child. Retain its lease for this draw.
    depth_lists::acquire_first_root(mem).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn cascade_only_claims_the_live_first_root_in_table_a() -> Result<()> {
        let mut mem = FakeMemory::default();
        let key = SlotKey {
            stage: 0,
            table: Table::A,
            slot: 146,
            dword: 6,
        };
        assert!(resolve(&mem, SlotKey { table: Table::B, ..key })?.is_none());
        let cell = mem.global(0x0C03_6A94);
        mem.write(cell, &0u16.to_le_bytes())?;
        assert!(resolve(&mem, key)?.is_none());
        mem.write(cell, &0x024bu16.to_le_bytes())?;
        assert!(matches_first(&mem, key)?);
        assert!(resolve(&mem, SlotKey { table: Table::B, ..key })?.is_none());
        mem.write(cell, &0x024cu16.to_le_bytes())?;
        assert!(resolve(&mem, key)?.is_none());
        assert!(matches_first(&mem, SlotKey { slot: 147, ..key })?);
        Ok(())
    }
}
