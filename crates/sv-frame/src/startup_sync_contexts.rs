//! Off-thread (job-worker) recording and host label gates for the native sync
//! owner (round 22, p4). Pure CPU data structures; the owner in
//! `startup_sync_owner` is the only user.
//!
//! Why: job workers run the deferred-operation executor (ELF 000227E0) and the
//! scheduled-compute jobs (00253390 via 00B76890) on their own command
//! buffers, on threads that have no native primary recording. Their sync calls
//! (AcquireMem, EventWrite, ReleaseMem, WaitRegMem, the ACB twins) used to stop
//! at the focused UD2. Native lowering keeps the engine meaning (decoded
//! operation) and defers the Vulkan half: each worker context appends to an
//! ordered `ContextLog`, and the thread that owns the primary recording replays
//! every log into it right before the frame is submitted
//! (`startup_sync_owner::flush_worker_logs`). Every logged operation lowers to
//! the same global barriers / label entries the primary path uses, so replay
//! order inside one recording is sufficient on the single native queue.
//!
//! Also here: `HostGate`, the lowering of a WaitRegMem on a label the owner did
//! not itself record (a CPU or other-queue produced label such as the 0x1160 /
//! 0x1161 compute fences). Vulkan has no CPU-visible guest-memory wait, so the
//! wait is evaluated on the host before the submission that carries it.

use crate::resource_access::AccessOp;
use crate::startup_sync_owner::{BarrierPlan, LabelValue, compare};
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

/// One context's log may not grow without bound: a worker that never gets a
/// flush (no primary frame) is a bug to surface, not memory to hoard.
pub const MAX_LOG_OPS: usize = 8192;
pub const MAX_LOGS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoggedOp {
    Barrier(BarrierPlan),
    /// Label write keyed by the phantom packet that owns it; an EOP address /
    /// data patch rewrites this entry in place.
    Label { packet: u64, address: u64, value: LabelValue },
    /// r23-p3: a claimed ACB compute dispatch; `token` indexes the prepared
    /// pass the owner keeps (the log stays `Copy`).
    Dispatch(u64),
    /// S1 RA 2.2.4: a resource-access declaration made on a worker. The tracker
    /// is updated when this is replayed into the primary recording, in log
    /// order, never at declaration time.
    Access(AccessOp),
}

#[derive(Default, Debug)]
pub struct ContextLog {
    pub ops: Vec<LoggedOp>,
}

/// Ordered logs of every off-thread command buffer, keyed by the guest
/// command-buffer pointer the call received.
#[derive(Default)]
pub struct WorkerLogs {
    logs: BTreeMap<u64, ContextLog>,
    /// Creation order, so replay interleaves contexts deterministically.
    order: Vec<u64>,
    /// Last value logged per label address (whether or not replayed yet).
    history: HashMap<u64, u64>,
}

impl WorkerLogs {
    pub fn push(&mut self, buffer: u64, op: LoggedOp) -> Result<()> {
        if !self.logs.contains_key(&buffer) {
            ensure!(self.logs.len() < MAX_LOGS, "more than {MAX_LOGS} live worker sync contexts");
            self.order.push(buffer);
        }
        let log = self.logs.entry(buffer).or_default();
        ensure!(
            log.ops.len() < MAX_LOG_OPS,
            "worker sync context {buffer:#x} logged {MAX_LOG_OPS} operations without a primary flush"
        );
        if let LoggedOp::Label { address, value, .. } = op {
            self.history.insert(address, recorded_value(value));
        }
        log.ops.push(op);
        Ok(())
    }

    /// Rewrite the logged label of `packet` (EOP address / data patch).
    /// Ok(false): the packet's op is no longer logged (already replayed).
    pub fn patch_label(&mut self, buffer: u64, packet: u64, address: u64, value: LabelValue) -> Result<bool> {
        let Some(log) = self.logs.get_mut(&buffer) else { return Ok(false) };
        for op in log.ops.iter_mut() {
            if let LoggedOp::Label { packet: p, address: a, value: v } = op {
                if *p == packet {
                    *a = address;
                    *v = value;
                    self.history.insert(address, recorded_value(value));
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub fn recorded(&self, address: u64) -> Option<u64> {
        self.history.get(&address).copied()
    }

    pub fn pending_ops(&self) -> usize {
        self.logs.values().map(|l| l.ops.len()).sum()
    }

    pub fn contexts(&self) -> usize {
        self.logs.len()
    }

    /// Take every log in creation order; the caller replays them.
    pub fn take_all(&mut self) -> Vec<(u64, ContextLog)> {
        let order = std::mem::take(&mut self.order);
        let mut out = Vec::with_capacity(order.len());
        for buffer in order {
            if let Some(log) = self.logs.remove(&buffer) {
                if !log.ops.is_empty() {
                    out.push((buffer, log));
                }
            }
        }
        self.logs.clear();
        out
    }

    /// Put back logs that could not be replayed (recording refused midway), in
    /// front of anything logged since.
    pub fn restore(&mut self, mut taken: Vec<(u64, ContextLog)>) {
        for (buffer, log) in taken.drain(..) {
            if !self.logs.contains_key(&buffer) {
                self.order.push(buffer);
            }
            let slot = self.logs.entry(buffer).or_default();
            let mut merged = log.ops;
            merged.append(&mut slot.ops);
            slot.ops = merged;
        }
    }
}

fn recorded_value(value: LabelValue) -> u64 {
    match value {
        LabelValue::U32(v) => u64::from(v),
        LabelValue::U64(v) => v,
        LabelValue::Timestamp => u64::MAX,
    }
}

// ---------------------------------------------------------------------------
// Host gates

/// A wait on a label nobody in this owner recorded. Evaluated by the host
/// before the carrying submission is queued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostGate {
    pub site: u32,
    pub address: u64,
    pub wide: bool,
    pub func: u8,
    pub reference: u64,
    pub mask: u64,
}

/// Compare functions whose truth is monotonic for a counter that only grows
/// (>=, >, !=-from-zero is not included): once true they stay true, so a
/// host evaluation before submission is as strong as the GPU wait.
pub fn monotonic_func(func: u8) -> bool {
    matches!(func, 0 | 5 | 6)
}

impl HostGate {
    /// # Safety
    /// `address` points at readable guest memory of the declared width.
    pub unsafe fn read(&self) -> u64 {
        unsafe {
            if self.wide {
                (self.address as *const u64).read_volatile()
            } else {
                u64::from((self.address as *const u32).read_volatile())
            }
        }
    }

    pub fn satisfied_by(&self, value: u64) -> bool {
        compare(self.func, value, self.reference, self.mask) == Some(true)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateOutcome {
    Satisfied,
    TimedOut { site: u32, address: u64, last: u64 },
}

/// Evaluate every gate, polling guest memory (reads only) until `timeout`.
/// `read` abstracts the guest read for tests; `sleep` the wait step.
pub fn evaluate_gates(
    gates: &[HostGate],
    timeout: Duration,
    read: &dyn Fn(&HostGate) -> u64,
    sleep: &mut dyn FnMut(Duration),
    elapsed: &dyn Fn() -> Duration,
) -> GateOutcome {
    for gate in gates {
        loop {
            let value = read(gate);
            if gate.satisfied_by(value) {
                break;
            }
            if elapsed() >= timeout {
                return GateOutcome::TimedOut { site: gate.site, address: gate.address, last: value };
            }
            sleep(Duration::from_millis(1));
        }
    }
    GateOutcome::Satisfied
}

// ---------------------------------------------------------------------------
// ACB (async-compute) native switch

const ACB_STOCK: u8 = 0;
const ACB_NATIVE: u8 = 1;
const ACB_UNSET: u8 = 2;
static ACB_MODE: AtomicU8 = AtomicU8::new(ACB_UNSET);

/// ACB sync calls are native only when the ACB stream they belong to is
/// itself lowered (the async-compute lowering sets this); otherwise they
/// replay stock so the console-encoded ACB span stays self-consistent.
/// `SKYLINEVICE_ARM_ACB_SYNC=1` forces it on for discovery boots.
pub fn acb_native() -> bool {
    match ACB_MODE.load(Ordering::Acquire) {
        ACB_NATIVE => true,
        ACB_STOCK => false,
        _ => {
            let on = std::env::var_os("SKYLINEVICE_ARM_ACB_SYNC").is_some_and(|v| v == "1");
            ACB_MODE.store(if on { ACB_NATIVE } else { ACB_STOCK }, Ordering::Release);
            on
        }
    }
}

/// Set by the owner of the lowered async-compute stream.
pub fn set_acb_native(on: bool) {
    ACB_MODE.store(if on { ACB_NATIVE } else { ACB_STOCK }, Ordering::Release);
}

/// Access declarations of a log, in replay order (tests, diagnostics).
pub fn accesses(log: &ContextLog) -> Vec<AccessOp> {
    log.ops
        .iter()
        .filter_map(|op| if let LoggedOp::Access(a) = op { Some(*a) } else { None })
        .collect()
}

/// Barrier plan stored for tests of replay order.
pub fn plans(log: &ContextLog) -> Vec<BarrierPlan> {
    log.ops
        .iter()
        .filter_map(|op| if let LoggedOp::Barrier(p) = op { Some(*p) } else { None })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Instant;

    #[test]
    fn logs_replay_in_creation_order_and_patch_in_place() {
        let mut logs = WorkerLogs::default();
        logs.push(0xb, LoggedOp::Barrier(BarrierPlan::MEMORY)).unwrap();
        logs.push(0xa, LoggedOp::Label { packet: 1, address: 0x1000, value: LabelValue::U32(1) }).unwrap();
        logs.push(0xb, LoggedOp::Barrier(BarrierPlan::EXECUTION)).unwrap();
        assert!(logs.patch_label(0xa, 1, 0x2000, LabelValue::U32(9)).unwrap());
        assert!(!logs.patch_label(0xa, 77, 0x3000, LabelValue::U32(9)).unwrap());
        assert_eq!(logs.recorded(0x2000), Some(9));
        assert_eq!(logs.pending_ops(), 3);
        let taken = logs.take_all();
        assert_eq!(taken.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![0xb, 0xa]);
        assert_eq!(plans(&taken[0].1), vec![BarrierPlan::MEMORY, BarrierPlan::EXECUTION]);
        assert_eq!(logs.pending_ops(), 0);
        // History outlives the replay: later waits still find the producer.
        assert_eq!(logs.recorded(0x2000), Some(9));
    }

    #[test]
    fn restore_keeps_old_ops_ahead_of_new() {
        let mut logs = WorkerLogs::default();
        logs.push(1, LoggedOp::Barrier(BarrierPlan::MEMORY)).unwrap();
        let taken = logs.take_all();
        logs.push(1, LoggedOp::Barrier(BarrierPlan::EXECUTION)).unwrap();
        logs.restore(taken);
        let again = logs.take_all();
        assert_eq!(plans(&again[0].1), vec![BarrierPlan::MEMORY, BarrierPlan::EXECUTION]);
    }

    #[test]
    fn ra5_access_logs_replay_in_log_order_not_declaration_thread_order() {
        use crate::resource_access::{Access, AccessOp, NativeAccess, Range, decode_access_fields};
        use std::sync::{Arc, Barrier, Mutex};
        let logs = Arc::new(Mutex::new(WorkerLogs::default()));
        // Context 0xA (graphics job) is created first; its declarations are made on a thread
        // that runs after the compute worker's (context 0xB, a2 = 1).
        logs.lock().unwrap().push(0xA, LoggedOp::Barrier(BarrierPlan::MEMORY)).unwrap();
        let op = |lane: u8, key: u64, access: Access| AccessOp { lane, key, range: Range::Whole, access };
        let compute = Access::Engine(decode_access_fields(0x85, 1).unwrap());
        let gate = Arc::new(Barrier::new(2));
        let (l1, g1) = (logs.clone(), gate.clone());
        let worker = std::thread::spawn(move || {
            l1.lock().unwrap().push(0xB, LoggedOp::Access(op(8, 0x100, compute))).unwrap();
            l1.lock().unwrap().push(0xB, LoggedOp::Access(op(8, 0x200, compute))).unwrap();
            g1.wait();
        });
        gate.wait();
        worker.join().unwrap();
        let sampled = Access::Native(NativeAccess::Sampled);
        logs.lock().unwrap().push(0xA, LoggedOp::Access(op(0, 0x100, sampled))).unwrap();
        let taken = logs.lock().unwrap().take_all();
        assert_eq!(taken.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![0xA, 0xB], "creation order");
        assert_eq!(accesses(&taken[0].1), vec![op(0, 0x100, sampled)]);
        let b = accesses(&taken[1].1);
        assert_eq!(b.iter().map(|a| a.key).collect::<Vec<_>>(), vec![0x100, 0x200], "log order");
        assert!(b.iter().all(|a| matches!(a.access, Access::Engine(e) if e.pipe == crate::resource_access::Pipe::Compute)));
        // Replaying a restored log keeps old declarations ahead of new ones.
        let mut again = WorkerLogs::default();
        again.push(0xB, LoggedOp::Access(op(8, 0x300, compute))).unwrap();
        again.restore(taken);
        let replay = again.take_all();
        let keys: Vec<u64> = replay.iter().flat_map(|(_, l)| accesses(l)).map(|a| a.key).collect();
        assert_eq!(keys, vec![0x100, 0x200, 0x300, 0x100]);
    }

    #[test]
    fn logs_are_bounded() {
        let mut logs = WorkerLogs::default();
        for _ in 0..MAX_LOG_OPS {
            logs.push(1, LoggedOp::Barrier(BarrierPlan::MEMORY)).unwrap();
        }
        assert!(logs.push(1, LoggedOp::Barrier(BarrierPlan::MEMORY)).is_err());
        let mut many = WorkerLogs::default();
        for k in 0..MAX_LOGS as u64 {
            many.push(k, LoggedOp::Barrier(BarrierPlan::MEMORY)).unwrap();
        }
        assert!(many.push(9999, LoggedOp::Barrier(BarrierPlan::MEMORY)).is_err());
    }

    fn gate(func: u8, reference: u64) -> HostGate {
        HostGate { site: 0x265d2c, address: 0x1000, wide: false, func, reference, mask: 0xffff_ffff }
    }

    #[test]
    fn gate_waits_for_cpu_label_then_passes() {
        let value = Cell::new(0x1000u64);
        let reads = Cell::new(0u32);
        let start = Instant::now();
        let outcome = evaluate_gates(
            &[gate(5, 0x1160)],
            Duration::from_secs(5),
            &|_| {
                reads.set(reads.get() + 1);
                if reads.get() == 3 {
                    value.set(0x1160);
                }
                value.get()
            },
            &mut |_| {},
            &|| start.elapsed(),
        );
        assert_eq!(outcome, GateOutcome::Satisfied);
        assert_eq!(reads.get(), 3);
    }

    #[test]
    fn gate_times_out_with_diagnostics() {
        let ticks = Cell::new(0u64);
        let outcome = evaluate_gates(
            &[gate(5, 0x1161)],
            Duration::from_millis(10),
            &|_| 0,
            &mut |_| ticks.set(ticks.get() + 1),
            &|| Duration::from_millis(ticks.get()),
        );
        assert_eq!(outcome, GateOutcome::TimedOut { site: 0x265d2c, address: 0x1000, last: 0 });
    }

    #[test]
    fn monotonic_set_is_exactly_always_ge_gt() {
        for f in 0..=6u8 {
            assert_eq!(monotonic_func(f), matches!(f, 0 | 5 | 6));
        }
        // 32-bit gate masks the high half off.
        assert!(gate(5, 0x1160).satisfied_by(0xdead_0000_0000_1160));
    }

    #[test]
    fn acb_switch_defaults_stock_and_flips() {
        set_acb_native(false);
        assert!(!acb_native());
        set_acb_native(true);
        assert!(acb_native());
        set_acb_native(false);
    }
}
