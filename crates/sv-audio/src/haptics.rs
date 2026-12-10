//! Vibration and pad-speaker ports.
//!
//! The title sends haptics as stereo PCM (vibration port) and controller-speaker audio as
//! mono PCM (pad-speaker port). Two consumers exist on a PC:
//!
//! - A controller that exposes its own audio device (a DualSense on USB is a 4-channel
//!   device: channels 1-2 speaker/headset, channels 3-4 the two actuators). The PCM goes
//!   there unchanged. This path is written from the device's published layout and has not
//!   been run against hardware.
//! - Anything else: the vibration PCM is reduced to two envelopes (below and above 150 Hz)
//!   that drive the large and small rumble motors, and the pad-speaker PCM is mixed into
//!   the main output by the caller.

use std::sync::{Arc, Mutex};

use crate::backend::{Backend, Sink, SinkKind, SinkSpec};
use crate::settings::{HapticsMode, Settings};

/// Rumble is updated at most every this many grains.
const RUMBLE_INTERVAL: u32 = 4;
const SPLIT_HZ: f32 = 150.0;

/// Two-band peak follower producing rumble motor levels.
pub struct Envelope {
    low_pass: f32,
    large: f32,
    small: f32,
    sent: (u8, u8),
    since_send: u32,
}

impl Default for Envelope {
    fn default() -> Self {
        // The first non-zero level goes out at once.
        Self { low_pass: 0.0, large: 0.0, small: 0.0, sent: (0, 0), since_send: RUMBLE_INTERVAL }
    }
}

impl Envelope {
    /// Feed one grain of interleaved stereo; returns motor levels when they should be sent.
    pub fn process(&mut self, stereo: &[f32], rate: u32) -> Option<(u8, u8)> {
        if stereo.len() < 2 {
            return None;
        }
        let alpha = 1.0 - (-std::f32::consts::TAU * SPLIT_HZ / rate.max(1) as f32).exp();
        let (mut low, mut high) = (0.0_f32, 0.0_f32);
        for frame in stereo.chunks_exact(2) {
            let mono = 0.5 * (frame[0] + frame[1]);
            self.low_pass += alpha * (mono - self.low_pass);
            low = low.max(self.low_pass.abs());
            high = high.max((mono - self.low_pass).abs());
        }
        // Instant attack, smooth release.
        self.large = low.min(1.0).max(self.large * 0.85);
        self.small = high.min(1.0).max(self.small * 0.85);
        let quantise = |value: f32| if value < 0.02 { 0 } else { (value * 255.0).round() as u8 };
        let now = (quantise(self.large), quantise(self.small));
        self.since_send = self.since_send.saturating_add(1);
        if now == self.sent || (self.since_send < RUMBLE_INTERVAL && now != (0, 0)) {
            return None;
        }
        self.sent = now;
        self.since_send = 0;
        Some(now)
    }
}

#[derive(Default)]
struct State {
    probed: bool,
    device_generation: u32,
    speaker: Option<Arc<dyn Sink>>,
    actuators: Option<Arc<dyn Sink>>,
    frames: Vec<f32>,
    envelope: Envelope,
}

pub struct Haptics {
    settings: Arc<Settings>,
    state: Mutex<State>,
}

impl Haptics {
    pub fn new(settings: Arc<Settings>) -> Self {
        Self { settings, state: Mutex::default() }
    }

    /// Look for the controller's audio device again whenever the device set changed.
    fn refresh(&self, state: &mut State, backend: &dyn Backend, rate: u32) {
        let generation = backend.device_generation();
        if state.probed && state.device_generation == generation {
            return;
        }
        state.probed = true;
        state.device_generation = generation;
        let spec = SinkSpec { kind: SinkKind::Controller, rate, channels: 4 };
        state.speaker = backend.open_sink(spec);
        state.actuators = state.speaker.as_ref().and_then(|_| backend.open_sink(spec));
        if state.actuators.is_none() {
            state.speaker = None;
        }
    }

    fn put(sink: &dyn Sink, frames: &[f32], rate: u32) {
        // These streams are not paced; never let one run more than 200 ms ahead.
        if sink.queued_frames() > rate as usize / 5 {
            sink.clear();
        }
        sink.put(frames);
    }

    /// One grain of the vibration port (interleaved stereo, gains already applied).
    pub fn vibration(&self, backend: &dyn Backend, stereo: &[f32], rate: u32) {
        let mode = self.settings.haptics();
        if mode == HapticsMode::Off {
            return;
        }
        let mut state = self.state.lock().expect("haptics state");
        let state = &mut *state;
        if mode != HapticsMode::Rumble {
            self.refresh(state, backend, rate);
            if let Some(sink) = state.actuators.as_ref().filter(|sink| sink.has_device()) {
                state.frames.clear();
                for frame in stereo.chunks_exact(2) {
                    state.frames.extend_from_slice(&[0.0, 0.0, frame[0], frame[1]]);
                }
                Self::put(&**sink, &state.frames, rate);
                return;
            }
        }
        if mode != HapticsMode::Device
            && let Some((large, small)) = state.envelope.process(stereo, rate)
        {
            backend.rumble(large, small);
        }
    }

    /// One grain of a pad-speaker port (mono, gains already applied). `false` means no
    /// controller took it and the caller plays it on the main output.
    pub fn pad_speaker(&self, backend: &dyn Backend, mono: &[f32], rate: u32) -> bool {
        if !matches!(self.settings.haptics(), HapticsMode::Auto | HapticsMode::Device) {
            return false;
        }
        let mut state = self.state.lock().expect("haptics state");
        let state = &mut *state;
        self.refresh(state, backend, rate);
        let Some(sink) = state.speaker.as_ref().filter(|sink| sink.has_device()) else {
            return false;
        };
        state.frames.clear();
        for sample in mono {
            state.frames.extend_from_slice(&[*sample, *sample, 0.0, 0.0]);
        }
        Self::put(&**sink, &state.frames, rate);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::OutputType;
    use crate::testkit::FakeBackend;

    fn sine(hz: f32, frames: usize, phase: &mut f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames * 2);
        for _ in 0..frames {
            let sample = phase.sin();
            *phase += std::f32::consts::TAU * hz / 48_000.0;
            out.extend_from_slice(&[sample, sample]);
        }
        out
    }

    #[test]
    fn envelope_splits_low_and_high_content_and_releases_to_zero() {
        let mut envelope = Envelope::default();
        assert_eq!(envelope.process(&[0.0; 512], 48_000), None);

        let mut phase = 0.0;
        let mut last = None;
        for _ in 0..40 {
            last = envelope.process(&sine(30.0, 256, &mut phase), 48_000).or(last);
        }
        let (large, small) = last.expect("low rumble was sent");
        assert!(large > 180 && small < 90, "30 Hz: large {large} small {small}");

        let mut envelope = Envelope::default();
        let mut last = None;
        for _ in 0..40 {
            last = envelope.process(&sine(1000.0, 256, &mut phase), 48_000).or(last);
        }
        let (large, small) = last.expect("high rumble was sent");
        assert!(small > 180 && large < 90, "1 kHz: large {large} small {small}");

        let mut sent = Vec::new();
        for _ in 0..200 {
            sent.extend(envelope.process(&[0.0; 512], 48_000));
        }
        assert_eq!(sent.last(), Some(&(0, 0)), "{sent:?}");
        // Once at rest nothing more is sent.
        assert_eq!(envelope.process(&[0.0; 512], 48_000), None);
    }

    #[test]
    fn vibration_drives_rumble_without_a_controller_device() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let haptics = Haptics::new(Arc::new(Settings::default()));
        let mut phase = 0.0;
        for _ in 0..20 {
            haptics.vibration(&*backend, &sine(60.0, 256, &mut phase), 48_000);
        }
        let rumble = backend.rumble.lock().unwrap().clone();
        assert!(!rumble.is_empty() && rumble.len() <= 6, "{rumble:?}");
        assert!(rumble.last().unwrap().0 > 150);
        assert!(!haptics.pad_speaker(&*backend, &[0.5; 256], 48_000));
    }

    #[test]
    fn controller_device_takes_both_ports_on_its_own_channel_pairs() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        backend.set_controller(true);
        let haptics = Haptics::new(Arc::new(Settings::default()));
        haptics.vibration(&*backend, &[0.25, -0.5, 0.25, -0.5], 48_000);
        assert!(haptics.pad_speaker(&*backend, &[0.75, 0.75], 48_000));
        let sinks = backend.sinks_of(SinkKind::Controller);
        assert_eq!(sinks.len(), 2);
        assert_eq!(sinks[0].samples(), [0.75, 0.75, 0.0, 0.0, 0.75, 0.75, 0.0, 0.0]);
        assert_eq!(sinks[1].samples(), [0.0, 0.0, 0.25, -0.5, 0.0, 0.0, 0.25, -0.5]);
        assert!(backend.rumble.lock().unwrap().is_empty());

        // Unplugging falls back to rumble and to the main output.
        backend.set_controller(false);
        assert!(!haptics.pad_speaker(&*backend, &[0.75; 256], 48_000));
        let mut phase = 0.0;
        for _ in 0..8 {
            haptics.vibration(&*backend, &sine(60.0, 256, &mut phase), 48_000);
        }
        assert!(!backend.rumble.lock().unwrap().is_empty());
    }

    #[test]
    fn modes_select_the_consumer() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        backend.set_controller(true);
        let settings = Arc::new(Settings::default());
        let haptics = Haptics::new(settings.clone());
        let mut phase = 0.0;

        settings.set_haptics(HapticsMode::Off);
        haptics.vibration(&*backend, &sine(60.0, 256, &mut phase), 48_000);
        assert!(!haptics.pad_speaker(&*backend, &[0.5; 16], 48_000));
        assert!(backend.sinks_of(SinkKind::Controller).is_empty());
        assert!(backend.rumble.lock().unwrap().is_empty());

        settings.set_haptics(HapticsMode::Rumble);
        haptics.vibration(&*backend, &sine(60.0, 256, &mut phase), 48_000);
        assert!(!haptics.pad_speaker(&*backend, &[0.5; 16], 48_000));
        assert!(backend.sinks_of(SinkKind::Controller).is_empty());
        assert_eq!(backend.rumble.lock().unwrap().len(), 1);

        settings.set_haptics(HapticsMode::Device);
        backend.set_controller(false);
        haptics.vibration(&*backend, &sine(60.0, 256, &mut phase), 48_000);
        assert_eq!(backend.rumble.lock().unwrap().len(), 1);
    }
}
