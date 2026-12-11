//! What the device-free core needs from a device layer. [`crate::sdl`] implements it over
//! SDL3; [`crate::testkit`] implements it with a virtual clock for tests.

use std::sync::Arc;

use crate::layout::Route;

pub trait Clock: Send + Sync {
    /// Monotonic time in nanoseconds.
    fn now_nanos(&self) -> u64;
    fn sleep_nanos(&self, nanos: u64);
}

/// One playback stream taking interleaved 32-bit float PCM.
pub trait Sink: Send + Sync {
    /// Queue PCM. `false` when the device refused it.
    fn put(&self, interleaved: &[f32]) -> bool;
    /// Frames accepted and not yet consumed by the device.
    fn queued_frames(&self) -> usize;
    /// Drop queued PCM.
    fn clear(&self);
    /// `false` while paused or after the device went away: the caller then paces on the
    /// sample clock so the title's audio thread keeps real time.
    fn has_device(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinkKind {
    /// Default playback device.
    Main,
    /// The attached controller's own audio device: 4 channels, speaker pair then actuator
    /// pair.
    Controller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinkSpec {
    pub kind: SinkKind,
    pub rate: u32,
    pub channels: u32,
}

pub trait Backend: Send + Sync {
    fn clock(&self) -> &dyn Clock;
    /// Open a stream. `None` when there is no such device; the owner then runs silent on
    /// the sample clock (main) or falls back (controller).
    fn open_sink(&self, spec: SinkSpec) -> Option<Arc<dyn Sink>>;
    /// Current output route. Cheap: called on every push.
    fn route(&self) -> Route;
    /// Counter that changes when the set of playback devices changes.
    fn device_generation(&self) -> u32;
    /// Drive the two rumble motors (0..255 each).
    fn rumble(&self, large: u8, small: u8);
}
