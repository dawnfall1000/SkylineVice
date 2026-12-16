//! MV-14 fragment water samples published by 009327F0.
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
    startup_sv_pixel_binding::binder::format_component,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_keyedtarget::sampled_wrapper;

const PHASE: u32 = 0x0BF0_4DF8;
const FLAGS: u32 = 0x0BF5_F4DC;
const MASK: u32 = 0x0BF5_F4DE;
const DEFAULT: u32 = 0x0E76_9EF0;
const PARITY: u32 = 0x0E6B_6FEC;
const COUNTS: u32 = 0x71E7_A83B;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    active: Option<(usize, vk::Format, vk::ImageAspectFlags)>,
    backing: usize,
    record: usize,
}

fn pointer(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base.checked_add(offset).context("water field overflow")?;
    address.checked_add(7).context("water pointer overflow")?;
    Ok(m.u64_at(address)? as usize)
}

fn enabled(m: &dyn TitleMemory, hash: u32) -> Result<bool> {
    // 0093280D: EDI is a boolean, so (EDI ^ 1) can only retain bit zero.
    if m.u8_at(m.global(MASK))? & m.u8_at(m.global(FLAGS))? & 1 == 0
        || (hash == COUNTS && empty(m)?)
    {
        return Ok(false);
    }
    // 0648E8A4/D4 pass [BF04DF8] to 00931B10. 00932112..1C compares
    // that object's +8 dword with 43 to produce EDI.
    let phase = m.global_ptr(PHASE)?;
    ensure!(phase != 0, "missing MainView water phase");
    let address = phase.checked_add(8).context("water phase address overflow")?;
    address.checked_add(3).context("water phase field overflow")?;
    Ok(m.u32_at(address)? != 43)
}

// 009328A3..BE tests the dword sum, including wraparound.
fn empty(m: &dyn TitleMemory) -> Result<bool> {
    let index = m.u32_at(m.global(PARITY))? as i32;
    let offset = isize::try_from(i64::from(index) * 4)?;
    let count = |va| {
        m.u32_at(
            m.global(va)
                .checked_add_signed(offset)
                .context("water count address overflow")?,
        )
    };
    Ok(count(0x0BF6_3C78)?.wrapping_add(count(0x0BF6_3C80)?) == 0)
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 0 || key.table != Table::B {
        return Ok(None);
    }
    use vk::{Format as F, ImageAspectFlags as A};
    let (hash, word, cell, format, aspect) = match u32::from(key.dword) * 8 {
        // 0386D77C, 0386D803 and 0386D905, respectively.
        0x11a0 => (0xC1D1_03A8, 0x0BF6_95F0, 0x0BF6_3DB8, F::D32_SFLOAT, A::DEPTH),
        0x780 => (COUNTS, 0x0BF6_95F2, 0x0BF6_3DC0, F::D16_UNORM, A::DEPTH),
        0xb80 => (0x9C1B_87D4, 0x0BF6_95F6, 0x0BF6_3DD0, F::R8_UNORM, A::COLOR),
        _ => return Ok(None),
    };
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(hash)) || !selects(m.u16_at(m.global(word))?) {
        return Ok(None);
    }
    let (active, backing) = if enabled(m, hash)? {
        let wrapper = m.global_ptr(cell)?;
        ensure!(wrapper != 0, "MV-14 water {hash:08X} missing active wrapper [{cell:08X}]");
        (Some((wrapper, format, aspect)), pointer(m, wrapper, 8)?)
    } else {
        (None, m.global_ptr(DEFAULT)?)
    };
    ensure!(backing != 0, "MV-14 water {key:?} missing backing for {active:?}");
    let record = pointer(m, backing, 0x28)?;
    ensure!(record != 0, "missing water sampled record for {key:?} backing {backing:#x}");
    Ok(Some(Source { active, backing, record }))
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
) -> Result<Option<NativeBinding>> {
    let Some(Source { active, backing, record }) = source(m, key, |hash| engine_semantic_id(image, 0, hash))? else {
        return Ok(None);
    };
    let binding = if let Some((wrapper, _, _)) = active {
        sampled_wrapper(image, backing, wrapper, record)?.with_context(|| {
            format!("MV-14 water {key:?} missing sampled owner for {wrapper:#x} record {record:#x}")
        })?
    } else {
        fixed_sampled_as(m, image, backing, record, vk::ImageViewType::TYPE_2D)?
    };
    let matches_view = |format, aspect| match active {
        Some((_, expected, mask)) => format == expected && aspect == mask,
        None => aspect == vk::ImageAspectFlags::COLOR && format != vk::Format::UNDEFINED
            && format_component(format) == sv_shader::Comp::Float,
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format, usage, extent, range, dimensions, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && matches_view(*format, range.aspect_mask)
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width > 0 && extent.height > 0 && extent.depth == 1
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 water {key:?} invalid sampled 2D record {record:#x} expected {active:?}, got {binding:?}"
    );
    // Return the owner's original lease with the selected view.
    Ok(Some(binding))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const DIRECT: Option<Source> = Some(Source { active: None, backing: 0x1000, record: 0x2000 });

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(FLAGS), 2)?;
        m.put_u8(m.g(MASK), 1)?;
        m.put_u64(m.g(DEFAULT), 0x1000)?;
        m.put_u64(0x1028, 0x2000)?;
        Ok(m)
    }

    #[test]
    fn disjoint_bits_select_default_only_for_both_matching_publications() -> Result<()> {
        for (byte, slot, hash, word) in [
            (0x11a0, 202, 0xC1D1_03A8, 0x0BF6_95F0),
            (0x780, 203, 0x71E7_A83B, 0x0BF6_95F2),
            (0xb80, 469, 0x9C1B_87D4, 0x0BF6_95F6),
        ] {
            let key = SlotKey {
                stage: 0,
                table: Table::B,
                slot,
                dword: byte / 8,
            };
            let mut m = fixture()?;
            let id = (slot << 2) | 1;
            m.write(m.g(word), &id.to_le_bytes())?;
            let semantic = |h| {
                assert_eq!(h, hash);
                id
            };
            assert_eq!(source(&m, key, semantic)?, DIRECT);
            assert_eq!(source(&m, key, |_| id + 4)?, None);
            for other in [
                SlotKey { stage: 1, ..key },
                SlotKey {
                    table: Table::A,
                    ..key
                },
                SlotKey { dword: 0, ..key },
            ] {
                assert_eq!(source(&m, other, |_| panic!("unrelated key"))?, None);
            }
            m.put_u8(m.g(MASK), 2)?;
            // Matching high bits alone must not read the absent phase.
            assert_eq!(source(&m, key, semantic)?, DIRECT);
            m.write(m.g(word), &(id + 4).to_le_bytes())?;
            assert_eq!(source(&m, key, semantic)?, None);
        }
        Ok(())
    }

    #[test]
    fn phase_43_disables_all_three_wrappers_other_phases_require_the_selected_chain() -> Result<()> {
        use vk::{Format as F, ImageAspectFlags as A};
        for (byte, slot, word, cell, format, aspect) in [
            (0x11a0, 202, 0x0BF6_95F0, 0x0BF6_3DB8, F::D32_SFLOAT, A::DEPTH),
            (0x780, 203, 0x0BF6_95F2, 0x0BF6_3DC0, F::D16_UNORM, A::DEPTH),
            (0xb80, 469, 0x0BF6_95F6, 0x0BF6_3DD0, F::R8_UNORM, A::COLOR),
        ] {
            let key = SlotKey { stage: 0, table: Table::B, slot, dword: byte / 8 };
            let mut m = fixture()?;
            let id = (slot << 2) | 1;
            m.write(m.g(word), &id.to_le_bytes())?;
            m.put_u8(m.g(FLAGS), 0x83)?;
            m.put_u8(m.g(MASK), 0x81)?;
            m.put_u32(m.g(PARITY), 1)?;
            m.put_u32(m.g(0x0BF6_3C7C), 1)?;
            m.put_u32(m.g(0x0BF6_3C84), 0)?;
            m.put_u64(m.g(PHASE), 0)?;
            assert!(source(&m, key, |_| id).is_err());
            m.put_u64(m.g(PHASE), 0x3000)?;
            m.put_u32(0x3008, 43)?;
            m.put_u32(0x300c, 7)?;
            assert_eq!(source(&m, key, |_| id)?, DIRECT);
            m.put_u32(0x3008, 0x12b)?;
            m.put_u64(m.g(cell), 0)?;
            assert!(source(&m, key, |_| id).is_err());
            m.put_u64(m.g(cell), 0x4000)?;
            m.put_u64(0x4008, 0)?;
            assert!(source(&m, key, |_| id).is_err());
            m.put_u64(0x4008, 0x5000)?;
            m.put_u64(0x5028, 0)?;
            assert!(source(&m, key, |_| id).is_err());
            m.put_u64(0x5028, 0x6000)?;
            assert_eq!(source(&m, key, |_| id)?, Some(Source {
                active: Some((0x4000, format, aspect)),
                backing: 0x5000,
                record: 0x6000,
            }));
        }
        Ok(())
    }

    #[test]
    fn signed_index_and_wrapping_sum_force_only_the_counted_default() -> Result<()> {
        let mut m = fixture()?;
        let key = SlotKey {
            stage: 0,
            table: Table::B,
            slot: 203,
            dword: 0x780 / 8,
        };
        let id = key.slot << 2;
        m.write(m.g(0x0BF6_95F2), &id.to_le_bytes())?;
        m.put_u8(m.g(FLAGS), 1)?;
        m.put_u32(m.g(PARITY), (-1i32) as u32)?;
        m.put_u32(m.g(0x0BF6_3C74), u32::MAX)?;
        m.put_u32(m.g(0x0BF6_3C7C), 1)?;
        assert_eq!(source(&m, key, |_| id)?, DIRECT);
        m.put_u64(0x1028, 0)?;
        assert!(source(&m, key, |_| id).is_err());
        m.put_u64(m.g(DEFAULT), u64::MAX)?;
        assert!(source(&m, key, |_| id).is_err());
        Ok(())
    }
}
