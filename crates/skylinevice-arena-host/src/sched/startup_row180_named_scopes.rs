//! The five Row 180 hair registrations, independent of SMH and GPU recording.
//!
//! The guest owns the CPU shell; the host owns a generation-tagged scope. Its
//! byte index is local to the native registry, not a legacy phase-bank entry.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, ensure};

use crate::startup_named_scope_registry::{NamedScopeRegistry, ScopeHandle, ScopeKey};

const PE_SHIFT: usize = 0x10000;
static STOCK_BACKING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailNamedRegistryRecordBacking") + PE_SHIFT);
const CELLS_LEN: usize = 5;
static CELLS: std::sync::LazyLock<[(usize, u32, u8, u8); CELLS_LEN]> = std::sync::LazyLock::new(|| {
    [
        (sv_core::sym!("Row180NamedScopesCtorsGlobal9"), 0x825c49f7, 1, 2),
        (sv_core::sym!("Row180NamedScopesCtorsGlobal12"), 0xb3eeca53, 2, 1),
        (sv_core::sym!("Row180NamedScopesCtorsGlobal15"), 0xb5534d20, 2, 2),
        (sv_core::sym!("Row180NamedScopesCtorsGlobal18"), 0x082d9447, 1, 2),
        (sv_core::sym!("Row180NamedScopesCtorsGlobal22"), 0xe6338380, 2, 1),
    ]
});

#[derive(Clone, Copy)]
struct BoundScope {
    shell: usize,
    handle: ScopeHandle,
}

/// Compute-graph registrations that reach the same stock constructor from
/// owner objects other than the five hair globals. `pair` links the two shells
/// of one owner; `heap_offset` is the owner-relative cell for heap pairs and
/// `static_cell` the image cell for the two global pairs.
struct GraphEntry {
    hash: u32,
    kind: u8,
    policy: u8,
    pair: u8,
    second: bool,
    static_cell: Option<usize>,
}

static GRAPH: std::sync::LazyLock<[GraphEntry; 6]> = std::sync::LazyLock::new(|| {
    [
    // 038701F0 compute_graph_ops: sub_2F38D60(obj, 59994470, 1EF94FC0).
    GraphEntry { hash: 0x5999_4470, kind: 1, policy: 2, pair: 0, second: false, static_cell: None },
    GraphEntry { hash: 0x1ef9_4fc0, kind: 2, policy: 1, pair: 0, second: true, static_cell: None },
    // 02997010 ped_standard_head_cs: sub_2F38D60(obj, 5019564C, 60257299).
    GraphEntry { hash: 0x5019_564c, kind: 1, policy: 2, pair: 1, second: false, static_cell: None },
    GraphEntry { hash: 0x6025_7299, kind: 2, policy: 1, pair: 1, second: true, static_cell: None },
    // 02F365B0 global pair BEFBC60/BEFBC68.
    GraphEntry { hash: 0x56a2_2f7a, kind: 1, policy: 2, pair: 2, second: false, static_cell: Some(sv_core::sym!("Row180NamedScopesGraphGlobal35")) },
    GraphEntry { hash: 0xf87e_20c3, kind: 2, policy: 1, pair: 2, second: true, static_cell: Some(sv_core::sym!("Row180NamedScopesGraphGlobal37")) },
    ]
});

struct GraphScope {
    entry: usize,
    cell: usize,
    shell: usize,
    handle: ScopeHandle,
}

/// A registration from any other caller of the stock constructor (PED, water,
/// geometry, ...). The title owns only the CPU shell; the identity lives in the
/// native registry exactly as for the hair and compute-graph scopes.
struct GenericScope {
    cell: usize,
    shell: usize,
    handle: ScopeHandle,
}

struct Owner {
    image: usize,
    registry: NamedScopeRegistry,
    bindings: [Option<BoundScope>; CELLS_LEN],
    graph: Vec<GraphScope>,
    generic: Vec<GenericScope>,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_row180_named_scope_mask: AtomicU32 = AtomicU32::new(0);

fn bridge(operation: &str, run: impl FnOnce() -> Result<u32>) -> u32 {
    match run() {
        Ok(status) => status,
        Err(err) => {
            eprintln!("[arena] Row 180 named scope {operation}: {err:#}");
            2
        }
    }
}

fn cell_index(image: usize, cell: usize) -> Result<usize> {
    ensure!(image != 0, "missing title image");
    CELLS
        .iter()
        .position(|(rva, ..)| image.checked_add(PE_SHIFT + rva) == Some(cell))
        .context("unexpected title cell")
}

/// Invoked after the stock CPU allocation and before its stock completion
/// freelist pop. The thunk admits only the five verified allocation callers.
/// A 1 rejoins the stock kind/policy/cell publication; 2 must trap.
///
/// # Safety
/// `image` and `cell` designate the checked retail image and owning cell;
/// `shell` is null from stock allocation failure or the initialized, private
/// stock allocation of 0x58 bytes. The engine serializes construction/teardown.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_named_scope(
    image: *const u8,
    cell: *const usize,
    shell: *mut u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    bridge("claim", || {
        let index = cell_index(image.addr(), cell.addr())?;
        let (_, expected_hash, expected_kind, expected_policy) = CELLS[index];
        ensure!(
            (hash, kind, policy) == (expected_hash, expected_kind.into(), expected_policy.into()),
            "unexpected registration key"
        );
        ensure!(
            !shell.is_null() && shell.addr() & 15 == 0,
            "missing/misaligned title shell"
        );
        // SAFETY: the caller maps the checked image globals and fresh title cell.
        unsafe {
            ensure!(cell.read() == 0, "title cell already published");
            ensure!(
                image.add(*STOCK_BACKING).cast::<usize>().read() == 0,
                "stock completion backing is active; a mixed namespace is not implemented"
            );
        }
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        if state.is_none() {
            ensure!(index == 0, "first named registration out of order");
            *state = Some(Owner {
                image: image.addr(),
                registry: NamedScopeRegistry::new()?,
                bindings: [None; CELLS_LEN],
                graph: Vec::new(),
                generic: Vec::new(),
            });
        }
        let owner = state.as_mut().context("missing scope owner")?;
        ensure!(owner.image == image.addr(), "title image changed");
        ensure!(
            owner.bindings[..index].iter().all(Option::is_some)
                && owner.bindings[index..].iter().all(Option::is_none),
            "repeated or out-of-order named registration"
        );
        ensure!(
            owner
                .bindings
                .iter()
                .flatten()
                .all(|b| b.shell != shell.addr())
                && owner.graph.iter().all(|g| g.shell != shell.addr())
                && owner.generic.iter().all(|g| g.shell != shell.addr()),
            "CPU shell aliased another registration"
        );
        let key = ScopeKey {
            hash,
            kind: expected_kind,
            policy: expected_policy,
        };
        let handle = owner.registry.claim(key, Arc::new(()))?;
        // SAFETY: these are disjoint fields in the fresh stock allocation.
        // Store the genuine name and explicitly leave guest +50 without any
        // completion address (there is no CPU stand-in or GPU completion).
        unsafe {
            shell.add(8).cast::<u32>().write(hash);
            shell.add(0x50).cast::<usize>().write(0);
        }
        owner.bindings[index] = Some(BoundScope {
            shell: shell.addr(),
            handle,
        });
        skylinevice_row180_named_scope_mask.fetch_or(1 << index, Ordering::Release);
        Ok(1)
    })
}

/// Compute-graph registration: same contract as the hair claim (null guest
/// completion address, genuine hash, no stock pool, no CPU stand-in), for an
/// owner whose caller ancestry the thunk already matched exactly. The cell is
/// a static image cell, or for a heap pair the first shell's cell and then the
/// adjacent `+8` cell of the same owner. 1 rejoins the stock publication.
///
/// # Safety
/// As [`skylinevice_prepare_row180_named_scope`]; `cell` is the stock output
/// cell (R14) in the constructor frame and is only read.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_graph_scope(
    image: *const u8,
    cell: *const usize,
    shell: *mut u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    bridge("graph claim", || {
        ensure!(!image.is_null(), "missing title image");
        let entry = GRAPH
            .iter()
            .position(|e| e.hash == hash)
            .context("unexpected graph registration hash")?;
        let g = &GRAPH[entry];
        ensure!(
            (kind, policy) == (g.kind.into(), g.policy.into()),
            "unexpected graph registration key"
        );
        ensure!(
            !shell.is_null() && shell.addr() & 15 == 0,
            "missing/misaligned title shell"
        );
        ensure!(
            !cell.is_null() && cell.addr() & 7 == 0,
            "missing/misaligned graph cell"
        );
        if let Some(rva) = g.static_cell {
            ensure!(
                image.addr().checked_add(PE_SHIFT + rva) == Some(cell.addr()),
                "unexpected graph static cell"
            );
        }
        // SAFETY: the caller maps the checked image globals and fresh title cell.
        unsafe {
            ensure!(cell.read() == 0, "graph cell already published");
            ensure!(
                image.add(*STOCK_BACKING).cast::<usize>().read() == 0,
                "stock completion backing is active; a mixed namespace is not implemented"
            );
        }
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        if state.is_none() {
            *state = Some(Owner {
                image: image.addr(),
                registry: NamedScopeRegistry::new()?,
                bindings: [None; CELLS_LEN],
                graph: Vec::new(),
                generic: Vec::new(),
            });
        }
        let owner = state.as_mut().context("missing scope owner")?;
        ensure!(owner.image == image.addr(), "title image changed");
        ensure!(
            owner.graph.iter().all(|b| b.entry != entry && b.shell != shell.addr() && b.cell != cell.addr()),
            "repeated graph registration or aliased shell/cell"
        );
        ensure!(
            owner.generic.iter().all(|b| b.shell != shell.addr()),
            "CPU shell aliased a generic registration"
        );
        ensure!(
            owner.bindings.iter().flatten().all(|b| b.shell != shell.addr()),
            "CPU shell aliased a hair registration"
        );
        if g.static_cell.is_none() {
            let first = owner.graph.iter().find(|b| GRAPH[b.entry].pair == g.pair);
            if g.second {
                let first = first.context("second graph shell without its first")?;
                ensure!(cell.addr() == first.cell + 8, "graph pair cells are not adjacent");
            } else {
                ensure!(first.is_none(), "first graph shell repeated");
            }
        } else if g.second {
            ensure!(
                owner.graph.iter().any(|b| GRAPH[b.entry].pair == g.pair),
                "second graph shell without its first"
            );
        }
        let key = ScopeKey { hash, kind: g.kind, policy: g.policy };
        let handle = owner.registry.claim(key, Arc::new(()))?;
        // SAFETY: disjoint fields in the fresh stock allocation, as the hair claim.
        unsafe {
            shell.add(8).cast::<u32>().write(hash);
            shell.add(0x50).cast::<usize>().write(0);
        }
        owner.graph.push(GraphScope { entry, cell: cell.addr(), shell: shell.addr(), handle });
        Ok(1)
    })
}

/// Resolve a shell's exact live named identity under the same lock as retirement.
/// A future recorder must retain its scope in FrameCommands before returning.
pub(crate) fn with_row180_named_scope<T>(
    image: usize,
    shell: usize,
    use_scope: impl FnOnce(&NamedScopeRegistry, ScopeHandle) -> Result<T>,
) -> Result<Option<T>> {
    let state = OWNER.lock().ok().context("owner lock poisoned")?;
    let Some(owner) = state.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "title image changed");
    let handle = owner
        .bindings
        .iter()
        .flatten()
        .find(|entry| entry.shell == shell)
        .map(|b| b.handle)
        .or_else(|| owner.graph.iter().find(|g| g.shell == shell).map(|g| g.handle))
        .or_else(|| owner.generic.iter().find(|g| g.shell == shell).map(|g| g.handle));
    let Some(handle) = handle else {
        return Ok(None);
    };
    use_scope(&owner.registry, handle).map(Some)
}

/// Projection of the native ID, not a completion receipt. 0 is an unrelated
/// shell; `0x100 | index` identifies native ownership and the real byte index.
/// The legacy bank cannot consume this namespace and traps on such an entry.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_project_row180_named_scope(image: usize, shell: usize) -> u32 {
    bridge("project", || {
        Ok(with_row180_named_scope(image, shell, |registry, handle| {
            registry.key(handle)?;
            Ok(0x100 | u32::from(handle.slot().index()))
        })?
        .unwrap_or(0))
    })
}

/// 0 leaves stock teardown untouched; 1 skips just stock completion retirement
/// and lets the title free its own shell; 2 traps before any native unlink.
///
/// # Safety
/// `cell` is the checked retail cell; its registered shell is still mapped.
/// Called at the title's serialized teardown after recorder ingress stops.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_named_scope(
    image: *const u8,
    cell: *const usize,
) -> u32 {
    bridge("retire", || {
        let index = cell_index(image.addr(), cell.addr())?;
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        let Some(owner) = state.as_mut() else {
            return Ok(0);
        };
        ensure!(owner.image == image.addr(), "title image changed");
        let Some(binding) = owner.bindings[index] else {
            return Ok(0);
        };
        let stock_order = [0, 1, 2, 4, 3];
        ensure!(
            stock_order
                .into_iter()
                .find(|&i| owner.bindings[i].is_some())
                == Some(index),
            "named teardown out of stock order"
        );
        // SAFETY: the checked stock retirement site owns this still-live CPU shell.
        unsafe {
            ensure!(
                cell.read() == binding.shell,
                "title shell publication changed"
            );
            let shell = binding.shell as *const u8;
            for field in [0x18, 0x20, 0x28, 0x38, 0x40, 0x50] {
                ensure!(
                    shell.add(field).cast::<usize>().read() == 0,
                    "shell still owns work or a link at {field:#x}"
                );
            }
        }
        owner.registry.ensure_quiescent(binding.handle)?;
        owner.registry.unlink(binding.handle)?;
        owner.bindings[index] = None;
        skylinevice_row180_named_scope_mask.fetch_and(!(1 << index), Ordering::Release);
        if owner.bindings.iter().all(Option::is_none)
            && owner.graph.is_empty()
            && owner.generic.is_empty()
        {
            *state = None;
        }
        Ok(1)
    })
}

/// Return values of the generic claim, read by the thunk.
pub(crate) const GENERIC_STOCK: u32 = 0;
pub(crate) const GENERIC_NATIVE: u32 = 1;
pub(crate) const GENERIC_STOP: u32 = 2;
pub(crate) const GENERIC_EXHAUSTED: u32 = 3;

/// Observed constructor argument pairs over all 35 call sites of ELF
/// 02F38DC0: (kind, policy) is (1,2), (2,1) or (2,2); nothing else is admitted.
const GENERIC_KEYS: [(u8, u8); 3] = [(1, 2), (2, 1), (2, 2)];

/// s589tex (r62 row-189 stage `03C589F0`): `03C5993D` (hash D1C493E9, kind 1, policy 2) and
/// `03C59958` (hash 8EFB512F, kind 2, policy 1) construct the two particle-ambient named shells
/// (cells `0BE44D58`/`0BE44D60`) through the generic claim; pinned so a narrowed key set fails.
#[cfg(test)]
mod s589tex_generic_keys {
    #[test]
    fn particle_ambient_shells_are_generic_keys() {
        let pins: [(u32, (u8, u8)); 2] = [(0x03C5_9942, (1, 2)), (0x03C5_995D, (2, 1))];
        for (ret, key) in pins {
            assert!(super::GENERIC_KEYS.contains(&key), "{ret:08X}");
        }
    }
}

/// w2-09 (wave-2 census): `02997A00` (water setup, `0650C910 -> 02997A00`) builds its two named
/// shells at `02997FA9` (cell `0B3D3588`, hash 84EF7745, kind 1, policy 2) and `02997FC4` (cell
/// `0B3D3590`, hash 76E7D27C, kind 2, policy 1) through the generic claim; their retirement is
/// `062C8AF0 -> 03E11690` (the generic destructor bridge). Pinned so a narrowed key set fails.
#[cfg(test)]
mod w2_09_generic_keys {
    #[test]
    fn water_shells_are_generic_keys() {
        let pins: [(u32, (u8, u8)); 2] = [(0x0299_7FAE, (1, 2)), (0x0299_7FC9, (2, 1))];
        for (ret, key) in pins {
            assert!(super::GENERIC_KEYS.contains(&key), "{ret:08X}");
        }
    }
}

// w2-18: the water callback's four CPU shells take the caller-agnostic claim.
// The two-shell wrapper JMP at 02F38DB0 has no local return; the exact
// 038701F0 graph chain is pinned by the named-scopes installer/PE test.
#[cfg(test)]
#[test]
fn w2_18_water_shells_are_generic_keys() {
    let rows = [
        (sv_core::sym!("Row181RestScopeCallsAnchor59") as u32, (1, 2)),
        (sv_core::sym!("Row181RestScopeCallsAnchor60") as u32, (2, 1)),
        (sv_core::sym!("Row181RestScopeCallsAnchor61") as u32, (1, 2)),
        (sv_core::sym!("Row181RestScopeCallsAnchor62") as u32, (2, 1)),
    ];
    for (site, key) in rows {
        assert!(GENERIC_KEYS.contains(&key), "ELF site {site:08X}");
    }
}

// w2-20: water reaches the generic constructor; PED uses the same keys if
// the existing native skinning prelude declines (otherwise skips to 05B990D1).
#[cfg(test)]
#[test]
fn w2_20_row181_named_scopes_keep_generic_admission() {
    let rows = [
        (0x0650_D3B5, (1, 2)),
        (0x0650_D3D0, (2, 1)),
        (0x0650_D3EB, (1, 2)),
        (0x0650_D406, (2, 1)),
        (0x05B9_9065, (1, 2)),
        (0x05B9_9080, (2, 1)),
        (0x05B9_909B, (1, 2)),
        (0x05B9_90B6, (2, 1)),
        (sv_core::sym!("Row181EffectsRow181EffectsAnchor29") as u32, (1, 2)),
    ];
    for (ret, key) in rows {
        assert!(GENERIC_KEYS.contains(&key), "{ret:08X}");
    }
}

/// Generic claim for every caller of the stock constructor that is not one of
/// the five hair or six compute-graph registrations. It runs at the same
/// cut as the hair claim (after the 0x58-byte shell is initialised, before the
/// stock freelist pop that precedes the null `RetailNamedRegistryRecordBacking`
/// store). Contract: 0 replays stock (also when the stock backing is live, the
/// shell is null, or the key is outside the observed set), 1 rejoins 02F38EC5
/// with the real hash at shell+8 and a null completion address at shell+0x50,
/// 2 traps, 3 takes the stock registry-full INT 41 (all 128 slots in use).
///
/// Readers of shell+0x50 (completion record polls) remain stock code. They are
/// only reached through GPU-completion consumers and fault on the null address
/// instead of reading a fabricated record; the five hair cells keep their
/// mask-bit guards and their consumers stay fenced.
///
/// # Safety
/// As [`skylinevice_prepare_row180_named_scope`]; `cell` is the stock output
/// cell (R14) and is only checked for alignment.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_generic_scope(
    image: *const u8,
    cell: *const usize,
    shell: *mut u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    bridge("generic claim", || {
        ensure!(!image.is_null(), "missing title image");
        let key = match (u8::try_from(kind), u8::try_from(policy)) {
            (Ok(k), Ok(p)) if GENERIC_KEYS.contains(&(k, p)) => (k, p),
            _ => return Ok(GENERIC_STOCK),
        };
        if shell.is_null() || shell.addr() & 15 != 0 || cell.is_null() || cell.addr() & 7 != 0 {
            return Ok(GENERIC_STOCK);
        }
        // SAFETY: the checked image maps the stock backing cell.
        if unsafe { image.add(*STOCK_BACKING).cast::<usize>().read() } != 0 {
            // A live stock namespace: the stock constructor is correct as-is.
            return Ok(GENERIC_STOCK);
        }
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        if state.is_none() {
            *state = Some(Owner {
                image: image.addr(),
                registry: NamedScopeRegistry::new()?,
                bindings: [None; CELLS_LEN],
                graph: Vec::new(),
                generic: Vec::new(),
            });
        }
        let owner = state.as_mut().context("missing scope owner")?;
        ensure!(owner.image == image.addr(), "title image changed");
        ensure!(
            owner.bindings.iter().flatten().all(|b| b.shell != shell.addr())
                && owner.graph.iter().all(|g| g.shell != shell.addr())
                && owner.generic.iter().all(|g| g.shell != shell.addr()),
            "CPU shell aliased another registration"
        );
        let handle = match owner.registry.claim(
            ScopeKey { hash, kind: key.0, policy: key.1 },
            Arc::new(()),
        ) {
            Ok(handle) => handle,
            Err(_) => return Ok(GENERIC_EXHAUSTED),
        };
        // SAFETY: disjoint fields in the fresh stock allocation, as the hair claim.
        unsafe {
            shell.add(8).cast::<u32>().write(hash);
            shell.add(0x50).cast::<usize>().write(0);
        }
        owner.generic.push(GenericScope { cell: cell.addr(), shell: shell.addr(), handle });
        Ok(GENERIC_NATIVE)
    })
}

/// Entry of the shared stock shell destructor (ELF 03E11690), which every
/// family reaches after its inline freelist push (that push is harmless on a
/// native shell: shell+0x50 and the stock backing are both null, so it only
/// rewrites the unused stock freelist head). Retire a generic or compute-graph
/// shell's native identity here, then let stock free the CPU memory. Returns 0
/// to continue with the stock destructor (also for unrelated shells) and 2 to
/// trap while a recorder still retains the scope.
///
/// # Safety
/// `shell` is the title's live shell being destroyed under its serialized
/// teardown, after recorder ingress for it has stopped.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_generic_scope(
    image: *const u8,
    shell: *mut u8,
) -> u32 {
    bridge("generic retire", || {
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        let Some(owner) = state.as_mut() else {
            return Ok(0);
        };
        if owner.image != image.addr() {
            return Ok(0);
        }
        let generic = owner.generic.iter().position(|g| g.shell == shell.addr());
        let graph = owner.graph.iter().position(|g| g.shell == shell.addr());
        let handle = match (generic, graph) {
            (Some(i), _) => owner.generic[i].handle,
            (None, Some(i)) => owner.graph[i].handle,
            (None, None) => return Ok(0),
        };
        owner.registry.ensure_quiescent(handle)?;
        // SAFETY: a registered shell is still mapped until the stock free below.
        unsafe {
            ensure!(
                shell.add(0x50).cast::<usize>().read() == 0,
                "native shell grew a completion address"
            );
        }
        owner.registry.unlink(handle)?;
        if let Some(i) = generic {
            owner.generic.swap_remove(i);
        } else if let Some(i) = graph {
            owner.graph.swap_remove(i);
        }
        if owner.bindings.iter().all(Option::is_none)
            && owner.graph.is_empty()
            && owner.generic.is_empty()
        {
            *state = None;
        }
        Ok(0)
    })
}
