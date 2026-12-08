use crate::startup_im_archive::IM_POST_PRESENT_TECHNIQUES;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_effects::startup_effect_db::name_hash;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_default_tail::{ColorBlend, ColorRecipe, RecipeRegistration};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, ensure};
use std::{ops::Range, sync::Arc};

static LEGACY_IM_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailLateImRecipeEffect") + 0x10000);
fn vertex_destination() -> u32 {
    sv_core::sym!("RetailImRectangleVertexRecipeOwner") as u32
}
const VERTEX_WORDS: &[u32] = &[0x0000_0300, 0x6001_8e06, 0x7002_0807];
const ATTACHMENTS: [u8; 9] = [0x1c, 0, 0, 0, 0, 0, 0, 0, 0];

#[derive(Debug, Eq, PartialEq)]
struct TxdImRecipe {
    selector: u32,
    technique: Range<usize>,
    pass: Range<usize>,
    stages: [StageId; 2],
    vertex_slot: usize,
    color: StartupColorState,
    depth: DepthOnlyState,
    raster: RasterPreset,
    attachment_formats: [u8; 9],
    engine_flags: u16,
}

pub(crate) struct TxdImRecipes {
    readiness: Arc<EffectReadiness>,
    entries: [Option<TxdImRecipe>; 2],
}

/// 0 replays the stock call for a legacy effect, 1 returns to the stock
/// continuation after caching a native CPU recipe, and 2 diagnoses a
/// missing or inconsistent native input. Both stock return values are dead.
///
/// # Safety
/// The guarded sites at ELF 065978F9 and 0659791B supply the original
/// SysV arguments plus the relocated image in R8. Its legacy im cell
/// and the nine bytes at `formats` must be readable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_txd_im_recipe(
    selector: u32,
    formats: *const u8,
    legacy_vertex: usize,
    raster_id: u32,
    image: *const u8,
    packed_state: f32,
) -> u32 {
    effect_bridge_result("startup TXD im recipe", || {
        ensure!(!image.is_null(), "missing guarded retail image");
        if unsafe { image.add((*LEGACY_IM_RVA)).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }

        let (slot, technique_ordinal, fragment_ordinal) = match selector {
            1 => (0, 24, 10),
            9 => (1, 32, 27),
            _ => anyhow::bail!("unexpected TXD im selector {selector}"),
        };
        ensure!(!formats.is_null(), "missing TXD im attachment formats");
        let attachment_formats = unsafe { formats.cast::<[u8; 9]>().read_unaligned() };
        if attachment_formats != ATTACHMENTS {
            // The recipe carries the live attachment formats.
            sv_core::startup_guard_log::observe_once("TXD im attachment formats", u64::from(selector), || {
                format!("TXD im selector {selector} attachments {attachment_formats:02x?} (retail {ATTACHMENTS:02x?}); recipe uses the live formats")
            });
        }
        // The native default owners leave the legacy IDs cold. Use their
        // logical inputs as selected by the stock loads at 065978A3..B8.
        if legacy_vertex != 0 || raster_id as u8 != 0 || packed_state.to_bits() != 0 {
            sv_core::startup_guard_log::observe_once("TXD im legacy fixed-state IDs", u64::from(selector), || {
                format!("TXD im selector {selector} legacy vertex {legacy_vertex:#x}, raster {raster_id:#x}, packed {:#x}; native logical inputs used",
                    packed_state.to_bits())
            });
        }

        // This CPU job can run outside the render worker. Retain the mounted
        // init generation under the archive lock, without a renderer call.
        crate::startup_post_services::with_archive(|archive| {
        let mut archive = archive.context("missing archive owner")?;
        let effects = archive.composition.effects.as_ref().context("missing init effect owner")?;
        let effect = effects.readiness.effect("im").context("missing mounted im effect")?;
        let im = archive.composition.im.as_mut().context("missing native im owner")?;
        let bindings = im.post_present.as_ref().context("missing post-present im selectors")?;
        ensure!(effect.ordinal == im.ordinal, "im owner generation changed");
        let selected = bindings.techniques[selector as usize]
            .context("TXD im selector is the stock FF miss")?;
        let technique = effect.techniques.get(selected).context("invalid TXD im selector")?;
        let bytes = effects.readiness.catalog().bytes();
        ensure!(
            selected == technique_ordinal
                && name_hash(&bytes[technique.name.clone()])
                    == IM_POST_PRESENT_TECHNIQUES[selector as usize],
            "mounted TXD im technique changed"
        );
        let pass = effect.pass(selected, 0).context("missing TXD im first pass")?;
        let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = &pass.stages else {
            anyhow::bail!("TXD im first pass has no complete graphics stage pair");
        };
        ensure!(
            *vertex == (StageId { family: 0, ordinal: 4 })
                && *fragment == (StageId { family: 1, ordinal: fragment_ordinal }),
            "mounted TXD im stage pair changed"
        );
        let tail = archive.composition.default_tail.as_ref().context("missing default vertex owner")?;
        let vertex_slot = tail.vertex_slots.iter().find_map(|&(destination, slot)| {
            (destination == vertex_destination()).then_some(slot)
        }).context("missing TXD im vertex slot")?;
        ensure!(
            im.recipes.get(vertex_slot).copied() == Some(VERTEX_WORDS)
                && tail.prepared.registrations().iter().any(|entry| matches!(
                    entry,
                    RecipeRegistration::Vertex { destination, key }
                        if *destination == vertex_destination() && key.words == VERTEX_WORDS
                )),
            "TXD im vertex declaration changed"
        );
        let recipe = TxdImRecipe {
            selector,
            technique: technique.name.clone(),
            pass: pass.record.clone(),
            stages: [*vertex, *fragment],
            vertex_slot,
            color: crate::startup_post_services::startup_color_state_from_recipe(ColorRecipe {
                target_blend: [ColorBlend::Disabled; 8],
                target_write_mask: [0xf; 8],
            }),
            depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
            raster: RETAIL_RASTER_DEFAULTS[0],
            attachment_formats,
            // Stock cache key bytes at +0x15 and +0x16. Backend topology
            // and draw state are settled by the actual draw producer.
            engine_flags: 0x1100,
        };

        if im.txd_recipes.as_ref().is_some_and(|owner| !Arc::ptr_eq(&owner.readiness, &effects.readiness)) {
            sv_core::startup_guard_log::observe_once("TXD im catalog generation", 0, || {
                "TXD im recipes under a new init catalog; recipe bank rebuilt".into()
            });
            im.txd_recipes = None;
        }
        let owner = im.txd_recipes.get_or_insert_with(|| TxdImRecipes {
            readiness: Arc::clone(&effects.readiness),
            entries: [None, None],
        });
        if let Some(previous) = &owner.entries[slot] {
            if *previous == recipe {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("TXD im recipe changed", u64::from(selector), || {
                format!("TXD im recipe for selector {selector} changed before retirement; replaced")
            });
        }
        eprintln!(
            "SkylineVice retained native TXD im recipe selector {selector}, technique {selected}, pass {} span {:#x?}, stages {:?}, vertex slot {vertex_slot}",
            pass.ordinal, recipe.pass, recipe.stages
        );
        owner.entries[slot] = Some(recipe);
        Ok(1)
        })
    })
    .unwrap_or(2)
}
