//! Legacy `sceAudioOut` ports.
//!
//! The title uses them for the pad speaker (`sceAudioOutOpen(user, 4, 0, 256, 48000, 3)`)
//! and for the movie player's audio. Every audible port has its own device stream at its
//! own rate and SDL resamples; `sceAudioOutOutput` blocks like an AudioOut2 push, and a null
//! pointer waits until what was queued has played.

use std::sync::{Arc, Mutex, PoisonError};

use crate::abi::{OK, out};
use crate::backend::{Backend, Sink, SinkKind, SinkSpec};
use crate::diag::{Stats, log_once};
use crate::haptics::Haptics;
use crate::layout::bed_matrix;
use crate::mix::{UNITY_VOLUME, apply_channel_gains, decode_pcm, mix_bed, peak, volume_scale};
use crate::pacing::{PaceParams, Pacer};
use crate::settings::Settings;

pub const MAX_PORTS: usize = 32;

pub const TYPE_MAIN: i32 = 0;
pub const TYPE_BGM: i32 = 1;
pub const TYPE_VOICE: i32 = 2;
pub const TYPE_PERSONAL: i32 = 3;
pub const TYPE_PADSPK: i32 = 4;
pub const TYPE_VIBRATION: i32 = 10;
pub const TYPE_AUDIO3D: i32 = 126;
pub const TYPE_AUX: i32 = 127;

const PARAM_FORMAT_MASK: u32 = 0xff;
/// Initial pad-speaker mix level (about -9 dB); the value the executing base used.
const PAD_SPEAKER_DEFAULT_MIX: u32 = 11626;

struct Control {
    volume: [i32; 8],
    mix_level: u32,
}

struct Io {
    pcm: Vec<f32>,
    out: Vec<f32>,
}

struct Port {
    port_type: i32,
    /// Frames per `sceAudioOutOutput`.
    len: u32,
    rate: u32,
    channels: usize,
    s16: bool,
    std_order: bool,
    sink: Option<Arc<dyn Sink>>,
    control: Mutex<Control>,
    /// Held for a whole output including its pacing wait; close takes it once.
    io: Mutex<Io>,
    pacer: Pacer,
}

pub struct AudioOut {
    backend: Arc<dyn Backend>,
    settings: Arc<Settings>,
    stats: Arc<Stats>,
    haptics: Arc<Haptics>,
    ports: Mutex<[Option<Arc<Port>>; MAX_PORTS]>,
}

fn valid_type(port_type: i32) -> bool {
    (TYPE_MAIN..=TYPE_PADSPK).contains(&port_type)
        || matches!(port_type, TYPE_VIBRATION | TYPE_AUDIO3D | TYPE_AUX)
}

/// `(channels, s16, std order)` of a legacy format parameter.
fn format(param: u32) -> Option<(usize, bool, bool)> {
    Some(match param & PARAM_FORMAT_MASK {
        0 => (1, true, false),
        1 => (2, true, false),
        2 => (8, true, false),
        3 => (1, false, false),
        4 => (2, false, false),
        5 => (8, false, false),
        6 => (8, true, true),
        7 => (8, false, true),
        _ => return None,
    })
}

impl AudioOut {
    pub fn new(
        backend: Arc<dyn Backend>,
        settings: Arc<Settings>,
        stats: Arc<Stats>,
        haptics: Arc<Haptics>,
    ) -> Self {
        Self { backend, settings, stats, haptics, ports: Mutex::new([const { None }; MAX_PORTS]) }
    }

    fn port(&self, handle: i32) -> Option<Arc<Port>> {
        let index = usize::try_from(handle).ok()?.checked_sub(1)?;
        self.ports.lock().expect("legacy port table").get(index)?.clone()
    }

    /// `sceAudioOutOpen`: a positive handle or an error.
    pub fn open(&self, _user_id: i32, port_type: i32, index: i32, len: u32, rate: u32, param: u32) -> i32 {
        if !valid_type(port_type) {
            return out::INVALID_PORT_TYPE;
        }
        if rate == 0 {
            return out::INVALID_SAMPLE_FREQ;
        }
        if index != 0 {
            return out::INVALID_PARAM;
        }
        if len == 0 {
            return out::INVALID_SIZE;
        }
        let Some((channels, s16, std_order)) = format(param) else {
            return out::INVALID_FORMAT;
        };
        // The pad speaker keeps a main-output stream: it plays there whenever no controller
        // takes it. A vibration port is never audible.
        let sink = (port_type != TYPE_VIBRATION)
            .then(|| self.backend.open_sink(SinkSpec { kind: SinkKind::Main, rate, channels: channels as u32 }))
            .flatten();
        if sink.is_some() {
            Stats::count(&self.stats.sinks_opened);
        }
        let port = Arc::new(Port {
            port_type,
            len,
            rate,
            channels,
            s16,
            std_order,
            sink,
            control: Mutex::new(Control {
                volume: [UNITY_VOLUME; 8],
                mix_level: if port_type == TYPE_PADSPK { PAD_SPEAKER_DEFAULT_MIX } else { UNITY_VOLUME as u32 },
            }),
            io: Mutex::new(Io { pcm: Vec::new(), out: Vec::new() }),
            pacer: Pacer::default(),
        });
        let mut ports = self.ports.lock().expect("legacy port table");
        match ports.iter().position(Option::is_none) {
            Some(slot) => {
                ports[slot] = Some(port);
                slot as i32 + 1
            }
            None => out::PORT_FULL,
        }
    }

    /// `sceAudioOutClose`. Waits for an output in flight.
    pub fn close(&self, handle: i32) -> i32 {
        let port = usize::try_from(handle)
            .ok()
            .and_then(|handle| handle.checked_sub(1))
            .filter(|index| *index < MAX_PORTS)
            .and_then(|index| self.ports.lock().expect("legacy port table")[index].take());
        match port {
            Some(port) => {
                drop(port.io.lock());
                OK
            }
            None => out::INVALID_PORT,
        }
    }

    /// Close every port, as the host's clean shutdown does before SDL audio is released. Each
    /// port's output lock is taken once, so an output in flight (including its pacing wait)
    /// finishes first. Returns the number of ports closed.
    pub fn shutdown(&self) -> usize {
        let ports: Vec<Arc<Port>> = {
            let mut table = self.ports.lock().unwrap_or_else(PoisonError::into_inner);
            table.iter_mut().filter_map(Option::take).collect()
        };
        for port in &ports {
            drop(port.io.lock());
        }
        ports.len()
    }

    /// Bytes one `sceAudioOutOutput` reads from the title, for the caller that reads guest
    /// memory.
    pub fn output_bytes(&self, handle: i32) -> Option<usize> {
        let port = self.port(handle)?;
        Some(port.len as usize * port.channels * if port.s16 { 2 } else { 4 })
    }

    /// `sceAudioOutSetVolume`: bit `i` of `flags` selects `volumes[i]` for channel `i`
    /// (unity 32768).
    ///
    /// # Safety
    /// `volumes` must be readable at every index whose bit is set below the port's channel
    /// count.
    pub unsafe fn set_volume(&self, handle: i32, flags: u32, volumes: *const i32) -> i32 {
        let Some(port) = self.port(handle) else {
            return out::INVALID_PORT;
        };
        if volumes.is_null() {
            return out::INVALID_POINTER;
        }
        let mut control = port.control.lock().expect("legacy port control");
        for channel in 0..port.channels {
            if flags & (1 << channel) != 0 {
                // SAFETY: the caller guarantees this index.
                control.volume[channel] = unsafe { volumes.add(channel).read_unaligned() };
            }
        }
        OK
    }

    /// `sceAudioOutSetMixLevelPadSpk`.
    pub fn set_mix_level_pad_speaker(&self, handle: i32, mix_level: u32) -> i32 {
        let Some(port) = self.port(handle) else {
            return out::INVALID_PORT;
        };
        if mix_level > UNITY_VOLUME as u32 {
            return out::INVALID_MIXLEVEL;
        }
        if port.port_type != TYPE_PADSPK {
            return out::INVALID_PORT_TYPE;
        }
        port.control.lock().expect("legacy port control").mix_level = mix_level;
        OK
    }

    /// `sceAudioOutOutput`: queue `len` frames and block until the port is ready for the
    /// next; `None` (a null pointer) waits until everything queued has played. Returns the
    /// frame count.
    pub fn output(&self, handle: i32, data: Option<&[u8]>) -> i32 {
        let Some(port) = self.port(handle) else {
            return out::INVALID_PORT;
        };
        let params = PaceParams {
            grain: port.len as usize,
            rate: port.rate,
            depth: 1,
            latency_ms: self.settings.latency_ms(),
        };
        let clock = self.backend.clock();
        let mut io = port.io.lock().expect("legacy port output");
        let Some(data) = data else {
            port.pacer.drain(port.sink.as_deref(), clock, &params);
            return port.len as i32;
        };
        let Io { pcm, out } = &mut *io;
        decode_pcm(data, port.s16, pcm);

        let (volume, mix_level) = {
            let control = port.control.lock().expect("legacy port control");
            (control.volume, control.mix_level)
        };
        let setting = match port.port_type {
            TYPE_PADSPK => self.settings.pad_speaker_volume(),
            TYPE_VIBRATION => self.settings.vibration_intensity(),
            _ => self.settings.master_volume(),
        };
        let level = volume_scale(mix_level as i32) * setting;
        let mut gains = [0.0_f32; 16];
        for (gain, volume) in gains.iter_mut().zip(volume) {
            *gain = volume_scale(volume) * level;
        }

        let mut sink = port.sink.as_deref();
        match port.port_type {
            TYPE_VIBRATION => {
                out.clear();
                for frame in pcm.chunks_exact(port.channels) {
                    let left = frame[0] * gains[0];
                    let right = if port.channels > 1 { frame[1] * gains[1] } else { left };
                    out.extend_from_slice(&[left, right]);
                }
                self.haptics.vibration(&*self.backend, out, port.rate);
                port.pacer.submit(None, None, 1, true, clock, &params, &self.stats);
                return port.len as i32;
            }
            TYPE_PADSPK if port.channels == 1 => {
                apply_channel_gains(pcm, 1, &gains);
                if self.haptics.pad_speaker(&*self.backend, pcm, port.rate) {
                    // The controller plays it; keep the title's cadence on the sample clock.
                    sink = None;
                }
                out.clear();
                out.extend_from_slice(pcm);
            }
            _ if port.channels == 8 => {
                // Non-STD beds carry the side pair before the back pair; SDL wants the back
                // pair first.
                out.clear();
                out.resize(pcm.len(), 0.0);
                mix_bed(pcm, &gains, &bed_matrix(8, port.std_order, 8), out);
            }
            _ => {
                apply_channel_gains(pcm, port.channels, &gains);
                out.clear();
                out.extend_from_slice(pcm);
            }
        }
        if port.port_type != TYPE_PADSPK {
            self.stats.observe_peak(peak(out));
        }
        if sink.is_none() && port.sink.is_none() {
            log_once("legacy-no-device", port.port_type as u64, || {
                format!("legacy port type {} has no device; pacing on the sample clock", port.port_type)
            });
        }
        port.pacer.submit(sink, Some(out), 1, true, clock, &params, &self.stats);
        port.len as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Clock;
    use crate::layout::OutputType;
    use crate::testkit::FakeBackend;

    fn owner(backend: &Arc<FakeBackend>) -> (AudioOut, Arc<Settings>, Arc<Stats>) {
        let settings = Arc::new(Settings::default());
        let stats = Arc::new(Stats::default());
        let haptics = Arc::new(Haptics::new(settings.clone()));
        (AudioOut::new(backend.clone(), settings.clone(), stats.clone(), haptics), settings, stats)
    }

    fn bytes(samples: &[f32]) -> Vec<u8> {
        samples.iter().flat_map(|sample| sample.to_le_bytes()).collect()
    }

    #[test]
    fn open_validates_and_hands_out_one_based_handles() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let (audio, ..) = owner(&backend);
        assert_eq!(audio.open(0, 5, 0, 256, 48_000, 1), out::INVALID_PORT_TYPE);
        assert_eq!(audio.open(0, TYPE_MAIN, 0, 256, 0, 1), out::INVALID_SAMPLE_FREQ);
        assert_eq!(audio.open(0, TYPE_MAIN, 1, 256, 48_000, 1), out::INVALID_PARAM);
        assert_eq!(audio.open(0, TYPE_MAIN, 0, 0, 48_000, 1), out::INVALID_SIZE);
        assert_eq!(audio.open(0, TYPE_MAIN, 0, 256, 48_000, 8), out::INVALID_FORMAT);
        let first = audio.open(0, TYPE_MAIN, 0, 256, 48_000, 1);
        let second = audio.open(0, TYPE_BGM, 0, 1024, 44_100, 0x0002_0004);
        assert_eq!((first, second), (1, 2));
        assert_eq!(audio.output_bytes(first), Some(256 * 2 * 2));
        assert_eq!(audio.output_bytes(second), Some(1024 * 2 * 4));
        let sinks = backend.sinks.lock().unwrap();
        assert_eq!((sinks[1].rate, sinks[1].channels), (44_100, 2));
        drop(sinks);
        assert_eq!(audio.close(first), OK);
        assert_eq!(audio.close(first), out::INVALID_PORT);
        assert_eq!(audio.close(0), out::INVALID_PORT);
        assert_eq!(audio.output(first, None), out::INVALID_PORT);
        assert_eq!(audio.open(0, TYPE_MAIN, 0, 256, 48_000, 1), 1);
        for _ in 0..MAX_PORTS - 2 {
            assert!(audio.open(0, TYPE_MAIN, 0, 256, 48_000, 1) > 0);
        }
        assert_eq!(audio.open(0, TYPE_MAIN, 0, 256, 48_000, 1), out::PORT_FULL);
    }

    #[test]
    fn output_applies_volume_and_converts_s16() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let (audio, settings, _) = owner(&backend);
        let port = audio.open(0, TYPE_MAIN, 0, 2, 48_000, 1);
        let pcm: Vec<u8> = [16384_i16, -16384, 32767, 0].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(audio.output(port, Some(&pcm)), 2);
        let volumes = [16384_i32, 65536];
        assert_eq!(unsafe { audio.set_volume(port, 0b01, volumes.as_ptr()) }, OK);
        assert_eq!(audio.output(port, Some(&pcm)), 2);
        settings.set_master_volume(0.5);
        assert_eq!(audio.output(port, Some(&pcm)), 2);
        let samples = backend.main_sink().samples();
        assert_eq!(samples[..4], [0.5, -0.5, 32767.0 / 32768.0, 0.0]);
        assert_eq!(samples[4..6], [0.25, -0.5]);
        assert_eq!(samples[8..10], [0.125, -0.25]);
        assert_eq!(unsafe { audio.set_volume(port, 1, std::ptr::null()) }, out::INVALID_POINTER);
        assert_eq!(unsafe { audio.set_volume(99, 1, volumes.as_ptr()) }, out::INVALID_PORT);
    }

    #[test]
    fn eight_channel_ports_are_put_in_device_order() {
        let backend = FakeBackend::new(OutputType::AvReceiver, false);
        let (audio, ..) = owner(&backend);
        let frame = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let non_std = audio.open(0, TYPE_MAIN, 0, 1, 48_000, 5);
        audio.output(non_std, Some(&bytes(&frame)));
        assert_eq!(backend.main_sink().samples(), [1.0, 2.0, 3.0, 4.0, 7.0, 8.0, 5.0, 6.0]);
        let std = audio.open(0, TYPE_MAIN, 0, 1, 48_000, 7);
        audio.output(std, Some(&bytes(&frame)));
        assert_eq!(backend.main_sink().samples(), frame);
    }

    #[test]
    fn output_blocks_at_the_port_cadence_and_null_flushes() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let (audio, ..) = owner(&backend);
        let port = audio.open(0, TYPE_MAIN, 0, 1024, 48_000, 4);
        let grain = bytes(&vec![0.0; 1024 * 2]);
        for _ in 0..102 {
            assert_eq!(audio.output(port, Some(&grain)), 1024);
        }
        // Two grains prime the queue (the target is two of these large grains); the other
        // hundred take a hundred grain periods.
        let elapsed = backend.clock.now_nanos();
        let expected = 100 * 1024 * 1_000_000_000_u64 / 48_000;
        assert!(elapsed.abs_diff(expected) < 3_000_000, "elapsed {elapsed} expected {expected}");
        assert_eq!(audio.output(port, None), 1024);
        assert_eq!(backend.main_sink().queued_frames(), 0);
    }

    #[test]
    fn pad_speaker_port_starts_below_unity_and_checks_its_mix_level() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let (audio, settings, _) = owner(&backend);
        let pad = audio.open(0, TYPE_PADSPK, 0, 2, 48_000, 3);
        let main = audio.open(0, TYPE_MAIN, 0, 2, 48_000, 3);
        assert_eq!(audio.set_mix_level_pad_speaker(99, 0x8000), out::INVALID_PORT);
        assert_eq!(audio.set_mix_level_pad_speaker(pad, 0x8001), out::INVALID_MIXLEVEL);
        assert_eq!(audio.set_mix_level_pad_speaker(main, 0x8000), out::INVALID_PORT_TYPE);
        // No controller: the pad speaker plays on its main-output stream.
        audio.output(pad, Some(&bytes(&[1.0, -1.0])));
        assert_eq!(audio.set_mix_level_pad_speaker(pad, 0x8000), OK);
        audio.output(pad, Some(&bytes(&[1.0, -1.0])));
        settings.set_pad_speaker_volume(0.25);
        audio.output(pad, Some(&bytes(&[1.0, -1.0])));
        let samples = backend.sinks.lock().unwrap()[0].samples();
        let initial = 11626.0 / 32768.0;
        assert_eq!(samples, [initial, -initial, 1.0, -1.0, 0.25, -0.25]);
    }

    #[test]
    fn pad_speaker_goes_to_the_controller_when_one_is_attached() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        backend.set_controller(true);
        let (audio, ..) = owner(&backend);
        let pad = audio.open(0, TYPE_PADSPK, 0, 256, 48_000, 3);
        assert_eq!(audio.set_mix_level_pad_speaker(pad, 0x8000), OK);
        let grain = bytes(&[0.5; 256]);
        for _ in 0..10 {
            audio.output(pad, Some(&grain));
        }
        let controller = backend.sinks_of(SinkKind::Controller);
        assert_eq!(controller[0].total_frames(), 10 * 256);
        assert_eq!(controller[0].samples()[..4], [0.5, 0.5, 0.0, 0.0]);
        assert_eq!(backend.sinks_of(SinkKind::Main)[0].total_frames(), 0);
        // Still paced in real time.
        assert!(backend.clock.now_nanos().abs_diff(10 * 5_333_333) < 1_000);
    }

    #[test]
    fn vibration_port_is_silent_paced_and_drives_rumble() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let (audio, ..) = owner(&backend);
        let port = audio.open(0, TYPE_VIBRATION, 0, 256, 48_000, 4);
        assert!(backend.sinks.lock().unwrap().is_empty());
        let grain = bytes(&[0.8; 512]);
        for _ in 0..8 {
            assert_eq!(audio.output(port, Some(&grain)), 256);
        }
        assert!(!backend.rumble.lock().unwrap().is_empty());
        assert!(backend.clock.now_nanos().abs_diff(8 * 5_333_333) < 1_000);
    }

    #[test]
    fn shutdown_closes_every_port_and_releases_its_stream() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        let (audio, ..) = owner(&backend);
        let main = audio.open(0, TYPE_MAIN, 0, 256, 48_000, 1);
        let pad = audio.open(0, TYPE_PADSPK, 0, 256, 48_000, 3);
        assert_eq!(audio.output(main, Some(&vec![0; 256 * 4])), 256);
        assert_eq!(audio.shutdown(), 2);
        assert!(backend.sinks.lock().unwrap().iter().all(|sink| Arc::strong_count(sink) == 1));
        assert_eq!(audio.output(main, None), out::INVALID_PORT);
        assert_eq!(audio.close(pad), out::INVALID_PORT);
        assert_eq!(audio.shutdown(), 0);
        // Ports open again afterwards from the first handle.
        assert_eq!(audio.open(0, TYPE_MAIN, 0, 256, 48_000, 1), 1);
    }

    #[test]
    fn a_port_without_a_device_keeps_real_time() {
        let backend = FakeBackend::new(OutputType::Tv, false);
        backend.main_device.store(false, std::sync::atomic::Ordering::Relaxed);
        let (audio, _, stats) = owner(&backend);
        let port = audio.open(0, TYPE_MAIN, 0, 480, 48_000, 4);
        assert!(port > 0);
        let grain = bytes(&vec![0.0; 480 * 2]);
        for _ in 0..100 {
            audio.output(port, Some(&grain));
        }
        assert_eq!(backend.clock.now_nanos(), 1_000_000_000);
        assert_eq!(stats.snapshot().sinks_opened, 0);
    }
}
