//! Overlay on the arena's final color attachment, not a second window or submit.
use crate::startup_frame_commands::{FrameCommands, SubmittedFrame};
use anyhow::{Context, Result};
use ash::vk;
use sv_quality::overlay::{FrameTicket, OutputDesc, Overlay, Target, VulkanContext};

#[derive(Default)]
struct Sequence(u64);

impl Sequence {
    // The previous fence must have retired before an upload slot can be reused.
    fn next(&mut self, retired: bool) -> Result<Option<FrameTicket>> {
        if !retired {
            return Ok(None);
        }
        let completed = self.0;
        self.0 = completed
            .checked_add(1)
            .context("overlay ticket exhausted")?;
        Ok(Some(FrameTicket {
            frame_index: completed,
            completed_value: completed,
            submit_value: self.0,
        }))
    }
}

pub(super) struct MountedOverlay {
    pub(super) overlay: Overlay,
    previous: Option<SubmittedFrame>,
    sequence: Sequence,
    failed: bool,
}

impl MountedOverlay {
    pub(super) unsafe fn new(vk: VulkanContext<'_>, output: OutputDesc) -> Result<Self> {
        let mut overlay = unsafe { Overlay::new(vk, output, None)? };
        overlay.require_open_panel();
        overlay.attach_remap(sv_input_remap::global().clone());
        crate::startup_quality_live::mount_ui(&mut overlay);
        Ok(Self {
            overlay,
            previous: None,
            sequence: Sequence::default(),
            failed: false,
        })
    }

    pub(super) fn input(&mut self) -> Option<&mut Overlay> {
        (!self.failed).then_some(&mut self.overlay)
    }

    /// The caller owns the final attachment and its recording. The overlay's
    /// LOAD pass preserves title pixels and leaves the image in the same layout.
    pub(super) unsafe fn record(
        &mut self,
        commands: &mut FrameCommands,
        cmd: vk::CommandBuffer,
        target: &Target,
    ) -> Result<bool> {
        if self.failed {
            return Ok(false);
        }
        let retired = match self.previous {
            Some(frame) => commands.is_complete(frame)?,
            None => true,
        };
        let Some(ticket) = self.sequence.next(retired)? else {
            return Ok(false);
        };
        self.overlay.frame_begin();
        unsafe {
            self.overlay.record(cmd, target, &ticket)?;
        }
        crate::startup_quality_live::poll_ui(&mut self.overlay);
        Ok(true)
    }

    pub(super) fn submitted(&mut self, frame: SubmittedFrame) {
        self.previous = Some(frame);
    }

    // Failed recording/submit can leave a font upload in an unsubmitted
    // command buffer. The mounted instance must not be used again.
    pub(super) fn fail(&mut self) {
        self.failed = true;
        self.overlay.set_open(false);
    }

    pub(super) unsafe fn destroy(&mut self) {
        self.overlay.set_open(false);
        unsafe { self.overlay.destroy() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_title_frames_do_not_reuse_overlay_storage_before_fence() -> Result<()> {
        let mut sequence = Sequence::default();
        let first = sequence.next(true)?.unwrap();
        assert_eq!((first.completed_value, first.submit_value), (0, 1));
        assert!(sequence.next(false)?.is_none());
        let second = sequence.next(true)?.unwrap();
        assert_eq!((second.completed_value, second.submit_value), (1, 2));
        Ok(())
    }
}
