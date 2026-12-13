//! Main view 0369F423..0369F558, mode 3 of 0195B800 and 062DC700.
use super::{
    job::log_once,
    services::{ArenaBindTables, ArenaConstantRing, JobEnv},
    water, water_patch_camera, water_patch_constants, water_row_grid,
};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_rotating_rows::Wrapper,
    startup_boundary_frame_flush::{FlushCells, replay_frame_flush},
};
use anyhow::{Context, Result, ensure};
use sv_frame::frame_graph::{JobCtx, JobServices};
use sv_prim::bind_tables::{Route, SlotClass, publish_transient};

pub(super) fn flush(env: JobEnv, tables: &mut sv_prim::bind_tables::BindTables) {
    // SAFETY: active T0 worker owns the rotating bank through this call.
    unsafe {
        replay_frame_flush(&FlushCells::from_image(env.image), env.tls);
    }
    tables.mark_frame_dirty();
}

pub(super) fn prepare(m: &mut ImageMemory, env: JobEnv, ctx: &mut JobCtx<'_>) -> Result<usize> {
    let JobServices {
        binds,
        constants,
        declare,
    } = &mut ctx.services;
    let binds = binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("viewport bind tables")?;
    let ring = constants
        .as_deref_mut()
        .and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>())
        .context("viewport ring")?;
    let accesses = declare.as_deref_mut().context("viewport declarations")?;
    flush(env, &mut binds.tables);
    water::bind_row22(
        m,
        env,
        &mut binds.tables,
        ring.device.handle(),
        accesses,
        Wrapper::Rows1208090,
    )?;
    let view = m.global_ptr(0x0BF6_9330)?;
    // 0195BDF1 reads the view unconditionally even though the later
    // color selection passes a count based on its presence.
    ensure!(
        view != 0,
        "row 19 missing BF69330 viewport dimensions at 0195BDF1"
    );
    Ok(view)
}

fn registered(m: &dyn TitleMemory, root: usize) -> Result<bool> {
    Ok(root != 0 && m.u16_at(root + 0x12)?.wrapping_sub(1) < m.u16_at(m.global(0x0E7B_BC50))?)
}

fn downstream(m: &dyn TitleMemory) -> Result<bool> {
    Ok(m.u8_at(m.global(0x0BF5_F4DC))? == 1
        && m.u8_at(m.global(0x0BF5_F4DE))? & 1 != 0
        && m.f32_at(m.global(0x0BF5_F4F0))? < 1.)
}

pub(super) fn finish(m: &dyn TitleMemory, view: usize, ctx: &mut JobCtx<'_>) -> Result<()> {
    if downstream(m)? {
        let root = m.u64_at(view + 8)? as usize;
        if registered(m, root)? {
            ctx.declare()?
                .declare_title(0, root as u64, 0xffff_ffff_ffff, 0x83)?;
        }
    }
    Ok(())
}

pub(super) fn execute(
    m: &ImageMemory,
    env: JobEnv,
    ctx: &mut JobCtx<'_>,
    view: usize,
    active: usize,
    frame: sv_frame::FrameGeneration,
) -> Result<()> {
    let root = m.u64_at(view + 8)? as usize;
    if registered(m, root)? {
        ctx.declare()?
            .declare_title(0, root as u64, m.u64_at(view + 0x18)?, 0x9d)?;
    }
    let table = m.global_ptr(0x0BF6_3EE0)?;
    let receiver = m.global_ptr(0x0BF6_8970)?;
    ensure!(
        table != 0 && receiver != 0,
        "missing water grid receiver or table"
    );
    let callback = m.u64_at(table + 0x90)? as usize;
    ensure!(
        callback == m.global(0x062D_C700),
        "unowned viewport water callback {callback:#x}"
    );
    let reads = water_row_grid::declare(m, env.tls, |key, range, kind| {
        ctx.declare()?.declare_title(0, key, range, kind)
    })?;
    let (binds, ring) = super::job::services(ctx).context("water viewport bindings")?;
    let tables = &mut binds.tables;
    let slot = m.u16_at(m.global(0x0B3D_39C2))?;
    if slot != 0 {
        let constants = water_patch_constants::viewport(m, water_patch_camera::source(m)?, active)?;
        publish_transient(
            tables,
            Route::GraphicsOnly,
            &mut ring.ring,
            slot,
            constants.map(u32::to_le_bytes).as_flattened(),
        )?;
    }
    // Both calls are enabled at 0195C04C. 062CFCBA and 062DAEAC
    // independently select work. No draw or clear is implied by selection.
    let optional = m.u32_at(receiver + 0x1c)?;
    let queued = m.u32_at(receiver + 0x108)?;
    let attachment = sv_prim::startup_prim_keyedtarget::color_attachment(env.image, root, view)?;
    log_once("water-viewport", || {
        format!(
            "row 19 grid mode=3 reads={reads} view={view:#x} root={root:#x} keyed={} optional={optional} queued={queued}",
            attachment.is_some()
        )
    });
    if optional != 0 {
        super::water_ortho::record(
            m,
            env,
            ctx,
            frame,
            receiver,
            view,
            optional,
            attachment.context("missing orthographic water attachment")?,
        )
        .with_context(|| format!("mode 9 optional={optional} queued={queued}"))?;
    }
    ensure!(
        queued == 0,
        "mode 10 062DAE60 queued={queued}, material=062C8590"
    );
    let (binds, _) = super::job::services(ctx).context("water viewport cleanup")?;
    let tables = &mut binds.tables;
    // Empty queue still releases the per-item constant, then the pass block.
    for id in [m.u16_at(m.global(0x0B3D_3AE6))?, slot] {
        if id != 0 {
            tables.bind_null(Route::GraphicsOnly, SlotClass::C3, id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn viewport_followup_obeys_mode_flags_and_ordered_comparison() -> Result<()> {
        let mut m = FakeMemory::default();
        for (mode, flags, value, want) in [
            (1, 3, 0.5, true),
            (2, 1, 0., false),
            (1, 2, 0., false),
            (1, 1, 1., false),
            (1, 1, f32::NAN, false),
        ] {
            m.put_u8(m.g(0x0BF5_F4DC), mode)?;
            m.put_u8(m.g(0x0BF5_F4DE), flags)?;
            m.put_f32(m.g(0x0BF5_F4F0), value)?;
            assert_eq!(downstream(&m)?, want);
        }
        Ok(())
    }
}
