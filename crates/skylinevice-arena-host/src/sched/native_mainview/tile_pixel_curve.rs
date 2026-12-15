//! PS6175 PCs 048C0, 048D4 and 048E4 read these F11 fields relative to rsp+160.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

pub(super) fn project(m: &dyn TitleMemory, out: &mut [u8; 0x218]) -> Result<()> {
    // 036A6451..6486 and the interpolation branch at 036BF56F..F58D.
    let x = if m.u8_at(m.global(0x0B9A_4B27))? == 1 {
        let a = m.f32_at(m.global(0x0B9A_4A94))?;
        let b = m.f32_at(m.global(0x0B9A_4A98))?;
        let index = m.u32_at(m.global(0x0E6B_6FEC))? as i32;
        let at = m
            .global(0x0CD4_E270)
            .checked_add_signed(index as isize * 0x11e50)
            .and_then(|row| row.checked_add(0x3e0))
            .filter(|&p| p != 0 && p.checked_add(3).is_some())
            .context("PS6175 F11 curve interpolation address")?;
        (b - a).mul_add(m.f32_at(at)?, a)
    } else {
        m.f32_at(m.global(0x0B9A_4A90))?
    };

    // Strict comparisons preserve the second operand of MINSS/MAXSS on
    // equality or unordered input. The two instructions use opposite orders.
    // 036A6486..64BD.
    let value = m.f32_at(m.global(0x0A91_3724))?;
    let divisor = if value < 0.01 {
        0.01
    } else if 1.0 < value {
        1.0
    } else {
        value
    };
    // 036A65C1..6628.
    let width = m.f32_at(m.global(0x0B9A_4AA8))?;
    let bias = m.f32_at(m.global(0x0B9A_4AA4))?;
    let scale = 1.0 / ((if width > 0.001 { width } else { 0.001 }) + bias);
    for (offset, word) in [
        (0xb0, 0.25f32),
        (0xb4, 0.0),
        (0xb8, 0.0),
        (0xbc, x),
        (0xd0, scale),
        (0xd4, scale * -bias),
        (0xd8, 64.0 / divisor),
    ] {
        out[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn word(out: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(out[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn direct_curve_leaves_all_other_fields_intact() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0B9A_4B27), 2)?;
        m.put_u32(m.g(0x0E6B_6FEC), i32::MIN as u32)?;
        m.put_f32(m.g(0x0B9A_4A90), -3.5)?;
        m.put_f32(m.g(0x0B9A_4AA8), 3.0)?;
        m.put_f32(m.g(0x0B9A_4AA4), 1.0)?;
        m.put_f32(m.g(0x0A91_3724), 0.5)?;
        let mut actual = [0xa5; 0x218];
        project(&m, &mut actual)?;
        let mut expected = [0xa5; 0x218];
        expected[0xb0..0xc0].fill(0);
        expected[0xb0..0xb4].copy_from_slice(&0.25f32.to_le_bytes());
        expected[0xbc..0xc0].copy_from_slice(&(-3.5f32).to_le_bytes());
        expected[0xd0..0xd4].copy_from_slice(&0.25f32.to_le_bytes());
        expected[0xd4..0xd8].copy_from_slice(&(-0.25f32).to_le_bytes());
        expected[0xd8..0xdc].copy_from_slice(&128f32.to_le_bytes());
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn interpolates_with_signed_index_and_one_fused_rounding() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0B9A_4B27), 1)?;
        m.put_u32(m.g(0x0E6B_6FEC), (-1i32) as u32)?;
        m.put_f32(m.g(0x0B9A_4A94), -1.0)?;
        m.put_f32(m.g(0x0B9A_4A98), f32::EPSILON)?;
        m.put_f32(m.g(0x0CD4_E270) - 0x11e50 + 0x3e0, 1.0 - f32::EPSILON)?;
        let mut out = [0; 0x218];
        project(&m, &mut out)?;
        assert_eq!(word(&out, 0xbc), -f32::EPSILON * f32::EPSILON);
        m.put_u32(m.g(0x0E6B_6FEC), i32::MIN as u32)?;
        let before = out;
        assert!(project(&m, &mut out).is_err());
        assert_eq!(out, before);
        Ok(())
    }

    #[test]
    fn clamps_finite_values_and_preserves_unordered_operand_order() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_f32(m.g(0x0B9A_4AA8), f32::NAN)?;
        let mut out = [0; 0x218];
        for (value, expected) in [(-1.0, 6400.0), (2.0, 64.0)] {
            m.put_f32(m.g(0x0A91_3724), value)?;
            project(&m, &mut out)?;
            assert_eq!(word(&out, 0xd8), expected);
        }
        m.put_f32(m.g(0x0A91_3724), f32::NAN)?;
        project(&m, &mut out)?;
        assert_eq!(word(&out, 0xd0), 1.0f32 / 0.001);
        assert_eq!(word(&out, 0xd4).to_bits(), (-0.0f32).to_bits());
        assert!(word(&out, 0xd8).is_nan());
        Ok(())
    }
}
