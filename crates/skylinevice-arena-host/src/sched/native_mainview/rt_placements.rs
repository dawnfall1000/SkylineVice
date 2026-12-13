//! Kind 6/27 placements before visibility and budget selection in 063F6350.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const ORIGIN: u32 = 0x0BDB_7AD0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    pub(super) ordinal: u32,
    pub(super) rows: [[f32; 4]; 3],
}

/// Inputs shared by calls from 064005F9 (last stack argument zero).
/// The producer can override the 35-bit layer set after visibility tests.
pub(super) struct Group {
    pub(super) placements: Vec<Placement>,
    pub(super) layers: u64,
    // Near, far, and combined masks. The distance branch selects one
    // before layer admission. Preserve the alternatives until then.
    pub(super) masks: [u8; 3],
    pub(super) ids: IdSource,
}

pub(super) enum IdSource {
    Object(u16),
    Queue(u32),
}

impl IdSource {
    // 001933F8 and 00193611. Keep both engine fields separate from the
    // Vulkan registry's own dense ordinal and shader binding table index.
    pub(super) fn fields(&self, ordinal: u32, geometry: u16, variant: bool) -> (u32, u32) {
        match *self {
            Self::Object(id) => (
                ((ordinal & 0x3ff) | (u32::from(id) << 10) | (u32::from(variant) << 23)) & 0xffffff,
                u32::from(geometry),
            ),
            Self::Queue(word) => (
                (ordinal & 0x7f) | ((word & 0x1ffff0) << 3),
                (u32::from(geometry) & 0x3fff) | ((word & 15) << 20),
            ),
        }
    }
}

/// 063FC589 and 063FCE19..56. A tagged placement group enters the
/// 256-bit visibility pass only with a nonempty direct source. Failure
/// branches to the next queue item before the transform virtual call.
pub(super) fn eligible(m: &dyn TitleMemory, object: usize) -> Result<bool> {
    if m.u16_at(field(object, 0x14, 2)?)? & 0x8000 == 0 {
        return Ok(true);
    }
    let flags = m.u32_at(field(object, 0x334, 4)?)?;
    if flags & 0x400 == 0 {
        return Ok(true);
    }
    Ok(flags & 0x1000 != 0
        && m.u8_at(field(object, 0x2a8, 1)?)? & 2 != 0
        && m.u64_at(field(object, 0x298, 8)?)? != 0
        && m.u32_at(field(object, 0x228, 4)?)? != 0)
}

pub(super) fn group(
    m: &dyn TitleMemory,
    scene: usize,
    item: &super::rt_queue::Item,
) -> Result<Group> {
    let ids = if m.u8_at(field(scene, 0xe9, 1)?)? & 1 != 0 {
        IdSource::Object(m.u16_at(field(item.object, 0x12e, 2)?)?)
    } else {
        IdSource::Queue(item.token as u32)
    };
    let enabled = m.u8_at(field(scene, 0xe8, 1)?)? != 0;
    let masks = [0x20, 0x40, 0x60].map(|default| {
        use super::rt_instance_mask::{instance_mask, placement_mask};
        let supplied = placement_mask(item.flags as u32, default);
        instance_mask(enabled, item.token as u32, supplied)
    });
    Ok(Group {
        masks,
        placements: candidates(m, item.object)?,
        layers: (item.flags >> 17) & 0x7_ffff_ffff,
        ids,
    })
}

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT placement base at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("RT placement offset overflow")?;
    address
        .checked_add(width - 1)
        .context("RT placement read overflow")?;
    Ok(address)
}

pub(super) fn candidates(m: &dyn TitleMemory, object: usize) -> Result<Vec<Placement>> {
    let count = m.u32_at(field(object, 0x228, 4)?)?;
    let mut out = Vec::new();
    if count == 0 {
        return Ok(out);
    }

    // 063FEAB2 and 063FECC1 use the same direct/indirect source selection.
    let source = if m.u8_at(field(object, 0x335, 1)?)? & 0x10 != 0 {
        field(object, 0x298, 8)?
    } else {
        let owner = m.u64_at(field(object, 0x220, 8)?)? as usize;
        field(owner, 0x90, 8)?
    };
    let records = m.u64_at(source)? as usize;
    let excluded = m.u64_at(field(object, 0x2d8, 8)?)? as usize;
    let bit_count = if excluded != 0 {
        m.u32_at(field(object, 0x2e4, 4)?)?
    } else {
        0
    };
    let at = field(m.global(ORIGIN), 0, 12)?;
    let origin = [m.f32_at(at)?, m.f32_at(at + 4)?, m.f32_at(at + 8)?];
    let mut bits = 0;
    for ordinal in 0..count {
        // 063FEFFB..063FF026 indexes a bounded bitset. Padding bits in
        // the final dword must not exclude later records.
        if ordinal < bit_count {
            if ordinal & 31 == 0 {
                let offset = (ordinal as usize >> 5) * 4;
                bits = m.u32_at(field(excluded, offset, 4)?)?;
            }
            if bits & (1 << (ordinal & 31)) != 0 {
                continue;
            }
        }

        // 06400881 advances by 64 bytes. 063FF6CF..063FF73E consumes
        // three basis columns. Gather W into the separate translation
        // column as passed to 00193290, then convert to Vulkan rows.
        let offset = (ordinal as usize)
            .checked_mul(0x40)
            .context("RT placement stride overflow")?;
        let mut bytes = [0; 48];
        m.read(field(records, offset, bytes.len())?, &mut bytes)?;
        let mut columns = [[0.; 4]; 4];
        for (axis, row) in columns[..3].iter_mut().enumerate() {
            for (column, value) in row.iter_mut().enumerate() {
                let i = 16 * axis + 4 * column;
                *value = f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
            }

            ensure!(
                row.iter().all(|v| v.is_finite()),
                "nonfinite RT placement {ordinal} axis {axis}"
            );
        }
        for axis in 0..3 {
            let translation = columns[axis][3] - origin[axis];
            ensure!(
                translation.is_finite(),
                "nonfinite RT placement translation"
            );
            columns[3][axis] = translation;
        }
        let rows = sv_rt::startup_rt_scene_collect::rows_from_columns(columns);
        out.push(Placement { ordinal, rows });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn placement_identity_preserves_both_engine_encodings() {
        assert_eq!(
            IdSource::Object(7).fields(0x401, 0xc111, true),
            (0x801c01, 0xc111)
        );
        assert_eq!(
            IdSource::Queue(0x8012_3456).fields(0xff, 0xc111, true),
            (0x91a2ff, 0x600111)
        );
        assert_eq!(
            IdSource::Queue(u32::MAX).fields(0, 0, false),
            (0xffff80, 0xf00000)
        );
    }

    const OBJECT: usize = 0x10000;
    const RECORDS: usize = 0x20000;

    #[test]
    fn tagged_groups_require_enabled_direct_records() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x14, 0)?;
        assert!(eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x14, 0x8000)?;
        m.put_u32(OBJECT + 0x334, 0)?;
        assert!(eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x334, 0x400)?;
        assert!(!eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x334, 0x1400)?;
        m.put_u32(OBJECT + 0x2a8, 2)?;
        m.put_u64(OBJECT + 0x298, 0)?;
        assert!(!eligible(&m, OBJECT)?);
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        m.put_u32(OBJECT + 0x228, 0)?;
        assert!(!eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x228, 1)?;
        assert!(eligible(&m, OBJECT)?);
        Ok(())
    }

    #[test]
    fn both_sources_rebase_w_and_ignore_the_fourth_row() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x228, 1)?;
        let origin = m.g(ORIGIN);
        for (i, v) in [10., -4., 3.].into_iter().enumerate() {
            m.put_f32(origin + 4 * i, v)?;
        }
        for i in 0..12 {
            m.put_f32(RECORDS + i * 4, (i + 1) as f32)?;
        }
        m.put_f32(RECORDS + 48, f32::NAN)?;
        let expected = Placement {
            ordinal: 0,
            rows: [[1., 5., 9., -6.], [2., 6., 10., 12.], [3., 7., 11., 9.]],
        };
        m.put_u8(OBJECT + 0x335, 0x11)?;
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        assert_eq!(candidates(&m, OBJECT)?, [expected]);
        m.put_u8(OBJECT + 0x335, 1)?;
        m.put_u64(OBJECT + 0x298, 0)?;
        m.put_u64(OBJECT + 0x220, 0x30000)?;
        m.put_u64(0x30090, RECORDS as u64)?;
        assert_eq!(candidates(&m, OBJECT)?, [expected]);
        Ok(())
    }

    #[test]
    fn exclusions_keep_original_ordinals_and_stop_at_bit_count() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x228, 34)?;
        m.put_u8(OBJECT + 0x335, 0x10)?;
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        m.put_u64(OBJECT + 0x2d8, 0x40000)?;
        m.put_u32(OBJECT + 0x2e4, 33)?;
        m.put_u32(0x40000, 0x7fff_ffff)?;
        m.put_u32(0x40004, u32::MAX)?;
        m.put_f32(RECORDS + 31 * 64, 31.)?;
        m.put_f32(RECORDS + 32 * 64, f32::NAN)?;
        m.put_f32(RECORDS + 33 * 64, 33.)?;
        let rows = candidates(&m, OBJECT)?;
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].ordinal, rows[0].rows[0][0]), (31, 31.));
        assert_eq!((rows[1].ordinal, rows[1].rows[0][0]), (33, 33.));
        m.put_u64(OBJECT + 0x2d8, 0)?;
        assert!(candidates(&m, OBJECT).is_err());
        Ok(())
    }

    #[test]
    fn zero_count_skips_source_and_overflow_is_rejected() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(candidates(&m, OBJECT)?.is_empty());
        assert!(candidates(&m, usize::MAX - 0x228).is_err());
        m.put_u32(OBJECT + 0x228, u32::MAX)?;
        m.put_u8(OBJECT + 0x335, 0x10)?;
        m.put_u64(OBJECT + 0x298, u64::MAX - 46)?;
        assert!(candidates(&m, OBJECT).is_err());
        Ok(())
    }
}
