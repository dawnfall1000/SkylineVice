//! CPU preparation for the row 181 silhouettelayer declaration at ELF 0699CB9E.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness};
use crate::startup_post_services::FullEffectCatalog;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "silhouettelayer";
const EFFECT_HASH: u32 = 0x79d1_4e7a;

// Selector storage order at 0C16B5E8..0C16B5EB. The lookup scans the second
// and third slots in reverse order. Configuration warmup uses storage order.
const SELECTOR_HASHES: [u32; 4] = [0x8602_3e32, 0xe5ea_a1b3, 0x6475_ff94, 0x5f69_1cf9];
const NO_TECHNIQUE: u8 = 0xff;
// The installer passes the PE image base, not an ELF-biased base. These
// globals are named in ELF space; only image-relative addressing needs the bias.
const ELF_TO_PE: usize = 0x1_0000;
const STOCK_EFFECT: usize = 0x0c16_b5e0;
const SELECTOR_BASE: usize = 0x0c16_b5e8;
const STOCK_WARMUP_READY: usize = 0x0bf0_5160;

static STARTUP_COLOR_MASK_ALL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StartupColorMaskAllStateId"));
static STARTUP_RASTER_PRESET_1: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MotionBlurSkylinevicePrepareStartupMotionBlurRecipesImageOperand1"));
const WATER_COLOR_ID: usize = 0x0c16_b64a;
const MAIN_DEPTH_ID: usize = 0x0c16_b644;
const WATER_DEPTH_ID: usize = 0x0c16_b646;

unsafe fn guest_cell<T>(image: *mut u8, elf_va: usize) -> *mut T {
    unsafe { image.add(ELF_TO_PE + elf_va).cast() }
}

// Descriptor bytes, before the stock fixed-state interners assign identities.
pub(crate) const DEPTH_STENCIL_WATER: [u8; 24] = [
    1, 1, 4, 1, 255, 255, 1, 1, 1, 8, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
];
pub(crate) const DEPTH_STENCIL_MAIN: [u8; 24] = {
    let mut key = DEPTH_STENCIL_WATER;
    key[2] = 7;
    key[8] = 3;
    key[12] = 3;
    key
};
pub(crate) const DRAW_RASTER: [u8; 16] = [3, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0];
pub(crate) const WATER_COLOR: [u8; 68] = {
    let slot = [0, 2, 1, 1, 2, 1, 1, 0];
    let mut key = [0; 68];
    let mut target = 0;
    while target < 8 {
        let mut byte = 0;
        while byte < slot.len() {
            key[4 + target * slot.len() + byte] = slot[byte];
            byte += 1;
        }
        target += 1;
    }
    key[4 + 3 * 8 + 7] = 15;
    key[4 + 4 * 8 + 7] = 15;
    key[4 + 5 * 8 + 7] = 15;
    key[4 + 6 * 8 + 7] = 15;
    key[4 + 7 * 8 + 7] = 15;
    key
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SilhouetteColor {
    StartupColorMaskAll,
    Water,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SilhouetteState {
    pub(crate) color: SilhouetteColor,
    pub(crate) depth_stencil: &'static [u8; 24],
}

pub(crate) struct SilhouetteWarmup<'a> {
    slot: usize,
    pub(crate) selector: u8,
    pub(crate) pass: &'a PassReadiness,
    pub(crate) state: SilhouetteState,
}

impl SilhouetteWarmup<'_> {
    /// Alternate configuration input tail at 0699CF37..0699CF5D. Raster is
    /// the startup preset 1 from 0E7691C2. The separate DRAW_RASTER state is
    /// interned at 0699CD19 and is not the raster used by these warmups.
    pub(crate) fn config_tail(
        &self,
        color_id: u16,
        depth_stencil_id: u16,
        startup_raster_preset_1: u8,
    ) -> [u8; 16] {
        let mut tail = [0; 16];
        tail[..2].copy_from_slice(&color_id.to_le_bytes());
        tail[2..4].copy_from_slice(&depth_stencil_id.to_le_bytes());
        tail[4] = startup_raster_preset_1;
        tail[5..7].copy_from_slice(&0x0400_u16.to_le_bytes());
        tail[7] = 10;
        tail[15] = 20;
        tail
    }
}

/// Retain this owner for the row's lifetime. Pass records borrow the readiness
/// and all stage/side records stay in the mounted generation that supplied it.
pub(crate) struct SilhouetteLayer {
    readiness: Arc<EffectReadiness>,
    selectors: [u8; 4],
}

impl SilhouetteLayer {
    /// A required declaration. Missing effect or invalid mounted links fail
    /// preparation, while individual missing techniques retain the 0xff gate.
    pub(crate) fn prepare(full: &FullEffectCatalog) -> Result<Self> {
        let readiness = full.prepare_effect(EFFECT_NAME)?;
        ensure!(
            std::ptr::eq(readiness.catalog(), full.effect_catalogs()[1]),
            "silhouettelayer is not owned by the mounted mode-one catalog"
        );
        Self::from_readiness(readiness)
    }

    fn from_readiness(readiness: Arc<EffectReadiness>) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing mounted silhouettelayer")?;
        let bytes = readiness.catalog().bytes();
        ensure!(
            name_hash(&bytes[effect.name.clone()]) == EFFECT_HASH,
            "silhouettelayer effect key changed"
        );
        let mut selectors = [NO_TECHNIQUE; 4];
        for (slot, hash) in SELECTOR_HASHES.into_iter().enumerate() {
            if let Some(technique) = effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
            {
                let selector = u8::try_from(technique.ordinal)
                    .context("silhouettelayer technique exceeds selector width")?;
                ensure!(
                    selector != NO_TECHNIQUE,
                    "silhouettelayer technique collides with the missing selector"
                );
                let pass = effect
                    .pass(technique.ordinal, 0)
                    .context("silhouettelayer technique has no base pass")?;
                ensure!(
                    pass.ordinal == ((technique.word >> 15) & 0x1ff) as usize,
                    "silhouettelayer base pass differs from the alternate configuration input"
                );
                selectors[slot] = selector;
            }
        }
        Ok(Self {
            readiness,
            selectors,
        })
    }

    pub(crate) fn readiness(&self) -> &Arc<EffectReadiness> {
        &self.readiness
    }

    pub(crate) fn selectors(&self) -> [u8; 4] {
        self.selectors
    }

    /// Order of the alternate interner calls at 0699CF94, 0699CFD3, 0699D028
    /// and 0699D067. Missing selectors skip their original calls.
    pub(crate) fn warmups(&self) -> impl Iterator<Item = SilhouetteWarmup<'_>> {
        let effect = self
            .readiness
            .effect(EFFECT_NAME)
            .expect("validated silhouettelayer");
        self.selectors
            .into_iter()
            .enumerate()
            .filter_map(move |(slot, selector)| {
                if selector == NO_TECHNIQUE {
                    return None;
                }
                let pass = effect.pass(usize::from(selector), 0)?;
                let state = if slot < 2 {
                    SilhouetteState {
                        color: SilhouetteColor::StartupColorMaskAll,
                        depth_stencil: &DEPTH_STENCIL_MAIN,
                    }
                } else {
                    SilhouetteState {
                        color: SilhouetteColor::Water,
                        depth_stencil: &DEPTH_STENCIL_WATER,
                    }
                };
                Some(SilhouetteWarmup {
                    slot,
                    selector,
                    pass,
                    state,
                })
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // Retained by the CPU warmup until the draw producer is lowered.
struct Configuration {
    selector: u8,
    pass: usize,
    state: SilhouetteState,
    tail: [u8; 16],
}

struct Publication {
    image: usize,
    layer: Arc<SilhouetteLayer>,
    configurations: Option<[Option<Configuration>; 4]>,
}

// 0699CBA3 borrows the effect into a subsystem global. The fixed-state IDs and
// the four growable staging arrays still belong to the stock CPU subsystem.
static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

/// 0 replays the required stock call at 0699CB9E. 1 rejoins at 0699CC57
/// with DL restored from C16B5EB. 2 diagnoses invalid preparation.
///
/// # Safety
/// The byte-checked hook supplies the mapped ELF base and writable selector
/// globals at the original call site in the row-181 initializer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_silhouettelayer(image: *mut u8) -> u32 {
    effect_bridge_result("startup silhouettelayer", || {
        ensure!(!image.is_null(), "missing silhouettelayer image");
        let mut active = OWNER
            .lock()
            .ok()
            .context("silhouettelayer owner lock poisoned")?;
        if unsafe { guest_cell::<usize>(image, STOCK_EFFECT).read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting stock and native silhouette owners", 0, || {
                    "conflicting stock and native silhouette owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("mounted silhouettelayer disappeared", 0, || {
                    "mounted silhouettelayer disappeared (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        if active.as_ref().is_some_and(|owner| !(owner.image == image.addr() && std::ptr::eq(owner.layer.readiness().catalog(), full.effect_catalogs()[1]))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("silhouettelayer mounted generation changed", 0, || {
                "silhouettelayer mounted generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            *active = Some(Publication {
                image: image.addr(),
                layer: Arc::new(SilhouetteLayer::prepare(&full)?),
                configurations: None,
            });
        }
        let selectors = active
            .as_ref()
            .expect("prepared silhouette owner")
            .layer
            .selectors();
        unsafe { guest_cell::<[u8; 4]>(image, SELECTOR_BASE).write(selectors) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 replays 0699CF0A. 1 rejoins 0699D06C with the saved canary pointer
/// restored in RBX. 2 diagnoses invalid publication.
///
/// # Safety
/// The same image and initializer invocation must have reached this point
/// through the original fixed-state interners and four array-reserve gates.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_silhouettelayer(image: *mut u8) -> u32 {
    effect_bridge_result("startup silhouettelayer configurations", || {
        ensure!(!image.is_null(), "missing silhouettelayer image");
        let mut active = OWNER
            .lock()
            .ok()
            .context("silhouettelayer owner lock poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(0);
        };
        let word = |offset| unsafe { guest_cell::<u16>(image, offset).read_unaligned() };
        let default_color = word(*STARTUP_COLOR_MASK_ALL);
        let water_color = word(WATER_COLOR_ID);
        let main_depth = word(MAIN_DEPTH_ID);
        let water_depth = word(WATER_DEPTH_ID);
        let raster = unsafe { guest_cell::<u8>(image, *STARTUP_RASTER_PRESET_1).read() };
        let mut configurations = [None; 4];
        for recipe in owner.layer.warmups() {
            let (color, depth) = match recipe.state.color {
                SilhouetteColor::StartupColorMaskAll => (default_color, main_depth),
                SilhouetteColor::Water => (water_color, water_depth),
            };
            configurations[recipe.slot] = Some(Configuration {
                selector: recipe.selector,
                pass: recipe.pass.ordinal,
                state: recipe.state,
                tail: recipe.config_tail(color, depth, raster),
            });
        }
        owner.configurations = Some(configurations);
        // The stock write at 0699CF30 is tested at 0625ACBA; 0625B7E1 is the taken arm.
        unsafe { guest_cell::<u8>(image, STOCK_WARMUP_READY).write(1) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 allows the stock effect load at 064A9227. 1 selects the native draw
/// guard. 2 diagnoses an invalid title image or unavailable owner registry.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_silhouettelayer_native(image: usize) -> u32 {
    effect_bridge_result("startup silhouettelayer draw guard", || {
        Ok(u32::from(silhouettelayer(image)?.is_some()))
    })
    .unwrap_or(2)
}

pub(crate) fn silhouettelayer(image: usize) -> Result<Option<Arc<SilhouetteLayer>>> {
    ensure!(image != 0, "missing silhouettelayer image");
    let active = OWNER
        .lock()
        .ok()
        .context("silhouettelayer owner lock poisoned")?;
    let Some(owner) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "silhouettelayer image changed");
    Ok(Some(Arc::clone(&owner.layer)))
}

/// Retire the borrowed native owner at a quiescent title reset, before replaying
/// the pointer clear at 06489B1C. 0 is cold, 1 retired, and 2 diagnoses a
/// mismatched image. The stock reset retains ownership of its own staging
/// arrays. Archive slab release precedes this producer and is independent.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_silhouettelayer(image: usize) -> u32 {
    effect_bridge_result("startup silhouettelayer retire", || {
        ensure!(image != 0, "missing silhouettelayer image");
        let mut active = OWNER
            .lock()
            .ok()
            .context("silhouettelayer owner lock poisoned")?;
        let Some(_) = active.as_ref() else {
            return Ok(0);
        };
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
