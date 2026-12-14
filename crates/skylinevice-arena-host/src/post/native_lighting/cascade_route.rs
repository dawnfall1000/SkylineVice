//! MainView 0369F5F1..0369F978. The early scene slot follows the worker,
//! while the cascade camera always tests the opposite slot.
use super::title::{Addr, LightingSnapshot, LiveTitle, TitleRead, scene_flags_va};
use crate::{native_mainview::services, startup_output::startup_ptx_prerender as particles};
use anyhow::{Context, Result, ensure};
use sv_frame::frame_graph::JobCtx;

#[derive(Debug, PartialEq, Eq)]
struct Plan {
    prepare_rt: bool,
    build_particles: bool,
    visit_early: bool,
    camera: bool,
}

fn plan(aux: bool, rt: bool, queued: bool, separate: bool, flags: u8, opposite: u32) -> Plan {
    // At 0369F886 r12b is overwritten with the auxiliary record predicate.
    // 0369F88F inverts it before the two independent branch decisions.
    let other_producer = rt && queued && separate;
    let missing_scene_work = flags & 3 != 3;
    let camera_path = aux && !missing_scene_work;
    Plan {
        prepare_rt: aux && separate,
        build_particles: aux && !other_producer,
        visit_early: !camera_path && (missing_scene_work || aux),
        camera: camera_path && opposite & 1 != 0,
    }
}

fn emitter_count(title: &dyn TitleRead) -> Result<u32> {
    let owner = title.u64(Addr::Global(0x0E79_1228))?;
    ensure!(owner != 0, "missing particle lane selector");
    let lane = title.u8(Addr::Ptr(
        owner.checked_add(1).context("particle selector")?,
    ))?;
    title.u32(Addr::Global(0x0CDC_6934 + 16 * u32::from(lane)))
}

// 03161FB0..2035 and 03163F12. The queued tail runs on the Job 82
// worker before the separate MainView cascade wait.
fn queued_tail(title: &dyn TitleRead, tls: usize) -> Result<bool> {
    use super::title::LASER_MANAGER_CELL;
    let mgr = title.u64(Addr::Global(LASER_MANAGER_CELL))?;
    if mgr == 0 {
        return Ok(false);
    }
    let scene = title.u64(Addr::Ptr(mgr + 8))?;
    if scene == 0 || title.u64(Addr::Ptr(scene))? == 0 {
        return Ok(false);
    }
    if title.u32(Addr::Ptr(mgr + 0xac))? | title.u32(Addr::Ptr(mgr + 0x9c))? == 0 {
        let nested = title.u64(Addr::Ptr(mgr + 0xd8))?;
        if nested == 0 || title.u32(Addr::Ptr(nested + 0x114))? == 0 {
            return Ok(false);
        }
    }
    if title.u8(Addr::Global(0x0CDC_79E0))? != 1 {
        return Ok(false);
    }
    let worker = title.u8(Addr::Ptr(
        tls.checked_sub(0xf0).context("particle TLS")? as u64
    ))? & 6
        != 0;
    let queue = if worker {
        title.u8(Addr::Global(0x0BF6_DD24))? & 4 != 0
    } else {
        title.u8(Addr::Global(0x0BF6_DD20))? & 4 != 0 && title.u8(Addr::Global(0x0E7B_BB11))? == 1
    };
    Ok(queue && title.u8(Addr::Global(0x0BDB_7AB2))? == 1)
}

pub(crate) fn record_queued(ctx: &mut JobCtx<'_>) -> Result<()> {
    let env = services::job_env()?;
    let title = LiveTitle { image: env.image };
    if !queued_tail(&title, env.tls)? {
        return Ok(());
    }
    ctx.select_range(52)?;
    record_particles(ctx, true)
}

fn record_particles(ctx: &mut JobCtx<'_>, queued: bool) -> Result<()> {
    let env = services::job_env()?;
    let command = *ctx.segment().context("particle prerender segment")?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.command == command && rec.key.is_some(),
            "particle recording changed"
        );
        Ok(())
    })?;
    particles::startup_ptx_begin::record(env.image, env.tls, usize::try_from(ctx.job.argument)?)?;
    if queued {
        super::cascade_access::publish(&LiveTitle { image: env.image })?;
    }
    Ok(())
}

pub(crate) fn begin(ctx: &mut JobCtx<'_>) -> Result<bool> {
    let env = services::job_env()?;
    let title = LiveTitle { image: env.image };
    let s = LightingSnapshot::capture(&title)?;
    let worker = title.u8(Addr::Ptr(
        env.tls.checked_sub(0xf0).context("worker TLS")? as u64
    ))? & 6
        != 0;
    let flags = title.u8(Addr::Global(scene_flags_va(
        s.scene_parity ^ u32::from(!worker),
    )))?;
    let rt = s.laser.scene && (s.laser.rt_bits != 0 || s.laser.secondary);
    let queued = title.u8(Addr::Global(0x0CDC_79E0))? == 1
        && if worker {
            title.u8(Addr::Global(0x0BF6_DD24))? & 4 != 0
        } else {
            title.u8(Addr::Global(0x0BF6_DD20))? & 4 != 0
                && title.u8(Addr::Global(0x0E7B_BB11))? == 1
        };
    let separate = title.u8(Addr::Global(0x0BDB_7AB2))? == 1;
    let p = plan(
        s.aux_record_ready,
        rt,
        queued,
        separate,
        flags,
        s.scene_flags,
    );
    super::log_once("row-pass-route", || {
        format!(
            "MV-07 aux={} rt={rt} worker={worker} queued={queued} separate={separate} flags={flags:#x} opposite={:#x} {p:?} emitters={:?} selectors={:?}",
            s.aux_record_ready,
            s.scene_flags,
            emitter_count(&title),
            [0x0CDC_6A8C, 0x0CDC_6A80, 0x0CDC_6A91].map(|cell| title.u8(Addr::Global(cell)))
        )
    });
    if p.prepare_rt {
        crate::native_mainview::rt_frame::consume(ctx)?;
    }
    if p.build_particles {
        record_particles(ctx, false)?;
    }
    if p.visit_early {
        super::cascade_access::record(&title).context("0369F90C early row-pass dependencies")?;
    }
    Ok(p.camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_register_order() {
        for mask in 0u32..256 {
            let aux = (mask & 1) as u8;
            let rt = mask & 2 != 0;
            let queued = mask & 4 != 0;
            let separate = mask & 8 != 0;
            let flags = (mask >> 4) as u8 & 3;
            let opposite = mask >> 6;
            let r15 = u8::from(rt && queued && separate);
            let r12 = aux ^ 1;
            let bl = u8::from(flags & 1 == 0 || flags & 2 == 0);
            let p = plan(aux != 0, rt, queued, separate, flags, opposite);
            assert_eq!(p.build_particles, r15 | r12 == 0);
            assert_eq!(p.visit_early, r12 | bl != 0 && bl | aux != 0);
            assert_eq!(p.camera, r12 | bl == 0 && opposite & 1 != 0);
        }
    }

    #[test]
    fn queued_job_and_inline_route_are_exclusive() -> Result<()> {
        use super::super::title::{LASER_MANAGER_CELL, fake::FakeTitle};
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Global(LASER_MANAGER_CELL), 0x3000);
        t.put_u64(Addr::Ptr(0x3008), 0x4000);
        t.put_u64(Addr::Ptr(0x4000), 1);
        t.put_u32(Addr::Ptr(0x30ac), 0);
        t.put_u32(Addr::Ptr(0x309c), 0);
        t.put_u64(Addr::Ptr(0x30d8), 0x5000);
        t.put_u32(Addr::Ptr(0x5114), 1);
        t.put_u8(Addr::Global(0x0CDC_79E0), 1);
        t.put_u8(Addr::Global(0x0BF6_DD24), 4);
        t.put_u8(Addr::Global(0x0BF6_DD20), 4);
        for worker in [false, true] {
            t.put_u8(Addr::Ptr(0x1000), if worker { 2 } else { 0 });
            for main in [false, true] {
                t.put_u8(Addr::Global(0x0E7B_BB11), u8::from(main));
                for separate in [false, true] {
                    t.put_u8(Addr::Global(0x0BDB_7AB2), u8::from(separate));
                    let inline = plan(true, true, worker || main, separate, 3, 1).build_particles;
                    assert_ne!(queued_tail(&t, 0x10f0)?, inline);
                }
            }
        }
        t.put_u32(Addr::Ptr(0x5114), 0);
        assert!(!queued_tail(&t, 0x10f0)?);
        t.put_u32(Addr::Ptr(0x309c), 1);
        assert!(queued_tail(&t, 0x10f0)?);
        Ok(())
    }

    #[test]
    fn count_uses_selected_lane() -> Result<()> {
        let mut t = super::super::title::fake::FakeTitle::default();
        t.put_u64(Addr::Global(0x0E79_1228), 0x1000);
        t.put_u8(Addr::Ptr(0x1001), 1);
        t.put_u32(Addr::Global(0x0CDC_6944), 37);
        assert_eq!(emitter_count(&t)?, 37);
        Ok(())
    }
}
