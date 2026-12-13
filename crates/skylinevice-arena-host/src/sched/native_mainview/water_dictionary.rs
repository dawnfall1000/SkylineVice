//! Row 24, 0617016D..06170548, and the uncached row 22 lookup at 0092CD90.
//! The callers have different sentinel and empty-dictionary behavior.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail};
use std::cmp::Ordering;

const HANDLE: u32 = 0x0DC9_0B70;
const TAIL_HANDLE: u32 = 0x0AAA_BD3C;
const TAIL_HASH: u32 = 0x4B60_199A;
const INDEX_MASK: u32 = 0x003F_FFFF;
const TABLE: u32 = 0x0E79_23E8;
const STRIDE: u32 = 0x0E79_23F0;
const FALLBACK: u32 = 0x0E79_9740;

fn field(base: usize, offset: usize, size: usize) -> Result<usize> {
    let address = base
        .checked_add(offset)
        .context("water TXD address overflow")?;
    address
        .checked_add(size)
        .context("water TXD field overflow")?;
    Ok(address)
}

fn ptr(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(mem.u64_at(field(base, offset, 8)?)? as usize)
}

fn count(mem: &dyn TitleMemory, dict: usize) -> Result<usize> {
    Ok(usize::from(mem.u16_at(field(dict, 0x28, 2)?)?))
}

// A matching hash with a null texture terminates the search. Only a
// missing hash advances to a parent or the single fallback dictionary.
fn find(mem: &dyn TitleMemory, dict: usize, len: usize, hash: u32) -> Result<Option<usize>> {
    if len == 0 {
        return Ok(None);
    }
    let keys = ptr(mem, dict, 0x20)?;
    let (mut lo, mut end) = (0, len);
    while lo < end {
        // Stock uses the lower midpoint. The u16 count bounds both products.
        let mid = (lo + end - 1) / 2;
        match mem.u32_at(field(keys, mid * 4, 4)?)?.cmp(&hash) {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => end = mid,
            Ordering::Equal => return Ok(Some(ptr(mem, ptr(mem, dict, 0x30)?, mid * 8)?)),
        }
    }
    Ok(None)
}

fn dictionary_at(mem: &dyn TitleMemory, index: u32) -> Result<usize> {
    // The title multiplies in EAX before adding the table pointer.
    let offset = index.wrapping_mul(mem.u32_at(mem.global(STRIDE))?);
    ptr(mem, mem.global_ptr(TABLE)?, offset as usize)
}

fn search(mem: &dyn TitleMemory, mut dict: usize, hash: u32, require_first_entries: bool) -> Result<usize> {
    let mut len = if dict == 0 { 0 } else { count(mem, dict)? };
    if require_first_entries && len == 0 {
        return Ok(0);
    }
    while dict != 0 {
        if let Some(texture) = find(mem, dict, len, hash)? {
            return Ok(texture);
        }
        dict = ptr(mem, dict, 0x10)?;
        if dict != 0 {
            len = count(mem, dict)?;
        }
    }
    let fallback = mem.global_ptr(FALLBACK)?;
    if fallback == 0 {
        return Ok(0);
    }
    Ok(find(mem, fallback, count(mem, fallback)?, hash)?.unwrap_or(0))
}

/// 019851E3 uses the same parent and fallback search with a distinct hash.
pub(crate) fn lighting_dictionary(mem: &dyn TitleMemory, index: u32, hash: u32) -> Result<usize> {
    search(mem, dictionary_at(mem, index)?, hash, false)
}

pub(super) fn tail_texture(mem: &dyn TitleMemory) -> Result<usize> {
    let index = mem.u32_at(mem.global(TAIL_HANDLE))? & INDEX_MASK;
    let index = if index == INDEX_MASK { u32::MAX } else { index };
    search(mem, dictionary_at(mem, index)?, TAIL_HASH, false)
}

fn lookup(mem: &dyn TitleMemory, hash: u32) -> Result<usize> {
    let index = mem.u32_at(mem.global(HANDLE))? & INDEX_MASK;
    if index == INDEX_MASK {
        return Ok(0);
    }
    search(mem, dictionary_at(mem, index)?, hash, true)
}

pub(super) fn texture(mem: &mut dyn TitleMemory, cell: u32) -> Result<usize> {
    let hash = match cell {
        0x0DC9_0B88 => 0xEFC0_5BBF,
        0x0DC9_0B90 => 0x98D5_B7CD,
        0x0DC9_0B98 => 0x230B_EEF4,
        0x0DC9_0B78 => 0xF8AB_FE2D,
        _ => bail!("unknown water texture cache {cell:#x}"),
    };
    let cached = mem.global_ptr(cell)?;
    if cached != 0 {
        return Ok(cached);
    }
    let value = lookup(mem, hash)?;
    mem.put_u64(mem.global(cell), value as u64)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const BASE: usize = 0x10000;
    const CHILD: usize = 0x20000;
    const PARENT: usize = 0x30000;
    const LAST: usize = 0x40000;
    const CELL: u32 = 0x0DC9_0B88;
    const KEY: u32 = 0xEFC0_5BBF;

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(HANDLE), 0xC000_0002)?;
        mem.put_u32(mem.g(STRIDE), 0x8000_0020)?;
        mem.put_u64(mem.g(TABLE), BASE as u64)?;
        mem.put_u64(BASE + 0x40, CHILD as u64)?;
        mem.put_u64(mem.g(FALLBACK), LAST as u64)?;
        Ok(mem)
    }

    fn dictionary(mem: &mut FakeMemory, dict: usize, entries: &[(u32, u64)]) -> Result<()> {
        mem.put_u64(dict + 0x20, (dict + 0x100) as u64)?;
        mem.write(dict + 0x28, &(entries.len() as u16).to_le_bytes())?;
        mem.put_u64(dict + 0x30, (dict + 0x200) as u64)?;
        for (i, &(key, value)) in entries.iter().enumerate() {
            mem.put_u32(dict + 0x100 + i * 4, key)?;
            mem.put_u64(dict + 0x200 + i * 8, value)?;
        }
        Ok(())
    }

    #[test]
    fn tail_uses_wrapping_sentinel_and_searches_past_an_empty_first_dictionary() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(mem.g(TAIL_HANDLE), 0xC000_0000 | INDEX_MASK)?;
        mem.put_u32(mem.g(STRIDE), 0x20)?;
        mem.put_u64(BASE + 0xFFFF_FFE0, CHILD as u64)?;
        mem.put_u64(CHILD + 0x10, PARENT as u64)?;
        dictionary(&mut mem, PARENT, &[(TAIL_HASH, 42)])?;
        dictionary(&mut mem, LAST, &[(TAIL_HASH, 73)])?;
        assert_eq!(tail_texture(&mem)?, 42);
        dictionary(&mut mem, PARENT, &[(TAIL_HASH, 0)])?;
        assert_eq!(tail_texture(&mem)?, 0);
        dictionary(&mut mem, PARENT, &[(TAIL_HASH + 1, 42)])?;
        assert_eq!(tail_texture(&mem)?, 73);
        Ok(())
    }

    #[test]
    fn four_unsigned_keys_use_masked_index_and_wrapping_stride() -> Result<()> {
        let mut mem = fixture()?;
        dictionary(
            &mut mem,
            CHILD,
            &[
                (0x230B_EEF4, 11),
                (0x98D5_B7CD, 22),
                (KEY, 33),
                (0xF8AB_FE2D, 44),
            ],
        )?;
        for (cell, expected) in [
            (0x0DC9_0B78, 44),
            (CELL, 33),
            (0x0DC9_0B90, 22),
            (0x0DC9_0B98, 11),
        ] {
            assert_eq!(texture(&mut mem, cell)?, expected);
            assert_eq!(mem.global_ptr(cell)?, expected);
        }
        mem.put_u32(mem.g(HANDLE), u32::MAX)?;
        assert_eq!(texture(&mut mem, CELL)?, 33);
        Ok(())
    }

    #[test]
    fn lower_midpoint_null_match_stops_search_and_zero_is_retryable() -> Result<()> {
        let mut mem = fixture()?;
        dictionary(&mut mem, CHILD, &[(KEY, 0), (KEY, 1)])?;
        dictionary(&mut mem, PARENT, &[(KEY, 2)])?;
        dictionary(&mut mem, LAST, &[(KEY, 3)])?;
        mem.put_u64(CHILD + 0x10, PARENT as u64)?;
        assert_eq!(texture(&mut mem, CELL)?, 0);
        dictionary(&mut mem, CHILD, &[(KEY - 1, 4)])?;
        assert_eq!(texture(&mut mem, CELL)?, 2);
        Ok(())
    }

    #[test]
    fn fallback_only_after_live_chain_miss_and_never_its_parent() -> Result<()> {
        let mut mem = fixture()?;
        dictionary(&mut mem, LAST, &[(KEY, 7)])?;
        mem.put_u64(CHILD + 0x10, LAST as u64)?;
        assert_eq!(texture(&mut mem, CELL)?, 0);
        mem.put_u64(BASE + 0x40, 0)?;
        assert_eq!(texture(&mut mem, CELL)?, 0);
        mem.put_u64(BASE + 0x40, CHILD as u64)?;
        dictionary(&mut mem, CHILD, &[(KEY + 1, 8)])?;
        mem.put_u64(CHILD + 0x10, 0)?;
        mem.put_u32(mem.g(HANDLE), INDEX_MASK)?;
        assert_eq!(texture(&mut mem, CELL)?, 0);
        mem.put_u32(mem.g(HANDLE), 2)?;
        dictionary(&mut mem, PARENT, &[(KEY - 1, 9)])?;
        mem.put_u64(PARENT + 0x10, LAST as u64)?;
        mem.put_u64(mem.g(FALLBACK), PARENT as u64)?;
        assert_eq!(texture(&mut mem, CELL)?, 0);
        mem.put_u64(mem.g(FALLBACK), LAST as u64)?;
        assert_eq!(texture(&mut mem, CELL)?, 7);
        Ok(())
    }

    #[test]
    fn address_overflow_does_not_publish_a_texture() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u64(mem.g(TABLE), u64::MAX - 0x40)?;
        assert!(texture(&mut mem, CELL).is_err());
        assert!(!mem.bytes.contains_key(&mem.g(CELL)));
        Ok(())
    }
}
