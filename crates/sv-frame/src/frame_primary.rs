//! Frame records exchanged with the arena's renderer output composition.
use anyhow::Result;
use ash::vk;
use sv_core::startup_title_memory::TitleLockOperation;

use crate::startup_frame_commands::{FrameGeneration, SubmittedFrame};
use crate::output_receipt::{AcquiredOutput, PresentResult};

pub struct RecordedPrimary {
    pub frame: FrameGeneration,
    pub lease: AcquiredOutput,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub range: vk::ImageSubresourceRange,
    pub layout: vk::ImageLayout,
    pub access: vk::AccessFlags2,
    pub first_access_stage: vk::PipelineStageFlags2,
}

pub struct StartupCallbackDraw<'a, Pipeline, Vertices, Transforms, const BYTES: usize> {
    pub packed_rgba: u32,
    pub pipeline: &'a Pipeline,
    pub vertices: Vertices,
    pub vertex_bytes: &'a [u8; BYTES],
    pub transforms: &'a Transforms,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
}

pub struct PrimarySubmission {
    submitted: SubmittedFrame,
    present: Result<PresentResult>,
}

impl PrimarySubmission {
    /// A frame fence receipt comes only from the successful queue submit.
    /// Presentation status is independent of that fence's completion.
    pub fn new(submitted: SubmittedFrame, present: Result<PresentResult>) -> Self {
        Self { submitted, present }
    }

    pub fn submitted(&self) -> SubmittedFrame { self.submitted }

    pub fn present(&self) -> Result<PresentResult, &anyhow::Error> {
        self.present.as_ref().copied()
    }
}

/// Resolve the pinned retail frame lock, unlock and lock storage.
///
/// # Safety
/// `image` must be the base of the pinned, live retail PE mapping.
pub unsafe fn frame_ring_lock(image: *mut u8) -> (TitleLockOperation, TitleLockOperation, *mut u8) {
    // The pinned PE has the original recursive lock and unlock at these RVAs.
    unsafe {
        (
            std::mem::transmute::<*mut u8, TitleLockOperation>(image.add(0x11050)),
            std::mem::transmute::<*mut u8, TitleLockOperation>(image.add(0x11000)),
            image.add(0x0e3c_5380),
        )
    }
}
