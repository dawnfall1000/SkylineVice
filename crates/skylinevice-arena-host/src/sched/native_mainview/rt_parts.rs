//! Initial part selection in 063F6350, before the per-LOD geometry checks.
//! The caller passes the owner loaded from object + 344.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) index: u32,
    pub(crate) record: usize,
    /// Unaligned metadata dword, distinct from the record's eligibility word.
    pub(crate) flags: u32,
}

fn field(base: usize, offset: usize, size: usize) -> Result<usize> {
    ensure!(base != 0, "null RT part base at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("RT part offset overflow")?;
    address
        .checked_add(size - 1)
        .context("RT part read overflow")?;
    Ok(address)
}

pub(crate) fn candidates(mem: &dyn TitleMemory, owner: usize, lod: u8) -> Result<Vec<Part>> {
    let count = mem.u32_at(field(owner, 28, 4)?)? as i32;
    if count <= 0 {
        return Ok(Vec::new());
    }
    let records = mem.u64_at(field(owner, 72, 8)?)? as usize;
    let lod_mask = 1u32.wrapping_shl(u32::from(lod)) & 7;
    let mut parts = Vec::new();
    for index in 0..count as u32 {
        // The signed 32-bit count bounds all three strides on this 64-bit target.
        let i = index as usize;
        let record = field(records, 96 * i, 76)?;
        if mem.u16_at(record + 74)? & 0x100 == 0 {
            continue;
        }
        let suppressed = mem.u32_at(field(owner, 908 + 4 * (i >> 5), 4)?)?;
        if suppressed & (1 << (index & 31)) != 0 {
            continue;
        }
        let metadata = mem.u64_at(field(owner, 16, 8)?)? as usize;
        let flags = mem.u32_at(field(metadata, 16 * i + 10, 4)?)?;
        if mem.u8_at(field(owner, 84, 1)?)? & 8 == 0 && flags & 2 != 0 {
            continue;
        }
        if flags & 0xe00 != 0 && (flags >> 9) & lod_mask == 0 {
            continue;
        }
        parts.push(Part {
            index,
            record,
            flags,
        });
    }
    Ok(parts)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DrawSet {
    pub(crate) drawable: usize,
    pub(crate) materials: usize,
    pub(crate) set: usize,
    pub(crate) level: u8,
    pub(crate) count: u16,
}

/// 063F6350 selects the first eligible drawable, then searches only that
/// drawable. A non-null set with no entries stops the search as well.
pub(crate) fn draw_set(mem: &dyn TitleMemory, part: &Part, lod: u8) -> Result<Option<DrawSet>> {
    if lod > 3 {
        return Ok(None);
    }
    let word = mem.u16_at(field(part.record, 74, 2)?)?;
    let shifted = word & 0x200 != 0;
    let middle = if shifted { u8::from(lod == 2) } else { lod };
    let mut base = lod.saturating_sub(u8::from(shifted));
    if word & 0x400 != 0 {
        base = base.saturating_sub(2);
    }
    let pointer =
        |addr, offset| -> Result<usize> { Ok(mem.u64_at(field(addr, offset, 8)?)? as usize) };
    for (offset, max_lod, start) in [(48, 0, 0), (24, 2, middle), (0, 3, base)] {
        if lod > max_lod {
            continue;
        }
        let drawable = pointer(part.record, offset)?;
        if drawable == 0 {
            continue;
        }
        let mut materials = pointer(part.record, offset + 8)?;
        for level in (0..=start).rev() {
            let set = pointer(drawable, 80 + 8 * usize::from(level))?;
            if set == 0 {
                continue;
            }
            if materials == 0 {
                materials = pointer(drawable, 16)?;
            }
            let count = mem.u16_at(field(set, 8, 2)?)?;
            return Ok((count != 0).then_some(DrawSet {
                drawable,
                materials,
                set,
                level,
                count,
            }));
        }
        return Ok(None);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OWNER: usize = 0x10000;
    const RECORDS: usize = 0x20000;
    const METADATA: usize = 0x30000;
    const PART: Part = Part {
        index: 0,
        record: RECORDS,
        flags: 0,
    };

    #[test]
    fn drawable_priority_and_material_fallback() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (offset, drawable) in [(48, 0x40000), (24, 0x50000), (0, 0x60000)] {
            mem.put_u64(RECORDS + offset, drawable as u64)?;
            mem.put_u64(drawable + 16, 0x70000)?;
            mem.put_u64(drawable + 80, 0x80000)?;
        }
        mem.put_u64(RECORDS + 56, 0x90000)?;
        mem.put_u32(0x80008, 0xffff_0003)?;
        for (lod, drawable, materials) in [
            (0, 0x40000, 0x90000),
            (1, 0x50000, 0x70000),
            (2, 0x50000, 0x70000),
            (3, 0x60000, 0x70000),
        ] {
            assert_eq!(
                draw_set(&mem, &PART, lod)?,
                Some(DrawSet {
                    drawable,
                    materials,
                    set: 0x80000,
                    level: 0,
                    count: 3
                })
            );
        }
        assert_eq!(draw_set(&mem, &PART, 4)?, None);
        mem.put_u64(RECORDS + 48, 0)?;
        assert_eq!(draw_set(&mem, &PART, 0)?.unwrap().drawable, 0x50000);
        Ok(())
    }

    #[test]
    fn level_adjustments_depend_on_the_selected_drawable() -> Result<()> {
        let mut mem = FakeMemory::default();
        for level in 0..4 {
            mem.put_u64(0x40000 + 80 + 8 * level, 0x50000)?;
        }
        mem.put_u32(0x50008, 1)?;
        for (offset, word, levels) in [
            (24, 0x400, [0, 1, 2]),
            (24, 0x600, [0, 0, 1]),
            (0, 0, [0, 1, 2]),
            (0, 0x200, [0, 0, 1]),
            (0, 0x400, [0, 0, 0]),
            (0, 0x600, [0, 0, 0]),
        ] {
            mem.put_u64(RECORDS + offset, 0x40000)?;
            mem.put_u32(RECORDS + 74, word | 0x100)?;
            for (lod, expected) in levels.into_iter().enumerate() {
                assert_eq!(draw_set(&mem, &PART, lod as u8)?.unwrap().level, expected);
            }
            if offset == 0 {
                let expected = match word {
                    0 => 3,
                    0x200 => 2,
                    0x400 => 1,
                    _ => 0,
                };
                assert_eq!(draw_set(&mem, &PART, 3)?.unwrap().level, expected);
            }
            mem.put_u64(RECORDS + offset, 0)?;
        }
        Ok(())
    }

    #[test]
    fn empty_drawable_or_set_does_not_restart_selection() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert_eq!(draw_set(&mem, &PART, 2)?, None);
        mem.put_u64(RECORDS, u64::MAX)?;
        mem.put_u64(RECORDS + 24, 0x40000)?;
        assert_eq!(draw_set(&mem, &PART, 2)?, None);
        mem.put_u64(0x40000 + 80, 0x50000)?;
        mem.put_u32(0x50008, 1)?;
        mem.put_u64(0x40000 + 88, 0x60000)?;
        assert_eq!(draw_set(&mem, &PART, 2)?, None);
        mem.put_u32(0x60008, 2)?;
        assert_eq!(draw_set(&mem, &PART, 2)?.unwrap().level, 1);
        assert!(draw_set(&mem, &PART, 3).is_err());
        Ok(())
    }

    fn fixture(count: u32) -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u32(OWNER + 28, count)?;
        mem.put_u64(OWNER + 72, RECORDS as u64)?;
        mem.put_u64(OWNER + 16, METADATA as u64)?;
        Ok(mem)
    }

    fn eligible(mem: &mut FakeMemory, i: usize, flags: u32) -> Result<()> {
        mem.put_u32(RECORDS + 96 * i + 74, 0x100)?;
        mem.put_u32(METADATA + 16 * i + 10, flags)
    }

    #[test]
    fn bitmap_crosses_words_and_preserves_metadata_in_order() -> Result<()> {
        let mut mem = fixture(34)?;
        for i in [0, 1, 31, 32, 33] {
            eligible(&mut mem, i, 0xdead_0000 | ((i as u32) << 2))?;
        }
        mem.put_u32(OWNER + 908, 1 << 31)?;
        mem.put_u32(OWNER + 912, 1)?;
        assert_eq!(
            candidates(&mem, OWNER, 0)?,
            [0, 1, 33].map(|index| Part {
                index,
                record: RECORDS + 96 * index as usize,
                flags: 0xdead_0000 | (index << 2),
            })
        );
        Ok(())
    }

    #[test]
    fn conditional_flag_and_lod_mask_are_independent() -> Result<()> {
        let mut mem = fixture(5)?;
        for (i, flags) in [0, 2, 0x200, 0xc00, 0x402].into_iter().enumerate() {
            eligible(&mut mem, i, flags)?;
        }
        let indices = |mem: &FakeMemory, lod| -> Result<Vec<u32>> {
            Ok(candidates(mem, OWNER, lod)?
                .into_iter()
                .map(|p| p.index)
                .collect())
        };
        assert_eq!(indices(&mem, 0)?, [0, 2]);
        assert_eq!(indices(&mem, 1)?, [0, 3]);
        assert_eq!(indices(&mem, 2)?, [0, 3]);
        assert_eq!(indices(&mem, 3)?, [0]);
        mem.put_u8(OWNER + 84, 8)?;
        assert_eq!(indices(&mem, 1)?, [0, 1, 3, 4]);
        assert_eq!(indices(&mem, 2)?, [0, 1, 3]);
        Ok(())
    }

    #[test]
    fn empty_counts_and_rejected_parts_do_not_require_metadata() -> Result<()> {
        let mut mem = FakeMemory::default();
        for count in [0, u32::MAX] {
            mem.put_u32(OWNER + 28, count)?;
            assert!(candidates(&mem, OWNER, 0)?.is_empty());
        }
        mem.put_u32(OWNER + 28, 1)?;
        assert!(candidates(&mem, OWNER, 0).is_err());
        mem.put_u64(OWNER + 72, RECORDS as u64)?;
        assert!(candidates(&mem, OWNER, 0)?.is_empty());
        mem.put_u32(RECORDS + 74, 0x100)?;
        mem.put_u64(OWNER + 16, u64::MAX - 11)?;
        mem.put_u32(OWNER + 908, 1)?;
        assert!(candidates(&mem, OWNER, 0)?.is_empty());
        mem.put_u32(OWNER + 908, 0)?;
        assert!(candidates(&mem, OWNER, 0).is_err());
        Ok(())
    }
}
