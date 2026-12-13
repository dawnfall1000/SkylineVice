//! Active water frame constants, ELF 06511D4A..06511EA0 and 0651485A..0651489B.
use crate::native_geometry::{
    md5::{CELLS, DIRTY_MASKS},
    title_mem::{LaneSlot, TitleMemory, tls},
};
use anyhow::{Context, Result, ensure};

const SCENE: u32 = 0x0BE8_5980;
const PARITY: u32 = 0x0BED_0A50;
const FRAME_ROWS: u32 = 0x0C03_5430;
const STRIDE: usize = 0x290;
const DIRTY: u8 = 0x20;

pub(super) fn update(mem: &mut dyn TitleMemory, tls: usize) -> Result<()> {
    ensure!(tls >= tls::STACK, "missing TLS for water frame");
    let at = LaneSlot::read(mem, tls)?;
    let index = at.slot();
    ensure!(index < CELLS, "water frame row {index} out of range");
    let parity = mem.u32_at(mem.global(PARITY))?;
    ensure!(parity <= 1, "invalid water scene parity {parity}");

    // The alternate scene row selects one of two vectors in the shared header.
    let scene = mem.global(SCENE);
    let flags = scene.checked_add(0x61b0 + (parity as usize ^ 1) * 0x3360)
        .context("water scene flags overflow")?;
    let alternate = mem.u8_at(flags)? & 0x20 != 0;
    let src = scene.checked_add(0x1250 + 16 * usize::from(alternate))
        .context("water vector overflow")?;
    let dst = mem.global(FRAME_ROWS).checked_add(STRIDE * index + 0x170)
        .context("water frame address overflow")?;
    let masks = mem.global(DIRTY_MASKS);
    masks.checked_add(3 * CELLS * 4 - 1).context("water dirty masks overflow")?;
    dst.checked_add(15).context("water frame span overflow")?;
    let mut vector = [0; 16];
    mem.read(src, &mut vector)?;
    mem.write(dst, &vector)?;
    for i in 0..3 * CELLS {
        if at.stack != 1 || i % CELLS == index {
            mem.or_u8(masks + 4 * i, DIRTY)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;

    #[test]
    fn alternate_scene_selects_vector_and_stack_selects_dirty_scope() -> Result<()> {
        for (parity, lane, stack, row, expected) in [(0, 3, 1, 4, 0x82), (1, 2, 0, 2, 0x17), (1, 0, 2, 2, 0x17)] {
            let mut mem = FakeMemory::default();
            mem.put_u8(TLS - tls::LANE, lane)?;
            mem.put_u8(TLS - tls::STACK, stack)?;
            mem.put_u32(mem.g(PARITY), parity)?;
            let scene = mem.g(SCENE);
            mem.put_u8(scene + 0x61b0, 0xdf)?;
            mem.put_u8(scene + 0x9510, 0x21)?;
            mem.write(scene + 0x1250, &[0x17; 16])?;
            mem.write(scene + 0x1260, &[0x82; 16])?;
            let start = mem.g(FRAME_ROWS);
            let mut frames = [0x55; STRIDE * CELLS];
            mem.write(start, &frames)?;
            let masks = mem.g(DIRTY_MASKS);
            for i in 0..15 {
                mem.put_u32(masks + 4 * i, 0xabcd_ef80 | i as u32)?;
            }
            update(&mut mem, TLS)?;
            frames[row * STRIDE + 0x170..row * STRIDE + 0x180].fill(expected);
            let mut actual = [0; STRIDE * CELLS];
            mem.read(start, &mut actual)?;
            assert_eq!(actual, frames);
            for i in 0..15 {
                let bit = if stack == 1 && ![4, 9, 14].contains(&i) { 0 } else { 0x20 };
                assert_eq!(mem.u32_at(masks + 4 * i)?, 0xabcd_ef80 | i as u32 | bit);
            }
        }
        Ok(())
    }

    #[test]
    fn invalid_addresses_leave_frame_and_masks_untouched() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(update(&mut mem, 0).is_err());
        mem.put_u8(TLS - tls::LANE, 4)?;
        mem.put_u8(TLS - tls::STACK, 1)?;
        let before = mem.bytes.clone();
        assert!(update(&mut mem, TLS).is_err());
        assert_eq!(mem.bytes, before);
        mem.put_u8(TLS - tls::LANE, 0)?;
        mem.put_u32(mem.g(PARITY), 2)?;
        let before = mem.bytes.clone();
        assert!(update(&mut mem, TLS).is_err());
        assert_eq!(mem.bytes, before);
        Ok(())
    }
}
