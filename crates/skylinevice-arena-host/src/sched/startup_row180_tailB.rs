//! Row 180 tail B (`064D8997 -> 03507B50`): CPU declaration of the billboard
//! effect `billboard_nobump`.
//!
//! Stock `03508417 call RequireRetailRegisteredShaderEffect("billboard_nobump", 0)`
//! builds a console shader object (mounted-effect handlers -> `sceAgcCreate*`).
//! The engine then (1) builds a CPU parameter block from that object with
//! `03949320` (which reaches the texture/descriptor binders `00C7DE90/00C7E6E0`
//! and the legacy pools in `00C81BD0`), and (2) scans the object's technique
//! hash array (`+0xC80`, count `+0xCF8`) to publish 31 + 1 technique selector
//! bytes into `0BF20ED6/0BF20EB8..0BF20ED1` and `0BF2AF48`. Only the selector
//! bytes are engine meaning; both scans are pure first-match searches.
//!
//! This module resolves the same selectors from the mounted FXDB (the same
//! effect catalog the hair/graph declarations use) and publishes them into the
//! unchanged guest cells. The guest effect pointer `0BF20EA8` stays null. The
//! parameter block builder is skipped only while the native flag is set.
//! Readers of `0BF20EA8` outside this row are *not* lowered here.

use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
pub(crate) const EFFECT: &str = "billboard_nobump";
/// Guest cell holding the stock effect pointer (`03508417` result store).
const EFFECT_CELL: usize = 0x0bf2_0ea8;
const MISSING: u8 = u8::MAX;

/// ELF `03508483..035088DE`: `(technique name hash, selector byte cell)`. First
/// match wins; no match stores `FF`. Extracted from the retail bytes by
/// `target/wk-row180-tailB/extract.py` and re-verified by the installer test.
pub(crate) const SELECTORS: &[(u32, usize)] = &[
    (0x5bfe48ef, 0x0bf2_0ed6),
    (0x653fa597, 0x0bf2_0eb8),
    (0x2d0688ed, 0x0bf2_0eb9),
    (0xd308ec62, 0x0bf2_0eba),
    (0x0da83f9e, 0x0bf2_0ebb),
    (0x2cf4c058, 0x0bf2_0ebc),
    (0xd14d492e, 0x0bf2_0ebd),
    (0x7b4a6b78, 0x0bf2_0ebe),
    (0xb403afad, 0x0bf2_0ebf),
    (0x76bc3c84, 0x0bf2_0ec0),
    (0xd62cbe1f, 0x0bf2_0ec1),
    (0x4975b439, 0x0bf2_0ed2),
    (0xf89c1748, 0x0bf2_0ed3),
    (0x857521fd, 0x0bf2_0ed4),
    (0xb3584614, 0x0bf2_0ed5),
    (0xf5a48d6b, 0x0bf2_0ec2),
    (0x98bb3530, 0x0bf2_0ec3),
    (0x8005941a, 0x0bf2_0ec4),
    (0x74569536, 0x0bf2_0ec5),
    (0x89e946ac, 0x0bf2_0ec6),
    (0xf7b1a7cb, 0x0bf2_0ec7),
    (0xd299bddf, 0x0bf2_0ec8),
    (0x91a1f693, 0x0bf2_0ec9),
    (0xfac53be8, 0x0bf2_0eca),
    (0x8c7c82dd, 0x0bf2_0ecb),
    (0xe0ec940e, 0x0bf2_0ecc),
    (0xeb163f47, 0x0bf2_0ecd),
    (0x5d23af8f, 0x0bf2_0ece),
    (0x87ab_b043, 0x0bf2_0ecf),
    (0x2220_08d9, 0x0bf2_0ed0),
    // 035088C9 (RSI loop, result carried in DL to the store at 035088F2).
    (0xcfbc_9966, 0x0bf2_0ed1),
    // 035099F6..03509A30: second scan, stored by the stock `mov [0BF2AF48], al`.
    (0x6ac7_10c2, 0x0bf2_af48),
];

struct Prepared {
    image: usize,
    _effect: Arc<EffectReadiness>,
    values: Vec<(usize, u8)>,
}

static PREPARED: Mutex<Option<Prepared>> = Mutex::new(None);

/// Bit 0: selectors are published; the parameter-block builder (`03949320`) and
/// the two stock technique scans are skipped. Read by the installer thunks.
#[unsafe(no_mangle)]
pub static skylinevice_row180_tailb_native: AtomicU8 = AtomicU8::new(0);

/// First technique ordinal whose name hash matches, or `FF`.
pub(crate) fn first_ordinal(hashes: &[u32], wanted: u32) -> u8 {
    hashes
        .iter()
        .position(|&hash| hash == wanted)
        .filter(|&index| index < usize::from(MISSING))
        .map_or(MISSING, |index| index as u8)
}

/// Resolve every selector against ordered technique hashes.
pub(crate) fn resolve(hashes: &[u32]) -> Vec<(usize, u8)> {
    SELECTORS
        .iter()
        .map(|&(hash, cell)| (cell, first_ordinal(hashes, hash)))
        .collect()
}

unsafe fn prepare(image: *mut u8) -> Result<u32> {
    ensure!(!image.is_null(), "missing row 180 image");
    let full = full_effects()?;
    let mut slot = PREPARED
        .lock()
        .ok()
        .context("billboard declaration lock poisoned")?;
    // Cold stock pointer and a mounted effect are the only admission. Anything
    // else replays the stock declaration (original failure path).
    if unsafe { image.add(PE_SHIFT + EFFECT_CELL).cast::<usize>().read_unaligned() } != 0
        || !full.contains_effect(EFFECT)
    {
        ensure!(slot.is_none(), "conflicting stock owner for {EFFECT}");
        return Ok(0);
    }
    if slot.is_none() {
        let effect = full.prepare_effect(EFFECT)?;
        ensure!(
            std::ptr::eq(effect.catalog(), full.effect_catalogs()[1]),
            "{EFFECT} did not come from the full FXDB"
        );
        let row = effect.effect(EFFECT).context("missing mounted effect")?;
        let bytes = effect.catalog().bytes();
        let mut ordered = vec![0u32; row.techniques.len()];
        for technique in &row.techniques {
            ensure!(
                technique.ordinal < ordered.len(),
                "{EFFECT} technique ordinal out of range"
            );
            ordered[technique.ordinal] = name_hash(&bytes[technique.name.clone()]);
        }
        *slot = Some(Prepared {
            image: image.addr(),
            values: resolve(&ordered),
            _effect: effect,
        });
    }
    let prepared = slot.as_ref().expect("prepared billboard declaration");
    ensure!(prepared.image == image.addr(), "{EFFECT} image changed");
    for &(cell, value) in &prepared.values {
        unsafe { image.add(PE_SHIFT + cell).write(value) };
    }
    skylinevice_row180_tailb_native.fetch_or(1, Ordering::Release);
    eprintln!(
        "SkylineVice retained row 180 {EFFECT}: {} selectors resolved ({} present)",
        prepared.values.len(),
        prepared.values.iter().filter(|v| v.1 != MISSING).count()
    );
    Ok(1)
}

/// ELF `03508417` (replaces the stock declaration call). Status 0 replays stock,
/// 1 publishes the selector cells (RAX = 0 is stored into `0BF20EA8`), other
/// values take the installer's focused trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_billboard_declaration(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("row 180 billboard declaration", || unsafe { prepare(image) })
        .unwrap_or(2)
}

/// Drop the retained effect (process teardown / tests).
#[allow(dead_code)]
pub(crate) fn clear() {
    skylinevice_row180_tailb_native.store(0, Ordering::Release);
    if let Ok(mut slot) = PREPARED.lock() {
        *slot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_match_and_missing() {
        assert_eq!(first_ordinal(&[1, 2, 3, 2], 2), 1);
        assert_eq!(first_ordinal(&[1, 2, 3], 9), MISSING);
        assert_eq!(first_ordinal(&[], 9), MISSING);
        let big: Vec<u32> = (0..300).collect();
        assert_eq!(first_ordinal(&big, 255), MISSING);
        assert_eq!(first_ordinal(&big, 254), 254);
    }

    #[test]
    fn selector_table_is_disjoint_and_complete() {
        let mut cells: Vec<usize> = SELECTORS.iter().map(|s| s.1).collect();
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), SELECTORS.len());
        assert_eq!(SELECTORS.len(), 32);
        let mut hashes: Vec<u32> = SELECTORS.iter().map(|s| s.0).collect();
        hashes.sort_unstable();
        hashes.dedup();
        assert_eq!(hashes.len(), 32);
    }

    #[test]
    fn resolve_maps_hash_to_ordinal() {
        let mut order = vec![0xdead_0000u32; 5];
        order[3] = 0x653f_a597;
        order[4] = 0x6ac7_10c2;
        let out = resolve(&order);
        let get = |cell| out.iter().find(|x| x.0 == cell).unwrap().1;
        assert_eq!(get(0x0bf2_0eb8), 3);
        assert_eq!(get(0x0bf2_af48), 4);
        assert_eq!(get(0x0bf2_0ed6), MISSING);
    }
}
