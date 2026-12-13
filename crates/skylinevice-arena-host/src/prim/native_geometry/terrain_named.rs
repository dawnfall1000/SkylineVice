//! 032E6DA3..032E6EC8 looks up the named array behind terrain item +A34.
//! Return the backing before 032E6F2A..032E6F74 converts its view to a T32.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail};

const COUNT: u32 = 0x0E3B_D3E8;
const TABLE: u32 = 0x0E3B_D3F0;
const KEY: u64 = 0x6822_39AA_6044_D0FA;
const HASH: u32 = 0x5145_3498;

pub(super) fn backing(mem: &dyn TitleMemory) -> Result<Option<usize>> {
    let count = mem.u32_at(mem.global(COUNT))?;
    if count == 0 {
        return Ok(None);
    }
    let table = mem.global_ptr(TABLE)?;
    if table == 0 {
        return Ok(None);
    }
    let mask = count - 1;
    let mut slot = HASH & mask;
    for _ in 0..count {
        let entry = (slot as usize)
            .checked_mul(16)
            .and_then(|offset| table.checked_add(offset))
            .filter(|address| address.checked_add(15).is_some())
            .context("terrain named texture entry address overflow")?;
        match mem.u64_at(entry)? {
            0 => return Ok(None),
            KEY => {
                let ptr = mem.u64_at(entry + 8)? as usize;
                return Ok((ptr != 0).then_some(ptr));
            }
            _ => slot = (slot + 1) & mask,
        }
    }
    bail!("terrain named texture table exhausted {count} probes for {KEY:#x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const BASE: usize = 0x20000;

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(COUNT), 16)?;
        mem.put_u64(mem.g(TABLE), BASE as u64)?;
        Ok(mem)
    }

    #[test]
    fn collisions_wrap_and_require_the_full_key() -> Result<()> {
        let mut mem = fixture()?;
        // The first probe is slot 8. The colliding keys share the low dword.
        for i in 8..16 {
            mem.put_u64(BASE + 16 * i, KEY ^ ((i as u64) << 32))?;
            mem.put_u64(BASE + 16 * i + 8, 0xdead)?;
        }
        mem.put_u64(BASE, KEY)?;
        mem.put_u64(BASE + 8, 0x1_0000_1234)?;
        assert_eq!(backing(&mem)?, Some(0x1_0000_1234));
        mem.put_u64(BASE + 8, 0)?;
        assert_eq!(backing(&mem)?, None);
        Ok(())
    }

    #[test]
    fn empty_slot_stops_before_a_later_match() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u64(BASE + 9 * 16, KEY)?;
        mem.put_u64(BASE + 9 * 16 + 8, 123)?;
        assert_eq!(backing(&mem)?, None);
        mem.put_u64(mem.g(TABLE), 0)?;
        assert_eq!(backing(&mem)?, None);
        assert_eq!(backing(&FakeMemory::default())?, None);
        Ok(())
    }

    #[test]
    fn full_table_checks_last_probe_and_rejects_exhaustion_or_overflow() -> Result<()> {
        let mut mem = fixture()?;
        for i in 0..16 {
            mem.put_u64(BASE + i * 16, 1)?;
        }
        assert!(backing(&mem).is_err());
        mem.put_u64(BASE + 7 * 16, KEY)?;
        mem.put_u64(BASE + 7 * 16 + 8, 321)?;
        assert_eq!(backing(&mem)?, Some(321));
        mem.put_u64(mem.g(TABLE), u64::MAX - 8 * 16)?;
        assert!(backing(&mem).is_err());
        Ok(())
    }
}
