//! 02607CC2..02607D4A filters the composite range masks before 002EB080.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn field<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "null cascade range source at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("cascade range address overflow")?;
    address
        .checked_add(N)
        .context("cascade range span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

pub(super) fn select(
    m: &dyn TitleMemory,
    source: usize,
    exclude: bool,
    special: bool,
) -> Result<[u32; 2]> {
    let count = i32::from_le_bytes(field(m, source, 0x1c)?);
    let mut selected = [0; 2];
    if count <= 0 {
        return Ok(selected);
    }
    ensure!(
        count <= 64,
        "cascade range count {count} exceeds two mask words"
    );
    for (word, result) in selected.iter_mut().enumerate() {
        let start = word * 32;
        if start >= count as usize {
            break;
        }
        let mut bits = u32::from_le_bytes(field(m, source, 0x384 + word * 4)?);
        while bits != 0 {
            let bit = bits.trailing_zeros();
            let i = start + bit as usize;
            if i >= count as usize {
                break;
            }
            bits &= bits - 1;
            let records = usize::from_le_bytes(field(m, source, 0x48)?);
            if field::<1>(m, records, 96 * i + 0x4b)?[0] & 1 == 0 {
                continue;
            }
            // 02607D15..32 only reads the flag table for enabled predicates.
            if exclude || special {
                let flags = usize::from_le_bytes(field(m, source, 0x10)?);
                let value = field::<1>(m, flags, 16 * i + 0xa)?[0];
                if (exclude && value & 1 != 0) || (special && value & 4 == 0) {
                    continue;
                }
            }
            *result |= 1 << bit;
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SOURCE: usize = 0x10000;
    const RECORDS: usize = 0x20000;
    const FLAGS: usize = 0x30000;

    #[test]
    fn filters_the_live_mask_with_independent_predicates() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SOURCE + 0x1c, 22)?;
        m.put_u32(SOURCE + 0x384, 0x38000)?;
        m.put_u64(SOURCE + 0x48, RECORDS as u64)?;
        for i in [15, 16, 17] {
            m.put_u8(RECORDS + i * 96 + 0x4b, 1)?;
        }
        assert_eq!(select(&m, SOURCE, false, false)?, [0x38000, 0]);
        m.put_u64(SOURCE + 0x10, FLAGS as u64)?;
        m.put_u8(FLAGS + 15 * 16 + 0xa, 5)?;
        m.put_u8(FLAGS + 16 * 16 + 0xa, 4)?;
        assert_eq!(select(&m, SOURCE, true, false)?, [0x30000, 0]);
        assert_eq!(select(&m, SOURCE, false, true)?, [0x18000, 0]);
        assert_eq!(select(&m, SOURCE, true, true)?, [0x10000, 0]);
        m.put_u8(RECORDS + 16 * 96 + 0x4b, 2)?;
        assert_eq!(select(&m, SOURCE, true, true)?, [0, 0]);
        Ok(())
    }

    #[test]
    fn preserves_word_boundaries_and_signed_count() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SOURCE + 0x384, 1 << 31)?;
        m.put_u32(SOURCE + 0x388, 1 << 31 | 1)?;
        m.put_u64(SOURCE + 0x48, RECORDS as u64)?;
        for i in [31, 32, 63] {
            m.put_u8(RECORDS + 96 * i + 0x4b, 1)?;
        }
        for (count, expected) in [
            (u32::MAX, [0, 0]),
            (0, [0, 0]),
            (32, [1 << 31, 0]),
            (33, [1 << 31, 1]),
            (64, [1 << 31, 1 << 31 | 1]),
        ] {
            m.put_u32(SOURCE + 0x1c, count)?;
            assert_eq!(select(&m, SOURCE, false, false)?, expected);
        }
        m.put_u32(SOURCE + 0x1c, 65)?;
        assert!(select(&m, SOURCE, false, false).is_err());
        Ok(())
    }

    #[test]
    fn only_selected_and_enabled_records_need_flag_storage() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SOURCE + 0x1c, 1)?;
        m.put_u32(SOURCE + 0x384, 2)?;
        assert_eq!(select(&m, SOURCE, true, true)?, [0, 0]);
        m.put_u32(SOURCE + 0x384, 1)?;
        assert!(select(&m, SOURCE, true, true).is_err());
        m.put_u64(SOURCE + 0x48, RECORDS as u64)?;
        assert_eq!(select(&m, SOURCE, true, true)?, [0, 0]);
        m.put_u8(RECORDS + 0x4b, 1)?;
        assert!(select(&m, SOURCE, false, true).is_err());
        m.put_u64(SOURCE + 0x10, u64::MAX)?;
        assert!(select(&m, SOURCE, true, false).is_err());
        Ok(())
    }
}
