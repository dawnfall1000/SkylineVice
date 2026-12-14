//! Ordinary regular terminal write → accepted primary present → stock CPU tail.
//!
//! ELF 0852235D calls 02DE7C10 (advance and previous deferred-object
//! callbacks) before 0852239A promotes pending render configurations. A
//! destructor called by the former can intern into the latter's pending cache.
//! Keep both calls outside the worker-context borrow.

use super::frame_end_deferred::{DeferredReleases, promote_render_configurations};
use super::{RegularPrimarySource, RegularPrimaryWrite};
use crate::startup_frame_output::AcquiredOutput;
use anyhow::{Context, Result};
use ash::vk::Handle;

/// Snapshot the exact terminal source and WSI lease before the write and lease
/// are consumed. This is diagnostic only; the frame owner still validates
/// both, reads the actual submit/present receipt and commits the successor.
#[must_use]
pub(super) struct RegularPresentTail {
    lease: AcquiredOutput,
    primary_image: u64,
    sampled_title_view: Option<usize>,
    /// World frame presented its job-62 clear: no pass wrote the lease (U2, S 3.2 item 7).
    cleared: bool,
}

impl RegularPresentTail {
    pub(super) fn new(write: &RegularPrimaryWrite, lease: AcquiredOutput) -> Self {
        let sampled_title_view = match &write.source {
            RegularPrimarySource::Direct => None,
            RegularPrimarySource::Sampled { sample, .. } => Some(sample.title_view),
        };
        Self { lease, primary_image: write.destination.as_raw(), sampled_title_view, cleared: false }
    }

    /// A world frame whose lease no native pass wrote: the presented image is the clear recorded
    /// at the job-62 begin (a named omission, see `startup_world_frame_end.rs`).
    pub(super) fn cleared(lease: AcquiredOutput, primary_image: ash::vk::Image) -> Self {
        Self { lease, primary_image: primary_image.as_raw(), sampled_title_view: None, cleared: true }
    }

    /// Run only after `advance_presented_frame` has committed the successor
    /// from this lease's successful present. Failure now is a CPU-tail error,
    /// not a rollback of the accepted queue work or of the guest successor.
    ///
    /// # Safety
    /// The caller is the serialized regular render callback. `image` is its
    /// mapped PE, `releases` is the pump returned by its successful advance,
    /// and no worker-context or renderer-output borrow is held.
    pub(super) unsafe fn complete(self, image: *mut u8, releases: DeferredReleases) -> Result<()> {
        let released = unsafe { releases.run() }.context("post-present deferred release ring")?;
        let promoted = unsafe { promote_render_configurations(image) }
            .context("post-present render-configuration promotion")?;
        if crate::startup_witness_trace::enabled() {
            let frame = self.lease.frame();
            // PE RVAs of ELF 0E7BB964 (title epoch) and 0E7BB968 (logical slot).
            let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
            let route = if self.cleared { "cleared" } else if self.sampled_title_view.is_some() { "sampled" } else { "direct" };
            crate::startup_witness_trace::emit("u5", sv_core::sym!("FinalizeAndSubmitRetailFrameCommandStream") as u32, "regular_terminal_present", format_args!(
                "frame={frame:?} route={route} sampled_title_view={:#x} primary_image={:#x} title_slot={} output_generation={} image_index={} presented=1 next_epoch={} next_title_slot={} released={released} promoted={promoted}",
                self.sampled_title_view.unwrap_or(0),
                self.primary_image, self.lease.title_slot(), self.lease.generation(), self.lease.image_index(),
                word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000), word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000),
            ));
        }
        Ok(())
    }
}
