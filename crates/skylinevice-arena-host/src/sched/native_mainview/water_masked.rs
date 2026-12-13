//! 0249E72A..0249E783, after the optional primary updates to grids 3..5.
//! This list is a snapshot. Only the producer can clear grid+C after dispatch.
use super::water_ocean::{self, Ocean};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

pub(super) struct Update {
    pub index: usize,
    pub grid: usize,
    pub ocean: Result<Ocean>,
}

pub(super) struct Snapshot {
    pub scene: usize,
    pub flags: u32,
    pub last: u32,
    pub mask: u32,
    pub updates: Vec<Update>,
}

pub(super) fn snapshot(m: &dyn TitleMemory) -> Result<Snapshot> {
    // 0249AA97..AAD9 uses the opposite parity unconditionally.
    let slot = 1u32
        .checked_sub(m.u32_at(m.global(0x0BF5_F4F4))?)
        .context("water scene parity")?;
    let owner = m.global_ptr(0x0B3D_31E0 + 24 * slot)?;
    ensure!(owner != 0, "missing water scene owner {slot}");
    let scene = m.u64_at(
        owner
            .checked_add(0x38)
            .context("water scene owner overflow")?,
    )? as usize;
    ensure!(
        scene != 0 && scene.checked_add(0x44168C).is_some(),
        "invalid water scene {scene:#x}"
    );
    let flags = m.u32_at(scene + 0x441688)?;
    let last = m.u32_at(scene + 0x44130C)?;
    let mask = m.u32_at(scene + 0x441310)?;
    let mut updates = Vec::new();
    if flags & 8 != 0 {
        // Six 0x90-byte grids precede the scene state. Do not index beyond
        // their storage when inspecting an unpublished scene.
        ensure!(last < 6, "water grid index {last} outside grid storage");
        let word = m.u32_at(m.global(0x0D83_6A88))?;
        for index in 0..=last as usize {
            if mask & (1 << index) == 0 {
                continue;
            }
            let grid = scene + 0x440F10 + index * 0x90;
            let ocean = m
                .u8_at(m.global(0x0A8F_D07E))
                .and_then(|byte| water_ocean::select(m, grid, word, byte, 0));
            updates.push(Update { index, grid, ocean });
        }
    }
    Ok(Snapshot {
        scene,
        flags,
        last,
        mask,
        updates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn opposite_scene_inclusive_mask_and_independent_failures() -> Result<()> {
        let mut m = FakeMemory::default();
        let scene = 0x20000;
        m.put_u64(m.g(0x0B3D_31F8), 0x10000)?;
        m.put_u64(0x10038, scene as u64)?;
        m.put_u32(scene + 0x441688, 8)?;
        m.put_u32(scene + 0x44130C, 2)?;
        m.put_u32(scene + 0x441310, 0b1101)?;
        let grid = scene + 0x440F10 + 2 * 0x90;
        m.put_u64(grid, 0x30000)?;
        m.put_u32(0x3000C, 2)?;
        m.put_u32(grid + 12, 1)?;
        m.put_u64(grid + 0x88, 123)?;
        let s = snapshot(&m)?;
        assert_eq!(s.updates.len(), 2);
        assert!(s.updates[0].ocean.is_err());
        let u = &s.updates[1];
        assert_eq!((u.index, u.grid), (2, grid));
        let out = u.ocean.as_ref().unwrap().dispatches.last().unwrap();
        assert_eq!(out.variation, 4);
        assert_eq!(out.storage[1], (0x0B17_758A, 123));
        assert_eq!(m.u32_at(grid + 12)?, 1);
        m.put_u32(scene + 0x44130C, 6)?;
        assert!(snapshot(&m).is_err());
        m.put_u32(scene + 0x441688, 0)?;
        assert!(snapshot(&m)?.updates.is_empty());
        Ok(())
    }
}
