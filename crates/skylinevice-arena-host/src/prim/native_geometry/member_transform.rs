//! Ordinary member transform pair at 00330901..00330A91.
use super::*;
use anyhow::Context;

const IDENTITY: Matrix = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 0.],
];

pub(super) fn reciprocal() -> f32 {
    use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ps, _mm_set1_ps};
    // SAFETY: SSE is part of the x86-64 baseline. Match 00330A10..1F.
    let estimate = unsafe { _mm_cvtss_f32(_mm_rcp_ps(_mm_set1_ps(32.))) };
    (-32.0f32).mul_add(estimate, 1.).mul_add(estimate, estimate)
}

pub(super) fn sector(coord: f32, inverse: f32) -> (f32, u16) {
    let cell = (coord * inverse).trunc();
    // CVTTPS2DQ yields INT_MIN for invalid conversions before PACKSSDW.
    let integer = if (-2147483648.0..2147483648.0).contains(&cell) {
        cell as i32
    } else {
        i32::MIN
    };
    let packed = integer.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16;
    ((-32.0f32).mul_add(cell, coord), packed)
}

pub(super) fn ordinary(mem: &dyn TitleMemory, member: usize) -> anyhow::Result<[Matrix; 2]> {
    member
        .checked_add(0x5f)
        .context("member transform pointer overflow")?;
    let base = mem.u64_at(member + 0x58)? as usize;
    if base == 0 {
        return Ok([IDENTITY; 2]);
    }
    let mut bytes = [0; 96];
    base.checked_add(bytes.len() - 1)
        .context("member transform pair overflow")?;
    mem.read(base, &mut bytes)?;
    let inverse = reciprocal();
    Ok(std::array::from_fn(|index| {
        let w: [f32; 12] = std::array::from_fn(|i| {
            let start = index * 48 + i * 4;
            f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        });
        let (x, sx) = sector(w[3], inverse);
        let (y, sy) = sector(w[7], inverse);
        [
            [w[0], w[1], w[2], w[0]],
            [w[4], w[5], w[6], 0.],
            [w[8], w[9], w[10], 0.],
            [
                x,
                y,
                w[11],
                f32::from_bits(u32::from(sx) | (u32::from(sy) << 16)),
            ],
        ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn null_member_transform_supplies_two_identities() -> Result<()> {
        let m = FakeMemory::default();
        assert_eq!(ordinary(&m, 0x10000)?, [IDENTITY; 2]);
        Ok(())
    }

    #[test]
    fn ordinary_keeps_current_and_previous_distinct() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x10058, 0x20000)?;
        let values = [
            1., 2., 3., 65., 4., 5., 6., -35., 7., 8., 9., 10., 11., 12., 13., -33., 14., 15., 16.,
            98., 17., 18., 19., 20.,
        ];
        for (i, value) in values.into_iter().enumerate() {
            m.put_f32(0x20000 + i * 4, value)?;
        }
        let [a, b] = ordinary(&m, 0x10000)?;
        assert_eq!(a[0], [1., 2., 3., 1.]);
        assert_eq!(a[1], [4., 5., 6., 0.]);
        assert_eq!(b[2], [17., 18., 19., 0.]);
        assert_eq!(a[3][..3], [1., -3., 10.]);
        assert_eq!(a[3][3].to_bits(), 0xffff_0002);
        assert_eq!(b[3][..3], [-1., 2., 20.]);
        assert_eq!(b[3][3].to_bits(), 0x0003_ffff);
        Ok(())
    }

    #[test]
    fn signed_sectors_truncate_then_saturate_without_clamping_the_residual() {
        let inverse = reciprocal();
        assert_eq!(sector(-31.5, inverse), (-31.5, 0));
        assert_eq!(sector(32768. * 32. + 1., inverse), (1., 0x7fff));
        assert_eq!(sector(-32769. * 32. - 2., inverse), (-2., 0x8000));
        assert_eq!(sector(2147483648. * 32., 1. / 32.).1, 0x8000);
    }
}
