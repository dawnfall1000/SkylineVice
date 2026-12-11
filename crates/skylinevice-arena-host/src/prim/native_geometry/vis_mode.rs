//! S4 MP-2: the visibility-buffer mode table pinned to 0 (direct draw).
//!
//! `0411BC30` (stock, game-core effect registration + typed-grid roots) initialises
//! `g_RetailVisibilityModeByThread` (`xmmword_E3D1D30`, 4 x u32) to -1. A post-hook at
//! its return site `0411BC0A` stores 0 into the four entries. This is a data
//! initialisation of an engine cell, not a guard. The ported readers never branch on
//! the table: their mode 1/2 arms are not ported ([`mode_for`] is constant 0 and logs
//! once if the title cell ever holds another value).

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;

use super::title_mem::{ImageMemory, TitleMemory};

/// `g_RetailVisibilityModeByThread` (ELF VA).
pub(crate) const VISIBILITY_MODE_TABLE: u32 = 0x0E3D_1D30;
/// Return site of `0411BC30` inside `PrepareRetailVisibilityOuterSemantics 0411BBE0`.
pub(crate) const PIN_SITE: u32 = 0x0411_BC0A;
pub(crate) const LANES: usize = 4;

/// Stores `[0; 4]` into the mode table.
pub(crate) fn pin_zero(mem: &mut dyn TitleMemory) -> Result<()> {
    let table = mem.global(VISIBILITY_MODE_TABLE);
    for lane in 0..LANES {
        mem.put_u32(table + 4 * lane, 0)?;
    }
    Ok(())
}

pub(crate) fn read_table(mem: &dyn TitleMemory) -> Result<[u32; LANES]> {
    let table = mem.global(VISIBILITY_MODE_TABLE);
    let mut out = [0; LANES];
    for (lane, v) in out.iter_mut().enumerate() {
        *v = mem.u32_at(table + 4 * lane)?;
    }
    Ok(out)
}

static NONZERO_LOGGED: AtomicBool = AtomicBool::new(false);

/// The mode a ported reader uses for `lane`: always 0. A nonzero title cell is logged
/// once (a writer we did not replace ran) and mode 0 is used anyway.
pub(crate) fn mode_for(mem: &dyn TitleMemory, lane: u8) -> u32 {
    if let Ok(table) = read_table(mem) {
        let cell = table[lane as usize % LANES];
        if cell != 0 && !NONZERO_LOGGED.swap(true, Ordering::Relaxed) {
            eprintln!(
                "SkylineVice native geometry: visibility mode table lane {lane} = {cell:#x} (expected 0 after the 0411BC0A pin); mode 0 is used"
            );
        }
    }
    0
}

/// Post-hook target for the installer at `0411BC0A` (runs after `0411BC30` returns).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_pin_visibility_mode_zero() {
    match ImageMemory::live().and_then(|mut mem| pin_zero(&mut mem)) {
        Ok(()) => eprintln!("SkylineVice native geometry: visibility mode table pinned to 0 at {PIN_SITE:08X}"),
        Err(error) => eprintln!("SkylineVice native geometry: visibility mode pin failed: {error:#}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[test]
    fn table_after_init_is_zero() {
        let mut mem = FakeMemory::default();
        // Stock 0411BC30 leaves -1 in every lane.
        let t = mem.g(VISIBILITY_MODE_TABLE);
        for lane in 0..LANES {
            mem.put_u32(t + 4 * lane, u32::MAX).unwrap();
        }
        // Neighbouring cells are untouched.
        mem.put_u32(t + 16, 0xAAAA_AAAA).unwrap();
        mem.put_u32(t - 4, 0xBBBB_BBBB).unwrap();
        pin_zero(&mut mem).unwrap();
        assert_eq!(read_table(&mem).unwrap(), [0; LANES]);
        assert_eq!(mem.u32_at(t + 16).unwrap(), 0xAAAA_AAAA);
        assert_eq!(mem.u32_at(t - 4).unwrap(), 0xBBBB_BBBB);
    }

    #[test]
    fn readers_use_mode_zero_for_every_lane() {
        let mut mem = FakeMemory::default();
        pin_zero(&mut mem).unwrap();
        for lane in 0..4 {
            assert_eq!(mode_for(&mem, lane), 0);
        }
        // A stray writer (mode 2) still yields mode 0 for the ported readers.
        let t = mem.g(VISIBILITY_MODE_TABLE);
        mem.put_u32(t + 8, 2).unwrap();
        assert_eq!(mode_for(&mem, 2), 0);
    }
}
