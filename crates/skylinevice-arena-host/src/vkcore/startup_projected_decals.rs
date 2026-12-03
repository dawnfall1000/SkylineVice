//! Projected-decal declarations owned by scheduler row 64F9373C.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, ensure};
use std::ffi::CStr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECTS: [(&str, u32, usize, usize, usize); 3] = [
    ("vfx_proj_decal_hit_detection", 0x076f_d4c7, 835, 2, 9),
    ("vfx_proj_decal_trail", 0x377d_c733, 836, 6, 46),
    ("vfx_proj_decal_vbuffer", 0x6fa9_1bdd, 837, 3, 9),
];
const LEGACY_ROOT: usize = 0x0cd9_0628;
const HIT_DETECTION_SELECTOR: usize = 0x0d0c_5178;

struct ProjectedDecals {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    effects: [Arc<EffectReadiness>; EFFECTS.len()],
}

static DECALS: Mutex<Option<ProjectedDecals>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_projected_decals_native: AtomicU8 = AtomicU8::new(0);

/// 0 replays the original mandatory lookup, 1 rejoins before the original
/// filesystem-scope pop at 03949CA5, and 2 diagnoses rejected native inputs.
///
/// # Safety
/// Only ELF 03949C6F may provide its readable name pointer and mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_projected_decals(
    image: *const u8,
    name: *const i8,
) -> u32 {
    effect_bridge_result("startup projected decals", || {
        ensure!(
            !image.is_null() && !name.is_null(),
            "missing projected-decal lookup inputs"
        );
        ensure!(
            unsafe { CStr::from_ptr(name) }.to_bytes() == EFFECTS[0].0.as_bytes(),
            "unexpected projected-decal lookup"
        );
        let roots = unsafe {
            image
                .add(LEGACY_ROOT)
                .cast::<[usize; EFFECTS.len()]>()
                .read_unaligned()
        };
        if roots.iter().any(|&root| root != 0) {
            return Ok(0);
        }
        let catalog = full_effects()?;
        if !EFFECTS
            .iter()
            .all(|&(name, _, _, _, _)| catalog.contains_effect(name))
        {
            return Ok(0);
        }
        let mut active = DECALS
            .lock()
            .ok()
            .context("projected-decal lock poisoned")?;
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &catalog),
                "projected-decal generation changed before cleanup"
            );
            return Ok(1);
        }

        let prepare = |(name, hash, ordinal, techniques, passes)| -> anyhow::Result<_> {
            let readiness = catalog.prepare_effect(name)?;
            let effect = readiness
                .effect(name)
                .context("missing mounted projected decal")?;
            let mounted = readiness.catalog();
            ensure!(
                std::ptr::eq(mounted, catalog.effect_catalogs()[1])
                    && name_hash(&mounted.bytes()[effect.name.clone()]) == hash
                    && effect.ordinal == ordinal
                    && effect.techniques.len() == techniques
                    && effect.passes.len() == passes,
                "unexpected mounted projected-decal declaration for {name}"
            );
            Ok(readiness)
        };
        let effects = [
            prepare(EFFECTS[0])?,
            prepare(EFFECTS[1])?,
            prepare(EFFECTS[2])?,
        ];
        *active = Some(ProjectedDecals {
            image: image.addr(),
            catalog,
            effects,
        });
        skylinevice_startup_projected_decals_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

pub(crate) fn projected_decal_effect(image: usize, name: &str) -> Option<Arc<EffectReadiness>> {
    let index = EFFECTS
        .iter()
        .position(|&(effect, _, _, _, _)| effect == name)?;
    let active = DECALS.lock().ok()?;
    let owner = active.as_ref().filter(|owner| owner.image == image)?;
    Some(Arc::clone(&owner.effects[index]))
}

/// Mode-two selector publication. 0 replays 03C5CB8B. 1 rejoins 03C5CBEE.
///
/// # Safety
/// Only ELF 03C5CB8B may supply the mapped writable title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_decal_hit_selector(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup projected-decal hit selector", || {
        if skylinevice_startup_projected_decals_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let name = EFFECTS[0].0;
        let readiness = projected_decal_effect(image.addr(), name)
            .context("missing native projected-decal hit declaration")?;
        let effect = readiness
            .effect(name)
            .context("missing native hit effect")?;
        let bytes = readiness.catalog().bytes();
        let selector = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == 0x5e49_6a20)
            .map_or(0xff, |row| row.ordinal as u8);
        unsafe { image.add(HIT_DETECTION_SELECTOR).write(selector) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// The title clears all three roots at 041697F1. Existing consumers can
/// retain their mounted declarations independently of this publication.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_projected_decals(image: *const u8) -> u32 {
    effect_bridge_result("startup projected-decal retirement", || {
        let mut active = DECALS
            .lock()
            .ok()
            .context("projected-decal lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr(),
            "projected-decal retirement image changed"
        );
        skylinevice_startup_projected_decals_native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
