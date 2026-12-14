//! Level 3, type 0, mode 0 after the registration branch in 06408B20.
use super::super::rt_parts::DrawSet;
use super::field;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};

const ROTATION: u32 = 0x0e79_9638;
const TYPE_ONE_ROTATION: u32 = 0x0e79_25a0;
const OWNER: u32 = 0x0e55_65a8;
const ID_MASK: u32 = 0x003f_ffff;
const INDEX_MASK: u32 = 0x0fff_ffff;

fn pointer(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(usize::try_from(m.u64_at(field(base, offset, 8)?)?)?)
}

fn resident(m: &dyn TitleMemory, rotation: u32, id: u32) -> Result<bool> {
    let index = id.wrapping_add(m.u32_at(field(m.global(rotation), 0, 4)?)?) & INDEX_MASK;
    let owner = pointer(m, m.global(OWNER), 0)?;
    if index == INDEX_MASK {
        let flags = pointer(m, owner, 0x7688)?;
        return Ok(m.u32_at(field(flags, 0x104948, 4)?)? & 0x4000 != 0);
    }
    // Both offsets fit in u32 even at the largest 28-bit index.
    let slot = index % 503;
    let q = index / 503;
    let words = pointer(m, owner, (160 * slot + 0x68) as usize)?;
    let word = m.u32_at(field(words, (4 * (q / 32)) as usize, 4)?)?;
    Ok(word & (1 << (q % 32)) != 0)
}

// Shared by RT level selection and 0032B369..0032B3D7 / 0032E5C2.
// The invalid 22-bit ID exits before rotation. The rotated 28-bit
// sentinel instead selects the owner's special residency flag.
pub(crate) fn resident_type_one(m: &dyn TitleMemory, raw: u32) -> Result<bool> {
    let id = raw & ID_MASK;
    if id == ID_MASK {
        return Ok(false);
    }
    resident(m, TYPE_ONE_ROTATION, id)
}

pub(in super::super) fn type_zero(m: &dyn TitleMemory, child: usize) -> Result<Option<DrawSet>> {
    // 064093C0 and 0640ABF8. Only a missing or nonresident wrapper
    // permits fallback. A resident wrapper owns the level-zero result.
    for (wrapper_offset, id_offset) in [(0x28, 0x38), (0x18, 0x30)] {
        let wrapper = pointer(m, child, wrapper_offset)?;
        if wrapper == 0 {
            continue;
        }
        let id = m.u32_at(field(child, id_offset, 4)?)? & ID_MASK;
        if id == ID_MASK || !resident(m, ROTATION, id)? {
            continue;
        }
        // 0640AF06 and 064126B0.
        let drawable = pointer(m, wrapper, 0x18)?;
        ensure!(
            drawable != 0,
            "null RT drawable in resident wrapper {wrapper:#x}"
        );
        return level_zero(m, drawable);
    }
    Ok(None)
}

fn level_zero(m: &dyn TitleMemory, drawable: usize) -> Result<Option<DrawSet>> {
    let set = pointer(m, drawable, 0x50)?;
    if set == 0 {
        return Ok(None);
    }
    let count = m.u16_at(field(set, 8, 2)?)?;
    if count == 0 {
        return Ok(None);
    }
    Ok(Some(DrawSet {
        drawable,
        materials: pointer(m, drawable, 0x10)?,
        set,
        level: 0,
        count,
    }))
}

// 06409226..92D3. For the retail type-one vtable, slot 58h reads
// the count at child->70h + 4. The alternate route uses +90h alone.
fn type_one_enabled(m: &dyn TitleMemory, child: usize) -> Result<bool> {
    if m.u8_at(field(child, 0x5d, 1)?)? & 2 != 0 {
        return Ok(pointer(m, child, 0x90)? != 0);
    }
    let table = pointer(m, child, 0)?;
    ensure!(
        pointer(m, table, 0x58)? == m.global(0x07d1_18d0),
        "unresolved RT child slot 58h"
    );
    let list = pointer(m, child, 0x70)?;
    if m.u32_at(field(list, 4, 4)?)? == 0 {
        return Ok(false);
    }
    let record = pointer(m, list, 8)?;
    Ok(record != 0 && m.u8_at(field(record, 0x8c, 1)?)? & 7 == 2)
}

// 064092F8 and 0640BF74. Unlike type zero, these slots hold drawables
// directly. 0640C15E passes the parent matrix with level zero.
pub(in super::super) fn type_one(m: &dyn TitleMemory, child: usize) -> Result<Option<DrawSet>> {
    if !type_one_enabled(m, child)? {
        return Ok(None);
    }
    for (slot, word) in [(0x28, 0x38), (0x18, 0x30)] {
        let drawable = pointer(m, child, slot)?;
        if drawable == 0 {
            continue;
        }
        if resident_type_one(m, m.u32_at(field(child, word, 4)?)?)? {
            return level_zero(m, drawable);
        }
    }
    anyhow::bail!("enabled RT type-one child has no resident drawable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CHILD: usize = 0x10000;
    const WRAPPER: usize = 0x20000;
    const DRAWABLE: usize = 0x30000;
    const SET: usize = 0x40000;
    const TABLE: usize = 0x50000;
    const WORDS: usize = 0x70000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(OWNER), TABLE as u64)?;
        m.put_u32(m.g(ROTATION), 1)?;
        m.put_u64(CHILD + 0x28, WRAPPER as u64)?;
        m.put_u32(CHILD + 0x38, 0xffc0_0000 | (503 * 35 + 6))?;
        m.put_u64(TABLE + 160 * 7 + 0x68, WORDS as u64)?;
        m.put_u32(WORDS + 4, 1 << 3)?;
        m.put_u64(WRAPPER + 0x18, DRAWABLE as u64)?;
        m.put_u64(DRAWABLE + 0x50, SET as u64)?;
        m.put_u64(DRAWABLE + 0x10, 0x8888)?;
        m.put_u32(SET + 8, 0xffff_0003)?;
        Ok(m)
    }

    #[test]
    fn type_one_masks_flags_before_using_its_own_rotation() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(ROTATION), 0)?;
        m.put_u32(m.g(TYPE_ONE_ROTATION), 1)?;
        let id = 503 * 35 + 6;
        assert!(resident_type_one(&m, id)?);
        assert!(resident_type_one(&m, id | !ID_MASK)?);
        m.put_u32(WORDS + 4, 0)?;
        assert!(!resident_type_one(&m, id)?);
        Ok(())
    }

    #[test]
    fn type_one_distinguishes_invalid_id_from_rotated_sentinel() -> Result<()> {
        let empty = FakeMemory::default();
        assert!(!resident_type_one(&empty, ID_MASK)?);
        assert!(!resident_type_one(&empty, u32::MAX)?);
        let mut m = fixture()?;
        m.put_u32(m.g(TYPE_ONE_ROTATION), u32::MAX - 2)?;
        m.put_u64(TABLE + 0x7688, WORDS as u64)?;
        m.put_u32(WORDS + 0x104948, 0x4000)?;
        assert!(resident_type_one(&m, 2)?);
        m.put_u32(WORDS + 0x104948, !0x4000)?;
        assert!(!resident_type_one(&m, 2)?);
        Ok(())
    }

    #[test]
    fn type_one_uses_direct_drawable_and_its_own_stream_base() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(CHILD + 0x5d, 2)?;
        m.put_u64(CHILD + 0x90, 0)?;
        assert_eq!(type_one(&m, CHILD)?, None);
        m.put_u64(CHILD + 0x90, 1)?;
        m.put_u32(m.g(ROTATION), 0)?;
        m.put_u32(m.g(0x0e79_25a0), 1)?;
        m.put_u64(CHILD + 0x28, DRAWABLE as u64)?;
        assert_eq!(type_one(&m, CHILD)?.unwrap().drawable, DRAWABLE);
        m.put_u8(CHILD + 0x5d, 0)?;
        m.put_u64(CHILD, 0x80000)?;
        m.put_u64(0x80058, m.g(0x07d1_18d0) as u64)?;
        m.put_u64(CHILD + 0x70, 0x90000)?;
        m.put_u32(0x90004, 1)?;
        m.put_u64(0x90008, 0xa0000)?;
        for flags in 0..8 {
            m.put_u8(0xa008c, flags)?;
            assert_eq!(type_one(&m, CHILD)?.is_some(), flags == 2);
        }
        Ok(())
    }

    #[test]
    fn resident_first_wrapper_owns_even_an_empty_set() -> Result<()> {
        let mut m = fixture()?;
        // A fallback read would select a resident wrapper with a null drawable.
        m.put_u64(CHILD + 0x18, 0x9999)?;
        m.put_u32(CHILD + 0x30, 503 * 35 + 6)?;
        assert_eq!(
            type_zero(&m, CHILD)?,
            Some(DrawSet {
                drawable: DRAWABLE,
                materials: 0x8888,
                set: SET,
                level: 0,
                count: 3,
            })
        );
        m.put_u32(SET + 8, 0)?;
        assert_eq!(type_zero(&m, CHILD)?, None);
        m.put_u64(DRAWABLE + 0x50, 0)?;
        assert_eq!(type_zero(&m, CHILD)?, None);
        m.put_u64(WRAPPER + 0x18, 0)?;
        assert!(type_zero(&m, CHILD).is_err());
        Ok(())
    }

    #[test]
    fn fallback_after_miss_uses_its_own_id_and_wrapper() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(CHILD + 0x28, 0x9999)?;
        m.put_u32(WORDS + 4, 1 << 2)?;
        m.put_u64(CHILD + 0x18, WRAPPER as u64)?;
        m.put_u32(CHILD + 0x30, 503 * 34 + 6)?;
        assert_eq!(type_zero(&m, CHILD)?.unwrap().drawable, DRAWABLE);
        m.put_u32(WORDS + 4, 0)?;
        assert_eq!(type_zero(&m, CHILD)?, None);
        Ok(())
    }

    #[test]
    fn wrapped_index_uses_special_residency_bit() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(ROTATION), u32::MAX - 2)?;
        m.put_u32(CHILD + 0x38, 2)?;
        m.put_u64(TABLE + 0x7688, WORDS as u64)?;
        m.put_u32(WORDS + 0x104948, 0x4000)?;
        assert!(type_zero(&m, CHILD)?.is_some());
        m.put_u64(CHILD + 0x18, 0)?;
        m.put_u32(WORDS + 0x104948, !0x4000)?;
        assert_eq!(type_zero(&m, CHILD)?, None);
        m.put_u32(CHILD + 0x38, 3)?;
        m.put_u64(TABLE + 0x68, WORDS as u64)?;
        m.put_u32(WORDS, 1)?;
        assert!(type_zero(&m, CHILD)?.is_some());
        Ok(())
    }

    #[test]
    fn null_wrapper_and_invalid_id_do_not_read_residency() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(CHILD + 0x28, 0)?;
        m.put_u64(CHILD + 0x18, WRAPPER as u64)?;
        m.put_u32(CHILD + 0x30, u32::MAX)?;
        assert_eq!(type_zero(&m, CHILD)?, None);
        assert!(type_zero(&m, usize::MAX - 0x28).is_err());
        Ok(())
    }
}
