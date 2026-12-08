//! Arena frame sequencing and operation-local snapshots; no worker TLS or backing ownership.
use crate::{
    FrameGeneration, renderer_context::WorkerContextKey, startup_frame_commands::SubmittedFrame,
};
use std::{fmt, num::NonZeroU32};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NextFrameRefusal {
    Receipt {
        expected: FrameGeneration,
        observed: FrameGeneration,
    },
    Cursor {
        expected: (u32, u32),
        observed: (u32, u32),
    },
    RepeatedDrain,
    StockWork,
    NativeWork,
}

impl fmt::Display for NextFrameRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Receipt { expected, observed } => {
                write!(
                    f,
                    "predecessor receipt changed from {expected:?} to {observed:?}"
                )
            }
            Self::Cursor { expected, observed } => {
                write!(
                    f,
                    "frame epoch/slot {observed:?} has no successor publication (expected {expected:?})"
                )
            }
            Self::RepeatedDrain => f.write_str("empty drain already adopted for this receipt"),
            Self::StockWork => {
                f.write_str("empty drain has outstanding or unknown stock submit stamps")
            }
            Self::NativeWork => f.write_str("empty drain has unfinished native recording work"),
        }
    }
}

impl std::error::Error for NextFrameRefusal {}

/// The exact native predecessor and its authorized title cursor. A stock
/// empty-ring drain changes only the logical cursor, not the queue predecessor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NextFrame {
    predecessor: FrameGeneration,
    cursor: (u32, u32),
    drained: bool,
}

impl NextFrame {
    pub fn after_present(submitted: SubmittedFrame, next_slot: u32) -> Self {
        let predecessor = submitted.key();
        Self {
            predecessor,
            cursor: (predecessor.epoch().wrapping_add(1), next_slot),
            drained: false,
        }
    }

    pub fn cursor(self) -> (u32, u32) {
        self.cursor
    }

    /// The same predecessor with the title's adopted cursor (see `poll_predecessor`: the title
    /// advanced its epoch on frames without native work). Never moves the cursor backwards.
    pub fn with_adopted_cursor(self, cursor: (u32, u32)) -> Self {
        if (cursor.0.wrapping_sub(self.cursor.0) as i32) > 0 {
            Self { cursor, ..self }
        } else {
            self
        }
    }

    fn verify_receipt(self, submitted: SubmittedFrame) -> Result<(), NextFrameRefusal> {
        let observed = submitted.key();
        if observed != self.predecessor {
            return Err(NextFrameRefusal::Receipt {
                expected: self.predecessor,
                observed,
            });
        }
        Ok(())
    }

    /// Use only at the verified stock handoff after its `-1`-stamp loop, with
    /// the native recording owner idle. Do not publish this cursor until the
    /// matching native predecessor fence has completed at the handoff.
    pub fn after_empty_drain(
        self,
        submitted: SubmittedFrame,
        observed: (u32, u32),
        count: NonZeroU32,
        empty_stock_ring: bool,
    ) -> Result<Self, NextFrameRefusal> {
        self.verify_receipt(submitted)?;
        if self.drained {
            return Err(NextFrameRefusal::RepeatedDrain);
        }
        if !empty_stock_ring {
            return Err(NextFrameRefusal::StockWork);
        }
        let expected = (self.cursor.0.wrapping_add(count.get()), self.cursor.1);
        if observed != expected {
            return Err(NextFrameRefusal::Cursor { expected, observed });
        }
        Ok(Self {
            cursor: observed,
            drained: true,
            ..self
        })
    }

    /// Return the exact predecessor if it is still busy. A drain never
    /// authorizes inventing a receipt or using an epoch-derived command bank.
    pub fn poll_predecessor(
        self,
        submitted: SubmittedFrame,
        cursor: (u32, u32),
        poll: impl FnOnce(SubmittedFrame) -> anyhow::Result<bool>,
    ) -> anyhow::Result<Option<FrameGeneration>> {
        self.verify_receipt(submitted)?;
        if cursor != self.cursor {
            // The title advances its frame epoch on frames that record no GPU work (seen at
            // the post-group stage transition after the intro movie: +2 epochs, same slot).
            // The native predecessor is still the verified receipt, so a cursor that moved
            // FORWARD is adopted and observed; only a cursor that went backwards is refused
            // (frame keys must stay monotonic for the native command banks).
            let ahead = cursor.0.wrapping_sub(self.cursor.0) as i32;
            if ahead <= 0 {
                return Err(NextFrameRefusal::Cursor {
                    expected: self.cursor,
                    observed: cursor,
                }
                .into());
            }
            sv_core::startup_guard_log::observe_once(
                "regular frame cursor advanced without a native frame",
                u64::from(ahead as u32) << 8 | u64::from(cursor.1 != self.cursor.1),
                || format!("expected {:?}, title is at {cursor:?} ({ahead} epochs ahead); adopted", self.cursor),
            );
        }
        Ok((!poll(submitted)?).then_some(self.predecessor))
    }
}

#[derive(Clone, Copy)]
pub struct WorkerRecording {
    pub bound_owner: WorkerContextKey,
    pub frame_owner: WorkerContextKey,
    pub key: FrameGeneration,
    pub output_slot: u32,
    pub next_frame: Option<(u32, u32)>,
    pub mode: Option<u32>,
    pub has_constants: bool,
    pub has_roots: bool,
    pub has_primary: bool,
    pub has_regular_pass: bool,
}

impl WorkerRecording {
    pub(crate) fn is_selected(self) -> bool {
        self.frame_owner == self.bound_owner
            && self.next_frame == Some((self.key.epoch(), self.output_slot))
    }
}
