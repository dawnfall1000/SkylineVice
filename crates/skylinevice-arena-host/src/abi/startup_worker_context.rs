//! Per-thread worker startup context: the TLS cell and the plain-data state the title worker accumulates across hooks.
use crate::frame_primary::{PrimarySubmission, RecordedPrimary};
use crate::renderer_context::{Extent, RendererContextSlot, Viewport, WorkerContextKey};
use crate::startup_default_clear::DefaultClearRecipes;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_fixed_state_presets::{
    DepthOnlyState, SamplerPreset,
    StartupClearConfigurations, StartupFixedDefaults, StartupSamplerAndBlend,
};
pub(crate) use sv_frame::worker_defaults::{CameraStep, StartupWorkerBlend, StartupWorkerDefaults};
use crate::startup_font_atlas::{FontAtlas, PendingFontAtlas};
use crate::startup_frame_commands::FrameCommands;
use crate::startup_frame_end_timing::NoPairTimerState;
use crate::startup_output::{
    startup_regular_camera, startup_regular_context_constants, startup_regular_ui,
};
use crate::startup_output_state::{AppOutputFacts, SharedOutput};
use crate::startup_post_default_roots::{PostDefaultRoot, PostDefaultRoots};
use crate::startup_regular_pass::RecordedRegularPass;
use crate::vk_buffers::OwnedBuffer;
use ash::vk::{self};
use std::cell::RefCell;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use sv_frame::worker_recording::{NextFrame, NextFrameRefusal};

#[derive(Debug)]
pub(crate) struct PostDefaultContext {
    pub(crate) reflected_vec4_count: u32,
    pub(crate) bindings_dirty: bool,
}

#[derive(Default)]
pub(crate) struct WorkerStartupContext {
    pub(crate) slot: RendererContextSlot,
    pub(crate) binding: Option<(WorkerContextKey, Extent)>,
    pub(crate) primary_format: Option<u8>,
    pub(crate) ranges_reserved: bool,
    pub(crate) clear_recipes: Option<DefaultClearRecipes>,
    pub(crate) depth_only_defaults: Option<[DepthOnlyState; 8]>,
    pub(crate) fixed_defaults: Option<StartupFixedDefaults>,
    pub(crate) sampler_and_blend: Option<StartupSamplerAndBlend>,
    pub(crate) post_default: Option<PostDefaultContext>,
    pub(crate) app_output: Option<AppOutputFacts>,
    pub(crate) primary_output: Option<SharedOutput>,
    /// Early im publishes before the app output exists; its composition prebuild waits here
    /// until the primary output is created, and runs before the first frame can record.
    pub(crate) pending_composition: Option<(
        Arc<crate::startup_effect_readiness::EffectReadiness>,
        crate::startup_default_tail::EarlyImUse,
    )>,
    pub(crate) clear_configurations: Option<StartupClearConfigurations>,
    pub(crate) camera_preparation: Option<StartupCamera>,
    pub(crate) text: Option<StartupText>,
    pub(crate) timer: Option<StartupFrameTimer>,
    pub(crate) first_frame: Option<StartupFirstFrame>,
}

#[derive(Debug)]
pub(crate) struct StartupFrameTimer {
    /// Assigned by the native recording owner when timing slots exist.
    pub(crate) pair: Option<[u32; 2]>,
    pub(crate) no_pair: NoPairTimerState,
    pub(crate) gpu_intervals: [f32; 2],
}

pub(crate) struct StartupFirstFrame {
    pub(crate) deferred_identity: Option<(usize, crate::startup_reader_chokes::startup_reader_deferred::FrameIdentity)>,
    pub(crate) commands: FrameCommands,
    // Rust drops fields in declaration order. Drain command fences before the RT registries.
    pub(crate) rt_scene: std::collections::BTreeMap<usize, crate::native_rt_scene::NativeRtScene>,
    /// Ordered scene indices published together after every emitting primary was recorded.
    pub(crate) rt_build_indices: Option<(sv_frame::FrameGeneration, Vec<usize>)>,
    pub(crate) lighting: crate::native_lighting::LiveLighting,
    /// Unconsumed job 78 inputs, leased only for the open frame.
    pub(crate) rt_inputs: Option<(sv_frame::FrameGeneration, crate::native_mainview::rt_frame::Staged)>,
    pub(crate) owner: WorkerContextKey,
    pub(crate) timing_owner: NonZeroUsize,
    pub(crate) output_slot: u32,
    pub(crate) output_count: u32,
    pub(crate) timing_indices: [i32; 3],
    pub(crate) pending_scissor: vk::Rect2D,
    pub(crate) constants: Option<StartupFrameConstants>,
    pub(crate) roots: Option<StartupFrameRoots>,
    pub(crate) primary: Option<(SharedOutput, RecordedPrimary)>,
    pub(crate) regular_pass: Option<RecordedRegularPass>,
    /// AD5d: the attachment pair of the open job-30 ordered-UI scope (scene attachments 7 and
    /// 3/5, reader-tracker transitions, no primary, no clear). `Some` only while a
    /// `UiScopeKind::Job30` scope is open (`startup_job30_ui_scope`); never the regular pass.
    pub(crate) job30_ui_pass: Option<RecordedRegularPass>,
    /// U2: the world frame begun by job 62 (`06F684EA`) and its terminal output write.
    pub(crate) world_frame: Option<sv_frame::startup_regular_finish::WorldFrame>,
    pub(crate) regular_snapshot: Option<Viewport>,
    pub(crate) regular_ui: Option<startup_regular_ui::RegularUiState>,
    pub(crate) regular_inherited_defaults: Option<StartupWorkerDefaults>,
    pub(crate) regular_output_backing: Option<Arc<dyn Send + Sync>>,
    pub(crate) frame_capture: Option<crate::startup_frame_capture::TitleFrameCapture>,
    pub(crate) primary_prepare_pending: bool,
    pub(crate) camera: Option<StartupCameraBindings>,
    pub(crate) worker_defaults: Option<StartupWorkerDefaults>,
    pub(crate) mode: Option<u32>,
    // Keep the output and per-frame backing alive through queue completion.
    pub(crate) submission: Option<(SharedOutput, PrimarySubmission)>,
    pub(crate) next_frame: Option<NextFrame>,
    /// r372: recording begun early by the first native render job of the frame (the jobs
    /// drain before the scheduler callback's frame begin); the regular begin adopts it.
    pub(crate) early_job_recording: Option<sv_frame::FrameGeneration>,
    pub(crate) post_handoff_trace_start: Option<u32>,
    pub(crate) sample_zero_pixels: u8,
}

#[derive(Debug)]
pub(crate) struct StartupFrameConstants {
    pub(crate) dirty_lanes: u64,
    pub(crate) bindings: Vec<(SemanticId, std::ops::Range<usize>)>,
    pub(crate) regular_context: Option<startup_regular_context_constants::RegularContextConstants>,
}

#[derive(Clone)]
pub(crate) struct StartupFrameRoots {
    pub(crate) owner: PostDefaultRoots,
    pub(crate) semantics: [(PostDefaultRoot, SemanticId); 3],
    pub(crate) generation: sv_frame::FrameGeneration,
}

impl StartupFrameRoots {
    pub(crate) fn read_slot(
        &self,
        slot: u16,
        generation: sv_frame::FrameGeneration,
    ) -> anyhow::Result<Option<crate::startup_reader_draws::BufferSlice>> {
        anyhow::ensure!(self.generation == generation, "rotating root read crossed frame generations");
        let Some((root, _)) = self.semantics.iter().find(|(_, id)| id.value() >> 2 == slot) else {
            return Ok(None);
        };
        Ok(Some(self.owner.binding(*root)?))
    }
}

pub(crate) struct StartupCamera {
    pub(crate) viewport: Viewport,
    pub(crate) active: Option<NonZeroUsize>,
    pub(crate) prepared: [Option<NonZeroUsize>; 6],
    pub(crate) constants: Option<OwnedBuffer>,
}

#[derive(Debug)]
pub(crate) struct StartupCameraBindings {
    pub(crate) step: CameraStep,
    pub(crate) transforms: (SemanticId, [u8; 0x80]),
    pub(crate) projection: (SemanticId, [u8; 0x1e0]),
    pub(crate) default: (SemanticId, vk::DescriptorBufferInfo),
    pub(crate) dirty_lanes: u64,
    pub(crate) regular_projection: Option<startup_regular_camera::RegularProjectionParameters>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TextTechnique {
    pub(crate) vertex: (usize, usize),
    pub(crate) fragment: (usize, usize),
}

pub(crate) struct StartupText {
    pub(crate) techniques: [TextTechnique; 2],
    pub(crate) samplers: [SamplerPreset; 2],
    pub(crate) atlas: AtlasState,
    pub(crate) font: FontState,
}

#[derive(Clone, Copy)]
pub(crate) enum FontState {
    Empty,
    Parsing { cpu: usize, wrapper: usize },
    Parsed { cpu: usize, wrapper: usize },
    Published { cpu: usize },
}

pub(crate) enum AtlasState {
    Empty,
    Uploading(Box<PendingFontAtlas>),
    Ready(Box<FontAtlas>),
}

thread_local! {
    pub(crate) static WORKER_CONTEXT: RefCell<WorkerStartupContext> = RefCell::new(WorkerStartupContext::default());
}

impl StartupFirstFrame {
    pub(crate) fn next_frame_cursor(&self) -> Option<(u32, u32)> {
        self.next_frame.map(NextFrame::cursor)
    }

    pub(crate) fn recording_snapshot(&self, bound_owner: WorkerContextKey,
        key: sv_frame::FrameGeneration) -> sv_frame::worker_recording::WorkerRecording {
        sv_frame::worker_recording::WorkerRecording {
            bound_owner, frame_owner: self.owner, key, output_slot: self.output_slot,
            next_frame: self.next_frame_cursor(), mode: self.mode,
            has_constants: self.constants.is_some(), has_roots: self.roots.is_some(),
            has_primary: self.primary.is_some(), has_regular_pass: self.regular_pass.is_some(),
        }
    }
}

/// Completes the regular-frame side of the transient render handoff: checks the
/// stock output ring traversal against the native frame owner and adopts the
/// stock cursor. Moved here from post, which must not name `WORKER_CONTEXT`.
///
/// # Safety
/// `image` is the base of the pinned PE image.
pub(crate) unsafe fn complete_regular_transient_handoff(image: *const u8) -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing regular renderer owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context
            .first_frame
            .as_mut()
            .context("missing regular frame owner")?;
        let timing = unsafe { image.add(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000).cast::<usize>().read_unaligned() };
        ensure!(
            timing == frame.timing_owner.get(),
            "transient handoff timing owner changed"
        );
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let count = word(sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000);
        let stock_epoch = word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000);
        let stock_slot = word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000);
        ensure!(count == frame.output_count && stock_slot < count,
            "transient handoff output ring changed: count {count}, slot {stock_slot}");
        let count = NonZeroU32::new(count).context("empty title output ring")?;
        let next = frame.next_frame.context("missing next regular frame")?;
        let (output, receipt) = frame.submission.as_ref().context("missing transient predecessor receipt")?;
        ensure!(context.primary_output.as_ref().is_some_and(|known| Arc::ptr_eq(known, output)),
            "transient handoff output owner changed");
        ensure!(matches!(receipt.present(), Ok(crate::startup_frame_output::PresentResult::Presented)),
            "transient handoff predecessor present requires recovery: {:?}", receipt.present());
        let submitted = receipt.submitted();
        if frame.primary.is_some() {
            return Err(NextFrameRefusal::NativeWork.into());
        }
        frame.commands.require_idle_recording().context(NextFrameRefusal::NativeWork)?;
        // 0113D5B5 retires a -1 sentinel per output slot, without recording
        // or flipping. The stock ring is not a native completion receipt.
        let empty_stock_ring = unsafe {
            crate::startup_output::startup_regular_finish::frame_end_deferred::stamp_ring_is_native(image)
        };
        let drained = next.after_empty_drain(submitted, (stock_epoch, stock_slot), count, empty_stock_ring)?;
        frame.flush_scheduler_handoff(owner)?;
        frame.next_frame = Some(drained);
        frame.post_handoff_trace_start = Some(stock_epoch);
        eprintln!("SkylineVice regular transient handoff adopted epoch {stock_epoch}/{stock_slot} after {} empty drain entries; native predecessor {:?} completed", count, submitted.key());
        Ok(())
    })
}
