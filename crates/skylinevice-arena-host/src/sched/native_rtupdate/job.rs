//! Native body of `RunRetailFrameRendererJob` 011E6B30 (job type 37, or 78 when its second
//! argument is nonzero) [R `target/pseudoc/01/011E6B30.c`]:
//!
//! ```text
//! phase = [RenderPhaseType37Instance]            // 0BEFFFE0, singleton pointer
//! BeginRenderPhaseJob(phase, flags ? 78 : 37, 1)
//! BindRenderPhaseDefaultState(phase + 1904)
//! if ([ThirdFinishWeakCell]) hook(...)
//! SwitchRetailLegacyCommandRange(ctx, 41)
//! RunRetailRendererFrameWithRtUpdate(flags != 0) // 032325E0
//! EndRenderPhaseJob()
//! ```
//!
//! Native: the shared `BeginRenderPhaseJob` / `EndRenderPhaseJob`, command range 41, and the
//! ray-tracing stage of 032325E0 re-expressed on Vulkan:
//!
//! - **RU-01 collect** (E3, E4): the scene record 032325E0 walks first (list record 0), its
//!   lanes, and the producer geometry decoded so far (unit box, unit quad, BB32 shell).
//! - **RU-02 record** (E6): one `Registry::record` on the frame's command buffer at the position
//!   of the first stock `RecordRendererAccelerationStructureBuilds` call (the second is a no-op):
//!   BLAS builds for new geometry, then the frame's TLAS.
//!
//! Not reproduced (logged once): `BindRenderPhaseDefaultState`, the weak hook, and every non-RT
//! part of 032325E0. None of it runs today either: before this owner the dispatcher skipped the
//! whole body as an unowned job. Instances (063F6350, prerequisite B1) and scene geometry
//! (064060F0 inputs, B2) are not decoded, so the TLAS has no engine instances yet.
//!
//! - **RU-03 publish** (E7): the recorded TLAS and its tables become the frame's `RtSceneView`
//!   for trace consumers; a frame whose stage does not record has no view. With
//!   `SKYLINEVICE_RT_DEBUG_TRACE=1` the diagnostic `RT-DBG` trace is the first consumer
//!   (`startup_rt_debug_view`), recorded right after the TLAS build.
//!
//! No title renderer function runs, `PsrProgramsReady` is never set, and nothing is written to
//! the engine's lane slots. An RT-stage problem never fails the job: it is logged and the frame
//! goes on without RT work.

use std::sync::OnceLock;

use anyhow::{Context as _, Result, ensure};
use sv_frame::frame_graph::{JobCtx, NativeJob, RangeId};
use sv_frame::{FrameGeneration, GenerationStatus};
use sv_rt::startup_rt_scene_collect::Receipt;

use crate::native_mainview::services::{JobEnv, job_env, with_job_recording};
use crate::native_render_phase::{PhaseCells, begin_render_phase_job, end_render_phase_job};
use crate::startup_rt_scene_owner::Recorded;
use crate::startup_rt_scene_read::{RtGates, SceneRecord, read_gates, read_producer_geometries, read_scene_records};

pub const RT_UPDATE_JOB_FN: u32 = 0x011E_6B30;
/// `RenderPhaseType37Instance`: singleton pointer stored after the constructor in
/// `BuildRetailFrameStageList` (011E6B30 loads it; `_decomp-text` comment at 0BEFFFE0).
const RENDER_PHASE_TYPE37_INSTANCE_VA: usize = 0x0BEF_FFE0;
/// `SwitchRetailLegacyCommandRange(ctx, 41)` in 011E6B30.
const RT_UPDATE_RANGE: RangeId = 41;
const PE_BIAS: usize = sv_frame::frame_graph::gates::PE_BIAS;

/// Whether the RT stage runs for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StageGate {
    Run,
    Skip(&'static str),
}

/// The decision of design 4.1: a scene record exists, the RT knob is on, and the record passes
/// the stock condition for the instance update. `force` (`SKYLINEVICE_RT_STAGE=force`) runs the
/// stage for any existing scene record; it is the bring-up switch for a title whose RT knob is
/// off, where only producer geometry and an instance-less TLAS are built.
pub(crate) fn stage_gate(gates: RtGates, record: Option<&SceneRecord>, force: bool) -> StageGate {
    let Some(record) = record else {
        return StageGate::Skip("the engine has no ray-tracing scene record yet");
    };
    if force {
        return StageGate::Run;
    }
    if gates.knob == 0 {
        return StageGate::Skip("the engine RT knob (C167119) is off");
    }
    if !record.populated() {
        return StageGate::Skip("the scene record queues are empty this frame");
    }
    StageGate::Run
}

fn forced() -> bool {
    static FORCED: OnceLock<bool> = OnceLock::new();
    *FORCED.get_or_init(|| {
        let forced = std::env::var("SKYLINEVICE_RT_STAGE").is_ok_and(|value| value.trim() == "force");
        if forced {
            eprintln!("SkylineVice RT scene: SKYLINEVICE_RT_STAGE=force, the RT stage runs for any scene record (RT knob and queue gates ignored)");
        }
        // The debug view needs a recorded scene to look at (it logs its own line).
        forced || crate::startup_rt_debug_view::armed()
    })
}

fn log_once(key: &'static str, line: impl FnOnce() -> String) {
    crate::native_mainview::job::log_once(format!("rtupdate-{key}"), line);
}

/// The frame owner's answer for a recording. A key the owner no longer knows (older than its
/// abort history, or of a previous owner) is treated as discarded: nothing of it is committed.
fn receipt(key: FrameGeneration) -> Receipt {
    match crate::startup_output::frame_generation_status(key) {
        Ok(GenerationStatus::Recording) => Receipt::Recording,
        Ok(GenerationStatus::Pending) => Receipt::Pending,
        Ok(GenerationStatus::Retired) => Receipt::Retired,
        Ok(GenerationStatus::Aborted) | Err(_) => Receipt::Aborted,
    }
}

/// RU-01 + RU-02. `Ok(None)`: gated off or ray tracing unavailable (clean skip).
fn rt_stage(env: JobEnv, key: FrameGeneration) -> Result<Option<Recorded>> {
    let gates = read_gates(env.image);
    let records = read_scene_records(env.image);
    // 032325E0 walks the record list from record 0; the first slice attaches that record only.
    let record = records.first();
    if let StageGate::Skip(why) = stage_gate(gates, record, forced()) {
        log_once(why, || {
            format!("RT stage skipped: {why} (population {}, knob {}, build enable {}; logged once per reason)",
                gates.population, gates.knob, gates.build_enabled)
        });
        return Ok(None);
    }
    let record = record.context("scene record vanished after the gate")?;

    // Receipts are read before the renderer pool lock and outside the recording borrow.
    let Some(keys) = crate::renderer_resources::with_rt_scene(|_, rt| Ok(rt.receipt_keys()))? else {
        return Ok(None);
    };
    let receipts: Vec<(FrameGeneration, Receipt)> = keys.into_iter().map(|key| (key, receipt(key))).collect();
    let geometries = read_producer_geometries(env.image);

    // The frame's primary command buffer; acceleration-structure commands are not allowed inside
    // a render pass instance.
    let mut target = None;
    with_job_recording(&mut |rec| {
        target = Some((rec.command, rec.dynamic_rendering, rec.key));
        Ok(())
    })?;
    let (command, rendering, recording_key) = target.context("no frame recording for the RT stage")?;
    ensure!(!rendering, "a rendering scope is open at command range {RT_UPDATE_RANGE}; RT builds are not recorded");
    ensure!(recording_key == Some(key), "the frame recording changed under the RT stage");

    let lookup = |wanted: FrameGeneration| {
        receipts.iter().find(|(known, _)| *known == wanted).map_or(Receipt::Recording, |(_, receipt)| *receipt)
    };
    crate::renderer_resources::with_rt_scene(|services, rt| {
        // SAFETY: renderer worker, pool lock held by `with_rt_scene`, `command` is the open
        // recording `key` outside a rendering scope (checked above).
        unsafe { rt.record_frame(services, command, key, &lookup, record, &geometries) }
    })
}

pub struct RtUpdateJob;

impl NativeJob for RtUpdateJob {
    fn name(&self) -> &'static str {
        "native RunRetailFrameRendererJob (type 37/78, RT scene update)"
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let env = job_env()?;
        // SAFETY: ELF VA of a title data cell of the mapped image.
        let phase: usize = unsafe { ((env.image + RENDER_PHASE_TYPE37_INSTANCE_VA + PE_BIAS) as *const usize).read_unaligned() };
        // SAFETY: a non-null phase is the live singleton the title constructed.
        let vtable: usize = if phase == 0 { 0 } else { unsafe { (phase as *const usize).read_unaligned() } };
        if env.tls == 0 || phase == 0 || vtable == 0 {
            log_once("no-phase", || {
                format!("job 37/78 without guest TLS or RenderPhaseType37Instance (tls {:#x}, phase {phase:#x}); body skipped as before", env.tls)
            });
            return Ok(());
        }
        // 011E6B30: `v13 = 37; if (a10) v13 = 78;`
        let phase_type = if ctx.job.flags != 0 { 78 } else { 37 };

        // The frame recording the job's range goes into (begun early if needed), before any
        // title-visible marker is written.
        let recording = match unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) } {
            Ok(recording) => recording,
            // RT work is optional for the frame: without a recording the job is its markers only.
            Err(error) => {
                log_once("recording-error", || format!("job 37/78: no frame recording ({error:#}); the RT stage is skipped for such frames"));
                None
            }
        };

        // ---- BeginRenderPhaseJob(phase, 37 | 78, 1) 011F6070 (game-core virtual +0x48 stock)
        let cells = PhaseCells::from_image(env.image);
        // SAFETY: live phase object and this thread's guest TLS.
        let _begin = unsafe { begin_render_phase_job(&cells, env.tls, phase, phase_type, true) };
        log_once("not-reproduced", || {
            "job 37/78: BindRenderPhaseDefaultState(phase+1904), the ThirdFinishWeakCell hook and the non-RT parts of \
             RunRetailRendererFrameWithRtUpdate 032325E0 are not reproduced (the body was skipped as unowned before); \
             native: range 41 and the RT scene stage"
                .into()
        });

        let selected = match recording {
            Some(recording) => ctx.select_range(RT_UPDATE_RANGE).map(|()| Some(recording.key())),
            None => {
                crate::startup_rt_scene_owner::unpublish();
                log_once("no-recording", || {
                    "job 37/78: the regular frame owner has no recording available; the RT stage is skipped for such frames".into()
                });
                Ok(None)
            }
        };
        if let Ok(Some(key)) = &selected {
            match rt_stage(env, *key) {
                Ok(Some(Recorded::Scene(stats))) => log_once("first-scene", || {
                    format!(
                        "first RT scene recorded in range {RT_UPDATE_RANGE}: BLAS built {}, reused {}, TLAS {} B with {} instances",
                        stats.blas_built, stats.blas_reused, stats.tlas_bytes, stats.instances
                    )
                }),
                Ok(Some(Recorded::AlreadyRecorded)) => {}
                // Gated off or no ray tracing: consumers of this frame see no scene.
                Ok(None) => crate::startup_rt_scene_owner::unpublish(),
                // Never a job failure: the frame goes on without RT work.
                Err(error) => {
                    crate::startup_rt_scene_owner::unpublish();
                    let text = format!("{error:#}");
                    let key = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
                    sv_core::startup_guard_log::observe_once("rt scene stage", key, || {
                        format!("RT stage of job 37/78 did not record this frame: {text}")
                    });
                }
            }
        }

        // ---- EndRenderPhaseJob 011F61E0 (shared native: TLS words + range close)
        ctx.end_job();
        // SAFETY: as the begin.
        let ended = unsafe { end_render_phase_job(&cells, env.tls) };
        ended?;
        selected.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(queues: [u32; 3], linked_flagged: u32) -> SceneRecord {
        SceneRecord { address: 0x1000, queue_counts: queues, linked_flagged, lane_capacity: 3072, lane_modes: vec![0] }
    }

    #[test]
    fn stage_gate_follows_knob_and_stock_population_test() {
        let on = RtGates { population: 1, knob: 1, build_enabled: 1 };
        let off = RtGates { knob: 0, ..on };
        let populated = record([0, 3, 0], 0);
        let empty = record([0, 0, 7], 0);
        assert_eq!(stage_gate(on, Some(&populated), false), StageGate::Run);
        assert_eq!(stage_gate(on, Some(&record([0, 0, 0], 2)), false), StageGate::Run, "linked record counter");
        assert!(matches!(stage_gate(on, Some(&empty), false), StageGate::Skip(why) if why.contains("queues")));
        assert!(matches!(stage_gate(off, Some(&populated), false), StageGate::Skip(why) if why.contains("knob")));
        assert!(matches!(stage_gate(on, None, false), StageGate::Skip(why) if why.contains("no ray-tracing scene record")));
        // The bring-up switch needs a scene record, nothing else.
        assert_eq!(stage_gate(off, Some(&empty), true), StageGate::Run);
        assert!(matches!(stage_gate(off, None, true), StageGate::Skip(_)));
    }

    #[test]
    fn job_identity() {
        let (fn_va, owner) = super::super::native_job();
        assert_eq!(fn_va, 0x011E_6B30);
        assert!(owner.name().contains("37/78"));
    }
}
