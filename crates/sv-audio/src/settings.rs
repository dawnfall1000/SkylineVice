//! User-facing audio settings. One instance belongs to the owner; the overlay or the
//! environment sets it, the backend and the mixers read it.
//!
//! Environment (read once by [`Settings::from_env`]):
//! - `SKYLINEVICE_AUDIO_OUTPUT` = `auto` | `tv` | `soundbar` | `avreceiver` | `headphones`
//! - `SKYLINEVICE_AUDIO_3D` = `0` | `1`
//! - `SKYLINEVICE_AUDIO_LATENCY_MS` = 10..200
//! - `SKYLINEVICE_AUDIO_VOLUME`, `_PADSPK_VOLUME`, `_VIBRATION` = 0.0..1.0
//! - `SKYLINEVICE_AUDIO_HAPTICS` = `auto` | `device` | `rumble` | `off`

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use crate::layout::OutputType;

/// Which output the title is told it plays on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputSetting {
    /// Follow the channel count of the default playback device.
    Auto,
    Fixed(OutputType),
}

/// Where the vibration and pad-speaker ports go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HapticsMode {
    /// The controller's own audio device when one is attached, otherwise rumble.
    Auto = 0,
    /// Only the controller's audio device.
    Device = 1,
    /// Only the two rumble motors, driven from the vibration PCM envelope.
    Rumble = 2,
    Off = 3,
}

pub struct Settings {
    output: AtomicU8,
    audio3d: AtomicBool,
    latency_ms: AtomicU32,
    master: AtomicU32,
    pad_speaker: AtomicU32,
    vibration: AtomicU32,
    haptics: AtomicU8,
    generation: AtomicU32,
}

pub const DEFAULT_LATENCY_MS: u32 = 40;

impl Default for Settings {
    fn default() -> Self {
        Self {
            output: AtomicU8::new(0),
            audio3d: AtomicBool::new(false),
            latency_ms: AtomicU32::new(DEFAULT_LATENCY_MS),
            master: AtomicU32::new(1.0_f32.to_bits()),
            pad_speaker: AtomicU32::new(1.0_f32.to_bits()),
            vibration: AtomicU32::new(1.0_f32.to_bits()),
            haptics: AtomicU8::new(HapticsMode::Auto as u8),
            generation: AtomicU32::new(0),
        }
    }
}

fn unit(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 1.0 }
}

impl Settings {
    pub fn from_env() -> Self {
        let settings = Self::default();
        let var = |name: &str| std::env::var(name).ok();
        if let Some(value) = var("SKYLINEVICE_AUDIO_OUTPUT")
            && let Some(output) = parse_output(&value)
        {
            settings.set_output(output);
        }
        if let Some(value) = var("SKYLINEVICE_AUDIO_3D") {
            settings.set_audio3d(value.trim() == "1");
        }
        if let Some(value) = var("SKYLINEVICE_AUDIO_LATENCY_MS").and_then(|v| v.trim().parse().ok())
        {
            settings.set_latency_ms(value);
        }
        let scale = |name: &str| var(name).and_then(|v| v.trim().parse::<f32>().ok());
        if let Some(value) = scale("SKYLINEVICE_AUDIO_VOLUME") {
            settings.set_master_volume(value);
        }
        if let Some(value) = scale("SKYLINEVICE_AUDIO_PADSPK_VOLUME") {
            settings.set_pad_speaker_volume(value);
        }
        if let Some(value) = scale("SKYLINEVICE_AUDIO_VIBRATION") {
            settings.set_vibration_intensity(value);
        }
        if let Some(value) = var("SKYLINEVICE_AUDIO_HAPTICS") {
            match value.trim().to_ascii_lowercase().as_str() {
                "device" => settings.set_haptics(HapticsMode::Device),
                "rumble" => settings.set_haptics(HapticsMode::Rumble),
                "off" => settings.set_haptics(HapticsMode::Off),
                _ => {}
            }
        }
        settings
    }

    pub fn output(&self) -> OutputSetting {
        match self.output.load(Ordering::Relaxed) {
            1 => OutputSetting::Fixed(OutputType::Tv),
            2 => OutputSetting::Fixed(OutputType::AvReceiver),
            3 => OutputSetting::Fixed(OutputType::SoundBar),
            4 => OutputSetting::Fixed(OutputType::Headphones),
            _ => OutputSetting::Auto,
        }
    }

    /// Changing the output or the 3D switch is a re-route: the title sees a new reroute
    /// counter and reads the port state again.
    pub fn set_output(&self, output: OutputSetting) {
        let raw = match output {
            OutputSetting::Auto => 0,
            OutputSetting::Fixed(OutputType::Tv) => 1,
            OutputSetting::Fixed(OutputType::AvReceiver) => 2,
            OutputSetting::Fixed(OutputType::SoundBar) => 3,
            OutputSetting::Fixed(OutputType::Headphones) => 4,
        };
        if self.output.swap(raw, Ordering::Relaxed) != raw {
            self.generation.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn audio3d(&self) -> bool {
        self.audio3d.load(Ordering::Relaxed)
    }

    pub fn set_audio3d(&self, enabled: bool) {
        if self.audio3d.swap(enabled, Ordering::Relaxed) != enabled {
            self.generation.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Target queued latency of a blocking push.
    pub fn latency_ms(&self) -> u32 {
        self.latency_ms.load(Ordering::Relaxed)
    }

    pub fn set_latency_ms(&self, value: u32) {
        self.latency_ms.store(value.clamp(10, 200), Ordering::Relaxed);
    }

    pub fn master_volume(&self) -> f32 {
        f32::from_bits(self.master.load(Ordering::Relaxed))
    }

    pub fn set_master_volume(&self, value: f32) {
        self.master.store(unit(value).to_bits(), Ordering::Relaxed);
    }

    pub fn pad_speaker_volume(&self) -> f32 {
        f32::from_bits(self.pad_speaker.load(Ordering::Relaxed))
    }

    pub fn set_pad_speaker_volume(&self, value: f32) {
        self.pad_speaker.store(unit(value).to_bits(), Ordering::Relaxed);
    }

    pub fn vibration_intensity(&self) -> f32 {
        f32::from_bits(self.vibration.load(Ordering::Relaxed))
    }

    pub fn set_vibration_intensity(&self, value: f32) {
        self.vibration.store(unit(value).to_bits(), Ordering::Relaxed);
    }

    pub fn haptics(&self) -> HapticsMode {
        match self.haptics.load(Ordering::Relaxed) {
            1 => HapticsMode::Device,
            2 => HapticsMode::Rumble,
            3 => HapticsMode::Off,
            _ => HapticsMode::Auto,
        }
    }

    pub fn set_haptics(&self, mode: HapticsMode) {
        self.haptics.store(mode as u8, Ordering::Relaxed);
    }

    /// Bumped by every change that alters what the title is told about its output.
    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Relaxed)
    }
}

pub fn parse_output(value: &str) -> Option<OutputSetting> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "auto" => OutputSetting::Auto,
        "tv" | "stereo" => OutputSetting::Fixed(OutputType::Tv),
        "soundbar" | "5.1" => OutputSetting::Fixed(OutputType::SoundBar),
        "avreceiver" | "7.1" => OutputSetting::Fixed(OutputType::AvReceiver),
        "headphones" => OutputSetting::Fixed(OutputType::Headphones),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_and_3d_changes_bump_the_generation_once() {
        let settings = Settings::default();
        assert_eq!(settings.output(), OutputSetting::Auto);
        settings.set_output(OutputSetting::Auto);
        assert_eq!(settings.generation(), 0);
        settings.set_output(OutputSetting::Fixed(OutputType::SoundBar));
        settings.set_output(OutputSetting::Fixed(OutputType::SoundBar));
        assert_eq!(settings.generation(), 1);
        settings.set_audio3d(true);
        assert_eq!(settings.generation(), 2);
        assert_eq!(settings.output(), OutputSetting::Fixed(OutputType::SoundBar));
    }

    #[test]
    fn values_are_clamped() {
        let settings = Settings::default();
        settings.set_latency_ms(1);
        assert_eq!(settings.latency_ms(), 10);
        settings.set_latency_ms(5000);
        assert_eq!(settings.latency_ms(), 200);
        settings.set_master_volume(3.0);
        assert_eq!(settings.master_volume(), 1.0);
        settings.set_vibration_intensity(f32::NAN);
        assert_eq!(settings.vibration_intensity(), 1.0);
        assert_eq!(parse_output(" 7.1 "), Some(OutputSetting::Fixed(OutputType::AvReceiver)));
        assert_eq!(parse_output("quad"), None);
    }
}
