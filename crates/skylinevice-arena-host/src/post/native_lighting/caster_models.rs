//! 07D12EC7..FCF indexed alternate shadow members and 003324DA..ED lane selection.
use super::*;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Model {
    pub(super) member: usize,
    pub(super) drawable: usize,
    pub(super) list: usize,
}

fn field(base: usize, offset: usize, bytes: usize) -> Result<usize> {
    let at = base.checked_add(offset).context("alternate member address")?;
    at.checked_add(bytes - 1).context("alternate member read")?;
    Ok(at)
}

pub(super) fn indexed(
    m: &dyn TitleMemory,
    obj: usize,
    owner: usize,
    lane: u8,
) -> Result<Vec<Model>> {
    let mut models = Vec::new();
    if lane > 3 {
        return Ok(models);
    }
    let count = m.u16_at(field(owner, 0x34, 2)?)? as i16;
    if count <= 0 {
        return Ok(models);
    }
    let root = m.u64_at(field(owner, 0x18, 8)?)? as usize;
    if root == 0 {
        return Ok(models);
    }
    let include_hidden = m.u8_at(field(obj, 0xb06, 1)?)? & 0x20 != 0;
    let records = m.u64_at(field(owner, 0x20, 8)?)? as usize;
    // Both the signed member count and the drawable index are bounded by
    // 16-bit fields. Check each resulting offset against its title pointer.
    for member in 0..count as usize {
        let word = (member / 32) * 4;
        let bit = 1u32 << (member % 32);
        if !include_hidden && m.u32_at(field(obj, 0x298 + word, 4)?)? & bit != 0 {
            continue;
        }
        let second = m.u32_at(field(obj, 0x218 + word, 4)?)? & bit != 0;
        ensure!(records != 0, "missing alternate records for member {member}");
        let offset = 0x22 + member * 0x70 + 2 * usize::from(second);
        let index = m.u16_at(field(records, offset, 2)?)?;
        if index == u16::MAX {
            continue;
        }
        let drawable = root.checked_add(usize::from(index) * 0x110)
            .context("alternate drawable address")?;
        let list = m.u64_at(field(drawable, 0x50 + usize::from(lane) * 8, 8)?)? as usize;
        if list != 0 {
            models.push(Model { member, drawable, list });
        }
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJ: usize = 0x10000;
    const OWNER: usize = 0x20000;
    const ROOT: usize = 0x30000;
    const RECORDS: usize = 0x40000;

    fn fixture(count: i16) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(OWNER + 0x34, &count.to_le_bytes())?;
        m.put_u64(OWNER + 0x18, ROOT as u64)?;
        m.put_u64(OWNER + 0x20, RECORDS as u64)?;
        Ok(m)
    }

    #[test]
    fn masks_cross_word_boundaries_and_keep_duplicate_drawables_in_order() -> Result<()> {
        let mut m = fixture(34)?;
        m.put_u32(OBJ + 0x298, u32::MAX ^ (1 << 31))?;
        m.put_u32(OBJ + 0x29c, 2)?;
        m.put_u32(OBJ + 0x21c, 1)?;
        m.write(RECORDS + 0x22 + 31 * 0x70, &2u16.to_le_bytes())?;
        m.write(RECORDS + 0x24 + 32 * 0x70, &2u16.to_le_bytes())?;
        m.write(RECORDS + 0x22 + 33 * 0x70, &2u16.to_le_bytes())?;
        let drawable = ROOT + 2 * 0x110;
        m.put_u64(drawable + 0x68, 0x50000)?;
        let model = |member| Model { member, drawable, list: 0x50000 };
        assert_eq!(indexed(&m, OBJ, OWNER, 3)?, [model(31), model(32)]);
        m.put_u8(OBJ + 0xb06, 0x20)?;
        assert_eq!(indexed(&m, OBJ, OWNER, 3)?, [model(31), model(32), model(33)]);
        assert!(indexed(&m, OBJ, OWNER, 2)?.is_empty());
        Ok(())
    }

    #[test]
    fn signed_count_sentinel_null_root_and_invalid_lane_skip() -> Result<()> {
        let mut m = fixture(-1)?;
        m.put_u64(ROOT + 0x50, 0x50000)?;
        assert!(indexed(&m, OBJ, OWNER, 0)?.is_empty());
        m.write(OWNER + 0x34, &1u16.to_le_bytes())?;
        m.write(RECORDS + 0x22, &u16::MAX.to_le_bytes())?;
        m.put_u64(ROOT + 0xffff * 0x110 + 0x50, 0x60000)?;
        assert!(indexed(&m, OBJ, OWNER, 0)?.is_empty());
        assert!(indexed(&m, OBJ, usize::MAX, 4)?.is_empty());
        m.put_u64(OWNER + 0x18, 0)?;
        m.put_u64(OWNER + 0x20, 0)?;
        assert!(indexed(&m, OBJ, OWNER, 0)?.is_empty());
        Ok(())
    }

    #[test]
    fn rejects_wrapped_record_and_drawable_access() -> Result<()> {
        let mut m = fixture(1)?;
        m.put_u64(OWNER + 0x20, u64::MAX - 0x22)?;
        assert!(indexed(&m, OBJ, OWNER, 0).is_err());
        m.put_u64(OWNER + 0x20, RECORDS as u64)?;
        m.write(RECORDS + 0x22, &1u16.to_le_bytes())?;
        m.put_u64(OWNER + 0x18, u64::MAX - 0x100)?;
        assert!(indexed(&m, OBJ, OWNER, 0).is_err());
        Ok(())
    }
}
