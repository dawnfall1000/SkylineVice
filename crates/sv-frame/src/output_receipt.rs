//! Frame-visible receipts only; arena owns WSI and validates the live lease.
use crate::FrameGeneration;
use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcquiredOutput {
    owner: u64,
    frame: FrameGeneration,
    generation: u64,
    title_slot: u32,
    image_index: u32,
    suboptimal: bool,
    old_layout: vk::ImageLayout,
}

impl AcquiredOutput {
    /// Constructs the read-only receipt for an arena-owned acquired image.
    /// FrameOutput must still validate its active lease before operating on it.
    pub fn from_acquire(owner: u64, frame: FrameGeneration, generation: u64, title_slot: u32,
                        image_index: u32, suboptimal: bool, old_layout: vk::ImageLayout) -> Self {
        Self { owner, frame, generation, title_slot, image_index, suboptimal, old_layout }
    }

    pub fn frame(self) -> FrameGeneration {
        self.frame
    }

    pub fn generation(self) -> u64 {
        self.generation
    }
    pub fn title_slot(self) -> u32 {
        self.title_slot
    }
    pub fn image_index(self) -> u32 {
        self.image_index
    }
    pub fn suboptimal(self) -> bool {
        self.suboptimal
    }
    pub fn old_layout(self) -> vk::ImageLayout {
        self.old_layout
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentResult {
    Presented,
    Suboptimal,
    OutOfDate,
}
