//! 05C4D45D..05C4D5FC selects the component's drawable and material together.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Model {
    pub(super) drawable: usize,
    pub(super) material: usize,
    pub(super) lod: u8,
    pub(super) item: u32,
}

fn field<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "null cascade component source at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("cascade component address overflow")?;
    address
        .checked_add(N)
        .context("cascade component span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

pub(super) fn select(
    m: &dyn TitleMemory,
    source: usize,
    item: u32,
    lod: u8,
    exclude: bool,
    special: bool,
) -> Result<Option<Model>> {
    let count = i32::from_le_bytes(field(m, source, 0x1c)?);
    ensure!(
        count > 0 && item < count as u32,
        "cascade item {item} outside signed count {count}"
    );
    let index = item as usize;
    let ptr = |base, offset| -> Result<usize> { Ok(usize::from_le_bytes(field(m, base, offset)?)) };
    let flags = u32::from_le_bytes(field(m, ptr(source, 0x10)?, 16 * index + 10)?);
    if flags & 0xe00 != 0 && (flags >> 9) & (1u32 << (lod & 31)) & 7 == 0 {
        return Ok(None);
    }

    let records = ptr(source, 0x48)?;
    ensure!(records != 0, "null cascade component records");
    let record = records
        .checked_add(96 * index)
        .context("cascade record overflow")?;
    let word = u16::from_le_bytes(field(m, record, 0x4a)?);
    if word & 0x100 == 0
        || (exclude && flags & 1 != 0)
        || (flags & 2 != 0 && field::<1>(m, source, 0x54)?[0] & 8 == 0)
        || (special && flags & 4 == 0)
    {
        return Ok(None);
    }
    let hidden = u32::from_le_bytes(field(m, source, 0x38c + 4 * (index >> 5))?);
    if hidden & (1 << (item & 31)) != 0 {
        return Ok(None);
    }

    // The three pairs at +30h, +18h and +0 use different LOD numbering.
    let near = if lod == 0 { ptr(record, 0x30)? } else { 0 };
    let middle = if near == 0 && lod <= 2 {
        ptr(record, 0x18)?
    } else {
        0
    };
    let (offset, drawable, mut level) = if near != 0 {
        (0x30, near, 0)
    } else if middle != 0 {
        (
            0x18,
            middle,
            if word & 0x200 != 0 {
                u8::from(lod == 2)
            } else {
                lod
            },
        )
    } else {
        if lod >= 4 {
            return Ok(None);
        }
        let far = ptr(record, 0)?;
        if far == 0 {
            return Ok(None);
        }
        let level = lod
            .saturating_sub(u8::from(word & 0x200 != 0))
            .saturating_sub(2 * u8::from(word & 0x400 != 0));
        (0, far, level)
    };
    while level > 0 && ptr(drawable, 0x50 + 8 * usize::from(level))? == 0 {
        level -= 1;
    }
    let mut material = ptr(record, offset + 8)?;
    if material == 0 {
        material = ptr(drawable, 0x10)?;
    }
    Ok(Some(Model {
        drawable,
        material,
        lod: level,
        item,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SOURCE: usize = 0x10000;
    const ITEM: u32 = 33;
    const FLAGS: usize = 0x20000 + 16 * ITEM as usize + 10;
    const RECORD: usize = 0x30000 + 96 * ITEM as usize;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(SOURCE + 0x1c, ITEM + 1)?;
        m.put_u64(SOURCE + 0x10, 0x20000)?;
        m.put_u64(SOURCE + 0x48, 0x30000)?;
        m.write(RECORD + 0x4a, &0x100u16.to_le_bytes())?;
        for (off, drawable) in [(0, 0x40000), (0x18, 0x50000), (0x30, 0x60000)] {
            m.put_u64(RECORD + off, drawable)?;
            m.put_u64(drawable as usize + 0x10, drawable + 0x500)?;
            m.put_u64(drawable as usize + 0x58, 0x70000)?;
        }
        Ok(m)
    }

    #[test]
    fn preserves_material_pair_and_descends_missing_levels() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(RECORD + 0x38, 0x80000)?;
        for (lod, drawable, material, level) in [
            (0, 0x60000, 0x80000, 0),
            (1, 0x50000, 0x50500, 1),
            (2, 0x50000, 0x50500, 1),
            (3, 0x40000, 0x40500, 1),
        ] {
            assert_eq!(
                select(&m, SOURCE, ITEM, lod, false, false)?,
                Some(Model {
                    drawable,
                    material,
                    lod: level,
                    item: ITEM
                })
            );
        }
        assert!(select(&m, SOURCE, ITEM, 4, false, false)?.is_none());
        m.write(RECORD + 0x4a, &0x700u16.to_le_bytes())?;
        for (lod, expected) in [(1, 0), (2, 1), (3, 0)] {
            assert_eq!(
                select(&m, SOURCE, ITEM, lod, false, false)?.unwrap().lod,
                expected
            );
        }
        m.put_u64(RECORD + 0x30, 0)?;
        assert_eq!(
            select(&m, SOURCE, ITEM, 0, false, false)?.unwrap().drawable,
            0x50000
        );
        m.put_u64(RECORD + 0x18, 0)?;
        assert_eq!(
            select(&m, SOURCE, ITEM, 0, false, false)?.unwrap().drawable,
            0x40000
        );
        Ok(())
    }

    #[test]
    fn filters_on_flags_and_the_correct_visibility_word() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(FLAGS, 0x401)?;
        assert!(select(&m, SOURCE, ITEM, 0, false, false)?.is_none());
        assert!(select(&m, SOURCE, ITEM, 1, true, false)?.is_none());
        assert!(select(&m, SOURCE, ITEM, 1, false, true)?.is_none());
        m.put_u32(FLAGS, 6)?;
        assert!(select(&m, SOURCE, ITEM, 1, false, true)?.is_none());
        m.put_u8(SOURCE + 0x54, 8)?;
        m.put_u32(SOURCE + 0x38c, 2)?;
        assert!(select(&m, SOURCE, ITEM, 1, false, true)?.is_some());
        m.put_u32(SOURCE + 0x390, 2)?;
        assert!(select(&m, SOURCE, ITEM, 1, false, true)?.is_none());
        Ok(())
    }

    #[test]
    fn malformed_counts_and_pointers_fail_before_access() -> Result<()> {
        let mut m = fixture()?;
        assert!(select(&m, SOURCE, ITEM + 1, 0, false, false).is_err());
        m.put_u64(SOURCE + 0x48, u64::MAX)?;
        assert!(select(&m, SOURCE, ITEM, 0, false, false).is_err());
        m.put_u32(SOURCE + 0x1c, u32::MAX)?;
        assert!(select(&m, SOURCE, ITEM, 0, false, false).is_err());
        Ok(())
    }
}
