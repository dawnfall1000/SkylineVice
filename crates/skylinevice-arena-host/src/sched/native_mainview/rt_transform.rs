//! Pre-pose base rows for the direct drawable path in 063F6350.
//! The caller verifies the proxy methods. Per-model pose composition follows.
use crate::native_geometry::{depth_lists::depth_transform::read_matrix, title_mem::TitleMemory};
use anyhow::{Context, Result, bail, ensure};

const ORIGIN: u32 = 0x0BDB_7AC0;
const IDENTITY: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];

fn relative_axis(local: f32, origin: f32, sector: i16, origin_sector: i16) -> Result<f32> {
    // 063FC611..655 subtracts the two packed words independently.
    let delta = f32::from(sector.wrapping_sub(origin_sector));
    let relative = delta.mul_add(32., local - origin);
    // 063FC670..689 computes the residual before VPACKSSDW saturates
    // the sector. Reject an invalid VCVTTPS2DQ conversion.
    let whole = (relative / 32.).trunc();
    ensure!(
        (-2147483648.0f32..2147483648.0f32).contains(&whole),
        "invalid RT sector {whole}"
    );
    let residual = whole.mul_add(-32., relative);
    let packed = whole as i16;
    Ok(f32::from(packed).mul_add(32., residual))
}

pub(crate) fn base_rows(m: &dyn TitleMemory, object: usize, kind: u8) -> Result<[[f32; 4]; 3]> {
    // 063F6BE2..6C0A sets the byte tested at 063FD032.
    match kind {
        6 | 27 => return Ok(IDENTITY),
        1 | 7 | 14 | 15 | 20 | 26 => (),
        _ => bail!("unsupported RT base transform kind {kind}"),
    }

    ensure!(object != 0, "null RT proxy");
    object
        .checked_add(0x7f)
        .context("RT proxy matrix overflow")?;
    let matrix = read_matrix(m, object + 0x40)?;
    let origin = m.global(ORIGIN);
    origin.checked_add(15).context("RT scene origin overflow")?;
    let packed = matrix[3][3].to_bits();
    let reference = m.u32_at(origin + 12)?;
    let mut rows = [[0.; 4]; 3];
    for (axis, row) in rows.iter_mut().enumerate() {
        for i in 0..3 {
            row[i] = matrix[i][axis];
        }
        let local = matrix[3][axis];
        let offset = m.f32_at(origin + 4 * axis)?;
        row[3] = if axis == 2 {
            local - offset
        } else {
            let shift = 16 * axis;
            relative_axis(
                local,
                offset,
                (packed >> shift) as i16,
                (reference >> shift) as i16,
            )?
        };
        ensure!(
            row.iter().all(|v| v.is_finite()),
            "nonfinite RT transform axis {axis}"
        );
    }
    Ok(rows)
}

// 0640AE04..AEFE builds a camera-relative child override from an
// unpacked world translation. Split XY before subtracting origin sectors.
pub(super) fn level_override(m: &dyn TitleMemory, child: usize) -> Result<[[f32; 4]; 3]> {
    ensure!(child != 0, "null RT child");
    child
        .checked_add(0x17f)
        .context("RT child matrix overflow")?;
    let origin = m.global(ORIGIN);
    origin.checked_add(15).context("RT child origin overflow")?;
    let reference = m.u32_at(origin + 12)?;
    let mut rows = [[0.; 4]; 3];
    for (axis, row) in rows.iter_mut().enumerate() {
        for (i, element) in row[..3].iter_mut().enumerate() {
            *element = m.f32_at(child + 0x140 + i * 16 + axis * 4)?;
        }
        let world = m.f32_at(child + 0x170 + axis * 4)?;
        let offset = m.f32_at(origin + axis * 4)?;
        row[3] = if axis == 2 {
            world - offset
        } else {
            let sector = (world / 32.).trunc();
            ensure!(
                (-2147483648.0f32..2147483648.0f32).contains(&sector),
                "invalid RT child sector"
            );
            relative_axis(
                sector.mul_add(-32., world),
                offset,
                sector as i16,
                (reference >> (axis * 16)) as i16,
            )?
        };
        ensure!(
            row.iter().all(|v| v.is_finite()),
            "nonfinite RT level transform"
        );
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJECT: usize = 0x10000;

    #[test]
    fn level_matrix_uses_world_translation_and_unscaled_axes() -> Result<()> {
        let mut m = FakeMemory::default();
        for (i, v) in [
            1., 2., 3., 1., 4., 5., 6., 2., 7., 8., 9., 3., 65., -33., 5., 0.,
        ]
        .into_iter()
        .enumerate()
        {
            m.put_f32(OBJECT + 0x140 + i * 4, v)?;
        }
        let origin = m.g(ORIGIN);
        m.put_f32(origin, 2.)?;
        m.put_f32(origin + 4, 3.)?;
        m.put_f32(origin + 8, 1.)?;
        m.put_u32(origin + 12, 0xffff0002)?;
        assert_eq!(
            level_override(&m, OBJECT)?,
            [[1., 4., 7., -1.], [2., 5., 8., -4.], [3., 6., 9., 4.]]
        );
        Ok(())
    }

    #[test]
    fn identity_kinds_skip_the_proxy_and_origin() -> Result<()> {
        let m = FakeMemory::default();
        for kind in [6, 27] {
            assert_eq!(base_rows(&m, OBJECT, kind)?, IDENTITY);
        }
        assert!(base_rows(&m, OBJECT, 2).is_err());
        assert!(base_rows(&m, usize::MAX - 0x70, 26).is_err());
        Ok(())
    }

    #[test]
    fn proxy_scales_transposes_and_wraps_each_sector_word() -> Result<()> {
        let mut m = FakeMemory::default();
        let values = [
            1.,
            2.,
            3.,
            0.,
            4.,
            5.,
            6.,
            1.,
            7.,
            8.,
            9.,
            2.,
            11.,
            -7.,
            300.,
            f32::from_bits(0x7fff_8000),
        ];
        for (i, value) in values.into_iter().enumerate() {
            m.put_f32(OBJECT + 0x40 + i * 4, value)?;
        }
        let origin = m.g(ORIGIN);
        m.put_f32(origin, 1.)?;
        m.put_f32(origin + 4, 2.)?;
        m.put_f32(origin + 8, 3.)?;
        m.put_u32(origin + 12, 0x8000_7fff)?;
        // Translation.w is packed data even when its float representation is NaN.
        assert_eq!(
            base_rows(&m, OBJECT, 26)?,
            [
                [2., 8., 14., 42.],
                [4., 10., 16., -41.],
                [9., 18., 27., 297.]
            ]
        );
        m.put_f32(origin + 8, f32::INFINITY)?;
        assert!(base_rows(&m, OBJECT, 26).is_err());
        m.put_f32(origin + 8, 0.)?;
        m.put_f32(OBJECT + 0x40, f32::NAN)?;
        assert!(base_rows(&m, OBJECT, 26).is_err());
        Ok(())
    }

    #[test]
    fn sector_saturation_keeps_the_unpacked_residual() -> Result<()> {
        assert_eq!(relative_axis(35., 0., i16::MAX, 0)?, 32767. * 32. + 3.);
        assert_eq!(relative_axis(-35., 0., i16::MIN, 0)?, -32768. * 32. - 3.);
        for invalid in [f32::NAN, f32::INFINITY, f32::MAX, -f32::MAX] {
            assert!(relative_axis(invalid, 0., 0, 0).is_err());
        }
        Ok(())
    }
}
