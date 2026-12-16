//! Job type 15 `RunRetailSecondaryTemporalReconstruction` (body `011F5B30`, `job_table.rs` row 15,
//! range 135) as a native job owner: brief `docs/engine/boundary-coverage/batch-live1/AN-job15-post-owner.md`.
//!
//! In normal gameplay this job, not job 30 (whose `[a1+0x15D4] & 3 == 3` gate needs the
//! scheduler's render-suspend flag), is the world frame's call of the post chain
//! `RenderFrameWithTemporalReconstruction` 03837D00.
//!
//! The owner walks the body in stock order. Steps with a native owner run it; every other step is
//! omitted by name (logged once, never counted as recorded):
//!
//! | step | ELF VA | stock | here |
//! |---|---|---|---|
//! | 1 | `011F5B30..` | `BeginRenderPhaseJob(a1, 15, 1)`; `RetailPostCameraSecondWeakCell` hook; `BindRenderPhaseDefaultState(a1+1904+1840*lane)`; `ThirdFinishWeakCell` hook; `SwitchRetailLegacyCommandRange(ctx, 135)` | job scope = the dispatcher's `JobCtx`; hooks and default state omitted; range 135 selected on the job scope |
//! | 2 | | `RecordResourceAccessBookkeeping` for `[TemporalReconstructionSlotCodeTable[4*AmbientLiveUploadRingIndex+28]]+40` and `TemporalReconstructionInputReference08` (`ctx+74020`) | omitted (console context bookkeeping) |
//! | 3 | `011F5CA4..`, `011F5E6B` | `SelectRenderPhaseColorTargets(ctx, RetailSceneColorAttachment != 0, ..)`, `SelectRenderPhaseDepthTarget(ctx, Input08, 1, 0)`, ctx bytes 74282/74284/74674/74675/74020; `if (!byte_D1707DD) sub_816D650(0, 0)` | omitted: the native chain binds its own targets; `sub_816D650` is a console-context draw body (also called by MainView and RecordBloomPass), logged by name with the byte |
//! | 4 | `011F5D56..011F5D6D` | `CDC68D0[lane + 547] = TemporalReconstructionInputReference08` | replayed (the post chain reads it) |
//! | 5 | `011F5D78`, `011F5D7D`, `011F5D94` | `RenderFrameWithTemporalReconstruction(*(u32*)(a1+8))`; `qword_A3E9CC8` hooks; `[fs:0-0x20] = 0` (active camera); `EndRenderPhaseJob` | native chain under `SKYLINEVICE_NATIVE_POST=1` ([`super::entry::run_native_post_call`], `CALLER_SECONDARY`), gates logged under `observe`, otherwise omitted by name; hooks omitted; TLS store replayed; job scope ends |
//!
//! The last native write onto the selected output is handed to the world frame's terminal-write
//! owner by `run_native_post_call` (both job 15 and job 30 are world-frame jobs; the later write
//! wins and the superseded one is tracked).

use std::sync::Arc;

use anyhow::{Context, Result};
use sv_frame::{renderer_context, thread_render_state};
use sv_frame::frame_graph::{JobCtx, NativeJob, RangeId};

use super::entry::{self, CALLER_SECONDARY, PostCall};
use super::job30::{PHASE_INPUT_SLOT, PHASE_INPUT_TABLE, POST_CAMERA_WEAK_CELL, TEMPORAL_INPUT_08};
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory, guest_tls, tls};

/// Job body VA (`job_table.rs` row 15, enqueued by 01911FC0).
pub(crate) const JOB_FN: u32 = 0x011F_5B30;
#[cfg_attr(not(test), allow(dead_code))] // job-table row check (tests)
pub(crate) const JOB_TYPE: u32 = 15;
/// `SwitchRetailLegacyCommandRange(ctx, 135)`.
pub(crate) const RANGE_SECONDARY_TEMPORAL: RangeId = 135;
/// `edi = *(u32*)(a1 + 8)` at `011F5D75`.
pub(crate) const PHASE_VIEW: usize = 0x8;
/// `ThirdFinishWeakCell`: nonzero makes the body call its hooks around each step.
pub(crate) const THIRD_FINISH_WEAK_CELL: u32 = 0x0A3E_9CC0;
/// `qword_A3E9CC8`: tested at `011F5D7D` after the post call (two hook calls when set).
pub(crate) const POST_CALL_WEAK_CELL: u32 = 0x0A3E_9CC8;
/// `RetailSceneColorAttachment` (selects the colour-target arm of step 3).
pub(crate) const RETAIL_SCENE_COLOR_ATTACHMENT: u32 = 0x0BF1_A3A0;
/// `byte_D1707DD`: zero makes step 3 call `sub_816D650(0, 0)`.
pub(crate) const SUB_816D650_SKIP_BYTE: u32 = 0x0D17_07DD;
/// `[fs:0-0x20]` active camera (`scope.rs` `ScopeMarkers::active_camera`), cleared at `011F5D94`.
pub(crate) const TLS_ACTIVE_CAMERA: usize = 0x20;

/// Outcome of the step-5 post call.
#[derive(Debug)]
pub(crate) enum PostStep {
    /// `SKYLINEVICE_NATIVE_POST=1`: the native chain ran (or was omitted by name by a refusing pass).
    Native(PostCall),
    /// `SKYLINEVICE_NATIVE_POST=observe`: gates logged, call omitted.
    Observed,
    /// Any other mode: call omitted by name.
    Omitted,
}

/// One body step as the owner handled it, in stock order (log and tests).
#[derive(Debug)]
pub(crate) enum Step {
    Omitted(&'static str),
    Range(RangeId),
    InputStore { lane: u8, input: u64 },
    Post(PostStep),
    ActiveCameraCleared,
    End,
}

/// What one job-15 run did.
#[derive(Debug, Default)]
pub(crate) struct Job15Run {
    pub view: u32,
    pub steps: Vec<Step>,
}

impl Job15Run {
    pub(crate) fn post(&self) -> Option<&PostStep> {
        self.steps.iter().find_map(|step| match step {
            Step::Post(post) => Some(post),
            _ => None,
        })
    }
}

/// The job-scope operations the body needs (the live `JobCtx`, or a test recorder).
pub(crate) trait Job15Host {
    fn select_range(&mut self, range: RangeId) -> Result<()>;
    fn post(&mut self, view: u32) -> Result<PostStep>;
    fn end_job(&mut self);
}

/// Named omission of a body step without a native owner (logged once per step).
fn omit(run: &mut Job15Run, step: &'static str, why: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once("job 15 omitted step", step.as_ptr() as u64, || {
        format!("SkylineVice job 15 (011F5B30): {step} omitted by name, not recorded: {}", why())
    });
    run.steps.push(Step::Omitted(step));
}

pub(crate) const OMIT_BEGIN_HOOK: &str = "011F5B30 RetailPostCameraSecondWeakCell hook (before BindRenderPhaseDefaultState)";
pub(crate) const OMIT_DEFAULT_STATE: &str = "BindRenderPhaseDefaultState(a1+1904+1840*lane)";
pub(crate) const OMIT_THIRD_FINISH_HOOKS: &str = "ThirdFinishWeakCell hooks around range 135, bookkeeping and target selection";
pub(crate) const OMIT_BOOKKEEPING: &str =
    "RecordResourceAccessBookkeeping x2 (TemporalReconstructionSlotCodeTable slot +40, TemporalReconstructionInputReference08)";
pub(crate) const OMIT_TARGETS: &str =
    "SelectRenderPhaseColorTargets / SelectRenderPhaseDepthTarget(Input08, 1, 0) and ctx bytes 74282/74284/74674/74675/74020";
pub(crate) const OMIT_SUB_816D650: &str = "011F5E6B sub_816D650(0, 0)";
pub(crate) const OMIT_STORE_HOOK: &str = "RetailPostCameraSecondWeakCell hook (before the CDC68D0 store)";
pub(crate) const OMIT_INPUT_STORE: &str = "011F5D6D CDC68D0[lane+547] store";
pub(crate) const OMIT_POST_OBSERVE: &str = "011F5D78 RenderFrameWithTemporalReconstruction (observe)";
pub(crate) const OMIT_POST_STOCK: &str = "011F5D78 RenderFrameWithTemporalReconstruction";
pub(crate) const OMIT_POST_HOOKS: &str = "011F5D7D qword_A3E9CC8 hooks x2";
pub(crate) const OMIT_ACTIVE_CAMERA: &str = "011F5D94 [fs:0-0x20] = 0 active-camera clear";

/// The body in stock order over title memory (`phase` = `a1`, `tls` = the guest fs base).
pub(crate) fn run_steps(
    mem: &mut dyn TitleMemory,
    phase: usize,
    tls_base: Option<usize>,
    host: &mut dyn Job15Host,
) -> Result<Job15Run> {
    let mut run = Job15Run { view: mem.u32_at(phase + PHASE_VIEW)?, ..Default::default() };
    let third_finish = mem.u64_at(mem.global(THIRD_FINISH_WEAK_CELL))? != 0;
    let post_camera_hook = mem.u64_at(mem.global(POST_CAMERA_WEAK_CELL))? != 0;

    // Step 1 (BeginRenderPhaseJob is the dispatcher's job scope).
    if post_camera_hook {
        omit(&mut run, OMIT_BEGIN_HOOK, || "instrumentation hook slot is set; not called natively".into());
    }
    omit(&mut run, OMIT_DEFAULT_STATE, || "console renderer context state".into());
    if third_finish {
        omit(&mut run, OMIT_THIRD_FINISH_HOOKS, || "instrumentation hook slot is set; not called natively".into());
    }
    host.select_range(RANGE_SECONDARY_TEMPORAL)?;
    run.steps.push(Step::Range(RANGE_SECONDARY_TEMPORAL));

    // Step 2.
    omit(&mut run, OMIT_BOOKKEEPING, || "console renderer context bookkeeping (ctx+74020)".into());

    // Step 3.
    let scene_colour = mem.u64_at(mem.global(RETAIL_SCENE_COLOR_ATTACHMENT))?;
    omit(&mut run, OMIT_TARGETS, || {
        format!(
            "console-context target selection (RetailSceneColorAttachment {scene_colour:#x}); the native post chain binds \
             its own targets"
        )
    });
    let skip_byte = mem.u8_at(mem.global(SUB_816D650_SKIP_BYTE))?;
    if skip_byte == 0 {
        omit(&mut run, OMIT_SUB_816D650, || {
            format!(
                "byte_D1707DD = {skip_byte}: stock calls it; its body records through the console context (fs:-0x28) \
                 and has no native owner (also called by MainView and RecordBloomPass)"
            )
        });
    }

    // Step 4.
    if post_camera_hook {
        omit(&mut run, OMIT_STORE_HOOK, || "instrumentation hook slot is set; not called natively".into());
    }
    match tls_base {
        Some(t) => {
            let lane = mem.u8_at(t - tls::LANE)?;
            let input = mem.u64_at(mem.global(TEMPORAL_INPUT_08))?;
            mem.put_u64(mem.global(PHASE_INPUT_TABLE) + 8 * (lane as usize + PHASE_INPUT_SLOT), input)?;
            run.steps.push(Step::InputStore { lane, input });
        }
        None => omit(&mut run, OMIT_INPUT_STORE, || "guest TLS lane of the job thread unknown".into()),
    }

    // Step 5.
    let post = host.post(run.view)?;
    match post {
        PostStep::Native(_) => {}
        PostStep::Observed => omit(&mut run, OMIT_POST_OBSERVE, || "SKYLINEVICE_NATIVE_POST=observe: gates logged only".into()),
        PostStep::Omitted => omit(&mut run, OMIT_POST_STOCK, || "SKYLINEVICE_NATIVE_POST is not 1".into()),
    }
    run.steps.push(Step::Post(post));
    if mem.u64_at(mem.global(POST_CALL_WEAK_CELL))? != 0 {
        omit(&mut run, OMIT_POST_HOOKS, || "instrumentation hook slot is set; not called natively".into());
    }
    match tls_base {
        Some(t) => {
            mem.put_u64(t - TLS_ACTIVE_CAMERA, 0)?;
            run.steps.push(Step::ActiveCameraCleared);
        }
        None => omit(&mut run, OMIT_ACTIVE_CAMERA, || "guest TLS of the job thread unknown".into()),
    }
    host.end_job();
    run.steps.push(Step::End);
    Ok(run)
}

struct LiveHost<'c, 'a> {
    ctx: &'c mut JobCtx<'a>,
    image: *const u8,
    mode: u8,
}

impl Job15Host for LiveHost<'_, '_> {
    fn select_range(&mut self, range: RangeId) -> Result<()> {
        self.ctx.select_range(range)
    }

    fn post(&mut self, view: u32) -> Result<PostStep> {
        // The 03837D00 entry contract: `SKYLINEVICE_NATIVE_POST=1` runs the native chain,
        // `observe` logs its gates; otherwise the call is omitted by name (the stock body cannot
        // run without the console context here).
        Ok(match self.mode {
            entry::MODE_NATIVE => {
                PostStep::Native(entry::run_native_post_call(self.image, view as i32, CALLER_SECONDARY, self.ctx, true)?)
            }
            entry::MODE_OBSERVE => {
                entry::observe(self.image, view as i32, CALLER_SECONDARY);
                PostStep::Observed
            }
            _ => PostStep::Omitted,
        })
    }

    fn end_job(&mut self) {
        self.ctx.end_job();
    }
}

pub(crate) struct Job15;

// PO25 config 48 uses the worker's current renderer state. Re-entering an
// existing scope would reset its pass and cached state before the post call.
pub(super) fn with_render_state<T>(
    mode: u8,
    image: usize,
    tls: Option<usize>,
    run: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let _scope = if mode == entry::MODE_NATIVE && thread_render_state::current().is_none() {
        Some(thread_render_state::enter(
            image,
            tls.context("job 15 native post missing guest TLS")?,
            renderer_context::thread_context_id(),
        )?)
    } else {
        None
    };
    run()
}

impl NativeJob for Job15 {
    fn name(&self) -> &'static str {
        "type 15 RunRetailSecondaryTemporalReconstruction (native post chain, AN)"
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let mut mem = ImageMemory::live()?;
        let image = (mem.global(0) - PE_BIAS) as *const u8;
        let phase = ctx.job.argument as usize;
        let tls = guest_tls();
        let mode = entry::mode();
        let run = with_render_state(mode, image as usize, tls, || {
            run_steps(&mut mem, phase, tls, &mut LiveHost { ctx, image, mode })
        })?;
        let key = match run.post() {
            Some(PostStep::Native(PostCall::Ran(_))) => 1,
            Some(PostStep::Native(PostCall::Omitted(_))) => 2,
            Some(PostStep::Observed) => 3,
            _ => 0,
        };
        sv_core::startup_guard_log::observe_once("job 15 run", key, || {
            let post = match run.post() {
                Some(PostStep::Native(PostCall::Ran(report))) => format!("ran, recorded [{}]", report.recorded.join(" ")),
                Some(PostStep::Native(PostCall::Omitted(refusal))) => format!("omitted by name ({})", refusal.pass),
                Some(PostStep::Observed) => "observed (SKYLINEVICE_NATIVE_POST=observe)".into(),
                _ => "not run natively (SKYLINEVICE_NATIVE_POST != 1)".into(),
            };
            let ranges: Vec<RangeId> = run
                .steps
                .iter()
                .filter_map(|step| match step {
                    Step::Range(range) => Some(*range),
                    _ => None,
                })
                .collect();
            format!("SkylineVice job 15 (011F5B30) view {}: post chain {post}; ranges {ranges:?}", run.view)
        });
        Ok(())
    }
}

/// `(body VA, owner)` for the render-job registry.
pub(crate) fn owner() -> (u32, Arc<dyn NativeJob>) {
    (JOB_FN, Arc::new(Job15))
}
