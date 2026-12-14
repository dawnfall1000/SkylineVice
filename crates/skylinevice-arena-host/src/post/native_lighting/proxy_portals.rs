//! Portal records selected for the later per-light tests in 062F6D30.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const ENABLE: u32 = 0x0BED_56F3;
const BANKS: u32 = 0x0BED_5700;
const BANK_BYTES: usize = 0x10690;
const COUNT: usize = 0x10680;
const STRIDE: usize = 0xc0;

pub(super) fn candidates(m: &dyn TitleMemory, bank: usize, count: u32) -> Result<Vec<usize>> {
    // 062F92EC..9324 tests the bank and the number of selected lights first.
    let enabled = m.global(ENABLE).checked_add(bank).context("portal gate overflow")?;
    let mut gate = [0];
    m.read_gpu_input(enabled, &mut gate)?;
    if gate[0] == 0 || count == 0 {
        return Ok(Vec::new());
    }
    let base = bank
        .checked_mul(BANK_BYTES)
        .and_then(|offset| m.global(BANKS).checked_add(offset))
        .context("portal bank address overflow")?;
    base.checked_add(BANK_BYTES).context("portal bank span overflow")?;
    let mut bytes = [0; 4];
    m.read_gpu_input(base + COUNT, &mut bytes)?;
    let number = i32::from_le_bytes(bytes);
    if number <= 0 {
        return Ok(Vec::new());
    }
    let number = number as usize;
    ensure!(number <= COUNT / STRIDE, "portal candidate count {number} exceeds bank {bank}");
    // 062FADC0..ADF2 visits the bank in source order. The validated span
    // bounds both flag bytes for every record before the count field.
    let mut result = Vec::new();
    for index in 0..number {
        let record = base + index * STRIDE;
        if m.u8_at(record + 0x9f)? == 1 && m.u8_at(record + 0x9e)? == 1 {
            result.push(record);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn portal_candidates_respect_gates_and_signed_count() -> Result<()> {
        let mut m = FakeMemory::default();
        let number = m.g(BANKS) + COUNT;
        m.put_u32(number, (COUNT / STRIDE + 1) as u32)?;
        assert!(candidates(&m, 0, 1)?.is_empty());
        m.put_u8(m.g(ENABLE), 1)?;
        assert!(candidates(&m, 0, 0)?.is_empty());
        assert!(candidates(&m, 0, 1).is_err());
        for n in [0, u32::MAX] {
            m.put_u32(number, n)?;
            assert!(candidates(&m, 0, 1)?.is_empty());
        }
        assert!(candidates(&m, usize::MAX, 1).is_err());
        Ok(())
    }

    #[test]
    fn portal_candidates_filter_both_flags_in_bank_order() -> Result<()> {
        let mut m = FakeMemory::default();
        let base = m.g(BANKS) + BANK_BYTES;
        m.put_u8(m.g(ENABLE) + 1, 2)?;
        m.put_u32(base + COUNT, 5)?;
        for (index, flags) in [[1, 1], [1, 2], [0, 1], [1, 1], [1, 0]].iter().enumerate() {
            m.write(base + index * STRIDE + 0x9e, flags)?;
        }
        assert_eq!(candidates(&m, 1, 1)?, vec![base, base + 3 * STRIDE]);
        Ok(())
    }
}
