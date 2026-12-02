//! Scalar timing for the startup frame-end branch with no GPU timing pair.

use std::fmt;

const HISTORY_LEN: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FrameEndTimingError {
    InvalidScale,
    InvalidTick,
    TickOrder,
    TickDistance,
    InvalidOldValue,
    FrameAlreadyStarted,
    NoFrameStart,
}

impl fmt::Display for FrameEndTimingError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::InvalidScale => "invalid stock frame clock scale",
            Self::InvalidTick => "missing frame clock tick",
            Self::TickOrder => "frame clock ticks are out of order",
            Self::TickDistance => "frame clock delta exceeds the stock signed range",
            Self::InvalidOldValue => "unsupported previous frame timing value",
            Self::FrameAlreadyStarted => "frame timer already has a start tick",
            Self::NoFrameStart => "frame timer has no start tick",
        })
    }
}

impl std::error::Error for FrameEndTimingError {}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TickScale(f32);

impl TickScale {
    /// Decode the calibrated stock scale at ELF 0x0E758098.
    pub(crate) fn from_bits(bits: u32) -> Result<Self, FrameEndTimingError> {
        let value = f32::from_bits(bits);
        if !value.is_normal() || value <= 0.0 {
            return Err(FrameEndTimingError::InvalidScale);
        }
        Ok(Self(value))
    }

    fn interval(self, start: u64, end: u64) -> Result<f32, FrameEndTimingError> {
        check_tick_order(start, end)?;
        let delta = i64::try_from(end - start).map_err(|_| FrameEndTimingError::TickDistance)?;
        let value = (delta as f32) * self.0;
        if !value.is_finite() {
            return Err(FrameEndTimingError::TickDistance);
        }
        Ok(value)
    }
}

fn check_tick_order(earlier: u64, later: u64) -> Result<(), FrameEndTimingError> {
    if earlier == 0 || later == 0 {
        return Err(FrameEndTimingError::InvalidTick);
    }
    if earlier > later {
        return Err(FrameEndTimingError::TickOrder);
    }
    Ok(())
}

fn check_old_value(value: f32) -> Result<(), FrameEndTimingError> {
    if !value.is_finite() || value < 0.0 {
        return Err(FrameEndTimingError::InvalidOldValue);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WorkerTimingWrites {
    /// First end tick, to ELF 0x0E0E75D0.
    pub(crate) stamp: u64,
    /// Worker interval, to the actual worker object at +0x1C.
    pub(crate) interval: f32,
}

/// Equivalent scalar result for the retained stock prefix 0x01A1D7FD..D861.
pub(crate) fn calculate_worker_interval(
    scale: TickScale,
    owner_start_tick: u64,
    first_end_tick: u64,
    second_end_tick: u64,
    old_interval: f32,
) -> Result<WorkerTimingWrites, FrameEndTimingError> {
    check_old_value(old_interval)?;
    check_tick_order(owner_start_tick, first_end_tick)?;
    check_tick_order(first_end_tick, second_end_tick)?;
    let interval = scale.interval(owner_start_tick, second_end_tick)?;
    let filtered = if (old_interval - interval).abs() > 1.0 {
        interval
    } else {
        interval.mul_add(1.0 / 64.0, old_interval * (63.0 / 64.0))
    };
    Ok(WorkerTimingWrites {
        stamp: first_end_tick,
        interval: filtered,
    })
}

/// Owns the constructor-cold CPU rings and the actual per-frame start tick.
/// The caller checks that the renderer has no GPU pair and keeps this on its worker.
#[derive(Debug)]
pub(crate) struct NoPairTimerState {
    last_tick: u64,
    frame_start: Option<u64>,
    elapsed_history: [f32; HISTORY_LEN],
    next_index: usize,
}

impl NoPairTimerState {
    /// Initialize with the actual two stock constructor tick samples.
    pub(crate) fn new(ticks: [u64; 2]) -> Result<Self, FrameEndTimingError> {
        check_tick_order(ticks[0], ticks[1])?;
        Ok(Self {
            last_tick: ticks[1],
            frame_start: None,
            elapsed_history: [0.0; HISTORY_LEN],
            next_index: 0,
        })
    }

    /// Take the real timer-owner start tick, which precedes worker +0x10.
    pub(crate) fn begin_frame(&mut self, frame_start: u64) -> Result<(), FrameEndTimingError> {
        if self.frame_start.is_some() {
            return Err(FrameEndTimingError::FrameAlreadyStarted);
        }
        check_tick_order(self.last_tick, frame_start)?;
        self.last_tick = frame_start;
        self.frame_start = Some(frame_start);
        Ok(())
    }

    /// Release the active frame on explicit abort, preserving elapsed history.
    pub(crate) fn abort_frame(&mut self) {
        self.frame_start = None;
    }

    /// Check the state and the actual DA03 tick before publishing the early values.
    /// With the retained prefix, use the actual first stamp as the lower bound.
    pub(crate) fn begin_end(
        &mut self,
        scale: TickScale,
        worker_end_tick_floor: u64,
        stamp: u64,
        old_phase_smoothers: [f32; 3],
    ) -> Result<NoPairFrameEnd<'_>, FrameEndTimingError> {
        let start = self.frame_start.ok_or(FrameEndTimingError::NoFrameStart)?;
        check_tick_order(start, worker_end_tick_floor)?;
        check_tick_order(worker_end_tick_floor, stamp)?;
        for value in old_phase_smoothers {
            check_old_value(value)?;
        }
        Ok(NoPairFrameEnd {
            timer: self,
            scale,
            start,
            stamp,
            old_phase_smoothers,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NoPairEarlyWrites {
    /// Overwrites the worker prefix stamp at ELF 0x0E0E75D0.
    pub(crate) stamp: u64,
    /// Logical timer +0x38 and +0x3C, in that order.
    pub(crate) gpu_intervals: [f32; 2],
}

pub(crate) struct NoPairFrameEnd<'a> {
    timer: &'a mut NoPairTimerState,
    scale: TickScale,
    start: u64,
    stamp: u64,
    old_phase_smoothers: [f32; 3],
}

impl<'a> NoPairFrameEnd<'a> {
    pub(crate) fn early_writes(&self) -> NoPairEarlyWrites {
        NoPairEarlyWrites {
            stamp: self.stamp,
            gpu_intervals: [0.0; 2],
        }
    }

    /// Consume the actual DC4A tick sampled after the no-pair phase.
    pub(crate) fn finish(
        self,
        elapsed_tick: u64,
    ) -> Result<NoPairEndPlan<'a>, FrameEndTimingError> {
        check_tick_order(self.stamp, elapsed_tick)?;
        let elapsed = self.scale.interval(self.start, elapsed_tick)?;
        let ring_index = self.timer.next_index;
        let next_index = (ring_index + 1) % HISTORY_LEN;

        // The advanced index selects the next history entry, even on the first frame.
        // The no-pair path never populates the separate, constructor-zero +0x18 ring.
        let samples = [0.0, self.timer.elapsed_history[next_index], 0.0];
        let phase_smoothers =
            std::array::from_fn(|i| smooth_phase(samples[i], self.old_phase_smoothers[i]));
        let writes = NoPairLateWrites {
            ring_index,
            elapsed,
            next_index,
            phase_smoothers,
        };
        Ok(NoPairEndPlan {
            timer: self.timer,
            elapsed_tick,
            writes,
        })
    }
}

fn smooth_phase(sample: f32, old: f32) -> f32 {
    if old == 0.0 || old > 1024.0 {
        sample
    } else {
        old.mul_add(15.0 / 16.0, sample * (1.0 / 16.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NoPairLateWrites {
    /// Element at logical timer +0x28+4*ring_index.
    pub(crate) ring_index: usize,
    pub(crate) elapsed: f32,
    /// Logical timer +0x40, published after the ring write.
    pub(crate) next_index: usize,
    /// ELF 0x0E3F1F64/68/6C, in that order.
    pub(crate) phase_smoothers: [f32; 3],
}

#[must_use]
pub(crate) struct NoPairEndPlan<'a> {
    timer: &'a mut NoPairTimerState,
    elapsed_tick: u64,
    writes: NoPairLateWrites,
}

impl NoPairEndPlan<'_> {
    pub(crate) fn writes(&self) -> NoPairLateWrites {
        self.writes
    }

    /// Publish the native timer history once the caller can apply the timing writes.
    /// Dropping the plan leaves its frame open for explicit abort.
    pub(crate) fn commit(self) {
        self.timer.elapsed_history[self.writes.ring_index] = self.writes.elapsed;
        self.timer.next_index = self.writes.next_index;
        self.timer.last_tick = self.elapsed_tick;
        self.timer.frame_start = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_keeps_cold_filters_and_publishes_actual_elapsed() {
        let scale = TickScale::from_bits(0x3464_762e).unwrap();
        let mut timer = NoPairTimerState::new([10, 11]).unwrap();
        timer.begin_frame(20).unwrap();
        let worker = calculate_worker_interval(scale, 24, 75, 80, 0.0).unwrap();
        assert_eq!(worker.stamp, 75);
        assert_eq!(worker.interval.to_bits(), 0x3447_e768);

        let end = timer.begin_end(scale, 80, 90, [0.0; 3]).unwrap();
        let early = end.early_writes();
        assert_eq!(early.stamp, 90);
        assert_eq!(early.gpu_intervals.map(f32::to_bits), [0; 2]);
        let plan = end.finish(100).unwrap();
        let late = plan.writes();
        assert_eq!((late.ring_index, late.next_index), (0, 1));
        assert_eq!(late.elapsed.to_bits(), 0x378e_c9dd);
        assert_eq!(late.phase_smoothers.map(f32::to_bits), [0; 3]);
        plan.commit();
        assert_eq!(timer.frame_start, None);
        assert_eq!(
            timer.elapsed_history.map(f32::to_bits),
            [0x378e_c9dd, 0, 0, 0]
        );
    }

    #[test]
    fn ring_advances_before_reading_the_smoother_sample() {
        let scale = TickScale::from_bits(1.0_f32.to_bits()).unwrap();
        let mut timer = NoPairTimerState::new([1, 2]).unwrap();
        for i in 0..4 {
            let start = 10 + 100 * i;
            timer.begin_frame(start).unwrap();
            let end = timer
                .begin_end(scale, start, start + 1, [16.0, 32.0, 1025.0])
                .unwrap();
            let plan = end.finish(start + 10 + i).unwrap();
            let late = plan.writes();
            assert_eq!(late.ring_index, i as usize);
            assert_eq!(late.next_index, ((i + 1) % 4) as usize);
            let second = if i == 3 { 30.625 } else { 30.0 };
            assert_eq!(late.phase_smoothers, [15.0, second, 0.0]);
            plan.commit();
        }
        assert_eq!(timer.elapsed_history, [10.0, 11.0, 12.0, 13.0]);
        assert_eq!(timer.next_index, 0);
    }

    #[test]
    fn invalid_inputs_and_discarded_plan_do_not_advance_the_ring() {
        let scale = TickScale::from_bits(1.0_f32.to_bits()).unwrap();
        for bits in [
            0,
            1,
            f32::INFINITY.to_bits(),
            f32::NAN.to_bits(),
            (-1.0_f32).to_bits(),
        ] {
            assert!(matches!(
                TickScale::from_bits(bits),
                Err(FrameEndTimingError::InvalidScale)
            ));
        }
        assert!(matches!(
            NoPairTimerState::new([0, 4]),
            Err(FrameEndTimingError::InvalidTick)
        ));
        assert!(matches!(
            calculate_worker_interval(scale, 3, 4, 5, -1.0),
            Err(FrameEndTimingError::InvalidOldValue)
        ));
        assert!(matches!(
            NoPairTimerState::new([5, 4]),
            Err(FrameEndTimingError::TickOrder)
        ));
        let mut timer = NoPairTimerState::new([3, 4]).unwrap();
        assert!(matches!(
            timer.begin_end(scale, 5, 6, [0.0; 3]),
            Err(FrameEndTimingError::NoFrameStart)
        ));
        timer.begin_frame(10).unwrap();
        assert_eq!(
            timer.begin_frame(11),
            Err(FrameEndTimingError::FrameAlreadyStarted)
        );
        assert!(matches!(
            timer.begin_end(scale, 11, 12, [0.0, f32::NAN, 1.0]),
            Err(FrameEndTimingError::InvalidOldValue)
        ));
        let end = timer.begin_end(scale, 11, 12, [0.0; 3]).unwrap();
        assert!(matches!(
            end.finish(11),
            Err(FrameEndTimingError::TickOrder)
        ));
        let end = timer.begin_end(scale, 11, 12, [0.0; 3]).unwrap();
        assert!(matches!(
            end.finish(u64::MAX),
            Err(FrameEndTimingError::TickDistance)
        ));
        {
            let end = timer.begin_end(scale, 11, 12, [0.0; 3]).unwrap();
            let discarded = end.finish(13).unwrap();
            assert_eq!(discarded.writes().elapsed, 3.0);
        }
        assert_eq!(timer.elapsed_history, [0.0; 4]);
        assert_eq!(timer.next_index, 0);
        assert_eq!(timer.frame_start, Some(10));
        timer.abort_frame();
        assert_eq!(timer.frame_start, None);
        assert_eq!(timer.begin_frame(9), Err(FrameEndTimingError::TickOrder));
        timer.begin_frame(14).unwrap();
    }

    #[cfg(target_arch = "x86_64")]
    mod stock_arithmetic {
        use super::*;
        use std::arch::x86_64::*;

        #[target_feature(enable = "fma")]
        unsafe fn worker(old: f32, delta: i64, scale: f32) -> f32 {
            let old = _mm_set_ss(old);
            let current = _mm_mul_ss(_mm_cvtsi64_ss(_mm_setzero_ps(), delta), _mm_set_ss(scale));
            let difference = _mm_sub_ss(old, current);
            let filtered = _mm_fmadd_ss(
                current,
                _mm_set_ss(0.015625),
                _mm_mul_ss(old, _mm_set_ss(0.984375)),
            );
            let absolute = _mm_and_ps(difference, _mm_castsi128_ps(_mm_set1_epi32(i32::MAX)));
            let outside = _mm_cmplt_ss(_mm_set_ss(1.0), absolute);
            if _mm_movemask_ps(outside) & 1 != 0 {
                _mm_cvtss_f32(current)
            } else {
                _mm_cvtss_f32(filtered)
            }
        }

        #[target_feature(enable = "fma")]
        unsafe fn phase(old: f32, sample: f32) -> f32 {
            let old = _mm_set_ss(old);
            let sample = _mm_set_ss(sample);
            let filtered = _mm_fmadd_ss(
                old,
                _mm_set_ss(0.9375),
                _mm_mul_ss(sample, _mm_set_ss(0.0625)),
            );
            let replace = _mm_or_ps(
                _mm_cmpeq_ss(old, _mm_setzero_ps()),
                _mm_cmplt_ss(_mm_set_ss(1024.0), old),
            );
            if _mm_movemask_ps(replace) & 1 != 0 {
                _mm_cvtss_f32(sample)
            } else {
                _mm_cvtss_f32(filtered)
            }
        }

        #[test]
        fn stock_sse_fma_instruction_sequences_match() {
            // The pinned audience executes the original FMA instructions.
            if !is_x86_feature_detected!("fma") {
                return;
            }
            for scale_bits in [0x3464_762e, 0x3464_75fa, 1.0_f32.to_bits()] {
                let scale = TickScale::from_bits(scale_bits).unwrap();
                for delta in [0_i64, 1, 2, 42, 16_777_217, i64::MAX] {
                    for old in [-0.0, 0.0, 1.0, 2.0, 3.0, 1024.0] {
                        let got =
                            calculate_worker_interval(scale, 4, 4, 4 + delta as u64, old).unwrap();
                        assert_eq!(
                            got.interval.to_bits(),
                            unsafe { worker(old, delta, scale.0) }.to_bits()
                        );
                    }
                }
            }
            for old in [
                -0.0,
                0.0,
                1.003,
                1.0,
                1024.0,
                f32::from_bits(0x4480_0001),
                1025.0,
            ] {
                for sample in [-0.0, 0.0, 1.0, 0.389_657_9, 6127.1] {
                    assert_eq!(
                        smooth_phase(sample, old).to_bits(),
                        unsafe { phase(old, sample) }.to_bits()
                    );
                }
            }
        }
    }
}
