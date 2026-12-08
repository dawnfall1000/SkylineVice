//! Mounted Mosaic declaration and six CPU warmup configurations for row 179.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "Mosaic";
const TECHNIQUE: u32 = 0x4bc4_d82b;
const RECEIVER: usize = 0x0bf1_efe0;
const NO_TECHNIQUE: u8 = 0xff;
const BINDINGS: [(u8, u32); 2] = [(0, 0xca91_60ac), (3, 0x2ba1_fd76)];

static COLOR_MASK_ALL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StartupColorMaskAllStateId") + 0x10000);
static CLEAR_DISABLED_DEPTH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR25WitnessGenG174") + 0x10000);
static RASTER_PRESET_2: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1") + 0x10000);
const FORMATS: [u8; 3] = [0x18, 0x1c, 0x1a];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Owned input for the selected Mosaic renderer.
struct Configuration {
    pass: usize,
    tail: [u8; 16],
}

struct Mosaic {
    image: usize,
    readiness: Arc<EffectReadiness>,
    selector: u8,
    bindings: [Option<SemanticId>; 2],
    configurations: Option<[Configuration; 6]>,
}

impl Mosaic {
    fn prepare(
        image: usize,
        readiness: Arc<EffectReadiness>,
        semantics: &EffectSemantics,
    ) -> Result<Self> {
        let effect = readiness.effect(EFFECT).context("missing mounted Mosaic")?;
        let bytes = readiness.catalog().bytes();
        let selector = if let Some(row) = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == TECHNIQUE)
        {
            ensure!(
                row.ordinal < usize::from(NO_TECHNIQUE),
                "Mosaic selector exceeds byte range"
            );
            row.ordinal as u8
        } else {
            NO_TECHNIQUE
        };
        Ok(Self {
            image,
            readiness,
            selector,
            bindings: BINDINGS.map(|(class, hash)| semantics.lookup(class, hash)),
            configurations: None,
        })
    }

    fn passes(&self) -> Result<[&PassReadiness; 2]> {
        let effect = self
            .readiness
            .effect(EFFECT)
            .context("missing mounted Mosaic")?;
        let technique = effect
            .techniques
            .get(usize::from(self.selector))
            .context("missing Mosaic technique at configuration warmup")?;
        ensure!(
            technique.passes.len() == 2,
            "Mosaic warmup requires two variations"
        );
        let [first, second] = [0, 1].map(|variation| effect.pass(technique.ordinal, variation));
        let passes = [
            first.context("missing Mosaic pass 0")?,
            second.context("missing Mosaic pass 1")?,
        ];
        let bytes = self.readiness.catalog().bytes();
        for pass in passes {
            ensure!(
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ) && bytes[pass.record.start + 10] & 15 == 0,
                "Mosaic pass needs additional configuration lowering"
            );
        }
        Ok(passes)
    }
}

static OWNER: Mutex<Option<Mosaic>> = Mutex::new(None);

/// Read by the selected draw guard before the first engine context mutation.
#[unsafe(no_mangle)]
pub static skylinevice_startup_mosaic_native: AtomicU8 = AtomicU8::new(0);

/// 0 replays the original call at 0299360F and rejoins 02993614. 1 replays
/// the getter and decrement at 0299361B/20 and rejoins 0299368D.
/// 2 diagnoses invalid preparation.
///
/// # Safety
/// image is the mapped ELF base with the original receiver and writable
/// selector and binding fields. The caller balances the stock work scope.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mosaic(image: *mut u8) -> u32 {
    effect_bridge_result("startup Mosaic declaration", || {
        ensure!(!image.is_null(), "missing Mosaic title image");
        let mut active = OWNER.lock().ok().context("Mosaic owner lock poisoned")?;
        if unsafe { image.add(RECEIVER).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting stock and native Mosaic owners", 0, || {
                    "conflicting stock and native Mosaic owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("mounted Mosaic disappeared", 0, || {
                    "full FXDB no longer lists Mosaic while a native owner exists; stock path runs".into()
                });
            }
            // Stock still performs its two semantic lookups on a null effect
            // result and leaves its technique byte untouched on that path.
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|owner| !(owner.image == image.addr() && std::ptr::eq(owner.readiness.catalog(), mounted))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("Mosaic mounted generation changed", 0, || {
                "Mosaic mounted generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let readiness = full.prepare_effect(EFFECT)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "Mosaic must come from the full FXDB"
            );
            *active = Some(Mosaic::prepare(image.addr(), readiness, full.semantics())?);
        }
        let owner = active.as_ref().expect("prepared Mosaic owner");
        unsafe {
            image.add(RECEIVER + 8).write(owner.selector);
            for (index, id) in owner.bindings.iter().enumerate() {
                image
                    .add(RECEIVER + 10 + index * 2)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value).to_le());
            }
        }
        skylinevice_startup_mosaic_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// At 062B0E43, 0 replays the original effect and selector loads then rejoins
/// 062B0E4A. 1 rejoins 062B0F94 with RBX and the canary register preserved.
/// 2 diagnoses invalid configuration preparation.
///
/// # Safety
/// image is the mapped ELF base. receiver is the original stock callback
/// argument, and the renderer's default-state IDs must already be published.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_mosaic(
    image: *const u8,
    receiver: usize,
) -> u32 {
    effect_bridge_result("startup Mosaic configurations", || {
        ensure!(!image.is_null(), "missing Mosaic title image");
        if image.addr().checked_add(RECEIVER) != Some(receiver) {
            return Ok(0);
        }
        let mut active = OWNER.lock().ok().context("Mosaic owner lock poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(0);
        };
        let passes = owner.passes()?;
        let word = |offset| unsafe { image.add(offset).cast::<u16>().read_unaligned() };
        let mut tail = [0; 16];
        tail[..2].copy_from_slice(&word(*COLOR_MASK_ALL).to_le_bytes());
        tail[2..4].copy_from_slice(&word(*CLEAR_DISABLED_DEPTH).to_le_bytes());
        tail[4] = unsafe { image.add(*RASTER_PRESET_2).read() };
        tail[5..7].copy_from_slice(&0x0400_u16.to_le_bytes());
        // 062B0E83..062B0F72 issues three configurations per pass. The
        // draw chooses the destination format and pass from its live input.
        owner.configurations = Some(std::array::from_fn(|index| {
            let mut tail = tail;
            tail[7] = FORMATS[index % FORMATS.len()];
            Configuration {
                pass: passes[index / FORMATS.len()].ordinal,
                tail,
            }
        }));
        Ok(1)
    })
    .unwrap_or(2)
}

/// Drop the CPU recipes at the quiescent post-renderer teardown. Replay
/// the original clear at 064B31E9 on both 0 (cold) and 1 (retired).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_mosaic(image: usize) -> u32 {
    effect_bridge_result("startup Mosaic reset", || {
        ensure!(image != 0, "missing Mosaic reset image");
        let mut active = OWNER.lock().ok().context("Mosaic owner lock poisoned")?;
        let Some(_) = active.as_ref() else {
            return Ok(0);
        };
        let retired = active.take();
        skylinevice_startup_mosaic_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
