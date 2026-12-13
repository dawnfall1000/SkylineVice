//! Row 22 active water, mode 1d. The 0164DB80 prefix publishes the
//! graphics records before the later RDP work at 0164EEDE.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

fn child(mem: &dyn TitleMemory, object: usize, offset: usize) -> Result<usize> {
    if object == 0 {
        return Ok(0);
    }
    let address = object
        .checked_add(offset)
        .context("water RDP field overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

fn indexed(mem: &dyn TitleMemory, global: u32, index: i64) -> Result<usize> {
    let offset = isize::try_from(index)?
        .checked_mul(8)
        .context("water RDP index overflow")?;
    let address = mem
        .global(global)
        .checked_add_signed(offset)
        .context("water RDP bank overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

// Repeated at 02349E2F..02349EC6 after the second 0164DB80.
pub(super) fn buffers(mem: &dyn TitleMemory, tls: usize, tables: &mut BindTables) -> Result<()> {
    let rotating = super::water_inputs::rotating_shell(mem, tls, 0x0D6F_F2F0)?;
    let mut bind = |semantic, bound| -> Result<()> {
        tables.bind(Route::Graphics, SlotClass::C0, mem.u16_at(mem.global(semantic))?, bound)?;
        Ok(())
    };
    bind(0x0C03_6AA8, Bound::record(child(mem, rotating, 0x28)?))?;
    for (semantic, cell) in [(0x0C03_6AAA, 0x0D6F_F308), (0x0C03_6AA4, 0x0D6F_F2F8), (0x0C03_6AAC, 0x0D6F_F2E8)] {
        bind(semantic, super::water_scene_rows::scene_buffer(mem, cell)?)?;
    }
    Ok(())
}

pub(super) fn prefix(mem: &dyn TitleMemory, tls: usize, tables: &mut BindTables) -> Result<()> {
    let mut publish = |semantic, record| -> Result<()> {
        let id = mem.u16_at(mem.global(semantic))?;
        tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(record))?;
        Ok(())
    };
    let texture = |global| child(mem, mem.global_ptr(global)?, 0x28);
    let wrapped = |global| child(mem, child(mem, mem.global_ptr(global)?, 8)?, 0x28);
    publish(0x0C03_6AB8, wrapped(0x0D51_B960)?)?;
    publish(0x0C03_6AB0, texture(0x0D51_BC10)?)?;
    publish(0x0C03_6AB2, wrapped(0x0D51_BC18)?)?;

    // 01651AD0 uses a byte selector into the inline wrapper array.
    publish(0x0C03_6AC6, texture(0x0D0B_54F8)?)?;
    let lane = mem.u8_at(mem.global(0x0D0B_5604))?;
    let wrapper = indexed(mem, 0x0D0B_54E8, lane.into())?;
    publish(0x0C03_6AC8, child(mem, child(mem, wrapper, 8)?, 0x28)?)?;
    publish(0x0C03_6ACA, wrapped(0x0D0B_5500)?)?;

    buffers(mem, tls, tables)?;
    let mut publish = |semantic, record| -> Result<()> {
        let id = mem.u16_at(mem.global(semantic))?;
        tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(record))?;
        Ok(())
    };
    publish(0x0C03_6AA6, wrapped(0x0D6F_F300)?)?;
    publish(0x0C03_6AAE, wrapped(0x0C04_2D10)?)?;
    // 0164E900 tests the inner texture before loading its view at +28h.
    publish(0x0C03_6AC4, wrapped(0x0BE4_5AE0)?)?;

    let selected = child(mem, mem.global_ptr(0x0BF0_E718)?, 8)?;
    let selected = if selected == 0 {
        mem.global_ptr(0x0E76_9EF0)?
    } else {
        selected
    };
    publish(0x0C03_6B1E, child(mem, selected, 0x28)?)?;
    let bank = i64::from(mem.u32_at(mem.global(0x0BF0_3ABC))? as i32);
    for (semantic, index) in [(0x0C03_6B20, bank), (0x0C03_6B22, 1 - bank)] {
        publish(
            semantic,
            child(mem, indexed(mem, 0x0BF0_3760, index)?, 0x28)?,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;
    const SEMANTICS: [u32; 16] = [
        0x0C03_6AB8,
        0x0C03_6AB0,
        0x0C03_6AB2,
        0x0C03_6AC6,
        0x0C03_6AC8,
        0x0C03_6ACA,
        0x0C03_6AA8,
        0x0C03_6AAA,
        0x0C03_6AA4,
        0x0C03_6AAC,
        0x0C03_6AA6,
        0x0C03_6AAE,
        0x0C03_6AC4,
        0x0C03_6B1E,
        0x0C03_6B20,
        0x0C03_6B22,
    ];

    fn inputs() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        for (i, va) in SEMANTICS.into_iter().enumerate() {
            mem.write(mem.g(va), &(((i + 1) as u16) << 2).to_le_bytes())?;
        }
        for (va, slot) in [
            (0x0D51_B960, 1),
            (0x0D51_BC18, 3),
            (0x0D0B_54F0, 5),
            (0x0D0B_5500, 6),
            (0x0D6F_F300, 11),
            (0x0C04_2D10, 12),
            (0x0BE4_5AE0, 13),
            (0x0BF0_E718, 14),
        ] {
            let wrapper = 0x20000 + slot * 0x100;
            mem.put_u64(mem.g(va), wrapper as u64)?;
            mem.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            mem.put_u64(wrapper + 0x68, slot as u64)?;
        }
        mem.put_u32(mem.g(0x0D0B_5604), 0x101)?;
        for (va, slot) in [
            (0x0D51_BC10, 2),
            (0x0D0B_54F8, 4),
            (0x0D6F_F308, 8),
            (0x0D6F_F2F8, 9),
            (0x0D6F_F2E8, 10),
            (0x0BF0_3768, 15),
            (0x0BF0_3760, 16),
            (0x0E76_9EF0, 17),
        ] {
            let texture = 0x30000 + slot * 0x100;
            mem.put_u64(mem.g(va), texture as u64)?;
            mem.put_u64(texture + 0x28, slot as u64)?;
        }
        mem.put_u32(mem.g(0x0BF0_3ABC), 1)?;
        mem.put_u64(mem.g(0x0D6F_F2F0), 0x50000)?;
        mem.put_u32(mem.g(0x0E7C_53BC), 3)?;
        mem.put_u64(0x50008, 0x60000)?;
        mem.put_u64(0x60028, 7)?;
        Ok(mem)
    }

    #[test]
    fn prefix_publishes_all_sources_in_both_domains() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(true);
        prefix(&mem, TLS, &mut tables)?;
        for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
            for slot in 1..=16 {
                assert_eq!(domain.get(SlotClass::C0, slot).unwrap().word(), slot);
            }
        }
        mem.put_u64(mem.g(0x0D51_BC10), 0)?;
        mem.put_u64(0x20d08, 0)?;
        mem.put_u64(0x20e08, 0)?;
        mem.put_u32(mem.g(0x0BF0_3ABC), u32::MAX)?;
        mem.put_u64(mem.g(0x0BF0_3758), 0x31000)?;
        mem.put_u64(mem.g(0x0BF0_3770), 0x30f00)?;
        prefix(&mem, TLS, &mut tables)?;
        for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
            for (slot, word) in [(2, 0), (13, 0), (14, 17), (15, 16), (16, 15)] {
                assert_eq!(domain.get(SlotClass::C0, slot).unwrap().word(), word);
            }
        }
        Ok(())
    }

    #[test]
    fn absent_wrapper_defaults_then_later_publications_win_aliases() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(false);
        mem.put_u64(mem.g(0x0BF0_E718), 0)?;
        prefix(&mem, TLS, &mut tables)?;
        assert_eq!(tables.gfx.get(SlotClass::C0, 14).unwrap().word(), 17);
        for va in SEMANTICS {
            mem.write(mem.g(va), &4u16.to_le_bytes())?;
        }
        prefix(&mem, TLS, &mut tables)?;
        assert_eq!(tables.gfx.get(SlotClass::C0, 1).unwrap().word(), 16);
        Ok(())
    }
}
