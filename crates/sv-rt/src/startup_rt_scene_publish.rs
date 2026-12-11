//! The scene view the RT scene owner lends to trace consumers of the same frame
//! (docs/engine/vulkan-rt/design.md 4.3 step 3, step b1).
//!
//! The owner registers one [`PublishedScene`] with `startup_rt_trace::set_scene` when it is
//! created. Each frame's RT stage publishes the view of the TLAS it recorded, and clears it when
//! the stage does not record (gated off, failed) or when the recording that holds the TLAS is
//! resolved (submitted or discarded). A view is therefore only present between the RT stage of
//! a frame (command range 41) and the next visit of that stage; consumers bind it in the same
//! recording, whose lease the owner keeps until the recording's receipt.

use crate::native_rt_scene::SceneLease;
use crate::startup_rt_trace::{RtScene, RtSceneView};
use std::sync::Mutex;

#[derive(Default)]
pub struct PublishedScene {
    view: Mutex<Option<SceneLease>>,
}

impl PublishedScene {
    /// Publishes the TLAS and tables of the frame recorded as `generation`.
    pub fn publish(&self, view: SceneLease) {
        if let Ok(mut slot) = self.view.lock() {
            *slot = Some(view);
        }
    }

    /// Descriptors and resource/producer leases acquired atomically.
    pub fn acquire(&self) -> Option<SceneLease> {
        self.view.lock().ok().and_then(|slot| slot.clone())
    }

    pub fn clear(&self) {
        if let Ok(mut slot) = self.view.lock() {
            *slot = None;
        }
    }
}

impl RtScene for PublishedScene {
    fn view(&self) -> Option<RtSceneView> {
        self.acquire().map(|scene| scene.view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_rt_trace::admit_frame;

    #[test]
    fn acquired_scene_pins_resources_after_withdrawal() {
        let producer = std::sync::Arc::new(());
        let weak = std::sync::Arc::downgrade(&producer);
        let published = PublishedScene::default();
        let view = RtSceneView::from_parts(1, ash::vk::AccelerationStructureKHR::null(),
            ash::vk::DescriptorBufferInfo::default(), ash::vk::DescriptorBufferInfo::default());
        published.publish(SceneLease { view, resources: producer });
        let acquired = published.acquire().unwrap();
        published.clear();
        assert!(published.acquire().is_none());
        assert!(weak.upgrade().is_some());
        drop(acquired);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn nothing_is_admitted_without_a_published_view() {
        let scene = PublishedScene::default();
        assert!(scene.view().is_none());
        assert!(!admit_frame(&scene));
        scene.clear();
        assert!(!admit_frame(&scene));
    }
}
