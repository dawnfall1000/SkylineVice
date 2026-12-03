//! Fixed pipeline-state presets (depth, stencil, raster, color mask, sampler, blend, clear) and the worker default tables built from them.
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DepthOnlyState {
    pub(crate) test: bool,
    pub(crate) write: bool,
    pub(crate) compare: vk::CompareOp,
}

impl DepthOnlyState {
    // This type represents presets with both stencil and depth bounds disabled.
    pub(crate) const fn new(test: bool, write: bool, compare: vk::CompareOp) -> Self {
        Self {
            test,
            write,
            compare,
        }
    }
}

// Original order at ELF 0x08543CA6 through 0x08543DBB. The read-only LESS
// preset is interned even though its legacy caller discards the returned ID.
pub(crate) const RETAIL_DEPTH_ONLY_DEFAULTS: [DepthOnlyState; 8] = [
    DepthOnlyState::new(true, true, vk::CompareOp::LESS),
    DepthOnlyState::new(true, true, vk::CompareOp::LESS_OR_EQUAL),
    DepthOnlyState::new(true, true, vk::CompareOp::GREATER_OR_EQUAL),
    DepthOnlyState::new(true, false, vk::CompareOp::GREATER_OR_EQUAL),
    DepthOnlyState::new(true, false, vk::CompareOp::LESS),
    DepthOnlyState::new(true, false, vk::CompareOp::LESS_OR_EQUAL),
    DepthOnlyState::new(false, false, vk::CompareOp::ALWAYS),
    DepthOnlyState::new(true, true, vk::CompareOp::ALWAYS),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StencilPreset {
    pub(crate) depth: DepthOnlyState,
    pub(crate) compare: vk::CompareOp,
    pub(crate) read_mask: u8,
    pub(crate) write_mask: u8,
    // Both faces fail and depth-fail with KEEP. A pass uses REPLACE with
    // the live context reference, which is not part of this preset.
    pub(crate) pass: vk::StencilOp,
}

pub(crate) const RETAIL_STENCIL_DEFAULTS: [StencilPreset; 4] = [
    stencil_preset(
        RETAIL_DEPTH_ONLY_DEFAULTS[0],
        vk::CompareOp::NOT_EQUAL,
        0xff,
    ),
    stencil_preset(
        RETAIL_DEPTH_ONLY_DEFAULTS[2],
        vk::CompareOp::NOT_EQUAL,
        0x00,
    ),
    stencil_preset(RETAIL_DEPTH_ONLY_DEFAULTS[7], vk::CompareOp::ALWAYS, 0xff),
    stencil_preset(RETAIL_DEPTH_ONLY_DEFAULTS[6], vk::CompareOp::ALWAYS, 0xff),
];

pub(crate) const fn stencil_preset(
    depth: DepthOnlyState,
    compare: vk::CompareOp,
    write_mask: u8,
) -> StencilPreset {
    StencilPreset {
        depth,
        compare,
        read_mask: 0xff,
        write_mask,
        pass: vk::StencilOp::REPLACE,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RasterPreset {
    pub(crate) polygons: vk::PolygonMode,
    pub(crate) cull: vk::CullModeFlags,
    pub(crate) depth_clamp: bool,
}

// Each preset uses counterclockwise front faces, zero depth bias, first
// provoking vertex and zero-to-one clip depth. Line width belongs to the pass.
pub(crate) const RETAIL_RASTER_DEFAULTS: [RasterPreset; 5] = [
    raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::BACK, false),
    raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::NONE, false),
    raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::NONE, true),
    raster_preset(vk::PolygonMode::LINE, vk::CullModeFlags::NONE, false),
    raster_preset(vk::PolygonMode::LINE, vk::CullModeFlags::BACK, false),
];

pub(crate) const fn raster_preset(
    polygons: vk::PolygonMode,
    cull: vk::CullModeFlags,
    depth_clamp: bool,
) -> RasterPreset {
    RasterPreset {
        polygons,
        cull,
        depth_clamp,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ChannelWrites {
    None,
    Alpha,
    Rgba,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ColorMaskPreset {
    // Title mask requests and the shared-slot write mask selected by the
    // interner are separate from the shader's export coverage.
    pub(crate) requested: [ChannelWrites; 8],
    pub(crate) shared_writes: ChannelWrites,
}

impl ColorMaskPreset {
    pub(crate) fn shared(requested: [ChannelWrites; 8]) -> Self {
        Self {
            shared_writes: requested[0],
            requested,
        }
    }
}

pub(crate) struct StartupFixedDefaults {
    pub(crate) stencil: [StencilPreset; 4],
    pub(crate) raster: [RasterPreset; 5],
    // Numbered by the logical active attachment mask, not a title cache ID.
    pub(crate) color: [ColorMaskPreset; 256],
    pub(crate) alpha_only: ColorMaskPreset,
}

impl StartupFixedDefaults {
    pub(crate) fn new() -> Self {
        Self {
            stencil: RETAIL_STENCIL_DEFAULTS,
            raster: RETAIL_RASTER_DEFAULTS,
            color: std::array::from_fn(|mask| {
                ColorMaskPreset::shared(std::array::from_fn(|slot| {
                    if mask & (1 << slot) != 0 {
                        ChannelWrites::Rgba
                    } else {
                        ChannelWrites::None
                    }
                }))
            }),
            alpha_only: ColorMaskPreset::shared([ChannelWrites::Alpha; 8]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SamplerPreset {
    pub(crate) filter: vk::Filter,
    pub(crate) mipmap: vk::SamplerMipmapMode,
    pub(crate) address: [vk::SamplerAddressMode; 3],
    pub(crate) compare: vk::CompareOp,
    pub(crate) max_lod: f32,
    // Included in engine identity. Hardware min/max LOD comes from the
    // separately verified encoded limit, rather than this authored value.
    pub(crate) authored_limit: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BlendEquation {
    pub(crate) src: vk::BlendFactor,
    pub(crate) dst: vk::BlendFactor,
    pub(crate) op: vk::BlendOp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BlendPreset {
    pub(crate) color: BlendEquation,
    pub(crate) alpha: BlendEquation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StartupColorState {
    pub(crate) independent_targets: bool,
    pub(crate) blends: [Option<BlendPreset>; 8],
    pub(crate) masks: [u8; 8],
}

impl From<ColorRecipe> for StartupColorState {
    fn from(recipe: ColorRecipe) -> Self {
        let equation = BlendEquation {
            src: vk::BlendFactor::ONE_MINUS_DST_ALPHA,
            dst: vk::BlendFactor::DST_ALPHA,
            op: vk::BlendOp::ADD,
        };
        Self {
            independent_targets: false,
            blends: recipe.target_blend.map(|blend| match blend {
                ColorBlend::Disabled => None,
                ColorBlend::DestinationAlphaAdd => Some(BlendPreset {
                    color: equation,
                    alpha: equation,
                }),
            }),
            masks: recipe.target_write_mask,
        }
    }
}

pub(crate) fn intern_startup_color(cache: &mut Vec<StartupColorState>, state: StartupColorState) -> usize {
    if let Some(slot) = cache.iter().position(|entry| *entry == state) {
        return slot;
    }
    let slot = cache.len();
    cache.push(state);
    slot
}

#[derive(Debug)]
pub(crate) struct StartupUnlitDraw {
    pub(crate) raster: RasterPreset,
    pub(crate) depth: DepthOnlyState,
    pub(crate) color: usize,
    pub(crate) technique: Option<usize>,
}

pub(crate) struct StartupSamplerAndBlend {
    pub(crate) sampler: SamplerPreset,
    // Original call order. Each preset applies its equations and RGBA writes
    // to all bound slots, subject to shader export coverage.
    pub(crate) blends: [BlendPreset; 12],
    pub(crate) default_colors: Vec<StartupColorState>,
    pub(crate) unlit_draw: Option<StartupUnlitDraw>,
    pub(crate) record_samplers: Vec<SamplerPreset>,
}

impl StartupSamplerAndBlend {
    pub(crate) fn new() -> Self {
        use vk::BlendFactor as F;
        use vk::BlendOp as O;
        let equation = |src, dst, op| BlendEquation { src, dst, op };
        let one = equation(F::ONE, F::ONE, O::ADD);
        let source_alpha = equation(F::SRC_ALPHA, F::ONE_MINUS_SRC_ALPHA, O::ADD);
        let premultiplied = equation(F::ONE, F::ONE_MINUS_SRC_ALPHA, O::ADD);
        let alpha_add = equation(F::SRC_ALPHA, F::ONE, O::ADD);
        let accumulate_alpha = equation(F::ONE_MINUS_DST_ALPHA, F::ONE, O::ADD);
        let paired = |equation| BlendPreset {
            color: equation,
            alpha: equation,
        };
        Self {
            default_colors: Vec::new(),
            unlit_draw: None,
            record_samplers: Vec::new(),
            sampler: SamplerPreset {
                filter: vk::Filter::LINEAR,
                mipmap: vk::SamplerMipmapMode::LINEAR,
                address: [vk::SamplerAddressMode::REPEAT; 3],
                compare: vk::CompareOp::NEVER,
                max_lod: 4095.0 / 256.0,
                authored_limit: 12.0,
            },
            blends: [
                paired(one),
                paired(source_alpha),
                paired(equation(F::ONE, F::ONE, O::SUBTRACT)),
                paired(equation(F::ONE, F::ONE, O::MIN)),
                paired(equation(F::ONE, F::ONE, O::MAX)),
                paired(premultiplied),
                paired(alpha_add),
                paired(equation(F::SRC_ALPHA, F::ONE, O::REVERSE_SUBTRACT)),
                BlendPreset {
                    color: equation(F::ONE, F::ZERO, O::ADD),
                    alpha: one,
                },
                BlendPreset {
                    color: source_alpha,
                    alpha: accumulate_alpha,
                },
                BlendPreset {
                    color: premultiplied,
                    alpha: accumulate_alpha,
                },
                BlendPreset {
                    color: alpha_add,
                    alpha: equation(F::ZERO, F::ONE, O::ADD),
                },
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ClearConfiguration {
    pub(crate) shader: ClearRecipe,
    pub(crate) writes: ColorMaskPreset,
    pub(crate) depth_state: DepthOnlyState,
    pub(crate) raster: RasterPreset,
    pub(crate) topology: vk::PrimitiveTopology,
    pub(crate) colors: [Option<vk::Format>; 8],
    pub(crate) depth: Option<vk::Format>,
}

pub(crate) fn clear_color_slots(color: vk::Format) -> [Option<vk::Format>; 8] {
    let mut colors = [None; 8];
    colors[0] = Some(color);
    colors
}

pub(crate) struct StartupClearConfigurations {
    // Appending never changes the logical identity of an existing preset.
    // The slot indexes are native and are scoped to this renderer owner.
    pub(crate) entries: Vec<ClearConfiguration>,
    pub(crate) order: [usize; 6],
}

impl StartupClearConfigurations {
    pub(crate) fn new(base: ClearConfiguration, colors: [vk::Format; 3], depth: vk::Format) -> Result<Self> {
        let mut entries = Vec::new();
        entries.try_reserve_exact(6)?;
        let mut order = [0; 6];
        for (index, (depth, color)) in [None, Some(depth)]
            .into_iter()
            .flat_map(|depth| colors.map(|color| (depth, color)))
            .enumerate()
        {
            let key = ClearConfiguration {
                depth,
                colors: clear_color_slots(color),
                ..base
            };
            order[index] = Self::intern(&mut entries, key)?;
        }
        Ok(Self { entries, order })
    }

    pub(crate) fn intern(entries: &mut Vec<ClearConfiguration>, key: ClearConfiguration) -> Result<usize> {
        if let Some(slot) = entries.iter().position(|existing| *existing == key) {
            return Ok(slot);
        }
        entries.try_reserve(1)?;
        let slot = entries.len();
        entries.push(key);
        Ok(slot)
    }
}
