//! Native owner of the engine's GPU synchronisation primitives (round 21, p9).
//!
//! Retail ELF VAs in comments; staged PE RVA = VA + 0x10000. Console half
//! replaced: the packets `sceAgcDcbAcquireMem`, `DcbEventWrite`, `CbReleaseMem`,
//! `DcbWaitRegMem`, `DcbStallCommandBufferParser`, `DcbWaitUntilSafeForRendering`
//! and the patch calls `sceAgcAcquireMemSetEngine`,
//! `sceAgcQueueEndOfPipeActionPatchAddress/Data`. Engine meaning kept: the
//! decoded arguments (engine, cache operation, GCR mask, label, value, compare
//! function, event type) and the original continuation (the return value is a
//! packet pointer the engine stores and later patches, so every call returns a
//! *phantom packet* from a pool this module owns).
//!
//! Vulkan mapping (one table, `lower_*`):
//!   * AcquireMem / cache-flush events / ReleaseMem with a GCR action
//!     -> `vkCmdPipelineBarrier2` memory barrier ALL_COMMANDS(write) ->
//!     ALL_COMMANDS(read|write), recorded into the active primary recording.
//!   * partial-flush events (CS/VS/PS) -> execution-only barrier.
//!   * ReleaseMem label writes (data select 1/2/3) -> a `LabelBoard` entry.
//!     The label cell is guest memory, so the write is performed by the host
//!     when the lane-0 timeline value of the submission that carries the
//!     recording completes (never earlier than the GPU work it follows).
//!   * WaitRegMem -> satisfied by recording order when this owner has recorded
//!     a write to that label that satisfies the compare function; otherwise a
//!     focused stop (a CPU- or other-queue-produced label needs a host-signalled
//!     timeline wait that this owner does not claim).
//!   * StallCommandBufferParser, WaitUntilSafeForRendering -> no Vulkan
//!     equivalent: the command processor has no parser to stall, and the output
//!     slot reuse protection is the native swapchain acquire (see
//!     docs/history/ps5-first-primary-output.md).
//!
//! Status protocol of the call-site export: 0 replays the stock call, 1 the
//! native arm handled it (RAX = phantom packet or patch status), anything else
//! stops at the focused UD2. Legacy (`[E3BF118] != 0`) always replays stock.
//!
//! Also here: `PauseGuard`, the bounded engine-watchdog bracket used by the
//! frame retire wait (RetireRetailFrameResultAndAdvance 0852235D -> 02DE7C20
//! -> 00255CC0), see `startup_frame_completion::frame_completion_wait`.

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::startup_frame_completion::{join, query_completion};
use crate::startup_acb_stream::AcbPrepared;
use crate::startup_sync_contexts::{
    GateOutcome, HostGate, LoggedOp, WorkerLogs, acb_native, evaluate_gates, monotonic_func,
};

// ELF E3BF118 (label array base, zero natively) and E0E75CC (engine pump pause
// guard, `lock inc/dec dword`), plus the PE delta.
static LABEL_BASE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderDeferredSkylineviceReaderDeferredRangesImageOperand1") + 0x10000);
const LAST_STAMP_RVA: usize = 0x0e3c_ed00;
static PAUSE_GUARD_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PumpWatchdogPauseGuard") + 0x10000);

pub const K_ACQUIRE: u32 = 1;
pub const K_EVENT: u32 = 2;
pub const K_RELEASE: u32 = 3;
pub const K_WAIT_REG_MEM: u32 = 4;
pub const K_WAIT_SAFE: u32 = 5;
pub const K_STALL: u32 = 6;
pub const K_SET_ENGINE: u32 = 7;
pub const K_EOP_ADDRESS: u32 = 8;
pub const K_EOP_DATA: u32 = 9;
// r22-p4: the async-compute (ACB) twins. Same lowering table, ACB argument layout.
pub const K_ACB_EVENT: u32 = 10;
pub const K_ACB_ACQUIRE: u32 = 11;
pub const K_ACB_WAIT_REG_MEM: u32 = 12;
// r23-p3: the rest of the ACB stream (see startup_acb_stream).
pub const K_ACB_DISPATCH_ENTRY: u32 = 13;
pub const K_ACB_DISPATCH_RAW: u32 = 14;
pub const K_ACB_WRITE_DATA: u32 = 15;
pub const K_ACB_JUMP: u32 = 16;
pub const K_ACB_SUBMIT: u32 = 17;
pub const K_ACB_COND_EXEC: u32 = 18;

// ---------------------------------------------------------------------------
// Barrier lowering

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarrierPlan {
    pub src_stage: vk::PipelineStageFlags2,
    pub src_access: vk::AccessFlags2,
    pub dst_stage: vk::PipelineStageFlags2,
    pub dst_access: vk::AccessFlags2,
    pub reason: &'static str,
}

impl BarrierPlan {
    /// Cache flush/invalidate: make all earlier writes visible to all later
    /// work. A superset of every GCR / CB / DB cache action.
    pub const MEMORY: Self = Self {
        src_stage: vk::PipelineStageFlags2::ALL_COMMANDS,
        src_access: vk::AccessFlags2::MEMORY_WRITE,
        dst_stage: vk::PipelineStageFlags2::ALL_COMMANDS,
        dst_access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::MEMORY_READ.as_raw() | vk::AccessFlags2::MEMORY_WRITE.as_raw(),
        ),
        reason: "cache acquire/flush",
    };
    /// Partial flush: execution dependency only.
    pub const EXECUTION: Self = Self {
        src_stage: vk::PipelineStageFlags2::ALL_COMMANDS,
        src_access: vk::AccessFlags2::NONE,
        dst_stage: vk::PipelineStageFlags2::ALL_COMMANDS,
        dst_access: vk::AccessFlags2::NONE,
        reason: "partial flush",
    };
    /// Queue-order wait on a label this owner already recorded.
    pub const ORDER: Self = Self {
        reason: "label wait satisfied by recording order",
        ..Self::MEMORY
    };

    /// # Safety
    /// `command` is recording on `device`, outside a rendering scope, and the
    /// device enabled synchronization2.
    pub unsafe fn record(&self, device: &ash::Device, command: vk::CommandBuffer) {
        let barrier = [vk::MemoryBarrier2::default()
            .src_stage_mask(self.src_stage)
            .src_access_mask(self.src_access)
            .dst_stage_mask(self.dst_stage)
            .dst_access_mask(self.dst_access)];
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&barrier),
            )
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventClass {
    /// 0x07 CS, 0x0F VS, 0x10 PS partial flush (AnyPS5 gives exactly these
    /// three the 0x400 event index).
    PartialFlush,
    /// Cache flush / invalidate class. 0x14, 0x16 and 0x31 are the AMD
    /// CACHE_FLUSH* events. 0x2B..=0x2E are the events the engine brackets its
    /// deferred-group fence with (000227E0 at 00022F3E/6D/89); their exact AMD
    /// names are not verified here, so they are admitted only because every
    /// member of this class lowers to the same superset barrier.
    CacheFlush,
}

/// None: refuse. 0x38/0x39 write an address (pixel pipe statistics), which has
/// no owner here.
pub fn classify_event(kind: u8) -> Option<EventClass> {
    match kind {
        0x07 | 0x0f | 0x10 => Some(EventClass::PartialFlush),
        0x14 | 0x16 | 0x2b..=0x2e | 0x31 => Some(EventClass::CacheFlush),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AcquireMem {
    pub engine: u8,
    pub cb_db_op: u32,
    pub gcr: u32,
    pub base: u64,
    pub size: u64,
    pub poll: u32,
}

/// Every acquire is a cache invalidate/flush over a range. Vulkan barriers
/// are not ranged for memory dependencies, so the plan is the global one.
pub fn lower_acquire(a: &AcquireMem) -> Result<BarrierPlan> {
    ensure!(a.engine <= 1, "acquire engine {} is neither PFP nor ME", a.engine);
    Ok(BarrierPlan::MEMORY)
}

pub fn lower_event(kind: u8) -> Result<BarrierPlan> {
    match classify_event(kind).with_context(|| format!("unowned event type {kind:#x}"))? {
        EventClass::PartialFlush => Ok(BarrierPlan::EXECUTION),
        EventClass::CacheFlush => Ok(BarrierPlan::MEMORY),
    }
}

// ---------------------------------------------------------------------------
// Compare functions (PM4 WAIT_REG_MEM numbering, checked <= 6 by AnyPS5)

/// 0 always, 1 <, 2 <=, 3 ==, 4 !=, 5 >=, 6 >. The mask applies to the value.
pub fn compare(func: u8, value: u64, reference: u64, mask: u64) -> Option<bool> {
    let v = value & mask;
    Some(match func {
        0 => true,
        1 => v < reference,
        2 => v <= reference,
        3 => v == reference,
        4 => v != reference,
        5 => v >= reference,
        6 => v > reference,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Release (label) decode

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelValue {
    U32(u32),
    U64(u64),
    /// GPU clock (100 MHz) taken when the submission retires.
    Timestamp,
}

#[derive(Clone, Copy, Debug)]
pub struct ReleaseMem {
    pub action: u8,
    pub gcr: u16,
    pub dst: u8,
    pub cache: u8,
    pub address: u64,
    pub select: u8,
    pub data: u64,
    pub gds_offset: u16,
    pub gds_size: u16,
    pub interrupt: u8,
    pub context: u32,
}

impl ReleaseMem {
    /// Mirrors the argument contract AnyPS5 enforces for `sceAgcCbReleaseMem`.
    pub fn validate(&self) -> Result<()> {
        ensure!(self.action <= 0x3f, "release action {:#x}", self.action);
        ensure!(
            self.select <= 3 || self.select == 5,
            "release data select {}",
            self.select
        );
        ensure!(self.interrupt <= 4, "release interrupt {}", self.interrupt);
        ensure!(self.context <= 0x07ff_ffff, "release interrupt context");
        Ok(())
    }

    pub fn label_value(&self) -> Result<Option<LabelValue>> {
        Ok(match self.select {
            0 => None,
            1 => {
                ensure!(self.data <= u64::from(u32::MAX), "32-bit label data");
                Some(LabelValue::U32(self.data as u32))
            }
            2 => Some(LabelValue::U64(self.data)),
            3 => Some(LabelValue::Timestamp),
            s => bail!("release data select {s} (GDS) has no native owner"),
        })
    }

    pub fn aligned_address(&self) -> u64 {
        let align = if matches!(self.select, 2 | 3) { 8 } else { 4 };
        self.address & !(align - 1)
    }
}

// ---------------------------------------------------------------------------
// Label board

#[derive(Clone, Copy, Debug)]
struct Entry {
    id: u64,
    address: u64,
    value: LabelValue,
    /// Lane-0 stamp of the carrying submission; None while recording.
    stamp: Option<u64>,
}

/// Pending host-visible label writes of recorded releases. Entries are keyed by
/// the phantom packet that produced them, so a later address/data patch
/// replaces the earlier decision instead of adding a second write.
#[derive(Default)]
pub struct LabelBoard {
    entries: Vec<Entry>,
    /// Last value recorded per label, whether or not it has retired.
    history: HashMap<u64, u64>,
}

impl LabelBoard {
    pub fn upsert(&mut self, id: u64, address: u64, value: LabelValue) {
        let recorded = match value {
            LabelValue::U32(v) => u64::from(v),
            LabelValue::U64(v) => v,
            LabelValue::Timestamp => u64::MAX,
        };
        self.history.insert(address, recorded);
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.address = address;
            entry.value = value;
        } else {
            self.entries.push(Entry { id, address, value, stamp: None });
        }
    }

    /// Bind everything recorded so far to the submission that carries it.
    pub fn bind_unbound(&mut self, stamp: u64) -> usize {
        let mut n = 0;
        for entry in self.entries.iter_mut().filter(|e| e.stamp.is_none()) {
            entry.stamp = Some(stamp);
            n += 1;
        }
        n
    }

    /// The recording was discarded: its labels are never written.
    pub fn drop_unbound(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| e.stamp.is_some());
        before - self.entries.len()
    }

    pub fn recorded(&self, address: u64) -> Option<u64> {
        self.history.get(&address).copied()
    }

    pub fn pending(&self) -> usize {
        self.entries.len()
    }

    pub fn has_bound(&self) -> bool {
        self.entries.iter().any(|e| e.stamp.is_some())
    }

    /// Write every entry whose submission completed, in recording order.
    pub fn retire(
        &mut self,
        complete: &dyn Fn(u64) -> bool,
        clock: &dyn Fn() -> u64,
        write: &mut dyn FnMut(u64, LabelValue, u64),
    ) -> usize {
        let mut done = 0;
        self.entries.retain(|entry| {
            let Some(stamp) = entry.stamp else { return true };
            if !complete(stamp) {
                return true;
            }
            let value = if entry.value == LabelValue::Timestamp { clock() } else { 0 };
            write(entry.address, entry.value, value);
            done += 1;
            false
        });
        done
    }
}

// ---------------------------------------------------------------------------
// Phantom packets

const SLOTS: usize = 4096;
const SLOT_BYTES: usize = 64;

#[derive(Clone, Copy, Debug)]
enum Packet {
    Acquire { engine: u8 },
    Event,
    Release(ReleaseState),
    Wait,
    Safe,
    Stall,
}

#[derive(Clone, Copy, Debug)]
struct ReleaseState {
    rel: ReleaseMem,
    address: Option<u64>,
    data: u64,
}

struct Slot {
    id: u64,
    packet: Packet,
    /// Off-thread command buffer whose log owns this packet's label, if any.
    log: Option<u64>,
}

/// Stable addresses the engine can hold and patch. Layout of the pool memory is
/// not a console encoding; only the pointer identity matters.
pub struct PacketPool {
    memory: Box<[u8]>,
    slots: Vec<Option<Slot>>,
    next: usize,
    ids: u64,
}

impl Default for PacketPool {
    fn default() -> Self {
        Self {
            memory: vec![0u8; SLOTS * SLOT_BYTES].into_boxed_slice(),
            slots: (0..SLOTS).map(|_| None).collect(),
            next: 0,
            ids: 0,
        }
    }
}

impl PacketPool {
    fn alloc(&mut self, packet: Packet) -> (u64, usize) {
        let index = self.next;
        self.next = (self.next + 1) % SLOTS;
        self.ids += 1;
        self.slots[index] = Some(Slot { id: self.ids, packet, log: None });
        (self.ids, self.memory.as_ptr() as usize + index * SLOT_BYTES)
    }

    fn set_log(&mut self, pointer: u64, buffer: u64) {
        if let Some(slot) = self.slot_mut(pointer) {
            slot.log = Some(buffer);
        }
    }

    fn index(&self, pointer: u64) -> Option<usize> {
        let base = self.memory.as_ptr() as u64;
        let offset = pointer.checked_sub(base)?;
        (offset < (SLOTS * SLOT_BYTES) as u64 && offset % SLOT_BYTES as u64 == 0)
            .then_some((offset / SLOT_BYTES as u64) as usize)
    }

    fn slot_mut(&mut self, pointer: u64) -> Option<&mut Slot> {
        let index = self.index(pointer)?;
        self.slots[index].as_mut()
    }

    pub fn contains(&self, pointer: u64) -> bool {
        self.index(pointer).is_some_and(|i| self.slots[i].is_some())
    }
}

// ---------------------------------------------------------------------------
// Owner state and the call-site dispatcher

pub trait SyncRecorder {
    /// Whether a native primary recording is active for this image.
    fn active(&mut self) -> Result<bool>;
    /// Record into the active recording. Ok(false): none active.
    fn barrier(&mut self, plan: &BarrierPlan) -> Result<bool>;
    /// This thread is a job worker (no renderer binding, so never owns a
    /// primary recording): its sync calls are logged and replayed into the
    /// primary recording before submit. Default: no such threads.
    fn off_thread(&mut self) -> Result<bool> {
        Ok(false)
    }
    /// r23-p3: record a claimed ACB compute dispatch into the active
    /// recording. Ok(false): none active. Default: no recorder for compute.
    fn dispatch(&mut self, _prepared: &mut dyn AcbPrepared) -> Result<bool> {
        Ok(false)
    }
    /// S1 RA: apply a worker's resource-access declaration to the active
    /// recording (`sv_prim::startup_resource_access::replay`). Ok(false): not
    /// recorded. Default: no access replayer (a logged access then refuses).
    fn access(&mut self, _op: &crate::resource_access::AccessOp) -> Result<bool> {
        Ok(false)
    }
}

#[derive(Default)]
pub struct SyncState {
    pool: PacketPool,
    board: LabelBoard,
    seen: HashSet<(u32, u32)>,
    /// r22-p4: logs of off-thread command buffers, replayed at primary submit.
    logs: WorkerLogs,
    /// r22-p4: waits on labels this owner did not record, evaluated by the
    /// host before the carrying submission.
    gates: Vec<HostGate>,
    /// r23-p3: claimed ACB dispatches waiting in worker logs, by token.
    prepared: HashMap<u64, Box<dyn AcbPrepared>>,
    next_token: u64,
    acb_stats: crate::startup_acb_stream::StreamStats,
}

static STATE: Mutex<Option<SyncState>> = Mutex::new(None);
static PUMP: AtomicBool = AtomicBool::new(false);
static PUMP_STOP: AtomicBool = AtomicBool::new(false);

fn state() -> MutexGuard<'static, Option<SyncState>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn with_state<T>(work: impl FnOnce(&mut SyncState) -> Result<T>) -> Result<T> {
    work(state().get_or_insert_with(SyncState::default))
}

/// 100 MHz GPU-clock stand-in for data select 3. Inference: the console
/// reference clock for timestamp releases; the engine only differences it.
pub fn gpu_clock() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    (START.get_or_init(Instant::now).elapsed().as_nanos() / 10) as u64
}

fn plausible(address: u64, align: u64) -> bool {
    address >= 0x1_0000 && address < (1 << 47) && address % align == 0
}

/// Host write of one retired label.
unsafe fn write_guest_label(address: u64, value: LabelValue, clock: u64) {
    unsafe {
        match value {
            LabelValue::U32(v) if plausible(address, 4) => {
                AtomicU32::from_ptr(address as *mut u32).store(v, Ordering::Release)
            }
            LabelValue::U64(v) if plausible(address, 8) => {
                AtomicU64::from_ptr(address as *mut u64).store(v, Ordering::Release)
            }
            LabelValue::Timestamp if plausible(address, 8) => {
                AtomicU64::from_ptr(address as *mut u64).store(clock, Ordering::Release)
            }
            _ => eprintln!("SkylineVice sync owner: implausible label {address:#x} skipped"),
        }
    }
}

/// Write the labels of every completed submission. Called by the pump thread
/// and by the completion readers.
pub fn pump_labels() -> usize {
    let mut guard = state();
    let Some(state) = guard.as_mut() else { return 0 };
    if !state.board.has_bound() {
        return 0;
    }
    state.board.retire(
        &|stamp| matches!(query_completion(stamp), Ok(Some(true))),
        &gpu_clock,
        &mut |address, value, clock| unsafe { write_guest_label(address, value, clock) },
    )
}

fn ensure_pump() {
    if PUMP.swap(true, Ordering::AcqRel) {
        return;
    }
    PUMP_STOP.store(false, Ordering::Release);
    let spawned = std::thread::Builder::new()
        .name("sv-label-pump".into())
        .spawn(|| {
            while !PUMP_STOP.load(Ordering::Acquire) {
                let busy = pump_labels() > 0 || with_state(|s| Ok(s.board.has_bound())).unwrap_or(false);
                std::thread::sleep(Duration::from_millis(if busy { 1 } else { 10 }));
            }
            PUMP.store(false, Ordering::Release);
        });
    if spawned.is_err() {
        PUMP.store(false, Ordering::Release);
    }
}

/// Test and shutdown hook.
pub fn stop_pump() {
    PUMP_STOP.store(true, Ordering::Release);
    while PUMP.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A primary-only prefix may not steal worker work or bypass pending host
/// waits, which are ordered at the normal frame boundary.
pub fn validate_primary_segment() -> Result<()> {
    let guard = state();
    if let Some(state) = guard.as_ref() {
        ensure!(state.gates.is_empty(), "primary prefix has unresolved host waits");
        ensure!(state.logs.pending_ops() == 0, "primary prefix has unordered worker operations");
    }
    Ok(())
}

/// The primary frame submission was accepted with lane-0 `stamp`: bind the
/// labels recorded since the previous submission to it.
pub fn on_primary_submitted(stamp: u64) -> usize {
    let bound = with_state(|s| Ok(s.board.bind_unbound(stamp))).unwrap_or(0);
    if bound > 0 {
        ensure_pump();
    }
    bound
}

/// Convenience for the submitter: the stamp just published at E3BED00[0].
///
/// # Safety
/// `image` is the mapped title image.
pub unsafe fn on_primary_submitted_from_image(image: *const u8) -> usize {
    let stamp = unsafe { image.add(LAST_STAMP_RVA).cast::<u64>().read_unaligned() };
    on_primary_submitted(stamp)
}

/// The primary recording was aborted: its labels are never written.
pub fn on_primary_aborted() -> usize {
    with_state(|s| {
        s.gates.clear();
        Ok(s.board.drop_unbound())
    })
    .unwrap_or(0)
}

unsafe fn native_labels(image: *const u8) -> bool {
    unsafe { image.add((*LABEL_BASE_RVA)).cast::<u64>().read_unaligned() == 0 }
}

fn bridge(stage: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice {stage} refused: {error:#}");
            2
        }
        Err(_) => {
            eprintln!("SkylineVice {stage} panicked");
            2
        }
    }
}

/// Set in `kind` when the hook sits on the import's PLT entry (r260) rather than
/// on a call site: the caller's return address then precedes the stack arguments.
pub const KIND_IMPORT: u32 = 0x8000_0000;

struct Frame {
    spill: *mut u64,
    /// Bytes between the saved original RSP and the first stack argument:
    /// 0 at a call site, 8 at an import entry (the return address).
    stack_bias: usize,
}

impl Frame {
    // _SAVE layout: r11 +0, r10 +8, r9 +0x10, r8 +0x18, rdi +0x20, rsi +0x28,
    // rdx +0x30, rcx +0x38, rax +0x40, original rsp +0xd0 (first stack arg at a
    // call site).
    unsafe fn word(&self, byte: usize) -> u64 {
        unsafe { self.spill.add(byte / 8).read() }
    }
    unsafe fn rdi(&self) -> u64 {
        unsafe { self.word(0x20) }
    }
    unsafe fn rsi(&self) -> u64 {
        unsafe { self.word(0x28) }
    }
    unsafe fn rdx(&self) -> u64 {
        unsafe { self.word(0x30) }
    }
    unsafe fn rcx(&self) -> u64 {
        unsafe { self.word(0x38) }
    }
    unsafe fn r8(&self) -> u64 {
        unsafe { self.word(0x18) }
    }
    unsafe fn r9(&self) -> u64 {
        unsafe { self.word(0x10) }
    }
    unsafe fn stack(&self, n: usize) -> u64 {
        unsafe { self.word(0xd0 + self.stack_bias + 8 * n) }
    }
    unsafe fn set_rax(&self, value: u64) {
        unsafe { self.spill.add(0x40 / 8).write(value) }
    }
}

/// Call-site hook for every installed AGC synchronisation call.
///
/// `kind` is the `K_*` code of the import being replaced, `site` the ELF VA of
/// the call (diagnostics only).
///
/// # Safety
/// `image` is the mapped title image and `spill` the thunk's saved register
/// frame; the stack arguments the call site pushed are still in place.
pub unsafe fn sync_site(
    image: *const u8,
    spill: *mut u64,
    kind: u32,
    site: u32,
    recorder: &mut dyn SyncRecorder,
) -> u32 {
    let import = kind & KIND_IMPORT != 0;
    let kind = kind & !KIND_IMPORT;
    if import && !spill.is_null() {
        // Every caller of the import arrives here; an unseen call site is logged once and handled like the rest.
        let ret = unsafe { spill.add(0xd0 / 8).read() };
        sv_core::startup_guard_log::observe_once("sync-import-caller", (u64::from(kind) << 32) | u64::from(site), || {
            format!("{} import entered from ELF {site:#010x} (return {ret:#x})", kind_name(kind))
        });
    }
    if kind == K_ACB_DISPATCH_ENTRY {
        // The resolver runs before any owner lock is taken.
        return bridge("acb dispatch", || unsafe { acb::dispatch_entry(image, spill, site, recorder) });
    }
    bridge("sync owner", || {
        ensure!(!image.is_null() && !spill.is_null(), "missing sync call frame");
        if !unsafe { native_labels(image) } {
            return Ok(0);
        }
        let f = Frame { spill, stack_bias: if import { 8 } else { 0 } };
        with_state(|state| {
            if state.seen.insert((kind, site)) {
                eprintln!("SkylineVice sync owner: first native {} at ELF {site:#010x}", kind_name(kind));
            }
            native_call(state, &f, kind, site, recorder)
        })
    })
}

pub fn kind_name(kind: u32) -> &'static str {
    match kind {
        K_ACQUIRE => "AcquireMem",
        K_EVENT => "EventWrite",
        K_RELEASE => "ReleaseMem",
        K_WAIT_REG_MEM => "WaitRegMem",
        K_WAIT_SAFE => "WaitUntilSafeForRendering",
        K_STALL => "StallCommandBufferParser",
        K_SET_ENGINE => "AcquireMemSetEngine",
        K_EOP_ADDRESS => "EndOfPipeActionPatchAddress",
        K_EOP_DATA => "EndOfPipeActionPatchData",
        K_ACB_EVENT => "AcbEventWrite",
        K_ACB_ACQUIRE => "AcbAcquireMem",
        K_ACB_WAIT_REG_MEM => "AcbWaitRegMem",
        K_ACB_DISPATCH_ENTRY => "AcbDispatchEncoder",
        K_ACB_DISPATCH_RAW => "AcbDispatchIndirect",
        K_ACB_WRITE_DATA => "AcbWriteData",
        K_ACB_JUMP => "AcbJump",
        K_ACB_SUBMIT => "SubmitAcb",
        K_ACB_COND_EXEC => "AcbCondExec",
        _ => "unknown",
    }
}

/// Where a sync call's Vulkan half goes.
enum Route {
    /// This thread owns the active primary recording: record now.
    Primary,
    /// Job-worker context (`buffer` = its command buffer): log, replay at submit.
    Worker(u64),
}

fn route(recorder: &mut dyn SyncRecorder, what: &str, site: u32, buffer: u64) -> Result<Route> {
    if recorder.active()? {
        return Ok(Route::Primary);
    }
    if recorder.off_thread()? {
        ensure!(buffer != 0, "{what} at ELF {site:#010x}: off-thread call without a command buffer");
        return Ok(Route::Worker(buffer));
    }
    bail!("{what} at ELF {site:#010x} has no active native recording; console packets cannot be emitted")
}

fn lower_barrier(
    state: &mut SyncState,
    recorder: &mut dyn SyncRecorder,
    route: &Route,
    plan: BarrierPlan,
    what: &str,
) -> Result<()> {
    match route {
        Route::Primary => ensure!(recorder.barrier(&plan)?, "{what} barrier not recorded"),
        Route::Worker(buffer) => state.logs.push(*buffer, LoggedOp::Barrier(plan))?,
    }
    Ok(())
}

#[path = "startup_sync_acb.rs"]
mod acb;
/// Counters of the ACB stream owner (diagnostics, tests).
pub use acb::stats as acb_stream_stats;

pub const MAX_GATES: usize = 1024;

/// One lowering of WaitRegMem (DCB and ACB). The GPU never really waits: on
/// the single native queue every earlier write is ordered by the barrier, so
/// the wait is *admitted* only when its label has a producer:
///   * recorded by this owner (primary or worker log): the recorded value must
///     satisfy the compare, else the queue would deadlock -> refused;
///   * not recorded (CPU- or other-queue-written, e.g. the 0x1160/0x1161
///     compute fences): only for monotonic compares, as a `HostGate` the host
///     evaluates before the carrying submission (`wait_host_gates`).
#[allow(clippy::too_many_arguments)]
fn lower_wait(
    state: &mut SyncState,
    recorder: &mut dyn SyncRecorder,
    route: &Route,
    site: u32,
    size: u8,
    func: u8,
    address: u64,
    reference: u64,
    mask: u64,
) -> Result<()> {
    ensure!(size <= 1, "wait size {size}");
    ensure!(func <= 6, "wait compare function {func}");
    if func != 0 {
        let align = if size == 1 { 7 } else { 3 };
        let aligned = address & !align;
        let recorded = state.board.recorded(aligned).or_else(|| state.logs.recorded(aligned));
        match recorded {
            Some(recorded) => ensure!(
                compare(func, recorded, reference, mask) == Some(true),
                "wait at ELF {site:#010x} on {address:#x}: recorded value {recorded:#x} does not satisfy \
                 func {func} ref {reference:#x} mask {mask:#x}; recording order would deadlock the queue"
            ),
            None => {
                ensure!(
                    monotonic_func(func),
                    "wait at ELF {site:#010x} on label {address:#x} (func {func}, ref {reference:#x}) \
                     has no native producer and a non-monotonic compare cannot be host-gated"
                );
                ensure!(plausible(aligned, align + 1), "wait at ELF {site:#010x}: implausible label {address:#x}");
                let gate = HostGate { site, address: aligned, wide: size == 1, func, reference, mask };
                if state.seen.insert((0x4000_0000 | u32::from(func), site)) {
                    eprintln!(
                        "SkylineVice sync owner: wait at ELF {site:#010x} on label {aligned:#x} has no native \
                         producer (not a ReleaseMem/AcbWriteData this owner recorded): host-gated"
                    );
                }
                if !state.gates.contains(&gate) {
                    ensure!(state.gates.len() < MAX_GATES, "more than {MAX_GATES} pending host gates");
                    state.gates.push(gate);
                }
            }
        }
    }
    lower_barrier(state, recorder, route, BarrierPlan::ORDER, "wait")
}

fn native_call(
    state: &mut SyncState,
    f: &Frame,
    kind: u32,
    site: u32,
    recorder: &mut dyn SyncRecorder,
) -> Result<u32> {
    let phantom = |state: &mut SyncState, packet| state.pool.alloc(packet).1 as u64;
    match kind {
        K_ACQUIRE | K_ACB_ACQUIRE => {
            // DCB (buf, engine, cbDbOp, gcrControl, base, sizeBytes | stack: pollCycles)
            // ACB (buf, gcrControl, base, sizeBytes, pollCycles): engine and cbDbOp are 0.
            if kind == K_ACB_ACQUIRE && !acb_native() {
                return Ok(0);
            }
            let a = if kind == K_ACQUIRE {
                AcquireMem {
                    engine: unsafe { f.rsi() } as u8,
                    cb_db_op: unsafe { f.rdx() } as u32,
                    gcr: unsafe { f.rcx() } as u32,
                    base: unsafe { f.r8() },
                    size: unsafe { f.r9() },
                    poll: unsafe { f.stack(0) } as u32,
                }
            } else {
                AcquireMem {
                    engine: 0,
                    cb_db_op: 0,
                    gcr: unsafe { f.rsi() } as u32,
                    base: unsafe { f.rdx() },
                    size: unsafe { f.rcx() },
                    poll: unsafe { f.r8() } as u32,
                }
            };
            let plan = lower_acquire(&a)?;
            let route = route(recorder, "AcquireMem", site, unsafe { f.rdi() })?;
            lower_barrier(state, recorder, &route, plan, "acquire")?;
            let pointer = phantom(state, Packet::Acquire { engine: a.engine });
            if let Route::Worker(buffer) = route {
                state.pool.set_log(pointer, buffer);
            }
            unsafe { f.set_rax(pointer) };
        }
        K_EVENT | K_ACB_EVENT => {
            // (buf, eventType, address)
            if kind == K_ACB_EVENT && !acb_native() {
                return Ok(0);
            }
            let event = unsafe { f.rsi() } as u8;
            ensure!(event <= 0x3f, "event type {event:#x} exceeds 6 bits");
            if kind == K_ACB_EVENT {
                ensure!(unsafe { f.rdx() } == 0, "ACB event address at ELF {site:#010x} has no native owner");
            }
            let plan = lower_event(event)?;
            let route = route(recorder, "EventWrite", site, unsafe { f.rdi() })?;
            lower_barrier(state, recorder, &route, plan, "event")?;
            let pointer = phantom(state, Packet::Event);
            if let Route::Worker(buffer) = route {
                state.pool.set_log(pointer, buffer);
            }
            unsafe { f.set_rax(pointer) };
        }
        K_RELEASE => {
            // (buf, action, gcr, dst, cache, address | stack: select, data,
            //  gdsOffset, gdsSize, interrupt, interruptContext)
            let rel = ReleaseMem {
                action: unsafe { f.rsi() } as u8,
                gcr: unsafe { f.rdx() } as u16,
                dst: unsafe { f.rcx() } as u8,
                cache: unsafe { f.r8() } as u8,
                address: unsafe { f.r9() },
                select: unsafe { f.stack(0) } as u8,
                data: unsafe { f.stack(1) },
                gds_offset: unsafe { f.stack(2) } as u16,
                gds_size: unsafe { f.stack(3) } as u16,
                interrupt: unsafe { f.stack(4) } as u8,
                context: unsafe { f.stack(5) } as u32,
            };
            rel.validate()?;
            ensure!(
                rel.interrupt == 0,
                "release interrupt {} at ELF {site:#010x} has no native owner",
                rel.interrupt
            );
            rel.label_value()?; // refuses GDS
            let route = route(recorder, "ReleaseMem", site, unsafe { f.rdi() })?;
            if rel.gcr != 0 {
                lower_barrier(state, recorder, &route, BarrierPlan::MEMORY, "release")?;
            }
            let release = ReleaseState {
                rel,
                address: (rel.address != 0).then(|| rel.aligned_address()),
                data: rel.data,
            };
            let (id, pointer) = state.pool.alloc(Packet::Release(release));
            if let (Some(address), Some(value)) = (release.address, rel.label_value()?) {
                match &route {
                    Route::Primary => state.board.upsert(id, address, value),
                    Route::Worker(buffer) => {
                        state.logs.push(*buffer, LoggedOp::Label { packet: id, address, value })?
                    }
                }
            }
            if let Route::Worker(buffer) = route {
                state.pool.set_log(pointer as u64, buffer);
            }
            unsafe { f.set_rax(pointer as u64) };
        }
        K_WAIT_REG_MEM => {
            // (buf, size, func, op, cache, address | stack: ref, mask, poll)
            let size = unsafe { f.rsi() } as u8;
            let func = unsafe { f.rdx() } as u8;
            let address = unsafe { f.r9() };
            let reference = unsafe { f.stack(0) };
            let mask = unsafe { f.stack(1) };
            ensure!(size <= 1, "wait size {size}");
            ensure!(func <= 6, "wait compare function {func}");
            let route = route(recorder, "WaitRegMem", site, unsafe { f.rdi() })?;
            lower_wait(state, recorder, &route, site, size, func, address, reference, mask)?;
            unsafe { f.set_rax(phantom(state, Packet::Wait)) };
        }
        K_ACB_WAIT_REG_MEM => {
            // (buf, size, func, cache, address, ref | stack: mask, poll)
            if !acb_native() {
                return Ok(0);
            }
            let size = unsafe { f.rsi() } as u8;
            let func = unsafe { f.rdx() } as u8;
            let address = unsafe { f.r8() };
            let reference = unsafe { f.r9() };
            let mask = unsafe { f.stack(0) };
            ensure!(size <= 1, "wait size {size}");
            ensure!(func <= 6, "wait compare function {func}");
            let route = route(recorder, "AcbWaitRegMem", site, unsafe { f.rdi() })?;
            lower_wait(state, recorder, &route, site, size, func, address, reference, mask)?;
            unsafe { f.set_rax(phantom(state, Packet::Wait)) };
        }
        K_WAIT_SAFE => {
            // Slot reuse protection = native swapchain acquire; nothing to record.
            unsafe { f.set_rax(phantom(state, Packet::Safe)) };
        }
        K_STALL => {
            unsafe { f.set_rax(phantom(state, Packet::Stall)) };
        }
        K_SET_ENGINE => {
            // (packet, engine) on a phantom acquire; any other pointer is stock.
            let pointer = unsafe { f.rdi() };
            let engine = unsafe { f.rsi() } as u8;
            let Some(slot) = state.pool.slot_mut(pointer) else { return Ok(0) };
            let Packet::Acquire { engine: stored } = &mut slot.packet else {
                bail!("AcquireMemSetEngine on a non-acquire phantom packet {pointer:#x}");
            };
            ensure!(engine <= 1, "acquire engine {engine}");
            *stored = engine;
            unsafe { f.set_rax(0) };
        }
        K_EOP_ADDRESS | K_EOP_DATA => {
            let pointer = unsafe { f.rdi() };
            let argument = unsafe { f.rsi() };
            let Some(slot) = state.pool.slot_mut(pointer) else { return Ok(0) };
            let id = slot.id;
            let owner = slot.log;
            let Packet::Release(state_of) = &mut slot.packet else {
                bail!("end-of-pipe patch on a non-release phantom packet {pointer:#x}");
            };
            if kind == K_EOP_ADDRESS {
                // A null address is the native ledger-owned label (E3BF118 is
                // zero natively): the lane timeline is the label.
                state_of.address = (argument != 0).then_some(argument & !(if matches!(state_of.rel.select, 2 | 3) { 7 } else { 3 }));
            } else {
                ensure!(state_of.rel.select != 5, "GDS release cannot be patched with data");
                state_of.data = argument;
            }
            let snapshot = *state_of;
            let mut rel = snapshot.rel;
            rel.data = snapshot.data;
            if let (Some(address), Some(value)) = (snapshot.address, rel.label_value()?) {
                match owner {
                    None => state.board.upsert(id, address, value),
                    Some(buffer) => {
                        if !state.logs.patch_label(buffer, id, address, value)? {
                            state.logs.push(buffer, LoggedOp::Label { packet: id, address, value })?;
                        }
                    }
                }
            }
            unsafe { f.set_rax(0) };
        }
        K_ACB_DISPATCH_RAW | K_ACB_WRITE_DATA | K_ACB_JUMP | K_ACB_SUBMIT | K_ACB_COND_EXEC => {
            return acb::stream_call(state, f, kind, site, recorder);
        }
        other => bail!("unknown sync kind {other}"),
    }
    Ok(1)
}

// ---------------------------------------------------------------------------
// r22-p4: replay of off-thread logs and host gates, both driven by the frame
// submitter on the thread that owns the primary recording.

/// Replay every off-thread context log into the active primary recording, in
/// context creation order. Replay is idempotent (barriers are global supersets,
/// label entries are keyed by packet id), so a refused recording restores the
/// logs untouched. Call right before the primary is submitted.
pub fn flush_worker_logs(recorder: &mut dyn SyncRecorder) -> Result<usize> {
    with_state(|state| {
        if state.logs.pending_ops() == 0 {
            return Ok(0);
        }
        ensure!(recorder.active()?, "worker sync logs cannot be replayed without an active primary recording");
        let taken = state.logs.take_all();
        let replay = (|| -> Result<usize> {
            let mut done = 0;
            let mut dispatched: Vec<u64> = Vec::new();
            for (_, log) in &taken {
                for op in &log.ops {
                    match *op {
                        LoggedOp::Barrier(plan) => {
                            ensure!(recorder.barrier(&plan)?, "replayed worker barrier not recorded")
                        }
                        LoggedOp::Label { packet, address, value } => state.board.upsert(packet, address, value),
                        LoggedOp::Access(access) => {
                            ensure!(recorder.access(&access)?, "replayed resource-access declaration not recorded")
                        }
                        LoggedOp::Dispatch(token) => {
                            let prepared = state
                                .prepared
                                .get_mut(&token)
                                .context("logged ACB dispatch lost its prepared pass")?;
                            ensure!(recorder.dispatch(&mut **prepared)?, "replayed ACB dispatch not recorded");
                            dispatched.push(token);
                        }
                    }
                    done += 1;
                }
            }
            for token in dispatched {
                state.prepared.remove(&token);
            }
            Ok(done)
        })();
        if replay.is_err() {
            state.logs.restore(taken);
        }
        replay
    })
}

/// S1 RA 2.2.4: append a worker's resource-access declaration to the log of
/// its command context `buffer`; [`flush_worker_logs`] replays it in log order.
pub fn log_worker_access(buffer: u64, op: crate::resource_access::AccessOp) -> Result<()> {
    with_state(|state| state.logs.push(buffer, LoggedOp::Access(op)))
}

/// Number of operations waiting in off-thread logs (diagnostics, tests).
pub fn pending_worker_ops() -> usize {
    with_state(|s| Ok(s.logs.pending_ops())).unwrap_or(0)
}

pub const GATE_TIMEOUT: Duration = Duration::from_secs(10);

/// Evaluate the host gates of the recording about to be submitted: poll the
/// guest label cells until each compare holds. Holds no owner lock while
/// polling; engages the engine pause guard (bounded) so the engine's own
/// pump watchdog does not fire while the producing thread finishes.
///
/// Timeout: `Err` (the submitter aborts the frame like any refused submit)
/// unless `SKYLINEVICE_SYNC_GATE_PROCEED=1`, which logs and proceeds.
///
/// # Safety
/// `image` is the mapped title image. Gate addresses were validated plausible
/// at record time and point into live guest memory.
pub unsafe fn wait_host_gates(image: *const u8) -> Result<usize> {
    let gates = with_state(|s| Ok(std::mem::take(&mut s.gates)))?;
    if gates.is_empty() {
        return Ok(0);
    }
    let mut guard = unsafe { PauseGuard::new(image, PAUSE_LIMIT) };
    guard.tick();
    let started = Instant::now();
    let outcome = evaluate_gates(
        &gates,
        GATE_TIMEOUT,
        &|gate| unsafe { gate.read() },
        &mut |step| {
            guard.tick();
            std::thread::sleep(step);
        },
        &|| started.elapsed(),
    );
    match outcome {
        GateOutcome::Satisfied => Ok(gates.len()),
        GateOutcome::TimedOut { site, address, last } => {
            let message = format!(
                "host gate at ELF {site:#010x} on label {address:#x} still {last:#x} after {:?}",
                GATE_TIMEOUT
            );
            if std::env::var_os("SKYLINEVICE_SYNC_GATE_PROCEED").is_some_and(|v| v == "1") {
                eprintln!("SkylineVice sync owner: {message}; proceeding (SKYLINEVICE_SYNC_GATE_PROCEED=1)");
                Ok(gates.len())
            } else {
                bail!("{message}; label has no producer that completes before this submission")
            }
        }
    }
}

/// Host gates currently pending (diagnostics, tests).
pub fn pending_host_gates() -> usize {
    with_state(|s| Ok(s.gates.len())).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Bounded engine-watchdog bracket for the frame retire wait

/// Pause the engine's pump watchdog (`lock inc/dec dword [E0E75CC]`, the same
/// bracket the engine uses around its own long operations) while the native
/// owner blocks on a GPU timeline that is making progress. Bounded: after
/// `limit` the pause is released so a genuinely hung GPU still ends in the
/// engine's own 30 s kill rather than a silent hang.
pub struct PauseGuard {
    cell: *const AtomicI32,
    engaged: bool,
    since: Instant,
    limit: Duration,
}

unsafe impl Send for PauseGuard {}

impl PauseGuard {
    /// # Safety
    /// `image` is the mapped title image (or a buffer at least
    /// `PAUSE_GUARD_RVA + 4` bytes long).
    pub unsafe fn new(image: *const u8, limit: Duration) -> Self {
        Self {
            cell: unsafe { image.add((*PAUSE_GUARD_RVA)).cast::<AtomicI32>() },
            engaged: false,
            since: Instant::now(),
            limit,
        }
    }

    /// Engage on first call; release once the limit has elapsed. Returns
    /// whether the engine watchdog is currently paused.
    pub fn tick(&mut self) -> bool {
        if !self.engaged && self.since.elapsed() < self.limit {
            unsafe { (*self.cell).fetch_add(1, Ordering::AcqRel) };
            self.engaged = true;
            self.since = Instant::now();
        } else if self.engaged && self.since.elapsed() >= self.limit {
            self.release();
        }
        self.engaged
    }

    fn release(&mut self) {
        if self.engaged {
            unsafe { (*self.cell).fetch_sub(1, Ordering::AcqRel) };
            self.engaged = false;
        }
    }
}

impl Drop for PauseGuard {
    fn drop(&mut self) {
        self.release();
    }
}

pub const WAIT_SLICE: Duration = Duration::from_millis(200);
pub const PAUSE_LIMIT: Duration = Duration::from_secs(20);

/// Stamp helper for diagnostics.
pub fn describe_stamp(stamp: u64) -> String {
    let (lane, counter) = crate::startup_frame_completion::split(stamp);
    format!("lane {lane} counter {counter:#x} (stamp {:#x})", join(lane, counter))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Mock {
        active: bool,
        barriers: Vec<BarrierPlan>,
        worker: bool,
    }
    impl SyncRecorder for Mock {
        fn off_thread(&mut self) -> Result<bool> {
            Ok(self.worker)
        }
        fn active(&mut self) -> Result<bool> {
            Ok(self.active)
        }
        fn barrier(&mut self, plan: &BarrierPlan) -> Result<bool> {
            if self.active {
                self.barriers.push(*plan);
            }
            Ok(self.active)
        }
    }

    /// Serialise tests that touch the process-wide owner state.
    fn serial() -> MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 0x300 qwords of saved frame: stack args at +0xd0.
    struct Call {
        words: Vec<u64>,
    }
    impl Call {
        fn new() -> Self {
            Self { words: vec![0; 0x40] }
        }
        fn regs(mut self, rdi: u64, rsi: u64, rdx: u64, rcx: u64, r8: u64, r9: u64) -> Self {
            self.words[0x20 / 8] = rdi;
            self.words[0x28 / 8] = rsi;
            self.words[0x30 / 8] = rdx;
            self.words[0x38 / 8] = rcx;
            self.words[0x18 / 8] = r8;
            self.words[0x10 / 8] = r9;
            self
        }
        fn stack(mut self, args: &[u64]) -> Self {
            for (i, a) in args.iter().enumerate() {
                self.words[0xd0 / 8 + i] = *a;
            }
            self
        }
        fn run(&mut self, image: &[u8], kind: u32, site: u32, rec: &mut Mock) -> u32 {
            unsafe { sync_site(image.as_ptr(), self.words.as_mut_ptr(), kind, site, rec) }
        }
        fn rax(&self) -> u64 {
            self.words[0x40 / 8]
        }
        fn run_with(&mut self, image: &[u8], kind: u32, site: u32, rec: &mut dyn SyncRecorder) -> u32 {
            unsafe { sync_site(image.as_ptr(), self.words.as_mut_ptr(), kind, site, rec) }
        }
    }

    #[test]
    fn import_entry_reads_stack_arguments_after_the_return_address() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        let mut rec = Mock { active: true, barriers: vec![], worker: false };
        let label = 0x7000_0030u64;
        // A call-site hook sees [select, data, ...] at the saved RSP; a PLT hook sees
        // [return address, select, data, ...].
        let mut c = Call::new().regs(0x1000, 0x14, 0, 1, 0, label);
        c.words[0xd0 / 8] = 0x9_0000_1234; // return address
        for (i, v) in [1u64, 0x55, 0, 1, 0, 0].iter().enumerate() {
            c.words[0xd0 / 8 + 1 + i] = *v;
        }
        assert_eq!(c.run(&image, K_RELEASE | KIND_IMPORT, 0x3fffff0, &mut rec), 1);
        assert_ne!(c.rax(), 0);
        with_state(|s| {
            assert_eq!(s.board.pending(), 1);
            Ok(())
        })
        .unwrap();
        // The same words read as a call site would take the return address for `select`
        // and shift data: the flag is what selects the +8 bias.
        let f = Frame { spill: c.words.as_mut_ptr(), stack_bias: 8 };
        assert_eq!(unsafe { f.stack(0) }, 1);
        assert_eq!(unsafe { f.stack(1) }, 0x55);
        let f = Frame { spill: c.words.as_mut_ptr(), stack_bias: 0 };
        assert_eq!(unsafe { f.stack(0) }, 0x9_0000_1234);
        *state() = None;
    }

    fn native_image() -> Vec<u8> {
        vec![0u8; (*LABEL_BASE_RVA) + 8]
    }

    #[test]
    fn compare_functions_follow_pm4_numbering() {
        assert_eq!(compare(0, 0, 9, !0), Some(true));
        assert_eq!(compare(1, 1, 2, !0), Some(true));
        assert_eq!(compare(2, 2, 2, !0), Some(true));
        assert_eq!(compare(3, 0x1_0000_0005, 5, 0xffff_ffff), Some(true));
        assert_eq!(compare(4, 5, 5, !0), Some(false));
        assert_eq!(compare(5, 0x1160, 0x1160, !0), Some(true));
        assert_eq!(compare(6, 3, 3, !0), Some(false));
        assert_eq!(compare(7, 0, 0, !0), None);
    }

    #[test]
    fn events_and_acquires_lower_to_one_table() {
        assert_eq!(lower_event(0x07).unwrap(), BarrierPlan::EXECUTION);
        assert_eq!(lower_event(0x2e).unwrap(), BarrierPlan::MEMORY);
        assert_eq!(lower_event(0x14).unwrap(), BarrierPlan::MEMORY);
        assert!(lower_event(0x38).is_err(), "address-writing events are refused");
        assert!(lower_event(0x39).is_err());
        let a = AcquireMem { engine: 1, cb_db_op: 0, gcr: 0x9000, base: 0, size: 0, poll: 0x190 };
        assert_eq!(lower_acquire(&a).unwrap(), BarrierPlan::MEMORY);
        assert!(lower_acquire(&AcquireMem { engine: 2, ..a }).is_err());
    }

    #[test]
    fn release_contract_matches_agc_and_refuses_gds() {
        let rel = ReleaseMem {
            action: 0x28, gcr: 0, dst: 1, cache: 2, address: 0x1003, select: 3, data: 0,
            gds_offset: 0, gds_size: 1, interrupt: 0, context: 0,
        };
        rel.validate().unwrap();
        assert_eq!(rel.aligned_address(), 0x1000);
        assert_eq!(rel.label_value().unwrap(), Some(LabelValue::Timestamp));
        assert!(ReleaseMem { select: 5, ..rel }.label_value().is_err());
        assert!(ReleaseMem { select: 4, ..rel }.validate().is_err());
        assert!(ReleaseMem { interrupt: 5, ..rel }.validate().is_err());
        assert_eq!(ReleaseMem { select: 1, data: 7, address: 0x1002, ..rel }.aligned_address(), 0x1000);
        assert!(ReleaseMem { select: 1, data: 1 << 32, ..rel }.label_value().is_err());
    }

    #[test]
    fn label_board_binds_retires_in_order_and_drops_aborted() {
        let mut board = LabelBoard::default();
        board.upsert(1, 0x1000, LabelValue::U32(5));
        board.upsert(2, 0x2000, LabelValue::Timestamp);
        board.upsert(1, 0x1000, LabelValue::U32(6)); // patch replaces
        assert_eq!(board.pending(), 2);
        assert_eq!(board.recorded(0x1000), Some(6));
        assert_eq!(board.bind_unbound(join(0, 9)), 2);
        board.upsert(3, 0x3000, LabelValue::U64(1));
        assert_eq!(board.drop_unbound(), 1, "aborted recording writes nothing");
        let mut writes = Vec::new();
        assert_eq!(board.retire(&|_| false, &|| 77, &mut |a, v, c| writes.push((a, v, c))), 0);
        assert_eq!(board.retire(&|s| s == join(0, 9), &|| 77, &mut |a, v, c| writes.push((a, v, c))), 2);
        assert_eq!(writes[0], (0x1000, LabelValue::U32(6), 0));
        assert_eq!(writes[1], (0x2000, LabelValue::Timestamp, 77));
        assert_eq!(board.pending(), 0);
        assert_eq!(board.recorded(0x1000), Some(6), "history outlives retirement");
    }

    #[test]
    fn engine_group_fence_sequence_records_and_waits() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        let mut rec = Mock { active: true, barriers: vec![], worker: false };
        let label = 0x7000_0010u64;
        // 22F50: EventWrite(buf, 0x2e, 0) then ReleaseMem(...) then WaitRegMem(...)
        let mut c = Call::new().regs(0x1000, 0x2e, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EVENT, 0x22f50, &mut rec), 1);
        assert_ne!(c.rax(), 0);
        let mut c = Call::new()
            .regs(0x1000, 0x14, 0, 1, 0, label)
            .stack(&[1, 0x42, 0, 1, 0, 0]);
        assert_eq!(c.run(&image, K_RELEASE, 0x22fd5, &mut rec), 1);
        let release_packet = c.rax();
        assert_ne!(release_packet, 0);
        // gcr == 0: no extra barrier for the release itself.
        assert_eq!(rec.barriers.len(), 1);
        let mut c = Call::new()
            .regs(0x1000, 0, 3, 0, 0, label)
            .stack(&[0x42, 0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_WAIT_REG_MEM, 0x22ffd, &mut rec), 1);
        assert_eq!(rec.barriers.last().copied(), Some(BarrierPlan::ORDER));
        // A wait whose label nobody recorded is refused, never assumed satisfied.
        let mut c = Call::new()
            .regs(0x1000, 0, 3, 0, 0, 0x7000_0020)
            .stack(&[1, 0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_WAIT_REG_MEM, 0x23343, &mut rec), 2);
        // A recorded value that does not satisfy the compare is refused too.
        let mut c = Call::new()
            .regs(0x1000, 0, 3, 0, 0, label)
            .stack(&[0x43, 0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_WAIT_REG_MEM, 0x23343, &mut rec), 2);
        with_state(|s| {
            assert_eq!(s.board.pending(), 1);
            assert_eq!(s.board.recorded(label), Some(0x42));
            Ok(())
        })
        .unwrap();
        *state() = None;
    }

    #[test]
    fn acquire_phantom_is_patched_by_set_engine_and_eop_patches_become_labels() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        let mut rec = Mock { active: true, barriers: vec![], worker: false };
        let mut c = Call::new().regs(0x1000, 1, 0, 0x20380, 0, 0).stack(&[0x190]);
        assert_eq!(c.run(&image, K_ACQUIRE, 0x2358a, &mut rec), 1);
        let packet = c.rax();
        assert_eq!(rec.barriers, vec![BarrierPlan::MEMORY]);
        // 23739: AcquireMemSetEngine(packet, 0) patches the pooled packet only.
        let mut c = Call::new().regs(packet, 0, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_SET_ENGINE, 0x23739, &mut rec), 1);
        assert_eq!(c.rax(), 0);
        // An engine-owned (stock) packet pointer replays stock.
        let mut c = Call::new().regs(0x6000_0000, 0, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_SET_ENGINE, 0x23739, &mut rec), 0);
        // CbReleaseMem recorded with a null label then patched, B4759/B4764.
        let mut c = Call::new().regs(0x1000, 0x28, 0, 1, 0, 0).stack(&[2, 0, 0, 1, 0, 0]);
        assert_eq!(c.run(&image, K_RELEASE, 0x254f79, &mut rec), 1);
        let eop = c.rax();
        let mut c = Call::new().regs(eop, 0x7000_0000, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EOP_ADDRESS, 0xb4759, &mut rec), 1);
        let mut c = Call::new().regs(eop, 0x1234, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EOP_DATA, 0xb4764, &mut rec), 1);
        with_state(|s| {
            assert_eq!(s.board.recorded(0x7000_0000), Some(0x1234));
            assert_eq!(s.board.pending(), 1);
            Ok(())
        })
        .unwrap();
        // A stock span's EOP patch (cmd outside the pool) replays stock.
        let mut c = Call::new().regs(0x5000_0000, 0x7000_0000, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EOP_ADDRESS, 0xb4759, &mut rec), 0);
        *state() = None;
    }


    #[test]
    fn worker_context_logs_then_replays_into_the_primary() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        let mut worker = Mock { active: false, barriers: vec![], worker: true };
        let buffer = 0x1_0fa0_0000u64;
        let label = 0x7000_0100u64;
        // 000227E0 on a worker DCB: fence event, release, wait on that label.
        let mut c = Call::new().regs(buffer, 0x2e, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EVENT, 0x22f50, &mut worker), 1);
        let mut c = Call::new().regs(buffer, 0x14, 0, 1, 0, label).stack(&[1, 0x42, 0, 1, 0, 0]);
        assert_eq!(c.run(&image, K_RELEASE, 0x22fd5, &mut worker), 1);
        let mut c = Call::new().regs(buffer, 0, 3, 0, 0, label).stack(&[0x42, 0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_WAIT_REG_MEM, 0x22ffd, &mut worker), 1);
        assert!(worker.barriers.is_empty(), "nothing recorded on the worker thread");
        assert_eq!(pending_worker_ops(), 3);
        with_state(|s| {
            assert_eq!(s.board.pending(), 0, "label is not entered before its work is replayed");
            Ok(())
        })
        .unwrap();
        // Frame thread: replay into the primary recording.
        let mut primary = Mock { active: true, barriers: vec![], worker: false };
        assert_eq!(flush_worker_logs(&mut primary).unwrap(), 3);
        assert_eq!(primary.barriers, vec![BarrierPlan::MEMORY, BarrierPlan::ORDER]);
        assert_eq!(pending_worker_ops(), 0);
        with_state(|s| {
            assert_eq!(s.board.pending(), 1);
            assert_eq!(s.board.recorded(label), Some(0x42));
            Ok(())
        })
        .unwrap();
        // A non-worker thread without a recording still stops.
        let mut idle = Mock { active: false, barriers: vec![], worker: false };
        let mut c = Call::new().regs(buffer, 0x2e, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EVENT, 0x22f50, &mut idle), 2);
        // A flush without a recording refuses and keeps the logs.
        let mut c = Call::new().regs(buffer, 0x2e, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EVENT, 0x22f50, &mut worker), 1);
        assert!(flush_worker_logs(&mut idle).is_err());
        assert_eq!(pending_worker_ops(), 1);
        *state() = None;
    }

    #[test]
    fn worker_eop_patch_rewrites_the_logged_label() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        let mut worker = Mock { active: false, barriers: vec![], worker: true };
        let buffer = 0x1_0fb0_0000u64;
        let mut c = Call::new().regs(buffer, 0x28, 0, 1, 0, 0).stack(&[2, 0, 0, 1, 0, 0]);
        assert_eq!(c.run(&image, K_RELEASE, 0x254f79, &mut worker), 1);
        let eop = c.rax();
        assert_eq!(pending_worker_ops(), 0, "null address: no label yet");
        let mut c = Call::new().regs(eop, 0x7000_0200, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EOP_ADDRESS, 0xb4759, &mut worker), 1);
        let mut c = Call::new().regs(eop, 0x55, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EOP_DATA, 0xb4764, &mut worker), 1);
        assert_eq!(pending_worker_ops(), 1, "patched in place, not duplicated");
        let mut primary = Mock { active: true, barriers: vec![], worker: false };
        flush_worker_logs(&mut primary).unwrap();
        with_state(|s| {
            assert_eq!(s.board.recorded(0x7000_0200), Some(0x55));
            Ok(())
        })
        .unwrap();
        *state() = None;
    }

    #[test]
    fn acb_sites_replay_stock_until_the_async_compute_lowering_enables_them() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        let mut worker = Mock { active: false, barriers: vec![], worker: true };
        crate::startup_sync_contexts::set_acb_native(false);
        // 00253BA5: AcbEventWrite(buf, 7, 0); 00253BC0: AcbAcquireMem(buf, 0x20380, 0, 0, 0x190).
        let mut c = Call::new().regs(0x1_0fc0_0000, 7, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_ACB_EVENT, 0x253ba5, &mut worker), 0);
        let mut c = Call::new().regs(0x1_0fc0_0000, 0x20380, 0, 0, 0x190, 0);
        assert_eq!(c.run(&image, K_ACB_ACQUIRE, 0x253bc0, &mut worker), 0);
        assert_eq!(pending_worker_ops(), 0);
        crate::startup_sync_contexts::set_acb_native(true);
        let mut c = Call::new().regs(0x1_0fc0_0000, 7, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_ACB_EVENT, 0x253ba5, &mut worker), 1);
        let mut c = Call::new().regs(0x1_0fc0_0000, 0x20380, 0, 0, 0x190, 0);
        assert_eq!(c.run(&image, K_ACB_ACQUIRE, 0x253bc0, &mut worker), 1);
        // An ACB event with an address has no native owner.
        let mut c = Call::new().regs(0x1_0fc0_0000, 7, 0x7000_0000, 0, 0, 0);
        assert_eq!(c.run(&image, K_ACB_EVENT, 0x253ba5, &mut worker), 2);
        let mut primary = Mock { active: true, barriers: vec![], worker: false };
        assert_eq!(flush_worker_logs(&mut primary).unwrap(), 2);
        assert_eq!(primary.barriers, vec![BarrierPlan::EXECUTION, BarrierPlan::MEMORY]);
        // On the primary thread the same calls record directly.
        let mut c = Call::new().regs(0x1_0fc0_0000, 7, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_ACB_EVENT, 0x253ba5, &mut primary), 1);
        assert_eq!(primary.barriers.last().copied(), Some(BarrierPlan::EXECUTION));
        crate::startup_sync_contexts::set_acb_native(false);
        *state() = None;
    }

    #[test]
    fn acb_wait_on_cpu_label_becomes_a_monotonic_host_gate() {
        let _serial = serial();
        *state() = None;
        let image = native_image();
        crate::startup_sync_contexts::set_acb_native(true);
        let mut worker = Mock { active: false, barriers: vec![], worker: true };
        // 00265D2C: AcbWaitRegMem(buf, 0, 5 (>=), 0, [job+0x50], 0x1160 | mask, poll)
        let label = 0x7000_0300u64;
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 5, 0, label, 0x1160).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, 0x265d2c, &mut worker), 1);
        assert_eq!(pending_host_gates(), 1);
        // The same wait again does not add a second gate.
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 5, 0, label, 0x1160).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, 0x265d2c, &mut worker), 1);
        assert_eq!(pending_host_gates(), 1);
        // Equality on an unrecorded label cannot be host-gated.
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 3, 0, label + 8, 0x1160).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, 0x265d2c, &mut worker), 2);
        // Implausible label addresses are refused, not polled.
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 5, 0, 0x40, 0x1160).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, 0x265d2c, &mut worker), 2);
        // The gate is satisfied once the CPU publishes the counter.
        let mut cell = Box::new(0u64);
        let gate_address = &mut *cell as *mut u64 as u64;
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 5, 0, gate_address, 0x1161).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, (sv_core::sym!("call_sceAgcAcbWaitRegMem_24a01ba") as _), &mut worker), 1);
        assert_eq!(pending_host_gates(), 2);
        *cell = 0x1161;
        let mut big = vec![0u8; (*PAUSE_GUARD_RVA) + 8];
        // The first gate (0x7000_0300) is unreadable in a unit test: drop it, keep the live one.
        with_state(|s| {
            s.gates.retain(|g| g.address == gate_address);
            Ok(())
        })
        .unwrap();
        assert_eq!(unsafe { wait_host_gates(big.as_mut_ptr() as *const u8) }.unwrap(), 1);
        assert_eq!(pending_host_gates(), 0);
        crate::startup_sync_contexts::set_acb_native(false);
        *state() = None;
    }

    #[test]
    fn no_recording_legacy_and_refusals() {
        let _serial = serial();
        *state() = None;
        let mut image = native_image();
        let mut idle = Mock { active: false, barriers: vec![], worker: false };
        let mut c = Call::new().regs(0x1000, 1, 0, 0, 0, 0).stack(&[0x190]);
        assert_eq!(c.run(&image, K_ACQUIRE, 0x23127, &mut idle), 2, "no native recording");
        // Interrupt releases and GDS releases are refused, not dropped.
        let mut rec = Mock { active: true, barriers: vec![], worker: false };
        let mut c = Call::new().regs(0x1000, 0x28, 0, 1, 0, 0x7000_0000).stack(&[1, 1, 0, 1, 2, 0]);
        assert_eq!(c.run(&image, K_RELEASE, 0x22fd5, &mut rec), 2);
        let mut c = Call::new().regs(0x1000, 0x28, 0, 1, 0, 0x7000_0000).stack(&[5, 0, 0, 1, 0, 0]);
        assert_eq!(c.run(&image, K_RELEASE, 0x22fd5, &mut rec), 2);
        let mut c = Call::new().regs(0x1000, 0x38, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_EVENT, 0x22f50, &mut rec), 2, "pixel pipe stat event");
        // Legacy labels replay stock for every kind.
        image[(*LABEL_BASE_RVA)] = 1;
        for kind in K_ACQUIRE..=K_EOP_DATA {
            let mut c = Call::new();
            assert_eq!(c.run(&image, kind, 0x1, &mut rec), 0);
        }
        // Null-safe: never dereferences without native labels.
        *state() = None;
    }

    #[test]
    fn pause_guard_engages_once_and_always_releases() {
        let mut image = vec![0u8; (*PAUSE_GUARD_RVA) + 8];
        let cell = |image: &Vec<u8>| i32::from_le_bytes(image[(*PAUSE_GUARD_RVA)..(*PAUSE_GUARD_RVA) + 4].try_into().unwrap());
        {
            let mut guard = unsafe { PauseGuard::new(image.as_mut_ptr(), Duration::from_millis(30)) };
            assert!(guard.tick());
            assert!(guard.tick(), "still paused inside the limit");
            assert_eq!(cell(&image), 1);
            std::thread::sleep(Duration::from_millis(40));
            assert!(!guard.tick(), "limit elapsed: watchdog released");
            assert_eq!(cell(&image), 0);
            assert!(!guard.tick(), "a released guard never re-engages");
            assert_eq!(cell(&image), 0);
        }
        {
            let mut guard = unsafe { PauseGuard::new(image.as_mut_ptr(), Duration::from_secs(5)) };
            guard.tick();
            assert_eq!(cell(&image), 1);
        }
        assert_eq!(cell(&image), 0, "drop releases");
    }

    #[test]
    fn retire_writes_guest_memory_after_completion_only() {
        let _serial = serial();
        *state() = None;
        let stamp = join(0, 0x7a11);
        let mut cells = vec![0u64; 4];
        let base = cells.as_mut_ptr() as u64;
        // Writes go through plausible(); heap addresses qualify.
        with_state(|s| {
            s.board.upsert(1, base, LabelValue::U32(0xdead_beef));
            s.board.upsert(2, base + 8, LabelValue::Timestamp);
            s.board.bind_unbound(stamp);
            Ok(())
        })
        .unwrap();
        // The stamp is unknown to the process ledger: not complete, no write.
        assert_eq!(pump_labels(), 0);
        assert_eq!(cells[0], 0);
        // Force completion through the board with an explicit predicate.
        let mut guard = state();
        let owner = guard.as_mut().unwrap();
        let n = owner.board.retire(&|_| true, &|| 1234, &mut |a, v, c| unsafe { write_guest_label(a, v, c) });
        assert_eq!(n, 2);
        drop(guard);
        assert_eq!(cells[0] as u32, 0xdead_beef);
        assert_eq!(cells[1], 1234);
        *state() = None;
    }
    // ---- r23-p3: ACB stream ------------------------------------------------

    struct DispatchMock {
        inner: Mock,
        dispatched: Vec<String>,
    }
    impl SyncRecorder for DispatchMock {
        fn off_thread(&mut self) -> Result<bool> {
            self.inner.off_thread()
        }
        fn active(&mut self) -> Result<bool> {
            self.inner.active()
        }
        fn barrier(&mut self, plan: &BarrierPlan) -> Result<bool> {
            self.inner.barrier(plan)
        }
        fn dispatch(&mut self, prepared: &mut dyn AcbPrepared) -> Result<bool> {
            self.dispatched.push(prepared.describe());
            Ok(self.inner.active)
        }
    }

    struct FakePrepared(String);
    impl AcbPrepared for FakePrepared {
        fn describe(&self) -> String {
            self.0.clone()
        }
        unsafe fn record(
            &mut self,
            _: &ash::Device,
            _: vk::CommandBuffer,
            _: &mut dyn FnMut(std::sync::Arc<dyn Send + Sync>) -> Result<()>,
        ) -> Result<()> {
            Ok(())
        }
    }

    struct FakeResolver {
        claim: bool,
    }
    impl crate::startup_acb_stream::AcbDispatchResolver for FakeResolver {
        unsafe fn claim(
            &self,
            _: *const u8,
            _: u64,
            desc: &crate::startup_acb_stream::AcbDispatchDesc,
            _: &crate::startup_acb_stream::PipelineTables,
        ) -> Result<Option<Box<dyn AcbPrepared>>> {
            Ok(self.claim.then(|| Box::new(FakePrepared(format!("p{}", desc.pipeline))) as Box<dyn AcbPrepared>))
        }
    }

    fn description(active: u32) -> Vec<u8> {
        let mut d = vec![0u8; 0x68];
        d[4..8].copy_from_slice(&2u32.to_le_bytes());
        d[8..12].copy_from_slice(&active.to_le_bytes());
        d[0x0c..0x10].copy_from_slice(&0u32.to_le_bytes());
        d[0x10..0x14].copy_from_slice(&130u32.to_le_bytes());
        d[0x58..0x60].copy_from_slice(&0x7000_4000u64.to_le_bytes());
        d
    }

    #[test]
    fn acb_stream_is_inert_until_native_then_refuses_unlowered_encoders() {
        let _serial = serial();
        *state() = None;
        crate::startup_sync_contexts::set_acb_native(false);
        let image = native_image();
        let mut worker = Mock { active: false, barriers: vec![], worker: true };
        for kind in [K_ACB_DISPATCH_RAW, K_ACB_WRITE_DATA, K_ACB_JUMP, K_ACB_SUBMIT, K_ACB_COND_EXEC] {
            let mut c = Call::new().regs(0x1_0fe0_0000, 2, 0, 0x7000_0100, 0, 1);
            assert_eq!(c.run(&image, kind, 0x1234, &mut worker), 0, "{kind} replays stock");
        }
        crate::startup_sync_contexts::set_acb_native(true);
        let mut c = Call::new().regs(0x1_0fe0_0000, 0, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_ACB_DISPATCH_RAW, (sv_core::sym!("AcbSitesAcbSitesAnchor30") as _), &mut worker), 2);
        assert_eq!(c.run(&image, K_ACB_COND_EXEC, (sv_core::sym!("AcbSitesAcbSitesAnchor54") as _), &mut worker), 2);
        let mut c = Call::new().regs(0x1_0fe0_0000, 0, 0, 0, 0, 0);
        assert_eq!(c.run(&image, K_ACB_SUBMIT, (sv_core::sym!("AcbSitesAcbSitesAnchor194") as _), &mut worker), 1);
        assert_eq!(c.rax(), 0);
        let mut c = Call::new().regs(0x1_0fe0_0000, 0, 0x7000_0000, 4, 0, 0);
        assert_eq!(c.run(&image, K_ACB_JUMP, (sv_core::sym!("AcbSitesAcbSitesAnchor34") as _), &mut worker), 1);
        assert_ne!(c.rax(), 0, "the jump packet stays patchable");
        crate::startup_sync_contexts::set_acb_native(false);
        *state() = None;
    }

    #[test]
    fn acb_write_data_is_a_logged_label_that_satisfies_the_job_wait() {
        let _serial = serial();
        *state() = None;
        crate::startup_sync_contexts::set_acb_native(true);
        let image = native_image();
        let mut worker = Mock { active: false, barriers: vec![], worker: true };
        let label = 0x7000_0300u64;
        let value = Box::new(0x1160u32);
        let data = &*value as *const u32 as u64;
        // 08F52C06: AcbWriteData(buf, 2, 0, address, &value, 1, 0, 0)
        let mut c = Call::new().regs(0x1_0fd0_0000, 2, 0, label, data, 1).stack(&[0, 0]);
        assert_eq!(c.run(&image, K_ACB_WRITE_DATA, (sv_core::sym!("AcbSitesAcbSitesAnchor268") as _), &mut worker), 1);
        assert_ne!(c.rax(), 0);
        // Wrong destination or width is refused, never encoded.
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 0, label, data, 1).stack(&[0, 0]);
        assert_eq!(c.run(&image, K_ACB_WRITE_DATA, (sv_core::sym!("AcbSitesAcbSitesAnchor268") as _), &mut worker), 2);
        let mut c = Call::new().regs(0x1_0fd0_0000, 2, 0, label, data, 3).stack(&[0, 0]);
        assert_eq!(c.run(&image, K_ACB_WRITE_DATA, (sv_core::sym!("AcbSitesAcbSitesAnchor268") as _), &mut worker), 2);
        // The wait of 00265D2C finds its producer in the log: no host gate.
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 5, 0, label, 0x1160).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, 0x265d2c, &mut worker), 1);
        assert_eq!(pending_host_gates(), 0);
        // A frame later (ref 0x1161) the recorded 0x1160 no longer satisfies it.
        let mut c = Call::new().regs(0x1_0fd0_0000, 0, 5, 0, label, 0x1161).stack(&[0xffff_ffff, 0x190]);
        assert_eq!(c.run(&image, K_ACB_WAIT_REG_MEM, 0x265d2c, &mut worker), 2);
        assert_eq!(pending_worker_ops(), 2, "the label write and the first wait barrier");
        *state() = None;
        crate::startup_sync_contexts::set_acb_native(false);
    }

    #[test]
    fn acb_dispatch_entry_claims_logs_in_order_and_retires_the_description() {
        let _serial = serial();
        *state() = None;
        crate::startup_acb_stream::clear_resolver();
        let image = native_image();
        let mut ctx = vec![0u8; 0x1f000];
        let ctx_ptr = ctx.as_mut_ptr() as u64;
        let mut worker = DispatchMock {
            inner: Mock { active: false, barriers: vec![], worker: true },
            dispatched: vec![],
        };
        // Stock until native.
        let mut desc = description(1);
        let mut c = Call::new().regs(ctx_ptr, desc.as_mut_ptr() as u64, 0, 0, 0, 0);
        crate::startup_sync_contexts::set_acb_native(false);
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut worker), 0);
        crate::startup_sync_contexts::set_acb_native(true);
        // Gate bit clear: no packet, description retired, no resolver needed.
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut worker), 1);
        assert_eq!(u64::from_le_bytes(desc[8..16].try_into().unwrap()), 0xffff_ffff_0000_0000);
        ctx[CTX_ENABLE..CTX_ENABLE + 4].copy_from_slice(&1u32.to_le_bytes());
        // No resolver: refused (the console encoder cannot be replayed).
        let mut desc = description(1);
        let mut c = Call::new().regs(ctx_ptr, desc.as_mut_ptr() as u64, 0, 0, 0, 0);
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut worker), 2);
        // A declining resolver is refused; a claiming one is parked in the worker log.
        crate::startup_acb_stream::register_resolver(std::sync::Arc::new(FakeResolver { claim: false }));
        crate::startup_sync_contexts::set_acb_native(true);
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut worker), 2);
        crate::startup_acb_stream::register_resolver(std::sync::Arc::new(FakeResolver { claim: true }));
        crate::startup_sync_contexts::set_acb_native(true);
        // Pipeline index beyond the engine table is refused before the resolver.
        desc[4..8].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut worker), 2);
        desc[4..8].copy_from_slice(&2u32.to_le_bytes());
        // sync event first, then the dispatch: the log keeps that order.
        let mut e = Call::new().regs(ctx_ptr + CTX_ACB_OFFSET, 7, 0, 0, 0, 0);
        assert_eq!(e.run_with(&image, K_ACB_EVENT, 0x253ba5, &mut worker), 1);
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut worker), 1);
        assert_eq!(u64::from_le_bytes(desc[8..16].try_into().unwrap()), 0xffff_ffff_0000_0000);
        assert_eq!(pending_worker_ops(), 2);
        assert_eq!(acb::stats().dispatches_claimed, 1);
        let mut primary = DispatchMock {
            inner: Mock { active: true, barriers: vec![], worker: false },
            dispatched: vec![],
        };
        assert_eq!(flush_worker_logs(&mut primary).unwrap(), 2);
        assert_eq!(primary.dispatched, vec!["p2".to_string()]);
        assert_eq!(primary.inner.barriers, vec![BarrierPlan::EXECUTION]);
        assert!(with_state(|s| Ok(s.prepared.is_empty())).unwrap(), "replayed passes are released");
        // On the primary thread the encoder records directly.
        let mut desc = description(1);
        let mut c = Call::new().regs(ctx_ptr, desc.as_mut_ptr() as u64, 0, 0, 0, 0);
        assert_eq!(c.run_with(&image, K_ACB_DISPATCH_ENTRY, (sv_core::sym!("AcbDispatchScheduledComputeBatch") as _), &mut primary), 1);
        assert_eq!(primary.dispatched.len(), 2);
        crate::startup_acb_stream::clear_resolver();
        crate::startup_sync_contexts::set_acb_native(false);
        *state() = None;
    }

    const CTX_ENABLE: usize = crate::startup_acb_stream::CTX_COMPUTE_ENABLE;
    const CTX_ACB_OFFSET: u64 = crate::startup_acb_stream::CTX_ACB as u64;
}
