//! The five Row 180 hair registrations, independent of SMH and GPU recording.
//!
//! The guest owns the CPU shell; the host owns a generation-tagged scope. Its
//! byte index is local to the native registry, not a legacy phase-bank entry.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, ensure};

use crate::startup_named_scope_registry::{NamedScopeRegistry, ScopeHandle, ScopeKey};

const PE_SHIFT: usize = 0x10000;
const STOCK_BACKING: usize = 0x0e3bef00 + PE_SHIFT;
const CELLS: [(usize, u32, u8, u8); 5] = [
    (0x0bf00068, 0x825c49f7, 1, 2),
    (0x0bf00070, 0xb3eeca53, 2, 1),
    (0x0bf00078, 0xb5534d20, 2, 2),
    (0x0bf00088, 0x082d9447, 1, 2),
    (0x0bf00090, 0xe6338380, 2, 1),
];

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

const GRAPH: [GraphEntry; 6] = [
    // 038701F0 compute_graph_ops: sub_2F38D60(obj, 59994470, 1EF94FC0).
    GraphEntry { hash: 0x5999_4470, kind: 1, policy: 2, pair: 0, second: false, static_cell: None },
    GraphEntry { hash: 0x1ef9_4fc0, kind: 2, policy: 1, pair: 0, second: true, static_cell: None },
    // 02997010 ped_standard_head_cs: sub_2F38D60(obj, 5019564C, 60257299).
    GraphEntry { hash: 0x5019_564c, kind: 1, policy: 2, pair: 1, second: false, static_cell: None },
    GraphEntry { hash: 0x6025_7299, kind: 2, policy: 1, pair: 1, second: true, static_cell: None },
    // 02F365B0 global pair BEFBC60/BEFBC68.
    GraphEntry { hash: 0x56a2_2f7a, kind: 1, policy: 2, pair: 2, second: false, static_cell: Some(0x0befbc60) },
    GraphEntry { hash: 0xf87e_20c3, kind: 2, policy: 1, pair: 2, second: true, static_cell: Some(0x0befbc68) },
];

struct GraphScope {
    entry: usize,
    cell: usize,
    shell: usize,
    handle: ScopeHandle,
}

struct Owner {
    image: usize,
    registry: NamedScopeRegistry,
    bindings: [Option<BoundScope>; CELLS.len()],
    graph: Vec<GraphScope>,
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
                image.add(STOCK_BACKING).cast::<usize>().read() == 0,
                "stock completion backing is active; a mixed namespace is not implemented"
            );
        }
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        if state.is_none() {
            ensure!(index == 0, "first named registration out of order");
            *state = Some(Owner {
                image: image.addr(),
                registry: NamedScopeRegistry::new()?,
                bindings: [None; CELLS.len()],
                graph: Vec::new(),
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
                .all(|b| b.shell != shell.addr()),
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
                image.add(STOCK_BACKING).cast::<usize>().read() == 0,
                "stock completion backing is active; a mixed namespace is not implemented"
            );
        }
        let mut state = OWNER.lock().ok().context("owner lock poisoned")?;
        if state.is_none() {
            *state = Some(Owner {
                image: image.addr(),
                registry: NamedScopeRegistry::new()?,
                bindings: [None; CELLS.len()],
                graph: Vec::new(),
            });
        }
        let owner = state.as_mut().context("missing scope owner")?;
        ensure!(owner.image == image.addr(), "title image changed");
        ensure!(
            owner.graph.iter().all(|b| b.entry != entry && b.shell != shell.addr() && b.cell != cell.addr()),
            "repeated graph registration or aliased shell/cell"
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
        .or_else(|| owner.graph.iter().find(|g| g.shell == shell).map(|g| g.handle));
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
        if owner.bindings.iter().all(Option::is_none) && owner.graph.is_empty() {
            *state = None;
        }
        Ok(1)
    })
}
