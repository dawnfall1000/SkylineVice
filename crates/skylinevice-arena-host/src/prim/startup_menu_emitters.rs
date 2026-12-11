//! Native emitter admission at engine entries, before AGC state serialization.
//! No packet cursors, PM4 register values, or queue submits are consumed here.

#[cfg(test)]
#[path = "startup_menu_emitters_test.rs"]
mod tests;

use crate::startup_reader_chokes::{Lease, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{cell::RefCell, sync::Arc};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;
static DRAW_RECTANGLE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("ApplyRetailRectanglePassAndDrawState") as u32);
static DRAW_DIRECT_AUTO: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("DrawRetailDirectIndexAuto") as u32);
static DRAW_INSTANCED_INDEX: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("EmitRetailInstancedIndexedDraw") as u32);
// Stock fixture for the out-of-module test; runtime dispatch uses the symbol.
#[cfg(test)]
const DISPATCH: u32 = 0x0092_0b80;

fn dispatch_site() -> u32 {
    sv_core::sym!("RecordScheduledItemComputeDispatch") as u32
}
const COMPUTE_ENABLE: usize = 0x1e6a0;
const COMPUTE_CALLBACK: usize = 0x121a0;
const INCOMING_DIRTY: usize = 0x20;
const COMPUTE_DIRTY: usize = 0x123b8;
const CALLBACK_BITS: u64 = 0x300_0000_0000;
static DIRTY_MASK_VA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MenuEmittersDirtyMaskVa"));
const PE_BIAS: usize = 0x10000;

/// Filled by a producer that selected a prebuilt pipeline and published its
/// exact native bindings. Immutable sets (and their buffers/images) and the
/// pipeline/layout must all be held alive by `lease` until GPU retirement.
/// The producer owns barriers, descriptor compatibility, render-scope exit,
/// and any push constants other than the verified eight-byte compute payload.
#[allow(dead_code)] // called by the producer when its bind and pipeline owners are integrated
pub(crate) struct PreparedCompute {
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) descriptor_sets: Vec<vk::DescriptorSet>,
    pub(crate) max_groups: [u32; 3],
    pub(crate) push_constants: Option<[u8; 8]>,
    pub(crate) generation: u64,
    pub(crate) lease: Lease,
}

struct ScopedCompute {
    image: usize,
    ctx: usize,
    pass: Arc<PreparedCompute>,
}

thread_local! {
    static COMPUTE: RefCell<Option<ScopedCompute>> = const { RefCell::new(None) };
}

/// Scope one synchronous engine pass; it may call the shared dispatch entry
/// multiple times with different grids. This is not a cache indexed by a
/// recyclable guest address. It must not outlive the recording/pass scope.
///
/// # Safety
/// `body` must run on the active Vulkan recorder's thread, outside rendering,
/// with the same bound compute pass for its entire duration. Before invoking
/// the engine entry, the caller must establish the compute pass's dependencies
/// on that recorder and ensure no pending stock compute callback is needed.
#[allow(dead_code)]
pub(crate) unsafe fn with_compute_pass<T>(
    image: usize,
    ctx: usize,
    pass: Arc<PreparedCompute>,
    body: impl FnOnce() -> T,
) -> Result<T> {
    ensure!(image != 0 && ctx != 0, "null compute pass identity");
    COMPUTE.with(|slot| {
        let mut slot = slot.try_borrow_mut()?;
        ensure!(slot.is_none(), "nested compute pass");
        *slot = Some(ScopedCompute { image, ctx, pass });
        Ok::<(), anyhow::Error>(())
    })?;
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            // Drop the lease after ending the TLS borrow (its destructor can re-enter).
            let old = COMPUTE.with(|slot| slot.borrow_mut().take());
            drop(old);
        }
    }
    let _reset = Reset;
    Ok(body())
}

pub(crate) fn record_compute(rec: &mut Recording<'_>, pass: &PreparedCompute, groups: [u32; 3]) -> Result<()> {
    ensure!(
        pass.generation != 0 && pass.generation == rec.frame,
        "stale prepared compute generation"
    );
    let dispatch = DirectCompute {
        pipeline: pass.pipeline,
        layout: pass.layout,
        sets: &pass.descriptor_sets,
        push: pass.push_constants.as_ref().map_or(&[], |p| p.as_slice()),
        limits: pass.max_groups,
    };
    dispatch.validate(rec.command, groups)?;
    (rec.retain)(pass.lease.clone()).context("retain prepared compute pass")?;
    // SAFETY: the prepared producer and the active recorder provide the bind,
    // synchronization and lifetime contract documented on DirectCompute.
    unsafe { dispatch.encode(rec.device, rec.command, groups) };
    Ok(())
}

/// Shared final encoding (moved to sv-prim with its bind-block consumer).
pub(crate) use sv_prim::startup_direct_compute::DirectCompute;

unsafe fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Engine branches of `00920B80` a native compute recording must honour: refuses while a stock
/// compute-state callback is pending; `Ok(false)` when the dispatch-enable bit is clear (the stock
/// no-packet return at `00920C63`), `Ok(true)` when a recording is due.
///
/// # Safety
/// `ctx` is the live renderer context of the calling thread.
pub(crate) unsafe fn compute_pending_state_ok(image: usize, ctx: usize) -> Result<bool> {
    let mask = unsafe { read::<u64>(image + PE_BIAS + *DIRTY_MASK_VA + 8) };
    let dirty = (unsafe { read::<u64>(ctx + INCOMING_DIRTY) } & mask)
        | unsafe { read::<u64>(ctx + COMPUTE_DIRTY) };
    ensure!(
        dirty & CALLBACK_BITS == 0 || unsafe { read::<usize>(ctx + COMPUTE_CALLBACK) } == 0,
        "pending stock compute-state callback"
    );
    Ok(unsafe { read::<u32>(ctx + COMPUTE_ENABLE) } & 1 != 0)
}

/// te3ff (a): inside a native job scope a dispatch no owner records is skipped, never replayed.
unsafe fn dispatch(image: usize, ctx: usize, groups: [u32; 3]) -> Result<u32> {
    if ctx == 0 {
        // No renderer context (world): the lane's native compute-item record (t_c2645562).
        return unsafe { crate::startup_compute_items::dispatch(image, 0, groups) };
    }
    crate::startup_reader_draws::block_policy(image, dispatch_site, ctx, || unsafe { dispatch_owned(image, ctx, groups) })
}

unsafe fn dispatch_owned(image: usize, ctx: usize, groups: [u32; 3]) -> Result<u32> {
    let pass = COMPUTE.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|s| s.image == image && s.ctx == ctx)
            .map(|s| s.pass.clone())
    });
    let Some(pass) = pass else {
        // No scoped producer: a native effect stage at ctx+0x10 (decals, triangle clip, hair items,
        // ...) is served by the generic scheduled compute-item owner; any other stage replays stock.
        return unsafe { crate::startup_compute_items::dispatch(image, ctx, groups) };
    };
    if !unsafe { compute_pending_state_ok(image, ctx)? } {
        // 00920C63 takes the no-packet return. Do not start a recording.
        return Ok(NATIVE);
    }
    // Keep stock dirty state pending: no stock register cache was updated.
    ensure!(
        crate::startup_output::deferred_recorder(image, ctx, &mut |rec| record_compute(rec, &pass, groups))?,
        "prepared compute has no active recording for this context"
    );
    Ok(NATIVE)
}

/// te3ff (a): indirect draw/dispatch emitters cut only for the native job scope. With the
/// visibility mode pinned to 0 the mode-1/2 arms that reach them are not expected there; on the
/// thread render state block the stock body would encode through a null command cursor.
/// (symbol, stock arguments after ctx)
const BLOCK_ONLY: [(&str, &str); 7] = [
    ("EmitRetailDrawIndirectStateFlush_115B0", "args object, byte offset"),
    ("EmitRetailDrawIndirectStateFlush_14620", "args VA"),
    ("EmitRetailDrawIndexIndirectStateFlush_71980", "args VA"),
    ("EmitRetailDrawIndexIndirectStateFlush_1279C0", "args object, byte offset"),
    ("DcbIfDrawIndirectCount_Candidate", "args VA"),
    ("DcbDispatchIndirectWithStateFlush", "args object, byte offset"),
    ("RecordContextIndirectComputeDispatch", "args VA, byte offset"),
];

fn block_only_vas() -> [u32; 7] {
    static VAS: std::sync::LazyLock<[u32; 7]> = std::sync::LazyLock::new(|| {
        [
            sv_core::sym!("EmitRetailDrawIndirectStateFlush_115B0") as u32,
            sv_core::sym!("EmitRetailDrawIndirectStateFlush_14620") as u32,
            sv_core::sym!("EmitRetailDrawIndexIndirectStateFlush_71980") as u32,
            sv_core::sym!("EmitRetailDrawIndexIndirectStateFlush_1279C0") as u32,
            sv_core::sym!("DcbIfDrawIndirectCount_Candidate") as u32,
            sv_core::sym!("DcbDispatchIndirectWithStateFlush") as u32,
            sv_core::sym!("RecordContextIndirectComputeDispatch") as u32,
        ]
    });
    *VAS
}

/// Index of `entry` in [`BLOCK_ONLY`].
fn block_only_entry(entry: u32) -> Option<usize> {
    block_only_vas().iter().position(|&va| va == entry)
}

/// Block scope: log once, count, skip (NATIVE). Any other context: replay stock unchanged.
fn block_only(image: usize, entry: u32, ctx: usize, args: [u32; 3]) -> u32 {
    block_only_with(crate::startup_reader_draws::in_block_scope(ctx), image, entry, ctx, args)
}

fn block_only_with(block: bool, image: usize, entry: u32, ctx: usize, args: [u32; 3]) -> u32 {
    if !block {
        return STOCK;
    }
    let (name, shape) = block_only_entry(entry).map_or(("unknown", "?"), |i| BLOCK_ONLY[i]);
    crate::startup_reader_draws::skip_in_block(
        image,
        entry,
        ctx,
        &format!(
            "{name} ({shape}; low dwords {:#x} {:#x} {:#x}) reached in a native job scope; visibility mode is pinned \
             to 0, so this indirect arm has no native owner",
            args[0], args[1], args[2]
        ),
    );
    NATIVE
}

/// Only the block owns the native world mesh route; the existing reader still owns menu draws.
unsafe fn direct_auto_entry(image: usize, ctx: usize, count: u32) -> Result<u32> {
    direct_auto_for_context(ctx, || Ok(crate::native_geometry::mesh_route::draw_direct_index_auto(image, ctx, count)), || {
        unsafe { crate::startup_reader_draws::direct_auto_entry(image, ctx, count) }
    })
}

fn direct_auto_for_context<T>(ctx: usize, block: impl FnOnce() -> T, reader: impl FnOnce() -> T) -> T {
    if sv_frame::thread_render_state::is_state_block(ctx) { block() } else { reader() }
}

#[cfg(test)]
#[test]
fn direct_auto_delegates_only_for_the_state_block() {
    let mut tls_area = [0usize; 16];
    let tls = tls_area.as_mut_ptr() as usize + 8 * size_of::<usize>();
    assert_eq!(direct_auto_for_context(0, || panic!("null ctx is not a block"), || 7), 7);
    let scope = sv_frame::thread_render_state::enter(0x1_0000, tls, 0).unwrap();
    assert_eq!(direct_auto_for_context(scope.ctx(), || NATIVE, || panic!("block cannot replay")), NATIVE);
    assert_eq!(direct_auto_for_context(tls, || panic!("unowned ctx is not a block"), || 7), 7);
}

/// Shared SysV marshalling: (image, ELF entry, ctx, RSI, RDX, RCX, R8).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_menu_emit(
    image: usize,
    entry: u32,
    ctx: usize,
    a: u32,
    b: u32,
    c: u32,
    d: u32,
) -> u32 {
    match std::panic::catch_unwind(|| match entry {
        candidate if candidate == *DRAW_RECTANGLE => unsafe {
            crate::startup_reader_draws::rectangle_entry(image, ctx, a, b, c)
        },
        candidate if candidate == *DRAW_DIRECT_AUTO => unsafe { direct_auto_entry(image, ctx, a) },
        candidate if candidate == *DRAW_INSTANCED_INDEX => unsafe {
            crate::startup_reader_draws::instanced_index_entry(image, ctx, a, b, c, d)
        },
        candidate if candidate == dispatch_site() => unsafe { dispatch(image, ctx, [a, b, c]) },
        candidate if block_only_entry(candidate).is_some() => Ok(block_only(image, candidate, ctx, [a, b, c])),
        _ => anyhow::bail!("unknown emitter entry {entry:#x}"),
    }) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice menu emitter {entry:#010x}: {err:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice menu emitter {entry:#010x} panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod te3ff_block_scope_tests {
    use super::*;

    /// te3ff (a): the seven indirect entry cuts are known by symbol, skip (NATIVE) inside a native
    /// job scope and replay stock (STOCK) for any other context.
    #[test]
    fn block_only_entries_skip_in_scope_and_replay_outside() {
        let vas = block_only_vas();
        assert_eq!(
            vas,
            [0x0001_15B0, 0x0001_4620, 0x0007_1980, 0x0012_79C0, 0x002C_73E0, 0x0092_3CB0, 0x0853_5A00],
            "E14 entry VAs"
        );
        for (i, &va) in vas.iter().enumerate() {
            assert_eq!(block_only_entry(va), Some(i));
            assert_eq!(block_only_with(false, 0, va, 0x1234_0000, [1, 2, 3]), STOCK, "{va:#x} outside the scope");
            assert_eq!(block_only_with(true, 0, va, 0, [1, 2, 3]), NATIVE, "{va:#x} inside the scope");
        }
        assert_eq!(block_only_entry(dispatch_site()), None, "00920B80 keeps its own owner");
        assert_eq!(block_only_entry(0x0001_F280), None, "0001F280 is not a block-only cut");
        // A non-block context reaching the real entry replays stock.
        assert_eq!(block_only(0, vas[0], 0x1234_0000, [0; 3]), STOCK);
    }
}
