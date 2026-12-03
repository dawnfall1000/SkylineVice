//! The UI area worker's distinct publication of the mounted map effect.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_map_effects::{MapEffect, map_effect};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_catalog_access::full_effects;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const LEGACY_EFFECT: usize = 0x0e77_9458;
const SELECTORS: [(usize, u32); 3] = [
    (0x0e77_9476, 0x0a79_c2e3), // Area_Draw
    (0x0e77_9477, 0x9f94_82c1), // Area_Draw_Composite
    (0x0e77_9478, 0x533e_fd04), // Area_Reveal
];
const SEMANTICS: [(usize, u8, u32); 4] = [
    (0x0e77_9480, 3, 0x3963_dcf7),
    (0x0e77_947a, 0, 0x223a_f47f),
    (0x0e77_947c, 0, 0x8d13_681c),
    (0x0e77_947e, 0, 0x2130_362c),
];

#[derive(Clone)]
#[allow(dead_code)] // Fixed-state warmup and later area draws retain these inputs.
pub(crate) struct ClaimUiMapInputs {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selectors: [u8; SELECTORS.len()],
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
    pub(crate) declarations: [Option<Range<usize>>; SEMANTICS.len()],
    pub(crate) parameters: Range<usize>,
}

// ELF 0E769458 has a single publisher and the original draw and warmup
// readers borrow it for the renderer lifetime. This publication has no
// per-frame lease or separate effect allocation.
static AREA_MAP: Mutex<Option<ClaimUiMapInputs>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_claim_uimap_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(crate) fn claim_uimap_inputs(image: usize) -> Result<ClaimUiMapInputs> {
    let active = AREA_MAP.lock().ok().context("area map lock poisoned")?;
    let owner = active.as_ref().context("missing area map publication")?;
    ensure!(owner.image == image, "area map image changed");
    Ok(owner.clone())
}

/// 0 replays the mandatory original lookup, 1 continues at ELF 02F32CFE
/// with the area selectors and semantics published, and 2 diagnoses invalid
/// native input. The original effect pointer stays reserved.
///
/// # Safety
/// Only the byte-checked hook at ELF 02F32C29 supplies the mapped title image
/// with its original writable publication cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_claim_uimap(image: *const u8) -> u32 {
    effect_bridge_result("startup area uiMap", || {
        ensure!(!image.is_null(), "missing guarded area map image");
        if unsafe { image.add(LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect("uiMap") {
            return Ok(0);
        }
        let readiness = map_effect(MapEffect::UiMap)?;
        let mut active = AREA_MAP.lock().ok().context("area map lock poisoned")?;
        if let Some(owner) = &*active {
            ensure!(
                image.addr() == owner.image && Arc::ptr_eq(&readiness, &owner.readiness),
                "area map effect generation changed"
            );
        } else {
            let effect = readiness.effect("uiMap").context("missing shared uiMap readiness")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[effect.name.clone()]) == 0x623c_963e,
                "area map effect identity changed"
            );
            let record = catalog.effect("uiMap").context("missing mounted uiMap record")?;
            let selectors = SELECTORS.map(|(_, hash)| {
                effect.techniques.iter()
                    .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .map_or(0xff, |row| row.ordinal as u8)
            });
            let semantics = SEMANTICS.map(|(_, class, hash)| full.semantics().lookup(class, hash));
            let declarations = SEMANTICS.map(|(_, class, hash)| {
                record.semantic_declarations.iter().flatten().find_map(|declaration| {
                    (declaration.class == class && declaration.hash == hash)
                        .then(|| declaration.record.clone())
                })
            });
            let parameters = record.parameters.clone();
            eprintln!(
                "SkylineVice retained area uiMap effect {}, selectors {selectors:?}, semantics {:04x?}",
                effect.ordinal, semantics.map(|id| id.map_or(0, SemanticId::value))
            );
            *active = Some(ClaimUiMapInputs {
                image: image.addr(),
                readiness,
                selectors,
                semantics,
                declarations,
                parameters,
            });
        }
        let owner = active.as_ref().context("missing area map owner")?;
        let image = image.cast_mut();
        for ((rva, _), selector) in SELECTORS.into_iter().zip(owner.selectors) {
            unsafe { image.add(rva).write(selector) };
        }
        for ((rva, _, _), id) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe { image.add(rva).cast::<u16>().write_unaligned(id.map_or(0, SemanticId::value)) };
        }
        skylinevice_startup_claim_uimap_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
