//! Checked reads of title (guest) memory through the Win32 process-memory API.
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

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

pub(crate) fn read_title_memory(address: *const u8, output: &mut [u8]) -> Result<()> {
    let mut read = 0;
    let success = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address,
            output.as_mut_ptr(),
            output.len(),
            &mut read,
        )
    };
    ensure!(
        success != 0 && read == output.len(),
        "unreadable title span at {address:p}"
    );
    Ok(())
}

pub(crate) unsafe fn title_path(pointer: *const u8, capacity: usize) -> Result<String> {
    let end = (0..capacity)
        .find(|&index| unsafe { pointer.add(index).read() } == 0)
        .context("unterminated FXDB path")?;
    let bytes = unsafe { std::slice::from_raw_parts(pointer, end) };
    Ok(std::str::from_utf8(bytes)?.to_owned())
}

pub(crate) unsafe fn app_title_mode(image: *const u8) -> [u32; 2] {
    unsafe { image.add(0x0e7c_bae0).cast::<[u32; 2]>().read_unaligned() }
}

pub(crate) unsafe fn regular_frame_admitted(image: *const u8) -> bool {
    use std::sync::atomic::AtomicU32;

    // ELF 0x0AFAEDF0, as used by the stock acquire and false-release CAS.
    let admission = unsafe { AtomicU32::from_ptr(image.add(0x0afb_edf0).cast_mut().cast()) };
    admission.load(Ordering::Acquire) == 4
}

pub(crate) fn read_camera_float(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

pub(crate) type ReadTitleTick = unsafe extern "sysv64" fn(*mut u64);

pub(crate) type SampleTitleTick = unsafe extern "sysv64" fn() -> u64;

pub(crate) type TitleLockOperation = unsafe extern "sysv64" fn(*mut u8);
