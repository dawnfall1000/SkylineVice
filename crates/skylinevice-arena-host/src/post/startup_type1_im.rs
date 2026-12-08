//! CPU configurations owned by the type-1 post-effects callback at ELF 025292A0.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_vkcore::startup_fixed_state_presets::StartupSamplerAndBlend;
use sv_effects::startup_effect_db::name_hash;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::{ops::Range, sync::Arc};

fn legacy_configs() -> usize {
    sv_core::sym!("Type1ImLegacyConfigs_0B3CEE28") + 0x10000
}
fn format_pair() -> usize {
    sv_core::sym!("Type1ImFormatPair_0B3D14D2") + 0x10000
}
fn secondary_enabled() -> usize {
    sv_core::sym!("Type1ImSecondaryEnabled_0B3D14D4") + 0x10000
}
fn format_lane() -> usize {
    sv_core::sym!("ArenaRegularCompositionCell_0E7BBBB4") + 0x10000
}
fn stock_hash_capacity() -> usize {
    sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000
}
fn stock_hash_rows() -> usize {
    sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000
}
fn vertex_destination() -> u32 {
    sv_core::sym!("RetailImRectangleVertexRecipeOwner") as u32
}
const TECHNIQUE_HASH: u32 = 0x93f6_a464;

#[derive(Debug, PartialEq, Eq)]
struct Configuration {
    vertex_slot: usize,
    color: StartupColorState,
    depth: DepthOnlyState,
    raster: RasterPreset,
    flags: [u8; 3],
    format_pair: [u8; 2],
    format: u8,
}

pub(crate) struct Type1Im {
    image: usize,
    readiness: Arc<EffectReadiness>,
    technique: usize,
    pass: Range<usize>,
    stages: [StageId; 2],
    configs: [Configuration; 2],
}

unsafe fn read<T: Copy>(image: *const u8, rva: usize) -> T {
    unsafe { image.add(rva).cast::<T>().read_unaligned() }
}

// Keep any matching stock row, including a zero record, on the mandatory
// lookup path. This is the membership predicate of 039490C1..0394917A.
unsafe fn stock_im(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, stock_hash_capacity()) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, stock_hash_rows()) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let key = name_hash(b"im");
    let mut hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut index = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        let candidate = unsafe { read::<u32>(rows, index as usize * 8) };
        if candidate == key {
            return Ok(true);
        }
        if candidate == 0 {
            return Ok(false);
        }
        index = index.wrapping_add(1) & (capacity - 1);
    }
    anyhow::bail!("stock FXDB index has no terminating bucket for im");
}

/// 0 replays the mandatory stock lookup, 1 takes the stock callback epilogue,
/// and 2 diagnoses invalid native inputs before any title cache is changed.
///
/// # Safety
/// The byte-checked hook at ELF 025292CB supplies the mapped retail PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_type1_im(image: *const u8) -> u32 {
    effect_bridge_result("startup type-1 im configurations", || {
        ensure!(!image.is_null(), "missing guarded type-1 image");
        let stock =
            unsafe { read::<[usize; 2]>(image, legacy_configs()) != [0; 2] || stock_im(image)? };
        crate::startup_post_services::with_archive(|owner| {
        let effects = owner.as_ref().and_then(|owner| owner.composition.effects.as_ref());
        let mounted = effects.and_then(|effects| effects.readiness.effect("im"));
        if stock || mounted.is_none() {
            if owner
                .as_ref()
                .and_then(|owner| owner.composition.im.as_ref())
                .is_some_and(|im| im.type1_recipes.is_some())
            {
                sv_core::startup_guard_log::observe_once("type-1 im stock beside native", u64::from(stock), || {
                    format!("type-1 im stock configurations (stock {stock}) while native recipes exist; original path runs")
                });
            }
            return Ok(0);
        }
        let mut owner = owner.context("missing archive owner")?;
        let effects = owner
            .composition.effects
            .as_ref()
            .context("missing mounted init owner")?;
        let effect = effects
            .readiness
            .effect("im")
            .context("missing mounted im effect")?;
        let im = owner.composition.im.as_mut().context("missing native im owner")?;
        let tail = owner
            .composition.default_tail
            .as_ref()
            .context("missing early im publication")?;
        ensure!(
            tail.early_im_published
                && tail.prepared.early_im.effect_ordinal == effect.ordinal
                && im.ordinal == effect.ordinal,
            "type-1 im catalog generation changed"
        );
        let technique = effect
            .techniques
            .iter()
            .find(|row| {
                name_hash(&effects.readiness.catalog().bytes()[row.name.clone()]) == TECHNIQUE_HASH
            })
            .context("type-1 im technique has the stock FF miss value")?;
        let pass = effect
            .pass(technique.ordinal, 0)
            .context("missing type-1 im first pass")?;
        let PassStages::Graphics {
            vertex,
            fragment: Some(fragment),
            ..
        } = pass.stages
        else {
            anyhow::bail!("type-1 im does not link a graphics pair");
        };
        ensure!(
            technique.ordinal == 38
                && pass.ordinal == 38
                && (
                    vertex.family,
                    vertex.ordinal,
                    fragment.family,
                    fragment.ordinal
                ) == (0, 4, 1, 33),
            "mounted type-1 im pass identity changed"
        );
        let vertex_slot = tail
            .vertex_slots
            .iter()
            .find_map(|&(destination, slot)| (destination == vertex_destination()).then_some(slot))
            .context("missing type-1 im vertex slot")?;
        ensure!(
            im.recipes.get(vertex_slot).copied() == Some(&[0x300, 0x6001_8e06, 0x7002_0807]),
            "type-1 im vertex declaration changed"
        );

        // 02528550 uses the output lane and strips the paired-format marker
        // before interning each configuration.
        let primary = unsafe { read::<[u8; 2]>(image, format_pair()) };
        let secondary = if unsafe { read::<u8>(image, secondary_enabled()) } == 0 {
            [0, 0]
        } else {
            [0x18, 0x1a]
        };
        let lane = usize::from(unsafe { read::<u8>(image, format_lane()) });
        ensure!(lane < 2, "invalid type-1 im format lane");
        let mut blends = [None; 8];
        blends[0] = Some(StartupSamplerAndBlend::new().blends[1]);
        let color = StartupColorState {
            independent_targets: false,
            blends,
            masks: [0xf; 8],
        };
        let configs = [primary, secondary].map(|format_pair| Configuration {
            vertex_slot,
            color,
            depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
            raster: RETAIL_RASTER_DEFAULTS[1],
            flags: [0, 0x11, 0],
            format_pair,
            format: format_pair[lane],
        });
        if let Some(prior) = im.type1_recipes.as_ref() {
            if prior.image == image.addr()
                && Arc::ptr_eq(&prior.readiness, &effects.readiness)
                && prior.technique == technique.ordinal
                && prior.pass == pass.record
                && prior.stages == [vertex, fragment]
                && prior.configs == configs
            {
                return Ok(1);
            }
        }
        eprintln!(
            "SkylineVice retained type-1 im pass {} formats {:02x?}/{:02x?}, selected lane {lane}",
            pass.ordinal, primary, secondary
        );
        im.type1_recipes = Some(Arc::new(Type1Im {
            image: image.addr(),
            readiness: Arc::clone(&effects.readiness),
            technique: technique.ordinal,
            pass: pass.record.clone(),
            stages: [vertex, fragment],
            configs,
        }));
        Ok(1)
        })
    })
    .unwrap_or(2)
}

/// Checks ownership before the nonzero-alpha branch at ELF 062A9125.
/// 1 guards the draw until the native binder can use these configurations.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_type1_im_native(image: *const u8) -> u32 {
    effect_bridge_result("type-1 im consumer", || {
        crate::startup_post_services::with_archive(|archive| {
        let Some(binding) = archive
            .as_ref()
            .and_then(|owner| owner.composition.im.as_ref())
            .and_then(|im| im.type1_recipes.as_ref())
        else {
            return Ok(0);
        };
        let _ = (binding, image);
        Ok(1)
        })
    })
    .unwrap_or(2)
}
