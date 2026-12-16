//! 02349720..02349935, called at 02349709 and 02349ED2.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const DEFAULT: u32 = 0x0E76_9EF0;
const ENABLE: u32 = 0x0BF5_F4DC;
const MODE: u32 = 0x0BF5_F4DE;

fn field(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing row 22 texture link at +{offset:#x}");
    let address = base.checked_add(offset).context("row 22 texture address overflow")?;
    address.checked_add(7).context("row 22 texture pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

fn indexed(mem: &dyn TitleMemory, va: u32, index: i64, stride: i64) -> Result<usize> {
    let offset = index.checked_mul(stride).context("row 22 index overflow")?;
    mem.global(va).checked_add_signed(isize::try_from(offset)?).context("row 22 bank address")
}

// 0092A310 accepts a null texture, whereas the two calls to 00929C60
// already have raw C0 records and must not follow another +28 link.
fn texture(mem: &dyn TitleMemory, ptr: usize) -> Result<usize> {
    if ptr == 0 { Ok(0) } else { field(mem, ptr, 0x28) }
}

/// Ordered C0 writes selected on the calling worker. A missing wrapper skips
/// a write, a zero record clears a slot, and aliased IDs keep their call order.
#[derive(Clone, Debug)]
pub(super) struct Publication(Vec<(u16, usize)>);

fn bind_record(tables: &mut BindTables, id: u16, record: usize) -> Result<()> {
    tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(record))?;
    Ok(())
}

impl Publication {
    pub(super) fn apply(&self, tables: &mut BindTables) -> Result<()> {
        for &(id, record) in &self.0 {
            bind_record(tables, id, record)?;
        }
        Ok(())
    }
}

pub(super) fn snapshot(mem: &dyn TitleMemory, tls: usize) -> Result<Publication> {
    let mut writes = Vec::with_capacity(14);
    select(mem, tls, |id, record| {
        writes.push((id, record));
        Ok(())
    })?;
    Ok(Publication(writes))
}

pub(super) fn bind(mem: &dyn TitleMemory, tls: usize, tables: &mut BindTables) -> Result<()> {
    select(mem, tls, |id, record| bind_record(tables, id, record))
}

fn select(mem: &dyn TitleMemory, tls: usize, mut emit: impl FnMut(u16, usize) -> Result<()>) -> Result<()> {
    let mut publish = |semantic: u32, record: usize| emit(mem.u16_at(mem.global(semantic))?, record);
    let default = mem.global_ptr(DEFAULT)?;
    for semantic in [0x0BF1_B022, 0x0BF1_B024, 0x0BF1_B026] {
        publish(semantic, texture(mem, default)?)?;
    }
    publish(0x0BF1_B028, texture(mem, mem.global_ptr(0x0CD7_1F10)?)?)?;
    let optional = mem.global_ptr(0x0BF6_96C8)?;
    if optional != 0 {
        publish(0x0BF1_B02A, texture(mem, field(mem, optional, 8)?)?)?;
    }

    // 02349789..02349805. The SR index is signed, the TLS selector
    // zero-extends, and the previous bank subtracts a signed dword from 1.
    let raw = if mem.u8_at(mem.global(0x0B3F_3DD4))? == 1
        && mem.u8_at(mem.global(0x0B3F_3E90))? == 1
    {
        let bank = i64::from(mem.u32_at(mem.global(0x0B3F_3E68))? as i32);
        mem.u64_at(indexed(mem, 0x0B3F_45C0, bank, 8)?)? as usize
    } else {
        field(mem, mem.global_ptr(DEFAULT)?, 0x28)?
    };
    publish(0x0BF1_A660, raw)?;
    let worker = mem.u32_at(tls.checked_sub(0x11f4).context("row 22 worker TLS")?)?;
    let current = mem.u32_at(indexed(mem, 0x0B3F_3E60, worker.into(), 4)?)? as i32;
    let previous = indexed(mem, 0x0B3F_4480, 1 - i64::from(current), 8)?;
    let wrapper = mem.u64_at(previous)? as usize;
    publish(0x0BF1_A662, field(mem, field(mem, wrapper, 8)?, 0x28)?)?;

    let bank = mem.u32_at(mem.global(0x0BF6_3D90))?;
    let wrapper = mem.u64_at(indexed(mem, 0x0BF6_3DA0, bank.into(), 8)?)? as usize;
    if wrapper != 0 {
        publish(0x0BF1_A664, texture(mem, field(mem, wrapper, 8)?)?)?;
    }
    let wrapper = mem.global_ptr(0x0BF6_3DB0)?;
    if wrapper != 0 {
        publish(0x0BF1_A668, texture(mem, field(mem, wrapper, 8)?)?)?;
    }

    // 0234984C tests any common bit. 0234987D requires enable == 1,
    // mode bit zero set, and either indexed dword nonzero.
    let selected = mem.global_ptr(0x0BF6_3DB8)?;
    let source = if mem.u8_at(mem.global(MODE))? & mem.u8_at(mem.global(ENABLE))? != 0 {
        field(mem, selected, 8)?
    } else {
        mem.global_ptr(DEFAULT)?
    };
    publish(0x0BF1_A666, texture(mem, source)?)?;
    let active = if mem.u8_at(mem.global(ENABLE))? == 1 && mem.u8_at(mem.global(MODE))? & 1 != 0 {
        let lane = i64::from(mem.u32_at(mem.global(0x0E6B_6FEC))? as i32);
        mem.u32_at(indexed(mem, 0x0BF6_3C78, lane, 4)?)? != 0
            || mem.u32_at(indexed(mem, 0x0BF6_3C80, lane, 4)?)? != 0
    } else {
        false
    };
    let source = if active {
        field(mem, mem.global_ptr(0x0BF6_3DC0)?, 8)?
    } else {
        mem.global_ptr(DEFAULT)?
    };
    publish(0x0BF1_A66C, texture(mem, source)?)?;
    publish(0x0BF1_B020, texture(mem, mem.global_ptr(DEFAULT)?)?)?;
    for (semantic, global) in [(0x0BF1_A66A, 0x0B3F_44D0), (0x0BF1_A66E, 0x0B3D_3740)] {
        publish(semantic, texture(mem, field(mem, mem.global_ptr(global)?, 8)?)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;
    const SEMANTICS: [u32; 14] = [
        0x0BF1_B022, 0x0BF1_B024, 0x0BF1_B026, 0x0BF1_B028, 0x0BF1_B02A,
        0x0BF1_A660, 0x0BF1_A662, 0x0BF1_A664, 0x0BF1_A668, 0x0BF1_A666,
        0x0BF1_A66C, 0x0BF1_B020, 0x0BF1_A66A, 0x0BF1_A66E,
    ];

    fn inputs() -> Result<(FakeMemory, BindTables)> {
        let mut mem = FakeMemory::default();
        let mut tables = BindTables::new(true);
        for (i, va) in SEMANTICS.into_iter().enumerate() {
            let id = (i as u16 + 1) << 2;
            mem.write(mem.g(va), &id.to_le_bytes())?;
            tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(99))?;
        }
        mem.put_u64(mem.g(DEFAULT), 0x20000)?;
        mem.put_u64(0x20028, 1)?;
        mem.put_u64(mem.g(0x0CD7_1F10), 0x30000)?;
        mem.put_u64(0x30028, 2)?;
        for (i, va) in [
            0x0B3F_4488, 0x0B3F_4480, 0x0B3F_44D0, 0x0B3D_3740,
            0x0BF6_3DB8, 0x0BF6_3DC0, 0x0BF6_3DA8,
        ].into_iter().enumerate() {
            let wrapper = 0x40000 + i * 0x100;
            mem.put_u64(mem.g(va), wrapper as u64)?;
            mem.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            mem.put_u64(wrapper + 0x68, i as u64 + 3)?;
        }
        Ok((mem, tables))
    }

    fn both(tables: &BindTables, expected: [usize; 14]) {
        for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
            let actual: [usize; 14] =
                std::array::from_fn(|i| domain.get(SlotClass::C0, i + 1).unwrap().word());
            assert_eq!(expected, actual);
        }
    }

    #[test]
    fn snapshot_preserves_absent_slots_and_present_nulls_after_worker_exit() -> Result<()> {
        let (mut mem, mut immediate) = inputs()?;
        let mut deferred = immediate.clone();
        mem.put_u64(mem.g(0x0BF6_3DB0), 0x50000)?;
        let publication = snapshot(&mem, TLS)?;
        bind(&mem, TLS, &mut immediate)?;
        drop(mem);
        publication.apply(&mut deferred)?;
        let expected = [1, 1, 1, 2, 99, 1, 3, 99, 0, 1, 1, 1, 5, 6];
        both(&immediate, expected);
        both(&deferred, expected);
        Ok(())
    }

    #[test]
    fn snapshot_captures_duplicate_ids_and_zero_ids_in_order() -> Result<()> {
        let (mut mem, mut immediate) = inputs()?;
        let mut deferred = immediate.clone();
        for semantic in SEMANTICS {
            mem.write(mem.g(semantic), &4u16.to_le_bytes())?;
        }
        mem.write(mem.g(SEMANTICS[3]), &0u16.to_le_bytes())?;
        mem.put_u64(mem.g(0x0BF6_96C8), 0x50000)?;
        let publication = snapshot(&mem, TLS)?;
        assert_eq!(&publication.0[..5], &[(4, 1), (4, 1), (4, 1), (0, 2), (4, 0)]);
        bind(&mem, TLS, &mut immediate)?;
        publication.apply(&mut deferred)?;
        let mut expected = [99; 14];
        expected[0] = 6;
        both(&immediate, expected);
        both(&deferred, expected);
        Ok(())
    }

    #[test]
    fn immediate_bind_keeps_writes_before_a_late_selection_error() -> Result<()> {
        let (mem, mut tables) = inputs()?;
        assert!(bind(&mem, 0, &mut tables).is_err());
        both(&tables, [1, 1, 1, 2, 99, 1, 99, 99, 99, 99, 99, 99, 99, 99]);
        assert!(snapshot(&mem, 0).is_err());
        Ok(())
    }

    #[test]
    fn default_records_preserve_absent_wrappers_and_clear_present_nulls() -> Result<()> {
        let (mut mem, mut tables) = inputs()?;
        mem.put_u64(mem.g(0x0BF6_3DB0), 0x50000)?;
        bind(&mem, TLS, &mut tables)?;
        both(&tables, [1, 1, 1, 2, 99, 1, 3, 99, 0, 1, 1, 1, 5, 6]);
        Ok(())
    }

    #[test]
    fn aliased_semantics_publish_in_call_order() -> Result<()> {
        let (mut mem, mut tables) = inputs()?;
        for semantic in SEMANTICS {
            mem.write(mem.g(semantic), &4u16.to_le_bytes())?;
        }
        bind(&mem, TLS, &mut tables)?;
        for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
            assert_eq!(domain.get(SlotClass::C0, 1).unwrap().word(), 6);
        }
        Ok(())
    }

    #[test]
    fn selected_records_use_previous_worker_bank_and_separate_water_tests() -> Result<()> {
        let (mut mem, mut tables) = inputs()?;
        mem.put_u64(mem.g(0x0BF6_96C8), 0x50000)?;
        mem.put_u8(mem.g(0x0B3F_3DD4), 1)?;
        mem.put_u8(mem.g(0x0B3F_3E90), 1)?;
        mem.put_u32(mem.g(0x0B3F_3E68), u32::MAX)?;
        mem.put_u64(mem.g(0x0B3F_45B8), 10)?;
        mem.put_u32(TLS - 0x11f4, 1)?;
        mem.put_u32(mem.g(0x0B3F_3E64), 1)?;
        mem.put_u32(mem.g(0x0BF6_3D90), 1)?;
        mem.put_u8(mem.g(ENABLE), 1)?;
        mem.put_u8(mem.g(MODE), 3)?;
        mem.put_u32(mem.g(0x0E6B_6FEC), 1)?;
        mem.put_u32(mem.g(0x0BF6_3C84), 0x100)?;
        bind(&mem, TLS, &mut tables)?;
        both(&tables, [1, 1, 1, 2, 0, 10, 4, 9, 99, 7, 8, 1, 5, 6]);
        mem.put_u8(mem.g(ENABLE), 2)?;
        bind(&mem, TLS, &mut tables)?;
        both(&tables, [1, 1, 1, 2, 0, 10, 4, 9, 99, 7, 1, 1, 5, 6]);
        Ok(())
    }
}
