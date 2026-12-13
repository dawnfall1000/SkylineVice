//! CPU vertex stream from DrawDeferredLightingComposition, 019876D4..01987855.
use super::legacy_items::Item;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn third_arm_width(value: f32, divisor: f32) -> f32 {
    let f = value * 0.1;
    // MINSS at 0198772E selects the second operand on unordered input.
    let limited = if f > 1. { 1. } else { f };
    let width = if f < 0. {
        0.45
    } else {
        limited.mul_add(f32::from_bits(0x3e19_999c), 0.45)
    };
    width / divisor
}

pub(super) fn expand(
    m: &dyn TitleMemory,
    child: usize,
    arm: usize,
    items: &[Item],
) -> Result<Vec<[u32; 12]>> {
    ensure!(arm < 3, "unknown MV-06 vertex arm {arm}");
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let read = |base: usize, offset: usize| {
        let address = base
            .checked_add(offset)
            .filter(|&p| p.checked_add(3).is_some())
            .context("MV-06 vertex field address overflow")?;
        m.f32_at(address)
    };
    let clock = read(child, 0x30 + arm * 4)?;
    let divisor = (arm == 2).then(|| read(child, 0x8088)).transpose()?;
    let mut vertices = Vec::new();
    vertices.try_reserve_exact(items.len().checked_mul(6).context("MV-06 vertex count")?)?;
    for item in items {
        let scale = read(item.source, 8)?;
        let start = read(item.source, 0xc)?;
        let duration = read(item.source, 0x10)?;
        let attribute = read(item.source, 0x14)?;
        let value = read(item.source, 0x18)?;
        let radius = ((clock + 1.5) - start) * scale;
        let mut lanes = item.lanes;
        let [x, y, _, _] = lanes;
        let (lo_y, hi_y) = (y - radius, radius + y);
        let width = divisor.map_or(radius, |d| third_arm_width(value, d));
        let (lo_x, hi_x) = (x - width, width + x);
        if arm == 2 {
            lanes[2] = (lo_y - hi_y).abs();
            lanes[3] = (lo_x - hi_x).abs();
        }
        let age = 1. + (start - clock) / duration;
        // The shader consumes nine words. Keep the final twelve padding
        // bytes deterministic without copying stale ring contents.
        let mut v = [0; 12];
        v[2] = age.to_bits();
        v[3] = attribute.to_bits();
        v[4..8].copy_from_slice(&lanes.map(f32::to_bits));
        v[8] = value.to_bits();
        for (u, t) in [
            (lo_x, lo_y),
            (lo_x, hi_y),
            (hi_x, lo_y),
            (lo_x, hi_y),
            (hi_x, hi_y),
            (hi_x, lo_y),
        ] {
            v[0] = u.to_bits();
            v[1] = t.to_bits();
            vertices.push(v);
        }
    }
    Ok(vertices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CHILD: usize = 0x10000;
    const ITEM: Item = Item {
        source: 0x20000,
        lanes: [1., 2., 8., 9.],
    };

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (arm, clock) in [3., 5., 7.].into_iter().enumerate() {
            m.put_f32(CHILD + 0x30 + arm * 4, clock)?;
        }
        for (i, field) in [2., 4., 2., -0., 20.].into_iter().enumerate() {
            m.put_f32(ITEM.source + 8 + i * 4, field)?;
        }
        Ok(m)
    }

    #[test]
    fn triangle_order_stride_and_clock_selection() -> Result<()> {
        let m = fixture()?;
        let vertices = expand(&m, CHILD, 0, &[ITEM])?;
        assert_eq!(std::mem::size_of_val(vertices.as_slice()), 0x120);
        let corners = [(0., 1.), (0., 3.), (2., 1.), (0., 3.), (2., 3.), (2., 1.)];
        for (v, (x, y)) in vertices.iter().zip(corners) {
            assert_eq!(
                *v,
                [x, y, 1.5, -0., 1., 2., 8., 9., 20., 0., 0., 0.].map(f32::to_bits)
            );
        }
        let wrapped = Item {
            lanes: [0., 2., 8., 9.],
            ..ITEM
        };
        let other = expand(&m, CHILD, 1, &[ITEM, wrapped])?;
        assert_eq!(other.len(), 12);
        assert_eq!(&other[0][..3], &[-4., -3., 0.5].map(f32::to_bits));
        assert_eq!(other[6][0], (-5f32).to_bits());
        Ok(())
    }

    #[test]
    fn third_arm_replaces_only_extent_lanes_and_uses_clamped_width() -> Result<()> {
        let mut m = fixture()?;
        m.put_f32(CHILD + 0x8088, 2.)?;
        let vertices = expand(&m, CHILD, 2, &[ITEM])?;
        let first = vertices[0].map(f32::from_bits);
        let last = vertices[4].map(f32::from_bits);
        assert_eq!(&first[..3], &[0.7, -7., -0.5]);
        assert_eq!(&last[..2], &[1.3, 11.]);
        assert_eq!(&first[4..9], &[1., 2., 18., last[0] - first[0], 20.]);
        assert_eq!(third_arm_width(-10., 2.), 0.225);
        assert!(third_arm_width(f32::NAN, 1.).is_nan());
        Ok(())
    }

    #[test]
    fn empty_items_need_no_source_and_overflow_is_rejected() -> Result<()> {
        let m = fixture()?;
        assert!(expand(&m, usize::MAX, 2, &[])?.is_empty());
        assert!(expand(&m, CHILD, 3, &[ITEM]).is_err());
        assert!(
            expand(
                &m,
                CHILD,
                0,
                &[Item {
                    source: usize::MAX,
                    ..ITEM
                }]
            )
            .is_err()
        );
        Ok(())
    }
}
