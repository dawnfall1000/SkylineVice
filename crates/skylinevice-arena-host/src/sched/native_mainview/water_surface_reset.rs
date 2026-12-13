//! Type 17, 0249A790. Both scene calls precede the surface compute stages.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

const PRIMARY: u32 = 0x0D84_A1C0;
const SECONDARY: u32 = 0x0DA6_A910;
const FORCE_CLEAR: u32 = 0x0B17_76A9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Disturbance {
    Inactive,
    Clear(usize),
    Draw { wrapper: usize, count: u32 },
}

#[derive(Debug)]
pub(super) struct Plan {
    pub(super) scene: usize,
    pub(super) disturbance: Disturbance,
    pub(super) history: Vec<usize>,
}

fn plan(m: &dyn TitleMemory, scene: usize) -> Result<Plan> {
    // 06158465 snapshots this flag before disturbance selection.
    let reset = m.u8_at(scene + 0x2D1C0)? != 0;
    let disturbance = if m.u8_at(scene + 0x32)? != 1 {
        Disturbance::Inactive
    } else {
        let wrapper = m.u64_at(scene + 0x2D238)? as usize;
        let count = if m.u8_at(m.global(FORCE_CLEAR))? & 1 != 0 {
            0
        } else {
            // 06159B12..06159B3D uses signed remainder and sign-extends
            // the offset. A negative odd numerator selects the prior lane.
            let tick = m.u32_at(scene + 0x9D300)? as i32;
            let lane = tick.wrapping_add(1) % 2;
            let address = (scene + 0x2D2E4)
                .checked_add_signed(lane as isize * 0x38010)
                .context("surface disturbance lane overflow")?;
            m.u32_at(address)?
        };
        if count == 0 {
            Disturbance::Clear(wrapper)
        } else {
            Disturbance::Draw { wrapper, count }
        }
    };
    // 0615A73E..0615AA99 preserves physical bank order, including nulls.
    let mut history = Vec::new();
    if reset {
        for offset in [0x2D1E8, 0x2D1F0, 0x2D1F8] {
            history.push(m.u64_at(scene + offset)? as usize);
        }
    }
    Ok(Plan {
        scene,
        disturbance,
        history,
    })
}

pub(super) fn select(m: &dyn TitleMemory) -> Result<Option<[Plan; 2]>> {
    // 02496C1C and 02497311 gate the pair of calls at 02496C36/45.
    if m.u8_at(m.global(PRIMARY + 0x34))? == 0
        && m.u8_at(m.global(0x0E79_9700))? == 0
        && m.u8_at(m.global(0x0E75_86B2))? == 0
        && m.u8_at(m.global(0x0E79_9701))? == 0
    {
        return Ok(None);
    }
    Ok(Some([
        plan(m, m.global(PRIMARY))?,
        plan(m, m.global(SECONDARY))?,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn each_gate_selects_both_scenes_in_call_order() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(select(&m)?.is_none());
        for gate in [0x0D84_A1F4, 0x0E79_9700, 0x0E75_86B2, 0x0E79_9701] {
            m.put_u8(m.g(gate), 2)?;
            let [a, b] = select(&m)?.unwrap();
            assert_eq!([a.scene, b.scene], [m.g(PRIMARY), m.g(SECONDARY)]);
            m.put_u8(m.g(gate), 0)?;
        }
        Ok(())
    }

    #[test]
    fn history_preserves_nulls_and_is_independent_of_disturbance() -> Result<()> {
        let mut m = FakeMemory::default();
        let a = m.g(PRIMARY);
        let b = m.g(SECONDARY);
        m.put_u8(a + 0x34, 1)?;
        m.put_u8(a + 0x32, 2)?;
        m.put_u8(a + 0x2D1C0, 0x80)?;
        m.put_u64(a + 0x2D1E8, 0x1_0000_0001)?;
        m.put_u64(a + 0x2D1F8, 0x2_0000_0002)?;
        m.put_u8(b + 0x32, 1)?;
        let [first, second] = select(&m)?.unwrap();
        assert_eq!(first.disturbance, Disturbance::Inactive);
        assert_eq!(first.history, [0x1_0000_0001, 0, 0x2_0000_0002]);
        assert_eq!(second.disturbance, Disturbance::Clear(0));
        assert!(second.history.is_empty());
        Ok(())
    }

    #[test]
    fn signed_lane_and_force_bit_choose_clear_or_draw() -> Result<()> {
        let mut m = FakeMemory::default();
        let s = m.g(SECONDARY);
        let wrapper = 0x3_0000_0003;
        m.put_u8(s + 0x32, 1)?;
        m.put_u64(s + 0x2D238, wrapper as u64)?;
        m.put_u8(m.g(FORCE_CLEAR), 2)?;
        let base = s + 0x2D2E4;
        m.put_u32(base - 0x38010, 7)?;
        m.put_u32(base, 8)?;
        m.put_u32(base + 0x38010, 9)?;
        for (tick, count) in [(-2, 7), (-1, 8), (0, 9), (1, 8), (i32::MAX, 8)] {
            m.put_u32(s + 0x9D300, tick as u32)?;
            assert_eq!(
                plan(&m, s)?.disturbance,
                Disturbance::Draw { wrapper, count }
            );
        }
        m.put_u8(m.g(FORCE_CLEAR), 3)?;
        assert_eq!(plan(&m, s)?.disturbance, Disturbance::Clear(wrapper));
        Ok(())
    }
}
