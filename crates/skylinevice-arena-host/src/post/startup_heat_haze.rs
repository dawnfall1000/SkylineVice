//! Mounted HeatHaze declaration at ELF 02992F99.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use crate::startup_output::startup_nested_display_bank::standalone_engine_format;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "HeatHaze";
// PE RVA for ELF BF0DCA0. The hook passes the PE image base.
const RECEIVER: usize = 0x0bf1_dca0;
const PMT_RECEIVER: usize = RECEIVER - 0x370; // ELF BF0D930.
const NO_TECHNIQUE: u8 = 0xff;
const TECHNIQUES: [u32; 2] = [0xc7bf_a700, 0xa1da_5a4e];
const BINDINGS: [(u8, u32); 5] = [
    (3, 0xb54c_8e56),
    (0, 0x16fc_4c93),
    (0, 0x32ad_776b),
    (0, 0xbebc_fe95),
    (0, 0x64f0_cfb3),
];

pub(crate) struct HeatHaze {
    readiness: Arc<EffectReadiness>,
    selectors: [u8; 2],
    bindings: [Option<SemanticId>; BINDINGS.len()],
    warmup: Mutex<Option<[WarmupRecipe; 3]>>,
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // Owned CPU input for the selected renderer routes.
struct WarmupRecipe {
    destination: usize,
    pass: usize,
    state: [u8; 16],
}

impl HeatHaze {
    fn prepare(readiness: Arc<EffectReadiness>, semantics: &EffectSemantics) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT)
            .context("missing mounted HeatHaze")?;
        let bytes = readiness.catalog().bytes();
        let mut selectors = [NO_TECHNIQUE; TECHNIQUES.len()];
        for (selector, hash) in selectors.iter_mut().zip(TECHNIQUES) {
            let Some(row) = effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
            else {
                continue;
            };
            ensure!(
                row.ordinal < usize::from(NO_TECHNIQUE),
                "HeatHaze selector exceeds byte range"
            );
            ensure!(
                effect.passes[row.passes.clone()]
                    .iter()
                    .all(|pass| matches!(
                        pass.stages,
                        PassStages::Graphics {
                            fragment: Some(_),
                            ..
                        }
                    )),
                "HeatHaze technique changed stage family"
            );
            *selector = row.ordinal as u8;
        }
        Ok(Self {
            readiness,
            selectors,
            bindings: BINDINGS.map(|(class, hash)| semantics.lookup(class, hash)),
            warmup: Mutex::new(None),
        })
    }

    #[allow(dead_code)] // The selected frame producer supplies the technique and variation.
    pub(crate) fn pass(
        &self,
        slot: usize,
        variation: usize,
    ) -> Option<(&EffectReadiness, &PassReadiness)> {
        let selector = *self.selectors.get(slot)?;
        if selector == NO_TECHNIQUE {
            return None;
        }
        let pass = self
            .readiness
            .effect(EFFECT)?
            .pass(usize::from(selector), variation)?;
        Some((&self.readiness, pass))
    }
}

struct Publication {
    image: usize,
    owner: Arc<HeatHaze>,
}

static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

/// Read by the selected frame guards before the stock binding path.
#[unsafe(no_mangle)]
pub static skylinevice_startup_heat_haze_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // CPU declaration lease for the later frame producer.
pub(crate) fn heat_haze(image: usize) -> Result<Option<Arc<HeatHaze>>> {
    let active = OWNER.lock().ok().context("HeatHaze owner lock poisoned")?;
    let Some(publication) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(publication.image == image, "HeatHaze image changed");
    Ok(Some(Arc::clone(&publication.owner)))
}

/// 0 replays the required stock call and rejoins 02992F9E. 1 replays
/// 02992FA5/AA's original scope pop and rejoins 02993076. 2 diagnoses failure.
///
/// # Safety
/// The byte-checked hook supplies the pinned PE base with writable selector
/// and binding fields. The original caller owns the stock work scope.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_heat_haze(image: *mut u8) -> u32 {
    effect_bridge_result("startup HeatHaze declaration", || {
        ensure!(!image.is_null(), "missing HeatHaze title image");
        let mut active = OWNER.lock().ok().context("HeatHaze owner lock poisoned")?;
        if unsafe { image.add(RECEIVER).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting stock and native HeatHaze owners", 0, || {
                    "conflicting stock and native HeatHaze owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("mounted HeatHaze disappeared", 0, || {
                    "mounted HeatHaze disappeared (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|publication| !(publication.image == image.addr() && std::ptr::eq(publication.owner.readiness.catalog(), mounted))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("HeatHaze mounted generation changed", 0, || {
                "HeatHaze mounted generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let readiness = full.prepare_effect(EFFECT)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "HeatHaze must come from the full FXDB"
            );
            *active = Some(Publication {
                image: image.addr(),
                owner: Arc::new(HeatHaze::prepare(readiness, full.semantics())?),
            });
        }
        let owner = &active.as_ref().expect("prepared HeatHaze owner").owner;
        unsafe {
            image
                .add(RECEIVER + 8)
                .cast::<[u8; 2]>()
                .write(owner.selectors);
            for (index, id) in owner.bindings.iter().enumerate() {
                image
                    .add(RECEIVER + 10 + index * 2)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value).to_le());
            }
        }
        skylinevice_startup_heat_haze_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// At 062A9A78, 0 replays the original target load and rejoins 062A9A7F.
/// 1 rejoins 062A9C11 with the stock canary pointer restored in RCX.
/// 2 diagnoses a missing native prerequisite.
///
/// # Safety
/// The byte-checked hook supplies the pinned PE base and original PMT
/// receiver after the stock descriptor sweep has selected its callback.
/// The PMT receiver's two targets must have live stock or native metadata.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_heat_haze(
    image: *const u8,
    receiver: usize,
) -> u32 {
    effect_bridge_result("startup HeatHaze warmup", || {
        ensure!(!image.is_null(), "missing HeatHaze title image");
        if image.addr().checked_add(PMT_RECEIVER) != Some(receiver) {
            return Ok(0);
        }
        let Some(owner) = heat_haze(image.addr())? else {
            return Ok(0);
        };
        let read = |rva| unsafe { image.add(rva).cast::<u16>().read_unaligned() };
        let color = read(((sv_core::sym!("StartupColorMaskAllStateId") + 0x10000) as _));
        let depth = read(0x0a92_ccd8);
        let raster = unsafe { image.add((sv_core::sym!("HeatHazeSkylinevicePublishStartupHeatHazeImageOperand1") + 0x10000)).read() };
        let read_format = |offset| -> Result<u8> {
            let slot = PMT_RECEIVER + offset;
            let header = unsafe { image.add(slot).cast::<*const u8>().read_unaligned() };
            if !header.is_null() {
                return Ok(unsafe { header.add(0x13).read() });
            }
            standalone_engine_format(image, slot)?
                .with_context(|| format!("missing HeatHaze PMT target at receiver+{offset:#x}"))
        };
        let first = read_format(0x348)?;
        let second = read_format(0x350)?;
        let recipe = |selector, variation, destination, format| -> Result<WarmupRecipe> {
            let (_, pass) = owner
                .pass(selector, variation)
                .context("missing HeatHaze warmup pass")?;
            let mut state = [0; 16];
            state[..2].copy_from_slice(&color.to_le_bytes());
            state[2..4].copy_from_slice(&depth.to_le_bytes());
            state[4] = raster;
            state[5..7].copy_from_slice(&0x0400_u16.to_le_bytes());
            state[7] = format;
            Ok(WarmupRecipe {
                destination,
                pass: pass.ordinal,
                state,
            })
        };
        let recipes = [
            recipe(1, 0, 0x388, first)?,
            recipe(0, 0, 0x390, second)?,
            recipe(0, 1, 0x398, first)?,
        ];
        let mut warmup = owner
            .warmup
            .lock()
            .ok()
            .context("HeatHaze warmup lock poisoned")?;
        *warmup = Some(recipes);
        eprintln!(
            "SkylineVice retained three HeatHaze recipes, target formats {first:02X}/{second:02X}"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// At quiescent renderer teardown, 0 is cold, 1 retired, and 2 diagnoses an
/// invalid reset. Replay 064B3352 on either successful outcome.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_heat_haze(image: usize) -> u32 {
    effect_bridge_result("startup HeatHaze reset", || {
        ensure!(image != 0, "missing HeatHaze reset image");
        let mut active = OWNER.lock().ok().context("HeatHaze owner lock poisoned")?;
        let Some(_) = active.as_ref() else {
            return Ok(0);
        };
        let retired = active.take();
        skylinevice_startup_heat_haze_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
