//! Engine streaming memory. Every CPU backing lives inside one process-wide
//! reserved window: host address = window base + logical offset. The window
//! is the native counterpart of the console AMPR range that the title tests
//! with `[RendererAmprOwnerRangeBase, + LOGICAL_BYTES)`. Logical offsets have
//! no relationship to Vulkan device addresses.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

pub use sv_core::PAGE_BYTES;
pub const LOGICAL_BYTES: u64 = 0x617000000;
pub const RETAIL_CONTRIBUTION_BYTES: u64 = 0x185c00000;
pub const INIT_OK: u32 = 0;
pub const INIT_PANICKED: u32 = u32::MAX;
/// Largest alignment `reserve` can grant inside `[0, LOGICAL_BYTES)`. The
/// window base is aligned to it so `base + offset` keeps every requested
/// alignment as a host address, not only as a logical offset.
pub const WINDOW_ALIGNMENT: u64 = 1 << (63 - LOGICAL_BYTES.leading_zeros());

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_DECOMMIT: u32 = 0x4000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READWRITE: u32 = 0x04;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualAlloc(address: *mut c_void, bytes: usize, kind: u32, protect: u32) -> *mut c_void;
    fn VirtualFree(address: *mut c_void, bytes: usize, kind: u32) -> i32;
    fn GetLastError() -> u32;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InitError {
    AlreadyInitialized,
    InvalidBudget,
    /// The process window could not be reserved (Windows error code).
    WindowReservation(u32),
}

impl InitError {
    /// Native status for the stage export. 3 is the export's own
    /// prerequisite failure; every value here is nonzero.
    pub fn status(self) -> u32 {
        match self {
            Self::AlreadyInitialized => 1,
            Self::InvalidBudget => 2,
            Self::WindowReservation(_) => 4,
        }
    }
}

/// Register one owner at the title stage. The caller serializes initialization
/// and keeps this slot for the lifetime of the title runtime.
pub struct StartupStreamingMemory<B> {
    owner: Option<StreamingMemory<B>>,
}

impl<B: NativeGpuBinding> StartupStreamingMemory<B> {
    pub const fn new() -> Self {
        Self { owner: None }
    }

    pub fn initialize(&mut self, budget_bytes: u64) -> Result<(), InitError> {
        if self.owner.is_some() {
            return Err(InitError::AlreadyInitialized);
        }
        if !(PAGE_BYTES..=LOGICAL_BYTES).contains(&budget_bytes) {
            return Err(InitError::InvalidBudget);
        }
        let window = Window::reserve().map_err(InitError::WindowReservation)?;
        self.owner = Some(StreamingMemory {
            window,
            entries: Vec::new(),
            next_id: 0,
            budget_bytes,
            backed_bytes: 0,
            completed: Completion::default(),
        });
        Ok(())
    }

    pub fn owner_mut(&mut self) -> Option<&mut StreamingMemory<B>> {
        self.owner.as_mut()
    }

    /// Host address of logical offset 0, once initialized. The title's AMPR
    /// range is `[range_base, range_base + LOGICAL_BYTES)`.
    pub fn range_base(&self) -> Option<u64> {
        self.owner.as_ref().map(StreamingMemory::range_base)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    Cpu,
    GpuOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RangeRequest {
    pub bytes: u64,
    pub alignment: u64,
    pub access: Access,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AllocationId(u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reservation {
    pub id: AllocationId,
    pub offset: u64,
    pub requested_bytes: u64,
    pub span_bytes: u64,
    pub access: Access,
}

/// Retire only when both the asset-I/O and GPU work can no longer touch the
/// backing. Zero denotes no outstanding work in that domain.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Completion {
    pub io: u64,
    pub gpu: u64,
}

impl Completion {
    fn covers(self, required: Self) -> bool {
        self.io >= required.io && self.gpu >= required.gpu
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryError {
    InvalidRequest,
    NoLogicalSpace,
    OutOfMetadata,
    IdExhausted,
    UnknownAllocation,
    WrongAccess,
    InvalidState,
    InvalidBinding,
    BudgetExceeded,
    Host(u32),
    CompletionRegressed,
}

/// Ownership of a bound native resource on the streaming renderer's device.
///
/// # Safety
/// Implementors must own or retain a live bound resource, report its usable
/// range, and keep it valid until drop. The implementation and device owner
/// must agree on device identity and synchronization. Drop must not panic.
pub unsafe trait NativeGpuBinding: Send {
    fn bound_bytes(&self) -> u64;
}

// GPU allocation is unavailable during the bounded initialization. An
// uninhabited binding type cannot publish an unbacked GPU reservation.
unsafe impl NativeGpuBinding for std::convert::Infallible {
    fn bound_bytes(&self) -> u64 {
        match *self {}
    }
}

pub struct StreamingMemory<B> {
    window: Window,
    entries: Vec<Entry<B>>,
    next_id: u64,
    budget_bytes: u64,
    backed_bytes: u64,
    completed: Completion,
}

struct Entry<B> {
    reservation: Reservation,
    alignment: u64,
    state: State<B>,
}

enum State<B> {
    Reserved,
    Published(Backing<B>),
    Retiring(Backing<B>, Completion),
}

enum Backing<B> {
    Cpu(CpuBacking),
    Gpu(B),
}

impl<B: NativeGpuBinding> StreamingMemory<B> {
    pub fn budget_bytes(&self) -> u64 {
        self.budget_bytes
    }

    pub fn backed_bytes(&self) -> u64 {
        self.backed_bytes
    }

    /// Host address of logical offset 0.
    pub fn range_base(&self) -> u64 {
        self.window.base()
    }

    /// Range classification as the title performs it: half-open window.
    pub fn contains(&self, address: u64) -> bool {
        address
            .checked_sub(self.range_base())
            .is_some_and(|offset| offset < LOGICAL_BYTES)
    }

    pub fn reserve(&mut self, request: RangeRequest) -> Result<Reservation, MemoryError> {
        if request.bytes == 0
            || !request.alignment.is_power_of_two()
            || request.alignment > LOGICAL_BYTES
        {
            return Err(MemoryError::InvalidRequest);
        }
        let span_bytes = align_up(request.bytes, PAGE_BYTES).ok_or(MemoryError::InvalidRequest)?;
        let alignment = request.alignment.max(PAGE_BYTES);
        let (index, offset) = self.first_fit(span_bytes, alignment)?;
        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or(MemoryError::IdExhausted)?;
        self.entries
            .try_reserve(1)
            .map_err(|_| MemoryError::OutOfMetadata)?;
        let reservation = Reservation {
            id: AllocationId(next_id),
            offset,
            requested_bytes: request.bytes,
            span_bytes,
            access: request.access,
        };
        self.entries.insert(
            index,
            Entry {
                reservation,
                alignment,
                state: State::Reserved,
            },
        );
        self.next_id = next_id;
        Ok(reservation)
    }

    fn first_fit(&self, bytes: u64, alignment: u64) -> Result<(usize, u64), MemoryError> {
        let mut end = 0;
        for (index, entry) in self.entries.iter().enumerate() {
            let offset = align_up(end, alignment).ok_or(MemoryError::NoLogicalSpace)?;
            if fits(offset, bytes, entry.reservation.offset) {
                return Ok((index, offset));
            }
            end = entry.reservation.offset + entry.reservation.span_bytes;
        }
        let offset = align_up(end, alignment).ok_or(MemoryError::NoLogicalSpace)?;
        if fits(offset, bytes, LOGICAL_BYTES) {
            return Ok((self.entries.len(), offset));
        }
        Err(MemoryError::NoLogicalSpace)
    }

    pub fn publish_cpu(&mut self, id: AllocationId) -> Result<(), MemoryError> {
        let index = self.pending_index(id, Access::Cpu)?;
        let entry = &self.entries[index];
        let charged = self.check_budget(entry.reservation.span_bytes)?;
        let backing = CpuBacking::commit(&self.window, entry.reservation, entry.alignment)?;
        self.entries[index].state = State::Published(Backing::Cpu(backing));
        self.backed_bytes = charged;
        Ok(())
    }

    /// Publish only once the renderer has bound storage for the reservation.
    /// The caller retains the binding on failure and may retry or cancel.
    pub fn publish_gpu(&mut self, id: AllocationId, binding: B) -> Result<(), (MemoryError, B)> {
        let result = (|| {
            let index = self.pending_index(id, Access::GpuOnly)?;
            let reservation = self.entries[index].reservation;
            if binding.bound_bytes() < reservation.requested_bytes {
                return Err(MemoryError::InvalidBinding);
            }
            Ok((index, self.check_budget(reservation.span_bytes)?))
        })();
        let (index, charged) = match result {
            Ok(publish) => publish,
            Err(error) => return Err((error, binding)),
        };
        self.entries[index].state = State::Published(Backing::Gpu(binding));
        self.backed_bytes = charged;
        Ok(())
    }

    pub fn cpu_bytes(&self, id: AllocationId) -> Result<&[u8], MemoryError> {
        let entry = &self.entries[self.index(id)?];
        if entry.reservation.access != Access::Cpu {
            return Err(MemoryError::WrongAccess);
        }
        match &entry.state {
            State::Published(Backing::Cpu(backing)) => Ok(backing.bytes()),
            _ => Err(MemoryError::InvalidState),
        }
    }

    pub fn cpu_bytes_mut(&mut self, id: AllocationId) -> Result<&mut [u8], MemoryError> {
        let index = self.index(id)?;
        let entry = &mut self.entries[index];
        if entry.reservation.access != Access::Cpu {
            return Err(MemoryError::WrongAccess);
        }
        match &mut entry.state {
            State::Published(Backing::Cpu(backing)) => Ok(backing.bytes_mut()),
            _ => Err(MemoryError::InvalidState),
        }
    }

    pub fn gpu_binding(&self, id: AllocationId) -> Result<&B, MemoryError> {
        let entry = &self.entries[self.index(id)?];
        if entry.reservation.access != Access::GpuOnly {
            return Err(MemoryError::WrongAccess);
        }
        match &entry.state {
            State::Published(Backing::Gpu(binding)) => Ok(binding),
            _ => Err(MemoryError::InvalidState),
        }
    }

    pub fn cancel(&mut self, id: AllocationId) -> Result<(), MemoryError> {
        let index = self.index(id)?;
        if !matches!(self.entries[index].state, State::Reserved) {
            return Err(MemoryError::InvalidState);
        }
        self.entries.remove(index);
        Ok(())
    }

    /// Return a CPU range that was never lent to any outside consumer.
    ///
    /// # Safety
    /// No guest pointer, I/O, or GPU operation may reference this range. Use
    /// retire and collect_completed for ranges tracked by external consumers.
    pub unsafe fn release_unborrowed_cpu(
        &mut self,
        reservation: Reservation,
    ) -> Result<(), MemoryError> {
        let index = self.index(reservation.id)?;
        let entry = &mut self.entries[index];
        if entry.reservation != reservation {
            return Err(MemoryError::InvalidRequest);
        }
        let State::Published(Backing::Cpu(backing)) = &mut entry.state else {
            return Err(MemoryError::InvalidState);
        };
        backing.release()?;
        self.entries.remove(index);
        self.backed_bytes -= reservation.span_bytes;
        Ok(())
    }

    /// Withdraw this allocation from CPU/GPU lookup while retaining its
    /// backing and address range for already-issued work.
    ///
    /// # Safety
    /// `after` must cover every external use, including raw CPU pointers
    /// retained by async I/O and GPU addresses recorded in submissions.
    /// New work must stop acquiring references before this call.
    pub unsafe fn retire(
        &mut self,
        id: AllocationId,
        after: Completion,
    ) -> Result<(), MemoryError> {
        let index = self.index(id)?;
        let state = &mut self.entries[index].state;
        if !matches!(state, State::Published(_)) {
            return Err(MemoryError::InvalidState);
        }
        let State::Published(backing) = std::mem::replace(state, State::Reserved) else {
            unreachable!();
        };
        *state = State::Retiring(backing, after);
        Ok(())
    }

    /// Reclaim retired backing and make its logical offsets reusable.
    ///
    /// # Safety
    /// Values must be actual contiguous completed frontiers for their domains.
    /// A later completed job cannot hide an earlier outstanding job.
    pub unsafe fn collect_completed(
        &mut self,
        completed: Completion,
    ) -> Result<usize, MemoryError> {
        if !completed.covers(self.completed) {
            return Err(MemoryError::CompletionRegressed);
        }
        self.completed = completed;
        let mut count = 0;
        self.entries.retain(|entry| {
            if matches!(entry.state, State::Retiring(_, required) if completed.covers(required)) {
                self.backed_bytes -= entry.reservation.span_bytes;
                count += 1;
                false
            } else {
                true
            }
        });
        Ok(count)
    }

    pub fn is_drained(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn completed_frontier(&self) -> Completion {
        self.completed
    }

    fn index(&self, id: AllocationId) -> Result<usize, MemoryError> {
        self.entries
            .iter()
            .position(|entry| entry.reservation.id == id)
            .ok_or(MemoryError::UnknownAllocation)
    }

    fn pending_index(&self, id: AllocationId, access: Access) -> Result<usize, MemoryError> {
        let index = self.index(id)?;
        let entry = &self.entries[index];
        if entry.reservation.access != access {
            return Err(MemoryError::WrongAccess);
        }
        if !matches!(entry.state, State::Reserved) {
            return Err(MemoryError::InvalidState);
        }
        Ok(index)
    }

    fn check_budget(&self, bytes: u64) -> Result<u64, MemoryError> {
        self.backed_bytes
            .checked_add(bytes)
            .filter(|&total| total <= self.budget_bytes)
            .ok_or(MemoryError::BudgetExceeded)
    }
}

impl<B> Drop for StreamingMemory<B> {
    fn drop(&mut self) {
        // A runtime shuts down by retiring and collecting all published
        // backing. If it is abandoned, preserve memory potentially retained
        // by I/O or GPU work, and the window around it, until process exit.
        for entry in self.entries.drain(..) {
            match entry.state {
                State::Reserved => {}
                State::Retiring(backing, after) if self.completed.covers(after) => drop(backing),
                State::Published(backing) | State::Retiring(backing, _) => {
                    std::mem::forget(backing);
                    self.window.retain_for_process = true;
                }
            }
        }
    }
}

fn align_up(value: u64, alignment: u64) -> Option<u64> {
    let mask = alignment - 1;
    value.checked_add(mask).map(|aligned| aligned & !mask)
}

fn fits(offset: u64, bytes: u64, end: u64) -> bool {
    end.checked_sub(offset).is_some_and(|room| bytes <= room)
}

/// One process-wide address reservation covering the whole logical span.
/// MEM_RESERVE costs address space only; slices are committed on publication.
struct Window {
    allocation: NonNull<c_void>,
    base: NonNull<u8>,
    retain_for_process: bool,
}

// The reservation is uniquely owned by its StreamingMemory.
unsafe impl Send for Window {}

impl Window {
    fn reserve() -> Result<Self, u32> {
        // Over-reserve so an interior base aligned to WINDOW_ALIGNMENT exists;
        // the slack stays reserved and is never committed.
        let reserve_bytes = (LOGICAL_BYTES + WINDOW_ALIGNMENT - PAGE_BYTES) as usize;
        let allocation =
            unsafe { VirtualAlloc(ptr::null_mut(), reserve_bytes, MEM_RESERVE, PAGE_NOACCESS) };
        let allocation = NonNull::new(allocation).ok_or_else(|| unsafe { GetLastError() })?;
        let start = allocation.as_ptr() as u64;
        let base = align_up(start, WINDOW_ALIGNMENT).expect("reserved window below u64::MAX");
        debug_assert!(base - start + LOGICAL_BYTES <= reserve_bytes as u64);
        let base = allocation
            .as_ptr()
            .cast::<u8>()
            .wrapping_add((base - start) as usize);
        Ok(Self {
            allocation,
            base: NonNull::new(base).expect("aligned window base is nonnull"),
            retain_for_process: false,
        })
    }

    fn base(&self) -> u64 {
        self.base.as_ptr() as u64
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // The production owner is a process static and never drops. A dropped
        // owner whose backing was abandoned keeps the window reserved.
        if !self.retain_for_process {
            unsafe { VirtualFree(self.allocation.as_ptr(), 0, MEM_RELEASE) };
        }
    }
}

struct CpuBacking {
    address: NonNull<u8>,
    span: usize,
    bytes: usize,
    committed: bool,
}

// The committed slice is uniquely owned. Safe views borrow the owner, and
// external pointer users must honor the retirement contract.
unsafe impl Send for CpuBacking {}

impl CpuBacking {
    fn commit(window: &Window, reservation: Reservation, alignment: u64) -> Result<Self, MemoryError> {
        // `reserve` places every interval on its alignment inside the logical
        // span; the window base is aligned to every grantable alignment.
        assert!(reservation.offset % alignment == 0);
        assert!(
            reservation
                .offset
                .checked_add(reservation.span_bytes)
                .is_some_and(|end| end <= LOGICAL_BYTES)
        );
        let span = reservation.span_bytes as usize;
        let address = window.base.as_ptr().wrapping_add(reservation.offset as usize);
        let committed = unsafe { VirtualAlloc(address.cast(), span, MEM_COMMIT, PAGE_READWRITE) };
        let Some(committed) = NonNull::new(committed.cast::<u8>()) else {
            return Err(last_host_error());
        };
        if committed.as_ptr() != address {
            unsafe { VirtualFree(committed.as_ptr().cast(), span, MEM_DECOMMIT) };
            return Err(MemoryError::InvalidRequest);
        }
        Ok(Self {
            address: committed,
            span,
            bytes: reservation.requested_bytes as usize,
            committed: true,
        })
    }

    fn bytes(&self) -> &[u8] {
        // The aligned slice remains committed for the lifetime of this owner.
        unsafe { std::slice::from_raw_parts(self.address.as_ptr(), self.bytes) }
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        // The mutable owner borrow excludes other safe views.
        unsafe { std::slice::from_raw_parts_mut(self.address.as_ptr(), self.bytes) }
    }

    /// Decommit only this slice; the window stays reserved, so a later
    /// reservation of the same interval commits fresh zeroed pages.
    fn release(&mut self) -> Result<(), MemoryError> {
        if self.committed {
            if unsafe { VirtualFree(self.address.as_ptr().cast(), self.span, MEM_DECOMMIT) } == 0 {
                return Err(last_host_error());
            }
            self.committed = false;
        }
        Ok(())
    }
}

impl Drop for CpuBacking {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

fn last_host_error() -> MemoryError {
    MemoryError::Host(unsafe { GetLastError() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Debug)]
    struct TestBinding {
        bytes: u64,
        drops: Arc<AtomicUsize>,
    }

    // Test double for the lifetime and publication contract only.
    unsafe impl NativeGpuBinding for TestBinding {
        fn bound_bytes(&self) -> u64 {
            self.bytes
        }
    }

    impl Drop for TestBinding {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn startup(budget_bytes: u64) -> StartupStreamingMemory<TestBinding> {
        let mut startup = StartupStreamingMemory::new();
        startup.initialize(budget_bytes).unwrap();
        startup
    }

    fn request(bytes: u64, alignment: u64, access: Access) -> RangeRequest {
        RangeRequest {
            bytes,
            alignment,
            access,
        }
    }

    #[test]
    fn initialization_is_single_use_and_failed_init_can_retry() {
        let mut startup = StartupStreamingMemory::<TestBinding>::new();
        assert_eq!(startup.initialize(0), Err(InitError::InvalidBudget));
        assert_eq!(
            startup.initialize(LOGICAL_BYTES + 1),
            Err(InitError::InvalidBudget)
        );
        assert!(startup.owner_mut().is_none());
        assert_eq!(startup.initialize(RETAIL_CONTRIBUTION_BYTES), Ok(()));
        assert_eq!(
            startup.initialize(PAGE_BYTES),
            Err(InitError::AlreadyInitialized)
        );
        let owner = startup.owner_mut().unwrap();
        assert_eq!(owner.budget_bytes(), RETAIL_CONTRIBUTION_BYTES);
        assert_eq!(owner.backed_bytes(), 0);
        assert_eq!(INIT_OK, 0);
        assert_ne!(INIT_PANICKED, 0);
        assert_ne!(InitError::AlreadyInitialized.status(), 0);
        assert_ne!(InitError::InvalidBudget.status(), 0);
    }

    #[test]
    fn logical_space_can_be_reserved_without_consuming_backing_budget() {
        let mut startup = startup(PAGE_BYTES);
        let owner = startup.owner_mut().unwrap();
        let full = owner
            .reserve(request(LOGICAL_BYTES, PAGE_BYTES, Access::Cpu))
            .unwrap();
        assert_eq!((full.offset, full.span_bytes), (0, LOGICAL_BYTES));
        assert_eq!(owner.backed_bytes(), 0);
        assert_eq!(owner.publish_cpu(full.id), Err(MemoryError::BudgetExceeded));
        assert_eq!(
            owner.reserve(request(1, PAGE_BYTES, Access::Cpu)),
            Err(MemoryError::NoLogicalSpace)
        );
        owner.cancel(full.id).unwrap();
        assert!(owner.is_drained());
    }

    #[test]
    fn first_fit_respects_alignment_fills_holes_and_rejects_bad_requests() {
        let mut startup = startup(PAGE_BYTES);
        let owner = startup.owner_mut().unwrap();
        for (bytes, alignment) in [(0, 1), (1, 0), (1, 3), (u64::MAX, 1), (1, 1 << 63)] {
            assert_eq!(
                owner.reserve(request(bytes, alignment, Access::Cpu)),
                Err(MemoryError::InvalidRequest)
            );
        }
        let low = owner.reserve(request(1, 0x1000, Access::Cpu)).unwrap();
        let high = owner
            .reserve(request(PAGE_BYTES + 1, 0x20_0000, Access::GpuOnly))
            .unwrap();
        let gap = owner.reserve(request(1, PAGE_BYTES, Access::Cpu)).unwrap();
        assert_eq!((low.offset, low.span_bytes), (0, PAGE_BYTES));
        assert_eq!((high.offset, high.span_bytes), (0x20_0000, 2 * PAGE_BYTES));
        assert_eq!(gap.offset, PAGE_BYTES);
        owner.cancel(low.id).unwrap();
        let reused = owner.reserve(request(1, PAGE_BYTES, Access::Cpu)).unwrap();
        assert_eq!(reused.offset, low.offset);
        assert_ne!(reused.id, low.id);
        assert_eq!(owner.cpu_bytes(low.id), Err(MemoryError::UnknownAllocation));
    }

    #[test]
    fn cpu_backing_has_stable_alignment_and_both_completions_gate_reuse() {
        let mut startup = startup(PAGE_BYTES);
        let owner = startup.owner_mut().unwrap();
        let range = owner
            .reserve(request(4097, 0x20_0000, Access::Cpu))
            .unwrap();
        assert_eq!(owner.cpu_bytes(range.id), Err(MemoryError::InvalidState));
        owner.publish_cpu(range.id).unwrap();
        assert_eq!(owner.publish_cpu(range.id), Err(MemoryError::InvalidState));
        assert_eq!(owner.cancel(range.id), Err(MemoryError::InvalidState));
        let bytes = owner.cpu_bytes_mut(range.id).unwrap();
        let address = bytes.as_ptr();
        assert_eq!(address as usize % 0x20_0000, 0);
        assert_eq!(bytes.len(), 4097);
        assert!(bytes.iter().all(|&b| b == 0));
        bytes[4096] = 0xBE;
        let next = owner
            .reserve(request(4097, PAGE_BYTES, Access::Cpu))
            .unwrap();
        assert_eq!(owner.cpu_bytes(range.id).unwrap().as_ptr(), address);
        assert_eq!(owner.cpu_bytes(range.id).unwrap()[4096], 0xBE);
        assert_eq!(owner.publish_cpu(next.id), Err(MemoryError::BudgetExceeded));
        assert_eq!(owner.backed_bytes(), PAGE_BYTES);

        unsafe { owner.retire(range.id, Completion { io: 2, gpu: 3 }) }.unwrap();
        assert_eq!(owner.cpu_bytes(range.id), Err(MemoryError::InvalidState));
        assert_eq!(
            unsafe { owner.collect_completed(Completion { io: 1, gpu: 3 }) },
            Ok(0)
        );
        assert_eq!(
            unsafe { owner.collect_completed(Completion { io: 2, gpu: 2 }) },
            Err(MemoryError::CompletionRegressed)
        );
        assert_eq!(owner.publish_cpu(next.id), Err(MemoryError::BudgetExceeded));
        let while_retiring = owner.reserve(request(1, PAGE_BYTES, Access::Cpu)).unwrap();
        assert_eq!(while_retiring.offset, 2 * PAGE_BYTES);
        assert_eq!(
            unsafe { owner.collect_completed(Completion { io: 2, gpu: 3 }) },
            Ok(1)
        );
        assert_eq!(owner.backed_bytes(), 0);
        assert_eq!(
            owner.cpu_bytes(range.id),
            Err(MemoryError::UnknownAllocation)
        );
        let reused = owner
            .reserve(request(4097, PAGE_BYTES, Access::Cpu))
            .unwrap();
        assert_eq!(reused.offset, range.offset);
        owner.publish_cpu(reused.id).unwrap();
        assert!(owner.cpu_bytes(reused.id).unwrap().iter().all(|&b| b == 0));
        unsafe {
            owner.retire(reused.id, Completion::default()).unwrap();
            assert_eq!(owner.collect_completed(Completion { io: 2, gpu: 3 }), Ok(1));
        }
        owner.cancel(next.id).unwrap();
        owner.cancel(while_retiring.id).unwrap();
        assert!(owner.is_drained());
    }

    #[repr(C)]
    struct MemoryBasicInformation {
        base_address: *mut c_void,
        allocation_base: *mut c_void,
        allocation_protect: u32,
        partition_id: u16,
        region_size: usize,
        state: u32,
        protect: u32,
        kind: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualQuery(
            address: *const c_void,
            info: *mut MemoryBasicInformation,
            bytes: usize,
        ) -> usize;
    }

    fn page_state(address: u64) -> u32 {
        let mut info = std::mem::MaybeUninit::<MemoryBasicInformation>::zeroed();
        let written = unsafe {
            VirtualQuery(
                address as *const c_void,
                info.as_mut_ptr(),
                std::mem::size_of::<MemoryBasicInformation>(),
            )
        };
        assert_ne!(written, 0);
        unsafe { info.assume_init() }.state
    }

    const STATE_COMMIT: u32 = 0x1000;
    const STATE_RESERVE: u32 = 0x2000;

    #[test]
    fn window_is_reserved_aligned_and_uncommitted_after_init() {
        let mut startup = StartupStreamingMemory::<TestBinding>::new();
        assert_eq!(startup.range_base(), None);
        startup.initialize(PAGE_BYTES).unwrap();
        let base = startup.range_base().unwrap();
        assert_ne!(base, 0);
        assert_eq!(base % WINDOW_ALIGNMENT, 0);
        for offset in [0, PAGE_BYTES, LOGICAL_BYTES / 2, LOGICAL_BYTES - PAGE_BYTES] {
            assert_eq!(page_state(base + offset), STATE_RESERVE);
        }
        assert_eq!(
            startup.initialize(PAGE_BYTES),
            Err(InitError::AlreadyInitialized)
        );
        assert_eq!(startup.range_base(), Some(base));
        assert_ne!(InitError::WindowReservation(8).status(), 0);
        assert_ne!(InitError::WindowReservation(8).status(), 3);
    }

    #[test]
    fn cpu_slices_land_at_window_base_plus_logical_offset() {
        let mut startup = startup(4 * PAGE_BYTES);
        let base = startup.range_base().unwrap();
        let owner = startup.owner_mut().unwrap();
        let first = owner.reserve(request(100, 16, Access::Cpu)).unwrap();
        let second = owner
            .reserve(request(PAGE_BYTES + 1, 0x20_0000, Access::Cpu))
            .unwrap();
        owner.publish_cpu(first.id).unwrap();
        owner.publish_cpu(second.id).unwrap();
        for range in [first, second] {
            let view = owner.cpu_bytes(range.id).unwrap();
            let address = view.as_ptr() as u64;
            assert_eq!(address, base + range.offset);
            assert_eq!(view.len() as u64, range.requested_bytes);
            // An interior pointer, as the title's assert path frees it.
            let inner = address + range.requested_bytes - 1;
            assert!(base <= inner && inner < base + LOGICAL_BYTES);
            assert!(owner.contains(address) && owner.contains(inner));
            assert_eq!(page_state(address), STATE_COMMIT);
        }
        assert_eq!(owner.cpu_bytes(second.id).unwrap().as_ptr() as usize % 0x20_0000, 0);
        assert!(!owner.contains(base - 1));
        assert!(!owner.contains(base + LOGICAL_BYTES));
        assert_eq!(owner.backed_bytes(), 3 * PAGE_BYTES);
        unsafe {
            owner.retire(first.id, Completion::default()).unwrap();
            owner.retire(second.id, Completion::default()).unwrap();
            assert_eq!(owner.collect_completed(Completion::default()), Ok(2));
        }
        // Decommitted, not released: the window stays reserved.
        assert_eq!(page_state(base + first.offset), STATE_RESERVE);
        assert_eq!(page_state(base + second.offset), STATE_RESERVE);
        assert!(owner.is_drained());
    }

    #[test]
    fn reused_interval_is_fresh_zeroed_memory_at_the_same_address() {
        let mut startup = startup(PAGE_BYTES);
        let owner = startup.owner_mut().unwrap();
        let range = owner.reserve(request(PAGE_BYTES, PAGE_BYTES, Access::Cpu)).unwrap();
        owner.publish_cpu(range.id).unwrap();
        let bytes = owner.cpu_bytes_mut(range.id).unwrap();
        let address = bytes.as_ptr();
        bytes.fill(0xA5);
        unsafe {
            owner.retire(range.id, Completion { io: 1, gpu: 0 }).unwrap();
            assert_eq!(owner.collect_completed(Completion { io: 1, gpu: 0 }), Ok(1));
        }
        let again = owner.reserve(request(PAGE_BYTES, PAGE_BYTES, Access::Cpu)).unwrap();
        assert_eq!(again.offset, range.offset);
        owner.publish_cpu(again.id).unwrap();
        let bytes = owner.cpu_bytes(again.id).unwrap();
        assert_eq!(bytes.as_ptr(), address);
        assert!(bytes.iter().all(|&b| b == 0));

        // The unborrowed release path decommits too.
        let reservation = again;
        unsafe { owner.release_unborrowed_cpu(reservation) }.unwrap();
        assert_eq!(page_state(address as u64), STATE_RESERVE);
        assert_eq!(owner.backed_bytes(), 0);
        assert!(owner.is_drained());
    }

    #[test]
    fn failed_cpu_publication_commits_nothing_and_stays_reserved() {
        let mut startup = startup(PAGE_BYTES);
        let base = startup.range_base().unwrap();
        let owner = startup.owner_mut().unwrap();
        let range = owner.reserve(request(2 * PAGE_BYTES, PAGE_BYTES, Access::Cpu)).unwrap();
        assert_eq!(owner.publish_cpu(range.id), Err(MemoryError::BudgetExceeded));
        assert_eq!(page_state(base + range.offset), STATE_RESERVE);
        assert_eq!(owner.cpu_bytes(range.id), Err(MemoryError::InvalidState));
        owner.cancel(range.id).unwrap();
        assert!(owner.is_drained());
    }

    #[test]
    fn gpu_only_publication_commits_no_window_pages() {
        let mut startup = startup(2 * PAGE_BYTES);
        let base = startup.range_base().unwrap();
        let owner = startup.owner_mut().unwrap();
        let range = owner.reserve(request(PAGE_BYTES, PAGE_BYTES, Access::GpuOnly)).unwrap();
        let drops = Arc::new(AtomicUsize::new(0));
        owner
            .publish_gpu(range.id, TestBinding { bytes: PAGE_BYTES, drops: drops.clone() })
            .map_err(|(error, _)| error)
            .unwrap();
        assert_eq!(page_state(base + range.offset), STATE_RESERVE);
        assert_eq!(owner.cpu_bytes(range.id), Err(MemoryError::WrongAccess));
        unsafe {
            owner.retire(range.id, Completion::default()).unwrap();
            assert_eq!(owner.collect_completed(Completion::default()), Ok(1));
        }
        assert_eq!(drops.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn gpu_needs_a_binding_has_no_cpu_view_and_stays_owned_until_completion() {
        let mut startup = startup(2 * PAGE_BYTES);
        let owner = startup.owner_mut().unwrap();
        let range = owner
            .reserve(request(PAGE_BYTES + 1, PAGE_BYTES, Access::GpuOnly))
            .unwrap();
        let drops = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            owner.gpu_binding(range.id),
            Err(MemoryError::InvalidState)
        ));
        assert_eq!(owner.publish_cpu(range.id), Err(MemoryError::WrongAccess));
        let binding = TestBinding {
            bytes: PAGE_BYTES,
            drops: drops.clone(),
        };
        let (error, mut binding) = owner.publish_gpu(range.id, binding).unwrap_err();
        assert_eq!(error, MemoryError::InvalidBinding);
        assert_eq!(owner.backed_bytes(), 0);
        assert_eq!(drops.load(Ordering::Relaxed), 0);
        binding.bytes = range.requested_bytes;
        owner.publish_gpu(range.id, binding).unwrap();
        assert_eq!(owner.backed_bytes(), 2 * PAGE_BYTES);
        assert_eq!(
            owner.gpu_binding(range.id).unwrap().bound_bytes(),
            PAGE_BYTES + 1
        );
        assert_eq!(owner.cpu_bytes(range.id), Err(MemoryError::WrongAccess));
        assert_eq!(owner.cpu_bytes_mut(range.id), Err(MemoryError::WrongAccess));

        unsafe { owner.retire(range.id, Completion { io: 4, gpu: 7 }) }.unwrap();
        assert!(matches!(
            owner.gpu_binding(range.id),
            Err(MemoryError::InvalidState)
        ));
        assert_eq!(
            unsafe { owner.collect_completed(Completion { io: 4, gpu: 6 }) },
            Ok(0)
        );
        assert_eq!(drops.load(Ordering::Relaxed), 0);
        assert_eq!(
            unsafe { owner.collect_completed(Completion { io: 4, gpu: 7 }) },
            Ok(1)
        );
        assert_eq!(drops.load(Ordering::Relaxed), 1);
        assert_eq!(owner.backed_bytes(), 0);
        assert!(owner.is_drained());
    }
}
