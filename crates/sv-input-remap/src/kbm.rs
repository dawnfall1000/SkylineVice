//! Keyboard and mouse bindings for port 0. Keys are SDL scancodes (the USB HID usage numbers),
//! so this crate needs no SDL.

use crate::PadSample;
use crate::btn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickDir {
    LeftUp,
    LeftDown,
    LeftLeft,
    LeftRight,
    RightUp,
    RightDown,
    RightLeft,
    RightRight,
}

impl StickDir {
    pub const ALL: [Self; 8] = [
        Self::LeftUp,
        Self::LeftDown,
        Self::LeftLeft,
        Self::LeftRight,
        Self::RightUp,
        Self::RightDown,
        Self::RightLeft,
        Self::RightRight,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::LeftUp => "ls.up",
            Self::LeftDown => "ls.down",
            Self::LeftLeft => "ls.left",
            Self::LeftRight => "ls.right",
            Self::RightUp => "rs.up",
            Self::RightDown => "rs.down",
            Self::RightLeft => "rs.left",
            Self::RightRight => "rs.right",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::LeftUp => "Left stick up",
            Self::LeftDown => "Left stick down",
            Self::LeftLeft => "Left stick left",
            Self::LeftRight => "Left stick right",
            Self::RightUp => "Right stick up",
            Self::RightDown => "Right stick down",
            Self::RightLeft => "Right stick left",
            Self::RightRight => "Right stick right",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }
}

/// What a key or mouse button produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KbmTarget {
    /// One or several pad buttons (a trigger bit also pulls that trigger fully).
    Buttons(u32),
    Stick(StickDir),
}

impl KbmTarget {
    pub fn key(self) -> String {
        match self {
            Self::Buttons(mask) => btn::mask_to_key(mask),
            Self::Stick(dir) => dir.key().to_owned(),
        }
    }
    pub fn from_key(text: &str) -> Option<Self> {
        StickDir::from_key(text.trim())
            .map(Self::Stick)
            .or_else(|| btn::mask_from_key(text).map(Self::Buttons))
    }
    pub fn label(self) -> String {
        match self {
            Self::Buttons(mask) => btn::mask_label(mask),
            Self::Stick(dir) => dir.label().to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MouseStick {
    Off,
    Left,
    #[default]
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KbmProfile {
    /// `(scancode, target)`; one scancode appears at most once.
    pub keys: Vec<(u32, KbmTarget)>,
    /// `(mouse button 1..=5, target)`.
    pub mouse_buttons: Vec<(u8, KbmTarget)>,
    pub mouse_stick: MouseStick,
    /// 0.1..=5. At 1.0 a mouse speed of 2000 px/s is full deflection.
    pub mouse_sensitivity: f32,
    pub mouse_invert_y: bool,
}

pub mod sc {
    pub const A: u32 = 4;
    pub const D: u32 = 7;
    pub const E: u32 = 8;
    pub const Q: u32 = 20;
    pub const R: u32 = 21;
    pub const S: u32 = 22;
    pub const W: u32 = 26;
    pub const C: u32 = 6;
    pub const V: u32 = 25;
    pub const Z: u32 = 29;
    pub const X: u32 = 27;
    pub const RETURN: u32 = 40;
    pub const ESCAPE: u32 = 41;
    pub const TAB: u32 = 43;
    pub const SPACE: u32 = 44;
    pub const F10: u32 = 67;
    pub const INSERT: u32 = 73;
    pub const RIGHT: u32 = 79;
    pub const LEFT: u32 = 80;
    pub const DOWN: u32 = 81;
    pub const UP: u32 = 82;
    pub const LSHIFT: u32 = 225;
    pub const F: u32 = 9;
}

/// Keys that open and close the overlay; never bindable.
pub fn is_reserved_key(scancode: u32) -> bool {
    scancode == sc::F10 || scancode == sc::INSERT
}

impl Default for KbmProfile {
    fn default() -> Self {
        use KbmTarget::{Buttons, Stick};
        Self {
            keys: vec![
                (sc::W, Stick(StickDir::LeftUp)),
                (sc::S, Stick(StickDir::LeftDown)),
                (sc::A, Stick(StickDir::LeftLeft)),
                (sc::D, Stick(StickDir::LeftRight)),
                (sc::UP, Buttons(btn::UP)),
                (sc::DOWN, Buttons(btn::DOWN)),
                (sc::LEFT, Buttons(btn::LEFT)),
                (sc::RIGHT, Buttons(btn::RIGHT)),
                (sc::SPACE, Buttons(btn::CROSS)),
                (sc::E, Buttons(btn::CIRCLE)),
                (sc::Q, Buttons(btn::SQUARE)),
                (sc::R, Buttons(btn::TRIANGLE)),
                (sc::Z, Buttons(btn::L1)),
                (sc::X, Buttons(btn::R1)),
                (sc::C, Buttons(btn::L3)),
                (sc::V, Buttons(btn::R3)),
                (sc::RETURN, Buttons(btn::OPTIONS)),
                (sc::TAB, Buttons(btn::TOUCH_PAD)),
            ],
            mouse_buttons: vec![(1, Buttons(btn::R2)), (2, Buttons(btn::L2))],
            mouse_stick: MouseStick::Right,
            mouse_sensitivity: 1.0,
            mouse_invert_y: false,
        }
    }
}

impl KbmProfile {
    /// Bind `scancode` to `target`. The key's old binding goes, and so does every other key or
    /// mouse button that produced `target`: rebinding replaces, it does not add.
    pub fn bind_key(&mut self, scancode: u32, target: KbmTarget) {
        if is_reserved_key(scancode) {
            return;
        }
        self.unbind(target);
        self.keys.retain(|(k, _)| *k != scancode);
        self.keys.push((scancode, target));
    }
    pub fn bind_mouse(&mut self, button: u8, target: KbmTarget) {
        self.unbind(target);
        self.mouse_buttons.retain(|(b, _)| *b != button);
        self.mouse_buttons.push((button, target));
    }
    /// Nothing produces `target` any more.
    pub fn unbind(&mut self, target: KbmTarget) {
        self.keys.retain(|(_, t)| *t != target);
        self.mouse_buttons.retain(|(_, t)| *t != target);
    }
    pub fn sources_of(&self, target: KbmTarget) -> Vec<String> {
        let mut out: Vec<String> = self
            .keys
            .iter()
            .filter(|(_, t)| *t == target)
            .map(|(k, _)| key_name(*k))
            .collect();
        out.extend(
            self.mouse_buttons
                .iter()
                .filter(|(_, t)| *t == target)
                .map(|(b, _)| mouse_button_name(*b)),
        );
        out
    }
    /// Two inputs bound to one single-button target.
    pub fn conflicts(&self) -> Vec<(KbmTarget, Vec<String>)> {
        let mut seen: Vec<KbmTarget> = Vec::new();
        let mut out = Vec::new();
        for (_, target) in self.keys.iter().chain(
            &self
                .mouse_buttons
                .iter()
                .map(|(b, t)| (u32::from(*b), *t))
                .collect::<Vec<_>>(),
        ) {
            if seen.contains(target) {
                continue;
            }
            seen.push(*target);
            let sources = self.sources_of(*target);
            if sources.len() > 1 {
                out.push((*target, sources));
            }
        }
        out
    }
    pub fn sanitize(&mut self) {
        let mut seen = Vec::new();
        self.keys.retain(|(k, _)| {
            let fresh = !seen.contains(k) && !is_reserved_key(*k);
            seen.push(*k);
            fresh
        });
        self.mouse_buttons.retain(|(b, _)| (1..=5).contains(b));
        self.mouse_sensitivity = if self.mouse_sensitivity.is_finite() {
            self.mouse_sensitivity.clamp(0.1, 5.0)
        } else {
            1.0
        };
    }
}

pub fn key_name(scancode: u32) -> String {
    match scancode {
        4..=29 => ((b'A' + (scancode - 4) as u8) as char).to_string(),
        30..=38 => (scancode - 29).to_string(),
        39 => "0".into(),
        40 => "Enter".into(),
        41 => "Escape".into(),
        42 => "Backspace".into(),
        43 => "Tab".into(),
        44 => "Space".into(),
        58..=69 => format!("F{}", scancode - 57),
        79 => "Right".into(),
        80 => "Left".into(),
        81 => "Down".into(),
        82 => "Up".into(),
        224 => "LCtrl".into(),
        225 => "LShift".into(),
        226 => "LAlt".into(),
        228 => "RCtrl".into(),
        229 => "RShift".into(),
        230 => "RAlt".into(),
        other => format!("Key{other}"),
    }
}

pub fn key_from_name(name: &str) -> Option<u32> {
    if let Some(rest) = name.strip_prefix("Key") {
        return rest.parse().ok();
    }
    (4..=230).find(|sc| !key_name(*sc).starts_with("Key") && key_name(*sc) == name)
}

pub fn mouse_button_name(button: u8) -> String {
    match button {
        1 => "Mouse left".into(),
        2 => "Mouse right".into(),
        3 => "Mouse middle".into(),
        n => format!("Mouse {n}"),
    }
}

/// Live keyboard and mouse state, fed by sv-input (from polled keyboard state and motion events).
#[derive(Clone, Debug, Default)]
pub struct KbmState {
    keys: Vec<u32>,
    mouse: u8,
    dx: f32,
    dy: f32,
}

impl KbmState {
    pub fn key(&mut self, scancode: u32, down: bool) {
        self.keys.retain(|k| *k != scancode);
        if down {
            self.keys.push(scancode);
        }
    }
    pub fn mouse_button(&mut self, button: u8, down: bool) {
        if (1..=5).contains(&button) {
            let bit = 1 << (button - 1);
            if down {
                self.mouse |= bit;
            } else {
                self.mouse &= !bit;
            }
        }
    }
    pub fn mouse_motion(&mut self, dx: f32, dy: f32) {
        self.dx += dx;
        self.dy += dy;
    }
    /// Release everything (overlay opened, focus lost).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn held_keys(&self) -> &[u32] {
        &self.keys
    }

    /// Build the keyboard+mouse contribution for `dt` seconds and consume the mouse motion.
    pub fn sample(&mut self, profile: &KbmProfile, dt: f32) -> PadSample {
        let mut out = PadSample::NEUTRAL;
        let mut stick = [0i8; 4]; // lx, ly, rx, ry (-1/0/+1 each)
        let mut apply = |target: KbmTarget, out: &mut PadSample| match target {
            KbmTarget::Buttons(mask) => {
                out.buttons |= mask & btn::ALL_MASK;
                if mask & btn::L2 != 0 {
                    out.l2 = 255;
                }
                if mask & btn::R2 != 0 {
                    out.r2 = 255;
                }
            }
            KbmTarget::Stick(dir) => match dir {
                StickDir::LeftUp => stick[1] -= 1,
                StickDir::LeftDown => stick[1] += 1,
                StickDir::LeftLeft => stick[0] -= 1,
                StickDir::LeftRight => stick[0] += 1,
                StickDir::RightUp => stick[3] -= 1,
                StickDir::RightDown => stick[3] += 1,
                StickDir::RightLeft => stick[2] -= 1,
                StickDir::RightRight => stick[2] += 1,
            },
        };
        for (code, target) in &profile.keys {
            if self.keys.contains(code) {
                apply(*target, &mut out);
            }
        }
        for (button, target) in &profile.mouse_buttons {
            if self.mouse & (1 << (button - 1)) != 0 {
                apply(*target, &mut out);
            }
        }
        let unit = |x: i8, y: i8| {
            let (x, y) = (f32::from(x.clamp(-1, 1)), f32::from(y.clamp(-1, 1)));
            let n = x.hypot(y);
            if n > 1.0 { (x / n, y / n) } else { (x, y) }
        };
        let (lx, ly) = unit(stick[0], stick[1]);
        let (mut rx, mut ry) = unit(stick[2], stick[3]);

        if profile.mouse_stick != MouseStick::Off && dt > 0.0 {
            let k = profile.mouse_sensitivity / 2000.0 / dt;
            let mx = (self.dx * k).clamp(-1.0, 1.0);
            let my =
                (self.dy * k * if profile.mouse_invert_y { -1.0 } else { 1.0 }).clamp(-1.0, 1.0);
            if profile.mouse_stick == MouseStick::Right {
                rx = if mx.abs() > rx.abs() { mx } else { rx };
                ry = if my.abs() > ry.abs() { my } else { ry };
            } else {
                // Left stick: mouse replaces key input on an axis it moves.
                out.lx = crate::transform::axis_from_f32(mx);
                out.ly = crate::transform::axis_from_f32(my);
            }
        }
        self.dx = 0.0;
        self.dy = 0.0;

        let set = |v: f32| crate::transform::axis_from_f32(v);
        if profile.mouse_stick != MouseStick::Left || (out.lx == 128 && out.ly == 128) {
            out.lx = set(lx);
            out.ly = set(ly);
        } else {
            out.lx = if lx != 0.0 { set(lx) } else { out.lx };
            out.ly = if ly != 0.0 { set(ly) } else { out.ly };
        }
        out.rx = set(rx);
        out.ry = set(ry);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_wasd_space_and_diagonal() {
        let profile = KbmProfile::default();
        let mut kb = KbmState::default();
        kb.key(sc::W, true);
        kb.key(sc::D, true);
        kb.key(sc::SPACE, true);
        let s = kb.sample(&profile, 1.0 / 60.0);
        assert_eq!(s.buttons, btn::CROSS);
        assert!(
            (128 - 91..=128 - 89).contains(&s.ly),
            "up = negative y, normalised diagonal"
        );
        assert!(s.lx > 128 + 80 && s.lx < 128 + 100);
        kb.key(sc::W, false);
        kb.key(sc::D, false);
        kb.key(sc::SPACE, false);
        assert_eq!(kb.sample(&profile, 0.016), PadSample::NEUTRAL);
    }

    #[test]
    fn opposite_keys_cancel_and_triggers_pull_fully() {
        let profile = KbmProfile::default();
        let mut kb = KbmState::default();
        kb.key(sc::A, true);
        kb.key(sc::D, true);
        kb.mouse_button(2, true);
        let s = kb.sample(&profile, 0.016);
        assert_eq!(s.lx, 128);
        assert_eq!((s.buttons, s.l2), (btn::L2, 255));
    }

    #[test]
    fn mouse_drives_right_stick_with_sensitivity_and_invert() {
        let mut profile = KbmProfile::default();
        let mut kb = KbmState::default();
        kb.mouse_motion(16.0, 0.0); // 16 px in 1/60 s = 960 px/s
        let s = kb.sample(&profile, 1.0 / 60.0);
        assert!((128 + 55..=128 + 66).contains(&s.rx), "got {}", s.rx);
        assert_eq!(
            kb.sample(&profile, 1.0 / 60.0).rx,
            128,
            "motion is consumed"
        );
        profile.mouse_sensitivity = 2.0;
        kb.mouse_motion(16.0, 0.0);
        assert!(kb.sample(&profile, 1.0 / 60.0).rx > 128 + 110);
        profile.mouse_invert_y = true;
        kb.mouse_motion(0.0, 10.0);
        assert!(kb.sample(&profile, 1.0 / 60.0).ry < 128);
        kb.mouse_button(1, true);
        assert_eq!(kb.sample(&profile, 0.016).r2, 255);
    }

    #[test]
    fn rebinding_and_reserved_keys() {
        let mut profile = KbmProfile::default();
        profile.bind_key(sc::F, KbmTarget::Buttons(btn::CROSS));
        assert_eq!(
            profile.sources_of(KbmTarget::Buttons(btn::CROSS)),
            vec!["F"]
        );
        profile.bind_key(sc::F10, KbmTarget::Buttons(btn::CIRCLE));
        assert!(!profile.keys.iter().any(|(k, _)| *k == sc::F10));
        profile.unbind(KbmTarget::Buttons(btn::CROSS));
        assert!(
            profile
                .sources_of(KbmTarget::Buttons(btn::CROSS))
                .is_empty()
        );
        profile.mouse_buttons.push((4, KbmTarget::Buttons(btn::R2)));
        assert_eq!(
            profile.conflicts().len(),
            1,
            "R2 from F and two mouse buttons"
        );
    }

    #[test]
    fn key_names_round_trip() {
        for code in [4, 29, 30, 39, 40, 44, 58, 69, 79, 225, 100] {
            assert_eq!(key_from_name(&key_name(code)), Some(code), "{code}");
        }
    }
}
