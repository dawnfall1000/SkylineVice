//! Engine-owned CPU records for the two deferred-graph staging lanes.

use std::mem::MaybeUninit;
use std::ptr;

const PE_SHIFT: usize = 0x10000;
static GRAPH_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGraphRecordsGraphReturn"));
static LANES: std::sync::LazyLock<[(usize, usize); 2]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("DeferredGraphRecordsLane0Site"), sv_core::sym!("DeferredGraphRecordsLane0Record")), (sv_core::sym!("DeferredGraphRecordsLane1Site"), sv_core::sym!("DeferredGraphRecordsLane1Record"))]);
static FREE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGraphRecordsDeferredGraphRecordsAnchor6"));
const GRAPH_CAPACITY: u32 = 0x1f40;
const RECORD_BYTES: usize = 16;
const RECORD_ALIGNMENT: usize = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct RecordArray {
    capacity: u32,
    len: u32,
    records: *mut MaybeUninit<u8>,
}

/// Finish the selected grow using the real allocation returned by the title heap.
///
/// The caller still owns serialization with the record producers and readers.
/// A false result leaves the allocation and owner untouched for the original
/// continuation, including the stock allocator failure path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_deferred_graph_record_growth(
    image: usize,
    frame: *const usize,
    owner: *mut u8,
    allocation: *mut MaybeUninit<u8>,
    requested: u32,
) -> bool {
    if image == 0 || requested != GRAPH_CAPACITY || allocation.is_null() {
        return false;
    }

    let caller = unsafe { frame.add(1).read() };
    let Some((_, lane)) = LANES.iter().find(|&&(site, lane)| {
        caller == image + PE_SHIFT + site && owner.addr() == image + PE_SHIFT + lane
    }) else {
        return false;
    };
    let parent = unsafe { frame.read() } as *const usize;
    if unsafe { parent.add(1).read() } != image + PE_SHIFT + (*GRAPH_RETURN) {
        return false;
    }

    let owner = owner.cast::<RecordArray>();
    let previous = unsafe { owner.read() };
    if previous.capacity >= requested
        || previous.len > previous.capacity
        || (previous.records.is_null() && previous.len != 0)
        || !allocation.addr().is_multiple_of(RECORD_ALIGNMENT)
        || allocation == previous.records
    {
        return false;
    }

    let live_bytes = previous.len as usize * RECORD_BYTES;
    let allocation_bytes = requested as usize * RECORD_BYTES;
    let Some(allocation_end) = allocation.addr().checked_add(allocation_bytes) else {
        return false;
    };
    if live_bytes != 0 {
        let Some(previous_end) = previous.records.addr().checked_add(live_bytes) else {
            return false;
        };
        if previous.records.addr() < allocation_end && allocation.addr() < previous_end {
            return false;
        }
        unsafe { ptr::copy_nonoverlapping(previous.records, allocation, live_bytes) };
    }

    if !previous.records.is_null() {
        // The published bytes stay in the title heap, so the original release
        // service owns both the prior record prefix and any later replacement.
        let free: unsafe extern "sysv64" fn(*mut MaybeUninit<u8>) =
            unsafe { std::mem::transmute(image + PE_SHIFT + (*FREE)) };
        unsafe { free(previous.records) };
    }

    unsafe {
        ptr::addr_of_mut!((*owner).records).write_volatile(allocation);
        ptr::addr_of_mut!((*owner).capacity).write_volatile(requested);
    }
    eprintln!(
        "SkylineVice deferred graph records at ELF {lane:08X}: capacity {requested}, retained {} records",
        previous.len
    );
    true
}
