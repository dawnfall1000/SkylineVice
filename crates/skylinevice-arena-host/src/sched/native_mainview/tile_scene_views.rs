//! MV-14 scene reads at 00928100/0092842E, 0092A980, 00930C20 and
//! 0164E77E. Follow the active wrapper through +8 to the texture's +28 view.
use super::water_placement;
use super::water_scene_rows::{FIRST_VIEW, SECOND_VIEW, SceneBank};
use crate::{
    native_geometry::title_mem::TitleMemory,
    sched::row252_placement::ViewRole,
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
    startup_sv_pixel_binding::binder::format_component,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::{bind_tables::Bound, startup_prim_keyedtarget::sampled_wrapper};

pub(super) enum Selection {
    Image(NativeBinding),
    Empty,
}

#[derive(Debug, PartialEq, Eq)]
enum Source {
    View(usize, usize, usize),
    Empty,
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    value: &Bound,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 0 || key.table != Table::B || !matches!(value, Bound::Null | Bound::Record(_)) {
        return Ok(None);
    }
    // City100's B192/193/194/198/428 are live slot numbers. The mounted
    // offsets identify the routes, and both semantic publications select the slot.
    let byte = u32::from(key.dword) * 8;
    let (hash, word, fixed_cell) = match byte {
        0xda0 => (0x410a_2fc7, 0x0c03_69dc, Some(0x0bf1_a518)),
        0x1020 => (0x38dc_0f51, 0x0c03_69e0, Some(0x0bf1_a528)),
        0x9a0 => (0xf10e_2d76, 0x0c03_69e4, Some(0x0bf1_a538)),
        0xe00 => (0xfb38_9415, 0x0c03_69e2, Some(0x0bf1_a530)),
        0x1120 => (0xbb02_fef2, 0x0c03_6aae, Some(0x0c04_2d10)),
        // City110 B493/B494 have real records with no guest +18 owner.
        // Never reconstruct an absent water publication from the current bank.
        0xc40 if matches!(value, Bound::Record(_)) => (0xe6e8_2359, FIRST_VIEW, None),
        0xf40 if matches!(value, Bound::Record(_)) => (0xf6ea_1860, SECOND_VIEW, None),
        // 041FF191 and 041FF0B9 create the two 0050004F water planes.
        0x9e0 => (0x3dc9_802e, 0x0b9a_aa76, Some(0x0b9a_acf0)),
        0xd60 => (0xdf57_c74c, 0x0b9a_aa78, Some(0x0b9a_aca0)),
        _ => return Ok(None),
    };
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(hash)) || !selects(m.u16_at(m.global(word))?) {
        return Ok(None);
    }
    // 00928B6A..8C30 leaves both slots untouched when either gate is off.
    // For a null C0 slot, 08526945..08526977 writes 32 zero bytes.
    // An inherited record still has to match the current primary below.
    if matches!(byte, 0x9e0 | 0xd60) && matches!(value, Bound::Null)
        && (m.u8_at(m.global(0x0c16_711a))? != 1 || m.u8_at(m.global(0x0be7_780c))? & 1 == 0)
    {
        return Ok(Some(Source::Empty));
    }
    // A missing chain cannot establish identity for an inherited record.
    // Leave it available to the regular record resolver.
    let cell = match fixed_cell {
        Some(cell) => cell,
        None => SceneBank::read(m)?.wrapper_cell(m, word)?,
    };
    let wrapper = m.global_ptr(cell)?;
    if wrapper == 0 {
        return Ok(None);
    }
    let backing = m.u64_at(wrapper.checked_add(8).context("scene wrapper overflow")?)? as usize;
    if backing == 0 {
        // 009285B5 -> 0092813E, 009285FF -> 0092844E, 0092AB21 -> 0092A9BE
        // and 00930D84 -> 00930C5E bind zero through the same semantic.
        // No equivalent branch is established for 0164E77E.
        return Ok((matches!(byte, 0xda0 | 0x1020 | 0x9a0 | 0xe00)
            && matches!(value, Bound::Null))
        .then_some(Source::Empty));
    }
    let record = m.u64_at(backing.checked_add(0x28).context("scene view overflow")?)? as usize;
    if record == 0 || matches!(value, Bound::Record(p) if p.get() != record) {
        return Ok(None);
    }
    Ok(Some(Source::View(wrapper, backing, record)))
}

fn scene_format(byte: u32, format: vk::Format) -> bool {
    match byte {
        0xc40 | 0x9e0 => format == vk::Format::R32_UINT,
        0xf40 | 0xd60 => format == vk::Format::R8_UINT,
        _ => format != vk::Format::UNDEFINED && format_component(format) == sv_shader::Comp::Float,
    }
}

#[test]
fn indexed_scene_formats_are_distinct_from_each_other_and_float_views() {
    for (offset, selected) in [(0xc40, vk::Format::R32_UINT), (0xf40, vk::Format::R8_UINT),
        (0x9e0, vk::Format::R32_UINT), (0xd60, vk::Format::R8_UINT),
        (0x1120, vk::Format::R8_UNORM)] {
        for format in [vk::Format::R32_UINT, vk::Format::R8_UINT, vk::Format::R8_UNORM, vk::Format::UNDEFINED] {
            assert_eq!(scene_format(offset, format), format == selected);
        }
    }
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
    value: &Bound,
) -> Result<Option<Selection>> {
    let (wrapper, backing, record) =
        match source(m, key, value, |hash| engine_semantic_id(image, 0, hash))? {
            None => return Ok(None),
            Some(Source::Empty) => return Ok(Some(Selection::Empty)),
            Some(Source::View(wrapper, backing, record)) => (wrapper, backing, record),
        };
    let binding = match sampled_wrapper(image, backing, wrapper, record)? {
        Some(binding) => binding,
        None => water_placement::placed_binding(image, backing, record, ViewRole::Sampled, 80)?,
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format, usage, extent, range, dimensions, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && scene_format(u32::from(key.dword) * 8, *format)
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width > 0 && extent.height > 0 && extent.depth == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 {key:?} scene record {record:#x} expected sampled 2D color, got {binding:?}"
    );
    Ok(Some(Selection::Image(binding)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use std::num::NonZeroUsize;

    #[test]
    fn city100_offsets_require_both_selectors_and_the_same_record() -> Result<()> {
        for (byte, slot, hash, word, cell) in [
            (0xda0, 192, 0x410a2fc7, 0xc0369dc, 0xbf1a518),
            (0x1020, 193, 0x38dc0f51, 0xc0369e0, 0xbf1a528),
            (0x9a0, 194, 0xf10e2d76, 0xc0369e4, 0xbf1a538),
            (0xe00, 198, 0xfb389415, 0xc0369e2, 0xbf1a530),
            (0x1120, 428, 0xbb02fef2, 0xc036aae, 0xc042d10),
        ] {
            let key = SlotKey {
                stage: 0,
                table: Table::B,
                slot,
                dword: byte / 8,
            };
            let id = (slot << 2) | 1;
            let mut m = FakeMemory::default();
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u64(m.g(cell), 0x1000)?;
            m.put_u64(0x1008, 0x2000)?;
            m.put_u64(0x2028, 0x3000)?;
            let semantic = |h: u32| {
                assert_eq!(h, hash);
                id
            };
            let record = |p| Bound::Record(NonZeroUsize::new(p).unwrap());
            for value in [Bound::Null, record(0x3000)] {
                assert_eq!(
                    source(&m, key, &value, semantic)?,
                    Some(Source::View(0x1000, 0x2000, 0x3000))
                );
            }
            assert!(source(&m, key, &record(0x3008), semantic)?.is_none());
            assert!(source(&m, key, &Bound::Null, |_| id + 4)?.is_none());
            m.write(m.g(word), &(id + 4).to_le_bytes())?;
            assert!(source(&m, key, &Bound::Null, semantic)?.is_none());
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u64(0x2028, 0)?;
            assert!(source(&m, key, &Bound::Null, semantic)?.is_none());
            assert!(source(&m, key, &record(0x3000), semantic)?.is_none());
            m.put_u64(0x1008, 0)?;
            assert_eq!(
                source(&m, key, &Bound::Null, semantic)?,
                (slot != 428).then_some(Source::Empty)
            );
            assert!(source(&m, key, &record(0x3000), semantic)?.is_none());
            let pending = Bound::PendingCpu {
                ptr: 0x3000,
                len: 8,
            };
            assert!(source(&m, key, &pending, |_| unreachable!())?.is_none());
            assert!(source(&m, key, &Bound::Null, |_| id + 4)?.is_none());
            m.write(m.g(word), &(id + 4).to_le_bytes())?;
            assert!(source(&m, key, &Bound::Null, semantic)?.is_none());
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u64(m.g(cell), 0)?;
            assert!(source(&m, key, &Bound::Null, semantic)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn city110_water_requires_the_published_record_in_the_selected_bank() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0b9a_ae58), 1)?;
        for (byte, slot, hash, word, flag, cell) in [
            (0xc40, 493, 0xe6e8_2359, 0x0b9a_aa52, 0, 0x0b9a_acd8),
            (0xf40, 494, 0xf6ea_1860, 0x0b9a_aa56, 0x100, 0x0b9a_acb8),
            (0xf40, 494, 0xf6ea_1860, 0x0b9a_aa56, 0, 0x0b9a_ac10),
        ] {
            let key = SlotKey { stage: 0, table: Table::B, slot, dword: byte / 8 };
            let id = (slot << 2) | 1;
            let semantic = |h: u32| {
                assert_eq!(h, hash);
                id
            };
            let wrapper = 0x1000 + (cell as usize & 0xff) * 0x100;
            let backing = wrapper + 0x40;
            let record = backing + 0x60;
            let published = Bound::record(record);
            m.put_u32(m.g(0x0b9a_aea4), flag)?;
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u64(m.g(cell), wrapper as u64)?;
            m.put_u64(wrapper + 8, backing as u64)?;
            m.put_u64(backing + 0x28, record as u64)?;
            assert_eq!(
                source(&m, key, &published, semantic)?,
                Some(Source::View(wrapper, backing, record))
            );
            assert!(source(&m, key, &Bound::Null, |_| unreachable!())?.is_none());
            assert!(source(&m, key, &Bound::record(record + 8), semantic)?.is_none());
            assert!(source(&m, key, &published, |_| id + 4)?.is_none());
            m.write(m.g(word), &(id + 4).to_le_bytes())?;
            assert!(source(&m, key, &published, semantic)?.is_none());
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u64(wrapper + 8, 0)?;
            assert!(source(&m, key, &published, semantic)?.is_none());
            assert!(source(&m, key, &Bound::Null, |_| unreachable!())?.is_none());
        }
        Ok(())
    }

    #[test]
    fn optional_water_views_bind_empty_only_for_verified_disabled_nulls() -> Result<()> {
        for (byte, slot, hash, word, cell) in [
            (0x9e0, 495, 0x3dc9_802e, 0x0b9a_aa76, 0x0b9a_acf0),
            (0xd60, 496, 0xdf57_c74c, 0x0b9a_aa78, 0x0b9a_aca0),
        ] {
            let key = SlotKey { stage: 0, table: Table::B, slot, dword: byte / 8 };
            let id = (slot << 2) | 1;
            let semantic = |h: u32| {
                assert_eq!(h, hash);
                id
            };
            let mut m = FakeMemory::default();
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u64(m.g(cell), 0x1000)?;
            m.put_u64(0x1008, 0x2000)?;
            m.put_u64(0x2028, 0x2060)?;
            for (enabled, mask, active) in [
                (0, 1, false), (2, 1, false), (1, 0, false), (1, 2, false),
                (1, 1, true), (1, 3, true),
            ] {
                m.put_u8(m.g(0x0c16_711a), enabled)?;
                m.put_u8(m.g(0x0be7_780c), mask)?;
                assert_eq!(
                    source(&m, key, &Bound::Null, semantic)?,
                    Some(if active { Source::View(0x1000, 0x2000, 0x2060) } else { Source::Empty })
                );
                assert_eq!(
                    source(&m, key, &Bound::record(0x2060), semantic)?,
                    Some(Source::View(0x1000, 0x2000, 0x2060))
                );
                assert!(source(&m, key, &Bound::record(0x2068), semantic)?.is_none());
                assert!(source(&m, key, &Bound::Null, |_| id + 4)?.is_none());
                m.write(m.g(word), &(id + 4).to_le_bytes())?;
                assert!(source(&m, key, &Bound::Null, semantic)?.is_none());
                m.write(m.g(word), &id.to_le_bytes())?;
            }
            m.put_u64(0x1008, 0)?;
            assert!(source(&m, key, &Bound::Null, semantic)?.is_none());
            assert!(source(&m, key, &Bound::record(0x2060), semantic)?.is_none());
            m.put_u8(m.g(0x0c16_711a), 0)?;
            assert_eq!(source(&m, key, &Bound::Null, semantic)?, Some(Source::Empty));
            assert!(source(&m, key, &Bound::record(0x2060), semantic)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn unrelated_inputs_do_not_consult_the_semantic_table() -> Result<()> {
        let m = FakeMemory::default();
        let key = SlotKey {
            stage: 0,
            table: Table::B,
            slot: 428,
            dword: 0x1120 / 8,
        };
        for other in [
            SlotKey { stage: 1, ..key },
            SlotKey {
                table: Table::A,
                ..key
            },
            SlotKey {
                dword: key.dword + 1,
                ..key
            },
        ] {
            assert!(source(&m, other, &Bound::Null, |_| unreachable!())?.is_none());
        }
        let pending = Bound::PendingCpu {
            ptr: 0x3000,
            len: 8,
        };
        assert!(source(&m, key, &pending, |_| unreachable!())?.is_none());
        Ok(())
    }
}
