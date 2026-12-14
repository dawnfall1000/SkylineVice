//! Particle 5DA02933 row at 00B7FD3E..00B7FE83 and 08211933..082119D7.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const KEY: u32 = 0x0E77_D2E8;
const VALUES: u32 = 0x0E77_D330;
const COUNT: u32 = 0x0ABC_7104;
const RECORDS: u32 = 0x0ABC_70E8;

fn read<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "missing particle view table at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("particle view address overflow")?;
    address
        .checked_add(N)
        .context("particle view span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

fn lookup(m: &dyn TitleMemory, definition: usize) -> Result<u32> {
    let len = usize::from(u16::from_le_bytes(read(m, definition, 0x378)?));
    if len == 0 {
        return Ok(u32::MAX);
    }
    let pairs = usize::from_le_bytes(read(m, definition, 0x370)?);
    let key = m.u32_at(m.global(KEY))?;
    // The title takes the first equal key, including when a definition repeats it.
    let mut lo = 0;
    let mut hi = len;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if u32::from_le_bytes(read(m, pairs, mid * 8)?) < key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == len || u32::from_le_bytes(read(m, pairs, lo * 8)?) != key {
        return Ok(u32::MAX);
    }
    let count = usize::from(m.u16_at(m.global(COUNT))?);
    if count == 0 {
        return Ok(u32::MAX);
    }
    let value = u32::from_le_bytes(read(m, pairs, lo * 8 + 4)?);
    for i in 0..count {
        if m.u32_at(m.global(VALUES) + 4 * i)? == value {
            // The packed record holds an unaligned qword. Only EAX is published.
            let bytes = read(m, m.global_ptr(RECORDS)?, 12 * i + 4)?;
            return Ok(u64::from_le_bytes(bytes) as u32);
        }
    }
    Ok(u32::MAX)
}

pub(super) fn view_row(
    m: &dyn TitleMemory,
    definition: usize,
    base: &[u8; 0x180],
    viewport: u32,
) -> Result<[u8; 16]> {
    // The primary producer reuses the C8D4D241 scratch after publishing it.
    let mut row = [0; 16];
    row.copy_from_slice(&base[..16]);
    row[..4].copy_from_slice(&viewport.to_le_bytes());
    row[4..8].copy_from_slice(&lookup(m, definition)?.to_le_bytes());
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const DEF: usize = 0x10000;
    const PAIRS: usize = 0x20000;
    const ROWS: usize = 0x30000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(DEF + 0x370, PAIRS as u64)?;
        m.write(DEF + 0x378, &4u16.to_le_bytes())?;
        for (i, (key, value)) in [(2, 1), (0x80000000, 9), (0x80000000, 7), (0xfffffffe, 2)]
            .into_iter()
            .enumerate()
        {
            m.put_u32(PAIRS + 8 * i, key)?;
            m.put_u32(PAIRS + 8 * i + 4, value)?;
        }
        m.put_u32(m.g(KEY), 0x80000000)?;
        m.write(m.g(COUNT), &4u16.to_le_bytes())?;
        m.put_u64(m.g(RECORDS), ROWS as u64)?;
        for (i, value) in [7, 2, 9, 9].into_iter().enumerate() {
            m.put_u32(m.g(VALUES) + 4 * i, value)?;
        }
        m.put_u64(ROWS + 28, 0x87654321_12345678)?;
        Ok(m)
    }

    #[test]
    fn first_matches_and_preserved_emitter_words() -> Result<()> {
        let m = fixture()?;
        let mut base = [0xaa; 0x180];
        base[8..16].copy_from_slice(&0x01020304_aabbccddu64.to_le_bytes());
        for viewport in [0u32, 2] {
            let row = view_row(&m, DEF, &base, viewport)?;
            assert_eq!(row[..4], viewport.to_le_bytes());
            assert_eq!(row[4..8], 0x12345678u32.to_le_bytes());
            assert_eq!(row[8..], base[8..16]);
        }
        Ok(())
    }

    #[test]
    fn missing_key_value_and_invalid_record_use_sentinel() -> Result<()> {
        let mut m = fixture()?;
        for key in [0, 3, u32::MAX, 2] {
            m.put_u32(m.g(KEY), key)?;
            assert_eq!(lookup(&m, DEF)?, u32::MAX);
        }
        m.put_u32(m.g(KEY), 0x80000000)?;
        m.put_u64(ROWS + 28, u64::MAX)?;
        assert_eq!(lookup(&m, DEF)?, u32::MAX);
        m.put_u64(m.g(RECORDS), 0)?;
        assert!(lookup(&m, DEF).is_err());
        m.write(m.g(COUNT), &0u16.to_le_bytes())?;
        assert_eq!(lookup(&m, DEF)?, u32::MAX);
        m.put_u64(DEF + 0x370, 0)?;
        m.write(DEF + 0x378, &0u16.to_le_bytes())?;
        assert_eq!(lookup(&m, DEF)?, u32::MAX);
        Ok(())
    }
}
