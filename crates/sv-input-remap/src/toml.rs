//! TOML persistence (`skylinevice-controls.toml`), written and read by hand like the overlay's
//! `options.rs`: a small, tolerant subset (tables, `key = value`, strings, numbers, booleans).
//! Unknown keys and bad values are skipped; the file never fails to load.
//!
//! ```toml
//! version = 1
//! [profile.default]              # also [class.dualsense], [device."serial:ABC"]
//! swap_sticks = false
//! vibration = 1.000
//! trigger_effect = 1.000
//! lightbar = "game"              # "off" | "#rrggbb"
//! left.dead_inner = 0.050        # .dead_outer .curve .invert_x .invert_y; same for right.*
//! l2.threshold = 128             # or "raw"; l2.dead_inner/.dead_outer/.curve; same for r2.*
//! map.cross = "circle"           # only non-identity inputs; "none" = unbound, "r1+cross" = combo
//! chord.0 = "l1+r1>options"      # held together -> output
//! [kbm]
//! keys_custom = true
//! mouse.sensitivity = 1.000
//! mouse.stick = "right"          # "left" | "off"
//! key.W = "ls.up"                # key name -> button(s) or stick direction
//! mouse.button1 = "r2"
//! ```

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::btn;
use crate::kbm::{self, KbmProfile, KbmTarget, MouseStick};
use crate::profile::{
    Chord, DeviceClass, DeviceEntry, Lightbar, Profile, ProfileSet, StickConfig, TriggerConfig,
};

pub const CONTROLS_FILE: &str = "skylinevice-controls.toml";

/// Next to `sibling` (the overlay settings file), else beside the executable, as `options.rs`.
pub fn default_path(sibling: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = sibling.and_then(Path::parent) {
        return Some(dir.join(CONTROLS_FILE));
    }
    Some(std::env::current_exe().ok()?.parent()?.join(CONTROLS_FILE))
}

pub fn load(path: &Path) -> ProfileSet {
    std::fs::read_to_string(path)
        .map(|text| from_toml(&text))
        .unwrap_or_default()
}

pub fn save(set: &ProfileSet, path: &Path) -> std::io::Result<()> {
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, to_toml(set))?;
    std::fs::rename(&tmp, path)
}

fn text_safe(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .map(|c| if c == '"' || c == '\\' { '\'' } else { c })
        .collect()
}

fn write_profile(out: &mut String, p: &Profile) {
    let _ = writeln!(out, "swap_sticks = {}", p.swap_sticks);
    let _ = writeln!(out, "vibration = {:.3}", p.vibration);
    let _ = writeln!(out, "trigger_effect = {:.3}", p.trigger_effect);
    let lightbar = match p.lightbar {
        Lightbar::Game => "game".to_owned(),
        Lightbar::Off => "off".to_owned(),
        Lightbar::Fixed([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}"),
    };
    let _ = writeln!(out, "lightbar = \"{lightbar}\"");
    for (name, s) in [("left", &p.left), ("right", &p.right)] {
        let _ = writeln!(out, "{name}.dead_inner = {:.3}", s.dead_inner);
        let _ = writeln!(out, "{name}.dead_outer = {:.3}", s.dead_outer);
        let _ = writeln!(out, "{name}.curve = {:.3}", s.curve);
        let _ = writeln!(out, "{name}.invert_x = {}", s.invert_x);
        let _ = writeln!(out, "{name}.invert_y = {}", s.invert_y);
    }
    for (name, t) in [("l2", &p.l2), ("r2", &p.r2)] {
        let _ = writeln!(out, "{name}.dead_inner = {:.3}", t.dead_inner);
        let _ = writeln!(out, "{name}.dead_outer = {:.3}", t.dead_outer);
        let _ = writeln!(out, "{name}.curve = {:.3}", t.curve);
        match t.threshold {
            Some(v) => {
                let _ = writeln!(out, "{name}.threshold = {v}");
            }
            None => {
                let _ = writeln!(out, "{name}.threshold = \"raw\"");
            }
        }
    }
    for (i, &bit) in btn::ALL.iter().enumerate() {
        if p.buttons.targets[i] != bit {
            let _ = writeln!(
                out,
                "map.{} = \"{}\"",
                btn::key(bit),
                btn::mask_to_key(p.buttons.targets[i])
            );
        }
    }
    for (i, c) in p.buttons.chords.iter().enumerate() {
        let _ = writeln!(
            out,
            "chord.{i} = \"{}>{}\"",
            btn::mask_to_key(c.inputs),
            btn::mask_to_key(c.output)
        );
    }
}

pub fn to_toml(set: &ProfileSet) -> String {
    let mut out = String::from(
        "# SkylineVice controller remap profiles. Edited from the overlay (Controls).\n",
    );
    out.push_str("version = 1\n\n[profile.default]\n");
    write_profile(&mut out, &set.default);
    for (class, p) in &set.classes {
        let _ = write!(out, "\n[class.{}]\n", class.key());
        write_profile(&mut out, p);
    }
    for e in &set.devices {
        let _ = write!(out, "\n[device.\"{}\"]\n", text_safe(&e.key));
        let _ = writeln!(out, "name = \"{}\"", text_safe(&e.label));
        write_profile(&mut out, &e.profile);
    }
    let k = &set.kbm;
    out.push_str("\n[kbm]\nkeys_custom = true\n");
    let _ = writeln!(out, "mouse.sensitivity = {:.3}", k.mouse_sensitivity);
    let _ = writeln!(out, "mouse.invert_y = {}", k.mouse_invert_y);
    let stick = match k.mouse_stick {
        MouseStick::Off => "off",
        MouseStick::Left => "left",
        MouseStick::Right => "right",
    };
    let _ = writeln!(out, "mouse.stick = \"{stick}\"");
    for (code, target) in &k.keys {
        let _ = writeln!(out, "key.{} = \"{}\"", kbm::key_name(*code), target.key());
    }
    for (button, target) in &k.mouse_buttons {
        let _ = writeln!(out, "mouse.button{button} = \"{}\"", target.key());
    }
    out
}

enum Section {
    None,
    Pad(PadSlot),
    Kbm,
}

enum PadSlot {
    Default,
    Class(DeviceClass),
    Device(usize),
}

pub fn from_toml(text: &str) -> ProfileSet {
    let mut set = ProfileSet::default();
    let mut section = Section::None;
    let mut keys_reset = false;
    for raw_line in text.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = parse_header(header.trim(), &mut set);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), unquote(value.trim()));
        match &section {
            Section::None => {}
            Section::Pad(slot) => {
                let profile = match slot {
                    PadSlot::Default => &mut set.default,
                    PadSlot::Class(c) => match set.classes.iter_mut().find(|(k, _)| k == c) {
                        Some((_, p)) => p,
                        None => continue,
                    },
                    PadSlot::Device(i) => match set.devices.get_mut(*i) {
                        Some(e) => {
                            if key == "name" {
                                e.label = value.to_owned();
                                continue;
                            }
                            &mut e.profile
                        }
                        None => continue,
                    },
                };
                apply_profile_key(profile, key, value);
            }
            Section::Kbm => {
                if key == "keys_custom" && value == "true" && !keys_reset {
                    set.kbm.keys.clear();
                    set.kbm.mouse_buttons.clear();
                    keys_reset = true;
                } else {
                    apply_kbm_key(&mut set.kbm, key, value);
                }
            }
        }
    }
    set.sanitize();
    set
}

fn parse_header(header: &str, set: &mut ProfileSet) -> Section {
    if header == "kbm" {
        return Section::Kbm;
    }
    if header == "profile.default" {
        return Section::Pad(PadSlot::Default);
    }
    if let Some(name) = header.strip_prefix("class.") {
        let Some(class) = DeviceClass::from_key(name.trim()) else {
            return Section::None;
        };
        if !set.classes.iter().any(|(c, _)| *c == class) {
            set.classes.push((class, Profile::default()));
        }
        return Section::Pad(PadSlot::Class(class));
    }
    if let Some(name) = header.strip_prefix("device.") {
        let key = unquote(name.trim()).to_owned();
        if key.is_empty() {
            return Section::None;
        }
        if let Some(i) = set.devices.iter().position(|e| e.key == key) {
            return Section::Pad(PadSlot::Device(i));
        }
        set.devices.push(DeviceEntry {
            key,
            label: String::new(),
            profile: Profile::default(),
        });
        return Section::Pad(PadSlot::Device(set.devices.len() - 1));
    }
    Section::None
}

/// Cut a `#` comment that is not inside a string.
fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value)
}

fn flag(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn number(value: &str) -> Option<f32> {
    value.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn apply_stick(s: &mut StickConfig, field: &str, value: &str) {
    match field {
        "dead_inner" => s.dead_inner = number(value).unwrap_or(s.dead_inner),
        "dead_outer" => s.dead_outer = number(value).unwrap_or(s.dead_outer),
        "curve" => s.curve = number(value).unwrap_or(s.curve),
        "invert_x" => s.invert_x = flag(value).unwrap_or(s.invert_x),
        "invert_y" => s.invert_y = flag(value).unwrap_or(s.invert_y),
        _ => {}
    }
}

fn apply_trigger(t: &mut TriggerConfig, field: &str, value: &str) {
    match field {
        "dead_inner" => t.dead_inner = number(value).unwrap_or(t.dead_inner),
        "dead_outer" => t.dead_outer = number(value).unwrap_or(t.dead_outer),
        "curve" => t.curve = number(value).unwrap_or(t.curve),
        "threshold" => {
            if value == "raw" {
                t.threshold = None;
            } else if let Ok(v) = value.parse::<u8>() {
                t.threshold = Some(v);
            }
        }
        _ => {}
    }
}

fn apply_profile_key(p: &mut Profile, key: &str, value: &str) {
    match key {
        "swap_sticks" => p.swap_sticks = flag(value).unwrap_or(p.swap_sticks),
        "vibration" => p.vibration = number(value).unwrap_or(p.vibration),
        "trigger_effect" => p.trigger_effect = number(value).unwrap_or(p.trigger_effect),
        "lightbar" => {
            p.lightbar = match value {
                "game" => Lightbar::Game,
                "off" => Lightbar::Off,
                hex => parse_hex(hex).map_or(p.lightbar, Lightbar::Fixed),
            }
        }
        _ => {
            let Some((head, field)) = key.split_once('.') else {
                return;
            };
            match head {
                "left" => apply_stick(&mut p.left, field, value),
                "right" => apply_stick(&mut p.right, field, value),
                "l2" => apply_trigger(&mut p.l2, field, value),
                "r2" => apply_trigger(&mut p.r2, field, value),
                "map" => {
                    if let (Some(bit), Some(mask)) =
                        (btn::from_key(field), btn::mask_from_key(value))
                    {
                        p.buttons.set_target(bit, mask);
                    }
                }
                "chord" => {
                    if let Some((inputs, output)) = value.split_once('>') {
                        if let (Some(inputs), Some(output)) =
                            (btn::mask_from_key(inputs), btn::mask_from_key(output))
                        {
                            p.buttons.chords.push(Chord { inputs, output });
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn apply_kbm_key(k: &mut KbmProfile, key: &str, value: &str) {
    match key {
        "mouse.sensitivity" => k.mouse_sensitivity = number(value).unwrap_or(k.mouse_sensitivity),
        "mouse.invert_y" => k.mouse_invert_y = flag(value).unwrap_or(k.mouse_invert_y),
        "mouse.stick" => {
            k.mouse_stick = match value {
                "off" => MouseStick::Off,
                "left" => MouseStick::Left,
                "right" => MouseStick::Right,
                _ => k.mouse_stick,
            }
        }
        _ => {
            if let Some(name) = key.strip_prefix("key.") {
                if let (Some(code), Some(target)) =
                    (kbm::key_from_name(name), KbmTarget::from_key(value))
                {
                    k.keys.retain(|(c, _)| *c != code);
                    k.keys.push((code, target));
                }
            } else if let Some(n) = key.strip_prefix("mouse.button") {
                if let (Ok(button), Some(target)) = (n.parse::<u8>(), KbmTarget::from_key(value)) {
                    k.mouse_buttons.retain(|(b, _)| *b != button);
                    k.mouse_buttons.push((button, target));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kbm::sc;
    use crate::profile::{DeviceId, Scope};

    fn busy_set() -> ProfileSet {
        let mut set = ProfileSet::default();
        {
            let p = set.profile_mut(&Scope::Default, "");
            p.vibration = 0.5;
            p.swap_sticks = true;
        }
        {
            let p = set.profile_mut(&Scope::Class(DeviceClass::DualSense), "");
            p.buttons.bind_output(btn::CROSS, btn::CIRCLE, true);
            p.buttons.set_target(btn::R1, btn::R1 | btn::CROSS);
            p.buttons.unbind_output(btn::TOUCH_PAD);
            p.buttons.bind_chord(btn::OPTIONS, btn::L1 | btn::R1);
            p.left = StickConfig {
                dead_inner: 0.125,
                dead_outer: 0.875,
                curve: 1.5,
                invert_x: true,
                invert_y: true,
            };
            p.r2.threshold = Some(96);
            p.l2.dead_inner = 0.25;
            p.trigger_effect = 0.25;
            p.lightbar = Lightbar::Fixed([0x12, 0xab, 0xff]);
        }
        let id = DeviceId {
            guid: "03000000".into(),
            serial: "AB:CD".into(),
        };
        set.profile_mut(&Scope::Device(id.key()), "Pad # one")
            .right
            .curve = 2.0;
        set.kbm.bind_key(sc::F, KbmTarget::Buttons(btn::CROSS));
        set.kbm.unbind(KbmTarget::Buttons(btn::TOUCH_PAD));
        set.kbm.mouse_sensitivity = 2.5;
        set.kbm.mouse_stick = MouseStick::Left;
        set
    }

    #[test]
    fn identity_set_round_trips_to_identity() {
        let text = to_toml(&ProfileSet::default());
        let back = from_toml(&text);
        assert!(back.is_identity(), "{text}");
        assert_eq!(back, ProfileSet::default());
    }

    #[test]
    fn busy_set_round_trips() {
        let set = busy_set();
        let text = to_toml(&set);
        let back = from_toml(&text);
        assert_eq!(back, set, "{text}");
        assert_eq!(to_toml(&back), text);
    }

    #[test]
    fn garbage_and_unknown_keys_are_ignored() {
        let set = from_toml(
            "[profile.default]\nvibration = nan\nleft.curve = 99\nmap.cross = \"banana\"\nmap.l1 = \"r1\"\nwhat = 1\n[class.nope]\nvibration = 0\n[kbm]\nkey.Nope = \"cross\"\n",
        );
        assert_eq!(set.default.vibration, 1.0);
        assert_eq!(set.default.left.curve, 3.0, "clamped");
        assert_eq!(set.default.buttons.target(btn::CROSS), btn::CROSS);
        assert_eq!(set.default.buttons.target(btn::L1), btn::R1);
        assert!(set.classes.is_empty());
        assert_eq!(set.kbm, KbmProfile::default());
    }

    #[test]
    fn save_and_load_through_a_file() {
        let dir = std::env::temp_dir().join(format!("sv-remap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONTROLS_FILE);
        let set = busy_set();
        save(&set, &path).unwrap();
        assert_eq!(load(&path), set);
        assert!(load(&dir.join("missing.toml")).is_identity());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolution_prefers_device_then_class_then_default() {
        let set = busy_set();
        let id = DeviceId {
            guid: "03000000".into(),
            serial: "AB:CD".into(),
        };
        assert!(matches!(
            set.resolve(&id, DeviceClass::DualSense).1,
            Scope::Device(_)
        ));
        let other = DeviceId {
            guid: "x".into(),
            serial: String::new(),
        };
        assert_eq!(
            set.resolve(&other, DeviceClass::DualSense).1,
            Scope::Class(DeviceClass::DualSense)
        );
        assert_eq!(set.resolve(&other, DeviceClass::Xbox).1, Scope::Default);
    }
}
