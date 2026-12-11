//! Counters and log-once lines of the native audio owner.
//!
//! `SKYLINEVICE_TRACE_AUDIO=1` prints every event line; without it only the first
//! occurrence of each event is printed.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
pub struct Stats {
    /// Grains handed to a device or to the sample clock.
    pub grains: AtomicU64,
    /// Pushes that found a primed device queue empty.
    pub underruns: AtomicU64,
    /// Blocking pushes that waited 200 ms without the queue draining and cleared it.
    pub stalls: AtomicU64,
    /// `ContextAdvance` calls answered with "not ready".
    pub not_ready: AtomicU64,
    /// Device puts that failed.
    pub put_failures: AtomicU64,
    /// Device streams opened.
    pub sinks_opened: AtomicU64,
    /// Route changes applied to a running context.
    pub reroutes: AtomicU64,
    /// Largest sample magnitude put on a main bus, as `f32` bits.
    peak: AtomicU32,
    first_sound: AtomicBool,
}

/// Plain copy of the counters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub grains: u64,
    pub underruns: u64,
    pub stalls: u64,
    pub not_ready: u64,
    pub put_failures: u64,
    pub sinks_opened: u64,
    pub reroutes: u64,
    pub peak: f32,
}

impl Stats {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            grains: self.grains.load(Ordering::Relaxed),
            underruns: self.underruns.load(Ordering::Relaxed),
            stalls: self.stalls.load(Ordering::Relaxed),
            not_ready: self.not_ready.load(Ordering::Relaxed),
            put_failures: self.put_failures.load(Ordering::Relaxed),
            sinks_opened: self.sinks_opened.load(Ordering::Relaxed),
            reroutes: self.reroutes.load(Ordering::Relaxed),
            peak: f32::from_bits(self.peak.load(Ordering::Relaxed)),
        }
    }

    pub fn count(counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::Relaxed);
    }

    /// Record the peak of a main-bus grain; the first audible grain is logged.
    pub fn observe_peak(&self, peak: f32) {
        if peak.is_nan() || peak <= 0.0 {
            return;
        }
        let mut seen = self.peak.load(Ordering::Relaxed);
        while peak > f32::from_bits(seen) {
            match self.peak.compare_exchange_weak(seen, peak.to_bits(), Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(now) => seen = now,
            }
        }
        if !self.first_sound.swap(true, Ordering::Relaxed) {
            eprintln!(
                "[audio-native] AUDIO_NATIVE_FIRST_NONZERO_PCM peak={peak:e} grain={}",
                self.grains.load(Ordering::Relaxed)
            );
        }
    }
}

fn trace() -> bool {
    static TRACE: OnceLock<bool> = OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("SKYLINEVICE_TRACE_AUDIO").is_some())
}

/// Print `describe()` the first time `(site, key)` is seen, or every time while tracing.
pub fn log_once(site: &'static str, key: u64, describe: impl FnOnce() -> String) {
    static SEEN: Mutex<Option<HashSet<(&'static str, u64)>>> = Mutex::new(None);
    let first = SEEN
        .lock()
        .map(|mut seen| seen.get_or_insert_with(HashSet::new).insert((site, key)))
        .unwrap_or(false);
    if first || trace() {
        eprintln!("[audio-native] {site}: {}", describe());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_keeps_the_maximum() {
        let stats = Stats::default();
        stats.observe_peak(0.0);
        stats.observe_peak(f32::NAN);
        assert_eq!(stats.snapshot().peak, 0.0);
        stats.observe_peak(0.25);
        stats.observe_peak(0.125);
        stats.observe_peak(0.5);
        assert_eq!(stats.snapshot().peak, 0.5);
        Stats::count(&stats.underruns);
        assert_eq!(stats.snapshot().underruns, 1);
    }
}
