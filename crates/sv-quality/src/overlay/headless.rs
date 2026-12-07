//! GPU-free driver for the overlay UI: the same egui frame the Vulkan overlay records, produced
//! from synthetic input. Used by tests and by the fixture's software rasteriser to write
//! screenshots without a device.

use std::sync::Arc;
use std::time::Instant;

use egui::Rect;
use sv_input_remap::SharedRemap;

use super::controls::{self, PadNav, Target};
use super::input::InputEvent;
use super::model::{HostStats, Timing};
use super::options::Settings;
use super::panel::View;
use super::renderer::DrawData;
use super::ui::{FrameRequest, UiCore};

pub struct Headless {
    core: UiCore,
    settings: Settings,
    stats: HostStats,
    timing: Timing,
    nav: PadNav,
    remap: Arc<SharedRemap>,
    draw: DrawData,
    display: [u32; 2],
    time: f64,
    pub cursor: [f32; 2],
    /// Whether the panel is closed; also set by the panel's own close action.
    pub closed: bool,
}

impl Headless {
    /// An open panel on the Controls tab, `display` pixels, bound to `remap`.
    pub fn new(display: [u32; 2], remap: Arc<SharedRemap>) -> Self {
        let mut core = UiCore::new();
        core.show_controls_tab();
        Self {
            core,
            settings: Settings::default(),
            stats: HostStats::default(),
            timing: Timing::new(Instant::now()),
            nav: PadNav::default(),
            remap,
            draw: DrawData::default(),
            display,
            time: 0.0,
            cursor: [0.0, 0.0],
            closed: false,
        }
    }

    /// Run one frame of `dt` seconds with `events` (mouse and key facts, swapchain pixels).
    pub fn frame(&mut self, dt: f32, events: &[InputEvent]) {
        self.time += f64::from(dt);
        let feed = controls::build_feed(&self.remap, &mut self.nav, self.time, events);
        let view = View {
            stats: &self.stats,
            timing: &self.timing,
            gpu_timing_supported: false,
            hotkey: "F10",
            controls: &feed,
        };
        let request = FrameRequest {
            display: self.display,
            delta_seconds: dt,
            open: !self.closed,
            hud: false,
            hint_alpha: 0.0,
            hint_text: "",
            cursor_px: self.cursor,
        };
        let outcome = self
            .core
            .run(&request, events, &mut self.settings, &view, &mut self.draw);
        self.closed |= outcome.close;
        self.core.controls_page().frame_done();
    }

    pub fn draw(&self) -> &DrawData {
        &self.draw
    }

    pub fn capturing(&self) -> bool {
        self.core.capturing()
    }

    pub fn select(&mut self, target: Target) {
        self.core.controls_page().select(target);
    }

    pub fn page_target(&mut self) -> Option<Target> {
        self.core.controls_page().target()
    }

    /// Where the page's rows landed last frame, in egui points: `device:*`, `bind:<button>`,
    /// `clear:<button>`, `action:*`, `switch:*`, `stepper:*`, `choice:*`.
    pub fn rows(&mut self) -> Vec<(String, Rect)> {
        self.core.controls_page().rows.clone()
    }

    pub fn status(&mut self) -> Option<String> {
        self.core.controls_page().status_text()
    }

    /// Warning banners (duplicate bindings) on the page last frame.
    pub fn conflicts(&mut self) -> usize {
        self.core.controls_page().conflicts
    }

    pub fn points_to_pixels(&self) -> f32 {
        UiCore::pixels_per_point(&self.settings, self.display[1] as f32)
    }
}
