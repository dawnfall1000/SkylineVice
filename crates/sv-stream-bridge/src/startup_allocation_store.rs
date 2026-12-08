//! The plain streaming allocation module's physical rows are CPU staging.
//! Its +0x20 callback is `ret`; the stock SetResource path publishes the
//! address. The scratch registry remains the owner until stock last use.

use super::Reservation;
use super::{
    Access, LEASES, Lease, MAX_SEGMENT_BYTES, SLOT_BYTES, STREAMING_MEMORY,
    ScratchClass, ScratchReadLease, observe_region, primary_scratch_allocator,
    stock_allocation_size, stock_scratch_size,
};
use anyhow::{Context, Result, ensure};
use std::ptr::NonNull;

static STORE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RetailStreamingAllocationModule") + 0x10000
    });
static VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RetailStreamingAllocationModuleVtable") + 0x10000
    });
static RELOCATE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NullVirtual_ret") + 0x10000);

/// An identity, not a long-lived pin. Holding it does not prevent the title
/// from releasing or reusing the CPU allocation. Compare it again at use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalStaging {
    pub address: usize,
    pub bytes: usize,
    pub stream_id: u32,
    reservation: Reservation,
}

/// Resolve an exact, currently live one-row physical placement. The producer
/// has already resolved its handle with the stock allocation module.
pub fn physical_staging(address: usize, bytes: usize) -> Option<PhysicalStaging> {
    let leases = LEASES.lock().ok()?;
    let lease = leases.live.get(&address)?;
    // The plane consumer copies class-6 (physical) staging: the recorded class decides.
    (lease.class == ScratchClass::ResourceStaging
        && !lease.exchanging
        && !lease.read_pinned
        && lease.segment.address == address
        && lease.logical_bytes == bytes as u64
        && lease.reservation.access == Access::Cpu)
        .then_some(PhysicalStaging {
            address,
            bytes,
            stream_id: lease.segment.stream_id,
            reservation: lease.reservation,
        })
}

impl PhysicalStaging {
    /// Copy from the exact published allocation generation. The codec's
    /// completion callback must have joined every writer before entering, and
    /// must keep the ring slot from reuse until this callback returns.
    ///
    /// # Safety
    /// The caller proves the registered decoder has finished writing this
    /// entire span and cannot start writing it again during `read`.
    pub unsafe fn with_completed_bytes<T>(self, read: impl FnOnce(&[u8]) -> T) -> Result<T> {
        let pin = {
            let mut leases = LEASES.lock().map_err(|_| anyhow::anyhow!("scratch lease registry poisoned"))?;
            let lease = leases.live.get_mut(&self.address).context("decoded plane reservation retired")?;
            ensure!(lease.class == ScratchClass::ResourceStaging && !lease.exchanging && !lease.read_pinned
                && lease.segment.address == self.address && lease.segment.stream_id == self.stream_id
                && lease.logical_bytes == self.bytes as u64 && lease.reservation == self.reservation
                && lease.reservation.access == Access::Cpu, "decoded plane scratch generation changed");
            let mut memory = STREAMING_MEMORY.lock().map_err(|_| anyhow::anyhow!("scratch memory poisoned"))?;
            let backing = memory.owner_mut().context("missing scratch memory owner")?
                .cpu_bytes(self.reservation.id).map_err(|e| anyhow::anyhow!("decoded plane CPU mapping: {e:?}"))?;
            ensure!(backing.as_ptr().addr() == self.address && backing.len() >= self.bytes,
                "decoded plane CPU mapping changed");
            let destination = NonNull::new(backing.as_ptr().cast_mut()).context("null decoded plane mapping")?;
            lease.read_pinned = true;
            ScratchReadLease { base: self.address, reservation: self.reservation, destination, bytes: self.bytes }
        };
        let result = read(unsafe { std::slice::from_raw_parts(pin.destination.as_ptr(), pin.bytes) });
        drop(pin);
        Ok(result)
    }
}

const NODE_MAP: usize = 8;
const MAP_BYTES: usize = 0x10 + 0x18;

#[derive(Debug)]
struct AllocationRow {
    region: u64,
    stream_id: u32,
    address: usize,
    bytes: u64,
    order: u64,
}

fn row(data: &[u8; SLOT_BYTES], map: &[u8; MAP_BYTES]) -> Result<AllocationRow> {
    let word = |at| u64::from_le_bytes(data[at..at + 8].try_into().unwrap());
    let stream_id = u32::from_le_bytes(data[..4].try_into().unwrap());
    let order = word(0x98);
    ensure!(
        data[8..12] == [0, 1, 0, 0] && data[0x8b] == 0,
        "allocation module ID {stream_id:#x} order {order}: expected one class-6 row without a CPU prefix"
    );
    ensure!(
        map == &data[NODE_MAP..NODE_MAP + MAP_BYTES],
        "allocation module ID {stream_id:#x} order {order}: descriptor differs from the worker node"
    );
    let address = word(0x20) as usize;
    let bytes = word(0x28);
    // The row's first qword is not an input of stock allocation; it is observed against
    // the lease in `matches`. The address must be a page-aligned native class-6 block.
    ensure!(
        address != 0
            && address.is_multiple_of(super::PAGE_BYTES as usize)
            && word(0x10) as usize == address
            && (1..=MAX_SEGMENT_BYTES).contains(&bytes),
        "allocation module ID {stream_id:#x} order {order}: invalid physical row ({address:#x}, {bytes:#x})"
    );
    Ok(AllocationRow {
        region: word(0x18),
        stream_id,
        address,
        bytes,
        order,
    })
}

impl AllocationRow {
    fn matches(&self, lease: &Lease, allocator: usize, node: usize) -> bool {
        observe_region("stream scratch allocation store region", lease, self.region, 0);
        !lease.read_pinned
            && !lease.exchanging
            && lease.owner == allocator
            && lease.class == ScratchClass::ResourceStaging
            && lease.segment.node == node
            && lease.segment.stream_id == self.stream_id
            && lease.segment.address == self.address
            && lease.segment.order == self.order
            && lease.release_order_floor <= self.order
            // Same rounding as the allocation: class 6 (bytes + 255) & 0x1F00 for rows of
            // <= 0x800 bytes, larger rows exact; the logical size is 16-rounded.
            && lease.segment.bytes == stock_allocation_size(ScratchClass::ResourceStaging, self.bytes)
            && lease.logical_bytes == stock_scratch_size(self.bytes)
            && lease.reservation.requested_bytes == lease.segment.bytes
            && lease.reservation.access == Access::Cpu
    }
}

/// Pin one physical allocation across its stock no-op relocation callback.
/// None leaves other stores and the type-1 path to the common dispatcher.
///
/// # Safety
/// Only for the original worker-owned RDI/R15/RDX at ELF 08AE5503, with
/// completed receipts and the live title image. The pin must be dropped
/// before the stock worker continues; it does not own the result lifetime.
pub unsafe fn pin_allocation_store(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> Result<Option<ScratchReadLease>> {
    if image.is_null() || store.is_null() || store.addr() != image.addr() + *STORE_RVA {
        return Ok(None);
    }
    let vtable = unsafe { store.cast::<*const u8>().read_unaligned() };
    if vtable.addr() != image.addr() + *VTABLE_RVA {
        return Ok(None); // Preserve the common untranslated-store diagnostic.
    }
    if node.is_null() || unsafe { node.add(9).read() } == 0 {
        return Ok(None); // Let the common CPU-only path validate the worker node.
    }
    let allocator = unsafe { primary_scratch_allocator(image, &[node]) }
        .context("plain allocation relocation node is outside the active scratch pool")?;
    let data = unsafe { node.cast::<[u8; SLOT_BYTES]>().read_unaligned() };
    ensure!(
        unsafe { vtable.add(0x20).cast::<usize>().read_unaligned() }
            == image.addr() + *RELOCATE_RVA,
        "plain allocation module's relocation callback is not the stock no-op"
    );
    ensure!(
        !descriptor.is_null(),
        "missing plain allocation relocation descriptor"
    );
    let map = unsafe { descriptor.cast::<*const [u8; MAP_BYTES]>().read_unaligned() };
    ensure!(!map.is_null(), "missing plain allocation relocation rows");
    let row = unsafe { row(&data, &map.read_unaligned()) }?;
    let AllocationRow {
        stream_id,
        address,
        bytes,
        order,
        ..
    } = row;

    let mut leases = LEASES
        .lock()
        .map_err(|_| anyhow::anyhow!("scratch lease registry poisoned"))?;
    let lease = leases.live.get_mut(&address).with_context(|| {
        format!(
            "allocation module ID {stream_id:#x} order {order}: no live scratch at {address:#x}"
        )
    })?;
    ensure!(
        row.matches(lease, allocator, node.addr()),
        "allocation module ID {stream_id:#x} order {order}: scratch generation mismatch at {address:#x}"
    );
    let mut memory = STREAMING_MEMORY
        .lock()
        .map_err(|_| anyhow::anyhow!("scratch memory poisoned"))?;
    let backing = memory
        .owner_mut()
        .context("missing scratch memory owner")?
        .cpu_bytes(lease.reservation.id)
        .map_err(|e| anyhow::anyhow!("allocation staging mapping: {e:?}"))?;
    ensure!(
        backing.as_ptr().addr() == address && backing.len() >= bytes as usize,
        "plain allocation mapping changed"
    );
    let destination =
        NonNull::new(backing.as_ptr().cast_mut()).context("null allocation staging mapping")?;
    lease.read_pinned = true;
    Ok(Some(ScratchReadLease {
        base: address,
        reservation: lease.reservation,
        destination,
        bytes: bytes as usize,
    }))
}

#[cfg(test)]
mod tests {
    use super::super::{RESOURCE_CLASS, Segment};
    use super::*;

    fn node() -> [u8; SLOT_BYTES] {
        let mut data = [0; SLOT_BYTES];
        data[0..4].copy_from_slice(&0x2ee9_u32.to_le_bytes());
        data[9] = 1;
        for (off, value) in [
            (0x10, 0x30000_u64),
            (0x18, RESOURCE_CLASS),
            (0x20, 0x30000),
            (0x28, 0x7e9000),
            (0x98, 14),
        ] {
            data[off..off + 8].copy_from_slice(&value.to_le_bytes());
        }
        data
    }

    fn map(data: &[u8; SLOT_BYTES]) -> [u8; MAP_BYTES] {
        data[NODE_MAP..NODE_MAP + MAP_BYTES].try_into().unwrap()
    }

    #[test]
    fn accepts_the_exact_physical_row_and_copied_map() {
        let data = node();
        let row = row(&data, &map(&data)).unwrap();
        assert_eq!(
            (row.stream_id, row.address, row.bytes, row.order),
            (0x2ee9, 0x30000, 0x7e9000, 14)
        );
    }

    #[test]
    fn rejects_other_shapes_or_rewritten_maps() {
        let data = node();
        let mut desc = map(&data);
        desc[0x20] ^= 16;
        assert!(row(&data, &desc).is_err());
        for (off, value) in [
            (8, 1),
            (9, 2),
            (0xa, 1),
            (0x8b, 16),
            (0x20, 16),
        ] {
            let mut changed = data;
            changed[off] = value;
            assert!(row(&changed, &map(&changed)).is_err(), "byte {off:#x}");
        }
    }

    #[test]
    fn row_region_is_observed_not_checked() {
        // r142: the first qword is not a stock allocation input (region 0 / class 5 range).
        for region in [0u64, 0x5000_0000] {
            let mut data = node();
            data[0x18..0x20].copy_from_slice(&region.to_le_bytes());
            let row = row(&data, &map(&data)).unwrap();
            assert_eq!((row.region, row.address, row.bytes), (region, 0x30000, 0x7e9000));
        }
    }

    fn lease_for(
        memory: &mut crate::streaming_memory::StreamingMemory<std::convert::Infallible>,
        region: u64,
        bytes: u64,
        logical: u64,
    ) -> Lease {
        use crate::streaming_memory::RangeRequest;
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        Lease {
            owner: 0x100,
            segment: Segment { node: 0x200, stream_id: 0x2ee9, order: 14, address: 0x30000, bytes },
            region,
            class: ScratchClass::ResourceStaging,
            logical_bytes: logical,
            reservation: memory
                .reserve(RangeRequest { bytes, alignment: super::super::PAGE_BYTES, access: Access::Cpu })
                .unwrap(),
            lane: bank.reserve_shared_lane().unwrap(),
            release_order_floor: 14,
            read_pinned: false,
            exchanging: false,
        }
    }

    #[test]
    fn region_zero_class6_lease_matches_by_recorded_class() {
        use crate::streaming_memory::StartupStreamingMemory;
        let data = {
            let mut data = node();
            data[0x18..0x20].copy_from_slice(&0u64.to_le_bytes());
            data
        };
        let row = row(&data, &map(&data)).unwrap();
        let mut memory = StartupStreamingMemory::<std::convert::Infallible>::new();
        memory.initialize(row.bytes * 2).unwrap();
        let owner = memory.owner_mut().unwrap();
        let mut lease = lease_for(owner, 0, row.bytes, row.bytes);
        assert!(row.matches(&lease, 0x100, 0x200));
        // A class-5 lease at the same address is not class-6 staging.
        lease.class = ScratchClass::Cpu;
        assert!(!row.matches(&lease, 0x100, 0x200));
    }

    #[test]
    fn class6_small_rows_use_the_allocation_rounding() {
        use crate::streaming_memory::StartupStreamingMemory;
        let mut memory = StartupStreamingMemory::<std::convert::Infallible>::new();
        memory.initialize(super::super::PAGE_BYTES * 8).unwrap();
        let owner = memory.owner_mut().unwrap();
        for (bytes, allocated) in [(0x40u64, 0x100u64), (0x101, 0x200), (0x800, 0x800), (0x801, 0x801)] {
            let mut data = node();
            data[0x28..0x30].copy_from_slice(&bytes.to_le_bytes());
            let row = row(&data, &map(&data)).unwrap();
            let lease = lease_for(owner, RESOURCE_CLASS, allocated, stock_scratch_size(bytes));
            assert!(row.matches(&lease, 0x100, 0x200), "{bytes:#x}");
            // The pre-r142 16-byte rounding no longer matches a small class-6 block.
            if bytes <= 0x800 && (bytes + 15) & !15 != allocated {
                let lease = lease_for(owner, RESOURCE_CLASS, stock_scratch_size(bytes), stock_scratch_size(bytes));
                assert!(!row.matches(&lease, 0x100, 0x200), "{bytes:#x}");
            }
        }
    }

    #[test]
    fn scratch_generation_must_belong_to_this_worker_node() {
        use crate::streaming_memory::{RangeRequest, StartupStreamingMemory};
        use std::convert::Infallible;
        let data = node();
        let row = row(&data, &map(&data)).unwrap();
        let mut memory = StartupStreamingMemory::<Infallible>::new();
        memory.initialize(row.bytes * 2).unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let mut lease = Lease {
            owner: 0x100,
            segment: Segment {
                node: 0x200,
                stream_id: row.stream_id,
                order: row.order,
                address: row.address,
                bytes: row.bytes,
            },
            region: RESOURCE_CLASS,
            class: super::super::ScratchClass::ResourceStaging,
            logical_bytes: row.bytes,
            reservation: memory
                .owner_mut()
                .unwrap()
                .reserve(RangeRequest {
                    bytes: row.bytes,
                    alignment: super::super::PAGE_BYTES,
                    access: Access::Cpu,
                })
                .unwrap(),
            lane,
            release_order_floor: 12,
            read_pinned: false,
            exchanging: false,
        };
        assert!(row.matches(&lease, 0x100, 0x200));
        assert!(!row.matches(&lease, 0x100, 0x300));
        assert!(!row.matches(&lease, 0x300, 0x200));
        lease.read_pinned = true;
        assert!(!row.matches(&lease, 0x100, 0x200));
        lease.read_pinned = false;
        lease.exchanging = true;
        assert!(!row.matches(&lease, 0x100, 0x200));
        lease.exchanging = false;
        lease.release_order_floor = 15;
        assert!(!row.matches(&lease, 0x100, 0x200));
        lease.release_order_floor = 12;
        lease.segment.order -= 1;
        assert!(!row.matches(&lease, 0x100, 0x200));
        lease.segment.order = row.order;
        lease.segment.stream_id += 1;
        assert!(!row.matches(&lease, 0x100, 0x200));
    }
}
