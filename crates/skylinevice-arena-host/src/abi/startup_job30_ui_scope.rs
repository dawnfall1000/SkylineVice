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
//!   scene attachments (`SCENE_ATTACHMENTS[7]` and `[3]`/`[5]`, the same shared `RegularTarget`s
//!   the regular mode-1 tail leases), transitions both into their attachment states with the
//!   reader image tracker (job convention, like job 65) and opens `RegularUiState::job30` with
//!   the pair held in `frame.job30_ui_pass` (served to the UI owners in place of the regular
//!   pass while open). AG: the reader image tracker is the one access record of these images
//!   (the regular pass reads and writes it at record time too), so there is nothing to reconcile.
//! * [`Job30OrderedUiScope::close`] (and its drop guard on early returns) retains the scope's GPU
//!   state to the recording's fence and restores what the scope replaced (`regular_ui`,
//!   `regular_snapshot`, `pending_scissor`, thread render state, admission marker). The UI
//!   owners recorded every attachment access in the tracker as they drew; close writes nothing.

use std::num::NonZeroUsize;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::FrameGeneration;
use sv_frame::renderer_context::ThreadRenderState;
use sv_frame::startup_regular_pass::{AttachmentAccess, RecordedRegularPass};
use sv_frame::startup_regular_targets::RegularTarget;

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
    key: FrameGeneration,
    saved: Option<Saved>,
    colour_loaded: bool,
}

/// How an attachment's tracked state enters the scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// The reader tracker holds the current whole-image state.
    Tracked,
    /// Never used: first use, contents undefined.
    First,
}

fn access_of(state: sv_frame::resource_access::AccessState) -> AttachmentAccess {
    AttachmentAccess { layout: state.layout, stage: state.stage, access: state.access }
}

/// AG: the reader image tracker is the one access record of the step-4 images. A tracked image
/// without one whole-image state (per-subresource runs) is refused by name: the attachment
/// transition covers the whole image.
fn tracked_entry(what: &str, identity: usize, whole: Option<sv_frame::resource_access::AccessState>, tracked: bool) -> Result<Entry> {
    match whole {
        Some(_) => Ok(Entry::Tracked),
        None => {
            ensure!(
                !tracked,
                "job-30 {what} {identity:#x}: the reader tracker holds per-subresource states (no whole-image access)"
            );
            Ok(Entry::First)
        }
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

/// Lease the ordered UI colour saved for the tail composite at 02DA797B.
/// The recorder still has to establish readable contents and transition the image.
pub(crate) fn sampled_scene_colour(record: NonZeroUsize) -> Result<RegularTarget> {
    let target = scene_target(COLOR_ATTACHMENT, record, "tail colour", vk::ImageUsageFlags::SAMPLED)?;
    let sample = target.sampled_color_binding().context("job-30 tail colour sample binding")?;
    ensure!(
        *sample.image != vk::Image::null() && *sample.view != vk::ImageView::null(),
        "job-30 tail colour {record:#x} lacks a native image or sampled view"
    );
    Ok(target)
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
            WORKER_CONTEXT.with_borrow_mut(|context| -> Result<(FrameGeneration, Saved, bool)> {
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
                // Check both attachments before recording any barrier (independent failures together).
                let mut plans = Vec::with_capacity(2);
                let mut refusals = Vec::new();
                for (what, target) in [("colour", &color_target), ("depth", &depth_target)] {
                    let vk_image = *target.binding().image;
                    let entry = reader::tracked_whole_access(image, vk_image).and_then(|whole| {
                        tracked_entry(what, target.title_identity(), whole, reader::image_tracked(image, vk_image)?)
                    });
                    match entry {
                        Ok(entry) => plans.push(entry),
                        Err(error) => refusals.push(format!("{error:#}")),
                    }
                }
                ensure!(refusals.is_empty(), "{}", refusals.join("; "));
                // A first-use transition discards. An ordered UI draw may
                // cover only part of the image, so it cannot certify a full read.
                let colour_loaded = plans.first() == Some(&Entry::Tracked);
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
                Ok((key, saved, colour_loaded))
            })
        });
        let (key, saved, colour_loaded) = key?;
        let mut scope = Self { key, saved: Some(saved), colour_loaded };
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
    pub(crate) fn close(mut self) -> Result<bool> {
        self.finish()?;
        Ok(self.colour_loaded)
    }

    fn finish(&mut self) -> Result<()> {
        let Some(saved) = self.saved.take() else { return Ok(()) };
        if let Some(state) = saved.render_state {
            startup_ui_context::job30_unbind(state);
        }
        if let Some(marker) = saved.admission {
            startup_frame_admission::restore(marker);
        }
        let key = self.key;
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
                        self.colour_loaded = false;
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
            // AG: every attachment access of the scope is already in the reader image tracker
            // (recorded by the UI owners at record time); nothing is handed over.
            if pass.is_none() {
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

    fn state(layout: vk::ImageLayout) -> Option<AccessState> {
        Some(AccessState { layout, stage: vk::PipelineStageFlags2::NONE, access: vk::AccessFlags2::NONE })
    }

    #[test]
    fn the_reader_tracker_alone_decides_the_entry() {
        // AG: no second record to reconcile: any whole-image state (here the first-init clear's
        // TRANSFER_DST that live2o refused against the regular record's SHADER_READ) is the entry.
        assert_eq!(tracked_entry("colour", 0x5c0, state(vk::ImageLayout::TRANSFER_DST_OPTIMAL), true).unwrap(), Entry::Tracked);
        assert_eq!(tracked_entry("colour", 0x5c0, state(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL), true).unwrap(), Entry::Tracked);
        assert_eq!(tracked_entry("colour", 0x5c0, None, false).unwrap(), Entry::First);
        // Per-subresource tracker state without a whole-image access is refused by name.
        assert!(tracked_entry("depth", 1, None, true).is_err());
    }
}
