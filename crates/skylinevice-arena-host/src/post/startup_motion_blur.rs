//! The optional MotionBlur declaration at retail ELF 0299D149.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_vertex_layout::{Row179VertexLayout, common_vertex_layout};
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages, StageId};
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const KEY: u32 = 0xfdba_ead5;
const EFFECT: &str = "MotionBlur";
static FULL_READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000);
static EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MotionBlurEffectCell") + 0x10000);
static TECHNIQUE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MotionBlurTechniqueCell"));
const SEMANTICS: [(u8, u32); 11] = [
    (0, 0x87e0_44c1),
    (0, 0x18f6_66f3),
    (0, 0x8457_cde9),
    (0, 0xc90a_574d),
    (0, 0x77b7_34a8),
    (0, 0xbf34_c81d),
    (0, 0xd573_e61d),
    (1, 0xecb3_02eb),
    (1, 0xfe67_a654),
    (1, 0x512c_4be0),
    (3, 0x78bb_1f77),
];

#[allow(dead_code)] // The stock frame pass producers are guarded until lowered.
pub(crate) struct MotionBlur {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    technique: u8,
    warmup: Mutex<Option<[MotionBlurRecipe; 5]>>,
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // Hydrated with the actual attachments at frame selection.
pub(crate) struct MotionBlurRecipe {
    pub(crate) variation: usize,
    pub(crate) vertex: StageId,
    pub(crate) fragment: StageId,
    pub(crate) layout: Row179VertexLayout,
    // Original scalar fields in the +0x10..+0x17 recipe input.
    pub(crate) fixed_state: [u8; 8],
}

impl MotionBlur {
    /// The frame call supplies the variation. The returned recipe borrows its
    /// validated stages and side records through the caller's owner lease.
    #[allow(dead_code)]
    pub(crate) fn pass(&self, variation: usize) -> Result<(&EffectReadiness, &PassReadiness)> {
        let pass = self
            .readiness
            .effect(EFFECT)
            .and_then(|effect| effect.pass(usize::from(self.technique), variation))
            .context("MotionBlur variation is outside the selected technique")?;
        Ok((&self.readiness, pass))
    }

    /// Graphics rows selected in order by the stock 062B1580 warmup callback.
    /// The consumer supplies the original callback's fixed state and targets.
    #[allow(dead_code)]
    pub(crate) fn warmup_passes(&self) -> Result<[MotionBlurRecipe; 5]> {
        self.warmup
            .lock()
            .ok()
            .context("MotionBlur recipe lock poisoned")?
            .context("MotionBlur startup recipe callback has not run")
    }
}

static OWNER: Mutex<Option<Arc<MotionBlur>>> = Mutex::new(None);

/// Use at the stock recipe callback and renderer consumers before entry to
/// their legacy shader-object paths.
#[unsafe(no_mangle)]
pub static skylinevice_startup_motion_blur_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(crate) fn motion_blur(image: usize) -> Result<Arc<MotionBlur>> {
    let active = OWNER
        .lock()
        .ok()
        .context("MotionBlur owner lock poisoned")?;
    let owner = active.as_ref().context("missing MotionBlur owner")?;
    ensure!(owner.image == image, "MotionBlur title image changed");
    Ok(Arc::clone(owner))
}

fn lookup_technique(names: &[u8], words: &[u8]) -> u8 {
    words
        .chunks_exact(4)
        .position(|word| {
            let offset = (u32::from_le_bytes(word.try_into().unwrap()) & 0x7fff) as usize;
            let name = names[offset..].split(|&byte| byte == 0).next().unwrap();
            name_hash(name) == KEY
        })
        .map_or(u8::MAX, |index| index as u8)
}

fn clear_owner(active: &mut Option<Arc<MotionBlur>>) {
    skylinevice_startup_motion_blur_native.store(0, Ordering::Release);
    *active = None;
}

/// 0 resumes the stock publication from ELF 0299D14E with its original RAX.
/// 1 resumes at 0299D27B after native handling. 2 diagnoses rejected inputs.
///
/// # Safety
/// The byte-checked hook at ELF 0299D149 must first run the stock cache query
/// and then pass the return pointer and the original key along with the live
/// writable image. All stock defaults and config overrides remain upstream.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_motion_blur(
    image: *mut u8,
    stock_hit: usize,
    key: u32,
) -> u32 {
    effect_bridge_result("startup MotionBlur", || {
        ensure!(!image.is_null(), "missing MotionBlur title image");
        if key != KEY {
            sv_core::startup_guard_log::observe_once("MotionBlur lookup key", u64::from(key), || {
                format!("MotionBlur producer called with effect key {key:#010x}; original lookup runs")
            });
            return Ok(0);
        }
        let ready = unsafe { (*image.add(*FULL_READY).cast::<AtomicU8>()).load(Ordering::Acquire) };
        let generation = if stock_hit == 0 && ready == 1 {
            crate::startup_post_services::mounted_full_effects()?
        } else {
            None
        };
        let mut active = OWNER.lock().ok().context("MotionBlur owner lock poisoned")?;
        let Some(generation) = generation else {
            clear_owner(&mut active);
            return Ok(0);
        };
        let catalogs = generation.effect_catalogs();
        let Some((catalog, ordinal, effect)) = catalogs.iter().find_map(|catalog| {
            catalog.effect_by_hash(key).map(|(ordinal, effect)| (*catalog, ordinal, effect))
        }) else {
            clear_owner(&mut active);
            return Ok(0); // Missing owner leaves the selector and all semantics untouched.
        };
        let bytes = catalog.bytes();
        ensure!(
            bytes[effect.name.clone()].eq_ignore_ascii_case(EFFECT.as_bytes()),
            "MotionBlur registered key has a different name"
        );
        let technique = lookup_technique(&bytes[effect.technique_names.clone()], &bytes[effect.techniques.clone()]);
        if technique == u8::MAX {
            clear_owner(&mut active);
            unsafe {
                image.add(*EFFECT_CELL).cast::<usize>().write_unaligned(0);
                image.add(*TECHNIQUE_CELL).write(u8::MAX);
            }
            return Ok(1); // An effect hit without a usable selector skips all eleven queries.
        }
        let owner = if let Some(previous) = active.as_ref().filter(|owner| Arc::ptr_eq(&owner.catalog, &generation)) {
            Arc::clone(previous)
        } else {
            let readiness = generation.prepare_effect(EFFECT)?;
            let prepared = readiness.effect(EFFECT).context("missing MotionBlur readiness")?;
            ensure!(std::ptr::eq(readiness.catalog(), catalog) && prepared.ordinal == ordinal,
                "MotionBlur registered effect identity changed");
            let semantics = SEMANTICS.map(|(class, hash)| generation.semantics().lookup(class, hash));
            Arc::new(MotionBlur { image: image.addr(), catalog: generation, readiness, technique, warmup: Mutex::new(None), semantics })
        };
        unsafe {
            // Consumers use the typed owner. Leave the console pointer empty.
            image.add(*EFFECT_CELL).cast::<usize>().write_unaligned(0);
            image.add(*TECHNIQUE_CELL).write(owner.technique);
            let semantic_words = image.add(*TECHNIQUE_CELL + 2).cast::<u16>();
            for (index, id) in owner.semantics.into_iter().enumerate() {
                semantic_words.add(index).write_unaligned(id.map_or(0, SemanticId::value));
            }
        }
        eprintln!(
            "SkylineVice retained mounted MotionBlur effect {ordinal}, selector {}, semantic IDs {:04x?}",
            owner.technique,
            owner.semantics.map(|id| id.map_or(0, SemanticId::value)),
        );
        *active = Some(owner);
        skylinevice_startup_motion_blur_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 replays the original callback, 1 returns directly to its caller, and 2
/// stops on invalid native state. Native recipes stay owned by the declaration.
///
/// # Safety
/// The byte-checked hook at ELF 062B1580 supplies its original receiver and
/// the same live image as the lookup. The hook runs before the stock prologue.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_motion_blur_recipes(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("startup MotionBlur recipes", || {
        if skylinevice_startup_motion_blur_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        ensure!(!image.is_null(), "missing MotionBlur title image");
        if image.wrapping_add(*EFFECT_CELL) != receiver {
            sv_core::startup_guard_log::observe_once("MotionBlur recipe receiver", receiver as u64, || {
                format!("MotionBlur recipes for receiver {receiver:p}, the effect cell is {:p}; recipes from the native owner", image.wrapping_add(*EFFECT_CELL))
            });
        }
        let owner = motion_blur(image.addr())?;
        let layout = common_vertex_layout(image.addr())?;
        let read_u16 = |rva| unsafe { image.add(rva).cast::<u16>().read_unaligned() };
        let first = read_u16((sv_core::sym!("StartupColorMaskAllStateId") + 0x10000)).to_le_bytes();
        let second = read_u16((sv_core::sym!("WitnessR25WitnessGenG174") + 0x10000)).to_le_bytes();
        let raster = unsafe { image.add((sv_core::sym!("MotionBlurSkylinevicePrepareStartupMotionBlurRecipesImageOperand1") + 0x10000)).read() };
        let recipe = |variation, recipe_lane| -> Result<_> {
            let (_, pass) = owner.pass(variation)?;
            let PassStages::Graphics {
                vertex,
                fragment: Some(fragment),
                ..
            } = pass.stages
            else {
                anyhow::bail!("MotionBlur warmup row has no complete graphics pair");
            };
            Ok(MotionBlurRecipe {
                variation,
                vertex,
                fragment,
                layout,
                fixed_state: [
                    first[0],
                    first[1],
                    second[0],
                    second[1],
                    raster,
                    0,
                    4,
                    recipe_lane,
                ],
            })
        };
        let recipes = [
            recipe(4, 10)?,
            recipe(5, 10)?,
            recipe(8, 26)?,
            recipe(6, 10)?,
            recipe(7, 10)?,
        ];
        *owner
            .warmup
            .lock()
            .ok()
            .context("MotionBlur recipe lock poisoned")? = Some(recipes);
        eprintln!("SkylineVice retained five MotionBlur startup recipes");
        Ok(1)
    })
    .unwrap_or(2)
}

/// Retire the startup owner at post-effects teardown, immediately before the
/// first MotionBlur target release at ELF 064B36D7. Existing frame leases
/// retain their recipe and mounted stage data until the caller retires them.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_motion_blur(_image: usize) -> bool {
    effect_bridge_result("retire startup MotionBlur", || {
        let mut active = OWNER
            .lock()
            .ok()
            .context("MotionBlur owner lock poisoned")?;
        clear_owner(&mut active);
        Ok(())
    })
    .is_some()
}
