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
    startup_regular_camera, startup_regular_context_constants, startup_regular_decoration_mode,
    startup_regular_ui,
};
use crate::startup_output_state::{AppOutputFacts, SharedOutput};
use crate::startup_post_default_roots::{PostDefaultRoot, PostDefaultRoots};
use crate::startup_regular_pass::RecordedRegularPass;
use crate::vk_buffers::OwnedBuffer;
use ash::vk::{self};
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::sync::Arc;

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
    pub(crate) regular_snapshot: Option<Viewport>,
    pub(crate) regular_ui: Option<startup_regular_ui::RegularUiState>,
    pub(crate) regular_inherited_defaults: Option<StartupWorkerDefaults>,
    pub(crate) regular_output_backing: Option<Arc<dyn Send + Sync>>,
    pub(crate) frame_capture: Option<crate::startup_frame_capture::TitleFrameCapture>,
    pub(crate) primary_prepare_pending: bool,
    pub(crate) camera: Option<StartupCameraBindings>,
    pub(crate) worker_defaults: Option<StartupWorkerDefaults>,
    pub(crate) mode: Option<u32>,
    pub(crate) decoration_mode: Option<startup_regular_decoration_mode::DecorationMode>,
    // Keep the output and per-frame backing alive through queue completion.
    pub(crate) submission: Option<(SharedOutput, PrimarySubmission)>,
    pub(crate) next_frame: Option<(u32, u32)>,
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
    pub(crate) owner: Arc<PostDefaultRoots>,
    pub(crate) semantics: [(PostDefaultRoot, SemanticId); 3],
    pub(crate) serial: u32,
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
        let binding = self.owner.binding(*root, self.serial)?
            .ok_or_else(|| anyhow::anyhow!("{root:?} rotating root has no writer receipt for lane {} (serial {})",
                self.serial & 1, self.serial))?;
        Ok(Some(binding.into_buffer_slice()))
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
    pub(crate) fn recording_snapshot(&self, bound_owner: WorkerContextKey,
        key: sv_frame::FrameGeneration) -> sv_frame::worker_recording::WorkerRecording {
        sv_frame::worker_recording::WorkerRecording {
            bound_owner, frame_owner: self.owner, key, output_slot: self.output_slot,
            next_frame: self.next_frame, mode: self.mode,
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
        let (next_epoch, next_slot) = frame.next_frame.context("missing next regular frame")?;
        // The stock handoff retires one empty receipt per output slot
        // at ELF 0x0113D5B5. Each advances the logical title cursor.
        ensure!(
            count != 0
                && count == frame.output_count
                && stock_slot < count
                && stock_slot == next_slot
                && stock_epoch == next_epoch.wrapping_add(count),
            "transient handoff did not complete the stock output ring traversal"
        );
        frame.flush_scheduler_handoff(owner)?;
        frame.next_frame = Some((stock_epoch, stock_slot));
        Ok(())
    })
}
