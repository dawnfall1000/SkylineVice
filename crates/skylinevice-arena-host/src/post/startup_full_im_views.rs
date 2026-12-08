use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::ChannelWrites;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_effects::startup_effect_db::name_hash;
use super::startup_bink_script_effect::BINK_SCRIPT_VERTEX_WORDS;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, ensure};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const TECHNIQUES: [u32; 3] = [0x6248_a26d, 0xac3b_ae94, 0x293e_d2e2];

#[derive(Debug)]
struct ImViewRecipe {
    technique: usize,
    pass: usize,
    stages: [StageId; 2],
    vertex_words: [u32; 3],
    depth: sv_vkcore::startup_fixed_state_presets::DepthOnlyState,
    raster: sv_vkcore::startup_fixed_state_presets::RasterPreset,
    color_writes: [ChannelWrites; 8],
    primitive_word: u16,
    flags: u8,
}

pub(crate) struct FullImViews {
    _readiness: Arc<EffectReadiness>,
    _recipes: [ImViewRecipe; 3],
    _source_semantic: u16,
}

#[unsafe(no_mangle)]
pub static skylinevice_full_im_views_native: AtomicU8 = AtomicU8::new(0);

/// # Safety
/// The byte-checked full FXDB job supplies the relocated retail image after
/// the preset stream closes. The original guest view cells remain cold.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_full_im_views(image: *const u8) -> u32 {
    effect_bridge_result("full FXDB im views", || {
        ensure!(!image.is_null(), "missing full FXDB title image");
        crate::startup_post_services::with_archive(|archive| {
        let mut archive = archive.context("missing archive owner")?;
        let effects = archive.composition.effects.as_ref().context("missing init effect owner")?;
        let Some(effect) = effects.readiness.effect("im") else {
            return Ok(0);
        };
        let im = archive.composition.im.as_mut().context("missing immediate effect owner")?;
        ensure!(effect.ordinal == im.ordinal, "full FXDB immediate effect is not the native im owner");
        if im.full_views.is_some() {
            sv_core::startup_guard_log::observe_once("full FXDB im views republished", 0, || {
                "full FXDB immediate views prepared again; native recipes replaced".into()
            });
        }
        let legacy: Vec<usize> = [sv_core::sym!("ArenaAttachGlobal1032") + 0x10000, sv_core::sym!("FullImViewsCell0E383CB0") + 0x10000, sv_core::sym!("FullImViewsCell0E383CB8") + 0x10000, sv_core::sym!("FullImViewsCell0E383CC0") + 0x10000]
            .into_iter()
            .map(|rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() })
            .collect();
        if legacy.iter().any(|&cell| cell != 0) {
            sv_core::startup_guard_log::observe_once("full FXDB im views legacy cells", legacy[0] as u64, || {
                format!("full FXDB immediate view cells already hold {legacy:#x?}; native recipes published")
            });
        }
        let bytes = effects.readiness.catalog().bytes();
        let recipe = |(hash, ordinal, fragment_ordinal)| {
            let technique = effect.techniques.iter().find(|row| {
                name_hash(&bytes[row.name.clone()]) == hash
            }).with_context(|| format!("missing immediate technique {hash:#x}"))?;
            let pass = effect.pass(technique.ordinal, 0)
                .context("missing immediate pass zero")?;
            let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = &pass.stages else {
                anyhow::bail!("immediate recipe does not select a full graphics pass");
            };
            ensure!(
                technique.ordinal == ordinal && pass.ordinal == ordinal
                    && *vertex == (StageId { family: 0, ordinal: 4 })
                    && *fragment == (StageId { family: 1, ordinal: fragment_ordinal }),
                "mounted immediate depth pass identity changed"
            );
            Ok(ImViewRecipe {
                technique: technique.ordinal,
                pass: pass.ordinal,
                stages: [*vertex, *fragment],
                vertex_words: BINK_SCRIPT_VERTEX_WORDS,
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[7],
                raster: RETAIL_RASTER_DEFAULTS[1],
                color_writes: [ChannelWrites::Rgba; 8],
                primitive_word: 0x0400,
                flags: 0x14,
            })
        };
        let [first, second, third] = [
            (TECHNIQUES[0], 43, 35),
            (TECHNIQUES[1], 44, 36),
            (TECHNIQUES[2], 45, 37),
        ].map(recipe);
        let recipes = [first?, second?, third?];
        let source_semantic = effects.semantics.lookup(0, 0x3595_a682)
            .map_or(0, |id| id.value());
        if source_semantic != 0x0489 {
            sv_core::startup_guard_log::observe_once("full FXDB im depth source semantic", u64::from(source_semantic), || {
                format!("immediate depth source semantic is {source_semantic:#06x} (retail 0x0489); retained")
            });
        }
        eprintln!(
            "SkylineVice retained full FXDB immediate view recipes {recipes:?}, semantic {source_semantic:#06x}"
        );
        im.full_views = Some(FullImViews {
            _readiness: effects.readiness.clone(),
            _recipes: recipes,
            _source_semantic: source_semantic,
        });
        skylinevice_full_im_views_native.store(1, Ordering::Release);
        Ok(1)
        })
    }).unwrap_or(2)
}
