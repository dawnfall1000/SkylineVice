//! Native target state shared by entry cuts and the ordered-UI call-site arms.
//! BF18A50 is renderer-owned, so no title-memory stack is published (bc-targets director decision).
use crate::startup_frame_commands::FrameGeneration;
use anyhow::{Context, Result, ensure};
use std::{cell::RefCell, thread::ThreadId};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Bound {
    pub color: usize,
    pub depth: usize,
    pub explicit: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundSource {
    Explicit,
    RegularSelection,
}
impl BoundSource {
    pub fn describe(self) -> &'static str {
        match self {
            Self::Explicit => "explicit rebind",
            Self::RegularSelection => "regular selection",
        }
    }
}

/// Selection borrows an engine identity; it does not acquire a GPU lease. Prepare/draw must
/// resolve the live backing generation. Never treat a selected title pointer as a Vulkan handle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TargetView {
    pub title: usize,
    pub size: [u32; 2],
    pub format: u8,
    pub samples: u8,
}
impl TargetView {
    pub fn opaque(title: usize) -> Self {
        Self {
            title,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TargetMetrics {
    pub size: [u32; 2],
    pub reciprocal: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default)]
struct Targets {
    bound: Bound,
    colors: [TargetView; 8],
    count: usize,
    depth: TargetView,
    depth_flag: u8,
}

#[derive(Clone, Debug, Default)]
pub struct ThreadRenderState {
    pub thread: Option<ThreadId>,
    pub frame: Option<FrameGeneration>,
    /// Title frame epoch tags all selected identities, including callbacks without a recorder.
    pub epoch: Option<u32>,
    pub range: Option<u32>,
    pub dirty: bool,
    pub bound: Bound,
    targets: Targets,
    saved: Vec<(Targets, bool)>,
    pub wrapped_movie: Option<(usize, bool)>,
    pub metrics: TargetMetrics,
    pub viewport: [f32; 6],
}

impl ThreadRenderState {
    pub fn reset_epoch(&mut self, epoch: u32) -> Result<()> {
        if self.epoch != Some(epoch) {
            ensure!(
                self.saved.is_empty() && self.wrapped_movie.is_none(),
                "native thread render state: unbalanced saved binding at frame change"
            );
            self.start_frame(None);
            self.epoch = Some(epoch);
        }
        Ok(())
    }
    pub fn reset_for(&mut self, frame: FrameGeneration) -> Result<()> {
        self.reset_epoch(frame.epoch())?;
        if self.frame.is_some_and(|previous| previous != frame) {
            ensure!(
                self.saved.is_empty() && self.wrapped_movie.is_none(),
                "native thread render state: unbalanced saved binding at recording change"
            );
            self.start_frame(None);
            self.epoch = Some(frame.epoch());
        }
        self.frame = Some(frame);
        Ok(())
    }
    pub fn start_frame(&mut self, frame: Option<FrameGeneration>) {
        *self = Self {
            thread: self.thread,
            frame,
            epoch: frame.map(FrameGeneration::epoch),
            ..Self::default()
        };
    }
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
    pub fn push(&mut self) {
        self.targets.bound = self.bound;
        let dirty = self.take_dirty();
        self.saved.push((self.targets, dirty));
    }
    pub fn pop(&mut self) -> Result<()> {
        let (targets, dirty) = self
            .saved
            .pop()
            .context("restore without a saved render-target binding")?;
        let changed = self.targets.count != targets.count
            || self.targets.colors.map(|v| v.title) != targets.colors.map(|v| v.title)
            || self.targets.depth.title != targets.depth.title
            || self.targets.depth_flag != targets.depth_flag;
        self.targets = targets;
        self.bound = targets.bound;
        self.dirty = dirty;
        if changed {
            self.update_metrics(true);
        }
        Ok(())
    }
    pub fn color_views(&self) -> &[TargetView] {
        &self.targets.colors[..self.targets.count]
    }
    pub fn depth_view(&self) -> (TargetView, u8) {
        (self.targets.depth, self.targets.depth_flag)
    }
    pub fn select_color(&mut self, views: &[TargetView], reset_viewport: bool) -> Result<()> {
        let count = views
            .iter()
            .rposition(|v| v.title != 0)
            .map_or(0, |i| i + 1);
        // Capacity applies after the stock trailing-null trim, not to the input span.
        ensure!(count <= 8, "native target selection exceeds eight color slots");
        let changed = count != self.targets.count
            || views[..count]
                .iter()
                .zip(self.targets.colors.iter())
                .any(|(a, b)| a.title != b.title);
        if changed {
            self.targets.colors = [TargetView::default(); 8];
            self.targets.colors[..count].copy_from_slice(&views[..count]);
            self.targets.count = count;
            self.bound.color = self.targets.colors[0].title;
            self.update_metrics(reset_viewport);
        }
        self.bound.explicit = true;
        self.targets.bound = self.bound;
        Ok(())
    }
    pub fn select_depth(&mut self, view: TargetView, reset_viewport: bool, flag: u8) {
        let changed = self.targets.depth.title != view.title || self.targets.depth_flag != flag;
        if changed {
            self.targets.depth = view;
            self.targets.depth_flag = flag;
            self.bound.depth = view.title;
            self.update_metrics(reset_viewport);
        }
        self.bound.explicit = true;
        self.targets.bound = self.bound;
    }
    fn update_metrics(&mut self, reset_viewport: bool) {
        let first = self.targets.colors[0];
        let view = if first.title != 0 {
            first
        } else {
            self.targets.depth
        };
        let raw = if view.title == 0 { [0, 0] } else { view.size };
        self.metrics = if view.title == 0 {
            TargetMetrics::default()
        } else {
            // Retail stores clamped sizes, but its height reciprocal and viewport use raw mip h.
            TargetMetrics {
                size: raw.map(|v| v.max(1)),
                reciprocal: [1.0 / raw[0].max(1) as f32, 1.0 / raw[1] as f32],
            }
        };
        if reset_viewport {
            self.viewport = [
                0.0,
                0.0,
                if view.title == 0 {
                    0.0
                } else {
                    raw[0].max(1) as f32
                },
                raw[1] as f32,
                0.0,
                1.0,
            ];
        }
    }
    /// Compatibility with existing UI call-site cuts: no new resource read or GPU operation.
    pub fn bind(&mut self, color: usize, depth: usize, dirty: bool) {
        self.select_color(&[TargetView::opaque(color)], true)
            .expect("one color fits");
        self.select_depth(TargetView::opaque(depth), true, 0);
        self.dirty |= dirty;
    }
    pub fn effective(&self, pass_color: usize, pass_depth: usize) -> ((usize, usize), BoundSource) {
        if self.bound.explicit {
            ((self.bound.color, self.bound.depth), BoundSource::Explicit)
        } else {
            ((pass_color, pass_depth), BoundSource::RegularSelection)
        }
    }
}

thread_local! { static STATE: RefCell<ThreadRenderState> = RefCell::new(ThreadRenderState::default()); }
/// Host TLS is the lane: no fixed-capacity title array and no guest TLS/context publication.
pub fn with_thread_render_state<T>(work: impl FnOnce(&mut ThreadRenderState) -> T) -> T {
    STATE.with_borrow_mut(|state| {
        state.thread = Some(std::thread::current().id());
        work(state)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view(title: usize, size: [u32; 2]) -> TargetView {
        TargetView {
            title,
            size,
            format: 3,
            samples: 1,
        }
    }
    #[test]
    fn sparse_trailing_null_and_depth_only() {
        let mut s = ThreadRenderState::default();
        s.select_depth(view(5, [128, 64]), true, 7);
        assert_eq!(s.metrics.size, [128, 64]);
        s.select_color(
            &[
                TargetView::default(),
                view(8, [16, 8]),
                TargetView::default(),
            ],
            true,
        )
        .unwrap();
        assert_eq!(s.color_views().len(), 2);
        assert_eq!(s.color_views()[0].title, 0);
        assert_eq!(s.metrics.size, [128, 64], "only slot zero overrides depth");
        s.select_color(&[view(9, [32, 16]), TargetView::default()], true)
            .unwrap();
        assert_eq!(s.color_views().len(), 1);
        assert_eq!(s.metrics.size, [32, 16]);
        s.select_color(&[], true).unwrap();
        s.select_depth(TargetView::default(), true, 0);
        assert_eq!(s.metrics, TargetMetrics::default());
        assert_eq!(s.viewport, [0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    }
    #[test]
    fn trailing_null_trim_precedes_capacity_and_zero_mip_metrics_stay_exact() {
        let mut s = ThreadRenderState::default();
        let mut colors = [TargetView::default(); 10];
        colors[0] = view(1, [0, 0]);
        s.select_color(&colors, true).unwrap();
        assert_eq!(s.color_views().len(), 1);
        assert_eq!(s.metrics.size, [1, 1]);
        assert_eq!(s.metrics.reciprocal, [1.0, f32::INFINITY]);
        assert_eq!(s.viewport[2..4], [1.0, 0.0]);
        colors[9] = view(2, [1, 1]);
        assert!(s.select_color(&colors, true).is_err());
        assert_eq!(s.bound.color, 1, "refusal leaves prior binding intact");
    }
    #[test]
    fn nested_stack_restores_only_selected_fields() {
        let mut s = ThreadRenderState::default();
        s.select_color(&[view(1, [64, 32])], true).unwrap();
        s.dirty = true;
        s.push();
        s.select_depth(view(2, [16, 8]), true, 9);
        s.push();
        s.select_color(&[], true).unwrap();
        s.pop().unwrap();
        assert_eq!(s.bound.color, 1);
        assert_eq!(s.depth_view().1, 9);
        s.pop().unwrap();
        assert_eq!(s.bound.depth, 0);
        assert!(s.dirty);
        assert!(s.pop().is_err());
    }
    #[test]
    fn flag3_resets_viewport_only_after_selection_change() {
        let mut s = ThreadRenderState::default();
        s.select_depth(view(1, [32, 16]), false, 0);
        assert_eq!(s.viewport, [0.0; 6]);
        s.select_depth(view(1, [32, 16]), true, 0);
        assert_eq!(s.viewport, [0.0; 6], "unchanged target skips flag3 path");
        s.select_depth(view(1, [32, 16]), true, 1);
        assert_eq!(s.viewport, [0.0, 0.0, 32.0, 16.0, 0.0, 1.0]);
        s.select_color(&[view(2, [8, 4])], false).unwrap();
        assert_eq!(s.viewport[2], 32.0);
    }
    #[test]
    fn epoch_reset_rejects_unbalanced_stack_and_clears_old_selection() {
        let mut s = ThreadRenderState::default();
        s.reset_epoch(7).unwrap();
        s.bind(5, 6, true);
        s.push();
        assert!(s.reset_epoch(8).is_err());
        s.pop().unwrap();
        s.reset_epoch(8).unwrap();
        assert_eq!(s.bound, Bound::default());
    }
    #[test]
    fn target_state_two_lane_isolation() {
        let threads: Vec<_> = (1..=2)
            .map(|id| {
                std::thread::spawn(move || {
                    with_thread_render_state(|s| {
                        s.reset_epoch(1).unwrap();
                        s.bind(id, 0, true);
                        s.push();
                    });
                    with_thread_render_state(|s| {
                        s.pop().unwrap();
                        assert_eq!(s.bound.color, id);
                    });
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
    }
}
