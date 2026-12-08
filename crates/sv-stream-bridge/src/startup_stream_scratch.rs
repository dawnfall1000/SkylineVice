//! Resident CPU staging for the alternate streaming worker's scratch scope.

use crate::startup_archive_stream::ArchiveSlot;
use crate::startup_archive_stream::STREAMING_MEMORY;
use crate::startup_apr_bank::{
    CompletionDependency, LaneToken, OperationFailure, OperationReceipt,
};
use crate::streaming_memory::{Access, PAGE_BYTES, RangeRequest, Reservation};
use skylinevice_native_streaming::ReadDestination;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::task::Poll;

// Compatibility for startup_txd_pins until its bank read is migrated.
const BANK_RVA: usize = 0x0e56_5d58;

fn bank_rva() -> usize {
    sv_core::sym!("RetailAlternateStreamingRequestBank") + 0x10000
}
static SCRATCH_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StreamScratchScratchVtableRva") + 0x10000);
const PRIMARY_POOL: usize = 0x18;
const SCRATCH_ALLOCATOR: usize = 0xbbe8;
const SLOT_BYTES: usize = 0xa8;
const SLOT_LIMIT: usize = 0x800;
const SMALL_LIMIT: u64 = 0x800;
const MAX_SEGMENT_BYTES: u64 = 0x6000_0000;
const CPU_CLASS: u64 = 0x5000_0000;
const RESOURCE_CLASS: u64 = 0x6000_0000;
const RESOURCE_CLASS_END: u64 = 0x7000_0000;

#[path = "startup_allocation_store.rs"]
pub mod startup_allocation_store;
#[path = "startup_txd_pins.rs"]
pub mod startup_txd_pins;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScratchClass {
    Cpu,
    ResourceStaging,
}

impl ScratchClass {
    fn regions(self) -> std::ops::Range<u64> {
        match self {
            Self::Cpu => CPU_CLASS..RESOURCE_CLASS,
            Self::ResourceStaging => RESOURCE_CLASS..RESOURCE_CLASS_END,
        }
    }

    fn alignment(self) -> u64 {
        match self {
            Self::Cpu => 16,
            Self::ResourceStaging => PAGE_BYTES,
        }
    }

    fn valid_size(self, bytes: u64) -> bool {
        // Stock 02C21620 gives a class-6 tail 16-byte granularity
        // (WORD2(descriptor) & 0xFFF0), and a dummy-module row the pool
        // entry's exact byte size. The reservation rounds the span to pages.
        bytes != 0 && bytes <= MAX_SEGMENT_BYTES
    }
}

/// A recycled slot keeps its prior first-row address at +0x10/+0x20 until the
/// allocation loop overwrites it (08AE1B4D). The first row is class 5 for
/// file-backed nodes and class 6 for a physical dummy-module node.
fn stale_first_row(index: usize, slot_address: usize, row_address: usize) -> bool {
    index == 0 && slot_address == row_address
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Segment {
    node: usize,
    stream_id: u32,
    order: u64,
    address: usize,
    bytes: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlanKind {
    Allocate,
    /// The row names a live lease start of this owner: the release frees it natively.
    Release(Reservation),
    /// The row names no live lease start. Stock's release still runs and consumes its
    /// credit; the native owner records the operation and frees nothing.
    ReleaseUnowned,
}

struct PlannedSegment {
    segment: Segment,
    /// The row's first qword as the title left it; observed, never validated.
    region: u64,
    class: ScratchClass,
    /// Row index inside the node (row 0 is the one 08AE1B4D copies to +0x10).
    row: usize,
    logical_bytes: u64,
    previous: Option<PublishedScratch>,
    kind: PlanKind,
}

struct Lease {
    owner: usize,
    segment: Segment,
    region: u64,
    class: ScratchClass,
    logical_bytes: u64,
    reservation: Reservation,
    lane: LaneToken,
    release_order_floor: u64,
    read_pinned: bool,
    exchanging: bool,
}

impl Lease {
    fn matches_release(&self, owner: usize, segment: Segment, whole_result: bool) -> bool {
        // r132: the block is identified by its owner, address and size. The title may hand a
        // block on to a later request of the same stream (live: id 0x59ff6, block allocated at
        // order 4690 released by the node of order 5202 while that node's own published block is
        // another one); requiring the releasing node and order to be the allocating ones refused
        // that release forever and the streaming aggregate never drained (main thread parked in
        // WaitForRetailStreamingAggregateDrain 037B0640). Node, stream and order differences are
        // observed, not refused. An exchange in flight still holds the block (native copy pending).
        if self.owner == owner
            && self.segment.address == segment.address
            && (self.segment.node != segment.node
                || self.segment.stream_id != segment.stream_id
                || self.release_order_floor > segment.order)
        {
            let (lease, by) = (self.segment, segment);
            sv_core::startup_guard_log::observe_once("stream scratch release by another request", (by.order as u64) << 32 | lease.order as u64, || {
                format!(
                    "block {:#x} ({:#x} bytes) of stream {:#x} order {} node {:#x} released by stream {:#x} order {} node {:#x}; released",
                    lease.address, lease.bytes, lease.stream_id, lease.order, lease.node, by.stream_id, by.order, by.node
                )
            });
        }
        self.owner == owner
            && !self.exchanging
            && self.segment.address == segment.address
            && if self.class == ScratchClass::ResourceStaging {
                class6_release_size(self.segment, self.logical_bytes, segment.bytes)
            } else {
                release_size_matches(
                    self.segment.bytes,
                    self.logical_bytes,
                    segment.bytes,
                    whole_result,
                )
            }
    }
}

/// Class-6 release size. A row of <= 0x800 bytes is allocated at stock's 0x100
/// granularity ((bytes + 255) & 0x1F00); the stock release function is not decompiled,
/// so a small block is matched exactly, by its 16-rounded logical size, or by the same
/// 0x100 rounding, and the matching form is logged once per stream for verification.
fn class6_release_size(allocated: Segment, logical: u64, released: u64) -> bool {
    if allocated.bytes > SMALL_LIMIT {
        return released == allocated.bytes;
    }
    let form = if released == allocated.bytes {
        "exact"
    } else if released == logical {
        "logical"
    } else if released != 0
        && stock_allocation_size(ScratchClass::ResourceStaging, released) == allocated.bytes
    {
        "rounded"
    } else {
        return false;
    };
    sv_core::startup_guard_log::observe_once(
        "stream scratch class-6 small release size",
        u64::from(allocated.stream_id),
        || format!(
            "stream {:#x} block {:#x}: class-6 small release of {released:#x} bytes matched the {form} form (allocated {:#x}, logical {logical:#x})",
            allocated.stream_id, allocated.address, allocated.bytes
        ),
    );
    true
}

fn release_size_matches(allocated: u64, logical: u64, released: u64, whole_result: bool) -> bool {
    // The worker can add a prefix for allocation and remove it for release.
    // At 08AE4D35 the completed single result can also replace its padded
    // length with the original logical length from the mounted size getter.
    released == allocated
        || released == logical
        || (whole_result && released < logical && round_16(released) == round_16(logical))
}

fn round_16(bytes: u64) -> u64 {
    (bytes + 15) & !15
}

fn stock_scratch_size(bytes: u64) -> u64 {
    if bytes <= SMALL_LIMIT {
        round_16(bytes)
    } else {
        bytes
    }
}

/// The size stock 08ADFE40 hands the allocator for one row: rows of <= 0x800 bytes go
/// to the bank's small pool (bank+0xBBE8 slot 0) as (bytes + 15) & 0x1FF0 for class 5
/// and (bytes + 255) & 0x1F00 for class 6; larger rows go to the lane allocator raw.
fn stock_allocation_size(class: ScratchClass, bytes: u64) -> u64 {
    if bytes > SMALL_LIMIT {
        return bytes;
    }
    match class {
        ScratchClass::Cpu => (bytes + 15) & 0x1ff0,
        ScratchClass::ResourceStaging => (bytes + 255) & 0x1f00,
    }
}

/// The row's first qword is not an input of stock allocation (08ADFE40), so no native
/// reader may depend on it: a difference from the lease's recorded allocation row is
/// observed once per (reader, class) and otherwise ignored; the lease's recorded class
/// (by row index at allocation) is what selects native behaviour.
fn observe_region(reader: &'static str, lease: &Lease, region: u64, row: usize) {
    if lease.region == region && lease.class.regions().contains(&region) {
        return;
    }
    sv_core::startup_guard_log::observe_once(
        reader,
        u64::from(lease.class == ScratchClass::Cpu) << 1 | u64::from(region == 0),
        || format!(
            "stream {:#x} order {} row {row} block {:#x}: row region {region:#x}, lease allocated from region {:#x} as {:?}; using the recorded class",
            lease.segment.stream_id, lease.segment.order, lease.segment.address, lease.region, lease.class
        ),
    );
}

/// Former ranges of released leases kept for the unowned-release observation.
const RETIRED_HISTORY: usize = 4096;

// The stage-3 whole-result release carries the original committed address in
// both fields. Keep partial spans and ordinary failure cleanup size-exact.
unsafe fn whole_result_release(node: *const u8, address: usize) -> bool {
    unsafe {
        node.add(0xa0).read() == 3
            && node.add(8).cast::<u32>().read_unaligned() == 1
            && node.add(0x10).cast::<usize>().read_unaligned() == address
    }
}

struct Scope {
    allocator: usize,
    lane: LaneToken,
    credits: u32,
    admitted: usize,
    admitted_bytes: u64,
    remaining: Vec<PlannedSegment>,
    recorded: usize,
    recorded_bytes: u64,
    failed: bool,
}

struct ResidentScratch;

// Each receipt is created only after the referenced synchronous CPU
// publication or release has completed. It carries no pending platform work.
unsafe impl CompletionDependency for ResidentScratch {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
        Poll::Ready(Ok(()))
    }
}

#[derive(Default)]
struct ScratchLeases {
    live: HashMap<usize, Lease>,
    // Stock leaves the last published address in the slot even after retirement.
    published: HashMap<(usize, usize), PublishedScratch>,
    // Keep the terminal callback order across address reuse to reject replays.
    released: HashMap<(usize, u32, usize), Option<u64>>,
    // Bounded (start, bytes) history of released leases; observation only.
    retired: std::collections::VecDeque<(usize, u64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PublishedScratch {
    segment: Segment,
    reservation: Reservation,
}

fn release_key(owner: usize, segment: Segment) -> (usize, u32, usize) {
    (owner, segment.stream_id, segment.address)
}

impl ScratchLeases {
    fn prior_slot_use(
        &self,
        owner: usize,
        request: Segment,
        address: usize,
    ) -> Option<PublishedScratch> {
        let previous = *self.published.get(&(owner, request.node))?;
        let terminal_order = self
            .released
            .get(&release_key(owner, previous.segment))
            .copied()
            .flatten()
            .unwrap_or(previous.segment.order)
            .max(previous.segment.order);
        (previous.segment.address == address && terminal_order < request.order).then_some(previous)
    }

    fn is_duplicate_release(&self, owner: usize, segment: Segment) -> bool {
        self.released
            .get(&release_key(owner, segment))
            .is_some_and(|last| last.is_some_and(|order| segment.order <= order))
    }
}

static LEASES: LazyLock<Mutex<ScratchLeases>> =
    LazyLock::new(|| Mutex::new(ScratchLeases::default()));

#[path = "startup_class_zero.rs"]
pub mod startup_class_zero;

/// Exclusive writer for a checked subrange of one committed reservation.
pub struct ScratchReadLease {
    base: usize,
    reservation: Reservation,
    destination: NonNull<u8>,
    bytes: usize,
}

// The registry pins the mapping until Drop and the caller excludes title
// access until the mounted read completes. Moving the lease keeps both intact.
unsafe impl Send for ScratchReadLease {}

unsafe impl ReadDestination for ScratchReadLease {
    fn writable_len(&self) -> usize {
        self.bytes
    }

    fn writable_ptr(&mut self) -> *mut u8 {
        self.destination.as_ptr()
    }
}

impl Drop for ScratchReadLease {
    fn drop(&mut self) {
        let mut leases = LEASES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(lease) = leases.live.get_mut(&self.base) {
            if lease.reservation == self.reservation {
                lease.read_pinned = false;
            }
        }
    }
}

/// Pin one original descriptor range through the native reader's receipt.
///
/// # Safety
/// The caller supplies the currently selected worker node and its original
/// destination. The title must keep the node stable during validation and
/// keep all CPU/GPU access and release ordered behind the read receipt,
/// including cancellation and failure.
pub unsafe fn pin_scratch_read(
    node: *const u8,
    destination: usize,
    bytes: usize,
) -> Option<ScratchReadLease> {
    if node.is_null() || destination == 0 || bytes == 0 {
        return None;
    }
    let first = usize::from(unsafe { node.add(8).read() });
    let second = usize::from(unsafe { node.add(9).read() });
    if first + second > 4 || unsafe { node.add(0xa).cast::<u16>().read_unaligned() } != 0 {
        return None;
    }
    let stream_id = unsafe { node.cast::<u32>().read_unaligned() };
    let order = unsafe { node.add(0x98).cast::<u64>().read_unaligned() };
    let mut leases = LEASES.lock().ok()?;
    for index in 0..first + second {
        let row = unsafe { node.add(0x18 + index * 0x18) };
        let region = unsafe { row.cast::<u64>().read_unaligned() };
        let base = unsafe { row.add(8).cast::<usize>().read_unaligned() };
        let logical_bytes = unsafe { row.add(16).cast::<usize>().read_unaligned() };
        let Some(offset) = destination.checked_sub(base) else {
            continue;
        };
        let end = offset.checked_add(bytes)?;
        let prefix = if index == 0 {
            usize::from(unsafe { node.add(0x8b).read() })
        } else {
            0
        };
        if base == 0 || end > logical_bytes.checked_add(prefix)? {
            continue;
        }
        let lease = leases.live.get_mut(&base)?;
        observe_region("stream scratch read pin region", lease, region, index);
        if lease.read_pinned
            || lease.exchanging
            || lease.segment.node != node.addr()
            || lease.segment.stream_id != stream_id
            || lease.segment.order != order
            || end as u64 > lease.reservation.requested_bytes
        {
            return None;
        }
        let mut memory = STREAMING_MEMORY.lock().ok()?;
        let backing = memory
            .owner_mut()?
            .cpu_bytes_mut(lease.reservation.id)
            .ok()?;
        if backing.as_ptr().addr() != base {
            return None;
        }
        let destination = NonNull::new(backing.get_mut(offset..end)?.as_mut_ptr())?;
        lease.read_pinned = true;
        return Some(ScratchReadLease {
            base,
            reservation: lease.reservation,
            destination,
            bytes,
        });
    }
    None
}

thread_local! {
    static SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
    static EXCHANGE: RefCell<Option<ScratchExchange>> = const { RefCell::new(None) };
}

// Retail exchanges node bytes [08,78) and leaves the ID, order and stage
// attached to their node. Snapshot precisely the range verified by the bridge.
#[derive(Clone, Copy)]
struct ExchangeNode {
    address: usize,
    stream_id: u32,
    order: u64,
    stage: u8,
    payload: [u8; 0x70],
}

impl ExchangeNode {
    unsafe fn read(node: *const u8) -> Self {
        unsafe {
            Self {
                address: node.addr(),
                stream_id: node.cast::<u32>().read_unaligned(),
                order: node.add(0x98).cast::<u64>().read_unaligned(),
                stage: node.add(0xa0).read(),
                payload: node.add(8).cast::<[u8; 0x70]>().read_unaligned(),
            }
        }
    }

    fn count(&self) -> usize {
        usize::from(self.payload[0]) + usize::from(self.payload[1])
    }

    fn word(&self, offset: usize) -> u64 {
        u64::from_le_bytes(self.payload[offset..offset + 8].try_into().unwrap())
    }

    fn span(&self, index: usize) -> (u64, usize, u64) {
        let offset = 0x10 + index * 0x18;
        (
            self.word(offset),
            self.word(offset + 8) as usize,
            self.word(offset + 16),
        )
    }

    fn same_header(&self, other: &Self) -> bool {
        self.address == other.address
            && self.stream_id == other.stream_id
            && self.order == other.order
            && self.stage == other.stage
    }
}

struct ScratchExchange {
    allocator: usize,
    nodes: [ExchangeNode; 2],
    reservations: [[Option<(usize, Reservation)>; 4]; 2],
}

impl ScratchLeases {
    fn plan_exchange(
        &mut self,
        allocator: usize,
        nodes: [ExchangeNode; 2],
    ) -> Result<Option<ScratchExchange>, &'static str> {
        let has_native = nodes.iter().any(|node| {
            self.live.contains_key(&(node.word(8) as usize))
                || (0..node.count().min(4)).any(|index| self.live.contains_key(&node.span(index).1))
        });
        if !has_native {
            return Ok(None);
        }
        if nodes[0].address == nodes[1].address || nodes[0].stream_id != nodes[1].stream_id {
            return Err("node-identity");
        }
        let mut reservations = [[None; 4]; 2];
        for (slot, node) in nodes.iter().enumerate() {
            let count = node.count();
            if !(1..=4).contains(&count) || node.payload[2..4] != [0, 0] {
                return Err("descriptor-count");
            }
            for index in 0..count {
                let (region, address, bytes) = node.span(index);
                let lease = self.live.get(&address).ok_or("span-unowned")?;
                if lease.exchanging || lease.read_pinned {
                    return Err("span-busy");
                }
                // The class is the one recorded at allocation (by row index there);
                // the row's first qword is observed only.
                observe_region("stream scratch exchange region", lease, region, index);
                let index_class = if index < usize::from(node.payload[0]) {
                    ScratchClass::Cpu
                } else {
                    ScratchClass::ResourceStaging
                };
                if index_class != lease.class {
                    sv_core::startup_guard_log::observe_once(
                        "stream scratch exchange class",
                        u64::from(lease.class == ScratchClass::Cpu),
                        || format!(
                            "stream {:#x} order {} row {index} block {address:#x}: row index says {index_class:?}, lease recorded {:?}; the recorded class is kept",
                            node.stream_id, node.order, lease.class
                        ),
                    );
                }
                if lease.owner != allocator
                    || lease.segment.node != node.address
                    || lease.segment.stream_id != node.stream_id
                    || lease.segment.order > node.order
                    || !lease.class.valid_size(bytes)
                    || (stock_scratch_size(bytes) != lease.logical_bytes
                        && bytes != lease.segment.bytes
                        && stock_allocation_size(lease.class, bytes) != lease.segment.bytes)
                {
                    return Err("span-identity-or-size");
                }
                let end = address
                    .checked_add(lease.reservation.requested_bytes as usize)
                    .ok_or("span-overflow")?;
                if reservations.iter().flatten().flatten().any(
                    |(other, reservation): &(usize, Reservation)| {
                        *other < end
                            && other
                                .checked_add(reservation.requested_bytes as usize)
                                .is_none_or(|other_end| address < other_end)
                    },
                ) {
                    return Err("span-overlap");
                }
                if index == 0
                    && (node.word(8) as usize != address
                        || self.published.get(&(allocator, node.address))
                            != Some(&PublishedScratch {
                                segment: lease.segment,
                                reservation: lease.reservation,
                            }))
                {
                    return Err("slot-provenance");
                }
                reservations[slot][index] = Some((address, lease.reservation));
            }
        }
        for (address, _) in reservations.iter().flatten().flatten() {
            self.live.get_mut(address).unwrap().exchanging = true;
        }
        Ok(Some(ScratchExchange {
            allocator,
            nodes,
            reservations,
        }))
    }

    fn commit_exchange(&mut self, exchange: ScratchExchange, current: [ExchangeNode; 2]) -> bool {
        for (slot, node) in current.iter().enumerate() {
            if !node.same_header(&exchange.nodes[slot])
                || node.payload != exchange.nodes[1 - slot].payload
                || !exchange.reservations[slot]
                    .iter()
                    .flatten()
                    .all(|(address, reservation)| {
                        self.live.get(address).is_some_and(|lease| {
                            lease.exchanging
                                && lease.owner == exchange.allocator
                                && lease.reservation == *reservation
                        })
                    })
            {
                return false;
            }
        }
        for (slot, node) in current.iter().enumerate() {
            for (index, (address, _)) in
                exchange.reservations[1 - slot].iter().flatten().enumerate()
            {
                let lease = self.live.get_mut(address).unwrap();
                lease.segment.node = node.address;
                lease.segment.order = node.order;
                lease.release_order_floor = lease.release_order_floor.max(node.order);
                lease.exchanging = false;
                if index == 0 {
                    *self
                        .published
                        .get_mut(&(exchange.allocator, node.address))
                        .unwrap() = PublishedScratch {
                        segment: lease.segment,
                        reservation: lease.reservation,
                    };
                }
            }
        }
        true
    }
}

#[cold]
fn trace_exchange(reason: &str, success: bool, nodes: Option<[ExchangeNode; 2]>) {
    static SUCCESS: AtomicBool = AtomicBool::new(false);
    static REJECTION: AtomicBool = AtomicBool::new(false);
    let printed = if success { &SUCCESS } else { &REJECTION };
    if printed.swap(true, Ordering::Relaxed) {
        return;
    }
    let node_summary = |node: ExchangeNode| {
        let (region, address, bytes) = node.span(0);
        format!(
            "node={:#x} id={:#x} stage={} order={} spans={} first={region:#x}/{address:#x}/{bytes:#x}",
            node.address,
            node.stream_id,
            node.stage,
            node.order,
            node.count()
        )
    };
    let detail = nodes.map_or_else(String::new, |[left, right]| {
        format!(
            " left[{}] right[{}]",
            node_summary(left),
            node_summary(right)
        )
    });
    let _ = writeln!(
        std::io::stderr().lock(),
        "SkylineVice scratch exchange reason={reason}{detail}",
    );
}

unsafe fn primary_scratch_allocator(image: *const u8, nodes: &[*const u8]) -> Option<usize> {
    if image.is_null() || nodes.iter().any(|node| node.is_null()) {
        return None;
    }
    let bank = unsafe { image.add(bank_rva()).cast::<*const u8>().read_unaligned() };
    if bank.is_null() {
        return None;
    }
    let pool = unsafe { bank.add(PRIMARY_POOL) };
    let base = unsafe { pool.cast::<*const u8>().read_unaligned() }.addr();
    let stride = unsafe { pool.add(8).cast::<u32>().read_unaligned() } as usize;
    let capacity = unsafe { pool.add(0xc).cast::<u32>().read_unaligned() } as usize;
    let allocator = unsafe { bank.add(SCRATCH_ALLOCATOR) };
    (base != 0
        && stride == SLOT_BYTES
        && capacity <= SLOT_LIMIT
        && unsafe { allocator.cast::<usize>().read_unaligned() }
            == image.addr() + (*SCRATCH_VTABLE_RVA)
        && nodes.iter().all(|node| {
            node.addr()
                .checked_sub(base)
                .is_some_and(|offset| offset % stride == 0 && offset / stride < capacity)
        }))
    .then_some(allocator.addr())
}

/// # Safety
/// From 08AE51A5, pass the checked image and live R15/RCX primary pool nodes.
pub unsafe extern "sysv64" fn begin_startup_scratch_exchange(
    image: *const u8,
    left: *const u8,
    right: *const u8,
) -> i32 {
    let Some(allocator) = (unsafe { primary_scratch_allocator(image, &[left, right]) }) else {
        trace_exchange("begin-pool", false, None);
        return 0;
    };
    EXCHANGE.with_borrow_mut(|current| {
        if current.is_some() {
            trace_exchange("nested-exchange", false, None);
            return 0;
        }
        let Ok(mut leases) = LEASES.lock() else {
            trace_exchange("registry-lock", false, None);
            return 0;
        };
        let nodes = unsafe { [ExchangeNode::read(left), ExchangeNode::read(right)] };
        match leases.plan_exchange(allocator, nodes) {
            Ok(Some(plan)) => {
                *current = Some(plan);
                1
            }
            Ok(None) => -1,
            Err(reason) => {
                trace_exchange(reason, false, Some(nodes));
                0
            }
        }
    })
}

/// # Safety
/// From 08AE523D, pass the same pointers after executing the stock exchange.
pub unsafe extern "sysv64" fn finish_startup_scratch_exchange(
    image: *const u8,
    left: *const u8,
    right: *const u8,
) -> i32 {
    let Some(plan) = EXCHANGE.with_borrow_mut(Option::take) else {
        return -1;
    };
    if unsafe { primary_scratch_allocator(image, &[left, right]) } != Some(plan.allocator)
        || [left.addr(), right.addr()] != [plan.nodes[0].address, plan.nodes[1].address]
    {
        trace_exchange("finish-pool-or-nodes", false, Some(plan.nodes));
        return 0;
    }
    let Ok(mut leases) = LEASES.lock() else {
        trace_exchange("registry-lock", false, Some(plan.nodes));
        return 0;
    };
    let nodes = unsafe { [ExchangeNode::read(left), ExchangeNode::read(right)] };
    let success = leases.commit_exchange(plan, nodes);
    drop(leases);
    trace_exchange(
        if success {
            "committed"
        } else {
            "finish-payload-or-reservation"
        },
        success,
        Some(nodes),
    );
    i32::from(success)
}

struct AdmissionReservation {
    reservation: Reservation,
    stream_id: u32,
    order: u64,
    address: usize,
}

impl AdmissionReservation {
    fn new(reservation: Reservation, segment: Segment) -> Self {
        Self {
            reservation,
            stream_id: segment.stream_id,
            order: segment.order,
            address: segment.address,
        }
    }
}

impl std::fmt::Display for AdmissionReservation {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "{:?}@{:#x}/id={:#x}/order={}/bytes={:#x}",
            self.reservation.id,
            self.address,
            self.stream_id,
            self.order,
            self.reservation.requested_bytes
        )
    }
}

fn scratch_trace_enabled() -> bool {
    static ENABLED: LazyLock<bool> =
        LazyLock::new(|| std::env::var_os("SKYLINEVICE_TRACE_STARTUP_SCRATCH").is_some());
    *ENABLED
}

#[cold]
fn trace_admission(
    reason: impl std::fmt::Display,
    result: i32,
    credits: u32,
    operation: &str,
    detail: impl FnOnce() -> String,
) -> i32 {
    // A refused scope leaves the worker's whole allocate list pending, so the
    // first refusals are always reported (boot r77: a silent refusal stalled
    // every later request, including the menu video planes).
    static PRINTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let limit = if scratch_trace_enabled() { 64 } else { 4 };
    if PRINTED.fetch_add(1, Ordering::Relaxed) < limit {
        let _ = writeln!(
            std::io::stderr().lock(),
            "SkylineVice scratch admission reason={reason} result={result} op={operation} credits={credits}{}",
            detail()
        );
    }
    result
}

/// Recognize the original worker's primary records and reserve a real native
/// lane before its nonblocking scope body. Other scope shapes stay stock.
///
/// # Safety
/// The checked call site passes the current image and the worker-owned pool
/// after it has built the allocator and release pointer lists.
pub unsafe fn begin_startup_stream_scratch<S>(
    archive_slot: &ArchiveSlot<S>,
    image: *const u8,
    pool: *const u8,
    credits: u32,
) -> i32 {
    if image.is_null() || pool.is_null() || !(2..=SLOT_LIMIT as u32 + 1).contains(&credits) {
        return -1;
    }
    let bank = unsafe { image.add(bank_rva()).cast::<*mut u8>().read_unaligned() };
    if bank.is_null() || unsafe { bank.add(PRIMARY_POOL) }.cast_const() != pool {
        return -1;
    }
    let allocator = unsafe { bank.add(SCRATCH_ALLOCATOR) };
    if unsafe { allocator.cast::<usize>().read_unaligned() } != image.addr() + (*SCRATCH_VTABLE_RVA) {
        return -1;
    }
    let Ok(leases) = LEASES.lock() else {
        return trace_admission("lease-registry-unavailable", 0, credits, "scope", String::new);
    };
    let planned = unsafe { plan_scope(&leases, allocator.addr(), pool, credits) };
    drop(leases);
    match planned {
        Ok((remaining, admitted_bytes)) => {
            install_scope(archive_slot, allocator.addr(), credits, remaining, admitted_bytes)
        }
        Err(result) => result,
    }
}

/// Where an address named by a release row lies, for the unowned-release observation.
fn locate_unowned(leases: &ScratchLeases, address: usize, window: Option<(u64, u64)>) -> &'static str {
    let inside = |start: usize, bytes: u64| {
        address
            .checked_sub(start)
            .is_some_and(|offset| (offset as u64) < bytes)
    };
    if leases
        .live
        .iter()
        .any(|(start, lease)| inside(*start, lease.reservation.requested_bytes))
    {
        "inside-live-lease"
    } else if leases.retired.iter().any(|&(start, bytes)| inside(start, bytes)) {
        "inside-retired-lease"
    } else {
        match window {
            Some((base, bytes)) if (address as u64).checked_sub(base).is_some_and(|o| o < bytes) => {
                "inside-window-unleased"
            }
            Some(_) => "outside-window",
            None => "window-unknown",
        }
    }
}

fn native_window() -> Option<(u64, u64)> {
    let memory = STREAMING_MEMORY.try_lock().ok()?;
    Some((memory.range_base()?, crate::streaming_memory::LOGICAL_BYTES))
}

/// Plan one scratch scope from the worker's release and allocate lists.
///
/// Stock 08ADFE40 plans an allocation row from its index (class 5 below the
/// node's +8 count, class 6 after it) and its byte size (+0x10) only: it never
/// reads the row's first qword or the incoming address (+8), it overwrites +8
/// with the allocator's result. Those fields are observed here, not checked.
/// Every row the worker will call back for is planned, so the plan and the
/// credits stay exact (the title credits one operation per described row).
///
/// # Safety
/// `pool` is the worker-owned primary pool with its two pointer lists built.
unsafe fn plan_scope(
    leases: &ScratchLeases,
    allocator: usize,
    pool: *const u8,
    credits: u32,
) -> Result<(Vec<PlannedSegment>, u64), i32> {
    macro_rules! scope_refusal {
        ($reason:expr, $result:expr, $($detail:tt)*) => {
            return Err(trace_admission($reason, $result, credits, "scope", || format!($($detail)*)))
        };
    }
    let mut remaining = Vec::new();
    if credits < 2 || remaining.try_reserve_exact(credits as usize - 1).is_err() {
        scope_refusal!("plan-storage-unavailable", 0, "");
    }
    let base = unsafe { pool.cast::<*const u8>().read_unaligned() }.addr();
    let stride = unsafe { pool.add(8).cast::<u32>().read_unaligned() } as usize;
    let capacity = unsafe { pool.add(0xc).cast::<u32>().read_unaligned() } as usize;
    if base == 0 || stride != SLOT_BYTES || capacity > SLOT_LIMIT {
        scope_refusal!(
            "pool-layout",
            -1,
            " base={base:#x} stride={stride:#x} capacity={capacity}"
        );
    }
    let window = std::cell::OnceCell::new();
    let mut described = 0;
    let mut admitted_bytes = 0;
    for (count_offset, release) in [(0x54, true), (0x64, false)] {
        let operation = if release { "release" } else { "allocate" };
        let count = unsafe { pool.add(count_offset).cast::<u32>().read_unaligned() } as usize;
        let list = unsafe {
            pool.add(count_offset + 4)
                .cast::<*const *const u8>()
                .read_unaligned()
        };
        if count > capacity || (count != 0 && list.is_null()) {
            return Err(trace_admission("list-layout", -1, credits, operation, || {
                format!(" count={count} capacity={capacity} list={list:p}")
            }));
        }
        for index in 0..count {
            let node = unsafe { list.add(index).read_unaligned() };
            let record_index = index;
            macro_rules! invalid_node {
                () => {
                    return Err(trace_admission("node-outside-pool", -1, credits, operation, || {
                        format!(" record={record_index} node={node:p} count={count}")
                    }))
                };
            }
            let Some(displacement) = node.addr().checked_sub(base) else {
                invalid_node!();
            };
            if displacement % stride != 0 || displacement / stride >= capacity {
                invalid_node!();
            }
            let stage = unsafe { node.add(0xa0).read() };
            let first_class = unsafe { node.add(8).read() };
            let second_class = unsafe { node.add(9).read() };
            let explicit = unsafe { node.add(0xa).cast::<u16>().read_unaligned() };
            let segment_count = usize::from(first_class) + usize::from(second_class);
            let stream_id = unsafe { node.cast::<u32>().read_unaligned() };
            let order = unsafe { node.add(0x98).cast::<u64>().read_unaligned() };
            let prefix = unsafe { node.add(0x8b).read() };
            let describe_rows = || {
                (0..segment_count.min(4))
                    .map(|row| unsafe {
                        let row_ptr = node.add(0x18 + row * 0x18);
                        format!(
                            " row{row}={:#x}/{:#x}/{:#x}",
                            row_ptr.cast::<u64>().read_unaligned(),
                            row_ptr.add(8).cast::<u64>().read_unaligned(),
                            row_ptr.add(16).cast::<u64>().read_unaligned()
                        )
                    })
                    .collect::<String>()
            };
            macro_rules! record_refusal {
                ($reason:expr, $result:expr, $($detail:tt)*) => {
                    return Err(trace_admission($reason, $result, credits, operation, || {
                        let detail = format!($($detail)*);
                        format!(" record={record_index} node={node:p} id={stream_id:#x} stage={stage} order={order} count={count} class5={first_class} class6={second_class} explicit={explicit} prefix={prefix:#x}{}{detail}", describe_rows())
                    }))
                };
            }
            if (release && stage != 3) || (!release && !matches!(stage, 5 | 6)) {
                record_refusal!("record-stage", -1, "");
            }
            // More than four rows would run past the node's row array (+0x18..+0x78);
            // a nonzero +10 flag selects stock's all-lane arm, which this owner does not
            // plan (the call sizes differ for rows of <= 0x800 bytes).
            if segment_count > 4 || explicit != 0 {
                record_refusal!("record-shape", -1, "");
            }
            described += segment_count;
            if described >= credits as usize {
                record_refusal!("credits-exceeded", -1, " described={described}");
            }
            let mut expected_class5_region = CPU_CLASS;
            let mut expected_class6_region = RESOURCE_CLASS;
            for index in 0..segment_count {
                let (class, expected_region) = if index < usize::from(first_class) {
                    (ScratchClass::Cpu, &mut expected_class5_region)
                } else {
                    (ScratchClass::ResourceStaging, &mut expected_class6_region)
                };
                let row = unsafe { node.add(0x18 + index * 0x18) };
                let region = unsafe { row.cast::<u64>().read_unaligned() };
                let address = unsafe { row.add(8).cast::<usize>().read_unaligned() };
                let logical_bytes = unsafe { row.add(16).cast::<u64>().read_unaligned() };
                let mut bytes = logical_bytes;
                let expected = *expected_region;
                macro_rules! row_refusal {
                    ($reason:expr, $result:expr) => {
                        return Err(trace_admission($reason, $result, credits, operation, || {
                            let observed = leases.live.get(&address)
                                .map(|lease| AdmissionReservation::new(lease.reservation, lease.segment).to_string());
                            let prior = leases.published.get(&(allocator, node.addr()))
                                .map(|lease| AdmissionReservation::new(lease.reservation, lease.segment).to_string());
                            format!(" record={record_index} node={node:p} id={stream_id:#x} stage={stage} order={order} count={count} class5={first_class} class6={second_class} prefix={prefix:#x} row={index} region={region:#x} expected_region={expected:#x} bytes={bytes:#x} address={address:#x} observed={} prior={}{}", observed.as_deref().unwrap_or("-"), prior.as_deref().unwrap_or("-"), describe_rows())
                        }))
                    };
                }
                if release {
                    if address == 0 {
                        // The stock release ignores empty segments.
                        continue;
                    }
                    let segment = Segment {
                        node: node.addr(),
                        stream_id,
                        order,
                        address,
                        bytes: stock_scratch_size(bytes),
                    };
                    if remaining.len() >= credits as usize - 1 {
                        row_refusal!("plan-count", -1);
                    }
                    let kind = match leases.live.get(&address) {
                        Some(lease) => {
                            if lease.region != region {
                                sv_core::startup_guard_log::observe_once(
                                    "stream scratch release row region",
                                    u64::from(region == 0) << 1 | u64::from(lease.class == ScratchClass::Cpu),
                                    || format!("stream {stream_id:#x} order {order} row {index}: release row region {region:#x} differs from the lease's allocation row region {:#x} (block {address:#x}); released by address and size", lease.region),
                                );
                            }
                            if !lease.matches_release(allocator, segment, unsafe {
                                whole_result_release(node, address)
                            }) {
                                // A live block of another owner, of another size, or with a
                                // native exchange in flight: freeing it would retire memory the
                                // title or the exchange still uses.
                                row_refusal!("release-identity-or-size", 0);
                            }
                            // A second free of the same live reservation in this scope, or a
                            // replay older than this stream's last release at a recycled
                            // address, would free the block the title holds now.
                            if leases.is_duplicate_release(allocator, segment)
                                || remaining.iter().any(|entry: &PlannedSegment| {
                                    entry.kind == PlanKind::Release(lease.reservation)
                                })
                            {
                                row_refusal!("duplicate-release", 0);
                            }
                            PlanKind::Release(lease.reservation)
                        }
                        None => {
                            // Live: stream 0x62489 order 5483, 232 single-row records of 0x1000
                            // bytes at addresses that start no live lease. Stock's release still
                            // runs and consumes its credit; the native owner frees nothing.
                            let window = *window.get_or_init(native_window);
                            sv_core::startup_guard_log::observe_once(
                                "stream scratch unowned release",
                                u64::from(stream_id),
                                || format!(
                                    "stream {stream_id:#x} order {order} node {node:p} row {index}: release of {address:#x} ({bytes:#x} bytes, region {region:#x}) names no live lease start: {}{}; credit consumed, nothing freed",
                                    locate_unowned(leases, address, window),
                                    if leases.is_duplicate_release(allocator, segment) { ", already released by this stream" } else { "" },
                                ),
                            );
                            PlanKind::ReleaseUnowned
                        }
                    };
                    admitted_bytes += segment.bytes;
                    remaining.push(PlannedSegment {
                        segment,
                        region,
                        class,
                        row: index,
                        logical_bytes: stock_scratch_size(logical_bytes),
                        previous: None,
                        kind,
                    });
                    continue;
                }

                if index == 0 {
                    let Some(total) = bytes.checked_add(u64::from(prefix)) else {
                        row_refusal!("prefix-size-overflow", -1);
                    };
                    bytes = total;
                }
                // The first qword is not read by stock: observe a pattern once.
                let pattern = if region == expected {
                    None
                } else if region == 0 {
                    Some((1, "zero"))
                } else if !class.regions().contains(&region) {
                    Some((2, "outside its class range"))
                } else {
                    Some((3, "not at the cumulative logical offset"))
                };
                if let Some((pattern, what)) = pattern {
                    sv_core::startup_guard_log::observe_once(
                        "stream scratch allocation row region",
                        pattern << 1 | u64::from(class == ScratchClass::Cpu),
                        || format!(
                            "stream {stream_id:#x} stage {stage} order {order} row {index} ({} bytes {bytes:#x}): first qword {region:#x} is {what} (expected {expected:#x}); stock never reads it, allocated from index and bytes",
                            if class == ScratchClass::Cpu { "class 5" } else { "class 6" },
                        ),
                    );
                }
                *expected_region = expected.saturating_add(logical_bytes);
                if bytes == 0 {
                    // Stock 08ADFE40: a zero-byte row is <= 0x800, so the node takes the small
                    // arm, whose size mask yields 0; stock stores address 0, sets the node's
                    // failure flag and calls no allocator. Nothing is planned for it.
                    sv_core::startup_guard_log::observe_once(
                        "stream scratch zero-size allocation row",
                        u64::from(class == ScratchClass::Cpu),
                        || format!("stream {stream_id:#x} order {order} row {index}: zero-byte allocation row; stock stores 0 without calling the allocator"),
                    );
                    continue;
                }
                if bytes > MAX_SEGMENT_BYTES {
                    // Larger than one native reservation can back.
                    row_refusal!("row-size-limit", -1);
                }
                let segment = Segment {
                    node: node.addr(),
                    stream_id,
                    order,
                    address: 0,
                    bytes: stock_allocation_size(class, bytes),
                };
                if remaining.len() >= credits as usize - 1 {
                    row_refusal!("plan-count", -1);
                }
                // The incoming address is the recycled node's leftover content; the
                // allocation loop overwrites it (08AE1B4D copies the new first address to
                // +0x10). The slot's own previous block is kept for the overwrite trace.
                let previous = if address != 0 {
                    let slot_address = unsafe { node.add(0x10).cast::<usize>().read_unaligned() };
                    let known = stale_first_row(index, slot_address, address)
                        .then(|| leases.prior_slot_use(allocator, segment, address))
                        .flatten();
                    if known.is_none() {
                        let live = leases.live.get(&address);
                        sv_core::startup_guard_log::observe_once(
                            "stream scratch stale allocation row",
                            u64::from(index == 0) << 1 | u64::from(live.is_some()),
                            || format!(
                                "stream {stream_id:#x} order {order} row {index}: incoming address {address:#x} (slot +10 {slot_address:#x}, live lease of stream {}) is leftover node content; overwritten by the allocation",
                                live.map_or_else(|| "-".to_owned(), |lease| format!("{:#x}", lease.segment.stream_id)),
                            ),
                        );
                    }
                    known
                } else {
                    None
                };
                admitted_bytes += segment.bytes;
                remaining.push(PlannedSegment {
                    segment,
                    region,
                    class,
                    row: index,
                    logical_bytes: stock_scratch_size(logical_bytes),
                    previous,
                    kind: PlanKind::Allocate,
                });
            }
        }
    }
    if described + 1 != credits as usize || remaining.is_empty() {
        scope_refusal!(
            "credit-total",
            -1,
            " described={described} planned={}",
            remaining.len()
        );
    }
    Ok((remaining, admitted_bytes))
}

fn install_scope<S>(
    archive_slot: &ArchiveSlot<S>,
    allocator: usize,
    credits: u32,
    remaining: Vec<PlannedSegment>,
    admitted_bytes: u64,
) -> i32 {
    macro_rules! scope_refusal {
        ($reason:expr, $result:expr, $($detail:tt)*) => {
            return trace_admission($reason, $result, credits, "scope", || format!($($detail)*))
        };
    }
    SCOPE.with_borrow_mut(|current| {
        if current.is_some() {
            scope_refusal!("reentrant-scope", 0, " planned={}", remaining.len());
        }
        let Ok(mut owner) = archive_slot.lock() else {
            scope_refusal!("bank-owner-lock", 0, " planned={}", remaining.len());
        };
        let Some(owner) = owner.as_mut() else {
            scope_refusal!("bank-owner-missing", 0, " planned={}", remaining.len());
        };
        let bank = &mut owner.bank;
        if bank.progress().source_failed() {
            scope_refusal!("bank-source-failed", 0, " planned={}", remaining.len());
        }
        let lane = match bank.reserve_shared_lane() {
            Ok(lane) => lane,
            Err(error) => {
                scope_refusal!(
                    format_args!("bank-{error:?}"),
                    0,
                    " planned={}",
                    remaining.len()
                );
            }
        };
        *current = Some(Scope {
            allocator,
            lane,
            credits,
            admitted: remaining.len(),
            admitted_bytes,
            remaining,
            recorded: 0,
            recorded_bytes: 0,
            failed: false,
        });
        1
    })
}

fn record_scratch<T, S>(
    archive_slot: &ArchiveSlot<S>,
    scope: &mut Scope,
    bytes: u64,
    perform: impl FnOnce() -> Option<T>,
) -> Option<T> {
    let mut owner = archive_slot.lock().ok()?;
    let bank = &mut owner.as_mut()?.bank;
    let output = bank
        .admit_operation(scope.lane, bytes, |key| {
            let output = perform().ok_or(())?;
            let receipt = unsafe { OperationReceipt::registered(key, Box::new(ResidentScratch)) };
            Ok::<_, ()>((receipt, output))
        })
        .ok()?;
    scope.recorded += 1;
    scope.recorded_bytes += bytes;
    Some(output)
}

#[cold]
fn trace_call(reason: &str, operation: &str, credits: u32, node: *const u8, segment: Segment, detail: impl FnOnce() -> String) {
    trace_admission(reason, 0, credits, operation, || {
        let rows = if node.is_null() {
            String::new()
        } else {
            let count = unsafe { usize::from(node.add(8).read()) + usize::from(node.add(9).read()) };
            (0..count.min(4))
                .map(|row| unsafe {
                    let row_ptr = node.add(0x18 + row * 0x18);
                    format!(
                        " row{row}={:#x}/{:#x}/{:#x}",
                        row_ptr.cast::<u64>().read_unaligned(),
                        row_ptr.add(8).cast::<u64>().read_unaligned(),
                        row_ptr.add(16).cast::<u64>().read_unaligned()
                    )
                })
                .collect()
        };
        format!(
            " node={node:p} id={:#x} order={} address={:#x} bytes={:#x}{}{rows}",
            segment.stream_id,
            segment.order,
            segment.address,
            segment.bytes,
            detail()
        )
    });
}

/// Return a committed CPU address. MAX replays the original allocator and zero
/// is an actual allocation failure for the verified native scope.
///
/// # Safety
/// The bridge passes the original allocator and owning node at 08AE1991.
pub unsafe fn alloc_startup_stream_scratch<S>(
    archive_slot: &ArchiveSlot<S>,
    image: *const u8,
    allocator: *mut u8,
    bytes: u64,
    node: *const u8,
) -> usize {
    SCOPE.with_borrow_mut(|current| {
        let Some(scope) = current.as_mut() else {
            return usize::MAX;
        };
        let segment = Segment {
            node: node.addr(),
            stream_id: if node.is_null() { 0 } else { unsafe { node.cast::<u32>().read_unaligned() } },
            order: if node.is_null() { 0 } else { unsafe { node.add(0x98).cast::<u64>().read_unaligned() } },
            address: 0,
            bytes,
        };
        if image.is_null() || allocator.addr() != scope.allocator || node.is_null() {
            scope.failed = true;
            trace_call("allocate-call-scope", "allocate-call", scope.credits, node, segment, || {
                format!(" allocator={allocator:p} scope_allocator={:#x}", scope.allocator)
            });
            return 0;
        }
        // Stock visits a node's allocation rows in descriptor order. Sizes
        // alone cannot distinguish equally sized class-5 and class-6 spans.
        let Some(index) = scope.remaining.iter().position(|entry| {
            entry.kind == PlanKind::Allocate && entry.segment.node == segment.node
        }) else {
            scope.failed = true;
            trace_call("allocate-call-unplanned", "allocate-call", scope.credits, node, segment, String::new);
            return 0;
        };
        let plan = &scope.remaining[index];
        if plan.segment != segment {
            let planned = plan.segment;
            let planned_row = plan.row;
            scope.failed = true;
            trace_call("allocate-call-plan-mismatch", "allocate-call", scope.credits, node, segment, || {
                format!(
                    " planned_id={:#x} planned_order={} planned_bytes={:#x} planned_row={}",
                    planned.stream_id, planned.order, planned.bytes, planned_row
                )
            });
            return 0;
        }
        let logical_bytes = plan.logical_bytes;
        let region = plan.region;
        let class = plan.class;
        let row = plan.row;
        let previous = plan.previous;
        let lane = scope.lane;
        let trace = scratch_trace_enabled();
        let output = record_scratch(archive_slot, scope, bytes, || {
            let mut leases = LEASES.lock().ok()?;
            // Trace only: the incoming row content is overwritten whatever it named.
            let previous_live = previous.filter(|_| trace).map(|previous| {
                leases.live.get(&previous.segment.address).is_some_and(|lease| {
                    lease.reservation == previous.reservation
                })
            });
            leases.live.try_reserve(1).ok()?;
            leases.published.try_reserve(1).ok()?;
            leases.released.try_reserve(1).ok()?;
            let slot_key = (allocator.addr(), segment.node);
            let mut memory = STREAMING_MEMORY.lock().ok()?;
            let memory = memory.owner_mut()?;
            let reservation = memory.reserve(RangeRequest {
                bytes, alignment: class.alignment(), access: Access::Cpu,
            }).ok()?;
            if memory.publish_cpu(reservation.id).is_err() {
                let _ = memory.cancel(reservation.id);
                return None;
            }
            let Ok(backing) = memory.cpu_bytes_mut(reservation.id) else {
                let _ = unsafe { memory.release_unborrowed_cpu(reservation) };
                return None;
            };
            let address = backing.as_mut_ptr().addr();
            let segment = Segment { address, ..segment };
            leases.live.insert(address, Lease {
                owner: allocator.addr(),
                segment,
                region,
                class,
                logical_bytes,
                reservation,
                lane,
                release_order_floor: segment.order,
                read_pinned: false,
                exchanging: false,
            });
            leases.released.entry(release_key(allocator.addr(), segment)).or_insert(None);
            // The slot keeps its first row's address at +0x10/+0x20 (08AE1B4D), class 5
            // for file-backed nodes and class 6 for a physical dummy-module node.
            if row == 0 {
                leases.published.insert(slot_key, PublishedScratch { segment, reservation });
            }
            Some((address, previous_live))
        });
        let Some((address, previous_live)) = output else {
            // Native owner or budget failure: stock's failed row (address 0, failure flag).
            scope.failed = true;
            trace_call("allocate-failed", "allocate-call", scope.credits, node, segment, || {
                format!(" row={row} class={class:?} recorded={} recorded_bytes={:#x}", scope.recorded, scope.recorded_bytes)
            });
            return 0;
        };
        scope.remaining.remove(index);
        // No deferred mapping is required for a committed CPU range.
        unsafe { allocator.add(0x31).write(0) };
        if trace {
            eprintln!(
                "SkylineVice alternate stream scratch CPU ID {:#x} node {:p} order {} bytes {bytes:#x} at {address:#x}",
                segment.stream_id, node, segment.order
            );
            if class == ScratchClass::ResourceStaging {
                eprintln!("SkylineVice alternate resource staging region {region:#x} at {address:#x}");
            }
            if let (Some(previous), Some(live)) = (previous, previous_live) {
                let state = if live { "live" } else { "retired" };
                eprintln!(
                    "SkylineVice overwrote prior {state} alternate stream scratch address {:#x} during slot reuse",
                    previous.segment.address,
                );
            }
        }
        address
    })
}

fn release_scratch(
    allocator: usize,
    segment: Segment,
    whole_result: bool,
    expected: Option<Reservation>,
    rollback_lane: Option<LaneToken>,
) -> i32 {
    let Ok(mut leases) = LEASES.lock() else {
        return 0;
    };
    if leases.is_duplicate_release(allocator, segment) {
        return 0;
    }
    let Some(lease) = leases.live.get(&segment.address) else {
        return if expected.is_some() || rollback_lane.is_some() {
            0
        } else {
            -1
        };
    };
    if lease.read_pinned
        || !lease.matches_release(allocator, segment, whole_result)
        || expected.is_some_and(|reservation| lease.reservation != reservation)
        || rollback_lane.is_some_and(|lane| lease.lane != lane)
    {
        return 0;
    }
    let retired = lease.segment;
    let reservation = lease.reservation;
    let Some(last_released) = leases.released.get_mut(&release_key(allocator, retired)) else {
        return 0;
    };
    let Ok(mut memory) = STREAMING_MEMORY.lock() else {
        return 0;
    };
    let Some(memory) = memory.owner_mut() else {
        return 0;
    };
    // This is the original last-use or cancellation path, after the
    // worker has stopped handing out the address.
    let completed = memory.completed_frontier();
    if unsafe { memory.retire(reservation.id, completed) }.is_err()
        || unsafe { memory.collect_completed(completed) }.is_err()
    {
        return 0;
    }
    if scratch_trace_enabled() {
        eprintln!(
            "SkylineVice released alternate stream scratch ID {:#x} node {:#x} order {} bytes {:#x} at {:#x}",
            retired.stream_id, segment.node, segment.order, segment.bytes, segment.address
        );
    }
    *last_released = Some(segment.order);
    if let Some(lease) = leases.live.remove(&segment.address) {
        if leases.retired.len() == RETIRED_HISTORY {
            leases.retired.pop_front();
        }
        leases.retired.push_back((segment.address, lease.reservation.requested_bytes));
    }
    1
}

/// Inspect the original relocation source before dispatching its store callback.
/// A positive result identifies retained native staging that requires the
/// engine's native consumer. Zero leaves descriptors without class 6 stock.
/// A negative result is an invalid or unsupported relocation source.
///
/// # Safety
/// The bridge supplies the current worker-owned node from the relocation call
/// at 08AE5506, before its descriptor set can move to another owner.
pub unsafe extern "sysv64" fn startup_resource_staging(node: *const u8) -> i32 {
    // A negative result ends in the caller's UD2 (08AE5503 thunk): name the
    // failing row synchronously, the relay queue does not survive the stop.
    fn refused(reason: std::fmt::Arguments<'_>) -> i32 {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice resource staging refused: {reason}"
        ));
        -1
    }
    if node.is_null() {
        return refused(format_args!("null node"));
    }
    let first = usize::from(unsafe { node.add(8).read() });
    let second = usize::from(unsafe { node.add(9).read() });
    if second == 0 {
        return 0;
    }
    let stream_id = unsafe { node.cast::<u32>().read_unaligned() };
    let order = unsafe { node.add(0x98).cast::<u64>().read_unaligned() };
    let explicit = unsafe { node.add(0xa).cast::<u16>().read_unaligned() };
    if first + second > 4 || explicit != 0 {
        return refused(format_args!(
            "ID {stream_id:#x} order {order}: shape class5={first} class6={second} explicit={explicit:#x}"
        ));
    }
    let Ok(leases) = LEASES.lock() else {
        return refused(format_args!("lease registry poisoned"));
    };
    for index in first..first + second {
        let row = unsafe { node.add(0x18 + index * 0x18) };
        let region = unsafe { row.cast::<u64>().read_unaligned() };
        let address = unsafe { row.add(8).cast::<usize>().read_unaligned() };
        let bytes = unsafe { row.add(16).cast::<u64>().read_unaligned() };
        let Some(lease) = leases.live.get(&address) else {
            return refused(format_args!(
                "ID {stream_id:#x} order {order} node {node:p} row {index}: no live lease at {address:#x} (region {region:#x}, bytes {bytes:#x})"
            ));
        };
        observe_region("stream scratch resource staging region", lease, region, index);
        // The class-6 consumer needs a block recorded as class 6 at allocation.
        if !(lease.class == ScratchClass::ResourceStaging
            && !lease.read_pinned
            && !lease.exchanging
            && lease.segment.node == node.addr()
            && lease.segment.stream_id == stream_id
            && lease.segment.order <= order
            && lease.segment.bytes == stock_allocation_size(ScratchClass::ResourceStaging, bytes))
        {
            return refused(format_args!(
                "ID {stream_id:#x} order {order} node {node:p} row {index}: region {region:#x} address {address:#x} bytes {bytes:#x}; lease class {:?} region {:#x} node {:#x} id {:#x} order {} bytes {:#x} logical {:#x} pinned {} exchanging {}",
                lease.class, lease.region, lease.segment.node, lease.segment.stream_id, lease.segment.order,
                lease.segment.bytes, lease.logical_bytes, lease.read_pinned, lease.exchanging
            ));
        }
    }
    1
}

/// # Safety
/// The original scratch release caller supplies its node and its last-use
/// address. Native pointers can only retire through this callback.
pub unsafe fn release_startup_stream_scratch<S>(
    archive_slot: &ArchiveSlot<S>,
    allocator: *const u8,
    address: usize,
    bytes: u64,
    node: *const u8,
) -> i32 {
    if node.is_null() || address == 0 {
        return -1;
    }
    let segment = Segment {
        node: node.addr(),
        stream_id: unsafe { node.cast::<u32>().read_unaligned() },
        order: unsafe { node.add(0x98).cast::<u64>().read_unaligned() },
        address,
        bytes,
    };
    let whole_result = unsafe { whole_result_release(node, address) };
    let (result, credits) = SCOPE.with_borrow_mut(|current| {
        let Some(scope) = current.as_mut() else {
            return (release_scratch(allocator.addr(), segment, whole_result, None, None), 0);
        };
        let credits = scope.credits;
        if scope.allocator != allocator.addr() {
            scope.failed = true;
            return (0, credits);
        }
        if let Some(index) = scope
            .remaining
            .iter()
            .position(|entry| entry.kind != PlanKind::Allocate && entry.segment == segment)
        {
            let released = match scope.remaining[index].kind {
                // Accounted exactly like a released row (one recorded operation of its
                // bytes, plan entry consumed); no native free.
                PlanKind::ReleaseUnowned if bytes == 0 => Some(()),
                PlanKind::ReleaseUnowned => record_scratch(archive_slot, scope, bytes, || Some(())),
                PlanKind::Release(expected) => record_scratch(archive_slot, scope, bytes, || {
                    (release_scratch(allocator.addr(), segment, whole_result, Some(expected), None) == 1)
                        .then_some(())
                }),
                PlanKind::Allocate => None,
            };
            if released.is_some() {
                scope.remaining.remove(index);
                return (1, credits);
            }
            scope.failed = true;
            return (0, credits);
        }
        // The original rollback can release an allocation from this scope
        // immediately after a later segment cannot be staged.
        (
            release_scratch(
                allocator.addr(),
                segment,
                whole_result,
                None,
                Some(scope.lane),
            ),
            credits,
        )
    });
    if result == 0 {
        // The release thunks stop on 0 (INT 41): name the row and the lease first.
        trace_call("release-call-failed", "release-call", credits, node, segment, || {
            let leases = LEASES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            leases.live.get(&address).map_or_else(
                || " lease=-".to_owned(),
                |lease| format!(
                    " lease={} region={:#x} class={:?} logical={:#x} pinned={} exchanging={} whole_result={whole_result}",
                    AdmissionReservation::new(lease.reservation, lease.segment),
                    lease.region, lease.class, lease.logical_bytes, lease.read_pinned, lease.exchanging
                ),
            )
        });
    }
    result
}

fn scope_complete(remaining: &[PlannedSegment]) -> bool {
    remaining.iter().all(|entry| {
        let unowned = entry.kind == PlanKind::ReleaseUnowned;
        if unowned {
            let segment = entry.segment;
            sv_core::startup_guard_log::observe_once(
                "stream scratch unowned release not called back",
                u64::from(segment.stream_id),
                || format!(
                    "stream {:#x} order {} node {:#x}: unowned release row {:#x} ({:#x} bytes) was not called back before finish; it needed no native work",
                    segment.stream_id, segment.order, segment.node, segment.address, segment.bytes
                ),
            );
        }
        unowned
    })
}

/// Complete the nonblocking operation scope and let the stock worker
/// continue selecting file work, parsing results and signaling its waiters.
pub fn finish_startup_stream_scratch<S>(
    archive_slot: &ArchiveSlot<S>,
) -> i32 {
    let Some(scope) = SCOPE.with_borrow_mut(Option::take) else {
        return -1;
    };
    let serial = scope.lane.serial();
    let (result, status) = (|| {
        let Ok(mut owner) = archive_slot.lock() else {
            return (0, "bank-owner-lock");
        };
        let Some(owner) = owner.as_mut() else {
            return (0, "bank-owner-missing");
        };
        let bank = &mut owner.bank;
        // Complete when nothing failed and every plan entry left is an unowned release
        // row: those need no native work (nothing to free), so their missing callback
        // leaves no lease, reservation or receipt behind. A leftover allocation or
        // native release keeps the failure result.
        let complete = !scope.failed && scope_complete(&scope.remaining);
        if scope.recorded == 0 {
            let _ = bank.cancel_empty(scope.lane);
            return (i32::from(complete), "empty");
        }
        if bank.submit(scope.lane).is_err() {
            return (0, "submit-failed");
        }
        let retired = bank.advance_completed_through(serial);
        (i32::from(complete), if retired { "retired" } else { "submitted" })
    })();
    // Each recorded operation produced a synchronous CPU receipt. Its lane
    // may still be submitted while an earlier FIFO dependency is outstanding.
    let _ = writeln!(
        std::io::stderr().lock(),
        "SkylineVice alternate stream scratch group serial={serial} credits={} admitted={} admitted_bytes={:#x} completed={} completed_bytes={:#x} lane={status} result={result}",
        scope.credits,
        scope.admitted,
        scope.admitted_bytes,
        scope.recorded,
        scope.recorded_bytes
    );
    result
}

/// Recover the allocation fence for the stock stage-seven list when there is
/// no pending stock APR serial. The caller retains the original promotion loop.
///
/// Returns 0 for the stock/no-work route, 1 for ready native allocations,
/// 2 for a genuine pending FIFO receipt, and -1 for inconsistent native work.
///
/// # Safety
/// The alternate worker at 08AE118B owns `pool` and its rebuilt stage-seven
/// list for the duration of this call. `image` is the loaded title image.
pub unsafe fn startup_scratch_stage_seven<S>(
    archive_slot: &ArchiveSlot<S>,
    image: *const u8,
    pool: *const u8,
) -> i32 {
    fn refused(reason: std::fmt::Arguments<'_>) -> i32 {
        let _ = writeln!(
            std::io::stderr().lock(),
            "SkylineVice alternate stream stage-seven refused: {reason}"
        );
        -1
    }

    if image.is_null() || pool.is_null() {
        return refused(format_args!("missing image or pool"));
    }
    let bank = unsafe { image.add(bank_rva()).cast::<*const u8>().read_unaligned() };
    if bank.is_null() || unsafe { bank.add(PRIMARY_POOL) } != pool {
        return 0;
    }
    let count = unsafe { pool.add(0x74).cast::<u32>().read_unaligned() } as usize;
    if count == 0 || unsafe { pool.add(0x80).cast::<u64>().read_unaligned() } != 0 {
        return 0;
    }
    let capacity = unsafe { pool.add(0xc).cast::<u32>().read_unaligned() } as usize;
    let stride = unsafe { pool.add(8).cast::<u32>().read_unaligned() } as usize;
    let base = unsafe { pool.cast::<*const u8>().read_unaligned() };
    let list = unsafe { pool.add(0x78).cast::<*const *const u8>().read_unaligned() };
    if count > capacity
        || capacity > SLOT_LIMIT
        || stride != SLOT_BYTES
        || base.is_null()
        || list.is_null()
    {
        return refused(format_args!(
            "invalid list geometry count={count} capacity={capacity} stride={stride:#x} base={base:p} list={list:p}"
        ));
    }
    let allocator = unsafe { bank.add(SCRATCH_ALLOCATOR) }.addr();
    let Ok(mut owner) = archive_slot.lock() else {
        return refused(format_args!("archive owner lock poisoned"));
    };
    let Ok(leases) = LEASES.lock() else {
        return refused(format_args!("scratch lease lock poisoned"));
    };
    let mut latest_serial = None;
    let mut unmatched = None;
    for index in 0..count {
        let node = unsafe { list.add(index).read_unaligned() };
        let Some(offset) = node.addr().checked_sub(base.addr()) else {
            return refused(format_args!(
                "node {index} at {node:p} precedes pool {base:p}"
            ));
        };
        if offset % stride != 0
            || offset / stride >= capacity
            || unsafe { node.add(0xa0).read() } != 7
        {
            return refused(format_args!(
                "node {index} at {node:p} is outside the stage-seven slots"
            ));
        }
        let rows = unsafe { usize::from(node.add(8).read()) + usize::from(node.add(9).read()) };
        if rows == 0 || rows > 4 || unsafe { node.add(0xa).cast::<u16>().read_unaligned() } != 0 {
            unmatched.get_or_insert((node, None));
            continue;
        }
        let stream_id = unsafe { node.cast::<u32>().read_unaligned() };
        let order = unsafe { node.add(0x98).cast::<u64>().read_unaligned() };
        let prefix = unsafe { u64::from(node.add(0x8b).read()) };
        for i in 0..rows {
            let row = unsafe { node.add(0x18 + i * 0x18).cast::<u64>() };
            let region = unsafe { row.read_unaligned() };
            let address = unsafe { row.add(1).read_unaligned() } as usize;
            let bytes = unsafe { row.add(2).read_unaligned() };
            let Some(lease) = leases.live.get(&address) else {
                unmatched.get_or_insert((node, Some(address)));
                continue;
            };
            let Some(allocated) = bytes.checked_add(if i == 0 { prefix } else { 0 }) else {
                return refused(format_args!(
                    "native row {i} length overflows for ID {stream_id:#x}, order {order}"
                ));
            };
            observe_region("stream scratch stage-seven region", lease, region, i);
            // A small row is promoted through the class-5 small-page step only
            // (startup_scratch_promote_small_row); a class-6 small lease has no native
            // promotion and stock would look up a console page record for it.
            if !matches!(bytes, 1..=MAX_SEGMENT_BYTES)
                || allocated > MAX_SEGMENT_BYTES
                || (bytes <= SMALL_LIMIT && lease.class != ScratchClass::Cpu)
                || lease.read_pinned
                || lease.exchanging
                || lease.owner != allocator
                || lease.segment
                    != (Segment {
                        node: node.addr(),
                        stream_id,
                        order,
                        address,
                        bytes: stock_allocation_size(lease.class, allocated),
                    })
                || lease.logical_bytes != stock_scratch_size(bytes)
                || (i == 0 && unsafe { node.add(0x10).cast::<usize>().read_unaligned() } != address)
            {
                return refused(format_args!(
                    "native lease mismatch at row {i}, node {node:p}, ID {stream_id:#x}, order {order}, region {region:#x}, address {address:#x}, bytes {bytes:#x}; lease class {:?} node {:#x} id {:#x} order {} bytes {:#x} logical {:#x} pinned {} exchanging {} owner {}",
                    lease.class, lease.segment.node, lease.segment.stream_id, lease.segment.order,
                    lease.segment.bytes, lease.logical_bytes, lease.read_pinned, lease.exchanging,
                    lease.owner == allocator
                ));
            }
            let serial = lease.lane.serial();
            latest_serial = Some(latest_serial.map_or(serial, |latest: u64| latest.max(serial)));
        }
    }
    drop(leases);
    let Some(serial) = latest_serial else {
        return 0;
    };
    let Some(owner) = owner.as_mut() else {
        return refused(format_args!("missing native bank for serial {serial}"));
    };
    if let Some((node, address)) = unmatched {
        return refused(format_args!(
            "mixed list for native serial {serial}: unmatched node {node:p}, address {address:#x?}"
        ));
    }
    if owner.bank.progress().source_failed() {
        return refused(format_args!("native source failed before serial {serial}"));
    }
    if owner.bank.advance_completed_through(serial) {
        static LOGGED_FIRST_PROMOTION: AtomicBool = AtomicBool::new(false);
        if !LOGGED_FIRST_PROMOTION.swap(true, Ordering::Relaxed) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "SkylineVice alternate stream stage-seven ready count={count} native_serial={serial}"
            );
        }
        1
    } else {
        2
    }
}

/// Handle the small-page step in the original stage-seven promotion loop.
/// One skips only the console page-record lookup when the exact native
/// backing is already committed and its FIFO receipt has retired.
///
/// # Safety
/// At 08AE12E1, the alternate worker owns the live node and current row.
pub unsafe fn startup_scratch_promote_small_row<S>(
    archive_slot: &ArchiveSlot<S>,
    image: *const u8,
    node: *const u8,
    index: usize,
) -> i32 {
    // -1 ends in the thunk's UD2 (cmp eax,1; ja ud2): name the row first.
    fn refused(reason: std::fmt::Arguments<'_>) -> i32 {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice stage-seven small row refused: {reason}"
        ));
        -1
    }
    if node.is_null() || index >= 4 {
        return refused(format_args!("node {node:p} row {index}"));
    }
    let row = unsafe { node.add(0x18 + index * 0x18).cast::<u64>() };
    let address = unsafe { row.add(1).read_unaligned() } as usize;
    let Ok(owner) = archive_slot.lock() else {
        return refused(format_args!("archive owner lock poisoned"));
    };
    let Ok(leases) = LEASES.lock() else {
        return refused(format_args!("scratch lease lock poisoned"));
    };
    let Some(lease) = leases.live.get(&address) else {
        return 0;
    };
    let Some(allocator) = (unsafe { primary_scratch_allocator(image, &[node]) }) else {
        return refused(format_args!("node {node:p} is outside the primary pool"));
    };
    let first = usize::from(unsafe { node.add(8).read() });
    let second = usize::from(unsafe { node.add(9).read() });
    let region = unsafe { row.read_unaligned() };
    let bytes = unsafe { row.add(2).read_unaligned() };
    let prefix = if index == 0 {
        u64::from(unsafe { node.add(0x8b).read() })
    } else {
        0
    };
    let Some(allocated) = bytes.checked_add(prefix) else {
        return refused(format_args!("node {node:p} row {index}: size overflow"));
    };
    let segment = Segment {
        node: node.addr(),
        stream_id: unsafe { node.cast::<u32>().read_unaligned() },
        order: unsafe { node.add(0x98).cast::<u64>().read_unaligned() },
        address,
        bytes: stock_allocation_size(ScratchClass::Cpu, allocated),
    };
    observe_region("stream scratch promote small row region", lease, region, index);
    // The small-page step promotes a class-5 row only: the lease must be the exact
    // committed class-5 block of this node and generation, not pinned or exchanging.
    if first + second > 4
        || index >= first
        || lease.class != ScratchClass::Cpu
        || unsafe { node.add(0xa0).read() } != 7
        || unsafe { node.add(0xa).cast::<u16>().read_unaligned() } != 0
        || (index == 0 && unsafe { node.add(0x10).cast::<usize>().read_unaligned() } != address)
        || !(1..=SMALL_LIMIT).contains(&bytes)
        || lease.owner != allocator
        || lease.segment != segment
        || lease.logical_bytes != stock_scratch_size(bytes)
        || lease.reservation.requested_bytes != segment.bytes
        || lease.exchanging
        || lease.read_pinned
    {
        return refused(format_args!(
            "node {node:p} row {index} id {:#x} order {} class5={first} class6={second} region {region:#x} address {address:#x} bytes {bytes:#x} prefix {prefix:#x}; lease class {:?} node {:#x} id {:#x} order {} bytes {:#x} logical {:#x} requested {:#x} pinned {} exchanging {} owner {}",
            segment.stream_id, segment.order, lease.class, lease.segment.node, lease.segment.stream_id,
            lease.segment.order, lease.segment.bytes, lease.logical_bytes, lease.reservation.requested_bytes,
            lease.read_pinned, lease.exchanging, lease.owner == allocator
        ));
    }
    let Some(owner) = owner.as_ref() else {
        return refused(format_args!("missing native bank"));
    };
    if owner.bank.progress().source_failed() || owner.bank.completed_serial() < lease.lane.serial()
    {
        return refused(format_args!(
            "id {:#x} order {} block {address:#x}: source failed {} or receipt serial {} not retired (completed {})",
            segment.stream_id, segment.order, owner.bank.progress().source_failed(),
            lease.lane.serial(), owner.bank.completed_serial()
        ));
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming_memory::StartupStreamingMemory;
    use std::convert::Infallible;

    #[test]
    fn terminal_release_has_the_mounted_logical_size() {
        assert!(release_size_matches(0xa60, 0xa60, 0xa58, true));
        assert!(release_size_matches(0x26430, 0x26430, 0x26428, true));
        assert!(release_size_matches(0xa68, 0xa60, 0xa68, false));
        assert!(release_size_matches(0xa68, 0xa60, 0xa60, false));
        assert!(!release_size_matches(0xa60, 0xa60, 0xa58, false));
        assert!(!release_size_matches(0xa60, 0xa60, 0xa50, true));
        assert!(!release_size_matches(0xa60, 0xa60, 0xa61, true));
    }

    #[test]
    fn cumulative_offset_rows_plan_in_descriptor_order() {
        // 02C21874 writes class 5's wide span, then 02C2180E its tail at the cumulative
        // logical offset; the planner keeps them in row order whatever the first qwords say.
        let mut spec = NodeSpec::one(0x36e7, 7, 5, Row { region: CPU_CLASS, address: 0, bytes: 0x20000 });
        spec.class5 = 2;
        spec.rows.push(Row { region: 0x5002_0000, address: 0, bytes: 0xf2c0 });
        let pool = FakePool::new(&[], &[spec]);
        let (remaining, _) = plan(&ScratchLeases::default(), 0x1000, &pool, 3).ok().unwrap();
        assert_eq!(remaining.iter().map(|entry| entry.row).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(remaining[1].segment.bytes, 0xf2c0);
    }

    #[test]
    fn resource_staging_keeps_the_wide_and_tail_spans_in_class_six() {
        // valid_size still bounds the exchange spans (plan_exchange).
        let class = ScratchClass::ResourceStaging;
        assert!(class.valid_size(0x530000));
        assert!(class.valid_size(0x7000));
        // Boot r77q, ID 0x36e7: class-6 rows (0x60000000, 0x20000) and
        // (0x60020000, 0xaf00). Stock 02C21620 masks the tail with 0xFFF0.
        assert!(class.valid_size(0xaf00));
        assert!(class.valid_size(0x7010));
        // Dummy-module physical rows carry the pool entry's byte size
        // (02C21620 via 02C214C0), e.g. the 4K Bink luma plane.
        assert!(class.valid_size(0x7e9000));
        assert!(!class.valid_size(0));
        assert!(!class.valid_size(MAX_SEGMENT_BYTES + 1));
    }

    #[test]
    fn a_reused_slot_keeps_its_stale_first_address_for_either_class() {
        // Class-6-only dummy nodes (first_class 0) reuse slots too: r77q
        // slot 464, ID 0x2ee9, row (0x60000000, stale, 0x7e9000), +0x10 equal.
        assert!(stale_first_row(0, 0x1003_1ed0_000, 0x1003_1ed0_000));
        assert!(!stale_first_row(1, 0x1003_1ed0_000, 0x1003_1ed0_000));
        assert!(!stale_first_row(0, 0x1003_1ed0_000, 0x1003_1ee0_000));
    }

    #[test]
    fn new_request_can_reuse_a_slot_without_taking_its_prior_lease() {
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 3).unwrap();
        let memory = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let mut leases = ScratchLeases::default();
        let owner = 2;
        let old = Segment {
            node: 1,
            stream_id: 0xa,
            order: 0,
            address: 0x1000,
            bytes: 0x290,
        };
        let mut publish = |leases: &mut ScratchLeases, segment: Segment| {
            let reservation = memory
                .reserve(RangeRequest {
                    bytes: segment.bytes,
                    alignment: 16,
                    access: Access::Cpu,
                })
                .unwrap();
            let publication = PublishedScratch {
                segment,
                reservation,
            };
            leases.live.insert(
                segment.address,
                Lease {
                    owner,
                    segment,
                    region: CPU_CLASS,
                    class: ScratchClass::Cpu,
                    logical_bytes: segment.bytes,
                    reservation,
                    lane,
                    release_order_floor: segment.order,
                    read_pinned: false,
                    exchanging: false,
                },
            );
            leases.published.insert((owner, segment.node), publication);
            publication
        };

        let first = publish(&mut leases, old);
        let successor = Segment {
            stream_id: 0x529fd,
            order: 6,
            address: 0x2000,
            ..old
        };
        assert!(leases.prior_slot_use(owner, successor, old.address) == Some(first));
        assert!(
            leases
                .prior_slot_use(owner + 1, successor, old.address)
                .is_none()
        );
        assert!(leases.prior_slot_use(owner, old, old.address).is_none());
        let next = publish(&mut leases, successor);
        assert!(leases.live.get(&old.address).unwrap().reservation == first.reservation);

        let release = Segment {
            order: 9,
            ..successor
        };
        assert!(
            leases
                .live
                .get(&successor.address)
                .unwrap()
                .matches_release(owner, release, false)
        );
        leases.live.remove(&successor.address);
        leases
            .released
            .insert(release_key(owner, release), Some(release.order));

        let recycled = Segment {
            stream_id: 0x3f,
            order: 10,
            ..successor
        };
        assert!(
            leases
                .prior_slot_use(owner, release, successor.address)
                .is_none()
        );
        assert!(leases.prior_slot_use(owner, recycled, successor.address) == Some(next));
        assert!(
            leases
                .prior_slot_use(owner, recycled, old.address)
                .is_none()
        );
        publish(&mut leases, recycled);
        let current = leases.live.get(&recycled.address).unwrap();
        assert_ne!(current.reservation, next.reservation);
        // r132: a block is matched by owner, address and size; the stale replay of the
        // earlier release is caught by the per-stream release order instead.
        assert!(current.matches_release(owner, release, false));
        assert!(leases.is_duplicate_release(owner, release));
        assert!(!leases.is_duplicate_release(owner, recycled));
        assert!(current.matches_release(owner, recycled, false));
    }

    #[test]
    fn stock_payload_swap_rebinds_both_exact_reservations() {
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 4).unwrap();
        let memory = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let owner = 2;
        let mut leases = ScratchLeases::default();
        let mut nodes = [[0u8; SLOT_BYTES]; 2];
        let mut original = Vec::new();
        for (index, (bytes, logical_bytes)) in [(0x6e50u64, 0x6e50u64), (0x2ddb0, 0x2dda8)]
            .into_iter()
            .enumerate()
        {
            let reservation = memory
                .reserve(RangeRequest {
                    bytes,
                    alignment: 16,
                    access: Access::Cpu,
                })
                .unwrap();
            memory.publish_cpu(reservation.id).unwrap();
            let address = memory
                .cpu_bytes_mut(reservation.id)
                .unwrap()
                .as_mut_ptr()
                .addr();
            let node = &mut nodes[index];
            let stream_id = 0x55481u32;
            let order = [116u64, 579][index];
            node[0..4].copy_from_slice(&stream_id.to_le_bytes());
            node[8] = 1;
            node[0x10..0x18].copy_from_slice(&address.to_le_bytes());
            node[0x18..0x20].copy_from_slice(&CPU_CLASS.to_le_bytes());
            node[0x20..0x28].copy_from_slice(&address.to_le_bytes());
            node[0x28..0x30].copy_from_slice(&logical_bytes.to_le_bytes());
            node[0x98..0xa0].copy_from_slice(&order.to_le_bytes());
            let segment = Segment {
                node: node.as_ptr().addr(),
                stream_id,
                order,
                address,
                bytes,
            };
            leases.published.insert(
                (owner, segment.node),
                PublishedScratch {
                    segment,
                    reservation,
                },
            );
            leases.live.insert(
                address,
                Lease {
                    owner,
                    segment,
                    region: CPU_CLASS,
                    class: ScratchClass::Cpu,
                    logical_bytes,
                    reservation,
                    lane,
                    release_order_floor: order,
                    read_pinned: index == 0,
                    exchanging: false,
                },
            );
            original.push((segment, reservation));
        }
        let snapshot = |nodes: &[[u8; SLOT_BYTES]; 2]| unsafe {
            nodes
                .each_ref()
                .map(|node| ExchangeNode::read(node.as_ptr()))
        };
        assert!(leases.plan_exchange(owner, snapshot(&nodes)).is_err());
        leases
            .live
            .get_mut(&original[0].0.address)
            .unwrap()
            .read_pinned = false;
        let exchange = leases
            .plan_exchange(owner, snapshot(&nodes))
            .unwrap()
            .unwrap();
        let [left, right] = &mut nodes;
        left[8..0x78].swap_with_slice(&mut right[8..0x78]);
        assert!(leases.commit_exchange(exchange, snapshot(&nodes)));
        for (slot, (old, reservation)) in original.iter().copied().enumerate() {
            let new_node = nodes[1 - slot].as_ptr().addr();
            let lease = &leases.live[&old.address];
            assert_eq!(lease.reservation, reservation);
            assert_eq!(
                leases.published[&(owner, new_node)].reservation,
                reservation
            );
            // r132: the releasing node may differ from the one holding the block now.
            assert!(lease.matches_release(owner, Segment { order: 684, ..old }, true));
            let bytes = if slot == 1 { 0x2dda8 } else { old.bytes };
            assert!(lease.matches_release(
                owner,
                Segment {
                    node: new_node,
                    order: 684,
                    bytes,
                    ..old
                },
                true
            ));
        }
    }

    // ---- r142: admission follows stock 08ADFE40 row semantics ----

    const ALLOCATOR_BYTES: usize = 0x40;

    #[derive(Clone, Copy)]
    struct Row {
        region: u64,
        address: u64,
        bytes: u64,
    }

    #[derive(Clone)]
    struct NodeSpec {
        stream_id: u32,
        order: u64,
        stage: u8,
        class5: u8,
        class6: u8,
        prefix: u8,
        rows: Vec<Row>,
    }

    impl NodeSpec {
        fn one(stream_id: u32, order: u64, stage: u8, row: Row) -> Self {
            Self { stream_id, order, stage, class5: 1, class6: 0, prefix: 0, rows: vec![row] }
        }
    }

    /// A worker-owned primary pool with its release (+0x54) and allocate (+0x64) lists.
    struct FakePool {
        nodes: Vec<u8>,
        _release: Vec<*const u8>,
        _allocate: Vec<*const u8>,
        header: Vec<u8>,
    }

    impl FakePool {
        fn new(release: &[NodeSpec], allocate: &[NodeSpec]) -> Self {
            let total = release.len() + allocate.len();
            let mut nodes = vec![0u8; total.max(1) * SLOT_BYTES];
            for (slot, spec) in release.iter().chain(allocate).enumerate() {
                let node = &mut nodes[slot * SLOT_BYTES..(slot + 1) * SLOT_BYTES];
                node[0..4].copy_from_slice(&spec.stream_id.to_le_bytes());
                node[8] = spec.class5;
                node[9] = spec.class6;
                for (index, row) in spec.rows.iter().enumerate() {
                    let at = 0x18 + index * 0x18;
                    node[at..at + 8].copy_from_slice(&row.region.to_le_bytes());
                    node[at + 8..at + 16].copy_from_slice(&row.address.to_le_bytes());
                    node[at + 16..at + 24].copy_from_slice(&row.bytes.to_le_bytes());
                }
                if let Some(first) = spec.rows.first() {
                    node[0x10..0x18].copy_from_slice(&first.address.to_le_bytes());
                }
                node[0x8b] = spec.prefix;
                node[0x98..0xa0].copy_from_slice(&spec.order.to_le_bytes());
                node[0xa0] = spec.stage;
            }
            let base = nodes.as_ptr();
            let release_list: Vec<*const u8> =
                (0..release.len()).map(|slot| unsafe { base.add(slot * SLOT_BYTES) }).collect();
            let allocate_list: Vec<*const u8> = (0..allocate.len())
                .map(|slot| unsafe { base.add((release.len() + slot) * SLOT_BYTES) })
                .collect();
            let mut header = vec![0u8; 0x70];
            header[0..8].copy_from_slice(&base.addr().to_le_bytes());
            header[8..0xc].copy_from_slice(&(SLOT_BYTES as u32).to_le_bytes());
            header[0xc..0x10].copy_from_slice(&(SLOT_LIMIT as u32).to_le_bytes());
            header[0x54..0x58].copy_from_slice(&(release_list.len() as u32).to_le_bytes());
            header[0x58..0x60].copy_from_slice(&release_list.as_ptr().addr().to_le_bytes());
            header[0x64..0x68].copy_from_slice(&(allocate_list.len() as u32).to_le_bytes());
            header[0x68..0x70].copy_from_slice(&allocate_list.as_ptr().addr().to_le_bytes());
            Self { nodes, _release: release_list, _allocate: allocate_list, header }
        }

        fn pool(&self) -> *const u8 {
            self.header.as_ptr()
        }

        fn node(&self, slot: usize) -> *const u8 {
            self.nodes[slot * SLOT_BYTES..].as_ptr()
        }

        fn node_mut(&mut self, slot: usize) -> &mut [u8] {
            &mut self.nodes[slot * SLOT_BYTES..(slot + 1) * SLOT_BYTES]
        }
    }

    fn plan(
        leases: &ScratchLeases,
        allocator: usize,
        pool: &FakePool,
        credits: u32,
    ) -> Result<(Vec<PlannedSegment>, u64), i32> {
        unsafe { plan_scope(leases, allocator, pool.pool(), credits) }
    }

    fn test_slot() -> ArchiveSlot<()> {
        Mutex::new(Some(crate::startup_archive_stream::ArchiveStream {
            device: std::num::NonZeroUsize::MIN,
            worker: std::thread::current().id(),
            bank: crate::startup_apr_bank::StartupAprBank::initialize().unwrap(),
            backing: None,
            mounted: None,
            native_fxdb_archive: None,
            composition: (),
        }))
    }

    fn ensure_native_window() {
        let mut memory = STREAMING_MEMORY.lock().unwrap();
        if memory.range_base().is_none() {
            memory.initialize(0x400_0000).unwrap();
        }
    }

    fn local_lease(
        memory: &mut crate::streaming_memory::StreamingMemory<Infallible>,
        lane: LaneToken,
        owner: usize,
        segment: Segment,
    ) -> Lease {
        let reservation = memory
            .reserve(RangeRequest { bytes: PAGE_BYTES, alignment: 16, access: Access::Cpu })
            .unwrap();
        Lease {
            owner,
            segment,
            region: CPU_CLASS,
            class: ScratchClass::Cpu,
            logical_bytes: segment.bytes,
            reservation,
            lane,
            release_order_floor: segment.order,
            read_pinned: false,
            exchanging: false,
        }
    }

    #[test]
    fn stock_allocation_size_follows_the_small_pool_masks() {
        assert_eq!(stock_allocation_size(ScratchClass::Cpu, 0x41), 0x50);
        assert_eq!(stock_allocation_size(ScratchClass::Cpu, 0x800), 0x800);
        assert_eq!(stock_allocation_size(ScratchClass::ResourceStaging, 0x41), 0x100);
        assert_eq!(stock_allocation_size(ScratchClass::ResourceStaging, 0x800), 0x800);
        assert_eq!(stock_allocation_size(ScratchClass::ResourceStaging, 0x801), 0x801);
        assert_eq!(stock_allocation_size(ScratchClass::Cpu, 0x1371000), 0x1371000);
    }

    #[test]
    fn region_zero_allocation_row_is_planned_from_index_and_bytes() {
        // Live: reason=region-class op=allocate id=0x59ff6 stage=5 order=5565 row=0
        // region=0x0 bytes=0x1371000 address=0x0 (47 times in one run).
        let pool = FakePool::new(
            &[],
            &[NodeSpec::one(0x59ff6, 5565, 5, Row { region: 0, address: 0, bytes: 0x1371000 })],
        );
        let leases = ScratchLeases::default();
        let (remaining, admitted) = plan(&leases, 0x1000, &pool, 2).ok().unwrap();
        assert_eq!(remaining.len(), 1);
        assert!(remaining[0].kind == PlanKind::Allocate);
        assert!(remaining[0].class == ScratchClass::Cpu);
        assert_eq!(remaining[0].region, 0);
        assert_eq!(remaining[0].row, 0);
        assert_eq!(remaining[0].segment.bytes, 0x1371000);
        assert_eq!(remaining[0].segment.address, 0);
        assert_eq!(admitted, 0x1371000);
    }

    #[test]
    fn misplaced_regions_and_prefix_are_planned_without_refusal() {
        // A class-6 row outside its range and a class-5 tail off its cumulative offset.
        let mut spec = NodeSpec::one(0x36e7, 12, 6, Row { region: 0x5123_0000, address: 0, bytes: 0x900 });
        spec.class5 = 1;
        spec.class6 = 1;
        spec.prefix = 8;
        spec.rows.push(Row { region: 0x1234, address: 0, bytes: 0x40 });
        let pool = FakePool::new(&[], &[spec]);
        let leases = ScratchLeases::default();
        let (remaining, _) = plan(&leases, 0x1000, &pool, 3).ok().unwrap();
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].segment.bytes, 0x908);
        assert!(remaining[1].class == ScratchClass::ResourceStaging);
        assert_eq!(remaining[1].segment.bytes, 0x100);
    }

    #[test]
    fn zero_size_allocation_row_is_left_to_stock() {
        // Stock stores 0 for a zero-byte row without calling the allocator.
        let mut spec = NodeSpec::one(0x5a000, 40, 5, Row { region: CPU_CLASS, address: 0, bytes: 0 });
        spec.class5 = 2;
        spec.rows.push(Row { region: CPU_CLASS, address: 0, bytes: 0x2000 });
        let pool = FakePool::new(&[], &[spec]);
        let leases = ScratchLeases::default();
        let (remaining, _) = plan(&leases, 0x1000, &pool, 3).ok().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].row, 1);
        assert_eq!(remaining[0].segment.bytes, 0x2000);
        // Above what one native reservation can back is still refused.
        let pool = FakePool::new(
            &[],
            &[NodeSpec::one(0x5a001, 41, 5, Row { region: 0, address: 0, bytes: MAX_SEGMENT_BYTES + 1 })],
        );
        assert_eq!(plan(&leases, 0x1000, &pool, 2).err(), Some(-1));
    }

    #[test]
    fn stale_address_row_is_planned_and_overwritten() {
        // Live: reason=reuse-shape op=allocate id=0x5a84d order=5609 address=0x10419720000
        // observed=AllocationId(2397)/id=0x59ff6: the row still names another stream's
        // live block; stock overwrites it.
        ensure_native_window();
        let slot = test_slot();
        let mut allocator = [0u8; ALLOCATOR_BYTES];
        let allocator_ptr = allocator.as_mut_ptr();
        let stale = 0x1041_9720_000u64;
        let mut pool = FakePool::new(
            &[],
            &[NodeSpec::one(0x5a84d, 5609, 5, Row { region: CPU_CLASS, address: stale, bytes: 0x18b00 })],
        );
        let (remaining, admitted) = {
            let leases = LEASES.lock().unwrap();
            plan(&leases, allocator_ptr.addr(), &pool, 2).ok().unwrap()
        };
        assert!(remaining[0].previous.is_none());
        assert_eq!(install_scope(&slot, allocator_ptr.addr(), 2, remaining, admitted), 1);
        let node = pool.node(0);
        let address = unsafe {
            alloc_startup_stream_scratch(&slot, node, allocator_ptr, 0x18b00, node)
        };
        assert_ne!(address, 0);
        assert_ne!(address, usize::MAX);
        assert_ne!(address as u64, stale);
        let base = STREAMING_MEMORY.lock().unwrap().range_base().unwrap();
        assert!((address as u64) >= base && (address as u64) < base + crate::streaming_memory::LOGICAL_BYTES);
        // Stock writes the result over the stale address.
        pool.node_mut(0)[0x20..0x28].copy_from_slice(&(address as u64).to_le_bytes());
        assert_eq!(finish_startup_stream_scratch(&slot), 1);

        // Release by a later request node of the same stream (live: block of order 4690
        // released by the node of order 5202).
        let later = FakePool::new(
            &[NodeSpec::one(0x5a84d, 5700, 3, Row { region: CPU_CLASS, address: address as u64, bytes: 0x18b00 })],
            &[],
        );
        let (remaining, admitted) = {
            let leases = LEASES.lock().unwrap();
            plan(&leases, allocator_ptr.addr(), &later, 2).ok().unwrap()
        };
        assert!(matches!(remaining[0].kind, PlanKind::Release(_)));
        assert_eq!(install_scope(&slot, allocator_ptr.addr(), 2, remaining, admitted), 1);
        assert_eq!(
            unsafe {
                release_startup_stream_scratch(&slot, allocator_ptr, address, 0x18b00, later.node(0))
            },
            1
        );
        assert_eq!(finish_startup_stream_scratch(&slot), 1);
        assert!(!LEASES.lock().unwrap().live.contains_key(&address));
    }

    #[test]
    fn release_by_a_later_node_of_the_stream_is_planned() {
        // Live: reason=release-identity-or-size op=release id=0x59ff6 order=5202
        // address=0x10413af0000 observed=.../order=4690/bytes=0x18b0000.
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 2).unwrap();
        let memory = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let owner = 0x1000;
        let address = 0x1041_3af0_000usize;
        let pool = FakePool::new(
            &[NodeSpec::one(0x59ff6, 5202, 3, Row { region: CPU_CLASS, address: address as u64, bytes: 0x18b0000 })],
            &[],
        );
        let mut leases = ScratchLeases::default();
        let lease = local_lease(memory, lane, owner, Segment {
            node: pool.node(0).addr() + SLOT_BYTES * 7,
            stream_id: 0x59ff6,
            order: 4690,
            address,
            bytes: 0x18b0000,
        });
        let reservation = lease.reservation;
        leases.live.insert(address, lease);
        let (remaining, _) = plan(&leases, owner, &pool, 2).ok().unwrap();
        assert!(remaining[0].kind == PlanKind::Release(reservation));
        // A different size of the live block is still refused (it would retire the wrong span).
        let wrong = FakePool::new(
            &[NodeSpec::one(0x59ff6, 5202, 3, Row { region: CPU_CLASS, address: address as u64, bytes: 0x1000 })],
            &[],
        );
        assert_eq!(plan(&leases, owner, &wrong, 2).err(), Some(0));
    }

    #[test]
    fn unowned_release_rows_consume_their_credits() {
        // Live: reason=release-unowned op=release credits=233 id=0x62489 stage=3 order=5483
        // count=232 class5=1 row=0 region=0x50000000 bytes=0x1000 address=0x10413be1000.
        let records: Vec<NodeSpec> = (0..232u64)
            .map(|index| {
                NodeSpec::one(0x62489, 5483, 3, Row {
                    region: CPU_CLASS,
                    address: 0x1041_3be1_000 + index * 0x1000,
                    bytes: 0x1000,
                })
            })
            .collect();
        let pool = FakePool::new(&records, &[]);
        let leases = ScratchLeases::default();
        let mut allocator = [0u8; ALLOCATOR_BYTES];
        let allocator_ptr = allocator.as_mut_ptr();
        let (remaining, admitted) = plan(&leases, allocator_ptr.addr(), &pool, 233).ok().unwrap();
        assert_eq!(remaining.len(), 232);
        assert!(remaining.iter().all(|entry| entry.kind == PlanKind::ReleaseUnowned));
        assert_eq!(admitted, 232 * 0x1000);
        // One credit short or over is still the credit-total / credits-exceeded refusal.
        assert_eq!(plan(&leases, allocator_ptr.addr(), &pool, 234).err(), Some(-1));
        assert_eq!(plan(&leases, allocator_ptr.addr(), &pool, 232).err(), Some(-1));

        let slot = test_slot();
        assert_eq!(install_scope(&slot, allocator_ptr.addr(), 233, remaining, admitted), 1);
        for (index, spec) in records.iter().enumerate() {
            let address = spec.rows[0].address as usize;
            assert_eq!(
                unsafe {
                    release_startup_stream_scratch(&slot, allocator_ptr, address, 0x1000, pool.node(index))
                },
                1
            );
        }
        assert_eq!(finish_startup_stream_scratch(&slot), 1);
    }

    #[test]
    fn a_second_free_of_a_live_lease_is_refused() {
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 2).unwrap();
        let memory = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let owner = 0x1000;
        let address = 0x1041_6d70_000usize;
        let row = Row { region: CPU_CLASS, address: address as u64, bytes: 0x2000 };
        let pool = FakePool::new(
            &[NodeSpec::one(0x5a52e, 900, 3, row), NodeSpec::one(0x5a52e, 901, 3, row)],
            &[],
        );
        let mut leases = ScratchLeases::default();
        let lease = local_lease(memory, lane, owner, Segment {
            node: pool.node(0).addr(),
            stream_id: 0x5a52e,
            order: 800,
            address,
            bytes: 0x2000,
        });
        leases.live.insert(address, lease);
        assert_eq!(plan(&leases, owner, &pool, 3).err(), Some(0));
        // A single free of the same lease is admitted.
        let single = FakePool::new(&[NodeSpec::one(0x5a52e, 900, 3, row)], &[]);
        assert!(plan(&leases, owner, &single, 2).is_ok());
    }

    #[test]
    fn unowned_release_addresses_are_located() {
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 2).unwrap();
        let memory = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let mut leases = ScratchLeases::default();
        let lease = local_lease(memory, lane, 1, Segment {
            node: 1,
            stream_id: 2,
            order: 3,
            address: 0x10_0000,
            bytes: 0x1000,
        });
        leases.live.insert(0x10_0000, lease);
        leases.retired.push_back((0x20_0000, 0x4000));
        let window = Some((0x10_0000, 0x100_0000));
        assert_eq!(locate_unowned(&leases, 0x10_0800, window), "inside-live-lease");
        assert_eq!(locate_unowned(&leases, 0x20_1000, window), "inside-retired-lease");
        assert_eq!(locate_unowned(&leases, 0x30_0000, window), "inside-window-unleased");
        assert_eq!(locate_unowned(&leases, 0x5000_0000, window), "outside-window");
        assert_eq!(locate_unowned(&leases, 0x5000_0000, None), "window-unknown");
    }

    // ---- r142b: readers use the recorded class; region is observed only ----

    #[test]
    fn class6_small_release_matches_exact_logical_or_rounded() {
        let block = |bytes| Segment { node: 1, stream_id: 0x2ee9, order: 3, address: 0x4000, bytes };
        assert!(class6_release_size(block(0x100), 0x40, 0x100));
        assert!(class6_release_size(block(0x100), 0x40, 0x40));
        assert!(class6_release_size(block(0x100), 0x40, 0x30));
        assert!(!class6_release_size(block(0x100), 0x40, 0x200));
        assert!(!class6_release_size(block(0x100), 0x40, 0));
        assert!(class6_release_size(block(0x900), 0x900, 0x900));
        assert!(!class6_release_size(block(0x900), 0x900, 0x8f0));
    }

    #[test]
    fn exchange_between_a_region_zero_node_and_a_normal_one() {
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 4).unwrap();
        let memory = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let owner = 2;
        let stream_id = 0x59ff6u32;
        let mut leases = ScratchLeases::default();
        let mut nodes = [[0u8; SLOT_BYTES]; 2];
        let mut original = Vec::new();
        // Node 0 was allocated from a region-0 row (live: id 0x59ff6), node 1 normally.
        for (index, (region, bytes)) in [(0u64, 0x6e50u64), (CPU_CLASS, 0x2000)].into_iter().enumerate() {
            let reservation = memory
                .reserve(RangeRequest { bytes, alignment: 16, access: Access::Cpu })
                .unwrap();
            memory.publish_cpu(reservation.id).unwrap();
            let address = memory.cpu_bytes_mut(reservation.id).unwrap().as_mut_ptr().addr();
            let order = [5565u64, 5600][index];
            let node = &mut nodes[index];
            node[0..4].copy_from_slice(&stream_id.to_le_bytes());
            node[8] = 1;
            node[0x10..0x18].copy_from_slice(&address.to_le_bytes());
            node[0x18..0x20].copy_from_slice(&region.to_le_bytes());
            node[0x20..0x28].copy_from_slice(&address.to_le_bytes());
            node[0x28..0x30].copy_from_slice(&bytes.to_le_bytes());
            node[0x98..0xa0].copy_from_slice(&order.to_le_bytes());
            let segment = Segment { node: node.as_ptr().addr(), stream_id, order, address, bytes };
            leases.published.insert((owner, segment.node), PublishedScratch { segment, reservation });
            leases.live.insert(address, Lease {
                owner,
                segment,
                region,
                class: ScratchClass::Cpu,
                logical_bytes: bytes,
                reservation,
                lane,
                release_order_floor: order,
                read_pinned: false,
                exchanging: false,
            });
            original.push((segment, reservation));
        }
        let snapshot = |nodes: &[[u8; SLOT_BYTES]; 2]| unsafe {
            nodes.each_ref().map(|node| ExchangeNode::read(node.as_ptr()))
        };
        let exchange = leases.plan_exchange(owner, snapshot(&nodes)).ok().unwrap().unwrap();
        assert!(original.iter().all(|(segment, _)| leases.live[&segment.address].exchanging));
        // A second exchange over blocks already in flight is still refused.
        assert!(leases.plan_exchange(owner, snapshot(&nodes)).is_err());
        let [left, right] = &mut nodes;
        left[8..0x78].swap_with_slice(&mut right[8..0x78]);
        assert!(leases.commit_exchange(exchange, snapshot(&nodes)));
        for (slot, (old, reservation)) in original.iter().copied().enumerate() {
            let new_node = nodes[1 - slot].as_ptr().addr();
            let lease = &leases.live[&old.address];
            assert!(!lease.exchanging);
            assert_eq!(lease.reservation, reservation);
            assert_eq!(lease.segment.node, new_node);
            assert_eq!(leases.published[&(owner, new_node)].reservation, reservation);
        }
    }

    fn global_lease(segment: Segment, region: u64, class: ScratchClass, owner: usize, lane: LaneToken, reservation: Reservation) {
        LEASES.lock().unwrap().live.insert(segment.address, Lease {
            owner,
            segment,
            region,
            class,
            logical_bytes: stock_scratch_size(segment.bytes),
            reservation,
            lane,
            release_order_floor: segment.order,
            read_pinned: false,
            exchanging: false,
        });
    }

    #[test]
    fn resource_staging_takes_a_region_zero_class6_lease() {
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 2).unwrap();
        let reservation = memory.owner_mut().unwrap()
            .reserve(RangeRequest { bytes: 0x2000, alignment: PAGE_BYTES, access: Access::Cpu })
            .unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let address = 0x7ff1_4200_0000usize;
        let mut node = [0u8; SLOT_BYTES];
        node[0..4].copy_from_slice(&0x2ef2u32.to_le_bytes());
        node[9] = 1;
        node[0x20..0x28].copy_from_slice(&address.to_le_bytes());
        node[0x28..0x30].copy_from_slice(&0x2000u64.to_le_bytes());
        node[0x98..0xa0].copy_from_slice(&20u64.to_le_bytes());
        let segment = Segment { node: node.as_ptr().addr(), stream_id: 0x2ef2, order: 20, address, bytes: 0x2000 };
        global_lease(segment, 0, ScratchClass::ResourceStaging, 1, lane, reservation);
        assert_eq!(unsafe { startup_resource_staging(node.as_ptr()) }, 1);
        // A block recorded as class 5 is not class-6 staging.
        LEASES.lock().unwrap().live.get_mut(&address).unwrap().class = ScratchClass::Cpu;
        assert_eq!(unsafe { startup_resource_staging(node.as_ptr()) }, -1);
        LEASES.lock().unwrap().live.remove(&address);
    }

    #[test]
    fn promote_small_row_takes_a_region_zero_class5_lease() {
        let slot = test_slot();
        // A retired receipt on the archive bank's lane.
        let lane = {
            let mut owner = slot.lock().unwrap();
            let bank = &mut owner.as_mut().unwrap().bank;
            let lane = bank.reserve_shared_lane().unwrap();
            bank.admit_operation(lane, 0x40, |key| {
                Ok::<_, ()>((unsafe { OperationReceipt::registered(key, Box::new(ResidentScratch)) }, ()))
            })
            .ok()
            .unwrap();
            bank.submit(lane).unwrap();
            bank.advance_completed_through(lane.serial());
            lane
        };
        let mut nodes = vec![[0u8; SLOT_BYTES]; 1];
        let node = nodes[0].as_mut_ptr();
        // image + bank_rva() holds the bank; the bank holds the pool and the allocator.
        let mut bank_storage = vec![0u8; SCRATCH_ALLOCATOR + 0x40];
        let mut window = vec![0u8; 0x10];
        let image = window.as_mut_ptr().wrapping_sub(bank_rva()).cast_const();
        window[..8].copy_from_slice(&bank_storage.as_ptr().addr().to_le_bytes());
        bank_storage[PRIMARY_POOL..PRIMARY_POOL + 8].copy_from_slice(&node.addr().to_le_bytes());
        bank_storage[PRIMARY_POOL + 8..PRIMARY_POOL + 12].copy_from_slice(&(SLOT_BYTES as u32).to_le_bytes());
        bank_storage[PRIMARY_POOL + 12..PRIMARY_POOL + 16].copy_from_slice(&1u32.to_le_bytes());
        let vtable = image.addr().wrapping_add(*SCRATCH_VTABLE_RVA);
        bank_storage[SCRATCH_ALLOCATOR..SCRATCH_ALLOCATOR + 8].copy_from_slice(&vtable.to_le_bytes());
        let allocator = bank_storage.as_ptr().addr() + SCRATCH_ALLOCATOR;

        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(PAGE_BYTES * 2).unwrap();
        let reservation = memory.owner_mut().unwrap()
            .reserve(RangeRequest { bytes: 0x40, alignment: 16, access: Access::Cpu })
            .unwrap();
        let address = 0x7ff1_4300_0000usize;
        nodes[0][0..4].copy_from_slice(&0x5a84du32.to_le_bytes());
        nodes[0][8] = 1;
        nodes[0][0x10..0x18].copy_from_slice(&address.to_le_bytes());
        nodes[0][0x20..0x28].copy_from_slice(&address.to_le_bytes());
        nodes[0][0x28..0x30].copy_from_slice(&0x40u64.to_le_bytes());
        nodes[0][0x98..0xa0].copy_from_slice(&5609u64.to_le_bytes());
        nodes[0][0xa0] = 7;
        let segment = Segment { node: node.addr(), stream_id: 0x5a84d, order: 5609, address, bytes: 0x40 };
        assert_eq!(reservation.requested_bytes, 0x40);
        global_lease(segment, 0, ScratchClass::Cpu, allocator, lane, reservation);
        assert_eq!(unsafe { startup_scratch_promote_small_row(&slot, image, node, 0) }, 1);
        LEASES.lock().unwrap().live.get_mut(&address).unwrap().class = ScratchClass::ResourceStaging;
        assert_eq!(unsafe { startup_scratch_promote_small_row(&slot, image, node, 0) }, -1);
        LEASES.lock().unwrap().live.remove(&address);
    }

    #[test]
    fn finish_succeeds_when_only_unowned_rows_were_not_called_back() {
        let records: Vec<NodeSpec> = (0..2u64)
            .map(|index| NodeSpec::one(0x62489, 5483, 3, Row {
                region: CPU_CLASS,
                address: 0x1041_3be1_000 + index * 0x1000,
                bytes: 0x1000,
            }))
            .collect();
        let pool = FakePool::new(&records, &[]);
        let mut allocator = [0u8; ALLOCATOR_BYTES];
        let allocator_ptr = allocator.as_mut_ptr();
        let slot = test_slot();
        let leases = ScratchLeases::default();
        // One of two unowned rows called back.
        let (remaining, admitted) = plan(&leases, allocator_ptr.addr(), &pool, 3).ok().unwrap();
        assert_eq!(install_scope(&slot, allocator_ptr.addr(), 3, remaining, admitted), 1);
        assert_eq!(
            unsafe { release_startup_stream_scratch(&slot, allocator_ptr, 0x1041_3be1_000, 0x1000, pool.node(0)) },
            1
        );
        assert_eq!(finish_startup_stream_scratch(&slot), 1);
        // None called back: the lane is cancelled empty and the scope still succeeds.
        let (remaining, admitted) = plan(&leases, allocator_ptr.addr(), &pool, 3).ok().unwrap();
        assert_eq!(install_scope(&slot, allocator_ptr.addr(), 3, remaining, admitted), 1);
        assert_eq!(finish_startup_stream_scratch(&slot), 1);
        // A planned allocation that never happened keeps the failure result.
        let alloc = FakePool::new(&[], &[NodeSpec::one(0x5a000, 9, 5, Row { region: 0, address: 0, bytes: 0x2000 })]);
        let (remaining, admitted) = plan(&leases, allocator_ptr.addr(), &alloc, 2).ok().unwrap();
        assert_eq!(install_scope(&slot, allocator_ptr.addr(), 2, remaining, admitted), 1);
        assert_eq!(finish_startup_stream_scratch(&slot), 0);
    }
}
