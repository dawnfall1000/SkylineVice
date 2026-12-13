//! Water constants before the virtual RDP bindings, ELF 0164EED2..0164F1E9.
//! The broadcast arms at 0164FB1E..0164FCF3 update all five rotating rows.
use crate::native_geometry::{
    md5::{CELLS, DIRTY_MASKS},
    title_mem::{LaneSlot, TitleMemory, tls},
};
use anyhow::{Result, ensure};
use sv_prim::bind_tables::BindTables;

const FIRST: u32 = 0x0BED_22B8;
const SECOND: u32 = 0x0BED_22BC;
const ROWS: u32 = 0x0C03_2C40;
const STRIDE: usize = 0x7FC;

pub(super) fn publish(
    mem: &mut dyn TitleMemory,
    tls: usize,
    tables: &mut BindTables,
) -> Result<()> {
    ensure!(tls >= tls::STACK, "missing TLS for water RDP constants");
    let at = LaneSlot::read(mem, tls)?;
    let slots = if at.stack == 0 {
        0..CELLS
    } else {
        let slot = at.slot();
        ensure!(slot < CELLS, "water RDP row {slot} out of range");
        slot..slot + 1
    };
    let rows = mem.global(ROWS);
    let masks = mem.global(DIRTY_MASKS);
    for (source, offset, decrement) in [(FIRST, 0xC4, 0), (SECOND, 0xC8, 1)] {
        // The second subtract wraps in the integer register before CVTSI2SS.
        let value = (mem.u32_at(mem.global(source))? as i32).wrapping_sub(decrement) as f32;
        tables.mark_worker_dirty();
        for slot in slots.clone() {
            mem.put_f32(rows + STRIDE * slot + offset, value)?;
            for phase in 0..3 {
                mem.or_u32(masks + 4 * (slot + phase * CELLS), 0x08)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn selected_and_broadcast_preserve_other_constants_and_mask_bits() -> Result<()> {
        const TLS: usize = 0x20000;
        for (stack, second, expected) in [(1, i32::MIN, i32::MAX as f32), (0, 0, -1.0)] {
            let mut mem = FakeMemory::default();
            mem.put_u8(TLS - tls::LANE, 3)?;
            mem.put_u8(TLS - tls::STACK, stack)?;
            mem.put_u32(mem.g(FIRST), (-17i32) as u32)?;
            mem.put_u32(mem.g(SECOND), second as u32)?;
            let rows = mem.g(ROWS);
            let masks = mem.g(DIRTY_MASKS);
            for slot in 0..5 {
                mem.write(rows + STRIDE * slot + 0xC0, &[0xA5; 16])?;
            }
            for i in 0..15 {
                mem.put_u32(masks + 4 * i, 0xCAFE_0081 | ((i as u32) << 8))?;
            }
            let mut tables = BindTables::new(true);
            tables.gfx.take_dirty();
            tables.compute.as_mut().unwrap().take_dirty();
            publish(&mut mem, TLS, &mut tables)?;
            assert_eq!(tables.gfx.take_dirty(), (0, true));
            assert_eq!(tables.compute.as_mut().unwrap().take_dirty(), (0, true));
            assert_eq!(mem.u32_at(mem.g(SECOND))?, second as u32);
            for slot in 0..5 {
                let affected = stack == 0 || slot == 4;
                let mut want = [0xA5; 16];
                if affected {
                    want[4..8].copy_from_slice(&(-17f32).to_le_bytes());
                    want[8..12].copy_from_slice(&expected.to_le_bytes());
                }
                let mut got = [0; 16];
                mem.read(rows + STRIDE * slot + 0xC0, &mut got)?;
                assert_eq!(got, want);
                for i in [slot, slot + 5, slot + 10] {
                    let old = 0xCAFE_0081 | ((i as u32) << 8);
                    assert_eq!(
                        mem.u32_at(masks + 4 * i)?,
                        if affected { old | 8 } else { old }
                    );
                }
            }
        }
        Ok(())
    }
}
