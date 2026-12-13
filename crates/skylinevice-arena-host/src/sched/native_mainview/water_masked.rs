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
    pub owner_slot: usize,
    pub driver: Driver,
    pub flags: u32,
    pub last: u32,
    pub mask: u32,
    pub updates: Vec<Update>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Driver {
    Reset,
    Alternate,
    Publish(u32),
}

// 0249DC0F..DCAC filters the pending lane before the simulation.
// 0249DCF9 splits the alternate work from the 0249E0EC publication.
fn driver(m: &dyn TitleMemory, owner: usize, lane: usize) -> Result<Driver> {
    let desired = m.u32_at(
        owner
            .checked_add(0x10 + lane * 4)
            .context("water desired flags")?,
    )?;
    let pending = m.u32_at(owner + 8 + lane * 4)?;
    if desired & !pending & 3 != 0 {
        return Ok(Driver::Reset);
    }
    let timer = m.u8_at(m.global(0x0BF6_DB84))?;
    if timer & 1 != 0 && m.u8_at(m.global(0x0B17_76A8))? & 1 != 0 {
        let age = m
            .u32_at(m.global(0x0E79_9610))?
            .wrapping_sub(m.u32_at(m.global(0x0BF6_DB88))?) as i32;
        if age >= 0x1389 {
            return Ok(Driver::Reset);
        }
    }
    if m.u8_at(m.global(0x0BF6_D774) + lane * 0x1e0)? != 0 {
        return Ok(Driver::Alternate);
    }
    Ok(Driver::Publish(pending))
}

pub(super) fn snapshot(m: &dyn TitleMemory, tls: usize) -> Result<Snapshot> {
    // At 0249AA91 a primary thread branches to 0249B1DB. Only the
    // fourth argument always uses opposite parity.
    let slot = super::water_inputs::parity(m, tls)?;
    let owner = m.global_ptr(0x0B3D_31E0 + 24 * slot as u32)?;
    ensure!(owner != 0, "missing water scene owner {slot}");
    let lane = 1u32
        .checked_sub(m.u32_at(m.global(0x0BF5_F4F4))?)
        .context("water driver parity")? as usize;
    let driver = driver(m, owner, lane)?;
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
    if matches!(driver, Driver::Publish(value) if value & 8 != 0) {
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
        owner_slot: slot,
        driver,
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
    fn primary_owner_and_driver_lane_are_independent() -> Result<()> {
        let mut m = FakeMemory::default();
        let tls = 0x50000;
        for i in 0..2 {
            let owner = 0x10000 + i * 0x100;
            m.put_u64(m.g(0x0B3D_31E0 + i * 24), owner as u64)?;
            m.put_u64(owner as usize + 0x38, 0x20000)?;
            m.put_u32(owner as usize + 12, 1 + i)?;
        }
        let s = snapshot(&m, tls)?;
        assert_eq!((s.owner_slot, s.driver), (0, Driver::Publish(1)));
        m.put_u8(m.g(0x0BF6_3C92), 1)?;
        let s = snapshot(&m, tls)?;
        assert_eq!((s.owner_slot, s.driver), (1, Driver::Publish(2)));
        m.put_u8(m.g(0x0BF6_D954), 1)?;
        assert_eq!(snapshot(&m, tls)?.driver, Driver::Alternate);
        m.put_u32(0x10114, 1)?;
        assert_eq!(snapshot(&m, tls)?.driver, Driver::Reset);
        Ok(())
    }

    #[test]
    fn opposite_scene_inclusive_mask_and_independent_failures() -> Result<()> {
        let mut m = FakeMemory::default();
        let tls = 0x50000;
        m.put_u8(
            tls - crate::native_geometry::title_mem::tls::THREAD_FLAGS,
            2,
        )?;
        m.put_u32(0x1000C, 8)?;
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
        let s = snapshot(&m, tls)?;
        assert_eq!(s.updates.len(), 2);
        assert!(s.updates[0].ocean.is_err());
        let u = &s.updates[1];
        assert_eq!((u.index, u.grid), (2, grid));
        let out = u.ocean.as_ref().unwrap().dispatches.last().unwrap();
        assert_eq!(out.variation, 4);
        assert_eq!(out.storage[1], (0x0B17_758A, 123));
        assert_eq!(m.u32_at(grid + 12)?, 1);
        m.put_u32(scene + 0x44130C, 6)?;
        assert!(snapshot(&m, tls).is_err());
        m.put_u32(0x1000C, 0)?;
        assert!(snapshot(&m, tls)?.updates.is_empty());
        Ok(())
    }
}
