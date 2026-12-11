//! Virtual clock, sink and backend for tests of the device-free core. Time only moves when
//! something sleeps, so pacing tests are exact and take no wall time.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::backend::{Backend, Clock, Sink, SinkKind, SinkSpec};
use crate::layout::{OutputType, Route};

#[derive(Default)]
pub struct FakeClock {
    now: AtomicU64,
}

impl Clock for FakeClock {
    fn now_nanos(&self) -> u64 {
        self.now.load(Ordering::Relaxed)
    }

    fn sleep_nanos(&self, nanos: u64) {
        self.now.fetch_add(nanos, Ordering::Relaxed);
    }
}

struct SinkState {
    /// Every sample ever accepted.
    samples: Vec<f32>,
    /// Frames queued at `stamp`.
    queued: usize,
    stamp: u64,
}

/// A device that consumes frames at exactly its sample rate.
pub struct FakeSink {
    clock: Arc<FakeClock>,
    pub rate: u32,
    pub channels: u32,
    pub kind: SinkKind,
    state: Mutex<SinkState>,
    paused: AtomicBool,
    frozen: AtomicBool,
    refuse: AtomicBool,
    clears: AtomicU32,
}

impl FakeSink {
    pub fn new(clock: Arc<FakeClock>, rate: u32, channels: u32) -> Arc<Self> {
        Self::with_kind(clock, rate, channels, SinkKind::Main)
    }

    pub fn with_kind(clock: Arc<FakeClock>, rate: u32, channels: u32, kind: SinkKind) -> Arc<Self> {
        Arc::new(Self {
            clock,
            rate,
            channels,
            kind,
            state: Mutex::new(SinkState { samples: Vec::new(), queued: 0, stamp: 0 }),
            paused: AtomicBool::new(false),
            frozen: AtomicBool::new(false),
            refuse: AtomicBool::new(false),
            clears: AtomicU32::new(0),
        })
    }

    fn settle(&self, state: &mut SinkState) {
        let now = self.clock.now_nanos();
        if !self.frozen.load(Ordering::Relaxed) {
            let played = (now - state.stamp) * u64::from(self.rate) / 1_000_000_000;
            if played != 0 {
                state.queued = state.queued.saturating_sub(played as usize);
                // Keep the fraction of a frame that has not played yet.
                state.stamp += played * 1_000_000_000 / u64::from(self.rate);
            }
            if state.queued == 0 {
                state.stamp = now;
            }
        } else {
            state.stamp = now;
        }
    }

    /// Paused: reports no device, takes nothing.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    /// Frozen: still a device, but it stopped consuming.
    pub fn set_frozen(&self, frozen: bool) {
        self.settle(&mut self.state.lock().unwrap());
        self.frozen.store(frozen, Ordering::Relaxed);
    }

    pub fn set_refuse(&self, refuse: bool) {
        self.refuse.store(refuse, Ordering::Relaxed);
    }

    /// Everything accepted so far, interleaved.
    pub fn samples(&self) -> Vec<f32> {
        self.state.lock().unwrap().samples.clone()
    }

    pub fn total_frames(&self) -> usize {
        self.state.lock().unwrap().samples.len() / self.channels as usize
    }

    pub fn clears(&self) -> u32 {
        self.clears.load(Ordering::Relaxed)
    }
}

impl Sink for FakeSink {
    fn put(&self, interleaved: &[f32]) -> bool {
        if self.refuse.load(Ordering::Relaxed) || self.paused.load(Ordering::Relaxed) {
            return false;
        }
        let mut state = self.state.lock().unwrap();
        self.settle(&mut state);
        state.samples.extend_from_slice(interleaved);
        state.queued += interleaved.len() / self.channels as usize;
        true
    }

    fn queued_frames(&self) -> usize {
        let mut state = self.state.lock().unwrap();
        self.settle(&mut state);
        state.queued
    }

    fn clear(&self) {
        let mut state = self.state.lock().unwrap();
        state.queued = 0;
        state.stamp = self.clock.now_nanos();
        self.clears.fetch_add(1, Ordering::Relaxed);
    }

    fn has_device(&self) -> bool {
        !self.paused.load(Ordering::Relaxed)
    }
}

pub struct FakeBackend {
    pub clock: Arc<FakeClock>,
    route: Mutex<Route>,
    devices: AtomicU32,
    /// Main device present.
    pub main_device: AtomicBool,
    /// Controller audio device present.
    pub controller_device: AtomicBool,
    pub sinks: Mutex<Vec<Arc<FakeSink>>>,
    pub rumble: Mutex<Vec<(u8, u8)>>,
}

impl FakeBackend {
    pub fn new(output: OutputType, audio3d: bool) -> Arc<Self> {
        Arc::new(Self {
            clock: Arc::new(FakeClock::default()),
            route: Mutex::new(Route::new(output, audio3d, 0)),
            devices: AtomicU32::new(0),
            main_device: AtomicBool::new(true),
            controller_device: AtomicBool::new(false),
            sinks: Mutex::new(Vec::new()),
            rumble: Mutex::new(Vec::new()),
        })
    }

    /// Change the route the way a device or settings change does.
    pub fn set_route(&self, output: OutputType, audio3d: bool) {
        let mut route = self.route.lock().unwrap();
        *route = Route::new(output, audio3d, route.generation + 1);
        self.devices.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_controller(&self, present: bool) {
        self.controller_device.store(present, Ordering::Relaxed);
        self.devices.fetch_add(1, Ordering::Relaxed);
    }

    /// Sinks of one kind, oldest first.
    pub fn sinks_of(&self, kind: SinkKind) -> Vec<Arc<FakeSink>> {
        self.sinks.lock().unwrap().iter().filter(|sink| sink.kind == kind).cloned().collect()
    }

    /// Newest main sink.
    pub fn main_sink(&self) -> Arc<FakeSink> {
        self.sinks_of(SinkKind::Main).pop().expect("a main sink was opened")
    }
}

impl Backend for FakeBackend {
    fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    fn open_sink(&self, spec: SinkSpec) -> Option<Arc<dyn Sink>> {
        let present = match spec.kind {
            SinkKind::Main => &self.main_device,
            SinkKind::Controller => &self.controller_device,
        };
        if !present.load(Ordering::Relaxed) {
            return None;
        }
        let sink = FakeSink::with_kind(self.clock.clone(), spec.rate, spec.channels, spec.kind);
        self.sinks.lock().unwrap().push(sink.clone());
        Some(sink)
    }

    fn route(&self) -> Route {
        *self.route.lock().unwrap()
    }

    fn device_generation(&self) -> u32 {
        self.devices.load(Ordering::Relaxed)
    }

    fn rumble(&self, large: u8, small: u8) {
        self.rumble.lock().unwrap().push((large, small));
    }
}
