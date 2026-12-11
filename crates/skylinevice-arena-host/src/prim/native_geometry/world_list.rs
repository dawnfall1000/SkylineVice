//! Context-free traversal of the retail world lists (jobs 69/70/71, `000AF2A0`).
//!
//! Recipe: `docs/engine/native-world-list-contract/lists.md` (original list format and
//! iterator) and `interfaces.md` (architecture). This module is the pure CPU half: it
//! decodes a checked snapshot of a title list, applies the original class/pass/proxy/LOD
//! filters in the original order, tracks the batch key, builds the typed draw params and
//! hands every semantic operation to a [`NativeListSink`]. It never calls guest
//! callbacks, never touches TLS or a renderer context and never runs stock renderer code.
//! Scissor state, proxy dispatch and predicates are owned by the sink.
//!
//! Not an installed owner: no hook uses it yet.
//!
//! # Lifetime contract
//!
//! Copied list bytes do NOT pin the title objects they point at (sources, proxies,
//! proxy vtables). The caller MUST hold the scheduler / list / proxy producer lifetime
//! (nothing may free, reuse or retarget list storage or any listed proxy) for the whole
//! traversal, including every sink callback.

use std::fmt;

use anyhow::{Result, anyhow, bail, ensure};

use super::title_mem::TitleMemory;

/// List header: capacity `u32` at +24, count `i32` at +28, entries pointer at +32.
pub(crate) const HEADER_CAPACITY: usize = 24;
pub(crate) const HEADER_COUNT: usize = 28;
pub(crate) const HEADER_ENTRIES: usize = 32;
/// Distance between list headers in the phase record (`R+280/+320/+360`).
pub(crate) const HEADER_STRIDE: usize = 40;
pub(crate) const ENTRY_SIZE: usize = 32;
/// Proxy byte read by the optional LOD gate.
pub(crate) const PROXY_LOD_OFFSET: usize = 0x121;
pub(crate) const PROXY_LOD_MIN: u8 = 4;
/// Pass bit ORed into the required pass mask of the first (prepare) traversal.
pub(crate) const PREPARE_PASS_BIT: u16 = 0x8;
/// Bytes of the params block (`rec+0x10 .. rec+0x40`).
pub(crate) const PARAMS_SIZE: usize = 0x30;

/// One decoded 32-byte list entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ListEntry {
    /// Source CPU object identity (+0); the runner never reads it.
    pub source: u64,
    /// Proxy pointer (+8); null skips the entry.
    pub proxy: u64,
    /// Raw key word (+16): low5 and high11.
    pub keys: u16,
    pub pass_mask: u16,
    pub class_mask: u32,
    /// Depth/sort scalar (+24) forwarded to the predicate.
    pub depth: f32,
    /// Batch key word (+28).
    pub batch: u16,
    /// Lanes, lane value and flag bits (+30).
    pub lanes: u16,
}

impl ListEntry {
    pub(crate) fn decode(b: &[u8; ENTRY_SIZE]) -> Self {
        let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        let u32_at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let u64_at = |o: usize| {
            let mut a = [0u8; 8];
            a.copy_from_slice(&b[o..o + 8]);
            u64::from_le_bytes(a)
        };
        Self {
            source: u64_at(0),
            proxy: u64_at(8),
            keys: u16_at(16),
            pass_mask: u16_at(18),
            class_mask: u32_at(20),
            depth: f32::from_bits(u32_at(24)),
            batch: u16_at(28),
            lanes: u16_at(30),
        }
    }

    /// Batch key with bit0 ignored.
    pub(crate) fn batch_key(&self) -> u16 {
        self.batch & 0xFFFE
    }

    /// Lane-selector argument of the predicate: `tzcnt(u32(lanes & 31))`, zero yields 32.
    pub(crate) fn lane_tzcnt(&self) -> u32 {
        u32::from(self.lanes & 31).trailing_zeros()
    }

    /// Signed key 1 (low 5 bits, sentinel 31 -> -1), params +0x20.
    pub(crate) fn key_low(&self) -> i32 {
        match self.keys & 0x1F {
            0x1F => -1,
            v => i32::from(v),
        }
    }

    /// Signed key 2 (high 11 bits, sentinel 2047 -> -1), params +0x24.
    pub(crate) fn key_high(&self) -> i32 {
        match self.keys >> 5 {
            0x7FF => -1,
            v => i32::from(v),
        }
    }
}

/// Checked, immutable copy of a title list. Taken once; both traversals of a
/// two-pass selector walk the same snapshot in [`run_world_list`].
///
/// Safety contract: the copy does not pin the pointed-to title objects, and an
/// immutable snapshot reused across the Prepare/Execute barrier is only admitted when
/// the caller has independent proof that the list is stable for the whole call. It is
/// NOT general live stock semantics (stock reloads the count per traversal); use
/// [`run_title_world_list`] for that.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ListSnapshot {
    /// Header address in title memory (identity only).
    pub header: usize,
    pub capacity: u32,
    /// Raw signed count as stored.
    pub count: i32,
    pub entries: Vec<ListEntry>,
}

impl ListSnapshot {
    /// Reads the header at `header` and every entry. Every header scalar span
    /// (`+24..+28`, `+28..+32`, `+32..+40`) is address-checked. `count <= 0` never reads
    /// (or validates) the entries pointer. Otherwise count must not exceed capacity (the
    /// only engine-derived bound; there is no invented cutoff), the pointer must be
    /// non-null and the byte span must not overflow; allocation uses `try_reserve` and a
    /// native OOM is returned as an error.
    pub(crate) fn read(mem: &dyn TitleMemory, header: usize) -> Result<Self> {
        let span = |off: usize, len: usize, what: &str| -> Result<usize> {
            let at = header.checked_add(off).ok_or_else(|| {
                anyhow!("world list header {header:#x}: {what} address overflows")
            })?;
            at.checked_add(len).ok_or_else(|| {
                anyhow!("world list header {header:#x}: {what} span end overflows")
            })?;
            Ok(at)
        };
        let capacity_at = span(HEADER_CAPACITY, 4, "capacity")?;
        let count_at = span(HEADER_COUNT, 4, "count")?;
        let entries_at = span(HEADER_ENTRIES, 8, "entries pointer")?;
        let capacity = mem.u32_at(capacity_at)?;
        let count = mem.u32_at(count_at)? as i32;
        let mut snap = Self {
            header,
            capacity,
            count,
            entries: Vec::new(),
        };
        if count <= 0 {
            return Ok(snap);
        }
        let n = count as u32;
        ensure!(
            n <= capacity,
            "world list {header:#x}: count {n} exceeds capacity {capacity}"
        );
        let base = mem.u64_at(entries_at)? as usize;
        ensure!(
            base != 0,
            "world list {header:#x}: null entries pointer with count {n}"
        );
        let bytes = (n as usize)
            .checked_mul(ENTRY_SIZE)
            .ok_or_else(|| anyhow!("world list {header:#x}: entry span overflows"))?;
        base.checked_add(bytes).ok_or_else(|| {
            anyhow!("world list {header:#x}: entries {base:#x}+{bytes:#x} overflow")
        })?;
        let mut raw: Vec<u8> = Vec::new();
        raw.try_reserve_exact(bytes).map_err(|e| {
            anyhow!("world list {header:#x}: cannot allocate {bytes:#x} bytes: {e}")
        })?;
        raw.resize(bytes, 0);
        mem.read(base, &mut raw)?;
        snap.entries
            .try_reserve_exact(n as usize)
            .map_err(|e| anyhow!("world list {header:#x}: cannot allocate {n} entries: {e}"))?;
        snap.entries.extend(raw.chunks_exact(ENTRY_SIZE).map(|c| {
            let mut a = [0u8; ENTRY_SIZE];
            a.copy_from_slice(c);
            ListEntry::decode(&a)
        }));
        Ok(snap)
    }

    /// Header address of list `index` (0-based) of a list array starting at `first`.
    pub(crate) fn header_address(first: usize, index: usize) -> Option<usize> {
        index
            .checked_mul(HEADER_STRIDE)
            .and_then(|o| first.checked_add(o))
    }
}

/// Class/pass masks of the run record (`000AF2A0.c:709–740`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ListMasks {
    pub required_class: u32,
    pub forbidden_class: u32,
    pub required_pass: u16,
    pub forbidden_pass: u16,
}

/// Kind bit ORed into the required class mask. Unlisted kinds give 0.
pub(crate) fn kind_bit(kind: u32, job: u32) -> u32 {
    match kind {
        0 => 0x4,
        1 if matches!(job, 21..=28 | 48 | 84 | 85) => 0x8000_0000,
        1 => 0x8,
        2 => 0x10,
        3 => 0x20,
        6 => 0x40,
        7 => 0x80,
        _ => 0,
    }
}

impl ListMasks {
    /// Class and pass admission for one entry (null proxy / LOD are separate gates).
    pub(crate) fn admits(&self, kind: u32, job: u32, e: &ListEntry) -> bool {
        let need = self.required_class | kind_bit(kind, job);
        e.class_mask & need == need
            && e.class_mask & self.forbidden_class == 0
            && e.pass_mask & self.required_pass == self.required_pass
            && e.pass_mask & self.forbidden_pass == 0
    }

    fn with_prepare_pass(self) -> Self {
        Self {
            required_pass: self.required_pass | PREPARE_PASS_BIT,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListStage {
    Single,
    /// First traversal of selectors 2/3/6 (required pass mask OR 8).
    Prepare,
    /// Second traversal with the original masks.
    Execute,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListSelection {
    Single,
    PrepareThenExecute,
}

impl ListSelection {
    /// Stock list selectors 2, 3 and 6 are two-pass; all others a single traversal.
    pub(crate) fn from_selector(selector: u32) -> Self {
        match selector {
            2 | 3 | 6 => Self::PrepareThenExecute,
            _ => Self::Single,
        }
    }
}

/// Run record bytes the params copy from (defaults per lists.md).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RunRecord {
    /// params +8 (record +0x18), default `ff`.
    pub lod: u8,
    /// Initial record +0x19; only its upper two bits (`C0`) are forwarded.
    pub flags: u8,
    /// Caller-owned bytes params+28/29/2A, not fabricated by the iterator.
    pub preserved: [u8; 3],
}

impl Default for RunRecord {
    fn default() -> Self {
        Self {
            lod: 0xFF,
            flags: 0x08,
            preserved: [0, 1, 1],
        }
    }
}

/// Logical call (no title pointers other than the snapshot identity).
#[derive(Clone, Debug)]
pub(crate) struct WorldListCall {
    pub job: u32,
    pub list: ListSnapshot,
    pub kind: u32,
    pub view: u32,
    pub queue_view: u32,
    pub input: u32,
    pub slice: i32,
    pub extra: u32,
    pub masks: ListMasks,
    /// Proxy `+0x121 < 4` skips the entry; when set the byte read is forwarded to
    /// params +8 (otherwise `record.lod` is passed untouched).
    pub lod_gate: bool,
    pub selection: ListSelection,
    /// cb0 present: the sink predicate runs for admitted entries.
    pub has_predicate: bool,
    /// cb1 present: batch transitions and the closing `previous -> 0` run.
    pub has_batch_transitions: bool,
    pub record: RunRecord,
}

/// Typed draw params, offsets relative to `rec+0x10`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DrawParams {
    pub job: u32,           // +0
    pub slice: i32,         // +4
    pub lod: u8,            // +8
    pub flags: u8,          // +9
    pub lane: u16,          // +A
    pub input: u32,         // +C
    pub kind: u32,          // +10
    pub view: u32,          // +14
    pub view_kind: u32,     // +18
    pub queue_view: u32,    // +1C
    pub key_low: i32,       // +20
    pub key_high: i32,      // +24
    pub preserved: [u8; 3], // +28/29/2A = 0/1/1
    pub batch_bit10: u8,    // +2C
    pub batch_bit11: u8,    // +2D
    pub batch_any_c: u8,    // +2E
}

impl DrawParams {
    pub(crate) fn decode(call: &WorldListCall, e: &ListEntry) -> Self {
        Self::decode_with_lod(call, e, None)
    }

    /// `lod_read` is the proxy `+0x121` byte read by the LOD gate (original writes it to
    /// params +8); without the gate `call.record.lod` is used untouched.
    pub(crate) fn decode_with_lod(
        call: &WorldListCall,
        e: &ListEntry,
        lod_read: Option<u8>,
    ) -> Self {
        let lanes = e.lanes;
        Self {
            job: call.job,
            slice: call.slice,
            lod: lod_read.unwrap_or(call.record.lod),
            flags: (call.record.flags & 0xC0) | (lanes & 0x1F) as u8 | ((lanes >> 9) & 0x20) as u8,
            lane: if lanes & 0x2000 != 0 {
                (lanes >> 5) & 0xFF
            } else {
                0xFFFF
            },
            input: call.input,
            kind: call.kind,
            view: call.view,
            view_kind: ((call.view & 0xFF) << 8) | ((1u32 << (call.kind & 31)) & 0xFF),
            queue_view: call.queue_view,
            key_low: e.key_low(),
            key_high: e.key_high(),
            preserved: call.record.preserved,
            batch_bit10: ((e.batch >> 10) & 1) as u8,
            batch_bit11: ((e.batch >> 11) & 1) as u8,
            batch_any_c: u8::from(e.batch & 0xC != 0),
        }
    }

    /// Little-endian image of the params block; unwritten bytes are zero.
    pub(crate) fn to_bytes(&self) -> [u8; PARAMS_SIZE] {
        let mut b = [0u8; PARAMS_SIZE];
        b[0..4].copy_from_slice(&self.job.to_le_bytes());
        b[4..8].copy_from_slice(&self.slice.to_le_bytes());
        b[8] = self.lod;
        b[9] = self.flags;
        b[0xA..0xC].copy_from_slice(&self.lane.to_le_bytes());
        b[0xC..0x10].copy_from_slice(&self.input.to_le_bytes());
        b[0x10..0x14].copy_from_slice(&self.kind.to_le_bytes());
        b[0x14..0x18].copy_from_slice(&self.view.to_le_bytes());
        b[0x18..0x1C].copy_from_slice(&self.view_kind.to_le_bytes());
        b[0x1C..0x20].copy_from_slice(&self.queue_view.to_le_bytes());
        b[0x20..0x24].copy_from_slice(&self.key_low.to_le_bytes());
        b[0x24..0x28].copy_from_slice(&self.key_high.to_le_bytes());
        b[0x28..0x2B].copy_from_slice(&self.preserved);
        b[0x2C] = self.batch_bit10;
        b[0x2D] = self.batch_bit11;
        b[0x2E] = self.batch_any_c;
        b
    }
}

/// cb0 arguments `(kind,input,slice,extra,tzcnt(lanes&31),proxy,depth,passmask)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PredicateQuery<'a> {
    pub stage: ListStage,
    pub entry_ordinal: u32,
    pub entry: &'a ListEntry,
    pub kind: u32,
    pub input: u32,
    pub slice: i32,
    pub extra: u32,
    pub lane_tzcnt: u32,
    pub proxy: u64,
    pub depth: f32,
    pub pass_mask: u16,
}

/// Batch-key transition (cb1). `to == 0` is the closing transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BatchTransition {
    pub stage: ListStage,
    pub from: u16,
    pub to: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProxyInvocation<'a> {
    pub stage: ListStage,
    pub entry_ordinal: u32,
    pub entry: &'a ListEntry,
    pub source: u64,
    pub proxy: u64,
    /// Proxy vtable pointer read from title memory (identity; never called).
    pub vptr: u64,
    pub params: DrawParams,
}

/// What a sink reports for one proxy invocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProxyOutcome {
    /// GPU work was recorded/submitted by the native owner.
    Recorded,
    /// An original explicit empty/no-effect branch (not an unlinked pipeline).
    ExplicitEmpty,
    /// Entry selected on the CPU side only; no GPU work claimed.
    CpuOnly,
    /// No native owner for this receiver; always an error, never success.
    UnknownOwner,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StageExit {
    Completed,
    Failed,
}

/// Context handed to `begin_stage`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StageContext {
    pub stage: ListStage,
    /// Effective masks of this traversal (prepare pass has OR 8 applied).
    pub masks: ListMasks,
}

/// Native owner of every semantic operation of the traversal.
pub(crate) trait NativeListSink {
    fn begin_stage(&mut self, call: &WorldListCall, ctx: StageContext) -> Result<()>;
    /// Called once per successfully begun stage, also after a body failure
    /// (`StageExit::Failed`). Not called when `begin_stage` itself failed.
    fn end_stage(&mut self, stage: ListStage, exit: StageExit) -> Result<()>;
    /// Between Prepare and Execute; must succeed before the second traversal.
    fn stage_barrier(&mut self, call: &WorldListCall) -> Result<()>;
    fn predicate(&mut self, query: &PredicateQuery<'_>) -> Result<bool>;
    fn batch_transition(&mut self, t: BatchTransition) -> Result<()>;
    fn proxy(&mut self, inv: &ProxyInvocation<'_>) -> Result<ProxyOutcome>;
    /// Transactional cleanup, called exactly once when the run fails after the first
    /// `begin_stage` was attempted (begin/end/barrier/transition/proxy/predicate/read
    /// failure, including a partially applied `begin_stage`). The sink restores the
    /// state it captured on entry (e.g. the incoming scissor and pending state) for
    /// everything the run touched. Leases/records already recorded are kept; nothing is
    /// rewound. Stage callbacks are NOT assumed atomic: a failing `begin_stage` or
    /// `batch_transition` may have partially applied, and `abort_list` must undo that.
    /// Required (no default): production sinks must define it. An error is reported in
    /// `WorldListError::cleanup_errors` and never masks the original cause.
    fn abort_list(&mut self, call: &WorldListCall) -> Result<()>;
}

/// Per-stage counters. `selected` is CPU selection only; `recorded_proxy_invocations` counts sink reports, not GPU submits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct StageReceipt {
    pub visited: u32,
    pub filtered_mask: u32,
    pub filtered_null_proxy: u32,
    pub filtered_lod: u32,
    pub filtered_predicate: u32,
    pub selected: u32,
    pub explicit_empty: u32,
    pub cpu_only: u32,
    /// Proxy invocations the sink reported as `Recorded`; not queue submits or draws.
    pub recorded_proxy_invocations: u32,
    /// Proxy invocations refused with `UnknownOwner` (counted before the error).
    pub owner_refusals: u32,
    pub transitions: u32,
    pub closing_transitions: u32,
}

impl StageReceipt {
    pub(crate) fn filtered(&self) -> u32 {
        self.filtered_mask + self.filtered_null_proxy + self.filtered_lod + self.filtered_predicate
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ListReceipt {
    /// One row per begun stage, in execution order.
    pub stages: Vec<(ListStage, StageReceipt)>,
}

impl ListReceipt {
    pub(crate) fn total(&self) -> StageReceipt {
        let mut t = StageReceipt::default();
        for (_, s) in &self.stages {
            t.visited += s.visited;
            t.filtered_mask += s.filtered_mask;
            t.filtered_null_proxy += s.filtered_null_proxy;
            t.filtered_lod += s.filtered_lod;
            t.filtered_predicate += s.filtered_predicate;
            t.selected += s.selected;
            t.explicit_empty += s.explicit_empty;
            t.cpu_only += s.cpu_only;
            t.recorded_proxy_invocations += s.recorded_proxy_invocations;
            t.owner_refusals += s.owner_refusals;
            t.transitions += s.transitions;
            t.closing_transitions += s.closing_transitions;
        }
        t
    }

    pub(crate) fn stage(&self, stage: ListStage) -> Option<&StageReceipt> {
        self.stages
            .iter()
            .find(|(s, _)| *s == stage)
            .map(|(_, r)| r)
    }
}

/// Failure with the work counted so far and any errors from best-effort cleanup.
#[derive(Debug)]
pub(crate) struct WorldListError {
    pub cause: anyhow::Error,
    pub partial: ListReceipt,
    pub cleanup_errors: Vec<String>,
}

impl fmt::Display for WorldListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "world list traversal failed: {:#}", self.cause)?;
        if !self.cleanup_errors.is_empty() {
            write!(f, " (cleanup errors: {})", self.cleanup_errors.join("; "))?;
        }
        Ok(())
    }
}

impl std::error::Error for WorldListError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

/// Runs the list from the checked snapshot in `call.list`. One traversal for `Single`;
/// for `PrepareThenExecute` two full independent traversals (prepare with required pass
/// OR 8, barrier, execute with the original masks), each with its own previous key, over
/// the SAME immutable snapshot.
///
/// Safety contract: copied list bytes do NOT pin the pointed title objects. The caller
/// MUST hold the scheduler/list/proxy producer lifetime through the whole traversal
/// (every sink callback included). Reusing the snapshot across the barrier is admitted
/// only with independent proof that the list is stable; it is not general live stock
/// semantics (see [`run_title_world_list`]). On failure `sink.abort_list` runs once.
pub(crate) fn run_world_list<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    mem: &dyn TitleMemory,
    sink: &mut S,
) -> std::result::Result<ListReceipt, WorldListError> {
    run_mode(call, mem, sink, false)
}

/// Stock-faithful mode: the snapshot is re-acquired from `call.list.header` before each
/// stage (stock reloads the count per traversal); `call.list` itself is only the
/// identity/initial view. Same lifetime contract as [`run_world_list`]; a mutated header
/// between passes is honoured, a failing re-read is a normal failure (abort runs if any
/// stage was already begun).
pub(crate) fn run_title_world_list<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    mem: &dyn TitleMemory,
    sink: &mut S,
) -> std::result::Result<ListReceipt, WorldListError> {
    run_mode(call, mem, sink, true)
}

fn run_mode<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    mem: &dyn TitleMemory,
    sink: &mut S,
    reread: bool,
) -> std::result::Result<ListReceipt, WorldListError> {
    let mut receipt = ListReceipt::default();
    let mut cleanup_errors = Vec::new();
    let mut touched = false;
    let result = run_stages(
        call,
        mem,
        sink,
        reread,
        &mut receipt,
        &mut cleanup_errors,
        &mut touched,
    );
    match result {
        Ok(()) => Ok(receipt),
        Err(cause) => {
            if touched {
                if let Err(a) = sink.abort_list(call) {
                    cleanup_errors.push(format!("abort_list: {a:#}"));
                }
            }
            Err(WorldListError {
                cause,
                partial: receipt,
                cleanup_errors,
            })
        }
    }
}

fn run_stages<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    mem: &dyn TitleMemory,
    sink: &mut S,
    reread: bool,
    receipt: &mut ListReceipt,
    cleanup_errors: &mut Vec<String>,
    touched: &mut bool,
) -> Result<()> {
    let mut stage =
        |stage: ListStage, masks: ListMasks, receipt: &mut ListReceipt, sink: &mut S| {
            let fresh;
            let list = if reread {
                fresh = ListSnapshot::read(mem, call.list.header)?;
                &fresh
            } else {
                &call.list
            };
            run_stage(
                call,
                list,
                mem,
                sink,
                stage,
                masks,
                receipt,
                cleanup_errors,
                touched,
            )
        };
    match call.selection {
        ListSelection::Single => stage(ListStage::Single, call.masks, receipt, sink),
        ListSelection::PrepareThenExecute => {
            stage(
                ListStage::Prepare,
                call.masks.with_prepare_pass(),
                receipt,
                sink,
            )?;
            sink.stage_barrier(call)?;
            stage(ListStage::Execute, call.masks, receipt, sink)
        }
    }
}

fn run_stage<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    list: &ListSnapshot,
    mem: &dyn TitleMemory,
    sink: &mut S,
    stage: ListStage,
    masks: ListMasks,
    receipt: &mut ListReceipt,
    cleanup_errors: &mut Vec<String>,
    touched: &mut bool,
) -> Result<()> {
    *touched = true;
    sink.begin_stage(call, StageContext { stage, masks })?;
    receipt.stages.push((stage, StageReceipt::default()));
    let idx = receipt.stages.len() - 1;
    let mut applied = 0u16;
    let body = traverse(
        call,
        list,
        mem,
        sink,
        stage,
        masks,
        &mut receipt.stages[idx].1,
        &mut applied,
    );
    let body = match body {
        Ok(previous) => close_batch(call, sink, stage, previous, &mut receipt.stages[idx].1),
        Err(e) => {
            // Best effort: restore the batch state the sink last accepted. The explicit
            // `abort_list` that follows owns restoring the incoming pending state.
            if applied != 0 && call.has_batch_transitions {
                if let Err(c) = sink.batch_transition(BatchTransition {
                    stage,
                    from: applied,
                    to: 0,
                }) {
                    cleanup_errors.push(format!("batch closure after failure: {c:#}"));
                }
            }
            Err(e)
        }
    };
    let exit = if body.is_ok() {
        StageExit::Completed
    } else {
        StageExit::Failed
    };
    let end = sink.end_stage(stage, exit);
    match (body, end) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(e)) => Err(e),
        (Err(b), Ok(())) => Err(b),
        (Err(b), Err(e)) => {
            cleanup_errors.push(format!("end_stage after failure: {e:#}"));
            Err(b)
        }
    }
}

fn close_batch<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    sink: &mut S,
    stage: ListStage,
    previous: u16,
    r: &mut StageReceipt,
) -> Result<()> {
    if previous != 0 && call.has_batch_transitions {
        sink.batch_transition(BatchTransition {
            stage,
            from: previous,
            to: 0,
        })?;
        r.closing_transitions += 1;
    }
    Ok(())
}

/// Walks the entries in order; returns the final previous key. `applied` tracks the
/// key last accepted by the sink (for failure cleanup).
fn traverse<S: NativeListSink + ?Sized>(
    call: &WorldListCall,
    list: &ListSnapshot,
    mem: &dyn TitleMemory,
    sink: &mut S,
    stage: ListStage,
    masks: ListMasks,
    r: &mut StageReceipt,
    applied: &mut u16,
) -> Result<u16> {
    let mut previous = 0u16;
    for (i, e) in list.entries.iter().enumerate() {
        let ordinal = i as u32;
        r.visited += 1;
        if !masks.admits(call.kind, call.job, e) {
            r.filtered_mask += 1;
            continue;
        }
        if e.proxy == 0 {
            r.filtered_null_proxy += 1;
            continue;
        }
        let proxy = e.proxy as usize;
        let mut lod_read = None;
        if call.lod_gate {
            let at = proxy.checked_add(PROXY_LOD_OFFSET).ok_or_else(|| {
                anyhow!("entry {ordinal}: proxy {proxy:#x} LOD address overflows")
            })?;
            // Read once; the original forwards this byte to params +8.
            let lod = mem.u8_at(at)?;
            if lod < PROXY_LOD_MIN {
                r.filtered_lod += 1;
                continue;
            }
            lod_read = Some(lod);
        }
        if call.has_predicate {
            let q = PredicateQuery {
                stage,
                entry_ordinal: ordinal,
                entry: e,
                kind: call.kind,
                input: call.input,
                slice: call.slice,
                extra: call.extra,
                lane_tzcnt: e.lane_tzcnt(),
                proxy: e.proxy,
                depth: e.depth,
                pass_mask: e.pass_mask,
            };
            if !sink.predicate(&q)? {
                // Rejection preserves the previous key.
                r.filtered_predicate += 1;
                continue;
            }
        }
        r.selected += 1;
        let key = e.batch_key();
        if call.has_batch_transitions && key != previous {
            sink.batch_transition(BatchTransition {
                stage,
                from: previous,
                to: key,
            })?;
            *applied = key;
            r.transitions += 1;
        }
        let vptr = mem.u64_at(proxy)?;
        let inv = ProxyInvocation {
            stage,
            entry_ordinal: ordinal,
            entry: e,
            source: e.source,
            proxy: e.proxy,
            vptr,
            params: DrawParams::decode_with_lod(call, e, lod_read),
        };
        match sink.proxy(&inv)? {
            ProxyOutcome::Recorded => r.recorded_proxy_invocations += 1,
            ProxyOutcome::ExplicitEmpty => r.explicit_empty += 1,
            ProxyOutcome::CpuOnly => r.cpu_only += 1,
            ProxyOutcome::UnknownOwner => {
                r.owner_refusals += 1;
                bail!(
                    "entry {ordinal}: no native owner for proxy {:#x} (vptr {vptr:#x})",
                    e.proxy
                )
            }
        }
        // Only after the proxy route succeeded does the key become "previous".
        previous = key;
    }
    Ok(previous)
}

#[cfg(test)]
mod tests;
