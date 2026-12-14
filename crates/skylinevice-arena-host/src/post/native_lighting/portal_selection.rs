//! 062FADF8..B028, before publication of the portal transform at 06557440.
use super::light_numeric::LightBytes;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

fn dot(row: [f32; 4], p: [f32; 4]) -> f32 {
    (row[0] * p[0] + row[1] * p[1]) + (row[2] * p[2] + row[3])
}

fn intersects(center: [f32; 4], p: [f32; 4]) -> bool {
    let [x, y, z, _] = std::array::from_fn(|i| center[i] - p[i]);
    let r = center[3] + p[3];
    // VCMPNLT includes unordered comparisons.
    !(r * r < (x * x + y * y) + (z * z + 0.0))
}

pub(super) fn selected(
    m: &dyn TitleMemory,
    base: usize,
    mut camera: [f32; 4],
    ids: &[u32],
    lights: &[LightBytes],
) -> Result<bool> {
    let row = |at: usize| -> Result<_> {
        Ok([
            m.f32_at(base + at)?,
            m.f32_at(base + at + 4)?,
            m.f32_at(base + at + 8)?,
            m.f32_at(base + at + 12)?,
        ])
    };
    let center = row(0x80)?;
    let axes = [row(0x40)?, row(0x50)?, row(0x60)?];
    let extents = row(0x70)?;
    camera[3] = 12.;
    let inside = |p: [f32; 4]| {
        axes.iter()
            .enumerate()
            .all(|(i, &r)| dot(r, p).abs() - p[3] <= extents[i])
    };
    if !ids.is_empty() && intersects(center, camera) && inside(camera) {
        return Ok(true);
    }
    let key = m.u32_at(base + 0x90)?;
    for &id in ids {
        let l = lights.get(id as usize).context("portal light index")?;
        let flags = l.u32(0x7c);
        let keyed = flags & 1 != 0;
        if if keyed {
            key != l.u32(0x348)
        } else {
            flags & 2 == 0
        } {
            continue;
        }
        let mut r = l.f32(0x40);
        if l.u32(0x84) == 4 {
            r = l.f32(0x70).mul_add(0.5, r)
        }
        let scaled = r * l.f32(0x33c);
        let p = [
            l.f32(0),
            l.f32(4),
            l.f32(8),
            if r > scaled { r } else { scaled },
        ];
        if !intersects(center, p) || !inside(p) {
            continue;
        }
        let distance = dot(axes[0], p);
        if if keyed {
            !(distance < -0.1)
        } else {
            !(0.1 < distance)
        } {
            return Ok(true);
        }
    }
    Ok(false)
}

#[test]
fn portal_sphere_includes_tangency() {
    assert!(intersects([0., 0., 0., 2.], [3., 0., 0., 1.]));
    assert!(!intersects([0., 0., 0., 2.], [3., 0., 0.1, 1.]));
    assert_eq!(dot([2., 3., 1., -4.], [1., 2., 3., 12.]), 7.);
}
