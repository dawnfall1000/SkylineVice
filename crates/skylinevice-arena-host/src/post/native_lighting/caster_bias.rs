//! 0032B7E7 selects a resident type-one wrapper after the cascade threshold.
use super::*;

const BIAS: u32 = 0x0c62_c498;

pub(super) fn adjusted(m: &dyn TitleMemory, item: usize, state: u8) -> Result<(usize, u8)> {
    let bias = m.u32_at(m.global(BIAS))? as i32;
    let adjusted = i32::from(state).wrapping_add(bias);
    // 0032CF39, 0032D34E and 0032B7F8. Only the middle slot has two lanes.
    let (ptr, id, lane) = match adjusted {
        ..=0 => (0x18, 0x30, 0),
        1 | 2 => (0x20, 0x34, u8::from(adjusted == 2)),
        3.. => (0x28, 0x38, 0),
    };
    if m.u8_at(item + 0x3c)? != 1 {
        return Ok((0, lane));
    }
    let wrapper = m.u64_at(item + ptr)? as usize;
    if wrapper == 0 || !crate::native_mainview::resident_type_one(m, m.u32_at(item + id)?)? {
        return Ok((0, lane));
    }
    Ok((wrapper, lane))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const ITEM: usize = 0x10000;
    const OWNER: usize = 0x20000;
    const FLAGS: usize = 0x30000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u8(ITEM + 0x3c, 1)?;
        m.put_u64(m.g(0x0e55_65a8), OWNER as u64)?;
        for i in 0..3 {
            m.put_u64(ITEM + 0x18 + 8 * i, 0x40000 + 0x1000 * i as u64)?;
            m.put_u32(ITEM + 0x30 + 4 * i, i as u32)?;
            m.put_u64(OWNER + 160 * i + 0x68, (FLAGS + 4 * i) as u64)?;
            m.put_u32(FLAGS + 4 * i, 1)?;
        }
        Ok(m)
    }

    #[test]
    fn signed_bias_wraps_before_slot_selection() -> Result<()> {
        let mut m = fixture()?;
        for (bias, expected) in [
            (-3, (0x40000, 0)),
            (-2, (0x40000, 0)),
            (-1, (0x41000, 0)),
            (0, (0x41000, 1)),
            (1, (0x42000, 0)),
            (i32::MAX, (0x40000, 0)),
        ] {
            m.put_u32(m.g(BIAS), bias as u32)?;
            assert_eq!(adjusted(&m, ITEM, 2)?, expected, "bias={bias}");
        }
        Ok(())
    }

    #[test]
    fn missing_wrapper_preserves_lane_without_fallback() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(ITEM + 0x3c, 2)?;
        assert_eq!(adjusted(&m, ITEM, 2)?, (0, 1));
        m.put_u8(ITEM + 0x3c, 1)?;
        m.put_u32(FLAGS + 4, 0)?;
        assert_eq!(adjusted(&m, ITEM, 2)?, (0, 1));
        m.put_u32(FLAGS + 4, 1)?;
        m.put_u64(ITEM + 0x20, 0)?;
        assert_eq!(adjusted(&m, ITEM, 2)?, (0, 1));
        m.put_u32(ITEM + 0x38, u32::MAX)?;
        assert_eq!(adjusted(&m, ITEM, 3)?, (0, 0));
        Ok(())
    }
}
