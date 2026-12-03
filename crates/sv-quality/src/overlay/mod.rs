//! SkylineVice in-game overlay: render statistics, startup progress, native resource counts,
//! streaming and settings, drawn by a native Vulkan pass over the swapchain image right before
//! present.
//!
//! Look and layout follow the ReScaleFrame overlay style (see [`theme`]); the content, model,
//! panel, options and input are SkylineVice's own, and no RSF crate is linked.
//!
//! Self-contained apart from the std-only `sv-input-remap` crate (Controls page): `egui`, `ash`,
//! `sdl3` and `anyhow` otherwise. Every path inside is relative
//! (`super::`), so the directory can be included as `mod overlay;` from any crate with those.
//!
//! ## Frame protocol
//! ```text
//! overlay.frame_begin();                                  // CPU frame start (cheap Instant)
//! if overlay.wants_gpu_timing() { overlay.record_gpu_timer_begin(cmd, &ticket) }  // after vkBegin
//! ... title records its frame ...
//! overlay.frame_cpu_done();                               // CPU recording finished
//! overlay.record(cmd, &target, &ticket)?;                 // before the PRESENT_SRC barrier
//! ```
//! With the panel closed, the FPS overlay off and the startup hint over, `record` is an empty
//! garbage sweep: no layout, no uploads, no timestamps, no readbacks.

mod graphics;
pub mod controls;
pub mod headless;
mod input;
pub mod model;
pub mod options;
mod panel;
pub mod renderer;
mod theme;
mod ui;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use ash::{Device, Instance, vk};
use sv_input_remap::SharedRemap;

pub use input::{HOTKEY_LABEL, InputEvent};
pub use model::{
    HostStats, OwnerResources, PresentInfo, PresentMode, StartupProgress, StreamingStats, Timing,
};
pub use options::{CustomOption, Settings};
pub use panel::Controls;
pub use renderer::{FrameTicket, OutputEncoding, Target};
#[doc(hidden)]
pub use ui::headless_graphics_pages;

use panel::View;
use renderer::{DrawData, OverlayRenderer};
use ui::{FrameRequest, UiCore};

/// Vulkan handles the overlay renders with. All must outlive the `Overlay`.
#[derive(Clone, Copy)]
pub struct VulkanContext<'a> {
    pub instance: &'a Instance,
    pub physical_device: vk::PhysicalDevice,
    /// Vulkan 1.3 device with `dynamicRendering` and `synchronization2` enabled.
    pub device: &'a Device,
    /// Queue family the frame command buffers are submitted on.
    pub queue_family: u32,
}

/// Swapchain format description.
#[derive(Clone, Copy, Debug)]
pub struct OutputDesc {
    pub format: vk::Format,
    pub color_space: vk::ColorSpaceKHR,
    /// Nit level of UI white on HDR outputs (ignored for SDR). 203 is the BT.2408 reference.
    pub paper_white_nits: f32,
}

impl OutputDesc {
    pub fn sdr(format: vk::Format) -> Self {
        Self {
            format,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            paper_white_nits: 203.0,
        }
    }
    fn encoding(self) -> OutputEncoding {
        OutputEncoding::for_format(self.format, self.color_space, self.paper_white_nits)
    }
}

const HINT_DURATION: Duration = Duration::from_secs(8);
const HINT_TEXT: &str = "SkylineVice overlay: press F10 for statistics and settings.";

pub struct Overlay {
    settings: Settings,
    settings_path: Option<PathBuf>,
    input: input::OverlayInput,
    ui: UiCore,
    renderer: OverlayRenderer,
    timing: Timing,
    stats: HostStats,
    draw: DrawData,
    output: OutputDesc,
    first_record: Option<Instant>,
    last_ui: Option<Instant>,
    hint_dismissed: bool,
    require_open_panel: bool,
    remap: Option<Arc<SharedRemap>>,
    pad_nav: controls::PadNav,
    controls_feed: controls::Feed,
    /// Last open state pushed to the remap gate.
    gate_open: bool,
}

impl Overlay {
    /// Create the overlay and load settings from `settings_path`
    /// (default: `skylinevice-overlay.toml` next to the executable).
    ///
    /// # Safety
    /// See [`VulkanContext`]; the device must stay alive until [`Overlay::destroy`].
    pub unsafe fn new(
        vk: VulkanContext<'_>,
        output: OutputDesc,
        settings_path: Option<PathBuf>,
    ) -> Result<Self> {
        let settings_path = settings_path.or_else(Settings::default_path);
        let settings = settings_path
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let renderer = unsafe {
            OverlayRenderer::new(
                vk.instance,
                vk.physical_device,
                vk.device,
                vk.queue_family,
                output.format,
                output.encoding(),
            )?
        };
        Ok(Self {
            settings,
            settings_path,
            input: input::OverlayInput::default(),
            ui: UiCore::new(),
            renderer,
            timing: Timing::new(Instant::now()),
            stats: HostStats::default(),
            draw: DrawData::default(),
            output,
            first_record: None,
            last_ui: None,
            hint_dismissed: false,
            require_open_panel: false,
            remap: None,
            pad_nav: controls::PadNav::default(),
            controls_feed: controls::Feed::default(),
            gate_open: false,
        })
    }

    // ---- settings ----------------------------------------------------------------------

    /// On a mounted title attachment, the HUD and hint must not draw while closed.
    pub fn require_open_panel(&mut self) {
        self.require_open_panel = true;
    }

    pub fn enable_retail_quality(&mut self) {
        self.settings.graphics.enable_retail();
    }

    pub fn retail_quality_request(&mut self) -> crate::live::Request {
        self.settings.graphics.live_request()
    }

    pub fn set_retail_quality_status(&mut self, status: &'static str) {
        self.settings.graphics.status = status;
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Register title options and poll their edits here (see [`Settings::register`]).
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    /// Change the overlay settings programmatically and persist them.
    pub fn update_basics(&mut self, change: impl FnOnce(&mut options::Basics)) {
        let before = self.settings.basics.clone();
        change(&mut self.settings.basics);
        if self.settings.basics != before {
            self.settings.mark_dirty();
            self.save_if_dirty();
        }
    }

    // ---- input -------------------------------------------------------------------------

    /// Feed every SDL event from the main-thread pump. Returns `true` when the overlay consumed
    /// the event (toggle key, or any mouse/keyboard event while open): the title must not see it.
    pub fn handle_event(&mut self, event: &sdl3::event::Event) -> bool {
        let consumed = self.input.handle_event(event);
        if self.input.take_toggled() && self.input.is_open() {
            self.hint_dismissed = true;
        }
        self.sync_gate();
        consumed
    }

    /// True while the panel is open and owns mouse and keyboard.
    pub fn is_open(&self) -> bool {
        self.input.is_open()
    }

    pub fn set_open(&mut self, open: bool) {
        self.input.set_open(open);
        if open {
            self.hint_dismissed = true;
        }
        let _ = self.input.take_toggled();
        self.sync_gate();
    }

    /// Window size in SDL window coordinates (not pixels); scales mouse positions to swapchain
    /// pixels on high-DPI displays. Call at creation and on resize.
    pub fn set_window_logical_size(&mut self, width: f32, height: f32) {
        self.input.set_window_logical_size(width, height);
    }

    // ---- controller remap ----------------------------------------------------------------

    /// Attach the input owner's remap handle: the Controls page edits it live, the reserved
    /// L3+R3+Options chord opens and closes the panel, and while the panel is open the handle
    /// keeps the title's pad neutral. A handle without a file path gets
    /// `skylinevice-controls.toml` next to the overlay settings and is loaded from it.
    pub fn attach_remap(&mut self, remap: Arc<SharedRemap>) {
        if remap.path().is_none() {
            if let Some(path) = sv_input_remap::toml::default_path(self.settings_path.as_deref()) {
                remap.set_path(Some(path));
                remap.reload();
            }
        }
        self.gate_open = false;
        remap.set_overlay_open(self.input.is_open());
        self.remap = Some(remap);
    }

    /// Called by the shared pump after it samples physical controllers.
    pub fn poll_controller_toggle(&mut self) {
        if self.remap.as_ref().is_some_and(|remap| remap.take_toggle_request()) {
            if self.ui.capturing() {
                self.input.cancel_capture();
            } else {
                self.set_open(!self.input.is_open());
            }
        }
    }

    fn sync_gate(&mut self) {
        let open = self.input.is_open();
        if open != self.gate_open {
            self.gate_open = open;
            if let Some(remap) = &self.remap {
                remap.set_overlay_open(open);
            }
            if !open {
                self.pad_nav.reset();
            }
        }
    }

    // ---- statistics --------------------------------------------------------------------

    /// True when statistics are on screen, i.e. when building a [`HostStats`] is worth the
    /// host's time. Poll before gathering counters.
    pub fn wants_stats(&self) -> bool {
        self.input.is_open() || (!self.require_open_panel && self.settings.basics.hud)
    }

    /// Replace the host statistics snapshot (call at ~2 Hz while `wants_stats()`).
    pub fn update_stats(&mut self, stats: HostStats) {
        self.stats = stats;
    }

    /// Mark the start of a frame on the CPU. Frame interval (FPS) is begin-to-begin.
    pub fn frame_begin(&mut self) {
        self.timing.frame_begin(Instant::now());
    }

    /// Mark the end of CPU recording for the frame (CPU frame time = begin..done).
    pub fn frame_cpu_done(&mut self) {
        self.timing.frame_cpu_done(Instant::now());
    }

    pub fn timing(&self) -> &Timing {
        &self.timing
    }

    /// Where the panel's controls landed last frame, in egui points (fixtures and tests).
    pub fn panel_controls(&self) -> &Controls {
        &self.ui.controls
    }

    // ---- recording ---------------------------------------------------------------------

    /// Whether the host should call [`Overlay::record_gpu_timer_begin`] this frame.
    pub fn wants_gpu_timing(&self) -> bool {
        self.settings.basics.gpu_timing
            && self.renderer.gpu_timing_supported()
            && self.wants_stats()
    }

    /// Record the opening timestamp. Only call when [`Overlay::wants_gpu_timing`] is true.
    ///
    /// # Safety
    /// `cmd` recording, outside a rendering scope, on the queue family given at creation.
    pub unsafe fn record_gpu_timer_begin(&mut self, cmd: vk::CommandBuffer, ticket: &FrameTicket) {
        unsafe { self.renderer.record_gpu_timer_begin(cmd, ticket) };
    }

    /// Draw the overlay over `target` and close the GPU timer. Call after the title's frame and
    /// before the transition to `PRESENT_SRC_KHR`. Records nothing when idle.
    ///
    /// # Safety
    /// See [`renderer::OverlayRenderer::record`].
    pub unsafe fn record(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &Target,
        ticket: &FrameTicket,
    ) -> Result<()> {
        let now = Instant::now();
        let first = *self.first_record.get_or_insert(now);
        self.input
            .set_pixel_extent(target.extent.width, target.extent.height);

        self.poll_controller_toggle();
        let open = self.input.is_open();
        let hint_age = now.duration_since(first);
        let hint_alpha = if !self.require_open_panel
            && self.settings.basics.startup_hint
            && !self.hint_dismissed
            && !open
            && hint_age < HINT_DURATION
        {
            // Full strength for seven seconds, fading during the last one.
            (HINT_DURATION - hint_age).as_secs_f32().clamp(0.0, 1.0)
        } else {
            0.0
        };
        let hud = self.settings.basics.hud && (open || !self.require_open_panel);

        if open || hud || hint_alpha > 0.0 {
            let delta = self
                .last_ui
                .map_or(1.0 / 60.0, |last| now.duration_since(last).as_secs_f32());
            self.last_ui = Some(now);
            let events = self.input.take_events();
            self.controls_feed = match (&self.remap, open) {
                (Some(remap), true) => controls::build_feed(
                    remap,
                    &mut self.pad_nav,
                    now.duration_since(first).as_secs_f64(),
                    &events,
                ),
                _ => controls::Feed::default(),
            };
            let view = View {
                stats: &self.stats,
                timing: &self.timing,
                gpu_timing_supported: self.renderer.gpu_timing_supported(),
                hotkey: HOTKEY_LABEL,
                controls: &self.controls_feed,
            };
            let request = FrameRequest {
                display: [target.extent.width, target.extent.height],
                delta_seconds: delta,
                open,
                hud,
                hint_alpha,
                hint_text: HINT_TEXT,
                cursor_px: self.input.cursor(),
            };
            let outcome = self
                .ui
                .run(&request, &events, &mut self.settings, &view, &mut self.draw);
            self.input.set_capturing(self.ui.capturing());
            self.input.set_controls_tab(self.ui.controls_active());
            if outcome.settings_changed {
                self.settings.mark_dirty();
            }
            if outcome.close {
                self.input.set_open(false);
                let _ = self.input.take_toggled();
                self.sync_gate();
            }
        } else {
            self.last_ui = None;
            self.draw.clear();
            // Drop queued events so they cannot pile up while hidden.
            let _ = self.input.take_events();
        }
        self.save_if_dirty();
        unsafe { self.renderer.record(cmd, target, &self.draw, ticket)? };
        for ms in self.renderer.take_gpu_times() {
            self.timing.push_gpu(ms);
        }
        Ok(())
    }

    fn save_if_dirty(&mut self) {
        if !self.input.is_open() {
            if let Some(remap) = &self.remap {
                if let Err(error) = remap.save_if_dirty() {
                    eprintln!("SkylineVice overlay could not save controller profiles: {error}");
                }
            }
        }
        if !self.settings.take_dirty() {
            return;
        }
        if let Some(path) = &self.settings_path {
            if let Err(error) = self.settings.save(path) {
                eprintln!(
                    "SkylineVice overlay could not save {}: {error}",
                    path.display()
                );
            }
        }
    }

    /// The swapchain was recreated with a new format or colour space.
    ///
    /// # Safety
    /// Same device as at creation.
    pub unsafe fn set_output(&mut self, output: OutputDesc) -> Result<()> {
        self.output = output;
        unsafe { self.renderer.set_output(output.format, output.encoding()) }
    }

    /// Destroy all GPU objects. No submitted command buffer that used this overlay may still be
    /// executing.
    ///
    /// # Safety
    /// See [`renderer::OverlayRenderer::destroy`].
    pub unsafe fn destroy(&mut self) {
        unsafe { self.renderer.destroy() };
    }
}
