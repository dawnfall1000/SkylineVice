//! 000BA560 geometry read bindings. This table describes the engine's inputs.
//! The recording-time model_geometry_row and model_extra paths in geometry_views
//! retain ownership of their native snapshots and leases.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};
use sv_prim::startup_ctx_inline_buffer::InlineBuffer;

const PHASE: u32 = 0x0E3D_1BE0;
const IDS: u32 = 0x0BF8_F610;
const OWNERS: u32 = 0x0BF8_F480;
const KEYS: u32 = 0x09E1_F150;
const STRIDES: u32 = 0x09E1_F1B0;
const CAPACITIES: u32 = 0x0E79_9608;

fn capacity(mem: &dyn TitleMemory, key: u32) -> Result<u32> {
    let table = mem.global_ptr(CAPACITIES)?;
    if table == 0 {
        return Ok(1);
    }
    ensure!(table.checked_add(0x14).is_some(), "geometry capacity table overflow");
    let buckets = mem.u32_at(table + 0x10)?;
    if buckets == 0 {
        return Ok(1);
    }
    let heads = mem.u64_at(table + 8)? as usize;
    if heads == 0 {
        return Ok(1);
    }
    let index = (key % buckets) as usize;
    ensure!(heads.checked_add(8 * (index + 1)).is_some(), "geometry bucket overflow");
    let mut node = mem.u64_at(heads + 8 * index)? as usize;
    let mut visited = std::collections::HashSet::new();
    while node != 0 {
        ensure!(node.checked_add(16).is_some(), "geometry capacity node overflow");
        ensure!(visited.insert(node), "cyclic geometry capacity chain for {key:08X}");
        if mem.u32_at(node)? == key {
            let count = mem.u32_at(node + 4)?;
            return Ok(if count == u32::MAX { 1 } else { count });
        }
        node = mem.u64_at(node + 8)? as usize;
    }
    Ok(1)
}

fn bind(tables: &mut BindTables, id: u16, ptr: usize, bytes: u32, stride: u32) -> Result<()> {
    let buffer = InlineBuffer::from_engine(ptr, bytes, stride, 0)?;
    tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::Inline(buffer))?;
    Ok(())
}

pub(super) fn publish(mem: &mut dyn TitleMemory, tables: &mut BindTables, lane: usize) -> Result<()> {
    let phase = mem.global(PHASE) + 4 * lane + 3;
    if mem.u8_at(phase)? & 1 == 0 {
        return Ok(());
    }
    for i in 0..24 {
        let id = mem.u16_at(mem.global(IDS) + 2 * i)?;
        if id == 0 {
            continue;
        }
        let key = mem.u32_at(mem.global(KEYS) + 4 * i)?;
        let count = capacity(mem, key)?;
        let stride = u32::try_from(mem.u64_at(mem.global(STRIDES) + 8 * i)?)
            .with_context(|| format!("geometry row {i} stride exceeds dword"))?;
        let bytes = count.checked_mul(stride).with_context(|| format!("geometry row {i} byte count overflow"))?;
        let owner = mem.u64_at(mem.global(OWNERS) + 8 * i)? as usize;
        ensure!(owner >= 0x10000 && owner.checked_add(16).is_some(), "invalid geometry row {i} owner {owner:#x}");
        let ptr = mem.u64_at(owner + 8)? as usize;
        bind(tables, id, ptr, bytes, stride)?;
    }
    let extra = mem.u16_at(mem.global(0x0E63_9EB8))?;
    if extra != 0 {
        let ptr = mem.global_ptr(0x0E63_9E18)?;
        let bytes = mem.u32_at(mem.global(0x0E63_9E20))?;
        bind(tables, extra, ptr, bytes, 48)?;
    }
    super::water_geometry_callbacks::publish(mem, tables)?;
    let flags = mem.u8_at(phase)?;
    mem.put_u8(phase, flags & !1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(CAPACITIES), 0x20000)?;
        mem.put_u32(0x20010, 3)?;
        mem.put_u64(0x20008, 0x30000)?;
        mem.put_u64(0x30010, 0x40000)?;
        mem.put_u32(0x40000, 5)?;
        mem.put_u64(0x40008, 0x50000)?;
        mem.put_u32(0x50000, 8)?;
        mem.put_u32(0x50004, 7)?;
        Ok(mem)
    }

    #[test]
    fn capacity_walks_collisions_and_distinguishes_zero_from_missing() -> Result<()> {
        let mut mem = fixture()?;
        assert_eq!(capacity(&mem, 8)?, 7);
        assert_eq!(capacity(&mem, 5)?, 0);
        assert_eq!(capacity(&mem, 11)?, 1);
        assert_eq!(capacity(&mem, 9)?, 1);
        mem.put_u32(0x50004, u32::MAX)?;
        assert_eq!(capacity(&mem, 8)?, 1);
        mem.put_u64(0x50008, 0x40000)?;
        assert!(capacity(&mem, 11).is_err());
        mem.put_u32(0x20010, 0)?;
        assert_eq!(capacity(&mem, 5)?, 1);
        mem.put_u64(mem.g(CAPACITIES), 0)?;
        assert_eq!(capacity(&mem, 5)?, 1);
        Ok(())
    }

    #[test]
    fn selected_lane_publishes_last_row_and_extra_then_runs_callbacks_before_clear() -> Result<()> {
        let mut mem = fixture()?;
        let mut tables = BindTables::new(true);
        let phase = mem.g(PHASE) + 4 * 3;
        mem.put_u32(phase, 0xC312_3456)?;
        mem.put_u32(mem.g(IDS) + 2 * 23, 9)?;
        mem.put_u32(mem.g(KEYS) + 4 * 23, 8)?;
        mem.put_u64(mem.g(STRIDES) + 8 * 23, 76)?;
        mem.put_u64(mem.g(OWNERS) + 8 * 23, 0x60000)?;
        mem.put_u64(0x60008, 0x70000)?;
        mem.put_u32(mem.g(0x0E63_9EB8), 12)?;
        mem.put_u64(mem.g(0x0E63_9E18), 0x80000)?;
        mem.put_u32(mem.g(0x0E63_9E20), 96)?;
        let callback = mem.g(0x0BF8_FA30);
        mem.put_u64(callback, 0xDEAD)?;
        publish(&mut mem, &mut tables, 2)?;
        assert!(matches!(tables.gfx.get(SlotClass::C0, 2), Some(Bound::Null)));
        assert!(publish(&mut mem, &mut tables, 3).is_err());
        assert_eq!(mem.u32_at(phase)?, 0xC312_3456);
        for (slot, ptr, bytes, stride) in [(2, 0x70000, 532, 76), (3, 0x80000, 96, 48)] {
            let Some(Bound::Inline(b)) = tables.gfx.get(SlotClass::C0, slot) else { panic!("missing slot {slot}") };
            assert_eq!((b.ptr, b.bytes, b.stride), (ptr, bytes, stride));
            assert!(matches!(tables.compute.as_ref().unwrap().get(SlotClass::C0, slot), Some(Bound::Null)));
        }
        mem.put_u64(callback, mem.g(0x000B_AEF0) as u64)?;
        mem.put_u32(mem.g(0x0BF7_1BDC), 12)?;
        mem.put_u64(mem.g(0x0BF7_1BE8), 0x90000)?;
        mem.put_u64(mem.g(0x0BF7_1BE0), 56)?;
        publish(&mut mem, &mut tables, 3)?;
        assert_eq!(mem.u32_at(phase)?, 0xC212_3456);
        assert!(matches!(tables.gfx.get(SlotClass::C0, 3), Some(Bound::Inline(b)) if b.ptr == 0x90000));
        Ok(())
    }
}
