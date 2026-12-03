//! Per-thread worker startup context: the TLS cell and the plain-data state the title worker accumulates across hooks.
#![allow(unused_imports)]
use crate::display::{WindowMode, window_mode};
use crate::engine_streaming::{Codec, CpuDestination, EngineStreaming, Layout, MountedArchive, ReadRequest, ReadStatus};
use crate::renderer_context::mode_zero::{ModeZeroWorkerKey, ModeZeroWorkerPool};
use crate::renderer_memory::startup_regular_pass::{
    RecordedRegularPass, RegularColorClear, RegularPassSelection, SelectedRegularTarget,
};
use crate::renderer_context::{Extent, RendererContextSlot, Viewport, WorkerContextKey};
use crate::frame_primary::{RecordedPrimary, PrimarySubmission};
use crate::renderer_output::{RendererOutput, create_output};
use crate::vk_device::{check_clear_configuration_formats, reserve_startup_ranges, with_startup_device};
use crate::renderer_resources::{create_startup_frame_commands, create_zero_camera_constants, upload_startup_atlas, upload_startup_default_texture};
use crate::startup_apr_bank::StartupAprBank;
use crate::startup_bink::{BinkEffect, BinkPassViews, VERTEX_RECIPE_DESTINATION, VERTEX_RECIPE_WORDS};
use crate::startup_default_clear::{ClearRecipe, DefaultClearRecipes};
use crate::startup_default_tail::{
    ColorBlend, ColorRecipe, DefaultTail, PublishedDefaultTextures, RecipeRegistration,
    TAIL_TEXTURE_SOURCES, TailTextureShape,
};
use crate::startup_default_textures::{
    DefaultTexture, SampledDefaultTextureInput, SampledDefaultTextureShape,
};
use crate::startup_effect_db::{EffectCatalog, MountedMember, decode_mode_zero, name_hash};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::{
    CLASS_LIMITS, EffectSemantics, SemanticId, prepare_effect_semantics,
};
use crate::startup_font_atlas::{FontAtlas, PendingFontAtlas};
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration, RecordingFrame};
use crate::startup_frame_end_timing::{NoPairTimerState, TickScale, calculate_worker_interval};
use crate::startup_frame_output::PresentResult;
use crate::startup_im_resources::{
    IM_POSITION_RECIPE, IM_PRECEDING_RECIPES, ImStartupResources, ImVertexRecipe,
};
use crate::startup_input::StartupInput;
use crate::startup_post_default_roots::{PostDefaultRoot, PostDefaultRoots};
use crate::startup_scene_mips::{SceneMipChain, SceneMipShape};
use crate::startup_targets::{
    AuxiliaryTargets, PrimaryOutputTarget, SceneAttachment, SceneColorTarget, SceneTargetBatch,
    StartupClear, TitleAttachmentDesc,
};
use crate::startup_targets::startup_regular_targets::{
    RegularTarget, RegularTargetPreparation, RegularTargetSite, prepare_regular_target,
};
use crate::streaming_memory::{
    Access, INIT_OK, INIT_PANICKED, NativeGpuBinding, PAGE_BYTES, RETAIL_CONTRIBUTION_BYTES,
    RangeRequest, Reservation, StartupStreamingMemory,
};
use crate::startup_fixed_state_presets::{
    BlendPreset, ColorMaskPreset, DepthOnlyState, RasterPreset, SamplerPreset, StartupClearConfigurations,
    StartupFixedDefaults, StartupSamplerAndBlend,
};
use crate::startup_output_state::{AppOutputFacts, SharedOutput};
use crate::startup_output::{
    startup_regular_camera, startup_regular_context_constants, startup_regular_decoration_mode, startup_regular_ui,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, Handle};
use skylinevice_native_streaming::{Limits, ReadOutcome};
use std::cell::RefCell;
use std::convert::Infallible;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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

pub(crate) struct StartupFrameRoots {
    // Keep the actual backing owner alive for the lifetime of these bindings.
    pub(crate) _owner: Arc<PostDefaultRoots>,
    pub(crate) bindings: [(PostDefaultRoot, SemanticId, Option<vk::DescriptorBufferInfo>); 3],
    pub(crate) serial: u32,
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
pub(crate) enum CameraStep {
    First,
    Temporary,
    Refreshed,
    Restored,
}

pub(crate) struct StartupWorkerDefaults {
    pub(crate) blend: StartupWorkerBlend,
    pub(crate) blend_constants: [f32; 4],
    pub(crate) sample_mask: u64,
    pub(crate) raster: RasterPreset,
    pub(crate) depth: DepthOnlyState,
    pub(crate) stencil_reference: u8,
    pub(crate) dirty: u64,
}

#[derive(Debug)]
pub(crate) enum StartupWorkerBlend {
    Blend(BlendPreset),
    ColorMask(ColorMaskPreset),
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
