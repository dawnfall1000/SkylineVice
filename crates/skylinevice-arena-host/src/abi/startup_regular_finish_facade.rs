//! Arena composition for the regular finish phases. Owns worker TLS and WSI calls.
pub(crate) use sv_frame::startup_regular_finish::{RegularPrimarySource, RegularPrimaryWrite};
use sv_frame::startup_regular_finish::{FinishDisposition, FinishTarget, RegularPresentReceipt, finish_regular_frame};
use crate::startup_frame_commands::FrameGeneration;
use crate::startup_frame_end_timing::{TickScale, calculate_worker_interval};
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_title_memory::SampleTitleTick;
use crate::startup_frame_admission::output_frame_admitted;
use super::abort_unsubmitted_frame_end;
use crate::startup_frame_output::PresentResult;
use crate::startup_frame_pacing::RegularPacing;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

/// Native owner of the stock frame end's console-free deferred work
/// (render-configuration promotion, deferred release ring, stamp ring).
#[path = "startup_frame_end_deferred.rs"]
pub(crate) mod frame_end_deferred;
use frame_end_deferred::{DeferredReleases, stamp_ring_is_native};
#[path = "startup_regular_present_tail.rs"]
mod regular_present_tail;
use regular_present_tail::RegularPresentTail;
/// Third-copy (job 64 `06F705E0`) world-frame end owners and the job-62 world-frame primary (U2).
#[path = "startup_world_frame_end.rs"]
pub(crate) mod world_frame_end;

struct RegularTimingDone(FrameGeneration);

/// Lower the admitted ordinary wrapper's call at ELF 0x01A1E599 through the
/// end of the flip producer. The caller retains the wrapper and release tail.
///
/// # Safety
/// Use only with the matched regular callback, after its terminal primary
/// draw and the wrapper's CPU prefix and scheduler branch. Pass the original
/// timing owner and the pinned stock clock. A false result stops at the guard.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_and_present_regular_frame(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
) -> bool {
    let mut presented_tail = None;
    let mut presented_generation = 0u64;
    match finish_regular_frame(|progress| {
            // r436: per-frame native marker (regular admitted or alternate output 05308C40).
            ensure!(
                unsafe { output_frame_admitted(image) },
                "no regular frame admission"
            );
            let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
            let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
            ensure!(
                timing_owner != 0 && qword(((sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) as _)) == timing_owner,
                "regular finish timing owner changed"
            );
            ensure!(
                qword(((sv_core::sym!("ThirdFinishWeakCell") + 0x10000) as _)) == 0
                    && qword(((sv_core::sym!("RendererInitialFrameSetupObject") + 0x10000) as _)) == 0
                    && word(((sv_core::sym!("FrameSlotFreeListHead") + 0x10000) as _)) == u32::MAX
                    && qword(((sv_core::sym!("FrameSlotFreeListLinks") + 0x10000) as _)) == 0
                    && (((sv_core::sym!("RendererContextPublicationZeroField") + 0x10000) as _)..0x0e7c_bbc8)
                        .step_by(4)
                        .all(|rva| word(rva) == 0)
                    && (0x0e7c_bbc8..0x0e7c_bc08)
                        .step_by(8)
                        .all(|rva| qword(rva) == 0),
                "unported regular frame-end callback or GPU timing records"
            );
            let scale = TickScale::from_bits(word(((sv_core::sym!("RetailFrameEndCalibratedTscScale") + 0x10000) as _)))?;
            let (key, second, write) = WORKER_CONTEXT.with_borrow_mut(|context| -> Result<_> {
                let (owner, _) = context.binding.context("missing regular renderer owner")?;
                context.slot.cpu_state(owner)?;
                let recipes = context
                    .depth_only_defaults
                    .as_ref()
                    .context("missing regular depth recipes")?;
                let timer = context
                    .timer
                    .as_ref()
                    .context("missing regular frame timer")?;
                ensure!(timer.pair.is_none(), "regular frame has native GPU timing");
                let frame = context
                    .first_frame
                    .as_mut()
                    .context("missing regular frame")?;
                let key = frame
                    .commands
                    .active()
                    .context("missing regular recording")?
                    .key();
                progress.admit_recording(frame.recording_snapshot(owner, key),
                    frame.timing_owner.get(), timing_owner,
                    (word(((sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000) as _)), word(((sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000) as _))))?;
                let ui = frame
                    .regular_ui
                    .as_mut()
                    .context("missing regular UI state")?;
                let defaults = frame
                    .regular_inherited_defaults
                    .as_mut()
                    .context("missing regular graphics state")?;
                let timing = timing_owner as *mut u8;
                let start = unsafe { timing.add(0x10).cast::<u64>().read_unaligned() };
                let interval = unsafe { timing.add(0x1c).cast::<f32>() };
                let old = unsafe { interval.read_unaligned() };
                ensure!(
                    start != 0 && old.is_finite() && old >= 0.0,
                    "invalid regular worker timing input"
                );
                let write = ui
                    .take_primary_write()
                    .context("missing terminal regular primary draw")?;
                ensure!(
                    write.frame == key,
                    "terminal write belongs to another regular frame"
                );

                frame.mode = Some(0xc0);
                // Stock 0x01A1D7FD..D861, using both real clock samples.
                let first = unsafe { tick() };
                unsafe { image.add((sv_core::sym!("RetailFrameEndGlobalClockSample") + 0x10000)).cast::<u64>().write_unaligned(first) };
                crate::startup_heartbeat_witness::note_frame_end(image, u64::from(key.epoch()));
                let second = unsafe { tick() };
                let prefix = calculate_worker_interval(scale, start, first, second, old)?;
                unsafe { interval.write_unaligned(prefix.interval) };

                // Stock 0x01A1D87D and D940 use the disabled preset and then
                // the first depth-only preset. Both reference writes request FF.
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
                Ok((key, second, write))
            })?;
            presented_generation = u64::from(key.epoch());
            let timing = unsafe { finish_no_pair_timing(image, key, second, tick)? };
            let (receipt, releases, tail) = unsafe { finish_written_primary(image, timing, write)? };
            receipt.trace();
            presented_tail = Some((tail, releases));
            Ok(())
    }) {
        FinishDisposition::Presented => {
            // r436: the frame this thread began is submitted; its admission marker ends here.
            crate::startup_frame_admission::finished();
            // Accepted queue work and the title successor cannot be rolled back.
            let (tail, releases) = presented_tail.expect("committed regular present tail");
            // Stock flip: FinishRetailRegularFrameOnPublishedTimingOwner (01A1E599)
            // reaches sceAgcDcbSetFlip at 0852213B. One svtrace flip per title flip.
            sv_core::svtrace::emit("native.present", |e| {
                e.site(sv_core::sym!("FinishRetailRegularFrameOnPublishedTimingOwner") as u64)
                    .owner("regular.finish_and_present")
                    .generation(presented_generation)
                    .u("flip", sv_core::svtrace::flips() + 1);
            });
            sv_core::svtrace::on_flip();
            crate::startup_guard_log::effect_bridge("regular post-present CPU tail", || unsafe {
                tail.complete(image, releases)
            })
        }
        FinishDisposition::Refused => false,
        FinishDisposition::AbortUnsubmitted => {
            crate::startup_frame_admission::finished();
            abort_unsubmitted_frame_end();
            false
        }
    }
}

/// Commit the shared scalar suffix for the no-pair regular frame-end branch.
///
/// # Safety
/// The caller has preserved the worker timing prefix and pending state through
/// ELF 0x01A1DA03 and supplies its genuine second worker tick and clock. The
/// image and admission must belong to this invocation on the renderer thread.
unsafe fn finish_no_pair_timing(
    image: *mut u8,
    frame_key: FrameGeneration,
    worker_second_tick: u64,
    tick: SampleTitleTick,
) -> Result<RegularTimingDone> {
    ensure!(
        unsafe { output_frame_admitted(image) },
        "no regular frame admission"
    );
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    ensure!(
        qword(((sv_core::sym!("RendererInitialFrameSetupObject") + 0x10000) as _)) == 0,
        "regular frame has legacy GPU timing"
    );
    let scale = TickScale::from_bits(word(((sv_core::sym!("RetailFrameEndCalibratedTscScale") + 0x10000) as _)))?;
    let smoothers = [0x0e40_1f64, 0x0e40_1f68, 0x0e40_1f6c];
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing regular renderer owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_ref()
            .context("missing regular frame")?;
        ensure!(
            frame.owner == owner
                && qword(((sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) as _)) == frame.timing_owner.get() as u64
                && frame
                    .commands
                    .active()
                    .is_some_and(|active| active.key() == frame_key),
            "regular timing owner changed"
        );
        let timer = context
            .timer
            .as_mut()
            .context("missing regular frame timer")?;
        ensure!(
            timer.pair.is_none(),
            "regular frame has a native GPU timing pair"
        );
        let pending = timer.no_pair.begin_end(
            scale,
            worker_second_tick,
            unsafe { tick() },
            smoothers.map(|rva| f32::from_bits(word(rva))),
        )?;
        let early = pending.early_writes();
        unsafe {
            image
                .add(((sv_core::sym!("RetailFrameEndGlobalClockSample") + 0x10000) as _))
                .cast::<u64>()
                .write_unaligned(early.stamp)
        };
        timer.gpu_intervals = early.gpu_intervals;
        let late = pending.finish(unsafe { tick() })?;
        let writes = late.writes();
        late.commit();
        for (rva, value) in smoothers.into_iter().zip(writes.phase_smoothers) {
            unsafe { image.add(rva).cast::<f32>().write_unaligned(value) };
        }
        Ok(RegularTimingDone(frame_key))
    })
}

/// Finish the verified single-output steady-pacing arm with an actual write
/// to the active primary lease. Returns before the caller's stock release.
///
/// # Safety
/// The terminal producer recorded the declared direct write or sampled draw
/// on this command buffer, including its access transitions, and closed its
/// graphics scope. The preliminary primary clear is insufficient. The caller
/// preserves the frame-end prefix, shared timing, deferred work and remaining
/// CPU tail, and calls only at the verified flip producer on the owner thread.
/// If a validation fails before submit, abort the recording before any reuse.
unsafe fn finish_written_primary(
    image: *mut u8,
    timing: RegularTimingDone,
    write: RegularPrimaryWrite,
) -> Result<(RegularPresentReceipt, DeferredReleases, RegularPresentTail)> {
    ensure!(
        unsafe { output_frame_admitted(image) },
        "no regular frame admission"
    );
    ensure!(
        timing.0 == write.frame,
        "regular timing belongs to another frame"
    );
    let byte = |rva| unsafe { image.add(rva).read() };
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    // Secondary output (0E7BBAAC), the stock recording-ready byte (0E7BB960,
    // set only by the replaced stock begin 01989506) and stock pacing
    // instrumentation (0E3BEB40, set only by the replaced device init
    // 0851C3A6) stay off under the native owner.
    ensure!(
        byte(((sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) as _)) == 0 && byte(((sv_core::sym!("RendererFrameRecordingReadyByte") + 0x10000) as _)) == 0 && byte(((sv_core::sym!("RendererFrameInstrumentationEnable") + 0x10000) as _)) == 0,
        "unported secondary flip or stock frame instrumentation"
    );
    // Stock drains (0113D5B5/0113E135/064DAAD3/0852FA75) push only -1 into
    // the two-entry submit-stamp ring; a real stamp needs stock completion.
    ensure!(
        unsafe { stamp_ring_is_native(image) },
        "stock submit stamp outstanding: retired {}, pushed {}",
        word(((sv_core::sym!("FrameRetireStampReaderSequence") + 0x10000) as _)),
        word(((sv_core::sym!("RetailSubmitStampPushed") + 0x10000) as _))
    );
    // Stock ELF 0x0852221C..2254: steady arm skips the rate setter.
    let pacing = unsafe { RegularPacing::read(image)? };
    let pacing_witness = (matches!(pacing, RegularPacing::Arm(_))
        && crate::startup_witness_trace::enabled()).then(|| {
        (byte(((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000) as _)), word(((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000) as _)), word(((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000) as _)), byte(((sv_core::sym!("PrimAgcdirectArmStockOrderAndSteadyNoopImageOperand2") + 0x10000) as _)))
    });
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing regular renderer owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_mut()
            .context("missing regular frame")?;
        let (output, primary) = frame
            .primary
            .as_ref()
            .context("missing regular primary lease")?;
        let pass = frame
            .regular_pass
            .as_ref()
            .context("missing regular attachment record")?;
        let active = frame.commands.active().context("regular finish does not match the recorded primary lease")?;
        let key = write.frame;
        let tail = RegularPresentTail::new(&write, primary.lease);
        let (image_index, backing) = FinishTarget {
            frame: frame.recording_snapshot(owner, active.key()),
            timing_owner: frame.timing_owner.get(),
            output_count: frame.output_count,
            primary, pass,
            is_bound_output: context.primary_output.as_ref().is_some_and(|known| Arc::ptr_eq(known, output)),
            has_output_backing: frame.regular_output_backing.is_some(),
        }.validate(write, qword(((sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) as _)), (word(((sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000) as _)), word(((sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000) as _))),
            [word(((sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000) as _)), word(((sv_core::sym!("RendererConfiguredTargetCount") + 0x10000) as _))])?;
        frame.regular_output_backing = backing;
        let capture = frame.frame_capture.take();
        let output_generation = frame.submit_selected_primary(image, true);
        if let Some(capture) = capture
            && let Some((_, receipt)) = frame.submission.as_ref()
            && receipt.submitted().key() == key
            && matches!(receipt.present(), Ok(PresentResult::Presented | PresentResult::Suboptimal))
        {
            capture.finish(receipt.submitted());
        }
        let output_generation = output_generation?;
        let (_, receipt) = frame
            .submission
            .as_ref()
            .context("missing regular presentation receipt")?;
        let receipt = RegularPresentReceipt::read(receipt, output_generation, image_index)?;
        unsafe {
            pacing.after_present(image, |rate, us, hz| {
                let (output, _) = frame.submission.as_ref().context("missing primary receipt")?;
                let result = output
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .set_flip_rate(output_generation, rate, us, hz);
                if let Some((request, committed_rate, committed_hz, mode)) = pacing_witness {
                    let host = result.as_ref().map_or_else(|error| format!("{error:#}"), |_| "ok".into());
                    crate::startup_witness_trace::emit("c1", (sv_core::sym!("call_sceVideoOutSetFlipRate_852232e") as _), "regular_flip_rate", format_args!(
                        "epoch={} output={output_generation} request={request:#x} committed_rate={committed_rate} committed_hz={committed_hz} mode={mode} rate={rate} videoout_rate={} period_us={us} logical_hz={hz} host={host}",
                        key.epoch(), rate.saturating_sub(1)));
                }
                result
            })?;
        }
        let releases = unsafe { frame.advance_presented_frame(image)? };
        Ok((receipt, releases, tail))
    })
}
