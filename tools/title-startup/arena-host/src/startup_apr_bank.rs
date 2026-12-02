//! Native app-startup command lanes (retail producer at ELF 0x06F65748).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::task::Poll;
use std::thread::{self, ThreadId};

use crate::streaming_memory::{
    Access, MemoryError, NativeGpuBinding, RangeRequest, Reservation, StreamingMemory,
};

const MIN_LANES: usize = 2;
const MAX_LANES: usize = 16;
pub(crate) const MAX_OPERATIONS: usize = 0xfff;
static LAST_BANK_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BankError {
    OutOfMetadata,
    SerialExhausted,
    Full,
    Busy,
    StaleLane,
    WrongReceipt,
    OperationsFull,
    InvalidBytes,
    Empty,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackingError {
    Bank(BankError),
    Memory(MemoryError),
    Cancel {
        publish: MemoryError,
        cancel: MemoryError,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdmissionError<E> {
    Bank(BankError),
    Register(E),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaneToken {
    bank: u64,
    index: usize,
    serial: u64,
}

impl LaneToken {
    pub fn serial(self) -> u64 {
        self.serial
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationKey {
    lane: LaneToken,
    attempt: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationFailure(pub u32);

/// Completion of accepted work in the native platform owner.
///
/// # Safety
/// An implementation must refer to the specific real operation registered
/// for its receipt, including any producer dependencies. Ready must mean
/// the operation is terminal and all resource accesses have ceased. Success
/// also requires that its destination/results are published to the consumer.
/// The platform owner must retain live resources through actual completion
/// even if this observer is dropped. Polling must be nonblocking. Polling
/// and dropping the observer must not panic.
pub unsafe trait CompletionDependency: Send {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>>;
}

pub struct OperationReceipt {
    key: OperationKey,
    completion: Completion,
}

impl OperationReceipt {
    /// Bind an accepted native operation to this exact admission key. Its
    /// completion dependency must describe the real work for the key.
    ///
    /// # Safety
    /// The caller must bind the operation only once and preserve the
    /// dependency contract of the platform owner.
    pub unsafe fn registered(key: OperationKey, dependency: Box<dyn CompletionDependency>) -> Self {
        Self {
            key,
            completion: Completion::Tracked {
                dependency,
                terminal: None,
            },
        }
    }
}

enum Completion {
    CpuBackingPublished,
    ReceivedPublication(Result<(), OperationFailure>),
    Tracked {
        dependency: Box<dyn CompletionDependency>,
        terminal: Option<Result<(), OperationFailure>>,
    },
}

impl Completion {
    fn poll(&mut self) -> Poll<Result<(), OperationFailure>> {
        match self {
            Self::CpuBackingPublished => Poll::Ready(Ok(())),
            Self::ReceivedPublication(result) => Poll::Ready(*result),
            Self::Tracked {
                dependency,
                terminal,
            } => {
                if let Some(result) = *terminal {
                    return Poll::Ready(result);
                }
                let result = dependency.poll_completion();
                if let Poll::Ready(status) = result {
                    *terminal = Some(status);
                }
                result
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RetiredLane {
    pub serial: u64,
    pub bytes: u64,
    pub operations: usize,
    pub result: Result<(), OperationFailure>,
}

#[derive(Default, Debug)]
pub(crate) struct BankProgress {
    epoch: Mutex<u64>,
    changed: Condvar,
    source_failed: AtomicBool,
}

impl BankProgress {
    pub(crate) fn snapshot(&self) -> u64 {
        *self.epoch.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub(crate) fn notify(&self) {
        let mut epoch = self.epoch.lock().unwrap_or_else(|error| error.into_inner());
        *epoch = epoch.wrapping_add(1);
        self.changed.notify_all();
    }

    pub(crate) fn wait(&self, before: u64) {
        let epoch = self.epoch.lock().unwrap_or_else(|error| error.into_inner());
        drop(self.changed.wait_while(epoch, |epoch| *epoch == before));
    }

    pub(crate) fn source_failed(&self) -> bool {
        self.source_failed.load(Ordering::Acquire)
    }

    /// The completion source failed without proof that its requests retired.
    /// Wake waiters so they can fail without recycling the affected lanes.
    pub(crate) fn fail_source(&self) {
        self.source_failed.store(true, Ordering::Release);
        self.notify();
    }
}

struct Lane {
    serial: u64,
    producer: Option<ThreadId>,
    admission_attempt: u64,
    bytes: u64,
    receipts: Vec<OperationReceipt>,
}

impl Lane {
    fn allocate() -> Result<Self, BankError> {
        let mut receipts = Vec::new();
        receipts
            .try_reserve_exact(MAX_OPERATIONS)
            .map_err(|_| BankError::OutOfMetadata)?;
        Ok(Self {
            serial: 0,
            producer: None,
            admission_attempt: 0,
            bytes: 0,
            receipts,
        })
    }
}

pub struct StartupAprBank {
    id: u64,
    lanes: Vec<Lane>,
    active: Option<LaneToken>,
    next_lane: usize,
    in_flight: VecDeque<usize>,
    in_flight_bytes: u64,
    issued_serial: u64,
    completed_serial: u64,
    progress: Arc<BankProgress>,
}

impl StartupAprBank {
    pub fn initialize() -> Result<Self, BankError> {
        Self::initialize_with(Lane::allocate)
    }

    fn initialize_with(
        mut allocate: impl FnMut() -> Result<Lane, BankError>,
    ) -> Result<Self, BankError> {
        let mut lanes = Vec::new();
        let mut in_flight = VecDeque::new();
        lanes
            .try_reserve_exact(MAX_LANES)
            .map_err(|_| BankError::OutOfMetadata)?;
        in_flight
            .try_reserve_exact(MAX_LANES)
            .map_err(|_| BankError::OutOfMetadata)?;
        for _ in 0..MAX_LANES {
            match allocate() {
                Ok(lane) => lanes.push(lane),
                Err(BankError::OutOfMetadata) if lanes.len() >= MIN_LANES => break,
                Err(error) => return Err(error),
            }
        }
        let id = LAST_BANK_ID
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| BankError::SerialExhausted)?
            + 1;
        Ok(Self {
            id,
            lanes,
            active: None,
            next_lane: 0,
            in_flight,
            in_flight_bytes: 0,
            issued_serial: 0,
            completed_serial: 0,
            progress: Arc::new(BankProgress::default()),
        })
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn available_count(&self) -> usize {
        self.lanes.len() - self.in_flight.len() - usize::from(self.active.is_some())
    }

    pub fn in_flight_count(&self) -> usize {
        self.in_flight.len()
    }

    pub fn in_flight_bytes(&self) -> u64 {
        self.in_flight_bytes
    }

    /// Latest retired submission. Canceled empty admissions have no work to retire.
    pub fn completed_serial(&self) -> u64 {
        self.completed_serial
    }

    pub(crate) fn identity(&self) -> u64 {
        self.id
    }

    pub(crate) fn progress(&self) -> Arc<BankProgress> {
        Arc::clone(&self.progress)
    }

    /// Advance the shared FIFO through this serial. Front ends keep their
    /// own destinations, errors and byte charges until they consume them.
    pub(crate) fn advance_completed_through(&mut self, serial: u64) -> bool {
        while let Some(&next) = self.in_flight.front() {
            if self.lanes[next].serial > serial || self.retire_completed().is_none() {
                break;
            }
        }
        self.completed_serial >= serial
    }

    pub(crate) fn head_needs_current_producer(&self) -> bool {
        self.in_flight
            .front()
            .is_some_and(|&index| self.lanes[index].producer == Some(thread::current().id()))
    }

    pub(crate) fn active_is_current_producer(&self) -> bool {
        self.active
            .is_some_and(|lane| self.lanes[lane.index].producer == Some(thread::current().id()))
    }

    /// Reclaim terminal predecessors only when a free lane is needed.
    pub(crate) fn reserve_shared_lane(&mut self) -> Result<LaneToken, BankError> {
        if self.active.is_none() && self.in_flight.len() == self.lanes.len() {
            self.retire_completed();
        }
        self.reserve_lane()
    }

    pub fn reserve_lane(&mut self) -> Result<LaneToken, BankError> {
        if self.active.is_some() {
            return Err(BankError::Busy);
        }
        // Only a prefix of submissions can retire, so the cyclic next lane
        // is free whenever the bank has any capacity.
        if self.in_flight.len() == self.lanes.len() {
            return Err(BankError::Full);
        }
        let serial = self
            .issued_serial
            .checked_add(1)
            .ok_or(BankError::SerialExhausted)?;
        let token = LaneToken {
            bank: self.id,
            index: self.next_lane,
            serial,
        };
        self.issued_serial = serial;
        self.lanes[token.index].serial = serial;
        self.lanes[token.index].producer = Some(thread::current().id());
        self.lanes[token.index].admission_attempt = 0;
        self.active = Some(token);
        Ok(token)
    }

    /// Validate capacity before invoking the platform registrar. The registrar
    /// must return a receipt for accepted work or unwind registration on error.
    /// Success retains the receipt through FIFO retirement.
    pub fn admit_operation<T, E>(
        &mut self,
        token: LaneToken,
        bytes: u64,
        register: impl FnOnce(OperationKey) -> Result<(OperationReceipt, T), E>,
    ) -> Result<T, AdmissionError<E>> {
        if self.active != Some(token) {
            return Err(AdmissionError::Bank(BankError::StaleLane));
        }
        let lane = &mut self.lanes[token.index];
        if lane.receipts.len() == MAX_OPERATIONS {
            return Err(AdmissionError::Bank(BankError::OperationsFull));
        }
        let lane_bytes = lane
            .bytes
            .checked_add(bytes)
            .filter(|&total| bytes != 0 && self.in_flight_bytes.checked_add(total).is_some())
            .ok_or(AdmissionError::Bank(BankError::InvalidBytes))?;
        lane.admission_attempt = lane
            .admission_attempt
            .checked_add(1)
            .ok_or(AdmissionError::Bank(BankError::SerialExhausted))?;
        let key = OperationKey {
            lane: token,
            attempt: lane.admission_attempt,
        };
        let (receipt, value) = register(key).map_err(AdmissionError::Register)?;
        if receipt.key != key {
            return Err(AdmissionError::Bank(BankError::WrongReceipt));
        }
        lane.bytes = lane_bytes;
        lane.receipts.push(receipt);
        Ok(value)
    }

    pub fn cancel_empty(&mut self, token: LaneToken) -> Result<(), BankError> {
        if self.active != Some(token) {
            return Err(BankError::StaleLane);
        }
        if !self.lanes[token.index].receipts.is_empty() {
            return Err(BankError::Busy);
        }
        self.lanes[token.index].serial = 0;
        self.lanes[token.index].producer = None;
        self.active = None;
        self.progress.notify();
        Ok(())
    }

    /// Seal the lane after the front end has accepted its operations.
    pub fn submit(&mut self, token: LaneToken) -> Result<(), BankError> {
        if self.active != Some(token) {
            return Err(BankError::StaleLane);
        }
        if self.lanes[token.index].receipts.is_empty() {
            return Err(BankError::Empty);
        }
        self.enqueue(token);
        Ok(())
    }

    fn enqueue(&mut self, token: LaneToken) {
        self.in_flight_bytes += self.lanes[token.index].bytes;
        self.in_flight.push_back(token.index);
        self.next_lane = (token.index + 1) % self.lanes.len();
        self.active = None;
        self.progress.notify();
    }

    /// Retire the head only once all its accepted operations are terminal.
    /// A terminal failure advances FIFO and is returned to the producer.
    pub fn retire_completed(&mut self) -> Option<RetiredLane> {
        let index = *self.in_flight.front()?;
        let lane = &mut self.lanes[index];
        let mut all_terminal = true;
        let mut result = Ok(());
        for receipt in &mut lane.receipts {
            match receipt.completion.poll() {
                Poll::Pending => all_terminal = false,
                Poll::Ready(status) => result = result.and(status),
            }
        }
        if !all_terminal {
            return None;
        }
        let retired = RetiredLane {
            serial: lane.serial,
            bytes: std::mem::take(&mut lane.bytes),
            operations: lane.receipts.len(),
            result,
        };
        lane.serial = 0;
        lane.producer = None;
        lane.receipts.clear();
        self.in_flight.pop_front();
        self.in_flight_bytes -= retired.bytes;
        self.completed_serial = retired.serial;
        self.progress.notify();
        Some(retired)
    }

    /// Publish an already reaped synchronous read on the startup worker.
    /// Registration runs only after admission has validated the byte charge.
    pub fn publish_received<E>(
        &mut self,
        bytes: u64,
        publish: impl FnOnce() -> Result<(), E>,
    ) -> Result<RetiredLane, AdmissionError<E>> {
        if !self.in_flight.is_empty() {
            return Err(AdmissionError::Bank(BankError::Busy));
        }
        let token = self.reserve_lane().map_err(AdmissionError::Bank)?;
        let outcome = self.admit_operation(token, bytes, |key| {
            let result = publish();
            let status = result.as_ref().map(|_| ()).map_err(|_| OperationFailure(1));
            let receipt = OperationReceipt {
                key,
                completion: Completion::ReceivedPublication(status),
            };
            Ok((receipt, result))
        });
        match outcome {
            Ok(result) => {
                self.enqueue(token);
                let retired = self
                    .retire_completed()
                    .expect("synchronous receipt at FIFO head");
                result.map_err(AdmissionError::Register)?;
                Ok(retired)
            }
            Err(error) => {
                self.cancel_empty(token).map_err(AdmissionError::Bank)?;
                Err(error)
            }
        }
    }

    /// First streaming-slab handoff. This entry point needs an idle bank so
    /// the synchronous producer can return after its own FIFO retirement.
    /// The streaming owner retains the published reservation for title use.
    pub fn reserve_cpu_backing<B: NativeGpuBinding>(
        &mut self,
        owner: &mut StreamingMemory<B>,
        request: RangeRequest,
    ) -> Result<Reservation, BackingError> {
        if request.access != Access::Cpu {
            return Err(BackingError::Memory(MemoryError::WrongAccess));
        }
        if !self.in_flight.is_empty() {
            return Err(BackingError::Bank(BankError::Busy));
        }
        let token = self.reserve_lane().map_err(BackingError::Bank)?;
        let outcome = self.admit_operation(token, request.bytes, |key| {
            let reservation = owner.reserve(request).map_err(BackingError::Memory)?;
            if let Err(publish) = owner.publish_cpu(reservation.id) {
                owner
                    .cancel(reservation.id)
                    .map_err(|cancel| BackingError::Cancel { publish, cancel })?;
                return Err(BackingError::Memory(publish));
            }
            // publish_cpu has committed real CPU storage, synchronously.
            let receipt = OperationReceipt {
                key,
                completion: Completion::CpuBackingPublished,
            };
            Ok((receipt, reservation))
        });
        match outcome {
            Ok(reservation) => {
                self.enqueue(token);
                self.retire_completed()
                    .expect("synchronous backing receipt at the FIFO head");
                Ok(reservation)
            }
            Err(error) => {
                self.cancel_empty(token).map_err(BackingError::Bank)?;
                Err(match error {
                    AdmissionError::Bank(error) => BackingError::Bank(error),
                    AdmissionError::Register(error) => error,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming_memory::{PAGE_BYTES, StartupStreamingMemory};
    use std::cell::Cell;
    use std::sync::{Arc, Mutex};

    struct FrontendCompletion(Arc<Mutex<Poll<Result<(), OperationFailure>>>>);

    // Test frontend owns the shared completion cell outside the observer.
    unsafe impl CompletionDependency for FrontendCompletion {
        fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
            *self.0.lock().unwrap()
        }
    }

    fn admit(
        bank: &mut StartupAprBank,
        lane: LaneToken,
        bytes: u64,
        state: &Arc<Mutex<Poll<Result<(), OperationFailure>>>>,
    ) {
        bank.admit_operation(lane, bytes, |key| {
            let dependency = Box::new(FrontendCompletion(Arc::clone(state)));
            Ok::<_, ()>((unsafe { OperationReceipt::registered(key, dependency) }, ()))
        })
        .unwrap();
    }

    fn limited_bank(limit: usize) -> Result<StartupAprBank, BankError> {
        let mut remaining = limit;
        StartupAprBank::initialize_with(|| {
            remaining = remaining.checked_sub(1).ok_or(BankError::OutOfMetadata)?;
            Lane::allocate()
        })
    }

    #[test]
    fn initialization_enforces_floor_and_ceiling() {
        assert!(matches!(limited_bank(0), Err(BankError::OutOfMetadata)));
        assert!(matches!(limited_bank(1), Err(BankError::OutOfMetadata)));
        assert_eq!(limited_bank(2).unwrap().lane_count(), 2);
        assert_eq!(limited_bank(15).unwrap().lane_count(), 15);
        assert_eq!(limited_bank(17).unwrap().lane_count(), 16);
    }

    #[test]
    fn later_completion_waits_for_the_head_and_all_its_operations() {
        let mut bank = limited_bank(2).unwrap();
        let pending = Arc::new(Mutex::new(Poll::Pending));
        let failed = Arc::new(Mutex::new(Poll::Ready(Err(OperationFailure(42)))));
        let ready = Arc::new(Mutex::new(Poll::Ready(Ok(()))));

        let first = bank.reserve_lane().unwrap();
        admit(&mut bank, first, 11, &failed);
        admit(&mut bank, first, 12, &pending);
        assert_eq!(bank.cancel_empty(first), Err(BankError::Busy));
        bank.submit(first).unwrap();

        let second = bank.reserve_lane().unwrap();
        admit(&mut bank, second, 24, &ready);
        bank.submit(second).unwrap();
        assert_eq!(bank.submit(second), Err(BankError::StaleLane));
        assert_eq!(bank.reserve_lane(), Err(BankError::Full));
        assert_eq!(bank.retire_completed(), None);
        assert_eq!(bank.completed_serial(), 0);
        assert_eq!(bank.in_flight_bytes(), 47);

        *pending.lock().unwrap() = Poll::Ready(Ok(()));
        assert_eq!(
            bank.retire_completed(),
            Some(RetiredLane {
                serial: 1,
                bytes: 23,
                operations: 2,
                result: Err(OperationFailure(42))
            })
        );
        assert_eq!(bank.completed_serial(), 1);
        assert_eq!(bank.in_flight_bytes(), 24);
        let reused = bank.reserve_lane().unwrap();
        assert_eq!(reused.index, first.index);
        assert_eq!(bank.submit(first), Err(BankError::StaleLane));
        assert_eq!(
            bank.retire_completed(),
            Some(RetiredLane {
                serial: 2,
                bytes: 24,
                operations: 1,
                result: Ok(())
            })
        );
        bank.cancel_empty(reused).unwrap();
        assert_eq!(bank.available_count(), 2);
    }

    #[test]
    fn duplicate_and_stale_receipts_cannot_submit_work() {
        let mut bank = limited_bank(2).unwrap();
        let lane = bank.reserve_lane().unwrap();
        let seen = Cell::new(None);
        let rejected = bank.admit_operation(lane, 1, |key| {
            seen.set(Some(key));
            Err::<(OperationReceipt, ()), _>(7)
        });
        assert_eq!(rejected, Err(AdmissionError::Register(7)));
        let obsolete = seen.get().unwrap();
        let receipt = |key| {
            Ok::<_, ()>((
                OperationReceipt {
                    key,
                    completion: Completion::CpuBackingPublished,
                },
                (),
            ))
        };
        assert_eq!(
            bank.admit_operation(lane, 1, |_| receipt(obsolete)),
            Err(AdmissionError::Bank(BankError::WrongReceipt))
        );
        assert_eq!(bank.submit(lane), Err(BankError::Empty));
        bank.admit_operation(lane, 1, |key| {
            seen.set(Some(key));
            receipt(key)
        })
        .unwrap();
        let used = seen.get().unwrap();
        assert_eq!(
            bank.admit_operation(lane, 1, |_| receipt(used)),
            Err(AdmissionError::Bank(BankError::WrongReceipt))
        );
        bank.submit(lane).unwrap();
        assert_eq!(bank.retire_completed().unwrap().operations, 1);
        let mut foreign_bank = limited_bank(2).unwrap();
        let foreign_lane = foreign_bank.reserve_lane().unwrap();
        assert_eq!(
            foreign_bank.admit_operation(foreign_lane, 1, |_| receipt(used)),
            Err(AdmissionError::Bank(BankError::WrongReceipt))
        );
    }

    #[test]
    fn admission_rejects_bad_accounting_and_capacity_before_registration() {
        let mut bank = limited_bank(2).unwrap();
        let receipt = |key| {
            Ok::<_, ()>((
                OperationReceipt {
                    key,
                    completion: Completion::CpuBackingPublished,
                },
                (),
            ))
        };
        let unreachable_registration = |_| -> Result<(OperationReceipt, ()), ()> {
            panic!("invalid admission reached the registrar");
        };
        let lane = bank.reserve_lane().unwrap();
        assert_eq!(
            bank.admit_operation(lane, 0, unreachable_registration),
            Err(AdmissionError::Bank(BankError::InvalidBytes))
        );
        bank.admit_operation(lane, u64::MAX, receipt).unwrap();
        assert_eq!(
            bank.admit_operation(lane, 1, unreachable_registration),
            Err(AdmissionError::Bank(BankError::InvalidBytes))
        );
        bank.submit(lane).unwrap();
        let second = bank.reserve_lane().unwrap();
        assert_eq!(
            bank.admit_operation(second, 1, unreachable_registration),
            Err(AdmissionError::Bank(BankError::InvalidBytes))
        );
        bank.retire_completed().unwrap();
        for _ in 0..MAX_OPERATIONS {
            bank.admit_operation(second, 1, receipt).unwrap();
        }
        assert_eq!(
            bank.admit_operation(second, 1, unreachable_registration),
            Err(AdmissionError::Bank(BankError::OperationsFull))
        );
        bank.submit(second).unwrap();
        assert_eq!(
            bank.retire_completed().unwrap().bytes,
            MAX_OPERATIONS as u64
        );
    }

    enum NoGpu {}

    // This test owner has no GPU bindings.
    unsafe impl NativeGpuBinding for NoGpu {
        fn bound_bytes(&self) -> u64 {
            match *self {}
        }
    }

    #[test]
    fn backing_failure_cancels_the_owner_reservation_and_empty_lane() {
        let mut startup = StartupStreamingMemory::<NoGpu>::new();
        startup.initialize(PAGE_BYTES).unwrap();
        let owner = startup.owner_mut().unwrap();
        let mut bank = StartupAprBank::initialize().unwrap();
        let request = RangeRequest {
            bytes: PAGE_BYTES * 2,
            alignment: PAGE_BYTES,
            access: Access::Cpu,
        };
        assert_eq!(
            bank.reserve_cpu_backing(owner, request),
            Err(BackingError::Memory(MemoryError::BudgetExceeded))
        );
        assert!(owner.is_drained());
        assert_eq!(bank.available_count(), bank.lane_count());
        assert_eq!(bank.completed_serial(), 0);
        assert_eq!(bank.in_flight_bytes(), 0);

        let reservation = bank
            .reserve_cpu_backing(
                owner,
                RangeRequest {
                    bytes: PAGE_BYTES,
                    ..request
                },
            )
            .unwrap();
        assert_eq!(reservation.offset, 0);
        assert_eq!(
            owner.cpu_bytes(reservation.id).unwrap().len(),
            PAGE_BYTES as usize
        );
        assert_eq!(bank.completed_serial(), 2);
        assert_eq!(bank.in_flight_count(), 0);
        unsafe {
            // This test does not hand the CPU address to other consumers.
            owner.retire(reservation.id, Default::default()).unwrap();
            owner.collect_completed(Default::default()).unwrap();
        }
        assert!(owner.is_drained());
    }

    #[test]
    fn release_unborrowed_backing_returns_the_range_and_its_budget() {
        let mut startup = StartupStreamingMemory::<NoGpu>::new();
        startup.initialize(PAGE_BYTES).unwrap();
        let owner = startup.owner_mut().unwrap();
        let mut bank = StartupAprBank::initialize().unwrap();
        let request = RangeRequest {
            bytes: PAGE_BYTES,
            alignment: PAGE_BYTES,
            access: Access::Cpu,
        };
        let first = bank.reserve_cpu_backing(owner, request).unwrap();
        assert_eq!(owner.backed_bytes(), PAGE_BYTES);
        // The bank has completed and the test never exports the address.
        unsafe { owner.release_unborrowed_cpu(first) }.unwrap();
        assert_eq!(owner.backed_bytes(), 0);
        assert_eq!(
            owner.cpu_bytes(first.id),
            Err(MemoryError::UnknownAllocation)
        );
        let second = bank.reserve_cpu_backing(owner, request).unwrap();
        assert_eq!(second.offset, first.offset);
        assert_ne!(second.id, first.id);
        assert_eq!(
            unsafe { owner.release_unborrowed_cpu(first) },
            Err(MemoryError::UnknownAllocation)
        );
        assert_eq!(owner.backed_bytes(), PAGE_BYTES);
        unsafe { owner.release_unborrowed_cpu(second) }.unwrap();
    }
}
