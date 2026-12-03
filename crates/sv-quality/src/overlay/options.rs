//! SkylineVice overlay settings and the title's own options, persisted to
//! `skylinevice-overlay.toml` next to the executable.
//!
//! Overlay settings are typed fields. Title subsystems add their own switches and numbers with
//! [`Settings::register`]; the Settings tab draws them under "Title options", edits apply live,
//! the host polls [`Settings::take_custom_changes`], and values are saved by key. An option that
//! only takes effect at the next start sets `restart`, and the panel says so.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "skylinevice-overlay.toml";

macro_rules! choice_enum {
    ($(#[$m:meta])* $name:ident { $($variant:ident => $key:literal, $label:literal;)+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name {
            #[default]
            $($variant,)+
        }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
            pub fn label(self) -> &'static str {
                match self { $(Self::$variant => $label,)+ }
            }
            fn key(self) -> &'static str {
                match self { $(Self::$variant => $key,)+ }
            }
            fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|choice| choice.key() == value)
            }
        }
    };
}

choice_enum! {
    /// Panel size on top of the display-height scale.
    PanelSize {
        Auto => "auto", "Auto";
        Compact => "compact", "0.8×";
        Large => "large", "1.25×";
        Larger => "larger", "1.5×";
    }
}

impl PanelSize {
    pub fn factor(self) -> f32 {
        match self {
            Self::Auto => 1.0,
            Self::Compact => 0.8,
            Self::Large => 1.25,
            Self::Larger => 1.5,
        }
    }
}

choice_enum! {
    /// Edge the sheet sits on.
    Side {
        Left => "left", "Left";
        Right => "right", "Right";
    }
}

choice_enum! {
    /// Corner of the compact FPS overlay.
    Corner {
        TopRight => "top-right", "Top right";
        TopLeft => "top-left", "Top left";
        BottomRight => "bottom-right", "Bottom right";
        BottomLeft => "bottom-left", "Bottom left";
    }
}

choice_enum! {
    /// What the FPS overlay shows.
    HudDetail {
        Compact => "compact", "Compact";
        Detailed => "detailed", "Detailed";
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomKind {
    Toggle,
    /// `minimum..=maximum` in `step`s, shown as `value / divisor`.
    Number {
        minimum: i32,
        maximum: i32,
        step: i32,
        divisor: u32,
    },
}

/// An option a title subsystem describes; the panel draws and edits it.
#[derive(Clone, Debug)]
pub struct CustomOption {
    /// Stable persistence key (`[a-z0-9_.]`).
    pub key: String,
    pub label: String,
    /// Optional second line under the label.
    pub detail: String,
    pub kind: CustomKind,
    pub value: i32,
    pub default: i32,
    /// Takes effect at the next start.
    pub restart: bool,
}

impl CustomOption {
    pub fn toggle(key: &str, label: &str, detail: &str, default: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            detail: detail.into(),
            kind: CustomKind::Toggle,
            value: i32::from(default),
            default: i32::from(default),
            restart: false,
        }
    }

    pub fn number(
        key: &str,
        label: &str,
        detail: &str,
        (minimum, maximum): (i32, i32),
        step: i32,
        divisor: u32,
        default: i32,
    ) -> Self {
        let default = default.clamp(minimum, maximum);
        Self {
            key: key.into(),
            label: label.into(),
            detail: detail.into(),
            kind: CustomKind::Number {
                minimum,
                maximum,
                step: step.max(1),
                divisor: divisor.max(1),
            },
            value: default,
            default,
            restart: false,
        }
    }

    pub fn needs_restart(mut self) -> Self {
        self.restart = true;
        self
    }

    pub(crate) fn clamp(&self, value: i32) -> i32 {
        match self.kind {
            CustomKind::Toggle => i32::from(value != 0),
            CustomKind::Number {
                minimum, maximum, ..
            } => value.clamp(minimum, maximum),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Basics {
    /// Compact FPS overlay while the panel is closed.
    pub hud: bool,
    pub hud_detail: HudDetail,
    pub hud_corner: Corner,
    /// 0.2..=1.0
    pub hud_opacity: f32,
    /// Measure GPU frame time with timestamp queries. Off records and reads no queries.
    pub gpu_timing: bool,
    pub frame_graph: bool,
    pub startup_hint: bool,
    pub panel_size: PanelSize,
    pub panel_side: Side,
}

impl Default for Basics {
    fn default() -> Self {
        Self {
            hud: false,
            hud_detail: HudDetail::Compact,
            hud_corner: Corner::TopRight,
            hud_opacity: 185.0 / 255.0,
            gpu_timing: true,
            frame_graph: true,
            startup_hint: true,
            panel_size: PanelSize::Auto,
            panel_side: Side::Left,
        }
    }
}

#[derive(Default)]
pub struct Settings {
    pub basics: Basics,
    pub(super) graphics: super::graphics::GraphicsSettings,
    custom: Vec<CustomOption>,
    changes: Vec<(usize, i32)>,
    saved_custom: Vec<(String, i32)>,
    dirty: bool,
}

impl Settings {
    /// `skylinevice-overlay.toml` in the directory of the running executable.
    pub fn default_path() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join(SETTINGS_FILE))
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map(|text| Self::from_toml(&text))
            .unwrap_or_default()
    }

    /// Describe a title option. Returns its index for [`Settings::custom_value`]. A saved value
    /// from an earlier run is restored immediately.
    pub fn register(&mut self, mut option: CustomOption) -> usize {
        if let Some((_, value)) = self.saved_custom.iter().find(|(key, _)| *key == option.key) {
            option.value = option.clamp(*value);
        }
        self.custom.push(option);
        self.custom.len() - 1
    }

    pub fn custom(&self) -> &[CustomOption] {
        &self.custom
    }

    pub fn custom_value(&self, index: usize) -> i32 {
        self.custom.get(index).map_or(0, |option| option.value)
    }

    /// Set from the host. Saved, not reported as a user change.
    pub fn set_custom(&mut self, index: usize, value: i32) {
        if let Some(option) = self.custom.get_mut(index) {
            let value = option.clamp(value);
            if option.value != value {
                option.value = value;
                self.dirty = true;
            }
        }
    }

    /// A panel edit; reported through `take_custom_changes`.
    pub(crate) fn edit_custom(&mut self, index: usize, value: i32) {
        if let Some(option) = self.custom.get_mut(index) {
            let value = option.clamp(value);
            if option.value != value {
                option.value = value;
                self.dirty = true;
                self.changes.push((index, value));
            }
        }
    }

    /// Edits the user made in the panel since the last call: apply them to the subsystem.
    pub fn take_custom_changes(&mut self) -> Vec<(usize, i32)> {
        std::mem::take(&mut self.changes)
    }

    pub(crate) fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub(crate) fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn reset_basics(&mut self) {
        self.basics = Basics::default();
        self.dirty = true;
    }

    pub fn from_toml(text: &str) -> Self {
        let mut settings = Self::default();
        let b = &mut settings.basics;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim().trim_matches('"'));
            let flag = || match value {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
            match key {
                "hud" => b.hud = flag().unwrap_or(b.hud),
                "hud_detail" => b.hud_detail = HudDetail::parse(value).unwrap_or(b.hud_detail),
                "hud_corner" => b.hud_corner = Corner::parse(value).unwrap_or(b.hud_corner),
                "hud_opacity" => {
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            b.hud_opacity = v.clamp(0.2, 1.0);
                        }
                    }
                }
                "gpu_timing" => b.gpu_timing = flag().unwrap_or(b.gpu_timing),
                "frame_graph" => b.frame_graph = flag().unwrap_or(b.frame_graph),
                "startup_hint" => b.startup_hint = flag().unwrap_or(b.startup_hint),
                "panel_size" => b.panel_size = PanelSize::parse(value).unwrap_or(b.panel_size),
                "panel_side" => b.panel_side = Side::parse(value).unwrap_or(b.panel_side),
                _ => {
                    settings.graphics.read_option(key, value);
                    if let Some(name) = key.strip_prefix("custom.") {
                        let number = match value {
                            "true" => Some(1),
                            "false" => Some(0),
                            other => other.parse::<i32>().ok(),
                        };
                        if let Some(number) = number {
                            settings.saved_custom.push((name.to_owned(), number));
                        }
                    }
                }
            }
        }
        settings
    }

    pub fn to_toml(&self) -> String {
        let b = &self.basics;
        let mut out = String::from(
            "# SkylineVice overlay settings. Edited from the overlay (F10 or Insert).\n",
        );
        let _ = writeln!(out, "hud = {}", b.hud);
        let _ = writeln!(out, "hud_detail = \"{}\"", b.hud_detail.key());
        let _ = writeln!(out, "hud_corner = \"{}\"", b.hud_corner.key());
        let _ = writeln!(out, "hud_opacity = {:.2}", b.hud_opacity);
        let _ = writeln!(out, "gpu_timing = {}", b.gpu_timing);
        let _ = writeln!(out, "frame_graph = {}", b.frame_graph);
        let _ = writeln!(out, "startup_hint = {}", b.startup_hint);
        let _ = writeln!(out, "panel_size = \"{}\"", b.panel_size.key());
        let _ = writeln!(out, "panel_side = \"{}\"", b.panel_side.key());
        for option in &self.custom {
            let _ = writeln!(out, "custom.{} = {}", option.key, option.value);
        }
        self.graphics.write_options(&mut out);
        // Keep saved values of options not registered this run.
        for (key, value) in &self.saved_custom {
            if !self.custom.iter().any(|option| option.key == *key) {
                let _ = writeln!(out, "custom.{key} = {value}");
            }
        }
        out
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml())?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics_and_custom_round_trip() {
        let mut settings = Settings::default();
        settings.basics.hud = true;
        settings.basics.hud_corner = Corner::BottomLeft;
        settings.basics.panel_size = PanelSize::Large;
        let n = settings.register(CustomOption::number(
            "lod",
            "LOD bias",
            "",
            (0, 10),
            1,
            1,
            5,
        ));
        settings.edit_custom(n, 99);
        assert_eq!(settings.custom_value(n), 10);
        let text = settings.to_toml();
        let mut back = Settings::from_toml(&text);
        assert!(back.basics.hud);
        assert_eq!(back.basics.hud_corner, Corner::BottomLeft);
        assert_eq!(back.basics.panel_size, PanelSize::Large);
        let n2 = back.register(CustomOption::number(
            "lod",
            "LOD bias",
            "",
            (0, 10),
            1,
            1,
            5,
        ));
        assert_eq!(back.custom_value(n2), 10);
        assert_eq!(settings.take_custom_changes(), vec![(0, 10)]);
    }

    #[test]
    fn bad_values_fall_back() {
        let s = Settings::from_toml("hud = maybe\nhud_opacity = nan\nhud_corner = \"middle\"");
        assert_eq!(s.basics, Basics::default());
    }
}
