//! Headless test of the Controls page: renders it with the software rasteriser (no GPU, no
//! window) and drives the bind flow with synthetic pad, key and mouse input through the same
//! `SharedRemap` sv-input publishes through.
//!
//! Screenshots land in `$SV_REMAP_SHOTS` (default `D:/SkylineVice/target/remap-shots`).

use std::path::PathBuf;
use std::sync::Arc;

use egui::PointerButton;
use skylinevice_overlay_fixture::soft::Canvas;
use sv_input_remap::kbm::{KbmTarget, sc};
use sv_input_remap::{DeviceClass, DeviceId, DeviceInfo, PadSample, Scope, SharedRemap, btn, toml};
use sv_quality::overlay::InputEvent;
use sv_quality::overlay::controls::Target;
use sv_quality::overlay::headless::Headless;

const W: u32 = 1280;
const H: u32 = 720;
const DT: f32 = 1.0 / 60.0;

fn shots() -> PathBuf {
    std::env::var_os("SV_REMAP_SHOTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/SkylineVice/target/remap-shots"))
}

fn dualsense() -> DeviceInfo {
    DeviceInfo {
        id: DeviceId {
            guid: "030000004c050000e60c000000000000".into(),
            serial: "A0:B1:C2".into(),
        },
        class: DeviceClass::DualSense,
        name: "DualSense Wireless Controller".into(),
    }
}

fn pad(buttons: u32) -> PadSample {
    PadSample {
        buttons,
        ..PadSample::NEUTRAL
    }
}

struct Rig {
    remap: Arc<SharedRemap>,
    ui: Headless,
    /// What the fake device reports.
    pad: PadSample,
    dir: PathBuf,
    /// Accumulates the font atlas across frames.
    atlas: Canvas,
}

impl Rig {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sv-remap-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let remap = Arc::new(SharedRemap::load(dir.join(toml::CONTROLS_FILE)));
        remap.set_device(0, Some(dualsense()));
        let mut rig = Self {
            ui: Headless::new([W, H], Arc::clone(&remap)),
            remap,
            pad: PadSample::NEUTRAL,
            dir,
            atlas: Canvas::new(1, 1),
        };
        rig.frames(3);
        rig
    }

    /// One frame: sv-input publishes the device state, then the overlay draws.
    fn frame(&mut self, events: &[InputEvent]) {
        self.remap.process(0, Some(&self.pad), None);
        self.ui.frame(DT, events);
        self.atlas.upload(self.ui.draw());
    }
    /// The current frame, rasterised.
    fn canvas(&self) -> Canvas {
        let mut c = Canvas::new(W, H).with_textures_of(&self.atlas);
        c.paint(self.ui.draw());
        c
    }
    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(&[]);
        }
    }
    /// Hold `buttons` for a frame, then release for a frame.
    fn tap(&mut self, buttons: u32) {
        self.pad = pad(buttons);
        self.frames(2);
        self.pad = PadSample::NEUTRAL;
        self.frames(2);
    }
    fn row(&mut self, name: &str) -> egui::Rect {
        self.ui
            .rows()
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("no row {name}"))
            .1
    }
    fn px(&self, p: egui::Pos2) -> [f32; 2] {
        let k = self.ui.points_to_pixels();
        [p.x * k, p.y * k]
    }
    fn click(&mut self, name: &str) {
        self.reveal(name);
        let centre = self.row(name).center();
        let at = self.px(centre);
        self.ui.cursor = at;
        self.frame(&[InputEvent::Moved(at)]);
        self.frame(&[InputEvent::Button {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
        }]);
        self.frame(&[InputEvent::Button {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
        }]);
        self.frames(1);
    }
    /// Scroll the body with the wheel until `name` is inside the visible band.
    fn reveal(&mut self, name: &str) {
        let k = self.ui.points_to_pixels();
        let over = [300.0 * k, 360.0 * k];
        self.frame(&[InputEvent::Moved(over)]);
        for _ in 0..80 {
            let r = self.row(name);
            if r.top() > 180.0 && r.bottom() < 650.0 {
                // Let the scroll animation settle so the rect stops moving.
                let mut last = r;
                for _ in 0..30 {
                    self.frames(1);
                    let now = self.row(name);
                    if now == last {
                        break;
                    }
                    last = now;
                }
                return;
            }
            let dir = if r.top() <= 180.0 { 160.0 } else { -160.0 };
            self.frame(&[InputEvent::Wheel(dir)]);
            self.frames(2);
        }
        panic!("could not reveal {name}: {:?}", self.row(name));
    }
    fn shot(&mut self, file: &str) {
        let canvas = self.canvas();
        canvas.save_png(&shots().join(file)).unwrap();
    }
    fn class_profile(&self) -> Option<sv_input_remap::Profile> {
        self.remap
            .current()
            .profile(&Scope::Class(DeviceClass::DualSense))
            .cloned()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn page_renders_devices_visualiser_and_rows() {
    let mut rig = Rig::new("render");
    assert_eq!(rig.ui.page_target(), Some(Target::Port(0)));
    for name in [
        "device:Port 1  DualSense Wireless Controller",
        "device:Keyboard + mouse",
        "bind:Cross",
    ] {
        rig.row(name);
    }
    // Live visualiser: hold Cross and push the left stick; the frame differs from the idle one.
    let idle = rig.canvas();
    rig.pad = PadSample {
        buttons: btn::SQUARE | btn::R3 | btn::OPTIONS,
        lx: 230,
        ly: 40,
        l2: 180,
        ..PadSample::NEUTRAL
    };
    rig.frames(2);
    let snap = rig.remap.snapshot();
    assert_eq!(snap[0].raw.buttons, btn::SQUARE | btn::R3 | btn::OPTIONS);
    let live = rig.canvas();
    assert!(
        live.diff_pixels(&idle) > 200,
        "visualiser reacts to the pad"
    );
    rig.shot("controls-top.png");
}

#[test]
fn mouse_bind_flow_swaps_cross_and_circle_and_applies_live() {
    let mut rig = Rig::new("mouse");
    rig.reveal("bind:Cross");
    rig.click("bind:Cross");
    assert!(rig.ui.capturing());
    rig.shot("controls-capture.png");
    // Circle is pressed and released: capture finishes on release.
    rig.pad = pad(btn::CIRCLE);
    rig.frames(3);
    assert!(rig.ui.capturing(), "still waiting for the release");
    rig.pad = PadSample::NEUTRAL;
    rig.frames(2);
    assert!(!rig.ui.capturing());
    let profile = rig
        .class_profile()
        .expect("class profile created by the edit");
    assert_eq!(profile.buttons.target(btn::CIRCLE), btn::CROSS);
    assert_eq!(
        profile.buttons.target(btn::CROSS),
        btn::CIRCLE,
        "swapped, not orphaned"
    );
    assert_eq!(rig.ui.conflicts(), 0);
    // Applied live: the engine-side output changes without a restart.
    assert_eq!(
        rig.remap.process(0, Some(&pad(btn::CIRCLE)), None).buttons,
        btn::CROSS
    );
    // Autosave runs when the panel closes; the explicit button saves right away.
    assert!(rig.remap.is_dirty());
    rig.reveal("action:save");
    rig.click("action:save");
    assert!(!rig.remap.is_dirty());
    let back = toml::load(&rig.dir.join(toml::CONTROLS_FILE));
    assert_eq!(back, *rig.remap.current());
}

#[test]
fn controller_alone_can_navigate_and_bind() {
    let mut rig = Rig::new("padnav");
    // Start of the first Down: the page picks the first control; five more Downs reach
    // the scope chooser, one more the Cross row (device rows 1-5, scope row 6, Cross row 7).
    for _ in 0..7 {
        rig.tap(btn::DOWN);
    }
    rig.tap(btn::CROSS); // Confirm on [Bind] of the Cross row
    assert!(rig.ui.capturing(), "Confirm started the capture");
    // Capture is waiting for a controller button: press Square.
    rig.tap(btn::SQUARE);
    assert!(!rig.ui.capturing());
    let profile = rig.class_profile().unwrap();
    assert_eq!(profile.buttons.target(btn::SQUARE), btn::CROSS);
    assert_eq!(profile.buttons.target(btn::CROSS), btn::SQUARE);
    // Right moves to [Clear]; Confirm there unbinds Cross' source.
    rig.tap(btn::DOWN); // Circle row
    rig.tap(btn::RIGHT); // [Clear]
    rig.tap(btn::CROSS);
    let profile = rig.class_profile().unwrap();
    assert!(
        profile.buttons.sources_of(btn::CIRCLE).is_empty(),
        "Circle is unbound"
    );
    rig.shot("controls-padnav.png");
}

#[test]
fn escape_timeout_and_reserved_chord_cancel_without_changes() {
    let mut rig = Rig::new("cancel");
    // Escape.
    rig.reveal("bind:Square");
    rig.click("bind:Square");
    assert!(rig.ui.capturing());
    rig.frame(&[InputEvent::binding_key(sc::ESCAPE)]);
    assert!(!rig.ui.capturing());
    // Timeout.
    rig.click("bind:Square");
    assert!(rig.ui.capturing());
    for _ in 0..(7 * 60) {
        rig.frame(&[]);
    }
    assert!(!rig.ui.capturing());
    // The reserved chord cancels, and is also raised for the overlay to see.
    rig.click("bind:Square");
    assert!(rig.ui.capturing());
    let _ = rig.remap.take_toggle_request();
    rig.pad = pad(btn::OVERLAY_CHORD);
    rig.frames(2);
    assert!(!rig.ui.capturing());
    assert!(rig.remap.take_toggle_request());
    rig.pad = PadSample::NEUTRAL;
    rig.frames(2);
    assert!(rig.class_profile().is_none_or(|p| p.buttons.is_identity()));
}

#[test]
fn conflict_warning_and_per_profile_reset() {
    let mut rig = Rig::new("conflict");
    rig.remap.edit(|set| {
        set.profile_mut(&Scope::Class(DeviceClass::DualSense), "")
            .buttons
            .set_target(btn::SQUARE, btn::CROSS);
    });
    rig.frames(2);
    assert_eq!(
        rig.ui.conflicts(),
        1,
        "Cross is produced by Cross and Square"
    );
    rig.shot("controls-conflict.png");
    // Two-step reset: the first tap only arms it.
    rig.reveal("action:reset");
    rig.click("action:reset");
    assert!(rig.class_profile().is_some());
    rig.click("action:reset");
    assert!(
        rig.class_profile().is_none(),
        "override removed: back to inherited identity"
    );
    assert_eq!(rig.ui.conflicts(), 0);
}

#[test]
fn keyboard_and_mouse_binding() {
    let mut rig = Rig::new("kbm");
    rig.ui.select(Target::Kbm);
    rig.frames(2);
    rig.reveal("bind:Cross");
    rig.click("bind:Cross");
    assert!(rig.ui.capturing());
    rig.frame(&[InputEvent::binding_key(sc::F)]);
    assert!(!rig.ui.capturing());
    let kbm = rig.remap.current().kbm.clone();
    assert_eq!(kbm.sources_of(KbmTarget::Buttons(btn::CROSS)), vec!["F"]);
    // Reserved overlay keys are never bound: F10 is not even offered to the page.
    rig.click("bind:Circle");
    rig.frame(&[InputEvent::binding_key(sc::F10)]);
    assert!(
        !rig.remap
            .current()
            .kbm
            .keys
            .iter()
            .any(|(k, _)| *k == sc::F10),
        "F10 is reserved"
    );
    rig.frame(&[InputEvent::binding_key(sc::ESCAPE)]);
    // Mouse button capture.
    rig.reveal("bind:Triangle");
    rig.click("bind:Triangle");
    assert!(rig.ui.capturing());
    rig.frame(&[InputEvent::Button {
        pos: [100.0, 100.0],
        button: PointerButton::Middle,
        pressed: true,
    }]);
    assert!(!rig.ui.capturing());
    assert_eq!(
        rig.remap
            .current()
            .kbm
            .sources_of(KbmTarget::Buttons(btn::TRIANGLE)),
        vec!["Mouse middle"]
    );
    rig.shot("controls-kbm.png");
}

#[test]
fn lower_sections_render_and_edit_live() {
    let mut rig = Rig::new("sections");
    rig.reveal("switch:swap");
    rig.shot("controls-sticks.png");
    rig.click("switch:swap");
    assert!(rig.class_profile().unwrap().swap_sticks);
    rig.reveal("stepper:left.inner");
    let before = rig.class_profile().unwrap().left.dead_inner;
    // [+] is at the right end of the stepper row.
    let row = rig.row("stepper:left.inner");
    let plus = rig.px(egui::pos2(row.right() - 24.0, row.center().y));
    rig.frame(&[InputEvent::Moved(plus)]);
    rig.frame(&[InputEvent::Button {
        pos: plus,
        button: PointerButton::Primary,
        pressed: true,
    }]);
    rig.frame(&[InputEvent::Button {
        pos: plus,
        button: PointerButton::Primary,
        pressed: false,
    }]);
    rig.frames(2);
    let after = rig.class_profile().unwrap().left.dead_inner;
    assert!(after > before + 0.04, "{before} -> {after}");
    // The live output reflects it (swap_sticks on, dead zone 5%).
    let out = rig.remap.process(
        0,
        Some(&PadSample {
            lx: 0,
            rx: 255,
            ..PadSample::NEUTRAL
        }),
        None,
    );
    assert_eq!((out.lx, out.rx), (255, 0));
    rig.reveal("choice:lightbar:Colour");
    rig.shot("controls-feedback.png");
}

#[test]
fn overlay_gate_keeps_the_pad_away_from_the_game() {
    let rig = Rig::new("gate");
    rig.remap.set_overlay_open(true);
    assert_eq!(
        rig.remap.process(0, Some(&pad(btn::CROSS)), None),
        PadSample::NEUTRAL
    );
    rig.remap.set_overlay_open(false);
    // Cross still held at close: the game sees nothing until release.
    assert_eq!(
        rig.remap.process(0, Some(&pad(btn::CROSS)), None),
        PadSample::NEUTRAL
    );
    rig.remap.process(0, Some(&pad(0)), None);
    assert_eq!(
        rig.remap.process(0, Some(&pad(btn::CROSS)), None).buttons,
        btn::CROSS
    );
}
