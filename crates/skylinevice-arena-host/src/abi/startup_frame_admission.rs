//! Per-frame native admission marker (r436, S8 alternate output).
//!
//! `begin_owned_frame_with` records, for the frame it began on this callback thread, whether the
//! title's regular admission word (`g_retailRegularRendererAdmissionState` 0AFAEDF0 == 4) was
//! required (`Admitted`: the regular callback 0113C130) or not (`NonAdmitted`: the alternate-output
//! callback 05308C40 and the other non-admitted `RunInitialFrameSetup` callers). The frame owners
//! (frame mode, attachments, UI restore, terminal primary write, finish mode, finish and present,
//! and the ordered-UI record owners) ask [`output_frame_admitted`] instead of reading the title word.
//!
//! Regular-route invariance: for an `Admitted` frame, and for a thread with no marker (the
//! initial startup frame), the answer is exactly the previous check, the title word read at the
//! call. Only a frame the native begin started as `NonAdmitted` is accepted without the word.
//! The title's admission word is never written natively (stock 05308C40 never takes it).
//! The marker is cleared when the next begin starts and after the frame end submitted or
//! abandoned the recording.
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FrameAdmission {
    /// Begun by the regular callback while it held the title admission word.
    Admitted,
    /// Begun by a non-admitted `RunInitialFrameSetup` caller (alternate output 05308C64, ...).
    NonAdmitted,
    /// AD5d: inside the native job 30's ordered-UI scope on the early job recording (before the
    /// regular begin adopts it). Set and restored by `startup_job30_ui_scope` only.
    JobScope,
}

/// The marker of the frame this thread began, as a plain state machine (GPU-free tests).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FrameAdmissionMarker(Option<FrameAdmission>);

impl FrameAdmissionMarker {
    /// A begin started: nothing is admitted until it succeeds.
    pub(crate) fn begin_attempt(&mut self) {
        self.0 = None;
    }

    /// The begin produced a native recording for this frame.
    pub(crate) fn began(&mut self, admitted: bool) {
        self.0 = Some(if admitted { FrameAdmission::Admitted } else { FrameAdmission::NonAdmitted });
    }

    /// The frame end submitted (or abandoned) the recording.
    pub(crate) fn finished(&mut self) {
        self.0 = None;
    }

    pub(crate) fn current(self) -> Option<FrameAdmission> {
        self.0
    }

    /// `title_admitted` is the title word test (`AFAEDF0 == 4`), evaluated only when needed.
    pub(crate) fn accepts(self, title_admitted: impl FnOnce() -> bool) -> bool {
        match self.0 {
            Some(FrameAdmission::NonAdmitted | FrameAdmission::JobScope) => true,
            Some(FrameAdmission::Admitted) | None => title_admitted(),
        }
    }
}

thread_local! {
    static MARKER: Cell<FrameAdmissionMarker> = const { Cell::new(FrameAdmissionMarker(None)) };
}

fn update(change: impl FnOnce(&mut FrameAdmissionMarker)) {
    MARKER.with(|cell| {
        let mut marker = cell.get();
        change(&mut marker);
        cell.set(marker);
    });
}

pub(crate) fn begin_attempt() {
    update(FrameAdmissionMarker::begin_attempt);
}

pub(crate) fn began(admitted: bool) {
    update(|marker| marker.began(admitted));
}

pub(crate) fn finished() {
    update(FrameAdmissionMarker::finished);
}

/// AD5d: enter the job-30 scope's admission; returns the marker to restore at its close.
pub(crate) fn enter_job_scope() -> FrameAdmissionMarker {
    MARKER.with(|cell| cell.replace(FrameAdmissionMarker(Some(FrameAdmission::JobScope))))
}

/// AD5d: the job-30 scope closed; the marker it found returns.
pub(crate) fn restore(marker: FrameAdmissionMarker) {
    MARKER.with(|cell| cell.set(marker));
}

pub(crate) fn current() -> Option<FrameAdmission> {
    MARKER.with(|cell| cell.get().current())
}

/// Replaces `regular_frame_admitted(image)` in the frame owners reached by both callbacks.
///
/// # Safety
/// `image` is the mapped title image (read only for the title word fallback).
pub(crate) unsafe fn output_frame_admitted(image: *const u8) -> bool {
    MARKER.with(|cell| cell.get())
        .accepts(|| unsafe { crate::startup_title_memory::regular_frame_admitted(image) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admitted_frame_keeps_the_title_word_check() {
        let mut marker = FrameAdmissionMarker::default();
        marker.begin_attempt();
        marker.began(true);
        assert_eq!(marker.current(), Some(FrameAdmission::Admitted));
        assert!(marker.accepts(|| true));
        assert!(!marker.accepts(|| false));
    }

    #[test]
    fn non_admitted_frame_is_accepted_without_the_title_word() {
        let mut marker = FrameAdmissionMarker::default();
        marker.begin_attempt();
        marker.began(false);
        assert_eq!(marker.current(), Some(FrameAdmission::NonAdmitted));
        assert!(marker.accepts(|| panic!("the title word is not read for a non-admitted frame")));
    }

    #[test]
    fn finish_and_declined_begin_fall_back_to_the_title_word() {
        let mut marker = FrameAdmissionMarker::default();
        assert!(!marker.accepts(|| false));
        marker.began(false);
        marker.finished();
        assert_eq!(marker.current(), None);
        assert!(!marker.accepts(|| false));
        assert!(marker.accepts(|| true));
        // A begin that declines (busy) leaves no marker from the previous frame.
        marker.began(false);
        marker.begin_attempt();
        assert_eq!(marker.current(), None);
        assert!(!marker.accepts(|| false));
    }

    #[test]
    fn thread_local_marker_lifecycle() {
        begin_attempt();
        assert_eq!(current(), None);
        began(false);
        assert_eq!(current(), Some(FrameAdmission::NonAdmitted));
        finished();
        assert_eq!(current(), None);
        began(true);
        assert_eq!(current(), Some(FrameAdmission::Admitted));
        begin_attempt();
        assert_eq!(current(), None);
    }
}
