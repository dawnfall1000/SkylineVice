//! The Controls page: devices, live raw/remapped visualiser, binding capture, profile editing,
//! all navigable with the controller itself.
//!
//! Own file by design: the panel only registers [`Page`] in its tab list and calls [`show`].
//! The page edits a [`SharedRemap`] (the same handle sv-input publishes through), so every
//! change applies live. Visual style follows the rest of the sheet (`theme`).
//!
//! ## Controller navigation
//! [`PadNav`] turns the raw pad state (D-pad or left stick, Cross, Circle, L1/R1) into
//! [`NavEvent`]s. While the overlay is closed nothing is read; while it is open the remap gate
//! keeps the game's pad neutral, so these presses never reach the title.

use std::sync::Arc;

use egui::{
    Align2, Color32, FontId, Id, Label, Painter, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use sv_input_remap::kbm::{self, KbmProfile, KbmTarget, MouseStick, StickDir};
use sv_input_remap::transform::axis_to_f32;
use sv_input_remap::{
    DeviceClass, DeviceSnapshot, Lightbar, PadSample, Profile, ProfileSet, Scope, SharedRemap, btn,
};

use super::input::InputEvent;
use super::theme::*;

pub const CAPTURE_TIMEOUT_SECONDS: f64 = 6.0;
const RESET_CONFIRM_SECONDS: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavEvent {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    TabPrev,
    TabNext,
}

/// Everything the page needs from the overlay for one frame.
#[derive(Default)]
pub struct Feed {
    pub remap: Option<Arc<SharedRemap>>,
    pub snapshot: Vec<DeviceSnapshot>,
    pub nav: Vec<NavEvent>,
    /// SDL scancodes pressed this frame (keyboard, while the overlay is open).
    pub keys: Vec<u32>,
    /// Mouse buttons pressed this frame, 1 left, 2 right, 3 middle.
    pub mouse_downs: Vec<u8>,
}

/// Build one frame's feed: device snapshot, controller navigation and the key/mouse presses
/// the Controls page captures.
pub fn build_feed(
    remap: &Arc<SharedRemap>,
    nav: &mut PadNav,
    now: f64,
    events: &[InputEvent],
) -> Feed {
    let snapshot = remap.snapshot();
    let nav = nav.update(now, &snapshot);
    let mut feed = Feed {
        remap: Some(Arc::clone(remap)),
        snapshot,
        nav,
        ..Feed::default()
    };
    for event in events {
        match *event {
            InputEvent::Key { scancode: Some(code), pressed: true, repeat: false, .. } => feed.keys.push(code),
            InputEvent::Button {
                button,
                pressed: true,
                ..
            } => feed.mouse_downs.push(match button {
                egui::PointerButton::Primary => 1,
                egui::PointerButton::Secondary => 2,
                egui::PointerButton::Middle => 3,
                _ => 4,
            }),
            _ => {}
        }
    }
    feed
}

// ---- controller navigation ---------------------------------------------------------------------

/// Edge and repeat detection on the raw pad state. Presses held when the overlay opened (the
/// open chord) are ignored until released.
#[derive(Default)]
pub struct PadNav {
    armed: bool,
    prev: u32,
    held_dir: Option<(NavEvent, f64)>,
}

const REPEAT_DELAY: f64 = 0.38;
const REPEAT_RATE: f64 = 0.09;

impl PadNav {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Union of the connected devices' raw state.
    fn union(snapshot: &[DeviceSnapshot]) -> (u32, f32, f32) {
        let mut buttons = 0;
        let (mut x, mut y) = (0.0f32, 0.0f32);
        for s in snapshot.iter().filter(|s| s.connected) {
            buttons |= s.raw.buttons & btn::ALL_MASK;
            for (a, b) in [
                (axis_to_f32(s.raw.lx), &mut x),
                (axis_to_f32(s.raw.ly), &mut y),
            ] {
                if a.abs() > b.abs() {
                    *b = a;
                }
            }
        }
        (buttons, x, y)
    }

    pub fn update(&mut self, now: f64, snapshot: &[DeviceSnapshot]) -> Vec<NavEvent> {
        let (buttons, sx, sy) = Self::union(snapshot);
        let stick_dir = if sy < -0.6 {
            btn::UP
        } else if sy > 0.6 {
            btn::DOWN
        } else if sx < -0.6 {
            btn::LEFT
        } else if sx > 0.6 {
            btn::RIGHT
        } else {
            0
        };
        let down = buttons | stick_dir;
        if !self.armed {
            if down == 0 {
                self.armed = true;
            }
            self.prev = down;
            return Vec::new();
        }
        let mut out = Vec::new();
        let pressed = down & !self.prev;
        for (bit, event) in [
            (btn::CROSS, NavEvent::Confirm),
            (btn::CIRCLE, NavEvent::Back),
            (btn::L1, NavEvent::TabPrev),
            (btn::R1, NavEvent::TabNext),
            (btn::UP, NavEvent::Up),
            (btn::DOWN, NavEvent::Down),
            (btn::LEFT, NavEvent::Left),
            (btn::RIGHT, NavEvent::Right),
        ] {
            if pressed & bit != 0 {
                out.push(event);
                if matches!(
                    event,
                    NavEvent::Up | NavEvent::Down | NavEvent::Left | NavEvent::Right
                ) {
                    self.held_dir = Some((event, now + REPEAT_DELAY));
                }
            }
        }
        // Auto-repeat for the direction that is still held.
        if let Some((event, due)) = self.held_dir {
            let bit = match event {
                NavEvent::Up => btn::UP,
                NavEvent::Down => btn::DOWN,
                NavEvent::Left => btn::LEFT,
                _ => btn::RIGHT,
            };
            if down & bit == 0 {
                self.held_dir = None;
            } else if now >= due && pressed & bit == 0 {
                out.push(event);
                self.held_dir = Some((event, now + REPEAT_RATE));
            }
        }
        self.prev = down;
        out
    }
}

// ---- page state --------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Port(usize),
    Kbm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeSel {
    Default,
    Class,
    Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureFor {
    /// Game button (pad profile).
    Output(u32),
    /// Keyboard+mouse target.
    Kbm(KbmTarget),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Capture {
    what: CaptureFor,
    started: f64,
    frame: u64,
    /// Buttons that were already down when capture started; ignored until released.
    ignore: u32,
    union: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureResult {
    Pad(u32),
    Key(u32),
    Mouse(u8),
    Cancel,
}

#[derive(Clone, Copy, Debug)]
struct SlotInfo {
    row: u32,
    col: u32,
    adjust: bool,
}

#[derive(Default)]
pub struct Page {
    target: Option<Target>,
    scope: Option<ScopeSel>,
    cursor: (u32, u32),
    slots_prev: Vec<SlotInfo>,
    slots: Vec<SlotInfo>,
    row: u32,
    moved: bool,
    confirm: bool,
    adjust: i32,
    capture: Option<Capture>,
    capture_result: Option<CaptureResult>,
    result_for: Option<CaptureFor>,
    edit_scope: Option<Scope>,
    reset_armed: Option<f64>,
    status: Option<(String, f64)>,
    frame: u64,
    now: f64,
    cancel_rect: Option<Rect>,
    back_requested: bool,
    /// Test and fixture hook: rows this frame, as `(label, rect)`.
    pub rows: Vec<(String, Rect)>,
    /// Duplicate bindings shown in the warning banners this frame.
    pub conflicts: usize,
}

#[derive(Default)]
pub struct PageOutcome {
    pub close: bool,
}

struct Hit {
    confirm: bool,
    adjust: i32,
}

impl Page {
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub fn target(&self) -> Option<Target> {
        self.target
    }

    pub fn select(&mut self, target: Target) {
        self.target = Some(target);
        self.capture = None;
    }

    fn begin(&mut self, ui: &Ui, feed: &Feed) {
        self.now = ui.input(|i| i.time);
        self.frame += 1;
        self.slots_prev = std::mem::take(&mut self.slots);
        self.row = 0;
        self.rows.clear();
        self.moved = false;
        self.confirm = false;
        self.adjust = 0;
        self.back_requested = false;
        self.capture_result = None;

        if self
            .reset_armed
            .is_some_and(|t| self.now - t > RESET_CONFIRM_SECONDS)
        {
            self.reset_armed = None;
        }
        if self
            .status
            .as_ref()
            .is_some_and(|(_, t)| self.now - t > 5.0)
        {
            self.status = None;
        }

        // Capture owns the pad and keyboard while it runs; navigation is suspended.
        if let Some(mut capture) = self.capture {
            let mut result = None;
            let snapshot = match self.target {
                Some(Target::Port(p)) => feed.snapshot.get(p),
                _ => None,
            };
            if feed.keys.contains(&kbm::sc::ESCAPE) {
                result = Some(CaptureResult::Cancel);
            } else if matches!(capture.what, CaptureFor::Kbm(_)) {
                if let Some(key) = feed
                    .keys
                    .iter()
                    .copied()
                    .find(|k| !kbm::is_reserved_key(*k))
                {
                    result = Some(CaptureResult::Key(key));
                } else if capture.frame < self.frame {
                    let over_cancel = self
                        .cancel_rect
                        .zip(ui.input(|i| i.pointer.interact_pos()))
                        .is_some_and(|(r, p)| r.contains(p));
                    if let (Some(button), false) = (feed.mouse_downs.first(), over_cancel) {
                        result = Some(CaptureResult::Mouse(*button));
                    }
                }
            } else if let Some(s) = snapshot.filter(|s| s.connected) {
                let down = pad_bits(&s.raw);
                capture.ignore &= down;
                let live = down & !capture.ignore;
                capture.union |= live;
                if capture.union & btn::OVERLAY_CHORD == btn::OVERLAY_CHORD {
                    result = Some(CaptureResult::Cancel);
                } else if capture.union != 0 && live == 0 {
                    result = Some(CaptureResult::Pad(capture.union));
                }
            }
            if result.is_none() && self.now - capture.started > CAPTURE_TIMEOUT_SECONDS {
                result = Some(CaptureResult::Cancel);
            }
            self.capture = if result.is_some() {
                None
            } else {
                Some(capture)
            };
            self.result_for = result.map(|_| capture.what);
            self.capture_result = result;
            return;
        }

        for event in &feed.nav {
            match event {
                NavEvent::Up | NavEvent::Down => self.move_cursor(*event),
                NavEvent::Left | NavEvent::Right => {
                    let on_adjust = self.slot_at(self.cursor).is_some_and(|s| s.adjust);
                    if on_adjust {
                        self.adjust += if *event == NavEvent::Left { -1 } else { 1 };
                    } else {
                        self.move_cursor(*event);
                    }
                }
                NavEvent::Confirm => self.confirm = true,
                NavEvent::Back => self.back_requested = true,
                NavEvent::TabPrev | NavEvent::TabNext => {}
            }
        }
    }

    fn slot_at(&self, at: (u32, u32)) -> Option<SlotInfo> {
        self.slots_prev
            .iter()
            .copied()
            .find(|s| (s.row, s.col) == at)
    }

    fn move_cursor(&mut self, event: NavEvent) {
        let (row, col) = self.cursor;
        let slots = &self.slots_prev;
        if slots.is_empty() {
            return;
        }
        if self.slot_at(self.cursor).is_none() {
            let first = slots.iter().min_by_key(|s| (s.row, s.col)).copied();
            if let Some(s) = first {
                self.cursor = (s.row, s.col);
                self.moved = true;
            }
            return;
        }
        let next = match event {
            NavEvent::Up | NavEvent::Down => {
                let want = |s: &SlotInfo| {
                    if event == NavEvent::Up {
                        s.row < row
                    } else {
                        s.row > row
                    }
                };
                let target_row = if event == NavEvent::Up {
                    slots.iter().filter(|s| want(s)).map(|s| s.row).max()
                } else {
                    slots.iter().filter(|s| want(s)).map(|s| s.row).min()
                };
                target_row.and_then(|r| {
                    slots
                        .iter()
                        .filter(|s| s.row == r)
                        .min_by_key(|s| (i64::from(s.col) - i64::from(col)).abs())
                        .copied()
                })
            }
            NavEvent::Left => slots
                .iter()
                .filter(|s| s.row == row && s.col < col)
                .max_by_key(|s| s.col)
                .copied(),
            _ => slots
                .iter()
                .filter(|s| s.row == row && s.col > col)
                .min_by_key(|s| s.col)
                .copied(),
        };
        if let Some(s) = next {
            self.cursor = (s.row, s.col);
            self.moved = true;
        }
    }

    fn next_row(&mut self) {
        self.row += 1;
    }

    /// Register a focusable control in the current row and report its pad/keyboard state. Draws
    /// the focus ring.
    fn slot(&mut self, ui: &Ui, rect: Rect, col: u32, adjust: bool) -> Hit {
        self.slots.push(SlotInfo {
            row: self.row,
            col,
            adjust,
        });
        let focused = self.cursor == (self.row, col) && self.capture.is_none();
        let mut hit = Hit {
            confirm: false,
            adjust: 0,
        };
        if focused {
            if self.confirm {
                self.confirm = false;
                hit.confirm = true;
            }
            if adjust && self.adjust != 0 {
                hit.adjust = std::mem::take(&mut self.adjust);
            }
            ui.painter().rect_stroke(
                rect.expand(2.0),
                CONTROL_RADIUS + 2.0,
                Stroke::new(2.0, BLUE_TEXT),
                StrokeKind::Outside,
            );
            if self.moved {
                ui.scroll_to_rect(rect.expand(10.0), None);
            }
        }
        hit
    }

    /// Hook for the headless driver (rows are per frame; nothing to carry over).
    pub fn frame_done(&mut self) {}

    pub fn status_text(&self) -> Option<String> {
        self.status.as_ref().map(|(t, _)| t.clone())
    }

    fn tell(&mut self, text: impl Into<String>) {
        self.status = Some((text.into(), self.now));
    }
}

fn pad_bits(raw: &PadSample) -> u32 {
    let mut bits = raw.buttons & btn::ALL_MASK;
    if raw.l2 >= 128 {
        bits |= btn::L2;
    }
    if raw.r2 >= 128 {
        bits |= btn::R2;
    }
    bits
}

// ---- the page ----------------------------------------------------------------------------------

pub(crate) fn show(ui: &mut Ui, page: &mut Page, feed: &Feed) -> PageOutcome {
    page.begin(ui, feed);
    // Clear of the overlaid scroll bar.
    ui.set_max_width((ui.available_width() - 14.0).max(100.0));
    let mut outcome = PageOutcome::default();
    let Some(remap) = feed.remap.clone() else {
        note(
            ui,
            "No input owner is attached to the overlay, so there is nothing to remap.",
            MUTED,
        );
        return outcome;
    };
    let set = remap.current();

    if page.back_requested {
        outcome.close = true;
    }

    // Default selection: the first connected pad, else the keyboard.
    if page.target.is_none() {
        page.target = Some(
            feed.snapshot
                .iter()
                .find(|s| s.connected && s.info.class != DeviceClass::KeyboardMouse)
                .map_or(Target::Kbm, |s| Target::Port(s.port)),
        );
    }

    if let Some(capture) = page.capture {
        capture_banner(ui, page, capture, &set);
    }

    device_list(ui, page, feed, &set);

    let target = page.target.unwrap_or(Target::Kbm);
    match target {
        Target::Port(port) => {
            let snap = feed.snapshot.get(port).cloned().unwrap_or_default();
            visualiser(ui, &snap);
            pad_profile_editor(ui, page, &remap, &set, &snap);
        }
        Target::Kbm => {
            let snap = feed.snapshot.first().cloned().unwrap_or_default();
            kbm_visualiser(ui, &snap);
            kbm_profile_editor(ui, page, &remap, &set);
        }
    }
    footer_actions(ui, page, &remap, target);
    outcome
}

fn capture_banner(ui: &mut Ui, page: &Page, capture: Capture, _set: &ProfileSet) {
    let left = (CAPTURE_TIMEOUT_SECONDS - (page.now - capture.started)).max(0.0);
    let what = match capture.what {
        CaptureFor::Output(o) => btn::label(o).to_owned(),
        CaptureFor::Kbm(t) => t.label(),
    };
    let how = match capture.what {
        CaptureFor::Output(_) => {
            "Press the button on the controller (hold two or more for a combination)."
        }
        CaptureFor::Kbm(_) => "Press a key or a mouse button.",
    };
    banner(
        ui,
        &format!("Binding {what}: {left:.0} s"),
        &format!("{how} Esc, Cancel, the timeout or L3+R3+Options cancels."),
    );
}

fn device_list(ui: &mut Ui, page: &mut Page, feed: &Feed, set: &ProfileSet) {
    heading(ui, "Devices");
    for port in 0..sv_input_remap::PORTS {
        let snap = feed.snapshot.get(port).cloned().unwrap_or_default();
        let (scope_text, identity) = match &snap.scope {
            _ if !snap.connected => (String::new(), true),
            Some(scope) => (
                scope_label(scope, &snap.info.class),
                set.profile(scope).is_none_or(Profile::is_identity),
            ),
            None => ("Default".to_owned(), true),
        };
        let title = if snap.connected {
            format!(
                "Port {}  {}",
                port + 1,
                if snap.info.name.is_empty() {
                    snap.info.class.label()
                } else {
                    &snap.info.name
                }
            )
        } else {
            format!("Port {}  empty", port + 1)
        };
        let detail = if snap.connected {
            format!(
                "{} · {}",
                if identity { "no remap" } else { "remapped" },
                scope_text
            )
        } else {
            "waiting for a controller".to_owned()
        };
        let tag = if snap.connected {
            snap.info.class.icon()
        } else {
            "---"
        };
        device_row(
            ui,
            page,
            Target::Port(port),
            tag,
            &title,
            &detail,
            snap.connected,
        );
    }
    device_row(
        ui,
        page,
        Target::Kbm,
        DeviceClass::KeyboardMouse.icon(),
        "Keyboard + mouse",
        "merged into port 1",
        true,
    );
    separator(ui);
}

fn scope_label(scope: &Scope, class: &DeviceClass) -> String {
    match scope {
        Scope::Default => "Default profile".to_owned(),
        Scope::Class(_) => format!("{} profile", class.label()),
        Scope::Device(_) => "this device's profile".to_owned(),
    }
}

fn device_row(
    ui: &mut Ui,
    page: &mut Page,
    target: Target,
    tag: &str,
    title: &str,
    detail: &str,
    connected: bool,
) {
    page.next_row();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    let response = ui.interact(rect, ui.id().with(("dev", page.row)), Sense::click());
    let hit = page.slot(ui, rect, 0, false);
    let selected = page.target == Some(target);
    let painter = ui.painter();
    let fill = if selected {
        TAB_ON
    } else if response.is_pointer_button_down_on() {
        PRESSED
    } else {
        BUTTON
    };
    painter.rect_filled(rect, CONTROL_RADIUS, fill);
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, BUTTON_LINE),
        StrokeKind::Inside,
    );
    painter.circle_filled(
        pos2(rect.left() + 16.0, rect.center().y),
        5.0,
        if connected { GOOD } else { GREY_DOT },
    );
    let chip = Rect::from_center_size(pos2(rect.left() + 56.0, rect.center().y), vec2(44.0, 24.0));
    painter.rect_filled(chip, 8.0, WELL);
    painter.rect_stroke(chip, 8.0, Stroke::new(1.0, WELL_LINE), StrokeKind::Inside);
    painter.text(
        chip.center(),
        Align2::CENTER_CENTER,
        tag,
        FontId::monospace(12.0),
        if connected { BLUE_TEXT } else { DISABLED },
    );
    let clip = painter.with_clip_rect(rect.shrink2(vec2(4.0, 0.0)));
    clip.text(
        pos2(rect.left() + 88.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(FONT_ROW),
        if connected { TEXT } else { MUTED },
    );
    clip.text(
        pos2(rect.left() + 88.0, rect.top() + 38.0),
        Align2::LEFT_CENTER,
        detail,
        FontId::proportional(FONT_NOTE),
        MUTED,
    );
    page.rows.push((format!("device:{title}"), rect));
    if response.clicked() || hit.confirm {
        page.select(target);
    }
}

// ---- visualiser --------------------------------------------------------------------------------

const CHIPS: [(u32, &str); 16] = [
    (btn::CROSS, "Cr"),
    (btn::CIRCLE, "Ci"),
    (btn::SQUARE, "Sq"),
    (btn::TRIANGLE, "Tr"),
    (btn::L1, "L1"),
    (btn::R1, "R1"),
    (btn::L2, "L2"),
    (btn::R2, "R2"),
    (btn::UP, "Up"),
    (btn::DOWN, "Dn"),
    (btn::LEFT, "Lf"),
    (btn::RIGHT, "Rt"),
    (btn::L3, "L3"),
    (btn::R3, "R3"),
    (btn::OPTIONS, "Op"),
    (btn::TOUCH_PAD, "Tp"),
];

fn visualiser(ui: &mut Ui, snap: &DeviceSnapshot) {
    heading(ui, "Live input");
    if !snap.connected {
        note(
            ui,
            "No controller on this port. Connect one and it appears here at once.",
            MUTED,
        );
        return;
    }
    let (raw, mapped) = (snap.raw, snap.remapped);
    draw_state(ui, "Raw (device)", &raw, false);
    draw_state(ui, "Remapped (game sees)", &mapped, true);
    separator(ui);
}

fn kbm_visualiser(ui: &mut Ui, snap: &DeviceSnapshot) {
    heading(ui, "Live input");
    let state = snap.kbm_raw.unwrap_or(PadSample::NEUTRAL);
    draw_state(ui, "Keyboard + mouse as pad", &state, true);
    separator(ui);
}

fn draw_state(ui: &mut Ui, caption: &str, s: &PadSample, remapped: bool) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 148.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    painter.text(
        rect.left_top() + vec2(12.0, 8.0),
        Align2::LEFT_TOP,
        caption,
        FontId::proportional(FONT_NOTE),
        MUTED,
    );
    let accent = if remapped { BLUE } else { AMBER_DOT };
    let radius = 27.0;
    let y = rect.top() + 48.0 + radius * 0.4;
    for (i, (x, yv)) in [(s.lx, s.ly), (s.rx, s.ry)].into_iter().enumerate() {
        let centre = pos2(rect.left() + 46.0 + i as f32 * 74.0, y);
        painter.circle_stroke(centre, radius, Stroke::new(1.0, WELL_LINE));
        painter.circle_stroke(centre, radius * 0.5, Stroke::new(1.0, LINE));
        let dot = centre + vec2(axis_to_f32(x), axis_to_f32(yv)) * radius;
        painter.circle_filled(dot, 5.0, accent);
    }
    // Triggers: two vertical bars.
    for (i, v) in [s.l2, s.r2].into_iter().enumerate() {
        let bar = Rect::from_min_size(
            pos2(rect.left() + 188.0 + i as f32 * 28.0, y - radius),
            vec2(18.0, radius * 2.0),
        );
        painter.rect_filled(bar, 4.0, BUTTON);
        let h = bar.height() * f32::from(v) / 255.0;
        if h > 0.5 {
            painter.rect_filled(
                Rect::from_min_max(pos2(bar.left(), bar.bottom() - h), bar.max),
                4.0,
                accent,
            );
        }
        painter.text(
            pos2(bar.center().x, bar.bottom() + 8.0),
            Align2::CENTER_CENTER,
            if i == 0 { "L2" } else { "R2" },
            FontId::proportional(10.5),
            MUTED,
        );
    }
    painter.text(
        pos2(rect.left() + 262.0, y - 12.0),
        Align2::LEFT_CENTER,
        format!("L {:3},{:3}", s.lx, s.ly),
        FontId::monospace(11.0),
        MUTED,
    );
    painter.text(
        pos2(rect.left() + 262.0, y + 4.0),
        Align2::LEFT_CENTER,
        format!("R {:3},{:3}", s.rx, s.ry),
        FontId::monospace(11.0),
        MUTED,
    );
    painter.text(
        pos2(rect.left() + 262.0, y + 20.0),
        Align2::LEFT_CENTER,
        format!("T {:3},{:3}", s.l2, s.r2),
        FontId::monospace(11.0),
        MUTED,
    );
    // Sixteen button chips in two rows.
    let gap = 4.0;
    let cell = (width - 24.0 - gap * 7.0) / 8.0;
    for (i, (bit, name)) in CHIPS.iter().enumerate() {
        let (col, row) = (i % 8, i / 8);
        let chip = Rect::from_min_size(
            pos2(
                rect.left() + 12.0 + col as f32 * (cell + gap),
                rect.bottom() - 58.0 + row as f32 * 26.0,
            ),
            vec2(cell, 22.0),
        );
        let lit = s.buttons & bit != 0;
        painter.rect_filled(chip, 6.0, if lit { SELECTED } else { BUTTON });
        painter.rect_stroke(
            chip,
            6.0,
            Stroke::new(1.0, if lit { accent } else { BUTTON_LINE }),
            StrokeKind::Inside,
        );
        painter.text(
            chip.center(),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(11.5),
            if lit { Color32::WHITE } else { MUTED },
        );
    }
}

// ---- pad profile editor ----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowAction {
    Bind,
    Clear,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Default,
    Changed,
    Unbound,
}

impl Page {
    fn start_capture(&mut self, what: CaptureFor, ignore: u32) {
        self.capture = Some(Capture {
            what,
            started: self.now,
            frame: self.frame,
            ignore,
            union: 0,
        });
    }
}

fn pad_profile_editor(
    ui: &mut Ui,
    page: &mut Page,
    remap: &Arc<SharedRemap>,
    set: &ProfileSet,
    snap: &DeviceSnapshot,
) {
    let class = snap.info.class;
    let connected = snap.connected && class != DeviceClass::None;
    let device_key = snap.info.id.key();

    let mut options = vec![(ScopeSel::Default, "Default".to_owned())];
    if connected {
        options.push((ScopeSel::Class, class.label().to_owned()));
        options.push((ScopeSel::Device, "This device".to_owned()));
    }
    let mut sel = page
        .scope
        .filter(|s| options.iter().any(|(o, _)| o == s))
        .unwrap_or(if connected {
            ScopeSel::Class
        } else {
            ScopeSel::Default
        });
    heading(ui, "Profile");
    let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
    let mut index = options.iter().position(|(o, _)| *o == sel).unwrap_or(0);
    if choice(ui, page, "scope", "Edit", &labels, &mut index) {
        sel = options[index].0;
    }
    page.scope = Some(sel);
    let scope = match sel {
        ScopeSel::Default => Scope::Default,
        ScopeSel::Class => Scope::Class(class),
        ScopeSel::Device => Scope::Device(device_key),
    };
    page.edit_scope = Some(scope.clone());
    let inherited = match &snap.scope {
        Some(active) if *active == scope => "in use by this controller".to_owned(),
        Some(active) => format!("this controller uses the {}", scope_label(active, &class)),
        None => "no controller bound".to_owned(),
    };
    note(
        ui,
        format!(
            "Device profile beats class profile beats Default; {inherited}. The first edit of a profile copies what it inherits."
        ),
        MUTED,
    );

    let shown = set
        .profile(&scope)
        .cloned()
        .unwrap_or_else(|| match &scope {
            Scope::Device(_) => set
                .classes
                .iter()
                .find(|(c, _)| *c == class)
                .map_or_else(|| set.default.clone(), |(_, p)| p.clone()),
            _ => set.default.clone(),
        });
    let mut p = shown.clone();

    page.conflicts = p.buttons.conflicts().len();
    for conflict in p.buttons.conflicts() {
        let names: Vec<String> = conflict
            .sources
            .iter()
            .map(|m| btn::mask_label(*m))
            .collect();
        banner(
            ui,
            &format!("{} is bound twice", btn::label(conflict.output)),
            &format!(
                "Produced by {}. Both work; clear one if that is not intended.",
                names.join(" and ")
            ),
        );
    }

    if let (Some(result), Some(what)) = (page.capture_result.take(), page.result_for.take()) {
        match (what, result) {
            (CaptureFor::Output(output), CaptureResult::Pad(mask)) => {
                if mask.count_ones() == 1 {
                    p.buttons.bind_output(output, mask, true);
                } else {
                    p.buttons.bind_chord(output, mask);
                }
                page.tell(format!(
                    "{} now comes from {}",
                    btn::label(output),
                    btn::mask_label(mask)
                ));
            }
            (_, CaptureResult::Cancel) => page.tell("Binding cancelled"),
            _ => {}
        }
    }

    heading(ui, "Buttons");
    note(
        ui,
        "Pick a game button, then press the controller button that should produce it. Hold two or more for a combination.",
        MUTED,
    );
    let ignore_now = pad_bits(&snap.raw);
    for output in btn::ALL {
        let sources = p.buttons.sources_of(output);
        let (value, tone) = if sources.is_empty() {
            ("unbound".to_owned(), Tone::Unbound)
        } else {
            let text: Vec<String> = sources.iter().map(|m| btn::mask_label(*m)).collect();
            let identity = sources == [output];
            (
                text.join(", "),
                if identity {
                    Tone::Default
                } else {
                    Tone::Changed
                },
            )
        };
        let capturing = page
            .capture
            .is_some_and(|c| c.what == CaptureFor::Output(output));
        match binding_row(ui, page, btn::label(output), &value, tone, capturing) {
            Some(RowAction::Bind) => {
                page.start_capture(CaptureFor::Output(output), ignore_now);
            }
            Some(RowAction::Clear) => p.buttons.unbind_output(output),
            None => {}
        }
    }
    // Combos on the output side are shown on the source's row: one physical button, many outputs.
    for (i, bit) in btn::ALL.iter().enumerate() {
        let t = p.buttons.targets[i];
        if t.count_ones() > 1 {
            note(
                ui,
                format!(
                    "{} produces {} at once.",
                    btn::label(*bit),
                    btn::mask_label(t)
                ),
                BLUE_TEXT,
            );
        }
    }

    sticks_section(ui, page, &mut p);
    triggers_section(ui, page, &mut p);
    feedback_section(ui, page, &mut p, class);

    if p != shown {
        let label = snap.info.name.clone();
        remap.edit(|set| *set.ensure_profile(&scope, &label, class) = p);
    }
}

fn sticks_section(ui: &mut Ui, page: &mut Page, p: &mut Profile) {
    heading(ui, "Sticks");
    switch(
        ui,
        page,
        "swap",
        "Swap sticks",
        "Left and right stick trade places.",
        &mut p.swap_sticks,
    );
    for (name, cfg) in [("left", &mut p.left), ("right", &mut p.right)] {
        let title = if name == "left" {
            "Left stick"
        } else {
            "Right stick"
        };
        ui.label(RichText::new(title).size(FONT_ROW).color(TEXT));
        percent(
            ui,
            page,
            &format!("{name}.inner"),
            "Inner dead zone",
            &mut cfg.dead_inner,
            0.0,
            0.9,
        );
        percent(
            ui,
            page,
            &format!("{name}.outer"),
            "Outer dead zone (full output at)",
            &mut cfg.dead_outer,
            0.1,
            1.0,
        );
        stepper(
            ui,
            page,
            &format!("{name}.curve"),
            "Response curve",
            &mut cfg.curve,
            0.3,
            3.0,
            0.1,
            &|v| {
                if (v - 1.0).abs() < 0.05 {
                    "linear".to_owned()
                } else if v > 1.0 {
                    format!("soft {v:.1}")
                } else {
                    format!("sharp {v:.1}")
                }
            },
        );
        switch(
            ui,
            page,
            &format!("{name}.ix"),
            "Invert horizontal",
            "",
            &mut cfg.invert_x,
        );
        switch(
            ui,
            page,
            &format!("{name}.iy"),
            "Invert vertical",
            "",
            &mut cfg.invert_y,
        );
        cfg.sanitize();
    }
}

fn triggers_section(ui: &mut Ui, page: &mut Page, p: &mut Profile) {
    heading(ui, "Triggers");
    note(
        ui,
        "Map L2 or R2 to a button (or a button to a trigger) in the list above.",
        MUTED,
    );
    for (name, cfg) in [("l2", &mut p.l2), ("r2", &mut p.r2)] {
        let title = if name == "l2" { "L2" } else { "R2" };
        ui.label(RichText::new(title).size(FONT_ROW).color(TEXT));
        percent(
            ui,
            page,
            &format!("{name}.inner"),
            "Dead zone",
            &mut cfg.dead_inner,
            0.0,
            0.9,
        );
        percent(
            ui,
            page,
            &format!("{name}.outer"),
            "Full pull at",
            &mut cfg.dead_outer,
            0.1,
            1.0,
        );
        stepper(
            ui,
            page,
            &format!("{name}.curve"),
            "Response curve",
            &mut cfg.curve,
            0.3,
            3.0,
            0.1,
            &|v| format!("{v:.1}"),
        );
        let mut threshold = f32::from(cfg.threshold.unwrap_or(0));
        if stepper(
            ui,
            page,
            &format!("{name}.thr"),
            "Digital threshold",
            &mut threshold,
            0.0,
            255.0,
            8.0,
            &|v| {
                if v < 1.0 {
                    "device default".to_owned()
                } else {
                    format!("{v:.0} / 255")
                }
            },
        ) {
            cfg.threshold = (threshold >= 1.0).then(|| threshold.round().clamp(1.0, 255.0) as u8);
        }
        cfg.sanitize();
    }
}

fn feedback_section(ui: &mut Ui, page: &mut Page, p: &mut Profile, class: DeviceClass) {
    heading(ui, "Feedback");
    percent(
        ui,
        page,
        "vib",
        "Vibration strength",
        &mut p.vibration,
        0.0,
        2.0,
    );
    if class == DeviceClass::DualSense || class == DeviceClass::None {
        percent(
            ui,
            page,
            "adaptive",
            "Adaptive trigger strength (DualSense)",
            &mut p.trigger_effect,
            0.0,
            1.0,
        );
        let labels = ["Game", "Off", "Colour"];
        let mut index = match p.lightbar {
            Lightbar::Game => 0,
            Lightbar::Off => 1,
            Lightbar::Fixed(_) => 2,
        };
        if choice(ui, page, "lightbar", "Light bar", &labels, &mut index) {
            p.lightbar = match index {
                0 => Lightbar::Game,
                1 => Lightbar::Off,
                _ => Lightbar::Fixed(match p.lightbar {
                    Lightbar::Fixed(c) => c,
                    _ => [0x30, 0x80, 0xff],
                }),
            };
        }
        if let Lightbar::Fixed(mut c) = p.lightbar {
            let before = c;
            for (i, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                let mut v = f32::from(c[i]);
                if stepper(
                    ui,
                    page,
                    &format!("lb{i}"),
                    name,
                    &mut v,
                    0.0,
                    255.0,
                    16.0,
                    &|v| format!("{v:.0}"),
                ) {
                    c[i] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
            if c != before {
                p.lightbar = Lightbar::Fixed(c);
            }
        }
    } else {
        note(
            ui,
            "Light bar and adaptive triggers are DualSense features.",
            MUTED,
        );
    }
    p.sanitize();
}

// ---- keyboard and mouse editor -------------------------------------------------------------

fn kbm_profile_editor(ui: &mut Ui, page: &mut Page, remap: &Arc<SharedRemap>, set: &ProfileSet) {
    page.edit_scope = None;
    let shown = set.kbm.clone();
    let mut k = shown.clone();
    page.conflicts = k.conflicts().len();
    for (target, sources) in k.conflicts() {
        banner(
            ui,
            &format!("{} is bound twice", target.label()),
            &format!("Produced by {}.", sources.join(" and ")),
        );
    }
    if let (Some(result), Some(what)) = (page.capture_result.take(), page.result_for.take()) {
        match (what, result) {
            (CaptureFor::Kbm(target), CaptureResult::Key(code)) => {
                k.bind_key(code, target);
                page.tell(format!("{} now on {}", target.label(), kbm::key_name(code)));
            }
            (CaptureFor::Kbm(target), CaptureResult::Mouse(button)) => {
                k.bind_mouse(button, target);
                page.tell(format!(
                    "{} now on {}",
                    target.label(),
                    kbm::mouse_button_name(button)
                ));
            }
            (_, CaptureResult::Cancel) => page.tell("Binding cancelled"),
            _ => {}
        }
    }

    heading(ui, "Keys and mouse buttons");
    note(
        ui,
        "Pick a pad button or stick direction, then press the key or mouse button for it. F10 and Insert stay reserved for the overlay.",
        MUTED,
    );
    let targets: Vec<KbmTarget> = btn::ALL
        .iter()
        .map(|b| KbmTarget::Buttons(*b))
        .chain(StickDir::ALL.iter().map(|d| KbmTarget::Stick(*d)))
        .collect();
    for target in targets {
        let sources = k.sources_of(target);
        let (value, tone) = if sources.is_empty() {
            ("unbound".to_owned(), Tone::Unbound)
        } else {
            let tone = if KbmProfile::default().sources_of(target) == sources {
                Tone::Default
            } else {
                Tone::Changed
            };
            (sources.join(", "), tone)
        };
        let capturing = page
            .capture
            .is_some_and(|c| c.what == CaptureFor::Kbm(target));
        match binding_row(ui, page, &target.label(), &value, tone, capturing) {
            Some(RowAction::Bind) => page.start_capture(CaptureFor::Kbm(target), 0),
            Some(RowAction::Clear) => k.unbind(target),
            None => {}
        }
    }

    heading(ui, "Mouse look");
    let labels = ["Right stick", "Left stick", "Off"];
    let mut index = match k.mouse_stick {
        MouseStick::Right => 0,
        MouseStick::Left => 1,
        MouseStick::Off => 2,
    };
    if choice(ui, page, "mouse-stick", "Mouse moves", &labels, &mut index) {
        k.mouse_stick = [MouseStick::Right, MouseStick::Left, MouseStick::Off][index];
    }
    stepper(
        ui,
        page,
        "mouse-sens",
        "Sensitivity",
        &mut k.mouse_sensitivity,
        0.1,
        5.0,
        0.1,
        &|v| format!("{v:.1}x"),
    );
    switch(
        ui,
        page,
        "mouse-inv",
        "Invert vertical",
        "",
        &mut k.mouse_invert_y,
    );
    k.sanitize();
    if k != shown {
        remap.edit(|set| set.kbm = k);
    }
}

// ---- footer: reset and save ------------------------------------------------------------------

fn footer_actions(ui: &mut Ui, page: &mut Page, remap: &Arc<SharedRemap>, target: Target) {
    heading(ui, "Profile file");
    let armed = page.reset_armed.is_some();
    let label = if armed {
        "Tap again to reset this profile"
    } else {
        "Reset this profile"
    };
    if action_button(ui, page, "reset", label, armed) {
        if armed {
            page.reset_armed = None;
            let scope = page.edit_scope.clone();
            remap.edit(|set| match (target, scope) {
                (Target::Kbm, _) => set.reset_kbm(),
                (_, Some(scope)) => set.reset(&scope),
                _ => {}
            });
            page.capture = None;
            page.tell("Profile reset");
        } else {
            page.reset_armed = Some(page.now);
        }
    }
    if action_button(ui, page, "save", "Save profiles", false) {
        match (remap.path(), remap.save()) {
            (None, _) => page.tell("No file path is set; changes live only for this run"),
            (Some(path), Ok(())) => page.tell(format!("Saved to {}", path.display())),
            (_, Err(e)) => page.tell(format!("Could not save: {e}")),
        }
    }
    let state = if remap.is_dirty() {
        "Unsaved changes (also saved when the panel closes)."
    } else {
        "Profiles are saved."
    };
    note(ui, state, MUTED);
    if let Some((text, _)) = &page.status {
        note(ui, text.clone(), BLUE_TEXT);
    }
    ui.add_space(6.0);
}

// ---- widgets ---------------------------------------------------------------------------------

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

/// Amber warning box shared by the controls page and the panel.
pub(super) fn banner(ui: &mut Ui, title: &str, detail: &str) {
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

fn small_button(painter: &Painter, rect: Rect, label: &str, down: bool, color: Color32) {
    painter.rect_filled(rect, CONTROL_RADIUS, if down { PRESSED } else { BUTTON });
    painter.rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, BUTTON_LINE),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
}

fn action_button(ui: &mut Ui, page: &mut Page, salt: &str, label: &str, warn: bool) -> bool {
    page.next_row();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::hover());
    let response = ui.interact(rect, Id::new(("ctl-act", salt)), Sense::click());
    let hit = page.slot(ui, rect, 0, false);
    small_button(
        ui.painter(),
        rect,
        label,
        response.is_pointer_button_down_on(),
        if warn { AMBER_TEXT } else { TEXT },
    );
    page.rows.push((format!("action:{salt}"), rect));
    response.clicked() || hit.confirm
}

/// One game-button row: label, current source(s), and `[Bind] [Clear]`.
fn binding_row(
    ui: &mut Ui,
    page: &mut Page,
    label: &str,
    value: &str,
    tone: Tone,
    capturing: bool,
) -> Option<RowAction> {
    page.next_row();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
    let clear = Rect::from_min_size(
        pos2(rect.right() - 12.0 - 66.0, rect.top() + 5.0),
        vec2(66.0, 40.0),
    );
    let bind = Rect::from_min_size(
        pos2(clear.left() - 8.0 - 84.0, rect.top() + 5.0),
        vec2(84.0, 40.0),
    );
    let id = ui.id().with(("bind", page.row));
    let bind_resp = ui.interact(bind, id.with("b"), Sense::click());
    let clear_resp = ui.interact(clear, id.with("c"), Sense::click());
    let bind_hit = page.slot(ui, bind, 0, false);
    let clear_hit = page.slot(ui, clear, 1, false);
    let painter = ui.painter();
    painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, LINE));
    painter.text(
        pos2(rect.left() + 4.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(FONT_ROW),
        TEXT,
    );
    let color = match tone {
        Tone::Default => MUTED,
        Tone::Changed => BLUE_TEXT,
        Tone::Unbound => AMBER,
    };
    let shown = if capturing { "press now…" } else { value };
    painter
        .with_clip_rect(Rect::from_min_max(
            pos2(rect.left() + 110.0, rect.top()),
            pos2(bind.left() - 6.0, rect.bottom()),
        ))
        .text(
            pos2(rect.left() + 112.0, rect.center().y),
            Align2::LEFT_CENTER,
            shown,
            FontId::proportional(FONT_NOTE),
            if capturing { AMBER_TEXT } else { color },
        );
    small_button(
        painter,
        bind,
        if capturing { "Cancel" } else { "Bind" },
        bind_resp.is_pointer_button_down_on(),
        if capturing { AMBER_TEXT } else { TEXT },
    );
    small_button(
        painter,
        clear,
        "Clear",
        clear_resp.is_pointer_button_down_on(),
        TEXT,
    );
    page.rows.push((format!("bind:{label}"), bind));
    page.rows.push((format!("clear:{label}"), clear));
    if capturing {
        page.cancel_rect = Some(bind);
        if bind_resp.clicked() || bind_hit.confirm {
            page.capture = None;
            page.tell("Binding cancelled");
        }
        return None;
    }
    if bind_resp.clicked() || bind_hit.confirm {
        Some(RowAction::Bind)
    } else if clear_resp.clicked() || clear_hit.confirm {
        Some(RowAction::Clear)
    } else {
        None
    }
}

fn switch(
    ui: &mut Ui,
    page: &mut Page,
    salt: &str,
    title: &str,
    detail: &str,
    value: &mut bool,
) -> bool {
    page.next_row();
    let (rect, _) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if detail.is_empty() { 44.0 } else { 56.0 },
        ),
        Sense::hover(),
    );
    let response = ui.interact(rect, Id::new(("ctl-sw", salt)), Sense::click());
    let hit = page.slot(ui, rect, 0, false);
    let painter = ui.painter();
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, 10.0, Color32::from_white_alpha(8));
    }
    painter.text(
        pos2(
            rect.left() + 4.0,
            rect.center().y - if detail.is_empty() { 0.0 } else { 9.0 },
        ),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(FONT_ROW),
        TEXT,
    );
    if !detail.is_empty() {
        painter.text(
            pos2(rect.left() + 4.0, rect.center().y + 11.0),
            Align2::LEFT_CENTER,
            detail,
            FontId::proportional(FONT_NOTE),
            MUTED,
        );
    }
    let track =
        Rect::from_center_size(pos2(rect.right() - 40.0, rect.center().y), vec2(56.0, 34.0));
    painter.rect_filled(track, 17.0, if *value { SWITCH_ON } else { SWITCH_OFF });
    let knob_x = if *value {
        track.right() - 17.0
    } else {
        track.left() + 17.0
    };
    painter.circle_filled(
        pos2(knob_x, track.center().y),
        13.0,
        if *value { Color32::WHITE } else { KNOB },
    );
    page.rows.push((format!("switch:{salt}"), rect));
    if response.clicked() || hit.confirm || hit.adjust != 0 {
        *value = if hit.adjust != 0 {
            hit.adjust > 0
        } else {
            !*value
        };
        true
    } else {
        false
    }
}

/// A segmented choice; left/right on the pad moves the selection.
fn choice(
    ui: &mut Ui,
    page: &mut Page,
    salt: &str,
    title: &str,
    labels: &[&str],
    index: &mut usize,
) -> bool {
    ui.label(RichText::new(title).size(FONT_ROW).color(TEXT));
    page.next_row();
    let width = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(vec2(width, 8.0 + TARGET), Sense::hover());
    let hit = page.slot(ui, outer, 0, true);
    let painter = ui.painter().clone();
    painter.rect_filled(outer, CONTROL_RADIUS, WELL);
    painter.rect_stroke(
        outer,
        CONTROL_RADIUS,
        Stroke::new(1.0, WELL_LINE),
        StrokeKind::Inside,
    );
    let n = labels.len().max(1);
    let cell = (width - 8.0 - 4.0 * (n - 1) as f32) / n as f32;
    let mut picked = None;
    for (i, label) in labels.iter().enumerate() {
        let rect = Rect::from_min_size(
            outer.min + vec2(4.0 + i as f32 * (cell + 4.0), 4.0),
            vec2(cell, TARGET),
        );
        let response = ui.interact(rect, Id::new(("ctl-ch", salt, i)), Sense::click());
        let chosen = i == *index;
        if chosen {
            painter.rect_filled(rect, 9.0, SELECTED);
        } else if response.is_pointer_button_down_on() {
            painter.rect_filled(rect, 9.0, PRESSED);
        }
        painter.with_clip_rect(rect).text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(14.0),
            if chosen {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xd2, 0xd7, 0xde)
            },
        );
        if response.clicked() {
            picked = Some(i);
        }
        page.rows.push((format!("choice:{salt}:{label}"), rect));
    }
    if hit.adjust != 0 {
        let next = (*index as i32 + hit.adjust).clamp(0, n as i32 - 1) as usize;
        picked = Some(next);
    } else if hit.confirm {
        picked = Some((*index + 1) % n);
    }
    match picked {
        Some(i) if i != *index => {
            *index = i;
            true
        }
        _ => false,
    }
}

/// Title and value, then `[−] value [+]`. Left/right on the pad steps it.
#[allow(clippy::too_many_arguments)]
fn stepper(
    ui: &mut Ui,
    page: &mut Page,
    salt: &str,
    title: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    text: &dyn Fn(f32) -> String,
) -> bool {
    ui.label(RichText::new(title).size(FONT_NOTE + 0.5).color(SECTION));
    page.next_row();
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::hover());
    let minus = Rect::from_min_size(row.min, vec2(TARGET, TARGET));
    let plus = Rect::from_min_size(pos2(row.right() - TARGET, row.top()), vec2(TARGET, TARGET));
    let value_box = Rect::from_min_max(
        pos2(minus.right() + 8.0, row.top()),
        pos2(plus.left() - 8.0, row.bottom()),
    );
    let id = Id::new(("ctl-st", salt));
    let down = ui.interact(minus, id.with("d"), Sense::click());
    let up = ui.interact(plus, id.with("u"), Sense::click());
    let hit = page.slot(ui, row, 0, true);
    let mut delta = 0.0;
    if down.clicked() {
        delta = -step;
    }
    if up.clicked() {
        delta = step;
    }
    if hit.adjust != 0 {
        delta = step * hit.adjust as f32;
    }
    let before = *value;
    if delta != 0.0 {
        let snapped = ((*value + delta) / step).round() * step;
        *value = snapped.clamp(min, max);
    }
    let painter = ui.painter();
    for (rect, response, label) in [(minus, &down, "−"), (plus, &up, "+")] {
        small_button(
            painter,
            rect,
            label,
            response.is_pointer_button_down_on(),
            TEXT,
        );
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
        text(*value),
        FontId::monospace(15.0),
        TEXT,
    );
    page.rows.push((format!("stepper:{salt}"), row));
    (*value - before).abs() > f32::EPSILON
}

fn percent(
    ui: &mut Ui,
    page: &mut Page,
    salt: &str,
    title: &str,
    value: &mut f32,
    min: f32,
    max: f32,
) -> bool {
    stepper(ui, page, salt, title, value, min, max, 0.05, &|v| {
        format!("{:.0}%", v * 100.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(buttons: u32, ly: u8) -> Vec<DeviceSnapshot> {
        vec![DeviceSnapshot {
            connected: true,
            raw: PadSample {
                buttons,
                ly,
                ..PadSample::NEUTRAL
            },
            ..DeviceSnapshot::default()
        }]
    }

    #[test]
    fn open_chord_is_ignored_until_released_then_edges_and_repeat_work() {
        let mut nav = PadNav::default();
        // The chord that opened the panel is still held: no events.
        assert!(
            nav.update(0.0, &snap(btn::OVERLAY_CHORD | btn::CROSS, 128))
                .is_empty()
        );
        assert!(nav.update(0.1, &snap(btn::CROSS, 128)).is_empty());
        assert!(nav.update(0.2, &snap(0, 128)).is_empty());
        assert_eq!(
            nav.update(0.3, &snap(btn::CROSS, 128)),
            vec![NavEvent::Confirm]
        );
        assert!(
            nav.update(0.4, &snap(btn::CROSS, 128)).is_empty(),
            "no repeat for Confirm"
        );
        nav.update(0.5, &snap(0, 128));
        // Left stick up acts as D-pad up, with auto-repeat after the delay.
        assert_eq!(nav.update(1.0, &snap(0, 0)), vec![NavEvent::Up]);
        assert!(nav.update(1.2, &snap(0, 0)).is_empty());
        assert_eq!(nav.update(1.45, &snap(0, 0)), vec![NavEvent::Up]);
        assert_eq!(nav.update(1.6, &snap(0, 0)), vec![NavEvent::Up]);
        assert_eq!(
            nav.update(1.7, &snap(btn::L1 | btn::CIRCLE, 128)),
            vec![NavEvent::Back, NavEvent::TabPrev]
        );
    }
}
