//! Mode-two weathering declaration and fixed-state bank at ELF 0x064D2B11.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use crate::startup_map_states::{MapColorKey, MapDepthStencilKey};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_ui_draw::UiRetailRaster;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "weathering";
const EFFECT_HASH: u32 = 0x4e39_b2c1;
const VOLUME_HASH: u32 = 0xe71b_0d34;
const VOLUME_SEMANTIC: u32 = 0x6ca6_5d30;
static LEGACY_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ArenaAttachGlobal481") + 0x10000);
static VOLUME_SELECTOR: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| (*LEGACY_EFFECT) + 8);
static SEMANTIC_ID: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| (*LEGACY_EFFECT) + 10);

const fn raster(cull: u8) -> UiRetailRaster {
    UiRetailRaster([3, cull, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0])
}

const fn depth(compare: u8) -> MapDepthStencilKey {
    MapDepthStencilKey::from_engine_bytes([
        1, 0, compare, 1, 0x40, 0, 1, 1, 1, 6, 1, 1, 1, 6, 0, 1, 0, 0, 0, 0, 0, 0, 1, 1,
    ])
}

const fn color(operation: u8) -> MapColorKey {
    MapColorKey::from_engine_bytes([
        0, 1, 0, 0, 1, 2, 2, operation, 2, 1, 1, 2, 0, 2, 1, 1, 2, 1, 1, 15, 0, 2, 1, 1, 2, 1, 1,
        15, 0, 2, 1, 1, 2, 1, 1, 15, 0, 2, 1, 1, 2, 1, 1, 15, 0, 2, 1, 1, 2, 1, 1, 15, 0, 2, 1, 1,
        2, 1, 1, 15, 0, 2, 1, 1, 2, 1, 1, 15,
    ])
}

#[allow(dead_code)] // Typed keys are consumed by the separately admitted weathering draw.
pub(crate) struct Weathering {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selector: u8,
    pub(crate) semantic: Option<SemanticId>,
    // Stock intern order within each state family.
    pub(crate) raster: [UiRetailRaster; 2],
    pub(crate) depth_stencil: [MapDepthStencilKey; 2],
    pub(crate) color: [MapColorKey; 2],
}

static WEATHERING: Mutex<Option<Arc<Weathering>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_weathering_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Engine-facing accessor for the native weathering draw.
pub(crate) fn weathering(image: usize) -> Result<Arc<Weathering>> {
    let state = WEATHERING.lock().ok().context("weathering lock poisoned")?;
    let owner = state.as_ref().context("missing weathering publication")?;
    ensure!(owner.image == image, "weathering image changed");
    Ok(Arc::clone(owner))
}

/// 0 replays the original mandatory lookup, 1 rejoins before the original
/// resource call at ELF 064D2CD0, and 2 diagnoses invalid native input.
///
/// # Safety
/// The byte-checked mode-two hook provides the mapped title image with its
/// original writable selector and semantic slots.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_weathering(image: *mut u8) -> u32 {
    effect_bridge_result("startup weathering", || {
        ensure!(!image.is_null(), "missing guarded weathering image");
        if unsafe { image.add(*LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut state = WEATHERING.lock().ok().context("weathering lock poisoned")?;
        if let Some(owner) = &*state {
            ensure!(
                owner.image == image.addr()
                    && std::ptr::eq(owner.readiness.catalog(), full.effect_catalogs()[1]),
                "weathering generation changed before retirement"
            );
        } else {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let catalog = readiness.catalog();
            let effect = readiness.effect(EFFECT_NAME).context("missing weathering readiness")?;
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[effect.name.clone()]) == EFFECT_HASH,
                "unexpected mounted weathering identity"
            );
            let selector = effect.techniques.iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == VOLUME_HASH)
                .map_or(0xff, |row| row.ordinal as u8);
            if selector != 0xff {
                let pass = effect.pass(usize::from(selector), 0).context("missing weathering pass")?;
                ensure!(matches!(pass.stages, PassStages::Graphics { .. }), "weathering volume is not graphics");
            }
            let semantic = full.semantics().lookup(3, VOLUME_SEMANTIC);
            eprintln!(
                "SkylineVice retained weathering effect {}, volume selector {selector}, semantic {:04x}",
                effect.ordinal, semantic.map_or(0, SemanticId::value)
            );
            *state = Some(Arc::new(Weathering {
                image: image.addr(),
                readiness,
                selector,
                semantic,
                raster: [raster(3), raster(2)],
                depth_stencil: [depth(7), depth(4)],
                color: [color(5), color(4)],
            }));
        }
        let owner = state.as_ref().context("missing weathering owner")?;
        unsafe {
            image.add(*VOLUME_SELECTOR).write(owner.selector);
            image.add(*SEMANTIC_ID).cast::<u16>()
                .write_unaligned(owner.semantic.map_or(0, SemanticId::value));
        }
        skylinevice_startup_weathering_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Retire the typed declaration at the original 03FDC4AE reset.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_weathering(image: usize) -> u32 {
    effect_bridge_result("retire startup weathering", || {
        let mut state = WEATHERING.lock().ok().context("weathering lock poisoned")?;
        if let Some(owner) = &*state {
            ensure!(owner.image == image, "weathering retirement image changed");
            skylinevice_startup_weathering_native.store(0, Ordering::Release);
            *state = None;
        }
        Ok(1)
    })
    .unwrap_or(2)
}
