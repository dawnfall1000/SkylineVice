//! App-thread output request rendezvous and the regular worker context pool/key.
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

#[derive(Clone, Copy)]
pub(crate) struct OutputConfig {
    pub(crate) worker: std::thread::ThreadId,
    pub(crate) refresh_hz: u32,
    pub(crate) title_target_count: u32,
    pub(crate) attachment: TitleAttachmentDesc,
    pub(crate) secondary_enabled: bool,
    pub(crate) title_mode: [u32; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AppOutputFacts {
    pub(crate) mode: WindowMode,
    pub(crate) extent: vk::Extent2D,
    pub(crate) format: vk::Format,
    pub(crate) color_space: vk::ColorSpaceKHR,
    pub(crate) title_mode: [u32; 2],
    pub(crate) title_target_count: u32,
    pub(crate) generation: u64,
}

pub(crate) type SharedOutput = Arc<Mutex<RendererOutput>>;

pub(crate) enum AppOutputRequest {
    Idle,
    Pending(std::thread::ThreadId),
    Complete(Result<(AppOutputFacts, SharedOutput)>),
    Cancelled,
}

pub(crate) static APP_OUTPUT_REQUEST: Mutex<AppOutputRequest> = Mutex::new(AppOutputRequest::Idle);

pub(crate) static APP_OUTPUT_READY: Condvar = Condvar::new();

#[derive(Clone, Copy)]
pub(crate) enum Request {
    Idle,
    Pending(OutputConfig),
    Working,
    Complete(Option<std::thread::ThreadId>),
    Cancelled,
}

pub(crate) static OUTPUT_REQUEST: Mutex<Request> = Mutex::new(Request::Idle);

pub(crate) static OUTPUT_READY: Condvar = Condvar::new();

pub(crate) static REGULAR_CONTEXT_POOL: Mutex<Option<ModeZeroWorkerPool>> = Mutex::new(None);

thread_local! {
    pub(crate) static REGULAR_CONTEXT_KEY: RefCell<Option<ModeZeroWorkerKey>> = const { RefCell::new(None) };
}
