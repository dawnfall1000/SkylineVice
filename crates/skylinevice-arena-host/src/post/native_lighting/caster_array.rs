//! 063487D0, jobs 23..26. 001A8C70 and the inline loop at 06349000. When both
//! run they share selector zero but apply different tests to that row.
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

#[path = "caster_billboard_table.rs"]
mod caster_billboard_table;
#[path = "caster_billboard_textures.rs"]
mod caster_billboard_textures;

#[derive(Debug)]
pub(super) struct Billboard {
    pub(super) source: usize,
    pub(super) variant: bool,
    pub(super) record: usize,
    pub(super) technique: u8,
    pub(super) textures: [usize; 3],
    pub(super) wind_key: u64,
    pub(super) indirect: bool,
    pub(super) instances: u32,
}

pub(super) fn billboard(
    m: &dyn TitleMemory,
    obj: usize,
    source: usize,
) -> Result<Option<Billboard>> {
    let mode = m.u8_at(m.global(0x0a92_00c8))?;
    let Some(record) = caster_billboard_table::lookup(m, m.u32_at(obj + 0x100)?)? else {
        return Ok(None);
    };
    // 06349650..6B precedes both emitters. No texture lookup on either exit.
    if m.u8_at(record + 0xcd)? == 0 {
        return Ok(None);
    }
    let index = m.u32_at(record + 0x8c)?;
    if index == u32::MAX {
        return Ok(None);
    }
    let base = m.global_ptr(0x0bf2_afa8)?;
    ensure!(base != 0, "missing billboard texture row pool index={index}");
    let texture_row = base
        .checked_add(index as usize * 0x38)
        .context("billboard texture row overflow")?;
    texture_row
        .checked_add(0x38)
        .context("billboard texture row span")?;
    let textures = caster_billboard_textures::select(m, texture_row)?;
    // 06349693 requires only the first returned object.
    if textures[0] == 0 {
        return Ok(None);
    }
    let variant =
        m.u16_at(obj + 0x334)? & 0x100 != 0 && mode != 0 && m.u8_at(record + 0xd0)? & 4 != 0;
    Ok(Some(Billboard {
        source,
        variant,
        record,
        technique: m.u8_at(m.global(0x0bf2_0ed3) + 2 * usize::from(variant))?,
        textures,
        wind_key: m.u64_at(record + 0x10)?,
        indirect: m.u64_at(source + 0x58)? != 0,
        instances: m.u32_at(obj + 0x228)?,
    }))
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub(super) array: Option<usize>,
    pub(super) alternate: Option<usize>,
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    kind: u32,
    offset: u32,
) -> Result<Option<Selection>> {
    if m.u8_at(obj + 0x335)? & 2 != 0 || m.u32_at(obj + 0x228)? == 0 {
        return Ok(None);
    }
    let flags = m.u8_at(obj + 0x2d0)?;
    if flags & 8 != 0 && kind != 3 {
        return Ok(None);
    }
    let worker = m.u8_at(tls.checked_sub(0xd47).context("caster worker flag")?)? != 0
        || m.u32_at(tls.checked_sub(0xd74).context("caster worker kind")?)? == 5;
    // 06348ECB and 06348FF3 consume the job's +29 and +2A masks.
    let array = flags & 8 == 0 && offset != 19;
    let alternate = kind == 3
        && offset != 18
        && (flags & 8 != 0 || (flags & 4 != 0 && !worker))
        && m.u8_at(obj + 0x123)? & 16 != 0;
    if !array && !alternate {
        return Ok(None);
    }
    let selector = if array && worker { 2 } else { 0 };
    let Some((source, bits)) = first_source(m, tls, obj, selector)? else {
        return Ok(None);
    };
    let array = (array && m.u64_at(obj + 8)? != 0).then_some(source);
    let alternate = (alternate && bits & (1 << 22) != 0).then_some(source);
    Ok((array.is_some() || alternate.is_some()).then_some(Selection { array, alternate }))
}

// 001A8C70 uses the same lookup for the 06348130 and 06348480 callbacks.
pub(super) fn first_source(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    selector: u32,
) -> Result<Option<(usize, u32)>> {
    let lane = m.u8_at(tls.checked_sub(tls::LANE).context("caster lane")?)?;
    let owner = m.u32_at(m.global(0x0e6b_4650) + 4 * usize::from(lane))?;
    for i in 0..m.u32_at(obj + 0x2b0)? {
        let source = m.u64_at(obj + 0x160 + 8 * i as usize)? as usize;
        if source == 0 {
            continue;
        }
        let bits = m.u32_at(source.checked_add(0xa0).context("caster flags address")?)?;
        if bits >> 25 != owner || (bits >> 23) & 3 != selector {
            continue;
        }
        // 001A8D3B checks only the first matching record. Its rejection
        // ends this lookup even if later rows have the same owner.
        let record = m.u64_at(source)? as usize;
        ensure!(record != 0, "null 001A8D3B record at {source:#x}");
        if m.u8_at(record.checked_add(0x88).context("caster record address")?)? & 2 == 0 {
            return Ok(None);
        }
        return Ok(Some((source, bits)));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;
    const OBJ: usize = 0x20000;
    const SRC: usize = 0x30000;
    const SECOND: usize = SRC + 0x100;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u8(TLS - tls::LANE, 1)?;
        m.put_u32(m.g(0x0e6b_4650) + 4, 7)?;
        m.put_u32(OBJ + 0x228, 1)?;
        m.put_u64(OBJ + 8, 0x50000)?;
        m.put_u8(OBJ + 0x123, 16)?;
        m.put_u8(OBJ + 0x2d0, 4)?;
        m.put_u32(OBJ + 0x2b0, 3)?;
        for (i, source) in [SRC, SECOND].into_iter().enumerate() {
            m.put_u64(OBJ + 0x168 + 8 * i, source as u64)?;
            m.put_u64(source, (source + 0x1000) as u64)?;
            m.put_u8(source + 0x1088, 2)?;
            m.put_u32(source + 0xa0, (7 << 25) | (1 << 22))?;
        }
        Ok(m)
    }

    #[test]
    fn billboard_checks_residency_before_selecting_texture_row() -> Result<()> {
        let mut m = setup()?;
        m.put_u32(m.g(0x0bf2_af70), 1)?;
        m.put_u64(m.g(0x0bf2_af78), 0x60000)?;
        m.put_u64(m.g(0x0bf2_af68), 0x70000)?;
        m.put_u32(OBJ + 0x100, 9)?;
        m.put_u8(0x60000, 9)?;
        m.put_u32(0x60010, 9)?;
        assert!(billboard(&m, OBJ, SRC)?.is_none());
        m.put_u8(0x700cd, 1)?;
        m.put_u32(0x7008c, u32::MAX)?;
        assert!(billboard(&m, OBJ, SRC)?.is_none());
        m.put_u32(0x7008c, 2)?;
        assert!(billboard(&m, OBJ, SRC).is_err());
        m.put_u64(m.g(0x0bf2_afa8), 0x80000)?;
        assert!(billboard(&m, OBJ, SRC)?.is_none());
        let row = 0x80070;
        m.put_u32(row + 0x18, 1)?;
        m.put_u64(row, 23)?;
        m.put_u64(m.g(0x0e55_6f70), 0x90000)?;
        m.put_u32(0x90008, 1)?;
        m.put_u8(0x9000d, 1)?;
        m.put_u64(m.g(0x0e55_6f80), 0xa0000)?;
        m.put_u64(0xa0000, 23)?;
        m.put_u8(0xa0026, 1)?;
        m.put_u64(m.g(0x0e55_6f78), 0xb0000)?;
        m.put_u32(0xb0004, 0x20000001)?;
        m.put_u64(m.g(0x0e56_07f0), 0xc0000)?;
        m.put_u8(0xc000e, 1)?;
        m.put_u64(m.g(0x0e76_f230), 0xd0000)?;
        m.put_u64(0xd0010, 0xe0000)?;
        m.put_u8(0xd001c, 1)?;
        assert!(billboard(&m, OBJ, SRC)?.is_none());
        m.put_u8(0xd001e, 1)?;
        m.put_u8(m.g(0x0bf2_0ed3), 21)?;
        m.put_u8(m.g(0x0bf2_0ed5), 22)?;
        m.put_u8(OBJ + 0x335, 1)?;
        m.put_u8(0x700d0, 4)?;
        assert_eq!(billboard(&m, OBJ, SRC)?.unwrap().technique, 21);
        m.put_u8(m.g(0x0a92_00c8), 1)?;
        let b = billboard(&m, OBJ, SRC)?.unwrap();
        assert_eq!((b.technique, b.textures[0]), (22, 0xe0000));
        Ok(())
    }

    #[test]
    fn masks_and_drawable_are_independent() -> Result<()> {
        let mut m = setup()?;
        for (offset, array, alternate) in [(17, true, true), (18, true, false), (19, false, true)] {
            assert_eq!(
                select(&m, TLS, OBJ, 3, offset)?,
                Some(Selection {
                    array: array.then_some(SRC),
                    alternate: alternate.then_some(SRC),
                })
            );
        }
        m.put_u64(OBJ + 8, 0)?;
        assert_eq!(
            select(&m, TLS, OBJ, 3, 17)?,
            Some(Selection {
                array: None,
                alternate: Some(SRC)
            })
        );
        m.put_u32(SRC + 0xa0, 7 << 25)?;
        assert!(select(&m, TLS, OBJ, 3, 17)?.is_none());
        Ok(())
    }

    #[test]
    fn worker_selector_only_applies_to_the_normal_arm() -> Result<()> {
        for (flag, kind) in [(1, 0), (0, 5)] {
            let mut m = setup()?;
            m.put_u8(TLS - 0xd47, flag)?;
            m.put_u32(TLS - 0xd74, kind)?;
            m.put_u32(SECOND + 0xa0, (7 << 25) | (2 << 23))?;
            assert_eq!(
                select(&m, TLS, OBJ, 3, 17)?,
                Some(Selection {
                    array: Some(SECOND),
                    alternate: None
                })
            );
            m.put_u8(OBJ + 0x2d0, 8)?;
            assert!(select(&m, TLS, OBJ, 1, 17)?.is_none());
            assert_eq!(
                select(&m, TLS, OBJ, 3, 17)?,
                Some(Selection {
                    array: None,
                    alternate: Some(SRC)
                })
            );
        }
        Ok(())
    }

    #[test]
    fn first_matching_record_controls_both_arms() -> Result<()> {
        let mut m = setup()?;
        m.put_u8(SRC + 0x1088, 0)?;
        assert!(select(&m, TLS, OBJ, 3, 17)?.is_none());
        m.put_u64(SRC, 0)?;
        assert!(select(&m, TLS, OBJ, 3, 17).is_err());
        m.put_u32(SRC + 0xa0, 6 << 25)?;
        assert_eq!(
            select(&m, TLS, OBJ, 3, 17)?,
            Some(Selection {
                array: Some(SECOND),
                alternate: Some(SECOND)
            })
        );
        m.put_u8(OBJ + 0x335, 2)?;
        assert!(select(&m, TLS, OBJ, 3, 17)?.is_none());
        m.put_u8(OBJ + 0x335, 0)?;
        m.put_u32(OBJ + 0x228, 0)?;
        assert!(select(&m, TLS, OBJ, 3, 17)?.is_none());
        Ok(())
    }
}
