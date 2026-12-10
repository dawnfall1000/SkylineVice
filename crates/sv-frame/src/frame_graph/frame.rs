//! FrameBegin / FrameEnd around the `FrameCommands` generation (spec S5 D2.1,
//! sections 3.1 and 3.5).
//!
//! `frame_begin` is the native half of `RunInitialFrameSetup` 0318C870 (it
//! replaces `SetupInitialFrameTargets` 01988680 and returns its success byte);
//! `frame_end` is the queue-drained precondition and range stitch of the single
//! `FinishRetailFrameEnd` 01A1D7F0 owner. Submission and present stay with the
//! existing finish owners (`finish_regular_frame`, first/third arms).

use anyhow::{Context as _, Result, bail, ensure};

use super::jobs::layout;
use super::ranges::{JobKey, RangeId, RangeRecorder};
use crate::startup_frame_commands::{FrameCommands, RecordingFrame};
use crate::startup_recording_labels::BANKS;

/// What begins a recording generation; `FrameCommands` in the arena.
pub trait FrameSource {
    type Frame: Copy;
    /// `Ok(None)`: the slot's previous submission is still pending (refuse).
    fn begin_frame(&mut self, epoch: u32) -> Result<Option<Self::Frame>>;
}

impl FrameSource for FrameCommands {
    type Frame = RecordingFrame;

    fn begin_frame(&mut self, epoch: u32) -> Result<Option<RecordingFrame>> {
        self.begin(epoch)
    }
}

/// Label bank of an epoch (`RendererFrameRecordingBankLabels`, 3 banks).
pub fn label_bank(epoch: u32) -> usize {
    epoch as usize % BANKS
}

/// Consumer state the frame end waits on (S5 3.2, 3.5 step 1).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct QueueObservation {
    /// `[queue+0x458]` queued records.
    pub count: u32,
    /// The render-job worker is inside a job (native flag replacing `ctx+0xC`).
    pub worker_active: bool,
}

impl QueueObservation {
    /// Reads the queued count of the title ring.
    ///
    /// # Safety
    /// `queue` must be the live `RenderJobQueue` object.
    pub unsafe fn read(queue: *const u8, worker_active: bool) -> Self {
        let count = unsafe { queue.add(layout::COUNT).cast::<u32>().read_volatile() };
        Self { count, worker_active }
    }

    pub fn drained(self) -> bool {
        self.count == 0 && !self.worker_active
    }
}

struct OpenFrame<F> {
    epoch: u32,
    frame: F,
    jobs: u32,
}

/// Recording of one frame, ready for submit-time ordering.
pub struct FrameEndPlan<F, S> {
    pub epoch: u32,
    pub frame: F,
    /// Ascending range, stable inside a range.
    pub ordered: Vec<(RangeId, JobKey, S)>,
    pub jobs: u32,
    pub violations: u64,
}

/// The frame graph's frame lifecycle and range recorder.
pub struct FrameGraph<F, S> {
    next_epoch: u32,
    open: Option<OpenFrame<F>>,
    ranges: RangeRecorder<S>,
}

impl<F: Copy, S> Default for FrameGraph<F, S> {
    fn default() -> Self {
        Self { next_epoch: 0, open: None, ranges: RangeRecorder::new() }
    }
}

impl<F: Copy, S> FrameGraph<F, S> {
    pub fn new() -> Self {
        Self::default()
    }

    /// FD-BEGIN. Returns the stock success byte: `false` when the source
    /// refuses (slot still pending); the epoch is not consumed then.
    pub fn frame_begin(&mut self, source: &mut impl FrameSource<Frame = F>) -> Result<bool> {
        ensure!(self.open.is_none(), "frame begin while the previous frame is neither ended nor aborted");
        ensure!(self.ranges.is_empty(), "frame begin with unstitched ranges");
        let epoch = self.next_epoch;
        let Some(frame) = source.begin_frame(epoch)? else {
            return Ok(false);
        };
        self.next_epoch = epoch.checked_add(1).context("frame epochs exhausted")?;
        self.open = Some(OpenFrame { epoch, frame, jobs: 0 });
        Ok(true)
    }

    pub fn current_epoch(&self) -> Option<u32> {
        self.open.as_ref().map(|open| open.epoch)
    }

    /// Key of the next job of the open frame (ring order).
    pub fn next_job(&mut self, job_type: u32) -> Result<JobKey> {
        let open = self.open.as_mut().context("render job outside an open frame")?;
        let key = JobKey { seq: open.jobs, job_type };
        open.jobs += 1;
        Ok(key)
    }

    pub fn ranges_mut(&mut self) -> &mut RangeRecorder<S> {
        &mut self.ranges
    }

    /// FD-END precondition and stitch. Refuses while the title ring still
    /// holds jobs or the worker is inside one; the open frame stays open.
    pub fn frame_end(&mut self, queue: QueueObservation) -> Result<FrameEndPlan<F, S>> {
        if self.open.is_none() {
            bail!("frame end without an open frame");
        }
        ensure!(
            queue.drained(),
            "frame end before the render-job queue drained (count {}, worker active {})",
            queue.count,
            queue.worker_active
        );
        self.ranges.require_closed()?;
        let open = self.open.take().expect("checked above");
        let violations = self.ranges.violations();
        let ordered = self.ranges.stitch();
        Ok(FrameEndPlan { epoch: open.epoch, frame: open.frame, ordered, jobs: open.jobs, violations })
    }

    /// Drops the open frame and its segments; the caller aborts the recording.
    pub fn abort(&mut self) -> Option<F> {
        self.ranges.reset();
        self.open.take().map(|open| open.frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slot model of `FrameCommands::begin`: epoch % 3, busy slot refuses.
    #[derive(Default)]
    struct Slots {
        busy: [bool; BANKS],
        begun: Vec<u32>,
    }

    impl FrameSource for Slots {
        type Frame = u32;
        fn begin_frame(&mut self, epoch: u32) -> Result<Option<u32>> {
            if self.busy[label_bank(epoch)] {
                return Ok(None);
            }
            self.begun.push(epoch);
            Ok(Some(epoch))
        }
    }

    #[test]
    fn frame_begin_epoch_monotone_and_banked() {
        let mut graph = FrameGraph::<u32, ()>::new();
        let mut slots = Slots::default();
        for expected in 0..10u32 {
            assert!(graph.frame_begin(&mut slots).unwrap());
            assert_eq!(graph.current_epoch(), Some(expected));
            assert_eq!(label_bank(expected), expected as usize % 3);
            let plan = graph.frame_end(QueueObservation::default()).unwrap();
            assert_eq!(plan.epoch, expected);
        }
        assert_eq!(slots.begun, (0..10).collect::<Vec<_>>());
    }

    #[test]
    fn frame_begin_refuses_while_previous_open_or_slot_busy() {
        let mut graph = FrameGraph::<u32, ()>::new();
        let mut slots = Slots::default();
        assert!(graph.frame_begin(&mut slots).unwrap());
        assert!(graph.frame_begin(&mut slots).is_err(), "previous generation unsubmitted");
        graph.abort();
        slots.busy[1] = true;
        assert!(!graph.frame_begin(&mut slots).unwrap(), "busy slot: success byte false");
        assert_eq!(graph.current_epoch(), None);
        slots.busy[1] = false;
        assert!(graph.frame_begin(&mut slots).unwrap());
        assert_eq!(graph.current_epoch(), Some(1), "refusal did not consume the epoch");
    }

    #[test]
    fn frame_end_precondition_queue_drained() {
        let mut graph = FrameGraph::<u32, &str>::new();
        let mut slots = Slots::default();
        assert!(graph.frame_end(QueueObservation::default()).is_err(), "no open frame");
        graph.frame_begin(&mut slots).unwrap();
        let shadow = graph.next_job(21).unwrap();
        let main = graph.next_job(1).unwrap();
        graph.ranges_mut().select(main, 62);
        graph.ranges_mut().push_segment("mv").unwrap();
        graph.ranges_mut().select(shadow, 53);
        graph.ranges_mut().push_segment("shadow").unwrap();
        graph.ranges_mut().end_job();
        assert!(graph.frame_end(QueueObservation { count: 1, worker_active: false }).is_err());
        assert!(graph.frame_end(QueueObservation { count: 0, worker_active: true }).is_err());
        assert_eq!(graph.current_epoch(), Some(0), "refused end keeps the frame open");
        let plan = graph.frame_end(QueueObservation::default()).unwrap();
        let order: Vec<_> = plan.ordered.iter().map(|(r, _, s)| (*r, *s)).collect();
        assert_eq!(order, [(53, "shadow"), (62, "mv")]);
        assert_eq!((plan.jobs, plan.violations), (2, 1));
    }

    #[test]
    fn abort_leaves_no_open_generation() {
        let mut graph = FrameGraph::<u32, u8>::new();
        let mut slots = Slots::default();
        graph.frame_begin(&mut slots).unwrap();
        let job = graph.next_job(8).unwrap();
        graph.ranges_mut().select(job, 19);
        graph.ranges_mut().push_segment(1).unwrap();
        assert_eq!(graph.abort(), Some(0));
        assert!(graph.next_job(8).is_err());
        assert!(graph.frame_begin(&mut slots).unwrap());
        assert!(graph.ranges_mut().is_empty());
    }

    #[test]
    fn queue_observation_reads_count_cell() {
        let mut queue = vec![0u8; 0x540];
        queue[layout::COUNT..layout::COUNT + 4].copy_from_slice(&3u32.to_le_bytes());
        let seen = unsafe { QueueObservation::read(queue.as_ptr(), false) };
        assert_eq!(seen.count, 3);
        assert!(!seen.drained());
    }
}
