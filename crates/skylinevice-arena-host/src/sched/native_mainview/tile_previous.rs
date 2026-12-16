//! MV-14 fragment USER2+0xCE0. 0092D11C selects 812844E6 and its
//! component type. Only a null previous wrapper reaches 0092E0A1.
//! FC3BDE55 at +0x360 instead tests its explicit record before the wrapper.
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

const HASH: u32 = 0x8128_44E6;
const WORD: u32 = 0x0B3F_04D0;
const ENABLE: u32 = 0x0B3E_FE0C;
const MODE: u32 = 0x0B3E_FEC0;
const INDEX: u32 = 0x0B3E_FE5C;
const WRAPPERS: u32 = 0x0B3E_FF10;
const RECORDS: u32 = 0x0B3E_FF30;
const SECONDARY_HASH: u32 = 0xFC3B_DE55;
const SECONDARY_WORD: u32 = 0x0B3F_049C; // 062FE85B
const SECONDARY_WRAPPERS: u32 = 0x0B3E_FF60;
const SECONDARY_RECORDS: u32 = 0x0B3E_FF80;
const PRIMARY: u32 = 0x0B3E_FEE8;
const DEFAULT: u32 = 0x0E76_9EF0;

pub(super) fn history_uint(m: &dyn TitleMemory) -> Result<bool> {
    Ok(m.u8_at(m.global(ENABLE))? == 1 && m.u8_at(m.global(MODE))? == 1)
}

fn previous_offset(m: &dyn TitleMemory, hash: u32) -> Result<usize> {
    let current = m.u32_at(m.global(INDEX))?;
    let previous = 1u32
        .checked_sub(current)
        .with_context(|| format!("{hash:08X} invalid bank {current}"))?;
    Ok(previous as usize * 8)
}

// 0092D2FA..0092D33C and 00937497. Only a nonnull selected record
// requests a uint view, irrespective of the primary history's component.
fn secondary_record(m: &dyn TitleMemory) -> Result<Option<(usize, usize)>> {
    if !history_uint(m)? {
        return Ok(None);
    }
    let offset = previous_offset(m, SECONDARY_HASH)?;
    let record = field(m, m.global(SECONDARY_RECORDS), offset)?;
    Ok((record != 0).then_some((offset, record)))
}

pub(super) fn secondary_uint(m: &dyn TitleMemory) -> Result<bool> {
    Ok(secondary_record(m)?.is_some())
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum View {
    Fixed,
    Explicit(usize),
    Primary(usize),
}

#[derive(Debug, PartialEq, Eq)]
struct Source {
    view: View,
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
    if key.stage != 0 || key.table != Table::B {
        return Ok(None);
    }
    let (hash, word) = match u32::from(key.dword) * 8 {
        0xce0 => (HASH, WORD),
        0x360 => (SECONDARY_HASH, SECONDARY_WORD),
        _ => return Ok(None),
    };
    let selects = |id: u16| id != 0 && id >> 2 == key.slot;
    if !selects(semantic(hash)) || !selects(m.u16_at(m.global(word))?) {
        return Ok(None);
    }
    let (view, backing, explicit) = if hash == SECONDARY_HASH {
        // 0092D1BF / 00937355 skip the bind entirely when bit zero is clear.
        if m.u8_at(m.global(ENABLE))? & 1 == 0 {
            return Ok(None);
        }
        if let Some((offset, record)) = secondary_record(m)? {
            // 06300328 creates R32_UINT, then 063003E4 creates the separate
            // sampled view via 01BCA490 on this wrapper's child.
            let wrapper = field(m, m.global(SECONDARY_WRAPPERS), offset)?;
            ensure!(wrapper != 0, "FC3BDE55 missing wrapper for record {record:#x}");
            (View::Explicit(wrapper), field(m, wrapper, 8)?, Some(record))
        } else {
            (View::Fixed, m.global_ptr(DEFAULT)?, None)
        }
    } else if history_uint(m)? {
        let offset = previous_offset(m, HASH)?;
        let wrapper = field(m, m.global(WRAPPERS), offset)?;
        if wrapper != 0 {
            // 063002AF calls 01BCA490 for the wrapper's child, format 2A.
            // This record can differ from the backing's primary at +28.
            let record = field(m, m.global(RECORDS), offset)?;
            (View::Explicit(wrapper), field(m, wrapper, 8)?, Some(record))
        } else {
            let primary = m.global_ptr(PRIMARY)?;
            ensure!(primary != 0, "812844E6 missing primary wrapper");
            (View::Primary(primary), field(m, primary, 8)?, None)
        }
    } else {
        (View::Fixed, m.global_ptr(DEFAULT)?, None)
    };
    ensure!(backing != 0, "{hash:08X} missing backing for {view:?}");
    let record = match explicit {
        Some(record) => record,
        None => field(m, backing, 0x28)?,
    };
    ensure!(
        record != 0,
        "{hash:08X} missing {view:?} record on {backing:#x}"
    );
    Ok(Some(Source {
        view,
        backing,
        record,
    }))
}

pub(super) fn explicit(image: usize, wrapper: usize, backing: usize, record: usize) -> Result<NativeBinding> {
    // 063002AF and 063003E4 create separate sampled views. Acquire with
    // the selected backing under the texture bank's generation lock.
    let sampled = sv_prim::startup_prim_texfamily::acquire_sampled_view(
        image, record, Some(backing),
    ).with_context(|| format!("previous wrapper {wrapper:#x} record {record:#x}"))?;
    let native = sampled.image();
    ensure!(
        sampled.view_type() == vk::ImageViewType::TYPE_2D
            && native.format == vk::Format::R32_UINT
            && native.mips == 1 && native.layers == 1,
        "incompatible previous history view for {wrapper:#x}"
    );
    Ok(NativeBinding::Image {
        owner: "texfamily",
        role: ImageRole::Sampled,
        image: native.image,
        view: sampled.view(),
        format: sampled.format(),
        extent: native.extent,
        usage: native.usage,
        range: sampled.range(),
        dimensions: (native.mips, native.layers),
        clear: None,
        lease: std::sync::Arc::new(sampled),
    })
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
) -> Result<Option<NativeBinding>> {
    let Some(Source {
        view: selected,
        backing,
        record,
    }) = source(m, key, |hash| engine_semantic_id(image, 0, hash))?
    else {
        return Ok(None);
    };
    let binding = match selected {
        View::Fixed => fixed_sampled_as(m, image, backing, record, vk::ImageViewType::TYPE_2D)?,
        View::Explicit(wrapper) => explicit(image, wrapper, backing, record)?,
        View::Primary(wrapper) => {
            sampled_tile_history(image, backing, record, true)?.with_context(|| {
                format!("812844E6 missing primary owner for {wrapper:#x} record {record:#x}")
            })?
        }
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, format, usage, extent, range, dimensions, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && extent.width > 0 && extent.height > 0 && extent.depth == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && (if selected == View::Fixed {
                view_comp(*format, range.aspect_mask) == Some(sv_shader::Comp::Float)
            } else {
                *format == vk::Format::R32_UINT
            })
            && range.layer_count == 1 && range.base_array_layer < dimensions.1
            && range.level_count > 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)),
        "MV-14 history {key:?} record {record:#x} invalid {selected:?} sampled 2D, got {binding:?}"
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
        slot: 423,
        dword: 0xce0 / 8,
    };
    const ID: u16 = (423 << 2) | 1;
    const SECONDARY: SlotKey = SlotKey { slot: 426, dword: 0x360 / 8, ..KEY };
    const SECONDARY_ID: u16 = (426 << 2) | 1;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(WORD), &ID.to_le_bytes())?;
        m.put_u8(m.g(ENABLE), 1)?;
        m.put_u8(m.g(MODE), 1)?;
        m.put_u32(m.g(INDEX), 1)?;
        m.put_u64(m.g(DEFAULT), 0x10000)?;
        m.put_u64(0x10028, 0x10060)?;
        m.put_u64(m.g(PRIMARY), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0x30060)?;
        for i in [0usize, 1] {
            let wrapper = 0x40000 + i * 0x1000;
            m.put_u64(m.g(WRAPPERS) + i * 8, wrapper as u64)?;
            m.put_u64(wrapper + 8, (wrapper + 0x100) as u64)?;
            m.put_u64(wrapper + 0x128, 0xdead)?;
            m.put_u64(m.g(RECORDS) + i * 8, (wrapper + 0x200) as u64)?;
        }
        Ok(m)
    }

    fn selected(m: &FakeMemory) -> Result<Source> {
        source(m, KEY, |h| {
            assert_eq!(h, 0x8128_44E6);
            ID
        })?
        .context("missing source")
    }

    fn secondary(m: &FakeMemory) -> Result<Option<Source>> {
        source(m, SECONDARY, |hash| {
            assert_eq!(hash, 0xFC3B_DE55);
            SECONDARY_ID
        })
    }

    #[test]
    fn secondary_uses_opposite_record_and_its_own_component() -> Result<()> {
        let mut m = fixture()?;
        m.write(m.g(SECONDARY_WORD), &SECONDARY_ID.to_le_bytes())?;
        for (current, wrapper) in [(0, 0x51000usize), (1, 0x50000)] {
            let offset = (1 - current) as usize * 8;
            m.put_u32(m.g(INDEX), current)?;
            m.put_u64(m.g(SECONDARY_WRAPPERS) + offset, wrapper as u64)?;
            m.put_u64(wrapper + 8, (wrapper + 0x100) as u64)?;
            m.put_u64(wrapper + 0x128, 0xdead)?;
            m.put_u64(m.g(SECONDARY_RECORDS) + offset, (wrapper + 0x200) as u64)?;
            assert!(secondary_uint(&m)?);
            assert_eq!(secondary(&m)?, Some(Source {
                view: View::Explicit(wrapper),
                backing: wrapper + 0x100,
                record: wrapper + 0x200,
            }));
        }
        m.put_u64(m.g(SECONDARY_RECORDS), 0)?;
        assert!(history_uint(&m)?);
        assert!(!secondary_uint(&m)?);
        assert_eq!(secondary(&m)?, Some(Source {
            view: View::Fixed,
            backing: 0x10000,
            record: 0x10060,
        }));
        m.put_u64(0x10028, 0)?;
        assert!(secondary(&m).is_err());
        Ok(())
    }

    #[test]
    fn secondary_skip_differs_from_fixed_fallback() -> Result<()> {
        let mut m = fixture()?;
        m.write(m.g(SECONDARY_WORD), &SECONDARY_ID.to_le_bytes())?;
        m.put_u32(m.g(INDEX), 2)?;
        assert!(secondary_uint(&m).is_err());
        assert!(secondary(&m).is_err());
        for (enable, mode) in [(0, 1), (2, 1), (3, 1), (1, 0), (1, 3)] {
            m.put_u8(m.g(ENABLE), enable)?;
            m.put_u8(m.g(MODE), mode)?;
            assert!(!secondary_uint(&m)?);
            let fixed = Source { view: View::Fixed, backing: 0x10000, record: 0x10060 };
            assert_eq!(secondary(&m)?, (enable & 1 != 0).then_some(fixed));
        }
        Ok(())
    }

    #[test]
    fn secondary_nonnull_record_requires_its_wrapper_and_child() -> Result<()> {
        let mut m = fixture()?;
        m.write(m.g(SECONDARY_WORD), &SECONDARY_ID.to_le_bytes())?;
        m.put_u64(m.g(SECONDARY_RECORDS), 0x50200)?;
        m.put_u64(m.g(SECONDARY_WRAPPERS), 0)?;
        assert!(secondary_uint(&m)?);
        assert!(secondary(&m).is_err());
        m.put_u64(m.g(SECONDARY_WRAPPERS), 0x50000)?;
        m.put_u64(0x50008, 0)?;
        assert!(secondary(&m).is_err());
        assert!(source(&m, SECONDARY, |_| ID)?.is_none());
        m.write(m.g(SECONDARY_WORD), &ID.to_le_bytes())?;
        assert!(secondary(&m)?.is_none());
        Ok(())
    }

    #[test]
    fn exact_enable_bytes_control_component_and_bank_lookup() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(INDEX), 2)?;
        for (enable, mode) in [(0, 1), (1, 0), (3, 1), (1, 3)] {
            m.put_u8(m.g(ENABLE), enable)?;
            m.put_u8(m.g(MODE), mode)?;
            assert!(!history_uint(&m)?);
            assert_eq!(
                selected(&m)?,
                Source {
                    view: View::Fixed,
                    backing: 0x10000,
                    record: 0x10060
                }
            );
        }
        m.put_u8(m.g(MODE), 1)?;
        assert!(history_uint(&m)?);
        assert!(selected(&m).is_err());
        Ok(())
    }

    #[test]
    fn opposite_bank_supplies_explicit_record_even_with_valid_primary() -> Result<()> {
        let mut m = fixture()?;
        for (current, wrapper) in [(0, 0x41000), (1, 0x40000)] {
            m.put_u32(m.g(INDEX), current)?;
            assert_eq!(
                selected(&m)?,
                Source {
                    view: View::Explicit(wrapper),
                    backing: wrapper + 0x100,
                    record: wrapper + 0x200
                }
            );
        }
        for link in [m.g(RECORDS), 0x40008] {
            let mut broken = fixture()?;
            broken.put_u64(link, 0)?;
            assert!(selected(&broken).is_err());
        }
        m.put_u64(m.g(WRAPPERS), u64::MAX - 8)?;
        assert!(selected(&m).is_err());
        Ok(())
    }

    #[test]
    fn null_wrapper_alone_selects_the_primary_uint_view() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(m.g(WRAPPERS), 0)?;
        assert!(history_uint(&m)?);
        assert_eq!(
            selected(&m)?,
            Source {
                view: View::Primary(0x20000),
                backing: 0x30000,
                record: 0x30060
            }
        );
        for link in [0x30028, 0x20008, m.g(PRIMARY)] {
            m.put_u64(link, 0)?;
            assert!(selected(&m).is_err());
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
