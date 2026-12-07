//! CPU publications after the mounted startup default textures and attachment pair.

use std::sync::LazyLock;
use crate::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry, PassStages, StageId};
use crate::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::ops::Range;

const MOUNTED_PATH: &str = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
const SEMANTIC_ROW_BYTES: usize = 0x18;
const NESTED_MIPMAP_HASH: u32 = 0xbc63_a397;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TailTextureShape {
    D1,
    D2,
    D2ArraySix,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TailTextureSource {
    pub backing_global: u32,
    pub consumer_global: u32,
    pub shape: TailTextureShape,
    pub engine_format: u8,
}

/// Ordered by the original borrowed-view store followed by the six heap-index stores.
/// Runtime-backed view of the stock texture sources.
pub struct TailTextureSources;

pub const TAIL_TEXTURE_SOURCES: TailTextureSources = TailTextureSources;

impl std::ops::Deref for TailTextureSources {
    type Target = [TailTextureSource; 7];

    fn deref(&self) -> &Self::Target {
        &TAIL_TEXTURE_ROWS
    }
}

impl IntoIterator for TailTextureSources {
    type Item = TailTextureSource;
    type IntoIter = std::array::IntoIter<TailTextureSource, 7>;

    fn into_iter(self) -> Self::IntoIter {
        (*self).into_iter()
    }
}

static TAIL_TEXTURE_ROWS: LazyLock<[TailTextureSource; 7]> = LazyLock::new(|| [
    TailTextureSource {
        backing_global: sv_core::sym!("RetailDefaultWhiteSrgb1dSlot") as u32,
        consumer_global: sv_core::sym!("RetailDefault1dSrgbViewAlias") as u32,
        shape: TailTextureShape::D1,
        engine_format: 0x1d,
    },
    TailTextureSource {
        backing_global: sv_core::sym!("RetailImOptionalContextImage") as u32,
        consumer_global: sv_core::sym!("RetailWhite2dDefaultViewIndex") as u32,
        shape: TailTextureShape::D2,
        engine_format: 0x1c,
    },
    TailTextureSource {
        backing_global: sv_core::sym!("RetailDefaultWhiteZeroAlpha2dSlot") as u32,
        consumer_global: sv_core::sym!("RetailTransparentWhite2dDefaultViewIndex") as u32,
        shape: TailTextureShape::D2,
        engine_format: 0x1c,
    },
    TailTextureSource {
        backing_global: sv_core::sym!("RetailDefaultBlackOpaque2dSlot") as u32,
        consumer_global: sv_core::sym!("RetailOpaqueBlack2dDefaultViewIndex") as u32,
        shape: TailTextureShape::D2,
        engine_format: 0x1c,
    },
    TailTextureSource {
        backing_global: sv_core::sym!("RetailDefaultTransparentBlack2dSlot") as u32,
        consumer_global: sv_core::sym!("RetailTransparentBlack2dDefaultViewIndex") as u32,
        shape: TailTextureShape::D2,
        engine_format: 0x1c,
    },
    TailTextureSource {
        backing_global: sv_core::sym!("RetailDefaultBlackArray6Slot") as u32,
        consumer_global: sv_core::sym!("RetailBlackArray6DefaultViewIndex") as u32,
        shape: TailTextureShape::D2ArraySix,
        engine_format: 0x1c,
    },
    TailTextureSource {
        backing_global: sv_core::sym!("RetailDefaultMidRedGreenBlueOne2dSlot") as u32,
        consumer_global: sv_core::sym!("RetailBlue2dDefaultViewIndex") as u32,
        shape: TailTextureShape::D2,
        engine_format: 0x1c,
    },
]);

/// Values are real view owners or stable handles into a retained native resource owner.
/// The lookup must verify renderer/generation, completed upload, and the requested shape.
pub struct PublishedDefaultTextures<T>([T; 7]);

impl<T> PublishedDefaultTextures<T> {
    pub fn from_owner(mut lookup: impl FnMut(TailTextureSource) -> Option<T>) -> Result<Self> {
        let [a, b, c, d, e, f, g] = TAIL_TEXTURE_SOURCES.map(|request| {
            lookup(request).with_context(|| {
                format!(
                    "missing native default texture for {:#x}",
                    request.backing_global
                )
            })
        });
        Ok(Self([a?, b?, c?, d?, e?, f?, g?]))
    }

    pub fn view(&self, consumer_global: u32) -> Option<&T> {
        let index = TAIL_TEXTURE_SOURCES
            .iter()
            .position(|source| source.consumer_global == consumer_global)?;
        self.0.get(index)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TechniqueLink {
    pub technique: usize,
    pub pass: usize,
    pub row: Range<usize>,
    pub vertex: StageId,
    pub fragment: StageId,
}

#[derive(Debug, Eq, PartialEq)]
pub struct SemanticLink {
    pub id: SemanticId,
    pub declaration: Range<usize>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct MipmapInputs {
    pub techniques: [TechniqueLink; 2],
    pub semantics: [SemanticLink; 3],
    /// Optional nested declaration under semantics[2], without reinterpretation.
    pub nested_metadata: Option<Range<usize>>,
    /// Byte offset of the optional float4 mip texel step in the parameter block.
    pub texel_step_offset: Option<u16>,
    pub parent_value: u16,
}

pub const EARLY_IM_SEMANTIC_HASHES: [u32; 7] = [
    0x4fa5_d763,
    0x6e87_25e4,
    0x0048_742c,
    0xe688_861e,
    0x3d71_7c13,
    0xa96f_368c,
    0x314b_8c17,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EarlyImUse {
    pub effect_ordinal: usize,
    pub techniques: [TechniqueLink; 2],
    /// Retail stores zero for numeric registry misses in these seven slots.
    pub semantics: [Option<SemanticId>; 7],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VertexFormat {
    Rgba32Float,
    Rgb32Float,
    Rg32Float,
    Rgba8Unorm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexAttribute {
    pub semantic: u8,
    pub semantic_index: u8,
    pub binding: u8,
    pub offset: u8,
    pub format: VertexFormat,
}

#[derive(Debug, Eq, PartialEq)]
pub struct VertexRecipe {
    /// The exact key used to share identity with the earlier native im interner.
    pub words: &'static [u32],
    pub attributes: Vec<VertexAttribute>,
    /// Ends of occupied byte ranges derived by the retail interner.
    pub minimum_strides: [u8; 2],
}

const RECIPE_WORDS: [&[u32]; 5] = [
    &[0x0000_0300, 0x7001_8807],
    &[0x0000_0300, 0x6001_8e06, 0x7002_0807],
    &[0x0000_0300, 0x6001_8106, 0x7003_8807],
    &[0x0000_0300, 0x1001_8301, 0x6003_0e06, 0x7003_8807],
    &[0x0000_0300, 0x1001_8301, 0x6003_0106, 0x7005_0807],
];

fn vertex_recipe(words: &'static [u32]) -> Result<VertexRecipe> {
    let mut attributes = Vec::new();
    let mut minimum_strides = [0; 2];
    for &word in words {
        let (format, width) = match (word >> 7) & 0x3f {
            2 => (VertexFormat::Rgba32Float, 16),
            6 => (VertexFormat::Rgb32Float, 12),
            16 => (VertexFormat::Rg32Float, 8),
            28 => (VertexFormat::Rgba8Unorm, 4),
            _ => anyhow::bail!("unsupported tail vertex format in {word:#010x}"),
        };
        let binding = ((word >> 20) & 0xf) as u8;
        let offset = ((word >> 13) & 0x7f) as u8;
        let stride = minimum_strides
            .get_mut(usize::from(binding))
            .context("unsupported tail vertex binding")?;
        *stride = (*stride).max(offset + width);
        attributes.push(VertexAttribute {
            semantic: (word & 7) as u8,
            semantic_index: ((word >> 3) & 0xf) as u8,
            binding,
            offset,
            format,
        });
    }
    Ok(VertexRecipe {
        words,
        attributes,
        minimum_strides,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorBlend {
    Disabled,
    /// Both equations use source * (1 - destination alpha) + destination * destination alpha.
    DestinationAlphaAdd,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorRecipe {
    pub target_blend: [ColorBlend; 8],
    pub target_write_mask: [u8; 8],
}

impl ColorRecipe {
    pub fn original_key(self) -> [u8; 0x44] {
        let mut bytes = [0; 0x44];
        for (index, (blend, mask)) in self
            .target_blend
            .into_iter()
            .zip(self.target_write_mask)
            .enumerate()
        {
            let start = 4 + index * 8;
            let fields = match blend {
                ColorBlend::Disabled => [0, 2, 1, 1, 2, 1, 1, mask],
                ColorBlend::DestinationAlphaAdd => [1, 8, 7, 1, 8, 7, 1, mask],
            };
            bytes[start..start + 8].copy_from_slice(&fields);
        }
        bytes
    }
}

#[derive(Clone, Copy)]
pub enum RecipeRegistration<'a> {
    Vertex {
        destination: u32,
        key: &'a VertexRecipe,
    },
    RetainedColor(ColorRecipe),
}

pub struct DefaultTail<T> {
    pub effect_ordinal: usize,
    pub textures: PublishedDefaultTextures<T>,
    pub mipmap: MipmapInputs,
    pub early_im: EarlyImUse,
    recipes: [VertexRecipe; 5],
}

impl<T> DefaultTail<T> {
    /// The caller retains readiness and semantic owners from the same mounted catalog.
    /// This prepares native publication inputs and never exposes a legacy guest pointer.
    pub fn prepare(
        readiness: &EffectReadiness,
        semantics: &EffectSemantics,
        textures: PublishedDefaultTextures<T>,
    ) -> Result<Self> {
        let catalog = readiness.catalog();
        ensure!(
            catalog.logical_path.as_ref() == MOUNTED_PATH,
            "unsupported default-tail FXDB member"
        );
        let im = readiness
            .effect("im")
            .context("missing mounted im effect for default tail")?;
        ensure!(
            im.ordinal == semantics.im.ordinal,
            "default tail im owner mismatch"
        );
        let mipmap_techniques = [
            technique(readiness, im, "mipMap", 57, 57, [24, 49])?,
            technique(readiness, im, "mipMapArray", 58, 58, [24, 50])?,
        ];
        let early_techniques = [
            technique(readiness, im, "default_pos_cpv", 90, 91, [7, 14])?,
            technique(readiness, im, "default_pos_cpv_tex", 91, 92, [3, 74])?,
        ];
        let mipmap = mipmap_inputs(readiness, semantics, mipmap_techniques)?;
        let [a, b, c, d, e] = RECIPE_WORDS.map(vertex_recipe);
        Ok(Self {
            effect_ordinal: im.ordinal,
            textures,
            mipmap,
            early_im: EarlyImUse {
                effect_ordinal: im.ordinal,
                techniques: early_techniques,
                semantics: EARLY_IM_SEMANTIC_HASHES.map(|hash| semantics.lookup(0, hash)),
            },
            recipes: [a?, b?, c?, d?, e?],
        })
    }

    /// Replay in this order on the renderer's native state caches. Retain the color
    /// entry even though retail discards its returned ID.
    pub fn registrations(&self) -> [RecipeRegistration<'_>; 6] {
        let vertex = |destination, index| RecipeRegistration::Vertex {
            destination,
            key: &self.recipes[index],
        };
        [
            vertex(sv_core::sym!("RetailMipmapVertexRecipe") as u32, 0),
            RecipeRegistration::RetainedColor(ColorRecipe {
                target_blend: [
                    ColorBlend::DestinationAlphaAdd,
                    ColorBlend::Disabled,
                    ColorBlend::Disabled,
                    ColorBlend::Disabled,
                    ColorBlend::Disabled,
                    ColorBlend::Disabled,
                    ColorBlend::Disabled,
                    ColorBlend::Disabled,
                ],
                target_write_mask: [0xf; 8],
            }),
            vertex(sv_core::sym!("RetailImRectangleVertexRecipeOwner") as u32, 1),
            vertex(sv_core::sym!("RetailDefaultTailVertexRecipeThird") as u32, 2),
            vertex(sv_core::sym!("RetailDefaultTailVertexRecipeFourth") as u32, 3),
            vertex(sv_core::sym!("RetailDefaultTailVertexRecipeFifth") as u32, 4),
        ]
    }
}

fn technique(
    readiness: &EffectReadiness,
    effect: &EffectReadinessEntry,
    name: &str,
    ordinal: usize,
    pass: usize,
    stages: [u32; 2],
) -> Result<TechniqueLink> {
    let selected = readiness
        .technique(effect, name)
        .with_context(|| format!("missing default-tail technique {name}"))?;
    let row = effect
        .pass(selected.ordinal, 0)
        .context("missing default-tail base pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = row.stages
    else {
        anyhow::bail!("default-tail technique {name} is not a two-stage graphics pass");
    };
    ensure!(
        selected.ordinal == ordinal
            && row.ordinal == pass
            && selected.passes == (pass..pass + 1)
            && [vertex.family, fragment.family] == [0, 1]
            && [vertex.ordinal, fragment.ordinal] == stages,
        "unsupported default-tail stage or technique identity for {name}"
    );
    Ok(TechniqueLink {
        technique: selected.ordinal,
        pass: row.ordinal,
        row: row.record.clone(),
        vertex,
        fragment,
    })
}

fn mipmap_inputs(
    readiness: &EffectReadiness,
    semantics: &EffectSemantics,
    techniques: [TechniqueLink; 2],
) -> Result<MipmapInputs> {
    let catalog = readiness.catalog();
    let effect = catalog
        .effect("im")
        .context("default tail primary table is absent")?;
    let declarations = &effect.semantic_declarations[0];
    let bytes = catalog.bytes();
    let [a, b, parent] =
        [(0, 0x0359_e565), (0, 0xd0a6_9b08), (3, 0x7e6f_e9b6)].map(|(class, hash)| {
            let declaration = declarations
                .iter()
                .find(|row| row.class == class && (row.hash == hash || row.alternate_hash == hash))
                .with_context(|| format!("missing im mipmap declaration {hash:#x}"))?;
            let id = semantics.lookup(class, declaration.hash).with_context(|| {
                format!("missing im mipmap registry ID for {:#x}", declaration.hash)
            })?;
            Ok::<_, anyhow::Error>((
                declaration,
                SemanticLink {
                    id,
                    declaration: declaration.record.clone(),
                },
            ))
        });
    let (_, a) = a?;
    let (_, b) = b?;
    let (parent, c) = parent?;
    let row = &bytes[parent.record.clone()];
    let nested_count = usize::from(row[4]);
    let nested_relative = usize::from(u16::from_le_bytes([row[6], row[7]]));
    let nested_start = parent.record.start + nested_relative;
    let nested_end = nested_start + nested_count * SEMANTIC_ROW_BYTES;
    let nested_metadata = if nested_count == 0 {
        None
    } else {
        ensure!(
            nested_start >= parent.record.end && nested_end <= parent.table_end,
            "im mipmap nested metadata exceeds its table"
        );
        bytes[nested_start..nested_end]
            .as_chunks::<SEMANTIC_ROW_BYTES>()
            .0
            .iter()
            .position(|row| {
                let [primary, alias] =
                    [16, 20].map(|at| u32::from_le_bytes(row[at..at + 4].try_into().unwrap()));
                primary == NESTED_MIPMAP_HASH || alias == NESTED_MIPMAP_HASH
            })
            .map(|index| {
                let start = nested_start + index * SEMANTIC_ROW_BYTES;
                start..start + SEMANTIC_ROW_BYTES
            })
    };
    let parent_value = u16::from_le_bytes([row[12], row[13]]);
    let texel_step_offset = nested_metadata
        .as_ref()
        .map(|range| {
            let row = &bytes[range.clone()];
            let count = u16::from_le_bytes([row[2], row[3]]);
            let offset = u16::from_le_bytes([row[4], row[5]]);
            ensure!(
                row[0] == 0x0c && count <= 1 && u32::from(offset) + 16 <= u32::from(parent_value),
                "unsupported im mipmap texel-step record at {:#x}",
                range.start
            );
            Ok(offset)
        })
        .transpose()?;
    Ok(MipmapInputs {
        techniques,
        semantics: [a, b, c],
        nested_metadata,
        texel_step_offset,
        parent_value,
    })
}
