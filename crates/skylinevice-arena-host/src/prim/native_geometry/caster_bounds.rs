//! 06345D97 installs 06347B00 in place of the ordinary bounds callback.
//! Keep its four TLS transform rows local to this proxy.
use super::{TitleMemory, depth_materials::depth_bounds, depth_transform};
use anyhow::{Context, Result};

const COUNT: u32 = 0x0be8_6ed0;
const PLANES: u32 = 0x0be8_5980 + 0x1450;
type Matrix = [[f32; 4]; 4];
type Bounds = [[f32; 3]; 2];

fn world_bounds(rows: Matrix, [lo, hi]: Bounds) -> Bounds {
    let [x, y, z, mut origin] = rows;
    let packed = origin[3].to_bits();
    origin[0] = f32::from(packed as i16).mul_add(32., origin[0]);
    origin[1] = f32::from((packed >> 16) as i16).mul_add(32., origin[1]);
    // 09C7B784 is 0.5 and 09C7DDC0 clears the sign bit. The first
    // extent product rounds before the following two fused operations.
    let center: [f32; 3] = std::array::from_fn(|i| (hi[i] + lo[i]) * 0.5);
    let extent: [f32; 3] = std::array::from_fn(|i| (hi[i] - lo[i]) * 0.5);
    let mut bounds = [[0.; 3]; 2];
    for i in 0..3 {
        let c = center[0].mul_add(x[i], origin[i]);
        let c = y[i].mul_add(center[1], c);
        let c = z[i].mul_add(center[2], c);
        let e = extent[0] * x[i].abs();
        let e = extent[1].mul_add(y[i].abs(), e);
        let e = extent[2].mul_add(z[i].abs(), e);
        bounds[0][i] = c - e;
        bounds[1][i] = c + e;
    }
    bounds
}

fn group(planes: &Matrix, bounds: Bounds) -> usize {
    // VCMPNLEPS rejects positive and unordered distances. Plane rows
    // here use the opposite half-space from the local camera planes.
    let mut full = true;
    for i in 0..4 {
        let inside = |side: usize| {
            let coord = |axis: usize| bounds[side ^ usize::from(planes[axis][i] > 0.)][axis];
            let d = coord(2).mul_add(planes[2][i], planes[3][i]);
            let d = planes[1][i].mul_add(coord(1), d);
            planes[0][i].mul_add(coord(0), d) <= 0.
        };
        if !inside(1) {
            return 0;
        }
        full &= inside(0);
    }
    1 + usize::from(full)
}

pub(super) fn classify(
    m: &dyn TitleMemory,
    proxy: usize,
    planes: &Matrix,
    corners: Bounds,
) -> Result<usize> {
    if depth_bounds::classify(planes, corners) == 0 {
        return Ok(0);
    }
    let count = m.u32_at(m.global(COUNT))? as i32;
    if count <= 0 {
        return Ok(2);
    }
    proxy
        .checked_add(0x7f)
        .context("caster transform overflow")?;
    let world = world_bounds(depth_transform::read_matrix(m, proxy + 0x40)?, corners);
    let mut result = 2;
    for index in 0..count as usize {
        let address = m
            .global(PLANES)
            .checked_add(index * 64)
            .context("caster planes overflow")?;
        address
            .checked_add(63)
            .context("caster plane span overflow")?;
        let mut block = [0; 64];
        m.read(address, &mut block)?;
        let rows = std::array::from_fn(|row| {
            std::array::from_fn(|lane| {
                let start = 16 * row + 4 * lane;
                f32::from_le_bytes(block[start..start + 4].try_into().unwrap())
            })
        });
        result = result.min(group(&rows, world));
        if result == 0 {
            break;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn signed_sectors_and_reflected_axes_transform_both_extremes() {
        let rows = [
            [0., -2., 0., 0.],
            [3., 0., 0., 0.],
            [0., 0., 1., 0.],
            [1., 2., 3., f32::from_bits(0xfffe_0001)],
        ];
        let bounds = world_bounds(rows, [[1., -1., 0.], [3., 2., 4.]]);
        assert_eq!(bounds, [[30., -68., 3.], [39., -64., 7.]]);
    }

    #[test]
    fn local_intersection_is_only_a_gate_and_additional_groups_accumulate() -> Result<()> {
        let mut m = FakeMemory::default();
        let proxy = 0x20000;
        let corners = [[-1.; 3], [1.; 3]];
        let mut local = [[0.; 4]; 4];
        local[0][0] = 1.;
        m.put_u32(m.g(COUNT), u32::MAX)?;
        assert_eq!(classify(&m, proxy, &local, corners)?, 2);
        m.put_u32(m.g(COUNT), 2)?;
        m.put_f32(proxy + 0x40, 1.)?;
        let base = m.g(PLANES);
        m.put_f32(base, -1.)?;
        assert_eq!(classify(&m, proxy, &local, corners)?, 1);
        m.put_f32(base + 48, -1.)?;
        assert_eq!(classify(&m, proxy, &local, corners)?, 2);
        m.put_f32(base + 64 + 12, 1.)?;
        m.put_f32(base + 64 + 60, 2.)?;
        assert_eq!(classify(&m, proxy, &local, corners)?, 0);
        m.put_f32(base + 64 + 60, f32::NAN)?;
        assert_eq!(classify(&m, proxy, &local, corners)?, 0);
        local[3][0] = -2.;
        m.put_u32(m.g(COUNT), 0)?;
        assert_eq!(classify(&m, proxy, &local, corners)?, 0);
        Ok(())
    }
}
