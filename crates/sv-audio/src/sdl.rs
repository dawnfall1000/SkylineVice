//! SDL3 device backend: playback streams, device enumeration, hot-plug, pause and resume.
//!
//! Streams are push mode on the default playback device (or the controller's audio device)
//! and take 32-bit float at the owner's rate and channel count; SDL converts and resamples
//! to the device and moves a default-device stream when the default device changes.
//!
//! Lifecycle: the audio subsystem is initialised on first use (or by [`initialize`]) and
//! released by [`shutdown`], which the host calls on its normal clean-shutdown path. Nothing
//! quits SDL from a DLL or thread-local destructor: shutting WASAPI down there can hang.
//!
//! `SDL_QuitSubSystem` destroys every audio stream still alive once SDL's audio reference
//! count reaches zero, so a sink kept by an owner past that point would be freed twice. Every
//! stream is therefore registered here: [`shutdown`] first refuses new opens, then destroys
//! each stream still registered under its own lock (a sink outliving it turns silent and
//! deviceless, so its caller paces on the sample clock), removes the event watch and only
//! then drops the one subsystem reference this module took. SDL reference-counts the
//! subsystem, so another user of the same SDL (the movie player's copy) keeps its own.

use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock, Weak};
use std::time::{Duration, Instant};

use sdl3::sys::audio::{
    SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, SDL_AUDIO_F32, SDL_AudioDeviceID, SDL_AudioDevicePaused,
    SDL_AudioSpec, SDL_AudioStream, SDL_ClearAudioStream, SDL_DestroyAudioStream,
    SDL_GetAudioDeviceFormat, SDL_GetAudioDeviceName, SDL_GetAudioPlaybackDevices,
    SDL_GetAudioStreamDevice, SDL_GetAudioStreamQueued, SDL_OpenAudioDeviceStream,
    SDL_PutAudioStreamData, SDL_ResumeAudioStreamDevice,
};
use sdl3::sys::error::SDL_GetError;
use sdl3::sys::events::{
    SDL_AddEventWatch, SDL_EVENT_AUDIO_DEVICE_ADDED, SDL_EVENT_AUDIO_DEVICE_FORMAT_CHANGED,
    SDL_EVENT_AUDIO_DEVICE_REMOVED, SDL_Event, SDL_RemoveEventWatch,
};
use sdl3::sys::init::{SDL_INIT_AUDIO, SDL_InitSubSystem, SDL_QuitSubSystem};
use sdl3::sys::stdinc::SDL_free;

use crate::backend::{Backend, Clock, Sink, SinkKind, SinkSpec};
use crate::diag::log_once;
use crate::layout::{OutputType, Route};
use crate::settings::{OutputSetting, Settings};

/// Set by the SDL event watch when a playback device was added, removed or changed format.
static DEVICES_DIRTY: AtomicBool = AtomicBool::new(true);
/// The device set is also re-read at this interval, in case nobody pumps SDL events.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

fn sdl_error() -> String {
    // SAFETY: SDL_GetError returns a valid thread-local C string.
    unsafe { CStr::from_ptr(SDL_GetError()) }.to_string_lossy().into_owned()
}

unsafe extern "C" fn device_watch(_userdata: *mut c_void, event: *mut SDL_Event) -> bool {
    // SAFETY: SDL passes a valid event; every event starts with its type.
    let kind = unsafe { (*event).r#type };
    if kind == SDL_EVENT_AUDIO_DEVICE_ADDED.0
        || kind == SDL_EVENT_AUDIO_DEVICE_REMOVED.0
        || kind == SDL_EVENT_AUDIO_DEVICE_FORMAT_CHANGED.0
    {
        DEVICES_DIRTY.store(true, Ordering::Relaxed);
    }
    true
}

/// Bumped on every successful initialisation; added to the backend's device generation so
/// owners reopen their streams (and the controller probe reruns) after a reinitialisation.
static SESSION: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Never initialised: the first query or open initialises lazily.
    Idle,
    /// This module holds one SDL audio subsystem reference.
    Ready,
    /// Lazy initialisation failed; only [`initialize`] retries.
    Unavailable,
    /// Shut down (or shutting down): opens and queries are refused until [`initialize`].
    Closed,
}

struct Lifecycle {
    phase: Phase,
    /// This module holds one SDL audio subsystem reference (also while `Closed` between
    /// [`begin_shutdown`] and [`shutdown`]).
    reference: bool,
    /// The device event watch is installed.
    watch: bool,
    /// Every stream opened in this session; dead entries are pruned on open.
    streams: Vec<Weak<StreamCell>>,
}

/// Serialises initialisation, shutdown, device queries and stream opens: no SDL audio call
/// of this module runs while the subsystem is being quit.
static LIFECYCLE: Mutex<Lifecycle> = Mutex::new(Lifecycle {
    phase: Phase::Idle,
    reference: false,
    watch: false,
    streams: Vec::new(),
});

fn lifecycle() -> MutexGuard<'static, Lifecycle> {
    // A panic elsewhere must not keep shutdown from releasing the device.
    LIFECYCLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Take the subsystem reference and install the event watch. Caller holds the lifecycle lock.
fn init_locked(state: &mut Lifecycle) -> Result<(), String> {
    // SAFETY: plain SDL calls; SDL reference-counts the subsystem.
    unsafe {
        if !SDL_InitSubSystem(SDL_INIT_AUDIO) {
            return Err(sdl_error());
        }
        state.reference = true;
        state.watch = SDL_AddEventWatch(Some(device_watch), ptr::null_mut());
        if !state.watch {
            eprintln!("[audio-native] no device event watch ({}); polling only", sdl_error());
        }
    }
    state.phase = Phase::Ready;
    state.streams.clear();
    DEVICES_DIRTY.store(true, Ordering::Relaxed);
    SESSION.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// `true` when SDL audio is up; initialises lazily on first use only. Caller holds the
/// lifecycle lock.
fn ready_locked(state: &mut Lifecycle) -> bool {
    match state.phase {
        Phase::Ready => true,
        Phase::Unavailable | Phase::Closed => false,
        Phase::Idle => match init_locked(state) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("[audio-native] SDL audio is unavailable: {error}");
                state.phase = Phase::Unavailable;
                false
            }
        },
    }
}

/// Initialise SDL audio explicitly. Idempotent while initialised; after [`shutdown`] (or a
/// failed lazy start) it takes a fresh subsystem reference, and owners reopen their streams
/// on their next push. On failure the module stays closed to lazy use and this call may be
/// retried.
pub fn initialize() -> Result<(), String> {
    let mut state = lifecycle();
    if state.phase == Phase::Ready {
        return Ok(());
    }
    if state.reference {
        // Closed by `begin_shutdown` but never released: reopen on the same reference.
        state.phase = Phase::Ready;
        DEVICES_DIRTY.store(true, Ordering::Relaxed);
        return Ok(());
    }
    match init_locked(&mut state) {
        Ok(()) => {
            eprintln!("[audio-native] SDL audio initialised");
            Ok(())
        }
        Err(error) => {
            eprintln!("[audio-native] SDL audio is unavailable: {error}");
            if state.phase == Phase::Idle {
                state.phase = Phase::Unavailable;
            }
            Err(error)
        }
    }
}

/// Refuse new stream opens, lazy initialisation and device queries from now until
/// [`initialize`]. Streams already open keep playing. The owner calls this before it
/// closes its contexts and ports, so no push reopens a stream behind it.
pub fn begin_shutdown() {
    // The subsystem reference (if any) stays held for `shutdown` to release.
    lifecycle().phase = Phase::Closed;
}

/// What [`shutdown`] released.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShutdownReport {
    /// This module held an SDL audio subsystem reference and dropped it.
    pub released: bool,
    /// Streams still open at shutdown that were destroyed here (their sinks stay silent).
    pub streams_destroyed: usize,
}

/// Release SDL audio: refuse new opens, destroy every stream still open, remove the device
/// event watch, then drop this module's subsystem reference. Idempotent; call it from the
/// host's normal shutdown path after the owners closed their contexts and ports, never from
/// a destructor. Lazy use stays refused afterwards; only [`initialize`] brings SDL back.
pub fn shutdown() -> ShutdownReport {
    let mut state = lifecycle();
    state.phase = Phase::Closed;
    if !state.reference {
        state.streams.clear();
        return ShutdownReport::default();
    }
    let mut destroyed = 0;
    for cell in state.streams.drain(..).filter_map(|weak| weak.upgrade()) {
        if cell.destroy() {
            destroyed += 1;
        }
    }
    // SAFETY: plain SDL calls; the watch is removed before the subsystem reference it was
    // installed under is dropped, and this module took exactly one reference.
    unsafe {
        if state.watch {
            SDL_RemoveEventWatch(Some(device_watch), ptr::null_mut());
            state.watch = false;
        }
        SDL_QuitSubSystem(SDL_INIT_AUDIO);
    }
    state.reference = false;
    if destroyed != 0 {
        eprintln!("[audio-native] shutdown closed {destroyed} stream(s) still held by an owner");
    }
    eprintln!("[audio-native] SDL audio shut down");
    ShutdownReport { released: true, streams_destroyed: destroyed }
}

/// One playback device as SDL reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: u32,
    pub name: String,
    pub channels: u32,
    pub rate: u32,
}

/// Playback devices currently present; empty while SDL audio is shut down or unavailable.
pub fn playback_devices() -> Vec<DeviceInfo> {
    let mut state = lifecycle();
    if !ready_locked(&mut state) {
        return Vec::new();
    }
    devices_locked()
}

/// Enumerate playback devices. Caller holds the lifecycle lock with SDL audio up.
fn devices_locked() -> Vec<DeviceInfo> {
    let mut count = 0;
    // SAFETY: SDL returns an array of `count` ids that we free; names are copied at once.
    unsafe {
        let ids = SDL_GetAudioPlaybackDevices(&mut count);
        if ids.is_null() {
            return Vec::new();
        }
        let devices = std::slice::from_raw_parts(ids, count.max(0) as usize)
            .iter()
            .map(|id| {
                let name = SDL_GetAudioDeviceName(*id);
                let mut spec = SDL_AudioSpec { format: SDL_AUDIO_F32, channels: 0, freq: 0 };
                let known = SDL_GetAudioDeviceFormat(*id, &mut spec, ptr::null_mut());
                DeviceInfo {
                    id: id.0,
                    name: if name.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(name).to_string_lossy().into_owned()
                    },
                    channels: if known { spec.channels.max(0) as u32 } else { 0 },
                    rate: if known { spec.freq.max(0) as u32 } else { 0 },
                }
            })
            .collect();
        SDL_free(ids.cast());
        devices
    }
}

/// Channel count of the default playback device, or `None` without one (or while SDL audio
/// is shut down).
pub fn default_device_channels() -> Option<u32> {
    let mut state = lifecycle();
    if !ready_locked(&mut state) {
        return None;
    }
    let mut spec = SDL_AudioSpec { format: SDL_AUDIO_F32, channels: 0, freq: 0 };
    // SAFETY: plain SDL query with a valid out pointer, under the lifecycle lock.
    let known = unsafe { SDL_GetAudioDeviceFormat(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &mut spec, ptr::null_mut()) };
    (known && spec.channels > 0).then_some(spec.channels as u32)
}

/// Whether a playback device is a controller's audio endpoint with speaker and actuator
/// channel pairs (a DualSense on USB: "Wireless Controller" or "DualSense ...", 4 channels).
pub fn is_controller_device(device: &DeviceInfo) -> bool {
    let name = device.name.to_ascii_lowercase();
    device.channels == 4 && (name.contains("dualsense") || name.contains("wireless controller"))
}

/// One SDL stream. The pointer is null once destroyed, by the last sink owner or by
/// [`shutdown`]; every use holds the lock, so no call races the destroy.
struct StreamCell {
    stream: RwLock<*mut SDL_AudioStream>,
}

// SAFETY: SDL audio streams are internally locked and may be used from any thread; the
// pointer itself is only read or cleared under the lock.
unsafe impl Send for StreamCell {}
unsafe impl Sync for StreamCell {}

impl StreamCell {
    /// Run `f` on the live stream; `None` once it was destroyed.
    fn with<T>(&self, f: impl FnOnce(*mut SDL_AudioStream) -> T) -> Option<T> {
        let stream = self.stream.read().unwrap_or_else(PoisonError::into_inner);
        (!stream.is_null()).then(|| f(*stream))
    }

    /// Destroy the stream if it is still alive. `true` when this call destroyed it.
    fn destroy(&self) -> bool {
        let mut stream = self.stream.write().unwrap_or_else(PoisonError::into_inner);
        if stream.is_null() {
            return false;
        }
        // SAFETY: created by SDL_OpenAudioDeviceStream; nulled here so it is destroyed once,
        // and SDL audio is still initialised (shutdown destroys before it quits).
        unsafe { SDL_DestroyAudioStream(*stream) };
        *stream = ptr::null_mut();
        true
    }
}

impl Drop for StreamCell {
    fn drop(&mut self) {
        self.destroy();
    }
}

struct SdlSink {
    cell: Arc<StreamCell>,
    frame_bytes: usize,
    paused: Arc<AtomicBool>,
}

impl Sink for SdlSink {
    fn put(&self, interleaved: &[f32]) -> bool {
        let Ok(bytes) = i32::try_from(size_of_val(interleaved)) else {
            return false;
        };
        if self.paused.load(Ordering::Relaxed) {
            return false;
        }
        // SAFETY: the stream is alive under the cell lock and the slice is valid for `bytes`.
        self.cell
            .with(|stream| unsafe { SDL_PutAudioStreamData(stream, interleaved.as_ptr().cast(), bytes) })
            .unwrap_or(false)
    }

    fn queued_frames(&self) -> usize {
        // SAFETY: the stream is alive under the cell lock.
        self.cell.with(|stream| unsafe { SDL_GetAudioStreamQueued(stream) }).unwrap_or(0).max(0) as usize
            / self.frame_bytes
    }

    fn clear(&self) {
        // SAFETY: the stream is alive under the cell lock.
        self.cell.with(|stream| unsafe { SDL_ClearAudioStream(stream) });
    }

    fn has_device(&self) -> bool {
        if self.paused.load(Ordering::Relaxed) {
            return false;
        }
        // SAFETY: the stream is alive under the cell lock.
        self.cell
            .with(|stream| unsafe {
                let device = SDL_GetAudioStreamDevice(stream);
                device != 0 && !SDL_AudioDevicePaused(device)
            })
            .unwrap_or(false)
    }
}

struct SystemClock {
    start: Instant,
}

impl Clock for SystemClock {
    fn now_nanos(&self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }

    fn sleep_nanos(&self, nanos: u64) {
        std::thread::sleep(Duration::from_nanos(nanos));
    }
}

struct RouteCache {
    route: Route,
    settings_generation: u32,
    polled: Option<Instant>,
    /// Ids of the playback devices at the last poll.
    devices: Vec<u32>,
}

pub struct SdlBackend {
    settings: Arc<Settings>,
    clock: SystemClock,
    paused: Arc<AtomicBool>,
    cache: Mutex<RouteCache>,
    device_generation: AtomicU32,
    rumble: OnceLock<fn(u8, u8)>,
}

impl SdlBackend {
    pub fn new(settings: Arc<Settings>) -> Self {
        Self {
            settings,
            clock: SystemClock { start: Instant::now() },
            paused: Arc::new(AtomicBool::new(false)),
            cache: Mutex::new(RouteCache {
                route: Route::new(OutputType::Tv, false, 0),
                settings_generation: u32::MAX,
                polled: None,
                devices: Vec::new(),
            }),
            device_generation: AtomicU32::new(0),
            rumble: OnceLock::new(),
        }
    }

    /// Where vibration envelopes go (the arena wires this to the pad owner). First call wins.
    pub fn set_rumble_sink(&self, sink: fn(u8, u8)) {
        let _ = self.rumble.set(sink);
    }

    /// Pause or resume every stream of this backend. While paused nothing is queued and the
    /// title's pushes are paced on the sample clock, so its audio thread keeps real time;
    /// what was already queued (at most the latency target) plays out.
    pub fn set_paused(&self, paused: bool) {
        if self.paused.swap(paused, Ordering::Relaxed) != paused {
            eprintln!("[audio-native] output {}", if paused { "paused" } else { "resumed" });
        }
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Caller holds the lifecycle lock with SDL audio up.
    fn controller_device_locked() -> Option<DeviceInfo> {
        devices_locked().into_iter().find(is_controller_device)
    }
}

impl Backend for SdlBackend {
    fn clock(&self) -> &dyn Clock {
        &self.clock
    }

    fn open_sink(&self, spec: SinkSpec) -> Option<Arc<dyn Sink>> {
        // Held across the open and the registration, so a shutdown never misses a stream.
        let mut state = lifecycle();
        if !ready_locked(&mut state) {
            if state.phase == Phase::Closed {
                log_once("open-closed", spec.channels as u64, || {
                    format!("{:?} stream refused: SDL audio is shut down", spec.kind)
                });
            }
            return None;
        }
        let device = match spec.kind {
            SinkKind::Main => SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
            SinkKind::Controller => SDL_AudioDeviceID(Self::controller_device_locked()?.id),
        };
        let sdl_spec = SDL_AudioSpec {
            format: SDL_AUDIO_F32,
            channels: spec.channels as i32,
            freq: spec.rate as i32,
        };
        // SAFETY: plain SDL calls with a valid spec; the stream is owned by the cell.
        let stream = unsafe {
            let stream = SDL_OpenAudioDeviceStream(device, &sdl_spec, None, ptr::null_mut());
            if stream.is_null() {
                let error = sdl_error();
                log_once("open", spec.channels as u64, || {
                    format!("could not open a {:?} stream ({} ch, {} Hz): {error}", spec.kind, spec.channels, spec.rate)
                });
                return None;
            }
            if !SDL_ResumeAudioStreamDevice(stream) {
                let error = sdl_error();
                log_once("resume", 0, || format!("could not start a playback stream: {error}"));
                SDL_DestroyAudioStream(stream);
                return None;
            }
            stream
        };
        let cell = Arc::new(StreamCell { stream: RwLock::new(stream) });
        state.streams.retain(|weak| weak.strong_count() != 0);
        state.streams.push(Arc::downgrade(&cell));
        drop(state);
        eprintln!(
            "[audio-native] opened {:?} stream: {} Hz, {} channels, float",
            spec.kind, spec.rate, spec.channels
        );
        Some(Arc::new(SdlSink {
            cell,
            frame_bytes: spec.channels as usize * size_of::<f32>(),
            paused: self.paused.clone(),
        }))
    }

    fn route(&self) -> Route {
        let mut cache = self.cache.lock().expect("route cache");
        let settings_generation = self.settings.generation();
        let due = cache.polled.is_none_or(|at| at.elapsed() >= POLL_INTERVAL);
        let dirty = DEVICES_DIRTY.swap(false, Ordering::Relaxed);
        if !dirty && !due && settings_generation == cache.settings_generation {
            return cache.route;
        }
        if dirty || due {
            cache.polled = Some(Instant::now());
            let devices: Vec<u32> = playback_devices().iter().map(|device| device.id).collect();
            if devices != cache.devices {
                cache.devices = devices;
                self.device_generation.fetch_add(1, Ordering::Relaxed);
            }
        }
        cache.settings_generation = settings_generation;
        let output = match self.settings.output() {
            OutputSetting::Fixed(output) => output,
            OutputSetting::Auto => OutputType::from_device_channels(default_device_channels().unwrap_or(2)),
        };
        let audio3d = self.settings.audio3d();
        let old = cache.route;
        if old.output != output || old.audio3d != audio3d {
            // A real change of what the title is told: it sees a new reroute counter.
            cache.route = Route::new(output, audio3d, old.generation.wrapping_add(1));
            eprintln!(
                "[audio-native] route: {output:?}, {} channels, 3D audio {}",
                cache.route.bus_channels,
                if audio3d { "on" } else { "off" }
            );
        }
        cache.route
    }

    fn device_generation(&self) -> u32 {
        // Both counters only grow, so the sum changes whenever either does; a new SDL
        // session makes stream owners reopen and the controller probe rerun.
        self.device_generation.load(Ordering::Relaxed).wrapping_add(SESSION.load(Ordering::Relaxed))
    }

    fn rumble(&self, large: u8, small: u8) {
        if let Some(sink) = self.rumble.get() {
            sink(large, small);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::{ContextParam, OK, PortParam};
    use crate::diag::Stats;
    use crate::haptics::Haptics;
    use crate::legacy::{AudioOut, TYPE_MAIN};
    use crate::out2::{AudioOut2, RawAttr};

    #[test]
    fn controller_devices_are_recognised_by_name_and_channel_count() {
        let device = |name: &str, channels| DeviceInfo { id: 1, name: name.into(), channels, rate: 48_000 };
        assert!(is_controller_device(&device("Speakers (Wireless Controller)", 4)));
        assert!(is_controller_device(&device("DualSense Wireless Controller", 4)));
        assert!(!is_controller_device(&device("Speakers (Wireless Controller)", 2)));
        assert!(!is_controller_device(&device("Speakers (Realtek Audio)", 4)));
    }

    /// Manual smoke procedure, also runnable unattended:
    /// `cargo test -p sv-audio -- --include-ignored sdl_dummy`. It opens SDL's dummy audio
    /// driver (no sound, no window), drives the title's contract through the real backend
    /// in real time and checks the cadence.
    #[test]
    #[ignore = "opens an SDL3 dummy audio device and runs for about a second"]
    fn sdl_dummy_device_round_trip() {
        // SAFETY: set before any other thread of this test binary touches SDL.
        unsafe { std::env::set_var("SDL_AUDIODRIVER", "dummy") };
        let settings = Arc::new(Settings::default());
        let backend = Arc::new(SdlBackend::new(settings.clone()));
        let stats = Arc::new(Stats::default());
        let haptics = Arc::new(Haptics::new(settings.clone()));

        let devices = playback_devices();
        assert!(!devices.is_empty(), "the dummy driver lists a device");
        let route = backend.route();
        assert_eq!(route.bus_channels, route.output.channels());
        assert!(devices.iter().all(|device| !is_controller_device(device)));

        let audio = AudioOut2::new(backend.clone(), settings.clone(), stats.clone(), haptics.clone());
        let context = audio
            .context_create(&ContextParam {
                max_ports: 3,
                max_object_ports: 36,
                queue_depth: 2,
                num_grains: 256,
                flags: 1,
                ..ContextParam::default()
            })
            .unwrap();
        let user = audio.user_create(1000);
        let bed = audio
            .port_create(context, &PortParam {
                data_format: 0x0200,
                sampling_freq: 48_000,
                user_handle: user,
                ..PortParam::default()
            })
            .unwrap();
        let grain: Vec<f32> = (0..512).map(|i| ((i / 2) as f32 * 0.05).sin() * 0.1).collect();
        let pointer = (grain.as_ptr() as u64).to_le_bytes();
        let start = Instant::now();
        let grains = 150;
        for _ in 0..grains {
            let attribute = [RawAttr { id: 0, value: Some(&pointer) }];
            assert_eq!(unsafe { audio.port_set_attributes(bed, &attribute) }, OK);
            assert_eq!(audio.context_advance(context), OK);
            assert_eq!(audio.context_push(context, 1), OK);
        }
        // 150 grains are 0.8 s; the first 40 ms prime the queue without waiting.
        let elapsed = start.elapsed().as_secs_f64();
        assert!((0.6..1.2).contains(&elapsed), "150 grains took {elapsed} s");
        let snapshot = stats.snapshot();
        assert_eq!(snapshot.grains, grains);
        assert_eq!((snapshot.sinks_opened, snapshot.stalls, snapshot.put_failures), (1, 0, 0));
        assert!(snapshot.peak > 0.05);

        // Pause: pushes keep real time and queue nothing.
        backend.set_paused(true);
        let start = Instant::now();
        for _ in 0..40 {
            assert_eq!(audio.context_advance(context), OK);
            assert_eq!(audio.context_push(context, 1), OK);
        }
        let elapsed = start.elapsed().as_secs_f64();
        assert!((0.15..0.5).contains(&elapsed), "40 paused grains took {elapsed} s");
        backend.set_paused(false);
        assert_eq!(audio.context_advance(context), OK);
        assert_eq!(audio.context_push(context, 1), OK);

        // A legacy stereo s16 port at 44.1 kHz beside it (the movie player's shape).
        let legacy = AudioOut::new(backend.clone(), settings, stats.clone(), haptics);
        let port = legacy.open(1000, TYPE_MAIN, 0, 1024, 44_100, 1);
        assert!(port > 0);
        let pcm = vec![0_u8; 1024 * 2 * 2];
        for _ in 0..8 {
            assert_eq!(legacy.output(port, Some(&pcm)), 1024);
        }
        assert_eq!(legacy.output(port, None), 1024);
        assert_eq!(legacy.close(port), OK);

        assert_eq!(audio.port_destroy(bed), OK);
        assert_eq!(audio.user_destroy(user), OK);
        assert_eq!(audio.context_destroy(context), OK);
        assert_eq!(stats.snapshot().put_failures, 0);

        // Clean shutdown with a stream still held: it is destroyed first and its sink turns
        // silent and deviceless; opens and queries are refused until `initialize`.
        let spec = SinkSpec { kind: SinkKind::Main, rate: 48_000, channels: 2 };
        let held = backend.open_sink(spec).expect("dummy stream");
        assert!(held.has_device());
        let generation = backend.device_generation();
        let report = shutdown();
        assert_eq!(report, ShutdownReport { released: true, streams_destroyed: 1 });
        assert!(!held.put(&[0.0; 4]));
        assert!(!held.has_device());
        assert_eq!(held.queued_frames(), 0);
        held.clear();
        assert!(backend.open_sink(spec).is_none());
        assert!(playback_devices().is_empty());
        assert_eq!(shutdown(), ShutdownReport::default(), "a second shutdown releases nothing");
        drop(held);

        // Reinitialisation: a new session, owners see a new device generation.
        initialize().expect("dummy driver reinitialises");
        assert!(initialize().is_ok(), "initialize is idempotent");
        assert_ne!(backend.device_generation(), generation);
        let sink = backend.open_sink(spec).expect("stream after reinitialisation");
        assert!(sink.put(&[0.0; 4]));
        drop(sink);
        assert_eq!(shutdown(), ShutdownReport { released: true, streams_destroyed: 0 });

        // begin_shutdown then initialize reopens on the same reference.
        initialize().expect("dummy driver reinitialises");
        begin_shutdown();
        assert!(backend.open_sink(spec).is_none());
        initialize().expect("reopened without a new reference");
        assert!(backend.open_sink(spec).is_some());
        assert!(shutdown().released);
    }
}
