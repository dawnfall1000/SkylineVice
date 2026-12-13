//! CPU item selection for the three arms of RunDeferredLightingFramePass.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Item {
    pub source: usize,
    pub lanes: [f32; 4],
}

const STRIDE: usize = 0x1c;
const MAX_OUTPUT: usize = 255;

fn wrapped(v: f32, delta: f32) -> Option<f32> {
    let other = if v < 0.5 { v + 1. } else { v - 1. };
    let inside = |p: f32| p > 0. && p < 1.;
    (inside(other + delta) || inside(other - delta)).then_some(other)
}

pub(super) fn collect(m: &dyn TitleMemory, child: usize, arm: usize) -> Result<Vec<Item>> {
    let (start, end) = *[(0x3c, 0x153c), (0x1540, 0x2a40), (0x2a44, 0x3f44)]
        .get(arm)
        .context("unknown MV-06 item arm")?;
    let addr = |off: usize| {
        child
            .checked_add(off)
            .filter(|&p| p.checked_add(3).is_some())
            .context("MV-06 item address overflow")
    };
    let count = m.u32_at(addr(end)?)? as i32;
    if count <= 0 {
        return Ok(Vec::new());
    }
    let clock = m.f32_at(addr(0x30 + 4 * arm)?)?;
    // 01985C43..01985D0A and 019862F5..019863C3 use nested FMAs.
    let transform = if arm == 0 {
        None
    } else {
        let k = m.f32_at(addr(0x8070)?)? / m.f32_at(addr(0x8074 + (arm - 1) * 0x14)?)?;
        let bias = 0x3f50 + (arm - 1) * 0x10;
        let bx = m.f32_at(addr(bias)?)?.mul_add(k, 0.5);
        let by = m.f32_at(addr(bias + 4)?)?.mul_add(k, 0.5);
        Some((k, bx, by))
    };
    // 019853FF..01985412 caps the first loop at 256 even though only
    // 192 complete source rows fit before +153C. Check each needed row
    // after the output limit, so an exhausted scratch list ends cleanly.
    let count = if arm == 0 { count.min(256) } else { count };
    let mut items = Vec::with_capacity(MAX_OUTPUT);
    for i in 0..count as usize {
        if items.len() == MAX_OUTPUT {
            break;
        }
        ensure!(
            i < (end - start) / STRIDE,
            "MV-06 arm {arm} missing item row {i}"
        );
        let source = addr(start + i * STRIDE)?;
        // The count word after the array already passed the address check.
        let x = m.f32_at(source)?;
        let y = m.f32_at(source + 4)?;
        let scale = m.f32_at(source + 8)?;
        let t = m.f32_at(source + 12)?;
        let mut emit = |x, y| {
            // Index 255 is scratch only. Its value never enters the draw.
            if items.len() < MAX_OUTPUT {
                items.push(Item {
                    source,
                    lanes: [x, y, 1. / scale, clock - t],
                });
            }
        };
        if let Some((k, bx, by)) = transform {
            emit(x.mul_add(k, bx), y.mul_add(k, by));
        } else {
            // 019853D1..01985545 emits both edge copies from the original pair.
            emit(x, y);
            let delta = (clock + 1.5 - t) * scale;
            if let Some(other) = wrapped(x, delta) {
                emit(other, y);
            }
            if let Some(other) = wrapped(y, delta) {
                emit(x, other);
            }
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn write_row(m: &mut FakeMemory, p: usize, values: [f32; 4]) -> Result<()> {
        for (i, v) in values.into_iter().enumerate() {
            m.put_f32(p + i * 4, v)?;
        }
        Ok(())
    }

    #[test]
    fn wraps_independently_and_excludes_exact_boundaries() -> Result<()> {
        let mut m = FakeMemory::default();
        let child = 0x10000;
        m.put_u32(child + 0x153c, 2)?;
        m.put_f32(child + 0x30, 2.)?;
        let source = child + 0x3c;
        write_row(&mut m, source, [0.125, 0.875, 0.5, 3.])?;
        write_row(&mut m, source + STRIDE, [0.25, 0.75, 0.5, 3.])?;
        let items = collect(&m, child, 0)?;
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].lanes, [0.125, 0.875, 2., -1.]);
        assert_eq!(items[1].lanes, [1.125, 0.875, 2., -1.]);
        assert_eq!(items[2].lanes, [0.125, -0.125, 2., -1.]);
        assert!(items[..3].iter().all(|i| i.source == source));
        assert_eq!(items[3].source, source + STRIDE);
        assert_eq!(wrapped(0.5, 0.75), Some(-0.5));
        Ok(())
    }

    #[test]
    fn transformed_arms_read_distinct_scales_biases_and_clocks() -> Result<()> {
        let mut m = FakeMemory::default();
        let child = 0x10000;
        m.put_f32(child + 0x8070, 2.)?;
        m.put_f32(child + 0x8074, 4.)?;
        m.put_f32(child + 0x8088, 8.)?;
        m.put_f32(child + 0x34, 11.)?;
        m.put_f32(child + 0x38, 21.)?;
        write_row(&mut m, child + 0x3f50, [2., -2., 0., 0.])?;
        write_row(&mut m, child + 0x3f60, [-1., 1., 0., 0.])?;
        for (arm, start, end, lanes) in [
            (1, 0x1540, 0x2a40, [2., 1., 0.25, 10.]),
            (2, 0x2a44, 0x3f44, [0.5, 1.5, 0.25, 20.]),
        ] {
            let source = child + start;
            m.put_u32(child + end, 1)?;
            write_row(&mut m, source, [1., 3., 4., 1.])?;
            assert_eq!(collect(&m, child, arm)?, [Item { source, lanes }]);
        }
        Ok(())
    }

    #[test]
    fn saturation_precedes_source_bounds_and_signed_counts_skip() -> Result<()> {
        let mut m = FakeMemory::default();
        let child = 0x10000;
        for (arm, end) in [0x153c, 0x2a40, 0x3f44].into_iter().enumerate() {
            m.put_u32(child + end, u32::MAX)?;
            assert!(collect(&m, child, arm)?.is_empty());
            m.put_u32(child + end, 193)?;
            assert!(collect(&m, child, arm).is_err());
        }
        assert!(collect(&m, usize::MAX - 0x153c, 0).is_err());
        assert!(collect(&m, child, 3).is_err());
        for i in 0..85 {
            write_row(&mut m, child + 0x3c + i * STRIDE, [0., 0., 0.5, 0.])?;
        }
        let items = collect(&m, child, 0)?;
        assert_eq!(items.len(), 255);
        assert_eq!(items[254].source, child + 0x3c + 84 * STRIDE);
        Ok(())
    }
}
