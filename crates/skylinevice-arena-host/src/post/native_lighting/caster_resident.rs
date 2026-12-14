//! Ordinary alternate child selection at 0032B346..4F0. The residency
//! slots contain drawable pointers. Equality with the primary selects state.
use super::*;
use crate::native_mainview::resident_type_one;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) drawable: usize,
    pub(super) state: u8,
    pub(super) lane: u8,
}

/// The drawable pointer at `item+slot` when its handle at `item+id` is resident.
pub(super) fn resident(m: &dyn TitleMemory, item: usize, slot: usize, id: usize) -> Result<usize> {
    let drawable = m.u64_at(item + slot)? as usize;
    if drawable != 0 && resident_type_one(m, m.u32_at(item + id)?)? {
        return Ok(drawable);
    }
    Ok(0)
}

pub(super) fn select(m: &dyn TitleMemory, parent: usize, item: usize) -> Result<Choice> {
    let lane = m.u8_at(item.checked_add(0x40).context("alternate child lane")?)?;
    let resident = |slot: usize, id: usize| resident(m, item, slot, id);
    let primary = if m.u8_at(item + 0x3c)? == 1 {
        resident(0x18, 0x30)?
    } else {
        0
    };
    if primary == 0 || resident(0x28, 0x38)? == primary {
        return Ok(Choice { drawable: primary, state: 3, lane });
    }
    let secondary = resident(0x20, 0x34)?;
    if secondary == primary {
        return Ok(Choice { drawable: primary, state: 1 + u8::from(lane == 1), lane });
    }
    // 0032DA74 / 0032E55D can force an empty secondary and reset the lane.
    if m.u8_at(parent.checked_add(0xb07).context("alternate parent flags")?)? & 0x40 != 0 {
        return Ok(Choice { drawable: secondary, state: 1, lane: 0 });
    }
    Ok(Choice { drawable: primary, state: 0, lane })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const ITEM: usize = 0x10000;
    const PARENT: usize = 0x20000;
    const PRIMARY: usize = 0x30000;
    const SECONDARY: usize = 0x40000;
    const WORDS: usize = 0x50000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0e55_65a8), 0x60000)?;
        m.put_u64(0x60000 + 0x68, WORDS as u64)?;
        m.put_u32(WORDS, 0b111)?;
        m.put_u8(ITEM + 0x40, 1)?;
        m.put_u8(ITEM + 0x3c, 1)?;
        m.put_u64(ITEM + 0x18, PRIMARY as u64)?;
        m.put_u32(ITEM + 0x30, 0)?;
        m.put_u32(ITEM + 0x34, 503)?;
        m.put_u32(ITEM + 0x38, 1006)?;
        Ok(m)
    }

    #[test]
    fn missing_primary_preserves_original_lane_without_fallback() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(PARENT + 0xb07, 0x40)?;
        m.put_u64(ITEM + 0x20, SECONDARY as u64)?;
        m.put_u64(ITEM + 0x28, PRIMARY as u64)?;
        let empty = Choice { drawable: 0, state: 3, lane: 1 };
        m.put_u8(ITEM + 0x3c, 2)?;
        assert_eq!(select(&m, PARENT, ITEM)?, empty);
        m.put_u8(ITEM + 0x3c, 1)?;
        m.put_u32(WORDS, 0b110)?;
        assert_eq!(select(&m, PARENT, ITEM)?, empty);
        m.put_u64(ITEM + 0x18, 0)?;
        m.put_u32(WORDS, 0b111)?;
        assert_eq!(select(&m, PARENT, ITEM)?, empty);
        Ok(())
    }

    #[test]
    fn resident_equal_slots_take_priority_over_forced_secondary() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(PARENT + 0xb07, 0x40)?;
        m.put_u64(ITEM + 0x20, PRIMARY as u64)?;
        m.put_u64(ITEM + 0x28, PRIMARY as u64)?;
        assert_eq!(select(&m, PARENT, ITEM)?, Choice { drawable: PRIMARY, state: 3, lane: 1 });
        m.put_u32(WORDS, 0b011)?;
        assert_eq!(select(&m, PARENT, ITEM)?, Choice { drawable: PRIMARY, state: 2, lane: 1 });
        m.put_u8(ITEM + 0x40, 3)?;
        assert_eq!(select(&m, PARENT, ITEM)?, Choice { drawable: PRIMARY, state: 1, lane: 3 });
        Ok(())
    }

    #[test]
    fn parent_switches_only_to_the_resident_secondary() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(ITEM + 0x20, SECONDARY as u64)?;
        assert_eq!(select(&m, PARENT, ITEM)?, Choice { drawable: PRIMARY, state: 0, lane: 1 });
        m.put_u8(PARENT + 0xb07, 0x40)?;
        assert_eq!(select(&m, PARENT, ITEM)?, Choice { drawable: SECONDARY, state: 1, lane: 0 });
        m.put_u32(WORDS, 1)?;
        assert_eq!(select(&m, PARENT, ITEM)?, Choice { drawable: 0, state: 1, lane: 0 });
        Ok(())
    }
}
