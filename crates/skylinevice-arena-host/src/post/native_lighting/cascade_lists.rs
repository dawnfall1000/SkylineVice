//! MV-07 shared bindings and primary camera/list pairs before 06450485.
use super::{
    cascade_selection,
    title::{Addr, TitleRead},
};
use crate::native_geometry::{
    list_run,
    title_mem::{ImageMemory, TitleMemory},
};
use crate::native_mainview::{job, services};
use crate::native_rotating_rows::{Code, skylinevice_rotating_rows_bind_1208090};
use anyhow::{Context, Result, bail, ensure};
use sv_frame::{frame_graph::JobCtx, renderer_context, thread_render_state};

// 0644F972 loads the slice rectangle before the full-target setup. The
// second publication at 0644FB62 replaces that setup before the list runs.
fn viewport(m: &mut dyn TitleMemory, camera: usize) -> Result<()> {
    let mut rect = [0i32; 4];
    for (i, v) in rect.iter_mut().enumerate() {
        let f = m.f32_at(camera + 0x750 + 4 * i)?;
        *v = if (-2147483648.0..2147483648.0).contains(&f) {
            f as i32
        } else {
            i32::MIN
        };
        m.put_f32(camera + 0x718 + 4 * i, *v as f32)?;
    }
    let [x, y, w, h] = rect.map(|v| (v as f32 + 0.5) as i32);
    for (at, row) in [
        (0x200, [(w >> 1) as f32, 0., 0., 0.]),
        (0x210, [0., (h.wrapping_neg() >> 1) as f32, 0., 0.]),
        (
            0x230,
            [
                x.wrapping_add(w >> 1) as f32,
                y.wrapping_add(h >> 1) as f32,
                0.,
                1.,
            ],
        ),
    ] {
        for (i, v) in row.into_iter().enumerate() {
            m.put_f32(camera + at + 4 * i, v)?;
        }
    }
    m.put_f32(camera + 0x728, 0.)?;
    m.put_f32(camera + 0x72c, 1.)
}

pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    view: u64,
    cascades: u32,
    alternate: bool,
    targets: &[(u64, crate::startup_reader_chokes::NativeBinding)],
) -> Result<()> {
    let env = services::job_env()?;
    let mut m = ImageMemory::live()?;
    let tls = env.tls;
    let selected = (0..cascades)
        .map(|slice| cascade_selection::select(t, view, slice))
        .collect::<Vec<_>>();
    job::cascade_resources(ctx)
        .with_context(|| format!("0164DB80 cascade resources for {selected:?}"))?;
    let rows = selected.into_iter().collect::<Result<Vec<_>>>()?;
    super::log_once("cascade-lists", || {
        format!("MV-07 0164DB80 published, primary {rows:?} alternate={alternate}")
    });
    let scope = if thread_render_state::current().is_none() {
        Some(thread_render_state::enter(
            env.image,
            tls,
            renderer_context::thread_context_id(),
        )?)
    } else {
        None
    };
    let state = thread_render_state::current().context("cascade render state")?;
    let lane = m.u8_at(tls - 0x144)? as usize;
    let mut pending = Vec::new();
    for (slice, row) in rows.iter().enumerate() {
        let camera = usize::try_from(row.camera)?;
        let projection = job::cascade_camera(ctx, view as usize, camera)?;
        viewport(&mut m, camera)?;
        // Both CPU functions run on the title thread under the native state scope.
        // 011E66E0 updates the slice fields. 011F1370 takes the zero in XMM0.
        unsafe {
            let select: extern "sysv64" fn(usize, u32) = std::mem::transmute(m.global(0x011e66e0));
            select(view as usize, slice as u32);
        }
        m.put_u64(tls - 0xe8, 0)?;
        let mode = 4u32.wrapping_sub(m.u8_at(tls - 0x1323)? as u32);
        m.put_u32(tls - 0x12d0, mode)?;
        let tier = m.u8_at(state + 0x125d2)?;
        let selected = m.u32_at(m.global(0x0be85dd8))? as i32;
        m.put_u8(state + 0x125d1, 0)?;
        m.put_u8(
            state + 0x125d2,
            if selected < 0 { 2 } else { selected as u8 },
        )?;
        let result = (|| -> Result<()> {
            let mut out = 0;
            let code = unsafe {
                let set: extern "sysv64" fn(f32) = std::mem::transmute(m.global(0x011f1370));
                set(0.);
                skylinevice_rotating_rows_bind_1208090(env.image, state, 6, 0, &mut out)
            };
            ensure!(
                code == Code::Return as u64,
                "cascade rotating row 6 status {code}"
            );
            ctx.sync_deferred();
            // The original record also lives on the stack, borrowed synchronously
            // by each proxy. No title pointer survives this call.
            #[repr(align(16))]
            struct Record([u8; list_run::RECORD_BYTES]);
            let mut storage = Record([0; list_run::RECORD_BYTES]);
            let rec = storage.0.as_mut_ptr() as usize;
            let mut seed = [0; 16];
            m.read(m.global(0x09ab6910), &mut seed)?;
            list_run::init_record(&mut m, rec, 0, seed)?;
            m.put_u64(rec, m.global(0x06452660) as u64)?;
            let command = *ctx.segment().context("missing cascade list segment")?;
            let mut raw = [0f32; 6];
            for (i, d) in raw.iter_mut().enumerate() {
                *d = m.f32_at(camera + 0x718 + 4 * i)?;
            }
            let mut fixed =
                crate::native_geometry::depth_lists::cascade_material::SliceState::read(&m, state)?;
            list_run::run_cascade(
                &mut m,
                tls,
                row.list as usize,
                rec,
                ctx.key.job_type,
                row.index,
                slice as u32,
                |m, func, obj, params| {
                    let result = super::cascade_proxy::prepare(
                        ctx,
                        m,
                        func,
                        obj,
                        params,
                        projection.as_ref(),
                    );
                    match result {
                        Ok(batch) if batch.is_empty() => (),
                        Ok(mut batch) => {
                            for work in &mut batch {
                                if let super::cascade_proxy::Work::Components(models) = work {
                                    for (_, draws) in models {
                                        if let Ok(draws) = draws {
                                            draws.pipelines(&mut fixed, targets);
                                        }
                                    }
                                }
                            }
                            let complete = batch.iter().all(|work| {
                                let super::cascade_proxy::Work::Components(models) = work else {
                                    return false;
                                };
                                models.iter().all(|(_, result)| {
                                    result.as_ref().is_ok_and(|draws| {
                                        draws.packets.iter().all(|p| {
                                            p.pipeline.is_some() && p.storage.is_some()
                                        })
                                    })
                                })
                            });
                            if !complete || !pending.is_empty() {
                                pending.push(format!("slice {slice} {batch:x?}"));
                            } else {
                                let mut packets = Vec::new();
                                for work in batch {
                                    if let super::cascade_proxy::Work::Components(models) = work {
                                        for (_, draws) in models {
                                            packets.extend(draws?.packets);
                                        }
                                    }
                                }
                                if !packets.is_empty() {
                                    let (draws, groups) =
                                        crate::native_geometry::depth_lists::cascade_draw::record(
                                            env.image,
                                            command,
                                            &mut packets,
                                            targets,
                                            raw,
                                        )?;
                                    super::log_once("cascade-components-recorded", || {
                                        format!(
                                            "MV-07 cascade slice={slice} component draws={draws} groups={groups} recorded, submission pending"
                                        )
                                    });
                                }
                            }
                        }
                        Err(e) => pending.push(format!("slice {slice} proxy {obj:#x} {e:#}")),
                    }
                    Ok(())
                },
            )?;
            ctx.sync_deferred();
            Ok(())
        })();
        m.put_u8(tls - 0x10c4, 0)?;
        m.put_u8(state + 0x125d1, 0)?;
        m.put_u8(state + 0x125d2, tier)?;
        m.put_u64(tls - 0xe8, 0)?;
        m.put_u8(m.global(0x0be85b68) + 4 * lane, 0)?;
        result.with_context(|| format!("cascade {slice} mode {mode} {row:?}"))?;
    }
    if m.u8_at(state + 0x1222c)? == 1 {
        m.put_u8(state + 0x1222c, 0)?;
    }
    drop(scope);
    if !pending.is_empty() {
        let reason = format!("cascade proxy operations require native recording {pending:?}");
        // The guest exits immediately on this refusal. Bypass the buffered relay.
        sv_core::startup_guard_log::log_now(&reason);
        anyhow::bail!(reason);
    }
    if alternate {
        let mut count = 4i32;
        for off in [0x49e0, 0x49d8, 0x49dc] {
            count = count.min(t.u32(Addr::Ptr(view + off))? as i32);
        }
        if count != 0 {
            bail!(
                "MV-07 primary lists {rows:?} processed, 064504CB alternate camera batch count={count} requires 0260D3F0 at 06451D3E"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn slice_rectangle_replaces_whole_view_and_preserves_input() -> Result<()> {
        let mut m = FakeMemory::default();
        let c = 0x30000;
        for (i, v) in [5.75, 9.25, 101.75, 71.5].into_iter().enumerate() {
            m.put_f32(c + 0x750 + 4 * i, v)?;
        }
        viewport(&mut m, c)?;
        for (offset, value) in [
            (0x718, 5.),
            (0x71c, 9.),
            (0x720, 101.),
            (0x724, 71.),
            (0x728, 0.),
            (0x72c, 1.),
            (0x200, 50.),
            (0x214, -36.),
            (0x230, 55.),
            (0x234, 44.),
            (0x750, 5.75),
        ] {
            assert_eq!(m.f32_at(c + offset)?, value);
        }
        Ok(())
    }
}
