//! AD5d: the ordered-UI scope of the native job 30 (`RecordRetailOrderedUiCompositePass_Phase30Job`
//! body `02DA4F70`), a scope of its own kind (`UiScopeKind::Job30`), not a regular-frame scope.
//!
//! Stock (ELF, pseudoc `02DA4F70` 349-406): step 4 selects colour `v509` (`[0BF1A5C0]`, scene
//! attachment 7) and the depth arm (`[0BF1A5C8]` attachment 3 or `[0BF1A428]` attachment 5),
//! stores `ctx+74284 = 1`, `ctx+74674 |= 0x40`, `ctx+74020 = 1` and calls
//! `PrepareSelectedRenderTargets(ctx, 0xFF, 0, 1)`: **no clear, no primary**. Steps 5..8 draw
//! the ordered UI into that pair (fade, QR, `DrawOrderedUiRecordBanks(0)`, fade); step 9
//! (`02DA7907..02DA7A5E`) pops the renderer state stack.
//!
//! Job 30 runs before the regular callback opens its frame (the job queue drains first; the
//! regular begin adopts `frame.early_job_recording`), so this owner never touches
//! `frame.primary`, `frame.mode` or `frame.regular_pass`:
//! * [`Job30OrderedUiScope::open`] resolves the step-4 records by identity to the published
//!   scene attachments (`SCENE_ATTACHMENTS[7]` and `[3]`/`[5]`, the same shared `RegularTarget`
//!   access records the regular mode-1 tail leases), transitions both into their attachment
//!   states with the reader image tracker (job convention, like job 65) after reconciling it
//!   with the regular access record, and opens `RegularUiState::job30` with the pair held in
//!   `frame.job30_ui_pass` (served to the UI owners in place of the regular pass while open).
//! * [`Job30OrderedUiScope::close`] (and its drop guard on early returns) hands each final
//!   attachment access to the reader tracker and to the `RegularTarget` record of the same
//!   image, so the later regular pass of the frame starts its barriers from the job-30 state,
//!   retains the scope's GPU state to the recording's fence and restores what the scope
//!   replaced (`regular_ui`, `regular_snapshot`, `pending_scissor`, thread render state,
//!   admission marker).

use std::num::NonZeroUsize;
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::FrameGeneration;
use sv_frame::renderer_context::ThreadRenderState;
use sv_frame::startup_regular_pass::{AttachmentAccess, RecordedRegularPass};
use sv_frame::startup_regular_targets::{RegularTarget, hand_off_is_newer};

use crate::renderer_context::Viewport;
use crate::startup_frame_admission::{self, FrameAdmissionMarker};
use crate::startup_output::startup_regular_ui::{self, RegularUiState, startup_ui_context};
use crate::startup_reader_chokes::{self as reader, ImageRole, Lease, Recording};
use crate::startup_worker_context::WORKER_CONTEXT;

/// `SCENE_ATTACHMENTS` slot of the step-4 colour (`[0BF1A5C0]`, producer `04238DFD`).
pub(crate) const COLOR_ATTACHMENT: usize = 7;
/// Depth slots: `[0BF1A5C8]` (producer `042384A0`) and `[0BF1A428]` (`042385FF`).
pub(crate) const DEPTH_ATTACHMENTS: [usize; 2] = [3, 5];

/// The context scissor `BindRenderPhaseDefaultState` leaves at step 3 (`02DA5123`): the frame
/// seed `OutputBeginOwnedFrameImageOperand18` `[0, 0, 0x3FFF, 0x3FFF]` (inference: the default
/// state's scissor is the frame-begin seed; the native frame's current scissor belongs to the
/// previous frame until the regular begin resets it).
const DEFAULT_SCISSOR: vk::Rect2D = vk::Rect2D {
    offset: vk::Offset2D { x: 0, y: 0 },
    extent: vk::Extent2D { width: 0x3fff, height: 0x3fff },
};

/// What the open scope replaced, restored at its close.
struct Saved {
    regular_ui: Option<RegularUiState>,
    regular_snapshot: Option<Viewport>,
    pending_scissor: vk::Rect2D,
    render_state: Option<ThreadRenderState>,
    admission: Option<FrameAdmissionMarker>,
}

/// The scope's GPU-side state (ordered content draw frames, pipelines, the attachment leases),
/// kept to the recording's fence like the regular `RegularUiState`.
struct RetiredScope(#[allow(dead_code, reason = "kept alive to the fence")] (Option<RegularUiState>, Option<RecordedRegularPass>));

// SAFETY: the retained state is never accessed again; it is only dropped by the frame's
// `FrameCommands`, which lives in this worker's thread-local `WORKER_CONTEXT`, so the drop runs on
// the thread that built it (the same thread that owns a regular `RegularUiState` to its fence).
unsafe impl Send for RetiredScope {}
// SAFETY: as above; no shared access exists.
unsafe impl Sync for RetiredScope {}

/// The open job-30 ordered-UI scope; closes on drop (early `?` returns of the job body).
pub(crate) struct Job30OrderedUiScope {
    image: usize,
    key: FrameGeneration,
    saved: Option<Saved>,
}

/// How an attachment's tracked state enters the scope.
#[derive(Clone, Copy)]
enum Entry {
    /// The reader tracker holds the current state.
    Tracked,
    /// The regular access record is newer: adopt it into the tracker first.
    Adopt(AttachmentAccess),
    /// Never used by either tracker: first use, contents undefined.
    First,
}

fn access_of(state: sv_frame::resource_access::AccessState) -> AttachmentAccess {
    AttachmentAccess { layout: state.layout, stage: state.stage, access: state.access }
}

/// Reconcile the reader image tracker with the `RegularTarget` record of the same image.
/// `regular` is `previous_access` (the newer of the last regular commit and the last job-30
/// hand-off), `hand_off` / `submission` the two records it chose from. Refuses by name when the
/// two trackers disagree and the order of their last writers cannot be established.
fn reconcile(
    what: &str,
    identity: usize,
    regular: AttachmentAccess,
    hand_off: Option<(FrameGeneration, AttachmentAccess)>,
    submission: Option<(FrameGeneration, AttachmentAccess)>,
    reader_state: Option<sv_frame::resource_access::AccessState>,
    reader_tracked: bool,
) -> Result<Entry> {
    let Some(reader_state) = reader_state else {
        ensure!(
            !reader_tracked,
            "job-30 {what} {identity:#x}: the reader tracker holds per-subresource states (no whole-image access): \
             cannot be reconciled with the regular record"
        );
        return Ok(if regular.layout == vk::ImageLayout::UNDEFINED { Entry::First } else { Entry::Adopt(regular) });
    };
    if regular.layout == vk::ImageLayout::UNDEFINED || regular.layout == reader_state.layout {
        return Ok(Entry::Tracked);
    }
    match (hand_off, submission) {
        // The regular pass used the image after the last job-30 hand-off, and no reader-tracker
        // user changed it since (it still holds the handed-off state): the regular record is newer.
        (Some((handed, at)), Some((submitted, _)))
            if !hand_off_is_newer(handed, submitted) && at.layout == reader_state.layout =>
        {
            Ok(Entry::Adopt(regular))
        }
        // The hand-off is newer than every regular commit and another reader-tracker user moved
        // the image on after it: the reader tracker is newer.
        (Some((handed, at)), submitted)
            if at.layout != reader_state.layout
                && submitted.is_none_or(|(submitted, _)| hand_off_is_newer(handed, submitted)) =>
        {
            Ok(Entry::Tracked)
        }
        _ => bail!(
            "job-30 {what} {identity:#x}: reader tracker {:?} and regular record {:?} disagree and the order of their last \
             writers is unknown (last job-30 hand-off {:?}, last regular commit {:?}): cannot be reconciled",
            reader_state.layout,
            regular.layout,
            hand_off.map(|(frame, access)| (frame, access.layout)),
            submission.map(|(frame, access)| (frame, access.layout)),
        ),
    }
}

/// The shared regular target of `SCENE_ATTACHMENTS[index]` when it is the engine record `record`.
fn scene_target(index: usize, record: NonZeroUsize, what: &str, usage: vk::ImageUsageFlags) -> Result<RegularTarget> {
    let owners = crate::startup_scene_registry::SCENE_ATTACHMENTS
        .lock()
        .ok()
        .context("scene attachment lock poisoned")?;
    let owner = owners
        .get(index)
        .and_then(Option::as_ref)
        .filter(|owner| owner.target.is_engine_record() && owner.target.binding().title == record.get())
        .with_context(|| format!("job-30 {what} record {record:#x} is not the engine record adopted by scene attachment {index}"))?;
    ensure!(
        owner.target.image_usage().contains(usage),
        "job-30 {what} scene attachment {index} lacks {usage:?}"
    );
    Ok(owner.regular_target())
}

impl Job30OrderedUiScope {
    /// Open the scope for the step-4 records `colour` (scene attachment 7) and `depth` (scene
    /// attachment `depth_index`, 3 or 5).
    ///
    /// # Safety
    /// `image` is the mapped retail image; called on the renderer worker inside the native job 30,
    /// with no rendering scope open on the frame recording.
    pub(crate) unsafe fn open(image: usize, colour: NonZeroUsize, depth: NonZeroUsize, depth_index: usize) -> Result<Self> {
        ensure!(DEPTH_ATTACHMENTS.contains(&depth_index), "job-30 depth arm names scene attachment {depth_index}");
        let color_target = scene_target(COLOR_ATTACHMENT, colour, "colour", vk::ImageUsageFlags::COLOR_ATTACHMENT)?;
        let depth_target = scene_target(depth_index, depth, "depth", vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)?;
        // PrepareSelectedRenderTargets(ctx, 0xFF, 0, 1) records no clear for these targets. The
        // native pending first-use clears (the counterpart of a pending target clear; the early
        // begin drained the queue) must therefore be empty for both: refuse instead of guessing.
        let pending: Vec<String> = [("colour", &color_target), ("depth", &depth_target)]
            .into_iter()
            .filter(|(_, target)| reader::first_init_pending(image, *target.binding().image))
            .map(|(what, target)| format!("{what} {:#x}", target.title_identity()))
            .collect();
        ensure!(
            pending.is_empty(),
            "job-30 step 4 PrepareSelectedRenderTargets(ctx, 0xFF, 0, 1) selects targets with a pending first-use clear ({}): \
             refused by name (stock records no clear here)",
            pending.join(", ")
        );
        let output = startup_regular_ui::ui_default_output()?;

        let key = crate::vk_device::with_startup_device(|_, _, device| {
            WORKER_CONTEXT.with_borrow_mut(|context| -> Result<(FrameGeneration, Saved)> {
                let (owner, _) = context.binding.context("job-30 UI scope without a bound renderer")?;
                let viewport = context.slot.cpu_state(owner)?.defaults.viewport;
                let frame = context.first_frame.as_mut().context("job-30 UI scope without a native frame owner")?;
                ensure!(frame.owner == owner, "job-30 UI scope on a worker whose frame owner changed");
                let active = frame.commands.active().context("job-30 UI scope without an active recording")?;
                let key = active.key();
                // The job's recording is the active one: begun early for the job queue
                // (`early_job_recording`) or already adopted by the regular begin when job 30
                // runs after it (live2n: early None, active = the regular recording).
                ensure!(
                    frame.job30_ui_pass.is_none() && !frame.regular_ui.as_ref().is_some_and(RegularUiState::is_job30),
                    "nested job-30 UI scope"
                );
                // Reconcile both attachments before recording any barrier (independent failures together).
                let mut plans = Vec::with_capacity(2);
                let mut refusals = Vec::new();
                for (what, target) in [("colour", &color_target), ("depth", &depth_target)] {
                    let vk_image = *target.binding().image;
                    let entry = target.previous_access(&mut frame.commands).and_then(|regular| {
                        reconcile(
                            what,
                            target.title_identity(),
                            regular,
                            target.handed_off(),
                            target.last_submission(),
                            reader::tracked_whole_access(image, vk_image)?,
                            reader::image_tracked(image, vk_image)?,
                        )
                    });
                    match entry {
                        Ok(entry) => plans.push(entry),
                        Err(error) => refusals.push(format!("{error:#}")),
                    }
                }
                ensure!(refusals.is_empty(), "{}", refusals.join("; "));
                let mut leases: Vec<Lease> = Vec::new();
                let accesses = {
                    let mut retain = |lease: Lease| -> Result<()> {
                        leases.push(lease);
                        Ok(())
                    };
                    let mut rec = Recording {
                        device,
                        command: active.command_buffer(),
                        frame: key.generation(),
                        key: Some(key),
                        dynamic_rendering: true,
                        retain: &mut retain,
                    };
                    let mut accesses = Vec::with_capacity(2);
                    for ((target, role), entry) in [(&color_target, ImageRole::Color), (&depth_target, ImageRole::Depth)].into_iter().zip(plans) {
                        let binding = target.binding();
                        if let Entry::Adopt(access) = entry {
                            reader::adopt_layout(image, *binding.image, access.layout, access.stage, access.access)?;
                        }
                        let lease: Lease = Arc::new(target.clone());
                        let state = reader::begin_tracked_attachment(
                            &mut rec,
                            image,
                            *binding.image,
                            binding.format,
                            role,
                            matches!(entry, Entry::First),
                            &lease,
                        )?;
                        accesses.push(access_of(state));
                    }
                    accesses
                };
                for lease in leases {
                    frame.commands.retain(key, lease)?;
                }
                let pass = RecordedRegularPass::job_scope(
                    key,
                    (color_target.clone(), accesses[0]),
                    Some((depth_target.clone(), accesses[1])),
                );
                let saved = Saved {
                    regular_ui: frame.regular_ui.take(),
                    regular_snapshot: frame.regular_snapshot.replace(viewport),
                    pending_scissor: std::mem::replace(&mut frame.pending_scissor, DEFAULT_SCISSOR),
                    render_state: None,
                    admission: None,
                };
                frame.regular_ui = Some(RegularUiState::job30(key, output));
                frame.job30_ui_pass = Some(pass);
                Ok((key, saved))
            })
        });
        let (key, saved) = key?;
        let mut scope = Self { image, key, saved: Some(saved) };
        // From here the drop guard restores everything above.
        let saved = scope.saved.as_mut().expect("just set");
        saved.admission = Some(startup_frame_admission::enter_job_scope());
        saved.render_state = Some(startup_ui_context::job30_bind(colour.get(), depth.get())?);
        if crate::startup_guard_log::trace_renderer_frame(key.epoch()) {
            eprintln!(
                "SkylineVice job 30 ordered-UI scope opened on {key:?}: colour {colour:#x} (scene attachment {COLOR_ATTACHMENT}), \
                 depth {depth:#x} (scene attachment {depth_index}), no primary, no clear"
            );
        }
        Ok(scope)
    }

    /// The recording this scope belongs to.
    pub(crate) fn recording(&self) -> FrameGeneration {
        self.key
    }

    /// Close in stock order (step 9, `02DA7907..02DA7A5E` `PopRendererStateStack`).
    pub(crate) fn close(mut self) -> Result<()> {
        self.finish()
    }

    fn finish(&mut self) -> Result<()> {
        let Some(saved) = self.saved.take() else { return Ok(()) };
        if let Some(state) = saved.render_state {
            startup_ui_context::job30_unbind(state);
        }
        if let Some(marker) = saved.admission {
            startup_frame_admission::restore(marker);
        }
        let (image, key) = (self.image, self.key);
        WORKER_CONTEXT.with_borrow_mut(|context| -> Result<()> {
            let frame = context.first_frame.as_mut().context("job-30 UI scope close without a native frame owner")?;
            let ui = frame.regular_ui.take();
            let pass = frame.job30_ui_pass.take();
            frame.regular_ui = saved.regular_ui;
            frame.regular_snapshot = saved.regular_snapshot;
            frame.pending_scissor = saved.pending_scissor;
            let mut errors = Vec::new();
            match ui.as_ref() {
                Some(ui) if ui.is_job30() && ui.recording() == key => {
                    let (open, failed) = ui.ordered_content_state();
                    if open || failed {
                        sv_core::startup_guard_log::observe_once("job 30 ui scope content", u64::from(open) << 1 | u64::from(failed), || {
                            format!("SkylineVice job 30 ordered-UI scope closed with its ordered content record open={open} failed={failed}")
                        });
                    }
                }
                other => errors.push(format!(
                    "the open UI scope is not the job-30 scope of {key:?} ({:?})",
                    other.map(|ui| (ui.kind(), ui.recording()))
                )),
            }
            // One tracker per image across the hand-off: the reader tracker and the regular
            // access record both continue from the scope's final accesses.
            if let Some(pass) = pass.as_ref() {
                for (target, access) in pass.color.iter().chain(&pass.depth) {
                    let binding = target.binding();
                    match reader::adopt_layout(image, *binding.image, access.layout, access.stage, access.access) {
                        Ok(()) => target.hand_off_access(key, *access),
                        Err(error) => errors.push(format!(
                            "{:#x}: the reader tracker refused the final access {:?}: {error:#}",
                            target.title_identity(),
                            access.layout
                        )),
                    }
                }
            } else {
                errors.push("the job-30 attachment pair vanished".to_string());
            }
            if let Err(error) = frame.commands.retain(key, Arc::new(RetiredScope((ui, pass)))) {
                errors.push(format!("scope state not retained to the fence: {error:#}"));
            }
            ensure!(errors.is_empty(), "job-30 ordered-UI scope close: {}", errors.join("; "));
            Ok(())
        })
    }
}

impl Drop for Job30OrderedUiScope {
    fn drop(&mut self) {
        if let Err(error) = self.finish() {
            sv_core::startup_guard_log::observe_once("job 30 ui scope drop", 0, || {
                format!("SkylineVice job 30 ordered-UI scope closed by its drop guard with errors: {error:#}")
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_frame::resource_access::AccessState;

    const COLOR: vk::ImageLayout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
    const READ: vk::ImageLayout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;

    fn access(layout: vk::ImageLayout) -> AttachmentAccess {
        AttachmentAccess { layout, stage: vk::PipelineStageFlags2::NONE, access: vk::AccessFlags2::NONE }
    }

    fn state(layout: vk::ImageLayout) -> Option<AccessState> {
        Some(AccessState { layout, stage: vk::PipelineStageFlags2::NONE, access: vk::AccessFlags2::NONE })
    }

    fn entry(
        regular: vk::ImageLayout,
        hand_off: Option<(FrameGeneration, vk::ImageLayout)>,
        submission: Option<(FrameGeneration, vk::ImageLayout)>,
        reader: Option<AccessState>,
    ) -> Result<Entry> {
        reconcile(
            "colour",
            0x5c0,
            access(regular),
            hand_off.map(|(f, l)| (f, access(l))),
            submission.map(|(f, l)| (f, access(l))),
            reader,
            reader.is_some(),
        )
    }

    #[test]
    fn hand_off_order_follows_the_recording() {
        let a = FrameGeneration::synthetic(1, 1);
        assert!(!hand_off_is_newer(a, a), "a commit of the same recording follows the hand-off");
        // Synthetic keys share epoch 0: neither is later.
        assert!(!hand_off_is_newer(a, FrameGeneration::synthetic(1, 2)));
    }

    #[test]
    fn agreeing_or_single_trackers_need_no_order() {
        let undefined = vk::ImageLayout::UNDEFINED;
        assert!(matches!(entry(undefined, None, None, None).unwrap(), Entry::First));
        assert!(matches!(entry(COLOR, None, None, None).unwrap(), Entry::Adopt(a) if a.layout == COLOR));
        assert!(matches!(entry(undefined, None, None, state(READ)).unwrap(), Entry::Tracked));
        assert!(matches!(entry(COLOR, None, None, state(COLOR)).unwrap(), Entry::Tracked));
        // Per-subresource tracker state without a whole-image access is refused.
        assert!(reconcile("depth", 1, access(COLOR), None, None, None, true).is_err());
    }

    #[test]
    fn disagreement_is_resolved_only_by_a_known_writer_order() {
        let job = FrameGeneration::synthetic(1, 1);
        // Regular composite sampled the colour after job 30 handed it over in the same recording:
        // the tracker still holds the hand-off, the regular record is newer.
        assert!(matches!(
            entry(READ, Some((job, COLOR)), Some((job, READ)), state(COLOR)).unwrap(),
            Entry::Adopt(a) if a.layout == READ
        ));
        // No hand-off yet: the two trackers' order is unknown.
        assert!(entry(READ, None, Some((job, READ)), state(COLOR)).is_err());
        // Both moved on since the hand-off: unknown.
        assert!(entry(READ, Some((job, vk::ImageLayout::GENERAL)), Some((job, READ)), state(COLOR)).is_err());
        // The hand-off is the newest record (previous_access returned it) and another tracker user
        // moved the image on afterwards: the tracker wins.
        assert!(matches!(entry(COLOR, Some((job, COLOR)), None, state(READ)).unwrap(), Entry::Tracked));
    }
}
