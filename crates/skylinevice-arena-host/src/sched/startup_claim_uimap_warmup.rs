//! CPU state and recipe caches of the 73A85C02 uiMap callback.

use super::{Color, Depth, FOG_DEPTH, FixedState, MapWarmupCache, RETAIL_RASTER_DEFAULTS};
use super::{effect_bridge_result, registered_vertex};
use crate::startup_claim_uimap::{claim_uimap_inputs, skylinevice_startup_claim_uimap_native};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_vk_map_state_keys::{MapColorKey, MapDepthStencilKey};
use anyhow::{Context, ensure};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

const AREA_DRAW: u8 = 20;
const COLOR_SLOTS: [usize; 9] = [0, 2, 2, 3, 2, 2, 4, 5, 5];

struct UiMapStates {
    image: usize,
    catalog: Arc<EffectReadiness>,
    colors: [MapColorKey; 7],
    depth_stencils: [MapDepthStencilKey; 5],
    // The second and last colors, last three stencil states and raster
    // result are interned even though the caller drops their IDs.
    _raster: [u8; 16],
    recipes: Option<MapWarmupCache>,
}

static UI_MAP: Mutex<Option<UiMapStates>> = Mutex::new(None);

fn color_keys() -> [MapColorKey; 7] {
    // Target zero evolves through the 8 calls at 02F32D26..DE7.
    // One call repeats the alpha-only color and the other 7 targets are
    // unchanged throughout. The final zero-mask identity is retained.
    let first_targets = [
        [1, 5, 6, 1, 5, 6, 1, 7],
        [1, 5, 6, 1, 2, 2, 5, 15],
        [1, 2, 1, 1, 2, 1, 1, 8],
        [1, 5, 6, 1, 5, 6, 1, 15],
        [1, 2, 2, 5, 2, 2, 5, 15],
        [1, 2, 2, 4, 2, 2, 4, 15],
        [1, 2, 2, 4, 2, 2, 4, 0],
    ];
    first_targets.map(|target| {
        let mut key = [0; 68];
        for row in key[4..].chunks_exact_mut(8) {
            row.copy_from_slice(&[0, 2, 1, 1, 2, 1, 1, 15]);
        }
        key[4..12].copy_from_slice(&target);
        MapColorKey::from_engine_bytes(key)
    })
}

fn depth_stencil_keys() -> [MapDepthStencilKey; 5] {
    // 02F32E1A, E3F, E66, E78 and E8C. The last call changes only the
    // front face. Keep the two face descriptions distinct in that key.
    let mut key = [
        0, 0, 1, 0, 0xff, 0xff, 1, 1, 1, 8, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
    ];
    let first = MapDepthStencilKey::from_engine_bytes(key);
    key[3..6].copy_from_slice(&[0xff, 1, 0xff]);
    key[8..10].copy_from_slice(&[3, 6]);
    key.copy_within(6..10, 10);
    let second = MapDepthStencilKey::from_engine_bytes(key);
    key[..6].copy_from_slice(&[1, 0, 7, 1, 15, 15]);
    key[8..10].copy_from_slice(&[7, 8]);
    key.copy_within(6..10, 10);
    let third = MapDepthStencilKey::from_engine_bytes(key);
    key[8] = 8;
    key.copy_within(6..10, 10);
    let fourth = MapDepthStencilKey::from_engine_bytes(key);
    key[8..10].copy_from_slice(&[7, 3]);
    [
        first,
        second,
        third,
        fourth,
        MapDepthStencilKey::from_engine_bytes(key),
    ]
}

/// 0 runs the original state block, 1 resumes at 02F32EB5, 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 02F32CFE supplies the mapped title image
/// after the original or native uiMap declaration.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_claim_uimap_states(image: *const u8) -> u32 {
    effect_bridge_result("uiMap area fixed state", || {
        ensure!(!image.is_null(), "missing claim uiMap image");
        if skylinevice_startup_claim_uimap_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let inputs = claim_uimap_inputs(image.addr())?;
        let mut owner = UI_MAP
            .lock()
            .ok()
            .context("claim uiMap state lock poisoned")?;
        if let Some(old) = &*owner {
            ensure!(
                old.image == image.addr() && Arc::ptr_eq(&old.catalog, &inputs.readiness),
                "claim uiMap state generation changed"
            );
            return Ok(1);
        }
        let colors = color_keys();
        ensure!(
            colors.iter().all(|color| color.attachment(0).is_some()),
            "claim uiMap color decode failed"
        );
        *owner = Some(UiMapStates {
            image: image.addr(),
            catalog: inputs.readiness,
            colors,
            depth_stencils: depth_stencil_keys(),
            _raster: [2, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0],
            recipes: None,
        });
        eprintln!(
            "SkylineVice retained seven uiMap color keys, five stencil keys and one raster key"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 runs the original cache routine, 1 returns to the original parent, 2 guards.
///
/// # Safety
/// Only the byte-checked tail entry at ELF 0252F120 can pass the title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_claim_uimap_recipes(image: *const u8) -> u32 {
    effect_bridge_result("uiMap area recipe warmup", || {
        ensure!(!image.is_null(), "missing claim uiMap image");
        if skylinevice_startup_claim_uimap_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let inputs = claim_uimap_inputs(image.addr())?;
        let mut owner = UI_MAP
            .lock()
            .ok()
            .context("claim uiMap state lock poisoned")?;
        let owner = owner
            .as_mut()
            .context("missing earlier claim uiMap state")?;
        ensure!(
            owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &inputs.readiness),
            "claim uiMap warmup generation changed"
        );
        if owner.recipes.is_some() {
            return Ok(1);
        }

        ensure!(
            inputs.selectors[0] == AREA_DRAW,
            "uiMap Area_Draw selector changed"
        );
        let effect = owner
            .catalog
            .effect("uiMap")
            .context("missing mounted uiMap")?;
        let technique = owner
            .catalog
            .technique(effect, "Area_Draw")
            .context("missing mounted Area_Draw")?;
        ensure!(
            effect.ordinal == 827
                && technique.ordinal == usize::from(AREA_DRAW)
                && technique.passes == (27..32)
                && effect.passes[technique.passes.clone()]
                    .iter()
                    .all(|pass| matches!(
                        pass.stages,
                        PassStages::Graphics {
                            fragment: Some(_),
                            ..
                        }
                    )),
            "mounted uiMap Area_Draw passes changed"
        );
        let declaration = registered_vertex()?;
        let states: [FixedState; 18] = std::array::from_fn(|slot| {
            FixedState {
                color: Color::Map(owner.colors[COLOR_SLOTS[slot % COLOR_SLOTS.len()]]),
                // 0252F160 uses 0E769474 first, then 0252F271 switches to 0E769472.
                depth: Depth::Map(
                    owner.depth_stencils[if slot < COLOR_SLOTS.len() { 1 } else { 0 }],
                ),
                raster: RETAIL_RASTER_DEFAULTS[0],
            }
        });
        let mut cache = MapWarmupCache::default();
        cache.warm_effect(
            &owner.catalog,
            "uiMap",
            &[Some(AREA_DRAW)],
            0,
            Some(declaration),
            &[FOG_DEPTH],
            &states,
        )?;
        ensure!(
            cache.recipes.len() == 50,
            "uiMap Area_Draw warmup matrix changed"
        );
        eprintln!(
            "SkylineVice interned {} uiMap Area_Draw CPU configurations",
            cache.recipes.len()
        );
        owner.recipes = Some(cache);
        Ok(1)
    })
    .unwrap_or(2)
}
