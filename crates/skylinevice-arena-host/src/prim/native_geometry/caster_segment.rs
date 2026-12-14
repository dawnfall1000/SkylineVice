//! 001ADCE3..001ADE00 selects the indirect draw segment and control shift.
use super::{
    TitleMemory,
    caster_items::{field, ptr},
    depth_item::Item,
};
use anyhow::{Context, Result, ensure};

fn control_shift(control: u64) -> u32 {
    if control & 0x7fff != 1 {
        return 0;
    }
    let a = (control >> 16) & 0x7f_ffff;
    let b = (control >> 40) & 0x7f_ffff;
    // The title counts leading zeroes on the 64-bit value and subtracts
    // in the 32-bit destination, including for zero and large dimensions.
    a.max(b).wrapping_sub(1).leading_zeros().wrapping_sub(57)
}

pub(super) fn select(
    m: &dyn TitleMemory,
    source: usize,
    lane: u32,
    slice: i32,
    model_base: u32,
    item: Item,
) -> Result<(usize, u32, Option<u32>)> {
    ensure!(lane < 4, "caster draw lane {lane}");
    let record = ptr(m, source, 0)?;
    ensure!(
        u32::from_le_bytes(field(m, source, 0xa0)?) & (1 << 22) != 0
            && field::<1>(m, record, 0x88)?[0] & 2 != 0,
        "001ADCE3 source {source:#x} requires a direct caster draw"
    );
    let table = ptr(m, source, 0x80)?;
    ensure!(table != 0, "missing indirect caster table for {source:#x}");
    let stride = u32::from_le_bytes(field(m, record, 0x40)?);
    let lane_base = u32::from_le_bytes(field(m, record, 0x50 + 4 * lane as usize)?);
    let segment = u32::try_from(slice)
        .context("negative caster draw slice")?
        .checked_mul(stride)
        .and_then(|n| n.checked_add(lane_base))
        .and_then(|n| n.checked_add(model_base))
        .and_then(|n| n.checked_add(u32::from(item.source_index)))
        .context("caster draw segment overflow")?;
    let sub = ptr(m, item.source_geometry, 0x40)?;
    let shift = control_shift(u64::from_le_bytes(field(m, sub, 8)?));
    let alternate = field::<1>(m, source, 0xa4)?[0] & 4 != 0;
    let selected = if shift != 0 {
        ensure!(
            !alternate,
            "001AE151 alternate caster shift {shift} for source {source:#x}"
        );
        Some(shift)
    } else if !alternate
        && u32::from_le_bytes(field(m, source, 0x94)?) != 0
        && u16::from_le_bytes(field(m, item.model, 0x14)?) == 0
        && field::<1>(m, item.model, 0x35)?[0] & 1 == 0
        && field::<1>(m, table, 0)?[0] & 1 != 0
    {
        Some(0)
    } else {
        None
    };
    Ok((table, segment, selected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const SOURCE: usize = 0x20000;
    const RECORD: usize = 0x30000;
    const TABLE: usize = 0x40000;
    const SUB: usize = 0x50000;

    fn setup() -> Result<(FakeMemory, Item)> {
        let item = Item {
            proxy: 1,
            drawable: 2,
            model: 0x60000,
            material: 3,
            source_geometry: 0x70000,
            source_index: 5,
            output_index: 9,
        };
        let mut m = FakeMemory::default();
        m.put_u64(SOURCE, RECORD as u64)?;
        m.put_u32(SOURCE + 0xa0, 1 << 22)?;
        m.put_u8(RECORD + 0x88, 2)?;
        m.put_u64(SOURCE + 0x80, TABLE as u64)?;
        m.put_u32(RECORD + 0x40, 100)?;
        m.put_u32(RECORD + 0x5c, 50)?;
        m.put_u64(item.source_geometry + 0x40, SUB as u64)?;
        Ok((m, item))
    }

    #[test]
    fn segment_includes_the_source_index_and_prior_model_count() -> Result<()> {
        let (mut m, item) = setup()?;
        assert_eq!(select(&m, SOURCE, 3, 2, 7, item)?, (TABLE, 262, None));
        m.put_u64(SUB + 8, 1 | (8 << 16) | (32 << 40))?;
        assert_eq!(select(&m, SOURCE, 3, 2, 7, item)?, (TABLE, 262, Some(2)));
        m.put_u8(SOURCE + 0xa4, 4)?;
        assert!(select(&m, SOURCE, 3, 2, 7, item).is_err());
        Ok(())
    }

    #[test]
    fn zero_shift_depends_on_table_and_skin() -> Result<()> {
        let (mut m, item) = setup()?;
        let shift = |m: &FakeMemory| -> Result<_> { Ok(select(m, SOURCE, 0, 0, 0, item)?.2) };
        m.put_u64(SUB + 8, 1 | (128 << 16))?;
        m.put_u32(SOURCE + 0x94, 1)?;
        assert_eq!(shift(&m)?, None);
        m.put_u8(TABLE, 1)?;
        assert_eq!(shift(&m)?, Some(0));
        m.put_u8(item.model + 0x35, 1)?;
        assert_eq!(shift(&m)?, None);
        m.put_u8(item.model + 0x35, 0)?;
        m.put_u8(item.model + 0x14, 1)?;
        assert_eq!(shift(&m)?, None);
        Ok(())
    }

    #[test]
    fn control_fields_and_invalid_draws() -> Result<()> {
        assert_eq!(control_shift(1 | (256 << 16)), u32::MAX);
        assert_eq!(control_shift(1), 0u32.wrapping_sub(57));
        assert_eq!(control_shift(2 | (4 << 40)), 0);
        let (mut m, item) = setup()?;
        assert!(select(&m, SOURCE, 0, 0, u32::MAX, item).is_err());
        m.put_u8(RECORD + 0x88, 0)?;
        assert!(select(&m, SOURCE, 0, 0, 0, item).is_err());
        Ok(())
    }
}
