//! Completion of an actual regular output producer on the admitted frame owner.

use crate::output_receipt::PresentResult;
use crate::frame_primary::{PrimarySubmission, RecordedPrimary};
use crate::startup_frame_commands::{FrameGeneration, SubmittedFrame};
use crate::startup_regular_pass::{RecordedRegularPass, RegularColorSample};
use crate::worker_recording::WorkerRecording;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use sv_core::startup_guard_log::effect_bridge;

pub enum RegularPrimarySource {
    Direct,
    Sampled {
        sample: RegularColorSample,
        // The frame already retains the selected color and depth. Keep the
        // additional native pass resources through its actual queue fence.
        backing: Arc<dyn Send + Sync>,
    },
}

#[must_use = "retain the terminal draw backing until finish or abort"]
pub struct RegularPrimaryWrite {
    pub frame: FrameGeneration,
    pub destination: vk::Image,
    pub source: RegularPrimarySource,
}

#[must_use]
pub enum FinishDisposition {
    Presented,
    Refused,
    AbortUnsubmitted,
}

/// The arena drives stock phases and marks when this hook owns the recording.
/// No frame lock is acquired around the phase driver. An abort disposition is
/// not evidence that any queue work completed.
pub fn finish_regular_frame(run: impl FnOnce(&mut FinishProgress) -> Result<()>) -> FinishDisposition {
    let mut progress = FinishProgress { owns_recording: false };
    if effect_bridge("regular frame end", AssertUnwindSafe(|| run(&mut progress))) {
        FinishDisposition::Presented
    } else if progress.owns_recording {
        FinishDisposition::AbortUnsubmitted
    } else {
        FinishDisposition::Refused
    }
}

pub struct FinishProgress { owns_recording: bool }

impl FinishProgress {
    pub fn admit_recording(&mut self, frame: WorkerRecording, bound_timing_owner: usize,
                           timing_owner: usize, observed: (u32, u32)) -> Result<()> {
        ensure!(frame.is_selected() && bound_timing_owner == timing_owner
            && observed == (frame.key.epoch(), frame.output_slot)
            && matches!(frame.mode, Some(0xbb | 0xc0)),
            "regular frame-end recording or logical output changed");
        self.owns_recording = true;
        Ok(())
    }
}

/// Frame-owned portion of the terminal write check. The arena checks the
/// current bound output owner and retains the returned backing until its fence.
pub struct FinishTarget<'a> {
    pub frame: WorkerRecording,
    pub timing_owner: usize,
    pub output_count: u32,
    pub primary: &'a RecordedPrimary,
    pub pass: &'a RecordedRegularPass,
    pub is_bound_output: bool,
    pub has_output_backing: bool,
}

impl FinishTarget<'_> {
    pub fn validate(self, write: RegularPrimaryWrite, observed_owner: u64,
        observed_slot: (u32, u32), observed_counts: [u32; 2]) -> Result<(u32, Option<Arc<dyn Send + Sync>>)> {
        let Self { frame, timing_owner, output_count, primary, pass, is_bound_output, has_output_backing } = self;
        ensure!(frame.is_selected() && timing_owner as u64 == observed_owner
            && frame.key == write.frame && observed_slot == (write.frame.epoch(), frame.output_slot)
            && observed_counts == [output_count; 2]
            && pass.frame == write.frame
            && primary.lease.frame() == write.frame
            && primary.lease.title_slot() == frame.output_slot
            && primary.image == write.destination
            && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
            && primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE
            && is_bound_output && !has_output_backing,
            "regular finish does not match the recorded primary lease");
        let backing = match write.source {
            RegularPrimarySource::Direct => {
                ensure!(
                    pass.color_is_primary && pass.color.is_none(),
                    "offscreen output requires a recorded primary draw"
                );
                None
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
                Some(backing)
            }
        };
        Ok((primary.lease.image_index(), backing))
    }
}

#[derive(Debug)]
pub struct RegularPresentReceipt {
    submitted: SubmittedFrame,
    present: PresentResult,
    output_generation: u64,
    image_index: u32,
}

impl RegularPresentReceipt {
    pub fn read(submission: &PrimarySubmission, output_generation: u64, image_index: u32) -> Result<Self> {
        Ok(Self {
            submitted: submission.submitted(),
            present: submission.present().ok().context("missing regular present result")?,
            output_generation,
            image_index,
        })
    }

    pub fn trace(&self) {
        if sv_core::startup_guard_log::trace_renderer_frame(self.submitted.key().epoch()) {
            eprintln!(
                "SkylineVice regular frame {:?} presented image {} in output generation {}: {:?}",
                self.submitted.key(), self.image_index, self.output_generation, self.present,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_finish_only_requests_abort_after_owning_recording() {
        assert!(matches!(finish_regular_frame(|_| Err(anyhow::anyhow!("not admitted"))),
            FinishDisposition::Refused));
        assert!(matches!(finish_regular_frame(|progress| {
            progress.owns_recording = true;
            Err(anyhow::anyhow!("terminal write missing"))
        }), FinishDisposition::AbortUnsubmitted));
        assert!(matches!(finish_regular_frame(|progress| {
            progress.owns_recording = true;
            Ok(())
        }), FinishDisposition::Presented));
    }
}
