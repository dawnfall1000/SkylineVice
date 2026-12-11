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
//!   armed stock-replayed job such as decal `03180380`, native pass, or a logical runner scope).
//!   They consume that owner's item; none of them resets it. Without a scope they are a named
//!   missing-boundary refusal: nothing is guessed.
//! * **Runner scopes** (t_9035cb1c finding 3; [`skylinevice_item_runner_enter`] / `_exit`, thunks
//!   in `attach_ps5_hair_compute_items.py`): item sequences a title producer runs directly get
//!   their own owner around them: the hair callback pairs `06F6D5CF -> 06F6D5E8` and
//!   `06F6EBCA -> 06F6EBE6`, and the decal trail `081571D0` (bracketed at its call `031840D0`,
//!   before its `085425C0` / `08542770` calls), which therefore no longer inherits the stock job's item.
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
//! records on the calling thread's active native frame recording (synchronously, or from the
//! job's FIFO queue for a `JobServices` bind owner) and checks that its key is the recording of
//! the item's first mutation and the scope's frame generation (`recording_scope::bind_frame`),
//! and that the scope was opened on this worker. No item state crosses threads; a producer on
//! another worker sees its own scope or none.
//!
//! Nothing is ever written into title memory.
//!
//! # Bind owner (t_9035cb1c, finding 4)
//!
//! The item's slot tables are the ones the scope advertises (`RecordingScope::bind_owner`):
//!
//! * `BindOwner::JobServices { context_key }` (a native job and every child/runner scope inside
//!   it): the job context's `JobServices` tables. The running job holds `&mut JobCtx` across the
//!   title code that reached the entry, so the item never borrows them: its table writes and its
//!   dispatch are queued, in entry order, on the job's FIFO deferred queue
//!   (`frame_graph::defer_to_running_job`) when the entry commits, and run at the job's next
//!   context access, after every publication queued before them (contract
//!   null-ctx-constants-and-release.md section 3: publication and continuation apply in FIFO
//!   order before a consumer snapshots them). CPU sources bound by pointer (`bind_inline`,
//!   `bind_cpu_constants`) are therefore read when the queue drains, not at the title call.
//! * `BindOwner::ActiveFrame` (stock-replayed job, direct runner, self-contained item): the
//!   thread-local registry tables of the owner generation (`compute_item_key`).
//!
//! # Recording of the item sequence (t_9035cb1c, finding 2)
//!
//! The item state belongs to the recording that was active at the **first mutation** of the
//! logical item sequence (select, bind, publication, scalar write), not to the first dispatch.
//! An entry that finds state keyed to another recording drops it (record and thread-registry
//! tables) before it runs; a dispatch whose item was keyed to a recording other than the active
//! one refuses by name (`compute item state from recording A dispatched on B`) and consumes
//! nothing.

use anyhow::{Context, Result, bail, ensure};
use std::cell::{Cell, RefCell};
use std::sync::Once;
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::{DeferredJobOp, JobServices, defer_to_running_job, job_running_on_thread};
use sv_frame::recording_scope::{self as scope, BindOwner, Domain, Producer, RecordingScope, ScopeRequest};
use sv_frame::renderer_context::{self as lane, DispatchItem, SelectedProgram};
use sv_prim::bind_tables::entries::{InlineOutcome, bind_inline_cpu};
use sv_prim::bind_tables::{self, BindTables, Bound, ContextKey, Route, SlotClass};

use crate::native_mainview::services::ArenaBindTables;

/// How an entry joins a scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Admission {
    /// Part of a caller's item sequence: needs the caller's scope.
    Consume,
    /// A whole item in one call: may bracket itself on the thread's active recording.
    SelfContained,
}

/// Where the item's slot tables live: the scope's advertised bind owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ItemTables {
    /// Non-job scope: the thread-local registry tables of the owner generation.
    Thread(ContextKey),
    /// Native job scope: the job context's `JobServices` tables, through the job's FIFO queue.
    Job { context_key: u32 },
}

/// One queued operation on the `JobServices` tables.
type TableOp = Box<dyn FnOnce(&mut BindTables) -> Result<()>>;

/// The item of the current scope, handed to an entry's body.
pub(crate) struct ItemCx {
    /// Mapped title image.
    pub image: usize,
    pub scope: RecordingScope,
    /// Item key of the owner generation (registry key of `ItemTables::Thread`).
    pub key: ContextKey,
    pub tables: ItemTables,
    /// The native recording active on this worker when the entry began.
    pub active: Option<FrameGeneration>,
    /// Recording of item state this entry found stale and dropped before it ran.
    stale: Option<Option<FrameGeneration>>,
    /// The entry dropped the item state: a rollback must not resurrect it.
    dropped: Cell<bool>,
    /// `JobServices` operations of this entry, queued on the job when the entry commits.
    queued: RefCell<Vec<TableOp>>,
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

#[cfg(not(test))]
fn active_frame() -> Option<FrameGeneration> {
    crate::startup_output::active_frame_generation().ok()
}

#[cfg(test)]
thread_local! {
    static TEST_ACTIVE: Cell<Option<FrameGeneration>> = const { Cell::new(None) };
}

#[cfg(test)]
fn active_frame() -> Option<FrameGeneration> {
    TEST_ACTIVE.get()
}

/// Test hook: the recording `active_frame` reports on this thread.
#[cfg(test)]
pub(crate) fn set_test_active_frame(frame: Option<FrameGeneration>) {
    TEST_ACTIVE.set(frame);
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
            let frame = active_frame().with_context(|| format!("self-contained compute item {entry_va:08X} outside any scope"))?;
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

/// The tables the scope's bind owner names.
fn item_tables(scope: &RecordingScope, key: ContextKey) -> Result<ItemTables> {
    match scope.bind_owner {
        BindOwner::ActiveFrame => Ok(ItemTables::Thread(key)),
        BindOwner::JobServices { context_key } => {
            let me = sv_frame::renderer_context::thread_context_id();
            ensure!(context_key == me, "scope of {:?} advertises the JobServices of job context {context_key} on context {me}", scope.producer);
            ensure!(
                job_running_on_thread(),
                "scope of {:?} advertises the JobServices of job context {context_key}, but no native job runs on this thread",
                scope.producer
            );
            Ok(ItemTables::Job { context_key })
        }
    }
}

/// Drop the uncommitted item state of `owner`: the record (selection, user dwords, constant
/// copies, recording key) and, for thread-registry tables, the tables with their pending slots.
/// `JobServices` tables belong to the job and are not touched.
fn drop_item_state(owner: u64, tables: ItemTables) {
    lane::with_compute_item(owner, |rec| rec.clear());
    if let ItemTables::Thread(key) = tables {
        bind_tables::context::retire(key);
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
    let tables = item_tables(&scope, key)?;
    let owner = scope.owner_generation;
    let active = active_frame();
    // State keyed to another recording than the active one is dropped before the entry runs.
    let stale = lane::with_compute_item(owner, |rec| rec.frame().filter(|&first| first != active));
    if let Some(first) = stale {
        drop_item_state(owner, tables);
        sv_core::startup_guard_log::observe_once("compute-item stale recording", owner, || {
            format!("compute item of {:?}: state from recording {first:?} dropped on {active:?} (not consumed)", scope.producer)
        });
    }
    let checkpoint = lane::with_compute_item(owner, |rec| rec.checkpoint());
    let saved = match tables {
        ItemTables::Thread(key) => bind_tables::context::with_existing(key, |t| t.clone()),
        ItemTables::Job { .. } => None,
    };
    let cx = ItemCx { image, scope, key, tables, active, stale, dropped: Cell::new(false), queued: RefCell::new(Vec::new()) };
    let mut result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&cx))) {
        Ok(result) => result,
        Err(_) => Err(anyhow::anyhow!("panic inside the compute item entry")),
    };
    if result.is_ok() {
        if let Err(error) = cx.commit() {
            result = Err(error);
        }
    }
    if result.is_err() && !cx.dropped.get() {
        lane::with_compute_item(owner, |rec| rec.restore(checkpoint));
        if let ItemTables::Thread(key) = tables {
            match saved {
                Some(saved) => bind_tables::context::with_tables(key, true, |current| *current = saved),
                None => bind_tables::context::retire(key),
            }
        }
    }
    result
}

impl ItemCx {
    fn with_record<T>(&self, work: impl FnOnce(&mut lane::ComputeItemRecord) -> T) -> T {
        lane::with_compute_item(self.scope.owner_generation, work)
    }

    /// Key the logical item sequence to the active recording at its first mutation.
    fn note_mutation(&self) {
        let active = self.active;
        self.with_record(|rec| rec.note_mutation(active));
    }

    /// Apply `op` to the item's tables: now (thread registry) or queued for the job (FIFO).
    fn on_tables(&self, op: impl FnOnce(&mut BindTables) -> Result<()> + 'static) -> Result<()> {
        match self.tables {
            ItemTables::Thread(key) => bind_tables::context::with_tables(key, true, op),
            ItemTables::Job { .. } => {
                self.queued.borrow_mut().push(Box::new(op));
                Ok(())
            }
        }
    }

    /// A table mutation of the item sequence.
    fn mutate(&self, op: impl FnOnce(&mut BindTables) -> Result<()> + 'static) -> Result<()> {
        self.note_mutation();
        self.on_tables(op)
    }

    /// Read the item's tables through the scope's bind owner (a consumer: no mutation key).
    /// Thread tables are read now; `JobServices` tables when the job drains its queue, after
    /// every publication queued before this entry.
    pub fn read_tables(&self, read: impl FnOnce(&mut BindTables) -> Result<()> + 'static) -> Result<()> {
        self.on_tables(read)
    }

    /// Queue this entry's `JobServices` operations on the running job, in entry order.
    fn commit(&self) -> Result<()> {
        let ops = std::mem::take(&mut *self.queued.borrow_mut());
        if ops.is_empty() {
            return Ok(());
        }
        let ItemTables::Job { context_key } = self.tables else {
            bail!("compute item queued JobServices operations without a job bind owner")
        };
        let op = DeferredJobOp::Services(Box::new(move |services: &mut JobServices<'_>| {
            let binds = services
                .binds
                .as_deref_mut()
                .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
                .with_context(|| format!("compute item: job context {context_key} has no native S3 bind tables"))?;
            for op in ops {
                op(&mut binds.tables)?;
            }
            Ok(())
        }));
        defer_to_running_job(op).map_err(|_| anyhow::anyhow!("compute item: the native job of context {context_key} ended before the entry committed"))
    }

    /// Drop the item state (a dispatch on a foreign recording); the entry's rollback keeps it dropped.
    fn drop_state(&self) {
        self.dropped.set(true);
        self.queued.borrow_mut().clear();
        drop_item_state(self.scope.owner_generation, self.tables);
    }

    /// The recording this entry found stale and dropped before it ran.
    pub fn stale(&self) -> Option<Option<FrameGeneration>> {
        self.stale
    }

    /// The recording of the item's first mutation (`None` = not mutated).
    pub fn first_mutation(&self) -> Option<Option<FrameGeneration>> {
        self.with_record(|rec| rec.frame())
    }

    /// Refuse a dispatch whose item does not belong to the active recording, dropping the item.
    pub fn check_recording(&self) -> Result<FrameGeneration> {
        if let Some(first) = self.stale {
            bail!("compute item state from recording {first:?} dispatched on {:?}: dropped, nothing consumed", self.active);
        }
        let first = self.first_mutation().flatten();
        match self.active {
            Some(active) if first == Some(active) => Ok(active),
            active => {
                self.drop_state();
                bail!("compute item state from recording {first:?} dispatched on {active:?}: dropped, nothing consumed")
            }
        }
    }

    /// Select the item's program (`ctx+0x12198` / `ctx+0x10` of the stock select). Sticky until the
    /// next select or the owner's closure.
    pub fn select(&self, program: SelectedProgram) {
        self.note_mutation();
        self.with_record(|rec| rec.select(program));
    }

    /// The owner's current (sticky) selection.
    pub fn selected(&self) -> Option<SelectedProgram> {
        self.with_record(|rec| rec.selected().cloned())
    }

    /// Bind an engine view record (identity; resolved natively at dispatch) to semantic `id` of
    /// `class`. `record == 0` clears the slot.
    pub fn bind(&self, class: SlotClass, id: u16, record: usize) -> Result<()> {
        self.mutate(move |tables| tables.bind(Route::ComputeOnly, class, id, Bound::record(record)).map(drop))
    }

    /// CPU array bind (`00933580(ctx, id, ptr, bytes, stride)`, `00936560` with `fmt`); the bytes are
    /// snapshotted when the dispatch resolves the slot.
    pub fn bind_inline(&self, id: u16, ptr: usize, bytes: u32, stride: u32, fmt: u8) -> Result<()> {
        self.mutate(move |tables| bind_inline_cpu(tables, Route::ComputeOnly, id, ptr, bytes, stride, fmt).map(drop))
    }

    /// 085425C0 class-3 bind of the item's embedded CPU constants cell: the slot reads `bytes` at
    /// `ptr` when the dispatch resolves it (the engine may refill it until then).
    pub fn bind_cpu_constants(&self, id: u16, ptr: usize, bytes: usize) -> Result<()> {
        ensure!(bytes != 0 && bytes <= lane::ITEM_MAX_CONSTANT_BYTES, "constants cell of {bytes} bytes");
        self.mutate(move |tables| {
            for domain in tables.domains_mut(Route::ComputeOnly)? {
                domain.bind_pending_cpu(SlotClass::C3, id, ptr, bytes as u16)?;
            }
            Ok(())
        })
    }

    /// CN-C scalar args into the compute user dwords (absolute dword `offset`).
    pub fn set_user_dwords(&self, offset: usize, values: &[u32]) -> Result<()> {
        self.note_mutation();
        self.with_record(|rec| rec.set_user_dwords(offset, values))
    }

    /// CN-A: copy `payload` for class-3 semantic `id` into the record and publish it as the slot's
    /// pending CPU constants in the compute domain. An empty payload is the unpublish arm.
    pub fn publish_constants(&self, id: u16, payload: &[u8]) -> Result<()> {
        let slot = usize::from(id >> 2);
        ensure!(slot < SlotClass::C3.slots(), "constant semantic id {id:#x} is outside the class-3 table");
        self.note_mutation();
        if payload.is_empty() {
            self.with_record(|rec| rec.unpublish_constant(id));
            return self.on_tables(move |tables| tables.bind_null(Route::ComputeOnly, SlotClass::C3, id).map(drop));
        }
        let (ptr, len) = self.with_record(|rec| rec.publish_constant(id, payload))?;
        self.on_tables(move |tables| {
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
            return self.mutate(move |tables| tables.bind_null(Route::ComputeOnly, SlotClass::C0, id).map(drop));
        }
        let bytes = u32::try_from(payload.len()).context("typed view payload larger than 4 GiB")?;
        let ptr = self.with_record(|rec| rec.publish_buffer(id, payload))?;
        // Validate before enqueueing, so a failed C0 mutation can roll back the CPU snapshot.
        sv_prim::startup_ctx_inline_buffer::InlineBuffer::from_engine(ptr, bytes, stride, fmt)?;
        self.mutate(move |tables| match bind_inline_cpu(tables, Route::ComputeOnly, id, ptr, bytes, stride, fmt)? {
            InlineOutcome::Bound | InlineOutcome::Skipped => Ok(()),
            InlineOutcome::Null => bail!("typed view {id:#x}: owned copy resolved to a null pointer"),
            InlineOutcome::KeptPrevious(why) => bail!("typed view {id:#x} stride {stride:#x} format {fmt:#x}: {why}"),
        })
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

thread_local! {
    // Immutable snapshot of the actual JobServices bind handle, not a guess from scope.domain
    // or a borrow of the running JobCtx. The dispatcher owns it for this job's call and drain.
    static JOB_C3_DOMAIN: Cell<Option<u32>> = const { Cell::new(None) };
}

pub(crate) fn with_job_c3_domain<R>(available: bool, work: impl FnOnce() -> R) -> R {
    struct Restore(Option<u32>);
    impl Drop for Restore {
        fn drop(&mut self) {
            JOB_C3_DOMAIN.set(self.0);
        }
    }
    let _guard = Restore(JOB_C3_DOMAIN.replace(available.then(lane::thread_context_id)));
    work()
}

/// CN-A `00090520`: preflight the domain and slice on the producer thread, then publish to
/// exactly the table the item consumer uses. A deferred failure stops that job by name.
pub(crate) fn publish_recording_c3(
    image: usize, va: u32, id: u16, payload: &[u8],
    upload: impl FnOnce(FrameGeneration, &[u8]) -> Result<crate::startup_reader_draws::BufferSlice>,
) -> Result<(crate::startup_slot_ref_release::ReceiptOwner, Option<u64>)> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use crate::startup_slot_ref_release::ReceiptOwner;

    static NEXT: AtomicU64 = AtomicU64::new(1 << 62);
    ensure!(usize::from(id >> 2) < SlotClass::C3.slots(), "constant semantic id {id:#x} is outside class 3");
    let active = active_frame().context("compute C3 has no active native recording")?;
    if let Some(recorded) = scope::current_native_recording().and_then(|s| s.frame) {
        ensure!(recorded == active, "C3 publisher scope belongs to {recorded:?}, not {active:?}");
    }
    let (owner, generation, bound) = run_entry(image, va, Admission::Consume, |cx| {
        let frame = cx.active.context("compute C3 has no active native recording")?;
        let bound = scope::bind_frame_guard(frame)?;
        let route = Route::ComputeOnly;
        let owner = match cx.tables {
            ItemTables::Thread(key) => {
                // A new native item registry is created with a compute domain. An existing
                // table may have been registered with a different capability; check it now.
                ensure!(bind_tables::context::with_existing(key, |t| t.has_companion()).unwrap_or(true),
                    "recording C3 bind owner has no compute domain");
                ReceiptOwner::Registry { key, route }
            }
            ItemTables::Job { context_key } => {
                ensure!(JOB_C3_DOMAIN.get() == Some(context_key), "job C3 bind owner has no compute domain");
                ReceiptOwner::JobServices { route }
            }
        };
        let binding = if payload.is_empty() {
            None
        } else {
            let bytes = u32::try_from(payload.len()).context("C3 byte count")?;
            let slice = upload(frame, payload)?;
            bind_tables::constants::validate_recording_c3_slice(&slice, bytes)?;
            Some((slice, bytes, NEXT.fetch_add(1, Ordering::Relaxed)))
        };
        let generation = binding.as_ref().map(|(_, _, generation)| *generation);
        match cx.tables {
            ItemTables::Thread(_) => {
                cx.mutate(move |tables| bind_tables::constants::publish_recording_c3(tables, id, binding))?;
            }
            ItemTables::Job { context_key } => {
                let op = DeferredJobOp::RequiredServices(Box::new(move |services| {
                    let apply = || -> Result<()> {
                        ensure!(active_frame() == Some(frame), "deferred C3 recording {frame:?} is no longer active");
                        ensure!(lane::thread_context_id() == context_key, "deferred C3 bind owner changed worker");
                        let tables = services.binds.as_deref_mut()
                            .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
                            .context("job C3 bind owner has no native S3 bind tables")?;
                        bind_tables::constants::publish_recording_c3(&mut tables.tables, id, binding)
                    };
                    apply().with_context(|| format!("C3_JOB_PUBLICATION at return VA {va:08X}, semantic {id:#x}"))
                }));
                defer_to_running_job(op).map_err(|_| anyhow::anyhow!("job ended before recording C3 enqueue"))?;
                cx.note_mutation();
            }
        }
        Ok((owner, generation, bound))
    })?;
    bound.commit();
    Ok((owner, generation))
}

/// CN-G `00090C10` with a null context at a compute-consumer site: publish into the current
/// scope's item. Returns the bind tables the publication went to.
pub(crate) fn publish_typed_view(image: usize, id: u16, payload: &[u8], stride: u32, fmt: u8) -> Result<ContextKey> {
    run_entry(image, 0x0009_0C10, Admission::Consume, |cx| cx.publish_typed_view(id, payload, stride, fmt).map(|()| cx.key))
}

// ---- logical runner scopes (t_9035cb1c, finding 3) ------------------------------------------

/// Enter the runner scope of one logical item sequence a title producer runs directly (the hair
/// callback pairs `06F6D5CF -> 06F6D5E8`, `06F6EBCA -> 06F6EBE6`, the decal trail `081571D0`):
/// a new owner generation (its own item state) in the `Compute` domain, inheriting image, frame
/// and bind owner of the current scope, or on the thread's active recording without one.
/// Returns the scope's nonzero token, 0 when none was opened (the item entries then refuse by
/// name). Called by the byte-checked runner thunks before the first bind of the sequence.
///
/// # Safety
/// Runner thunk only, with the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_runner_enter(image: usize, region_va: u32) -> u64 {
    if image == 0 {
        return 0;
    }
    ensure_close_hook();
    let orphan = ScopeRequest {
        image,
        frame: active_frame(),
        domain: Domain::Compute,
        bind_owner: BindOwner::ActiveFrame,
        producer: Producer::Region(region_va),
    };
    match scope::enter_owner_child(Domain::Compute, Producer::Region(region_va), orphan) {
        Ok(token) => token.raw(),
        Err(error) => {
            sv_core::startup_guard_log::observe_once("compute-item runner refused", u64::from(region_va), || {
                format!("compute item runner {region_va:08X}: {error:#}; no scope opened, its item entries refuse")
            });
            0
        }
    }
}

/// Exit the runner scope `token` opened (0 = none was opened: nothing to do). Pops exactly that
/// scope; scopes left open inside it are closed too and reported once. Returns 1 when popped.
///
/// # Safety
/// Runner thunk only, after `skylinevice_item_runner_enter` returned `token`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_runner_exit(token: u64) -> u32 {
    if token == 0 {
        return 0;
    }
    let known = scope::token_from_raw(token).is_some();
    match scope::exit_raw(token) {
        Ok(()) => 1,
        Err(error) => {
            sv_core::startup_guard_log::observe_once("compute-item runner exit", token, || format!("compute item runner exit: {error:#}"));
            u32::from(known)
        }
    }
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
                assert!(publish_recording_c3(0x4000_0000, 0x002E_C631, (SlotClass::C3.slots() as u16) << 2, &[1], |_, _| unreachable!()).is_err());
                assert!(run_entry(0x5000_0000, 0x0009_0520, Admission::Consume, |_| Ok(())).is_err(), "foreign image");
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn state_from_another_recording_is_refused_by_name_and_not_consumed() {
        std::thread::spawn(|| {
            let a = FrameGeneration::synthetic(1, 40);
            let b = FrameGeneration::synthetic(1, 41);
            let id: u16 = (7 << 2) | 1;
            let f = SlotKey { stage: 0, table: Table::F, slot: 7, dword: 0 };
            set_test_active_frame(Some(a));
            compute_scope(|| {
                // Publication / bind / scalar on recording A: the sequence is keyed to A.
                let key = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| {
                    cx.publish_constants(id, &[9u8; 20])?;
                    cx.bind(SlotClass::C0, 4 << 2, 0x5000)?;
                    cx.set_user_dwords(0, &[1])?;
                    Ok(cx.key)
                })
                .unwrap();
                let owner = scope::current_native_recording().unwrap().owner_generation;
                assert_eq!(lane::with_compute_item(owner, |rec| rec.frame()), Some(Some(a)));
                assert!(entry(key, f).is_some());
                // The worker rotates to B; the dispatch refuses by name.
                set_test_active_frame(Some(b));
                let err = run_entry(0x4000_0000, 0x0092_0B80, Admission::Consume, |cx| cx.dispatch([1, 1, 1])).unwrap_err();
                let text = format!("{err:#}");
                assert!(text.contains("compute item state from recording") && text.contains("dispatched on"), "{text}");
                // No A state was consumed or kept: record and its tables are gone, and the
                // refusal's rollback did not resurrect them.
                assert!(lane::with_compute_item(owner, |rec| rec.is_empty() && rec.frame().is_none()));
                assert!(bind_tables::context::with_existing(key, |_| ()).is_none(), "A's slot tables disposed");
                // A new sequence on B is keyed to B.
                run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| cx.bind(SlotClass::C0, 4 << 2, 0x6000)).unwrap();
                assert_eq!(lane::with_compute_item(owner, |rec| rec.frame()), Some(Some(b)));
            });
            set_test_active_frame(None);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn dispatch_of_a_sequence_mutated_on_the_same_recording_is_not_refused_for_its_key() {
        std::thread::spawn(|| {
            let a = FrameGeneration::synthetic(2, 7);
            set_test_active_frame(Some(a));
            compute_scope(|| {
                run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| {
                    cx.bind(SlotClass::C0, 4 << 2, 0x5000)?;
                    assert_eq!(cx.check_recording().unwrap(), a);
                    Ok(())
                })
                .unwrap();
            });
            set_test_active_frame(None);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn publication_drained_into_job_services_is_visible_to_the_item_consumer() {
        use crate::native_mainview::services::ArenaBindTables;
        use std::rc::Rc;
        use sv_frame::frame_graph::{DeferredJobOp, EngineGlobals, JobCtx, JobKey, JobRef, JobServices, RangeRecorder, defer_to_running_job};
        std::thread::spawn(|| {
            let mut arena = ArenaBindTables::new(true);
            let gates = EngineGlobals::default();
            let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
            let job = JobRef { fn_va: 0x0120_59F0, job_type: 74, argument: 0, flags: 1, serial: 3 };
            let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 74 }, &gates, &mut ranges)
                .with_services(JobServices { declare: None, binds: Some(&mut arena), constants: None });
            let context_key = sv_frame::renderer_context::thread_context_id();
            let request = ScopeRequest {
                image: 0x4000_0000,
                frame: None,
                domain: Domain::Unspecified,
                bind_owner: BindOwner::JobServices { context_key },
                producer: Producer::Job { fn_va: job.fn_va, serial: job.serial },
            };
            let published = SlotKey { stage: 0, table: Table::A, slot: 4, dword: 0 };
            let own = SlotKey { stage: 0, table: Table::A, slot: 5, dword: 0 };
            scope::with_native_recording(request, || {
                // A title publication inside the job (00090C10-style) goes to JobServices...
                let publish = DeferredJobOp::Services(Box::new(|services: &mut JobServices<'_>| {
                    let binds = services.binds.as_deref_mut().unwrap().as_any_mut().downcast_mut::<ArenaBindTables>().unwrap();
                    binds.tables.bind(Route::ComputeOnly, SlotClass::C0, 4 << 2, Bound::record(0x5000)).map(drop)
                }));
                assert!(defer_to_running_job(publish).is_ok());
                ctx.sync_deferred();
                // ...and the item consumer of a scope advertising JobServices reads those tables.
                let seen = Rc::new(Cell::new(None));
                let sink = Rc::clone(&seen);
                let key = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| {
                    assert_eq!(cx.tables, ItemTables::Job { context_key });
                    cx.read_tables(move |tables| {
                        sink.set(sv_prim::startup_reader_draws::compute_entry_in(tables, published).map(|e| e.bound.word()));
                        Ok(())
                    })?;
                    // Its own bind is written to the JobServices tables too.
                    cx.bind(SlotClass::C0, 5 << 2, 0x6000)?;
                    Ok(cx.key)
                })
                .unwrap();
                ctx.sync_deferred();
                assert_eq!(seen.get(), Some(0x5000), "publication visible to the item consumer");
                let tables = &ctx.binds::<ArenaBindTables>().unwrap().tables;
                assert_eq!(sv_prim::startup_reader_draws::compute_entry_in(tables, own).map(|e| e.bound.word()), Some(0x6000));
                assert!(bind_tables::context::with_existing(key, |_| ()).is_none(), "no thread-registry table for a job scope");
                // A failed entry queues nothing.
                let failed = run_entry(0x4000_0000, 0x0854_25C0, Admission::Consume, |cx| -> Result<()> {
                    cx.bind(SlotClass::C0, 5 << 2, 0x7000)?;
                    bail!("skipped")
                });
                assert!(failed.is_err());
                ctx.sync_deferred();
                let tables = &ctx.binds::<ArenaBindTables>().unwrap().tables;
                assert_eq!(sv_prim::startup_reader_draws::compute_entry_in(tables, own).map(|e| e.bound.word()), Some(0x6000));
            });
            ctx.end_job();
        })
        .join()
        .unwrap();
    }

    #[test]
    fn recording_c3_uses_the_consumer_job_tables_and_rejects_rotated_recording() {
        use crate::startup_reader_draws::BufferSlice;
        use crate::startup_slot_ref_release::ReceiptOwner;
        use std::{cell::RefCell, rc::Rc, sync::Arc};
        use sv_frame::frame_graph::{EngineGlobals, JobCtx, JobKey, JobRef, RangeRecorder};

        std::thread::spawn(|| {
            let frame = FrameGeneration::synthetic(0, 40);
            set_test_active_frame(Some(frame));
            let mut arena = ArenaBindTables::new(true);
            let gates = EngineGlobals::default();
            let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
            let job = JobRef { fn_va: 0x0120_59F0, job_type: 74, argument: 0, flags: 1, serial: 3 };
            let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 74 }, &gates, &mut ranges)
                .with_services(JobServices { declare: None, binds: Some(&mut arena), constants: None });
            let image = 0x4000_0000;
            let request = ScopeRequest { image, frame: None, domain: Domain::Unspecified,
                bind_owner: BindOwner::JobServices { context_key: lane::thread_context_id() },
                producer: Producer::Job { fn_va: job.fn_va, serial: job.serial } };
            let slot = SlotKey { stage: 0, table: Table::F, slot: 9, dword: 0 };
            scope::with_native_recording(request, || with_job_c3_domain(false, || {
                let error = publish_recording_c3(image, 0x002E_C631, 9 << 2, &[1; 16], |_, _| {
                    panic!("a bind owner without compute must refuse before allocating")
                }).unwrap_err();
                assert!(error.to_string().contains("no compute domain"));
                assert_eq!(scope::current_native_recording().unwrap().frame, None);
            }));
            scope::with_native_recording(request, || with_job_c3_domain(true, || {
                use ash::vk::Handle;
                let va = 0x002E_C631;
                let mut retained = Vec::new();
                let mut source = [7; 20];
                let (owner, generation) = publish_recording_c3(image, va, 9 << 2, &source, |key, bytes| {
                    assert_eq!(key, frame);
                    assert_eq!(bytes, &[7; 20]);
                    let lease = Arc::new(bytes.to_vec());
                    retained.push(lease.clone());
                    Ok(BufferSlice { buffer: ash::vk::Buffer::from_raw(1), offset: 0, range: 32, lease })
                }).unwrap();
                source.fill(0);
                assert_eq!(owner, ReceiptOwner::JobServices { route: Route::ComputeOnly });
                let seen = Rc::new(RefCell::new(None));
                let sink = seen.clone();
                let key = run_entry(image, 0x0092_0B80, Admission::Consume, |cx| {
                    assert_eq!(cx.first_mutation(), Some(Some(frame)));
                    cx.read_tables(move |tables| {
                        assert!(tables.gfx.get(SlotClass::C3, 9).unwrap().is_null());
                        *sink.borrow_mut() = crate::startup_reader_draws::compute_entry_in(tables, slot);
                        Ok(())
                    })?;
                    Ok(cx.key)
                }).unwrap();
                assert!(seen.borrow().is_none());
                ctx.sync_deferred();
                let entry = seen.borrow_mut().take().unwrap();
                let Bound::Transient(upload) = entry.bound else { panic!("expected a transient C3 binding") };
                assert_eq!((Some(upload.generation), upload.bytes, upload.vec4, entry.pending), (generation, 20, 1, 0));
                assert!(bind_tables::context::with_existing(key, |_| ()).is_none());
                let weak = Arc::downgrade(&retained[0]);
                drop(upload);
                assert_eq!(publish_recording_c3(image, va, 9 << 2, &[], |_, _| unreachable!()).unwrap(), (owner, None));
                ctx.sync_deferred();
                assert!(ctx.binds::<ArenaBindTables>().unwrap().tables.domain(true).unwrap().get(SlotClass::C3, 9).unwrap().is_null());
                assert_eq!(weak.upgrade().unwrap()[..20], [7; 20]);
                retained.clear();
                assert!(weak.upgrade().is_none());
                // A recording change after enqueue is a dispatcher error, not a stale read.
                assert_eq!(publish_recording_c3(image, va, 9 << 2, &[], |_, _| unreachable!()).unwrap(), (owner, None));
                assert!(defer_to_running_job(DeferredJobOp::Services(Box::new(|_| {
                    panic!("consumer after failed C3 publication must not run")
                }))).is_ok());
                set_test_active_frame(Some(FrameGeneration::synthetic(0, 41)));
                assert!(publish_recording_c3(image, va, 9 << 2, &[1; 16], |_, _| unreachable!()).is_err());
                ctx.end_job();
                let error = ctx.take_deferred_failure().expect("C3 publication error must reach the dispatcher");
                assert!(format!("{error:#}").contains("C3_JOB_PUBLICATION at return VA 002EC631"));
                assert!(ctx.take_deferred_errors().is_empty());
            }));
        }).join().unwrap();
    }

    #[test]
    fn runner_exports_open_their_own_owner_and_pop_exactly_their_token() {
        std::thread::spawn(|| {
            assert_eq!(unsafe { skylinevice_item_runner_enter(0, 0x0815_71D0) }, 0, "no image: not entered");
            assert_eq!(unsafe { skylinevice_item_runner_exit(0) }, 0);
            compute_scope(|| {
                let job = scope::current_native_recording().unwrap();
                run_entry(0x4000_0000, 1, Admission::Consume, |cx| cx.set_user_dwords(0, &[5])).unwrap();
                let token = unsafe { skylinevice_item_runner_enter(0x4000_0000, 0x0815_71D0) };
                assert_ne!(token, 0);
                let runner = scope::current_native_recording().unwrap();
                assert_ne!(runner.owner_generation, job.owner_generation);
                assert_eq!((runner.domain, runner.bind_owner), (Domain::Compute, job.bind_owner));
                // The trail's items do not inherit the stock job's item state.
                let seen = run_entry(0x4000_0000, 2, Admission::Consume, |cx| Ok(cx.snapshot().user_dword(0))).unwrap();
                assert_eq!(seen, None);
                assert_eq!(unsafe { skylinevice_item_runner_exit(token) }, 1);
                assert_eq!(scope::current_native_recording(), Some(job));
                assert!(!lane::has_compute_item(runner.owner_generation), "runner item closed with its scope");
                let kept = run_entry(0x4000_0000, 3, Admission::Consume, |cx| Ok(cx.snapshot().user_dword(0))).unwrap();
                assert_eq!(kept, Some(5), "the job's item survives the runner");
            });
            // A Graphics scope refuses a compute runner: token 0.
            let request = ScopeRequest { image: 0x4000_0000, frame: None, domain: Domain::Graphics, bind_owner: BindOwner::ActiveFrame, producer: Producer::Pass("MV-09") };
            scope::with_native_recording(request, || {
                assert_eq!(unsafe { skylinevice_item_runner_enter(0x4000_0000, 0x06F6_D5CF) }, 0);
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
