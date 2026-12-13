//! Type 17 grid requests at 0249AE52/6D/88, selected by 0249CCB0.
//! Selection is read-only. The clear path still requires 061545E0 with
//! (grid, context, origin_word, origin_byte, primary) before clearing extra.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const LANES: u32 = 0x0DC9_0A84;
const TIMES: u32 = 0x0DC9_0AA4;
const GRIDS: u32 = 0x0DC8_B0D0;
const INPUTS: u32 = 0x0DC8_B570;

#[derive(Debug)]
pub(super) struct Grid {
    pub(super) primary: usize,
    pub(super) extra: usize,
    pub(super) grid: usize,
    pub(super) extent: [u32; 2],
    pub(super) groups: [u32; 3],
    pub(super) variation: u32,
    pub(super) source: Source,
}

#[derive(Debug)]
pub(super) enum Source {
    ClearExtra {
        origin_word: u32,
        origin_byte: u8,
    },
    Interpolate {
        inputs: [Input; 2],
        params: [u8; 128],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Input {
    pub(super) lane: u32,
    pub(super) wrapper: usize,
    pub(super) texture: usize,
    pub(super) sampled: usize,
}

fn input(m: &dyn TitleMemory, i: usize, lane: u32) -> Result<Input> {
    ensure!(
        lane < 0xF0 / 0x30,
        "water grid {i} invalid input lane {lane}"
    );
    let wrapper = m.u64_at(m.global(INPUTS) + i * 0xF0 + lane as usize * 0x30)? as usize;
    ensure!(wrapper != 0, "water grid {i} lane {lane} missing wrapper");
    let texture = m.u64_at(wrapper.checked_add(8).context("water wrapper overflow")?)? as usize;
    ensure!(texture != 0, "water grid {i} lane {lane} missing texture");
    let sampled = m.u64_at(
        texture
            .checked_add(0x28)
            .context("water texture overflow")?,
    )? as usize;
    Ok(Input {
        lane,
        wrapper,
        texture,
        sampled,
    })
}

fn blend(tick: u32, start: u32, end: u32) -> f32 {
    // CD8C..CDA6 zero-extends the two dword differences before conversion.
    // MINSS(1, ratio) preserves the second operand even for 0/0.
    let ratio = tick.wrapping_sub(start) as f32 / end.wrapping_sub(start) as f32;
    if ratio > 1.0 { 1.0 } else { ratio }
}

pub(super) fn select(m: &dyn TitleMemory, i: usize) -> Result<Grid> {
    ensure!(i < 3, "invalid type 17 water grid {i}");
    let primary = m.u64_at(m.global(0x0BF6_8DA8) + i * 8)? as usize;
    let extra = m.u64_at(m.global(0x0BF6_8DE0) + i * 8)? as usize;
    let grid = m.global(GRIDS) + i * 0x90;
    let width = m.u32_at(grid + 0x10)?;
    let height = m.u32_at(grid + 0x14)?;
    let a = m.u32_at(m.global(LANES))?;
    let b = m.u32_at(m.global(LANES) + 4)?;
    let tick = m.u32_at(m.global(LANES) + 8)?;
    let (variation, groups, source) = if (a & b) == u32::MAX || tick == 0 {
        let source = Source::ClearExtra {
            origin_word: m.u32_at(m.global(0x0D83_6A88))?,
            origin_byte: m.u8_at(m.global(0x0A8F_D07E))?,
        };
        (10, [width.div_ceil(8), height.div_ceil(8), 1], source)
    } else {
        let area = width
            .checked_mul(height)
            .context("water grid area overflow")?;
        let (inputs, factor) = match (a, b) {
            (u32::MAX, lane) | (lane, u32::MAX) => ([input(m, i, lane)?; 2], 0.0),
            _ => {
                let inputs = [input(m, i, a)?, input(m, i, b)?];
                let start = m.u32_at(m.global(TIMES) + a as usize * 12)?;
                let end = m.u32_at(m.global(TIMES) + b as usize * 12)?;
                (inputs, blend(tick, start, end))
            }
        };
        let mut params = [0; 128];
        params[8..12].copy_from_slice(&width.to_le_bytes());
        params[0x78..0x7C].copy_from_slice(&factor.to_le_bytes());
        (
            9,
            [area.div_ceil(64), 1, 1],
            Source::Interpolate { inputs, params },
        )
    };
    Ok(Grid {
        primary,
        extra,
        grid,
        extent: [width, height],
        groups,
        variation,
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn setup(a: u32, b: u32, tick: u32) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_8DB8), 0x1234)?;
        m.put_u64(m.g(0x0BF6_8DF0), 0x5678)?;
        m.put_u32(m.g(0x0DC8_B200), 17)?;
        m.put_u32(m.g(0x0DC8_B204), 9)?;
        m.put_u32(m.g(LANES), a)?;
        m.put_u32(m.g(LANES) + 4, b)?;
        m.put_u32(m.g(LANES) + 8, tick)?;
        Ok(m)
    }

    fn install(m: &mut FakeMemory, lane: u32, time: u32) -> Result<Input> {
        let wrapper = 0x10000 + lane as usize * 0x1000;
        let texture = wrapper + 0x100;
        let sampled = texture + 0x200;
        m.put_u64(m.g(0x0DC8_B750) + lane as usize * 0x30, wrapper as u64)?;
        m.put_u64(wrapper + 8, texture as u64)?;
        m.put_u64(texture + 0x28, sampled as u64)?;
        m.put_u32(m.g(TIMES) + lane as usize * 12, time)?;
        Ok(Input {
            lane,
            wrapper,
            texture,
            sampled,
        })
    }

    #[test]
    fn missing_pair_or_zero_tick_preserves_origin_request() -> Result<()> {
        for (a, b, tick) in [(u32::MAX, u32::MAX, 1), (2, 1, 0)] {
            let mut m = setup(a, b, tick)?;
            m.put_u32(m.g(0x0D83_6A88), 0xABCD_1234)?;
            m.put_u8(m.g(0x0A8F_D07E), 0x82)?;
            let g = select(&m, 2)?;
            assert_eq!(g.grid, m.g(0x0DC8_B1F0));
            assert_eq!((g.primary, g.extra), (0x1234, 0x5678));
            assert_eq!(g.extent, [17, 9]);
            assert_eq!((g.variation, g.groups), (10, [3, 2, 1]));
            assert!(matches!(
                g.source,
                Source::ClearExtra {
                    origin_word: 0xABCD_1234,
                    origin_byte: 0x82
                }
            ));
        }
        Ok(())
    }

    #[test]
    fn either_single_lane_is_repeated_without_time_division() -> Result<()> {
        for (a, b) in [(u32::MAX, 3), (3, u32::MAX)] {
            let mut m = setup(a, b, 7)?;
            let single = install(&mut m, 3, 7)?;
            let Source::Interpolate { inputs, params } = select(&m, 2)?.source else {
                panic!("expected interpolation")
            };
            assert_eq!(inputs, [single; 2]);
            let mut expected = [0; 128];
            expected[8] = 17;
            assert_eq!(params, expected);
        }
        Ok(())
    }

    #[test]
    fn ordered_inputs_and_wrapping_time_deltas() -> Result<()> {
        let mut m = setup(4, 1, 1)?;
        let first = install(&mut m, 4, u32::MAX - 2)?;
        let second = install(&mut m, 1, 13)?;
        let g = select(&m, 2)?;
        assert_eq!((g.variation, g.groups), (9, [3, 1, 1]));
        let Source::Interpolate { inputs, params } = g.source else {
            panic!("expected interpolation")
        };
        assert_eq!(inputs, [first, second]);
        let mut expected = [0; 128];
        expected[8] = 17;
        expected[0x78..0x7C].copy_from_slice(&0.25f32.to_le_bytes());
        assert_eq!(params, expected);
        assert_eq!(blend(4, 5, 6), 1.0);
        assert!(blend(5, 5, 5).is_nan());
        Ok(())
    }
}
