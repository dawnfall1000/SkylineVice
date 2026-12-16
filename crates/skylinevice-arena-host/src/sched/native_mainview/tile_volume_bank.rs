//! 0092B060, shared by all three tiled lighting groups. The four texture
//! cells hold backings directly. Only a null cell selects the stock default.
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, ensure};
use ash::vk::ImageViewType;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    backing: usize,
    record: usize,
    ty: ImageViewType,
}

fn source(
    m: &dyn TitleMemory,
    k: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if k.stage != 0 || k.table != Table::B || k.slot == 0 {
        return Ok(None);
    }
    // 0092B06B..0092B1C5 in publication order, keyed by FXDB field.
    let (hash, word, cell) = match k.dword {
        336 => (0x8972_5666, 0x0BDB_0454, 0x0BDB_0460),
        144 => (0x97BC_F2FB, 0x0BDB_0456, 0x0BDB_0468),
        208 => (0x4E50_E024, 0x0BDB_0458, 0x0BDB_0470),
        220 => (0x17C3_730A, 0x0BDB_045A, 0x0BDB_0478),
        _ => return Ok(None),
    };
    if semantic(hash) >> 2 != k.slot || m.u16_at(m.global(word))? >> 2 != k.slot {
        return Ok(None);
    }
    let (default, ty) = if k.dword == 208 {
        (0x0E77_D1F8, ImageViewType::TYPE_2D)
    } else {
        (0x0E3D_1C50, ImageViewType::TYPE_3D)
    };
    let backing = match m.global_ptr(cell)? {
        0 => m.global_ptr(default)?,
        active => active,
    };
    ensure!(
        backing != 0,
        "{hash:08X} missing default texture {default:08X}"
    );
    backing
        .checked_add(0x2f)
        .context("volume bank record address overflow")?;
    let record = m.u64_at(backing + 0x28)? as usize;
    ensure!(
        record != 0,
        "{hash:08X} missing sample on backing {backing:#x}"
    );
    Ok(Some(Source {
        backing,
        record,
        ty,
    }))
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    k: SlotKey,
) -> Result<Option<NativeBinding>> {
    let Some(s) = source(m, k, |hash| engine_semantic_id(image, 0, hash))? else {
        return Ok(None);
    };
    fixed_sampled_as(m, image, s.backing, s.record, s.ty)
        .with_context(|| format!("0092B060 {k:?} {s:x?}"))
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const KEY: SlotKey = SlotKey {
        stage: 0,
        table: Table::B,
        slot: 51,
        dword: 336,
    };
    const ID: u16 = KEY.slot << 2;

    #[test]
    fn each_cell_selects_its_own_texture_or_dimensioned_default() -> Result<()> {
        for (i, (dword, expected_hash)) in [
            (336, 0x89725666u32),
            (144, 0x97BCF2FB),
            (208, 0x4E50E024),
            (220, 0x17C3730A),
        ]
        .into_iter()
        .enumerate()
        {
            let mut m = FakeMemory::default();
            let key = SlotKey { dword, ..KEY };
            let word = m.g(0x0BDB0454) + i * 2;
            let cell = m.g(0x0BDB0460) + i * 8;
            let lookup = |hash| {
                assert_eq!(hash, expected_hash);
                ID | 1
            };
            m.write(word, &(ID | 2).to_le_bytes())?;
            assert!(source(&m, key, lookup).is_err());
            m.put_u64(m.g(0x0E3D1C50), 0x10000)?;
            m.put_u64(m.g(0x0E77D1F8), 0x20000)?;
            m.put_u64(0x10028, 0x40000)?;
            m.put_u64(0x20028, 0x50000)?;
            let (backing, record, ty) = if i == 2 {
                (0x20000, 0x50000, ImageViewType::TYPE_2D)
            } else {
                (0x10000, 0x40000, ImageViewType::TYPE_3D)
            };
            assert_eq!(
                source(&m, key, lookup)?,
                Some(Source {
                    backing,
                    record,
                    ty
                })
            );
            m.put_u64(cell, 0x30000)?;
            assert!(source(&m, key, lookup).is_err());
            m.put_u64(0x30028, 0x60000)?;
            assert_eq!(
                source(&m, key, lookup)?,
                Some(Source {
                    backing: 0x30000,
                    record: 0x60000,
                    ty
                })
            );
            assert!(source(&m, key, |_| ID + 4)?.is_none());
            m.write(word, &(ID + 4).to_le_bytes())?;
            assert!(source(&m, key, lookup)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn unrelated_keys_do_not_consult_the_semantic_table() -> Result<()> {
        let m = FakeMemory::default();
        for key in [
            SlotKey { stage: 1, ..KEY },
            SlotKey {
                table: Table::A,
                ..KEY
            },
            SlotKey { dword: 337, ..KEY },
            SlotKey { slot: 0, ..KEY },
        ] {
            assert!(source(&m, key, |_| unreachable!())?.is_none());
        }
        Ok(())
    }
}
