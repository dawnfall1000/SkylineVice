//! MainView 0369F5F1..0369F978. The early scene slot follows the worker,
//! while the cascade camera always tests the opposite slot.
use super::title::{Addr, LightingSnapshot, LiveTitle, TitleRead, scene_flags_va};
use crate::{native_mainview::services, startup_output::startup_ptx_prerender as particles};
use anyhow::{Context, Result, bail, ensure};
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
        let ticket = title.u64(Addr::Global(0x0BDB_7B38));
        let scenes = title.u32(Addr::Global(0x0BDB_4714));
        bail!(
            "064137D0 requires RT scene publication before particle work: ticket={ticket:x?} scenes={scenes:?}"
        );
    }
    if p.build_particles {
        let command = *ctx.segment().context("particle prerender segment")?;
        services::with_job_recording(&mut |rec| {
            ensure!(
                rec.command == command && rec.key.is_some(),
                "particle recording changed"
            );
            Ok(())
        })?;
        particles::startup_ptx_reset::record_job_reset(env.image)
            .context("08210AAD particle mode reset")?;
        bail!(
            "08210420 CS1136 recorded on {command:?}, next CS1124 begin requires emitter mask and resource handoff"
        );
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
    fn count_uses_selected_lane() -> Result<()> {
        let mut t = super::super::title::fake::FakeTitle::default();
        t.put_u64(Addr::Global(0x0E79_1228), 0x1000);
        t.put_u8(Addr::Ptr(0x1001), 1);
        t.put_u32(Addr::Global(0x0CDC_6944), 37);
        assert_eq!(emitter_count(&t)?, 37);
        Ok(())
    }
}
