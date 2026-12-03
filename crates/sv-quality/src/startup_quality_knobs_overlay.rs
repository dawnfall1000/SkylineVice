//! Glue between the quality-knob model and the SkylineVice overlay settings store
//! (`overlay::options::Settings`). New file; the overlay itself is not modified.
//!
//! Integration (arena-host `lib.rs`, next to the other mounts):
//! ```ignore
//! mod startup_quality_knobs;
//! mod startup_quality_knobs_overlay;
//! ```
//! Overlay owner, after `Overlay::new`:
//! ```ignore
//! let mut quality = startup_quality_knobs_overlay::register(overlay.settings_mut());
//! // every frame (cheap: only does work when the panel reported an edit):
//! startup_quality_knobs_overlay::poll(&mut quality, overlay.settings_mut());
//! ```
#![allow(dead_code)]

use super::overlay::options::{CustomOption, Settings};
use super::startup_quality_knobs::{
    Capabilities, OverlayStore, QualityModel, publish_capabilities, publish_settings, settings_path,
};

impl OverlayStore for Settings {
    fn register_toggle(&mut self, key: &str, label: &str, detail: &str, default: bool, restart: bool) -> usize {
        let option = CustomOption::toggle(key, label, detail, default);
        self.register(if restart { option.needs_restart() } else { option })
    }

    fn register_number(
        &mut self,
        key: &str,
        label: &str,
        detail: &str,
        range: (i32, i32),
        step: i32,
        divisor: u32,
        default: i32,
        restart: bool,
    ) -> usize {
        let option = CustomOption::number(key, label, detail, range, step, divisor, default);
        self.register(if restart { option.needs_restart() } else { option })
    }

    fn value(&self, index: usize) -> i32 {
        self.custom_value(index)
    }

    fn set_value(&mut self, index: usize, value: i32) {
        self.set_custom(index, value);
    }

    fn take_changes(&mut self) -> Vec<(usize, i32)> {
        self.take_custom_changes()
    }
}

/// Register the profile selector and every published knob; loads the JSON settings file and
/// publishes it (with `caps` = native replacements armed so far; none by default).
pub fn register_with(settings: &mut Settings, caps: Capabilities) -> QualityModel {
    publish_capabilities(caps);
    let model = QualityModel::register(settings, settings_path(), caps);
    publish_settings(model.settings.clone());
    model
}

pub fn register(settings: &mut Settings) -> QualityModel {
    register_with(settings, Capabilities::default())
}

/// Per frame: consume panel edits, save, and republish. Returns true when something changed.
pub fn poll(model: &mut QualityModel, settings: &mut Settings) -> bool {
    if model.poll(settings).is_none() {
        return false;
    }
    publish_settings(model.settings.clone());
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_quality_knobs::{KNOBS, Profile};

    #[test]
    fn real_overlay_settings_store_round_trip() {
        let mut store = Settings::default();
        let mut model = QualityModel::register(&mut store, None, Capabilities::default());
        assert_eq!(store.custom().len(), KNOBS.len() + 1);
        // Same shape the panel produces: an edit reported through take_custom_changes.
        let taa = KNOBS.iter().position(|k| k.key == "graphics.taa").unwrap();
        store.edit_custom(taa + 1, 0);
        assert!(model.poll(&mut store).is_some());
        assert_eq!(model.settings.profile, Profile::Custom);
        assert_eq!(store.custom_value(0), Profile::Custom.index());
        for option in store.custom() {
            assert!(option.key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_'), "{}", option.key);
        }
        // Restart-only knobs are flagged for the panel (reset flag in the Scarlett table).
        let fsr = KNOBS.iter().position(|k| k.key == "graphics.fsrQuality").unwrap();
        assert!(store.custom()[fsr + 1].restart);
    }
}
