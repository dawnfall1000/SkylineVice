//! Operation-local snapshot of the arena's admitted recording; no worker TLS or backing ownership.
use crate::{FrameGeneration, renderer_context::WorkerContextKey};

#[derive(Clone, Copy)]
pub struct WorkerRecording {
    pub bound_owner: WorkerContextKey,
    pub frame_owner: WorkerContextKey,
    pub key: FrameGeneration,
    pub output_slot: u32,
    pub next_frame: Option<(u32, u32)>,
    pub mode: Option<u32>,
    pub has_constants: bool,
    pub has_roots: bool,
    pub has_primary: bool,
    pub has_regular_pass: bool,
}

impl WorkerRecording {
    pub(crate) fn is_selected(self) -> bool {
        self.frame_owner == self.bound_owner && self.next_frame == Some((self.key.epoch(), self.output_slot))
    }
}
