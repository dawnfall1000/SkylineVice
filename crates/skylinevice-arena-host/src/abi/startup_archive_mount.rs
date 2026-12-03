//! Mounted startup archive owner: the archive bank, streaming memory and the mounted-effect stream state.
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
use crate::startup_output::{
    default_readers, startup_alpha_resolve, startup_full_effects, startup_full_im_views,
    startup_txd_im_recipes, startup_type1_im, startup_bink_script_effect::BinkScriptEffect,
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

pub(crate) static STREAMING_MEMORY: Mutex<StartupStreamingMemory<Infallible>> =
    Mutex::new(StartupStreamingMemory::new());

pub(crate) static ARCHIVE_STARTUP: Mutex<Option<ArchiveStartup>> = Mutex::new(None);

pub(crate) struct ArchiveStartup {
    pub(crate) device: NonZeroUsize,
    pub(crate) worker: std::thread::ThreadId,
    pub(crate) bank: StartupAprBank,
    // The pinned cold publication lends no CPU view or raw slab address.
    // Mounted reads and catalogs allocate their own destinations.
    pub(crate) backing: Option<Reservation>,
    pub(crate) mounted: Option<MountedEffectStream>,
    pub(crate) native_fxdb_archive: Option<(EngineStreaming, MountedArchive)>,
    pub(crate) catalog: Option<(Arc<EffectCatalog>, bool)>,
    pub(crate) effects: Option<StartupEffects>,
    pub(crate) full_effects: Option<Arc<crate::startup_output::startup_full_effect_mount::FullEffectCatalog>>,
    pub(crate) alpha_resolve: Option<Arc<startup_alpha_resolve::AlphaResolveOwner>>,
    pub(crate) anim_img_filter: Option<AnimImgFilterBindings>,
    pub(crate) bink_effect: Option<BinkEffect>,
    pub(crate) bink_views: Option<BinkPassViews>,
    pub(crate) bink_script: Option<BinkScriptEffect>,
    pub(crate) footage: Option<crate::startup_footage::FootageOwner>,
    pub(crate) im: Option<StartupIm>,
    pub(crate) auxiliary: Option<AuxiliaryStartup>,
    pub(crate) default_textures: Vec<Arc<DefaultTexture>>,
    pub(crate) default_tail: Option<StartupDefaultTail>,
    pub(crate) post_default_roots: Option<Arc<PostDefaultRoots>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DefaultViewId {
    pub(crate) renderer: WorkerContextKey,
    pub(crate) slot: usize,
}

pub(crate) struct StartupDefaultTail {
    pub(crate) reader_state: default_readers::DefaultReaderState,
    pub(crate) prepared: DefaultTail<DefaultViewId>,
    pub(crate) vertex_slots: [(u32, usize); 5],
    pub(crate) color_slot: usize,
    pub(crate) early_im_published: bool,
}

pub(crate) struct StartupEffects {
    pub(crate) renderer: WorkerContextKey,
    pub(crate) semantics: EffectSemantics,
    pub(crate) readiness: Arc<EffectReadiness>,
}

pub(crate) struct AuxiliaryStartup {
    pub(crate) semantics: [SemanticId; 4],
    pub(crate) sample_mode: Option<u8>,
    pub(crate) color: Option<TitleAttachmentDesc>,
    pub(crate) targets: Option<AuxiliaryTargets>,
}

pub(crate) struct StartupIm {
    pub(crate) ordinal: usize,
    pub(crate) semantic: SemanticId,
    pub(crate) techniques: [(usize, usize); 2],
    pub(crate) resources: Arc<ImStartupResources>,
    pub(crate) recipes: Vec<&'static [u32]>,
    pub(crate) recipe_slots: [usize; 10],
    pub(crate) post_present: Option<ImPostPresentBindings>,
    pub(crate) full_views: Option<startup_full_im_views::FullImViews>,
    pub(crate) txd_recipes: Option<startup_txd_im_recipes::TxdImRecipes>,
    pub(crate) type1_recipes: Option<Arc<startup_type1_im::Type1Im>>,
}

// ELF 03946310 scans the effect's ordered technique name hashes, then
// publishes byte selectors at 0BF1B110..12E. Keep that identity in Rust.
pub(crate) const IM_POST_PRESENT_TECHNIQUES: [u32; 31] = [
    0xfbbeda07, 0x99c468a3, 0x81a2022e, 0xbe4a2038, 0xaace9d6e, 0x5720674b, 0x42bd5cfb,
    0x14559749, 0xe73f249b, 0x56ce23e7, 0x183abf78, 0xb0a4cb75, 0x94702196, 0x830e4c5e,
    0x4e9de684, 0x93f6a464, 0x839d56b2, 0xa9cc7147, 0x5388e1b6, 0xd453525e, 0x288fdf75,
    0x64d954d5, 0x45cda7bc, 0xd763bac4, 0xcb6f45ef, 0x6248a26d, 0x9bafb8d6, 0x46823a0e,
    0x773a4ce7, 0x2dd3509e, 0x14152601,
];

// Lookup order at 03946366..03946404. The first two results land in
// 0BF1B132 and 0BF1B130 respectively, then the remaining stores ascend.
pub(crate) const IM_POST_PRESENT_SEMANTICS: [(u8, u32); 9] = [
    (0, 0x2124_69a4),
    (3, 0x7e6f_e9b6),
    (0, 0x3595_a682),
    (0, 0xd3d4_689c),
    (0, 0xa564_2ca8),
    (0, 0x0af0_e111),
    (1, 0x64ba_47de),
    (0, 0xe58b_21e9),
    (0, 0x22fa_a236),
];

pub(crate) struct ImPostPresentBindings {
    pub(crate) techniques: [Option<usize>; IM_POST_PRESENT_TECHNIQUES.len()],
    pub(crate) semantics: [Option<SemanticId>; IM_POST_PRESENT_SEMANTICS.len()],
}

pub(crate) struct AnimImgFilterBindings {
    pub(crate) output_generation: u64,
    pub(crate) effect_ordinal: usize,
    pub(crate) technique: Option<u8>,
    pub(crate) semantics: [Option<SemanticId>; 7],
}

pub(crate) struct MountedEffectStream {
    pub(crate) stream: usize,
    pub(crate) device: usize,
    pub(crate) handle: usize,
    pub(crate) expected_path: String,
    pub(crate) opened_path: String,
    pub(crate) logical_len: usize,
}

pub(crate) static MOUNTED_EFFECT_READ: AtomicBool = AtomicBool::new(false);

pub(crate) const STARTUP_ARCHIVE_BYTES: u64 = 0x1900_0000;
