//! Direct drawable selection in UpdateRetailRtSceneInstances (063F6350).
//! A surviving set is an input to later visibility, budget and geometry checks.
use super::{rt_parts::DrawSet, rt_queue::Item};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT drawable base at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("RT drawable offset overflow")?;
    address
        .checked_add(width - 1)
        .context("RT drawable read overflow")?;
    Ok(address)
}

fn pointer(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(mem.u64_at(field(base, offset, 8)?)? as usize)
}

/// 0149AE10 searches sets 0 through 2. The fourth metadata word participates
/// in the first-nonzero test but never supplies a fourth candidate set.
fn automatic_level(mem: &dyn TitleMemory, group: usize, mask: u8) -> Result<Option<u8>> {
    for level in 0..3 {
        let mut flags = 0;
        for index in level..4 {
            flags = mem.u32_at(field(group, 96 + 4 * index, 4)?)?;
            if flags != 0 {
                break;
            }
        }
        if flags & !0x10000 == 0 {
            continue;
        }
        let set = pointer(mem, group, 48 + 8 * level)?;
        if set == 0 {
            continue;
        }
        let count = mem.u16_at(field(set, 8, 2)?)?;
        if count == 0 {
            continue;
        }
        let entries = pointer(mem, set, 0)?;
        for index in 0..usize::from(count) {
            let entry = pointer(mem, entries, 8 * index)?;
            if mem.u8_at(field(entry, 52, 1)?)? & mask != 0 {
                return Ok(Some(level as u8));
            }
        }
    }
    Ok(None)
}

/// The additional source requirement at LABEL_865 applies to kinds 6 and 27.
fn has_source(mem: &dyn TitleMemory, object: usize) -> Result<bool> {
    if mem.u8_at(field(object, 680, 1)?)? & 2 == 0 {
        return Ok(false);
    }
    if mem.u32_at(field(object, 820, 4)?)? & 0x1000 != 0 {
        return Ok(pointer(mem, object, 664)? != 0);
    }
    let source = pointer(mem, object, 544)?;
    Ok(mem.u16_at(field(source, 152, 2)?)? != 0 && pointer(mem, source, 144)? != 0)
}

// 063F6D47..063F6EA8: kind 15 is the only supported direct kind in 0x38410.
fn force_first_level(mem: &dyn TitleMemory, object: usize) -> Result<bool> {
    if mem.u8_at(field(object, 0x331, 1)?)? & 8 != 0 {
        return Ok(true);
    }
    let flags = mem.u32_at(field(object, 0x374, 4)?)?;
    if flags & 0x200 != 0 || (flags & 0x840 == 0x840 && mem.u8_at(field(object, 0x1cd, 1)?)? != 1) {
        return Ok(true);
    }
    let nonempty = |offset| -> Result<bool> {
        let mut bytes = [0; 128];
        mem.read(field(object, offset, bytes.len())?, &mut bytes)?;
        Ok(bytes.iter().any(|&v| v != 0))
    };
    if (nonempty(0x218)? || (flags & 0x800 != 0 && nonempty(0x298)?) || flags & 0x400 != 0)
        && mem.u8_at(field(object, 0x122, 1)?)? != 5
    {
        return Ok(true);
    }
    let owner = pointer(mem, object, 0x148)?;
    Ok(owner != 0 && mem.u8_at(field(owner, 0x40, 1)?)? & 8 != 0)
}

/// 063F6F30 and 063F864F. This route hands a per-level object to
/// PrepareRetailRtSceneGeometryBatch. The direct level-3 remap is later.
pub(super) fn level_batch(m: &dyn TitleMemory, scene: usize, item: &Item) -> Result<Option<u8>> {
    if item.kind != 1 {
        return Ok(None);
    }
    let mut level = ((item.flags >> 3) & 7) as u8;
    if level == 0 {
        level = m.u8_at(field(item.object, 0xb0a, 1)?)?;
    }
    if level >= 3 && item.flags & (1 << 55) == 0 && m.u8_at(field(item.object, 0xb08, 1)?)? & 2 == 0
    {
        return Ok(None);
    }
    let nested = if item.flags & 0x8000 != 0 {
        pointer(m, scene, 0xe0)?
    } else {
        0
    };
    let owner = if nested != 0 { nested } else { scene };
    if level < 3 && m.u32_at(field(owner, 0x110, 4)?)? >= m.u32_at(field(owner, 0x330, 4)?)? {
        level = 2;
    }
    Ok(Some(level))
}

pub(crate) fn select(mem: &dyn TitleMemory, record: usize, item: &Item) -> Result<Option<DrawSet>> {
    ensure!(
        matches!(item.kind, 1 | 6 | 7 | 14 | 15 | 20 | 26 | 27),
        "unsupported RT drawable kind {}",
        item.kind
    );
    let drawable = pointer(mem, item.object, 8)?;
    let materials = pointer(mem, drawable, 16)?;
    let mut level = ((item.flags >> 3) & 7) as u8;
    if item.kind == 1 {
        if level == 0 {
            level = mem.u8_at(field(item.object, 0xb0a, 1)?)?;
        }
        if level == 3 {
            level = 0;
        }
    } else if item.kind == 15 && force_first_level(mem, item.object)? {
        level = 0;
    }
    let level = match level {
        7 => {
            let mask = (mem.u32_at(field(record, 240, 4)?)? >> 8) as u8;
            let Some(level) = automatic_level(mem, field(drawable, 32, 1)?, mask)? else {
                return Ok(None);
            };
            level
        }
        level @ 0..=3 => level,
        _ => return Ok(None),
    };
    let set = pointer(mem, drawable, 80 + 8 * usize::from(level))?;
    if set == 0 || (matches!(item.kind, 6 | 27) && !has_source(mem, item.object)?) {
        return Ok(None);
    }
    let count = mem.u16_at(field(set, 8, 2)?)?;
    Ok(Some(DrawSet {
        drawable,
        materials,
        set,
        level,
        count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const RECORD: usize = 0x10000;
    const OBJECT: usize = 0x20000;
    const DRAWABLE: usize = 0x30000;
    const SOURCE: usize = 0x40000;

    fn item(kind: u8, lod: u8) -> Item {
        Item {
            object: OBJECT,
            kind,
            field_28: 0xdead,
            ordinal: 5,
            flags: u64::from(lod) << 3,
            token: 0,
        }
    }

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u64(OBJECT + 8, DRAWABLE as u64)?;
        mem.put_u64(DRAWABLE + 16, 0xcafe)?;
        mem.put_u32(RECORD + 240, 0xffff_04ff)?;
        Ok(mem)
    }

    fn populate(mem: &mut FakeMemory, level: usize, masks: &[u8]) -> Result<usize> {
        let set = 0x50000 + level * 0x1000;
        let entries = set + 0x100;
        mem.put_u64(DRAWABLE + 80 + 8 * level, set as u64)?;
        mem.put_u64(set, entries as u64)?;
        mem.write(set + 8, &(masks.len() as u16).to_le_bytes())?;
        for (index, &mask) in masks.iter().enumerate() {
            let entry = entries + 0x100 * (index + 1);
            mem.put_u64(entries + 8 * index, entry as u64)?;
            mem.put_u8(entry + 52, mask)?;
        }
        Ok(set)
    }

    #[test]
    fn explicit_lod_uses_only_the_named_set_and_drawable() -> Result<()> {
        let mut mem = fixture()?;
        let set = populate(&mut mem, 3, &[0, 0])?;
        assert_eq!(
            select(&mem, RECORD, &item(26, 3))?,
            Some(DrawSet {
                drawable: DRAWABLE,
                materials: 0xcafe,
                set,
                level: 3,
                count: 2,
            })
        );
        for lod in [0, 1, 2, 4, 5, 6] {
            assert_eq!(select(&mem, RECORD, &item(26, lod))?, None);
        }
        assert!(select(&mem, RECORD, &item(0, 3)).is_err());
        Ok(())
    }

    #[test]
    fn automatic_lod_uses_first_nonzero_suffix_then_first_matching_set() -> Result<()> {
        let mut mem = fixture()?;
        let request = item(26, 7);
        for level in 0..4 {
            populate(&mut mem, level, &[1, 4])?;
        }
        mem.put_u32(DRAWABLE + 140, 1)?;
        assert_eq!(select(&mem, RECORD, &request)?.unwrap().level, 0);
        mem.put_u32(DRAWABLE + 128, 0x10000)?;
        assert_eq!(select(&mem, RECORD, &request)?.unwrap().level, 1);
        populate(&mut mem, 1, &[1, 8])?;
        assert_eq!(select(&mem, RECORD, &request)?.unwrap().level, 2);
        populate(&mut mem, 2, &[])?;
        assert_eq!(select(&mem, RECORD, &request)?, None);
        Ok(())
    }

    #[test]
    fn level_batch_precedes_direct_remap_and_uses_nested_budget() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(RECORD + 0x330, 10)?;
        let mut it = item(1, 1);
        assert_eq!(level_batch(&m, RECORD, &it)?, Some(1));
        it.flags |= 0x8000;
        m.put_u64(RECORD + 0xe0, SOURCE as u64)?;
        assert_eq!(level_batch(&m, RECORD, &it)?, Some(2));
        let mut high = item(1, 3);
        assert_eq!(level_batch(&m, RECORD, &high)?, None);
        high.flags |= 1 << 55;
        assert_eq!(level_batch(&m, RECORD, &high)?, Some(3));
        Ok(())
    }

    #[test]
    fn kind_one_reads_default_before_remapping_level_three() -> Result<()> {
        let mut mem = fixture()?;
        for level in 0..4 {
            populate(&mut mem, level, &[4])?;
        }
        mem.put_u8(OBJECT + 0xb0a, 2)?;
        assert_eq!(select(&mem, RECORD, &item(1, 0))?.unwrap().level, 2);
        assert_eq!(select(&mem, RECORD, &item(1, 1))?.unwrap().level, 1);
        assert_eq!(select(&mem, RECORD, &item(1, 3))?.unwrap().level, 0);
        mem.put_u8(OBJECT + 0xb0a, 3)?;
        assert_eq!(select(&mem, RECORD, &item(1, 0))?.unwrap().level, 0);
        mem.put_u8(OBJECT + 0xb0a, 7)?;
        mem.put_u32(DRAWABLE + 128, 0x10000)?;
        mem.put_u32(DRAWABLE + 132, 1)?;
        assert_eq!(select(&mem, RECORD, &item(1, 0))?.unwrap().level, 1);
        mem.put_u8(OBJECT + 0x331, 8)?;
        for kind in [7, 14, 20] {
            assert_eq!(select(&mem, RECORD, &item(kind, 3))?.unwrap().level, 3);
        }
        Ok(())
    }

    #[test]
    fn kind_fifteen_distinguishes_unconditional_and_mode_sensitive_flags() -> Result<()> {
        let mut mem = fixture()?;
        populate(&mut mem, 0, &[4])?;
        populate(&mut mem, 2, &[4])?;
        let level =
            |m: &FakeMemory| -> Result<u8> { Ok(select(m, RECORD, &item(15, 2))?.unwrap().level) };
        mem.put_u8(OBJECT + 0x122, 5)?;
        mem.put_u8(OBJECT + 0x331, 8)?;
        assert_eq!(level(&mem)?, 0);
        mem.put_u8(OBJECT + 0x331, 0)?;
        mem.put_u32(OBJECT + 0x374, 0x200)?;
        assert_eq!(level(&mem)?, 0);
        mem.put_u32(OBJECT + 0x374, 0x840)?;
        assert_eq!(level(&mem)?, 0);
        mem.put_u8(OBJECT + 0x1cd, 1)?;
        assert_eq!(level(&mem)?, 2);
        mem.put_u32(OBJECT + 0x374, 0x400)?;
        assert_eq!(level(&mem)?, 2);
        mem.put_u8(OBJECT + 0x122, 4)?;
        assert_eq!(level(&mem)?, 0);
        Ok(())
    }

    #[test]
    fn kind_fifteen_uses_both_block_ends_and_independent_owner_override() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u8(OBJECT + 0x317, 1)?;
        assert!(!force_first_level(&mem, OBJECT)?);
        mem.put_u32(OBJECT + 0x374, 0x800)?;
        assert!(force_first_level(&mem, OBJECT)?);
        mem.put_u32(OBJECT + 0x374, 0)?;
        mem.put_u8(OBJECT + 0x297, 1)?;
        assert!(force_first_level(&mem, OBJECT)?);
        mem.put_u8(OBJECT + 0x122, 5)?;
        assert!(!force_first_level(&mem, OBJECT)?);
        mem.put_u64(OBJECT + 0x148, SOURCE as u64)?;
        mem.put_u8(SOURCE + 0x40, 8)?;
        assert!(force_first_level(&mem, OBJECT)?);
        Ok(())
    }

    #[test]
    fn kinds_six_and_twenty_seven_require_the_selected_source() -> Result<()> {
        for kind in [6, 27] {
            let mut mem = fixture()?;
            populate(&mut mem, 0, &[1])?;
            let request = item(kind, 0);
            mem.put_u32(OBJECT + 820, 0x1000)?;
            mem.put_u64(OBJECT + 664, 1)?;
            assert_eq!(select(&mem, RECORD, &request)?, None);
            mem.put_u8(OBJECT + 680, 2)?;
            assert!(select(&mem, RECORD, &request)?.is_some());
            mem.put_u64(OBJECT + 664, 0)?;
            assert_eq!(select(&mem, RECORD, &request)?, None);
            mem.put_u32(OBJECT + 820, 0)?;
            assert!(select(&mem, RECORD, &request).is_err());
            mem.put_u64(OBJECT + 544, SOURCE as u64)?;
            assert_eq!(select(&mem, RECORD, &request)?, None);
            mem.write(SOURCE + 152, &1u16.to_le_bytes())?;
            assert_eq!(select(&mem, RECORD, &request)?, None);
            mem.put_u64(SOURCE + 144, 1)?;
            assert!(select(&mem, RECORD, &request)?.is_some());
        }
        Ok(())
    }
}
