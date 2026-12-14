//! CPU vertex stream for the two portal halves at 062FB12A..062FB488.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

pub(super) fn vertices(m: &dyn TitleMemory, camera: usize, base: usize) -> Result<[[f32; 4]; 60]> {
    ensure!(camera != 0 && base != 0, "missing portal camera or record");
    camera
        .checked_add(0x410)
        .context("portal camera span overflow")?;
    base.checked_add(0x9f)
        .context("portal record span overflow")?;

    // 9AAAED0 selects the signed halfwords in the packed origin's fourth lane.
    let tile =
        |offset: usize| -> Result<f32> { Ok(f32::from(m.u16_at(camera + offset)? as i16) * -32.0) };
    let center = [
        tile(0x40c)? - m.f32_at(camera + 0x400)?,
        tile(0x40e)? - m.f32_at(camera + 0x404)?,
        -m.f32_at(camera + 0x408)?,
        0.0,
    ];
    let mut distance = m.f32_at(base + 0x70)?;
    if m.u32_at(base + 0x94)? == 0xfffc_ffff
        || ((m.u8_at(base + 0x98)? as i8) < 0 && m.u8_at(base + 0x9e)? == 0)
    {
        distance = -distance;
    }
    let extrusion = [
        m.f32_at(base + 0x40)? * distance,
        m.f32_at(base + 0x44)? * distance,
        m.f32_at(base + 0x48)? * distance,
        0.0,
    ];
    let mut corners = [[0.; 4]; 4];
    for (i, corner) in corners.iter_mut().enumerate() {
        for (lane, value) in corner.iter_mut().enumerate() {
            *value = m.f32_at(base + i * 16 + lane * 4)?;
        }
    }

    let mut stream = [[0.; 4]; 60];
    for (side, half) in stream.chunks_exact_mut(30).enumerate() {
        // Compute the offset before adding corners to preserve f32 rounding.
        let offset: [f32; 4] = std::array::from_fn(|k| {
            if side == 0 {
                center[k] + extrusion[k]
            } else {
                center[k] - extrusion[k]
            }
        });
        let shifted = corners.map(|p| std::array::from_fn(|k| offset[k] + p[k]));
        let middle = corners.map(|p| std::array::from_fn(|k| center[k] + p[k]));
        half[..6].copy_from_slice(&[0usize, 1, 3, 1, 3, 2].map(|i| shifted[i]));
        for (i, edge) in half[6..].chunks_exact_mut(6).enumerate() {
            let j = (i + 1) % 4;
            edge.copy_from_slice(&[
                shifted[i], middle[i], middle[j], shifted[i], middle[j], shifted[j],
            ]);
        }
    }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CAMERA: usize = 0x20000;
    const BASE: usize = 0x40000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_f32(CAMERA + 0x400, 1.)?;
        m.put_f32(CAMERA + 0x404, 2.)?;
        m.put_f32(CAMERA + 0x408, 3.)?;
        m.put_u32(CAMERA + 0x40c, 0x0001_fffe)?;
        m.put_f32(BASE + 0x48, 2.)?;
        m.put_f32(BASE + 0x70, 5.)?;
        for i in 0..4 {
            m.put_f32(BASE + 16 * i, i as f32)?;
            m.put_f32(BASE + 16 * i + 12, 1.)?;
        }
        Ok(m)
    }

    #[test]
    fn portal_stream_emits_caps_and_wraps_last_edge() -> Result<()> {
        let v = vertices(&fixture()?, CAMERA, BASE)?;
        for (start, z) in [(0, 7.), (30, -13.)] {
            let cap = |x| [x, -34., z, 1.];
            assert_eq!(v[start..start + 6], [63., 64., 66., 64., 66., 65.].map(cap));
            let a = [66., -34., -3., 1.];
            let b = [63., -34., -3., 1.];
            assert_eq!(
                v[start + 24..start + 30],
                [cap(66.), a, b, cap(66.), b, cap(63.)]
            );
        }
        Ok(())
    }

    #[test]
    fn portal_stream_rounds_offset_before_adding_corners() -> Result<()> {
        let mut m = fixture()?;
        m.put_f32(CAMERA + 0x408, -16_777_216.)?;
        m.put_f32(BASE + 0x48, -1.)?;
        m.put_f32(BASE + 0x70, 16_777_216.)?;
        m.put_f32(BASE + 8, 1.)?;
        assert_eq!(vertices(&m, CAMERA, BASE)?[0][2], 1.);
        Ok(())
    }

    #[test]
    fn portal_stream_reverses_for_either_distance_predicate() -> Result<()> {
        let mut m = fixture()?;
        let original = vertices(&m, CAMERA, BASE)?;
        m.put_u8(BASE + 0x98, 0x80)?;
        let reversed = vertices(&m, CAMERA, BASE)?;
        assert_eq!(reversed[..30], original[30..]);
        assert_eq!(reversed[30..], original[..30]);
        m.put_u8(BASE + 0x9e, 1)?;
        assert_eq!(vertices(&m, CAMERA, BASE)?, original);
        m.put_u32(BASE + 0x94, 0xfffc_ffff)?;
        assert_eq!(vertices(&m, CAMERA, BASE)?, reversed);
        Ok(())
    }
}
