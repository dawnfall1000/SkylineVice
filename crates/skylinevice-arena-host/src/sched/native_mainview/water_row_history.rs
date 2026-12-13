//! 02349EDC calls 00925FE0. Publish history inputs and the final callback views.
use super::water_inputs;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const HISTORY: u32 = 0x0BF6_9CD8;
const HISTORY_ID: u32 = 0x0BF6_9CD0;
const OPTIONAL: u32 = 0x0BF6_8D88;
const USE_DEFAULT: u32 = 0x0BF5_F4E3;
const DEFAULT: u32 = 0x0E76_9EF0;
const RECEIVER: u32 = 0x0BF6_8970;
const DISPATCH: u32 = 0x0BF6_3EE0;
const CALLBACK: u32 = 0x062D_9EB0;
const FINAL_ID: u32 = 0x0B3F_3DD0;
const FINAL_RECORD: u32 = 0x0B3F_3DC8;

pub(super) fn publish(m: &dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    let mut bind = |route, id, texture: usize| -> Result<()> {
        if id == 0 {
            return Ok(());
        }
        let record = if texture == 0 {
            0
        } else {
            m.u64_at(texture.checked_add(0x28).context("water history view overflow")?)? as usize
        };
        t.bind(route, SlotClass::C0, id, Bound::record(record))?;
        Ok(())
    };
    for (semantic, source) in [
        (0x0BF6_DB1C, 0x0BF6_3D68),
        (0x0BF6_DB1E, 0x0BF6_3D70),
        (0x0BF6_DB1A, 0x0E76_9EE8),
    ] {
        bind(Route::Graphics, m.u16_at(m.global(semantic))?, m.global_ptr(source)?)?;
    }

    // The inline previous-ticket selection and 009264DC serial path
    // match the shared rotating shell. Only this slot skips the companion.
    let history = water_inputs::rotating_shell(m, tls, HISTORY)?;
    bind(Route::GraphicsOnly, m.u16_at(m.global(HISTORY_ID))?, history)?;

    for i in 0..3 {
        let id = m.u16_at(m.global(OPTIONAL + 0x38 + 2 * i))?;
        if id == 0 {
            continue;
        }
        let wrapper = m.global_ptr(OPTIONAL + 0x40 + 8 * i)?;
        if wrapper == 0 {
            continue;
        }
        let texture = if m.u8_at(m.global(USE_DEFAULT))? != 0 {
            m.global_ptr(DEFAULT)?
        } else {
            m.u64_at(wrapper.checked_add(8).context("water history wrapper overflow")?)? as usize
        };
        bind(Route::Graphics, id, texture)?;
    }
    Ok(())
}

// 00926447..009264DB. The dispatch object is global even when the
// receiver passed in RDI differs. Only 062D9EB0 owns these two stores.
pub(super) fn finish(m: &dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    let receiver = m.global_ptr(RECEIVER)?;
    if receiver != 0 {
        let vtable = m.global_ptr(DISPATCH)?;
        ensure!(vtable != 0, "missing water history callback table");
        let target = m.u64_at(vtable.checked_add(0x80).context("water history callback overflow")?)? as usize;
        ensure!(target == m.global(CALLBACK), "unowned 0092645A water history callback {target:#x}");
        let at = |offset| receiver.checked_add(offset).context("water history receiver overflow");
        for offset in [0x3238, 0x10] {
            let shell = m.u64_at(at(offset)?)? as usize;
            let id = m.u16_at(if offset == 0x3238 { at(0x3294)? } else { m.global(0x0B3D_3B34) })?;
            if id == 0 {
                continue;
            }
            let texture = water_inputs::rotating_pointer(m, tls, shell)?;
            // 062D9F06 and 062D9F84 unconditionally dereference the selected texture.
            ensure!(texture != 0, "missing water history texture at receiver+{offset:#x}");
            let record = m.u64_at(texture.checked_add(0x28).context("water history view overflow")?)?;
            t.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(record as usize))?;
        }
    }
    let id = m.u16_at(m.global(FINAL_ID))?;
    if id != 0 {
        t.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(m.global_ptr(FINAL_RECORD)?))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    const TLS: usize = 0x10000;
    const RING: usize = 0x20000;

    fn inputs() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (i, va) in [
            0x0BF6_DB1C, 0x0BF6_DB1E, 0x0BF6_DB1A, HISTORY_ID,
            OPTIONAL + 0x38, OPTIONAL + 0x3a, OPTIONAL + 0x3c,
        ].into_iter().enumerate() {
            m.write(m.g(va), &(((i + 1) as u16) << 2).to_le_bytes())?;
        }
        for (i, va) in [0x0BF6_3D68, 0x0BF6_3D70, 0x0E76_9EE8, DEFAULT].into_iter().enumerate() {
            let texture = 0x30000 + 0x100 * i;
            m.put_u64(m.g(va), texture as u64)?;
            m.put_u64(texture + 0x28, i as u64 + 1)?;
        }
        m.put_u64(m.g(HISTORY), RING as u64)?;
        for i in 0..3 {
            let texture = 0x40000 + 0x100 * i;
            m.put_u64(RING + 8 * i, texture as u64)?;
            m.put_u64(texture + 0x28, 10 + i as u64)?;
            let wrapper = 0x50000 + 0x100 * i;
            m.put_u64(m.g(OPTIONAL + 0x40) + 8 * i, wrapper as u64)?;
            m.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            m.put_u64(wrapper + 0x68, 5 + i as u64)?;
        }
        Ok(m)
    }

    fn check(t: &BindTables, history: usize, mirrored: [usize; 6]) {
        for compute in [false, true] {
            let d = t.domain(compute).unwrap();
            for (slot, word) in [1, 2, 3, 5, 6, 7].into_iter().zip(mirrored) {
                assert_eq!(d.get(SlotClass::C0, slot).unwrap().word(), word);
            }
            assert_eq!(d.get(SlotClass::C0, 4).unwrap().word(), if compute { 0 } else { history });
        }
    }

    #[test]
    fn finish_verifies_dispatch_and_publishes_two_shells_then_raw_record() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(true);
        let receiver = 0x70000usize;
        m.put_u64(m.g(RECEIVER), receiver as u64)?;
        m.put_u64(m.g(DISPATCH), m.g(0x0A34_E100) as u64)?;
        m.put_u64(receiver + 0x3238, RING as u64)?;
        m.write(receiver + 0x3294, &4u16.to_le_bytes())?;
        m.put_u64(receiver + 0x10, 0x80000)?;
        m.put_u64(0x80000, 0x40200)?;
        m.write(m.g(0x0B3D_3B34), &8u16.to_le_bytes())?;
        m.write(m.g(FINAL_ID), &12u16.to_le_bytes())?;
        m.put_u64(m.g(FINAL_RECORD), 99)?;
        assert!(finish(&m, TLS, &mut t).is_err());
        assert!(t.gfx.get(SlotClass::C0, 1).unwrap().is_null());
        m.put_u64(m.g(0x0A34_E180), m.g(CALLBACK) as u64)?;
        finish(&m, TLS, &mut t)?;
        for (slot, word) in [(1, 10), (2, 12), (3, 99)] {
            assert_eq!(t.gfx.get(SlotClass::C0, slot).unwrap().word(), word);
            assert!(t.domain(true).unwrap().get(SlotClass::C0, slot).unwrap().is_null());
        }
        m.write(m.g(FINAL_ID), &8u16.to_le_bytes())?;
        finish(&m, TLS, &mut t)?;
        assert_eq!(t.gfx.get(SlotClass::C0, 2).unwrap().word(), 99);
        Ok(())
    }

    #[test]
    fn finish_without_receiver_still_publishes_and_clears_the_raw_slot() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(false);
        m.write(m.g(FINAL_ID), &4u16.to_le_bytes())?;
        m.put_u64(m.g(FINAL_RECORD), 0x40000)?;
        finish(&m, TLS, &mut t)?;
        assert_eq!(t.gfx.get(SlotClass::C0, 1).unwrap().word(), 0x40000);
        m.put_u64(m.g(FINAL_RECORD), 0)?;
        finish(&m, TLS, &mut t)?;
        assert!(t.gfx.get(SlotClass::C0, 1).unwrap().is_null());
        Ok(())
    }

    #[test]
    fn history_uses_worker_serial_and_wrapping_previous_ticket() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(true);
        m.put_u32(m.g(0x0E7C_53BC), 3)?;
        publish(&m, TLS, &mut t)?;
        check(&t, 11, [1, 2, 3, 5, 6, 7]);
        m.put_u8(TLS - tls::THREAD_FLAGS, 4)?;
        m.put_u64(m.g(0x0E7C_53C8), 0x60000)?;
        m.put_u32(0x60000, 5)?;
        m.put_u32(RING + 0x18, 2)?;
        publish(&m, TLS, &mut t)?;
        check(&t, 12, [1, 2, 3, 5, 6, 7]);
        m.put_u32(RING + 0x18, 3)?;
        m.put_u32(RING + 0x20, u32::MAX)?;
        m.put_u32(RING + 0x24, 6)?;
        publish(&m, TLS, &mut t)?;
        check(&t, 11, [1, 2, 3, 5, 6, 7]);
        Ok(())
    }

    #[test]
    fn history_optional_slots_skip_absent_links_and_clear_null_children() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(true);
        publish(&m, TLS, &mut t)?;
        m.put_u64(m.g(0x0BF6_3D68), 0)?;
        m.put_u64(RING, 0)?;
        m.write(m.g(OPTIONAL + 0x38), &0u16.to_le_bytes())?;
        m.put_u64(m.g(OPTIONAL + 0x40), u64::MAX)?;
        m.put_u64(m.g(OPTIONAL + 0x48), 0)?;
        m.put_u64(0x50208, 0)?;
        publish(&m, TLS, &mut t)?;
        check(&t, 0, [0, 2, 3, 5, 6, 0]);
        m.put_u8(m.g(USE_DEFAULT), 2)?;
        publish(&m, TLS, &mut t)?;
        check(&t, 0, [0, 2, 3, 5, 6, 4]);
        Ok(())
    }
}
