//! The plain streaming allocation module's physical rows are title CPU
//! staging. Its +0x20 relocation callback is `ret`; the stock SetResource
//! path publishes the address.
//!
//! r152: the rows are allocated and released by the title's own streaming
//! allocator on the base's AMPR. Native consumers key them by the title's
//! address and size and read them only inside a title event that holds the
//! allocation (the relocation callback, the Bink codec completion).

use super::{MAX_SEGMENT_BYTES, PAGE_BYTES, SLOT_BYTES, primary_scratch_allocator};
use anyhow::{Context, Result, ensure};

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

/// A title CPU staging span `{address, bytes}`. It is an identity, not a
/// pin: the title allocator owns the bytes and may release them after the
/// event that handed them out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalStaging {
    pub address: usize,
    pub bytes: usize,
}

/// The title's staging span published to a producer (cfg+0x10/+0x18).
pub fn physical_staging(address: usize, bytes: usize) -> Option<PhysicalStaging> {
    (address != 0 && bytes != 0 && address.checked_add(bytes).is_some())
        .then_some(PhysicalStaging { address, bytes })
}

impl PhysicalStaging {
    /// Read the title's bytes in place.
    ///
    /// # Safety
    /// The caller is inside the title event that keeps this allocation live
    /// (the codec completion callback holds its ring slot), has proven that
    /// every writer of the span finished, and copies what it keeps.
    pub unsafe fn with_completed_bytes<T>(self, read: impl FnOnce(&[u8]) -> T) -> Result<T> {
        ensure!(physical_staging(self.address, self.bytes) == Some(self), "invalid title staging span");
        Ok(read(unsafe { std::slice::from_raw_parts(self.address as *const u8, self.bytes) }))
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
    ensure!(
        address != 0
            && address.is_multiple_of(PAGE_BYTES as usize)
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

/// The allocation module's no-op relocation scope. Nothing is pinned: the
/// stock callback is `ret` and the title owns the row.
#[derive(Debug)]
pub struct PlainAllocation {
    pub stream_id: u32,
    pub staging: Option<PhysicalStaging>,
}

/// Identify the plain allocation module's relocation callback. None leaves
/// other stores and the type-1 path to the common dispatcher. A row the
/// reader does not recognise is logged once; stock continues either way.
///
/// # Safety
/// Only for the original worker-owned RDI/R15/RDX at ELF 08AE5503 with the
/// live title image.
pub unsafe fn classify_allocation_store(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> Result<Option<PlainAllocation>> {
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
    unsafe { primary_scratch_allocator(image, &[node]) }
        .context("plain allocation relocation node is outside the active scratch pool")?;
    ensure!(
        unsafe { vtable.add(0x20).cast::<usize>().read_unaligned() }
            == image.addr() + *RELOCATE_RVA,
        "plain allocation module's relocation callback is not the stock no-op"
    );
    let data = unsafe { node.cast::<[u8; SLOT_BYTES]>().read_unaligned() };
    let stream_id = u32::from_le_bytes(data[..4].try_into().unwrap());
    let map = if descriptor.is_null() {
        std::ptr::null()
    } else {
        unsafe { descriptor.cast::<*const [u8; MAP_BYTES]>().read_unaligned() }
    };
    let parsed = if map.is_null() {
        Err(anyhow::anyhow!("allocation module ID {stream_id:#x}: missing relocation rows"))
    } else {
        let map = unsafe { map.read_unaligned() };
        row(&data, &map)
    };
    let staging = match parsed {
        Ok(row) => {
            let _ = (row.region, row.order, row.stream_id);
            physical_staging(row.address, row.bytes as usize)
        }
        Err(error) => {
            sv_core::startup_guard_log::observe_once("plain allocation row", u64::from(stream_id), || {
                format!("{error:#}; the stock no-op relocation continues")
            });
            None
        }
    };
    Ok(Some(PlainAllocation { stream_id, staging }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESOURCE_CLASS: u64 = super::super::RESOURCE_CLASS;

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
        for region in [0u64, 0x5000_0000] {
            let mut data = node();
            data[0x18..0x20].copy_from_slice(&region.to_le_bytes());
            let row = row(&data, &map(&data)).unwrap();
            assert_eq!((row.region, row.address, row.bytes), (region, 0x30000, 0x7e9000));
        }
    }

    #[test]
    fn staging_is_keyed_by_the_title_address_and_size() {
        let bytes = vec![7u8; 0x40];
        let staging = physical_staging(bytes.as_ptr().addr(), bytes.len()).unwrap();
        assert_eq!(staging, PhysicalStaging { address: bytes.as_ptr().addr(), bytes: 0x40 });
        let sum = unsafe { staging.with_completed_bytes(|src| src.iter().map(|&b| u32::from(b)).sum::<u32>()) };
        assert_eq!(sum.unwrap(), 7 * 0x40);
        assert_eq!(physical_staging(0, 0x40), None);
        assert_eq!(physical_staging(0x1000, 0), None);
        assert_eq!(physical_staging(usize::MAX, 2), None);
    }
}
