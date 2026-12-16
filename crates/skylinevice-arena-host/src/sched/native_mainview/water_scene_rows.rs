//! 009289C0(0) after the row 22 geometry updates. All stores are local
//! to the graphics context, including the direct C3 address.
use crate::native_geometry::title_mem::{PE_BIAS, TitleMemory};
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_row180_mode2_buffers::acquire;
use anyhow::{Context, Result};
use std::sync::Arc;
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

fn field(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    if base == 0 {
        return Ok(0);
    }
    let address = base.checked_add(offset).context("water scene field address")?;
    address.checked_add(7).context("water scene pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

fn wrapped(mem: &dyn TitleMemory, cell: u32) -> Result<Bound> {
    let texture = field(mem, mem.global_ptr(cell)?, 8)?;
    Ok(Bound::record(field(mem, texture, 0x28)?))
}

pub(super) const FIRST_VIEW: u32 = 0x0B9A_AA52;
pub(super) const SECOND_VIEW: u32 = 0x0B9A_AA56;

// 00928A80/00928ACF share the graphics publication's bank index. Only
// the second wrapper switches to a fixed cell when B9AAEA4 is zero.
pub(super) struct SceneBank(u32);

impl SceneBank {
    pub(super) fn read(mem: &dyn TitleMemory) -> Result<Self> {
        let index = mem.u32_at(mem.global(0x0B9A_AE58))?;
        Ok(Self(index.checked_mul(8).context("water scene bank offset")?))
    }

    fn indexed(&self, base: u32) -> Result<u32> {
        base.checked_add(self.0).context("water scene bank address")
    }

    pub(super) fn wrapper_cell(&self, mem: &dyn TitleMemory, word: u32) -> Result<u32> {
        match word {
            FIRST_VIEW => self.indexed(0x0B9A_ACD0),
            SECOND_VIEW if mem.u32_at(mem.global(0x0B9A_AEA4))? != 0 => self.indexed(0x0B9A_ACB0),
            SECOND_VIEW => Ok(0x0B9A_AC10),
            _ => anyhow::bail!("unknown water scene semantic word {word:#x}"),
        }
    }
}

pub(super) fn scene_buffer(mem: &dyn TitleMemory, cell: u32) -> Result<Bound> {
    let texture = mem.global_ptr(cell)?;
    if texture == 0 && matches!(cell, 0x0B9A_AD40 | 0x0B9A_AD50 | 0x0D6F_F308 | 0x0D6F_F2E8) {
        // Row 180 leaves the guest cell empty for a replaced structured
        // root or its full-range alias. Reacquire on consumption so a
        // persistent job table never pins a previous frame's generation.
        let image = mem.global(0).checked_sub(PE_BIAS).context("water scene image base")?;
        if acquire(image, cell as usize)?.is_some() {
            return Ok(Bound::NativeBuffer(Arc::new(move || {
                let owner = acquire(image, cell as usize)?.context("water scene buffer retired")?;
                let info = owner.binding();
                let (_, stride) = owner.geometry();
                Ok(NativeBinding::Buffer {
                    owner: "row 180 water scene records",
                    buffer: info.buffer,
                    offset: info.offset,
                    range: info.range,
                    shader_offset: 0,
                    element_stride: Some(stride),
                    format: owner.format(),
                    lease: owner,
                })
            })));
        }
    }
    Ok(Bound::record(field(mem, texture, 0x28)?))
}

pub(super) fn publish(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C3,
        mem.u16_at(mem.global(0x0B9A_AE5C))?,
        Bound::record(mem.global(0x0B9A_AE60)),
    )?;
    let mut bind = |semantic, bound| -> Result<()> {
        let id = mem.u16_at(mem.global(semantic))?;
        tables.bind(Route::GraphicsOnly, SlotClass::C0, id, bound)?;
        Ok(())
    };
    let bank = SceneBank::read(mem)?;
    for word in [FIRST_VIEW, SECOND_VIEW] {
        bind(word, wrapped(mem, bank.wrapper_cell(mem, word)?)?)?;
    }
    bind(0x0B9A_AA5A, scene_buffer(mem, bank.indexed(0x0B9A_AD40)?)?)?;
    if mem.u8_at(mem.global(0x0C16_711A))? == 1 && mem.u8_at(mem.global(0x0BE7_780C))? & 1 != 0 {
        bind(0x0B9A_AA76, wrapped(mem, 0x0B9A_ACF0)?)?;
        bind(0x0B9A_AA78, wrapped(mem, 0x0B9A_ACA0)?)?;
    }
    let raw = if mem.global_ptr(0x0BED_0A60)? != 0 {
        field(mem, mem.global_ptr(0x0BE8_46A8)?, 0x30)?
    } else {
        0
    };
    bind(0x0B9A_AA42, Bound::record(raw))?;
    bind(0x0B9A_AA82, Bound::record(field(mem, mem.global_ptr(0x0BF6_DFA0)?, 0x28)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn inputs() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        for (i, va) in [
            0x0B9A_AA52, 0x0B9A_AA56, 0x0B9A_AA5A, 0x0B9A_AA76,
            0x0B9A_AA78, 0x0B9A_AA42, 0x0B9A_AA82, 0x0B9A_AE5C,
        ].into_iter().enumerate() {
            mem.write(mem.g(va), &(((i + 1) as u16) << 2).to_le_bytes())?;
        }
        for (cell, slot) in [
            (0x0B9A_ACD8, 1), (0x0B9A_ACB8, 2), (0x0B9A_ACF0, 4),
            (0x0B9A_ACA0, 5), (0x0B9A_AC10, 9),
        ] {
            let wrapper = 0x10000 + slot * 0x100;
            mem.put_u64(mem.g(cell), wrapper as u64)?;
            mem.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            mem.put_u64(wrapper + 0x68, slot as u64)?;
        }
        mem.put_u32(mem.g(0x0B9A_AE58), 1)?;
        mem.put_u32(mem.g(0x0B9A_AEA4), 0x100)?;
        mem.put_u64(mem.g(0x0B9A_AD48), 0x20000)?;
        mem.put_u64(0x20028, 3)?;
        mem.put_u8(mem.g(0x0C16_711A), 1)?;
        mem.put_u8(mem.g(0x0BE7_780C), 3)?;
        mem.put_u64(mem.g(0x0BED_0A60), 1 << 32)?;
        mem.put_u64(mem.g(0x0BE8_46A8), 0x30000)?;
        mem.put_u64(0x30030, 6)?;
        mem.put_u64(mem.g(0x0BF6_DFA0), 0x40000)?;
        mem.put_u64(0x40028, 7)?;
        Ok(mem)
    }

    #[test]
    fn publishes_the_indexed_views_and_direct_constant_only_to_graphics() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(true);
        publish(&mem, &mut tables)?;
        for slot in 1..=7 {
            assert_eq!(tables.gfx.get(SlotClass::C0, slot).unwrap().word(), slot);
            assert!(tables.domain(true).unwrap().get(SlotClass::C0, slot).unwrap().is_null());
        }
        assert_eq!(tables.gfx.get(SlotClass::C3, 8).unwrap().word(), mem.g(0x0B9A_AE60));
        assert!(tables.domain(true).unwrap().get(SlotClass::C3, 8).unwrap().is_null());
        mem.put_u32(mem.g(0x0B9A_AE58), 0)?;
        mem.put_u64(mem.g(0x0B9A_AD40), 0x50000)?;
        mem.put_u64(0x50028, 11)?;
        mem.put_u32(mem.g(0x0B9A_AEA4), 0)?;
        mem.put_u64(mem.g(0x0BED_0A60), 0)?;
        publish(&mem, &mut tables)?;
        for (slot, word) in [(2, 9), (3, 11), (6, 0)] {
            assert_eq!(tables.gfx.get(SlotClass::C0, slot).unwrap().word(), word);
        }
        Ok(())
    }

    #[test]
    fn optional_views_remain_untouched_until_both_flags_select_them() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(false);
        publish(&mem, &mut tables)?;
        mem.put_u64(0x10408, 0)?;
        mem.put_u64(0x10508, 0)?;
        for (enabled, mask) in [(2, 1), (1, 2), (1, 1)] {
            mem.put_u8(mem.g(0x0C16_711A), enabled)?;
            mem.put_u8(mem.g(0x0BE7_780C), mask)?;
            publish(&mem, &mut tables)?;
            for slot in [4, 5] {
                let expected = if (enabled, mask) == (1, 1) { 0 } else { slot };
                assert_eq!(tables.gfx.get(SlotClass::C0, slot).unwrap().word(), expected);
            }
        }
        Ok(())
    }
}
