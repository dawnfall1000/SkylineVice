//! CPU effect and first-pass stage cache for retail texture compression.

#[path = "startup_texture_compression_dispatch.rs"]
pub(crate) mod dispatch;

use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, Ordering};

#[unsafe(no_mangle)]
pub static skylinevice_startup_texture_compression_native: AtomicU8 = AtomicU8::new(0);

const EFFECT_KEY: u32 = 0xb4dd_c514;
const EFFECT_NAME: &str = "texturecompression";
static FULL_READY_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000);
const RECIPE_KEYS: [u32; 5] = [
    0xa628_663d,
    0x23d9_adf5,
    0x5a58_7671,
    0x5e44_0dd6,
    0x9945_378c,
];
// Stock store order. The BC1 fast slot is physically last.
fn stock_stage_rvas() -> [usize; 5] {
    [
        sv_core::sym!("RetailTextureCompressionBc1ComputeStage") + 0x10000,
        sv_core::sym!("RetailTextureCompressionFastBc1ComputeStage") + 0x10000,
        sv_core::sym!("RetailTextureCompressionFormatOneComputeStage") + 0x10000,
        sv_core::sym!("RetailTextureCompressionFormatTwoComputeStage") + 0x10000,
        sv_core::sym!("RetailTextureCompressionFormatThreeComputeStage") + 0x10000,
    ]
}
const SEMANTIC_COUNT: usize = 4;
static SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); SEMANTIC_COUNT]> = std::sync::LazyLock::new(|| [
    (0, 0x95b0_f957, sv_core::sym!("RetailTextureCompressionSemantic95B0F957") + 0x10000),
    (1, 0xb39d_d399, sv_core::sym!("RetailTextureCompressionSemanticB39DD399") + 0x10000),
    (1, 0x66f8_02af, sv_core::sym!("RetailTextureCompressionSemantic66F802AF") + 0x10000),
    (3, 0x8aba_771b, sv_core::sym!("RetailTextureCompressionSemantic8ABA771B") + 0x10000),
]);

#[derive(Clone, Copy, Debug)]
struct StageReference {
    selector: u8,
    pass: usize,
    stage: StageId,
}

struct TextureCompressionCache {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    stages: [Option<StageReference>; RECIPE_KEYS.len()],
    semantics: [u16; SEMANTIC_COUNT],
}

static CACHE: Mutex<Option<TextureCompressionCache>> = Mutex::new(None);

fn select_first_pass(readiness: &EffectReadiness, key: u32) -> Result<Option<StageReference>> {
    let effect = readiness
        .effect(EFFECT_NAME)
        .context("missing linked compression effect")?;
    let bytes = readiness.catalog().bytes();
    let Some(technique) = effect
        .techniques
        .iter()
        .find(|row| name_hash(&bytes[row.name.clone()]) == key)
    else {
        return Ok(None);
    };
    // Retail compares SIL to FF and zero-extends SIL before loading the
    // technique word. Its first pass supplies byte 5 to the compute array.
    let selector = technique.ordinal as u8;
    if selector == u8::MAX {
        return Ok(None);
    }
    let pass = effect
        .pass(usize::from(selector), 0)
        .context("missing compression technique first pass")?;
    let PassStages::Compute(stage) = pass.stages else {
        return Ok(None); // A graphics pass has no compute selector.
    };
    Ok(Some(StageReference {
        selector,
        pass: pass.ordinal,
        stage,
    }))
}

/// 0 replays the original producer, 1 rejoins the enclosing job's success
/// epilogue, and 2 diagnoses invalid state or an unsupported catalog.
///
/// # Safety
/// Called only at the byte-checked ELF 0x0449DEB4 startup call. The original
/// job synchronization protects the mapped title globals through this call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_texture_compression(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup texture compression cache", || {
        ensure!(!image.is_null(), "missing compression title image");
        let full = full_effects()?;
        let ready = unsafe { image.add((*FULL_READY_RVA)).read() };
        if ready != 1 {
            sv_core::startup_guard_log::observe_once("compression full FXDB ready byte", u64::from(ready), || {
                format!("texture compression cache with the stock full-FXDB ready byte {ready}; the native catalog is mounted, continuing")
            });
        }
        let Some((ordinal, effect, source)) = full.effect_catalogs().into_iter()
            .find_map(|source| source.effect_by_hash(EFFECT_KEY).map(|(ordinal, effect)| (ordinal, effect, source)))
        else {
            return Ok(0);
        };
        ensure!(&source.bytes()[effect.name.clone()] == EFFECT_NAME.as_bytes(),
            "compression effect hash names an unexpected effect");
        for rva in stock_stage_rvas() {
            let stage = unsafe { image.add(rva).cast::<usize>().read_unaligned() };
            if stage != 0 {
                sv_core::startup_guard_log::observe_once("compression legacy stage", rva as u64, || {
                    format!("compression cache already has a legacy stage {stage:#x} at {rva:#x}; native cache published")
                });
            }
        }

        let mut slot = CACHE.lock().ok().context("compression owner lock poisoned")?;
        if slot.as_ref().is_some_and(|cache| cache.image != image.addr() || !Arc::ptr_eq(&cache.catalog, &full)) {
            sv_core::startup_guard_log::observe_once("compression catalog generation", 0, || {
                "texture compression cache prepared under a new catalog; rebuilt".into()
            });
            *slot = None;
        }
        if slot.is_none() {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let [a, b, c, d, e] = RECIPE_KEYS.map(|key| select_first_pass(&readiness, key));
            let stages = [a?, b?, c?, d?, e?];
            let semantics = SEMANTICS.map(|(class, hash, _)| {
                full.semantics().lookup(class, hash).map_or(0, |id| id.value())
            });
            let selectors = stages.map(|stage| stage.map(|slot| (slot.selector, slot.pass, slot.stage)));
            eprintln!("SkylineVice retained mounted {EFFECT_NAME} effect {ordinal}, first passes {selectors:?}, semantics {semantics:04x?}");
            *slot = Some(TextureCompressionCache { image: image.addr(), catalog: full, readiness, stages, semantics });
        }
        let cache = slot.as_ref().context("compression cache publication failed")?;
        for ((_, _, destination), id) in SEMANTICS.iter().copied().zip(cache.semantics) {
            unsafe { image.add(destination).cast::<u16>().write_unaligned(id) };
        }
        skylinevice_startup_texture_compression_native.store(1, Ordering::Release);
        // The guest stage cells stay cold. The typed cache retains their
        // identity without exposing guest shader or Vulkan handles.
        Ok(1)
    }).unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_texture_compression_is_native() -> bool {
    CACHE.lock().map_or(true, |owner| owner.is_some())
}

/// Resolve the same choice as ELF 0x03745F42. Hold the returned readiness
/// through deferred shader preparation and submission.
#[allow(dead_code)] // The stock compute producer is still guarded.
pub(crate) fn startup_texture_compression_stage(
    image: usize,
    format_selector: u32,
    fast_bc1: bool,
) -> Result<Option<(Arc<EffectReadiness>, StageId)>> {
    let index = match (format_selector, fast_bc1) {
        (0, false) => 0,
        (0, true) => 1,
        (1..=3, _) => format_selector as usize + 1,
        _ => anyhow::bail!("unsupported texture compression format selector {format_selector}"),
    };
    let cache = CACHE
        .lock()
        .ok()
        .context("compression owner lock poisoned")?;
    let cache = cache
        .as_ref()
        .filter(|owner| owner.image == image)
        .context("missing texture compression cache for this title image")?;
    Ok(cache.stages[index].map(|slot| (Arc::clone(&cache.readiness), slot.stage)))
}
