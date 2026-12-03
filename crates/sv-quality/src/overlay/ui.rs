//! egui driver: pointer events in, scissored indexed draws and RGBA8 texture patches out.
//! No Vulkan here; `renderer` consumes [`DrawData`].

use egui::{Event, Pos2, RawInput, ViewportId, epaint};

use super::input::InputEvent;
use super::options::Settings;
use super::panel::{self, Controls, Outcome, PanelState, View};
use super::renderer::{DrawCall, DrawData, TextureUpdate, Vertex};
use super::theme;

const MAX_TEXTURE_SIDE: usize = 2048;
const REFERENCE_HEIGHT: f32 = 1080.0;
const USER_TEXTURE_BIT: u64 = 1 << 63;

pub(crate) struct UiCore {
    context: egui::Context,
    state: PanelState,
    pub controls: Controls,
    time: f64,
}

/// What the next egui frame shows.
pub(crate) struct FrameRequest<'a> {
    pub display: [u32; 2],
    pub delta_seconds: f32,
    /// Interactive panel open (input is routed to egui).
    pub open: bool,
    pub hud: bool,
    /// 0 = no hint, else alpha 0..1.
    pub hint_alpha: f32,
    pub hint_text: &'a str,
    pub cursor_px: [f32; 2],
}

impl UiCore {
    pub fn new() -> Self {
        let context = egui::Context::default();
        theme::apply(&context);
        Self {
            context,
            state: PanelState::default(),
            controls: Controls::default(),
            time: 0.0,
        }
    }

    /// True while the Controls page waits for a button to bind (Escape then cancels the
    /// capture instead of closing the panel).
    pub fn controls_page(&mut self) -> &mut super::controls::Page {
        &mut self.state.controls_page
    }

    pub fn controls_active(&self) -> bool {
        self.state.tab == super::panel::Tab::Controls
    }

    pub fn capturing(&self) -> bool {
        self.state.controls_page.capturing()
    }

    /// Show the Controls tab (fixtures, tests, and "open straight to controls").
    pub fn show_controls_tab(&mut self) {
        self.state.tab = super::panel::Tab::Controls;
    }

    /// Points-to-pixels: display height over 1080 (1x..3x), times the panel size choice.
    pub fn pixels_per_point(settings: &Settings, display_height: f32) -> f32 {
        ((display_height / REFERENCE_HEIGHT).clamp(1.0, 3.0) * settings.basics.panel_size.factor())
            .clamp(0.5, 4.5)
    }

    pub fn run(
        &mut self,
        request: &FrameRequest<'_>,
        events: &[InputEvent],
        settings: &mut Settings,
        view: &View<'_>,
        out: &mut DrawData,
    ) -> Outcome {
        out.clear();
        let display = [request.display[0] as f32, request.display[1] as f32];
        let mut outcome = Outcome::default();
        if display[0] <= 0.0 || display[1] <= 0.0 {
            return outcome;
        }
        let scale = Self::pixels_per_point(settings, display[1]);
        let to_points = |px: [f32; 2]| Pos2::new(sane(px[0]) / scale, sane(px[1]) / scale);

        let mut raw = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(display[0] / scale, display[1] / scale),
            )),
            max_texture_side: Some(MAX_TEXTURE_SIDE),
            ..RawInput::default()
        };
        if let Some(viewport) = raw.viewports.get_mut(&ViewportId::ROOT) {
            viewport.native_pixels_per_point = Some(scale);
        }
        if request.open {
            for event in events {
                match *event {
                    InputEvent::Moved(px) => raw.events.push(Event::PointerMoved(to_points(px))),
                    InputEvent::Button {
                        pos,
                        button,
                        pressed,
                    } => raw.events.push(Event::PointerButton {
                        pos: to_points(pos),
                        button,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }),
                    InputEvent::Wheel(y) => raw.events.push(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, sane(y)),
                        phase: egui::TouchPhase::Move,
                        modifiers: egui::Modifiers::NONE,
                    }),
                    InputEvent::Key {
                        key: Some(key),
                        modifiers,
                        pressed,
                        repeat,
                        ..
                    } => {
                        raw.modifiers = modifiers;
                        raw.events.push(Event::Key {
                            key,
                            physical_key: None,
                            pressed,
                            repeat,
                            modifiers,
                        });
                    }
                    InputEvent::Left => raw.events.push(Event::PointerGone),
                    InputEvent::Key { .. } => {}
                }
            }
        }
        let advance = if request.delta_seconds.is_finite() && request.delta_seconds > 0.0 {
            request.delta_seconds.min(1.0)
        } else {
            1.0 / 60.0
        };
        self.time += f64::from(advance);
        raw.time = Some(self.time);
        raw.predicted_dt = advance;
        raw.focused = true;

        let pointer = to_points(request.cursor_px);
        let state = &mut self.state;
        let controls = &mut self.controls;
        if !request.open {
            *controls = Controls::default();
        }
        let output = self.context.run_ui(raw, |ui| {
            let ctx = ui.ctx();
            if request.hint_alpha > 0.0 && !request.open {
                panel::startup_hint(ctx, request.hint_text, request.hint_alpha);
            }
            if request.open {
                outcome = panel::show(ctx, state, settings, view, controls);
            }
            if request.hud {
                panel::hud(ctx, settings, view);
            }
            if request.open {
                panel::cursor(ctx, pointer);
            }
        });
        let ppp = output.pixels_per_point;
        collect_textures(output.textures_delta, out);
        // A close action can arrive while building the panel. Keep its texture delta
        // for the next open, but do not composite the geometry of the closing frame.
        if !outcome.close {
            let primitives = self.context.tessellate(output.shapes, ppp);
            collect_primitives(&primitives, ppp, request.display, out);
        }
        outcome
    }
}

fn collect_textures(delta: epaint::textures::TexturesDelta, out: &mut DrawData) {
    for (id, patch) in delta.set {
        let epaint::ImageData::Color(image) = &patch.image;
        let [width, height] = image.size;
        if width == 0 || height == 0 || width * height != image.pixels.len() {
            continue;
        }
        let mut pixels = Vec::with_capacity(image.pixels.len() * 4);
        for pixel in &image.pixels {
            pixels.extend_from_slice(&pixel.to_array());
        }
        let [x, y] = patch.pos.unwrap_or([0, 0]);
        out.texture_updates.push(TextureUpdate {
            id: texture_id(id),
            x: x as u32,
            y: y as u32,
            width: width as u32,
            height: height as u32,
            pixels,
            whole: patch.pos.is_none(),
        });
    }
    for id in delta.free {
        out.textures_to_free.push(texture_id(id));
    }
}

fn collect_primitives(
    primitives: &[epaint::ClippedPrimitive],
    ppp: f32,
    display: [u32; 2],
    out: &mut DrawData,
) {
    for primitive in primitives {
        let epaint::Primitive::Mesh(mesh) = &primitive.primitive else {
            continue;
        };
        if mesh.indices.is_empty() || mesh.vertices.is_empty() {
            continue;
        }
        let Some(clip) = scissor(primitive.clip_rect, ppp, display) else {
            continue;
        };
        if out.vertices.len() + mesh.vertices.len() > i32::MAX as usize {
            break;
        }
        let vertex_offset = out.vertices.len() as i32;
        let index_offset = out.indices.len() as u32;
        out.vertices.extend(mesh.vertices.iter().map(|v| Vertex {
            pos: [v.pos.x * ppp, v.pos.y * ppp],
            uv: [v.uv.x, v.uv.y],
            color: u32::from_le_bytes(v.color.to_array()),
        }));
        out.indices.extend_from_slice(&mesh.indices);
        out.calls.push(DrawCall {
            index_offset,
            index_count: mesh.indices.len() as u32,
            vertex_offset,
            clip,
            texture_id: texture_id(mesh.texture_id),
        });
    }
}

fn texture_id(id: epaint::TextureId) -> u64 {
    match id {
        epaint::TextureId::Managed(value) => value & !USER_TEXTURE_BIT,
        epaint::TextureId::User(value) => (value & !USER_TEXTURE_BIT) | USER_TEXTURE_BIT,
    }
}

fn scissor(clip: egui::Rect, ppp: f32, display: [u32; 2]) -> Option<[u32; 4]> {
    let w = display[0] as f32;
    let h = display[1] as f32;
    let min_x = (clip.min.x * ppp).round().clamp(0.0, w) as u32;
    let min_y = (clip.min.y * ppp).round().clamp(0.0, h) as u32;
    let max_x = (clip.max.x * ppp).round().clamp(0.0, w) as u32;
    let max_y = (clip.max.y * ppp).round().clamp(0.0, h) as u32;
    if max_x <= min_x || max_y <= min_y {
        return None;
    }
    Some([min_x, min_y, max_x - min_x, max_y - min_y])
}

fn sane(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Standalone overlay fixture entry: tessellate the actual Graphics tab without SDL/Vulkan.
#[doc(hidden)]
pub fn headless_graphics_pages() -> anyhow::Result<Vec<(&'static str, usize, usize)>> {
    use super::{
        graphics::Page,
        model::{HostStats, Timing},
        panel::Tab,
    };
    let stats = HostStats::default();
    let timing = Timing::new(std::time::Instant::now());
    let view = View {
        stats: &stats,
        timing: &timing,
        gpu_timing_supported: false,
        hotkey: "F10",
        controls: &super::controls::Feed::default(),
    };
    let request = FrameRequest {
        display: [1280, 720],
        delta_seconds: 1.0 / 60.0,
        open: true,
        hud: false,
        hint_alpha: 0.0,
        hint_text: "",
        cursor_px: [0.0, 0.0],
    };
    let mut meshes = Vec::new();
    for page in Page::ALL {
        let mut core = UiCore::new();
        core.state.tab = Tab::Graphics;
        core.state.graphics_page = page;
        let mut settings = Settings::default();
        let mut out = DrawData::default();
        for _ in 0..3 {
            core.run(&request, &[], &mut settings, &view, &mut out);
        }
        anyhow::ensure!(
            out.vertices.len() > 100 && !out.calls.is_empty(),
            "{page:?}: no fixture mesh"
        );
        anyhow::ensure!(
            out.calls.iter().all(
                |c| c.index_offset + c.index_count <= out.indices.len() as u32
                    && c.clip[0] + c.clip[2] <= 1280
                    && c.clip[1] + c.clip[3] <= 720
            ),
            "{page:?}: invalid fixture mesh ranges"
        );
        let (vertices, indices) = (out.vertices.len(), out.indices.len());
        anyhow::ensure!(
            !meshes
                .iter()
                .any(|&(_, v, i)| v == vertices && i == indices),
            "{page:?}: identical fixture mesh counts"
        );
        meshes.push((page.label(), vertices, indices));
    }
    Ok(meshes)
}

#[cfg(test)]
mod tests {
    use super::super::model::{HostStats, Timing};
    use super::*;
    use std::time::Instant;

    #[test]
    fn graphics_pages_produce_distinct_scissored_meshes() {
        let pages = headless_graphics_pages().unwrap();
        assert_eq!(pages.len(), 5);
    }

    #[test]
    fn open_panel_produces_draws_and_a_font_atlas() {
        let mut core = UiCore::new();
        let mut settings = Settings::default();
        let stats = HostStats::default();
        let timing = Timing::new(Instant::now());
        let view = View {
            stats: &stats,
            timing: &timing,
            gpu_timing_supported: true,
            hotkey: "F10",
            controls: &super::super::controls::Feed::default(),
        };
        let mut out = DrawData::default();
        let request = FrameRequest {
            display: [1280, 720],
            delta_seconds: 1.0 / 60.0,
            open: true,
            hud: true,
            hint_alpha: 0.0,
            hint_text: "",
            cursor_px: [10.0, 10.0],
        };
        for _ in 0..3 {
            core.run(&request, &[], &mut settings, &view, &mut out);
        }
        assert!(!out.calls.is_empty() && out.vertices.len() > 100);
        for call in &out.calls {
            assert!(call.index_offset + call.index_count <= out.indices.len() as u32);
            assert!(call.clip[0] + call.clip[2] <= 1280 && call.clip[1] + call.clip[3] <= 720);
        }
        assert!(core.controls.tabs.iter().all(Option::is_some));

        let close = super::super::controls::Feed {
            nav: vec![super::super::controls::NavEvent::Back],
            ..Default::default()
        };
        let view = View {
            controls: &close,
            ..view
        };
        let outcome = core.run(&request, &[], &mut settings, &view, &mut out);
        assert!(outcome.close);
        assert!(out.calls.is_empty(), "closing frame emitted geometry");
    }
}
