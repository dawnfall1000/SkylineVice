//! World-frame end: the third copy of the frame-end tail in job 64 `06F705E0`
//! (`RunRetailSchedulerFrameCallbackThird`), and the world-frame primary lease acquired at job
//! 62's begin. Contract `docs/engine/boundary-coverage/batch-live1/S-ingame-frame-end.md`
//! sections 2-3, director decision U2 (`U-frame-end-decisions.md`).
//!
//! A world frame is begun by job 62 `06F684C0` (`RunInitialFrameSetup` call `06F684EA`, the
//! non-admitted native begin) and ended by job 64, the last job of the frame in ring FIFO order.
//! It has no regular attachment pass (`0113CB41`), no regular UI prepass (`0113CF44`) and no
//! `0xBB` range step: its scene, post chain and UI are recorded by jobs 1, 11, 13, 14, 15, 30 and
//! 16. The regular owners therefore stay with the ordinary wrapper `01A1E520`, and the third copy
//! has its own two owners:
//!
//! | ELF VA | stock | owner |
//! |---|---|---|
//! | `06F684EA` | `RunInitialFrameSetup` (job 62) | [`begin_world_frame_primary`] after the native begin: primary lease of `(output generation, frame.output_slot)` plus its recorded clear |
//! | `06F70AF5` | `SwitchRetailLegacyCommandRange(ctx, 192)` | [`skylinevice_set_world_frame_end_range`] (S 3.1) |
//! | `06F70B41` | `FinishRetailFrameEnd(RendererStartupOwner)` | [`skylinevice_finish_and_present_world_frame`] (S 3.2) |
//!
//! What is presented is always the swapchain image of the primary lease (the native image behind
//! `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`), never the scene colour. A
//! native pass that writes the selected output target records its write with
//! [`record_world_terminal_write`]; the last one is the terminal write. When no pass wrote the
//! lease the begin's clear is presented and the frame is logged by name every time.
use super::frame_end_deferred::{DeferredReleases, stamp_ring_is_native};
use super::regular_present_tail::RegularPresentTail;
use crate::startup_heartbeat_witness::mark as mark_world;
use super::{RegularPrimaryWrite, RegularTimingDone, finish_no_pair_timing};
use crate::startup_frame_admission::{FrameAdmission, current as admission_marker};
use crate::startup_frame_end_timing::{TickScale, calculate_worker_interval};
use crate::startup_frame_output::PresentResult;
use crate::startup_frame_pacing::RegularPacing;
use crate::startup_title_memory::SampleTitleTick;
use crate::startup_worker_context::WORKER_CONTEXT;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::recording_scope::{Producer, current_native_recording};
use sv_frame::startup_regular_finish::{
    FinishDisposition, RegularPresentReceipt, WorldFinishTarget, WorldFrame, WorldPresentRoute,
    finish_regular_frame,
};

/// Job 62 `RunHairKeyBankTransferCallback`: its `RunInitialFrameSetup` call begins the world frame.
pub(crate) const WORLD_BEGIN_JOB_FN: u32 = 0x06F6_84C0;
/// Job 64 `RunRetailSchedulerFrameCallbackThird`: the world frame's last job and its frame end.
pub(crate) const WORLD_END_JOB_FN: u32 = 0x06F7_05E0;
/// Stock range id of `06F70AF5` (`011F5120(ctx, 192)`).
pub(crate) const WORLD_END_RANGE: u32 = 0xC0;

/// Body VA of the queued job whose recording scope is innermost on this thread (native-owned or
/// stock-replayed bracket of the armed consumer).
fn running_job() -> Option<u32> {
    match current_native_recording()?.producer {
        Producer::Job { fn_va, .. } | Producer::StockJob { fn_va, .. } => Some(fn_va),
        _ => None,
    }
}

/// Bit 0 of the armed consumer: Subrender fan-out (08BD1BD3) is forced inline, so every job
/// popped before this one has run to completion on this consumer.
fn fan_out_inline() -> bool {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        crate::startup_frame_graph_jobs::skylinevice_native_jobs_enabled
            .load(std::sync::atomic::Ordering::Acquire)
            & 1
            == 1
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        false
    }
}

/// Acquire the world frame's primary lease at job 62's begin (S 3.2 item 3) and record its clear
/// to the primary's pending title clear value, so every world frame owns exactly one lease from
/// its first job on. Returns false (nothing done) when the begin is not job 62's: the other
/// non-admitted begins (alternate output `05308C64`, scheduler-first `06F64C55`) keep their own
/// primary producers (`skylinevice_record_regular_attachments`, `skylinevice_prepare_startup_primary`).
///
/// # Safety
/// Called on the frame owner thread right after `begin_owned_frame_with` began the recording.
pub(crate) unsafe fn begin_world_frame_primary(_image: *mut u8) -> Result<bool> {
    if running_job() != Some(WORLD_BEGIN_JOB_FN) {
        return Ok(false);
    }
    ensure!(
        admission_marker() == Some(FrameAdmission::NonAdmitted),
        "world frame begin without the non-admitted begin marker ({:?})",
        admission_marker()
    );
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing world frame owner")?;
        context.slot.cpu_state(owner)?;
        let facts = context.app_output.context("missing committed world frame output")?;
        let output = context.primary_output.as_ref().context("missing Vulkan output owner")?;
        let frame = context.first_frame.as_mut().context("missing world frame recording owner")?;
        let key = frame.commands.active().context("world frame begin has no active recording")?.key();
        mark_world(u64::from(key.epoch()), |w| &w.begin);
        ensure!(
            frame.owner == owner
                && frame.primary.is_none()
                && frame.world_frame.is_none()
                && frame.regular_pass.is_none()
                && frame.mode.is_none(),
            "world frame begin for {key:?} already has a primary lease, pass or mode"
        );
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: facts.extent };
        let lease = output
            .lock()
            .ok()
            .context("world frame output lock poisoned")?
            .record_primary_clear(&mut frame.commands, facts.generation, frame.output_slot, area)?;
        ensure!(lease.frame == key, "world frame primary lease belongs to {:?}, not {key:?}", lease.frame);
        frame.primary = Some((Arc::clone(output), lease));
        frame.world_frame = Some(WorldFrame::new(key, frame.output_slot));
        if crate::startup_guard_log::trace_renderer_frame(key.epoch()) {
            eprintln!(
                "SkylineVice world frame {key:?} (job 62 06F684EA): primary lease of output generation {}, title slot {} acquired and cleared",
                facts.generation, frame.output_slot
            );
        }
        Ok(true)
    })
}

/// The primary lease of the active recording as the native post frame record sees it (U3 section
/// 4: the native identity of `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`).
pub(crate) struct PrimaryOutputSnapshot {
    pub frame: sv_frame::FrameGeneration,
    /// The recording is a world frame begun by job 62 (`06F684EA`).
    pub world_frame: bool,
    pub facts: crate::native_post::compute::Attested<crate::native_post::compute::ImageFacts>,
    pub device_epoch: u64,
    pub owner_instance: u64,
    pub output_generation: u64,
    /// Keeps the shared output (and so the image and view) alive.
    pub lease: Arc<dyn Send + Sync>,
}

/// Snapshot of the active recording's primary lease, attested by its output owner. Error (named)
/// when the frame has no recording or no primary lease yet, or the context is borrowed.
pub(crate) fn current_primary_output() -> Result<PrimaryOutputSnapshot> {
    WORKER_CONTEXT.with(|cell| {
        let context = cell.try_borrow().ok().context("worker frame context is borrowed")?;
        let frame = context.first_frame.as_ref().context("no frame recording owner")?;
        let key = frame.commands.active().context("no active frame recording")?.key();
        let (output, primary) = frame
            .primary
            .as_ref()
            .with_context(|| format!("recording {key:?} has no primary lease yet"))?;
        ensure!(primary.frame == key, "primary lease belongs to {:?}, not the active {key:?}", primary.frame);
        let world_frame = frame.world_frame.as_ref().is_some_and(|world| world.frame == key);
        let guard = output.lock().ok().context("primary output lock poisoned")?;
        let facts = guard.primary_image_facts(primary)?;
        Ok(PrimaryOutputSnapshot {
            frame: key,
            world_frame,
            facts,
            device_epoch: guard.device_identity(),
            owner_instance: Arc::as_ptr(output) as usize as u64,
            output_generation: primary.lease.generation(),
            lease: Arc::clone(output) as Arc<dyn Send + Sync>,
        })
    })
}

/// Hand job 30's last native write onto the selected output to the world frame (U3 W0): the
/// terminal write candidate goes to [`record_world_terminal_write`]; the replaced write and the
/// writes the post frame record superseded keep their sampled backing on the recording until
/// its fence.
pub(crate) fn hand_off_world_output_write(
    producer: &'static str,
    write: RegularPrimaryWrite,
    superseded: Vec<RegularPrimaryWrite>,
) -> Result<()> {
    let frame = write.frame;
    let destination = write.destination;
    let source = match &write.source {
        super::RegularPrimarySource::Sampled { sample, .. } => {
            Some((sample.image, sample.view, sample.title_view, sample.extent))
        }
        super::RegularPrimarySource::Direct => None,
    };
    let replaced = record_world_terminal_write(write)?;
    // The last accepted write for this epoch supplies native.present.
    sv_core::svtrace::emit("native.world_write", |e| {
        use ash::vk::Handle;
        e.owner(producer)
            .generation(u64::from(frame.epoch()))
            .u("slot", frame.slot() as u64)
            .u("frame_generation", frame.generation())
            .u("destination", destination.as_raw())
            .u("superseded", superseded.len() as u64 + u64::from(replaced.is_some()));
        if let Some((image, view, title_view, extent)) = source {
            e.s("route", "sampled")
                .u("source_image", image.as_raw())
                .u("source_view", view.as_raw())
                .u("title_view", title_view as u64)
                .u("width", u64::from(extent.width))
                .u("height", u64::from(extent.height));
        } else {
            e.s("route", "direct");
        }
    });
    let backings: Vec<Arc<dyn Send + Sync>> = replaced
        .into_iter()
        .chain(superseded)
        .filter_map(|write| match write.source {
            super::RegularPrimarySource::Sampled { backing, .. } => Some(backing),
            super::RegularPrimarySource::Direct => None,
        })
        .collect();
    if backings.is_empty() {
        return Ok(());
    }
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let frame = context.first_frame.as_mut().context("missing world frame")?;
        let key = frame.commands.active().context("missing world frame recording")?.key();
        for backing in backings {
            frame.commands.retain(key, backing)?;
        }
        Ok(())
    })
}

/// A native pass wrote the selected output target of the current world frame (PO-28 chain output,
/// ordered-UI composite `02F5F0C0`, a Scaleform draw on that target). The latest write is the
/// terminal write; the replaced one is returned so the caller retains its backing.
/// Caller: the job-30 owner (`native_post::job30`, U3 W0) through [`hand_off_world_output_write`].
/// Until a job-30 recorder writes the lease, every world frame presents the job-62 clear and is
/// logged by name at the finish.
pub(crate) fn record_world_terminal_write(write: RegularPrimaryWrite) -> Result<Option<RegularPrimaryWrite>> {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let frame = context.first_frame.as_mut().context("missing world frame")?;
        let (_, primary) = frame.primary.as_ref().context("world output write without a primary lease")?;
        ensure!(
            write.destination == primary.image,
            "world output write targets {:?}, not the primary lease {:?}",
            write.destination,
            primary.image
        );
        frame
            .world_frame
            .as_mut()
            .context("output target write outside a world frame")?
            .record_terminal_write(write)
    })
}

/// Native `SwitchRetailLegacyCommandRange(ctx, 192)` at `06F70AF5` of the third copy (S 3.1).
///
/// # Safety
/// Called by the `06F70AF5` thunk only when the stock TLS renderer context is null (`rdi == 0`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_set_world_frame_end_range(image: *const u8, mode: u32) -> bool {
    let _ = image;
    crate::startup_guard_log::effect_bridge("world frame end range", || {
        ensure!(mode == WORLD_END_RANGE, "unexpected world frame end range {mode:#x}");
        // Admission source of truth: the marker the non-admitted job-62 begin set.
        ensure!(
            admission_marker() == Some(FrameAdmission::NonAdmitted),
            "world frame end range without the non-admitted job-62 begin marker ({:?})",
            admission_marker()
        );
        let job = running_job();
        ensure!(
            job == Some(WORLD_END_JOB_FN),
            "world frame end range outside the stock-run job 64 06F705E0 (innermost job {job:08X?})"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing world frame owner")?;
            context.slot.cpu_state(owner)?;
            let frame = context.first_frame.as_mut().context("missing world frame")?;
            let key = frame.commands.active().context("missing world frame recording")?.key();
            let world = frame
                .world_frame
                .as_ref()
                .with_context(|| format!("recording {key:?} has no job-62 world frame begin"))?;
            ensure!(
                frame.owner == owner && world.frame == key,
                "world frame end range of {key:?} does not match the job-62 begin of {:?}",
                world.frame
            );
            ensure!(frame.mode != Some(WORLD_END_RANGE), "world frame end range already issued for {key:?}");
            // JobScope range 192, the last range of the frame. Job 64 runs as a stock body (no
            // native job context): the existing outside-job rule keeps no range state (logged once).
            let _ = crate::native_renderer_context::switch_retail_legacy_command_range(mode);
            frame.mode = Some(WORLD_END_RANGE);
            Ok(())
        })
    })
}

/// Native `FinishRetailFrameEnd(RendererStartupOwner)` at `06F70B41` of the third copy through the
/// flip producer (S 3.2). The caller (stock job 64) retains `ProcessRetailDeferredStreamingReleases`.
///
/// # Safety
/// Called by the `06F70B41` thunk only when the stock TLS renderer context is null; `timing_owner`
/// is the stock RDI and `tick` the pinned stock clock stub.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_and_present_world_frame(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
) -> bool {
    let mut presented_tail = None;
    let mut presented_generation = 0u64;
    match finish_regular_frame(|progress| {
        let byte = |rva| unsafe { image.add(rva).read() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            admission_marker() == Some(FrameAdmission::NonAdmitted),
            "world finish without the non-admitted job-62 begin marker ({:?})",
            admission_marker()
        );
        // 1. Timing owner argument == RendererStartupOwner (0E6B70A8); == frame.timing_owner below.
        ensure!(
            timing_owner != 0
                && qword(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) == timing_owner,
            "world finish timing owner {timing_owner:#x} is not RendererStartupOwner"
        );
        // 2. All jobs of this frame completed: job 64 is the last record of the frame in ring FIFO
        // order and this consumer runs every job inline, so each earlier job has returned.
        let job = running_job();
        ensure!(
            job == Some(WORLD_END_JOB_FN)
                && !sv_frame::frame_graph::job_running_on_thread()
                && fan_out_inline(),
            "world finish outside the stock-run job 64 06F705E0 on the inline consumer (innermost job {job:08X?}, \
             native job context {}, inline fan-out {})",
            sv_frame::frame_graph::job_running_on_thread(),
            fan_out_inline()
        );
        let queue = qword(sv_frame::frame_graph::jobs::layout::QUEUE_CELL_VA as usize + 0x10000);
        if queue != 0 {
            let pending = unsafe { (queue as *const u8).add(sv_frame::frame_graph::jobs::layout::COUNT).cast::<u32>().read_volatile() };
            if pending != 0 {
                sv_core::startup_guard_log::observe_once("world finish ring not empty", u64::from(pending), || {
                    format!("SkylineVice world finish: {pending} render-job record(s) queued behind job 64 (next frame's producers); they are not part of this world frame")
                });
            }
        }
        // 5. Single-output arm (same values the regular owner checks).
        ensure!(
            qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000) == 0
                && qword(sv_core::sym!("RendererInitialFrameSetupObject") + 0x10000) == 0
                && word(sv_core::sym!("FrameSlotFreeListHead") + 0x10000) == u32::MAX
                && qword(sv_core::sym!("FrameSlotFreeListLinks") + 0x10000) == 0
                && ((sv_core::sym!("RendererContextPublicationZeroField") + 0x10000)..0x0e7c_bbc8)
                    .step_by(4)
                    .all(|rva| word(rva) == 0)
                && (0x0e7c_bbc8..0x0e7c_bc08).step_by(8).all(|rva| qword(rva) == 0),
            "unported world frame-end callback or GPU timing records"
        );
        ensure!(
            byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
                && byte(sv_core::sym!("RendererFrameRecordingReadyByte") + 0x10000) == 0
                && byte(sv_core::sym!("RendererFrameInstrumentationEnable") + 0x10000) == 0,
            "unported secondary flip or stock frame instrumentation in the world frame"
        );
        let scale = TickScale::from_bits(word(sv_core::sym!("RetailFrameEndCalibratedTscScale") + 0x10000))?;
        let (key, second) = WORKER_CONTEXT.with_borrow_mut(|context| -> Result<_> {
            let (owner, _) = context.binding.context("missing world frame owner")?;
            context.slot.cpu_state(owner)?;
            let generation = context.app_output.context("missing committed world frame output")?.generation;
            let recipes = context.depth_only_defaults.as_ref().context("missing world frame depth recipes")?;
            let timer = context.timer.as_ref().context("missing world frame timer")?;
            ensure!(timer.pair.is_none(), "world frame has native GPU timing");
            let frame = context.first_frame.as_mut().context("missing world frame")?;
            let key = frame.commands.active().context("missing world frame recording")?.key();
            // 1. Same frame key as the range-192 step and the job-62 begin.
            let world = frame.world_frame.as_ref().with_context(|| format!("recording {key:?} has no job-62 world frame begin"))?;
            ensure!(
                world.frame == key && world.title_slot == frame.output_slot && frame.mode == Some(WORLD_END_RANGE),
                "world finish of {key:?} without its range-192 step (mode {:?}, world frame {:?})",
                frame.mode,
                world.frame
            );
            // 3. The primary lease of (output generation, frame.output_slot).
            let (_, primary) = frame.primary.as_ref().context("missing world-frame primary lease")?;
            ensure!(
                primary.lease.frame() == key
                    && primary.lease.title_slot() == frame.output_slot
                    && primary.lease.generation() == generation,
                "world-frame primary lease {:?}/slot {}/generation {} is not ({key:?}, slot {}, generation {generation})",
                primary.lease.frame(),
                primary.lease.title_slot(),
                primary.lease.generation(),
                frame.output_slot
            );
            progress.admit_recording(
                frame.recording_snapshot(owner, key),
                frame.timing_owner.get(),
                timing_owner,
                (
                    word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000),
                    word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000),
                ),
            )?;
            let timing = timing_owner as *mut u8;
            let start = unsafe { timing.add(0x10).cast::<u64>().read_unaligned() };
            let interval = unsafe { timing.add(0x1c).cast::<f32>() };
            let old = unsafe { interval.read_unaligned() };
            ensure!(start != 0 && old.is_finite() && old >= 0.0, "invalid world frame worker timing input");
            // Stock 0x01A1D7FD..D861, using both real clock samples.
            let first = unsafe { tick() };
            unsafe {
                image
                    .add(sv_core::sym!("RetailFrameEndGlobalClockSample") + 0x10000)
                    .cast::<u64>()
                    .write_unaligned(first)
            };
            crate::startup_heartbeat_witness::note_frame_end(image, u64::from(key.epoch()));
            let second = unsafe { tick() };
            let prefix = calculate_worker_interval(scale, start, first, second, old)?;
            unsafe { interval.write_unaligned(prefix.interval) };
            // Stock 0x01A1D87D and D940: the disabled then the first depth-only preset, stencil FF,
            // onto the pending graphics defaults this frame carries.
            match frame.regular_inherited_defaults.as_mut().or(frame.worker_defaults.as_mut()) {
                Some(defaults) => {
                    for recipe in [recipes[6], recipes[0]] {
                        if defaults.depth != recipe {
                            defaults.depth = recipe;
                            defaults.dirty |= 1 << 20;
                        }
                        if defaults.stencil_reference != 0xff {
                            defaults.stencil_reference = 0xff;
                            defaults.dirty |= 1 << 25;
                        }
                    }
                }
                None => sv_core::startup_guard_log::observe_once("world finish graphics defaults", 0, || {
                    "SkylineVice world finish: no pending graphics defaults; the 01A1D87D/D940 depth and stencil presets have no native state to update".into()
                }),
            }
            Ok((key, second))
        })?;
        presented_generation = u64::from(key.epoch());
        // 6. No-pair frame timing, then the written (or cleared) primary.
        let timing = unsafe { finish_no_pair_timing(image, key, second, tick)? };
        mark_world(presented_generation, |w| &w.timing_done);
        let (route, receipt, releases, tail) = unsafe { finish_world_primary(image, timing)? };
        receipt.trace();
        if route == WorldPresentRoute::ClearedOnly {
            // 7. A named, visible omission every frame, never a written-frame success.
            eprintln!(
                "SkylineVice world frame presented without a terminal write: {key:?} presented the primary lease cleared at the job-62 begin"
            );
        }
        presented_tail = Some((tail, releases, route));
        Ok(())
    }) {
        FinishDisposition::Presented => {
            crate::startup_frame_admission::finished();
            let (tail, releases, route) = presented_tail.expect("committed world present tail");
            static DIRECT: std::sync::Once = std::sync::Once::new();
            static SAMPLED: std::sync::Once = std::sync::Once::new();
            static CLEARED: std::sync::Once = std::sync::Once::new();
            let (first, route_name) = match route {
                WorldPresentRoute::Direct => (&DIRECT, "direct"),
                WorldPresentRoute::Sampled => (&SAMPLED, "sampled"),
                WorldPresentRoute::ClearedOnly => (&CLEARED, "cleared: no terminal write"),
            };
            first.call_once(|| {
                eprintln!("SkylineVice world frame presented route={route_name} generation={presented_generation}");
            });
            // Stock flip: FinishRetailFrameEnd 06F70B41 -> sceAgcDcbSetFlip 0852213B. One flip per world frame.
            sv_core::svtrace::emit("native.present", |e| {
                e.site(sv_core::sym!("call_FinishRetailFrameEnd_third_copy") as u64)
                    .owner("world.finish_and_present")
                    .generation(presented_generation)
                    .u("flip", sv_core::svtrace::flips() + 1)
                    .s("route", route_name);
            });
            sv_core::svtrace::on_flip();
            mark_world(presented_generation, |w| &w.tail_enter);
            let done = crate::startup_guard_log::effect_bridge("world post-present CPU tail", || unsafe { tail.complete(image, releases) });
            if done {
                mark_world(presented_generation, |w| &w.tail_ok);
            }
            done
        }
        FinishDisposition::Refused => false,
        FinishDisposition::AbortUnsubmitted => {
            crate::startup_frame_admission::finished();
            super::abort_unsubmitted_frame_end();
            false
        }
    }
}

/// S 3.2 item 6 after the timing: validate the lease and terminal write, submit and present the
/// primary lease, flip rate, advance the presented frame. Returns before the stock release tail.
///
/// # Safety
/// As `finish_written_primary`: the terminal producer (if any) recorded its write on this command
/// buffer and closed its scope; on a validation failure before submit the caller aborts the recording.
unsafe fn finish_world_primary(
    image: *mut u8,
    timing: RegularTimingDone,
) -> Result<(WorldPresentRoute, RegularPresentReceipt, DeferredReleases, RegularPresentTail)> {
    let byte = |rva| unsafe { image.add(rva).read() };
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    ensure!(
        unsafe { stamp_ring_is_native(image) },
        "stock submit stamp outstanding: retired {}, pushed {}",
        word(sv_core::sym!("FrameRetireStampReaderSequence") + 0x10000),
        word(sv_core::sym!("RetailSubmitStampPushed") + 0x10000)
    );
    let pacing = unsafe { RegularPacing::read(image)? };
    let pacing_witness = (matches!(pacing, RegularPacing::Arm(_)) && crate::startup_witness_trace::enabled()).then(|| {
        (
            byte(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000),
            word(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000),
            word(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000),
            byte(sv_core::sym!("PrimAgcdirectArmStockOrderAndSteadyNoopImageOperand2") + 0x10000),
        )
    });
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing world frame owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context.first_frame.as_mut().context("missing world frame")?;
        let active = frame.commands.active().context("missing world frame recording")?;
        let key = active.key();
        ensure!(timing.0 == key, "world frame timing belongs to another frame");
        let world = frame.world_frame.as_mut().context("missing world frame of the job-62 begin")?;
        let (world_frame, world_slot) = (world.frame, world.title_slot);
        let terminal = world.take_terminal_write();
        let (output, primary) = frame.primary.as_ref().context("missing world-frame primary lease")?;
        let tail = match &terminal {
            Some(write) => RegularPresentTail::new(write, primary.lease),
            None => RegularPresentTail::cleared(primary.lease, primary.image),
        };
        let (image_index, backing, route) = WorldFinishTarget {
            frame: frame.recording_snapshot(owner, key),
            world_frame,
            world_slot,
            timing_owner: frame.timing_owner.get(),
            output_count: frame.output_count,
            primary,
            is_bound_output: context.primary_output.as_ref().is_some_and(|known| Arc::ptr_eq(known, output)),
            has_output_backing: frame.regular_output_backing.is_some(),
        }
        .validate(
            terminal,
            qword(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000),
            (
                word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000),
                word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000),
            ),
            [
                word(sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000),
                word(sv_core::sym!("RendererConfiguredTargetCount") + 0x10000),
            ],
        )?;
        frame.regular_output_backing = backing;
        let capture = frame.frame_capture.take();
        let epoch = u64::from(key.epoch());
        mark_world(epoch, |w| &w.submit_enter);
        let output_generation = frame.submit_selected_primary(image, true);
        mark_world(epoch, |w| &w.submit_return);
        if let Some(capture) = capture
            && let Some((_, receipt)) = frame.submission.as_ref()
            && receipt.submitted().key() == key
            && matches!(receipt.present(), Ok(PresentResult::Presented | PresentResult::Suboptimal))
        {
            capture.finish(receipt.submitted());
        }
        let output_generation = output_generation?;
        frame.world_frame = None;
        let (_, receipt) = frame.submission.as_ref().context("missing world frame presentation receipt")?;
        let receipt = RegularPresentReceipt::read(receipt, output_generation, image_index)?;
        mark_world(epoch, |w| &w.receipt);
        unsafe {
            pacing.after_present(image, |rate, us, hz| {
                let (output, _) = frame.submission.as_ref().context("missing primary receipt")?;
                let result = output
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .set_flip_rate(output_generation, rate, us, hz);
                if let Some((request, committed_rate, committed_hz, mode)) = pacing_witness {
                    let host = result.as_ref().map_or_else(|error| format!("{error:#}"), |_| "ok".into());
                    crate::startup_witness_trace::emit("c1", sv_core::sym!("call_sceVideoOutSetFlipRate_852232e") as _, "world_flip_rate", format_args!(
                        "epoch={} output={output_generation} request={request:#x} committed_rate={committed_rate} committed_hz={committed_hz} mode={mode} rate={rate} videoout_rate={} period_us={us} logical_hz={hz} host={host}",
                        key.epoch(), rate.saturating_sub(1)));
                }
                result
            })?;
        }
        mark_world(epoch, |w| &w.pacing_done);
        let releases = unsafe { frame.advance_presented_frame(image)? };
        mark_world(epoch, |w| &w.advanced);
        Ok((route, receipt, releases, tail))
    })
}
