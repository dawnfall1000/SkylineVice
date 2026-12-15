//! Scene 26 optical pass gate, constants and dispatch at 036A13C5..036A1575.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

pub(super) fn enabled(m: &dyn TitleMemory) -> Result<bool> {
    Ok(m.u8_at(m.global(0x0BF5_F4DC))? == 1 && m.u8_at(m.global(0x0BF5_F4DE))? & 1 != 0)
}

pub(super) fn pack(m: &dyn TitleMemory) -> Result<([u8; 128], [u32; 3])> {
    let wrapper = m.global_ptr(0x0BF6_3DB8)?;
    ensure!(
        wrapper != 0 && wrapper.checked_add(0x12).is_some(),
        "invalid optical wrapper {wrapper:#x}"
    );
    let root = m.u64_at(wrapper + 8)? as usize;
    ensure!(
        root != 0 && root.checked_add(0x3b).is_some(),
        "invalid optical backing {root:#x}"
    );
    let mip = (m.u8_at(wrapper + 0x12)? >> 1) & 15;
    let width = u32::from(m.u16_at(root + 0x38)?) >> mip;
    let height = u32::from(m.u16_at(root + 0x3a)?) >> mip;
    let groups = [width.div_ceil(8), height.div_ceil(8), 1];

    let index = m.u32_at(m.global(0x0E6B_6FEC))? as i32;
    let camera = m
        .global(0x0DCC_8350)
        .checked_add_signed(index as isize * 0x730)
        .filter(|&p| p != 0 && p.checked_add(0x714).is_some())
        .context("optical camera address")?;
    let a = m.f32_at(camera + 0x6d0)?;
    let b = m.f32_at(camera + 0x6d4)?;
    let (x0, x1) = if m.u8_at(camera + 0x714)? == 1 {
        let scale = b / (b - a);
        (scale * -a, -scale)
    } else {
        (a, b - a)
    };

    // 036A1557 broadcasts [09C7B1B0] to xmm1. The two globals are xmm0,
    // the denominator of vdivps xmm0,xmm1,xmm0 at 036A1571.
    let numerator = f32::from_bits(0x409a_818c);
    let mut bytes = [0; 128];
    for (word, value) in [
        (0, (width.max(1) as f32).recip()),
        (1, (height.max(1) as f32).recip()),
        (2, x0),
        (3, x1),
        (4, numerator / m.f32_at(m.global(0x0D79_C06C))?),
        (5, numerator / m.f32_at(m.global(0x0D79_C070))?),
        (10, 1.0),
        (11, 1.0),
    ] {
        bytes[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok((bytes, groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const WRAPPER: usize = 0x20000;
    const ROOT: usize = 0x30000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_3DB8), WRAPPER as u64)?;
        m.put_u64(WRAPPER + 8, ROOT as u64)?;
        m.put_u8(WRAPPER + 0x12, 0xe3)?; // mip 1 with unrelated bits set
        m.write(ROOT + 0x38, &35u16.to_le_bytes())?;
        m.write(ROOT + 0x3a, &33u16.to_le_bytes())?;
        m.put_u32(m.g(0x0E6B_6FEC), (-1i32) as u32)?;
        let camera = m.g(0x0DCC_8350) - 0x730;
        m.put_f32(camera + 0x6d0, 2.0)?;
        m.put_f32(camera + 0x6d4, 10.0)?;
        m.put_u8(camera + 0x714, 1)?;
        m.put_f32(m.g(0x0D79_C06C), 2.0)?;
        m.put_f32(m.g(0x0D79_C070), 8.0)?;
        Ok(m)
    }

    #[test]
    fn gate_requires_exact_mode_and_low_flag_bit() -> Result<()> {
        let mut m = FakeMemory::default();
        for (mode, flags, expected) in [
            (0, 1, false),
            (3, 1, false),
            (1, 0xfe, false),
            (1, 0x81, true),
        ] {
            m.put_u8(m.g(0x0BF5_F4DC), mode)?;
            m.put_u8(m.g(0x0BF5_F4DE), flags)?;
            assert_eq!(enabled(&m)?, expected);
        }
        Ok(())
    }

    #[test]
    fn perspective_dispatches_full_mip_and_divides_by_each_global() -> Result<()> {
        let (bytes, groups) = pack(&fixture()?)?;
        assert_eq!(groups, [3, 2, 1]);
        let mut expected = [0.0f32; 32];
        expected[..6].copy_from_slice(&[
            1.0 / 17.0,
            1.0 / 16.0,
            -2.5,
            -1.25,
            4.828_314 / 2.0,
            4.828_314 / 8.0,
        ]);
        expected[10..12].fill(1.0);
        for (raw, value) in bytes.chunks_exact(4).zip(expected) {
            assert_eq!(raw, value.to_le_bytes());
        }
        Ok(())
    }

    #[test]
    fn linear_depth_only_clamps_reciprocal_dimensions() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(0x0DCC_8350) - 0x730 + 0x714, 2)?;
        m.put_u8(WRAPPER + 0x12, 15 << 1)?;
        let (bytes, groups) = pack(&m)?;
        assert_eq!(groups, [0, 0, 1]);
        for (raw, value) in bytes.chunks_exact(4).zip([1.0f32, 1.0, 2.0, 8.0]) {
            assert_eq!(raw, value.to_le_bytes());
        }
        Ok(())
    }
}
