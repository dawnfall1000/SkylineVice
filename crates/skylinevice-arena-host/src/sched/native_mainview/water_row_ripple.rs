//! 00938B10 publishes the rotating ripple textures and the selected water
//! surfaces to the current graphics context. The companion is untouched.
use super::water_inputs;
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_reader_draws::Table;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const RIPPLE: u32 = 0x0D03_D968;
const RIPPLE_ID: u32 = 0x0D03_D970;
const DIRECT: [(u32, u32); 4] = [
    (0x0D06_865C, 0x0C16_1A20),
    (0x0D06_8662, 0x0D06_8630),
    (0x0D06_865E, 0x0D06_8640),
    (0x0D06_8660, 0x0D06_8648),
];
const SURFACE_IDS: [u32; 9] = [
    0x0AFD_68E0, 0x0AFD_68E2, 0x0AFD_68E4, 0x0AFD_68E6, 0x0AFD_68E8,
    0x0AFD_68EA, 0x0AFD_68EC, 0x0AFD_68EE, 0x0AFD_68F0,
];
const SURFACES: u32 = 0x0AFD_68B0;
const DEFAULT_A: u32 = 0x0E3D_1C48;
const DEFAULT_B: u32 = 0x0E3D_1C50;

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base.checked_add(offset).context("water ripple field overflow")?;
    address.checked_add(7).context("water ripple pointer overflow")?;
    Ok(m.u64_at(address)? as usize)
}

fn bind(m: &dyn TitleMemory, t: &mut BindTables, semantic: u32, texture: usize) -> Result<()> {
    let id = m.u16_at(m.global(semantic))?;
    if id != 0 {
        let record = if texture == 0 { 0 } else { field(m, texture, 0x28)? };
        t.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(record))?;
    }
    Ok(())
}

pub(super) fn publish(m: &mut dyn TitleMemory, tls: usize, t: &mut BindTables) -> Result<()> {
    for (source, semantic) in [
        (0x0D06_8620, 0x0D06_8658),
        (0x0D06_8628, 0x0D06_865A),
        (RIPPLE, RIPPLE_ID),
    ] {
        if m.global_ptr(source)? == 0 {
            continue;
        }
        bind(m, t, semantic, water_inputs::rotating_shell(m, tls, source)?)?;
        if source == RIPPLE {
            bind(m, t, 0x0D03_D972, water_inputs::previous_shell(m, tls, source)?)?;
        }
    }
    let serial = m.u32_at(m.global(0x0E76_AC84))?;
    m.put_u32(m.global(0x0C16_1A28), serial)?;
    for (semantic, source) in DIRECT {
        bind(m, t, semantic, m.global_ptr(source)?)?;
    }
    surfaces(m, None, |semantic, texture| bind(m, t, semantic, texture))
}

/// Recover a direct 00938B10 texture only while it still owns the worker's
/// selected view. A later publication must not replace an inherited record.
pub(crate) fn selected_ripple_texture(
    m: &dyn TitleMemory,
    slot: u16,
    selected: usize,
) -> Result<Option<usize>> {
    if selected == 0 {
        return Ok(None);
    }
    let mut source = None;
    for (semantic, cell) in DIRECT {
        let id = m.u16_at(m.global(semantic))?;
        if id != 0 && id >> 2 == slot {
            ensure!(source.is_none(), "ambiguous 00938B10 ripple slot B{slot}");
            source = Some(cell);
        }
    }
    let Some(cell) = source else { return Ok(None) };
    let texture = m.global_ptr(cell)?;
    Ok((texture != 0 && field(m, texture, 0x28)? == selected).then_some(texture))
}

/// Replay only the requested 00938B10 selection for a shadow worker whose
/// graphics table is empty. Preserve the owner even when its +28 view is null.
pub(crate) fn shadow_source(m: &dyn TitleMemory, table: Table, slot: u16) -> Result<Option<usize>> {
    let matches = |semantic| -> Result<bool> {
        let id = m.u16_at(m.global(semantic))?;
        Ok(id != 0 && id >> 2 == slot)
    };
    if table == Table::A && matches(RIPPLE_ID)? && m.global_ptr(RIPPLE)? != 0 {
        let tls = crate::native_geometry::title_mem::guest_tls().context("missing shadow ripple TLS")?;
        let child = water_inputs::rotating_shell(m, tls, RIPPLE)?;
        return Ok((child != 0).then_some(child));
    }
    if table != Table::B {
        return Ok(None);
    }
    for (semantic, source) in DIRECT {
        if matches(semantic)? {
            let texture = m.global_ptr(source)?;
            return Ok((texture != 0).then_some(texture));
        }
    }
    for semantic in SURFACE_IDS {
        if matches(semantic)? {
            let mut selected = None;
            surfaces(m, Some(semantic), |_, texture| {
                selected = (texture != 0).then_some(texture);
                Ok(())
            })?;
            return Ok(selected);
        }
    }
    Ok(None)
}

fn surfaces(
    m: &dyn TitleMemory,
    only: Option<u32>,
    mut emit: impl FnMut(u32, usize) -> Result<()>,
) -> Result<()> {
    let wants = |semantic| only.is_none_or(|id| id == semantic);
    let state = m.global_ptr(SURFACES)?;
    ensure!(state != 0, "missing 00938B10 surface state");
    let left = field(m, state, 0)?;
    let right = field(m, state, 8)?;
    ensure!(left != 0, "missing 00938B10 left surface");
    let byte = |base: usize, offset| m.u8_at(base.checked_add(offset).context("water ripple selector overflow")?);
    let flags = if byte(state, 0x1c)? == 0 { byte(state, 0x14)? } else { 0 };
    let current = |surface| field(m, surface, 0xd0 + 8 * usize::from(byte(surface, 0x1f9)?));
    let alternate = |surface, bit| {
        if flags & bit != 0 { field(m, surface, 0x108) } else { current(surface) }
    };
    let fallback = |surface, offset| -> Result<usize> {
        let texture = field(m, surface, offset)?;
        if texture == 0 { m.global_ptr(DEFAULT_A) } else { Ok(texture) }
    };
    let (primary, bit) = if right != 0 { (right, 2u8) } else { (left, 1u8) };
    let [main, alt, base, a, b, first, _, last, _] = SURFACE_IDS;
    if wants(main) { emit(main, current(primary)?)?; }
    if wants(alt) { emit(alt, alternate(primary, bit)?)?; }
    if wants(base) { emit(base, fallback(primary, 0x100)?)?; }
    if right != 0 && (wants(a) || wants(b)) {
        let i = byte(right, 0x1fa)?;
        let other = i ^ ((flags >> 1) & 1);
        if wants(a) { emit(a, fallback(right, 0x110 + 8 * usize::from(i))?)?; }
        if wants(b) { emit(b, fallback(right, 0x110 + 8 * usize::from(other))?)?; }
    }
    // With no right surface, the two middle bindings are left in place.
    // The final pair still uses left when its +8198 flag hides the first pair.
    for semantic in [first, last] {
        if !wants(semantic) && !wants(semantic + 2) { continue; }
        if right == 0 || (semantic == first && byte(left, 0x8198)? == 1) {
            let texture = m.global_ptr(DEFAULT_B)?;
            if wants(semantic) { emit(semantic, texture)?; }
            if wants(semantic + 2) { emit(semantic + 2, texture)?; }
        } else {
            if wants(semantic) { emit(semantic, current(left)?)?; }
            if wants(semantic + 2) { emit(semantic + 2, alternate(left, 1u8)?)?; }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;
    const STATE: usize = 0x20000;
    const LEFT: usize = 0x30000;
    const RIGHT: usize = 0x40000;
    const RING: usize = 0x50000;

    fn inputs() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for i in 0..9 {
            m.write(m.g(0x0AFD_68E0) + 2 * i, &(((i + 1) as u16) << 2).to_le_bytes())?;
        }
        m.put_u64(m.g(SURFACES), STATE as u64)?;
        m.put_u64(STATE, LEFT as u64)?;
        m.put_u64(STATE + 8, RIGHT as u64)?;
        m.put_u8(STATE + 0x14, 3)?;
        m.put_u8(LEFT + 0x1f9, 1)?;
        m.put_u8(RIGHT + 0x1fa, 1)?;
        for (i, address) in [
            LEFT + 0xd8, LEFT + 0x108, RIGHT + 0xd0, RIGHT + 0x108,
            RIGHT + 0x110, RIGHT + 0x118, m.g(DEFAULT_A), m.g(DEFAULT_B),
            LEFT + 0x100, RING, RING + 8, RING + 16,
        ].into_iter().enumerate() {
            let texture = 0x60000 + i * 0x100;
            m.put_u64(address, texture as u64)?;
            m.put_u64(texture + 0x28, i as u64 + 1)?;
        }
        Ok(m)
    }

    fn check(t: &BindTables, expected: [usize; 9]) {
        for (i, record) in expected.into_iter().enumerate() {
            assert_eq!(t.gfx.get(SlotClass::C0, i + 1).unwrap().word(), record);
            assert!(t.domain(true).unwrap().get(SlotClass::C0, i + 1).unwrap().is_null());
        }
    }

    #[test]
    fn selected_ripple_matches_all_four_live_records_without_republishing() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0E76_AC84), 123)?;
        for (i, (semantic, source)) in DIRECT.into_iter().enumerate() {
            let slot = 228 + i as u16;
            let texture = 0x80000 + 0x100 * i;
            let record = 0x90000 + 0x100 * i;
            m.write(m.g(semantic), &((slot << 2) | i as u16).to_le_bytes())?;
            m.put_u64(m.g(source), texture as u64)?;
            m.put_u64(texture + 0x28, record as u64)?;
        }
        for i in 0..4 {
            let slot = 228 + i as u16;
            let record = 0x90000 + 0x100 * i;
            assert_eq!(selected_ripple_texture(&m, slot, record)?, Some(0x80000 + 0x100 * i));
            assert_eq!(selected_ripple_texture(&m, slot, record + 0x100)?, None);
        }
        assert_eq!(m.u32_at(m.g(0x0C16_1A28))?, 0);
        Ok(())
    }

    #[test]
    fn selected_ripple_rejects_inactive_null_replaced_and_ambiguous_sources() -> Result<()> {
        let mut m = FakeMemory::default();
        let (semantic, source) = DIRECT[0];
        m.put_u64(m.g(source), 0x80000)?;
        m.put_u64(0x80028, 0x90000)?;
        assert_eq!(selected_ripple_texture(&m, 0, 0x90000)?, None);
        m.write(m.g(semantic), &(228u16 << 2).to_le_bytes())?;
        m.put_u64(0x80028, 0)?;
        assert_eq!(selected_ripple_texture(&m, 228, 0)?, None);
        assert_eq!(selected_ripple_texture(&m, 228, 0x90000)?, None);
        m.put_u64(0x80028, 0x90000)?;
        m.put_u64(m.g(source), 0)?;
        assert_eq!(selected_ripple_texture(&m, 228, 0x90000)?, None);
        m.put_u64(m.g(source), 0x80100)?;
        m.put_u64(0x80128, 0x90100)?;
        assert_eq!(selected_ripple_texture(&m, 228, 0x90000)?, None);
        assert_eq!(selected_ripple_texture(&m, 228, 0x90100)?, Some(0x80100));
        m.write(m.g(DIRECT[1].0), &((228u16 << 2) | 3).to_le_bytes())?;
        m.put_u64(m.g(DIRECT[1].1), 0x80000)?;
        assert!(selected_ripple_texture(&m, 228, 0x90100).is_err());
        Ok(())
    }

    #[test]
    fn shadow_direct_reads_owners_without_surface_state_or_serial_publication() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0E76_AC84), 123)?;
        for (i, (semantic, source)) in DIRECT.into_iter().enumerate() {
            let slot = 228 + i as u16;
            let texture = 0x80000 + 0x100 * i;
            m.write(m.g(semantic), &((slot << 2) | i as u16).to_le_bytes())?;
            m.put_u64(m.g(source), texture as u64)?;
            assert_eq!(shadow_source(&m, Table::B, slot)?, Some(texture));
            assert_eq!(shadow_source(&m, Table::A, slot)?, None);
            m.put_u64(m.g(source), 0)?;
            assert_eq!(shadow_source(&m, Table::B, slot)?, None);
        }
        assert_eq!(shadow_source(&m, Table::B, 0)?, None);
        assert_eq!(m.u32_at(m.g(0x0C16_1A28))?, 0);
        Ok(())
    }

    #[test]
    fn shadow_surface_selection_matches_publish_except_for_untouched_slots() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(true);
        for (right, hide) in [(RIGHT, 0), (RIGHT, 1), (0, 0)] {
            m.put_u64(STATE + 8, right as u64)?;
            m.put_u8(LEFT + 0x8198, hide)?;
            publish(&mut m, TLS, &mut t)?;
            for slot in 1..=9 {
                let selected = shadow_source(&m, Table::B, slot)?;
                if right == 0 && matches!(slot, 4 | 5) {
                    assert_eq!(selected, None);
                } else {
                    let record = field(&m, selected.context("missing surface")?, 0x28)?;
                    assert_eq!(record, t.gfx.get(SlotClass::C0, usize::from(slot)).unwrap().word());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn shadow_buffer_uses_worker_current_lane_and_live_semantic() -> Result<()> {
        use crate::native_geometry::title_mem::{guest_tls, set_guest_tls};
        let mut m = inputs()?;
        m.put_u64(m.g(RIPPLE), RING as u64)?;
        m.write(m.g(RIPPLE_ID), &((241u16 << 2) | 3).to_le_bytes())?;
        m.put_u32(m.g(0x0E7C_53BC), 5)?;
        m.put_u32(RING + 0x18, 2)?;
        let prior = guest_tls();
        set_guest_tls(TLS);
        let selected = shadow_source(&m, Table::A, 241);
        set_guest_tls(prior.unwrap_or(0));
        assert_eq!(selected?, Some(field(&m, RING, 16)?));
        assert_eq!(shadow_source(&m, Table::B, 241)?, None);
        assert_eq!(shadow_source(&m, Table::A, 242)?, None);
        Ok(())
    }

    #[test]
    fn ripple_surfaces_follow_side_selection_and_distinct_defaults() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(true);
        publish(&mut m, TLS, &mut t)?;
        check(&t, [3, 4, 7, 6, 5, 1, 2, 1, 2]);
        m.put_u8(LEFT + 0x8198, 1)?;
        m.put_u64(RIGHT + 0x110, 0)?;
        publish(&mut m, TLS, &mut t)?;
        check(&t, [3, 4, 7, 6, 7, 8, 8, 1, 2]);
        m.put_u8(STATE + 0x1c, 1)?;
        m.put_u8(LEFT + 0x8198, 2)?;
        publish(&mut m, TLS, &mut t)?;
        check(&t, [3, 3, 7, 6, 6, 1, 1, 1, 1]);
        m.put_u8(STATE + 0x1c, 0)?;
        m.put_u64(STATE + 8, 0)?;
        publish(&mut m, TLS, &mut t)?;
        check(&t, [1, 2, 9, 6, 6, 8, 8, 8, 8]);
        Ok(())
    }

    #[test]
    fn ripple_rotations_preserve_absent_shells_and_stamp_frame() -> Result<()> {
        let mut m = inputs()?;
        let mut t = BindTables::new(true);
        for (i, semantic) in [
            0x0D06_8658, 0x0D06_865A, 0x0D03_D970, 0x0D03_D972,
            0x0D06_865C, 0x0D06_8662, 0x0D06_865E, 0x0D06_8660,
        ].into_iter().enumerate() {
            m.write(m.g(semantic), &(((i + 10) as u16) << 2).to_le_bytes())?;
        }
        for source in [0x0D06_8620, 0x0D06_8628, RIPPLE] {
            m.put_u64(m.g(source), RING as u64)?;
        }
        for (i, source) in [0x0C16_1A20, 0x0D06_8630, 0x0D06_8640, 0x0D06_8648].into_iter().enumerate() {
            m.put_u64(m.g(source), 0x60000 + 0x100 * i as u64)?;
        }
        m.put_u32(m.g(0x0E76_AC84), 0xa1234567)?;
        m.put_u32(m.g(0x0E7C_53BC), 5)?;
        m.put_u32(RING + 0x18, 2)?;
        publish(&mut m, TLS, &mut t)?;
        assert_eq!(m.u32_at(m.g(0x0C16_1A28))?, 0xa1234567);
        for (i, record) in [12, 12, 12, 11, 1, 2, 3, 4].into_iter().enumerate() {
            assert_eq!(t.gfx.get(SlotClass::C0, 10 + i).unwrap().word(), record);
            assert!(t.domain(true).unwrap().get(SlotClass::C0, 10 + i).unwrap().is_null());
        }
        m.put_u64(m.g(0x0D06_8620), 0)?;
        m.put_u32(RING + 0x18, 3)?;
        m.put_u32(RING + 0x20, 2)?;
        m.put_u32(RING + 0x24, 6)?;
        publish(&mut m, TLS, &mut t)?;
        for (i, record) in [12, 11, 11, 10].into_iter().enumerate() {
            assert_eq!(t.gfx.get(SlotClass::C0, 10 + i).unwrap().word(), record);
        }
        Ok(())
    }
}
