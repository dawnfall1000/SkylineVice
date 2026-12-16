//! MV-14 table 1 fragment sample 41037446. 0252BFE3 publishes table entry 26.
//! 036B5FB9..036B6034 selects the source used by 036BF732 and 036BF866.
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

const HASH: u32 = 0x4103_7446;
const WORD: u32 = 0x0B9A_AA74;
const DEFAULT: u32 = 0x0E76_9EE8;
const ROOT: u32 = 0x0BED_1BF8;
const INDEX: u32 = 0x0BED_1C32;
const AUX: u32 = 0x0C16_7830;
const PARITY: u32 = 0x0E6B_6FEC;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    wrapper: Option<usize>,
    backing: usize,
    record: usize,
}

fn address(base: usize, offset: isize, width: usize) -> Result<usize> {
    ensure!(base != 0, "41037446 null base at offset {offset:#x}");
    let at = base
        .checked_add_signed(offset)
        .context("41037446 address overflow")?;
    ensure!(
        at != 0 && at.checked_add(width - 1).is_some(),
        "41037446 invalid field address"
    );
    Ok(at)
}

fn field(m: &dyn TitleMemory, base: usize, offset: isize) -> Result<usize> {
    Ok(m.u64_at(address(base, offset, 8)?)? as usize)
}

// None selects the direct texture. A broken pointer on the selected
// branch must propagate to the caller, including a missing active wrapper.
fn active_wrapper(m: &dyn TitleMemory) -> Result<Option<usize>> {
    let root = m.global_ptr(ROOT)?;
    if root == 0 {
        return Ok(None);
    }
    let table = field(m, root, 8)?;
    ensure!(table != 0, "41037446 missing BED1BF8+8 table");
    let index = isize::from(m.u8_at(m.global(INDEX))?);
    if field(m, table, index * 8)? == 0 {
        return Ok(None);
    }
    let flags = m.u32_at(address(root, 0xac, 4)?)? | m.u32_at(address(root, 0x9c, 4)?)?;
    if flags == 0 {
        let child = field(m, root, 0xd8)?;
        if child == 0 || m.u32_at(address(child, 0x114, 4)?)? == 0 {
            return Ok(None);
        }
    }
    if field(m, table, 0)? == 0 {
        return Ok(None);
    }
    let aux = m.global_ptr(AUX)?;
    ensure!(aux != 0, "41037446 missing C167830 auxiliary owner");
    if field(m, aux, 0x340)? == 0 || m.u8_at(address(aux, 0xc, 1)?)? & 1 == 0 {
        return Ok(None);
    }
    let parity = m.u32_at(m.global(PARITY))? as i32;
    let offset = isize::try_from(0x350 + i64::from(parity) * 8)?;
    let wrapper = field(m, aux, offset)?;
    ensure!(
        wrapper != 0,
        "41037446 missing auxiliary wrapper for index {parity}"
    );
    Ok(Some(wrapper))
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 1 || key.table != Table::B || u32::from(key.dword) * 8 != 0xa0 {
        return Ok(None);
    }
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(HASH)) || !selects(m.u16_at(m.global(WORD))?) {
        return Ok(None);
    }
    let wrapper = active_wrapper(m)?;
    let backing = match wrapper {
        Some(ptr) => field(m, ptr, 8)?,
        None => m.global_ptr(DEFAULT)?,
    };
    ensure!(
        backing != 0,
        "41037446 missing backing for wrapper {wrapper:x?}"
    );
    let record = field(m, backing, 0x28)?;
    ensure!(
        record != 0,
        "41037446 missing sampled record on {backing:#x}"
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
        "MV-14 41037446 {key:?} record {record:#x} expected sampled float 2D, got {binding:?}"
    );
    Ok(Some(binding))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const KEY: SlotKey = SlotKey {
        stage: 1,
        table: Table::B,
        slot: 889,
        dword: 0xa0 / 8,
    };
    const ID: u16 = (889 << 2) | 1;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(WORD), &ID.to_le_bytes())?;
        m.put_u64(m.g(DEFAULT), 0x10000)?;
        m.put_u64(0x10028, 0x10060)?;
        m.put_u64(m.g(ROOT), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u8(m.g(INDEX), 2)?;
        m.put_u64(0x30010, 1)?;
        m.put_u32(0x200ac, 0x80000000)?;
        m.put_u32(0x2009c, 0)?;
        m.put_u64(0x30000, 1)?;
        m.put_u64(m.g(AUX), 0x40000)?;
        m.put_u64(0x40340, 1)?;
        m.put_u8(0x4000c, 3)?;
        m.put_u32(m.g(PARITY), (-1i32) as u32)?;
        m.put_u64(0x40348, 0x50000)?;
        m.put_u64(0x50008, 0x60000)?;
        m.put_u64(0x60028, 0x60060)?;
        Ok(m)
    }

    fn check(m: &FakeMemory, active: bool) -> Result<()> {
        let backing = if active { 0x60000 } else { 0x10000 };
        assert_eq!(
            source(m, KEY, |hash| {
                assert_eq!(hash, 0x4103_7446);
                ID
            })?,
            Some(Source {
                wrapper: active.then_some(0x50000),
                backing,
                record: backing + 0x60
            })
        );
        Ok(())
    }

    #[test]
    fn override_uses_signed_index_and_either_flags_or_child() -> Result<()> {
        let mut m = fixture()?;
        check(&m, true)?;
        m.put_u32(0x200ac, 0)?;
        m.put_u32(0x2009c, 2)?;
        check(&m, true)?;
        m.put_u32(0x2009c, 0)?;
        m.put_u64(0x200d8, 0)?;
        check(&m, false)?;
        m.put_u64(0x200d8, 0x70000)?;
        m.put_u32(0x70114, 0)?;
        check(&m, false)?;
        m.put_u32(0x70114, 1)?;
        check(&m, true)?;
        Ok(())
    }

    #[test]
    fn false_gates_short_circuit_before_invalid_later_pointers() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x40348, 0)?;
        m.put_u8(0x4000c, 2)?;
        check(&m, false)?;
        m.put_u8(0x4000c, 1)?;
        m.put_u64(0x40340, 0)?;
        check(&m, false)?;
        m.put_u64(m.g(AUX), 0)?;
        m.put_u64(0x30000, 0)?;
        check(&m, false)?;
        m.put_u64(0x30000, 1)?;
        m.put_u64(0x30010, 0)?;
        check(&m, false)?;
        m.put_u64(0x20008, 0)?;
        m.put_u64(m.g(ROOT), 0)?;
        check(&m, false)?;
        m.put_u64(0x10028, 0)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        Ok(())
    }

    #[test]
    fn broken_selected_links_and_overflow_never_substitute_the_default() -> Result<()> {
        for at in [0x20008, fixture()?.g(AUX), 0x40348, 0x50008, 0x60028] {
            let mut m = fixture()?;
            m.put_u64(at, 0)?;
            assert!(source(&m, KEY, |_| ID).is_err(), "null at {at:#x}");
        }
        let mut m = fixture()?;
        m.put_u32(m.g(PARITY), i32::MIN as u32)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        m.put_u64(m.g(ROOT), u64::MAX - 8)?;
        assert!(source(&m, KEY, |_| ID).is_err());
        Ok(())
    }

    #[test]
    fn checks_the_route_and_both_live_selectors() -> Result<()> {
        let mut m = fixture()?;
        for key in [
            SlotKey { stage: 0, ..KEY },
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
