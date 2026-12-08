//! CPU declaration for the LOD-light startup cache at ELF 0x02532233.

use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_effects::startup_effect_semantics::SemanticId;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "lod_lights";
const LEGACY_EFFECT_RVA: usize = 0x0b5f_ab80;
const SELECTOR_RVA: usize = LEGACY_EFFECT_RVA + 8;
const SELECTOR_HASHES: [u32; 3] = [0x2a84_b4a0, 0x10e6_9421, 0xb85c_68b5];
const SEMANTICS: [(u8, u32, usize); 16] = [
    (0, 0x5a9e_944e, 0x0b9b_4430),
    (3, 0x5668_d8e2, 0x0b9b_4432),
    (0, 0x6734_36e0, 0x0b9b_442c),
    (3, 0xbaec_9e18, 0x0b9b_442e),
    (0, 0x126d_12ee, 0x0b9b_4434),
    (3, 0x4812_52e0, 0x0b9b_4436),
    (0, 0x5c68_9c8b, 0x0b9b_4438),
    (3, 0xaa40_8683, 0x0b9b_443a),
    (0, 0xaf05_90ba, 0x0b9b_4428),
    (0, 0xf4fd_f479, 0x0b9d_2748),
    (1, 0xb93e_c74e, 0x0b9b_4442),
    (1, 0x06ba_a818, 0x0b9b_4444),
    (1, 0x0763_218d, 0x0b9b_4446),
    (0, 0xcd7f_345e, 0x0b9b_443c),
    (0, 0x1b90_c242, 0x0b9b_443e),
    (3, 0xd3d1_1f31, 0x0b9b_4440),
];

#[allow(dead_code)] // Retained by the CPU recipe cache and later LOD-light consumers.
pub(crate) struct LodLightsInputs {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selectors: [u8; SELECTOR_HASHES.len()],
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
    pub(crate) declarations: [Option<Range<usize>>; SEMANTICS.len()],
    pub(crate) parameters: Range<usize>,
}

// The original borrows its declaration from the FXDB for the renderer lifetime.
// The 063C6366 reset clears the recipe-ready byte only. An ordinary reinit
// republishes these scalars from the same immutable catalog generation.
static LOD_LIGHTS: Mutex<Option<Arc<LodLightsInputs>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_lod_lights_effect_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Used by the separately linked LOD-light recipe producer.
pub(crate) fn lod_lights_inputs(image: usize) -> Result<Arc<LodLightsInputs>> {
    let active = LOD_LIGHTS
        .lock()
        .ok()
        .context("LOD-light effect lock poisoned")?;
    let owner = active
        .as_ref()
        .context("missing LOD-light effect publication")?;
    ensure!(owner.image == image, "LOD-light image changed");
    Ok(Arc::clone(owner))
}

impl LodLightsInputs {
    fn prepare(image: usize, generation: Arc<FullEffectCatalog>) -> Result<Self> {
        let readiness = generation.prepare_effect(EFFECT_NAME)?;
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing LOD-light readiness")?;
        let catalog = readiness.catalog();
        let bytes = catalog.bytes();
        ensure!(
            std::ptr::eq(catalog, generation.effect_catalogs()[1])
                && name_hash(&bytes[effect.name.clone()]) == SELECTOR_HASHES[0],
            "LOD-light mounted identity changed"
        );
        let selectors = SELECTOR_HASHES.map(|hash| {
            effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                .map_or(0xff, |row| row.ordinal as u8)
        });
        let record = catalog
            .effect(EFFECT_NAME)
            .context("missing LOD-light catalog record")?;
        let declarations = SEMANTICS.map(|(class, hash, _)| {
            record
                .semantic_declarations
                .iter()
                .flatten()
                .find_map(|declaration| {
                    (declaration.class == class && declaration.hash == hash)
                        .then(|| declaration.record.clone())
                })
        });
        let semantics =
            SEMANTICS.map(|(class, hash, _)| generation.semantics().lookup(class, hash));
        let parameters = record.parameters.clone();
        eprintln!(
            "SkylineVice retained LOD-light effect {}, selectors {selectors:?}, semantics {:04x?}",
            effect.ordinal,
            semantics.map(|id| id.map_or(0, SemanticId::value))
        );
        Ok(Self {
            image,
            generation,
            readiness,
            selectors,
            semantics,
            declarations,
            parameters,
        })
    }
}

/// 0 replays the mandatory original name lookup. 1 rejoins ELF 025322AA
/// with DL restored by the caller from PE RVA 0B5FAB8A. 2 diagnoses invalid input.
///
/// # Safety
/// Only the byte-checked hook at ELF 02532233 supplies the mapped title image
/// and its original writable publication cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lod_lights_effect(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup LOD-light effect", || {
        ensure!(!image.is_null(), "missing guarded LOD-light image");
        if unsafe {
            image
                .add(LEGACY_EFFECT_RVA)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut active = LOD_LIGHTS
            .lock()
            .ok()
            .context("LOD-light effect lock poisoned")?;
        let owner = match &*active {
            Some(owner) if owner.image == image.addr() && Arc::ptr_eq(&owner.generation, &generation) => {
                Arc::clone(owner)
            }
            previous => {
                if previous.is_some() {
                    sv_core::startup_guard_log::observe_once("LOD-light effect generation", 0, || {
                        "LOD-light effect re-declared under a new generation; native owner rebuilt".into()
                    });
                }
                Arc::new(LodLightsInputs::prepare(image.addr(), generation)?)
            }
        };
        let image = image.cast_mut();
        for ((_, _, rva), id) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe {
                image
                    .add(rva)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value))
            };
        }
        for (index, selector) in owner.selectors.into_iter().enumerate() {
            unsafe { image.add(SELECTOR_RVA + index).write(selector) };
        }
        *active = Some(owner);
        skylinevice_startup_lod_lights_effect_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
