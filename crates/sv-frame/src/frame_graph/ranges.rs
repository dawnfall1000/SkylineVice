//! Per-frame legacy command-range recorder (spec S5 D2.3, section 3.4).
//!
//! The legacy command-range index is the GPU order key: the console submitted
//! ranges in index order, not in job execution order. Phase 1 records in ring
//! order and asserts that the selected range never goes below the highest range
//! already selected in this frame; each violating `(job type, range, previous)`
//! triple is reported once. `stitch` returns the segments in ascending range
//! order, stable inside a range (the phase-2 submit order).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, ensure};

/// Legacy command range id (`SwitchRetailLegacyCommandRange` 011F5120 `esi`).
pub type RangeId = u16;

/// One job of the current frame, in ring (execution) order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct JobKey {
    /// Position in this frame's dispatch order (0-based).
    pub seq: u32,
    /// Title job type (`rec+0x1C`).
    pub job_type: u32,
}

/// A range already holding segments from an earlier job, re-entered later.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrderViolation {
    pub job_type: u32,
    pub range: RangeId,
    /// Highest range selected earlier in the frame.
    pub previous: RangeId,
}

/// Ordered command segments recorded into one range.
pub struct RangeBuffer<S> {
    pub segments: Vec<(JobKey, S)>,
}

impl<S> Default for RangeBuffer<S> {
    fn default() -> Self {
        Self { segments: Vec::new() }
    }
}

/// Per-frame `BTreeMap<range, RangeBuffer>` with the non-decreasing assertion.
pub struct RangeRecorder<S> {
    ranges: BTreeMap<RangeId, RangeBuffer<S>>,
    current: Option<(JobKey, RangeId)>,
    high_water: Option<RangeId>,
    violations: u64,
    reported: BTreeSet<(u32, RangeId, RangeId)>,
}

impl<S> Default for RangeRecorder<S> {
    fn default() -> Self {
        Self {
            ranges: BTreeMap::new(),
            current: None,
            high_water: None,
            violations: 0,
            reported: BTreeSet::new(),
        }
    }
}

impl<S> RangeRecorder<S> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Native `SwitchRetailLegacyCommandRange(ctx, range)` for `job`. Entering a
    /// range that already holds segments appends (types 8, 65, 73, 83 re-enter).
    /// Returns the violation the first time its triple is seen this recorder's
    /// lifetime; every violation is counted.
    pub fn select(&mut self, job: JobKey, range: RangeId) -> Option<OrderViolation> {
        self.current = Some((job, range));
        self.ranges.entry(range).or_default();
        let previous = self.high_water;
        self.high_water = Some(previous.map_or(range, |high| high.max(range)));
        let previous = previous.filter(|&high| range < high)?;
        self.violations += 1;
        let violation = OrderViolation { job_type: job.job_type, range, previous };
        self.reported
            .insert((job.job_type, range, previous))
            .then_some(violation)
    }

    /// The job and range the next segment records into.
    pub fn current(&self) -> Option<(JobKey, RangeId)> {
        self.current
    }

    /// Closes the job's range selection (native `EndRenderPhaseJob`).
    pub fn end_job(&mut self) {
        self.current = None;
    }

    /// Appends a segment to the selected range for the selected job.
    pub fn push_segment(&mut self, segment: S) -> Result<()> {
        let (job, range) = self.current.ok_or_else(|| anyhow::anyhow!("no command range selected"))?;
        self.ranges.entry(range).or_default().segments.push((job, segment));
        Ok(())
    }

    /// The selected job's newest segment in the selected range.
    pub fn current_segment_mut(&mut self) -> Option<&mut S> {
        let (job, range) = self.current?;
        self.ranges
            .get_mut(&range)?
            .segments
            .last_mut()
            .filter(|(owner, _)| *owner == job)
            .map(|(_, segment)| segment)
    }

    pub fn violations(&self) -> u64 {
        self.violations
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.values().all(|range| range.segments.is_empty())
    }

    /// Ranges touched this frame, ascending.
    pub fn touched(&self) -> impl Iterator<Item = RangeId> + '_ {
        self.ranges.keys().copied()
    }

    /// Drains the frame: ascending range, stable inside a range. Resets the
    /// range state for the next frame; the reported-once set is kept.
    pub fn stitch(&mut self) -> Vec<(RangeId, JobKey, S)> {
        let ranges = std::mem::take(&mut self.ranges);
        self.current = None;
        self.high_water = None;
        self.violations = 0;
        ranges
            .into_iter()
            .flat_map(|(range, buffer)| buffer.segments.into_iter().map(move |(job, s)| (range, job, s)))
            .collect()
    }

    /// Drops this frame's segments (abort path).
    pub fn reset(&mut self) {
        let _ = self.stitch();
    }

    /// Asserts that no segment is still being recorded (frame-end precondition).
    pub fn require_closed(&self) -> Result<()> {
        ensure!(self.current.is_none(), "a job still holds command range {:?}", self.current.map(|c| c.1));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seq: u32, job_type: u32) -> JobKey {
        JobKey { seq, job_type }
    }

    /// Small deterministic LCG; the tests stay reproducible without a crate.
    fn lcg(state: &mut u64) -> u64 {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *state >> 33
    }

    #[test]
    fn range_stitch_order_random_sequences() {
        let mut state = 0x5eed_u64;
        for _ in 0..200 {
            let mut recorder = RangeRecorder::new();
            let mut expected = Vec::new();
            let jobs = 1 + lcg(&mut state) % 12;
            for seq in 0..jobs as u32 {
                let job = key(seq, (lcg(&mut state) % 90) as u32);
                for _ in 0..1 + lcg(&mut state) % 3 {
                    let range = (lcg(&mut state) % 200) as u16;
                    recorder.select(job, range);
                    let payload = expected.len();
                    recorder.push_segment(payload).unwrap();
                    expected.push((range, job, payload));
                }
                recorder.end_job();
            }
            // Ascending range, stable (recording order) inside a range.
            expected.sort_by_key(|&(range, _, payload)| (range, payload));
            assert_eq!(recorder.stitch(), expected);
            assert!(recorder.is_empty());
        }
    }

    #[test]
    fn duplicate_range_entries_append() {
        // Type 8 is Switch(19), Switch(20); 65/73/83 appear twice.
        let mut recorder = RangeRecorder::new();
        recorder.select(key(0, 8), 19);
        recorder.push_segment("a").unwrap();
        recorder.select(key(0, 8), 20);
        recorder.push_segment("b").unwrap();
        recorder.select(key(1, 65), 20);
        recorder.push_segment("c").unwrap();
        recorder.select(key(1, 65), 20);
        recorder.push_segment("d").unwrap();
        let order: Vec<_> = recorder.stitch().into_iter().map(|(r, _, s)| (r, s)).collect();
        assert_eq!(order, [(19, "a"), (20, "b"), (20, "c"), (20, "d")]);
    }

    #[test]
    fn violation_counter_increments_and_reports_once_per_triple() {
        let mut recorder = RangeRecorder::<()>::new();
        assert_eq!(recorder.select(key(0, 21), 53), None);
        assert_eq!(recorder.select(key(1, 1), 62), None);
        let first = recorder.select(key(2, 27), 54);
        assert_eq!(first, Some(OrderViolation { job_type: 27, range: 54, previous: 62 }));
        // Same triple again: counted, not reported.
        assert_eq!(recorder.select(key(3, 27), 54), None);
        assert_eq!(recorder.violations(), 2);
        // Equal range is not a violation.
        assert_eq!(recorder.select(key(4, 1), 62), None);
        assert_eq!(recorder.violations(), 2);
        recorder.stitch();
        assert_eq!(recorder.violations(), 0);
        // New frame: the high water mark restarts.
        assert_eq!(recorder.select(key(0, 27), 54), None);
    }

    #[test]
    fn segment_requires_selection_and_belongs_to_job() {
        let mut recorder = RangeRecorder::new();
        assert!(recorder.push_segment(1).is_err());
        recorder.select(key(0, 1), 62);
        recorder.push_segment(1).unwrap();
        assert_eq!(recorder.current_segment_mut().copied(), Some(1));
        recorder.select(key(1, 15), 62);
        assert!(recorder.current_segment_mut().is_none(), "segment of another job");
        assert!(recorder.require_closed().is_err());
        recorder.end_job();
        recorder.require_closed().unwrap();
    }

    #[test]
    fn main_view_pass_table_reenters_range_79() {
        // passlist_mainview_0369E590.tsv: range 79 recorded again after 80
        // (row index 221 of the 322 ranged rows). The assertion reports it.
        let mut recorder = RangeRecorder::<()>::new();
        let mv = key(0, 1);
        for range in [62, 63, 64, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 78, 79, 80] {
            assert_eq!(recorder.select(mv, range), None);
        }
        assert_eq!(recorder.select(mv, 79), Some(OrderViolation { job_type: 1, range: 79, previous: 80 }));
    }
}
