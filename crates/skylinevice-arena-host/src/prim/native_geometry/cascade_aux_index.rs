//! 05C4DC4F..05C4DE11 selects the second argument of 06037580.
//! The auxiliary model's LOD can differ from the component being drawn.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn field(base: usize, offset: usize, bytes: usize) -> Result<usize> {
    ensure!(
        base != 0,
        "missing auxiliary model base at offset {offset:#x}"
    );
    let address = base
        .checked_add(offset)
        .context("auxiliary address overflow")?;
    address
        .checked_add(bytes - 1)
        .context("auxiliary field overflow")?;
    Ok(address)
}

pub(super) fn slot(m: &dyn TitleMemory, source: usize, lod: u8) -> Result<u8> {
    let index = m.u32_at(field(source, 0x380, 4)?)? as i32;
    if index < 0 {
        return Ok(0);
    }
    let index = index as usize;
    let flags = m.u64_at(field(source, 0x10, 8)?)? as usize;
    let extra = u8::from(m.u8_at(field(flags, 16 * index + 10, 1)?)? & 0x10 != 0);
    if lod > 3 {
        return Ok(extra);
    }
    let rows = m.u64_at(field(source, 0x48, 8)?)? as usize;
    let row = field(rows, 96 * index, 96)?;
    let primary = m.u64_at(row)?;
    if lod == 0 {
        let special = m.u64_at(row + 0x30)?;
        if special != 0 {
            return Ok(if special == primary { 3 } else { 0 });
        }
    }
    let alternate = if lod <= 2 { m.u64_at(row + 0x18)? } else { 0 };
    let bits = m.u16_at(row + 0x4a)?;
    let (selected, mut adjusted) = if alternate != 0 {
        (
            alternate,
            if bits & 0x200 != 0 {
                u8::from(lod == 2)
            } else {
                lod
            },
        )
    } else if primary != 0 {
        let level = lod.saturating_sub(u8::from(bits & 0x200 != 0));
        (
            primary,
            level.saturating_sub(2 * u8::from(bits & 0x400 != 0)),
        )
    } else {
        return Ok(extra);
    };
    while adjusted != 0 {
        let at = field(selected as usize, 0x50 + 8 * usize::from(adjusted), 8)?;
        if m.u64_at(at)? != 0 {
            break;
        }
        adjusted -= 1;
    }
    Ok(if selected == primary {
        3
    } else {
        adjusted + extra
    })
}

pub(super) fn resolve_slot(m: &dyn TitleMemory, source: usize, selected: u8) -> Result<usize> {
    let selected = usize::from(selected);
    let handle = m.u32_at(field(source, 0xc8 + 4 * selected, 4)?)? & 0x3f_ffff;
    if handle == 0x3f_ffff {
        return Ok(0);
    }
    let pool = m.global_ptr(0x0e63_dc10)?;
    let stride = m.u32_at(m.global(0x0e63_dc18))?;
    let offset = stride
        .checked_mul(handle)
        .context("auxiliary pool offset overflow")?;
    Ok(m.u64_at(field(pool, offset as usize, 8)?)? as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn resolve(m: &dyn TitleMemory, source: usize, lod: u8) -> Result<usize> {
        resolve_slot(m, source, slot(m, source, lod)?)
    }

    const SOURCE: usize = 0x10000;
    const ROW: usize = 0x20060;
    const FLAGS: usize = 0x3001a;
    const ALT: usize = 0x40000;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(SOURCE + 0x380, 1)?;
        m.put_u64(SOURCE + 0x48, 0x20000)?;
        m.put_u64(SOURCE + 0x10, 0x30000)?;
        m.put_u8(FLAGS, 0x10)?;
        m.put_u64(m.g(0x0e63_dc10), 0x50000)?;
        m.put_u32(m.g(0x0e63_dc18), 0x20)?;
        for i in 0..4 {
            m.put_u32(SOURCE + 0xc8 + 4 * i, 0xffc0_0000 | (5 + i as u32))?;
            m.put_u64(0x50000 + 0x20 * (5 + i), 0x60000 + i as u64)?;
        }
        Ok(m)
    }

    #[test]
    fn negative_index_uses_slot_zero_and_sentinel_needs_no_pool() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SOURCE + 0x380, u32::MAX)?;
        m.put_u32(SOURCE + 0xc8, u32::MAX)?;
        assert_eq!(resolve(&m, SOURCE, 2)?, 0);
        m.put_u32(SOURCE + 0xc8, 1)?;
        assert!(resolve(&m, SOURCE, 2).is_err());
        Ok(())
    }

    #[test]
    fn special_suppresses_extra_slot_and_primary_alias_takes_precedence() -> Result<()> {
        let mut m = setup()?;
        m.put_u64(ROW + 0x30, ALT as u64)?;
        m.put_u64(ROW + 0x18, ALT as u64)?;
        assert_eq!(resolve(&m, SOURCE, 0)?, 0x60000);
        m.put_u64(ROW, ALT as u64)?;
        for lod in 0..=3 {
            assert_eq!(resolve(&m, SOURCE, lod)?, 0x60003);
        }
        assert_eq!(resolve(&m, SOURCE, 4)?, 0x60001);
        Ok(())
    }

    #[test]
    fn alternate_uses_available_lod_then_applies_extra_slot() -> Result<()> {
        let mut m = setup()?;
        assert_eq!(resolve(&m, SOURCE, 2)?, 0x60001);
        m.put_u64(ROW + 0x18, ALT as u64)?;
        m.put_u64(ALT + 0x58, 1)?;
        assert_eq!(resolve(&m, SOURCE, 2)?, 0x60002);
        m.put_u64(ALT + 0x60, 1)?;
        assert_eq!(resolve(&m, SOURCE, 2)?, 0x60003);
        m.put_u8(ROW + 0x4b, 2)?;
        assert_eq!(resolve(&m, SOURCE, 2)?, 0x60002);
        m.put_u8(FLAGS, 0)?;
        assert_eq!(resolve(&m, SOURCE, 1)?, 0x60000);
        m.put_u64(m.g(0x0e63_dc10), u64::MAX)?;
        assert!(resolve(&m, SOURCE, 1).is_err());
        Ok(())
    }
}
