//! Fixed pipeline-state presets (depth, stencil, raster, color mask, sampler, blend, clear) and the worker default tables built from them.
use crate::startup_default_clear::ClearRecipe;
use anyhow::Result;
use ash::vk::{self};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DepthOnlyState {
    pub test: bool,
    pub write: bool,
    pub compare: vk::CompareOp,
}

impl DepthOnlyState {
    // This type represents presets with both stencil and depth bounds disabled.
    pub const fn new(test: bool, write: bool, compare: vk::CompareOp) -> Self {
        Self {
            test,
            write,
            compare,
        }
    }
}

// Original order at ELF 0x08543CA6 through 0x08543DBB. The read-only LESS
// preset is interned even though its legacy caller discards the returned ID.
pub const RETAIL_DEPTH_ONLY_DEFAULTS: [DepthOnlyState; 8] = [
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
pub struct StencilPreset {
    pub depth: DepthOnlyState,
    pub compare: vk::CompareOp,
    pub read_mask: u8,
    pub write_mask: u8,
    // Both faces fail and depth-fail with KEEP. A pass uses REPLACE with
    // the live context reference, which is not part of this preset.
    pub pass: vk::StencilOp,
}

pub const RETAIL_STENCIL_DEFAULTS: [StencilPreset; 4] = [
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

pub const fn stencil_preset(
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
pub struct RasterPreset {
    pub polygons: vk::PolygonMode,
    pub cull: vk::CullModeFlags,
    pub depth_clamp: bool,
}

// Each preset uses counterclockwise front faces, zero depth bias, first
// provoking vertex and zero-to-one clip depth. Line width belongs to the pass.
pub const RETAIL_RASTER_DEFAULTS: [RasterPreset; 5] = [
    raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::BACK, false),
    raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::NONE, false),
    raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::NONE, true),
    raster_preset(vk::PolygonMode::LINE, vk::CullModeFlags::NONE, false),
    raster_preset(vk::PolygonMode::LINE, vk::CullModeFlags::BACK, false),
];

pub const fn raster_preset(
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
pub enum ChannelWrites {
    None,
    Alpha,
    Rgba,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorMaskPreset {
    // Title mask requests and the shared-slot write mask selected by the
    // interner are separate from the shader's export coverage.
    pub requested: [ChannelWrites; 8],
    pub shared_writes: ChannelWrites,
}

impl ColorMaskPreset {
    pub fn shared(requested: [ChannelWrites; 8]) -> Self {
        Self {
            shared_writes: requested[0],
            requested,
        }
    }
}

pub struct StartupFixedDefaults {
    pub stencil: [StencilPreset; 4],
    pub raster: [RasterPreset; 5],
    // Numbered by the logical active attachment mask, not a title cache ID.
    pub color: [ColorMaskPreset; 256],
    pub alpha_only: ColorMaskPreset,
}

impl StartupFixedDefaults {
    pub fn new() -> Self {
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
pub struct SamplerPreset {
    pub filter: vk::Filter,
    pub mipmap: vk::SamplerMipmapMode,
    pub address: [vk::SamplerAddressMode; 3],
    pub compare: vk::CompareOp,
    pub max_lod: f32,
    // Included in engine identity. Hardware min/max LOD comes from the
    // separately verified encoded limit, rather than this authored value.
    pub authored_limit: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlendEquation {
    pub src: vk::BlendFactor,
    pub dst: vk::BlendFactor,
    pub op: vk::BlendOp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlendPreset {
    pub color: BlendEquation,
    pub alpha: BlendEquation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StartupColorState {
    pub independent_targets: bool,
    pub blends: [Option<BlendPreset>; 8],
    pub masks: [u8; 8],
}

impl StartupColorState {
    /// Blend-enabled targets use the destination-alpha-add equation for color and alpha.
    pub fn from_destination_alpha_add(destination_alpha_add: [bool; 8], masks: [u8; 8]) -> Self {
        let equation = BlendEquation {
            src: vk::BlendFactor::ONE_MINUS_DST_ALPHA,
            dst: vk::BlendFactor::DST_ALPHA,
            op: vk::BlendOp::ADD,
        };
        Self {
            independent_targets: false,
            blends: destination_alpha_add.map(|enabled| {
                enabled.then_some(BlendPreset {
                    color: equation,
                    alpha: equation,
                })
            }),
            masks,
        }
    }
}

pub fn intern_startup_color(cache: &mut Vec<StartupColorState>, state: StartupColorState) -> usize {
    if let Some(slot) = cache.iter().position(|entry| *entry == state) {
        return slot;
    }
    let slot = cache.len();
    cache.push(state);
    slot
}

#[derive(Debug)]
pub struct StartupUnlitDraw {
    pub raster: RasterPreset,
    pub depth: DepthOnlyState,
    pub color: usize,
    pub technique: Option<usize>,
}

pub struct StartupSamplerAndBlend {
    pub sampler: SamplerPreset,
    // Original call order. Each preset applies its equations and RGBA writes
    // to all bound slots, subject to shader export coverage.
    pub blends: [BlendPreset; 12],
    pub default_colors: Vec<StartupColorState>,
    pub unlit_draw: Option<StartupUnlitDraw>,
    pub record_samplers: Vec<SamplerPreset>,
}

impl StartupSamplerAndBlend {
    pub fn new() -> Self {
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
pub struct ClearConfiguration {
    pub shader: ClearRecipe,
    pub writes: ColorMaskPreset,
    pub depth_state: DepthOnlyState,
    pub raster: RasterPreset,
    pub topology: vk::PrimitiveTopology,
    pub colors: [Option<vk::Format>; 8],
    pub depth: Option<vk::Format>,
}

pub fn clear_color_slots(color: vk::Format) -> [Option<vk::Format>; 8] {
    let mut colors = [None; 8];
    colors[0] = Some(color);
    colors
}

pub struct StartupClearConfigurations {
    // Appending never changes the logical identity of an existing preset.
    // The slot indexes are native and are scoped to this renderer owner.
    pub entries: Vec<ClearConfiguration>,
    pub order: [usize; 6],
}

impl StartupClearConfigurations {
    pub fn new(base: ClearConfiguration, colors: [vk::Format; 3], depth: vk::Format) -> Result<Self> {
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

    pub fn intern(entries: &mut Vec<ClearConfiguration>, key: ClearConfiguration) -> Result<usize> {
        if let Some(slot) = entries.iter().position(|existing| *existing == key) {
            return Ok(slot);
        }
        entries.try_reserve(1)?;
        let slot = entries.len();
        entries.push(key);
        Ok(slot)
    }
}
