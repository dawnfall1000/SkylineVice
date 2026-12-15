//! UI-side view of the worker startup context and mounted effects.
//!
//! The arena owns the worker TLS and the archive composition; the UI only sees
//! these borrowed projections. The arena composition registers the provider
//! functions once (`register`); no archive lock is held while UI code runs.

use super::RegularUiState;
use crate::renderer_context::{Extent, RendererContextSlot, Viewport, WorkerContextKey};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_frame_commands::FrameCommands;
use crate::startup_regular_pass::RecordedRegularPass;
use crate::startup_regular_pass::startup_regular_blit::{
    BlitRecorder, RecordedRegularBlit, RegularBlitDraw, RegularBlitSelection, RegularBlitShaders,
};
use anyhow::Result;
use ash::vk;
use std::sync::{Arc, OnceLock};
use sv_frame::worker_defaults::{CameraStep, StartupWorkerDefaults};

/// Only the camera fact the UI consults.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UiCamera {
    pub(crate) step: CameraStep,
}

/// Lends the primary output's regular target to the prepass blit. The arena
/// implementation takes the output mutex for the duration of the recording.
pub(crate) trait RegularOutputLender {
    /// # Safety
    /// Same contract as `RegularTargetView::record_regular_blit`.
    unsafe fn record_regular_blit(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        memory: &vk::PhysicalDeviceMemoryProperties,
        shaders: Option<RegularBlitShaders<'_>>,
        draw: &RegularBlitDraw<'_>,
    ) -> Result<Option<RecordedRegularBlit>>;

    /// # Safety
    /// Same contract as `RegularTargetView::record_regular_blit_with` (r56 sv-binder mode 15).
    unsafe fn record_regular_blit_with(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        memory: &vk::PhysicalDeviceMemoryProperties,
        shaders: Option<RegularBlitShaders<'_>>,
        draw: &RegularBlitDraw<'_>,
        recorder: Option<&mut BlitRecorder<'_>>,
    ) -> Result<Option<RecordedRegularBlit>>;
}

/// The active regular frame, borrowed read-only.
pub(crate) struct UiFrame<'a> {
    pub(crate) owner: WorkerContextKey,
    pub(crate) mode: Option<u32>,
    /// r372: recording begun early by a native render job, not yet adopted (AD5d job-30 scope).
    pub(crate) early_job_recording: Option<crate::startup_frame_commands::FrameGeneration>,
    pub(crate) next_frame: Option<(u32, u32)>,
    pub(crate) output_slot: u32,
    pub(crate) pending_scissor: vk::Rect2D,
    pub(crate) regular_snapshot: Option<Viewport>,
    pub(crate) commands: &'a FrameCommands,
    pub(crate) regular_ui: &'a Option<RegularUiState>,
    /// The selected UI attachments: the regular pass, or (AD5d) the job-30 scope's pair while
    /// a `UiScopeKind::Job30` scope is open.
    pub(crate) regular_pass: &'a Option<RecordedRegularPass>,
    pub(crate) camera: Option<UiCamera>,
}

/// The active regular frame, borrowed for update.
pub(crate) struct UiFrameMut<'a> {
    pub(crate) owner: WorkerContextKey,
    pub(crate) mode: Option<u32>,
    /// r372: recording begun early by a native render job, not yet adopted (AD5d job-30 scope).
    pub(crate) early_job_recording: Option<crate::startup_frame_commands::FrameGeneration>,
    pub(crate) next_frame: Option<(u32, u32)>,
    pub(crate) output_slot: u32,
    pub(crate) pending_scissor: vk::Rect2D,
    pub(crate) regular_snapshot: Option<Viewport>,
    pub(crate) commands: &'a mut FrameCommands,
    pub(crate) regular_ui: &'a mut Option<RegularUiState>,
    /// As in [`UiFrame::regular_pass`].
    pub(crate) regular_pass: &'a mut Option<RecordedRegularPass>,
    pub(crate) regular_inherited_defaults: &'a mut Option<StartupWorkerDefaults>,
    /// The primary output, when the frame has one.
    pub(crate) primary: Option<&'a dyn RegularOutputLender>,
    pub(crate) camera: Option<UiCamera>,
}

pub(crate) struct UiContext<'a> {
    pub(crate) binding: Option<(WorkerContextKey, Extent)>,
    pub(crate) slot: &'a RendererContextSlot,
    pub(crate) depth_only_defaults: Option<&'a [DepthOnlyState; 8]>,
    pub(crate) first_frame: Option<UiFrame<'a>>,
}

pub(crate) struct UiContextMut<'a> {
    pub(crate) binding: Option<(WorkerContextKey, Extent)>,
    pub(crate) slot: &'a RendererContextSlot,
    pub(crate) depth_only_defaults: Option<&'a [DepthOnlyState; 8]>,
    pub(crate) first_frame: Option<UiFrameMut<'a>>,
}

/// Owned snapshot of the mounted effects the UI consults.
pub(crate) struct UiEffects {
    pub(crate) renderer: WorkerContextKey,
    pub(crate) readiness: Arc<EffectReadiness>,
}

pub(crate) struct UiImPresent {
    pub(crate) techniques: [Option<usize>; 16],
    pub(crate) semantics: [Option<SemanticId>; 2],
}

pub(crate) struct UiIm {
    pub(crate) semantic: SemanticId,
    pub(crate) post_present: Option<UiImPresent>,
}

pub(crate) struct UiEffectView {
    /// Renderer key of the bound worker context.
    pub(crate) owner: WorkerContextKey,
    pub(crate) effects: Option<UiEffects>,
    pub(crate) im: Option<UiIm>,
    /// Sampled view of the first default texture.
    pub(crate) white: Option<vk::ImageView>,
    /// `resolve_regular_blit` over the mounted effects, only when requested.
    pub(crate) blit: Option<Result<RegularBlitSelection>>,
}

pub(crate) type WithContext = fn(&mut dyn FnMut(&UiContext<'_>));
pub(crate) type WithContextMut = fn(&mut dyn FnMut(&mut UiContextMut<'_>));
/// Checks the bound renderer and the FXDB owner thread, then snapshots.
pub(crate) type EffectViewProvider = fn(want_blit: bool) -> Result<UiEffectView>;
/// r66 ordered UI ranges (018E5027 B8 / 018E58EA B9): validates the worker's
/// context-free frame identity and, when closing B8, records the range barrier.
pub(crate) type OrderedRangeBarrier =
    fn(image: usize, tls: usize, key: crate::startup_frame_commands::FrameGeneration, close_b8: bool) -> Result<()>;

#[derive(Clone, Copy)]
pub(crate) struct UiHost {
    pub(crate) with_context: WithContext,
    pub(crate) with_context_mut: WithContextMut,
    pub(crate) effect_view: EffectViewProvider,
    pub(crate) ordered_range_barrier: OrderedRangeBarrier,
}

static HOST: OnceLock<UiHost> = OnceLock::new();

/// Idempotent; the first registration wins.
pub(crate) fn register(host: UiHost) {
    let _ = HOST.set(host);
}

fn host() -> UiHost {
    *HOST.get().expect("UI host was not registered by the arena composition")
}

/// Same call shape as the arena's `WORKER_CONTEXT` cell for the UI recorders.
pub(crate) struct UiWorkerContext;

pub(crate) static WORKER_CONTEXT: UiWorkerContext = UiWorkerContext;

impl UiWorkerContext {
    pub(crate) fn with_borrow<R>(&self, work: impl FnOnce(&UiContext<'_>) -> R) -> R {
        let mut work = Some(work);
        let mut out = None;
        (host().with_context)(&mut |context| {
            out = Some((work.take().expect("UI context callback ran once"))(context));
        });
        out.expect("UI host did not run the context callback")
    }

    pub(crate) fn with_borrow_mut<R>(&self, work: impl FnOnce(&mut UiContextMut<'_>) -> R) -> R {
        let mut work = Some(work);
        let mut out = None;
        (host().with_context_mut)(&mut |context| {
            out = Some((work.take().expect("UI context callback ran once"))(context));
        });
        out.expect("UI host did not run the context callback")
    }
}

pub(crate) fn effect_view(want_blit: bool) -> Result<UiEffectView> {
    (host().effect_view)(want_blit)
}

pub(crate) fn ordered_range_barrier(
    image: usize,
    tls: usize,
    key: crate::startup_frame_commands::FrameGeneration,
    close_b8: bool,
) -> Result<()> {
    (host().ordered_range_barrier)(image, tls, key, close_b8)
}

pub(crate) fn with_effect_view<T>(
    want_blit: bool,
    work: impl FnOnce(UiEffectView) -> Result<T>,
) -> Result<T> {
    work(effect_view(want_blit)?)
}
