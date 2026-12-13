//! 0249E635..0249E71F selects grids 3..5 before the masked updates.
//! The caller owns the publish gate and clears grid flags after dispatch.
use super::{water_masked::Update, water_ocean};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};

pub(super) fn select(m: &dyn TitleMemory, scene: usize, last: u32) -> Result<Vec<Update>> {
    ensure!(
        scene != 0 && scene.checked_add(0x441388).is_some(),
        "invalid outer water scene {scene:#x}"
    );
    let first = m.u32_at(scene + 0x441308)?.wrapping_add(3);
    let mut updates = Vec::with_capacity(3);
    for i in 3u32..=5 {
        if last < i && first > i {
            continue;
        }
        let index = i as usize;
        let grid = scene + 0x440F10 + index * 0x90;
        let ocean = (|| {
            let word = m.u32_at(m.global(0x0D83_6A88))?;
            let byte = if i == 5 {
                0
            } else {
                m.u8_at(m.global(0x0A8F_D07E))?
            };
            // A null slot selects the grid's own output pair in 00226B04.
            let primary = m.u64_at(scene + 0x441320 + (index - 3) * 0x30)? as usize;
            water_ocean::select(m, grid, word, byte, primary)
        })();
        updates.push(Update { index, grid, ocean });
    }
    Ok(updates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x20000;

    #[test]
    fn unsigned_endpoints_select_both_sides_of_the_gap() -> Result<()> {
        let mut m = FakeMemory::default();
        for (first, last, expected) in [
            (0, 2, vec![3, 4, 5]),
            (1, 2, vec![4, 5]),
            (2, 3, vec![3, 5]),
            (3, 2, vec![]),
            (3, 4, vec![3, 4]),
            (3, 5, vec![3, 4, 5]),
            (u32::MAX - 3, 2, vec![]),
            (u32::MAX - 2, 2, vec![3, 4, 5]),
        ] {
            m.put_u32(SCENE + 0x441308, first)?;
            let updates = select(&m, SCENE, last)?;
            assert_eq!(
                updates.iter().map(|u| u.index).collect::<Vec<_>>(),
                expected,
                "first={first} last={last}"
            );
        }
        Ok(())
    }

    #[test]
    fn final_grid_suppresses_only_the_origin_byte_and_preserves_primary() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0D83_6A88), 123)?;
        m.put_u8(m.g(0x0A8F_D07E), 1)?;
        m.put_u32(0x3000C, 2)?;
        for i in 3..=5 {
            m.put_u64(SCENE + 0x440F10 + i * 0x90, 0x30000)?;
        }
        m.put_u64(SCENE + 0x441320, 0x40000)?;
        m.put_u64(SCENE + 0x441380, 0x50000)?;
        let updates = select(&m, SCENE, 2)?;
        assert_eq!(updates.len(), 3);
        for (update, primary) in updates.into_iter().zip([0x40000, 0, 0x50000]) {
            let ocean = update.ocean?;
            assert_eq!(&ocean.constants[..4], &123f32.to_le_bytes());
            assert_eq!(ocean.dispatches[0].variation == 0, update.index != 5);
            let final_step = ocean.dispatches.last().unwrap();
            if primary == 0 {
                assert_eq!(final_step.variation, 4);
            } else {
                assert_eq!(final_step.variation, 3);
                assert_eq!(final_step.storage, [(0x0B17_758A, primary)]);
            }
        }
        let grid5 = SCENE + 0x440F10 + 5 * 0x90;
        m.put_u32(grid5 + 0xC, 1)?;
        let update = select(&m, SCENE, 2)?.pop().unwrap();
        assert_eq!(update.grid, grid5);
        assert_eq!(update.ocean?.dispatches[0].variation, 0);
        Ok(())
    }
}
