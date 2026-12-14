//! Billboard record selection in the alternate arm of 063487D0 (06349184..06349299).
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail, ensure};

const POOL: u32 = 0x0BF2_AF68;
const COUNT: u32 = 0x0BF2_AF70;
const BUCKETS: u32 = 0x0BF2_AF78;
const BUCKET_SIZE: usize = 0x90;
const RECORD_SIZE: usize = 0xe0;
const HANDLE_MASK: u32 = 0x3f_ffff;

pub(super) fn lookup(m: &dyn TitleMemory, handle: u32) -> Result<Option<usize>> {
    let count = m.u32_at(m.global(COUNT))? as usize;
    if count == 0 {
        return Ok(None);
    }
    let base = m.global_ptr(BUCKETS)?;
    ensure!(
        base != 0 && count.is_power_of_two(),
        "invalid billboard table {base:#x} count {count}"
    );
    count
        .checked_mul(BUCKET_SIZE)
        .and_then(|span| base.checked_add(span))
        .context("billboard table address overflow")?;

    // The sentinel expands for hashing only. Entry equality still ignores the high ten bits.
    let key = handle & HANDLE_MASK;
    let hash = if key == HANDLE_MASK { u32::MAX } else { key };
    let tag = hash as u8 & 0x7f;
    let mut index = (hash >> 7) as usize & (count - 1);
    for _ in 0..count {
        let bucket = base + index * BUCKET_SIZE;
        let mut metadata = [0; 16];
        m.read(bucket, &mut metadata)?;
        for (lane, &candidate) in metadata.iter().enumerate() {
            if candidate != tag {
                continue;
            }
            let entry = bucket + 16 + 8 * lane;
            if m.u32_at(entry)? & HANDLE_MASK != key {
                continue;
            }
            let pool = m.global_ptr(POOL)?;
            if pool == 0 {
                return Ok(None);
            }
            let slot = m.u32_at(entry + 4)? as usize;
            let record = slot
                .checked_mul(RECORD_SIZE)
                .and_then(|offset| pool.checked_add(offset))
                .context("billboard record address overflow")?;
            record
                .checked_add(RECORD_SIZE)
                .context("billboard record end overflow")?;
            return Ok(Some(record));
        }
        // VPSIGNB and VPMOVMSKB detect an empty lane after testing all tag matches.
        if metadata.contains(&0x80) {
            return Ok(None);
        }
        index = (index + 1) & (count - 1);
    }
    bail!("billboard table exhausted for handle {handle:#x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const BASE: usize = 0x20000;
    const RECORDS: usize = 0x40000;

    fn table(count: u32) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(COUNT), count)?;
        m.put_u64(m.g(BUCKETS), BASE as u64)?;
        m.put_u64(m.g(POOL), RECORDS as u64)?;
        Ok(m)
    }

    #[test]
    fn first_matching_low_22_bits_win_even_after_an_empty_lane() -> Result<()> {
        let mut m = table(1)?;
        m.write(BASE, &[0x80, 5, 5, 5])?;
        m.put_u32(BASE + 0x18, 5)?;
        m.put_u32(BASE + 0x20, 0x0040_0085)?;
        m.put_u32(BASE + 0x24, 3)?;
        m.put_u32(BASE + 0x28, 0x85)?;
        assert_eq!(lookup(&m, 0x8000_0085)?, Some(RECORDS + 3 * 0xe0));
        m.put_u64(m.g(POOL), 0)?;
        assert_eq!(lookup(&m, 0x85)?, None);
        Ok(())
    }

    #[test]
    fn probes_wrap_past_tombstones_but_stop_at_empty_buckets() -> Result<()> {
        let mut m = table(2)?;
        m.write(BASE + 0x90, &[0xfe; 16])?;
        m.put_u8(BASE + 15, 5)?;
        m.put_u32(BASE + 0x88, 0x85)?;
        assert_eq!(lookup(&m, 0x85)?, Some(RECORDS));
        assert!(lookup(&m, 0x185).is_err());
        m.put_u8(BASE + 0x90, 0x80)?;
        assert_eq!(lookup(&m, 0x85)?, None);
        assert_eq!(lookup(&table(0)?, 0x85)?, None);
        Ok(())
    }

    #[test]
    fn sentinel_expands_before_bucket_selection() -> Result<()> {
        let mut m = table(0x10000)?;
        m.put_u8(BASE + 0x7fff * 0x90, 0x80)?;
        let last = BASE + 0xffff * 0x90;
        m.put_u8(last, 0x7f)?;
        m.put_u32(last + 0x10, HANDLE_MASK)?;
        assert_eq!(lookup(&m, HANDLE_MASK)?, Some(RECORDS));
        Ok(())
    }

    #[test]
    fn invalid_table_or_record_addresses_are_errors() -> Result<()> {
        assert!(lookup(&table(3)?, 1).is_err());
        let mut m = table(1)?;
        m.put_u64(m.g(BUCKETS), 0)?;
        assert!(lookup(&m, 1).is_err());
        m.put_u64(m.g(BUCKETS), u64::MAX - 15)?;
        assert!(lookup(&m, 1).is_err());
        m.put_u64(m.g(BUCKETS), BASE as u64)?;
        m.put_u64(m.g(POOL), u64::MAX - 15)?;
        m.put_u8(BASE, 1)?;
        m.put_u32(BASE + 0x10, 1)?;
        assert!(lookup(&m, 1).is_err());
        Ok(())
    }
}
