//! Geometry callback table walked by 000BA7C4..000BA94B. The caller owns the phase bit.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};
use sv_prim::startup_ctx_inline_buffer::InlineBuffer;

const FIRST: u32 = 0x0BF8_FA30;
const LAST: u32 = 0x0BF8_FAE8;

fn bind(tables: &mut BindTables, id: u16, ptr: usize, bytes: u64, stride: u32, fmt: u8) -> Result<()> {
    let bytes = u32::try_from(bytes).context("water geometry inline byte count overflow")?;
    let buffer = InlineBuffer::from_engine(ptr, bytes, stride, fmt)?;
    tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::Inline(buffer))?;
    Ok(())
}

fn structured(
    mem: &dyn TitleMemory,
    tables: &mut BindTables,
    semantic: u32,
    owner: u32,
    count: u32,
    element: u32,
    fixed_stride: Option<u32>,
) -> Result<()> {
    let id = mem.u16_at(mem.global(semantic))?;
    if id == 0 {
        return Ok(());
    }
    let object = mem.global_ptr(owner)?;
    ensure!(object >= 0x10000 && object.checked_add(0x18).is_some(), "invalid water geometry owner {owner:08X}");
    let ptr = mem.u64_at(object + 0x10)? as usize;
    let size = mem.u64_at(mem.global(element))?;
    let bytes = mem.u64_at(mem.global(count))?.checked_mul(size)
        .context("water geometry array size overflow")?;
    let stride = match fixed_stride {
        Some(value) => value,
        None => u32::try_from(size).context("water geometry stride overflow")?,
    };
    bind(tables, id, ptr, bytes, stride, 0)
}

fn paired(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    let id = mem.u16_at(mem.global(0x0BF7_1BDC))?;
    if id != 0 {
        let ptr = mem.global_ptr(0x0BF7_1BE8)?;
        bind(tables, id, ptr, mem.u64_at(mem.global(0x0BF7_1BE0))?, 28, 0)?;
    }
    let id = mem.u16_at(mem.global(0x0BF7_1BF4))?;
    if id != 0 {
        let ptr = mem.global_ptr(0x0BF7_1C00)?;
        // The R16_UINT validator leaves the previous descriptor intact on misalignment.
        if ptr & 1 != 0 {
            sv_core::startup_guard_log::observe_once("water geometry odd R16 pointer", u64::from(id), || {
                format!("000BAEF0 semantic {id:#x} keeps previous binding for pointer {ptr:#x}")
            });
        } else {
            bind(tables, id, ptr, mem.u64_at(mem.global(0x0BF7_1BF8))?, 0, 57)?;
        }
    }
    Ok(())
}

pub(super) fn publish(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    for cell in (FIRST..=LAST).step_by(8) {
        let callback = mem.global_ptr(cell)?;
        if callback == 0 {
            continue;
        }
        if callback == mem.global(0x000B_ABD0) {
            structured(mem, tables, 0x0C02_F240, 0x0C03_2188, 0x0C03_21A0, 0x0C03_2198, Some(16))?;
        } else if callback == mem.global(0x000B_AD50) {
            structured(mem, tables, 0x0C02_C040, 0x0C02_EF88, 0x0C02_EF98, 0x0C02_EFA0, None)?;
        } else if callback == mem.global(0x0652_BF90) {
            structured(mem, tables, 0x0BF6_EC5C, 0x0BF7_1B98, 0x0BF7_1BB0, 0x0BF7_1BA8, Some(100))?;
        } else if callback == mem.global(0x000B_AEF0) {
            paired(mem, tables)?;
        } else {
            bail!("unowned water geometry renderer callback {callback:#x} at {cell:08X}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn buffer(tables: &BindTables, slot: usize) -> &InlineBuffer {
        match tables.gfx.get(SlotClass::C0, slot) {
            Some(Bound::Inline(b)) => b,
            other => panic!("expected inline buffer at {slot}, got {other:?}"),
        }
    }

    #[test]
    fn sparse_callback_table_publishes_all_five_graphics_buffers() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut tables = BindTables::new(true);
        for (i, (callback, semantic, owner, count, size, element)) in [
            (0x000B_ABD0, 0x0C02_F240, 0x0C03_2188, 0x0C03_21A0, 0x0C03_2198, 8),
            (0x000B_AD50, 0x0C02_C040, 0x0C02_EF88, 0x0C02_EF98, 0x0C02_EFA0, 44),
            (0x0652_BF90, 0x0BF6_EC5C, 0x0BF7_1B98, 0x0BF7_1BB0, 0x0BF7_1BA8, 50),
        ].into_iter().enumerate() {
            let object = 0x20000 + i * 0x100;
            mem.put_u64(mem.g(FIRST + 16 * i as u32), mem.g(callback) as u64)?;
            mem.put_u32(mem.g(semantic), 4 * (i as u32 + 1))?;
            mem.put_u64(mem.g(owner), object as u64)?;
            mem.put_u64(object + 0x10, 0x30000 + 0x100 * i as u64)?;
            mem.put_u64(mem.g(count), 4)?;
            mem.put_u64(mem.g(size), element)?;
        }
        mem.put_u64(mem.g(LAST), mem.g(0x000B_AEF0) as u64)?;
        mem.put_u32(mem.g(0x0BF7_1BDC), 16)?;
        mem.put_u64(mem.g(0x0BF7_1BE8), 0x40000)?;
        mem.put_u64(mem.g(0x0BF7_1BE0), 56)?;
        mem.put_u32(mem.g(0x0BF7_1BF4), 20)?;
        mem.put_u64(mem.g(0x0BF7_1C00), 0x50000)?;
        mem.put_u64(mem.g(0x0BF7_1BF8), 12)?;
        publish(&mem, &mut tables)?;
        for (i, (ptr, bytes, stride)) in [
            (0x30000, 32, 16), (0x30100, 176, 44), (0x30200, 200, 100),
            (0x40000, 56, 28), (0x50000, 12, 0),
        ].into_iter().enumerate() {
            let b = buffer(&tables, i + 1);
            assert_eq!((b.ptr, b.bytes, b.stride), (ptr, bytes, stride));
            assert!(matches!(tables.compute.as_ref().unwrap().get(SlotClass::C0, i + 1), Some(Bound::Null)));
        }
        let typed = buffer(&tables, 5).decoded()?;
        assert_eq!((typed.format, typed.count), (Some(ash::vk::Format::R16_UINT), 6));
        Ok(())
    }

    #[test]
    fn skips_absent_semantics_and_keeps_earlier_write_for_odd_typed_pointer() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut tables = BindTables::new(false);
        mem.put_u64(mem.g(FIRST), mem.g(0x000B_ABD0) as u64)?;
        mem.put_u64(mem.g(FIRST + 8), mem.g(0x000B_AEF0) as u64)?;
        mem.put_u32(mem.g(0x0BF7_1BDC), 4)?;
        mem.put_u64(mem.g(0x0BF7_1BE8), 0x40000)?;
        mem.put_u64(mem.g(0x0BF7_1BE0), 56)?;
        mem.put_u32(mem.g(0x0BF7_1BF4), 4)?;
        mem.put_u64(mem.g(0x0BF7_1C00), 0x50001)?;
        publish(&mem, &mut tables)?;
        assert_eq!(buffer(&tables, 1).ptr, 0x40000);
        mem.put_u64(mem.g(0x0BF7_1C00), 0x50000)?;
        mem.put_u64(mem.g(0x0BF7_1BF8), 12)?;
        mem.put_u64(mem.g(LAST), mem.g(0x0012_3456) as u64)?;
        let error = publish(&mem, &mut tables).unwrap_err();
        assert!(error.to_string().contains("unowned water geometry renderer callback"));
        assert_eq!(buffer(&tables, 1).ptr, 0x50000);
        Ok(())
    }
}
