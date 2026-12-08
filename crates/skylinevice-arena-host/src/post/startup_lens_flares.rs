//! Row 179 graphics/compute FXDB declarations and the lens-flare warmup.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};
use sv_effects::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "lens_flares";
const PE: usize = 0x10000;
const GRAPHICS: usize = PE + 0x0bf0_e720;
const COMPUTE_RECEIVER: usize = PE + 0x0b3c_f778;
const COMPUTE_PHASE: usize = COMPUTE_RECEIVER + 104;
const COMPUTE_EFFECT: usize = COMPUTE_RECEIVER + 112;
const GRAPHICS_TECHNIQUE: u32 = 0x10c7_2c58;
const GRAPHICS_BINDINGS: [(usize, u8, u32); 6] = [
    (0x12, 3, 0x7f65_4891),
    (0x1a, 0, 0x1de5_2c95),
    (0x1c, 0, 0x002d_f127),
    (0x20, 0, 0x91e9_6e6e),
    (0x24, 1, 0x030d_ecd3),
    (0x26, 0, 0x512e_623f),
];

const TECHNIQUE: u8 = 4;
// Insertion order at 02994D7B..0299500C. The table stops at the first
// required miss. A missing optional row leaves phase 1 and adds no entry.
const COMPUTE_ROWS: [(u8, u32, bool); 38] = [
    (TECHNIQUE, 0xb1d1_78d8, true),
    (TECHNIQUE, 0x6265_5af3, true),
    (TECHNIQUE, 0x6d43_70af, true),
    (TECHNIQUE, 0xfee5_13f4, true),
    (TECHNIQUE, 0x0b88_2d3a, true),
    (TECHNIQUE, 0xbf3f_14a9, true),
    (TECHNIQUE, 0xd7ee_685c, false),
    (TECHNIQUE, 0x73f6_b423, true),
    (TECHNIQUE, 0xe938_5a9b, true),
    (TECHNIQUE, 0xb960_b12f, true),
    (TECHNIQUE, 0x4322_6e61, true),
    (3, 0xc148_3c7d, false),
    (0, 0xe59a_4993, false),
    (3, 0x215e_e2f5, true),
    (0, 0xb92a_0df8, true),
    (1, 0xb68c_5c2c, true),
    (1, 0x6b0d_6d36, true),
    (1, 0x2728_dc4b, true),
    (1, 0x86ea_0bc3, true),
    (1, 0x6eb3_18db, true),
    (1, 0x4784_ea0e, true),
    (1, 0x2bfb_6df0, true),
    (1, 0x2d36_0c69, true),
    (1, 0x58f5_8537, true),
    (1, 0xe7b4_da8c, true),
    (1, 0xb5c5_fc8c, true),
    (1, 0x1cb2_771b, true),
    (1, 0x2882_6d4e, true),
    (1, 0xf2ab_9fbd, true),
    (1, 0x8e79_3d47, true),
    (1, 0xe283_a381, true),
    (TECHNIQUE, 0xf4b5_ae62, true),
    (3, 0x289a_ffa4, true),
    (0, 0x488b_ef6e, true),
    (1, 0xdbe9_f702, true),
    (1, 0xedda_2038, true),
    (1, 0x88ca_912f, true),
    (1, 0x4deb_508d, true),
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Owned inputs for the selected renderer routes.
enum Depth {
    StateId(u16),
    Custom([u8; 24]),
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Recipe {
    pass: usize,
    destination: usize,
    color: u16,
    depth: Depth,
    raster: u8,
    primitive: u8,
    format: u8,
    im_rectangle: bool,
}

struct Graphics {
    image: usize,
    readiness: Arc<EffectReadiness>,
    selector: u8,
    recipes: Option<[Recipe; 20]>,
}

#[allow(dead_code)]
struct Compute {
    image: usize,
    readiness: Arc<EffectReadiness>,
    phase: u32,
    entries: [Option<u16>; COMPUTE_ROWS.len()],
}

static GRAPHICS_OWNER: Mutex<Option<Graphics>> = Mutex::new(None);
static COMPUTE_OWNER: Mutex<Option<Compute>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_lens_flares_native: AtomicU8 = AtomicU8::new(0);
#[unsafe(no_mangle)]
pub static skylinevice_startup_lens_flares_compute_native: AtomicU8 = AtomicU8::new(0);

fn technique(readiness: &EffectReadiness, hash: u32) -> Option<usize> {
    let bytes = readiness.catalog().bytes();
    readiness
        .effect(EFFECT)?
        .techniques
        .iter()
        .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
        .map(|row| row.ordinal)
}

fn compute_rows(
    readiness: &EffectReadiness,
    semantics: &EffectSemantics,
) -> Result<(u32, [Option<u16>; COMPUTE_ROWS.len()])> {
    let effect = readiness
        .effect(EFFECT)
        .context("missing mounted lens_flares")?;
    let mut entries = [None; COMPUTE_ROWS.len()];
    for (entry, (class, hash, required)) in entries.iter_mut().zip(COMPUTE_ROWS) {
        *entry = if class == TECHNIQUE {
            if let Some(ordinal) = technique(readiness, hash) {
                let row = &effect.techniques[ordinal];
                ensure!(
                    ordinal < 255
                        && effect.passes[row.passes.clone()]
                            .iter()
                            .all(|pass| matches!(pass.stages, PassStages::Compute(_))),
                    "lens_flares compute technique contract changed"
                );
                Some(ordinal as u16)
            } else {
                None
            }
        } else {
            semantics.lookup(class, hash).map(|id| id.value())
        };
        if required && entry.is_none() {
            return Ok((3, entries));
        }
    }
    Ok((2, entries))
}

/// 0 replays the required stock call at 062AA240. 1 replays its scope
/// pop and restores AX from the final binding before rejoining 062AA301.
/// 2 diagnoses invalid preparation. The hook passes the mapped PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lens_flares(image: *mut u8) -> u32 {
    effect_bridge_result("startup lens_flares graphics", || {
        ensure!(!image.is_null(), "missing lens_flares PE image");
        let mut active = GRAPHICS_OWNER
            .lock()
            .ok()
            .context("lens_flares graphics lock poisoned")?;
        if unsafe { image.add(GRAPHICS + 8).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting lens_flares graphics owners", 0, || {
                    "conflicting lens_flares graphics owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("mounted lens_flares disappeared", 0, || {
                    "mounted lens_flares disappeared (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|old| !(old.image == image.addr() && std::ptr::eq(old.readiness.catalog(), mounted))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("lens_flares graphics generation changed", 0, || {
                "lens_flares graphics generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let readiness = full.prepare_effect(EFFECT)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "lens_flares must come from the full FXDB"
            );
            let selector = technique(&readiness, GRAPHICS_TECHNIQUE).unwrap_or(255);
            ensure!(
                selector <= 255,
                "lens_flares graphics selector exceeds byte range"
            );
            *active = Some(Graphics {
                image: image.addr(),
                readiness,
                selector: selector as u8,
                recipes: None,
            });
        }
        let owner = active
            .as_ref()
            .expect("prepared lens_flares graphics owner");
        unsafe {
            image.add(GRAPHICS + 16).write(owner.selector);
            for (offset, class, hash) in GRAPHICS_BINDINGS {
                let id = full
                    .semantics()
                    .lookup(class, hash)
                    .map_or(0, |id| id.value());
                image
                    .add(GRAPHICS + offset)
                    .cast::<u16>()
                    .write_unaligned(id.to_le());
            }
        }
        skylinevice_startup_lens_flares_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Same status ABI as the graphics preparation. Success at 02994D21
/// replays the original scope pop and rejoins 02995024.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lens_flares_compute(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup lens_flares compute", || {
        ensure!(!image.is_null(), "missing lens_flares PE image");
        let mut active = COMPUTE_OWNER
            .lock()
            .ok()
            .context("lens_flares compute lock poisoned")?;
        let stock = |offset| unsafe { image.add(offset).cast::<usize>().read_unaligned() };
        let phase = unsafe { image.add(COMPUTE_PHASE).cast::<u32>() };
        let prior = unsafe { phase.read_unaligned() };
        if stock(COMPUTE_EFFECT) != 0
            || stock(COMPUTE_RECEIVER + 96) != 0
            || (active.is_none() && prior != 0)
        {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting lens_flares compute owners", 0, || {
                    "conflicting lens_flares compute owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("mounted lens_flares disappeared", 0, || {
                    "mounted lens_flares disappeared (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|old| {
            old.image != image.addr() || old.phase != prior || !std::ptr::eq(old.readiness.catalog(), mounted)
        }) {
            sv_core::startup_guard_log::observe_once("lens_flares compute generation", u64::from(prior), || {
                format!("lens_flares compute re-entered with phase {prior} without a reset; native owner rebuilt")
            });
            *active = None;
        }
        let next = if let Some(old) = active.as_mut() {
            old.phase = 3;
            3
        } else {
            let readiness = {
                let graphics = GRAPHICS_OWNER
                    .lock()
                    .ok()
                    .context("lens_flares graphics lock poisoned")?;
                if let Some(graphics) = graphics
                    .as_ref()
                    .filter(|graphics| graphics.image == image.addr() && std::ptr::eq(graphics.readiness.catalog(), mounted))
                {
                    Arc::clone(&graphics.readiness)
                } else {
                    full.prepare_effect(EFFECT)?
                }
            };
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "lens_flares must come from the full FXDB"
            );
            let (phase, entries) = compute_rows(&readiness, full.semantics())?;
            *active = Some(Compute {
                image: image.addr(),
                readiness,
                phase,
                entries,
            });
            phase
        };
        skylinevice_startup_lens_flares_compute_native.store(1, Ordering::Release);
        unsafe { phase.write_unaligned(next) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// Called at 025259E1 after the stock format and color key are available.
/// 0 replays the original loads, 1 rejoins 02525DB5 with the original
/// canary pointer in RCX, and 2 diagnoses failed preparation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_lens_flares(
    image: *const u8,
    receiver: usize,
    first_format: u32,
    custom_color: u32,
) -> u32 {
    effect_bridge_result("startup lens_flares warmup", || {
        ensure!(!image.is_null(), "missing lens_flares PE image");
        if image.addr().checked_add(GRAPHICS) != Some(receiver) {
            return Ok(0);
        }
        let mut active = GRAPHICS_OWNER
            .lock()
            .ok()
            .context("lens_flares graphics lock poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(0);
        };
        let effect = owner
            .readiness
            .effect(EFFECT)
            .context("missing mounted lens_flares")?;
        let row = effect
            .techniques
            .get(usize::from(owner.selector))
            .context("missing lens_flares graphics selector")?;
        ensure!(
            row.passes.len() == 20,
            "lens_flares graphics variation count changed"
        );
        for pass in &effect.passes[row.passes.clone()] {
            ensure!(
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ),
                "lens_flares graphics stage contract changed"
            );
        }
        let first = u8::try_from(first_format).context("invalid first lens_flares title format")?;
        let target = unsafe {
            image
                .add(GRAPHICS + 0x48)
                .cast::<*const u8>()
                .read_unaligned()
        };
        ensure!(
            !target.is_null(),
            "missing second lens_flares target at BF0E768"
        );
        let second = unsafe { target.add(0x13).read() };
        let word = |elf| unsafe { image.add(PE + elf).cast::<u16>().read_unaligned() };
        let byte = |elf| unsafe { image.add(PE + elf).read() };
        let default_color = word(sv_core::sym!("StartupColorMaskAllStateId"));
        let default_depth = Depth::StateId(word(0x0a91_ccd8));
        let default_raster = byte(sv_core::sym!("HeatHazeSkylinevicePublishStartupHeatHazeImageOperand1"));
        let raster_preset_1 = byte(sv_core::sym!("MotionBlurSkylinevicePrepareStartupMotionBlurRecipesImageOperand1"));
        let disabled_depth = Depth::StateId(word(sv_core::sym!("WitnessR25WitnessGenG174")));
        let custom_depth = Depth::Custom([
            0, 0, 2, 0, 255, 0, 1, 1, 1, 6, 1, 1, 1, 6, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
        ]);
        let custom_color = custom_color as u16;
        // Stock order is 0, paired variants 4..19, then 1, 2 and 3.
        owner.recipes = Some(std::array::from_fn(|index| {
            let (variation, destination, color, depth, raster, primitive, format) = match index {
                0 => (
                    0,
                    0x7e0,
                    default_color,
                    default_depth,
                    default_raster,
                    17,
                    first,
                ),
                17 => (
                    1,
                    0x7e8,
                    custom_color,
                    default_depth,
                    default_raster,
                    4,
                    second,
                ),
                18 | 19 => (
                    index - 16,
                    0x878 + 8 * (index - 18),
                    default_color,
                    disabled_depth,
                    raster_preset_1,
                    4,
                    0,
                ),
                index if index % 2 == 1 => (
                    index + 3,
                    0x7f8 + 8 * ((index - 1) / 2),
                    custom_color,
                    default_depth,
                    default_raster,
                    4,
                    first,
                ),
                index => (
                    index + 3,
                    0x838 + 8 * ((index - 2) / 2),
                    custom_color,
                    custom_depth,
                    raster_preset_1,
                    4,
                    first,
                ),
            };
            Recipe {
                pass: row.passes.start + variation,
                destination,
                color,
                depth,
                raster,
                primitive,
                format,
                im_rectangle: index == 0,
            }
        }));
        Ok(1)
    })
    .unwrap_or(2)
}

/// Quiescent teardown at 064B3465, before the stock asset releases and
/// 064B3509's compute map reset. 0 is cold, 1 retired, and 2 is invalid.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_lens_flares(image: usize) -> u32 {
    effect_bridge_result("startup lens_flares reset", || {
        ensure!(image != 0, "missing lens_flares reset image");
        let mut compute = COMPUTE_OWNER
            .lock()
            .ok()
            .context("lens_flares compute lock poisoned")?;
        let mut graphics = GRAPHICS_OWNER
            .lock()
            .ok()
            .context("lens_flares graphics lock poisoned")?;
        let retired = (compute.take(), graphics.take());
        skylinevice_startup_lens_flares_compute_native.store(0, Ordering::Release);
        skylinevice_startup_lens_flares_native.store(0, Ordering::Release);
        Ok(u32::from(retired.0.is_some() || retired.1.is_some()))
    })
    .unwrap_or(2)
}
