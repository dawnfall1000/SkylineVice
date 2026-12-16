//! MV-14 fragment USER2+0xDE0. 0092D241..0092D270 and 009373D7 read
//! the 90E25369 semantic word for the selected history sample.
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    native_post::compute::view_comp,
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_keyedtarget::sampled_tile_history;

const HASH: u32 = 0x90E2_5369;
const WORD: u32 = 0x0B3F_04D4;
const ENABLE: u32 = 0x0B3E_FE0C;
const HISTORY: u32 = 0x0B3E_FFF0;
const DEFAULT: u32 = 0x0E76_9EE8;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    wrapper: Option<usize>,
    backing: usize,
    record: usize,
}

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base
        .checked_add(offset)
        .context("history sample address overflow")?;
    address
        .checked_add(7)
        .context("history sample pointer overflow")?;
    Ok(m.u64_at(address)? as usize)
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 0 || key.table != Table::B || u32::from(key.dword) * 8 != 0xde0 {
        return Ok(None);
    }
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(HASH)) || !selects(m.u16_at(m.global(WORD))?) {
        return Ok(None);
    }
    // 0092D1BF -> 0092D647 and 00937355 -> 009377DB skip the bind,
    // preserving the inherited sample when the low bit is clear.
    if m.u8_at(m.global(ENABLE))? & 1 == 0 {
        return Ok(None);
    }
    let history = m.global_ptr(HISTORY)?;
    let (wrapper, backing) = if history == 0 {
        (None, m.global_ptr(DEFAULT)?)
    } else {
        (Some(history), field(m, history, 8)?)
    };
    ensure!(
        backing != 0,
        "90E25369 missing backing for wrapper {wrapper:x?}"
    );
    let record = field(m, backing, 0x28)?;
    ensure!(
        record != 0,
        "90E25369 missing sampled record on {backing:#x}"
    );
    Ok(Some(Source {
        wrapper,
        backing,
        record,
    }))
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
) -> Result<Option<NativeBinding>> {
    let Some(Source {
        wrapper,
        backing,
        record,
    }) = source(m, key, |hash| engine_semantic_id(image, 0, hash))?
    else {
        return Ok(None);
    };
    let binding = if let Some(wrapper) = wrapper {
        // 062FF198 creates keyed target 00510046. Require the exact
        // sampled primary on its current wrapper, backing and record.
        sampled_tile_history(image, backing, record, false)?.with_context(|| {
            format!("90E25369 missing history owner for {wrapper:#x} record {record:#x}")
        })?
    } else {
        fixed_sampled_as(m, image, backing, record, vk::ImageViewType::TYPE_2D)?
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format, usage, extent, range, dimensions, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width > 0 && extent.height > 0 && extent.depth == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && (wrapper.is_none() || *format == vk::Format::A2B10G10R10_UNORM_PACK32)
            && view_comp(*format, range.aspect_mask) == Some(sv_shader::Comp::Float)
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 90E25369 {key:?} record {record:#x} expected sampled float 2D, got {binding:?}"
    );
    Ok(Some(binding))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const KEY: SlotKey = SlotKey {
        stage: 0,
        table: Table::B,
        slot: 427,
        dword: 0xde0 / 8,
    };
    const ID: u16 = (427 << 2) | 1;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(WORD), &ID.to_le_bytes())?;
        m.put_u8(m.g(ENABLE), 1)?;
        m.put_u64(m.g(HISTORY), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0x30060)?;
        m.put_u64(m.g(DEFAULT), 0x40000)?;
        m.put_u64(0x40028, 0x40060)?;
        Ok(m)
    }

    #[test]
    fn only_low_bit_enables_history_lookup() -> Result<()> {
        let mut m = fixture()?;
        for flags in [1, 3, 0xff] {
            m.put_u8(m.g(ENABLE), flags)?;
            assert_eq!(source(&m, KEY, |_| ID)?.unwrap().record, 0x30060);
        }
        m.put_u64(m.g(HISTORY), u64::MAX)?;
        for flags in [0, 2, 0xfe] {
            m.put_u8(m.g(ENABLE), flags)?;
            assert_eq!(source(&m, KEY, |_| ID)?, None);
        }
        Ok(())
    }

    #[test]
    fn only_absent_history_selects_the_direct_texture() -> Result<()> {
        let mut m = fixture()?;
        for active in [true, false] {
            m.put_u64(m.g(HISTORY), if active { 0x20000 } else { 0 })?;
            let selected = source(&m, KEY, |hash| {
                assert_eq!(hash, 0x90E2_5369);
                ID
            })?;
            let backing = if active { 0x30000 } else { 0x40000 };
            assert_eq!(
                selected,
                Some(Source {
                    wrapper: active.then_some(0x20000),
                    backing,
                    record: backing + 0x60,
                })
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_missing_or_overflowing_selected_pointers() -> Result<()> {
        let mut m = fixture()?;
        // Leave the default intact while invalidating each selected link.
        m.put_u64(0x30028, 0)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u64(0x20008, 0)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u64(m.g(HISTORY), u64::MAX - 8)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u64(m.g(HISTORY), 0)?;
        m.put_u64(0x40028, 0)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        for backing in [0, u64::MAX - 0x27] {
            m.put_u64(m.g(DEFAULT), backing)?;
            assert!(source(&m, KEY, |_| ID).is_err());
        }
        Ok(())
    }

    #[test]
    fn checks_the_route_and_both_live_selectors() -> Result<()> {
        let mut m = fixture()?;
        for key in [
            SlotKey { stage: 1, ..KEY },
            SlotKey {
                table: Table::A,
                ..KEY
            },
            SlotKey {
                dword: KEY.dword + 1,
                ..KEY
            },
        ] {
            assert!(source(&m, key, |_| unreachable!())?.is_none());
        }
        assert!(source(&m, KEY, |_| ID + 4)?.is_none());
        m.write(m.g(WORD), &(ID + 4).to_le_bytes())?;
        assert!(source(&m, KEY, |_| ID)?.is_none());
        let zero = SlotKey { slot: 0, ..KEY };
        m.write(m.g(WORD), &0u16.to_le_bytes())?;
        assert!(source(&m, zero, |_| 1)?.is_none());
        m.write(m.g(WORD), &1u16.to_le_bytes())?;
        assert!(source(&m, zero, |_| 0)?.is_none());
        m.write(m.g(WORD), &(ID + 4).to_le_bytes())?;
        let moved = SlotKey {
            slot: KEY.slot + 1,
            ..KEY
        };
        assert!(source(&m, moved, |_| ID + 4)?.is_some());
        Ok(())
    }
}
