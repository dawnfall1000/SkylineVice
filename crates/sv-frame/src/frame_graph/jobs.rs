//! Native render-job dispatcher (spec S5 D1, D4, section 3.4).
//!
//! The 51 producers keep writing the title ring (`RenderJobQueue` 0E6B70A0).
//! The consumer `FrameMarkerWorkerThreadEntry` 08BD10E0 keeps its stock pop,
//! context reset, completion tail (`ctx+0xC` span close, `ctx+0x49065/66`,
//! freelist return at 08BD24F3..), the buffer-index flip at 08BD1751 and the
//! hand-off semaphore; only the job body call `call [r12+8]` at 08BD23BA is
//! routed here, and the Subrender fan-out test at 08BD1BD3 is forced to the
//! inline path (D4) while native jobs are enabled. Routing is by job function
//! VA (types 36 and 66 have two bodies each).
//!
//! Policy for a job VA without a native owner: log once (type, fn, arg,
//! ranges, size), skip the body, report "handled" so the stock consumer tail
//! completes the record exactly as after a body that recorded nothing.
//! Exceptions: the GAME-CORE job runs stock, and the jobs with CPU-visible
//! effects get a named refusal until an owner exists.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use anyhow::{Result, bail, ensure};

use super::ctx::JobCtx;
use super::job_table::{BoundarySide, JobRow, job_row};
use super::gates::PE_BIAS;

/// Title queue object layout (stock producer `EnqueueRenderJob` 08BBCEA0 and
/// consumer pops at 08BD16A9 / 08BD1B58 / 08BD266E) [R ELF bytes].
pub mod layout {
    /// u32 serial, copied into `rec+0x20` then incremented.
    pub const SERIAL: usize = 0x10;
    /// 128 x record pointer.
    pub const RING: usize = 0x50;
    pub const RING_LEN: u32 = 128;
    /// u32 write index (producer pre-increments, wraps at 128).
    pub const WRITE: usize = 0x450;
    /// u32 read index (consumer pre-increments, wraps at 128).
    pub const READ: usize = 0x454;
    /// u32 queued count (producer drops the record when > 127).
    pub const COUNT: usize = 0x458;
    /// u64 free record count (`int 41h` in the producer when 0).
    pub const FREE: usize = 0x480;
    /// u64 record pool size (producer refuses when <= 0x2F).
    pub const POOL: usize = 0x488;
    /// Freelist head; link in `rec+0`.
    pub const FREELIST: usize = 0x490;
    /// Queue lock taken around the freelist return (08BD16FF / 08BD171F).
    pub const LOCK: usize = 0x4A0;
    /// Semaphore the consumer waits on (`[queue+0x4C0]-1`, 08BD16A4).
    pub const SEMAPHORE: usize = 0x4C0;
    /// Per-type table; `INT_MIN` = run inline, else Subrender fan-out (08BD1BCC).
    pub const TYPE_TABLE: usize = 0x530;
    /// ELF VA of the `RenderJobQueue` pointer cell.
    pub const QUEUE_CELL_VA: u32 = 0x0E6B70A0;
}

/// The 48-byte title job record [R `EnqueueRenderJob` 08BBCEA0].
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct JobRecord {
    /// Dependency (`r8`); reused as the freelist link while free.
    pub link: u64,
    /// Job body (absolute address in the mapped title image).
    pub function: u64,
    /// First argument (`rdi`), the phase object for phase jobs.
    pub argument: u64,
    /// Second argument (`esi`).
    pub flags: u32,
    pub job_type: u32,
    pub serial: u32,
    pub _pad: u32,
    /// Callback chain drained by the discard loop at 08BD16DF; producers write 0.
    pub chain: u64,
}

const _: () = assert!(std::mem::size_of::<JobRecord>() == 48);
const _: () = assert!(std::mem::offset_of!(JobRecord, function) == 0x08);
const _: () = assert!(std::mem::offset_of!(JobRecord, argument) == 0x10);
const _: () = assert!(std::mem::offset_of!(JobRecord, flags) == 0x18);
const _: () = assert!(std::mem::offset_of!(JobRecord, job_type) == 0x1C);
const _: () = assert!(std::mem::offset_of!(JobRecord, serial) == 0x20);
const _: () = assert!(std::mem::offset_of!(JobRecord, chain) == 0x28);

/// A popped job, keyed by its ELF VA.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JobRef {
    pub fn_va: u32,
    pub job_type: u32,
    pub argument: u64,
    pub flags: u32,
    pub serial: u32,
}

impl JobRef {
    /// Translates `rec.function` from the mapped image to an ELF VA.
    pub fn from_record(record: &JobRecord, image_base: usize) -> Result<Self> {
        let rva = (record.function as usize)
            .checked_sub(image_base)
            .and_then(|offset| offset.checked_sub(PE_BIAS))
            .filter(|va| *va <= u32::MAX as usize)
            .ok_or_else(|| anyhow::anyhow!("job function {:#x} outside the title image", record.function))?;
        Ok(Self {
            fn_va: rva as u32,
            job_type: record.job_type,
            argument: record.argument,
            flags: record.flags,
            serial: record.serial,
        })
    }
}

/// Target of a `jmp rel32` (`E9`) thunk at `va`, if the title bytes there are one.
pub fn thunk_body_va(va: u32, read5: &dyn Fn(u32) -> Option<[u8; 5]>) -> Option<u32> {
    let bytes = read5(va)?;
    if bytes[0] != 0xE9 {
        return None;
    }
    let rel = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    u32::try_from(i64::from(va) + 5 + i64::from(rel)).ok()
}

/// Native owner of one job function (a whole job body, D1).
pub trait NativeJob: Send + Sync {
    fn name(&self) -> &'static str;
    /// Replaces the body: `fn(arg, flags)`. Must open/close its own `JobScope`.
    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()>;
    /// Renderer domain of the whole job body (recording scope). Default: a deliberately
    /// unspecified mixed body whose passes declare their own domain. A job that records only
    /// compute (or only graphics) declares it.
    fn domain(&self) -> crate::recording_scope::Domain {
        crate::recording_scope::Domain::Unspecified
    }
}

/// Job bodies that stay stock: the GAME-CORE side per boundary.tsv (S5 D1), and renderer jobs whose
/// body already runs on native primitive owners (it ran that way with native jobs off, and the native
/// prologue/tail now keep the null console context out of the worker loop). A native owner replaces
/// the second group by moving the row to an owner registration.
pub static STOCK_JOBS: [(u32, &str); 3] = [
    (
        0x06F684C0,
        "type 62 RunHairKeyBankTransferCallback (queued by 0627DFA0, arg 0): Mixed; the FIRST job of every world frame: its RunInitialFrameSetup call 06F684EA begins the world frame (the shared 0318C870 body cut serves it as a non-admitted begin, skylinevice_begin_startup_frame) and type 64 06F705E0 ends it. CPU transfer/key-bank work runs stock; its renderer-context sites are lowered by attach_ps5_hair_region_cuts.py (null-ctx declaration arms before 0023F890, stage selection into the scope shadow, dispatch tail 06F6EDC6, ctx+125D8 clears) and the item entries of attach_ps5_hair_compute_items.py (t_4d7717fa)",
    ),
    (
        0x06F705E0,
        "type 64 RunRetailSchedulerFrameCallbackThird: Mixed; its CPU work must run every frame: the Row189 template rotation head (epoch/serial stores, 0133CA50 ring lock + memcpy), the tail 01203FF0, SelectAndActivateIndexedCamera 01959330, RunSchedulerFrameCleanupTarget 01A1E5E0 x2 and ProcessRetailDeferredStreamingReleases 002EDA50. Its renderer-context sites have native owners: head ctx bytes and 08534EA0 calls (attach_ps5_third_head.py), 0023F890 (context-free S1 declare), RendererCopyRegion 06F70870 (0026A900 null-context copy on the active recording), 06F70AF5/06F70B41 (attach_ps5_third_finish.py). Skipping the body (r445 HLE trace) stopped the frame end after ~1,300-1,600 frames",
    ),
    (
        0x011F5060,
        "type 33 RunTerrainCallbackGatedByEnableByte: GAME-CORE (boundary.tsv); runs stock, only its Begin/End/Switch entries are native (S5 D1)",
    ),
];

/// Type 36 `ProcessDecalHitDetectionPass_Candidate` (03180380, record VA is the E9 thunk 03180370)
/// is not stock-runnable: boot live1p, the first time the thunk resolved, faulted at its inline
/// C-table bind 031805C6 (`cmp [ctx+8*slot+0x39C0]`, null context). It is skipped as unowned until
/// every context site of the body has a native owner (contract Y).
///
/// Job bodies refused by name. Empty: S5 spec line 26 (renderer-context rule 3) skips an unowned
/// job body and completes its record instead of trapping. The former entries (type 65 meshlet
/// cull/composite 02E33470, first-person weapon 11/13/14) are RENDERER jobs without an owner
/// (no proven CPU-visible output), so they are skipped like the rest.
pub static REFUSED_JOBS: [(u32, &str); 0] = [];

fn listed(table: &[(u32, &'static str)], fn_va: u32) -> Option<&'static str> {
    table.iter().find(|(va, _)| *va == fn_va).map(|(_, why)| *why)
}

/// How a job function is served.
#[derive(Clone)]
pub enum Route {
    Owned(Arc<dyn NativeJob>),
    Stock(&'static str),
    Refused(&'static str),
    Unowned,
}

/// `fn VA -> native job owner`.
#[derive(Default)]
pub struct JobRegistry {
    owners: BTreeMap<u32, Arc<dyn NativeJob>>,
}

impl JobRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers the native owner of one job body. An owner supersedes a
    /// refusal; the GAME-CORE job and a second owner for one VA are refused.
    pub fn register(&mut self, fn_va: u32, owner: Arc<dyn NativeJob>) -> Result<()> {
        if let Some(why) = listed(&STOCK_JOBS, fn_va) {
            bail!("job {fn_va:08X} stays stock: {why}");
        }
        if let Some(row) = job_row(fn_va) {
            ensure!(row.side != BoundarySide::GameCore, "job {fn_va:08X} is GAME-CORE");
        }
        if let Some(existing) = self.owners.get(&fn_va) {
            bail!("job {fn_va:08X} already owned by {}", existing.name());
        }
        self.owners.insert(fn_va, owner);
        Ok(())
    }

    pub fn route(&self, fn_va: u32) -> Route {
        if let Some(owner) = self.owners.get(&fn_va) {
            return Route::Owned(owner.clone());
        }
        if let Some(why) = listed(&STOCK_JOBS, fn_va) {
            return Route::Stock(why);
        }
        if let Some(why) = listed(&REFUSED_JOBS, fn_va) {
            return Route::Refused(why);
        }
        Route::Unowned
    }

    pub fn owned(&self) -> usize {
        self.owners.len()
    }
}

/// What the consumer cut does next.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Native owner ran; the stock tail completes the record.
    RanNative,
    /// No owner: body skipped, the stock tail completes the record.
    SkippedUnowned,
    /// Replay the stock body.
    RunStock,
    /// Named refusal (focused stop).
    Refused(&'static str),
    /// The native owner failed (focused stop).
    OwnerFailed(String),
}

impl Outcome {
    /// Status protocol of the installer thunk: 0 stock, 1 handled, 2 stop.
    pub fn status(&self) -> u32 {
        match self {
            Outcome::RunStock => 0,
            Outcome::RanNative | Outcome::SkippedUnowned => 1,
            Outcome::Refused(_) | Outcome::OwnerFailed(_) => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DispatchStats {
    pub dispatched: u64,
    pub native: u64,
    pub skipped: u64,
    pub stock: u64,
    pub refused: u64,
    pub failed: u64,
    /// Drain batches closed by `note_drained`.
    pub batches: u64,
}

/// Drain batches logged in full (type/fn sequence) before going quiet.
pub const LOGGED_BATCHES: u64 = 16;

pub struct JobDispatcher {
    registry: JobRegistry,
    seen_unowned: BTreeSet<u32>,
    seen_refused: BTreeSet<u32>,
    seen_stock: BTreeSet<u32>,
    seen_thunks: BTreeSet<u32>,
    stats: DispatchStats,
    batch: Vec<(u32, u32)>,
    log: Vec<String>,
}

impl JobDispatcher {
    pub fn new(registry: JobRegistry) -> Self {
        Self {
            registry,
            seen_unowned: BTreeSet::new(),
            seen_refused: BTreeSet::new(),
            seen_stock: BTreeSet::new(),
            seen_thunks: BTreeSet::new(),
            stats: DispatchStats::default(),
            batch: Vec::new(),
            log: Vec::new(),
        }
    }

    pub fn registry_mut(&mut self) -> &mut JobRegistry {
        &mut self.registry
    }

    pub fn stats(&self) -> DispatchStats {
        self.stats
    }

    /// Log lines produced since the last call (the arena prints them).
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    fn describe(job: &crate::frame_graph::JobRef, row: Option<&JobRow>) -> String {
        let mut text = format!(
            "type {} fn {:08X} arg {:#x} flags {:#x}",
            job.job_type, job.fn_va, job.argument, job.flags
        );
        match row {
            Some(row) => {
                let _ = write!(
                    text,
                    " ({}, {}, ranges {:?}, size {} B, {} AGC imports)",
                    row.name, row.family, row.ranges, row.body_bytes, row.agc_imports
                );
                if row.job_type != job.job_type {
                    let _ = write!(text, " [table type {}]", row.job_type);
                }
            }
            None => text.push_str(" (not in the S5 job table)"),
        }
        text
    }

    /// Routes one popped job by its record VA, with no title bytes to resolve thunks against.
    pub fn dispatch(&mut self, ctx: &mut JobCtx<'_>) -> Outcome {
        self.dispatch_with(ctx, &|_| None)
    }

    /// Routes one popped job. The context carries the job record. `read5(va)` returns the five
    /// title bytes at an ELF VA. A record whose function starts with `E9 rel32` (a `jmp` thunk)
    /// is looked up (job table, owners, stock/refused lists, once-logs) by the jump target's
    /// body VA; the record (`ctx.job.fn_va`) keeps the thunk VA for every stock continuation.
    pub fn dispatch_with(&mut self, ctx: &mut JobCtx<'_>, read5: &dyn Fn(u32) -> Option<[u8; 5]>) -> Outcome {
        let mut job = ctx.job;
        let thunk = job.fn_va;
        let body = thunk_body_va(thunk, read5).unwrap_or(thunk);
        if body != thunk && self.seen_thunks.insert(thunk) {
            self.log.push(format!(
                "render job thunk resolved (logged once): {thunk:08X} -> {body:08X} (type {})",
                job.job_type
            ));
        }
        self.stats.dispatched += 1;
        self.batch.push((job.job_type, body));
        let looked_up = body;
        job.fn_va = looked_up;
        let row = job_row(looked_up);
        match self.registry.route(looked_up) {
            // The owner runs in a child scope of the job's recording scope that declares the
            // job's domain (a no-op without a scope; an inadmissible domain is the owner's error).
            Route::Owned(owner) => match crate::recording_scope::with_child(
                owner.domain(),
                crate::recording_scope::Producer::Job { fn_va: job.fn_va, serial: job.serial },
                || owner.run(ctx),
            )
            .and_then(|result| result)
            {
                Ok(()) => {
                    self.stats.native += 1;
                    Outcome::RanNative
                }
                Err(error) => {
                    self.stats.failed += 1;
                    let line = format!(
                        "native render job {} failed: {}: {error:#}",
                        owner.name(),
                        Self::describe(&job, row)
                    );
                    self.log.push(line.clone());
                    Outcome::OwnerFailed(line)
                }
            },
            Route::Stock(why) => {
                self.stats.stock += 1;
                if self.seen_stock.insert(job.fn_va) {
                    self.log.push(format!("stock render job: {}: {why}", Self::describe(&job, row)));
                }
                Outcome::RunStock
            }
            Route::Refused(why) => {
                self.stats.refused += 1;
                if self.seen_refused.insert(job.fn_va) {
                    self.log.push(format!("refused render job: {}: {why}", Self::describe(&job, row)));
                }
                Outcome::Refused(why)
            }
            Route::Unowned => {
                self.stats.skipped += 1;
                if self.seen_unowned.insert(job.fn_va) {
                    self.log.push(format!(
                        "unowned render job skipped (logged once): {}; record completed by the stock consumer tail",
                        Self::describe(&job, row)
                    ));
                }
                Outcome::SkippedUnowned
            }
        }
    }

    /// The consumer found the ring empty after this job (count 0): closes the
    /// drain batch and logs its `(type, fn)` sequence for the first batches.
    pub fn note_drained(&mut self) {
        if self.batch.is_empty() {
            return;
        }
        self.stats.batches += 1;
        if self.stats.batches <= LOGGED_BATCHES {
            let jobs: Vec<String> = self.batch.iter().map(|(t, f)| format!("{t}:{f:08X}")).collect();
            self.log.push(format!(
                "render-job drain batch {}: {} jobs [{}] (native {} skipped {} stock {} refused {})",
                self.stats.batches,
                jobs.len(),
                jobs.join(" "),
                self.stats.native,
                self.stats.skipped,
                self.stats.stock,
                self.stats.refused
            ));
        }
        self.batch.clear();
    }
}

/// `SKYLINEVICE_NATIVE_JOBS=1` enables the dispatcher; anything else keeps
/// every stock job body (default).
pub fn native_jobs_enabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim() == "1")
}

/// No-op owner for tests and bring-up; registers nothing by itself.
pub struct NoopJob {
    pub runs: std::sync::atomic::AtomicU64,
}

impl NoopJob {
    pub fn new() -> Self {
        Self { runs: std::sync::atomic::AtomicU64::new(0) }
    }
}

impl Default for NoopJob {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeJob for NoopJob {
    fn name(&self) -> &'static str {
        "noop-test-owner"
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        self.runs.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let range = job_row(ctx.job.fn_va).and_then(|row| row.ranges.first().copied());
        if let Some(range) = range {
            ctx.select_range(range)?;
        }
        ctx.end_job();
        Ok(())
    }
}

/// Byte-level model of the title queue protocol (producer helper, inline
/// producers, consumer pop, freelist return). GPU-free; the dispatcher keeps
/// this protocol because producers on other threads write the same memory.
pub struct QueueModel {
    pub queue: Vec<u8>,
    /// Records live in their own arena; pointers are arena indices + 1.
    pub records: Vec<JobRecord>,
}

/// Stock `int 41h` / `ud2` preconditions of the producer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProducerStop {
    FreelistEmpty,
    PoolTooSmall,
}

impl QueueModel {
    pub fn new(pool: usize) -> Self {
        let mut model = Self { queue: vec![0; 0x540], records: vec![JobRecord::default(); pool] };
        model.put64(layout::POOL, pool as u64);
        model.put64(layout::FREE, pool as u64);
        // Freelist: 1 -> 2 -> ... -> pool -> 0.
        for index in 0..pool {
            model.records[index].link = if index + 1 < pool { index as u64 + 2 } else { 0 };
        }
        model.put64(layout::FREELIST, if pool == 0 { 0 } else { 1 });
        model
    }

    pub fn get32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.queue[at..at + 4].try_into().unwrap())
    }

    pub fn put32(&mut self, at: usize, value: u32) {
        self.queue[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    pub fn get64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.queue[at..at + 8].try_into().unwrap())
    }

    pub fn put64(&mut self, at: usize, value: u64) {
        self.queue[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn record(&mut self, pointer: u64) -> &mut JobRecord {
        &mut self.records[pointer as usize - 1]
    }

    /// `EnqueueRenderJob(queue, type, fn, arg, dep, flags)` 08BBCEA0. Returns the
    /// record pointer; `Ok(None)`-equivalent drop is reported as `Ok(false)`.
    pub fn enqueue_helper(
        &mut self, job_type: u32, function: u64, argument: u64, dependency: u64, flags: u32,
    ) -> Result<(u64, bool), ProducerStop> {
        if self.get64(layout::FREE) == 0 {
            return Err(ProducerStop::FreelistEmpty);
        }
        if self.get64(layout::POOL) <= 0x2F {
            return Err(ProducerStop::PoolTooSmall);
        }
        let pointer = self.get64(layout::FREELIST);
        let next = self.record(pointer).link;
        self.put64(layout::FREELIST, next);
        self.put64(layout::FREE, self.get64(layout::FREE) - 1);
        let serial = self.get32(layout::SERIAL);
        self.put32(layout::SERIAL, serial.wrapping_add(1));
        *self.record(pointer) = JobRecord {
            link: dependency,
            function,
            argument,
            flags,
            job_type,
            serial,
            _pad: 0,
            chain: 0,
        };
        Ok((pointer, self.publish(pointer)))
    }

    /// The 48 inline producer sites: identical writes, same order [R top-phase].
    pub fn enqueue_inline(
        &mut self, job_type: u32, function: u64, argument: u64, dependency: u64, flags: u32,
    ) -> Result<(u64, bool), ProducerStop> {
        // Inline copies write the same fields as the helper; modelled as a
        // separate entry so a divergent site can be pinned here.
        self.enqueue_helper(job_type, function, argument, dependency, flags)
    }

    /// Ring publication; a full ring (count > 127) leaves the record off the ring.
    fn publish(&mut self, pointer: u64) -> bool {
        let count = self.get32(layout::COUNT);
        if count as i32 > 0x7F {
            return false;
        }
        let mut write = self.get32(layout::WRITE) + 1;
        if write == layout::RING_LEN {
            write = 0;
        }
        self.put64(layout::RING + 8 * write as usize, pointer);
        self.put32(layout::WRITE, write);
        self.put32(layout::COUNT, count + 1);
        true
    }

    /// Consumer pop (08BD1B58): `--count; read = (read+1) % 128; rec = ring[read]`.
    pub fn pop(&mut self) -> Option<u64> {
        if self.get32(layout::COUNT) == 0 {
            return None;
        }
        self.put32(layout::COUNT, self.get32(layout::COUNT) - 1);
        let mut read = self.get32(layout::READ) + 1;
        if read == layout::RING_LEN {
            read = 0;
        }
        self.put32(layout::READ, read);
        Some(self.get64(layout::RING + 8 * read as usize))
    }

    /// Completion tail (08BD24F3..): `rec.link = head; head = rec; ++free`.
    pub fn complete(&mut self, pointer: u64) {
        let head = self.get64(layout::FREELIST);
        self.record(pointer).link = head;
        self.put64(layout::FREELIST, pointer);
        self.put64(layout::FREE, self.get64(layout::FREE) + 1);
    }

    pub fn record_at(&self, pointer: u64) -> JobRecord {
        self.records[pointer as usize - 1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_graph::{EngineGlobals, JobKey, RangeRecorder};
    use crate::frame_graph::job_table::JOB_TABLE;

    const IMAGE: usize = 0x7FF6_0000_0000;

    fn job(fn_va: u32, job_type: u32) -> JobRef {
        JobRef { fn_va, job_type, argument: 0x1234, flags: 1, serial: 0 }
    }

    fn run(dispatcher: &mut JobDispatcher, job: JobRef) -> Outcome {
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::new();
        let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: job.job_type }, &gates, &mut ranges);
        dispatcher.dispatch(&mut ctx)
    }

    #[test]
    fn jobq_ring_model_wrap_freelist_serial() {
        let mut q = QueueModel::new(0x30);
        let mut serial = 0;
        // 1000 rounds of enqueue/pop/complete: indices wrap at 128.
        for round in 0..1000u64 {
            let (pointer, queued) = q.enqueue_helper(1, 0x1000 + round, round, 0, 1).unwrap();
            assert!(queued);
            assert_eq!(q.record_at(pointer).serial, serial);
            serial += 1;
            assert_eq!(q.pop(), Some(pointer));
            assert_eq!(q.record_at(pointer).function, 0x1000 + round);
            q.complete(pointer);
            assert_eq!(q.get32(layout::READ), q.get32(layout::WRITE));
            assert!(q.get32(layout::READ) < 128);
        }
        assert_eq!(q.get32(layout::SERIAL), 1000);
        assert_eq!(q.get64(layout::FREE), 0x30);
    }

    #[test]
    fn jobq_producer_stops_match_stock() {
        // Freelist exhaustion: the 0x31st record hits `int 41h` (free == 0).
        let mut q = QueueModel::new(0x30);
        for _ in 0..0x30 {
            q.enqueue_helper(8, 0x011F4F10, 0, 0, 0).unwrap();
        }
        assert_eq!(q.enqueue_helper(8, 0x011F4F10, 0, 0, 0), Err(ProducerStop::FreelistEmpty));
        // A pool of 0x2F nodes or fewer is refused before any write.
        let mut small = QueueModel::new(0x2F);
        let before = small.queue.clone();
        assert_eq!(small.enqueue_helper(1, 0, 0, 0, 0), Err(ProducerStop::PoolTooSmall));
        assert_eq!(small.queue, before);
    }

    #[test]
    fn jobq_full_ring_drops_publication() {
        let mut q = QueueModel::new(200);
        for _ in 0..128 {
            assert!(q.enqueue_helper(1, 1, 0, 0, 0).unwrap().1);
        }
        assert_eq!(q.get32(layout::COUNT), 128);
        let (_, queued) = q.enqueue_helper(1, 1, 0, 0, 0).unwrap();
        assert!(!queued, "count > 127: the record leaves the freelist but not onto the ring");
        assert_eq!(q.get32(layout::COUNT), 128);
    }

    #[test]
    fn jobq_inline_and_helper_produce_identical_state() {
        let mut a = QueueModel::new(0x30);
        let mut b = QueueModel::new(0x30);
        for (t, f) in [(1u32, 0x0369E590u64), (21, 0x011F8700), (64, 0x06F705E0)] {
            a.enqueue_helper(t, f, 7, 0, 1).unwrap();
            b.enqueue_inline(t, f, 7, 0, 1).unwrap();
        }
        assert_eq!(a.queue, b.queue);
        assert_eq!(a.records, b.records);
    }

    #[test]
    fn job_ref_translates_image_addresses() {
        let record = JobRecord {
            function: (IMAGE + PE_BIAS + 0x0369E590) as u64,
            job_type: 1,
            argument: 0xABC,
            flags: 1,
            ..Default::default()
        };
        let job = JobRef::from_record(&record, IMAGE).unwrap();
        assert_eq!((job.fn_va, job.job_type, job.argument), (0x0369E590, 1, 0xABC));
        let bad = JobRecord { function: 0x10, ..record };
        assert!(JobRef::from_record(&bad, IMAGE).is_err());
    }

    #[test]
    fn job_table_key_by_fn() {
        // Types 36 and 66 resolve to two distinct bodies each.
        for t in [36, 66] {
            let fns: Vec<u32> = JOB_TABLE.iter().filter(|r| r.job_type == t).map(|r| r.job_fn).collect();
            assert_eq!(fns.len(), 2, "type {t}");
            assert_ne!(fns[0], fns[1]);
        }
        let mut unique: Vec<u32> = JOB_TABLE.iter().map(|r| r.job_fn).collect();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), JOB_TABLE.len());
        // Two owners for the two type-36 bodies are independent registrations.
        let mut registry = JobRegistry::new();
        registry.register(0x02BB3B70, Arc::new(NoopJob::new())).unwrap();
        assert!(matches!(registry.route(0x02BB3B70), Route::Owned(_)));
        assert!(matches!(registry.route(0x03180380), Route::Unowned));
    }

    #[test]
    fn hair_world_frame_begin_job_62_runs_stock() {
        // t_4d7717fa: type 62 (06F684C0) begins every world frame; skipping it left the type-64
        // finish without a begun frame. It is a table row (Mixed) routed to the stock body.
        let row = job_row(0x06F684C0).expect("type 62 is in the job table");
        assert_eq!((row.job_type, row.enqueue_fn, row.side), (62, 0x0627DFA0, BoundarySide::Mixed));
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        let outcome = run(&mut dispatcher, job(0x06F684C0, 62));
        assert_eq!(outcome, Outcome::RunStock);
        assert_eq!(outcome.status(), 0);
        let log = dispatcher.take_log();
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(log[0].starts_with("stock render job: type 62 fn 06F684C0") && !log[0].contains("not in the S5 job table"), "{log:?}");
        assert!(matches!(dispatcher.registry_mut().route(0x06F684C0), Route::Stock(why) if why.starts_with("type 62 ")));
        assert!(dispatcher.registry_mut().register(0x06F684C0, Arc::new(NoopJob::new())).is_err(), "stock job takes no owner");
        assert_eq!(dispatcher.stats().stock, 1);
    }

    #[test]
    fn unknown_fn_is_logged_once_skipped_and_completed() {
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        let unknown = job(0x0000_4242, 99);
        assert_eq!(run(&mut dispatcher, unknown), Outcome::SkippedUnowned);
        assert_eq!(run(&mut dispatcher, unknown), Outcome::SkippedUnowned);
        assert_eq!(Outcome::SkippedUnowned.status(), 1);
        let log = dispatcher.take_log();
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(log[0].contains("fn 00004242") && log[0].contains("not in the S5 job table"));
        // A table job logs its static ranges and size.
        assert_eq!(run(&mut dispatcher, job(0x011F4F10, 8)), Outcome::SkippedUnowned);
        let log = dispatcher.take_log();
        assert!(log[0].contains("ranges [19, 20]") && log[0].contains("336 B"), "{log:?}");
        assert_eq!(dispatcher.stats().skipped, 3);
    }

    #[test]
    fn e9_thunk_resolves_to_body_once() {
        // 02DA4F60: E9 rel32 -> 02DA4F70 (job type 30); 011F4F10 has no thunk byte.
        let title = |va: u32| -> Option<[u8; 5]> {
            (va == 0x02DA4F60).then(|| {
                let rel = 0x02DA4F70i32 - 0x02DA4F65;
                let r = rel.to_le_bytes();
                [0xE9, r[0], r[1], r[2], r[3]]
            })
        };
        assert_eq!(thunk_body_va(0x02DA4F60, &title), Some(0x02DA4F70));
        assert_eq!(thunk_body_va(0x02DA4F70, &title), None);
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::new();
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        for _ in 0..2 {
            let j = job(0x02DA4F60, 30);
            let mut ctx = JobCtx::new(j, JobKey { seq: 0, job_type: 30 }, &gates, &mut ranges);
            dispatcher.dispatch_with(&mut ctx, &title);
            assert_eq!(ctx.job.fn_va, 0x02DA4F60, "record keeps the thunk VA");
        }
        let log = dispatcher.take_log();
        assert_eq!(log.iter().filter(|l| l.contains("02DA4F60 -> 02DA4F70")).count(), 1, "{log:?}");
        assert!(log.iter().any(|l| l.contains("fn 02DA4F70") && l.contains("sub_2DA4F70")), "{log:?}");
        // Direct entry: unchanged, no thunk line.
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        let j = job(0x02DA4F70, 30);
        let mut ctx = JobCtx::new(j, JobKey { seq: 0, job_type: 30 }, &gates, &mut ranges);
        dispatcher.dispatch_with(&mut ctx, &title);
        assert!(!dispatcher.take_log().iter().any(|l| l.contains("thunk")));
    }

    #[test]
    fn ambient_job_36_dispatches_by_body_but_facade_keeps_the_entry_va() {
        const THUNK: u32 = 0x03180370;
        const BODY: u32 = 0x03180380;
        let title = |va| (va == THUNK).then_some([0xE9, 0x0B, 0, 0, 0]);
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::new();
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        for entry in [THUNK, BODY] {
            let mut ctx = JobCtx::new(job(entry, 36), JobKey { seq: 0, job_type: 36 }, &gates, &mut ranges);
            assert_eq!(dispatcher.dispatch_with(&mut ctx, &title), Outcome::SkippedUnowned);
            assert_eq!(ctx.job.fn_va, entry, "the facade sees the original job record");
        }
        assert_eq!(dispatcher.batch, [(36, BODY), (36, BODY)]);
        assert!(dispatcher.seen_unowned.contains(&BODY));
        assert!(!dispatcher.seen_unowned.contains(&THUNK));
    }

    #[test]
    fn named_refusals_and_stock_job() {
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        for (fn_va, _) in REFUSED_JOBS {
            let t = job_row(fn_va).unwrap().job_type;
            let outcome = run(&mut dispatcher, job(fn_va, t));
            assert!(matches!(outcome, Outcome::Refused(_)), "{fn_va:08X}");
            assert_eq!(outcome.status(), 2);
        }
        let terrain = run(&mut dispatcher, job(0x011F5060, 33));
        assert_eq!(terrain, Outcome::RunStock);
        assert_eq!(terrain.status(), 0);
        // Type 64 (06F705E0, enqueued by 064FE420): the scheduler frame-callback-third frame end runs
        // stock on its native primitive owners; skipping it froze the frame end (r445).
        let third = run(&mut dispatcher, job(0x06F705E0, 64));
        assert_eq!(third, Outcome::RunStock);
        assert_eq!(third.status(), 0);
        assert!(matches!(dispatcher.registry_mut().route(0x06F705E0), Route::Stock(why) if why.starts_with("type 64 ")));
        assert!(dispatcher.registry_mut().register(0x06F705E0, Arc::new(NoopJob::new())).is_err(), "stock job takes no owner");
        assert_eq!(dispatcher.stats().skipped, 0, "type 64 is never skipped");
        // GAME-CORE job cannot be given an owner.
        assert!(dispatcher.registry_mut().register(0x011F5060, Arc::new(NoopJob::new())).is_err());
        // The colour picker body is a whole render pass (targets, material-lane draws, reduction,
        // readback) on the renderer context: it needs a native owner, until then it is skipped.
        assert_eq!(run(&mut dispatcher, job(0x01317B80, 45)), Outcome::SkippedUnowned);
        // A refused job becomes native once an owner exists.
        let owner = Arc::new(NoopJob::new());
        dispatcher.registry_mut().register(0x02E33470, owner.clone()).unwrap();
        assert_eq!(run(&mut dispatcher, job(0x02E33470, 65)), Outcome::RanNative);
        assert!(dispatcher.registry_mut().register(0x02E33470, owner).is_err(), "second owner");
    }

    #[test]
    fn noop_owner_runs_and_selects_the_job_range() {
        let owner = Arc::new(NoopJob::new());
        let mut registry = JobRegistry::new();
        registry.register(0x011F5B30, owner.clone()).unwrap(); // type 15, range 135
        let mut dispatcher = JobDispatcher::new(registry);
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::new();
        let j = job(0x011F5B30, 15);
        let mut ctx = JobCtx::new(j, JobKey { seq: 0, job_type: 15 }, &gates, &mut ranges);
        assert_eq!(dispatcher.dispatch(&mut ctx), Outcome::RanNative);
        drop(ctx);
        assert_eq!(owner.runs.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert_eq!(ranges.touched().collect::<Vec<_>>(), [135]);
        ranges.require_closed().unwrap();
    }

    #[test]
    fn failing_owner_stops_named() {
        struct Fails;
        impl NativeJob for Fails {
            fn name(&self) -> &'static str {
                "fails"
            }
            fn run(&self, _: &mut JobCtx<'_>) -> Result<()> {
                bail!("missing input")
            }
        }
        let mut registry = JobRegistry::new();
        registry.register(0x011F7C30, Arc::new(Fails)).unwrap();
        let mut dispatcher = JobDispatcher::new(registry);
        let outcome = run(&mut dispatcher, job(0x011F7C30, 6));
        assert_eq!(outcome.status(), 2);
        assert!(matches!(outcome, Outcome::OwnerFailed(ref s) if s.contains("missing input")));
    }

    #[test]
    fn drain_batches_log_sequence() {
        let mut dispatcher = JobDispatcher::new(JobRegistry::new());
        dispatcher.note_drained();
        assert_eq!(dispatcher.stats().batches, 0, "empty batch is not a batch");
        run(&mut dispatcher, job(0x011F8700, 21));
        run(&mut dispatcher, job(0x0369E590, 1));
        dispatcher.take_log();
        dispatcher.note_drained();
        let log = dispatcher.take_log();
        assert_eq!(log.len(), 1);
        assert!(log[0].contains("[21:011F8700 1:0369E590]"), "{log:?}");
    }

    #[test]
    fn env_switch_defaults_off() {
        assert!(!native_jobs_enabled(None));
        assert!(!native_jobs_enabled(Some("0")));
        assert!(!native_jobs_enabled(Some("yes")));
        assert!(native_jobs_enabled(Some("1")));
        assert!(native_jobs_enabled(Some(" 1\n")));
    }

    #[test]
    fn exception_lists_cite_table_rows() {
        for (fn_va, why) in REFUSED_JOBS.iter().chain(STOCK_JOBS.iter()) {
            let row = job_row(*fn_va).unwrap_or_else(|| panic!("{fn_va:08X} not in job table"));
            assert!(why.starts_with(&format!("type {} ", row.job_type)), "{why}");
        }
        assert_eq!(job_row(0x011F5060).unwrap().side, BoundarySide::GameCore);
    }
}
