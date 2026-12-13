//! Row 22 scene bindings after the top-down inputs, ELF 02349DD1..02349E2A.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const SCENE: u32 = 0x0C16_7830;
const DEFAULT: u32 = 0x0E76_9EE8;
const LANE: u32 = 0x0E6B_6FEC;

fn field(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing water scene input at +{offset:#x}");
    let at = base.checked_add(offset).context("water scene input address overflow")?;
    at.checked_add(7).context("water scene input pointer overflow")?;
    Ok(mem.u64_at(at)? as usize)
}

fn view(mem: &dyn TitleMemory, texture: usize) -> Result<usize> {
    if texture == 0 { Ok(0) } else { field(mem, texture, 0x28) }
}

fn graphics(mem: &dyn TitleMemory, tables: &mut BindTables, semantic: u32, record: usize) -> Result<()> {
    let id = mem.u16_at(mem.global(semantic))?;
    tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(record))?;
    Ok(())
}

// 00932BB0 writes only the graphics context. The C3 record lives inside the scene.
fn scene(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    let root = mem.global_ptr(SCENE)?;
    ensure!(root != 0 && root.checked_add(0x370).is_some(), "invalid water scene root {root:#x}");
    let id = mem.u16_at(root + 0x33C)?;
    tables.bind(Route::GraphicsOnly, SlotClass::C3, id, Bound::record(root + 0x370))?;

    let active = field(mem, root, 0x248)? != 0 && mem.u32_at(root + 8)? != 0;
    let wrapper = if active {
        let lane = mem.u32_at(mem.global(LANE))? as i32;
        let at = (root + 0x248).checked_add_signed(8 * lane as isize)
            .context("water scene lane overflow")?;
        field(mem, at, 0)?
    } else {
        0
    };
    let texture = if wrapper == 0 { mem.global_ptr(DEFAULT)? } else { field(mem, wrapper, 8)? };
    let id = mem.u16_at(root + 0x30E)?;
    tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(view(mem, texture)?))?;
    if active {
        let id = mem.u16_at(root + 0x31E)?;
        if id != 0 {
            let texture = field(mem, field(mem, root, 0x2E8)?, 8)?;
            tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(view(mem, texture)?))?;
        }
    }
    Ok(())
}

fn shared(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    let record = view(mem, mem.global_ptr(0x0E3D_1C38)?)?;
    for id in [0x0C03_69F0, 0x0C03_69F2] {
        graphics(mem, tables, id, record)?;
    }
    Ok(())
}

fn after_cascades(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    // 0092CA40 only follows the selected bank on the exact enable branch.
    let bank = if mem.u8_at(mem.global(0x0A91_8A06))? == 1 && mem.u32_at(mem.global(0x0BF0_BFC0))? != 1 {
        Some(mem.u32_at(mem.global(0x0BE4_5B74))? as usize)
    } else {
        None
    };
    for (id, default, base) in [
        (0x0C03_6ABA, 0x0E3D_1C48, 0x0BE4_54C0),
        (0x0C03_6ABC, 0x0E53_FCD0, 0x0BE4_54E0),
    ] {
        let texture = match bank {
            Some(index) => field(mem, field(mem, mem.global(base), 8 * index)?, 8)?,
            None => mem.global_ptr(default)?,
        };
        graphics(mem, tables, id, view(mem, texture)?)?;
    }
    for (id, source) in [
        (0x0C03_6ABE, 0x0E3D_1CA8),
        (0x0C03_6AC0, 0x0E76_9EF0),
        (0x0C03_6AC2, DEFAULT),
    ] {
        graphics(mem, tables, id, view(mem, mem.global_ptr(source)?)?)?;
    }
    // 00930A20's non-null source already points to a record.
    let direct = mem.global_ptr(0x0BEF_BC58)?;
    let record = if direct == 0 { view(mem, mem.global_ptr(0x0E3D_1C88)?)? } else { direct };
    graphics(mem, tables, 0x0BED_22CC, record)
}

pub(super) fn publish(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    scene(mem, tables)?;
    shared(mem, tables)?;
    super::water_cascades::publish(mem, tables)?;
    after_cascades(mem, tables)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn check(tables: &BindTables, compute: bool, class: SlotClass, slot: usize, expected: usize) {
        let actual = match tables.domain(compute).unwrap().get(class, slot) {
            Some(Bound::Record(p)) => p.get(),
            Some(Bound::Null) => 0,
            other => panic!("unexpected scene binding {other:?}"),
        };
        assert_eq!(actual, expected);
    }

    #[test]
    fn scene_uses_signed_lane_and_only_writes_secondary_id_when_active() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut tables = BindTables::new(true);
        mem.put_u64(mem.g(SCENE), 0x10000)?;
        mem.put_u32(0x1033C, 4)?;
        mem.put_u32(0x1030E, 8)?;
        mem.put_u32(0x1031E, 12)?;
        mem.put_u64(0x10248, 0x20000)?;
        mem.put_u32(0x10008, 2)?;
        mem.put_u32(mem.g(LANE), u32::MAX)?;
        mem.put_u64(0x10240, 0x30000)?;
        mem.put_u64(0x102E8, 0x40000)?;
        mem.put_u64(0x30008, 0x50000)?;
        mem.put_u64(0x40008, 0x60000)?;
        mem.put_u64(mem.g(DEFAULT), 0x70000)?;
        mem.put_u64(0x50028, 0x51)?;
        mem.put_u64(0x60028, 0x61)?;
        mem.put_u64(0x70028, 0x71)?;
        scene(&mem, &mut tables)?;
        check(&tables, false, SlotClass::C3, 1, 0x10370);
        check(&tables, false, SlotClass::C0, 2, 0x51);
        check(&tables, false, SlotClass::C0, 3, 0x61);
        check(&tables, true, SlotClass::C3, 1, 0);
        check(&tables, true, SlotClass::C0, 2, 0);
        mem.put_u64(0x10240, 0)?;
        mem.put_u64(0x60028, 0x62)?;
        scene(&mem, &mut tables)?;
        check(&tables, false, SlotClass::C0, 2, 0x71);
        check(&tables, false, SlotClass::C0, 3, 0x62);
        mem.put_u32(0x10008, 0)?;
        mem.put_u64(0x102E8, 0)?;
        scene(&mem, &mut tables)?;
        check(&tables, false, SlotClass::C0, 3, 0x62);
        Ok(())
    }

    #[test]
    fn both_domains_follow_shared_bank_default_and_direct_record_sources() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut tables = BindTables::new(true);
        mem.put_u32(mem.g(0x0C03_69F0), 4 | (8 << 16))?;
        mem.put_u64(mem.g(0x0E3D_1C38), 0x10000)?;
        mem.put_u64(0x10028, 0x11)?;
        shared(&mem, &mut tables)?;
        for (i, source) in [0x0E3D_1C48, 0x0E53_FCD0, 0x0E3D_1CA8, 0x0E76_9EF0, DEFAULT, 0x0E3D_1C88]
            .into_iter().enumerate()
        {
            let semantic = if i == 5 { mem.g(0x0BED_22CC) } else { mem.g(0x0C03_6ABA) + 2 * i };
            mem.write(semantic, &(4 * (3 + i as u16)).to_le_bytes())?;
            let texture = 0x20000 + 0x100 * i;
            mem.put_u64(mem.g(source), texture as u64)?;
            mem.put_u64(texture + 0x28, 0x30 + i as u64)?;
        }
        mem.put_u32(mem.g(0x0BE4_5B74), 2)?;
        for (i, base) in [0x0BE4_54C0, 0x0BE4_54E0].into_iter().enumerate() {
            let wrapper = 0x30000 + 0x100 * i;
            mem.put_u64(mem.g(base) + 16, wrapper as u64)?;
            mem.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            mem.put_u64(wrapper + 0x68, 0x40 + i as u64)?;
        }
        for (enable, mode, first, direct) in [(2, 0, 0x30, 0), (1, 1, 0x30, 0), (1, 0x101, 0x40, 0x44000)] {
            mem.put_u8(mem.g(0x0A91_8A06), enable)?;
            mem.put_u32(mem.g(0x0BF0_BFC0), mode)?;
            mem.put_u64(mem.g(0x0BEF_BC58), direct)?;
            after_cascades(&mem, &mut tables)?;
            let final_record = if direct == 0 { 0x35 } else { direct as usize };
            for compute in [false, true] {
                for (i, value) in [0x11, 0x11, first, first + 1, 0x32, 0x33, 0x34, final_record].into_iter().enumerate() {
                    check(&tables, compute, SlotClass::C0, i + 1, value);
                }
            }
        }
        Ok(())
    }
}
