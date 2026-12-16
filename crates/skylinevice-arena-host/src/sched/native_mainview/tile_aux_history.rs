//! MV-14 fragment USER2+0x440. 06325886 publishes semantic 28F6C2DF.
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    native_post::compute::view_comp,
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, ensure};
use ash::vk;

const HASH: u32 = 0x28F6_C2DF;
const WORD: u32 = 0x0B3F_46E4;
const ENABLE: u32 = 0x0B3F_3DD4;
const MODE: u32 = 0x0B3F_3E90;
const INDEX: u32 = 0x0B3F_3E60;
const WRAPPERS: u32 = 0x0B3F_4540;
const RECORDS: u32 = 0x0B3F_45A0;
const DEFAULT: u32 = 0x0E76_9EF0;

// 0092AE99 and 0092D656 skip the publication entirely unless enabled.
fn selection(m: &dyn TitleMemory) -> Result<Option<bool>> {
    if m.u8_at(m.global(ENABLE))? != 1 {
        return Ok(None);
    }
    Ok(Some(m.u8_at(m.global(MODE))? != 0))
}

pub(super) fn aux_uint(m: &dyn TitleMemory) -> Result<bool> {
    Ok(selection(m)? == Some(true))
}

#[derive(Debug, PartialEq, Eq)]
struct Source {
    wrapper: Option<usize>,
    backing: usize,
    record: usize,
}

fn field(m: &dyn TitleMemory, base: usize, offset: isize) -> Result<usize> {
    let address = base
        .checked_add_signed(offset)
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
    if key.stage != 0 || key.table != Table::B || u32::from(key.dword) * 8 != 0x440 {
        return Ok(None);
    }
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(HASH)) || !selects(m.u16_at(m.global(WORD))?) {
        return Ok(None);
    }

    let (wrapper, backing, record) = match selection(m)? {
        None => return Ok(None),
        Some(true) => {
            // 063282D9 and 063285F5 create format 2A. 06328498 and
            // 063287A9 call 01BCA490 for separate sampled records.
            let index = m.u32_at(m.global(INDEX))? as i32;
            let offset = isize::try_from(i64::from(index) * 8)?;
            let record = field(m, m.global(RECORDS), offset)?;
            let wrapper = field(m, m.global(WRAPPERS), offset)?;
            ensure!(wrapper != 0, "28F6C2DF missing wrapper at index {index}");
            (Some(wrapper), field(m, wrapper, 8)?, record)
        }
        Some(false) => {
            let default = m.global_ptr(DEFAULT)?;
            ensure!(default != 0, "28F6C2DF missing default texture");
            (None, default, field(m, default, 0x28)?)
        }
    };
    ensure!(
        backing != 0 && record != 0,
        "28F6C2DF missing backing or sampled record for {wrapper:x?}"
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
        super::tile_previous::explicit(image, wrapper, backing, record)?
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
            && (if wrapper.is_some() {
                *format == vk::Format::R32_UINT
            } else {
                view_comp(*format, range.aspect_mask) == Some(sv_shader::Comp::Float)
            })
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 28F6C2DF {key:?} record {record:#x} invalid sampled 2D, got {binding:?}"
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
        slot: 425,
        dword: 0x440 / 8,
    };
    const ID: u16 = (425 << 2) | 1;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(WORD), &ID.to_le_bytes())?;
        m.put_u8(m.g(ENABLE), 1)?;
        m.put_u8(m.g(MODE), 0)?;
        m.put_u64(m.g(DEFAULT), 0x10000)?;
        m.put_u64(0x10028, 0x10060)?;
        Ok(m)
    }

    #[test]
    fn exact_enable_and_nonzero_mode_determine_the_selected_component() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(MODE), 2)?;
        for flag in [0, 2, 3] {
            m.put_u8(m.g(ENABLE), flag)?;
            assert!(!aux_uint(&m)?);
            assert!(source(&m, KEY, |_| ID)?.is_none());
        }
        m.put_u8(m.g(ENABLE), 1)?;
        assert!(aux_uint(&m)?);
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u8(m.g(MODE), 0)?;
        assert!(!aux_uint(&m)?);
        assert_eq!(
            source(&m, KEY, |_| ID)?,
            Some(Source {
                wrapper: None,
                backing: 0x10000,
                record: 0x10060
            })
        );
        m.put_u64(0x10028, 0)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        Ok(())
    }

    #[test]
    fn signed_index_selects_the_explicit_view_and_matching_child() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(MODE), 1)?;
        m.put_u32(m.g(INDEX), (-1i32) as u32)?;
        m.put_u64(m.g(WRAPPERS) - 8, 0x20000)?;
        m.put_u64(m.g(RECORDS) - 8, 0x40000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0xdead)?;
        assert!(aux_uint(&m)?);
        assert_eq!(
            source(&m, KEY, |h| {
                assert_eq!(h, 0x28F6_C2DF);
                ID
            })?,
            Some(Source {
                wrapper: Some(0x20000),
                backing: 0x30000,
                record: 0x40000
            })
        );
        for (link, original) in [
            (0x20008, 0x30000),
            (m.g(RECORDS) - 8, 0x40000),
            (m.g(WRAPPERS) - 8, 0x20000),
        ] {
            m.put_u64(link, 0)?;
            assert!(source(&m, KEY, |_| ID).is_err());
            m.put_u64(link, original)?;
        }
        m.put_u64(m.g(WRAPPERS) - 8, u64::MAX - 8)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u32(m.g(INDEX), i32::MIN as u32)?;
        assert!(source(&m, KEY, |_| ID).is_err());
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
