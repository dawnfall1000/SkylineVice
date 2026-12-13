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
pub(super) fn bind_row(mem: &mut dyn TitleMemory, tls: usize, tables: &mut BindTables) -> Result<usize> {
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

// 06511C69 and 02349A7F. The optional scene binding is unchanged when its
// wrapper is absent. A present wrapper with a null texture clears the slot.
fn scene_inputs(
    mem: &dyn TitleMemory,
    tls: usize,
    tables: &mut BindTables,
    repeat_optional: bool,
) -> Result<()> {
    let optional = || -> Result<usize> {
        let root = inputs::scene_member(mem, tls, 0)?;
        let scene = child(mem, root, 0x28)?;
        if root != 0 && scene == 0 {
            bail!("missing active water scene at {root:#x}+28h");
        }
        child(mem, scene, 0x1f8)
    };
    let mut bind = |semantic, wrapper| -> Result<()> {
        // 0092A310 publishes texture+28h to both present domains.
        let id = mem.u16_at(mem.global(semantic))?;
        if id == 0 || wrapper == 0 {
            return Ok(());
        }
        let texture = child(mem, wrapper, 8)?;
        let view = child(mem, texture, 0x28)?;
        tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(view))?;
        Ok(())
    };
    bind(0x0BF6_DB20, optional()?)?;
    let wrapper = mem.global_ptr(0x0BF6_9CC0)?;
    if wrapper == 0 {
        bail!("06511D41 missing active water wrapper at 0BF69CC0");
    }
    bind(0x0BF6_DB22, wrapper)?;
    if repeat_optional {
        bind(0x0BF6_DB20, optional()?)?;
    }
    Ok(())
}

pub(super) fn active_inputs(
    mem: &mut dyn TitleMemory,
    tls: usize,
    tables: &mut BindTables,
) -> Result<u32> {
    scene_inputs(mem, tls, tables, false)?;
    super::water_frame::update(mem, tls)?;
    tables.mark_frame_dirty();
    mem.u32_at(mem.global(0x0BF6_9B40))
}

// 02349A7F..02349DB4. Row 22 reissues the optional scene view, then
// continues with graphics-only bindings. It does not update frame constants.
pub(super) fn scene_selection(
    mem: &mut dyn TitleMemory,
    tls: usize,
    tables: &mut BindTables,
) -> Result<()> {
    scene_inputs(mem, tls, tables, true)?;
    let id = mem.u16_at(mem.global(0x0BF6_9CD0))?;
    if id != 0 {
        let selected = inputs::rotating_shell(mem, tls, 0x0BF6_9CD8)?;
        tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(child(mem, selected, 0x28)?))?;
    }
    bind_row(mem, tls, tables)?;

    // 0092F7E0(0). Only the first three slots use the default texture
    // for a missing wrapper. A null inner texture always clears the slot.
    for (semantic, source) in [
        (0x0BF6_8FE0, 0x0BF6_9200),
        (0x0BF6_8FE2, 0x0BF6_9210),
        (0x0BF6_8FE4, 0x0BF6_9550),
        (0x0BF6_8FE6, 0x0BF6_9328),
    ] {
        let id = mem.u16_at(mem.global(semantic))?;
        if id == 0 {
            continue;
        }
        let last = semantic == 0x0BF6_8FE6;
        let mode = mem.u8_at(mem.global(MODE))?;
        let enabled = if last { mode == 1 } else { mode != 0 };
        let selected = if enabled && mem.u8_at(mem.global(FLAGS))? & 1 != 0
            && mem.f32_at(mem.global(0x09C7_A2DC))? > mem.f32_at(mem.global(0x0BF5_F4F0))?
        {
            let wrapper = mem.global_ptr(source)?;
            if !last && wrapper == 0 {
                mem.global_ptr(DEFAULT)?
            } else {
                child(mem, wrapper, 8)?
            }
        } else {
            mem.global_ptr(0x0E3D_1C40)?
        };
        tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(child(mem, selected, 0x28)?))?;
    }
    Ok(())
}

pub(super) fn target_row(
    mem: &mut crate::native_geometry::title_mem::ImageMemory,
    env: JobEnv,
    tables: &mut BindTables,
    device: ash::vk::Device,
    declare: &mut dyn sv_frame::frame_graph::ResourceDeclare,
) -> Result<()> {
    bind_row22(mem, env, tables, device, declare, rows::Wrapper::Rows120ACB0)
}

pub(super) fn bind_row22(
    mem: &mut crate::native_geometry::title_mem::ImageMemory,
    env: JobEnv,
    tables: &mut BindTables,
    device: ash::vk::Device,
    declare: &mut dyn sv_frame::frame_graph::ResourceDeclare,
    wrapper: rows::Wrapper,
) -> Result<()> {
    let cells = rows::RowCells::from_image(env.image);
    // SAFETY: same main-view TLS and rotating row bank as the prefix. A
    // pending callback must be served before the wrapper marks row 22 bound.
    let index = unsafe { rows::frame_index(Some(env.tls)) }.context("missing target row TLS")?;
    let replay = unsafe {
        rows::replay_with_binding(wrapper, &cells, 22, Some(index), |callback| -> Result<bool> {
            super::water_row::publish(mem, env, tables, device, callback, declare)?;
            // 02349709 issues another publication after 02349940 returns.
            super::water_row_textures::bind(mem, env.tls, tables)?;
            Ok(true)
        })?
    };
    if let Some(reason) = replay.refusal {
        bail!("water rotating row 22 at {:#x}: {reason:?}", replay.row);
    }
    if let Some(slot) = replay.slot_word {
        tables.bind_null(Route::GraphicsOnly, SlotClass::C0, slot)?;
    }
    rows::mark_native_frame(&replay.lanes, cells.pool, cells.third_semantic, "water row 22");
    if replay.code == rows::Code::PhaseClear {
        // SAFETY: the live mask bank has this worker's active row.
        unsafe { rows::clear_tail(cells.masks + 4 * index as usize) };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn active_scene_distinguishes_absent_wrapper_from_null_texture() -> Result<()> {
        let mut mem = FakeMemory::default();
        let tls = 0x10000;
        let mut tables = BindTables::new(true);
        mem.write(mem.g(0x0BF6_DB20), &[4, 0, 8, 0])?;
        mem.put_u64(mem.g(0x0BF6_9CC0), 0x20000)?;
        mem.put_u64(0x20008, 0x30000)?;
        mem.put_u64(0x30028, 0x40000)?;
        mem.put_u32(mem.g(0x0BF6_9B40), 9)?;
        tables.bind(Route::Graphics, SlotClass::C0, 4, Bound::Record(NonZeroUsize::new(1).unwrap()))?;
        assert_eq!(active_inputs(&mut mem, tls, &mut tables)?, 9);
        for compute in [false, true] {
            let domain = tables.domain(compute).unwrap();
            assert!(matches!(domain.get(SlotClass::C0, 1).unwrap(), Bound::Record(v) if v.get() == 1));
            assert!(matches!(domain.get(SlotClass::C0, 2).unwrap(), Bound::Record(v) if v.get() == 0x40000));
        }
        mem.put_u64(mem.g(0x0B3D_31E0), 0x50000)?;
        mem.put_u64(0x50028, 0x60000)?;
        mem.put_u64(0x601f8, 0x70000)?;
        active_inputs(&mut mem, tls, &mut tables)?;
        for compute in [false, true] {
            assert!(matches!(tables.domain(compute).unwrap().get(SlotClass::C0, 1).unwrap(), Bound::Null));
        }
        Ok(())
    }

    #[test]
    fn scene_selection_republishes_optional_then_switches_to_graphics_only() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut tables = BindTables::new(true);
        m.put_u32(m.g(0x0DC9_0B70), 0x3fffff)?;
        m.write(m.g(0x0BF6_DB20), &[4, 0, 4, 0])?;
        m.put_u64(m.g(0x0B3D_31E0), 0x20000)?;
        m.put_u64(0x20028, 0x30000)?;
        m.put_u64(0x301f8, 0x40000)?;
        m.put_u64(0x40008, 0x50000)?;
        m.put_u64(0x50028, 11)?;
        m.put_u64(m.g(0x0BF6_9CC0), 0x60000)?;
        m.put_u64(0x60008, 0x70000)?;
        m.put_u64(0x70028, 22)?;
        m.write(m.g(0x0BF6_9CD0), &8u16.to_le_bytes())?;
        m.put_u64(m.g(0x0BF6_9CD8), 0x80000)?;
        m.put_u64(0x80000, 0x70000)?;
        m.write(m.g(0x0B17_9A88), &12u16.to_le_bytes())?;
        m.put_u64(m.g(0x0B17_98B8), 0x50000)?;
        scene_selection(&mut m, 0x10000, &mut tables)?;
        for compute in [false, true] {
            let domain = tables.domain(compute).unwrap();
            assert_eq!(domain.get(SlotClass::C0, 1).unwrap().word(), 11);
            assert_eq!(domain.get(SlotClass::C0, 2).unwrap().word(), if compute { 0 } else { 22 });
            assert_eq!(domain.get(SlotClass::C0, 3).unwrap().word(), if compute { 0 } else { 11 });
        }
        m.put_u64(0x301f8, 0)?;
        m.put_u64(0x80000, 0)?;
        scene_selection(&mut m, 0x10000, &mut tables)?;
        assert_eq!(tables.gfx.get(SlotClass::C0, 1).unwrap().word(), 22);
        assert!(tables.gfx.get(SlotClass::C0, 2).unwrap().is_null());
        Ok(())
    }

    #[test]
    fn scene_selection_distinguishes_wrapper_fallback_and_exact_final_mode() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut tables = BindTables::new(true);
        m.put_u32(m.g(0x0DC9_0B70), 0x3fffff)?;
        m.put_u64(m.g(0x0BF6_9CC0), 0x20000)?;
        m.write(m.g(0x0BF6_8FE0), &[4, 0, 8, 0, 12, 0, 16, 0])?;
        m.put_u64(m.g(DEFAULT), 0x30000)?;
        m.put_u64(0x30028, 3)?;
        m.put_u64(m.g(0x0E3D_1C40), 0x40000)?;
        m.put_u64(0x40028, 4)?;
        m.put_u64(m.g(0x0BF6_9200), 0x50000)?;
        m.put_u64(0x50008, 0x60000)?;
        m.put_u64(0x60028, 6)?;
        m.put_u64(m.g(0x0BF6_9550), 0x70000)?;
        m.put_u64(m.g(0x0BF6_9328), 0x80000)?;
        m.put_u64(0x80008, 0x90000)?;
        m.put_u64(0x90028, 9)?;
        m.put_f32(m.g(0x09C7_A2DC), 1.0)?;
        for (mode, flags, level, expected) in [
            (0, 1, 0.0, [4; 4]),
            (1, 2, 0.0, [4; 4]),
            (1, 1, 1.0, [4; 4]),
            (1, 1, f32::NAN, [4; 4]),
            (2, 1, 0.0, [6, 3, 0, 4]),
            (1, 3, 0.0, [6, 3, 0, 9]),
        ] {
            m.put_u8(m.g(MODE), mode)?;
            m.put_u8(m.g(FLAGS), flags)?;
            m.put_f32(m.g(0x0BF5_F4F0), level)?;
            scene_selection(&mut m, 0x10000, &mut tables)?;
            for (i, word) in expected.into_iter().enumerate() {
                assert_eq!(tables.gfx.get(SlotClass::C0, i + 1).unwrap().word(), word);
                assert!(tables.domain(true).unwrap().get(SlotClass::C0, i + 1).unwrap().is_null());
            }
        }
        m.put_u64(m.g(0x0BF6_9328), 0)?;
        m.write(m.g(0x0BF6_8FE0), &0u16.to_le_bytes())?;
        m.put_u64(m.g(0x0BF6_9200), u64::MAX)?;
        scene_selection(&mut m, 0x10000, &mut tables)?;
        assert!(tables.gfx.get(SlotClass::C0, 4).unwrap().is_null());
        Ok(())
    }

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
