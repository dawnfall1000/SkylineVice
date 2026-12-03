//! The SkylineVice panel: tabs Stats, Startup, Resources, Streaming and Settings, plus the
//! compact FPS overlay and the startup hint.
//!
//! Layout conventions follow the ReScaleFrame overlay look (see `theme`): a full-height sheet
//! with a header, a three-cell status strip, a tab rail, a scrolling body and a footer; rows are
//! label + detail on the left and a value or control on the right, controls are at least 48 pt.
//! Everything here is SkylineVice's own content and code.

use egui::{
    Align2, Color32, Context, FontId, Id, Label, Painter, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::controls;
use super::model::{HostStats, Timing, format_bytes};
use super::options::{Corner, CustomKind, HudDetail, PanelSize, Settings, Side};
use super::theme::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(crate) enum Tab {
    #[default]
    Stats,
    Startup,
    Resources,
    Streaming,
    Settings,
    Graphics,
    Controls,
}

impl Tab {
    pub const ALL: [Self; 7] = [
        Self::Stats,
        Self::Startup,
        Self::Resources,
        Self::Streaming,
        Self::Settings,
        Self::Graphics,
        Self::Controls,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Stats => "Stats",
            Self::Startup => "Startup",
            Self::Resources => "Resources",
            Self::Streaming => "Streaming",
            Self::Settings => "Settings",
            Self::Graphics => "Graphics",
            Self::Controls => "Controls",
        }
    }
    fn index(self) -> usize {
        Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }
}

#[derive(Default)]
pub(crate) struct PanelState {
    pub tab: Tab,
    press_outside: bool,
    pub(super) graphics_page: super::graphics::Page,
    pub controls_page: controls::Page,
}

/// Where the interactive parts ended up, in egui points. Fixtures use it to aim synthetic input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub sheet: Option<Rect>,
    pub close: Option<Rect>,
    /// Button hit regions in tab order.
    pub tabs: [Option<Rect>; Tab::ALL.len()],
}

/// What the panel borrows from the overlay for one frame.
pub(crate) struct View<'a> {
    pub stats: &'a HostStats,
    pub timing: &'a Timing,
    pub gpu_timing_supported: bool,
    pub hotkey: &'a str,
    pub controls: &'a controls::Feed,
}

#[derive(Default)]
pub(crate) struct Outcome {
    pub close: bool,
    pub settings_changed: bool,
}

pub(crate) fn sheet_rect(screen: Vec2, settings: &Settings) -> Rect {
    let width = SHEET_WIDTH.min(screen.x - 2.0 * MARGIN).max(1.0);
    let height = (screen.y - 2.0 * MARGIN).max(1.0);
    let x = match settings.basics.panel_side {
        Side::Right => (screen.x - MARGIN - width).max(0.0),
        Side::Left => MARGIN,
    };
    Rect::from_min_size(pos2(x, MARGIN), vec2(width, height))
}

pub(crate) fn show(
    ctx: &Context,
    state: &mut PanelState,
    settings: &mut Settings,
    view: &View<'_>,
    controls: &mut Controls,
) -> Outcome {
    let mut outcome = Outcome::default();
    if !state.controls_page.capturing() {
        let step = ctx.input_mut(|input| {
            i32::from(input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown))
                - i32::from(input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp))
        });
        if step != 0 {
            let len = Tab::ALL.len() as i32;
            state.tab = Tab::ALL[(state.tab.index() as i32 + step).rem_euclid(len) as usize];
        }
        // Controller shortcuts on every tab: L1/R1 switch tabs, Circle closes.
        for event in &view.controls.nav {
            let at = state.tab.index();
            match event {
                controls::NavEvent::TabPrev => {
                    state.tab = Tab::ALL[(at + Tab::ALL.len() - 1) % Tab::ALL.len()];
                }
                controls::NavEvent::TabNext => state.tab = Tab::ALL[(at + 1) % Tab::ALL.len()],
                controls::NavEvent::Back => outcome.close = true,
                _ => {}
            }
        }
    }
    let screen = ctx.content_rect().size();
    let sheet = sheet_rect(screen, settings);

    egui::Area::new(Id::new("sv-sheet"))
        .fixed_pos(sheet.min)
        .constrain(false)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (sheet, _) = ui.allocate_exact_size(sheet.size(), Sense::hover());
            controls.sheet = Some(sheet);
            let painter = ui.painter().clone();
            painter.rect_filled(sheet, SHEET_RADIUS, SHEET);
            painter.rect_stroke(
                sheet,
                SHEET_RADIUS,
                Stroke::new(1.0, SHEET_LINE),
                StrokeKind::Inside,
            );

            let header = Rect::from_min_size(sheet.min, vec2(sheet.width(), HEADER));
            let strip = Rect::from_min_size(header.left_bottom(), vec2(sheet.width(), STRIP));
            let footer = Rect::from_min_max(
                pos2(sheet.left(), (sheet.bottom() - FOOTER).max(strip.bottom())),
                sheet.max,
            );
            let middle = Rect::from_min_max(strip.left_bottom(), footer.right_top());
            let rail = Rect::from_min_size(middle.min, vec2(RAIL, middle.height()));
            let body = Rect::from_min_max(
                pos2(rail.right() + 16.0, middle.top() + 14.0),
                pos2(middle.right() - 14.0, middle.bottom() - 6.0),
            );

            if draw_header(ui, &painter, header, controls) {
                outcome.close = true;
            }
            painter.hline(sheet.x_range(), header.bottom(), Stroke::new(1.0, LINE));
            draw_strip(ui, &painter, strip, state, view);
            painter.hline(sheet.x_range(), strip.bottom(), Stroke::new(1.0, LINE));
            painter.vline(rail.right(), middle.y_range(), Stroke::new(1.0, LINE));
            draw_rail(ui, rail, state, controls);
            painter.hline(sheet.x_range(), footer.top(), Stroke::new(1.0, LINE));
            painter.text(
                pos2(footer.left() + 18.0, footer.center().y),
                Align2::LEFT_CENTER,
                format!(
                    "{} / L3+R3+Options · Tab / D-pad · Page Up/Down / bumpers",
                    view.hotkey
                ),
                FontId::proportional(12.5),
                MUTED,
            );

            if body.width() > 40.0 && body.height() > 40.0 {
                let tab = state.tab;
                ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt((tab, (tab == Tab::Graphics).then_some(state.graphics_page)))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                            match tab {
                                Tab::Stats => stats_tab(ui, settings, view),
                                Tab::Startup => startup_tab(ui, view),
                                Tab::Resources => resources_tab(ui, view),
                                Tab::Streaming => streaming_tab(ui, view),
                                Tab::Graphics => {
                                    outcome.settings_changed |= super::graphics::show(
                                        ui,
                                        &mut state.graphics_page,
                                        &mut settings.graphics,
                                    );
                                }
                                Tab::Settings => {
                                    outcome.settings_changed |= settings_tab(ui, settings, view);
                                }
                                Tab::Controls => {
                                    controls::show(ui, &mut state.controls_page, view.controls);
                                }
                            }
                            ui.add_space(12.0);
                        });
                });
            }
        });

    // A tap that starts and ends outside the sheet closes it; both ends are checked so a scroll
    // drag that wanders off the edge is not a close.
    let (pressed, released, position) = ctx.input(|input| {
        (
            input.pointer.primary_pressed(),
            input.pointer.primary_released(),
            input.pointer.interact_pos(),
        )
    });
    let outside = position.is_some_and(|point| !sheet.contains(point));
    if pressed {
        state.press_outside = outside;
    }
    if released {
        if state.press_outside && outside {
            outcome.close = true;
        }
        state.press_outside = false;
    }
    outcome
}

// ---- chrome -------------------------------------------------------------------------------

fn draw_header(ui: &Ui, painter: &Painter, header: Rect, controls: &mut Controls) -> bool {
    // Mark: a bracketed chevron, drawn in strokes like the sheet's other glyphs.
    let icon = Rect::from_center_size(
        pos2(header.left() + 30.0, header.center().y),
        vec2(20.0, 20.0),
    );
    let stroke = Stroke::new(2.0, BLUE);
    painter.line(
        vec![
            icon.left_top(),
            icon.center_bottom() + vec2(0.0, 0.0),
            icon.right_top(),
        ],
        stroke,
    );
    painter.line(
        vec![
            icon.left_bottom() + vec2(0.0, -1.0),
            icon.right_bottom() + vec2(0.0, -1.0),
        ],
        Stroke::new(2.0, BLUE_TEXT),
    );
    painter.text(
        pos2(header.left() + 50.0, header.center().y),
        Align2::LEFT_CENTER,
        "SkylineVice",
        FontId::proportional(FONT_TITLE),
        TEXT,
    );
    let close = Rect::from_center_size(
        pos2(header.right() - 10.0 - TARGET / 2.0, header.center().y),
        Vec2::splat(TARGET),
    );
    let response = ui.interact(close, Id::new("sv-close"), Sense::click());
    paint_button(painter, close, response.is_pointer_button_down_on(), true);
    paint_glyph(painter, close, Glyph::Close, TEXT);
    controls.close = Some(close);
    response.clicked()
}

/// Three cells: what is happening right now. Tapping one opens its tab.
fn draw_strip(ui: &Ui, painter: &Painter, strip: Rect, state: &mut PanelState, view: &View<'_>) {
    let t = view.timing;
    let fps = t.fps.map_or("--".to_owned(), |v| format!("{v:.0}"));
    let frame_dot = match t.frame_ms {
        Some(ms) if ms > 33.4 => AMBER_DOT,
        Some(_) => BLUE,
        None => GREY_DOT,
    };
    let gpu = if view.gpu_timing_supported {
        ms(t.gpu_ms)
    } else {
        "n/a".to_owned()
    };
    let p = &view.stats.present;
    let (present_value, present_sub) = if p.width == 0 {
        ("--".to_owned(), "no output yet".to_owned())
    } else {
        (
            format!("{}×{}", p.width, p.height),
            format!("{} · {} images", p.mode.label(), p.image_count),
        )
    };
    let cells = [
        (
            Tab::Stats,
            "FRAMES / S",
            fps,
            format!("frame {}", ms(t.frame_ms)),
            frame_dot,
        ),
        (
            Tab::Stats,
            "GPU · CPU",
            format!("{gpu} · {}", ms(t.cpu_ms)),
            "milliseconds".to_owned(),
            if t.gpu_ms.is_some() { BLUE } else { GREY_DOT },
        ),
        (Tab::Stats, "PRESENT", present_value, present_sub, BLUE),
    ];
    let width = strip.width() / cells.len() as f32;
    for (index, (tab, label, value, sub, dot)) in cells.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            strip.min + vec2(width * index as f32, 0.0),
            vec2(width, strip.height()),
        );
        let response = ui.interact(rect, Id::new(("sv-cell", index)), Sense::click());
        if response.is_pointer_button_down_on() {
            painter.rect_filled(rect.shrink(1.0), 0.0, BUTTON);
        }
        if index > 0 {
            painter.vline(rect.left(), rect.y_range(), Stroke::new(1.0, LINE));
        }
        let left = rect.left() + 14.0;
        let clip = painter.with_clip_rect(rect.shrink2(vec2(6.0, 0.0)));
        clip.text(
            pos2(left, rect.top() + 12.0),
            Align2::LEFT_TOP,
            label,
            FontId::proportional(FONT_CELL_LABEL),
            MUTED,
        );
        clip.text(
            pos2(left, rect.top() + 29.0),
            Align2::LEFT_TOP,
            &value,
            FontId::proportional(FONT_CELL_VALUE),
            TEXT,
        );
        clip.circle_filled(pos2(left + 4.0, rect.top() + 59.0), 4.0, dot);
        clip.text(
            pos2(left + 14.0, rect.top() + 59.0),
            Align2::LEFT_CENTER,
            &sub,
            FontId::proportional(12.0),
            MUTED,
        );
        if response.clicked() {
            state.tab = tab;
        }
    }
}

fn draw_rail(ui: &mut Ui, rail: Rect, state: &mut PanelState, controls: &mut Controls) {
    ui.scope_builder(UiBuilder::new().max_rect(rail), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("sv-tab-rail")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add_space(10.0);
                for (index, tab) in Tab::ALL.into_iter().enumerate() {
                    let (row, _) = ui.allocate_exact_size(vec2(74.0, 64.0), Sense::hover());
                    let rect = Rect::from_min_size(row.min + vec2(10.0, 0.0), vec2(64.0, 64.0));
                    let response =
                        ui.interact(rect, ui.id().with(("sv-tab", index)), Sense::click());
                    let painter = ui.painter();
                    let current = state.tab == tab;
                    if current {
                        painter.rect_filled(rect, CONTROL_RADIUS, TAB_ON);
                    } else if response.is_pointer_button_down_on() {
                        painter.rect_filled(rect, CONTROL_RADIUS, PRESSED);
                    }
                    let color = if current { Color32::WHITE } else { MUTED };
                    paint_tab_icon(
                        painter,
                        tab,
                        pos2(rect.center().x, rect.top() + 24.0),
                        color,
                    );
                    painter.text(
                        pos2(rect.center().x, rect.bottom() - 13.0),
                        Align2::CENTER_CENTER,
                        tab.label(),
                        FontId::proportional(FONT_TAB),
                        color,
                    );
                    controls.tabs[tab.index()] =
                        Some(rect.intersect(ui.clip_rect())).filter(|rect| rect.is_positive());
                    if response.has_focus() {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        state.tab = tab;
                    }
                }
            });
    });
}

fn paint_tab_icon(painter: &Painter, tab: Tab, c: Pos2, color: Color32) {
    let stroke = Stroke::new(2.0, color);
    match tab {
        // Three bars of different height.
        Tab::Stats => {
            for (i, h) in [8.0, 15.0, 11.0].into_iter().enumerate() {
                let x = c.x - 9.0 + i as f32 * 9.0;
                painter.line_segment([pos2(x, c.y + 9.0), pos2(x, c.y + 9.0 - h)], stroke);
            }
        }
        // A stopwatch.
        Tab::Startup => {
            painter.circle_stroke(c + vec2(0.0, 2.0), 9.0, stroke);
            painter.line_segment([c + vec2(0.0, 2.0), c + vec2(0.0, -4.0)], stroke);
            painter.line_segment([c + vec2(-3.0, -11.0), c + vec2(3.0, -11.0)], stroke);
        }
        // A stack of three slabs.
        Tab::Resources => {
            for dy in [-8.0, -1.0, 6.0] {
                painter.rect_stroke(
                    Rect::from_center_size(c + vec2(0.0, dy + 2.0), vec2(20.0, 5.0)),
                    2.0,
                    stroke,
                    StrokeKind::Middle,
                );
            }
        }
        // Down arrow into a tray.
        Tab::Streaming => {
            painter.line_segment([c + vec2(0.0, -10.0), c + vec2(0.0, 4.0)], stroke);
            painter.line(
                vec![
                    c + vec2(-6.0, -2.0),
                    c + vec2(0.0, 5.0),
                    c + vec2(6.0, -2.0),
                ],
                stroke,
            );
            painter.line(
                vec![
                    c + vec2(-10.0, 4.0),
                    c + vec2(-10.0, 10.0),
                    c + vec2(10.0, 10.0),
                    c + vec2(10.0, 4.0),
                ],
                stroke,
            );
        }
        // A pad: rounded body, two stick circles and a D-pad cross.
        Tab::Controls => {
            painter.rect_stroke(
                Rect::from_center_size(c + vec2(0.0, 1.0), vec2(26.0, 16.0)),
                7.0,
                stroke,
                StrokeKind::Middle,
            );
            painter.circle_filled(c + vec2(-5.0, 1.0), 2.5, color);
            painter.circle_filled(c + vec2(5.0, 1.0), 2.5, color);
            painter.line_segment([c + vec2(-9.0, -3.0), c + vec2(-9.0, -3.0)], stroke);
        }
        // Two sliders.
        Tab::Settings | Tab::Graphics => {
            for (dy, knob) in [(-5.0, -3.0), (5.0, 4.0)] {
                painter.line_segment([c + vec2(-10.0, dy), c + vec2(10.0, dy)], stroke);
                painter.circle_filled(c + vec2(knob, dy), 3.5, color);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Glyph {
    Minus,
    Plus,
    Close,
}

fn paint_button(painter: &Painter, rect: Rect, pressed: bool, enabled: bool) {
    painter.rect_filled(rect, CONTROL_RADIUS, if pressed { PRESSED } else { BUTTON });
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, if enabled { BUTTON_LINE } else { WELL_LINE }),
        StrokeKind::Inside,
    );
}

fn paint_glyph(painter: &Painter, rect: Rect, glyph: Glyph, color: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(2.0, color);
    match glyph {
        Glyph::Minus => {
            painter.line_segment([c - vec2(7.0, 0.0), c + vec2(7.0, 0.0)], stroke);
        }
        Glyph::Plus => {
            painter.line_segment([c - vec2(7.0, 0.0), c + vec2(7.0, 0.0)], stroke);
            painter.line_segment([c - vec2(0.0, 7.0), c + vec2(0.0, 7.0)], stroke);
        }
        Glyph::Close => {
            painter.line_segment([c - vec2(7.0, 7.0), c + vec2(7.0, 7.0)], stroke);
            painter.line_segment([c + vec2(-7.0, 7.0), c + vec2(7.0, -7.0)], stroke);
        }
    }
}

// ---- tabs ---------------------------------------------------------------------------------

fn stats_tab(ui: &mut Ui, settings: &Settings, view: &View<'_>) {
    let t = view.timing;
    heading(ui, "Frame timing");
    value_row(
        ui,
        "Frames per second",
        "from frame start to frame start",
        &opt(t.fps, 1, ""),
    );
    value_row(
        ui,
        "Frame time",
        "average over the last half second",
        &ms(t.frame_ms),
    );
    value_row(
        ui,
        "CPU frame time",
        "title recording, begin to submit",
        &ms(t.cpu_ms),
    );
    if !settings.basics.gpu_timing {
        value_row(
            ui,
            "GPU frame time",
            "timestamp queries are off in Settings",
            "off",
        );
    } else if !view.gpu_timing_supported {
        value_row(
            ui,
            "GPU frame time",
            "this queue has no timestamp support",
            "n/a",
        );
    } else {
        value_row(
            ui,
            "GPU frame time",
            "timestamp queries, read back a frame late",
            &ms(t.gpu_ms),
        );
    }
    value_row(
        ui,
        "Worst frame",
        "slowest frame in the window",
        &ms(t.worst_ms),
    );
    value_row(
        ui,
        "1% low",
        "mean of the slowest 1% of recent frames",
        &opt(t.one_percent_low_fps(), 0, " fps"),
    );
    if settings.basics.frame_graph {
        frame_graph(ui, view);
    }
    heading(ui, "Present");
    let p = &view.stats.present;
    if p.width == 0 {
        note(ui, "The title has not created an output yet.", MUTED);
        return;
    }
    value_row(
        ui,
        "Resolution",
        "swapchain extent",
        &format!("{}×{}", p.width, p.height),
    );
    value_row(ui, "Present mode", "", p.mode.label());
    value_row(ui, "Swapchain images", "", &p.image_count.to_string());
    if !p.format.is_empty() {
        value_row(ui, "Format", "", &p.format);
    }
    if p.refresh_hz > 0.0 {
        value_row(
            ui,
            "Display refresh",
            "",
            &format!("{:.1} Hz", p.refresh_hz),
        );
    }
}

fn startup_tab(ui: &mut Ui, view: &View<'_>) {
    let Some(s) = &view.stats.startup else {
        note(
            ui,
            "The title has not reported startup progress yet.",
            MUTED,
        );
        return;
    };
    heading(ui, "Startup groups");
    let done = s.total_jobs.saturating_sub(s.pending_jobs);
    let fraction = if s.complete {
        1.0
    } else if s.total_jobs == 0 {
        0.0
    } else {
        done as f32 / s.total_jobs as f32
    };
    progress_bar(
        ui,
        fraction,
        &if s.complete {
            "complete".to_owned()
        } else {
            format!("{} pending of {}", s.pending_jobs, s.total_jobs)
        },
    );
    if s.complete {
        chip(ui, "Done", "Every startup group has finished.", GOOD);
    } else {
        chip(
            ui,
            "Running",
            "Startup groups are still being worked off.",
            AMBER,
        );
    }
    value_row(
        ui,
        "Jobs pending",
        "startup-group jobs not yet retired",
        &s.pending_jobs.to_string(),
    );
    value_row(ui, "Jobs total", "", &s.total_jobs.to_string());
    heading(ui, "Native producers");
    value_row(
        ui,
        "Producers hit",
        "distinct native replacements that ran",
        &s.native_producers_hit.to_string(),
    );
    ui.label(
        RichText::new("Last native producer")
            .size(FONT_ROW)
            .color(TEXT),
    );
    let text = if s.last_native_producer.is_empty() {
        "none yet"
    } else {
        s.last_native_producer.as_str()
    };
    well_text(ui, text);
}

fn resources_tab(ui: &mut Ui, view: &View<'_>) {
    let mut owners: Vec<_> = view.stats.resources.iter().collect();
    if owners.is_empty() {
        note(ui, "No native resource owners reported yet.", MUTED);
        return;
    }
    owners.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.owner.cmp(&b.owner)));
    let total_bytes: u64 = owners.iter().map(|o| o.bytes).sum();
    let total_count: u64 = owners.iter().map(|o| o.count).sum();
    heading(ui, "Native resources by owner");
    for owner in &owners {
        let share = if total_bytes == 0 {
            0.0
        } else {
            owner.bytes as f32 / total_bytes as f32
        };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(&owner.owner).size(FONT_ROW).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format_bytes(owner.bytes))
                            .monospace()
                            .size(FONT_MONO)
                            .color(TEXT),
                    );
                });
            });
            note(ui, format!("{} objects", owner.count), MUTED);
            share_bar(ui, share);
        });
        separator(ui);
    }
    value_row(
        ui,
        "Total",
        &format!("{total_count} objects"),
        &format_bytes(total_bytes),
    );
}

fn streaming_tab(ui: &mut Ui, view: &View<'_>) {
    let Some(s) = &view.stats.streaming else {
        note(
            ui,
            "The native streaming producer has not reported yet.",
            MUTED,
        );
        return;
    };
    if s.missed_deadlines != 0 {
        banner(
            ui,
            &format!("{} missed first-use deadlines", s.missed_deadlines),
            "Data reached the engine after the first frame that needed it.",
        );
    }
    heading(ui, "Requests");
    value_row(
        ui,
        "Pending",
        "queued, not yet submitted",
        &s.pending_requests.to_string(),
    );
    value_row(
        ui,
        "In flight",
        "submitted to the I/O ports",
        &s.inflight_requests.to_string(),
    );
    heading(ui, "Traffic");
    value_row(
        ui,
        "Read from archives",
        "since start",
        &format_bytes(s.bytes_read_total),
    );
    value_row(
        ui,
        "Uploaded to the GPU",
        "since start",
        &format_bytes(s.bytes_uploaded_total),
    );
    heading(ui, "First-use delay");
    value_row(
        ui,
        "p99",
        "file completion to first use",
        &opt(s.p99_first_use_ms, 2, " ms"),
    );
    value_row(ui, "Missed deadlines", "", &s.missed_deadlines.to_string());
}

/// Returns whether anything changed.
fn settings_tab(ui: &mut Ui, settings: &mut Settings, view: &View<'_>) -> bool {
    let mut changed = false;
    heading(ui, "FPS overlay");
    changed |= toggle(
        ui,
        "Show FPS overlay",
        "A compact counter while the panel is closed.",
        &mut settings.basics.hud,
    );
    changed |= pick(
        ui,
        "hud-detail",
        "Detail",
        HudDetail::ALL,
        &mut settings.basics.hud_detail,
        |c| c.label(),
    );
    changed |= pick(
        ui,
        "hud-corner",
        "Corner",
        Corner::ALL,
        &mut settings.basics.hud_corner,
        |c| c.label(),
    );
    changed |= slider(
        ui,
        "Background opacity",
        &mut settings.basics.hud_opacity,
        0.2..=1.0,
        2,
    );
    heading(ui, "Measurement");
    ui.add_enabled_ui(view.gpu_timing_supported, |ui| {
        changed |= toggle(
            ui,
            "GPU frame timing",
            if view.gpu_timing_supported {
                "Vulkan timestamp queries. Off records and reads none."
            } else {
                "This queue has no timestamp support."
            },
            &mut settings.basics.gpu_timing,
        );
    });
    changed |= toggle(
        ui,
        "Frame graph",
        "Frame-time history in the Stats tab.",
        &mut settings.basics.frame_graph,
    );
    changed |= toggle(
        ui,
        "Startup hint",
        "Show how to open this panel when the title starts.",
        &mut settings.basics.startup_hint,
    );
    heading(ui, "Panel");
    changed |= pick(
        ui,
        "panel-size",
        "Size",
        PanelSize::ALL,
        &mut settings.basics.panel_size,
        |c| c.label(),
    );
    changed |= pick(
        ui,
        "panel-side",
        "Side",
        Side::ALL,
        &mut settings.basics.panel_side,
        |c| c.label(),
    );

    if !settings.custom().is_empty() {
        heading(ui, "Title options");
        note(
            ui,
            "Options described by the title's own subsystems. Each applies while it runs unless it says otherwise.",
            MUTED,
        );
        let mut edits = Vec::new();
        for (index, option) in settings.custom().iter().enumerate() {
            let detail = if option.restart {
                Some(("Applies at next start".to_owned(), BLUE_TEXT))
            } else if option.detail.is_empty() {
                None
            } else {
                Some((option.detail.clone(), MUTED))
            };
            match option.kind {
                CustomKind::Toggle => {
                    let (tapped, _) = switch_row(
                        ui,
                        ("custom", index),
                        &option.label,
                        detail,
                        option.value != 0,
                        true,
                    );
                    if tapped {
                        edits.push((index, i32::from(option.value == 0)));
                    }
                }
                CustomKind::Number {
                    minimum,
                    maximum,
                    step,
                    divisor,
                } => {
                    ui.label(RichText::new(&option.label).size(FONT_ROW).color(TEXT));
                    if let Some((text, color)) = detail {
                        note(ui, text, color);
                    }
                    let digits = decimals(divisor);
                    if let Some(value) = stepper(
                        ui,
                        ("custom-number", index),
                        option.value,
                        [minimum, maximum, step],
                        |v| format!("{:.digits$}", f64::from(v) / f64::from(divisor)),
                    ) {
                        edits.push((index, value));
                    }
                }
            }
            separator(ui);
        }
        for (index, value) in edits {
            settings.edit_custom(index, value);
        }
    }
    ui.add_space(4.0);
    let (reset, _) = button_row(ui, "Reset overlay settings");
    if reset {
        settings.reset_basics();
        changed = true;
    }
    note(ui, "Saved next to the executable on every change.", MUTED);
    changed
}

// ---- widgets ------------------------------------------------------------------------------

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text)
            .size(FONT_HEADING)
            .strong()
            .color(SECTION),
    );
}

fn note(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    ui.add(Label::new(RichText::new(text.into()).size(FONT_NOTE).color(color)).wrap());
}

fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

/// Label and detail on the left, a monospace value on the right.
fn value_row(ui: &mut Ui, label: &str, detail: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(FONT_ROW).color(TEXT));
            if !detail.is_empty() {
                note(ui, detail, MUTED);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Clear of the overlaid scroll bar.
            ui.add_space(12.0);
            ui.label(RichText::new(value).monospace().size(FONT_MONO).color(TEXT));
        });
    });
    separator(ui);
}

fn well_text(ui: &mut Ui, text: &str) {
    let width = ui.available_width();
    let galley = ui
        .painter()
        .layout(text.to_owned(), FontId::monospace(13.0), TEXT, width - 24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y + 24.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(12.0, 12.0), galley, TEXT);
}

fn progress_bar(ui: &mut Ui, fraction: f32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(4.0);
    let fill = Rect::from_min_size(
        inner.min,
        vec2(
            (inner.width() * fraction.clamp(0.0, 1.0)).max(0.0),
            inner.height(),
        ),
    );
    if fill.width() > 1.0 {
        painter.rect_filled(fill, 9.0, SELECTED);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(13.5),
        Color32::WHITE,
    );
}

/// A thin proportional bar under a resource row.
fn share_bar(ui: &mut Ui, share: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, WELL);
    let fill = Rect::from_min_size(
        rect.min,
        vec2(rect.width() * share.clamp(0.0, 1.0), rect.height()),
    );
    if fill.width() > 0.5 {
        painter.rect_filled(fill, 3.0, SWITCH_ON);
    }
}

fn chip(ui: &mut Ui, tag: &str, text: &str, color: Color32) {
    ui.horizontal_wrapped(|ui| {
        let galley = ui
            .painter()
            .layout_no_wrap(tag.to_owned(), FontId::proportional(12.0), color);
        let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(18.0, 8.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, 11.0, Color32::from_black_alpha(120));
        ui.painter()
            .rect_stroke(rect, 11.0, Stroke::new(1.0, color), StrokeKind::Inside);
        ui.painter()
            .galley(rect.min + vec2(9.0, 4.0), galley, color);
        ui.label(RichText::new(text).size(FONT_NOTE).color(color));
    });
}

fn banner(ui: &mut Ui, title: &str, detail: &str) {
    egui::Frame::new()
        .fill(WARN_FILL)
        .stroke(Stroke::new(1.0, WARN_LINE))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new(title).size(14.5).strong().color(AMBER_TEXT));
            ui.add(
                Label::new(
                    RichText::new(detail)
                        .size(FONT_NOTE)
                        .color(Color32::from_rgb(0xe8, 0xd6, 0xab)),
                )
                .wrap(),
            );
        });
}

fn frame_graph(ui: &mut Ui, view: &View<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    let frames = &view.timing.interval_history;
    if frames.len() < 2 {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "collecting frames…",
            FontId::proportional(FONT_NOTE),
            MUTED,
        );
        return;
    }
    let inner = rect.shrink2(vec2(10.0, 10.0));
    let peak = frames.iter().copied().fold(0.0_f32, f32::max);
    let top = (peak * 1.1).max(33.4);
    let plot = |history: &std::collections::VecDeque<f32>, color: Color32| {
        let n = super::model::HISTORY as f32 - 1.0;
        let offset = super::model::HISTORY - history.len();
        let points: Vec<Pos2> = history
            .iter()
            .enumerate()
            .map(|(i, ms)| {
                pos2(
                    inner.left() + (i + offset) as f32 / n * inner.width(),
                    inner.bottom() - (ms / top).clamp(0.0, 1.0) * inner.height(),
                )
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(1.6, color)));
    };
    let y60 = inner.bottom() - 16.67 / top * inner.height();
    painter.hline(inner.x_range(), y60, Stroke::new(1.0, LINE));
    painter.text(
        pos2(inner.left(), y60 - 1.0),
        Align2::LEFT_BOTTOM,
        "60 fps",
        FontId::monospace(10.0),
        DISABLED,
    );
    plot(frames, BLUE);
    if !view.timing.gpu_history.is_empty() && view.gpu_timing_supported {
        plot(&view.timing.gpu_history, AMBER_DOT);
    }
    painter.text(
        rect.right_top() + vec2(-10.0, 6.0),
        Align2::RIGHT_TOP,
        format!("blue frame · amber GPU · top {top:.0} ms"),
        FontId::proportional(10.5),
        MUTED,
    );
}

/// A full-width row with a title, an optional detail line and a switch. The whole row is the
/// target. Returns whether it was tapped and the row.
fn switch_row(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    title: &str,
    detail: Option<(String, Color32)>,
    on: bool,
    enabled: bool,
) -> (bool, Rect) {
    let enabled = enabled && ui.is_enabled();
    let text_width = (ui.available_width() - 56.0 - 14.0).max(80.0);
    let inner = ui.horizontal(|ui| {
        ui.set_min_height(56.0);
        ui.vertical(|ui| {
            ui.set_width(text_width);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(
                Label::new(RichText::new(title).size(FONT_ROW).color(if enabled {
                    TEXT
                } else {
                    DISABLED
                }))
                .wrap(),
            );
            if let Some((text, color)) = detail {
                if !text.is_empty() {
                    ui.add(Label::new(RichText::new(text).size(FONT_NOTE).color(color)).wrap());
                }
            }
        });
        ui.allocate_exact_size(vec2(56.0, 34.0), Sense::hover()).0
    });
    let row = inner.response.rect;
    let response = ui.interact(
        row,
        ui.id().with(salt),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter();
    if enabled && response.is_pointer_button_down_on() {
        painter.rect_filled(row.expand(4.0), 10.0, Color32::from_white_alpha(8));
    }
    let switch = inner.inner;
    let track = if on && enabled {
        SWITCH_ON
    } else if on {
        SELECTED_DIM
    } else {
        SWITCH_OFF
    };
    painter.rect_filled(switch, 17.0, track);
    let knob_x = if on {
        switch.right() - 17.0
    } else {
        switch.left() + 17.0
    };
    painter.circle_filled(
        pos2(knob_x, switch.center().y),
        13.0,
        if !enabled {
            DISABLED
        } else if on {
            Color32::WHITE
        } else {
            KNOB
        },
    );
    (enabled && response.clicked(), row)
}

/// A switch row bound to a bool. Returns whether it changed.
fn toggle(ui: &mut Ui, title: &str, detail: &str, value: &mut bool) -> bool {
    let detail = (!detail.is_empty()).then(|| (detail.to_owned(), MUTED));
    let (tapped, _) = switch_row(ui, title, title, detail, *value, true);
    if tapped {
        *value = !*value;
    }
    separator(ui);
    tapped
}

/// A segmented choice in a well (the look RSF uses for choices). Returns whether it changed.
fn pick<T: Copy + PartialEq>(
    ui: &mut Ui,
    salt: &str,
    title: &str,
    choices: &[T],
    value: &mut T,
    label: impl Fn(T) -> &'static str,
) -> bool {
    ui.label(RichText::new(title).size(FONT_ROW).color(TEXT));
    let (pad, gap) = (4.0, 4.0);
    let width = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(vec2(width, pad * 2.0 + TARGET), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(outer, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        outer,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    let n = choices.len();
    let cell = (width - pad * 2.0 - gap * (n - 1) as f32) / n as f32;
    let mut picked = None;
    for (index, choice) in choices.iter().copied().enumerate() {
        let rect = Rect::from_min_size(
            outer.min + vec2(pad + index as f32 * (cell + gap), pad),
            vec2(cell, TARGET),
        );
        let response = ui.interact(rect, ui.id().with((salt, index)), Sense::click());
        let chosen = choice == *value;
        let down = response.is_pointer_button_down_on();
        let (fill, text) = if chosen {
            (SELECTED, Color32::WHITE)
        } else if down {
            (PRESSED, TEXT)
        } else {
            (Color32::TRANSPARENT, Color32::from_rgb(0xd2, 0xd7, 0xde))
        };
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, 9.0, fill);
        }
        painter.with_clip_rect(rect).text(
            rect.center(),
            Align2::CENTER_CENTER,
            label(choice),
            FontId::proportional(14.5),
            text,
        );
        if response.clicked() {
            picked = Some(choice);
        }
    }
    match picked {
        Some(choice) if choice != *value => {
            *value = choice;
            true
        }
        _ => false,
    }
}

/// `[−] value [+]`. Returns the new value when a button was tapped.
fn stepper(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    value: i32,
    [minimum, maximum, step]: [i32; 3],
    text: impl Fn(i32) -> String,
) -> Option<i32> {
    let id = ui.id().with(salt);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::hover());
    let minus = Rect::from_min_size(row.min, Vec2::splat(TARGET));
    let plus = Rect::from_min_size(pos2(row.right() - TARGET, row.top()), Vec2::splat(TARGET));
    let value_box = Rect::from_min_max(
        pos2(minus.right() + 8.0, row.top()),
        pos2(plus.left() - 8.0, row.bottom()),
    );
    let can = [value > minimum, value < maximum];
    let sense = |allowed: bool| {
        if allowed {
            Sense::click()
        } else {
            Sense::hover()
        }
    };
    let down = ui.interact(minus, id.with("down"), sense(can[0]));
    let up = ui.interact(plus, id.with("up"), sense(can[1]));
    let painter = ui.painter();
    for (rect, response, glyph, allowed) in [
        (minus, &down, Glyph::Minus, can[0]),
        (plus, &up, Glyph::Plus, can[1]),
    ] {
        paint_button(
            painter,
            rect,
            allowed && response.is_pointer_button_down_on(),
            allowed,
        );
        paint_glyph(painter, rect, glyph, if allowed { TEXT } else { DISABLED });
    }
    painter.rect_filled(value_box, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        value_box,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    painter.text(
        value_box.center(),
        Align2::CENTER_CENTER,
        text(value),
        FontId::monospace(16.0),
        TEXT,
    );
    if down.clicked() && can[0] {
        Some((value - step).max(minimum))
    } else if up.clicked() && can[1] {
        Some((value + step).min(maximum))
    } else {
        None
    }
}

/// Title and value, then `[−] slider [+]`. Returns whether the value changed.
fn slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    digits: usize,
) -> bool {
    let id = ui.id().with(label);
    let (low, high) = (*range.start(), *range.end());
    let step = (high - low) / 16.0;
    let header = ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(14.0).strong().color(SECTION));
        ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover())
            .0
    });
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::hover());
    let minus = Rect::from_min_size(row.min, Vec2::splat(TARGET));
    let plus = Rect::from_min_size(pos2(row.right() - TARGET, row.top()), Vec2::splat(TARGET));
    let track = Rect::from_min_max(
        pos2(minus.right() + 12.0, row.top()),
        pos2(plus.left() - 12.0, row.bottom()),
    );
    let down = ui.interact(minus, id.with("down"), Sense::click());
    let up = ui.interact(plus, id.with("up"), Sense::click());
    let before = *value;
    if down.clicked() {
        *value = (*value - step).max(low);
    }
    if up.clicked() {
        *value = (*value + step).min(high);
    }
    ui.scope_builder(UiBuilder::new().max_rect(track), |ui| {
        ui.spacing_mut().slider_width = track.width();
        ui.spacing_mut().interact_size.y = TARGET;
        ui.add(
            egui::Slider::new(value, range)
                .show_value(false)
                .trailing_fill(true),
        );
    });
    let painter = ui.painter();
    painter.text(
        header.inner.right_center(),
        Align2::RIGHT_CENTER,
        format!("{:.digits$}", *value),
        FontId::monospace(FONT_MONO),
        TEXT,
    );
    for (rect, response, glyph) in [(minus, &down, Glyph::Minus), (plus, &up, Glyph::Plus)] {
        paint_button(painter, rect, response.is_pointer_button_down_on(), true);
        paint_glyph(painter, rect, glyph, TEXT);
    }
    (*value - before).abs() > f32::EPSILON
}

fn button_row(ui: &mut Ui, text: &str) -> (bool, Rect) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::hover());
    let response = ui.interact(rect, ui.id().with(text), Sense::click());
    let painter = ui.painter();
    paint_button(painter, rect, response.is_pointer_button_down_on(), true);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(14.5),
        TEXT,
    );
    (response.clicked(), rect)
}

fn decimals(divisor: u32) -> usize {
    let mut digits = 0;
    let mut d = divisor.max(1);
    while d >= 10 {
        d /= 10;
        digits += 1;
    }
    digits
}

fn opt(value: Option<f32>, decimals: usize, unit: &str) -> String {
    value.map_or_else(|| "--".to_owned(), |v| format!("{v:.decimals$}{unit}"))
}

fn ms(value: Option<f32>) -> String {
    opt(value, 2, " ms")
}

// ---- always-on overlays ---------------------------------------------------------------------

/// The compact FPS overlay: a translucent black card of monospace key/value rows.
pub(crate) fn hud(ctx: &Context, settings: &Settings, view: &View<'_>) {
    let b = &settings.basics;
    let (anchor, offset) = match b.hud_corner {
        Corner::TopRight => (Align2::RIGHT_TOP, vec2(-14.0, 14.0)),
        Corner::TopLeft => (Align2::LEFT_TOP, vec2(14.0, 14.0)),
        Corner::BottomRight => (Align2::RIGHT_BOTTOM, vec2(-14.0, -14.0)),
        Corner::BottomLeft => (Align2::LEFT_BOTTOM, vec2(14.0, -14.0)),
    };
    let t = view.timing;
    let mut rows: Vec<(&str, String)> = vec![("FPS", opt(t.fps, 1, "")), ("Frame", ms(t.frame_ms))];
    if b.hud_detail == HudDetail::Detailed {
        rows.push(("CPU", ms(t.cpu_ms)));
        if b.gpu_timing && view.gpu_timing_supported {
            rows.push(("GPU", ms(t.gpu_ms)));
        }
        let p = &view.stats.present;
        if p.width != 0 {
            rows.push((
                "Output",
                format!("{}×{} {}", p.width, p.height, p.mode.label()),
            ));
        }
        if let Some(s) = &view.stats.startup {
            if !s.complete {
                rows.push(("Startup", format!("{} pending", s.pending_jobs)));
            }
        }
    }
    let alpha = (b.hud_opacity.clamp(0.0, 1.0) * 255.0) as u8;
    egui::Area::new(Id::new("sv-hud"))
        .anchor(anchor, offset)
        .interactable(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(alpha))
                .corner_radius(10.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    egui::Grid::new("sv-hud-grid")
                        .num_columns(2)
                        .spacing(vec2(16.0, 3.0))
                        .show(ui, |ui| {
                            for (key, value) in &rows {
                                ui.label(RichText::new(*key).monospace().size(13.0).color(MUTED));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(value).monospace().size(13.0).color(TEXT),
                                        );
                                    },
                                );
                                ui.end_row();
                            }
                        });
                });
        });
}

/// The startup hint: a rounded black badge that fades out.
pub(crate) fn startup_hint(ctx: &Context, text: &str, alpha: f32) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::new("sv-startup-hint"),
    ));
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(18.0),
        Color32::WHITE.gamma_multiply(alpha),
    );
    let position = pos2(24.0, 24.0);
    let rect = Rect::from_min_size(position, galley.size() + vec2(24.0, 16.0));
    painter.rect_filled(
        rect,
        6.0,
        Color32::from_black_alpha(200).gamma_multiply(alpha),
    );
    painter.galley(
        position + vec2(12.0, 8.0),
        galley,
        Color32::WHITE.gamma_multiply(alpha),
    );
}

/// A pointer for the open panel; the title hides the system cursor.
pub(crate) fn cursor(ctx: &Context, position: Pos2) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::new("sv-cursor"),
    ));
    // Convex triangle: egui tessellates concave paths poorly.
    painter.add(egui::Shape::convex_polygon(
        vec![
            position,
            position + vec2(0.0, 17.0),
            position + vec2(12.0, 12.0),
        ],
        Color32::WHITE,
        Stroke::new(1.0, Color32::BLACK),
    ));
}
