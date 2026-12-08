//! Readers of the alternate streaming worker's relocation nodes.
//!
//! r152: the title's own streaming allocator (buddy table `0E0EF0D0`,
//! TakeStreamingBuddyBlock `04363C60`, ReleaseStreamingRange `002ED3C0`) runs
//! stock on the executing base's AMPR. Every row address a node carries is a
//! title address in ordinary process memory. This module only reads nodes so
//! the native GPU consumers (TXD/DWD views, decoded Bink planes, the mode-two
//! class-zero span) can key their work by the title's address and size. It
//! owns no memory and never extends a title allocation's lifetime: each
//! consumer reads inside the title callback that owns the bytes, and copies
//! what it keeps.

use std::sync::atomic::{AtomicBool, Ordering};

fn bank_rva() -> usize {
    sv_core::sym!("RetailAlternateStreamingRequestBank") + 0x10000
}
static SCRATCH_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StreamScratchScratchVtableRva") + 0x10000);
/// Primary node pool `{base, stride u32, capacity u32}` inside the request bank.
const PRIMARY_POOL: usize = 0x18;
/// The bank's scratch allocator object (its first qword is the stock vtable).
const SCRATCH_ALLOCATOR: usize = 0xbbe8;
/// One worker node.
const SLOT_BYTES: usize = 0xa8;
const SLOT_LIMIT: usize = 0x800;
/// Largest single row the stock worker allocates.
const MAX_SEGMENT_BYTES: u64 = 0x6000_0000;
/// Title page granularity (`0x084812D6`: `base + (index << 16)`).
const PAGE_BYTES: u64 = 0x1_0000;
#[cfg(test)]
const CPU_CLASS: u64 = 0x5000_0000;
#[cfg(test)]
const RESOURCE_CLASS: u64 = 0x6000_0000;

#[path = "startup_allocation_store.rs"]
pub mod startup_allocation_store;
#[path = "startup_class_zero.rs"]
pub mod startup_class_zero;
#[path = "startup_txd_pins.rs"]
pub mod startup_txd_pins;

/// Pool membership of `nodes` in the live request bank. Returns the bank's
/// scratch allocator address (its identity), or None when a node is not a
/// slot of the bank's primary pool.
///
/// # Safety
/// `image` is the mapped PE base; the request bank is read as the title
/// publishes it.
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

static SHAPE_SEEN: AtomicBool = AtomicBool::new(false);

/// Classify the relocation source before the worker dispatches its store
/// callback (bridge at 08AE5503, observe-TXD build only). 1: the node has
/// class-6 rows, which the native TXD/DWD/allocation consumer serves; 0: no
/// class-6 rows, stock. -1 only for a node whose row table cannot be read
/// (more than four rows or an explicit-size row), which no native consumer
/// can key.
///
/// # Safety
/// The bridge supplies the current worker-owned node from the relocation call
/// at 08AE5506, before its descriptor set can move to another owner.
pub unsafe extern "sysv64" fn startup_resource_staging(node: *const u8) -> i32 {
    if node.is_null() {
        sv_core::startup_guard_log::log_now("SkylineVice resource staging refused: null node");
        return -1;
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
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice resource staging refused: ID {stream_id:#x} order {order}: shape class5={first} class6={second} explicit={explicit:#x}"
        ));
        return -1;
    }
    if !SHAPE_SEEN.swap(true, Ordering::Relaxed) {
        let row = unsafe { node.add(0x18 + first * 0x18) };
        let address = unsafe { row.add(8).cast::<usize>().read_unaligned() };
        let bytes = unsafe { row.add(16).cast::<u64>().read_unaligned() };
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice resource staging: first class-6 node ID {stream_id:#x} order {order}, title row {address:#x}+{bytes:#x}"
        ));
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(first: u8, second: u8, explicit: u16) -> [u8; SLOT_BYTES] {
        let mut data = [0u8; SLOT_BYTES];
        data[0..4].copy_from_slice(&0x36e7u32.to_le_bytes());
        data[8] = first;
        data[9] = second;
        data[0xa..0xc].copy_from_slice(&explicit.to_le_bytes());
        for index in 0..usize::from(first + second).min(4) {
            let row = 0x18 + index * 0x18;
            let region = if index < usize::from(first) { CPU_CLASS } else { RESOURCE_CLASS };
            data[row..row + 8].copy_from_slice(&region.to_le_bytes());
            data[row + 8..row + 16].copy_from_slice(&(0x8060_0000_0000usize + index * 0x1_0000).to_le_bytes());
            data[row + 16..row + 24].copy_from_slice(&(PAGE_BYTES as usize).to_le_bytes());
        }
        data
    }

    #[test]
    fn resource_staging_keys_by_the_node_rows_only() {
        // CPU-only nodes stay stock; class-6 rows at any title address are served.
        assert_eq!(unsafe { startup_resource_staging(node(1, 0, 0).as_ptr()) }, 0);
        assert_eq!(unsafe { startup_resource_staging(node(1, 2, 0).as_ptr()) }, 1);
        assert_eq!(unsafe { startup_resource_staging(node(0, 1, 0).as_ptr()) }, 1);
        // Unreadable row tables are the only refusal.
        assert_eq!(unsafe { startup_resource_staging(node(3, 2, 0).as_ptr()) }, -1);
        assert_eq!(unsafe { startup_resource_staging(node(1, 1, 1).as_ptr()) }, -1);
        assert_eq!(unsafe { startup_resource_staging(std::ptr::null()) }, -1);
    }

    #[test]
    fn primary_pool_membership_uses_the_live_bank() {
        let mut bank = vec![0u8; SCRATCH_ALLOCATOR + 0x10];
        let nodes = vec![[0u8; SLOT_BYTES]; 2];
        let mut window = vec![0u8; 0x10];
        let image = window.as_mut_ptr().wrapping_sub(bank_rva()).cast_const();
        window[..8].copy_from_slice(&bank.as_ptr().addr().to_le_bytes());
        let base = nodes.as_ptr().addr();
        bank[PRIMARY_POOL..PRIMARY_POOL + 8].copy_from_slice(&base.to_le_bytes());
        bank[PRIMARY_POOL + 8..PRIMARY_POOL + 12].copy_from_slice(&(SLOT_BYTES as u32).to_le_bytes());
        bank[PRIMARY_POOL + 12..PRIMARY_POOL + 16].copy_from_slice(&2u32.to_le_bytes());
        let vtable = image.addr().wrapping_add(*SCRATCH_VTABLE_RVA);
        bank[SCRATCH_ALLOCATOR..SCRATCH_ALLOCATOR + 8].copy_from_slice(&vtable.to_le_bytes());
        let second = nodes[1].as_ptr();
        let allocator = unsafe { primary_scratch_allocator(image, &[second]) };
        assert_eq!(allocator, Some(bank.as_ptr().addr() + SCRATCH_ALLOCATOR));
        let outside = second.wrapping_add(SLOT_BYTES);
        assert_eq!(unsafe { primary_scratch_allocator(image, &[outside]) }, None);
        assert_eq!(unsafe { primary_scratch_allocator(image, &[second.wrapping_add(8)]) }, None);
    }
}
