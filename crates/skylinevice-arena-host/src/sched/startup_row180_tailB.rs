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
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
pub(crate) const EFFECT: &str = "billboard_nobump";
/// Guest cell holding the stock effect pointer (`03508417` result store).
static EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180TailBEffectCell0BF20EA8"));
const MISSING: u8 = u8::MAX;

/// ELF `03508483..035088DE`: `(technique name hash, selector byte cell)`. First
/// match wins; no match stores `FF`. Extracted from the retail bytes by
/// `target/wk-row180-tailB/extract.py` and re-verified by the installer test.
pub(crate) static SELECTORS: std::sync::LazyLock<[(u32, usize); 32]> =
    std::sync::LazyLock::new(|| {
        [
            (
                0x5bfe48ef,
                sv_core::sym!("Row180BillboardReadersAsSelectorCell"),
            ),
            (0x653fa597, sv_core::sym!("Row180TailBSelectors20BF20EB8")),
            (0x2d0688ed, sv_core::sym!("Row180TailBSelectors30BF20EB9")),
            (0xd308ec62, sv_core::sym!("Row180TailBSelectors40BF20EBA")),
            (0x0da83f9e, sv_core::sym!("Row180TailBSelectors50BF20EBB")),
            (0x2cf4c058, sv_core::sym!("Row180TailBSelectors60BF20EBC")),
            (0xd14d492e, sv_core::sym!("Row180TailBSelectors70BF20EBD")),
            (0x7b4a6b78, sv_core::sym!("Row180TailBSelectors80BF20EBE")),
            (0xb403afad, sv_core::sym!("Row180TailBSelectors90BF20EBF")),
            (0x76bc3c84, sv_core::sym!("Row180TailBSelectors100BF20EC0")),
            (0xd62cbe1f, sv_core::sym!("Row180TailBSelectors110BF20EC1")),
            (0x4975b439, sv_core::sym!("Row180TailBSelectors120BF20ED2")),
            (0xf89c1748, sv_core::sym!("Row180TailBSelectors130BF20ED3")),
            (0x857521fd, sv_core::sym!("Row180TailBSelectors140BF20ED4")),
            (0xb3584614, sv_core::sym!("Row180TailBSelectors150BF20ED5")),
            (0xf5a48d6b, sv_core::sym!("Row180TailBSelectors160BF20EC2")),
            (0x98bb3530, sv_core::sym!("Row180TailBSelectors170BF20EC3")),
            (0x8005941a, sv_core::sym!("Row180TailBSelectors180BF20EC4")),
            (0x74569536, sv_core::sym!("Row180TailBSelectors190BF20EC5")),
            (0x89e946ac, sv_core::sym!("Row180TailBSelectors200BF20EC6")),
            (0xf7b1a7cb, sv_core::sym!("Row180TailBSelectors210BF20EC7")),
            (0xd299bddf, sv_core::sym!("Row180TailBSelectors220BF20EC8")),
            (0x91a1f693, sv_core::sym!("Row180TailBSelectors230BF20EC9")),
            (0xfac53be8, sv_core::sym!("Row180TailBSelectors240BF20ECA")),
            (0x8c7c82dd, sv_core::sym!("Row180TailBSelectors250BF20ECB")),
            (0xe0ec940e, sv_core::sym!("Row180TailBSelectors260BF20ECC")),
            (0xeb163f47, sv_core::sym!("Row180TailBSelectors270BF20ECD")),
            (0x5d23af8f, sv_core::sym!("Row180TailBSelectors280BF20ECE")),
            (0x87ab_b043, sv_core::sym!("Row180TailBSelectors290BF20ECF")),
            (0x2220_08d9, sv_core::sym!("Row180TailBSelectors300BF20ED0")),
            // 035088C9 (RSI loop, result carried in DL to the store at 035088F2).
            (0xcfbc_9966, sv_core::sym!("Row180TailBSelectorEd1")),
            // 035099F6..03509A30: second scan, stored by the stock `mov [0BF2AF48], al`.
            (0x6ac7_10c2, sv_core::sym!("Row180TailBSelectorAf48")),
        ]
    });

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
    if unsafe {
        image
            .add(PE_SHIFT + *EFFECT_CELL)
            .cast::<usize>()
            .read_unaligned()
    } != 0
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

/// After the three 035099DE grid constructors, before the stock CPU mirror.
/// Missing native mappings are diagnosed here. Only the dispatch consumer
/// requires a successful initialization receipt.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_initialize_row180_billboard_roots(image: usize) {
    effect_bridge_result("row 180 billboard cold roots", || {
        use crate::startup_title_memory::read_title_memory;
        let mut count = [0; 4];
        read_title_memory((image + PE_SHIFT + 0x0BF2_AF84) as *const u8, &mut count)?;
        let count = u32::from_le_bytes(count);
        if count == 0 {
            return Ok(());
        }
        let mut shell = [0; 8];
        read_title_memory((image + PE_SHIFT + 0x0BF2_AF40) as *const u8, &mut shell)?;
        let shell = usize::from_le_bytes(shell);
        ensure!(shell != 0, "missing billboard shell");
        let mut bytes = [0; 24];
        read_title_memory(shell as *const u8, &mut bytes)?;
        let roots = std::array::from_fn(|i| {
            usize::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap())
        });
        // SAFETY: native SECOND is reached before the constructor returns
        // or exposes the new lanes to any dispatched work.
        unsafe { crate::startup_prim_grid_roots::initialize_billboard(image, roots, count) }?;
        eprintln!(
            "SkylineVice billboard cold roots shell={shell:#x} roots={roots:#x?} count={count} pair=[0,3840]"
        );
        Ok(())
    });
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
        assert_eq!(get(sv_core::sym!("Row180TailBSelectors20BF20EB8")), 3);
        assert_eq!(get(sv_core::sym!("Row180TailBSelectorAf48")), 4);
        assert_eq!(
            get(sv_core::sym!("Row180BillboardReadersAsSelectorCell")),
            MISSING
        );
    }
}
