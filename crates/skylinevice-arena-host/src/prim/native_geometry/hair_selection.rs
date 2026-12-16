//! Job 79 calls 02AB5370 at 011E9A5E and 011E9A83, in pass order.
use super::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const SECOND_PASS: u32 = 0x0BF0_0F00;
const FILTER: u32 = 0x0BF0_32F7;
const TABLE: u32 = 0x0E67_6588;
const COUNT: u32 = 0x0E67_65A4;
const INDICES: u32 = 0x0E67_65A8;
const STRIDE: usize = 0xF0;

/// Keep every selected occurrence, including an explicit zero draw count.
pub(super) fn selected(m: &dyn TitleMemory, mask: u64) -> Result<Vec<(usize, u8, u8)>> {
    let mut rows = Vec::new();
    for pass in 0..=1u8 {
        if pass == 1 && m.u8_at(m.global(SECOND_PASS))? == 0 {
            break;
        }
        let count = m.u32_at(m.global(COUNT))? as usize;
        if count == 0 {
            continue;
        }
        let table = m.global_ptr(TABLE)?;
        let indices = m.global_ptr(INDICES)?;
        ensure!(
            table != 0 && indices != 0,
            "missing hair table or indices for {count} entries"
        );
        count
            .checked_mul(2)
            .and_then(|n| indices.checked_add(n))
            .context("hair index span overflow")?;
        // 02AB5950..02AB59BC walks the ushort list, not the table itself.
        for i in 0..count {
            let index = usize::from(m.u16_at(indices + 2 * i)?);
            let record = table
                .checked_add(index * STRIDE)
                .context("hair record overflow")?;
            record
                .checked_add(STRIDE)
                .context("hair record span overflow")?;
            if m.u64_at(record + 0x30)? & mask == 0 {
                continue;
            }
            let flags = m.u32_at(record + 0xE8)?;
            if flags & (1 << 14) != 0
                || (flags >> 13) & 1 != u32::from(pass)
                || m.u32_at(record + 0xBC)? == 0
                || (flags & (1 << 18) != 0 && m.u8_at(m.global(FILTER))? & 1 != 0)
            {
                continue;
            }
            // 02AB5A8C: only the multi-rectangle branch consumes +DB.
            let draws = if flags & (1 << 5) == 0 {
                1
            } else {
                m.u8_at(record + 0xDB)?
            };
            rows.push((record, pass, draws));
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    const BASE: usize = 0x20000;
    const LIST: usize = 0x10000;
    const MASK: u64 = 1 << 62;

    fn fixture(indices: &[u16]) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(COUNT), indices.len() as u32)?;
        m.put_u64(m.g(TABLE), BASE as u64)?;
        m.put_u64(m.g(INDICES), LIST as u64)?;
        for (i, &index) in indices.iter().enumerate() {
            m.write(LIST + 2 * i, &index.to_le_bytes())?;
            let at = BASE + usize::from(index) * STRIDE;
            m.put_u64(at + 0x30, MASK)?;
            m.put_u32(at + 0xBC, 1 << 31)?;
        }
        Ok(m)
    }

    #[test]
    fn pass_order_preserves_duplicate_indices_and_explicit_zero() -> Result<()> {
        let mut m = fixture(&[2, 1, 0, 1, 2])?;
        let one = BASE + STRIDE;
        let two = BASE + 2 * STRIDE;
        m.put_u32(two + 0xE8, (1 << 13) | (1 << 5))?;
        m.put_u8(two + 0xDB, 255)?;
        m.put_u32(one + 0xE8, 1 << 5)?;
        m.put_u8(BASE + 0xDB, 4)?;
        let mut expected = vec![(one, 0, 0), (BASE, 0, 1), (one, 0, 0)];
        assert_eq!(selected(&m, MASK)?, expected);
        m.put_u8(m.g(SECOND_PASS), 0x80)?;
        expected.extend([(two, 1, 255); 2]);
        assert_eq!(selected(&m, MASK)?, expected);
        Ok(())
    }

    #[test]
    fn mask_disabled_empty_and_conditional_filter_gates() -> Result<()> {
        let mut m = fixture(&[0, 1, 2, 3, 4])?;
        m.put_u64(BASE + 0x30, 1)?;
        m.put_u32(BASE + STRIDE + 0xE8, 1 << 14)?;
        m.put_u32(BASE + 2 * STRIDE + 0xBC, 0)?;
        m.put_u32(BASE + 3 * STRIDE + 0xE8, 1 << 18)?;
        m.put_u8(m.g(FILTER), 2)?;
        let last = (BASE + 4 * STRIDE, 0, 1);
        assert_eq!(selected(&m, MASK)?, [(BASE + 3 * STRIDE, 0, 1), last]);
        m.put_u8(m.g(FILTER), 3)?;
        assert_eq!(selected(&m, MASK)?, [last]);
        assert!(selected(&m, 0)?.is_empty());
        Ok(())
    }

    #[test]
    fn empty_needs_no_table_and_nonempty_checks_address_spans() -> Result<()> {
        assert!(selected(&FakeMemory::default(), MASK)?.is_empty());
        let mut m = fixture(&[0])?;
        m.put_u64(m.g(INDICES), u64::MAX)?;
        assert!(selected(&m, MASK).is_err());
        m.put_u64(m.g(INDICES), LIST as u64)?;
        m.put_u64(m.g(TABLE), u64::MAX - 4)?;
        assert!(selected(&m, MASK).is_err());
        Ok(())
    }
}
