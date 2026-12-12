//! Row 10 of MainViewRenderPhase_ExecuteJob. The prefix updates the engine
//! binding tables and frame constants even when both water targets are idle.
use super::{services::JobEnv, water_dictionary, water_inputs as inputs};
use crate::native_geometry::title_mem::TitleMemory;
use crate::native_rotating_rows as rows;
use crate::startup_boundary_frame_flush::{FlushCells, replay_frame_flush};
use anyhow::{Context, Result, bail};
use std::num::NonZeroUsize;
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const DEFAULT: u32 = 0x0E76_9EF0;
const MODE: u32 = 0x0BF5_F4DC;
const FLAGS: u32 = 0x0BF5_F4DE;

#[derive(Debug)]
pub(super) struct Prefix {
    mode: u8,
    flags: u8,
    callback: rows::Callback,
    full: Option<bool>,
    changes: usize,
}

impl Prefix {
    pub(super) fn active(&self) -> bool {
        self.mode == 1 && self.flags & 1 != 0
    }
}

fn child(mem: &dyn TitleMemory, object: usize, offset: usize) -> Result<usize> {
    if object == 0 {
        return Ok(0);
    }
    Ok(mem.u64_at(object.checked_add(offset).context("water field overflow")?)? as usize)
}

fn publish(
    mem: &dyn TitleMemory,
    tables: &mut BindTables,
    class: SlotClass,
    semantic: u32,
    record: usize,
) -> Result<usize> {
    let id = mem.u16_at(mem.global(semantic))?;
    let bound = NonZeroUsize::new(record).map_or(Bound::Null, Bound::Record);
    Ok(usize::from(tables.bind(
        Route::GraphicsOnly,
        class,
        id,
        bound,
    )?))
}

fn texture(
    mem: &dyn TitleMemory,
    tables: &mut BindTables,
    semantic: u32,
    object: usize,
    default: Option<u32>,
) -> Result<usize> {
    let selected = match (object, default) {
        (0, Some(cell)) => mem.global_ptr(cell)?,
        _ => object,
    };
    publish(
        mem,
        tables,
        SlotClass::C0,
        semantic,
        child(mem, selected, 0x28)?,
    )
}

// ELF relocation 09ED2BA0 -> 0648FB50 -> 0616FA20. Preserve the order
// of the rotating record, conditional aliases, fixed aliases and TXD caches.
fn bind_row(mem: &mut dyn TitleMemory, tls: usize, tables: &mut BindTables) -> Result<usize> {
    let mut changes = publish(
        mem,
        tables,
        SlotClass::C3,
        0x0B3B_DCDA,
        inputs::rotating(mem, tls)?,
    )?;
    if inputs::enabled(mem, tls, inputs::FIRST_ENABLED)?
        && mem.u8_at(mem.global(inputs::FIRST_READY))? != 0
    {
        let owner = mem.global_ptr(inputs::FIRST_OWNER)?;
        for (semantic, offset) in [(0x0BF6_E030, 0x248), (0x0BF6_E032, 0x18)] {
            changes += texture(mem, tables, semantic, child(mem, owner, offset)?, None)?;
        }
    }
    for i in 0..3 {
        changes += texture(
            mem,
            tables,
            0x0B17_9A88 + 2 * i,
            mem.global_ptr(0x0B17_98B8 + 8 * i)?,
            None,
        )?;
    }
    changes += texture(
        mem,
        tables,
        0x0B3B_DCCC,
        mem.global_ptr(0x0DC9_0B80)?,
        Some(0x0E76_9EE8),
    )?;
    let cached = water_dictionary::texture(mem, 0x0DC9_0B98)?;
    changes += texture(mem, tables, 0x0B3B_DCD6, cached, Some(DEFAULT))?;
    for (semantic, offset) in [(0x0B3B_DCD0, 0x248), (0x0B3B_DCCE, 0x18)] {
        let selected = if inputs::enabled(mem, tls, inputs::SECOND_ENABLED)? {
            let owner = child(mem, mem.global_ptr(inputs::SECOND_ROOT)?, 8)?;
            child(mem, owner, offset)?
        } else {
            0
        };
        changes += texture(mem, tables, semantic, selected, Some(DEFAULT))?;
    }
    for (semantic, cell) in [
        (0x0B3B_DCD2, 0x0DC9_0B78),
        (0x0B3B_DCD4, 0x0DC9_0B90),
        (0x0B3B_DCD8, 0x0DC9_0B88),
    ] {
        let cached = water_dictionary::texture(mem, cell)?;
        changes += texture(mem, tables, semantic, cached, Some(DEFAULT))?;
    }
    Ok(changes)
}

pub(super) fn prepare(
    mem: &mut dyn TitleMemory,
    env: JobEnv,
    tables: &mut BindTables,
) -> Result<Prefix> {
    let cells = rows::RowCells::from_image(env.image);
    let mut changes = 0;
    // SAFETY: the live main-view job holds the title TLS and the same row
    // bank and phase masks as the installed 0120ACB0 / 01202760 owners.
    let index = unsafe { rows::frame_index(Some(env.tls)) }.context("missing water frame index")?;
    let replay = unsafe {
        rows::replay_with_binding(rows::Wrapper::Rows120ACB0, &cells, 24, Some(index), |_| {
            changes = bind_row(mem, env.tls, tables)?;
            Ok::<_, anyhow::Error>(true)
        })?
    };
    if let Some(reason) = replay.refusal {
        bail!("water rotating row 24 at {:#x}: {reason:?}", replay.row);
    }
    if let Some(slot) = replay.slot_word {
        tables.bind_null(Route::GraphicsOnly, SlotClass::C0, slot)?;
    }
    rows::mark_native_frame(
        &replay.lanes,
        cells.pool,
        cells.third_semantic,
        "water row 24",
    );
    // SAFETY: the native job has no thunk to run the stock 0120A6B0 tail.
    // The mask bank and TLS are live through the following frame flush.
    unsafe {
        if replay.code == rows::Code::PhaseClear {
            rows::clear_tail(cells.masks + 4 * index as usize);
        }
        replay_frame_flush(&FlushCells::from_image(env.image), env.tls);
    }
    tables.mark_frame_dirty();
    // The static receiver's +60h and +68h callbacks both resolve to ret.
    Ok(Prefix {
        mode: mem.u8_at(mem.global(MODE))?,
        flags: mem.u8_at(mem.global(FLAGS))?,
        callback: replay.callback,
        full: replay.full,
        changes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn only_exact_mode_and_low_bit_enter_target_work() {
        for (mode, flags, expected) in [(0, 1, false), (2, 1, false), (1, 2, false), (1, 3, true)] {
            let prefix = Prefix {
                mode,
                flags,
                callback: rows::Callback::NotReached,
                full: None,
                changes: 0,
            };
            assert_eq!(prefix.active(), expected);
        }
    }

    #[test]
    fn row_callback_uses_aliases_and_preserves_distinct_default_cells() -> Result<()> {
        let mut m = FakeMemory::default();
        let tls = 0x10000;
        let mut tables = BindTables::new(false);
        m.put_u32(m.g(0x0DC9_0B70), 0x3fffff)?;
        m.put_u64(m.g(DEFAULT), 0x40000)?;
        m.put_u64(0x40028, 0x50000)?;
        m.put_u64(m.g(0x0E76_9EE8), 0x60000)?;
        m.put_u64(0x60028, 0x70000)?;
        for (i, va) in [0x0B3B_DCCC, 0x0B3B_DCD6, 0x0BF6_E030, 0x0B3B_DCDA]
            .into_iter()
            .enumerate()
        {
            m.write(m.g(va), &((4 + 4 * i) as u16).to_le_bytes())?;
        }
        assert_eq!(bind_row(&mut m, tls, &mut tables)?, 2);
        let at = |t: &BindTables, class, index| match t
            .domain(false)
            .unwrap()
            .get(class, index)
            .unwrap()
        {
            Bound::Record(ptr) => ptr.get(),
            Bound::Null => 0,
            _ => panic!("unexpected binding"),
        };
        assert_eq!(at(&tables, SlotClass::C0, 1), 0x70000);
        assert_eq!(at(&tables, SlotClass::C0, 2), 0x50000);
        assert_eq!(at(&tables, SlotClass::C0, 3), 0);
        m.put_u8(m.g(inputs::FIRST_ENABLED), 1)?;
        m.put_u8(m.g(inputs::FIRST_READY), 1)?;
        m.put_u64(m.g(inputs::FIRST_OWNER), 0x80000)?;
        m.put_u64(0x80248, 0x60000)?;
        m.put_u64(m.g(0x0DC9_0B28), 0x90000)?;
        m.put_u64(0x90000, 0xa0000)?;
        assert_eq!(bind_row(&mut m, tls, &mut tables)?, 2);
        assert_eq!(at(&tables, SlotClass::C0, 3), 0x70000);
        assert_eq!(at(&tables, SlotClass::C3, 4), 0xa0000);
        assert_eq!(bind_row(&mut m, tls, &mut tables)?, 0);
        Ok(())
    }
}
