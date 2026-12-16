//! MV-14 fragment water samples published by 009327F0. Only select the
//! default when the result is independent of the caller's phase in EDI.
use crate::{
    native_geometry::{depth_lists::fixed_sampled_as, title_mem::TitleMemory},
    startup_native_pass_slots::engine_semantic_id,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
    startup_sv_pixel_binding::binder::format_component,
};
use anyhow::{Context, Result, ensure};
use ash::vk;

const FLAGS: u32 = 0x0BF5_F4DC;
const MASK: u32 = 0x0BF5_F4DE;
const DEFAULT: u32 = 0x0E76_9EF0;
const PARITY: u32 = 0x0E6B_6FEC;
const COUNTS: u32 = 0x71E7_A83B;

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
) -> Result<Option<(usize, usize)>> {
    if key.stage != 0 || key.table != Table::B {
        return Ok(None);
    }
    let (hash, word) = match u32::from(key.dword) * 8 {
        0x11a0 => (0xC1D1_03A8, 0x0BF6_95F0),
        0x780 => (COUNTS, 0x0BF6_95F2),
        0xb80 => (0x9C1B_87D4, 0x0BF6_95F6),
        _ => return Ok(None),
    };
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(hash)) || !selects(m.u16_at(m.global(word))?) {
        return Ok(None);
    }
    // (EDI ^ 1) & [BF5F4DE] & [BF5F4DC]. Shared bits alone cannot
    // establish the active wrapper, even when both flags are nonzero.
    let shared = m.u8_at(m.global(MASK))? & m.u8_at(m.global(FLAGS))?;
    ensure!(
        shared == 0 || (hash == COUNTS && empty(m)?),
        "MV-14 water {hash:08X} B{} active wrapper unresolved at 009327F0 (phase dependent)",
        key.slot
    );
    let backing = m.global_ptr(DEFAULT)?;
    ensure!(backing != 0, "missing water default texture E769EF0");
    let address = backing
        .checked_add(0x28)
        .context("water default record overflow")?;
    let record = m.u64_at(address)? as usize;
    ensure!(
        record != 0,
        "missing water default sampled record for {key:?}"
    );
    Ok(Some((backing, record)))
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
) -> Result<Option<NativeBinding>> {
    let Some((backing, record)) = source(m, key, |hash| engine_semantic_id(image, 0, hash))? else {
        return Ok(None);
    };
    let binding = fixed_sampled_as(m, image, backing, record, vk::ImageViewType::TYPE_2D)?;
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format, usage, extent, range, dimensions, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && *format != vk::Format::UNDEFINED && format_component(*format) == sv_shader::Comp::Float
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width > 0 && extent.height > 0 && extent.depth == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 water {key:?} invalid default sampled 2D color record {record:#x}"
    );
    // Return the owner's original lease with the selected view.
    Ok(Some(binding))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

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
            assert_eq!(source(&m, key, semantic)?, Some((0x1000, 0x2000)));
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
            m.put_u32(m.g(PARITY), 1)?;
            m.put_u32(m.g(0x0BF6_3C7C), 1)?;
            m.put_u32(m.g(0x0BF6_3C84), 0)?;
            assert!(
                source(&m, key, semantic)
                    .unwrap_err()
                    .to_string()
                    .contains("active wrapper")
            );
            m.write(m.g(word), &(id + 4).to_le_bytes())?;
            assert_eq!(source(&m, key, semantic)?, None);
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
        m.put_u8(m.g(MASK), 2)?;
        m.put_u32(m.g(PARITY), (-1i32) as u32)?;
        m.put_u32(m.g(0x0BF6_3C74), u32::MAX)?;
        m.put_u32(m.g(0x0BF6_3C7C), 1)?;
        assert_eq!(source(&m, key, |_| id)?, Some((0x1000, 0x2000)));
        m.put_u64(0x1028, 0)?;
        assert!(source(&m, key, |_| id).is_err());
        m.put_u64(m.g(DEFAULT), u64::MAX)?;
        assert!(source(&m, key, |_| id).is_err());
        Ok(())
    }
}
