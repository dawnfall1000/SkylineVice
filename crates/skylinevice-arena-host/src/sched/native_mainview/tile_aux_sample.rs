//! MV-14 table 1 fragment samples. 0252BFE3 publishes entries 26 and 39.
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
const INDEXED_HASH: u32 = 0xA11A_E320;
const INDEXED_WORD: u32 = 0x0B9A_AA8E;
const INDEXED_DEFAULT: u32 = 0x0E76_9EF0;
const BANK_GATE: u32 = 0x0B3F_0020;
const BANK_INDEX: u32 = 0x0B3E_FE5C;
const BANK: u32 = 0x0B3F_0030;

#[derive(Debug, PartialEq, Eq)]
struct Source {
    wrapper: Option<usize>,
    backing: usize,
    record: usize,
}

fn address(base: usize, offset: isize, width: usize) -> Result<usize> {
    ensure!(base != 0, "MV-14 auxiliary null base at offset {offset:#x}");
    let at = base
        .checked_add_signed(offset)
        .context("MV-14 auxiliary address overflow")?;
    ensure!(
        at != 0 && at.checked_add(width - 1).is_some(),
        "MV-14 auxiliary invalid field address"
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

// 09E1B16C entry 39. 036B6069..036B60E9 uses the direct default only
// for a disabled bank or a null child of a valid indexed wrapper.
fn indexed_source(m: &dyn TitleMemory) -> Result<(Option<usize>, usize)> {
    if m.global_ptr(BANK_GATE)? != 0 {
        let index = m.u32_at(m.global(BANK_INDEX))?;
        let offset = isize::try_from(u64::from(index) * 8)?;
        let wrapper = field(m, m.global(BANK), offset)?;
        ensure!(wrapper != 0, "A11AE320 missing wrapper at index {index}");
        let child = field(m, wrapper, 8)?;
        if child != 0 {
            return Ok((Some(wrapper), child));
        }
    }
    Ok((None, m.global_ptr(INDEXED_DEFAULT)?))
}

// 06300961 calls 01BC6540 with zero key and format 39. 063009F7 stores
// the immediate R16_UINT texture's wrapper in the indexed bank.
pub(super) fn indexed_uint(m: &dyn TitleMemory) -> Result<bool> {
    Ok(indexed_source(m)?.0.is_some())
}

fn indexed_format(child: bool, format: vk::Format, aspect: vk::ImageAspectFlags) -> bool {
    aspect == vk::ImageAspectFlags::COLOR
        && if child {
            format == vk::Format::R16_UINT
        } else {
            view_comp(format, aspect) == Some(sv_shader::Comp::Float)
        }
}

fn source(
    m: &dyn TitleMemory,
    key: SlotKey,
    semantic: impl FnOnce(u32) -> u16,
) -> Result<Option<Source>> {
    if key.stage != 1 || key.table != Table::B {
        return Ok(None);
    }
    let (hash, word) = match u32::from(key.dword) * 8 {
        0xa0 => (HASH, WORD),
        0xe0 => (INDEXED_HASH, INDEXED_WORD),
        _ => return Ok(None),
    };
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(hash)) || !selects(m.u16_at(m.global(word))?) {
        return Ok(None);
    }
    let (wrapper, backing) = if hash == INDEXED_HASH {
        indexed_source(m)?
    } else {
        match active_wrapper(m)? {
            Some(ptr) => (Some(ptr), field(m, ptr, 8)?),
            None => (None, m.global_ptr(DEFAULT)?),
        }
    };
    ensure!(
        backing != 0,
        "{hash:08X} missing backing for wrapper {wrapper:x?}"
    );
    let record = field(m, backing, 0x28)?;
    ensure!(
        record != 0,
        "{hash:08X} missing sampled record on {backing:#x}"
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
    let indexed = u32::from(key.dword) * 8 == 0xe0;
    let binding = if let Some(wrapper) = wrapper.filter(|_| !indexed) {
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
            && (if indexed {
                indexed_format(wrapper.is_some(), *format, range.aspect_mask)
            } else {
                (range.aspect_mask == vk::ImageAspectFlags::COLOR
                    || (wrapper.is_some() && range.aspect_mask == vk::ImageAspectFlags::DEPTH))
                    && view_comp(*format, range.aspect_mask) == Some(sv_shader::Comp::Float)
            })
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 auxiliary {key:?} record {record:#x} invalid sampled 2D for wrapper {wrapper:x?}: {binding:?}"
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
    const INDEXED: SlotKey = SlotKey {
        slot: 780,
        dword: 0xe0 / 8,
        ..KEY
    };
    const INDEXED_ID: u16 = (780 << 2) | 1;

    #[test]
    fn indexed_child_requires_r16_uint_and_black_requires_float_color() {
        let color = vk::ImageAspectFlags::COLOR;
        let depth = vk::ImageAspectFlags::DEPTH;
        assert!(indexed_format(true, vk::Format::R16_UINT, color));
        assert!(!indexed_format(true, vk::Format::R32_UINT, color));
        assert!(!indexed_format(true, vk::Format::R16_UINT, depth));
        assert!(!indexed_format(true, vk::Format::R8G8B8A8_UNORM, color));
        assert!(indexed_format(false, vk::Format::R8G8B8A8_UNORM, color));
        assert!(!indexed_format(false, vk::Format::R16_UINT, color));
        assert!(!indexed_format(false, vk::Format::D32_SFLOAT, depth));
    }

    #[test]
    fn indexed_entry_requires_both_selectors_and_uses_unsigned_wrapper_index() -> Result<()> {
        let mut m = FakeMemory::default();
        let semantic = |hash| {
            assert_eq!(hash, 0xA11A_E320);
            INDEXED_ID
        };
        m.write(m.g(INDEXED_WORD), &(INDEXED_ID + 4).to_le_bytes())?;
        assert_eq!(source(&m, INDEXED, semantic)?, None);
        m.write(m.g(INDEXED_WORD), &INDEXED_ID.to_le_bytes())?;
        assert_eq!(source(&m, INDEXED, |_| ID)?, None);
        m.put_u64(m.g(BANK_GATE), 1)?;
        m.put_u32(m.g(BANK_INDEX), 0x8000_0001)?;
        m.put_u64(m.g(BANK) + 0x4_0000_0008, 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0x30060)?;
        assert!(indexed_uint(&m)?);
        assert_eq!(
            source(&m, INDEXED, semantic)?,
            Some(Source {
                wrapper: Some(0x20000),
                backing: 0x30000,
                record: 0x30060,
            })
        );
        Ok(())
    }

    #[test]
    fn indexed_default_only_for_disabled_bank_or_null_child() -> Result<()> {
        let mut m = FakeMemory::default();
        let selected = |m: &FakeMemory| source(m, INDEXED, |_| INDEXED_ID);
        m.write(m.g(INDEXED_WORD), &INDEXED_ID.to_le_bytes())?;
        m.put_u64(m.g(INDEXED_DEFAULT), 0x10000)?;
        m.put_u64(0x10028, 0x10060)?;
        m.put_u64(m.g(BANK_GATE), 0)?;
        assert!(!indexed_uint(&m)?);
        let direct = Some(Source {
            wrapper: None,
            backing: 0x10000,
            record: 0x10060,
        });
        assert_eq!(selected(&m)?, direct);
        m.put_u64(m.g(BANK_GATE), 1)?;
        m.put_u32(m.g(BANK_INDEX), 2)?;
        let entry = m.g(BANK) + 16;
        m.put_u64(entry, 0)?;
        assert!(indexed_uint(&m).is_err());
        assert!(selected(&m).is_err());
        m.put_u64(entry, u64::MAX)?;
        assert!(selected(&m).is_err());
        m.put_u64(entry, 0x20000)?;
        m.put_u64(0x20008, 0)?;
        assert!(!indexed_uint(&m)?);
        assert_eq!(selected(&m)?, direct);
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0)?;
        assert!(selected(&m).is_err());
        m.put_u64(0x20008, 0)?;
        m.put_u64(0x10028, 0)?;
        assert!(selected(&m).is_err());
        Ok(())
    }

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
