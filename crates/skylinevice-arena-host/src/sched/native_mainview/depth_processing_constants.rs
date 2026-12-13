//! Depth processing constants and dispatch size from 0315D97A..0315DA95.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

pub(super) fn pack(m: &dyn TitleMemory) -> Result<([u8; 128], [u32; 3])> {
    let index = m.u32_at(m.global(0x0E6B_6FEC))? as i32;
    let camera = m
        .global(0x0DCC_8350)
        .checked_add_signed(index as isize * 0x730)
        .filter(|&p| p != 0 && p.checked_add(0x714).is_some())
        .context("depth processing camera address")?;
    let a = m.f32_at(camera + 0x6d0)?;
    let b = m.f32_at(camera + 0x6d4)?;
    let (x0, x1) = if m.u8_at(camera + 0x714)? == 1 {
        let scale = b / (b - a);
        (scale * -a, -scale)
    } else {
        // 0315ED8C rejoins at 0315D9F8 with the linear coefficients.
        (a, b - a)
    };

    let wrapper = m.global_ptr(0x0BF1_A428)?;
    ensure!(
        wrapper != 0 && wrapper.checked_add(0x12).is_some(),
        "invalid depth processing wrapper {wrapper:#x}"
    );
    let root = m.u64_at(wrapper + 8)? as usize;
    ensure!(
        root != 0 && root.checked_add(0x3b).is_some(),
        "invalid depth processing backing {root:#x}"
    );
    let mip = (m.u8_at(wrapper + 0x12)? >> 1) & 15;
    let width = u32::from(m.u16_at(root + 0x38)?) >> mip;
    let height = u32::from(m.u16_at(root + 0x3a)?) >> mip;
    // Only the reciprocal denominators are clamped. Dispatch halves each
    // raw mip dimension before rounding that result up to eight lanes.
    let groups = [(width >> 1).div_ceil(8), (height >> 1).div_ceil(8), 1];
    let mut bytes = [0; 128];
    for (word, value) in [
        (0, (width.max(1) as f32).recip()),
        (1, (height.max(1) as f32).recip()),
        (2, x0),
        (3, x1),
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
        m.put_u64(m.g(0x0BF1_A428), WRAPPER as u64)?;
        m.put_u64(WRAPPER + 8, ROOT as u64)?;
        m.put_u8(WRAPPER + 0x12, 0xe3)?; // mip 1, unrelated bits set
        m.write(ROOT + 0x38, &34u16.to_le_bytes())?;
        m.write(ROOT + 0x3a, &36u16.to_le_bytes())?;
        m.put_u32(m.g(0x0E6B_6FEC), (-1i32) as u32)?;
        let camera = m.g(0x0DCC_8350) - 0x730;
        m.put_f32(camera + 0x6d0, 2.0)?;
        m.put_f32(camera + 0x6d4, 10.0)?;
        m.put_u8(camera + 0x714, 1)?;
        Ok(m)
    }

    #[test]
    fn signed_camera_and_halving_before_round_up() -> Result<()> {
        let m = fixture()?;
        let (bytes, groups) = pack(&m)?;
        assert_eq!(groups, [1, 2, 1]);
        let mut expected = [0.0f32; 32];
        expected[..4].copy_from_slice(&[1.0 / 17.0, 1.0 / 18.0, -2.5, -1.25]);
        expected[10..12].fill(1.0);
        for (raw, value) in bytes.chunks_exact(4).zip(expected) {
            assert_eq!(raw, value.to_le_bytes());
        }
        Ok(())
    }

    #[test]
    fn linear_mode_and_subpixel_mip() -> Result<()> {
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

    #[test]
    fn invalid_pointer_chain_or_camera_underflow_fails() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(0x0E6B_6FEC), i32::MIN as u32)?;
        assert!(pack(&m).is_err());
        m.put_u32(m.g(0x0E6B_6FEC), 0)?;
        for bad in [0, u64::MAX] {
            m.put_u64(WRAPPER + 8, bad)?;
            assert!(pack(&m).is_err());
            m.put_u64(m.g(0x0BF1_A428), bad)?;
            assert!(pack(&m).is_err());
            m.put_u64(m.g(0x0BF1_A428), WRAPPER as u64)?;
        }
        Ok(())
    }
}
