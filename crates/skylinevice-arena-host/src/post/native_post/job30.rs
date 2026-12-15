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
//! | 4 | `02DA5231..02DA548B` | output selection + `SelectRenderPhaseColorTargets`/`DepthTarget`/`PrepareSelectedRenderTargets` | [`super::output_select::select`] evaluated; with an ordered-UI source and resolved records the job-30 ordered-UI scope binds colour + depth (no clear, no primary, AD5d) |
//! | 5 | `02DA54A8..02DA739D` | `sub_1203FF0`, TLS flag stores, `BuildRetailRegularContextConstantPayloads` and the ordered-UI composite bank passes; bit 2 `PrepareSelectedRenderTargets(ctx, 15, 0, 0)` | omitted by name |
//! | 6 | `02DA73FC`/`02DA744C`..`02DA766E` | range 183 when `v509` and `UiCompositePostBank` has work: LUT bake x2, composite compute, `sub_12DE6D0` x2 | range 183 selected when stock would; recorders omitted (W11) |
//! | 7 | `02DA7683..02DA797B` | `MarkRetailOrderedUiRenderCallback`, `02F5F0C0(v509, 0)` arms | gate bytes logged once ([`super::job30_ui::observe_step7`]); composite omitted by name (wave 2) |
//! | 8 | `02DA7836..02DA7876` | `sub_5251F00(0)`, `DrawRetailQrCode`, scheduler once-byte, `DrawOrderedUiRecordBanks(0)`, `sub_5251F00(1)` | [`super::job30_ui::step8`] on the job-30 ordered-UI scope opened after step 4 (AD5d, `startup_job30_ui_scope`: scene attachments 7 and 3/5, no primary, no clear): both fades through the regular fade owner when their gate holds, `DrawOrderedUiRecordBanks(0)` run stock; QR omitted by name; Scaleform target override with the resolved engine records ([`super::job30_ui::Job30UiScope`]) |
//! | 9 | `02DA7907..02DA7A5E` | span submit, `PopRendererStateStack`, tail `02F5F0C0`, `ActivateCameraForRendererWorker(0, 1)`, context depth/stencil defaults, `fs:-0xA3C` restore, `EndRenderPhaseJob` | close the ordered-UI scope, record the ordinary scene 7 to primary pass 92, restore TLS and end the job |
//!
//! The last native write onto the selected output (when any recorder made one) is handed to the
//! world frame's `record_world_terminal_write` by `run_native_post_call`. With no PO recorder
//! registered (contract section 3) the frame still presents the job-62 clear, logged by name.

use std::sync::Arc;

use anyhow::{Context as _, Result};
use sv_frame::frame_graph::{JobCtx, NativeJob, RangeId};

use super::entry::{self, CALLER_UI_COMPOSITE, PostCall};
use super::job30_ui;
use super::output_select::{self, OutputSelection, SelectorTitle};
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

/// `DrawOrderedUiRecordBanks` (ELF `018E4600`, called at `02DA7860` with `edi = 0`) and its
/// first 16 bytes from the ELF (`zword site 018E4600 --length 16`): `push rbp; mov rbp, rsp;
/// push r15..r12; push rbx; push rax; mov ebx, edi`.
pub(crate) const DRAW_ORDERED_UI_RECORD_BANKS: u32 = 0x018E_4600;
pub(crate) const ORDERED_BANKS_PROLOGUE: [u8; 16] =
    [0x55, 0x48, 0x89, 0xE5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x50, 0x89, 0xFB];

/// The live step-8 draws (AD5d) on the open job-30 ordered-UI scope.
struct LiveDraws {
    image: *const u8,
    tls: Option<usize>,
    banks: *const u8,
}

impl job30_ui::Step8Draws for LiveDraws {
    fn fade(&self, colour: std::num::NonZeroUsize) -> Result<bool> {
        let tls = self.tls.context("guest TLS of the job thread unknown (the fade reads TLS-0x28)")?;
        // SAFETY: `image` is the mapped retail image of the running job (run_body), `tls` this
        // worker's guest TLS pointer; the job-30 scope is open.
        unsafe {
            crate::startup_output::startup_regular_ui::startup_ui_context::job30_fade(self.image, tls as *const u8, colour.get())
        }
    }

    fn ordered_banks(&self) -> Result<()> {
        // 018E4600 calls CompositeRetailOrderedUiHdrOutput 018E4F80 unconditionally. With
        // `g_retailActiveRenderCallbackRecord` 0E6B7038 empty (in-game job 30) its body runs from
        // LABEL_7 018E5003, where the installer cut hands it to the native owner
        // (`ordered_hdr::run_live`, AI2): the null RendererOutputColorTargetArray (018E507C) is
        // never read.
        // SAFETY: reads the verified title prologue, then calls the stock CPU function (SysV, edi =
        // 0 as at 02DA785x). No native borrow is held: its hooks reach the UI owners through the
        // open job-30 scope.
        unsafe {
            let prologue = std::slice::from_raw_parts(self.banks, ORDERED_BANKS_PROLOGUE.len());
            anyhow::ensure!(
                prologue == ORDERED_BANKS_PROLOGUE,
                "unexpected DrawOrderedUiRecordBanks prologue at 018E4600: {prologue:02x?}"
            );
            let banks = std::mem::transmute::<*const u8, unsafe extern "sysv64" fn(u32)>(self.banks);
            banks(0);
        }
        Ok(())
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
        omit(
            "02DA5302..02DA548B SelectRenderPhaseColorTargets / DepthTarget / PrepareSelectedRenderTargets",
            "console-context selection; natively the job-30 ordered-UI scope binds the resolved records (AD5d), no clear",
        );
        run.selection = Some(selection);
        let live = LiveSelector { mem: &mem, tls: tls_base };
        // AB11 section 6: the Scaleform default target of this job follows the step-4 selection.
        let ui_target = job30_ui::target_for(run.view, &selection, &live, &job30_ui::LiveSceneRecords);
        let _ui_scope = job30_ui::Job30UiScope::enter(ui_target);
        // AD5d: the job's own ordered-UI scope over the step-4 records (no primary, no clear),
        // closed in stock order at step 9 or by its drop guard.
        let ordered_ui = match (ui_target.records, ui_target.depth_attachment) {
            (Some((colour, depth)), Some(depth_index)) if selection.ordered_ui_source() => {
                // SAFETY: the mapped retail image on the renderer worker inside the job; no
                // rendering scope is open on the frame recording between job steps.
                match unsafe { crate::startup_job30_ui_scope::Job30OrderedUiScope::open(image as usize, colour, depth, depth_index) } {
                    Ok(scope) => Some(scope),
                    Err(error) => {
                        sv_core::startup_guard_log::observe_once("job 30 ordered ui scope refused", 0, || {
                            format!(
                                "SkylineVice job 30 (02DA4F70) view {}: ordered-UI scope over colour {colour:#x} / depth \
                                 {depth:#x} (scene attachment {depth_index}) refused by name: {error:#}",
                                run.view
                            )
                        });
                        None
                    }
                }
            }
            _ => None,
        };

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
                "02DA7683 step 7 MarkRetailOrderedUiRenderCallback and conditional 02F5F0C0 arms",
                "step 7 callback and composite recording pending",
            );
        }

        // Step 8 (02DA7836..02DA7876) in stock order.
        let draws = LiveDraws {
            image,
            tls: tls_base,
            banks: mem.global(DRAW_ORDERED_UI_RECORD_BANKS) as *const u8,
        };
        // AL2: the 018E4F80 body cut inside DrawOrderedUiRecordBanks(0) records on this job's
        // ring and a post frame record over the frame's primary lease (same owners as the post
        // chain); its last write onto the selected output is handed to the world frame after.
        let mut ordered_record = output_select::frame_record(run.view as i32, None);
        let ring = crate::native_mainview::job::services(ctx).map(|(_, ring)| ring);
        {
            // SAFETY: the ring and the record outlive the guard; step 8 does not touch `ctx` or
            // `ordered_record` while the guard is alive (it only calls the stock functions).
            let _post_scope = unsafe { super::live_env::JobPostScope::enter(image as usize, ring, &mut ordered_record) };
            run.step8 = Some(job30_ui::step8(&live, &ui_target, ordered_ui.is_some(), &omit, &draws));
        }
        if let Ok(frame) = &mut ordered_record {
            let (last, superseded) = frame.take_output_writes();
            if let Some(write) = last {
                if let Err(error) =
                    crate::startup_output::startup_regular_finish::world_frame_end::hand_off_world_output_write(
                        "job30.post", write, superseded,
                    )
                {
                    sv_core::startup_guard_log::observe_once("job 30 ordered hdr output hand-off", 0, || {
                        format!("SkylineVice job 30 (02DA4F70) view {}: 018E4F80 output write hand-off refused: {error:#}", run.view)
                    });
                }
            }
        }

        // Step 9: the scope closes in stock order (PopRendererStateStack, attachment hand-off).
        let closed = ordered_ui.and_then(|scope| {
            let recording = scope.recording();
            let loaded = scope.close();
            if let Err(error) = loaded {
                sv_core::startup_guard_log::observe_once("job 30 ordered ui scope close", 0, || {
                    format!("SkylineVice job 30 (02DA4F70) view {}: ordered-UI scope close on {recording:?}: {error:#}", run.view)
                });
                return None;
            }
            if !matches!(loaded, Ok(true)) {
                omit("02DA797B pass 92", "UI colour was discarded or ordered content is incomplete");
                return None;
            }
            Some(recording)
        });
        drop(_ui_scope);
        let tail = run_tail(&live, &selection, closed);
        omit(
            "02DA7907..02DA7A5E SubmitAndRolloverRendererCommandSpanAlt, ActivateCameraForRendererWorker(0, 1), context depth/stencil defaults",
            "submission belongs to the frame graph; the rest is console-context state",
        );
        if let (Some(t), Some(old)) = (tls_base, main_view_marker) {
            mem.put_u32(t - tls::MAIN_VIEW, old)?;
        }
        ctx.end_job();
        tail?;
        Ok(run)
    }
}

// 02F5F305..02F5F3ED selects the camera for the composite, then
// restores the caller's camera. Capture only the blocks consumed by
// this pass. The native recorder does not mutate the engine's active slot.
fn tail_camera(mem: &dyn TitleMemory, tls: usize) -> Result<([u8; 0x1d0], [f32; 6])> {
    for cell in [0x0A3E9CC8, 0x0A3E9CD0, POST_CAMERA_WEAK_CELL] {
        anyhow::ensure!(mem.u64_at(mem.global(cell))? == 0, "pass 92 camera override at {cell:08X}");
    }
    let index = crate::startup_output::stock_camera_index(
        mem.u8_at(tls - 0x3f8)?, mem.u64_at(tls - 0x20)? as usize, mem.u8_at(tls - 0x144)?);
    anyhow::ensure!(index < 6, "pass 92 camera index {index} outside prepared bank");
    let camera = mem.u64_at(mem.global(0x0E3D0370) + index * 8)? as usize;
    anyhow::ensure!(camera != 0, "pass 92 camera slot {index} empty");
    anyhow::ensure!(mem.u8_at(camera + 0x716)? == 1, "pass 92 camera {index} needs alternate projection");
    let mut constants = [0; 0x1d0];
    mem.read(camera + 0x240, &mut constants)?;
    let mut viewport = [0.; 6];
    for (i, v) in viewport.iter_mut().enumerate() {
        *v = mem.f32_at(camera + 0x718 + 4 * i)?;
    }
    Ok((constants, viewport))
}

fn run_tail(live: &LiveSelector<'_>, selection: &OutputSelection, closed: Option<sv_frame::FrameGeneration>) -> Result<()> {
    let route = job30_ui::tail_route(live, selection);
    let job30_ui::TailRoute::Composite(request) = route else {
        sv_core::startup_guard_log::observe_once("job 30 tail gate", u64::from(selection.ordered_ui_source()), || {
            format!("SkylineVice job 30 02DA797B gated off: {route:?}")
        });
        return Ok(());
    };
    // Acquire on every selected call, even when the observation has already been logged.
    // This does not publish an output write until the pass has actually recorded.
    let endpoints = request.pass92_endpoints(closed);
    let key = job30_ui::arm_key(request.source) << 40
        | job30_ui::arm_key(request.destination) << 24
        | u64::from(request.hdr) << 16
        | u64::from(closed.is_some()) << 9
        | u64::from(endpoints.is_ok()) << 8
        | endpoints.as_ref().err().map_or(0, |error| u64::from(error.mask));
    sv_core::startup_guard_log::observe_once("job 30 tail composite", key, || match &endpoints {
        Ok(pass) => format!(
            "SkylineVice job 30 02DA797B -> 02F5F0C0 {:?}: pass 92 scene 7 sampled source {:#x} previous layout={:?} stage={:?} access={:?}, primary generation={} extent={:?} on {:?}, endpoints acquired",
            pass.request, pass.colour.title_identity(), pass.previous.layout, pass.previous.stage,
            pass.previous.access, pass.output.output_generation, pass.output.facts.fact().extent, pass.output.frame
        ),
        Err(error) => format!("SkylineVice job 30 02DA797B -> 02F5F0C0 {request:?} omitted: {error:#}"),
    });
    let Ok(pass) = endpoints else { return Ok(()) };
    if request.destination_cell != 0 || request.hdr != 0 {
        omit("02DA797B pass 92 destination", "only the ordinary implicit world primary is owned");
        return Ok(());
    }
    let camera = live.tls.context("missing camera TLS").and_then(|tls| tail_camera(live.mem, tls));
    let (constants, viewport) = match camera {
        Ok(pair) => pair,
        Err(error) => {
            sv_core::startup_guard_log::observe_once("job 30 tail camera", key, || {
                format!("SkylineVice job 30 pass 92 omitted: {error:#}")
            });
            return Ok(());
        }
    };
    crate::startup_output::startup_world_composition::record(
        pass.colour, pass.output.frame, pass.output.facts.fact().image, &constants, viewport,
    ).context("job 30 pass 92 scene 7 to world primary")?;
    sv_core::startup_guard_log::observe_once("job 30 tail recorded", key, || {
        format!("SkylineVice job 30 pass 92 recorded on {:?}, submission pending", pass.output.frame)
    });
    Ok(())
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
        // 0163C060: phase-flag bit 0 = byte [AFAB5B0 + 0x10 + (current thread != [AFAB5B0])]
        // (frame-scheduler owner struct, 03021170). Diagnostic: which byte the producer read.
        {
            use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
            let state = (|| -> Result<String> {
                let m = ImageMemory::live()?;
                let s = m.global_ptr(0x0AFA_B5B0)?;
                anyhow::ensure!(s != 0, "AFAB5B0 null");
                Ok(format!(
                    "owner thread {:#x} +8={:#x} +C={:#x} +10={} +11={} +18={} +19={}",
                    m.u64_at(s)?, m.u8_at(s + 8)?, m.u32_at(s + 12)?, m.u8_at(s + 0x10)?, m.u8_at(s + 0x11)?,
                    m.u8_at(s + 0x18)?, m.u8_at(s + 0x19)?
                ))
            })();
            let key = state.as_ref().map(|t| t.len() as u64 ^ u64::from(run.flags) << 32).unwrap_or(0);
            sv_core::startup_guard_log::observe_once("job 30 scheduler owner", key, || {
                format!("SkylineVice job 30 flags {:#04x}: scheduler owner struct {state:?}", run.flags)
            });
        }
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

#[test]
fn tail_camera_uses_prior_active_pointer_and_both_selectors() -> Result<()> {
    use crate::native_geometry::title_mem::FakeMemory;
    let mut m = FakeMemory::default();
    let tls = 0x30000;
    let array = m.global(0x0E3D0370);
    for index in 0..6 {
        let camera = 0x50000 + index * 0x1000;
        m.put_u64(array + index * 8, camera as u64)?;
        m.write(camera + 0x716, &[1])?;
        m.write(camera + 0x240, &[index as u8])?;
        m.write(camera + 0x720, &3840f32.to_le_bytes())?;
    }
    assert_eq!(tail_camera(&m, tls)?.0[0], 0);
    m.put_u64(tls - 0x20, 0x50000)?;
    m.write(tls - 0x144, &[1])?;
    m.write(tls - 0x3f8, &[2])?;
    let (camera, viewport) = tail_camera(&m, tls)?;
    assert_eq!((camera[0], viewport[2]), (4, 3840.0));
    m.put_u64(m.global(POST_CAMERA_WEAK_CELL), 1)?;
    assert!(tail_camera(&m, tls).is_err());
    Ok(())
}
