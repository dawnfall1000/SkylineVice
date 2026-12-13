//! 062CF030 shares the selected camera at DCC8350 + index * 730h
//! between patch generation (062CE382) and the water viewport (062DC9D4).
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn read_word(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<u32> {
    let at = base
        .checked_add(offset)
        .context("water patch address overflow")?;
    at.checked_add(3).context("water patch word overflow")?;
    m.u32_at(at)
}

/// 062DC7DC takes the nonzero mode branch for row 19 (mode 3).
/// The first two vectors replace planes with the camera delta and source.
pub(super) fn viewport(m: &dyn TitleMemory, camera: usize, active: usize) -> Result<[u32; 64]> {
    ensure!(camera != 0 && active != 0, "missing water viewport camera");
    let mut vectors = [[0; 4]; 6];
    for (lane, offset) in [0xF0, 0xF4, 0xF8].into_iter().enumerate() {
        let source = read_word(m, camera, offset)?;
        let position = read_word(m, active, offset)?;
        vectors[0][lane] = (f32::from_bits(position) - f32::from_bits(source)).to_bits();
        vectors[1][lane] = source;
    }
    let mut out = pack(m, camera, vectors, [0; 2], false)?;
    out[7] = 0; // 062DC9BD clears ECX, skipping the texture branch at 062CF187.
    Ok(out)
}

pub(super) fn pack(
    m: &dyn TitleMemory,
    camera: usize,
    planes: [[u32; 4]; 6],
    capacities: [u32; 2],
    has_view: bool,
) -> Result<[u32; 64]> {
    let owner = m.global_ptr(0x0BF6_9318)?;
    ensure!(
        camera != 0 && owner != 0,
        "missing water patch camera or parameter owner"
    );
    let word = |base, offset| read_word(m, base, offset);
    let global = |va| word(m.global(va), 0);
    let row = 1usize
        .checked_sub(global(0x0BF6_8EE8)? as usize)
        .context("invalid water patch history selector")?;
    let history = m
        .global(0x0BF6_8ED0)
        .checked_add(0x50 + 0x30 * row)
        .context("water patch history overflow")?;

    let mut out = [0; 64];
    out[..8].copy_from_slice(&[
        8f32.to_bits(),
        (1f32 / 64.).to_bits(),
        u32::from(has_view),
        capacities[0],
        word(owner, 0xC0)?,
        word(owner, 0xC4)?,
        1f32.to_bits(),
        1,
    ]);
    for (dst, plane) in out[8..32].chunks_exact_mut(4).zip(planes) {
        dst.copy_from_slice(&plane);
    }
    // 09C857A0 constants followed by the main-view scale.
    out[35..44].copy_from_slice(&[2., 0.1, 0.5, 400., 40., 6., 0.85, 0.8, 1.].map(f32::to_bits));
    out[44..47].copy_from_slice(&[2, 1, 3]);
    out[48] = word(history, 0)?;
    out[49] = word(history, 4)?;
    out[50] = (1f32 / f32::from_bits(global(0x0BF6_8F94)?)).to_bits();
    out[52..55].copy_from_slice(&[
        global(0x0BF6_8FC0)?,
        global(0x0BF6_8FC4)?,
        global(0x0BF6_8FBC)?,
    ]);
    out[56] = capacities[1];
    out[57..60].copy_from_slice(&[0., 0.07, 8.].map(f32::to_bits));
    out[60] = word(camera, 0x6D4)?;
    for (dst, offset) in out[61..].iter_mut().zip([0xE0, 0xE4, 0xE8]) {
        *dst = word(camera, offset)? ^ 0x8000_0000;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CAMERA: usize = 0x2_0000_0000;
    const OWNER: usize = 0x3_0000_0000;

    #[test]
    fn viewport_preserves_source_sign_and_ignores_fourth_lanes() -> Result<()> {
        const ACTIVE: usize = 0x4_0000_0000;
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_9318), OWNER as u64)?;
        m.put_f32(CAMERA + 0x6D4, 80.)?;
        m.put_f32(ACTIVE + 0x6D4, 100.)?;
        for (base, values) in [(CAMERA, [5., -0., -9., 7.]), (ACTIVE, [-2., 4., -1., 42.])] {
            for (lane, value) in values.into_iter().enumerate() {
                m.put_f32(base + 0xF0 + lane * 4, value)?;
            }
        }
        let out = viewport(&m, CAMERA, ACTIVE)?;
        assert_eq!(&out[2..4], &[0; 2]);
        assert_eq!(out[7], 0);
        assert_eq!(&out[8..12], &[-7., 4., 8., 0.].map(f32::to_bits));
        assert_eq!(&out[12..16], &[5., -0., -9., 0.].map(f32::to_bits));
        assert_eq!(&out[16..35], &[0; 19]);
        assert_eq!(out[56], 0);
        assert_eq!(out[60], 80f32.to_bits());
        assert!(viewport(&m, CAMERA, usize::MAX).is_err());
        assert!(viewport(&m, CAMERA, 0).is_err());
        Ok(())
    }

    #[test]
    fn preserves_planes_padding_and_sign_bits() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_9318), OWNER as u64)?;
        m.put_u64(OWNER + 0xC0, 0x0123_4567_89AB_CDEF)?;
        m.put_f32(m.g(0x0BF6_8F94), 4.)?;
        m.put_u32(m.g(0x0BF6_8FBC), 3)?;
        m.put_u32(m.g(0x0BF6_8FC0), 1)?;
        m.put_u32(m.g(0x0BF6_8FC4), 2)?;
        m.put_u32(CAMERA + 0x6D4, 0xFFFF_FFFF)?;
        m.put_f32(CAMERA + 0xE0, 0.)?;
        m.put_f32(CAMERA + 0xE4, -0.)?;
        m.put_u32(CAMERA + 0xE8, 0x7FA0_0001)?;
        let planes = std::array::from_fn(|i| std::array::from_fn(|j| (4 * i + j) as u32));
        let out = pack(&m, CAMERA, planes, [71, 72], true)?;
        assert_eq!(
            &out[..8],
            &[
                0x41000000, 0x3C800000, 1, 71, 0x89ABCDEF, 0x01234567, 0x3F800000, 1
            ]
        );
        assert!(out[8..32].iter().copied().eq(0..24));
        assert_eq!(&out[32..35], &[0; 3]);
        assert_eq!(
            &out[35..44],
            &[2., 0.1, 0.5, 400., 40., 6., 0.85, 0.8, 1.].map(f32::to_bits)
        );
        assert_eq!(&out[44..48], &[2, 1, 3, 0]);
        assert_eq!(
            &out[50..60],
            &[
                0.25f32.to_bits(),
                0,
                1,
                2,
                3,
                0,
                72,
                0,
                0.07f32.to_bits(),
                8f32.to_bits()
            ]
        );
        assert_eq!(&out[60..], &[u32::MAX, 0x8000_0000, 0, 0xFFA0_0001]);
        Ok(())
    }

    #[test]
    fn uses_opposite_history_row_and_checks_addresses() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_9318), OWNER as u64)?;
        m.put_u64(m.g(0x0BF6_8F20), 0x0000_0002_0000_0001)?;
        m.put_u64(m.g(0x0BF6_8F50), 0x0000_0004_0000_0003)?;
        let read = |m: &FakeMemory, camera| pack(m, camera, [[0; 4]; 6], [0; 2], false);
        for (selector, pair) in [(0, [3, 4]), (1, [1, 2])] {
            m.put_u32(m.g(0x0BF6_8EE8), selector)?;
            let out = read(&m, CAMERA)?;
            assert_eq!(out[2], 0);
            assert_eq!(&out[48..50], &pair);
        }
        assert!(read(&m, usize::MAX).is_err());
        m.put_u32(m.g(0x0BF6_8EE8), 2)?;
        assert!(read(&m, CAMERA).is_err());
        Ok(())
    }
}
