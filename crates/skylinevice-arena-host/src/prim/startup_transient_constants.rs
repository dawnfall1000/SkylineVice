//! Native owner of `PublishTransientShaderConstantRecord` (`00090520`, S3 CN-A), entry-cut by
//! `installers/prim/attach_ps5_transient_constants.py`. ELF VAs; PE RVA = VA + 0x10000.
//!
//! # Stock contract (`target/pseudoc/00/00090520.c`)
//!
//! `00090520(ctx, u16 id, src, bytes)`, 146 callers (`02499A20` hair key-bank mip item, UI stage
//! constants `009210C0`, drawable/model passes, post passes, ...):
//!
//! * `bytes != 0`: allocates `bytes` (16-aligned, from the top) in the context's console DCB
//!   command segment — rolling over to a fresh legacy segment through `sceAgcDcbJump`,
//!   `sceAgcDcbCondExec`, `sceAgcCbNopGetSize` when full — bumps that segment's refcount, copies
//!   the payload, then publishes it: `ctx+0x5540+8*slot := ctx+0x73C0+0x40*slot` (record cell),
//!   cell `+0x18` = copy, `+0x08` = `bytes >> 4`, `+0x0C` = `old & 0xF000 | 0x10`,
//!   `ctx+0x20 |= 0x1000 << lane` (`slot = id >> 2`, `lane = id & 3`). Returns the copy.
//! * `bytes == 0`: CPU only (the cut replays it): a bound slot is cleared, dirty bit set,
//!   `ReplaceLegacyConstantSlotRefAndRelease(ctx, slot, 0)`, pending cell `ctx+0x7080+2*slot = 0`.
//! * The returned pointer is only handed to `ReplaceLegacyConstantSlotRefAndRelease 009308D0`,
//!   which stores it at `ctx+0xDAC0+8*slot` and later releases it by legacy segment refcount.
//!
//! # Native owner
//!
//! The title-built payload is kept: it is copied now (callers pass stack temporaries, e.g.
//! `02499A20`'s 64-byte per-mip record) into an owned, 16-byte padded host copy. The title-visible
//! stores are replayed in stock order with cell `+0x18` = that copy, so every stock CPU reader of
//! the cell sees exactly the stock shape. The cut returns 0: no legacy console segment is
//! referenced or refcounted, and `009308D0` releases nothing for these slots.
//!
//! Readers: a registered slot resolver (`startup_reader_draws::register_slot_resolver`) answers a
//! table-F key whose word is this context's record cell and whose `+0x18` is the owner's current
//! copy with `SlotView::Cpu { copy, len }`; `compute_descriptors` / the draw join upload it on the
//! recording's upload owner. A cell some other primitive rewrote (different `+0x18`) is not
//! claimed. The publish is mirrored into the context's native bind tables
//! (`bind_tables::context`, class 3, `Bound::PendingCpu`) for S5.
//!
//! Null context (t_c2645562): in world the context is null. Stock would store into it, so the
//! cut never replays stock there: the payload is copied into the lane's native compute-item
//! record and published as that slot's pending CPU constants in the lane's `BindTables` compute
//! domain (`startup_compute_item::publish_constants`); no pointer is written into title memory.
//! `bytes == 0` is the unpublish arm on the same record. A payload outside the copy contract is a
//! log-once skip (returns 1).
//!
//! Lifetime: a copy lives until four later publishes of the same (context, slot); readers consume
//! it synchronously at the draw/dispatch entry. Not `bind_tables::constants::publish_transient`:
//! that needs a `FrameRing` whose pages retire on a native job's frame timeline, which title
//! contexts do not have yet (S5).

use crate::startup_reader_draws::{self as draws, SlotKey, SlotView, Table};
use anyhow::{Context, Result, ensure};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, Once};
use sv_prim::bind_tables::{self, SlotClass};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

const CTX_DIRTY: usize = 0x20;
const CTX_SLOTS_F: usize = 0x5540;
const CTX_RECORDS: usize = 0x73C0;
const RECORD_BYTES: usize = 0x40;
const RECORD_VEC4: usize = 0x08;
const RECORD_FLAGS: usize = 0x0C;
const RECORD_DATA: usize = 0x18;
/// Copies kept per (context, slot) beyond the current one.
const HISTORY: usize = 4;
/// Largest padded payload the pending-length mirror (u16) can carry.
const MAX_BYTES: u64 = 0xFFF0;

struct Published {
    /// Front = current copy (16-byte padded).
    copies: VecDeque<Box<[u8]>>,
    len: usize,
}

static COPIES: Mutex<Option<HashMap<(usize, u16), Published>>> = Mutex::new(None);
static RESOLVER: Once = Once::new();

/// Record cell of class-3 `slot` in `ctx`.
fn record_cell(ctx: usize, slot: usize) -> usize {
    ctx + CTX_RECORDS + RECORD_BYTES * slot
}

/// Padded copy of the title payload (zero tail to the next 16 bytes: the stock vector count
/// rounds down, a vec4 read of the last row stays inside the upload).
fn padded_copy(payload: &[u8]) -> Box<[u8]> {
    let mut copy = vec![0u8; payload.len().div_ceil(16) * 16];
    copy[..payload.len()].copy_from_slice(payload);
    copy.into_boxed_slice()
}

/// Title-visible stores of the stock publish arm (`000905C5..000905F8`), in stock order.
///
/// # Safety
/// `ctx` is the live title renderer context; `slot < C3_SLOTS`.
unsafe fn replay_stores(ctx: usize, id: u16, slot: usize, data: usize, bytes: u64) {
    let cell = record_cell(ctx, slot);
    unsafe {
        ((ctx + CTX_SLOTS_F + 8 * slot) as *mut usize).write_unaligned(cell);
        ((cell + RECORD_DATA) as *mut usize).write_unaligned(data);
        ((cell + RECORD_VEC4) as *mut u32).write_unaligned((bytes >> 4) as u32);
        let flags = (cell + RECORD_FLAGS) as *mut u16;
        flags.write_unaligned((flags.read_unaligned() & 0xF000) | 0x10);
        let dirty = (ctx + CTX_DIRTY) as *mut u64;
        dirty.write_unaligned(dirty.read_unaligned() | SlotClass::C3.dirty_bit(id));
    }
}

fn remember(ctx: usize, slot: u16, copy: Box<[u8]>) -> Result<usize> {
    let mut all = COPIES.lock().ok().context("transient constant owner poisoned")?;
    let entry = all
        .get_or_insert_with(HashMap::new)
        .entry((ctx, slot))
        .or_insert_with(|| Published { copies: VecDeque::new(), len: 0 });
    let ptr = copy.as_ptr() as usize;
    entry.len = copy.len();
    entry.copies.push_front(copy);
    entry.copies.truncate(HISTORY + 1);
    Ok(ptr)
}

/// The current copy of (ctx, slot): (pointer, padded length).
fn current(ctx: usize, slot: u16) -> Option<(usize, usize)> {
    let all = COPIES.lock().ok()?;
    let entry = all.as_ref()?.get(&(ctx, slot))?;
    entry.copies.front().map(|c| (c.as_ptr() as usize, entry.len))
}

/// Reader owner resolver: a table-F word that is `ctx`'s own record cell for the key's slot and
/// whose `+0x18` is this owner's current copy.
fn resolve_slot(_image: usize, ctx: usize, key: SlotKey, word: usize) -> Option<SlotView> {
    if key.table != Table::F || ctx == 0 || word != record_cell(ctx, usize::from(key.slot)) {
        return None;
    }
    let (ptr, len) = current(ctx, key.slot)?;
    let data = unsafe { (word as *const usize).add(RECORD_DATA / 8).read_unaligned() };
    (data == ptr).then_some(SlotView::Cpu { ptr, len })
}

fn mirror(ctx: usize, id: u16, publish: Option<(usize, u16)>) -> Result<()> {
    let Some(key) = bind_tables::ContextKey::title(ctx) else { return Ok(()) };
    match publish {
        Some((ptr, len)) => bind_tables::context::with_tables(key, false, |tables| {
            tables.gfx.bind_pending_cpu(SlotClass::C3, id, ptr, len)
        }),
        None => bind_tables::context::with_existing(key, |tables| tables.gfx.bind_null(SlotClass::C3, id).map(drop))
            .unwrap_or(Ok(())),
    }
}

/// `ctx == 0`: publish into the compute item of the current native recording scope
/// (`startup_compute_item`; no scope = a named skip). Always `NATIVE` (stock would store into the
/// absent context); failures are named log-once skips. Routing by producer domain is t_2055c4e1.
///
/// # Safety
/// `src` names `bytes` readable bytes when nonzero.
unsafe fn publish_null_context(image: usize, id: u16, src: usize, bytes: u64) -> u32 {
    // The caller's scope: the slot-ref continuation after this call runs in it again.
    let caller_scope = sv_frame::recording_scope::current_native_recording();
    let result = if bytes == 0 {
        crate::startup_compute_item::publish_constants(image, id, &[])
    } else if src == 0 || bytes > MAX_BYTES {
        Err(anyhow::anyhow!("src {src:#x} bytes {bytes:#x} outside the native copy contract"))
    } else {
        // Guest bytes are copied into the item before returning.
        let payload = unsafe { std::slice::from_raw_parts(src as *const u8, bytes as usize) };
        crate::startup_compute_item::publish_constants(image, id, payload)
    };
    // t_38861195: receipt for the caller's lowered slot-ref continuation (pending clear on the
    // tables this publication went to). The return VA is not forwarded by this entry cut yet.
    let result = result.and_then(|key| {
        use crate::startup_slot_ref_release::{self as release, Publication, ReceiptOwner};
        let publication = if bytes == 0 { Publication::Cleared } else { Publication::Published { generation: None } };
        let owner = ReceiptOwner::Registry { key, route: bind_tables::Route::ComputeOnly };
        let domain = sv_frame::recording_scope::Domain::Compute;
        release::record(release::receipt(owner, domain, SlotClass::C3, id, publication, caller_scope, None)?);
        Ok(())
    });
    if let Err(error) = result {
        sv_core::startup_guard_log::observe_once("transient constant without context skipped", u64::from(id), || {
            format!("00090520 without renderer context, id {id:#x}: {error:#}; nothing published (no context to fall through to)")
        });
    }
    NATIVE
}

/// # Safety
/// `ctx` is the live title renderer context or 0; `src` names `bytes` readable bytes when nonzero.
unsafe fn publish(image: usize, ctx: usize, id: u16, src: usize, bytes: u64) -> Result<u32> {
    if ctx == 0 {
        return Ok(unsafe { publish_null_context(image, id, src, bytes) });
    }
    let slot = usize::from(id >> 2);
    ensure!(slot < SlotClass::C3.slots(), "constant semantic id {id:#x} is outside the class-3 table");
    if bytes == 0 {
        // Stock unpublish arm is CPU only; keep the native mirror in step and replay it.
        mirror(ctx, id, None)?;
        return Ok(STOCK);
    }
    if src == 0 || bytes > MAX_BYTES {
        sv_core::startup_guard_log::observe_once("transient constant left to stock", u64::from(id), || {
            format!("00090520 ctx {ctx:#x} id {id:#x} src {src:#x} bytes {bytes:#x}: outside the native copy contract")
        });
        return Ok(STOCK);
    }
    RESOLVER.call_once(|| {
        if let Err(error) = draws::register_slot_resolver(resolve_slot) {
            eprintln!("SkylineVice transient constants: resolver registration failed: {error:#}");
        }
    });
    let payload = unsafe { std::slice::from_raw_parts(src as *const u8, bytes as usize) };
    let copy = padded_copy(payload);
    let len = u16::try_from(copy.len()).context("padded constant length")?;
    let data = remember(ctx, id >> 2, copy)?;
    unsafe { replay_stores(ctx, id, slot, data, bytes) };
    mirror(ctx, id, Some((data, len)))?;
    Ok(NATIVE)
}

/// Entry bridge (SysV): `image` = PE base, then the guest arguments of `00090520`. 0 = replay the
/// stock body, 1 = published natively (the thunk returns 0 to the caller), 2 = focused UD2.
///
/// # Safety
/// Only the byte-checked entry cut at ELF `00090520` calls this, with the caller's arguments.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_transient_constant(
    image: usize,
    ctx: usize,
    id: u32,
    src: usize,
    bytes: u64,
) -> u32 {
    match std::panic::catch_unwind(|| unsafe { publish(image, ctx, id as u16, src, bytes) }) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::observe_once("transient constant publish failed", u64::from(id as u16), || {
                format!("00090520 ctx {ctx:#x} id {:#x} bytes {bytes:#x}: {error:#}; stock replays", id as u16)
            });
            STOCK
        }
        Err(_) => {
            eprintln!("SkylineVice transient constants: publish panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_replays_the_stock_stores_and_serves_the_copy() {
        let mut ctx = vec![0u8; 0x8000].into_boxed_slice();
        let base = ctx.as_mut_ptr() as usize;
        let id: u16 = (5 << 2) | 2;
        let cell = record_cell(base, 5);
        unsafe { ((cell + RECORD_FLAGS) as *mut u16).write_unaligned(0xA00F) };
        let payload: Vec<u8> = (0..0x44u8).collect();
        let status = unsafe { publish(0, base, id, payload.as_ptr() as usize, payload.len() as u64) }.unwrap();
        assert_eq!(status, NATIVE);
        let word = unsafe { ((base + CTX_SLOTS_F + 8 * 5) as *const usize).read_unaligned() };
        assert_eq!(word, cell);
        let data = unsafe { ((cell + RECORD_DATA) as *const usize).read_unaligned() };
        assert_eq!(unsafe { ((cell + RECORD_VEC4) as *const u32).read_unaligned() }, 0x44 >> 4);
        assert_eq!(unsafe { ((cell + RECORD_FLAGS) as *const u16).read_unaligned() }, 0xA010);
        assert_eq!(unsafe { ((base + CTX_DIRTY) as *const u64).read_unaligned() }, 0x1000 << 2);
        let key = SlotKey { stage: 0, table: Table::F, slot: 5, dword: 0 };
        let Some(SlotView::Cpu { ptr, len }) = resolve_slot(0, base, key, word) else { panic!("not served") };
        assert_eq!((ptr, len), (data, 0x50));
        let served = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
        assert_eq!(&served[..0x44], &payload[..]);
        assert!(served[0x44..].iter().all(|&b| b == 0));
        // Another primitive rewrote the cell: not claimed.
        unsafe { ((cell + RECORD_DATA) as *mut usize).write_unaligned(0x1234) };
        assert!(resolve_slot(0, base, key, word).is_none());
        // Other tables and other words are never claimed.
        assert!(resolve_slot(0, base, SlotKey { table: Table::A, ..key }, word).is_none());
        assert!(resolve_slot(0, base, key, word + 8).is_none());
        bind_tables::context::retire(bind_tables::ContextKey::title(base).unwrap());
    }

    #[test]
    fn empty_publish_and_oversized_payloads_replay_stock() {
        let mut ctx = vec![0u8; 0x8000].into_boxed_slice();
        let base = ctx.as_mut_ptr() as usize;
        assert_eq!(unsafe { publish(0, base, 8, 0, 0) }.unwrap(), STOCK);
        assert_eq!(unsafe { publish(0, base, 8, 0x1000, MAX_BYTES + 1) }.unwrap(), STOCK);
        assert_eq!(unsafe { publish(0, base, 8, 0, 0x10) }.unwrap(), STOCK);
        assert!(unsafe { publish(0, base, (SlotClass::C3.slots() as u16) << 2, 0x1000, 0x10) }.is_err());
        assert!(ctx.iter().all(|&b| b == 0));
    }

    #[test]
    fn null_context_publishes_into_the_scope_item_only() {
        use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, current_native_recording, with_native_recording};
        std::thread::spawn(|| {
            const IMAGE: usize = 0x4000_0000;
            let id: u16 = (9 << 2) | 3;
            let payload = [7u8; 0x24];
            // No scope: a named skip, nothing published.
            assert_eq!(unsafe { publish_null_context(IMAGE, id, payload.as_ptr() as usize, payload.len() as u64) }, NATIVE);
            let request = ScopeRequest {
                image: IMAGE,
                frame: None,
                domain: Domain::Unspecified,
                bind_owner: BindOwner::ActiveFrame,
                producer: Producer::StockJob { fn_va: 0x0318_0380, serial: 1 },
            };
            with_native_recording(request, || {
                let owner = current_native_recording().unwrap().owner_generation;
                let status = unsafe { publish_null_context(IMAGE, id, payload.as_ptr() as usize, payload.len() as u64) };
                assert_eq!(status, NATIVE);
                let (ptr, len, published) =
                    sv_frame::renderer_context::with_compute_item(owner, |rec| rec.constant(id)).expect("item holds the copy");
                assert_eq!((len, published), (0x30, 0x24));
                assert_ne!(ptr, payload.as_ptr() as usize, "an owned copy, not the caller's stack");
                let key = bind_tables::ContextKey::native(sv_frame::renderer_context::compute_item_key(owner)).unwrap();
                let f = SlotKey { stage: 0, table: Table::F, slot: 9, dword: 0 };
                let entry = bind_tables::context::with_existing(key, |t| t.domain(true).and_then(|d| d.entry(f))).flatten().unwrap();
                assert_eq!((entry.bound.word(), entry.pending), (ptr, 0x30));
                // Unpublish arm, out-of-contract payloads and bad ids: NATIVE, never stock.
                assert_eq!(unsafe { publish_null_context(IMAGE, id, 0, 0) }, NATIVE);
                assert!(sv_frame::renderer_context::with_compute_item(owner, |rec| rec.constant(id)).is_none());
                assert_eq!(unsafe { publish_null_context(IMAGE, id, 0, 0x10) }, NATIVE);
                assert_eq!(unsafe { publish_null_context(IMAGE, id, 0x1000, MAX_BYTES + 1) }, NATIVE);
                assert_eq!(unsafe { publish_null_context(IMAGE, (SlotClass::C3.slots() as u16) << 2, payload.as_ptr() as usize, 16) }, NATIVE);
                assert!(sv_frame::renderer_context::with_compute_item(owner, |rec| rec.is_empty()));
            });
            // No title-context key was ever registered.
            assert!(bind_tables::ContextKey::title(0).is_none());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn history_keeps_recent_copies_alive() {
        let ctx = 0x7000_0000usize;
        let mut ptrs = Vec::new();
        for k in 0..(HISTORY + 3) {
            ptrs.push(remember(ctx, 3, padded_copy(&[k as u8; 16])).unwrap());
        }
        assert_eq!(current(ctx, 3).map(|c| c.0), ptrs.last().copied());
        let all = COPIES.lock().unwrap();
        assert_eq!(all.as_ref().unwrap()[&(ctx, 3)].copies.len(), HISTORY + 1);
    }
}
