//! 02349700, rotating frame row 22. Publish in title order before marking
//! the row bound. The shared instance allocation stays live through the draw.
use super::services::JobEnv;
use crate::native_geometry::title_mem::{ImageMemory, LaneSlot, TitleMemory};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

/// 02349709 and 02349ED2 both publish row 22. Resolve every selected
/// wrapper now, including the two raw records, before the next row update.
///
/// # Safety
/// Called from the installed 02349720 entry on the owning title thread.
/// The image, guest TLS and selected texture wrappers must be live.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bind_row22_textures(image: usize) -> u32 {
    sv_core::startup_guard_log::effect_bridge_result("02349720 water textures", || {
        let mem = ImageMemory::live()?;
        ensure!(mem.global(0) == image.checked_add(crate::native_geometry::title_mem::PE_BIAS)
            .context("row 22 image overflow")?, "row 22 title image changed");
        // SAFETY: this is the current title thread and the attached image.
        let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
        ensure!(tls != 0, "row 22 texture selection requires guest TLS");
        let records = super::water_row_textures::snapshot(&mem, tls)?;
        crate::native_render_phase::publish_graphics(image, "02349720", move |tables| {
            records.apply(tables)?;
            sv_core::startup_guard_log::observe_once("row 22 texture entry", 0x0234_9720, || {
                "02349720 applied billboard and water bindings to the active worker".into()
            });
            Ok(())
        })?;
        Ok(1)
    }).unwrap_or(0)
}

fn instances(
    mem: &mut dyn TitleMemory,
    env: JobEnv,
    tables: &mut BindTables,
    device: ash::vk::Device,
) -> Result<Option<u16>> {
    // 00934951..49AE consumes the phase byte even for semantic zero.
    let index = LaneSlot::read(mem, env.tls)?.slot();
    ensure!(index < crate::native_geometry::md5::CELLS, "row 22 frame lane {index}");
    let flag = mem.global(0x0E63_A7E0) + index;
    if mem.u8_at(flag)? != 1 {
        return Ok(None);
    }
    mem.put_u8(flag, 0)?;
    let id = mem.u16_at(mem.global(0x0E63_A808))?;
    if id != 0 {
        // The job table persists across frames. Acquire the current 48-byte
        // array span and its rotation uses at resolve, never in the table.
        let image = env.image;
        tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::NativeBuffer(Arc::new(move ||
            crate::startup_mode2_geometry::instance_records(image, device)
        )))?;
    }
    Ok(Some(id))
}

fn update_constants(mem: &ImageMemory, tables: &mut BindTables) {
    // 02349972..9988. These are CPU producers in the executing image.
    // The staged code differs from retail only at the guest TLS loads.
    // All renderer-context stores are conditional dirty-bit updates.
    // 00923DD0 consumes multiple lanes of XMM0, not just its low float.
    // SAFETY: called on the active title worker with the mapped retail
    // image, title TLS and stack cookie. Each call uses the SysV ABI.
    unsafe {
        let scale: unsafe extern "sysv64" fn(f32) = std::mem::transmute(mem.global(0x0164_BE20));
        let frame: unsafe extern "sysv64" fn() = std::mem::transmute(mem.global(0x0164_9DC0));
        scale(1.0);
        frame();
        core::arch::asm!(
            "vxorps xmm0, xmm0, xmm0",
            "call {update}",
            update = in(reg) mem.global(0x0092_3DD0),
            clobber_abi("sysv64"),
        );
    }
    tables.mark_frame_dirty();
}

pub(super) fn publish_rdp(mem: &mut ImageMemory, tls: usize, tables: &mut BindTables) -> Result<()> {
    super::water_rdp::prefix(mem, tls, tables)?;
    super::water_rdp_constants::publish(mem, tls, tables)?;
    super::water_rdp_wrapper::publish(mem, tls, tables)?;
    Ok(())
}

pub(super) fn publish(
    mem: &mut ImageMemory,
    env: JobEnv,
    tables: &mut BindTables,
    device: ash::vk::Device,
    callback: usize,
    declare: &mut dyn sv_frame::frame_graph::ResourceDeclare,
) -> Result<()> {
    ensure!(callback == mem.global(0x0234_9700), "unowned rotating row 22 callback {callback:#x}");
    instances(mem, env, tables, device)?;
    update_constants(mem, tables);
    // 023499A5..99F8. This job already has its graphics tables, so
    // use them directly in place of caching a console context wrapper.
    let key = |va| -> Result<u32> {
        let owner = mem.global_ptr(va)?;
        ensure!(owner != 0, "row 22 missing key owner {va:08X}");
        mem.u32_at(owner + 0xc)
    };
    let active = key(0x0BEF_FF98)?;
    let shared = active == key(0x0BF6_DD38)? || active == key(0x0BED_1C68)?
        || active == key(0x0D65_C1D0)?;
    if shared {
        publish_rdp(mem, env.tls, tables)?;
    }
    // 023499FD runs on both paths. The original CPU writer only uses
    // cosf/tanf and conditional context dirty stores. TLS is staged.
    unsafe {
        let constants: unsafe extern "sysv64" fn() = std::mem::transmute(mem.global(0x0164_8150));
        constants();
    }
    tables.mark_frame_dirty();
    super::water_row_resources::publish(mem, tables)?;
    let lane = LaneSlot::read(mem, env.tls)?.slot();
    super::water_geometry_rows::publish(mem, tables, lane)?;
    super::water_scene_rows::publish(mem, tables)?;
    super::water::scene_selection(mem, env.tls, tables)?;
    super::water_frame_array::publish(mem, tables, declare)?;
    crate::native_geometry::mesh_route::publish_top_down_frame(mem, env.image, tables)?;
    super::water_scene_inputs::publish(mem, tables)?;
    publish_rdp(mem, env.tls, tables)?;
    super::water_rdp::buffers(mem, env.tls, tables)?;
    super::water_rdp_wrapper::publish_extended(mem, env.tls, tables, false)?;
    // First issuing site. The outer callback publishes the same slots
    // again after the rest of 02349940 completes.
    super::water_row_textures::bind(mem, env.tls, tables)?;
    super::water_row_frame::publish(env.image, mem, env.tls, tables)?;
    super::water_row_history::publish(mem, env.tls, tables)?;
    super::water::bind_row(mem, env.tls, tables)?;
    super::water_row_grid::publish(mem, env.tls, tables)?;
    super::water_row_history::finish(mem, env.tls, tables)?;
    publish_views(mem, tables)?;
    super::water_row_temporal::publish(mem, tables)?;
    // Both 02349FC5 and 0234A02B use the worker lane (without stack depth).
    // The title builds constants from the active view and its temporal bank.
    // 02557720..02559D46 has only conditional dirty stores through renderer
    // contexts. The staged code redirects guest TLS and keeps CPU work intact.
    let lane = mem.u8_at(env.tls - crate::native_geometry::title_mem::tls::LANE)?;
    let owner = mem.global_ptr(0x0D65_C1D0)?;
    ensure!(owner != 0, "missing row 22 temporal camera");
    let view = owner + usize::from(lane) * 0x730 + 0x7C0;
    // SAFETY: active retail worker, mapped view and title TLS, SysV ABI.
    unsafe {
        let update: unsafe extern "sysv64" fn(usize) = std::mem::transmute(mem.global(0x0255_7720));
        update(view);
    }
    tables.mark_frame_dirty();
    let bind = |t: &mut BindTables, semantic, texture| -> Result<()> {
        ensure!(texture != 0, "missing row 22 texture at {semantic:08X}");
        let record = mem.u64_at(texture + 0x28)? as usize;
        t.bind(Route::Graphics, SlotClass::C0, mem.u16_at(mem.global(semantic))?, Bound::record(record))?;
        Ok(())
    };
    bind(tables, 0x0C03_6AB4, mem.global_ptr(0x0B5E_8ED0)?)?;
    publish_frame_records(mem, env.image, env.tls, tables)?;
    super::water_row_ripple::publish(mem, env.tls, tables)?;
    publish_geometry(mem, env.image, tables)?;
    super::water_row_tail::publish(mem, env.tls, tables)
}

fn publish_frame_records(mem: &dyn TitleMemory, image: usize, tls: usize, tables: &mut BindTables) -> Result<()> {
    use sv_frame::startup_frame_record_buffer as records;
    use crate::startup_reader_chokes::NativeBinding;
    let shell = mem.global_ptr(0x0B53_6598)?;
    if shell == 0 { return Ok(()); }
    let id = mem.u16_at(mem.global(0x0C03_69F6))?;
    if id == 0 { return Ok(()); }
    let slot = super::water_inputs::rotation_index(mem, tls, shell, false)?;
    let value = match records::frame_record_ticket(image, shell, slot)? {
        Some(ticket) => Bound::NativeBuffer(Arc::new(move || {
            let buffer = ticket.acquire()?;
            Ok(NativeBinding::Buffer {
                owner: "frame records",
                buffer: buffer.handle(),
                offset: 0,
                range: records::BYTES as u64,
                shader_offset: 0,
                element_stride: Some(records::STRIDE),
                format: None,
                lease: buffer,
            })
        })),
        None => {
            let texture = mem.u64_at(shell + 8 * slot)? as usize;
            ensure!(texture != 0, "missing foreign frame record {shell:#x} slot {slot}");
            Bound::record(mem.u64_at(texture + 0x28)? as usize)
        }
    };
    tables.bind(Route::Graphics, SlotClass::C0, id, value)?;
    Ok(())
}

// 064D3BB3/3BC6 publish 7B09BD38 and 95557B50. The console descriptor
// covers a legacy pool and both banks. Native geometry and material
// owners select their own spans (model_material::claim_record, geometry_views)
// before ordinary binding. Never expose the entire arena as one storage view.
fn publish_geometry(mem: &dyn TitleMemory, image: usize, tables: &mut BindTables) -> Result<()> {
    use crate::startup_geometry_arena::RangeBank;
    let read = mem.u16_at(mem.global(0x0E63_9F64))?;
    let write = mem.u16_at(mem.global(0x0E63_9F66))?;
    if read == 0 && write == 0 { return Ok(()); }
    let arena = crate::startup_mode2_geometry::mode2_geometry(image)
        .context("missing row 22 mode-two geometry generation")?;
    let banks = [RangeBank::First, RangeBank::Second].map(|b| arena.capacity(b));
    let prefix_bytes = u64::from(mem.u32_at(mem.global(0x0E3B_EDA8))?);
    let generation = arena.generation();
    for (class, id, writable) in [(SlotClass::C0, read, false), (SlotClass::C12, write, true)] {
        tables.bind(Route::GraphicsOnly, class, id, Bound::GeometryStorage {
            generation, prefix_bytes, banks, writable,
        })?;
    }
    sv_core::startup_guard_log::observe_once("row 22 geometry storage", generation, ||
        format!("read={read:#x} write={write:#x} generation={generation} prefix={prefix_bytes:#x} banks={banks:x?}"));
    Ok(())
}

// 02349EF0..02349F68. The first store has its own graphics context.
// 00928100, 0092A980 and 00929D80 publish to both active domains.
fn publish_views(mem: &mut dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    let serial = mem.u32_at(mem.global(0x0E76_AC84))?;
    mem.put_u32(mem.global(0x0C16_1A40), serial)?;
    let id = mem.u16_at(mem.global(0x0BE8_5DCA))?;
    if id != 0 {
        let texture = mem.global_ptr(0x0C16_1A38)?;
        ensure!(texture != 0, "missing row 22 frame texture");
        let record = mem.u64_at(texture + 0x28)? as usize;
        tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(record))?;
    }
    for i in [0u32, 1, 2, 4, 5] {
        let wrapper = mem.global_ptr(0x0BF1_A518 + i * 8)?;
        ensure!(wrapper != 0, "missing row 22 view wrapper {i}");
        let texture = mem.u64_at(wrapper + 8)? as usize;
        let record = if texture == 0 { 0 } else { mem.u64_at(texture + 0x28)? as usize };
        let id = mem.u16_at(mem.global(0x0C03_69DC + 2 * i))?;
        tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(record))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    #[test]
    fn only_a_requested_lane_publishes_the_deferred_instance_owner() -> Result<()> {
        let env = JobEnv { image: 1, tls: 0x10000 };
        let mut mem = FakeMemory::default();
        mem.put_u8(env.tls - tls::LANE, 2)?;
        mem.put_u8(env.tls - tls::STACK, 1)?;
        let flag = mem.g(0x0E63_A7E0) + 3;
        let mut tables = BindTables::new(true);
        let mut run = |mem: &mut FakeMemory| instances(mem, env, &mut tables, ash::vk::Device::null());
        mem.put_u8(flag, 2)?;
        assert_eq!(run(&mut mem)?, None);
        assert_eq!(mem.u8_at(flag)?, 2);
        mem.put_u8(flag, 1)?;
        assert_eq!(run(&mut mem)?, Some(0));
        assert_eq!(mem.u8_at(flag)?, 0);
        mem.put_u8(flag, 1)?;
        mem.write(mem.g(0x0E63_A808), &9u16.to_le_bytes())?;
        assert_eq!(run(&mut mem)?, Some(9));
        assert_eq!(run(&mut mem)?, None);
        assert!(matches!(tables.domain(false).unwrap().get(SlotClass::C0, 2), Some(Bound::NativeBuffer(_))));
        assert!(matches!(tables.domain(true).unwrap().get(SlotClass::C0, 2), Some(Bound::Null)));
        Ok(())
    }
}
