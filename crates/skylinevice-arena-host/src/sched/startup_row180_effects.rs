//! Mounted subsurface and depth-pyramid CPU declarations for row 180.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

#[path = "depth_pyramid.rs"]
mod depth_pyramid;
pub(crate) use depth_pyramid::{
    prepare_pending_depth, require_job65_pyramid, run_job82, require_model_pyramid, require_shared_pyramid,
};

const PE_SHIFT: usize = 0x10000;
const SUBSURFACE: usize = 0;
const DEPTH_PYRAMID: usize = 1;
const NO_SELECTOR: u8 = u8::MAX;

struct Binding {
    class: u8,
    hash: u32,
    field: usize,
}

macro_rules! bindings {
    ($(($class:literal, $hash:literal, $field:literal)),* $(,)?) => {
        &[$(Binding { class: $class, hash: $hash, field: $field }),*]
    };
}

struct Declaration {
    name: &'static str,
    root: usize,
    selectors: [u32; 2],
    bindings: &'static [Binding],
}

const DECLARATION_COUNT: usize = 2;
static DECLARATIONS: std::sync::LazyLock<[Declaration; DECLARATION_COUNT]> =
    std::sync::LazyLock::new(|| [
    Declaration {
        name: "subsurfacescatter",
        root: 0x0bf1_fd80,
        selectors: [0xabc6_a687, 0x574a_02af],
        bindings: bindings![
            (0, 0xc354_956d, 0x0bf1_fd8a),
            (0, 0x1b64_2033, 0x0bf1_fd8c),
            (0, 0x70f9_d482, 0x0bf1_fd8e),
            (1, 0x8496_e4ae, 0x0bf2_0d04),
            (1, 0x2ff6_3b6e, 0x0bf2_0d06),
            (1, 0x2200_9f83, 0x0bf2_0d08),
            (1, 0x9d7e_9685, 0x0bf2_0d0a),
            (1, 0xc722_e124, 0x0bf1_fe78),
            (1, 0x6331_636f, 0x0bf1_fe60),
            (0, 0x6649_6e48, 0x0bf1_fe62),
            (1, 0x6239_432e, 0x0bf1_fe7a),
            (0, 0x4459_8fd3, 0x0bf1_fe7c),
            (1, 0x63ae_c497, 0x0bf1_fe7e),
            (1, 0x89ea_8a87, 0x0bf1_fe90),
            (0, 0x2008_bdb1, 0x0bf1_fe92),
            (0, 0x4cb8_8323, 0x0bf1_fe94),
            (1, 0xc13f_cc9f, 0x0bf1_fe98),
            (0, 0x4f5a_67d8, 0x0bf1_fe96),
            (1, 0x0986_0c3c, 0x0bf2_0d0c),
            (1, 0x56bb_a6a6, 0x0bf2_0d0e),
            (1, 0x6612_4553, 0x0bf2_0d10),
            (1, 0x334f_dfcb, 0x0bf2_0d12),
            (0, 0x6193_5bff, 0x0bf2_0d14),
            (0, 0x5020_b91a, 0x0bf2_0d16),
            (0, 0x4280_1dd9, 0x0bf2_0d18),
            (0, 0x166e_c5bb, 0x0bf2_0d1a),
        ],
    },
    Declaration {
        name: "depth_pyramid",
        root: 0x0b3e_fdb0,
        selectors: [0xc3b5_f1a6, 0x5730_a009],
        bindings: bindings![
            (0, 0xc490_2ccd, 0x0b3e_fdba),
            (0, 0x31f5_3313, 0x0b3e_fdbc),
            (1, 0xe4c7_1562, 0x0b3e_fdbe),
            (1, 0xf67d_38ce, 0x0b3e_fdc0),
            (1, 0x0298_5104, 0x0b3e_fdc2),
            (1, 0x14f2_f5b9, 0x0b3e_fdc4),
            (0, 0xafc3_cade, 0x0b3e_fdc6),
            (0, 0xca14_dcc1, 0x0b3e_fdca),
            (0, 0xcad8_6f76, 0x0b3e_fdc8),
        ],
    },
]);

const SUBSURFACE_LATE: &[Binding] = bindings![
    (0, 0xce94_cde4, 0x0bf1_fea8),
    (0, 0xa8b3_f448, 0x0bf1_feaa),
    (3, 0x3c6c_355d, 0x0bf1_feac),
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Held for the native resolve consumer.
struct ResolveRecipe {
    pass: usize,
    tail: [u8; 16],
}

struct Prepared {
    image: usize,
    effect: Arc<EffectReadiness>,
    selectors: [u8; 2],
    bindings: Vec<u16>,
    late: Vec<u16>,
    resolve: Option<[ResolveRecipe; 4]>,
}

#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Prepared>; DECLARATION_COUNT]>);

impl Drop for Declarations {
    fn drop(&mut self) {
        let slots = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (index, slot) in slots.iter().enumerate() {
            if slot.is_some() {
                skylinevice_row180_effects_native.fetch_and(!(1 << index), Ordering::Release);
            }
        }
    }
}

/// Bit 0 covers subsurface consumers and bit 1 covers depth pyramid consumers.
#[unsafe(no_mangle)]
pub static skylinevice_row180_effects_native: AtomicU8 = AtomicU8::new(0);

unsafe fn prepare(image: *mut u8, index: usize) -> Result<u32> {
    ensure!(!image.is_null(), "missing row 180 title image");
    let declaration = &DECLARATIONS[index];
    let root = unsafe { image.add(PE_SHIFT + declaration.root) };
    if unsafe { root.cast::<usize>().read_unaligned() } != 0 {
        ensure!(
            skylinevice_row180_effects_native.load(Ordering::Acquire) & (1 << index) == 0,
            "conflicting stock owner for {}",
            declaration.name
        );
        return Ok(0);
    }
    let full = full_effects()?;
    let mut slots = full
        .row180_effects
        .0
        .lock()
        .ok()
        .context("row 180 effect lock poisoned")?;
    let slot = &mut slots[index];
    if !full.contains_effect(declaration.name) {
        ensure!(slot.is_none(), "conflicting owner for {}", declaration.name);
        return Ok(0);
    }
    if slot.is_none() {
        let effect = full.prepare_effect(declaration.name)?;
        ensure!(
            std::ptr::eq(effect.catalog(), full.effect_catalogs()[1]),
            "{} did not come from the full FXDB",
            declaration.name
        );
        let bytes = effect.catalog().bytes();
        let row = effect
            .effect(declaration.name)
            .context("missing mounted effect")?;
        let mut selectors = [NO_SELECTOR; 2];
        for (selector, hash) in selectors.iter_mut().zip(declaration.selectors) {
            if let Some(technique) = row
                .techniques
                .iter()
                .find(|t| name_hash(&bytes[t.name.clone()]) == hash)
            {
                ensure!(
                    technique.ordinal < usize::from(NO_SELECTOR),
                    "technique ordinal exceeds selector byte"
                );
                *selector = technique.ordinal as u8;
            }
        }
        let lookup = |binding: &Binding| {
            full.semantics()
                .lookup(binding.class, binding.hash)
                .map_or(0, SemanticId::value)
        };
        *slot = Some(Prepared {
            image: image.addr(),
            effect,
            selectors,
            bindings: declaration.bindings.iter().map(lookup).collect(),
            late: if index == SUBSURFACE {
                SUBSURFACE_LATE.iter().map(lookup).collect()
            } else {
                Vec::new()
            },
            resolve: None,
        });
    }
    let prepared = slot.as_ref().expect("prepared row 180 effect");
    ensure!(
        prepared.image == image.addr(),
        "row 180 effect image changed"
    );
    unsafe {
        root.add(8).cast::<[u8; 2]>().write(prepared.selectors);
        for (binding, id) in declaration.bindings.iter().zip(&prepared.bindings) {
            image
                .add(PE_SHIFT + binding.field)
                .cast::<u16>()
                .write_unaligned(*id);
        }
    }
    skylinevice_row180_effects_native.fetch_or(1 << index, Ordering::Release);
    Ok(1)
}

/// ELF 0299742E: 0 invokes the original required lookup. On 1, zero R12D
/// and continue at 029976A2. Status 2 is a failed preparation.
/// The caller supplies the pinned PE image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_subsurface_scatter(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup subsurface declaration", || unsafe {
        prepare(image, SUBSURFACE)
    })
    .unwrap_or(2)
}

/// ELF 0299789D: 0 invokes the original required lookup. On 1, load AX
/// from the published ELF B3EFDC8 field and continue at 029979A6.
/// Status 2 is a failed preparation. Image is the pinned PE image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_depth_pyramid(image: *mut u8) -> u32 {
    effect_bridge_result("startup depth pyramid declaration", || unsafe {
        prepare(image, DEPTH_PYRAMID)
    })
    .unwrap_or(2)
}

/// The three interleaved subsurface lookups at 029976DD/76F0/77F5.
/// Returns the semantic word, 0x10000 for the stock call, or 0x10001
/// for an invalid native call. The original word stores remain in place.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_subsurface_binding(
    image: usize,
    hash: u32,
    class: u32,
) -> u32 {
    effect_bridge_result("startup subsurface late binding", || {
        if skylinevice_row180_effects_native.load(Ordering::Acquire) & 1 == 0 {
            return Ok(0x10000);
        }
        let full = full_effects()?;
        let slots = full
            .row180_effects
            .0
            .lock()
            .ok()
            .context("row 180 effect lock poisoned")?;
        let owner = slots[SUBSURFACE]
            .as_ref()
            .context("missing subsurface owner")?;
        ensure!(owner.image == image, "subsurface binding image changed");
        let index = SUBSURFACE_LATE
            .iter()
            .position(|row| row.hash == hash && u32::from(row.class) == class)
            .context("unknown subsurface binding site")?;
        Ok(u32::from(owner.late[index]))
    })
    .unwrap_or(0x10001)
}

impl Prepared {
    unsafe fn resolve_recipes(&self, image: *const u8) -> Result<[ResolveRecipe; 4]> {
        let effect = self
            .effect
            .effect(DECLARATIONS[SUBSURFACE].name)
            .context("missing resolve effect")?;
        let selector = usize::from(self.selectors[0]);
        let technique = effect
            .techniques
            .get(selector)
            .context("missing SSSResolve technique")?;
        ensure!(
            ((technique.word >> 15) & 0x1ff) as usize == technique.passes.start,
            "SSSResolve pass table mismatch"
        );
        let [rgb, depth] = [3, 2].map(|variation| {
            effect
                .pass(selector, variation)
                .context("missing SSSResolve variation")
        });
        let [rgb, depth] = [rgb?, depth?];
        let bytes = self.effect.catalog().bytes();
        for pass in [rgb, depth] {
            ensure!(
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ) && bytes[pass.record.start + 10] & 15 == 0,
                "SSSResolve graphics state override needs lowering"
            );
        }
        let byte = |elf| unsafe { image.add(PE_SHIFT + elf).read() };
        let word = |elf| unsafe { image.add(PE_SHIFT + elf).cast::<u16>().read_unaligned() };
        let format = if byte(0x0b9a_b678) == 0 { 0x37 } else { 0x76 };
        let first = if byte(0x0b9a_aea1) & 1 == 0 {
            0x04
        } else {
            0x11
        };
        let mut defaults = [0; 16];
        defaults[..2].copy_from_slice(&word((sv_core::sym!("StartupBlendPreset1StateId") as _)).to_le_bytes());
        defaults[2..4].copy_from_slice(&word(0x0bf6_df94).to_le_bytes());
        defaults[4] = byte((sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1") as _));
        // 03FD2340 supplies four format/coverage tuples. 02524EC0
        // chooses variation (coverage ^ 3) and builds the configuration key.
        Ok([
            (depth, first, 0x0a, format),
            (rgb, 0x04, 0x0a, format),
            (rgb, 0x04, 0x1a, 0x37),
            (rgb, 0x04, 0x0a, 0x37),
        ]
        .map(|(pass, mode, color, depth_format)| {
            let mut tail = defaults;
            tail[6] = mode;
            tail[7] = color;
            tail[15] = depth_format;
            ResolveRecipe {
                pass: pass.ordinal,
                tail,
            }
        }))
    }
}

/// Replaces 03FD2340 at its 0299784A caller. 0 replays the call, 1
/// continues at 0299784F with four retained CPU configurations,
/// 2 fails before publishing any partial group. Image is the PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_subsurface_resolve(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup SSSResolve configurations", || {
        if skylinevice_row180_effects_native.load(Ordering::Acquire) & 1 == 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        let mut slots = full
            .row180_effects
            .0
            .lock()
            .ok()
            .context("row 180 effect lock poisoned")?;
        let owner = slots[SUBSURFACE]
            .as_mut()
            .context("missing subsurface owner")?;
        ensure!(
            !image.is_null() && owner.image == image.addr(),
            "subsurface resolve image changed"
        );
        for elf in [0x0bf1_fd90, 0x0bf1_fd98, 0x0bf1_fda0, 0x0bf1_fda8] {
            ensure!(
                unsafe { image.add(PE_SHIFT + elf).cast::<usize>().read_unaligned() } == 0,
                "conflicting stock SSSResolve configuration"
            );
        }
        owner.resolve = Some(unsafe { owner.resolve_recipes(image)? });
        Ok(1)
    })
    .unwrap_or(2)
}

/// Quiescent renderer teardown after both stock resource groups have been
/// cleaned up. Preserve the original call and register state at the hook.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_row180_effects(image: usize) -> u32 {
    effect_bridge_result("startup row 180 effect retirement", || {
        if skylinevice_row180_effects_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        let mut slots = full
            .row180_effects
            .0
            .lock()
            .ok()
            .context("row 180 effect lock poisoned")?;
        ensure!(
            slots.iter().flatten().all(|owner| owner.image == image),
            "row 180 effect teardown image changed"
        );
        let retired = std::mem::take(&mut *slots);
        skylinevice_row180_effects_native.store(0, Ordering::Release);
        drop(slots);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
