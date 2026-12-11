//! Pacing of a push against the device queue.
//!
//! The title's audio thread has no timer of its own: a blocking push is its clock. A push
//! queues one grain and then waits until the device queue is back at the latency target, so
//! the thread settles at one grain per grain period with about the target queued. While the
//! queue is still filling (priming) a push returns at once.
//!
//! Without a device (none present, paused, lost) the same rule runs against a virtual queue
//! that drains in real time, so the title keeps the same cadence in silence.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::backend::{Clock, Sink};
use crate::diag::{Stats, log_once};

/// A blocking push that cannot get below its limit for this long clears the queue.
pub const STALL_NANOS: u64 = 200_000_000;
const POLL_NANOS: u64 = 1_000_000;

#[derive(Clone, Copy, Debug)]
pub struct PaceParams {
    /// Frames per grain.
    pub grain: usize,
    pub rate: u32,
    /// Grains the caller may have outstanding (AudioOut2 queue depth; 1 for legacy ports).
    pub depth: u32,
    /// Target queued latency on a device.
    pub latency_ms: u32,
}

impl PaceParams {
    fn grain_nanos(&self) -> u64 {
        self.grain as u64 * 1_000_000_000 / u64::from(self.rate.max(1))
    }

    /// Frames kept queued on a device: the latency target in whole grains, between 2 and
    /// 16 grains.
    pub fn device_target(&self) -> usize {
        let grain = self.grain.max(1);
        let frames = self.rate as usize * self.latency_ms as usize / 1000;
        frames.div_ceil(grain).clamp(2, 16) * grain
    }
}

#[derive(Default)]
pub struct Pacer {
    /// End of the virtual queue, in clock nanoseconds.
    virtual_until: AtomicU64,
    /// The device queue reached its target since the last underrun or stall.
    primed: AtomicBool,
}

impl Pacer {
    fn virtual_nanos(&self, clock: &dyn Clock) -> u64 {
        self.virtual_until.load(Ordering::Relaxed).saturating_sub(clock.now_nanos())
    }

    /// Grains queued beyond what the pacing keeps on purpose. Zero means a new grain is
    /// welcome.
    pub fn backlog(&self, sink: Option<&dyn Sink>, clock: &dyn Clock, params: &PaceParams) -> u32 {
        match sink.filter(|sink| sink.has_device()) {
            Some(sink) => sink
                .queued_frames()
                .saturating_sub(params.device_target())
                .div_ceil(params.grain.max(1)) as u32,
            None => self.virtual_nanos(clock).div_ceil(params.grain_nanos().max(1)) as u32,
        }
    }

    /// Queue `grains` grains (`data` is the PCM of one, `None` for silence) and, when
    /// `blocking`, wait until the backlog is below `depth`.
    #[allow(clippy::too_many_arguments)]
    pub fn submit(
        &self,
        sink: Option<&dyn Sink>,
        data: Option<&[f32]>,
        grains: u32,
        blocking: bool,
        clock: &dyn Clock,
        params: &PaceParams,
        stats: &Stats,
    ) {
        let mut device = sink.filter(|sink| sink.has_device());
        if let Some(sink) = device
            && grains != 0
        {
            if self.primed.load(Ordering::Relaxed) && sink.queued_frames() == 0 {
                self.primed.store(false, Ordering::Relaxed);
                Stats::count(&stats.underruns);
                log_once("underrun", 0, || {
                    "a primed device queue ran empty before the next grain arrived".into()
                });
            }
            if let Some(data) = data
                && !sink.put(data)
            {
                Stats::count(&stats.put_failures);
                log_once("put", 0, || "the device refused PCM; pacing on the sample clock".into());
                device = None;
            }
        }
        if device.is_none() && grains != 0 {
            let now = clock.now_nanos();
            let start = self.virtual_until.load(Ordering::Relaxed).max(now);
            self.virtual_until
                .store(start + params.grain_nanos() * u64::from(grains), Ordering::Relaxed);
            self.primed.store(false, Ordering::Relaxed);
        }
        stats.grains.fetch_add(u64::from(grains), Ordering::Relaxed);

        if blocking {
            self.wait(device, clock, params, stats);
        }
        if let Some(sink) = device
            && !self.primed.load(Ordering::Relaxed)
            && sink.queued_frames() >= params.device_target()
        {
            self.primed.store(true, Ordering::Relaxed);
        }
    }

    /// Wait until the backlog is below `depth`.
    pub fn wait(&self, device: Option<&dyn Sink>, clock: &dyn Clock, params: &PaceParams, stats: &Stats) {
        let grain = params.grain.max(1);
        let slack = (params.depth.max(1) as usize - 1) * grain;
        let Some(sink) = device else {
            let keep = u64::from(params.depth.max(1) - 1) * params.grain_nanos();
            let over = self.virtual_nanos(clock).saturating_sub(keep);
            if over != 0 {
                clock.sleep_nanos(over);
            }
            return;
        };
        let limit = params.device_target() + slack;
        let start = clock.now_nanos();
        while sink.has_device() && sink.queued_frames() > limit {
            if clock.now_nanos().saturating_sub(start) > STALL_NANOS {
                // The device stopped consuming. Start over instead of holding the title's
                // audio thread.
                sink.clear();
                self.primed.store(false, Ordering::Relaxed);
                Stats::count(&stats.stalls);
                log_once("stall", 0, || {
                    "the device queue did not drain for 200 ms; cleared it".into()
                });
                break;
            }
            clock.sleep_nanos(POLL_NANOS);
        }
    }

    /// Wait until everything queued has played (legacy flush), bounded by the queued
    /// duration plus the stall time.
    pub fn drain(&self, sink: Option<&dyn Sink>, clock: &dyn Clock, params: &PaceParams) {
        match sink.filter(|sink| sink.has_device()) {
            Some(sink) => {
                let rate = u64::from(params.rate.max(1));
                let budget = sink.queued_frames() as u64 * 1_000_000_000 / rate + STALL_NANOS;
                let start = clock.now_nanos();
                while sink.has_device()
                    && sink.queued_frames() != 0
                    && clock.now_nanos().saturating_sub(start) < budget
                {
                    clock.sleep_nanos(POLL_NANOS);
                }
                self.primed.store(false, Ordering::Relaxed);
            }
            None => {
                let ahead = self.virtual_nanos(clock);
                if ahead != 0 {
                    clock.sleep_nanos(ahead);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{FakeClock, FakeSink};
    use std::sync::Arc;

    const PARAMS: PaceParams = PaceParams { grain: 256, rate: 48_000, depth: 2, latency_ms: 40 };

    #[test]
    fn device_target_is_whole_grains_between_two_and_sixteen() {
        assert_eq!(PARAMS.device_target(), 8 * 256);
        assert_eq!(PaceParams { latency_ms: 10, ..PARAMS }.device_target(), 2 * 256);
        assert_eq!(PaceParams { latency_ms: 200, ..PARAMS }.device_target(), 16 * 256);
        assert_eq!(PaceParams { grain: 4096, ..PARAMS }.device_target(), 2 * 4096);
    }

    #[test]
    fn device_push_primes_then_settles_at_one_grain_per_period() {
        let clock = Arc::new(FakeClock::default());
        let sink = FakeSink::new(clock.clone(), 48_000, 2);
        let pacer = Pacer::default();
        let stats = Stats::default();
        let grain = vec![0.0_f32; 256 * 2];
        // Priming: eight grains fit under the target and return without waiting.
        for _ in 0..8 {
            pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        }
        assert_eq!(clock.now_nanos(), 0);
        assert_eq!(sink.queued_frames(), 8 * 256);
        assert_eq!(pacer.backlog(Some(&*sink), &*clock, &PARAMS), 0);
        // Steady state: 1000 more grains take 1000 grain periods (within the 1 ms poll).
        for _ in 0..1000 {
            pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
            assert!(pacer.backlog(Some(&*sink), &*clock, &PARAMS) < PARAMS.depth);
        }
        let expected = 1000 * 256 * 1_000_000_000_u64 / 48_000;
        let elapsed = clock.now_nanos();
        assert!(elapsed.abs_diff(expected) < 12_000_000, "elapsed {elapsed} expected {expected}");
        assert_eq!(stats.snapshot().underruns, 0);
        assert_eq!(stats.snapshot().stalls, 0);
        assert_eq!(stats.snapshot().grains, 1008);
    }

    #[test]
    fn non_blocking_pushes_raise_the_backlog() {
        let clock = Arc::new(FakeClock::default());
        let sink = FakeSink::new(clock.clone(), 48_000, 2);
        let pacer = Pacer::default();
        let stats = Stats::default();
        let grain = vec![0.0_f32; 256 * 2];
        for _ in 0..10 {
            pacer.submit(Some(&*sink), Some(&grain), 1, false, &*clock, &PARAMS, &stats);
        }
        assert_eq!(clock.now_nanos(), 0);
        assert_eq!(pacer.backlog(Some(&*sink), &*clock, &PARAMS), 2);
        clock.sleep_nanos(2 * 5_333_334);
        assert_eq!(pacer.backlog(Some(&*sink), &*clock, &PARAMS), 0);
    }

    #[test]
    fn underrun_is_counted_once_per_gap_and_only_when_primed() {
        let clock = Arc::new(FakeClock::default());
        let sink = FakeSink::new(clock.clone(), 48_000, 1);
        let pacer = Pacer::default();
        let stats = Stats::default();
        let grain = vec![0.0_f32; 256];
        // An empty queue before priming is not an underrun.
        pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        clock.sleep_nanos(1_000_000_000);
        pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        assert_eq!(stats.snapshot().underruns, 0);
        for _ in 0..8 {
            pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        }
        // The title stalls for a second: the primed queue runs dry.
        clock.sleep_nanos(1_000_000_000);
        pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        assert_eq!(stats.snapshot().underruns, 1);
    }

    #[test]
    fn stalled_device_is_cleared_after_200_ms() {
        let clock = Arc::new(FakeClock::default());
        let sink = FakeSink::new(clock.clone(), 48_000, 1);
        sink.set_frozen(true);
        let pacer = Pacer::default();
        let stats = Stats::default();
        let grain = vec![0.0_f32; 256];
        for _ in 0..9 {
            pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        }
        assert_eq!(clock.now_nanos(), 0);
        pacer.submit(Some(&*sink), Some(&grain), 1, true, &*clock, &PARAMS, &stats);
        assert_eq!(stats.snapshot().stalls, 1);
        assert_eq!(sink.queued_frames(), 0);
        assert!(clock.now_nanos() > STALL_NANOS && clock.now_nanos() < STALL_NANOS + 5_000_000);
    }

    #[test]
    fn without_a_device_the_sample_clock_keeps_real_time() {
        let clock = Arc::new(FakeClock::default());
        let pacer = Pacer::default();
        let stats = Stats::default();
        for _ in 0..375 {
            pacer.submit(None, None, 1, true, &*clock, &PARAMS, &stats);
            assert!(pacer.backlog(None, &*clock, &PARAMS) < PARAMS.depth);
        }
        // 375 grains of 256 frames are two seconds; depth 2 lets one grain run ahead.
        let elapsed = clock.now_nanos();
        assert!(elapsed.abs_diff(2_000_000_000 - 5_333_333) < 1_000, "elapsed {elapsed}");
        // A paused sink behaves the same and takes no PCM.
        let sink = FakeSink::new(clock.clone(), 48_000, 1);
        sink.set_paused(true);
        let before = clock.now_nanos();
        for _ in 0..10 {
            pacer.submit(Some(&*sink), Some(&[0.0; 256]), 1, true, &*clock, &PARAMS, &stats);
        }
        assert_eq!(sink.total_frames(), 0);
        assert!((clock.now_nanos() - before).abs_diff(10 * 5_333_333) < 1_000);
    }

    #[test]
    fn refused_pcm_falls_back_to_the_sample_clock() {
        let clock = Arc::new(FakeClock::default());
        let sink = FakeSink::new(clock.clone(), 48_000, 1);
        sink.set_refuse(true);
        let pacer = Pacer::default();
        let stats = Stats::default();
        for _ in 0..4 {
            pacer.submit(Some(&*sink), Some(&[0.0; 256]), 1, true, &*clock, &PARAMS, &stats);
        }
        assert_eq!(stats.snapshot().put_failures, 4);
        assert!(clock.now_nanos() > 3 * 5_333_333 - 1_000);
    }

    #[test]
    fn drain_waits_for_the_queue_to_play_out() {
        let clock = Arc::new(FakeClock::default());
        let sink = FakeSink::new(clock.clone(), 48_000, 1);
        let pacer = Pacer::default();
        let stats = Stats::default();
        let legacy = PaceParams { depth: 1, ..PARAMS };
        for _ in 0..4 {
            pacer.submit(Some(&*sink), Some(&[0.0; 256]), 1, true, &*clock, &legacy, &stats);
        }
        pacer.drain(Some(&*sink), &*clock, &legacy);
        assert_eq!(sink.queued_frames(), 0);
        assert!(clock.now_nanos().abs_diff(4 * 5_333_333) < 2_000_000);
    }
}
