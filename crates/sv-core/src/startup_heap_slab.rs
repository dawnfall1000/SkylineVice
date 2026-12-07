//! Native owner for the engine's CPU heap slabs (retail ELF `0847EC30`).
//!
//! Stock `0847EC30(bytes, kind)` reserves a virtual range at the bump cell
//! `[0AAF1C00]`, allocates console direct memory and maps it CPU read/write
//! (`0847EC6C`, `0847EC91`, `0847ECC2`), then advances the bump cell by
//! `bytes` (`0847ECCB..D2`). Five slabs were observed at the main heap
//! (1.19 GiB at `0x1000000000`, 2.65 GiB at `0x104AE00000`, ...). Their
//! contents are engine CPU heap: textures, buffers and targets that sit inside
//! them are created by the engine producers (rows of the memory-ownership map)
//! with their own native Vulkan storage, so the slab only needs host memory.
//! This owner serves every caller with one registry and takes the console
//! reserve/allocate/map triple out of the path. Reserve and map are one
//! transaction in the checked host mapper; there is no console direct memory.
//!
//! Contract: the hint (the engine bump) is honoured exactly; a request that is
//! unaligned, empty, overflowing or overlapping a live slab is rejected and
//! the thunk takes the stock failure edge (`INT 41`, return 0). The title
//! releases slabs through the shared destructor body `08486110` (see `retire`);
//! `release` exists for the exact-range teardown.

use crate::PAGE_BYTES;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[path = "startup_heap_slab_retire.rs"]
pub mod retire;

const GRANULE: usize = PAGE_BYTES as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlabError {
    Unaligned,
    Empty,
    Overflow,
    Overlap,
    HostMapper(u32),
    HostUnavailable,
    Poisoned,
    /// The loader's guest arena (`GuestArenaContains`) would decline the range.
    OutsideLoaderArena,
}

#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub base: usize,
    pub bytes: usize,
    /// Engine `kind` argument of `0847EC30` (1 main/camera heap, 4 trailing).
    pub kind: u32,
}

/// The loader's guest arena in the pinned AnyPS5 revision
/// (`GuestArena.cpp`, non-ASAN, offset 0): `ArenaStart = 0x10000`,
/// `ApplicationAreaEnd = 0xFC00000000`; `[0x7FFFFC000, 0x1000000000)` is the
/// system-reserved hole the arena marks used. `GuestArenaContains(p, n)` is
/// `p >= start && n <= end - start && p - start <= (end - start) - n`; the slab
/// hint region (0x1000000000..0x1153A00000 observed, 4.7 GiB) is inside it and starts
/// exactly at the end of the hole. The fixed host mapper rejects anything else with
/// status 1, so the check here only fails earlier and with a name.
pub const LOADER_ARENA_START: usize = 0x1_0000;
pub const LOADER_ARENA_END: usize = 0xFC_0000_0000;
const SYSTEM_RESERVED: (usize, usize) = (0x7_FFFF_C000, 0x10_0000_0000);

/// Mirror of the loader's acceptance test for a fixed claim.
pub fn loader_accepts(hint: usize, bytes: usize) -> bool {
    let span = LOADER_ARENA_END - LOADER_ARENA_START;
    let inside = hint >= LOADER_ARENA_START && bytes <= span && hint - LOADER_ARENA_START <= span - bytes;
    let end = hint.saturating_add(bytes);
    inside && !(hint < SYSTEM_RESERVED.1 && end > SYSTEM_RESERVED.0)
}

/// Live slabs keyed by base. Lock order: this lock is a leaf; the host mapper
/// is called under it so claim/commit is serialized with registry updates.
static SLABS: Mutex<BTreeMap<usize, Slab>> = Mutex::new(BTreeMap::new());

fn validate(live: &BTreeMap<usize, Slab>, hint: usize, bytes: usize) -> Result<(), SlabError> {
    if bytes == 0 {
        return Err(SlabError::Empty);
    }
    if !hint.is_multiple_of(GRANULE) || !bytes.is_multiple_of(GRANULE) || hint == 0 {
        return Err(SlabError::Unaligned);
    }
    let end = hint.checked_add(bytes).ok_or(SlabError::Overflow)?;
    // Overlap with the slab at or before `hint`, or the first one after it.
    if let Some((_, prev)) = live.range(..=hint).next_back() {
        if prev.base + prev.bytes > hint {
            return Err(SlabError::Overlap);
        }
    }
    if let Some((&next, _)) = live.range(hint..).next() {
        if next < end {
            return Err(SlabError::Overlap);
        }
    }
    Ok(())
}

/// Claim `[hint, hint+bytes)` through `host(base, bytes, release)`.
pub fn claim_with(
    host: impl Fn(usize, usize, bool) -> u32,
    hint: usize,
    bytes: usize,
    kind: u32,
) -> Result<usize, SlabError> {
    let mut live = SLABS.lock().map_err(|_| SlabError::Poisoned)?;
    validate(&live, hint, bytes)?;
    let status = host(hint, bytes, false);
    if status != 0 {
        return Err(SlabError::HostMapper(status));
    }
    live.insert(
        hint,
        Slab {
            base: hint,
            bytes,
            kind,
        },
    );
    Ok(hint)
}

/// Claim through the checked fixed host mapper of the loader.
pub fn claim(hint: usize, bytes: usize, kind: u32) -> Result<usize, SlabError> {
    if !loader_accepts(hint, bytes) {
        return Err(SlabError::OutsideLoaderArena);
    }
    let host = crate::startup_resource_arena::host_backend().ok_or(SlabError::HostUnavailable)?;
    claim_with(
        |base, len, release| unsafe { host(base as *mut std::ffi::c_void, len, release) },
        hint,
        bytes,
        kind,
    )
}

/// Release the exact slab range. Returns whether it was live.
pub fn release_with(host: impl Fn(usize, usize, bool) -> u32, base: usize, bytes: usize) -> bool {
    let Ok(mut live) = SLABS.lock() else {
        return false;
    };
    if live.get(&base).is_none_or(|slab| slab.bytes != bytes) {
        return false;
    }
    if host(base, bytes, true) != 0 {
        return false;
    }
    live.remove(&base);
    true
}

/// Snapshot of live slabs, for diagnostics and the ownership map.
pub fn live_slabs() -> Vec<Slab> {
    SLABS
        .lock()
        .map(|live| live.values().copied().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // The registry is process-global; serialize tests that touch it.
    static GUARD: Mutex<()> = Mutex::new(());

    fn reset() {
        SLABS.lock().unwrap().clear();
    }

    #[test]
    fn claims_in_bump_order_and_rejects_overlap() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let calls = RefCell::new(Vec::new());
        let host = |b: usize, n: usize, r: bool| {
            calls.borrow_mut().push((b, n, r));
            0
        };
        // Observed first two slabs of the menu run.
        assert_eq!(
            claim_with(&host, 0x10_0000_0000, 0x4AE0_0000, 1),
            Ok(0x10_0000_0000)
        );
        assert_eq!(
            claim_with(&host, 0x10_4AE0_0000, 0xA9F2_0000, 1),
            Ok(0x10_4AE0_0000)
        );
        assert_eq!(
            claim_with(&host, 0x10_4AE0_0000, 0x1_0000, 1),
            Err(SlabError::Overlap)
        );
        assert_eq!(
            claim_with(&host, 0x10_4AD0_0000, 0x20_0000, 1),
            Err(SlabError::Overlap)
        );
        assert_eq!(
            calls.borrow().len(),
            2,
            "rejected claims never reach the mapper"
        );
        assert_eq!(live_slabs().len(), 2);
        reset();
    }

    #[test]
    fn rejects_bad_requests_before_mapping() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let host = |_: usize, _: usize, _: bool| panic!("mapper must not be called");
        assert_eq!(
            claim_with(host, 0x10_0000_0000, 0, 1),
            Err(SlabError::Empty)
        );
        assert_eq!(
            claim_with(host, 0x10_0000_0100, 0x1_0000, 1),
            Err(SlabError::Unaligned)
        );
        assert_eq!(
            claim_with(host, 0x10_0000_0000, 0x1_0001, 1),
            Err(SlabError::Unaligned)
        );
        assert_eq!(claim_with(host, 0, 0x1_0000, 1), Err(SlabError::Unaligned));
        assert_eq!(
            claim_with(host, usize::MAX - 0xFFFF, 0x2_0000, 1),
            Err(SlabError::Overflow)
        );
    }

    #[test]
    fn mapper_failure_leaves_no_registry_entry_and_release_is_exact() {
        let _g = GUARD.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        assert_eq!(
            claim_with(|_, _, _| 2, 0x20_0000_0000, 0x1_0000, 4),
            Err(SlabError::HostMapper(2))
        );
        assert!(live_slabs().is_empty());
        assert_eq!(
            claim_with(|_, _, _| 0, 0x20_0000_0000, 0x2_0000, 4),
            Ok(0x20_0000_0000)
        );
        assert!(!release_with(|_, _, _| 0, 0x20_0000_0000, 0x1_0000));
        assert!(release_with(|_, _, _| 0, 0x20_0000_0000, 0x2_0000));
        assert!(live_slabs().is_empty());
    }

    #[test]
    fn observed_menu_slabs_and_startup_arena_are_inside_the_loader_arena() {
        // menu-x1 mappings M000..M003 (heap slabs, contiguous bump) and M004 (0655AFE0).
        for (lo, hi) in [
            (0x10_0000_0000usize, 0x10_4AE0_0000usize),
            (0x10_4AE0_0000, 0x10_F4C0_0000),
            (0x10_F4C0_0000, 0x11_1270_0000),
            (0x11_1270_0000, 0x11_53A0_0000),
            (0xFA_0000_0000, 0xFA_0140_0000),
            (0xF0_0000_0000, 0xF0_00D0_0000),
        ] {
            assert!(loader_accepts(lo, hi - lo), "{lo:#x}");
            assert_eq!(lo % GRANULE, 0);
        }
        // The hole below the heap and the space above the application area decline.
        assert!(!loader_accepts(0x10_0000_0000 - 0x1_0000, 0x2_0000));
        assert!(!loader_accepts(LOADER_ARENA_END - 0x1_0000, 0x2_0000));
        assert!(!loader_accepts(0, 0x1_0000));
        assert!(loader_accepts(0x10_0000_0000, 0x1_0000));
    }
}
