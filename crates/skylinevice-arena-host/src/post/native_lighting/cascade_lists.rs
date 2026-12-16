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
use anyhow::{Context, Result, ensure};
use sv_frame::{frame_graph::JobCtx, renderer_context, thread_render_state};

// 0644F972 loads the slice rectangle before the full-target setup. The
// second publication at 0644FB62 replaces that setup before the list runs.
pub(super) fn viewport(m: &mut dyn TitleMemory, camera: usize) -> Result<()> {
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
    crate::native_geometry::depth_lists::cascade_draw::validate_targets(targets)?;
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
                    let batch = super::cascade_proxy::prepare(
                        ctx,
                        m,
                        func,
                        obj,
                        params,
                        projection.as_ref(),
                    )
                    .with_context(|| format!("cascade proxy {obj:#x}"))?;
                    let mut packets = Vec::new();
                    for work in batch {
                        let models = match work {
                            super::cascade_proxy::Work::Components(models) => models,
                            super::cascade_proxy::Work::Instances(array) => {
                                crate::native_geometry::depth_lists::draw_break::skipped(
                                    "MV-07 array",
                                    slice,
                                    || {
                                        format!(
                                            "MV-07 slice={slice} skipped unimplemented instance draw {array:x?}"
                                        )
                                    },
                                );
                                continue;
                            }
                            super::cascade_proxy::Work::Ranges { item, count, .. } => {
                                crate::native_geometry::depth_lists::draw_break::skipped(
                                    "MV-07 range",
                                    slice,
                                    || {
                                        format!(
                                            "MV-07 slice={slice} proxy={obj:#x} skipped unimplemented range item={item} count={count}"
                                        )
                                    },
                                );
                                continue;
                            }
                        };
                        for (model, draws) in models {
                            let mut draws = draws.with_context(|| {
                                format!("cascade proxy {obj:#x} item {}", model.item)
                            })?;
                            // Every pass updates inherited controls, even if its own
                            // pipeline is unavailable. Filter only after that update.
                            let failures = draws.pipelines(&mut fixed, targets)?;
                            for (index, packet) in draws.packets.into_iter().enumerate() {
                                if packet.program.is_some()
                                    && packet.pipeline.is_some()
                                    && packet.storage.is_some()
                                {
                                    packets.push(packet);
                                } else {
                                    let name = &packet.plan.name;
                                    let pass = packet.plan.pass_ordinal;
                                    let failure = failures.get(&index);
                                    // Keep the key stable across frame-specific binding details.
                                    let cause = failure.map(|error| {
                                        let label = error.to_string();
                                        label.split_whitespace().take(2).collect::<Vec<_>>().join(" ")
                                    });
                                    crate::native_geometry::depth_lists::draw_break::skipped(
                                        "MV-07 pass",
                                        ("cascade-skip", slice, name, pass, cause),
                                        || {
                                            let reason = failure
                                                .map(|error| format!("{error:#}"))
                                                .unwrap_or_else(|| "incomplete cascade packet".into());
                                            format!(
                                                "MV-07 slice={slice} proxy={obj:#x} item={} skipped draw {name} pass={pass} program={} pipeline={} storage={} reason={reason}",
                                                model.item,
                                                packet.program.is_some(),
                                                packet.pipeline.is_some(),
                                                packet.storage.is_some()
                                            )
                                        },
                                    );
                                }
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

    if alternate {
        let mut count = 4i32;
        for off in [0x49e0, 0x49d8, 0x49dc] {
            count = count.min(t.u32(Addr::Ptr(view + off))? as i32);
        }
        if count != 0 {
            alternate_batch(ctx, &mut m, view as usize, count, state)?;
        }
    }
    drop(scope);
    Ok(())
}

// 06451CDD..1D36 and 06452180..2197. The view supplies a packed
// 48-bit range only for the subresource class.
fn particle_read(m: &dyn TitleMemory) -> Result<Option<(u64, u64)>> {
    let wrapper = m.u64_at(m.global(0xe77cc00))? as usize;
    ensure!(wrapper != 0, "missing particle wrapper");
    let srv = m.u64_at(wrapper + 0x28)? as usize;
    ensure!(srv != 0, "missing particle SRV");
    let key = m.u64_at(srv + 8)? as usize;
    ensure!(key != 0, "missing particle resource");
    if m.u16_at(key + 0x12)?.wrapping_sub(1) >= m.u16_at(m.global(0xe7bbc50))? {
        return Ok(None);
    }
    let range = if m.u16_at(key + 0x10)? & 0x1f80 == 0x980 {
        u64::from(m.u32_at(srv + 0x12)?) | (u64::from(m.u16_at(srv + 0x16)?) << 32)
    } else {
        0xffff_ffff_ffff
    };
    Ok(Some((key as u64, range)))
}

fn alternate_batch(
    ctx: &mut JobCtx<'_>,
    m: &mut dyn TitleMemory,
    view: usize,
    count: i32,
    state: usize,
) -> Result<()> {
    use crate::native_renderer_context::{CameraCells, set_frame_context_float};
    use crate::startup_output::startup_ptx_prerender::startup_ptx_mask;
    let env = services::job_env()?;
    let tls = env.tls;
    let declaration = particle_read(m);
    let (lane, handles, systems) = startup_ptx_mask::cascade_systems(m, tls)
        .with_context(|| format!("0260D3F0 alternate cameras={count} SRV={declaration:?}"))?;
    let declaration = declaration?;
    let camera = view + 0xed0;
    job::cascade_camera(ctx, view, camera)?;
    viewport(m, camera)?;
    let saved = m.u32_at(tls - 0xa3c)?;
    let tid = m.u8_at(tls - 0x144)? as usize;
    let cells = CameraCells::from_image(env.image);
    let result = (|| -> Result<()> {
        m.put_u32(tls - 0xa3c, 1)?;
        let mut out = 0;
        // SAFETY: the render-state scope and job segment remain active.
        let code = unsafe {
            skylinevice_rotating_rows_bind_1208090(env.image, state, 6, saved as usize, &mut out)
        };
        ensure!(
            code == Code::Return as u64,
            "alternate rotating row status {code}"
        );
        ctx.sync_deferred();
        m.put_u32(tls - 0xd44, 5)?;
        m.put_u8(tls - 0x1308, 0x1e)?;
        m.put_u8(tls - 0x148, m.u8_at(tls - 0x148)? | 1)?;
        m.put_u8(tls - 0x158, 1)?;
        m.put_u8(m.global(0xe7908a0) + tid, 1)?;
        m.put_u8(m.global(0xcdc7a0c), 0)?;
        let scale = m.f32_at(m.global(0x9c7e4ac))?;
        for i in (0..16).step_by(4) {
            let v = m
                .f32_at(m.global(0xd51ba60) + i)?
                .mul_add(scale, m.f32_at(camera + 0xf0 + i)?);
            m.put_f32(m.global(0xe7908b0) + tid * 16 + i, v)?;
        }
        let flag = m.f32_at(m.global(0x9c7c28c))? > m.f32_at(m.global(0xc16087c))?;
        let value = m.f32_at(m.global(0xd79bf04))?;
        // SAFETY: 0260C740 updates A284 and dirty masks using the title TLS.
        // No driver call or particle callback is reached by this setter.
        unsafe {
            let set: extern "sysv64" fn(u32, u32) = std::mem::transmute(m.global(0x260c740));
            set(u32::from(flag), 0x1fff);
            set_frame_context_float(&cells, tls, 0xc, value, "0260E610");
        }
        if let Some((key, range)) = declaration {
            ctx.declare()?.declare_title(0, key, range, 0x83)?;
        }
        let mut selected = Vec::new();
        for system in &systems {
            // 0260D4E5..D51A passes a stack copy of the title predicate.
            // 081D37E0 reads the phase, mask and system lane before the
            // camera packet is needed by the first particle producer.
            let mut predicate = [0usize; 4];
            for (i, slot) in predicate.iter_mut().enumerate() {
                *slot = m.u64_at(m.global(0xe790680) + i * 8)? as usize;
            }
            if predicate[0] | predicate[2] != 0 {
                ensure!(predicate[3] != 0, "missing particle predicate adapter");
                // SAFETY: the title registers a sysv64 predicate adapter at
                // +18h, invoked synchronously on the current system record.
                let accept: extern "sysv64" fn(*mut usize, usize) -> u8 =
                    unsafe { std::mem::transmute(predicate[3]) };
                if accept(predicate.as_mut_ptr(), *system) == 0 {
                    continue;
                }
            }
            let current = m.u64_at(m.global(0xe791228))? as usize;
            let row = *system + usize::from(m.u8_at(current + 1)?) * 0x1e0;
            // 06451C07 selects the non-null camera-packet arm at 0260D552.
            if m.u8_at(row + 0xe37)? == 0 && m.u8_at(row + 0xe36)? & 8 == 0 {
                selected.push(*system);
            }
        }
        ensure!(
            selected.is_empty(),
            "0260D584 particle producers cameras={count} lane={lane} handles={handles} selected={selected:x?} pre={:x?} SRV={declaration:?}",
            m.u64_at(m.global(0xe7905a0))
        );
        Ok(())
    })();
    // The empty and fully filtered visits share the 06451E11 cleanup.
    unsafe { set_frame_context_float(&cells, tls, 0xc, 1., "0260E610") };
    m.put_u8(m.global(0xe7908a0) + tid, 0)?;
    m.put_u8(tls - 0x158, 0)?;
    m.put_u8(tls - 0x148, m.u8_at(tls - 0x148)? & !1)?;
    m.put_u32(tls - 0xd44, 0)?;
    m.put_u8(tls - 0x1308, 1)?;
    m.put_u64(tls - 0x150, 0)?;
    m.put_u32(tls - 0xa3c, saved)?;
    m.put_u64(tls - 0x20, 0)?;
    ctx.sync_deferred();
    if let Some(binds) = ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<services::ArenaBindTables>())
    {
        binds.tables.mark_frame_dirty();
    }
    result?;
    super::log_once("cascade-particles", || {
        format!(
            "MV-07 alternate cameras={count} lane={lane} handles={handles} selected=0 SRV={declaration:?}"
        )
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn alternate_resource_checks_capacity_before_selecting_range() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0xe77cc00), 0x10000)?;
        m.put_u64(0x10028, 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u32(m.g(0xe7bbc50), 2)?;
        m.put_u64(0x20012, 0xabcd_1234_5678_90ab)?;
        for id in [0u32, 3] {
            m.put_u32(0x30010, (id << 16) | 0x980)?;
            assert_eq!(particle_read(&m)?, None);
        }
        m.put_u32(0x30010, 0x20000)?;
        assert_eq!(particle_read(&m)?, Some((0x30000, 0xffff_ffff_ffff)));
        m.put_u32(0x30010, 0x20980)?;
        assert_eq!(particle_read(&m)?, Some((0x30000, 0x1234_5678_90ab)));
        Ok(())
    }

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
