//! Job type 30 `RecordRetailOrderedUiCompositePass_Phase30Job` (body `02DA4F70`; the record carries
//! the `jmp rel32` thunk `02DA4F60`, which the dispatcher resolves to the body, U1) as a native job
//! owner: W0 of contract `docs/engine/boundary-coverage/batch-live1/U3-job30-contract.md`.
//!
//! The owner walks the body in stock order (contract section 1). Steps with a native owner run
//! it; every other step is omitted by name (logged once, never counted as recorded):
//!
//! | step | ELF VA | stock | here |
//! |---|---|---|---|
//! | 1 | `02DA5052`, `02DA5068` | `sceAgcCbReleaseMem` frame-progress label; `BeginRenderPhaseJob(a1, 30, 1)`; `fs:-0xA3C = 1` | label omitted (AGC import); job scope = the dispatcher's `JobCtx`; TLS marker replayed |
//! | 2 | `02DA5086..02DA50E4` | `[a1+0x15D4] & 1`: `BindRenderPhaseDefaultState(a1+0xEA0)`, `CDC68D0[lane+547] = [0BF1A428]`; `& 2`: `RenderFrameWithTemporalReconstruction(*(u32*)(a1+8))` | bind omitted; the store replayed; the post chain runs natively for the job-30 view ([`super::entry::run_native_post_call`]) |
//! | 3 | `02DA511B`/`02DA5177`, `02DA5123`/`02DA517F` | `SwitchRetailLegacyCommandRange(178)`, default state, state-stack push (`ctx+74284`) | range 178 selected on the job scope; default state and state stack omitted (console context) |
//! | 4 | `02DA5231..02DA548B` | output selection + `SelectRenderPhaseColorTargets`/`DepthTarget`/`PrepareSelectedRenderTargets` | [`super::output_select::select`] evaluated; target selection omitted until a recorder draws on it |
//! | 5 | `02DA54A8..02DA739D` | `sub_1203FF0`, TLS flag stores, `BuildRetailRegularContextConstantPayloads` and the ordered-UI composite bank passes; bit 2 `PrepareSelectedRenderTargets(ctx, 15, 0, 0)` | omitted by name |
//! | 6 | `02DA73FC`/`02DA744C`..`02DA766E` | range 183 when `v509` and `UiCompositePostBank` has work: LUT bake x2, composite compute, `sub_12DE6D0` x2 | range 183 selected when stock would; recorders omitted (W11) |
//! | 7 | `02DA7683..02DA797B` | `MarkRetailOrderedUiRenderCallback`, `02F5F0C0(v509, 0)` arms | gate bytes logged once ([`super::job30_ui::observe_step7`]); composite omitted by name (wave 2) |
//! | 8 | `02DA7836..02DA7876` | `sub_5251F00(0)`, `DrawRetailQrCode`, scheduler once-byte, `DrawOrderedUiRecordBanks(0)`, `sub_5251F00(1)` | [`super::job30_ui::step8`]: both fades drawn natively into the step-4 colour record (scene attachment 7) when their gate holds (AD5b), QR and record banks omitted by name; Scaleform target override with the resolved engine records set from step 4 ([`super::job30_ui::Job30UiScope`]) |
//! | 9 | `02DA7907..02DA7A5E` | span submit, `PopRendererStateStack`, tail `02F5F0C0`, `ActivateCameraForRendererWorker(0, 1)`, context depth/stencil defaults, `fs:-0xA3C` restore, `EndRenderPhaseJob` | omitted except the TLS restore and the job-scope end |
//!
//! The last native write onto the selected output (when any recorder made one) is handed to the
//! world frame's `record_world_terminal_write` by `run_native_post_call`. With no PO recorder
//! registered (contract section 3) the frame still presents the job-62 clear, logged by name.

use std::sync::Arc;

use anyhow::Result;
use sv_frame::frame_graph::{JobCtx, NativeJob, RangeId};

use super::entry::{self, CALLER_UI_COMPOSITE, PostCall};
use super::job30_ui;
use super::output_select::{self, ColorArm, OutputSelection, SelectorTitle};
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory, guest_tls, tls};

/// Job body VA (the record's thunk `02DA4F60` resolves here).
pub(crate) const JOB_FN: u32 = 0x02DA_4F70;
pub(crate) const JOB_TYPE: u32 = 30;
/// Ranges of the body outside the post chain (`job_table.rs` row 30).
pub(crate) const RANGE_UI: RangeId = 178;
pub(crate) const RANGE_UI_COMPOSITE_POST: RangeId = 183;

/// Phase-object fields [R ELF `02DA5086`, `02DA50E0`].
pub(crate) const PHASE_VIEW: usize = 0x8;
pub(crate) const PHASE_FLAGS: usize = 0x15D4;
/// `CDC68D0[lane + 547] = TemporalReconstructionInputReference08` (`02DA50C0..02DA50CE`).
pub(crate) const PHASE_INPUT_TABLE: u32 = 0x0CDC_68D0;
pub(crate) const PHASE_INPUT_SLOT: usize = 547;
pub(crate) const TEMPORAL_INPUT_08: u32 = 0x0BF1_A428;
/// `RetailPostCameraSecondWeakCell`: nonzero makes the stock body call its hook (`02DA50B1`).
pub(crate) const POST_CAMERA_WEAK_CELL: u32 = 0x0A3E_9CD8;
/// `UiCompositePostBank` and `RetailUpdateThreadBufferIndex` (high dword) of step 6.
pub(crate) const UI_COMPOSITE_POST_BANK: u32 = 0x0CD4_E270;
pub(crate) const UPDATE_THREAD_BUFFER_INDEX: u32 = 0x0E6B_6FE8;
pub(crate) const BANK_STRIDE: usize = 73296;
pub(crate) const BANK_PENDING_BYTE: usize = 34992;
pub(crate) const BANK_PENDING_COUNT: usize = 34996;

/// Decoded `[a1+0x15D4]` bits the body tests (written by `0163C060`, stock CPU).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PhaseFlags(pub u8);

impl PhaseFlags {
    pub(crate) fn default_state(self) -> bool {
        self.0 & 1 != 0
    }
    pub(crate) fn post_chain(self) -> bool {
        self.0 & 3 == 3
    }
    pub(crate) fn ui_prepass(self) -> bool {
        self.0 & 4 != 0
    }
}

/// Step 6 condition: `v509 && (bank[34992] || (i32)bank[34996] > 0)` with
/// `bank = UiCompositePostBank + 73296 * (i32)HIDWORD(RetailUpdateThreadBufferIndex)`.
pub(crate) fn ui_composite_post_bank_has_work(mem: &dyn TitleMemory) -> Result<bool> {
    let index = mem.u32_at(mem.global(UPDATE_THREAD_BUFFER_INDEX) + 4)? as i32;
    let bank = mem.global(UI_COMPOSITE_POST_BANK).wrapping_add_signed(BANK_STRIDE as isize * index as isize);
    Ok(mem.u8_at(bank + BANK_PENDING_BYTE)? != 0 || mem.u32_at(bank + BANK_PENDING_COUNT)? as i32 > 0)
}

/// Named omission of a body step without a native owner (logged once per step).
pub(super) fn omit(step: &'static str, why: &'static str) {
    sv_core::startup_guard_log::observe_once("job 30 omitted step", step.as_ptr() as u64, || {
        format!("SkylineVice job 30 (02DA4F70): {step} omitted by name, not recorded: {why}")
    });
}

struct LiveSelector<'a> {
    mem: &'a ImageMemory,
    tls: Option<usize>,
}

impl SelectorTitle for LiveSelector<'_> {
    fn byte(&self, va: u32) -> u8 {
        self.mem.u8_at(self.mem.global(va)).unwrap_or(0)
    }
    fn dword(&self, va: u32) -> u32 {
        self.mem.u32_at(self.mem.global(va)).unwrap_or(0)
    }
    fn qword(&self, va: u32) -> u64 {
        self.mem.u64_at(self.mem.global(va)).unwrap_or(0)
    }
    fn absolute_qword(&self, address: u64) -> u64 {
        self.mem.u64_at(address as usize).unwrap_or(0)
    }
    fn tls_qword(&self, offset: usize) -> Option<u64> {
        self.mem.u64_at(self.tls? - offset).ok()
    }
}

/// The live step-8 draws (AD5b): the job-30 fade owner of `ui/startup_ui_composite.rs`.
struct LiveDraws {
    image: *const u8,
}

impl job30_ui::Step8Draws for LiveDraws {
    fn fade(&self, colour: std::num::NonZeroUsize) -> Result<bool> {
        // SAFETY: `image` is the mapped retail image of the running job (run_body).
        unsafe { crate::startup_output::startup_regular_ui::startup_ui_context::record_job30_fade(self.image, colour.get()) }
    }
}

/// What one job-30 run did (log and tests).
#[derive(Debug, Default)]
pub(crate) struct Job30Run {
    pub view: u32,
    pub flags: u8,
    pub post: Option<PostCall>,
    pub selection: Option<OutputSelection>,
    pub ranges: Vec<RangeId>,
    pub step8: Option<job30_ui::Step8>,
}

pub(crate) struct Job30;

impl Job30 {
    fn run_body(ctx: &mut JobCtx<'_>) -> Result<Job30Run> {
        let mut mem = ImageMemory::live()?;
        let image = (mem.global(0) - PE_BIAS) as *const u8;
        let phase = ctx.job.argument as usize;
        let tls_base = guest_tls();
        let mut run = Job30Run { view: mem.u32_at(phase + PHASE_VIEW)?, ..Default::default() };
        let flags = PhaseFlags(mem.u8_at(phase + PHASE_FLAGS)?);
        run.flags = flags.0;

        // Step 1.
        omit("02DA5052 sceAgcCbReleaseMem frame-progress label", "AGC label write; no native frame-progress label owner");
        let main_view_marker = match tls_base {
            Some(t) => {
                let old = mem.u32_at(t - tls::MAIN_VIEW)?;
                mem.put_u32(t - tls::MAIN_VIEW, 1)?;
                Some(old)
            }
            None => {
                omit("fs:-0xA3C main-view marker", "guest TLS of the job thread unknown");
                None
            }
        };

        // Step 2.
        if flags.default_state() {
            omit("02DA509D BindRenderPhaseDefaultState(a1+0xEA0)", "console renderer context state");
            if mem.u64_at(mem.global(POST_CAMERA_WEAK_CELL))? != 0 {
                omit("02DA50B1 RetailPostCameraSecondWeakCell hook", "instrumentation hook slot is set; not called natively");
            }
            match tls_base {
                Some(t) => {
                    let lane = mem.u8_at(t - tls::LANE)? as usize;
                    let input = mem.u64_at(mem.global(TEMPORAL_INPUT_08))?;
                    mem.put_u64(mem.global(PHASE_INPUT_TABLE) + 8 * (lane + PHASE_INPUT_SLOT), input)?;
                }
                None => omit("02DA50CE CDC68D0[lane+547] store", "guest TLS lane of the job thread unknown"),
            }
            if flags.post_chain() {
                // The 03837D00 entry contract: `SKYLINEVICE_NATIVE_POST=1` runs the native chain,
                // `observe` logs its gates; otherwise (stock) the call is omitted by name, as the
                // stock body cannot run without the console context here.
                match entry::mode() {
                    entry::MODE_NATIVE => {
                        run.post =
                            Some(entry::run_native_post_call(image, run.view as i32, CALLER_UI_COMPOSITE, ctx, true)?);
                    }
                    entry::MODE_OBSERVE => {
                        entry::observe(image, run.view as i32, CALLER_UI_COMPOSITE);
                        omit("02DA50E4 RenderFrameWithTemporalReconstruction", "SKYLINEVICE_NATIVE_POST=observe: gates logged only");
                    }
                    _ => omit("02DA50E4 RenderFrameWithTemporalReconstruction", "SKYLINEVICE_NATIVE_POST is not 1"),
                }
            }
        }

        // Step 3.
        ctx.select_range(RANGE_UI)?;
        run.ranges.push(RANGE_UI);
        omit("02DA5123 BindRenderPhaseDefaultState(a1+0x770) and the ctx+74284 state-stack push", "console renderer context state");

        // Step 4.
        let selection = output_select::select(&LiveSelector { mem: &mem, tls: tls_base });
        sv_core::startup_guard_log::observe_once("job 30 output selection", selection_key(&selection), || {
            format!("SkylineVice job 30 (02DA4F70) view {}: step 4 selects {selection:?}", run.view)
        });
        if !matches!(selection.ui_target().0, ColorArm::SelectedOutput { .. }) {
            omit("step 4 non-primary output arm", "only the SelectedOutput arm (primary lease) has a native target; W11");
        }
        omit(
            "02DA5302..02DA548B SelectRenderPhaseColorTargets / DepthTarget / PrepareSelectedRenderTargets",
            "attachment selection on the console context; the first recorder drawing on the selected output binds it",
        );
        run.selection = Some(selection);
        let live = LiveSelector { mem: &mem, tls: tls_base };
        // AB11 section 6: the Scaleform default target of this job follows the step-4 selection.
        let ui_target = job30_ui::target_for(run.view, &selection, &live, &job30_ui::LiveSceneRecords);
        let _ui_scope = job30_ui::Job30UiScope::enter(ui_target);

        // Step 5.
        if job30_ui::observe_bank_block(&live) != 0 {
            omit(
                "02DA550F..02DA7390 step-5a ordered-UI rectangle sub-block (dword_CD27E70 > 0)",
                "the DeadEyeTargets / TurbulentDisplace rectangle payloads (CD27530) have no native recorder (AB11 section 2)",
            );
        }
        omit(
            "02DA54A8..02DA739D sub_1203FF0, TLS flag stores, BuildRetailRegularContextConstantPayloads and the ordered-UI composite bank passes",
            "no native owner; their console-context state and draws are not reproduced",
        );
        if flags.ui_prepass() {
            omit("02DA739D PrepareSelectedRenderTargets(ctx, 15, 0, 0) (bit 2 one-shot UI prepass)", "no native owner (W11)");
        }

        // Step 6.
        if selection.ordered_ui_source() && ui_composite_post_bank_has_work(&mem)? {
            ctx.select_range(RANGE_UI_COMPOSITE_POST)?;
            run.ranges.push(RANGE_UI_COMPOSITE_POST);
            omit(
                "02DA74D7..02DA766E range 183 UiCompositePostBank: RecordPostFxLutBake x2, RecordPostFxCompositeCompute, sub_12DE6D0 x2",
                "no native recorder (W11)",
            );
        }

        // Step 7 (02DA7683): gate bytes; the v509 composite stays omitted until wave 2.
        job30_ui::observe_step7(run.view, job30_ui::Step7Gates::read(&live, &selection), &selection);
        if selection.ordered_ui_source() {
            omit(
                "02DA7683..02DA797B MarkRetailOrderedUiRenderCallback, CompositeRetailSelectedColorIntoOutput 02F5F0C0(v509, 0)",
                "the ordered-UI source composite has no native source lease (wave 2)",
            );
        }

        // Step 8 (02DA7836..02DA7876) in stock order.
        run.step8 = Some(job30_ui::step8(&live, &ui_target, &omit, &LiveDraws { image }));

        // Step 9.
        omit(
            "02DA7907..02DA7A5E SubmitAndRolloverRendererCommandSpanAlt, PopRendererStateStack, tail 02F5F0C0, ActivateCameraForRendererWorker(0, 1), context depth/stencil defaults",
            "submission belongs to the frame graph; the rest is console-context state or W11",
        );
        if let (Some(t), Some(old)) = (tls_base, main_view_marker) {
            mem.put_u32(t - tls::MAIN_VIEW, old)?;
        }
        ctx.end_job();
        Ok(run)
    }
}

fn selection_key(selection: &OutputSelection) -> u64 {
    let source = selection.source.map_or(0, job30_ui::arm_key);
    source << 24
        | job30_ui::arm_key(selection.destination) << 8
        | u64::from(selection.depth == output_select::DepthArm::TemporalInput08) << 1
        | u64::from(selection.ordered_ui_source())
}

impl NativeJob for Job30 {
    fn name(&self) -> &'static str {
        "type 30 RecordRetailOrderedUiCompositePass_Phase30Job (native post chain + ordered UI scaffolding, U3 W0)"
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let run = Self::run_body(ctx)?;
        sv_core::startup_guard_log::observe_once("job 30 run", u64::from(run.flags), || {
            let post = match &run.post {
                None => "not run natively (phase flags & 3 != 3, or SKYLINEVICE_NATIVE_POST != 1)".to_string(),
                Some(PostCall::Ran(report)) => format!("ran, recorded [{}]", report.recorded.join(" ")),
                Some(PostCall::Omitted(refusal)) => format!("omitted by name ({})", refusal.pass),
            };
            format!(
                "SkylineVice job 30 (02DA4F70) view {} flags {:#04x}: post chain {post}; ranges {:?}",
                run.view, run.flags, run.ranges
            )
        });
        Ok(())
    }
}

/// `(body VA, owner)` for the render-job registry (registered under the body VA; U1 resolves
/// the record's thunk `02DA4F60` to it).
pub(crate) fn owner() -> (u32, Arc<dyn NativeJob>) {
    (JOB_FN, Arc::new(Job30))
}
