//! CPU effect, binding and graphics configuration for the QR startup job.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::BlendPreset;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupSamplerAndBlend;
use sv_effects::startup_effect_db::name_hash;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "qr_code";
const EFFECT_KEY: u32 = 0x7edc_58cb;
const DRAW_KEY: u32 = 0x8602_3e32;
const LEGACY_POINTERS: [usize; 2] = [0x0bf1_2f38, 0x0bf1_2f48];
const SELECTOR: usize = 0x0bf1_2f40;
const SEMANTICS: [(u8, u32, usize); 3] = [
    (0, 0xdb1d_17cf, 0x0bf1_2f50),
    (0, 0xa342_903f, 0x0bf1_2f52),
    (3, 0x5eb5_e655, 0x0bf1_2f54),
];

#[derive(Debug, Eq, PartialEq)]
struct QrRecipe {
    stages: [StageId; 2],
    pass: Range<usize>,
    side_record: Range<usize>,
    // The full-screen pass has no vertex declaration. Keep the engine
    // primitive/option word and attachment bytes for the draw consumer.
    engine_flags: u16,
    attachments: [u8; 9],
    blend: BlendPreset,
    depth: DepthOnlyState,
    raster: RasterPreset,
}

struct QrEffect {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    _readiness: Arc<EffectReadiness>,
    _parameters: Range<usize>,
    _declarations: [Option<Range<usize>>; SEMANTICS.len()],
    _recipe: QrRecipe,
    semantics: [Option<SemanticId>; SEMANTICS.len()],
    draw_selector: u8,
}

// The stock QR resource teardown releases images and rotating buffer children.
// The effect and configuration are borrowed from process-lifetime caches.
static QR_EFFECT: Mutex<Option<QrEffect>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_qr_effect_native: AtomicU8 = AtomicU8::new(0);

/// 0 replays the original lookup, 1 admits the independent resource prefix,
/// and 2 diagnoses a rejected native input. The bridge performs the original
/// CPU TLS scope decrement on 1, before rejoining the first allocation.
///
/// # Safety
/// Only the opcode-checked QR initializer at ELF 0x03023698 may call this
/// with the relocated pinned image and its writable CPU publication fields.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_qr_effect(image: *mut u8) -> u32 {
    effect_bridge_result("startup QR effect", || {
        ensure!(!image.is_null(), "missing guarded QR image");
        if unsafe { image.add(LEGACY_POINTERS[0]).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let configuration = unsafe { image.add(LEGACY_POINTERS[1]).cast::<usize>().read_unaligned() };
        if configuration != 0 {
            sv_core::startup_guard_log::observe_once("QR legacy configuration", configuration as u64, || {
                format!("QR configuration already holds {configuration:#x}; native effect declared")
            });
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut slot = QR_EFFECT.lock().ok().context("QR effect lock poisoned")?;
        if slot.as_ref().is_some_and(|owner| image.addr() != owner.image || !Arc::ptr_eq(&full, &owner.catalog)) {
            sv_core::startup_guard_log::observe_once("QR catalog generation", 0, || {
                "QR effect re-declared under a new catalog; native owner rebuilt".into()
            });
            *slot = None;
        }
        if slot.is_none() {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let effect = readiness.effect(EFFECT_NAME).context("missing mounted QR effect")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[0])
                    && name_hash(&bytes[effect.name.clone()]) == EFFECT_KEY,
                "QR effect identity changed"
            );
            let record = catalog.effect(EFFECT_NAME).context("missing QR effect record")?;
            // Stock warms the base pass of the existing byte at 03023713,
            // then scans for the draw hash and overwrites that byte at 0302377B.
            let incoming = unsafe { image.add(SELECTOR).read() };
            let pass = effect.pass(usize::from(incoming), 0).context("QR warmup selector has no base pass")?;
            let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = pass.stages else {
                anyhow::bail!("QR warmup requires a graphics stage pair");
            };
            let [None, Some(side), None, None] = pass.side_indices else {
                anyhow::bail!("QR warmup side-record selection changed");
            };
            let SideSource::Inline(side_record) = &effect.side_records[usize::from(side)] else {
                anyhow::bail!("QR warmup side record is not local to the mounted effect");
            };
            let recipe = QrRecipe {
                stages: [vertex, fragment],
                pass: pass.record.clone(),
                side_record: side_record.clone(),
                engine_flags: 0x0400,
                attachments: [0x1c, 0, 0, 0, 0, 0, 0, 0, 0],
                blend: StartupSamplerAndBlend::new().blends[1],
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
                raster: RETAIL_RASTER_DEFAULTS[0],
            };
            let draw_selector = effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == DRAW_KEY)
                .map_or(0xff, |row| row.ordinal as u8);
            let semantics = SEMANTICS.map(|(class, hash, _)| full.semantics().lookup(class, hash));
            let declarations = SEMANTICS.map(|(class, hash, _)| {
                record.semantic_declarations.iter().flatten().find_map(|declaration| {
                    (declaration.class == class && declaration.hash == hash)
                        .then(|| declaration.record.clone())
                })
            });
            let parameters = record.parameters.clone();
            eprintln!(
                "SkylineVice retained mounted QR effect {}, warmup selector {incoming}, draw selector {draw_selector}, stages {:?}, semantics {:04x?}",
                effect.ordinal, recipe.stages, semantics.map(|id| id.map_or(0, SemanticId::value))
            );
            *slot = Some(QrEffect {
                image: image.addr(),
                catalog: full,
                _readiness: readiness,
                _parameters: parameters,
                _declarations: declarations,
                _recipe: recipe,
                semantics,
                draw_selector,
            });
        }
        let owner = slot.as_ref().context("missing retained QR effect")?;
        unsafe { image.add(SELECTOR).write(owner.draw_selector) };
        for ((_, _, destination), id) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe { image.add(destination).cast::<u16>().write_unaligned(id.map_or(0, SemanticId::value)) };
        }
        skylinevice_startup_qr_effect_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
