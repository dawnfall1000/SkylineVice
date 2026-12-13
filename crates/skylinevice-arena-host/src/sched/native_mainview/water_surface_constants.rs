//! Sample the scene at each actual producer. A job-entry snapshot can predate
//! scene writes and the update and filter have distinct simulation blocks.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

/// 0615C6E4..0615C747, B177624. VPERMILPS 4E exchanges the two qwords.
pub(super) fn wave(m: &dyn TitleMemory, scene: usize) -> Result<[u8; 64]> {
    let mut out = [0; 64];
    m.read(scene + 0x2D250, &mut out[..0x18])?;
    m.read(scene + 0x2D1CC, &mut out[0x18..0x28])?;
    out[0x18..0x28].rotate_left(8);
    m.read(m.global(0x09AA_F460), &mut out[0x28..0x38])?;
    Ok(out)
}

/// 0158D8D0 and 0615CA10..0615CB43, B17760C. Keep the two FMA
/// rounding points and the original unsigned wrapping counter sum.
pub(super) fn simulation(m: &dyn TitleMemory, scene: usize, filter: bool) -> Result<[u8; 112]> {
    let mut out = [0; 112];
    m.read(scene + 0x2D290, &mut out[..0x10])?;
    m.read(scene, &mut out[0x10..0x20])?;
    let scalar = |va| m.f32_at(m.global(va));
    let dt = if filter {
        m.f32_at(scene + 0x2D248)? * scalar(0x09C7_B794)?
    } else {
        scalar(0x09C7_C51C)?
    };
    out[0x20..0x24].copy_from_slice(&dt.to_le_bytes());
    let tick = (m.u32_at(m.global(0x0D83_6A88))? & 0x0FFF_FFFF) as f32;
    out[0x24..0x28].copy_from_slice(&tick.to_le_bytes());
    out[0x28..0x2C].copy_from_slice(&0x3F4C_CCCDu32.to_le_bytes());
    for (offset, field) in [(0x9D308, 0x2C), (0x9D310, 0x30)] {
        let ptr = m.u64_at(scene + offset)? as usize;
        if ptr == 0 {
            continue;
        }
        let mut count = m.u32_at(ptr.checked_add(4).context("surface counter overflow")?)?;
        if offset == 0x9D310 {
            let owner = m.global_ptr(0x0C14_EF98)?;
            ensure!(owner != 0, "missing surface counter owner");
            let extra = m.u32_at(
                owner
                    .checked_add(0x20)
                    .context("surface counter owner overflow")?,
            )?;
            count = count.wrapping_add(extra);
        }
        out[field..field + 4].copy_from_slice(&count.to_le_bytes());
    }
    m.read(scene + 0x18, &mut out[0x34..0x38])?;
    m.read(m.global(0x09AA_DAA0), &mut out[0x38..0x40])?;
    m.read(scene + 0x1C, &mut out[0x40..0x44])?;
    m.read(m.global(0x09AA_A680), &mut out[0x44..0x54])?;
    out[0x54..0x58].copy_from_slice(&0x3C23_D70Au32.to_le_bytes());
    let x = scalar(0x0B3B_DA8C)?;
    let denominator = scalar(0x09C7_A838)?
        .mul_add(x, scalar(0x09C7_CA88)?)
        .mul_add(x, scalar(0x09C7_D3C4)?);
    let ratio = scalar(0x0B3B_DA9C)? / denominator;
    out[0x58..0x5C].copy_from_slice(&ratio.to_le_bytes());
    if !filter {
        out[0x5C] = m.u8_at(scene + 0x2D1C0)?;
    }
    out[0x60] = 1;
    out[0x64] = m.u8_at(scene + 0x30)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x2_0000_0000;

    #[test]
    fn wave_swaps_only_the_middle_qwords() -> Result<()> {
        let mut m = FakeMemory::default();
        let bytes: [u8; 56] = std::array::from_fn(|i| i as u8);
        m.write(SCENE + 0x2D250, &bytes[..24])?;
        m.write(SCENE + 0x2D1CC, &bytes[24..40])?;
        m.write(m.g(0x09AA_F460), &bytes[40..])?;
        let out = wave(&m, SCENE)?;
        assert_eq!(&out[..24], &bytes[..24]);
        assert_eq!(&out[24..32], &bytes[32..40]);
        assert_eq!(&out[32..40], &bytes[24..32]);
        assert_eq!(&out[40..56], &bytes[40..]);
        assert_eq!(&out[56..], &[0; 8]);
        Ok(())
    }

    #[test]
    fn simulation_snapshots_preserve_all_words() -> Result<()> {
        let mut m = FakeMemory::default();
        for (i, start) in [SCENE + 0x2D290, SCENE, m.g(0x09AA_A680)]
            .into_iter()
            .enumerate()
        {
            for j in 0..4 {
                m.put_u32(start + j * 4, (4 * i + j + 1) as u32)?;
            }
        }
        m.put_u64(SCENE + 0x18, 0x7FC0_0001_8000_0000)?;
        m.put_u64(m.g(0x09AA_DAA0), 0x0000_0012_0000_0011)?;
        m.put_f32(m.g(0x09C7_C51C), 0.25)?;
        m.put_f32(SCENE + 0x2D248, 3.0)?;
        m.put_f32(m.g(0x09C7_B794), 0.5)?;
        m.put_u32(m.g(0x0D83_6A88), 0xF000_0005)?;
        m.put_u8(SCENE + 0x2D1C0, 0x80)?;
        m.put_u8(SCENE + 0x30, 0xFE)?;
        for (va, value) in [
            (0x0B3B_DA8C, 2.),
            (0x09C7_A838, 3.),
            (0x09C7_CA88, 4.),
            (0x09C7_D3C4, 5.),
            (0x0B3B_DA9C, 50.),
        ] {
            m.put_f32(m.g(va), value)?;
        }
        let words = |b: [u8; 112]| -> [u32; 28] {
            std::array::from_fn(|i| u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap()))
        };
        let mut expected = [
            1,
            2,
            3,
            4,
            5,
            6,
            7,
            8,
            0.25f32.to_bits(),
            5f32.to_bits(),
            0x3F4C_CCCD,
            0,
            0,
            0x8000_0000,
            0x11,
            0x12,
            0x7FC0_0001,
            9,
            10,
            11,
            12,
            0x3C23_D70A,
            2f32.to_bits(),
            0x80,
            1,
            0xFE,
            0,
            0,
        ];
        assert_eq!(words(simulation(&m, SCENE, false)?), expected);
        m.put_u64(SCENE + 0x9D308, 0x30000)?;
        m.put_u32(0x30004, 71)?;
        m.put_u64(SCENE + 0x9D310, 0x40000)?;
        m.put_u32(0x40004, u32::MAX)?;
        m.put_u64(m.g(0x0C14_EF98), 0x50000)?;
        m.put_u32(0x50020, 4)?;
        expected[8] = 1.5f32.to_bits();
        expected[11] = 71;
        expected[12] = 3;
        expected[23] = 0;
        assert_eq!(words(simulation(&m, SCENE, true)?), expected);
        Ok(())
    }
}
