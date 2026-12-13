//! 0093F9B0, frame row and sampled views at 02349ED7.
use crate::native_geometry::{
    md5::{CELLS, DIRTY_MASKS},
    title_mem::{LaneSlot, TitleMemory, tls},
};
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const OWNER: u32 = 0x0CD4_DFC0;
const ROWS: u32 = 0x0C03_2C40;
const STRIDE: usize = 0x7FC;
const BYTES: usize = 0xE8;

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing water frame link at +{offset:#x}");
    let at = base.checked_add(offset).context("water frame address overflow")?;
    at.checked_add(7).context("water frame pointer overflow")?;
    Ok(m.u64_at(at)? as usize)
}

pub(super) fn publish(image: usize, m: &mut dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    let owner = m.global_ptr(OWNER)?;
    if owner == 0 {
        return Ok(());
    }
    owner.checked_add(0xF0 + BYTES).context("water frame source overflow")?;
    let saved = field(m, owner, 0xE8)?;
    ensure!(tls >= tls::STACK, "missing TLS for water frame row");
    let at = LaneSlot::read(m, tls)?;
    let lane = at.slot();
    let slots = if at.stack == 0 {
        0..CELLS
    } else {
        ensure!(lane < CELLS, "water frame row {lane} out of range");
        lane..lane + 1
    };
    let mut constants = [0; BYTES];
    m.read(owner + 0xF0, &mut constants)?;
    let rows = m.global(ROWS);
    for i in slots {
        m.write(rows + 0x278 + STRIDE * i, &constants)?;
    }
    t.mark_frame_dirty();
    // Only mode one restricts the phase masks, even for a single-row copy.
    let masks = m.global(DIRTY_MASKS);
    for i in 0..3 * CELLS {
        if at.stack != 1 || i % CELLS == lane {
            m.or_u32(masks + i * 4, 8)?;
        }
    }

    let scene = field(m, m.global_ptr(0x0D70_00F0)?, 0x90)?;
    // 03868434 deliberately leaves all three fields empty on native ownership.
    // The title can also retain a stock child. Never mix the two generations.
    let wrappers = [field(m, scene, 0x7FE8)?, field(m, scene, 0x8028)?, field(m, scene, 0x8030)?];
    let texture = |ptr| -> Result<Bound> {
        Ok(Bound::record(if ptr == 0 { 0 } else { field(m, ptr, 0x28)? }))
    };
    let [format_1c, format_31, format_3d] = if wrappers == [0; 3] {
        crate::startup_deferred_lighting_targets::sampled_inputs(image, scene)
            .with_context(|| format!("row 22 deferred-lighting child {scene:#x}"))?
    } else {
        ensure!(!wrappers.contains(&0), "partial deferred-lighting child {scene:#x}: {wrappers:x?}");
        let sampled = |wrapper| texture(field(m, wrapper, 8)?);
        [sampled(wrappers[0])?, sampled(wrappers[1])?, sampled(wrappers[2])?]
    };
    let mut bind = |semantic: u32, bound: Bound| -> Result<()> {
        let id = m.u16_at(m.global(semantic))?;
        t.bind(Route::Graphics, SlotClass::C0, id, bound)?;
        Ok(())
    };
    for (id, source) in [(0x0C03_6AE2, 0x0CDE_6B00), (0x0C03_6AE4, 0x0CDE_6AE8)] {
        let wrapper = m.global_ptr(source)?;
        bind(id, texture(field(m, wrapper, 8).with_context(|| format!("frame wrapper {source:08X}"))?)?)?;
    }
    bind(0x0C03_6AE6, format_1c)?;
    let selected = m.global_ptr(0x0B3F_5428)?;
    bind(0x0C03_6AF0, texture(if selected == 0 { m.global_ptr(0x0E76_9EF0)? } else { selected })?)?;
    bind(0x0C03_6AE8, format_31)?;
    bind(0x0C03_6AEA, format_3d)?;
    if m.u16_at(m.global(0x0C03_6AEC))? != 0 {
        let fallback = m.global_ptr(0x0C03_6AF8)?;
        if fallback != 0 {
            let preferred = m.global_ptr(0x0C03_6B48)?;
            bind(0x0C03_6AEC, texture(if preferred == 0 { fallback } else { preferred })?)?;
        }
    }
    bind(0x0C03_6B02, texture(m.global_ptr(0x0C03_6B50)?)?)?;
    bind(0x0C03_6AEE, texture(saved)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;
    const IDS: [u32; 9] = [
        0x0C03_6AE2, 0x0C03_6AE4, 0x0C03_6AE6, 0x0C03_6AF0, 0x0C03_6AE8,
        0x0C03_6AEA, 0x0C03_6AEC, 0x0C03_6B02, 0x0C03_6AEE,
    ];

    fn publish(m: &mut dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
        super::publish(0, m, tls, t)
    }

    #[test]
    fn rejects_mixed_native_and_guest_children() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x58028, 0)?;
        let err = publish(&mut m, TLS, &mut BindTables::new(true)).unwrap_err();
        assert!(err.to_string().contains("partial deferred-lighting"));
        Ok(())
    }

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(OWNER), 0x30000)?;
        m.write(0x300F0, &[0xA5; BYTES])?;
        m.put_u64(m.g(0x0D70_00F0), 0x40000)?;
        m.put_u64(0x40090, 0x50000)?;
        for (i, address) in [
            m.g(0x0CDE_6B00), m.g(0x0CDE_6AE8), 0x57FE8, m.g(0x0E76_9EF0),
            0x58028, 0x58030, m.g(0x0C03_6AF8), m.g(0x0C03_6B50), 0x300E8,
        ].into_iter().enumerate() {
            let texture = 0x60000 + 0x100 * i;
            if matches!(i, 0 | 1 | 2 | 4 | 5) {
                let wrapper = 0x70000 + 0x100 * i;
                m.put_u64(address, wrapper as u64)?;
                m.put_u64(wrapper + 8, texture as u64)?;
            } else {
                m.put_u64(address, texture as u64)?;
            }
            m.put_u64(texture + 0x28, 0x80000 + i as u64)?;
        }
        Ok(m)
    }

    #[test]
    fn absent_owner_is_a_no_op_and_modes_have_distinct_copy_and_mask_scopes() -> Result<()> {
        let mut tables = BindTables::new(true);
        let mut empty = FakeMemory::default();
        publish(&mut empty, 0, &mut tables)?;
        assert!(empty.bytes.is_empty());
        for mode in [0, 1, 2] {
            let mut m = fixture()?;
            m.put_u8(TLS - tls::STACK, mode)?;
            m.put_u8(TLS - tls::LANE, 2)?;
            let masks = m.g(DIRTY_MASKS);
            for i in 0..15 {
                m.put_u32(masks + 4 * i, 0xABCD_0081)?;
            }
            let rows = m.g(ROWS);
            let mut expected = [0xCC; STRIDE * CELLS];
            m.write(rows, &expected)?;
            tables.gfx.take_dirty();
            tables.compute.as_mut().unwrap().take_dirty();
            publish(&mut m, TLS, &mut tables)?;
            for i in 0..CELLS {
                if mode == 0 || i == usize::from(mode) + 2 {
                    let start = i * STRIDE + 0x278;
                    expected[start..start + BYTES].fill(0xA5);
                }
            }
            let mut actual = [0; STRIDE * CELLS];
            m.read(rows, &mut actual)?;
            assert_eq!(actual, expected);
            for i in 0..15 {
                let bit = if mode == 1 && i % 5 != 3 { 0 } else { 8 };
                assert_eq!(m.u32_at(masks + 4 * i)?, 0xABCD_0081 | bit);
            }
            assert_eq!(tables.gfx.take_dirty(), (0x1011, true));
            assert_eq!(tables.compute.as_mut().unwrap().take_dirty(), (0x1011, true));
        }
        Ok(())
    }

    #[test]
    fn texture_order_fallbacks_and_nulls_reach_both_domains() -> Result<()> {
        let mut m = fixture()?;
        let mut tables = BindTables::new(true);
        for (i, id) in IDS.into_iter().enumerate() {
            m.write(m.g(id), &(4 * (i as u16 + 1)).to_le_bytes())?;
        }
        let check = |tables: &BindTables, slot, expected| {
            for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
                let value = match domain.get(SlotClass::C0, slot) {
                    Some(Bound::Record(p)) => p.get(),
                    Some(Bound::Null) => 0,
                    other => panic!("unexpected frame binding {other:?}"),
                };
                assert_eq!(value, expected);
            }
        };
        publish(&mut m, TLS, &mut tables)?;
        for i in 0..9 {
            check(&tables, i + 1, 0x80000 + i);
        }
        m.put_u64(m.g(0x0B3F_5428), 0x60100)?;
        m.put_u64(m.g(0x0C03_6B48), 0x60200)?;
        m.put_u64(m.g(0x0C03_6B50), 0)?;
        publish(&mut m, TLS, &mut tables)?;
        check(&tables, 4, 0x80001);
        check(&tables, 7, 0x80002);
        check(&tables, 8, 0);
        m.put_u64(m.g(0x0C03_6AF8), 0)?;
        m.put_u64(m.g(0x0C03_6B48), 0x60500)?;
        m.write(m.g(0x0C03_6AEE), &16u16.to_le_bytes())?;
        publish(&mut m, TLS, &mut tables)?;
        check(&tables, 7, 0x80002);
        check(&tables, 4, 0x80008);
        Ok(())
    }
}
