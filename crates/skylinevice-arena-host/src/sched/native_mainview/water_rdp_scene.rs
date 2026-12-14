//! 016523F0 publishes the row 22 scene textures and the active rotating record.
use super::water_inputs;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const ENABLED: u32 = 0x0BF6_9648;
const DEFAULT: u32 = 0x0E76_9EF0;
const ROTATING: u32 = 0x0BF6_9608;
const ROTATING_ID: u32 = 0x0BF6_9600;
const TEXTURES: [(u32, u32, usize); 4] = [
    (0x0BF6_95F8, 0x0BF6_9620, 0x248),
    (0x0BF6_95FC, 0x0BF6_9620, 0x018),
    (0x0BF6_95FA, 0x0BF6_9638, 0x248),
    (0x0BF6_95FE, 0x0BF6_9638, 0x018),
];

fn field(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing water scene root at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("water scene field overflow")?;
    address
        .checked_add(7)
        .context("water scene pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

pub(super) fn texture(mem: &dyn TitleMemory, active: bool, semantic: u32) -> Result<usize> {
    let &(_, root, offset) = TEXTURES
        .iter()
        .find(|r| r.0 == semantic)
        .context("unknown water scene semantic")?;
    if active {
        field(mem, mem.global_ptr(root)?, offset)
    } else {
        mem.global_ptr(DEFAULT)
    }
}

pub(super) fn active(mem: &dyn TitleMemory, tls: usize) -> Result<bool> {
    Ok(mem.u8_at(mem.global(ENABLED) + water_inputs::parity(mem, tls)?)? != 0)
}

pub(super) fn publish(mem: &dyn TitleMemory, tls: usize, tables: &mut BindTables) -> Result<()> {
    let active = active(mem, tls)?;
    for (semantic, _, _) in TEXTURES {
        let texture = texture(mem, active, semantic)?;
        let record = if texture == 0 {
            0
        } else {
            field(mem, texture, 0x28)?
        };
        let id = mem.u16_at(mem.global(semantic))?;
        tables.bind(
            Route::GraphicsOnly,
            SlotClass::C0,
            id,
            Bound::record(record),
        )?;
    }
    // 01652DA5..01652E07 leaves the existing C3 slot intact when inactive.
    if active {
        let record = water_inputs::rotating_shell(mem, tls, ROTATING)?;
        let id = mem.u16_at(mem.global(ROTATING_ID))?;
        tables.bind(
            Route::GraphicsOnly,
            SlotClass::C3,
            id,
            Bound::record(record),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;

    fn fixture() -> Result<(FakeMemory, BindTables)> {
        let mut mem = FakeMemory::default();
        let mut tables = BindTables::new(true);
        for (slot, semantic) in [
            (1, 0x0BF6_95F8),
            (2, 0x0BF6_95FC),
            (3, 0x0BF6_95FA),
            (4, 0x0BF6_95FE),
            (5, ROTATING_ID),
        ] {
            let id: u16 = slot << 2;
            mem.write(mem.g(semantic), &id.to_le_bytes())?;
            let class = if slot == 5 {
                SlotClass::C3
            } else {
                SlotClass::C0
            };
            tables.bind(Route::Graphics, class, id, Bound::record(99))?;
        }
        Ok((mem, tables))
    }

    fn check(tables: &BindTables, words: [usize; 5]) {
        for (i, word) in words.into_iter().enumerate() {
            let class = if i == 4 { SlotClass::C3 } else { SlotClass::C0 };
            assert_eq!(tables.gfx.get(class, i + 1).unwrap().word(), word);
            assert_eq!(
                tables
                    .compute
                    .as_ref()
                    .unwrap()
                    .get(class, i + 1)
                    .unwrap()
                    .word(),
                99
            );
        }
    }

    #[test]
    fn active_selects_four_textures_and_direct_rotating_record() -> Result<()> {
        let (mut mem, mut tables) = fixture()?;
        mem.put_u8(mem.g(ENABLED), 2)?;
        mem.put_u64(mem.g(0x0BF6_9620), 0x20000)?;
        mem.put_u64(mem.g(0x0BF6_9638), 0x30000)?;
        for (address, texture, record) in [
            (0x20248, 0x40000, 11),
            (0x20018, 0x50000, 22),
            (0x30248, 0x60000, 33),
        ] {
            mem.put_u64(address, texture)?;
            mem.put_u64(texture as usize + 0x28, record)?;
        }
        mem.put_u64(mem.g(ROTATING), 0x70000)?;
        mem.put_u32(mem.g(0x0E7C_53BC), 1)?;
        mem.put_u64(0x70008, 0x80000)?;
        mem.put_u64(0x80028, 55)?;
        publish(&mem, TLS, &mut tables)?;
        check(&tables, [11, 22, 33, 0, 0x80000]);
        // Aliased IDs expose the stock publication order (FC precedes FA).
        mem.write(mem.g(0x0BF6_95FA), &(2u16 << 2).to_le_bytes())?;
        publish(&mem, TLS, &mut tables)?;
        check(&tables, [11, 33, 33, 0, 0x80000]);
        Ok(())
    }

    #[test]
    fn inactive_uses_default_and_preserves_c3_without_touching_scene_roots() -> Result<()> {
        let (mut mem, mut tables) = fixture()?;
        mem.put_u8(mem.g(ENABLED), 1)?;
        mem.put_u32(mem.g(0x0BF5_F4F4), 1)?;
        mem.put_u64(mem.g(DEFAULT), 0x20000)?;
        mem.put_u64(0x20028, 77)?;
        publish(&mem, TLS, &mut tables)?;
        check(&tables, [77, 77, 77, 77, 99]);
        mem.put_u64(mem.g(DEFAULT), 0)?;
        publish(&mem, TLS, &mut tables)?;
        check(&tables, [0, 0, 0, 0, 99]);
        Ok(())
    }
}
