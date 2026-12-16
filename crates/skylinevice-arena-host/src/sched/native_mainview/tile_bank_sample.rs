//! MV-14 fragment USER+0x9C0. 0394A4B2 publishes the semantic word for
//! 1609AB73. B492 is the observed slot, checked against both live selectors.
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    native_post::compute::view_comp,
    startup_native_pass_slots::engine_semantic_id,
    startup_packed_scene_reader,
    startup_reader_chokes::{Field, ImageRole, Lease, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
    startup_scene_registry::PACKED_SCENE,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

const HASH: u32 = 0x1609_AB73;
const WORD: u32 = 0x0BED_0AD0;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    wrapper: Option<usize>,
    backing: usize,
    record: usize,
}

fn field(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base
        .checked_add(offset)
        .context("bank sample address overflow")?;
    address
        .checked_add(7)
        .context("bank sample pointer overflow")?;
    Ok(m.u64_at(address)? as usize)
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 0 || key.table != Table::B || u32::from(key.dword) * 8 != 0x9c0 {
        return Ok(None);
    }
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(HASH)) || !selects(m.u16_at(m.global(WORD))?) {
        return Ok(None);
    }
    // 00931D9D..00931DFD. The secondary flag is consulted only in mode
    // one. A missing child on the active path never selects the direct texture.
    let (wrapper, backing) =
        if m.u8_at(m.global(0x0BE8_5DDC))? == 1 && m.u8_at(m.global(0x0BE8_69C0))? & 0x20 != 0 {
            let wrapper = m.global_ptr(0x0BF1_A400)?;
            ensure!(wrapper != 0, "1609AB73 missing active bank wrapper");
            (Some(wrapper), field(m, wrapper, 8)?)
        } else {
            (None, m.global_ptr(0x0E76_9EE8)?)
        };
    ensure!(
        backing != 0,
        "1609AB73 missing backing for wrapper {wrapper:x?}"
    );
    let record = field(m, backing, 0x28)?;
    ensure!(
        record != 0,
        "1609AB73 missing sampled record on {backing:#x}"
    );
    Ok(Some(Source {
        wrapper,
        backing,
        record,
    }))
}

// 00931DBF..00931DF9 binds the packed tinted-shadow sample. The writable
// companion shares its image and also resolves with ImageRole::Sampled.
pub(crate) fn packed_sample(
    wrapper: usize,
    backing: usize,
    record: usize,
) -> Result<NativeBinding> {
    let target = {
        let guard = PACKED_SCENE
            .lock()
            .ok()
            .context("packed scene lock poisoned")?;
        let scene = guard.as_ref().context("1609AB73 missing packed scene")?;
        ensure!(
            wrapper == scene.publication[0]
                && wrapper == scene.primary.address()
                && backing == scene.backing.address()
                && record == scene.backing.sampled_view_address(),
            "1609AB73 stale packed scene wrapper {wrapper:#x} backing {backing:#x} record {record:#x}"
        );
        scene.target.clone()
    };
    // resolve takes the registry lock again. Require the exact retained
    // target even if the publication changed between the two acquisitions.
    let binding = startup_packed_scene_reader::resolve(record, Field::Descriptor)?
        .context("1609AB73 missing packed scene descriptor")?;
    let primary = target.primary();
    let expected: Lease = target.clone();
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format: vk::Format::A1R5G5B5_UNORM_PACK16,
            lease, ..
        } if Arc::ptr_eq(lease, &expected) && image == primary.image
            && view == primary.view && view != target.storage_identity()),
        "1609AB73 packed scene record {record:#x} does not resolve to the selected primary"
    );
    Ok(binding)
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
        packed_sample(wrapper, backing, record)?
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
            && (wrapper.is_some() || view_comp(*format, range.aspect_mask) == Some(sv_shader::Comp::Float))
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 1609AB73 {key:?} record {record:#x} expected sampled float 2D, got {binding:?}"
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
        slot: 492,
        dword: 0x9c0 / 8,
    };
    const ID: u16 = (492 << 2) | 1;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(WORD), &ID.to_le_bytes())?;
        m.put_u8(m.g(0x0BE8_5DDC), 0)?;
        m.put_u64(m.g(0x0BF1_A400), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0x30060)?;
        m.put_u64(m.g(0x0E76_9EE8), 0x40000)?;
        m.put_u64(0x40028, 0x40060)?;
        Ok(m)
    }

    #[test]
    fn only_mode_one_with_bit_five_uses_the_wrapper() -> Result<()> {
        let mut m = fixture()?;
        for (mode, flags, active) in [
            (1, 0x20, true),
            (1, 0xff, true),
            (1, 0xdf, false),
            (2, 0x20, false),
            (0, 0x20, false),
        ] {
            m.put_u8(m.g(0x0BE8_5DDC), mode)?;
            m.put_u8(m.g(0x0BE8_69C0), flags)?;
            let selected = source(&m, KEY, |hash| {
                assert_eq!(hash, 0x1609_AB73);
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
    fn active_bank_reads_the_inline_sample_instead_of_the_storage_companion() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(0x0BE8_5DDC), 1)?;
        m.put_u8(m.g(0x0BE8_69C0), 0x20)?;
        m.put_u64(m.g(0x0BF1_A408), 0x50000)?;
        m.put_u64(0x50008, 0x30000)?;
        m.put_u64(m.g(0x0E76_9EE8), 0)?;
        let selected = source(&m, KEY, |_| ID)?.context("missing sample")?;
        assert_eq!(selected.wrapper, Some(0x20000));
        assert_eq!(selected.backing, 0x30000);
        assert_eq!(selected.record, 0x30060);
        Ok(())
    }

    #[test]
    fn rejects_missing_or_overflowing_selected_pointers() -> Result<()> {
        let globals = FakeMemory::default();
        for (mode, link) in [
            (1, 0x30028),
            (1, 0x20008),
            (1, globals.g(0x0BF1_A400)),
            (0, 0x40028),
            (0, globals.g(0x0E76_9EE8)),
        ] {
            let mut m = fixture()?;
            m.put_u8(m.g(0x0BE8_5DDC), mode)?;
            m.put_u8(m.g(0x0BE8_69C0), 0x20)?;
            m.put_u64(link, 0)?;
            assert!(source(&m, KEY, |_| ID).is_err());
        }
        let mut m = fixture()?;
        m.put_u8(m.g(0x0BE8_5DDC), 1)?;
        m.put_u8(m.g(0x0BE8_69C0), 0x20)?;
        m.put_u64(m.g(0x0BF1_A400), u64::MAX - 8)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u8(m.g(0x0BE8_5DDC), 0)?;
        m.put_u64(m.g(0x0E76_9EE8), u64::MAX - 0x27)?;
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
