//! 0093C190 chooses both images for a frame. The first uses Dref in
//! PS2489 and the second uses ordinary sampling, even on the default branch.
use super::{NativeBinding, TitleMemory, cascade_record, draws, tex};
use anyhow::{Context, Result, ensure};
use ash::vk;

const DEPTH_ID: u32 = 0x0C03_6AA0;
const FILTERED_ID: u32 = 0x0C03_6AA2;
const ONE: u32 = 0x0E3D_1C38;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Comparison,
    Filtered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::native_geometry) struct Pair {
    depth: usize,
    filtered: usize,
}

impl Pair {
    fn select(mem: &dyn TitleMemory, force_default: bool) -> Result<Self> {
        // 0093C190..1CF, then 0093CE0D..35. A null child does not
        // change selection to the default (0092A310 clears that slot).
        let depth = if !force_default && mem.u8_at(mem.global(0x0A92_1CF8))? != 0 {
            mem.global_ptr(0x0D70_0078)?
        } else {
            0
        };
        Self::from_depth(mem, depth)
    }

    fn from_depth(mem: &dyn TitleMemory, depth: usize) -> Result<Self> {
        let filtered = if depth != 0 {
            let w = mem.global_ptr(0x0B3F_5488)?;
            if w != 0 && mem.u8_at(mem.global(0x0B3F_54C0))? == 1 {
                w
            } else {
                0
            }
        } else {
            0
        };
        Ok(Self { depth, filtered })
    }

    fn source(self, mem: &dyn TitleMemory, input: Input) -> Result<(usize, usize)> {
        let wrapper = match input {
            Input::Comparison => self.depth,
            Input::Filtered => self.filtered,
        };
        let texture = if wrapper == 0 {
            mem.global_ptr(ONE)?
        } else {
            mem.u64_at(
                wrapper
                    .checked_add(8)
                    .context("top-down wrapper overflow")?,
            )? as usize
        };
        Ok((wrapper, texture))
    }
}

fn semantic(mem: &dyn TitleMemory, slot: u16) -> Result<Option<Input>> {
    for (va, input) in [
        (DEPTH_ID, Input::Comparison),
        (FILTERED_ID, Input::Filtered),
    ] {
        let id = mem.u16_at(mem.global(va))?;
        if id != 0 && id >> 2 == slot {
            return Ok(Some(input));
        }
    }
    Ok(None)
}

pub(super) fn resolve(
    mem: &dyn TitleMemory,
    image: usize,
    key: draws::SlotKey,
    pair: &mut Option<Pair>,
) -> Result<Option<NativeBinding>> {
    let Some(input) = semantic(mem, key.slot)? else {
        return Ok(None);
    };
    // Opaque scene inputs use the frame-row producer (0093AA46/56).
    // An explicit context publication always has precedence at the caller.
    if pair.is_none() {
        *pair = Some(Pair::select(mem, false)?);
    }
    let selection = pair.context("missing top-down selection")?;
    resolve_input(mem, image, key.slot, selection, input).map(Some)
}

fn resolve_input(mem: &dyn TitleMemory, image: usize, slot: u16, selection: Pair, input: Input) -> Result<NativeBinding> {
    let (wrapper, texture) = selection.source(mem, input)?;
    let record = cascade_record(mem, texture)?;
    let detail = || {
        format!(
            "B{} {input:?} {selection:x?} wrapper={wrapper:#x} texture={texture:#x} record={record:#x}",
            slot
        )
    };
    ensure!(
        texture != 0 && record != 0,
        "missing top-down image {}",
        detail()
    );
    let binding = if wrapper == 0 {
        match input {
            Input::Comparison => {
                tex::default_one_depth(image, texture, record).with_context(detail)?
            }
            Input::Filtered => super::super::super::depth_lists::fixed_sampled_as(
                mem,
                image,
                texture,
                record,
                vk::ImageViewType::TYPE_2D,
            )
            .with_context(detail)?,
        }
    } else {
        crate::startup_prim_keyedtarget::sampled_top_down_root(
            image,
            texture,
            wrapper,
            record,
            input == Input::Comparison,
        )?
        .with_context(|| format!("unpublished top-down image {}", detail()))?
        .0
    };
    sv_core::startup_guard_log::observe_once(
        "mesh top-down input",
        (u64::from(slot) << 1) | u64::from(wrapper != 0),
        || format!("{} {binding:?}", detail()),
    );
    Ok(binding)
}

#[path = "top_down_frame.rs"]
mod frame;
pub(crate) use frame::publish_top_down_frame;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn disabled_forced_and_unpublished_select_both_scalar_defaults() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(ONE), 0x81000)?;
        let defaults = Pair {
            depth: 0,
            filtered: 0,
        };
        assert_eq!(Pair::select(&m, false)?, defaults);
        m.put_u8(m.g(0x0A92_1CF8), 1)?;
        assert_eq!(Pair::select(&m, false)?, defaults);
        m.put_u64(m.g(0x0D70_0078), 0x90000)?;
        assert_eq!(Pair::select(&m, true)?, defaults);
        for input in [Input::Comparison, Input::Filtered] {
            assert_eq!(defaults.source(&m, input)?, (0, 0x81000));
        }
        Ok(())
    }

    #[test]
    fn filtered_uses_its_own_ready_byte_and_selected_null_child_stays_null() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0A92_1CF8), 2)?;
        m.put_u64(m.g(0x0D70_0078), 0x90000)?;
        m.put_u64(m.g(0x0B3F_5488), 0xa0000)?;
        m.put_u64(m.g(ONE), 0x81000)?;
        m.put_u64(0x90008, 0xb0000)?;
        m.put_u64(0xa0008, 0)?;
        for ready in [0, 1, 2] {
            m.put_u8(m.g(0x0B3F_54C0), ready)?;
            let pair = Pair::select(&m, false)?;
            assert_eq!(pair.source(&m, Input::Comparison)?, (0x90000, 0xb0000));
            assert_eq!(
                pair.source(&m, Input::Filtered)?,
                if ready == 1 {
                    (0xa0000, 0)
                } else {
                    (0, 0x81000)
                }
            );
        }
        Ok(())
    }

    #[test]
    fn live_ids_select_the_two_independent_fields() -> Result<()> {
        let mut m = FakeMemory::default();
        assert_eq!(semantic(&m, 0)?, None);
        m.write(m.g(DEPTH_ID), &0x404u16.to_le_bytes())?;
        m.write(m.g(FILTERED_ID), &0x408u16.to_le_bytes())?;
        assert_eq!(semantic(&m, 257)?, Some(Input::Comparison));
        assert_eq!(semantic(&m, 258)?, Some(Input::Filtered));
        assert_eq!(semantic(&m, 250)?, None);
        Ok(())
    }
}
