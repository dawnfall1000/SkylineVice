//! 062CF030 as called at 062CE382 with ECX=1 and XMM0=0. The caller
//! supplies the selected camera at DCC8350 + index * 730h and its planes.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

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
    let word = |base: usize, offset| {
        let at = base
            .checked_add(offset)
            .context("water patch address overflow")?;
        at.checked_add(3).context("water patch word overflow")?;
        m.u32_at(at)
    };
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
