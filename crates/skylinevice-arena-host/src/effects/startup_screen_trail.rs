//! Row 179 ScreenTrail declaration and the shared graphics recipe callback.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_effect_semantics::SemanticId;
use crate::startup_map_states::MapDepthStencilKey;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_ui_draw::UiRetailRaster;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const EFFECT_NAME: &str = "ScreenTrail";
const EFFECT_HASH: u32 = 0x172a_f30b;
const STOCK_EFFECT: usize = 0x0bf1_f060;
const STOCK_SELECTOR: usize = STOCK_EFFECT + 8;
const STOCK_CONFIGURATION: usize = STOCK_EFFECT + 0x10;
const SEMANTICS: [(u8, u32, usize); 3] = [
    (3, 0x1940_0f9e, STOCK_EFFECT + 14),
    (0, 0xcb04_246c, STOCK_EFFECT + 10),
    (0, 0x1826_5826, STOCK_EFFECT + 12),
];

#[allow(dead_code)] // Fixed-state inputs retained for the selected ScreenTrail render path.
pub(crate) struct ScreenTrailRecipe {
    pub(crate) pass: usize,
    pub(crate) vertex: StageId,
    pub(crate) fragment: StageId,
    pub(crate) depth_stencil: MapDepthStencilKey,
    pub(crate) raster: UiRetailRaster,
    pub(crate) color_write_slots: u8,
    pub(crate) flags: u16,
    pub(crate) attachment_code: u8,
}

#[allow(dead_code)] // Borrowed by the matching native frame producer.
pub(crate) struct ScreenTrail {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selector: u8,
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
    pub(crate) recipe: OnceLock<Option<ScreenTrailRecipe>>,
}

static OWNER: Mutex<Option<Arc<ScreenTrail>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_screen_trail_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Consumers take an owned reference across use and retirement.
pub(crate) fn screen_trail(image: usize) -> Result<Option<Arc<ScreenTrail>>> {
    let active = OWNER
        .lock()
        .ok()
        .context("ScreenTrail owner lock poisoned")?;
    let Some(owner) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "ScreenTrail image changed");
    Ok(Some(Arc::clone(owner)))
}

unsafe fn read<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

// Same numeric index probe as the mandatory original lookup. A stock member
// hit keeps the original owner's setup and failure behavior.
unsafe fn stock_contains_screen_trail(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let mut hash = (EFFECT_HASH ^ (EFFECT_HASH >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut index = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { read::<u32>(rows, index as usize * 8) } {
            EFFECT_HASH => return Ok(true),
            0 => return Ok(false),
            _ => index = (index + 1) & (capacity - 1),
        }
    }
    Ok(false)
}

/// 0 replays the mandatory original lookup. 1 uses the original scope pop
/// and rejoins at ELF 029932C0. 2 diagnoses invalid preparation.
///
/// # Safety
/// The byte-checked hook at ELF 0299322F supplies the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_screen_trail(image: *mut u8) -> u32 {
    effect_bridge_result("startup ScreenTrail", || {
        ensure!(!image.is_null(), "missing ScreenTrail mapped image");
        let mut active = OWNER.lock().ok().context("ScreenTrail owner lock poisoned")?;
        if unsafe { read::<usize>(image, STOCK_EFFECT) != 0 || stock_contains_screen_trail(image)? } {
            ensure!(active.is_none(), "conflicting stock and native ScreenTrail owners");
            return Ok(0);
        }
        let Ok(full) = full_effects() else {
            ensure!(active.is_none(), "missing active ScreenTrail catalog");
            return Ok(0);
        };
        if !full.contains_effect(EFFECT_NAME) {
            ensure!(active.is_none(), "mounted ScreenTrail declaration disappeared");
            return Ok(0);
        }
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr() && std::ptr::eq(owner.readiness.catalog(), full.effect_catalogs()[1]),
                "ScreenTrail generation changed before retirement"
            );
        } else {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let catalog = readiness.catalog();
            let effect = readiness.effect(EFFECT_NAME).context("missing mounted ScreenTrail readiness")?;
            ensure!(std::ptr::eq(catalog, full.effect_catalogs()[1]), "unexpected ScreenTrail member");
            let selector = effect.techniques.iter()
                .find(|row| name_hash(&catalog.bytes()[row.name.clone()]) == EFFECT_HASH)
                .map_or(0xff, |row| row.ordinal as u8);
            let semantics = SEMANTICS.map(|(class, hash, _)| full.semantics().lookup(class, hash));
            eprintln!(
                "SkylineVice retained ScreenTrail effect {}, selector {selector:02x}, semantics {:04x?}",
                effect.ordinal, semantics.map(|id| id.map_or(0, SemanticId::value))
            );
            *active = Some(Arc::new(ScreenTrail {
                image: image.addr(), readiness, selector, semantics, recipe: OnceLock::new(),
            }));
        }
        let owner = active.as_ref().context("missing ScreenTrail owner")?;
        unsafe { image.add(STOCK_SELECTOR).write(owner.selector) };
        for ((_, _, offset), parameter) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe {
                image.add(offset).cast::<u16>()
                    .write_unaligned(parameter.map_or(0, SemanticId::value));
            }
        }
        skylinevice_startup_screen_trail_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 leaves the shared callback to the next owner or stock replay. 1 resumes
/// at ELF 062B51C6 after retaining this descriptor's CPU key. 2 diagnoses
/// unexpected state.
///
/// # Safety
/// ELF 062B5185 supplies the mapped image and the original RDI descriptor.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_screen_trail_recipe(
    image: *const u8,
    descriptor: usize,
) -> u32 {
    effect_bridge_result("startup ScreenTrail recipe", || {
        ensure!(!image.is_null(), "missing ScreenTrail recipe image");
        if descriptor != image.addr() + STOCK_EFFECT {
            return Ok(0);
        }
        let Some(owner) = screen_trail(image.addr())? else {
            return Ok(0);
        };
        ensure!(
            unsafe {
                read::<usize>(image, STOCK_EFFECT) == 0
                    && read::<usize>(image, STOCK_CONFIGURATION) == 0
            },
            "unexpected stock ScreenTrail recipe"
        );
        if owner.recipe.get().is_none() {
            ensure!(
                owner.selector != 0xff,
                "ScreenTrail recipe requires its technique"
            );
            let effect = owner
                .readiness
                .effect(EFFECT_NAME)
                .context("missing ScreenTrail recipe effect")?;
            let pass = effect
                .pass(usize::from(owner.selector), 0)
                .context("missing ScreenTrail base pass")?;
            let recipe = match pass.stages {
                PassStages::Graphics {
                    vertex,
                    fragment: Some(fragment),
                    ..
                } => Some(ScreenTrailRecipe {
                    pass: pass.ordinal,
                    vertex,
                    fragment,
                    // Stock IDs at E7BB7C0, E7691C6 and E7693F0.
                    depth_stencil: MapDepthStencilKey::from_engine_bytes([
                        0, 0, 8, 0, 255, 255, 1, 1, 1, 8, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
                    ]),
                    raster: UiRetailRaster([3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
                    color_write_slots: 0xff,
                    flags: 0x0400,
                    attachment_code: 0x0a,
                }),
                // The original cache skips when its linked graphics pass or fragment is null.
                _ => None,
            };
            let _ = owner.recipe.set(recipe);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// Retire the borrowed declaration and recipe before replaying the stock
/// owner teardown or quiescent globals reset.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_screen_trail(image: usize) -> u32 {
    effect_bridge_result("retire startup ScreenTrail", || {
        let mut active = OWNER
            .lock()
            .ok()
            .context("ScreenTrail owner lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(owner.image == image, "ScreenTrail retirement image changed");
        skylinevice_startup_screen_trail_native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
