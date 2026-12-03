//! Completion of an actual regular output producer on the admitted frame owner.

use crate::startup_frame_commands::FrameGeneration;
use crate::startup_frame_end_timing::TickScale;
use crate::startup_frame_end_timing::calculate_worker_interval;
use crate::startup_guard_log::effect_bridge;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_title_memory::SampleTitleTick;
use crate::startup_title_memory::regular_frame_admitted;
use super::abort_unsubmitted_frame_end;
use crate::renderer_memory::startup_regular_pass::RegularColorSample;
use crate::startup_frame_commands::SubmittedFrame;
use crate::startup_frame_output::PresentResult;
use crate::startup_frame_pacing::RegularPacing;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;

pub(crate) enum RegularPrimarySource {
    Direct,
    Sampled {
        sample: RegularColorSample,
        // The frame already retains the selected color and depth. Keep the
        // additional native pass resources through its actual queue fence.
        backing: Arc<dyn Send + Sync>,
    },
}

#[must_use = "retain the terminal draw backing until finish or abort"]
pub(crate) struct RegularPrimaryWrite {
    pub frame: FrameGeneration,
    pub destination: vk::Image,
    pub source: RegularPrimarySource,
}

pub(crate) struct RegularTimingDone(FrameGeneration);

#[derive(Debug)]
pub(crate) struct RegularPresentReceipt {
    pub submitted: SubmittedFrame,
    pub present: PresentResult,
    pub output_generation: u64,
    pub image_index: u32,
}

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
    let mut owns_recording = false;
    let finished = effect_bridge(
        "regular frame end",
        AssertUnwindSafe(|| {
            ensure!(
                unsafe { regular_frame_admitted(image) },
                "no regular frame admission"
            );
            let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
            let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
            ensure!(
                timing_owner != 0 && qword(0x0e6c_70a8) == timing_owner,
                "regular finish timing owner changed"
            );
            ensure!(
                qword(0x0a3f_9cc0) == 0
                    && qword(0x0e40_1f50) == 0
                    && word(0x0e3c_5298) == u32::MAX
                    && qword(0x0e3c_52a0) == 0
                    && (0x0e7c_bbbc..0x0e7c_bbc8)
                        .step_by(4)
                        .all(|rva| word(rva) == 0)
                    && (0x0e7c_bbc8..0x0e7c_bc08)
                        .step_by(8)
                        .all(|rva| qword(rva) == 0),
                "unported regular frame-end callback or GPU timing records"
            );
            let scale = TickScale::from_bits(word(0x0e76_8098))?;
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
                ensure!(
                    frame.owner == owner
                        && frame.timing_owner.get() == timing_owner
                        && frame.next_frame == Some((key.epoch(), frame.output_slot))
                        && word(0x0e7c_b964) == key.epoch()
                        && word(0x0e7c_b968) == frame.output_slot
                        && matches!(frame.mode, Some(0xbb | 0xc0)),
                    "regular frame-end recording or logical output changed"
                );
                owns_recording = true;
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
                unsafe { image.add(0x0e0f_75d0).cast::<u64>().write_unaligned(first) };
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
            let timing = unsafe { finish_no_pair_timing(image, key, second, tick)? };
            let receipt = unsafe { finish_written_primary(image, timing, write)? };
            if super::trace_renderer_frame(key.epoch()) {
                eprintln!(
                    "SkylineVice regular frame {:?} presented image {} in output generation {}: {:?}",
                    receipt.submitted.key(),
                    receipt.image_index,
                    receipt.output_generation,
                    receipt.present
                );
            }
            Ok(())
        }),
    );
    if !finished && owns_recording {
        abort_unsubmitted_frame_end();
    }
    finished
}

/// Commit the shared scalar suffix for the no-pair regular frame-end branch.
///
/// # Safety
/// The caller has preserved the worker timing prefix and pending state through
/// ELF 0x01A1DA03 and supplies its genuine second worker tick and clock. The
/// image and admission must belong to this invocation on the renderer thread.
pub(crate) unsafe fn finish_no_pair_timing(
    image: *mut u8,
    frame_key: FrameGeneration,
    worker_second_tick: u64,
    tick: SampleTitleTick,
) -> Result<RegularTimingDone> {
    ensure!(
        unsafe { regular_frame_admitted(image) },
        "no regular frame admission"
    );
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    ensure!(
        qword(0x0e40_1f50) == 0,
        "regular frame has legacy GPU timing"
    );
    let scale = TickScale::from_bits(word(0x0e76_8098))?;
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
                && qword(0x0e6c_70a8) == frame.timing_owner.get() as u64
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
                .add(0x0e0f_75d0)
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
pub(crate) unsafe fn finish_written_primary(
    image: *mut u8,
    timing: RegularTimingDone,
    write: RegularPrimaryWrite,
) -> Result<RegularPresentReceipt> {
    ensure!(
        unsafe { regular_frame_admitted(image) },
        "no regular frame admission"
    );
    ensure!(
        timing.0 == write.frame,
        "regular timing belongs to another frame"
    );
    let byte = |rva| unsafe { image.add(rva).read() };
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    ensure!(
        byte(0x0e7c_baac) == 0
            && byte(0x0e7c_b960) == 0
            && byte(0x0e3c_eb40) == 0
            && word(0x0e3c_5328) == 0
            && word(0x0e3c_532c) == 0
            && word(0x0e3c_5360) == 0
            && word(0x0e3c_d3d8) == 0
            && word(0x0e3c_d3dc) == 0,
        "unported regular flip, instrumentation or deferred work"
    );
    // Stock ELF 0x0852221C..2254: steady arm skips the rate setter; request
    // 2/FF with a changed committed rate arms the native 30 Hz change.
    let pacing = unsafe { RegularPacing::read(image)? };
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
        ensure!(
            frame.owner == owner
                && qword(0x0e6c_70a8) == frame.timing_owner.get() as u64
                && frame
                    .commands
                    .active()
                    .is_some_and(|active| active.key() == write.frame)
                && frame.next_frame == Some((write.frame.epoch(), frame.output_slot))
                && word(0x0e7c_b964) == write.frame.epoch()
                && word(0x0e7c_b968) == frame.output_slot
                && word(0x0e7c_b96c) == frame.output_count
                && word(0x0e7c_bac4) == frame.output_count
                && pass.frame == write.frame
                && primary.lease.frame() == write.frame
                && primary.lease.title_slot() == frame.output_slot
                && primary.image == write.destination
                && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                && primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE
                && context
                    .primary_output
                    .as_ref()
                    .is_some_and(|known| Arc::ptr_eq(known, output))
                && frame.regular_output_backing.is_none(),
            "regular finish does not match the recorded primary lease"
        );
        let image_index = primary.lease.image_index();
        match write.source {
            RegularPrimarySource::Direct => {
                ensure!(
                    pass.color_is_primary && pass.color.is_none(),
                    "offscreen output requires a recorded primary draw"
                );
            }
            RegularPrimarySource::Sampled { sample, backing } => {
                let (source, state) = pass
                    .color
                    .as_ref()
                    .context("missing sampled regular color")?;
                let binding = source.sampled_color_binding()?;
                ensure!(
                    !pass.color_is_primary
                        && sample.frame() == write.frame
                        && sample.image != primary.image
                        && sample.image == *binding.image
                        && sample.view == *binding.view
                        && sample.extent == binding.extent
                        && sample.title_view == std::ptr::from_ref(binding.view).addr()
                        && sample.access.layout == state.layout
                        && sample.access.stage == state.stage
                        && sample.access.access == state.access
                        && state.layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                        && state.stage == vk::PipelineStageFlags2::FRAGMENT_SHADER
                        && state.access == vk::AccessFlags2::SHADER_SAMPLED_READ,
                    "terminal pass did not sample the selected regular color"
                );
                frame.regular_output_backing = Some(backing);
            }
        }
        let capture = frame.frame_capture.take();
        let output_generation = frame.submit_selected_primary(image);
        if let Some(capture) = capture
            && frame.submission.as_ref().is_some_and(|(_, receipt)| {
                receipt.submitted.key() == write.frame
                    && matches!(
                        receipt.present,
                        Ok(PresentResult::Presented | PresentResult::Suboptimal)
                    )
            })
        {
            capture.finish(write.frame.epoch());
        }
        let output_generation = output_generation?;
        let (_, receipt) = frame
            .submission
            .as_ref()
            .context("missing regular presentation receipt")?;
        let receipt = RegularPresentReceipt {
            submitted: receipt.submitted,
            present: receipt
                .present
                .as_ref()
                .ok()
                .copied()
                .context("missing regular present result")?,
            output_generation,
            image_index,
        };
        unsafe {
            pacing.after_present(image, |rate, us, hz| {
                let (output, _) = frame.submission.as_ref().context("missing primary receipt")?;
                output
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .set_flip_rate(output_generation, rate, us, hz)
            })?;
        }
        unsafe { frame.advance_presented_frame(image)? };
        Ok(receipt)
    })
}
