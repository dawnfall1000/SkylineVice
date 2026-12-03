//! CPU configurations owned by the type-1 post-effects callback at ELF 025292A0.

use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use crate::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use crate::startup_fixed_state_presets::StartupColorState;
use crate::startup_fixed_state_presets::StartupSamplerAndBlend;
use crate::startup_effect_db::name_hash;
use crate::startup_fixed_state_presets::RasterPreset;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::{ops::Range, sync::Arc};

const LEGACY_CONFIGS: usize = 0x0b3d_ee28;
const FORMAT_PAIR: usize = 0x0b3e_14d2;
const SECONDARY_ENABLED: usize = 0x0b3e_14d4;
const FORMAT_LANE: usize = 0x0e7c_bbb4;
const STOCK_HASH_CAPACITY: usize = 0x0e40_2000;
const STOCK_HASH_ROWS: usize = 0x0e40_2008;
const VERTEX_DESTINATION: u32 = 0x0e7b_b878;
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
    let capacity = unsafe { read::<u32>(image, STOCK_HASH_CAPACITY) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, STOCK_HASH_ROWS) };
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
            unsafe { read::<[usize; 2]>(image, LEGACY_CONFIGS) != [0; 2] || stock_im(image)? };
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .ok()
            .context("archive owner lock poisoned")?;
        let owner = archive.as_mut();
        let effects = owner.as_ref().and_then(|owner| owner.composition.effects.as_ref());
        let mounted = effects.and_then(|effects| effects.readiness.effect("im"));
        if stock || mounted.is_none() {
            ensure!(
                owner
                    .as_ref()
                    .and_then(|owner| owner.composition.im.as_ref())
                    .is_none_or(|im| im.type1_recipes.is_none()),
                "type-1 im stock/native ownership conflict"
            );
            return Ok(0);
        }
        let owner = owner.context("missing archive owner")?;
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
            .find_map(|&(destination, slot)| (destination == VERTEX_DESTINATION).then_some(slot))
            .context("missing type-1 im vertex slot")?;
        ensure!(
            im.recipes.get(vertex_slot).copied() == Some(&[0x300, 0x6001_8e06, 0x7002_0807]),
            "type-1 im vertex declaration changed"
        );

        // 02528550 uses the output lane and strips the paired-format marker
        // before interning each configuration.
        let primary = unsafe { read::<[u8; 2]>(image, FORMAT_PAIR) };
        let secondary = if unsafe { read::<u8>(image, SECONDARY_ENABLED) } == 0 {
            [0, 0]
        } else {
            [0x18, 0x1a]
        };
        let lane = usize::from(unsafe { read::<u8>(image, FORMAT_LANE) });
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
            ensure!(
                prior.image == image.addr() && Arc::ptr_eq(&prior.readiness, &effects.readiness),
                "type-1 im owner generation changed"
            );
            if prior.technique == technique.ordinal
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
    .unwrap_or(2)
}

/// Checks ownership before the nonzero-alpha branch at ELF 062A9125.
/// 1 guards the draw until the native binder can use these configurations.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_type1_im_native(image: *const u8) -> u32 {
    effect_bridge_result("type-1 im consumer", || {
        let archive = ARCHIVE_STARTUP
            .lock()
            .ok()
            .context("archive owner lock poisoned")?;
        let Some(binding) = archive
            .as_ref()
            .and_then(|owner| owner.composition.im.as_ref())
            .and_then(|im| im.type1_recipes.as_ref())
        else {
            return Ok(0);
        };
        ensure!(
            binding.image == image.addr(),
            "type-1 im consumer image changed"
        );
        Ok(1)
    })
    .unwrap_or(2)
}
