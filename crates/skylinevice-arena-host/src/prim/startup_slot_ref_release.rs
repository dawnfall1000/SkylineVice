//! Null-context slot-ref release continuations (t_38861195; review batch 1 Critical 2; contract
//! `docs/engine/boundary-coverage/contracts/null-ctx-constants-and-release.md` section 2). ELF
//! VAs; PE RVA = VA + 0x10000.
//!
//! # Stock
//!
//! Every caller of the two shared publishers continues through the context:
//!
//! | publisher | class | leaf (old ref) | pending word |
//! |---|---|---|---|
//! | `00090520` CN-A | C3 | `009308D0` `[ctx+8*slot+DAC0]` | `[ctx+2*slot+7080]` |
//! | `00090C10` CN-G | C0 | `0092E0D0` `[ctx+8*slot+E780]` | `[ctx+2*slot+6200]` |
//!
//! The leaf reads the old legacy ref before testing anything, releases its segment refcount (and
//! rolls the segment over on the last ref), stores the new receipt; the caller then zeroes the
//! pending word. 312 callers call the leaf, 19 inline it
//! (`docs/engine/boundary-coverage/slot-ref-continuations.tsv`).
//!
//! # Native owner
//!
//! With a null context the publisher entry cuts publish natively and return 0 ("no legacy ref").
//! `installers/prim/attach_ps5_slot_ref_continuations.py` lowers each continuation window: a live
//! context runs the stock instructions; a null one calls [`skylinevice_slot_ref_continuation`]
//! and resumes after the pending-word store. There is no legacy ref table without a context, so
//! the native equivalent of the old-ref replacement is: nothing to release (the slot swap of the
//! publication already dropped the previous binding's lease; recorded work keeps its own
//! clones). The pending-word clear is applied to the bind tables the publication actually went
//! to, named by the host-only [`SlotRefReceipt`] the publisher recorded on this thread:
//! `{scope (invocation, recording, owner), bind owner, domain, class, slot, publication,
//! expected publisher return}`. It clears pending CPU metadata only
//! ([`sv_prim::bind_tables::finalize_slot_ref`]); the new binding survives. CN-A compute receipts
//! identify recording-owned transient uploads. Deferred graphics receipts have no native pending
//! metadata to clear and do not touch either bank.
//!
//! A continuation without a matching receipt (nothing was published natively, or the receipt
//! belongs to another producer invocation, class, slot or site) mutates nothing: a foreign or
//! unpaired receipt never clears an unrelated bank. A nonzero legacy ref with a null context is a
//! ref no native owner minted: named stop.
//!
//! # Receipt identity (t_e36e5291, review of 1d09536c finding 3)
//!
//! * A receipt that carries `Some(publisher_return)` matches only the continuation of that
//!   return. `None` is accepted only from the legacy CN-A null arm (class 3; its entry cut does
//!   not forward the return yet, t_acf60ba0) and matches class-3 continuations only;
//!   [`receipt`] refuses `None` for any other class.
//! * A generation mismatch on the receipt's tables clears nothing
//!   ([`SlotRefFinal::KeptOtherPublish`], logged once).
//! * Job-services (deferred CN-G) publications: the publish op records the receipt when the
//!   job applies the upload at drain ([`applied`]); a failed upload cancels it ([`cancel`]). The
//!   continuation queues its clear behind the publish (FIFO, same thread) and consumes the
//!   receipt at drain ([`clear_at_drain`]); without an applied receipt the clear is cancelled.
//!
//! The leaf entries themselves ([`skylinevice_slot_ref_leaf_null`]) are reached with a null
//! context only from a caller whose continuation is not lowered; returning would hand control to
//! that caller's null-context store, so they stop by name, except at an individually proved
//! standalone release ([`STANDALONE_RELEASES`], none proved yet), where the native equivalent is a
//! no-op that leaves any replacement binding the caller installed untouched.

use std::cell::RefCell;

use anyhow::{Context, Result, bail, ensure};
use sv_frame::frame_graph::{DeferredJobOp, JobServices, defer_to_running_job, job_running_on_thread};
use sv_frame::recording_scope::{self as scope, Domain, RecordingScope};
use sv_prim::bind_tables::{self, ContextKey, Route, SlotClass, SlotRefFinal, finalize_slot_ref};

use crate::native_mainview::services::ArenaBindTables;

/// Continue at the lowered rejoin (leaf: return to the caller).
pub(crate) const CONTINUE: u32 = 1;
/// Focused UD2.
pub(crate) const STOP: u32 = 2;

const PE_SHIFT: usize = 0x10000;

/// Unpaired leaf call sites (ELF return VA) whose caller continuation is proved not to touch the
/// renderer context after the leaf returns. None is proved yet: every scanned unpaired caller
/// clears the pending word through the context next.
pub(crate) const STANDALONE_RELEASES: &[u32] = &[];

/// The tables a publication went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReceiptOwner {
    /// Deferred graphics publication: no native table or pending metadata was created.
    NoBinding,
    /// Thread-local registry tables (`bind_tables::context`), e.g. a compute item of the scope.
    Registry { key: ContextKey, route: Route },
    /// The running native job's `ArenaBindTables`: recorded by the publish op when the job
    /// applies the upload at drain; consumed by the continuation's clear, queued after the
    /// publication (the job applies deferred operations in FIFO order).
    JobServices { route: Route },
}

/// What the publisher did to the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Publication {
    /// Nonempty publication (`generation` when the binding carries one).
    Published { generation: Option<u64> },
    /// `bytes == 0`: the slot was unpublished.
    Cleared,
}

impl Publication {
    fn generation(self) -> Option<u64> {
        match self {
            Publication::Published { generation } => generation,
            Publication::Cleared => None,
        }
    }
}

/// Host-only receipt of one null-context publication, consumed by its continuation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SlotRefReceipt {
    /// The scope current at the publisher call (the caller's): invocation, recording, owner.
    pub scope: Option<RecordingScope>,
    pub owner: ReceiptOwner,
    pub domain: Domain,
    pub class: SlotClass,
    /// Slot index (`semantic >> 2`), what the continuation receives in `rsi`.
    pub slot: u16,
    pub publication: Publication,
    /// ELF return VA of the publisher call (the expected continuation). `None` only for the
    /// legacy CN-A null arm (class 3, return not forwarded yet: t_acf60ba0), which then matches
    /// class-3 continuations by scope/slot; every other receipt must carry the return.
    pub publisher_return: Option<u32>,
}

/// Receipts kept per thread: a publication whose continuation never ran is superseded.
const MAX_RECEIPTS: usize = 16;

thread_local! {
    static RECEIPTS: RefCell<Vec<SlotRefReceipt>> = const { RefCell::new(Vec::new()) };
}

fn deferred(receipt: &SlotRefReceipt) -> bool {
    matches!(receipt.owner, ReceiptOwner::JobServices { .. })
}

/// Record a publication's receipt (replaces an unconsumed one of the same class, slot and owner
/// kind: an immediate registry receipt and an applied job-services one never replace each other).
pub(crate) fn record(receipt: SlotRefReceipt) {
    RECEIPTS.with_borrow_mut(|all| {
        all.retain(|r| (r.class, r.slot, deferred(r)) != (receipt.class, receipt.slot, deferred(&receipt)));
        if all.len() >= MAX_RECEIPTS {
            let dropped = all.remove(0);
            sv_core::startup_guard_log::observe_once("slot-ref receipt superseded", u64::from(dropped.slot), || {
                format!("SkylineVice slot refs: receipt {dropped:?} dropped unconsumed ({MAX_RECEIPTS} pending on this thread)")
            });
        }
        all.push(receipt);
    });
}

/// Same producer invocation, recording and worker (or both unscoped).
fn same_scope(receipt: Option<RecordingScope>, current: Option<RecordingScope>) -> bool {
    match (receipt, current) {
        (None, None) => true,
        (Some(a), Some(b)) => a.producer_invocation == b.producer_invocation && a.owner_generation == b.owner_generation
            && a.bind_owner == b.bind_owner && a.owner == b.owner && a.image == b.image
            && (a.frame.is_none() || b.frame.is_none() || a.frame == b.frame),
        _ => false,
    }
}

enum Taken {
    Matched(SlotRefReceipt),
    /// The thread's receipt for this class/slot belongs to another invocation or site: kept for
    /// its own continuation.
    Foreign(SlotRefReceipt),
    None,
}

/// Whether `receipt` names the continuation returning to `publisher_return`: an exact return,
/// or (legacy CN-A null arm only) no return on a class-3 receipt.
fn same_site(receipt: &SlotRefReceipt, publisher_return: u32) -> bool {
    match receipt.publisher_return {
        Some(ret) => ret == publisher_return,
        None => receipt.class == SlotClass::C3,
    }
}

/// `at_drain` = the job's deferred queue is applying the continuation's clear: only applied
/// job-services receipts are candidates; at the continuation call only immediate ones.
fn take(class: SlotClass, slot: u16, publisher_return: u32, current: Option<RecordingScope>, at_drain: bool) -> Taken {
    RECEIPTS.with_borrow_mut(|all| {
        let Some(at) = all.iter().rposition(|r| r.class == class && r.slot == slot && deferred(r) == at_drain) else { return Taken::None };
        let r = all[at];
        if !same_site(&r, publisher_return) || !same_scope(r.scope, current) {
            return Taken::Foreign(r);
        }
        all.remove(at);
        Taken::Matched(r)
    })
}

/// The job applied a deferred publication at drain: its receipt becomes consumable by the
/// continuation's clear queued behind it.
pub(crate) fn applied(receipt: SlotRefReceipt) {
    record(receipt);
}

/// A deferred publication failed at drain: cancel the queued clear of that slot (an earlier
/// applied receipt of the same class and slot must not stand in for it).
pub(crate) fn cancel(class: SlotClass, slot: u16, publisher_return: Option<u32>) {
    let dropped = RECEIPTS.with_borrow_mut(|all| {
        let before = all.len();
        all.retain(|r| !(deferred(r) && r.class == class && r.slot == slot));
        before - all.len()
    });
    sv_core::startup_guard_log::observe_once("slot-ref deferred upload failed", u64::from(publisher_return.unwrap_or(0)), || {
        format!(
            "SkylineVice slot refs: deferred {class:?} slot {slot} upload (publisher return {publisher_return:08X?}) failed at drain; \
             its continuation clear is cancelled ({dropped} stale receipt(s) dropped)"
        )
    });
}

fn log_final(class: SlotClass, slot: usize, outcome: SlotRefFinal) {
    match outcome {
        SlotRefFinal::Cleared => {}
        SlotRefFinal::KeptPendingCpu => sv_core::startup_guard_log::observe_once("slot-ref continuation kept pending CPU", ((class as u64) << 16) | slot as u64, || {
            format!("SkylineVice slot refs: {class:?} slot {slot} is a pending CPU binding; its pending length stays (owned-ring migration pending)")
        }),
        SlotRefFinal::KeptOtherPublish => sv_core::startup_guard_log::observe_once("slot-ref continuation other generation", ((class as u64) << 16) | slot as u64, || {
            format!("SkylineVice slot refs: {class:?} slot {slot} holds another publish than the receipt's; nothing cleared, binding kept")
        }),
    }
}

/// Drain side of a job-services continuation: consume the applied receipt of this continuation
/// and clear on the job's own tables. `Ok(false)` = no applied receipt (the upload failed or
/// never ran): the clear is cancelled.
pub(crate) fn clear_at_drain(tables: &mut bind_tables::BindTables, class: SlotClass, slot: u16, publisher_return: u32, scope: Option<RecordingScope>) -> Result<bool> {
    match take(class, slot, publisher_return, scope, true) {
        Taken::Matched(receipt) => {
            let ReceiptOwner::JobServices { route } = receipt.owner else { bail!("drain receipt without a job-services owner") };
            let outcome = finalize_slot_ref(tables, route, class, usize::from(slot), receipt.publication.generation())?;
            log_final(class, usize::from(slot), outcome);
            Ok(true)
        }
        Taken::Foreign(receipt) => {
            sv_core::startup_guard_log::observe_once("slot-ref drain foreign receipt", u64::from(publisher_return), || {
                format!("SkylineVice slot refs: publisher return {publisher_return:08X} {class:?} slot {slot}: the applied receipt {receipt:?} is not this continuation's; nothing cleared")
            });
            Ok(false)
        }
        Taken::None => {
            sv_core::startup_guard_log::observe_once("slot-ref drain clear cancelled", u64::from(publisher_return), || {
                format!("SkylineVice slot refs: publisher return {publisher_return:08X} {class:?} slot {slot}: no applied upload at drain; clear cancelled")
            });
            Ok(false)
        }
    }
}

/// Immediate (registry) receipt: clear on the publication's own tables now.
fn finalize(receipt: SlotRefReceipt) -> Result<()> {
    let (class, slot, generation) = (receipt.class, usize::from(receipt.slot), receipt.publication.generation());
    let (key, route) = match receipt.owner {
        // Deferred graphics publication (c679c719): no native table or pending metadata exists.
        ReceiptOwner::NoBinding => return Ok(()),
        ReceiptOwner::Registry { key, route } => (key, route),
        ReceiptOwner::JobServices { .. } => bail!("job-services receipts are consumed at drain"),
    };
    let outcome = bind_tables::context::with_existing(key, |tables| finalize_slot_ref(tables, route, class, slot, generation))
        .context("the publication's bind tables were retired before its continuation")??;
    log_final(class, slot, outcome);
    Ok(())
}

/// Queue the continuation's clear behind a deferred (job-services) publication of this thread's
/// running job. At drain it consumes the receipt the publish op recorded when it applied.
fn queue_drain_clear(class: SlotClass, slot: u16, publisher_return: u32, scope: Option<RecordingScope>) -> bool {
    let apply = Box::new(move |services: &mut JobServices<'_>| {
        let mut clear = || {
            let binds = services
                .binds
                .as_deref_mut()
                .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
                .context("slot-ref continuation without the job's native bind tables")?;
            clear_at_drain(&mut binds.tables, class, slot, publisher_return, scope).map(drop)
        };
        clear().with_context(|| format!("{class:?} slot-ref continuation at publisher return VA {publisher_return:#010x}"))
    });
    // t_89406ee2 WIP: a failed C3 continuation fails the job (RequiredServices); C0 stays best effort.
    let op = if class == SlotClass::C3 { DeferredJobOp::RequiredServices(apply) } else { DeferredJobOp::Services(apply) };
    defer_to_running_job(op).is_ok()
}

fn class_of(word: u32) -> Option<SlotClass> {
    match word {
        0 => Some(SlotClass::C0),
        3 => Some(SlotClass::C3),
        _ => None,
    }
}

/// Continuation of the publisher call returning to `publisher_return` with a null context.
pub(crate) fn continue_after_publication(publisher_return: u32, class: SlotClass, slot: u64, legacy_ref: u64) -> u32 {
    let site = u64::from(publisher_return);
    if legacy_ref != 0 {
        sv_core::startup_guard_log::observe_once("slot-ref continuation with a legacy ref", site, || {
            format!("SkylineVice slot refs: publisher return {publisher_return:08X} hands a legacy ref {legacy_ref:#x} to the {class:?} release with no renderer context (no native owner minted it); stop")
        });
        return STOP;
    }
    let Some(slot) = u16::try_from(slot).ok().filter(|&s| usize::from(s) < class.slots()) else {
        sv_core::startup_guard_log::observe_once("slot-ref continuation slot", site, || {
            format!("SkylineVice slot refs: publisher return {publisher_return:08X}: slot {slot:#x} outside the {class:?} table; stop")
        });
        return STOP;
    };
    let current = scope::current_native_recording();
    match take(class, slot, publisher_return, current, false) {
        // A deferred CN-G publication applies at drain: the clear follows it in the job's queue.
        Taken::None if class == SlotClass::C0 && job_running_on_thread() && queue_drain_clear(class, slot, publisher_return, current) => {}
        Taken::Matched(receipt) => {
            if let Err(error) = finalize(receipt) {
                sv_core::startup_guard_log::observe_once("slot-ref continuation not applied", site, || {
                    format!("SkylineVice slot refs: publisher return {publisher_return:08X} {class:?} slot {slot}: {error:#}; pending metadata unchanged")
                });
            }
        }
        Taken::Foreign(receipt) => sv_core::startup_guard_log::observe_once("slot-ref continuation foreign receipt", site, || {
            format!("SkylineVice slot refs: publisher return {publisher_return:08X} {class:?} slot {slot}: the thread's receipt {receipt:?} is not this continuation's; nothing cleared")
        }),
        Taken::None => sv_core::startup_guard_log::observe_once("slot-ref continuation without receipt", site, || {
            format!("SkylineVice slot refs: publisher return {publisher_return:08X} {class:?} slot {slot}: no native publication receipt (nothing was published natively); nothing to clear")
        }),
    }
    CONTINUE
}

/// The leaf entry reached with a null context from the call returning to `return_va`.
pub(crate) fn leaf_null(class: SlotClass, slot: u64, legacy_ref: u64, return_va: u32, standalone: &[u32]) -> u32 {
    let site = u64::from(return_va);
    if legacy_ref != 0 {
        sv_core::startup_guard_log::observe_once("slot-ref leaf legacy ref without context", site, || {
            format!("SkylineVice slot refs: {class:?} release returning to {return_va:08X} receives legacy ref {legacy_ref:#x} with no renderer context (unowned ref); stop")
        });
        return STOP;
    }
    if standalone.contains(&return_va) {
        // No legacy ref table without a context: nothing to release; a replacement binding the
        // caller installed stays.
        sv_core::startup_guard_log::observe_once("slot-ref standalone release", site, || {
            format!("SkylineVice slot refs: standalone {class:?} slot {slot} release at {return_va:08X} with no renderer context: no legacy ref to release")
        });
        return CONTINUE;
    }
    sv_core::startup_guard_log::observe_once("slot-ref leaf unpaired null context", site, || {
        format!(
            "SkylineVice slot refs: {class:?} release (slot {slot}) with no renderer context from the caller returning to {return_va:08X}: its continuation is not lowered (it would store through the null context next); stop"
        )
    });
    STOP
}

/// Lowered continuation window (the slot-ref installer): `image` = mapped PE base,
/// `publisher_return` = ELF return VA of the publisher call, `class` 0/3, `slot` = the leaf's
/// `rsi`, `legacy_ref` = the publisher's return value. 1 = jump to the rejoin, 2 = UD2.
///
/// # Safety
/// Only the installed continuation thunks call this, on a title thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_slot_ref_continuation(_image: usize, publisher_return: u32, class: u32, slot: u64, legacy_ref: u64) -> u32 {
    let Some(class) = class_of(class) else { return STOP };
    std::panic::catch_unwind(|| continue_after_publication(publisher_return, class, slot, legacy_ref)).unwrap_or_else(|_| {
        eprintln!("SkylineVice slot refs: continuation panicked");
        STOP
    })
}

/// Null-context arm of the `009308D0` / `0092E0D0` entry cuts: `return_address` = the guest
/// return address (PE). 1 = return to the caller (rax = 0), 2 = UD2.
///
/// # Safety
/// Only the installed leaf entry thunks call this, on a title thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_slot_ref_leaf_null(image: usize, class: u32, slot: u64, legacy_ref: u64, return_address: usize) -> u32 {
    let Some(class) = class_of(class) else { return STOP };
    let return_va = return_address.checked_sub(image + PE_SHIFT).and_then(|va| u32::try_from(va).ok()).unwrap_or(u32::MAX);
    std::panic::catch_unwind(|| leaf_null(class, slot, legacy_ref, return_va, STANDALONE_RELEASES)).unwrap_or(STOP)
}

/// The caller has already published the C0 view and dirty bits. At 0092E0DE
/// an empty legacy cell bypasses release, queue insertion and rollover. Combine
/// the leaf's replacement store with the caller's immediate pending-length clear.
///
/// # Safety
/// The ownership predicate must only accept an exclusively held render block
/// containing the complete C0 legacy and pending arrays.
unsafe fn finalize_texture_slot(
    ctx: usize, slot: usize, legacy: usize, pending_ctx: usize, pending_slot: usize,
    owns: impl FnOnce(usize) -> bool,
) -> u32 {
    if ctx == 0 || ctx != pending_ctx || slot != pending_slot || slot >= SlotClass::C0.slots()
        || legacy != 0 || !owns(ctx)
    {
        return 0;
    }
    let old = (ctx + 0xe780 + slot * 8) as *mut u64;
    let pending = (ctx + 0x6200 + slot * 2) as *mut u16;
    // SAFETY: this thread owns both cells and the slot is in bounds.
    unsafe {
        if old.read_unaligned() != 0 {
            return 0;
        }
        old.write_unaligned(0);
        pending.write_unaligned(0);
    }
    CONTINUE
}

/// 1 resumes after the pending clear with RAX zero. 0 replays the original
/// leaf and caller store, including any legacy refcount work.
///
/// # Safety
/// Called at the checked 0092E0D0 call windows on the owning render thread.
/// The final two arguments are the base and index of the following store.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finalize_texture_slot(
    ctx: usize, slot: usize, legacy: usize, pending_ctx: usize, pending_slot: usize,
) -> u32 {
    use sv_frame::thread_render_state;
    // SAFETY: only the current thread's installed native block is eligible.
    let disposition = unsafe {
        finalize_texture_slot(ctx, slot, legacy, pending_ctx, pending_slot, |block| {
            thread_render_state::current() == Some(block) && thread_render_state::is_state_block(block)
        })
    };
    if disposition == CONTINUE {
        static FIRST: std::sync::Once = std::sync::Once::new();
        FIRST.call_once(|| {
            use std::io::Write;
            let _ = writeln!(std::io::stderr(), "SkylineVice native C0 slot finalized: ctx={ctx:#x} slot={slot} old=0 new=0 pending=0");
        });
    }
    disposition
}

/// Checked receipt construction for the publishers.
pub(crate) fn receipt(owner: ReceiptOwner, domain: Domain, class: SlotClass, semantic: u16, publication: Publication, scope: Option<RecordingScope>, publisher_return: Option<u32>) -> Result<SlotRefReceipt> {
    let slot = semantic >> 2;
    ensure!(usize::from(slot) < class.slots(), "semantic {semantic:#x} outside the {class:?} table");
    ensure!(
        publisher_return.is_some() || (class == SlotClass::C3 && matches!(owner, ReceiptOwner::Registry { .. })),
        "a {class:?} receipt must carry its publisher return (only the legacy CN-A null arm may omit it)"
    );
    Ok(SlotRefReceipt { scope, owner, domain, class, slot, publication, publisher_return })
}

#[cfg(test)]
pub(crate) fn pending_receipts() -> Vec<SlotRefReceipt> {
    RECEIPTS.with_borrow(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_frame::recording_scope::{BindOwner, Producer, ScopeRequest, with_native_recording};
    use sv_prim::bind_tables::Bound;

    #[test]
    fn texture_slot_finalize_preserves_view_dirty_bits_and_adjacent_cells() {
        for slot in [0, SlotClass::C0.slots() - 1] {
            let mut block = vec![0xabu8; 0x12100];
            let ctx = block.as_mut_ptr() as usize;
            let old = 0xe780 + slot * 8;
            let pending = 0x6200 + slot * 2;
            block[old..old + 8].fill(0);
            let mut expected = block.clone();
            expected[pending..pending + 2].fill(0);
            // SAFETY: the synthetic block includes both arrays and is private.
            assert_eq!(unsafe { finalize_texture_slot(ctx, slot, 0, ctx, slot, |p| p == ctx) }, CONTINUE);
            assert_eq!(block, expected);
        }
    }

    #[test]
    fn texture_slot_finalize_replays_without_mutating_foreign_or_legacy_state() {
        let mut block = vec![0u8; 0x12100];
        block[0x6200..0x7080].fill(0xff);
        block[0xe780 + 8] = 1;
        let ctx = block.as_mut_ptr() as usize;
        let before = block.clone();
        let end = SlotClass::C0.slots();
        for (base, slot, incoming, pending_base, pending_slot) in [
            (0, 0, 0, 0, 0),
            (ctx + 8, 0, 0, ctx + 8, 0),
            (ctx, 0, 0, ctx + 8, 0),
            (ctx, 0, 0, ctx, 1),
            (ctx, end, 0, ctx, end),
            (ctx, 0, 1, ctx, 0),
            (ctx, 1, 0, ctx, 1),
        ] {
            // SAFETY: only the complete private block can pass the predicate.
            let handled = unsafe {
                finalize_texture_slot(base, slot, incoming, pending_base, pending_slot, |p| p == ctx)
            };
            assert_eq!(handled, 0);
            assert_eq!(block, before);
        }
    }

    fn request() -> ScopeRequest {
        ScopeRequest { image: 0x4000_0000, frame: None, domain: Domain::Unspecified, bind_owner: BindOwner::ActiveFrame, producer: Producer::StockJob { fn_va: 0x0318_0380, serial: 7 } }
    }

    fn tables(key: ContextKey, seed: impl FnOnce(&mut bind_tables::BindTables)) {
        bind_tables::context::with_tables(key, true, seed);
    }

    #[test]
    fn matched_receipt_clears_only_its_own_bank_and_keeps_the_binding() {
        std::thread::spawn(|| {
            let key = ContextKey::native(0x77).unwrap();
            tables(key, |t| {
                t.gfx.bind(SlotClass::C0, 12 << 2, Bound::record(0x9000)).unwrap();
                t.gfx.bind_pending_cpu(SlotClass::C0, 13 << 2, 0x5000, 64).unwrap();
                t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C0, 13 << 2, 0x6000, 64).unwrap();
                // Compute C0 13 now holds an inline record with a stale pending length.
                t.compute.as_mut().unwrap().bind(SlotClass::C0, 13 << 2, Bound::record(0xA000)).unwrap();
            });
            with_native_recording(request(), || {
                let scope = scope::current_native_recording();
                let owner = ReceiptOwner::Registry { key, route: Route::ComputeOnly };
                record(receipt(owner, Domain::Compute, SlotClass::C0, 13 << 2, Publication::Published { generation: None }, scope, Some(0x0318_2B55)).unwrap());
                assert_eq!(continue_after_publication(0x0318_2B55, SlotClass::C0, 13, 0), CONTINUE);
                assert!(pending_receipts().is_empty(), "consumed");
            });
            bind_tables::context::with_existing(key, |t| {
                let c = t.compute.as_ref().unwrap();
                assert_eq!(c.get(SlotClass::C0, 13).map(Bound::word), Some(0xA000), "new binding survives");
                assert_eq!(c.pending_len(SlotClass::C0, 13), Some(0));
                assert_eq!(t.gfx.pending_len(SlotClass::C0, 13), Some(64), "graphics bank of the same index untouched");
                assert_eq!(t.gfx.get(SlotClass::C0, 12).map(Bound::word), Some(0x9000));
            })
            .unwrap();
            bind_tables::context::retire(key);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn foreign_unpaired_or_mismatched_receipts_clear_nothing() {
        std::thread::spawn(|| {
            let key = ContextKey::native(0x78).unwrap();
            tables(key, |t| t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C0, 5 << 2, 0x6000, 32).unwrap());
            let owner = ReceiptOwner::Registry { key, route: Route::ComputeOnly };
            let pending = || bind_tables::context::with_existing(key, |t| t.compute.as_ref().unwrap().pending_len(SlotClass::C0, 5)).flatten();
            // No receipt at all.
            assert_eq!(continue_after_publication(0x0318_2B55, SlotClass::C0, 5, 0), CONTINUE);
            // A receipt of another invocation (recorded inside a scope that has closed).
            let stale = with_native_recording(request(), scope::current_native_recording);
            record(receipt(owner, Domain::Compute, SlotClass::C0, 5 << 2, Publication::Cleared, stale, Some(0x0318_2B55)).unwrap());
            with_native_recording(request(), || {
                assert_eq!(continue_after_publication(0x0318_2B55, SlotClass::C0, 5, 0), CONTINUE);
            });
            // Another site's receipt.
            record(receipt(owner, Domain::Compute, SlotClass::C0, 5 << 2, Publication::Cleared, None, Some(0x0318_2FD3)).unwrap());
            assert_eq!(continue_after_publication(0x0318_2B55, SlotClass::C0, 5, 0), CONTINUE);
            // Same slot of the other class.
            assert_eq!(continue_after_publication(0x0318_2FD3, SlotClass::C3, 5, 0), CONTINUE);
            assert_eq!(pending(), Some(32), "nothing cleared");
            assert_eq!(pending_receipts().len(), 1, "the other site's receipt stays for its own continuation");
            // Its own continuation consumes it.
            assert_eq!(continue_after_publication(0x0318_2FD3, SlotClass::C0, 5, 0), CONTINUE);
            assert!(pending_receipts().is_empty());
            bind_tables::context::retire(key);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn legacy_refs_and_bad_slots_stop() {
        assert_eq!(continue_after_publication(0x0009_0000, SlotClass::C3, 4, 0x1234), STOP);
        assert_eq!(continue_after_publication(0x0009_0000, SlotClass::C3, SlotClass::C3.slots() as u64, 0), STOP);
        assert_eq!(unsafe { skylinevice_slot_ref_continuation(0, 0x0009_0000, 1, 4, 0) }, STOP, "class 1/2 has no slot-ref release");
    }

    #[test]
    fn unpaired_leaf_calls_stop_and_proved_standalone_releases_are_no_ops() {
        std::thread::spawn(|| {
            let key = ContextKey::native(0x79).unwrap();
            // 085425C0-like: the caller installed a replacement C3 binding, then releases with 0.
            tables(key, |t| t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C3, 9 << 2, 0x8000, 48).unwrap());
            assert_eq!(leaf_null(SlotClass::C3, 9, 0, 0x0854_2601, &[]), STOP);
            assert_eq!(leaf_null(SlotClass::C3, 9, 0, 0x0854_2601, &[0x0854_2601]), CONTINUE);
            assert_eq!(leaf_null(SlotClass::C3, 9, 0x40, 0x0854_2601, &[0x0854_2601]), STOP, "unowned legacy ref");
            let entry = bind_tables::context::with_existing(key, |t| {
                let c = t.compute.as_ref().unwrap();
                (c.get(SlotClass::C3, 9).map(Bound::word), c.pending_len(SlotClass::C3, 9))
            });
            assert_eq!(entry, Some((Some(0x8000), Some(48))), "the replacement binding is not erased");
            // The export maps the PE return address to the ELF VA.
            let image = 0x1_0000_0000usize;
            assert_eq!(unsafe { skylinevice_slot_ref_leaf_null(image, 3, 9, 0, image + 0x10000 + 0x0854_2601) }, STOP);
            bind_tables::context::retire(key);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn receipts_are_one_per_class_slot_and_bounded() {
        std::thread::spawn(|| {
            let owner = ReceiptOwner::JobServices { route: Route::GraphicsOnly };
            for k in 0..(MAX_RECEIPTS as u16 + 4) {
                record(receipt(owner, Domain::Graphics, SlotClass::C0, k << 2, Publication::Cleared, None, Some(0x0009_1000)).unwrap());
                record(receipt(owner, Domain::Graphics, SlotClass::C0, k << 2, Publication::Cleared, None, Some(0x0009_1000)).unwrap());
            }
            assert_eq!(pending_receipts().len(), MAX_RECEIPTS);
            assert!(receipt(owner, Domain::Graphics, SlotClass::C3, (SlotClass::C3.slots() as u16) << 2, Publication::Cleared, None, Some(0x0009_1000)).is_err());
            // Outside a running job the deferred continuation is reported, not applied.
            assert_eq!(continue_after_publication(0x0009_1000, SlotClass::C0, (MAX_RECEIPTS + 3) as u64, 0), CONTINUE);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn a_receipt_without_return_matches_only_the_cn_a_class3_arm() {
        std::thread::spawn(|| {
            let key = ContextKey::native(0x7A).unwrap();
            tables(key, |t| {
                t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C0, 3 << 2, 0x6000, 16).unwrap();
            });
            let owner = ReceiptOwner::Registry { key, route: Route::ComputeOnly };
            // Only the legacy CN-A null arm (class 3, registry) may omit the return.
            assert!(receipt(owner, Domain::Compute, SlotClass::C0, 3 << 2, Publication::Cleared, None, None).is_err());
            assert!(receipt(ReceiptOwner::JobServices { route: Route::GraphicsOnly }, Domain::Graphics, SlotClass::C3, 3 << 2, Publication::Cleared, None, None).is_err());
            record(receipt(owner, Domain::Compute, SlotClass::C3, 3 << 2, Publication::Published { generation: None }, None, None).unwrap());
            // A class-0 continuation of the same slot never consumes it.
            assert_eq!(continue_after_publication(0x0318_2B55, SlotClass::C0, 3, 0), CONTINUE);
            assert_eq!(pending_receipts().len(), 1);
            assert_eq!(bind_tables::context::with_existing(key, |t| t.compute.as_ref().unwrap().pending_len(SlotClass::C0, 3)).flatten(), Some(16));
            // A class-3 continuation (any CN-A return) does.
            assert_eq!(continue_after_publication(0x0260_0392, SlotClass::C3, 3, 0), CONTINUE);
            assert!(pending_receipts().is_empty());
            // A receipt that carries a return matches that return only.
            record(receipt(owner, Domain::Compute, SlotClass::C3, 3 << 2, Publication::Cleared, None, Some(0x0260_0392)).unwrap());
            assert_eq!(continue_after_publication(0x0249_A356, SlotClass::C3, 3, 0), CONTINUE);
            assert_eq!(pending_receipts().len(), 1, "another return: kept for its own continuation");
            assert_eq!(continue_after_publication(0x0260_0392, SlotClass::C3, 3, 0), CONTINUE);
            assert!(pending_receipts().is_empty());
            bind_tables::context::retire(key);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn a_generation_mismatch_keeps_the_binding_and_its_pending_metadata() {
        std::thread::spawn(|| {
            let key = ContextKey::native(0x7B).unwrap();
            tables(key, |t| t.gfx.bind_pending_cpu(SlotClass::C3, 8 << 2, 0x7000, 32).unwrap());
            let owner = ReceiptOwner::Registry { key, route: Route::GraphicsOnly };
            record(receipt(owner, Domain::Graphics, SlotClass::C3, 8 << 2, Publication::Published { generation: Some(41) }, None, Some(0x0260_0392)).unwrap());
            assert_eq!(continue_after_publication(0x0260_0392, SlotClass::C3, 8, 0), CONTINUE);
            let entry = bind_tables::context::with_existing(key, |t| (t.gfx.get(SlotClass::C3, 8).map(Bound::word), t.gfx.pending_len(SlotClass::C3, 8)));
            assert_eq!(entry, Some((Some(0x7000), Some(32))), "another publish: nothing cleared");
            bind_tables::context::retire(key);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn deferred_receipts_are_recorded_when_applied_and_cleared_only_at_drain() {
        std::thread::spawn(|| {
            let mut t = bind_tables::BindTables::new(true);
            t.gfx.bind_pending_cpu(SlotClass::C0, 9 << 2, 0x5000, 64).unwrap();
            t.compute.as_mut().unwrap().bind_pending_cpu(SlotClass::C0, 9 << 2, 0x6000, 64).unwrap();
            let owner = ReceiptOwner::JobServices { route: Route::GraphicsOnly };
            let r = receipt(owner, Domain::Graphics, SlotClass::C0, 9 << 2, Publication::Cleared, None, Some(0x0260_A32E)).unwrap();
            // Not applied yet: the drain clear is cancelled, nothing changes.
            assert!(!clear_at_drain(&mut t, SlotClass::C0, 9, 0x0260_A32E, None).unwrap());
            assert_eq!(t.gfx.pending_len(SlotClass::C0, 9), Some(64));
            // A deferred receipt is never consumed by the continuation call itself.
            applied(r);
            assert_eq!(continue_after_publication(0x0260_A32E, SlotClass::C0, 9, 0), CONTINUE);
            assert_eq!(pending_receipts().len(), 1);
            // At drain: the graphics bank only (exact bank), the compute companion untouched.
            assert!(clear_at_drain(&mut t, SlotClass::C0, 9, 0x0260_A32E, None).unwrap());
            assert!(pending_receipts().is_empty());
            assert_eq!(t.gfx.pending_len(SlotClass::C0, 9), Some(64), "a pending CPU binding keeps its length");
            assert_eq!(t.compute.as_ref().unwrap().pending_len(SlotClass::C0, 9), Some(64));
            // A failed upload cancels the queued clear even when an older applied receipt exists.
            applied(r);
            cancel(SlotClass::C0, 9, Some(0x0260_A32E));
            assert!(!clear_at_drain(&mut t, SlotClass::C0, 9, 0x0260_A32E, None).unwrap());
        })
        .join()
        .unwrap();
    }
}
