//! Frame records exchanged with the arena's renderer output composition.
use anyhow::Result;
use ash::vk;

use crate::startup_frame_commands::{FrameGeneration, SubmittedFrame};
use crate::startup_frame_output::{AcquiredOutput, PresentResult};

pub(crate) struct RecordedPrimary {
    pub(crate) frame: FrameGeneration,
    pub lease: AcquiredOutput,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub range: vk::ImageSubresourceRange,
    pub layout: vk::ImageLayout,
    pub access: vk::AccessFlags2,
    pub first_access_stage: vk::PipelineStageFlags2,
}

pub(crate) struct StartupCallbackDraw<'a, Pipeline, Vertices, Transforms, const BYTES: usize> {
    pub packed_rgba: u32,
    pub pipeline: &'a Pipeline,
    pub vertices: Vertices,
    pub vertex_bytes: &'a [u8; BYTES],
    pub transforms: &'a Transforms,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
}

pub(crate) struct PrimarySubmission {
    pub submitted: SubmittedFrame,
    pub present: Result<PresentResult>,
}
