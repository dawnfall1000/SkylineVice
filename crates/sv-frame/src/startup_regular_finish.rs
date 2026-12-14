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
                        && sample.title_view == binding.title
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

/// The world frame of the scheduler job chain (S-ingame-frame-end sections 2-3): begun by job
/// 62's `RunInitialFrameSetup` call `06F684EA` (non-admitted begin, which also acquires and
/// clears the primary lease of `(output generation, title_slot)`) and ended by the third copy of
/// the frame-end tail in job 64 (`06F70AF5` range 192, `06F70B41` finish and present).
///
/// Every native pass that writes the selected output target (PO-28 chain output, the ordered-UI
/// composite `02F5F0C0`, a Scaleform draw onto that target) hands its write here with
/// [`WorldFrame::record_terminal_write`]; the last call is the terminal write that is presented.
#[must_use = "the world frame keeps the terminal write backing until finish or abort"]
pub struct WorldFrame {
    pub frame: FrameGeneration,
    pub title_slot: u32,
    terminal: Option<RegularPrimaryWrite>,
}

impl WorldFrame {
    pub fn new(frame: FrameGeneration, title_slot: u32) -> Self {
        Self { frame, title_slot, terminal: None }
    }

    /// A native write to the selected output target of this world frame. The latest write is the
    /// terminal one (the last native write to the target); the replaced one is returned so its
    /// caller keeps any sampled backing alive until the frame's fence.
    pub fn record_terminal_write(&mut self, write: RegularPrimaryWrite) -> Result<Option<RegularPrimaryWrite>> {
        ensure!(
            write.frame == self.frame,
            "output target write of {:?} belongs to another world frame ({:?})",
            write.frame,
            self.frame
        );
        Ok(self.terminal.replace(write))
    }

    pub fn has_terminal_write(&self) -> bool {
        self.terminal.is_some()
    }

    pub fn take_terminal_write(&mut self) -> Option<RegularPrimaryWrite> {
        self.terminal.take()
    }
}

/// What the world-frame finish presents (S 3.2 item 7: always the primary lease image).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorldPresentRoute {
    /// The terminal write drew the primary directly.
    Direct,
    /// The terminal pass sampled an offscreen colour into the primary.
    Sampled,
    /// No native pass wrote the lease this frame: the presented image is the primary clear
    /// recorded at the job-62 begin. A named omission, never reported as a written frame.
    ClearedOnly,
}

/// World-frame counterpart of [`FinishTarget`]: the same lease checks, without the regular
/// attachment record (a world frame has no `0113CB41` pass; its selected output target is the
/// primary lease acquired at the job-62 begin).
pub struct WorldFinishTarget<'a> {
    pub frame: WorkerRecording,
    pub world_frame: FrameGeneration,
    pub world_slot: u32,
    pub timing_owner: usize,
    pub output_count: u32,
    pub primary: &'a RecordedPrimary,
    pub is_bound_output: bool,
    pub has_output_backing: bool,
}

impl WorldFinishTarget<'_> {
    pub fn validate(self, terminal: Option<RegularPrimaryWrite>, observed_owner: u64,
        observed_slot: (u32, u32), observed_counts: [u32; 2])
        -> Result<(u32, Option<Arc<dyn Send + Sync>>, WorldPresentRoute)> {
        let Self { frame, world_frame, world_slot, timing_owner, output_count, primary,
            is_bound_output, has_output_backing } = self;
        ensure!(frame.is_selected() && timing_owner as u64 == observed_owner
            && frame.key == world_frame && frame.output_slot == world_slot
            && observed_slot == (world_frame.epoch(), frame.output_slot)
            && observed_counts == [output_count; 2]
            && primary.frame == world_frame
            && primary.lease.frame() == world_frame
            && primary.lease.title_slot() == frame.output_slot,
            "world finish does not match the primary lease of the job-62 begin");
        let (backing, route) = lease_terminal(primary, world_frame, terminal)?;
        ensure!(is_bound_output && !has_output_backing,
            "world finish primary output owner changed or a terminal backing is still retained");
        Ok((primary.lease.image_index(), backing, route))
    }
}

/// The lease-state part of the world finish (GPU-free; unit tested).
fn lease_terminal(primary_state: &RecordedPrimary, frame: FrameGeneration, terminal: Option<RegularPrimaryWrite>)
    -> Result<(Option<Arc<dyn Send + Sync>>, WorldPresentRoute)> {
    terminal_route(primary_state.image, primary_state.layout, primary_state.access, frame, terminal)
}

fn terminal_route(primary: vk::Image, layout: vk::ImageLayout, access: vk::AccessFlags2,
    frame: FrameGeneration, terminal: Option<RegularPrimaryWrite>)
    -> Result<(Option<Arc<dyn Send + Sync>>, WorldPresentRoute)> {
    ensure!(layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
        && access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        "world primary lease is not in its written colour attachment state ({layout:?}, {access:?})");
    let Some(write) = terminal else {
        return Ok((None, WorldPresentRoute::ClearedOnly));
    };
    ensure!(write.frame == frame && write.destination == primary,
        "terminal write {:?} -> {:?} is not the world frame's primary lease {primary:?}",
        write.frame, write.destination);
    Ok(match write.source {
        RegularPrimarySource::Direct => (None, WorldPresentRoute::Direct),
        RegularPrimarySource::Sampled { sample, backing } => {
            ensure!(sample.frame() == frame
                    && sample.image != primary
                    && sample.access.layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                    && sample.access.stage == vk::PipelineStageFlags2::FRAGMENT_SHADER
                    && sample.access.access == vk::AccessFlags2::SHADER_SAMPLED_READ,
                "terminal world pass did not sample an offscreen colour of this frame");
            (Some(backing), WorldPresentRoute::Sampled)
        }
    })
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

    fn image(raw: u64) -> vk::Image {
        <vk::Image as vk::Handle>::from_raw(raw)
    }

    fn direct(frame: FrameGeneration, destination: vk::Image) -> RegularPrimaryWrite {
        RegularPrimaryWrite { frame, destination, source: RegularPrimarySource::Direct }
    }

    #[test]
    fn world_frame_keeps_the_last_output_write_of_its_own_frame() {
        let frame = FrameGeneration::synthetic(7, 3);
        let other = FrameGeneration::synthetic(7, 4);
        let mut world = WorldFrame::new(frame, 1);
        assert!(!world.has_terminal_write());
        assert!(world.record_terminal_write(direct(other, image(9))).is_err(), "foreign frame write");
        assert!(!world.has_terminal_write());
        assert!(world.record_terminal_write(direct(frame, image(9))).unwrap().is_none());
        let replaced = world.record_terminal_write(direct(frame, image(10))).unwrap();
        assert_eq!(replaced.map(|write| write.destination), Some(image(9)), "earlier write is handed back");
        assert_eq!(world.take_terminal_write().map(|write| write.destination), Some(image(10)));
        assert!(world.take_terminal_write().is_none());
    }

    #[test]
    fn world_terminal_route_presents_only_the_primary_lease() {
        let frame = FrameGeneration::synthetic(7, 3);
        let primary = image(5);
        let written = (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::AccessFlags2::COLOR_ATTACHMENT_WRITE);
        let route = |terminal| terminal_route(primary, written.0, written.1, frame, terminal)
            .map(|(backing, route)| (backing.is_some(), route));
        // No pass wrote the lease: the job-62 clear is presented as a named omission.
        assert_eq!(route(None).unwrap(), (false, WorldPresentRoute::ClearedOnly));
        assert_eq!(route(Some(direct(frame, primary))).unwrap(), (false, WorldPresentRoute::Direct));
        // A write to another image (the scene colour) is never presented directly.
        assert!(route(Some(direct(frame, image(6)))).is_err());
        assert!(route(Some(direct(FrameGeneration::synthetic(7, 4), primary))).is_err());
        // The lease must be in its written colour-attachment state (the begin's clear sets it).
        assert!(terminal_route(primary, written.0, vk::AccessFlags2::NONE, frame, None).is_err());
        assert!(terminal_route(primary, vk::ImageLayout::UNDEFINED, written.1, frame, None).is_err());
    }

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
