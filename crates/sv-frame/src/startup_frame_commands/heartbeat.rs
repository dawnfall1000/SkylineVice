//! Last observed frame at each command milestone. Retire knows only the
//! owner, slot and generation, so epoch is omitted consistently throughout.
use super::FrameGeneration;
use std::fmt::Write;
use std::sync::{
    Mutex, OnceLock, TryLockError,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy, Debug)]
pub(super) enum Milestone {
    FinalEnter,
    FinalAccepted,
    SegmentEnter,
    SegmentAccepted,
    ResumeWait,
    ResumeFence,
    Resumed,
    RetireWait,
    RetireFence,
    Released,
}

use Milestone::*;

const EVENTS: [Milestone; 10] = [
    FinalEnter,
    FinalAccepted,
    SegmentEnter,
    SegmentAccepted,
    ResumeWait,
    ResumeFence,
    Resumed,
    RetireWait,
    RetireFence,
    Released,
];

#[derive(Clone, Copy)]
struct Mark {
    order: u64,
    owner: u64,
    slot: usize,
    generation: u64,
}

#[derive(Default, Clone, Copy)]
struct History {
    order: u64,
    latest: [Option<Mark>; EVENTS.len()],
}

#[derive(Default)]
struct Witness {
    history: Mutex<History>,
    lost: AtomicU64,
}

impl Witness {
    fn note(&self, event: Milestone, frame: FrameGeneration) {
        let Ok(mut history) = self.history.try_lock() else {
            self.lost.fetch_add(1, Ordering::Relaxed);
            return;
        };
        // Prefix submissions reuse the frame key. Ordering distinguishes
        // the next entry from the previous successful wait on that key.
        history.order = history.order.wrapping_add(1);
        history.latest[event as usize] = Some(Mark {
            order: history.order,
            owner: frame.owner,
            slot: frame.slot,
            generation: frame.generation,
        });
    }

    fn snapshot(&self) -> String {
        let copy = match self.history.try_lock() {
            Ok(history) => Ok(*history),
            Err(TryLockError::WouldBlock) => Err("busy"),
            Err(TryLockError::Poisoned(_)) => Err("poisoned"),
        };
        // Formatting and allocation happen only on the witness thread
        // after dropping the guard, including the poisoned case.
        let lost = self.lost.load(Ordering::Relaxed);
        let history = match copy {
            Ok(history) => history,
            Err(reason) => return format!("commands={reason} lost={lost}"),
        };
        let mut text = format!("commands=cached lost={lost} [order@owner/slot/generation]");
        for event in EVENTS {
            let _ = write!(text, " {event:?}=");
            match history.latest[event as usize] {
                Some(m) => {
                    let _ = write!(text, "{}@{}/{}/{}", m.order, m.owner, m.slot, m.generation);
                }
                None => text.push('-'),
            }
        }
        text
    }
}

static WITNESS: OnceLock<Option<Witness>> = OnceLock::new();

/// Read the environment once during frame owner creation. Recording and
/// watchdog calls use only OnceLock::get, which never waits on initialization.
pub(super) fn configure() {
    WITNESS.get_or_init(|| {
        std::env::var_os("SKYLINEVICE_HEARTBEAT_WITNESS").map(|_| Witness::default())
    });
}

#[inline]
pub(super) fn note(event: Milestone, frame: FrameGeneration) {
    if let Some(Some(witness)) = WITNESS.get() {
        witness.note(event, frame);
    }
}

/// Nonblocking watchdog snapshot. Observations never poll Vulkan or retain
/// frame resources. Released covers the slot, not separate ledger owners.
pub fn heartbeat_snapshot() -> String {
    match WITNESS.get() {
        None => "commands=uninitialized".into(),
        Some(None) => "commands=disabled".into(),
        Some(Some(witness)) => witness.snapshot(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_segments_and_final_retirement_keep_independent_marks() {
        let witness = Witness::default();
        let first = FrameGeneration {
            owner: 9,
            epoch: 5,
            slot: 2,
            generation: 2,
        };
        let next = FrameGeneration {
            owner: 10,
            epoch: 0,
            slot: 0,
            generation: 1,
        };
        for event in [
            SegmentEnter,
            SegmentAccepted,
            ResumeWait,
            ResumeFence,
            Resumed,
            SegmentEnter,
        ] {
            witness.note(event, first);
        }
        let prefix = witness.snapshot();
        assert!(prefix.contains("SegmentEnter=6@9/2/2 SegmentAccepted=2@9/2/2"));
        assert!(prefix.contains("ResumeWait=3@9/2/2 ResumeFence=4@9/2/2 Resumed=5@9/2/2"));
        assert!(prefix.contains("FinalEnter=- FinalAccepted=-"));

        for event in [FinalEnter, FinalAccepted, RetireWait, RetireFence] {
            witness.note(event, first);
        }
        assert!(
            witness
                .snapshot()
                .contains("RetireWait=9@9/2/2 RetireFence=10@9/2/2 Released=-")
        );
        witness.note(Released, first);
        witness.note(FinalEnter, next);
        let text = witness.snapshot();
        assert!(text.contains("FinalEnter=12@10/0/1 FinalAccepted=8@9/2/2"));
        assert!(text.contains("Released=11@9/2/2"));
    }

    #[test]
    fn contention_drops_events_without_blocking_either_side() {
        let witness = Witness::default();
        let held = witness.history.lock().unwrap();
        witness.note(RetireWait, FrameGeneration::synthetic(2, 1));
        assert_eq!(witness.snapshot(), "commands=busy lost=1");
        drop(held);
        let text = witness.snapshot();
        assert!(text.contains("commands=cached lost=1"));
        assert!(text.contains("RetireWait=-"));
    }
}
