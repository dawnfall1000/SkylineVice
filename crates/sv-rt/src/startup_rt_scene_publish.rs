//! The scene view the RT scene owner lends to trace consumers of the same frame
//! (docs/engine/vulkan-rt/design.md 4.3 step 3, step b1).
//!
//! The owner registers one [`PublishedScene`] with `startup_rt_trace::set_scene` when it is
//! created. Each frame's RT stage publishes the view of the TLAS it recorded, and clears it when
//! the stage does not record (gated off, failed) or when the recording that holds the TLAS is
//! resolved (submitted or discarded). A view is therefore only present between the RT stage of
//! a frame (command range 41) and the next visit of that stage; consumers bind it in the same
//! recording, whose lease the owner keeps until the recording's receipt.

use crate::startup_rt_scene::TraceScene;
use crate::startup_rt_trace::{RtScene, RtSceneView};
use std::sync::Mutex;

#[derive(Default)]
pub struct PublishedScene {
    view: Mutex<Option<RtSceneView>>,
}

impl PublishedScene {
    /// Publishes the TLAS and tables of the frame recorded as `generation`.
    pub fn publish(&self, generation: u64, scene: TraceScene<'_>, instance_count: u32) {
        let mut view = RtSceneView::from_parts(generation, scene.tlas, scene.instances, scene.geometries);
        // The attribute table has one padding row when the scene has no instances.
        view.instance_count = instance_count;
        if let Ok(mut slot) = self.view.lock() {
            *slot = Some(view);
        }
    }

    pub fn clear(&self) {
        if let Ok(mut slot) = self.view.lock() {
            *slot = None;
        }
    }
}

impl RtScene for PublishedScene {
    fn view(&self) -> Option<RtSceneView> {
        self.view.lock().ok().and_then(|slot| *slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_rt_trace::admit_frame;

    #[test]
    fn nothing_is_admitted_without_a_published_view() {
        let scene = PublishedScene::default();
        assert!(scene.view().is_none());
        assert!(!admit_frame(&scene));
        scene.clear();
        assert!(!admit_frame(&scene));
    }
}
