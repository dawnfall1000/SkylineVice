//! Native compute-item API (t_c2645562, t_44dcb2dd): the entry cuts of scheduled compute items
//! build their item here instead of in the renderer context, which is null in world
//! (`docs/design/renderer-context.md`). Stock items (`02499A20` hair key-bank mips, `082043C0`
//! VFX triangle clip, `08542770` / `085425C0` decal readers) and the CN-C scalar writers
//! (`001537B0`, `00855100`) store into `ctx+0x10`, `ctx+0x12198`, the slot tables and
//! `ctx+0x1E6A8` and then call `RecordScheduledItemComputeDispatch 00920B80`; with no context
//! none of that can run, so their cuts call this API and the generic owner
//! (`startup_compute_items`) records the native dispatch from the item.
//!
//! # Ownership (review batch 1, High 1 / High 4; contract
//! `docs/engine/boundary-coverage/contracts/null-ctx-constants-and-release.md` sections 1 and 3)
//!
//! Item state belongs to a native recording scope (`sv_frame::recording_scope`), not to a
//! thread lane or a title epoch:
//!
//! * **Consuming entries** (`08542770`, `085425C0`, `001537B0`/`00855100`, CN-A `00090520`, the
//!   null-context `00920B80`) run in a `Compute` child of the scope the caller is in (native job,
//!   armed stock-replayed job such as decal `03180380` with its trail helper `081571D0`, native
//!   pass). They consume that owner's item; none of them resets it. Without a scope they are a
//!   named missing-boundary refusal: nothing is guessed.
//! * **Self-contained entries** (the hair per-mip region `0249A05D`, triangle clip `082043C0`) also
//!   inherit a scope when there is one; on a direct path with no scope they open an owner scope
//!   on the thread's active native recording for exactly their own select/bind/publish/dispatch.
//!
//! The owner's state (`sv_frame::renderer_context::ComputeItemRecord`, plus the S3 `BindTables`
//! compute domain at `ContextKey::native(compute_item_key(owner_generation))`) is sticky across
//! dispatches like the stock context, and is reset when the owner scope closes (close hook
//! below). Every entry is a transaction: an error or skip restores the record and the bind
//! tables to their state before the entry (uncommitted constant copies are dropped; command
//! leases a dispatch already recorded stay with their recording).
//!
//! # Same-lane consumption
//!
//! The scope, the record and the bind tables are thread-local to the recording worker. A dispatch
//! records synchronously on the calling thread's active native frame recording and checks that
//! its key is the scope's frame generation (bound once at first use, `recording_scope::bind_frame`)
//! and that the scope was opened on this worker. No item state crosses threads; a producer on
//! another worker sees its own scope or none.
//!
//! Nothing is ever written into title memory.

use anyhow::{Context, Result, bail, ensure};
use std::sync::Once;
use sv_frame::recording_scope::{self as scope, BindOwner, Domain, Producer, RecordingScope, ScopeRequest};
use sv_frame::renderer_context::{self as lane, DispatchItem, SelectedProgram};
use sv_prim::bind_tables::entries::{InlineOutcome, bind_inline_cpu};
use sv_prim::bind_tables::{self, BindTables, Bound, ContextKey, Route, SlotClass};

/// How an entry joins a scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Admission {
    /// Part of a caller's item sequence: needs the caller's scope.
    Consume,
    /// A whole item in one call: may bracket itself on the thread's active recording.
    SelfContained,
}

/// The item of the current scope, handed to an entry's body.
pub(crate) struct ItemCx {
    /// Mapped title image.
    pub image: usize,
    pub scope: RecordingScope,
    pub key: ContextKey,
}

static CLOSE_HOOK: Once = Once::new();

/// Owner scope closed: drop its bind tables (the record itself is reset by sv-frame).
fn close_owner(closed: &RecordingScope) {
    if let Some(key) = ContextKey::native(lane::compute_item_key(closed.owner_generation)) {
        bind_tables::context::retire(key);
    }
}

fn ensure_close_hook() {
    CLOSE_HOOK.call_once(|| scope::register_close_hook(close_owner));
}

/// Run one item entry (`entry_va` = ELF VA of the cut, for the scope and logs) transactionally.
pub(crate) fn run_entry<T>(image: usize, entry_va: u32, admission: Admission, work: impl FnOnce(&ItemCx) -> Result<T>) -> Result<T> {
    ensure!(image != 0, "compute item without the title image");
    ensure_close_hook();
    if scope::current_native_recording().is_some() {
        return scope::with_child(Domain::Compute, Producer::Region(entry_va), || transaction(image, work))?;
    }
    match admission {
        Admission::Consume => bail!(
            "compute item entry {entry_va:08X} reached with no native recording scope on this thread (unbracketed producer): nothing recorded"
        ),
        Admission::SelfContained => {
            let frame = crate::startup_output::active_frame_generation()
                .with_context(|| format!("self-contained compute item {entry_va:08X} outside any scope"))?;
            let request = ScopeRequest {
                image,
                frame: Some(frame),
                domain: Domain::Compute,
                bind_owner: BindOwner::ActiveFrame,
                producer: Producer::Region(entry_va),
            };
            scope::with_native_recording(request, || transaction(image, work))
        }
    }
}

fn transaction<T>(image: usize, work: impl FnOnce(&ItemCx) -> Result<T>) -> Result<T> {
    let scope = scope::current_native_recording().context("compute item transaction without a scope")?;
    ensure!(scope.domain == Domain::Compute, "compute item inside a {:?} scope of {:?}", scope.domain, scope.producer);
    ensure!(
        scope.owner == sv_frame::renderer_context::thread_context_id(),
        "recording scope of worker {} reached a compute item on another worker",
        scope.owner
    );
    ensure!(scope.image == image, "compute item of image {image:#x} inside a scope of image {:#x}", scope.image);
    let key = ContextKey::native(lane::compute_item_key(scope.owner_generation)).context("compute-item key")?;
    let owner = scope.owner_generation;
    let checkpoint = lane::with_compute_item(owner, |rec| rec.checkpoint());
    let tables = bind_tables::context::with_existing(key, |t| t.clone());
    let cx = ItemCx { image, scope, key };
    let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&cx))) {
        Ok(result) => result,
        Err(_) => Err(anyhow::anyhow!("panic inside the compute item entry")),
    };
    if result.is_err() {
        lane::with_compute_item(owner, |rec| rec.restore(checkpoint));
        match tables {
            Some(saved) => bind_tables::context::with_tables(key, true, |current| *current = saved),
            None => bind_tables::context::retire(key),
        }
    }
    result
}

impl ItemCx {
    fn with_tables<T>(&self, work: impl FnOnce(&mut BindTables) -> Result<T>) -> Result<T> {
        bind_tables::context::with_tables(self.key, true, work)
    }

    fn with_record<T>(&self, work: impl FnOnce(&mut lane::ComputeItemRecord) -> T) -> T {
        lane::with_compute_item(self.scope.owner_generation, work)
    }

    /// Select the item's program (`ctx+0x12198` / `ctx+0x10` of the stock select). Sticky until the
    /// next select or the owner's closure.
    pub fn select(&self, program: SelectedProgram) {
        self.with_record(|rec| rec.select(program));
    }

    /// The owner's current (sticky) selection.
    pub fn selected(&self) -> Option<SelectedProgram> {
        self.with_record(|rec| rec.selected().cloned())
    }

    /// Bind an engine view record (identity; resolved natively at dispatch) to semantic `id` of
    /// `class`. `record == 0` clears the slot. Returns whether the slot changed.
    pub fn bind(&self, class: SlotClass, id: u16, record: usize) -> Result<bool> {
        self.with_tables(|tables| tables.bind(Route::ComputeOnly, class, id, Bound::record(record)))
    }

    /// CPU array bind (`00933580(ctx, id, ptr, bytes, stride)`, `00936560` with `fmt`); the bytes are
    /// snapshotted at dispatch.
    pub fn bind_inline(&self, id: u16, ptr: usize, bytes: u32, stride: u32, fmt: u8) -> Result<InlineOutcome> {
        self.with_tables(|tables| bind_inline_cpu(tables, Route::ComputeOnly, id, ptr, bytes, stride, fmt))
    }

    /// 085425C0 class-3 bind of the item's embedded CPU constants cell: the slot reads `bytes` at
    /// `ptr` when the dispatch resolves it (the engine may refill it until then).
    pub fn bind_cpu_constants(&self, id: u16, ptr: usize, bytes: usize) -> Result<()> {
        ensure!(bytes != 0 && bytes <= lane::ITEM_MAX_CONSTANT_BYTES, "constants cell of {bytes} bytes");
        self.with_tables(|tables| {
            for domain in tables.domains_mut(Route::ComputeOnly)? {
                domain.bind_pending_cpu(SlotClass::C3, id, ptr, bytes as u16)?;
            }
            Ok(())
        })
    }

    /// CN-C scalar args into the compute user dwords (absolute dword `offset`).
    pub fn set_user_dwords(&self, offset: usize, values: &[u32]) -> Result<()> {
        self.with_record(|rec| rec.set_user_dwords(offset, values))
    }

    /// CN-A: copy `payload` for class-3 semantic `id` into the record and publish it as the slot's
    /// pending CPU constants in the compute domain. An empty payload is the unpublish arm.
    pub fn publish_constants(&self, id: u16, payload: &[u8]) -> Result<()> {
        let slot = usize::from(id >> 2);
        ensure!(slot < SlotClass::C3.slots(), "constant semantic id {id:#x} is outside the class-3 table");
        if payload.is_empty() {
            self.with_record(|rec| rec.unpublish_constant(id));
            return self.with_tables(|tables| tables.bind_null(Route::ComputeOnly, SlotClass::C3, id).map(drop));
        }
        let (ptr, len) = self.with_record(|rec| rec.publish_constant(id, payload))?;
        self.with_tables(|tables| {
            for domain in tables.domains_mut(Route::ComputeOnly)? {
                domain.bind_pending_cpu(SlotClass::C3, id, ptr, len)?;
            }
            Ok(())
        })
    }

    /// CN-G `00090C10(ctx, id, src, bytes, stride, fmt)` routed to this item's compute consumer
    /// (t_38861195; contract section 2: `03182B50` in decal `03180380`): the bytes are copied now
    /// into the record and bound at class 0 as a CPU buffer view over the copy (the same view
    /// choice as stock: raw `0x27`, structured `stride != 0`, typed otherwise); an empty payload
    /// clears the slot. `id == 0` is absent (stock binds nothing). A view the encoder has no
    /// branch for is an error (the entry rolls back).
    pub fn publish_typed_view(&self, id: u16, payload: &[u8], stride: u32, fmt: u8) -> Result<()> {
        if id == 0 {
            return Ok(());
        }
        ensure!(usize::from(id >> 2) < SlotClass::C0.slots(), "buffer semantic id {id:#x} is outside the class-0 table");
        if payload.is_empty() {
            self.with_record(|rec| rec.unpublish_buffer(id));
            return self.with_tables(|tables| tables.bind_null(Route::ComputeOnly, SlotClass::C0, id).map(drop));
        }
        let bytes = u32::try_from(payload.len()).context("typed view payload larger than 4 GiB")?;
        let ptr = self.with_record(|rec| rec.publish_buffer(id, payload))?;
        match self.bind_inline(id, ptr, bytes, stride, fmt)? {
            InlineOutcome::Bound | InlineOutcome::Skipped => Ok(()),
            InlineOutcome::Null => bail!("typed view {id:#x}: owned copy resolved to a null pointer"),
            InlineOutcome::KeptPrevious(why) => bail!("typed view {id:#x} stride {stride:#x} format {fmt:#x}: {why}"),
        }
    }

    /// Owned snapshot of the sticky state for one dispatch.
    pub fn snapshot(&self) -> DispatchItem {
        self.with_record(|rec| rec.snapshot())
    }

    /// Dispatch the item on the scope's recording. `Err` = not recorded (the entry rolls back).
    pub fn dispatch(&self, groups: [u32; 3]) -> Result<()> {
        crate::startup_compute_items::dispatch_item(self, groups)
    }
}

/// CN-A `00090520` with a null context: publish into the current scope's item. Returns the bind
/// tables the publication went to (the slot-ref continuation receipt finalizes there).
pub(crate) fn publish_constants(image: usize, id: u16, payload: &[u8]) -> Result<ContextKey> {
    run_entry(image, 0x0009_0520, Admission::Consume, |cx| cx.publish_constants(id, payload).map(|()| cx.key))
}

/// CN-G `00090C10` with a null context at a compute-consumer site: publish into the current
/// scope's item. Returns the bind tables the publication went to.
pub(crate) fn publish_typed_view(image: usize, id: u16, payload: &[u8], stride: u32, fmt: u8) -> Result<ContextKey> {
    run_entry(image, 0x0009_0C10, Admission::Consume, |cx| cx.publish_typed_view(id, payload, stride, fmt).map(|()| cx.key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_prim::startup_reader_draws::{SlotKey, Table};

    fn entry(key: ContextKey, slot: SlotKey) -> Option<bind_tables::SlotEntry> {
        bind_tables::context::with_existing(key, |t| t.domain(true).and_then(|d| d.entry(slot))).flatten()
    }

    fn compute_scope<R>(body: impl FnOnce() -> R) -> R {
        let request =
            ScopeRequest { image: 0x4000_0000, frame: None, domain: Domain::Unspecified, bind_owner: BindOwner::ActiveFrame, producer: Producer::Region(0x0318_0380) };
        scope::with_native_recording(request, body)
    }

    #[test]
    fn consuming_entries_need_a_scope() {
        std::thread::spawn(|| {
            let err = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |_| Ok(())).unwrap_err();
            assert!(format!("{err:#}").contains("no native recording scope"), "{err:#}");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn state_is_sticky_inside_the_owner_and_reset_at_its_close() {
        std::thread::spawn(|| {
            let id: u16 = (7 << 2) | 1;
            let f = SlotKey { stage: 0, table: Table::F, slot: 7, dword: 0 };
            let a = SlotKey { stage: 0, table: Table::A, slot: 4, dword: 0 };
            let key = compute_scope(|| {
                let key = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| {
                    cx.publish_constants(id, &[9u8; 20])?;
                    cx.bind(SlotClass::C0, 4 << 2, 0x5000)?;
                    cx.set_user_dwords(0, &[11, 12])?;
                    Ok(cx.key)
                })
                .unwrap();
                // A second entry of the same owner sees the sticky state (stock retains it).
                let seen = run_entry(0x4000_0000, 0x0854_2770, Admission::Consume, |cx| {
                    assert_eq!(cx.key, key);
                    let item = cx.snapshot();
                    Ok((item.user_dword(1), item.constants.len()))
                })
                .unwrap();
                assert_eq!(seen, (Some(12), 1));
                let owner = scope::current_native_recording().unwrap().owner_generation;
                let (ptr, len, published) = lane::with_compute_item(owner, |rec| rec.constant(id)).unwrap();
                let e = entry(key, f).expect("published");
                assert_eq!((e.bound.word(), usize::from(e.pending), len, published), (ptr, 32, 32, 20));
                assert_eq!(entry(key, a).map(|e| e.bound.word()), Some(0x5000));
                // Graphics domain untouched.
                let gfx = bind_tables::context::with_existing(key, |t| t.gfx.entry(f).map(|e| e.bound.word())).flatten();
                assert_eq!(gfx, Some(0));
                (key, owner)
            });
            let (key, owner) = key;
            assert!(bind_tables::context::with_existing(key, |_| ()).is_none(), "tables retired at the owner's close");
            assert!(!lane::has_compute_item(owner), "record dropped at the owner's close");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn a_failed_entry_rolls_back_its_mutations() {
        std::thread::spawn(|| {
            compute_scope(|| {
                let a = SlotKey { stage: 0, table: Table::A, slot: 4, dword: 0 };
                let key = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| {
                    cx.bind(SlotClass::C0, 4 << 2, 0x5000)?;
                    Ok(cx.key)
                })
                .unwrap();
                let failed = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| -> Result<()> {
                    cx.bind(SlotClass::C0, 4 << 2, 0x6000)?;
                    cx.set_user_dwords(3, &[1])?;
                    cx.publish_constants(8, &[1; 16])?;
                    bail!("skipped")
                });
                assert!(failed.is_err());
                assert_eq!(entry(key, a).map(|e| e.bound.word()), Some(0x5000));
                let owner = scope::current_native_recording().unwrap().owner_generation;
                assert!(lane::with_compute_item(owner, |rec| rec.user_dword(3).is_none() && rec.constant(8).is_none()));
                // A panic rolls back the same way.
                let panicked = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| -> Result<()> {
                    cx.bind(SlotClass::C0, 4 << 2, 0x7000)?;
                    panic!("boom")
                });
                assert!(panicked.is_err());
                assert_eq!(entry(key, a).map(|e| e.bound.word()), Some(0x5000));
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn graphics_scopes_refuse_compute_items_and_unpublish_clears() {
        std::thread::spawn(|| {
            let request =
                ScopeRequest { image: 0x4000_0000, frame: None, domain: Domain::Graphics, bind_owner: BindOwner::ActiveFrame, producer: Producer::Pass("MV-05") };
            scope::with_native_recording(request, || {
                assert!(run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |_| Ok(())).is_err());
            });
            compute_scope(|| {
                let id: u16 = 9 << 2;
                let f = SlotKey { stage: 0, table: Table::F, slot: 9, dword: 0 };
                let key = run_entry(0x4000_0000, 0x0009_0520, Admission::Consume, |cx| {
                    cx.publish_constants(id, &[1; 16])?;
                    cx.publish_constants(id, &[])?;
                    Ok(cx.key)
                })
                .unwrap();
                assert_eq!(entry(key, f).map(|e| (e.bound.word(), e.pending)), Some((0, 0)));
                assert!(publish_constants(0x4000_0000, (SlotClass::C3.slots() as u16) << 2, &[1]).is_err());
                assert!(run_entry(0x5000_0000, 0x0009_0520, Admission::Consume, |_| Ok(())).is_err(), "foreign image");
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn nested_owner_scopes_keep_separate_items() {
        std::thread::spawn(|| {
            compute_scope(|| {
                let outer = run_entry(0x4000_0000, 1, Admission::Consume, |cx| {
                    cx.set_user_dwords(0, &[1])?;
                    Ok(cx.key)
                })
                .unwrap();
                let inner = compute_scope(|| run_entry(0x4000_0000, 2, Admission::Consume, |cx| Ok((cx.key, cx.snapshot().user_dword(0)))).unwrap());
                assert_ne!(inner.0, outer);
                assert_eq!(inner.1, None, "an inner owner does not see the outer item");
                // The outer item survived the inner owner's open and close.
                let again = run_entry(0x4000_0000, 3, Admission::Consume, |cx| Ok((cx.key, cx.snapshot().user_dword(0)))).unwrap();
                assert_eq!(again, (outer, Some(1)));
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn typed_view_publication_is_an_owned_compute_c0_binding() {
        std::thread::spawn(|| {
            compute_scope(|| {
                let id: u16 = (21 << 2) | 1;
                let a = SlotKey { stage: 0, table: Table::A, slot: 21, dword: 0 };
                let mut source = vec![0x5Au8; 0x40];
                let key = publish_typed_view(0x4000_0000, id, &source, 0x10, 0).unwrap();
                source.fill(0);
                let owner = scope::current_native_recording().unwrap().owner_generation;
                let (ptr, len) = lane::with_compute_item(owner, |rec| rec.buffer(id)).expect("owned copy");
                assert_eq!(len, 0x40);
                assert_eq!(unsafe { std::slice::from_raw_parts(ptr as *const u8, len) }, &[0x5Au8; 0x40][..]);
                let e = entry(key, a).expect("bound");
                assert!(matches!(e.bound, Bound::Inline(_)), "{:?}", e.bound);
                assert_eq!(e.pending, 0);
                // Graphics bank of the same index untouched.
                let gfx = bind_tables::context::with_existing(key, |t| t.gfx.entry(a).map(|e| e.bound.is_null())).flatten();
                assert_eq!(gfx, Some(true));
                // Empty payload clears the slot and drops the copy.
                assert_eq!(publish_typed_view(0x4000_0000, id, &[], 0x10, 0).unwrap(), key);
                assert!(lane::with_compute_item(owner, |rec| rec.buffer(id)).is_none());
                assert!(entry(key, a).unwrap().bound.is_null());
            });
            // Without a scope: a named refusal, nothing published.
            assert!(publish_typed_view(0x4000_0000, 4, &[1; 16], 0, 0x27).is_err());
        })
        .join()
        .unwrap();
    }
}
