//! Published scene target registry: one lock per published scene resource and the regular targets.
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

pub(crate) static SCENE_COLOR: Mutex<Option<Box<PublishedSceneColor>>> = Mutex::new(None);

pub(crate) static SCENE_TARGETS: Mutex<[Option<Box<PublishedSceneTarget>>; 27]> =
    Mutex::new([const { None }; 27]);

pub(crate) static SCENE_MIPS: Mutex<[Option<Box<SceneMipChain>>; 5]> = Mutex::new([const { None }; 5]);

pub(crate) static SCENE_RW_MIPS: Mutex<(Option<Box<SceneMipChain>>, [usize; 3])> =
    Mutex::new((None, [0; 3]));

pub(crate) static SCENE_ATTACHMENTS: Mutex<[Option<PublishedSceneAttachment>; 17]> =
    Mutex::new([const { None }; 17]);

pub(crate) static SCENE_DEPTH_ALIASES: Mutex<[usize; 4]> = Mutex::new([0; 4]);

pub(crate) const SCENE_DIMENSION_BYTES: usize = 6 * 0x20;

pub(crate) static SCENE_DIMENSIONS: Mutex<Option<PublishedSceneDimensions>> = Mutex::new(None);

pub(crate) static SCENE_STORAGE: Mutex<Option<PublishedSceneStorage>> = Mutex::new(None);

pub(crate) static REGULAR_TARGETS: Mutex<[Option<RegularTarget>; 2]> = Mutex::new([None, None]);

pub(crate) struct PublishedSceneDimensions {
    pub(crate) generation: u64,
    pub(crate) bytes: [u8; SCENE_DIMENSION_BYTES],
    pub(crate) buffer: OwnedBuffer,
}

pub(crate) struct PublishedSceneStorage {
    pub(crate) generation: u64,
    pub(crate) count: u32,
    pub(crate) _buffer: OwnedBuffer,
    pub(crate) binding: vk::DescriptorBufferInfo,
    pub(crate) publication: [usize; 2],
}

pub(crate) struct PublishedSceneAttachment {
    pub(crate) generation: u64,
    pub(crate) fields: [u8; 14],
    pub(crate) target: SceneAttachment,
}

pub(crate) struct PublishedSceneTarget {
    pub(crate) output_generation: u64,
    pub(crate) inputs: ([u8; 14], u32, [u32; 4], u32),
    pub(crate) publication: [usize; 3],
    pub(crate) target: Arc<SceneTargetBatch>,
}

pub(crate) struct PublishedSceneColor {
    pub(crate) output_generation: u64,
    pub(crate) inputs: ([u8; 14], u32, [u32; 4]),
    pub(crate) targets: SceneColorTarget,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub(crate) struct SceneColorPublication {
    pub(crate) attachment: usize,
    pub(crate) companion: usize,
}

impl PublishedSceneColor {
    pub(crate) fn publication(&self) -> SceneColorPublication {
        SceneColorPublication {
            attachment: std::ptr::from_ref(self.targets.color().view).addr(),
            companion: std::ptr::from_ref(self.targets.companion().view).addr(),
        }
    }
}

pub(crate) fn scene_extent(fields: &[u8; 14]) -> vk::Extent2D {
    vk::Extent2D {
        width: u32::from(u16::from_le_bytes([fields[0], fields[1]])),
        height: u32::from(u16::from_le_bytes([fields[2], fields[3]])),
    }
}
