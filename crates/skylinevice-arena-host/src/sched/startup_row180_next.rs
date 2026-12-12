//! Row 180 next-stops owner: CPU effect objects for engine-declared mounted
//! effects (ELF `RequireRetailRegisteredShaderEffect`, `03948FC0`).
//!
//! # Why this is an owner at the primitive entry
//!
//! The mode-two geometry initializer (`064D2A90`) declares dozens of retail
//! effects with `call 03948FC0(name, 0)`. A name that is not already in the
//! effect cache (`E3F2000`) asserts "You must register '%s'" or, after the
//! completion flag, builds a console shader object through `sceAgcCreateShader`
//! (`03948FC0 -> 0851E320 -> ...`). Row 180 has per-callsite arms for the
//! hair, graph, alpha, ped, vehicle and billboard effects; the sites below were
//! still stock in the integrated round-3 PE.
//!
//! On the admitted startup continuations, the engine either publishes the
//! pointer alone or scans the CPU technique-hash table. The scan reads
//! `[obj+0xC80]` (pointer to `u32` technique name hashes) and `[obj+0xCF8]`
//! (`u16` count) and publishes the selector ordinal. The ELF proof and rejection
//! ledger are in `target/handoff-row180-effects2.md`. The two deferred fallback
//! sites only write a pointer to a fixed cell; the successful group arm skips
//! those calls. This proof does not authorize later frame readers.
//!
//! This module publishes a CPU object with exactly those two proven fields,
//! filled from the mounted full FXDB (the same catalog the hair, graph and
//! billboard declarations use, `startup_full_effects`). The console half of the
//! object (shader handles, pass state, parameter blocks) stays null and is not
//! fabricated; the engine readers of those fields are the frame-stage draw
//! binders, which are lowered (or trap) separately. The stock scans then run
//! unchanged, so every selector cell receives the real ordinal.
//!
//! # Admission (owner-qualified; anything else replays stock)
//!
//! * the guest return word is one of [`SITES`] (ELF call site + 5);
//! * `RSI` (flags) is zero, `RDI` points at the exact effect name that site
//!   declares in the retail bytes;
//! * the mounted full FXDB contains that effect and its technique table is
//!   consistent (ordinals dense, `< 0xFFFF`).
//!
//! Per-callsite arms patch the call itself and never reach this entry. A
//! refusal (missing effect, FXDB error) returns 0 and the stock declaration
//! runs, i.e. the original failure path.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
/// `[obj + 0xC80]`: pointer to the ordered technique name hashes (`u32`).
pub(crate) const FIELD_TECHNIQUE_HASHES: usize = 0xC80;
/// `[obj + 0xCF8]`: technique count (`u16`).
pub(crate) const FIELD_TECHNIQUE_COUNT: usize = 0xCF8;
/// Object footprint: both proven fields plus slack; the rest stays null.
const OBJECT_QWORDS: usize = 0x1000 / 8;

/// One admitted declaration site: ELF `call 03948FC0` and the effect it names.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Site {
    pub call: u32,
    pub effect: &'static str,
    /// First row-180 caller chain (`top-level callsite in 064D2A90`), evidence only.
    pub chain: &'static str,
}

/// Re-derived from the retail bytes by `test_ps5_row180_next.py` (lea of the
/// name, `xor esi,esi`, `call 03948FC0`, scan-only taint walk).
pub(crate) static SITES: std::sync::LazyLock<[Site; 6]> = std::sync::LazyLock::new(|| [
    Site {
        call: sv_core::sym!("Row180NextAnchorsAnchor15") as u32,
        effect: "im",
        chain: "064D68C2 -> 02992DC0",
    },
    Site {
        call: sv_core::sym!("Row180NextInstanceCulling") as u32,
        effect: "InstanceCulling",
        chain: "064D7FC1 -> 02996CE0 -> 02996E60",
    },
    Site {
        call: sv_core::sym!("Row180NextDeferredCube") as u32,
        effect: "deferred_cube",
        chain: "064D7EE7 -> 02F365B0 -> 029981F0",
    },
    Site {
        call: sv_core::sym!("Row180NextEntityCoarseVoxelization") as u32,
        effect: "EntityCoarseVoxelization",
        chain: "064D8299 -> 064801E0",
    },
    Site {
        call: sv_core::sym!("Row180NextDeferredVolume") as u32,
        effect: "deferred_volume",
        chain: "064D3CBA -> 0252FCF0 -> 03949A20",
    },
    Site {
        call: sv_core::sym!("Row180NextHeightBufferOffset") as u32,
        effect: "height_buffer_offset",
        chain: "064D3CBA -> 0252FCF0 -> 03949A20",
    },
]);

/// The stock effect-declaration entry.
#[allow(dead_code)]
pub(crate) fn entry() -> u32 {
    sv_core::sym!("RequireRetailRegisteredShaderEffect") as u32
}

struct Declared {
    _readiness: Arc<EffectReadiness>,
    /// Technique name hashes in ordinal order; the object points into this.
    hashes: Box<[u32]>,
    object: Box<[u64; OBJECT_QWORDS]>,
}

impl Declared {
    fn pointer(&self) -> usize {
        self.object.as_ptr() as usize
    }
}

struct Registry {
    image: usize,
    by_effect: HashMap<&'static str, Declared>,
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

/// Pure admission: the site declared by this ELF return word, if any.
pub(crate) fn site_for_return(elf_return: u32) -> Option<&'static Site> {
    SITES.iter().find(|site| site.call + 5 == elf_return)
}

/// Technique hashes in ordinal order from `(ordinal, hash)` pairs; `None` unless
/// the ordinals are dense, unique and fit the stock `u16` count.
pub(crate) fn ordered_hashes(pairs: &[(usize, u32)]) -> Option<Vec<u32>> {
    if pairs.len() >= usize::from(u16::MAX) {
        return None;
    }
    let mut ordered = vec![None; pairs.len()];
    for &(ordinal, hash) in pairs {
        let slot = ordered.get_mut(ordinal)?;
        if slot.replace(hash).is_some() {
            return None;
        }
    }
    ordered.into_iter().collect()
}

/// The published object: technique hashes (`+C80`), count (`+CF8`) and the effect
/// name pointer (`+D08`); everything else stays null.
fn new_object(effect: &str, hashes: &[u32]) -> Box<[u64; OBJECT_QWORDS]> {
    let mut object = Box::new([0u64; OBJECT_QWORDS]);
    crate::sched::effect_name::store_name(&mut object[..], effect);
    // The table pointer targets the caller's boxed slice; moving the Box keeps it valid.
    object[FIELD_TECHNIQUE_HASHES / 8] = hashes.as_ptr() as u64;
    let word = &mut object[FIELD_TECHNIQUE_COUNT / 8];
    *word = (*word & !0xFFFF) | u64::from(hashes.len() as u16);
    object
}

fn build(effect: &'static str) -> Result<Declared> {
    let full = full_effects()?;
    ensure!(
        full.contains_effect(effect),
        "{effect} is not in the mounted full FXDB"
    );
    let readiness = full.prepare_effect(effect)?;
    let row = readiness
        .effect(effect)
        .context("missing mounted effect row")?;
    let bytes = readiness.catalog().bytes();
    let pairs: Vec<(usize, u32)> = row
        .techniques
        .iter()
        .map(|technique| (technique.ordinal, name_hash(&bytes[technique.name.clone()])))
        .collect();
    let hashes = ordered_hashes(&pairs)
        .with_context(|| format!("{effect} technique ordinals are not dense"))?
        .into_boxed_slice();
    let object = new_object(effect, &hashes);
    Ok(Declared {
        _readiness: readiness,
        hashes,
        object,
    })
}

/// `RDI` must hold exactly `expected` plus the NUL the engine strings carry.
unsafe fn guest_name_is(name: *const u8, expected: &str) -> bool {
    if name.is_null() {
        return false;
    }
    let want = expected.as_bytes();
    for (index, byte) in want.iter().enumerate() {
        if unsafe { name.add(index).read() } != *byte {
            return false;
        }
    }
    unsafe { name.add(want.len()).read() == 0 }
}

unsafe fn declare(image: usize, name: *const u8, flags: usize, ret: usize) -> Result<usize> {
    let Some(elf_return) = ret.checked_sub(image + PE_SHIFT) else {
        return Ok(0);
    };
    let Some(site) = u32::try_from(elf_return).ok().and_then(site_for_return) else {
        return Ok(0);
    };
    if flags & 0xFF != 0 || !unsafe { guest_name_is(name, site.effect) } {
        return Ok(0);
    }
    let mut guard = REGISTRY
        .lock()
        .ok()
        .context("row 180 effect registry lock poisoned")?;
    let registry = guard.get_or_insert_with(|| Registry {
        image,
        by_effect: HashMap::new(),
    });
    ensure!(
        registry.image == image,
        "row 180 effect registry image changed"
    );
    if !registry.by_effect.contains_key(site.effect) {
        let declared = match build(site.effect) {
            Ok(declared) => declared,
            Err(error) => {
                // Original failure path: the stock declaration asserts or builds.
                eprintln!(
                    "SkylineVice row 180 effect {} left to stock: {error:#}",
                    site.effect
                );
                return Ok(0);
            }
        };
        eprintln!(
            "SkylineVice retained row 180 effect {} ({} techniques) for call {:#010x} ({})",
            site.effect,
            declared.hashes.len(),
            site.call,
            site.chain
        );
        registry.by_effect.insert(site.effect, declared);
    }
    Ok(registry.by_effect[site.effect].pointer())
}

/// ELF `03948FC0` entry (SysV): `image` = PE base, `name` = guest `RDI`, `flags`
/// = guest `RSI`, `ret` = guest return word. Returns the CPU effect object (a
/// non-null pointer the thunk hands back in `RAX`) or 0 to replay the stock
/// declaration.
///
/// # Safety
/// `name` must be null or a guest string; `ret` the untouched guest return word.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_effect_declare(
    image: *mut u8,
    name: *const u8,
    flags: usize,
    ret: usize,
) -> usize {
    effect_bridge_result("row 180 effect declaration", || unsafe {
        declare(image.addr(), name, flags, ret)
    })
    .unwrap_or(0)
}

/// Retain the mounted generation only for the exact object declared for this image and effect.
pub(crate) fn declared_readiness(
    image: usize,
    name: &str,
    pointer: usize,
) -> Option<Arc<EffectReadiness>> {
    let guard = REGISTRY.lock().ok()?;
    let registry = guard.as_ref().filter(|registry| registry.image == image)?;
    let declared = registry.by_effect.get(name)?;
    (declared.pointer() == pointer).then(|| Arc::clone(&declared._readiness))
}

/// Is `pointer` one of the objects published by this owner? Pointer identity
/// only; callers must never dereference an unknown pointer to decide. Frame
/// readers of the console fields use this to select a native route or a trap.
#[allow(dead_code)]
pub(crate) fn is_declared_effect(pointer: usize) -> bool {
    REGISTRY
        .lock()
        .ok()
        .and_then(|guard| {
            guard.as_ref().map(|registry| {
                registry
                    .by_effect
                    .values()
                    .any(|declared| declared.pointer() == pointer)
            })
        })
        .unwrap_or(false)
}

/// Drop every retained effect object (process teardown / tests).
#[allow(dead_code)]
pub(crate) fn clear() {
    if let Ok(mut guard) = REGISTRY.lock() {
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_unique_and_named() {
        let mut calls: Vec<u32> = SITES.iter().map(|s| s.call).collect();
        calls.sort_unstable();
        calls.dedup();
        assert_eq!(calls.len(), SITES.len());
        assert_eq!(SITES.len(), 6);
        assert!(site_for_return(sv_core::sym!("Row180NextSite_06325567") as u32).is_none()); // sr_denoising needs pass tables
        for site in SITES.iter() {
            assert!(!site.effect.is_empty() && site.effect.is_ascii());
            assert_eq!(
                site_for_return(site.call + 5).map(|s| s.effect),
                Some(site.effect)
            );
            assert!(site_for_return(site.call).is_none());
        }
    }

    #[test]
    fn ordered_hashes_requires_dense_unique_ordinals() {
        assert_eq!(ordered_hashes(&[(1, 0xb), (0, 0xa)]), Some(vec![0xa, 0xb]));
        assert_eq!(ordered_hashes(&[(0, 1), (0, 2)]), None);
        assert_eq!(ordered_hashes(&[(0, 1), (2, 2)]), None);
        assert_eq!(ordered_hashes(&[]), Some(vec![]));
    }

    #[test]
    fn name_admission_is_exact() {
        unsafe {
            assert!(guest_name_is(b"im\0".as_ptr(), "im"));
            assert!(!guest_name_is(b"imx\0".as_ptr(), "im"));
            assert!(!guest_name_is(b"i\0m\0".as_ptr(), "im"));
            assert!(!guest_name_is(std::ptr::null(), "im"));
            assert!(!guest_name_is(b"\"im\"\0".as_ptr(), "im"));
        }
    }

    #[test]
    fn unknown_return_word_replays_stock() {
        let image = 0x4000_0000usize;
        let name = b"im\0";
        let stock = unsafe { declare(image, name.as_ptr(), 0, image + PE_SHIFT + 0x0123_4567) };
        assert_eq!(stock.unwrap(), 0);
        // Right return word but wrong flags or wrong name: stock as well.
        let ret = image + PE_SHIFT + (SITES[0].call + 5) as usize;
        assert_eq!(unsafe { declare(image, name.as_ptr(), 1, ret) }.unwrap(), 0);
        assert_eq!(
            unsafe { declare(image, b"imm\0".as_ptr(), 0, ret) }.unwrap(),
            0
        );
    }

    #[test]
    fn object_layout_matches_the_stock_scan() {
        // Build an object the way `build` does, without a mounted FXDB, and run the
        // exact scan the retail code performs at 02992DEE..02992E03.
        let hashes: Box<[u32]> = vec![0x1111_1111, 0xaffd_2fc6, 0x3333_3333].into_boxed_slice();
        let object = new_object("im", &hashes);
        let base = object.as_ptr() as usize;
        let count = unsafe { ((base + FIELD_TECHNIQUE_COUNT) as *const u16).read() } as usize;
        let table = unsafe { ((base + FIELD_TECHNIQUE_HASHES) as *const *const u32).read() };
        let scan = |wanted: u32| (0..count).find(|&i| unsafe { table.add(i).read() } == wanted);
        assert_eq!(scan(0xaffd_2fc6), Some(1));
        assert_eq!(scan(0xdead_beef), None);
        // Everything outside the two proven fields stays null.
        for (index, word) in object.iter().enumerate() {
            let offset = index * 8;
            if offset != FIELD_TECHNIQUE_HASHES
                && offset != FIELD_TECHNIQUE_COUNT
                && offset != crate::sched::effect_name::FIELD_EFFECT_NAME
            {
                assert_eq!(*word, 0, "offset {offset:#x}");
            }
        }
        // Name pointer: NUL-terminated canonical name, shared by equal names.
        assert_eq!(crate::sched::effect_name::read_name(base), "im");
        let other = new_object("im", &hashes);
        assert_eq!(object[0xD08 / 8], other[0xD08 / 8]);
        assert_ne!(object[0xD08 / 8], new_object("sr_denoising", &hashes)[0xD08 / 8]);
    }
}
