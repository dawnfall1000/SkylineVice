//! MV-14 D7911B6E. 00931FC7..0093200D selects the last water grid
//! differently from the preceding three inputs in water::scene_selection.
use super::water_placement;
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    native_post::compute::view_comp,
    sched::row252_placement::ViewRole,
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_keyedtarget::sampled_wrapper;

const HASH: u32 = 0xD791_1B6E;
const WORD: u32 = 0x0BF6_8FE6;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    wrapper: Option<usize>,
    backing: usize,
    record: usize,
}

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base
        .checked_add(offset)
        .context("water grid address overflow")?;
    address
        .checked_add(7)
        .context("water grid pointer overflow")?;
    Ok(m.u64_at(address)? as usize)
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 0 || key.table != Table::B || u32::from(key.dword) * 8 != 0xdc0 {
        return Ok(None);
    }
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(HASH)) || !selects(m.u16_at(m.global(WORD))?) {
        return Ok(None);
    }
    // Ordered comparison. Either NaN selects the fixed texture.
    let (wrapper, backing) = if m.u8_at(m.global(0x0BF5_F4DC))? == 1
        && m.u8_at(m.global(0x0BF5_F4DE))? & 1 != 0
        && m.f32_at(m.global(0x09C7_A2DC))? > m.f32_at(m.global(0x0BF5_F4F0))?
    {
        let wrapper = m.global_ptr(0x0BF6_9328)?;
        ensure!(wrapper != 0, "D7911B6E missing active water grid wrapper");
        (Some(wrapper), field(m, wrapper, 8)?)
    } else {
        (None, m.global_ptr(0x0E3D_1C40)?)
    };
    ensure!(
        backing != 0,
        "D7911B6E missing backing for wrapper {wrapper:x?}"
    );
    let record = field(m, backing, 0x28)?;
    ensure!(
        record != 0,
        "D7911B6E missing sampled record on {backing:#x}"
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
    incoming: usize,
) -> Result<Option<NativeBinding>> {
    let Some(Source {
        wrapper,
        backing,
        record,
    }) = source(m, key, |hash| engine_semantic_id(image, 0, hash))?
    else {
        return Ok(None);
    };
    if incoming != record {
        return Ok(None);
    }
    let binding = if let Some(wrapper) = wrapper {
        match sampled_wrapper(image, backing, wrapper, record)? {
            Some(binding) => binding,
            None => water_placement::placed_binding(image, backing, record, ViewRole::Sampled, 80)?,
        }
    } else {
        fixed_sampled_as(m, image, backing, record, vk::ImageViewType::TYPE_2D)?
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format, usage, extent, range, dimensions, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width > 0 && extent.height > 0 && extent.depth == 1
            && (range.aspect_mask == vk::ImageAspectFlags::COLOR
                || (wrapper.is_some() && range.aspect_mask == vk::ImageAspectFlags::DEPTH))
            && view_comp(*format, range.aspect_mask) == Some(sv_shader::Comp::Float)
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 D7911B6E {key:?} record {record:#x} expected sampled float 2D, got {binding:?}"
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
        slot: 201,
        dword: 0xdc0 / 8,
    };
    const ID: u16 = (201 << 2) | 1;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(WORD), &ID.to_le_bytes())?;
        m.put_u64(m.g(0x0BF6_9328), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0x30060)?;
        m.put_u64(m.g(0x0E3D_1C40), 0x40000)?;
        m.put_u64(0x40028, 0x40060)?;
        Ok(m)
    }

    #[test]
    fn last_water_grid_requires_mode_one_and_ordered_comparison() -> Result<()> {
        let mut m = fixture()?;
        for (mode, flags, a, b, active) in [
            (1, 3, 1.0, 0.0, true),
            (2, 1, 1.0, 0.0, false),
            (1, 2, 1.0, 0.0, false),
            (1, 1, 1.0, 1.0, false),
            (1, 1, 0.0, 1.0, false),
            (1, 1, f32::NAN, 1.0, false),
            (1, 1, 1.0, f32::NAN, false),
        ] {
            m.put_u8(m.g(0x0BF5_F4DC), mode)?;
            m.put_u8(m.g(0x0BF5_F4DE), flags)?;
            m.put_f32(m.g(0x09C7_A2DC), a)?;
            m.put_f32(m.g(0x0BF5_F4F0), b)?;
            let selected = source(&m, KEY, |hash| {
                assert_eq!(hash, 0xD791_1B6E);
                ID
            })?;
            let backing = if active { 0x30000 } else { 0x40000 };
            assert_eq!(
                selected,
                Some(Source {
                    wrapper: active.then_some(0x20000),
                    backing,
                    record: backing + 0x60
                })
            );
        }
        Ok(())
    }

    #[test]
    fn missing_active_link_cannot_select_the_fixed_texture() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(0x0BF5_F4DC), 1)?;
        m.put_u8(m.g(0x0BF5_F4DE), 1)?;
        m.put_f32(m.g(0x09C7_A2DC), 1.0)?;
        for address in [0x30028, 0x20008, m.g(0x0BF6_9328)] {
            m.put_u64(address, 0)?;
            assert!(source(&m, KEY, |_| ID).is_err());
        }
        m.put_u8(m.g(0x0BF5_F4DC), 0)?;
        m.put_u64(0x40028, 0)?;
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
        let moved = SlotKey {
            slot: KEY.slot + 1,
            ..KEY
        };
        assert!(source(&m, moved, |_| ID + 4)?.is_some());
        Ok(())
    }
}
