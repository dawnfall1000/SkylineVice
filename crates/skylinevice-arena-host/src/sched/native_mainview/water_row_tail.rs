//! Row 22, 0234A114..0234A131. The 0093F120 call supplies sentinel 0x5B.
use crate::native_geometry::{
    md5::{CELLS, DIRTY_MASKS},
    title_mem::{LaneSlot, TitleMemory, tls},
};
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const ROWS: u32 = 0x0C03_2C40;
const STRIDE: usize = 0x7FC;

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing water row tail link at +{offset:#x}");
    let at = base.checked_add(offset).context("water row tail address overflow")?;
    at.checked_add(7).context("water row tail pointer overflow")?;
    Ok(m.u64_at(at)? as usize)
}

fn texture(m: &dyn TitleMemory, ptr: usize) -> Result<Bound> {
    Ok(Bound::record(if ptr == 0 { 0 } else { field(m, ptr, 0x28)? }))
}

fn sentinel(m: &mut dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    let first = m.global_ptr(0x0BDB_0570)?;
    if first != 0 {
        for (semantic, source, class) in [
            (0x0BDB_04A8, 0x0BDB_0570, SlotClass::C0),
            (0x0BDB_04C2, 0x0BDB_04B8, SlotClass::C12),
            (0x0BDB_04DA, 0x0BDB_04C8, SlotClass::C0),
            (0x0BDB_04F0, 0x0BDB_04E8, SlotClass::C12),
        ] {
            let id = m.u16_at(m.global(semantic))?;
            if id != 0 {
                let ptr = if source == 0x0BDB_0570 { first } else { m.global_ptr(source)? };
                let value = if class == SlotClass::C0 { texture(m, ptr)? } else { Bound::record(ptr) };
                t.bind(Route::GraphicsOnly, class, id, value)?;
            }
        }
    }

    // The sentinel clears the last dword even when the optional textures are absent.
    ensure!(tls >= tls::STACK, "missing TLS for water row tail");
    let at = LaneSlot::read(m, tls)?;
    let lane = at.slot();
    let slots = if at.stack == 0 {
        0..CELLS
    } else {
        ensure!(lane < CELLS, "water tail row {lane} out of range");
        lane..lane + 1
    };
    let rows = m.global(ROWS);
    for i in slots {
        m.put_u32(rows + STRIDE * i + 0x7F8, 0)?;
    }
    t.mark_frame_dirty();
    let masks = m.global(DIRTY_MASKS);
    for i in 0..3 * CELLS {
        if at.stack != 1 || i % CELLS == lane {
            m.or_u32(masks + 4 * i, 8)?;
        }
    }
    Ok(())
}

pub(super) fn publish(m: &mut dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    sentinel(m, tls, t)?;
    let mut bind = |semantic: u32, ptr| -> Result<()> {
        let id = m.u16_at(m.global(semantic))?;
        if id != 0 {
            t.bind(Route::Graphics, SlotClass::C0, id, texture(m, ptr)?)?;
        }
        Ok(())
    };
    for i in 0..4 {
        let wrapper = m.global_ptr(0x0BF1_A518 + i * 8)?;
        bind(0x0C03_69DC + 2 * i, field(m, wrapper, 8)?)?;
    }
    bind(0x0C03_6B10, super::water_dictionary::tail_texture(m)?)?;
    bind(0x0C03_6B00, m.global_ptr(0x0C03_6B60)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;

    #[test]
    fn sentinel_always_clears_last_word_and_preserves_unrelated_flags() -> Result<()> {
        for mode in [0, 1, 2] {
            let mut m = FakeMemory::default();
            let mut t = BindTables::new(true);
            m.put_u8(TLS - tls::STACK, mode)?;
            m.put_u8(TLS - tls::LANE, 1)?;
            let rows = m.g(ROWS);
            let masks = m.g(DIRTY_MASKS);
            for i in 0..CELLS {
                m.write(rows + i * STRIDE + 0x7F4, &[0xAB; 12])?;
            }
            for i in 0..15 {
                m.put_u32(masks + i * 4, 0xC0DE_0041)?;
            }
            t.gfx.take_dirty();
            t.compute.as_mut().unwrap().take_dirty();
            sentinel(&mut m, TLS, &mut t)?;
            for i in 0..CELLS {
                let dst = rows + i * STRIDE + 0x7F8;
                let clear = mode == 0 || i == usize::from(mode) + 1;
                assert_eq!(m.u32_at(dst - 4)?, 0xABAB_ABAB);
                assert_eq!(m.u32_at(dst)?, if clear { 0 } else { 0xABAB_ABAB });
                assert_eq!(m.u32_at(dst + 4)?, 0xABAB_ABAB);
            }
            for i in 0..15 {
                let bit = if mode == 1 && i % 5 != 2 { 0 } else { 8 };
                assert_eq!(m.u32_at(masks + 4 * i)?, 0xC0DE_0041 | bit);
            }
            assert_eq!(t.gfx.take_dirty(), (0x1011, true));
            assert_eq!(t.compute.as_mut().unwrap().take_dirty(), (0x1011, true));
        }
        Ok(())
    }

    #[test]
    fn optional_raw_records_stay_graphics_only_and_shared_views_clear_on_null() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        for (i, semantic) in [
            0x0BDB_04A8, 0x0BDB_04C2, 0x0BDB_04DA, 0x0BDB_04F0,
            0x0C03_69DC, 0x0C03_69DE, 0x0C03_69E0, 0x0C03_69E2, 0x0C03_6B10, 0x0C03_6B00,
        ].into_iter().enumerate() {
            m.write(m.g(semantic), &(4 * (i as u16 + 1)).to_le_bytes())?;
        }
        m.put_u64(m.g(0x0BDB_0570), 0x30000)?;
        m.put_u64(0x30028, 1)?;
        m.put_u64(m.g(0x0BDB_04B8), 2)?;
        m.put_u64(m.g(0x0BDB_04C8), 0x40000)?;
        m.put_u64(0x40028, 3)?;
        m.put_u64(m.g(0x0BDB_04E8), 4)?;
        for i in 0..4usize {
            let wrapper = 0x50000 + 0x100 * i;
            m.put_u64(m.g(0x0BF1_A518) + 8 * i, wrapper as u64)?;
            m.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            m.put_u64(wrapper + 0x68, 5 + i as u64)?;
        }
        m.put_u64(m.g(0x0E79_23E8), 0x60000)?;
        m.put_u64(0x60000, 0x61000)?;
        m.put_u64(0x61020, 0x62000)?;
        m.put_u32(0x61028, 1)?;
        m.put_u64(0x61030, 0x63000)?;
        m.put_u32(0x62000, 0x4B60_199A)?;
        m.put_u64(0x63000, 0x64000)?;
        m.put_u64(0x64028, 9)?;
        m.put_u64(m.g(0x0C03_6B60), 0x70000)?;
        m.put_u64(0x70028, 10)?;
        publish(&mut m, TLS, &mut t)?;
        for slot in 1..=10 {
            let class = if matches!(slot, 2 | 4) { SlotClass::C12 } else { SlotClass::C0 };
            assert!(matches!(t.gfx.get(class, slot), Some(Bound::Record(p)) if p.get() == slot));
            let twin = t.compute.as_ref().unwrap().get(class, slot);
            if slot <= 4 {
                assert!(matches!(twin, Some(Bound::Null)));
            } else {
                assert!(matches!(twin, Some(Bound::Record(p)) if p.get() == slot));
            }
        }
        m.put_u64(m.g(0x0BDB_0570), 0)?;
        m.put_u64(0x50008, 0)?;
        m.put_u64(0x63000, 0)?;
        publish(&mut m, TLS, &mut t)?;
        assert!(matches!(t.gfx.get(SlotClass::C0, 1), Some(Bound::Record(p)) if p.get() == 1));
        for domain in [&t.gfx, t.compute.as_ref().unwrap()] {
            for slot in [5, 9] {
                assert!(matches!(domain.get(SlotClass::C0, slot), Some(Bound::Null)));
            }
        }
        Ok(())
    }
}
