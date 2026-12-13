//! Water depth view routing at 06513668..0651370A. Keep the callback
//! branch separate from the stock vehicle_water_stencil (FC34F08B) lookup.
use super::water_depth::View;
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Selection {
    Callback { token: u64, args: [u64; 2] },
    Other(u8),
    Empty,
    Vehicle { batch: usize, draw_count: u32 },
}

fn draw_count(m: &dyn TitleMemory, batch: usize) -> Result<u32> {
    // 06513B9F..06513BBE. Read the packed triangle count as unaligned
    // little-endian bytes. The alternate record already counts draw elements.
    let packed = m.u64_at(batch.checked_add(0x40).context("water batch overflow")?)? as usize;
    if packed != 0 {
        let word = m.u32_at(
            packed
                .checked_add(0xA)
                .context("water packed count overflow")?,
        )?;
        return Ok(3 * (word & 0x7F_FFFF));
    }
    let direct = m.u64_at(batch + 0x10)? as usize;
    ensure!(
        direct != 0,
        "water depth batch {batch:#x} lacks draw count record"
    );
    m.u32_at(direct.checked_add(8).context("water draw count overflow")?)
}

fn select_with(
    m: &dyn TitleMemory,
    index: u32,
    view: &View,
    lookup: impl FnOnce(usize, u32) -> usize,
) -> Result<Selection> {
    if view.token != 0 {
        let row = m
            .global(0x0BF6_9980)
            .checked_add(index as usize * 0x70)
            .context("water depth callback address overflow")?;
        row.checked_add(0x68)
            .context("water depth callback span overflow")?;
        return Ok(Selection::Callback {
            token: view.token,
            args: [m.u64_at(row + 0x58)?, m.u64_at(row + 0x60)?],
        });
    }
    if view.flag != 1 {
        return Ok(Selection::Other(view.flag));
    }
    let batch = lookup(view.scene, 5);
    if batch == 0 {
        return Ok(Selection::Empty);
    }
    Ok(Selection::Vehicle {
        batch,
        draw_count: draw_count(m, batch)?,
    })
}

pub(super) fn select(m: &ImageMemory, index: u32, view: &View) -> Result<Selection> {
    select_with(m, index, view, |scene, slot| {
        // SAFETY: this is the unchanged retail CPU selector on the title
        // worker, with the current view's scene and the original SysV ABI.
        // Leave the 06391E10 collection, callbacks and drawing to the consumer.
        unsafe {
            let lookup: unsafe extern "sysv64" fn(usize, u32) -> usize =
                std::mem::transmute(m.global(0x062E_4E80));
            lookup(scene, slot)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn vehicle() -> View {
        View {
            origin: [0.; 4],
            min: [0.; 4],
            max: [0.; 4],
            flag: 1,
            scene: 0x1_1234_5678,
            token: 0,
        }
    }

    #[test]
    fn callback_precedes_vehicle_and_other_flags_do_not_select() -> Result<()> {
        let mut m = FakeMemory::default();
        let row = m.g(0x0BF6_9980) + 2 * 0x70;
        let args = [0xAABB_CCDD_EEFF_1122, 0xFFFF_0000_1111_1234];
        m.put_u64(row + 0x58, args[0])?;
        m.put_u64(row + 0x60, args[1])?;
        let mut view = vehicle();
        view.token = 1 << 48;
        assert_eq!(
            select_with(&m, 2, &view, |_, _| unreachable!())?,
            Selection::Callback {
                token: view.token,
                args
            }
        );
        view.token = 0;
        view.flag = 0x81;
        assert_eq!(
            select_with(&m, 2, &view, |_, _| unreachable!())?,
            Selection::Other(0x81)
        );
        Ok(())
    }

    #[test]
    fn stock_slot_five_preserves_empty_and_both_count_forms() -> Result<()> {
        let mut m = FakeMemory::default();
        let view = vehicle();
        assert_eq!(
            select_with(&m, 0, &view, |scene, slot| {
                assert_eq!((scene, slot), (view.scene, 5));
                0
            })?,
            Selection::Empty
        );
        let batch = 0x10000;
        m.put_u64(batch + 0x10, 0x20000)?;
        m.put_u32(0x20008, 0x8000_0042)?;
        m.put_u64(batch + 0x40, 0x30000)?;
        m.put_u32(0x3000A, 0xFF80_0007)?;
        let select = |m: &FakeMemory| select_with(m, 0, &view, |_, _| batch);
        assert_eq!(
            select(&m)?,
            Selection::Vehicle {
                batch,
                draw_count: 21
            }
        );
        m.put_u32(0x3000A, 0)?;
        assert_eq!(
            select(&m)?,
            Selection::Vehicle {
                batch,
                draw_count: 0
            }
        );
        m.put_u64(batch + 0x40, 0)?;
        assert_eq!(
            select(&m)?,
            Selection::Vehicle {
                batch,
                draw_count: 0x8000_0042
            }
        );
        Ok(())
    }
}
