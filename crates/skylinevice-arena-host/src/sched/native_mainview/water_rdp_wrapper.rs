//! 0164F222..0164F942 and 01652EC0. Use the job's graphics domain for the wrapper
//! slots (+A0 class 3, +D8 class 0). The earlier direct publications
//! also update the companion and are handled separately in water_rdp.
use super::{water_inputs, water_rdp_scene};
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    if base == 0 {
        return Ok(0);
    }
    Ok(m.u64_at(
        base.checked_add(offset)
            .ok_or_else(|| anyhow::anyhow!("RDP field overflow"))?,
    )? as usize)
}

fn set(
    m: &dyn TitleMemory,
    t: &mut BindTables,
    class: SlotClass,
    va: u32,
    ptr: usize,
) -> Result<()> {
    t.bind(
        Route::GraphicsOnly,
        class,
        m.u16_at(m.global(va))?,
        Bound::record(ptr),
    )?;
    Ok(())
}

pub(super) fn publish(m: &dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    let c0 = |t: &mut BindTables, va, record| set(m, t, SlotClass::C0, va, record);
    let tex = |ptr| field(m, ptr, 0x28);
    let wrapped = |ptr| tex(field(m, ptr, 8)?);
    let fallback = |ptr| {
        if ptr == 0 {
            tex(m.global_ptr(0x0E76_9EF0)?)
        } else {
            wrapped(ptr)
        }
    };
    set(m, t, SlotClass::C3, 0x0BE4_542E, m.global(0x0BE3_CE20))?;
    let bank = m.u32_at(m.global(0x0C31_3E20))? as i32;
    let at = m
        .global(0x0C31_3E00)
        .checked_add_signed(bank as isize * 8)
        .ok_or_else(|| anyhow::anyhow!("RDP bank overflow"))?;
    c0(t, 0x0BE4_5432, fallback(m.u64_at(at)? as usize)?)?;
    c0(t, 0x0BE4_5434, wrapped(m.global_ptr(0x0BE4_59C0)?)?)?;
    for (id, source) in [
        (0x0BE4_5436, 0x0BE4_4DC8),
        (0x0BE4_5438, 0x0BE4_4DD8),
        (0x0BE4_5442, 0x0BE4_4DE8),
        (0x0BE4_5446, 0x0C03_6BD0),
        (0x0BE4_5442, 0x0BE4_4DE8),
        (0x0BE4_5456, 0x0BF0_3168),
        (0x0BE4_5458, 0x0CD7_1F10),
    ] {
        c0(t, id, tex(m.global_ptr(source)?)?)?;
    }

    let scene = field(m, water_inputs::scene_member(m, tls, 0)?, 0x38)?;
    let owner = if scene != 0 && m.u8_at(scene + 0x2d1c0)? == 0 {
        field(m, scene, 0xa8)?
    } else {
        0
    };
    c0(t, 0x0BE4_545A, fallback(owner)?)?;
    water_rdp_scene::publish(m, tls, t)?;

    for (i, source) in [0x0BE4_4CD0, 0x0BE4_4CD8, 0x0BE4_4CF0, 0x0B3F_5498]
        .into_iter()
        .enumerate()
    {
        c0(
            t,
            0x0BE4_543A + 2 * i as u32,
            wrapped(m.global_ptr(source)?)?,
        )?;
    }
    for (id, source) in [
        (0x0BE4_53BA, 0x0BE4_4DF0),
        (0x0BE4_53CA, 0x0BE4_4DA8),
        (0x0BE4_53CC, 0x0BE4_4DB0),
    ] {
        c0(t, id, tex(m.global_ptr(source)?)?)?;
    }
    c0(t, 0x0BE4_5448, wrapped(m.global_ptr(0x0D51_B960)?)?)?;
    for i in 0..6 {
        c0(t, 0x0BE4_544A + 2 * i, m.global_ptr(0x0D51_B968 + 8 * i)?)?;
    }
    set(m, t, SlotClass::C3, 0x0D51_B9A2, m.global(0x0D51_B820))?;

    // 0164F65B tests readiness on the worker bank. The two records
    // themselves are indexed by unflipped current and previous parity.
    let parity = m.u32_at(m.global(0x0BE4_5B6C))?;
    ensure!(parity <= 1, "RDP history parity {parity}");
    let worker = m.u8_at(tls - tls::THREAD_FLAGS)? & 6 != 0;
    let lane = (parity ^ u32::from(worker)) as usize;
    c0(t, 0x0BE4_53CE, wrapped(m.global_ptr(0x0BE4_59D0)?)?)?;
    c0(t, 0x0BE4_53E2, m.global_ptr(0x0BE4_5A20)?)?;
    c0(t, 0x0BE4_53E4, m.global_ptr(0x0BE4_5A00 + 8 * parity)?)?;
    let previous = if m.u8_at(m.global(0x0BDC_AE80) + lane * 0x368e0 + 1)? == 1 {
        m.global_ptr(0x0BE4_5A00 + 8 * (1 - parity))?
    } else {
        tex(m.global_ptr(0x0E3D_1C48)?)?
    };
    c0(t, 0x0BE4_53E6, previous)?;
    for i in 0..6 {
        c0(
            t,
            0x0BE4_53A4 + 2 * i,
            wrapped(m.global_ptr(0x0BE4_5900 + 16 * i)?)?,
        )?;
    }
    for (id, source) in [
        (0x0BE4_5444, 0x0D6F_F3F8),
        (0x0BE4_53D0, 0x0BE4_5A28),
        (0x0BE4_53D2, 0x0BE4_5AC0),
    ] {
        c0(t, id, wrapped(m.global_ptr(source)?)?)?;
    }
    c0(t, 0x0BE4_53D4, m.global_ptr(0x0BE4_5A78)?)?;
    c0(t, 0x0BE4_53D6, m.global_ptr(0x0BE4_5A90)?)?;
    c0(t, 0x0BE4_53E0, tex(m.global_ptr(0x0BE4_4DE0)?)?)?;
    c0(t, 0x0BE4_54AA, tex(m.global_ptr(0x0BE4_4E00)?)?)?;
    c0(t, 0x0BE4_54AC, wrapped(m.global_ptr(0x0BE4_5AD0)?)?)?;
    c0(t, 0x0BE4_54AE, wrapped(m.global_ptr(0x0BE4_5550)?)?)?;
    c0(t, 0x0BE4_54B0, tex(m.global_ptr(0x0BE4_5580)?)?)
}

/// 06527CB0 selects worker readiness independently of the main-thread gate.
fn companion_ready(m: &dyn TitleMemory, tls: usize) -> Result<bool> {
    if m.u8_at(tls - tls::THREAD_FLAGS)? & 6 != 0 {
        return Ok(m.u8_at(m.global(0x0BF6_DD24))? & 0x20 != 0);
    }
    Ok(m.u8_at(m.global(0x0BF6_DD20))? & 0x20 != 0 && m.u8_at(m.global(0x0E7B_BB11))? != 0)
}

pub(super) fn publish_extended(
    m: &dyn TitleMemory,
    tls: usize,
    t: &mut BindTables,
    alternate: bool,
) -> Result<()> {
    // 01652F0C..0165361D repeats the 0164F222..0164F942 publications.
    publish(m, tls, t)?;
    let c0 = |t: &mut BindTables, id, ptr| set(m, t, SlotClass::C0, id, field(m, ptr, 0x28)?);
    set(m, t, SlotClass::C3, 0x0BE4_545C, m.global(0x0BE4_4C90))?;
    c0(t, 0x0BE4_545E, m.global_ptr(0x0BE4_4DC0)?)?;
    let (wrapped, direct) = if alternate {
        (0x0BE4_4D48, 0x0BE4_56D8)
    } else {
        (0x0BE4_4D30, 0x0BE4_56C8)
    };
    c0(t, 0x0BE4_5460, field(m, m.global_ptr(wrapped)?, 8)?)?;
    c0(t, 0x0BE4_5468, m.global_ptr(direct)?)?;

    if m.u8_at(m.global(0x0BE3_8040))? == 1
        && companion_ready(m, tls)?
        && m.u64_at(tls - tls::COMPANION)? != 0
    {
        anyhow::bail!("016545AD water RDP companion 06427070 requires a native owner");
    }
    for (id, source) in [
        (0x0BE4_537C, 0x0BE4_4DD0),
        (0x0BE4_5384, 0x0BE4_4E08),
        (0x0BE4_5386, 0x0BE4_4E10),
        (0x0BE4_5388, 0x0BE4_4E18),
    ] {
        c0(t, id, m.global_ptr(source)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn extended_binds_selected_pair_and_tail_only_to_graphics() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        for (i, id) in [
            0x0BE4_545C, 0x0BE4_545E, 0x0BE4_5460, 0x0BE4_5468,
            0x0BE4_537C, 0x0BE4_5384, 0x0BE4_5386, 0x0BE4_5388,
        ].into_iter().enumerate() {
            m.write(m.g(id), &(((i + 1) * 4) as u16).to_le_bytes())?;
        }
        for (i, source) in [
            0x0BE4_4DC0, 0x0BE4_4D30, 0x0BE4_56C8, 0x0BE4_4D48, 0x0BE4_56D8,
            0x0BE4_4DD0, 0x0BE4_4E08, 0x0BE4_4E10, 0x0BE4_4E18,
        ].into_iter().enumerate() {
            let ptr = 0x30000 + 0x100 * i;
            m.put_u64(m.g(source), ptr as u64)?;
            let tex = if matches!(i, 1 | 3) {
                m.put_u64(ptr + 8, (ptr + 0x40) as u64)?;
                ptr + 0x40
            } else {
                ptr
            };
            m.put_u64(tex + 0x28, i as u64 + 1)?;
        }
        for (alternate, a, b) in [(false, 2, 3), (true, 4, 5)] {
            publish_extended(&m, 0x10000, &mut t, alternate)?;
            let records = [m.g(0x0BE4_4C90), 1, a, b, 6, 7, 8, 9];
            for (i, record) in records.into_iter().enumerate() {
                let class = if i == 0 { SlotClass::C3 } else { SlotClass::C0 };
                assert_eq!(t.gfx.get(class, i + 1).unwrap().word(), record);
                assert_eq!(t.compute.as_ref().unwrap().get(class, i + 1).unwrap().word(), 0);
            }
        }
        Ok(())
    }

    #[test]
    fn extended_companion_requires_selected_ready_bank_and_live_pointer() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        let tls = 0x10000;
        m.put_u8(m.g(0x0BE3_8040), 1)?;
        m.put_u8(m.g(0x0BF6_DD20), 0x20)?;
        m.put_u8(m.g(0x0E7B_BB11), 1)?;
        publish_extended(&m, tls, &mut t, false)?;
        m.put_u64(tls - tls::COMPANION, 0x30000)?;
        let err = publish_extended(&m, tls, &mut t, false).unwrap_err();
        assert!(err.to_string().contains("016545AD"));
        m.put_u8(m.g(0x0E7B_BB11), 0)?;
        publish_extended(&m, tls, &mut t, false)?;
        m.put_u8(tls - tls::THREAD_FLAGS, 4)?;
        publish_extended(&m, tls, &mut t, false)?;
        m.put_u8(m.g(0x0BF6_DD24), 0x20)?;
        let err = publish_extended(&m, tls, &mut t, true).unwrap_err();
        assert!(err.to_string().contains("06427070"));
        m.put_u8(m.g(0x0BE3_8040), 2)?;
        publish_extended(&m, tls, &mut t, true)
    }

    #[test]
    fn history_readiness_flips_without_swapping_the_records() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut t = BindTables::new(true);
        for (i, va) in [0x0BE4_53E4, 0x0BE4_53E6, 0x0BE4_54B0, 0x0BE4_5432]
            .into_iter()
            .enumerate()
        {
            m.write(m.g(va), &(((i + 1) * 4) as u16).to_le_bytes())?;
        }
        m.put_u64(m.g(0x0BE4_5A00), 11)?;
        m.put_u64(m.g(0x0BE4_5A08), 22)?;
        m.put_u64(m.g(0x0E3D_1C48), 0x31000)?;
        m.put_u64(0x31028, 33)?;
        m.put_u64(m.g(0x0BE4_5580), 0x32000)?;
        m.put_u64(0x32028, 44)?;
        m.put_u64(m.g(0x0E76_9EF0), 0x33000)?;
        m.put_u64(0x33028, 55)?;
        m.put_u8(m.g(0x0BDC_AE80) + 0x368e1, 1)?;
        for (flags, previous) in [(0, 33), (2, 22)] {
            m.put_u8(0x10000 - tls::THREAD_FLAGS, flags)?;
            publish(&m, 0x10000, &mut t)?;
            for (i, record) in [11, previous, 44, 55].into_iter().enumerate() {
                assert_eq!(t.gfx.get(SlotClass::C0, i + 1).unwrap().word(), record);
            }
        }
        Ok(())
    }
}
