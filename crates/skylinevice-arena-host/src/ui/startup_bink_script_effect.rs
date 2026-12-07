//! Mounted bink_script_utils registration at ELF 025303C0.
//! The existing renderer owns the shared startup state and actual draw pipelines.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use crate::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

const EFFECT_NAME: &str = "bink_script_utils";
const TECHNIQUE_HASH: u32 = 0x7380_f790;
const INPUT_SEMANTIC_HASH: u32 = 0x08a9_4094;
const RGBA8_UNORM: u8 = 0x1c;
const OUTPUT_OPTION_BITS: u8 = 0x14;

/// Formats selected by the real display owner for the second group and final
/// recipe. These are logical title formats, resolved before this call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BinkScriptOutputFormats {
    pub policy_format: u8,
    pub final_format: u8,
}

/// These three state defaults are constant across all 13 registrations. Resolve
/// them from the same renderer generation. The original guest IDs and vertex
/// format pointer never enter this owner.
pub(crate) const BINK_SCRIPT_VERTEX_WORDS: [u32; 3] = [0x0000_0300, 0x6001_8e06, 0x7002_0807];
pub(crate) static BINK_SCRIPT_COLOR_PRODUCER: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("intern_startup_blend_recipe_2")) as u32);
pub(crate) static BINK_SCRIPT_DEPTH_PRODUCER: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("intern_startup_depth_disabled")) as u32);
pub(crate) static BINK_SCRIPT_RASTER_PRODUCER: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("intern_startup_raster_recipe_2")) as u32);

/// An exact recipe key within a single BinkScriptEffect owner. The option byte
/// remains an engine key input until its draw consumer is translated.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct BinkScriptRecipe {
    pub pass_variation: u8,
    pub title_format: u8,
    pub option_bits: u8,
}

pub(crate) struct BinkScriptEffect {
    readiness: Arc<EffectReadiness>,
    pub effect_ordinal: usize,
    pub technique_ordinal: usize,
    pub input_semantic: Option<SemanticId>,
    recipes: [BinkScriptRecipe; 13],
}

impl BinkScriptEffect {
    /// Prepare all CPU recipe identities before publication. A missing effect
    /// or technique prevents safe passage through the original tail, which
    /// immediately indexes the effect and selected pass rows.
    pub(crate) fn prepare(
        readiness: Arc<EffectReadiness>,
        semantics: &EffectSemantics,
        formats: BinkScriptOutputFormats,
    ) -> Result<Self> {
        ensure!(
            formats.policy_format != 0 && formats.final_format != 0,
            "bink_script_utils needs resolved output formats"
        );
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing mounted bink_script_utils")?;
        let bytes = readiness.catalog().bytes();
        // Retail takes the first matching hash in serialized technique order.
        let technique = effect
            .techniques
            .iter()
            .find(|technique| name_hash(&bytes[technique.name.clone()]) == TECHNIQUE_HASH)
            .context("missing bink_script_im technique")?;
        ensure!(
            technique.ordinal < 0xff && technique.passes.len() >= 4,
            "bink_script_im cannot supply its four startup passes"
        );
        for variation in 0..4 {
            ensure!(
                effect
                    .pass(technique.ordinal, variation)
                    .is_some_and(|pass| matches!(
                        pass.stages,
                        PassStages::Graphics {
                            fragment: Some(_),
                            ..
                        }
                    )),
                "bink_script_im variation {variation} requires a graphics stage pair"
            );
        }

        Ok(Self {
            effect_ordinal: effect.ordinal,
            technique_ordinal: technique.ordinal,
            input_semantic: semantics.lookup(0, INPUT_SEMANTIC_HASH),
            recipes: recipe_order(formats),
            readiness,
        })
    }

    /// The original writes 12 consecutive recipe slots then a final slot after
    /// an eight-byte gap. Repeated keys retain their identity in this order.
    pub(crate) fn recipes(&self) -> &[BinkScriptRecipe; 13] {
        &self.recipes
    }

    pub(crate) fn pass(&self, recipe: BinkScriptRecipe) -> Option<&PassReadiness> {
        if !self.recipes.contains(&recipe) {
            return None;
        }
        self.readiness
            .effects()
            .get(self.effect_ordinal)?
            .pass(self.technique_ordinal, usize::from(recipe.pass_variation))
    }
}

pub(crate) fn recipe_order(formats: BinkScriptOutputFormats) -> [BinkScriptRecipe; 13] {
    std::array::from_fn(|index| {
        let (pass_variation, title_format, option_bits) = match index {
            0..=3 => (index as u8, RGBA8_UNORM, OUTPUT_OPTION_BITS),
            4..=7 => (index as u8 - 4, formats.policy_format, OUTPUT_OPTION_BITS),
            8..=11 => (index as u8 - 8, RGBA8_UNORM, 0),
            _ => (1, formats.final_format, OUTPUT_OPTION_BITS),
        };
        BinkScriptRecipe {
            pass_variation,
            title_format,
            option_bits,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn unchanged_formats_reuse_exact_recipe_keys() {
        let recipes = recipe_order(BinkScriptOutputFormats {
            policy_format: RGBA8_UNORM,
            final_format: RGBA8_UNORM,
        });
        assert_eq!(&recipes[..4], &recipes[4..8]);
        assert_eq!(recipes[12], recipes[1]);
        assert_eq!(recipes.into_iter().collect::<HashSet<_>>().len(), 8);
    }

    #[test]
    fn distinct_formats_and_options_remain_distinct() {
        let recipes = recipe_order(BinkScriptOutputFormats {
            policy_format: 0x1d,
            final_format: 0x1a,
        });
        assert_eq!(recipes.into_iter().collect::<HashSet<_>>().len(), 13);
    }
}
