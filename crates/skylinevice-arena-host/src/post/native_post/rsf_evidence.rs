//! Diagnostic join of recorded attachment usage to PO-13. An image match
//! does not imply matching subresources, raster coverage, submission, command
//! order across queues, or completion. Never use these observations for binding.
use ash::vk;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use sv_frame::FrameGeneration;

pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var_os("SKYLINEVICE_DIAG_RSF_INPUTS").as_deref()
            == Some(std::ffi::OsStr::new("1"))
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Draw {
    pub label: &'static str,
    /// Retain the model attachment even when a later water pass uses the same image.
    pub model: Option<(vk::CommandBuffer, vk::ImageView)>,
    pub command: vk::CommandBuffer,
    pub view: vk::ImageView,
    pub scissor: vk::Rect2D,
}

#[derive(Default)]
struct Recent(VecDeque<(FrameGeneration, vk::Image, Draw)>);

impl Recent {
    fn record(&mut self, frame: FrameGeneration, image: vk::Image, mut draw: Draw) {
        if let Some(i) = self
            .0
            .iter()
            .position(|(f, h, _)| (*f, *h) == (frame, image))
        {
            let previous = self.0.remove(i);
            if draw.model.is_none() {
                draw.model = previous.and_then(|(_, _, last)| last.model);
            }
        }
        // Keep only the most recent observation per frame and image, never a lease.
        if self.0.len() >= 256 {
            self.0.pop_front();
        }
        self.0.push_back((frame, image, draw));
    }

    fn lookup(&self, frame: FrameGeneration, image: vk::Image) -> Option<Draw> {
        self.0
            .iter()
            .rev()
            .find(|(f, h, _)| (*f, *h) == (frame, image))
            .map(|r| r.2)
    }
}

static RECENT: Mutex<Recent> = Mutex::new(Recent(VecDeque::new()));

pub(crate) const MODEL: &str = "model mesh color";

pub(crate) fn attachment(
    frame: Option<FrameGeneration>,
    command: vk::CommandBuffer,
    image: vk::Image,
    view: vk::ImageView,
    scissor: vk::Rect2D,
    label: &'static str,
) {
    if !enabled() {
        return;
    }
    if let Some(frame) = frame
        && let Ok(mut recent) = RECENT.lock()
    {
        recent.record(
            frame,
            image,
            Draw {
                label,
                model: (label == MODEL).then_some((command, view)),
                command,
                view,
                scissor,
            },
        );
    }
}

pub(super) fn matching(
    frame: FrameGeneration,
    images: [Option<vk::Image>; 3],
) -> [Option<Draw>; 3] {
    let Ok(recent) = RECENT.lock() else {
        return [None; 3];
    };
    images.map(|image| recent.lookup(frame, image?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn exact_frame_image_and_latest_record_only() {
        let mut recent = Recent::default();
        let f = FrameGeneration::synthetic(1, 4);
        let image = vk::Image::from_raw(1);
        let draw = Draw {
            label: "first",
            model: None,
            command: vk::CommandBuffer::from_raw(2),
            view: vk::ImageView::from_raw(3),
            scissor: vk::Rect2D::default(),
        };
        let model = Some((draw.command, draw.view));
        recent.record(f, image, Draw { model, ..draw });
        recent.record(
            f,
            image,
            Draw {
                label: "second",
                ..draw
            },
        );
        assert_eq!(recent.lookup(f, image).unwrap().label, "second");
        assert_eq!(recent.lookup(f, image).unwrap().model, model);
        assert!(
            recent
                .lookup(FrameGeneration::synthetic(2, 4), image)
                .is_none()
        );
        assert!(
            recent
                .lookup(FrameGeneration::synthetic(1, 5), image)
                .is_none()
        );
        assert!(recent.lookup(f, vk::Image::from_raw(2)).is_none());
        for i in 2..=257 {
            recent.record(f, vk::Image::from_raw(i), draw);
        }
        assert_eq!(recent.0.len(), 256);
        assert!(recent.lookup(f, image).is_none());
    }
}
