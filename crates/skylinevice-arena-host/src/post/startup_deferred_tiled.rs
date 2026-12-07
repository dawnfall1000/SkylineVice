//! Mounted declaration for the deferred_tiled prefix at ELF 0394BF58.

use crate::startup_deferred_declarations::{stock_cache_has_selected_key, technique_hashes};
use sv_effects::startup_effect_db::{Effect, EffectCatalog, name_hash};
use sv_effects::startup_effect_semantics::EffectSemantics;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const NAME: &str = "deferred_tiled";
static STOCK_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_DeferredTiledRoot") + 0x10000);
static SELECTORS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredTiledSelectors") + 0x10000);
const TECHNIQUES: [u32; 2] = [0x9d5e_c887, 0x92dc_077b];
static OWNER: Mutex<Option<Arc<DeferredTiled>>> = Mutex::new(None);

pub(crate) struct DeferredTiled {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    catalog: usize,
    ordinal: usize,
    selectors: [u8; 2],
}

impl DeferredTiled {
    pub(crate) fn effect(&self) -> (&EffectCatalog, &Effect) {
        let catalog = self.generation.effect_catalogs()[self.catalog];
        (catalog, &catalog.effects[self.ordinal])
    }

    pub(crate) fn selectors(&self) -> [u8; 2] {
        self.selectors
    }

    pub(crate) fn semantics(&self) -> &EffectSemantics {
        self.generation.semantics()
    }
}

pub(crate) fn deferred_tiled(image: usize) -> Result<Option<Arc<DeferredTiled>>> {
    let active = OWNER.lock().ok().context("deferred tiled owner poisoned")?;
    if let Some(owner) = active.as_ref() {
        ensure!(owner.image == image, "deferred tiled image changed");
    }
    Ok(active.clone())
}

/// # Safety
/// The byte-checked hook at ELF 0394BF58 passes the mapped retail image.
/// 0 replays the original mandatory lookup, 1 supplies the two selectors,
/// and 2 diagnoses invalid mounted metadata before the stock consumer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_deferred_tiled(image: *mut u8) -> u32 {
    effect_bridge_result("deferred tiled startup declaration", || {
        ensure!(!image.is_null(), "missing deferred tiled image");
        let mut active = OWNER.lock().ok().context("deferred tiled owner poisoned")?;
        if unsafe { image.add(*STOCK_ROOT).cast::<usize>().read_unaligned() } != 0
            || unsafe { stock_cache_has_selected_key(image, &[NAME])? }
        {
            *active = None;
            return Ok(0);
        }
        let Ok(generation) = full_effects() else {
            *active = None;
            return Ok(0);
        };
        let name_key = name_hash(NAME.as_bytes());
        let Some((catalog_index, ordinal, catalog, effect)) = generation
            .effect_catalogs()
            .into_iter()
            .enumerate()
            .find_map(|(index, catalog)| {
                let (ordinal, effect) = catalog.effect_by_hash(name_key)?;
                catalog.effect(NAME)?;
                Some((index, ordinal, catalog, effect))
            })
        else {
            *active = None;
            return Ok(0);
        };
        let hashes = technique_hashes(catalog, effect)?;
        let selectors = TECHNIQUES.map(|hash| {
            hashes
                .iter()
                .position(|&entry| entry == hash)
                .map_or(u8::MAX, |index| index as u8)
        });
        let owner = Arc::new(DeferredTiled {
            image: image.addr(),
            generation,
            catalog: catalog_index,
            ordinal,
            selectors,
        });
        unsafe {
            image
                .add(*SELECTORS)
                .cast::<[u8; 2]>()
                .write_unaligned(owner.selectors())
        };
        eprintln!(
            "SkylineVice retained deferred_tiled effect {ordinal}, selectors {selectors:02x?}"
        );
        *active = Some(owner);
        Ok(1)
    })
    .unwrap_or(2)
}
