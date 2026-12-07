//! Mounted Bink effect and the four render configurations produced at startup.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_effect_semantics::{EffectSemantics, SemanticId};
use crate::startup_fixed_state_presets::BlendPreset;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::RasterPreset;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::ops::Range;

const TECHNIQUES: [(&str, u32); 4] = [
    ("bink_opaque", 0xe4a6_4ddf),
    ("bink_alpha", 0xc210_d809),
    ("bink_hdr_opaque", 0xa524_fbc2),
    ("bink_hdr_alpha", 0x0428_8558),
];

const SEMANTICS: [(u8, u32); 7] = [
    (0, 0x67b0_56a7),
    (0, 0xfb94_d43e),
    (0, 0x483b_a257),
    (0, 0xc05b_baf3),
    (0, 0xcea8_5a13),
    (0, 0xd0f9_4b0b),
    (3, 0xed10_3734),
];

/// Runtime-resolved destination used to match the published vertex recipe.
pub(crate) struct VertexRecipeDestination;

pub(crate) const VERTEX_RECIPE_DESTINATION: VertexRecipeDestination = VertexRecipeDestination;

impl PartialEq<VertexRecipeDestination> for u32 {
    fn eq(&self, _: &VertexRecipeDestination) -> bool {
        *self == sv_core::sym!("RetailImRectangleVertexRecipeOwner") as u32
    }
}
pub(crate) const VERTEX_RECIPE_WORDS: &[u32] = &[0x0000_0300, 0x6001_8e06, 0x7002_0807];

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct BinkPass {
    pub technique: u8,
    pub record: Range<usize>,
    pub vertex: StageId,
    pub fragment: StageId,
    pub side_indices: [Option<u8>; 4],
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct BinkEffect {
    pub ordinal: usize,
    pub passes: [BinkPass; 4],
    pub semantics: [Option<SemanticId>; 7],
}

impl BinkEffect {
    /// None selects the stock missing-registration call. The enclosing archive
    /// owner keeps this effect, readiness, and semantics alive together.
    pub fn prepare(
        readiness: &EffectReadiness,
        registry: &EffectSemantics,
    ) -> Result<Option<Self>> {
        let Some(effect) = readiness.effect("rage_bink") else {
            return Ok(None);
        };
        let mut passes = Vec::with_capacity(TECHNIQUES.len());
        for (name, hash) in TECHNIQUES {
            let technique = readiness
                .technique(effect, name)
                .with_context(|| format!("missing rage_bink technique {name}"))?;
            ensure!(
                name_hash(&readiness.catalog().bytes()[technique.name.clone()]) == hash,
                "rage_bink technique {name} has a different title hash"
            );
            let technique_id = u8::try_from(technique.ordinal)?;
            ensure!(
                technique_id != u8::MAX,
                "rage_bink technique equals the absent selector"
            );
            let pass = effect
                .pass(technique.ordinal, 0)
                .context("missing Bink pass zero")?;
            let PassStages::Graphics {
                vertex,
                fragment: Some(fragment),
                ..
            } = &pass.stages
            else {
                anyhow::bail!("rage_bink technique {name} requires a graphics stage pair");
            };
            passes.push(BinkPass {
                technique: technique_id,
                record: pass.record.clone(),
                vertex: *vertex,
                fragment: *fragment,
                side_indices: pass.side_indices,
            });
        }
        Ok(Some(Self {
            ordinal: effect.ordinal,
            passes: passes
                .try_into()
                .map_err(|_| anyhow::anyhow!("incomplete rage_bink pass set"))?,
            // A missing numeric semantic is zero in retail and skips its bind.
            semantics: SEMANTICS.map(|(class, hash)| registry.lookup(class, hash)),
        }))
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct BinkPassViews {
    /// The four cache slots at the tail select pass zero of the corresponding
    /// mounted technique. The video owner has no startup plane or target here.
    pub techniques: [u8; 4],
    pub vertex_recipe_slot: usize,
    pub color_format: vk::Format,
    pub topology: vk::PrimitiveTopology,
    pub blend: BlendPreset,
    pub depth: DepthOnlyState,
    pub raster: RasterPreset,
}

impl BinkPassViews {
    pub fn prepare(
        effect: &BinkEffect,
        vertex_recipe_slot: usize,
        blend: BlendPreset,
        depth: DepthOnlyState,
        raster: RasterPreset,
    ) -> Self {
        Self {
            techniques: effect.passes.each_ref().map(|pass| pass.technique),
            vertex_recipe_slot,
            color_format: vk::Format::R8G8B8A8_UNORM,
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            blend,
            depth,
            raster,
        }
    }

    /// Retail 0x089E1031..0x089E108A selects the slot using the two
    /// optional plane pointers. The selected variants distinguish alpha and HDR.
    #[allow(dead_code)] // Called when the native video draw is admitted.
    pub fn slot(has_alpha_plane: bool, has_hdr_plane: bool) -> usize {
        usize::from(has_alpha_plane) + 2 * usize::from(has_hdr_plane)
    }
}
