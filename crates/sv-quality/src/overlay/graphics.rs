//! Graphics page and persisted *requested* settings. The renderer does not read these values.
//! Keep the retail binding/phase decision on the engine side, not in this UI.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

use egui::{Button, RichText, Ui, vec2};

use super::theme::{AMBER_TEXT, BLUE_TEXT, MUTED, TARGET};

const CATALOG_TSV: &str = include_str!("quality-knobs-overlay.tsv");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Page {
    #[default]
    Display,
    Graphics,
    Advanced,
    RayTracing,
    Upscaling,
}

impl Page {
    pub(super) const ALL: [Self; 5] = [
        Self::Display,
        Self::Graphics,
        Self::Advanced,
        Self::RayTracing,
        Self::Upscaling,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Graphics => "Graphics",
            Self::Advanced => "Advanced Graphics",
            Self::RayTracing => "Ray Tracing",
            Self::Upscaling => "Upscaling",
        }
    }
}

struct Knob {
    key: &'static str,
    page: Page,
    group: &'static str,
    #[cfg(test)]
    kind: &'static str,
    labels: Vec<&'static str>,
    base: Option<f64>,
    pro: Option<f64>,
    choices: Vec<f64>,
    timing: &'static str,
    limits: &'static str,
}

impl Knob {
    fn formatted(&self, value: Option<f64>) -> String {
        let Some(value) = value else {
            return "Engine-selected".into();
        };
        if value >= 0.0 && value.fract() == 0.0 {
            if let Some(label) = self
                .labels
                .get(value as usize)
                .filter(|label| !label.is_empty())
            {
                return (*label).into();
            }
        }
        value.to_string()
    }
}

static KNOBS: LazyLock<Vec<Knob>> = LazyLock::new(|| {
    CATALOG_TSV
        .lines()
        .skip(1)
        .map(|row| {
            let fields: Vec<_> = row.split('\t').collect();
            let base = fields[17].parse().ok();
            let pro = fields[18].parse().ok();
            let mut choices: Vec<f64> = [base, pro].into_iter().flatten().collect();
            choices.sort_by(f64::total_cmp);
            choices.dedup();
            Knob {
                key: fields[0],
                page: Page::ALL
                    .into_iter()
                    .find(|p| p.label() == fields[1])
                    .expect("catalog page"),
                group: fields[2],
                #[cfg(test)]
                kind: fields[3],
                labels: fields[7].split('|').collect(),
                base,
                pro,
                choices,
                timing: fields[19],
                limits: fields[22],
            }
        })
        .collect()
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Profile {
    #[default]
    Ps5,
    Ps5Pro,
    PcMax,
    Custom,
}

impl Profile {
    const ALL: [Self; 4] = [Self::Ps5, Self::Ps5Pro, Self::PcMax, Self::Custom];

    fn key(self) -> &'static str {
        match self {
            Self::Ps5 => "ps5",
            Self::Ps5Pro => "ps5-pro",
            Self::PcMax => "pc-max",
            Self::Custom => "custom",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Ps5 => "PS5",
            Self::Ps5Pro => "PS5 Pro",
            Self::PcMax => "PC Max",
            Self::Custom => "Custom",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == value)
    }

    fn value(self, knob: &Knob) -> Option<f64> {
        match self {
            Self::Ps5 => knob.base,
            // Deliberately never substitute a Scarlett Ultra approximation or
            // turn Pro's RT-plus-raster combinations into independent maxima.
            Self::Ps5Pro | Self::PcMax => knob.pro,
            Self::Custom => unreachable!("custom values need a reset profile"),
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct GraphicsSettings {
    profile: Profile,
    reset_profile: Profile,
    overrides: BTreeMap<&'static str, f64>,
}

impl GraphicsSettings {
    fn value(&self, knob: &Knob) -> Option<f64> {
        if self.profile == Profile::Custom {
            return self
                .overrides
                .get(knob.key)
                .copied()
                .or_else(|| self.reset_profile.value(knob));
        }
        self.profile.value(knob)
    }

    fn select(&mut self, profile: Profile) -> bool {
        if self.profile == profile {
            return false;
        }
        self.reset_profile = if profile == Profile::Custom {
            self.profile
        } else {
            profile
        };
        self.overrides.clear();
        self.profile = profile;
        true
    }

    fn reset(&mut self) -> bool {
        self.select(self.reset_profile)
    }

    fn edit(&mut self, knob: &Knob, value: f64) -> bool {
        if !knob.choices.contains(&value) || self.value(knob) == Some(value) {
            return false;
        }
        self.select(Profile::Custom);
        if self.reset_profile.value(knob) == Some(value) {
            self.overrides.remove(knob.key);
        } else {
            self.overrides.insert(knob.key, value);
        }
        true
    }

    pub(super) fn read_option(&mut self, key: &str, value: &str) {
        match key {
            "graphics_quality.profile" => {
                if let Some(profile) = Profile::parse(value) {
                    self.profile = profile;
                }
            }
            "graphics_quality.reset_profile" => {
                if let Some(profile) = Profile::parse(value).filter(|p| *p != Profile::Custom) {
                    self.reset_profile = profile;
                }
            }
            _ => {
                if let Some(key) = key.strip_prefix("graphics_quality.override.") {
                    if let Some((knob, value)) = KNOBS
                        .iter()
                        .find(|knob| knob.key == key)
                        .zip(value.parse::<f64>().ok())
                    {
                        if knob.choices.contains(&value) {
                            self.overrides.insert(knob.key, value);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn write_options(&self, out: &mut String) {
        let _ = writeln!(out, "graphics_quality.profile = \"{}\"", self.profile.key());
        let _ = writeln!(
            out,
            "graphics_quality.reset_profile = \"{}\"",
            self.reset_profile.key()
        );
        if self.profile == Profile::Custom {
            for (key, value) in &self.overrides {
                let _ = writeln!(out, "graphics_quality.override.{key} = {value}");
            }
        }
    }
}

fn button(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let response = ui.add(
        Button::new(label)
            .selected(selected)
            .min_size(vec2(TARGET, TARGET)),
    );
    if response.has_focus() {
        response.scroll_to_me(None);
    }
    response
}

pub(super) fn show(ui: &mut Ui, page: &mut Page, settings: &mut GraphicsSettings) -> bool {
    let mut dirty = false;
    ui.heading("Graphics quality");
    ui.label(
        RichText::new("Preview • Settings are saved, not applied to retail.").color(AMBER_TEXT),
    );
    ui.horizontal_wrapped(|ui| {
        for profile in Profile::ALL {
            if button(ui, profile.label(), settings.profile == profile).clicked() {
                dirty |= settings.select(profile);
            }
        }
        if button(ui, "Reset to profile", false).clicked() {
            dirty |= settings.reset();
        }
    });
    if settings.profile == Profile::PcMax {
        ui.label(
            RichText::new("PC Max keeps the PS5 Pro tier. No higher setting has been admitted.")
                .color(MUTED),
        );
    }
    ui.horizontal_wrapped(|ui| {
        for candidate in Page::ALL {
            if button(ui, candidate.label(), *page == candidate).clicked() {
                *page = candidate;
            }
        }
    });
    if *page == Page::Upscaling {
        ui.label(
            RichText::new("TAA2/TAA2U uses temporal mode 6. PSML (mode 5) is not selectable.")
                .color(MUTED),
        );
    }
    let mut section = "";
    for knob in KNOBS.iter().filter(|knob| knob.page == *page) {
        if section != knob.group {
            section = knob.group;
            ui.separator();
            ui.label(RichText::new(section).strong().color(BLUE_TEXT));
        }
        ui.push_id(knob.key, |ui| {
            ui.add(egui::Label::new(RichText::new(knob.key).strong()).wrap());
            ui.label(RichText::new(knob.timing).small().color(AMBER_TEXT))
                .on_hover_text(knob.limits);
            let value = settings.value(knob);
            if knob.choices.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for &candidate in &knob.choices {
                        if button(
                            ui,
                            &knob.formatted(Some(candidate)),
                            value == Some(candidate),
                        )
                        .clicked()
                        {
                            dirty |= settings.edit(knob, candidate);
                        }
                    }
                });
            } else {
                ui.label(RichText::new(knob.formatted(value)).color(MUTED));
            }
        });
    }
    dirty
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Settings;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_unique_ui_rows_and_complete_serializer_enums() {
        let rows: Vec<_> = CATALOG_TSV
            .lines()
            .skip(1)
            .map(|row| row.split('\t').collect::<Vec<_>>())
            .collect();
        assert_eq!(rows.len(), 132);
        assert_eq!(KNOBS.len(), rows.len());
        let mut keys = HashSet::new();
        for (knob, row) in KNOBS.iter().zip(rows) {
            assert_eq!(row[0], knob.key);
            assert!(keys.insert(knob.key));
            if knob.kind == "enum32" {
                let serializer: Vec<_> = row[24].split('|').collect();
                assert_eq!(
                    serializer.len(),
                    if knob.key == "advancedGraphics.scalingMode" {
                        16
                    } else {
                        6
                    }
                );
                assert!(serializer.iter().all(|label| !label.is_empty()));
                for value in [knob.base, knob.pro].into_iter().flatten() {
                    assert!(!knob.labels[value as usize].is_empty(), "{}", knob.key);
                }
            }
        }
        assert!(Page::ALL.iter().all(|p| KNOBS.iter().any(|k| k.page == *p)));
    }

    #[test]
    fn verified_profile_values_and_pc_max() {
        let rows = CATALOG_TSV
            .lines()
            .skip(1)
            .map(|line| line.split('\t').collect::<Vec<_>>());
        let mut count = [0; 2];
        for (row, knob) in rows.zip(&*KNOBS) {
            for (i, profile) in [Profile::Ps5, Profile::Ps5Pro].into_iter().enumerate() {
                let stored_override = row[15 + i].parse::<f64>().ok();
                if stored_override.is_some() {
                    assert_eq!(profile.value(knob), stored_override, "{}", knob.key);
                    count[i] += 1;
                }
            }
            assert_eq!(Profile::PcMax.value(knob), Profile::Ps5Pro.value(knob));
        }
        assert_eq!(count, [74, 78]);
        let bvh = KNOBS
            .iter()
            .find(|knob| knob.key == "advancedGraphics.bvhQuality")
            .unwrap();
        assert_eq!((bvh.base, bvh.pro), (Some(2.0), Some(3.0)));
    }

    #[test]
    fn toml_roundtrip_and_reset_preserve_pro_other_knobs() {
        let mut settings = Settings::default();
        let bvh = KNOBS
            .iter()
            .find(|knob| knob.key == "advancedGraphics.bvhQuality")
            .unwrap();
        let cascade = KNOBS
            .iter()
            .find(|knob| knob.key == "graphics.directionalShadowQuality")
            .unwrap();
        assert!(settings.graphics.select(Profile::Ps5Pro));
        assert!(settings.graphics.edit(bvh, 2.0));
        assert!(!settings.graphics.edit(bvh, 9.0));
        let mut loaded = Settings::from_toml(&settings.to_toml());
        assert_eq!(loaded.graphics, settings.graphics);
        assert_eq!(loaded.graphics.value(cascade), Some(0.0));
        assert!(loaded.graphics.reset());
        assert_eq!(loaded.graphics.value(bvh), Some(3.0));
    }
}
