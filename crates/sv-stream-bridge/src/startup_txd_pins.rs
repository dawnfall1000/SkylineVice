//! Validate and pin the streaming generation backing a store relocation
//! callback whose node carries class-6 (GPU resource) rows.
//!
//! Two stores are admitted, each with its own native consumer in `sv-prim`:
//! the texture dictionary store (`RetailTxdStore`, vtable slot 4 08BFA4F0)
//! and the drawable dictionary store (`RetailDwdStore`, slot 4 08BDD970 ->
//! functor 00AA6E40). Every other store with class-6 rows is refused with
//! the self-identifying "untranslated class-6 store" message.
use super::{
    BANK_RVA, LEASES, PRIMARY_POOL, SCRATCH_ALLOCATOR, SLOT_BYTES, SLOT_LIMIT, STREAMING_MEMORY,
    Lease, ScratchClass, ScratchReadLease, observe_region,
};
use anyhow::{Context, Result, ensure};
use std::num::NonZeroUsize;
use std::ptr::NonNull;

static STORE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTxdStore") + 0x10000);
static STORE_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTxdStoreVtable") + 0x10000);
// 08BCF151/08BCF1C8/08BCF245 (ConstructRetailAssetStoresStaticInit) build the
// drawable dictionary store right after the TXD store; its vtable slot 4
// (0A2B8C98) is PlaceDwdStoreResource 08BDD970.
static DWD_STORE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDwdStore") + 0x10000);
static DWD_STORE_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDwdStoreVtable") + 0x10000);

/// The store whose slot-4 placement callback the worker is about to run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreKind {
    /// pgDictionary<grcTexture>: 08BFA4F0 places every member via 00AC3720.
    Txd,
    /// pgDictionary<gtaDrawable>: 00AA6E40 places each drawable via 00AA6790.
    Dwd,
}

/// Identify an admitted store from its live address and vtable (PE RVAs).
pub fn classify_store(
    image: usize,
    store: usize,
    vtable: usize,
    rvas: [(usize, usize); 2],
) -> Option<StoreKind> {
    let [txd, dwd] = rvas;
    let matches = |(object, table): (usize, usize)| {
        store == image.wrapping_add(object) && vtable == image.wrapping_add(table)
    };
    if matches(txd) {
        Some(StoreKind::Txd)
    } else if matches(dwd) {
        Some(StoreKind::Dwd)
    } else {
        None
    }
}

/// One relocation row copied from node+0x18: `(serialized region, mapped base, bytes)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RelocationRow {
    pub region: u64,
    pub base: usize,
    pub bytes: usize,
}

/// Stock datResource fix-up (e.g. 00AA6E40 / 08BFA4F0 inline loops): the first
/// row whose `[region, region + bytes)` holds the serialized pointer rebases
/// it by `base - region`. `None` is the stock INT 41 (no row matched).
pub fn relocate_serialized(rows: &[RelocationRow], serialized: u64) -> Option<usize> {
    rows.iter().find_map(|row| {
        let offset = serialized.checked_sub(row.region)?;
        (offset < row.bytes as u64).then(|| row.base.wrapping_add(offset as usize))
    })
}

pub struct PinnedDictionary {
    pub kind: StoreKind,
    pub object: NonZeroUsize,
    pub stream_id: u32,
    pub order: u64,
    /// TXD: member count (+0x38). DWD: drawable count (+0x38).
    pub expected: usize,
    spans: Vec<ScratchReadLease>,
    rows: Vec<RelocationRow>,
    cpu_count: usize,
}

impl PinnedDictionary {
    pub fn span(&self, address: usize, len: usize, cpu: bool) -> Result<*const u8> {
        let spans = if cpu {
            &self.spans[..self.cpu_count]
        } else {
            &self.spans[self.cpu_count..]
        };
        for span in spans {
            if let Some(offset) = address.checked_sub(span.destination.as_ptr().addr())
                && offset.checked_add(len).is_some_and(|end| end <= span.bytes)
            {
                return Ok(span.destination.as_ptr().wrapping_add(offset));
            }
        }
        anyhow::bail!("TXD address {address:#x} length {len:#x} is outside its generation");
    }

    /// True when any byte of `[address, address + len)` lies in a pinned class-6 span.
    pub fn touches_class6(&self, address: usize, len: usize) -> bool {
        let end = address.saturating_add(len.max(1));
        self.spans[self.cpu_count..].iter().any(|span| {
            let base = span.destination.as_ptr().addr();
            address < base + span.bytes && base < end
        })
    }

    /// Rebase one serialized pointer through this generation's relocation rows.
    pub fn relocate(&self, serialized: u64) -> Option<usize> {
        relocate_serialized(&self.rows, serialized)
    }
}

fn half(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn dword(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn word(bytes: &[u8], offset: usize) -> usize {
    usize::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

/// The span for row `index` (class by index: CPU spans first, then class 6) must be the
/// exact live block of this node and generation, recorded at allocation with that class
/// (the class splits the pinned spans into the CPU and class-6 consumers). The row's
/// first qword is only the relocation base for serialized pointers; it is not checked.
#[allow(clippy::too_many_arguments)]
fn source_lease_matches(
    lease: &Lease,
    class: ScratchClass,
    allocator: usize,
    node: usize,
    stream_id: u32,
    base: usize,
    callback_order: u64,
    bytes: usize,
) -> bool {
    !lease.read_pinned
        && lease.class == class
        && lease.owner == allocator
        && lease.segment.node == node
        && lease.segment.stream_id == stream_id
        && lease.segment.address == base
        && lease.segment.order <= callback_order
        && bytes != 0
        && bytes as u64 == lease.logical_bytes
        && bytes as u64 <= lease.reservation.requested_bytes
}

/// # Safety
/// Call only from the pinned store callback (08AE5506) with live guest records.
pub unsafe fn pin_dictionary(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> Result<Option<PinnedDictionary>> {
    ensure!(
        !image.is_null() && !node.is_null(),
        "missing TXD callback owner"
    );
    let bank = unsafe { image.add(BANK_RVA).cast::<*const u8>().read_unaligned() };
    ensure!(!bank.is_null(), "missing TXD streaming owner");
    let pool = unsafe { bank.add(PRIMARY_POOL) };
    let base = unsafe { pool.cast::<usize>().read_unaligned() };
    let stride = unsafe { pool.add(8).cast::<u32>().read_unaligned() } as usize;
    let capacity = unsafe { pool.add(0xc).cast::<u32>().read_unaligned() } as usize;
    let displacement = node
        .addr()
        .checked_sub(base)
        .context("invalid TXD worker node")?;
    ensure!(
        base != 0
            && stride == SLOT_BYTES
            && capacity <= SLOT_LIMIT
            && displacement.is_multiple_of(SLOT_BYTES)
            && displacement / SLOT_BYTES < capacity,
        "TXD callback node is outside the current worker pool"
    );
    let data = unsafe { node.cast::<[u8; SLOT_BYTES]>().read_unaligned() };
    let cpu_count = data[8] as usize;
    let gpu_count = data[9] as usize;
    if gpu_count == 0 {
        return Ok(None);
    }
    let store_vtable = if store.is_null() {
        0
    } else {
        unsafe { store.cast::<usize>().read_unaligned() }
    };
    let kind = classify_store(
        image.addr(),
        store.addr(),
        store_vtable,
        [(*STORE_RVA, *STORE_VTABLE_RVA), (*DWD_STORE_RVA, *DWD_STORE_VTABLE_RVA)],
    );
    ensure!(
        kind.is_some(),
        "untranslated class-6 store: store ELF {:#x} vtable ELF {:#x}, stream ID {:#x}, order {}, class5 rows {cpu_count}, class6 rows {gpu_count} (first class-6 bytes {:#x})",
        store.addr().wrapping_sub(image.addr()).wrapping_sub(0x10000),
        store_vtable.wrapping_sub(image.addr()).wrapping_sub(0x10000),
        dword(&data, 0),
        word(&data, 0x98),
        word(&data, 0x18 + cpu_count.min(3) * 0x18 + 16)
    );
    ensure!(
        cpu_count != 0 && cpu_count + gpu_count <= 4 && half(&data, 0xa) == 0,
        "unsupported {kind:?} relocation span counts"
    );
    let kind = kind.unwrap();
    ensure!(!descriptor.is_null(), "missing TXD relocation descriptor");
    let relocation = unsafe { descriptor.cast::<*const u8>().read_unaligned() };
    ensure!(!relocation.is_null(), "missing TXD relocation rows");
    // 08AE5487..5503 copies these counts, root and rows from node+8
    // before 08BFA51A takes them as the original store's relocation input.
    let len = 0x10 + (cpu_count + gpu_count) * 0x18;
    ensure!(
        unsafe { std::slice::from_raw_parts(relocation, len) } == &data[8..8 + len],
        "TXD relocation rows differ from their worker node"
    );

    let object = NonZeroUsize::new(word(&data, 0x10)).context("missing TXD dictionary root")?;
    let stream_id = dword(&data, 0);
    let callback_order = word(&data, 0x98) as u64;
    let allocator = unsafe { bank.add(SCRATCH_ALLOCATOR) }.addr();
    let mut leases = LEASES
        .lock()
        .map_err(|_| anyhow::anyhow!("TXD scratch registry poisoned"))?;
    let mut memory = STREAMING_MEMORY
        .lock()
        .map_err(|_| anyhow::anyhow!("TXD scratch memory poisoned"))?;
    let memory = memory.owner_mut().context("missing TXD scratch memory")?;
    let mut order = None;
    let mut checked = Vec::with_capacity(cpu_count + gpu_count);
    let mut rows = Vec::with_capacity(cpu_count + gpu_count);
    for index in 0..cpu_count + gpu_count {
        let row = 0x18 + index * 0x18;
        let region = word(&data, row) as u64;
        let base = word(&data, row + 8);
        let bytes = word(&data, row + 16);
        let class = if index < cpu_count {
            ScratchClass::Cpu
        } else {
            ScratchClass::ResourceStaging
        };
        let lease = leases
            .live
            .get(&base)
            .context("TXD source lease unavailable")?;
        observe_region("stream scratch txd pin region", lease, region as u64, index);
        ensure!(
            source_lease_matches(lease, class, allocator, node.addr(), stream_id, base, callback_order, bytes)
                && *order.get_or_insert(lease.segment.order) == lease.segment.order
                && !checked.iter().any(|&(address, _, _, _)| address == base),
            "TXD source lease does not match the current relocation generation: row {index} region {region:#x} base {base:#x} bytes {bytes:#x}; lease class {:?} region {:#x} node {:#x} id {:#x} order {} logical {:#x} requested {:#x} pinned {}",
            lease.class, lease.region, lease.segment.node, lease.segment.stream_id, lease.segment.order,
            lease.logical_bytes, lease.reservation.requested_bytes, lease.read_pinned
        );
        let backing = memory
            .cpu_bytes(lease.reservation.id)
            .map_err(|error| anyhow::anyhow!("TXD mapping is unavailable: {error:?}"))?;
        ensure!(
            backing.as_ptr().addr() == base && backing.len() >= bytes,
            "TXD mapping changed"
        );
        // Construct the address from the owning mapping, without borrowing its
        // contents across the subsequent title relocation calls.
        let destination = NonNull::new(backing.as_ptr().cast_mut()).context("null TXD mapping")?;
        checked.push((base, lease.reservation, destination, bytes));
        rows.push(RelocationRow { region, base, bytes });
    }
    let expected = checked[..cpu_count]
        .iter()
        .find_map(|&(base, _, destination, bytes)| {
            let offset = object.get().checked_sub(base)?;
            if offset.checked_add(0x3a)? > bytes {
                return None;
            }
            let field = unsafe { destination.as_ptr().add(offset + 0x38) };
            Some(unsafe { field.cast::<u16>().read_unaligned() } as usize)
        })
        .context("TXD dictionary root is outside CPU spans")?;
    // Both dictionaries are pgDictionary<T>: +0x30 entries, +0x38 u16 count.
    ensure!(expected != 0, "empty class-6 {kind:?} dictionary");
    let order = order.context("missing TXD allocation generation")?;
    // No failure after marking a pin. Drop the completed scope outside the
    // registry lock so each ScratchReadLease can clear its reservation pin.
    let mut spans = Vec::with_capacity(checked.len());
    for (base, reservation, destination, bytes) in checked {
        leases.live.get_mut(&base).unwrap().read_pinned = true;
        spans.push(ScratchReadLease {
            base,
            reservation,
            destination,
            bytes,
        });
    }
    Ok(Some(PinnedDictionary { kind, object, stream_id, order, spans, rows, cpu_count, expected }))
}

#[cfg(test)]
mod tests {
    use super::super::{Lease, Segment, CPU_CLASS, RESOURCE_CLASS};
    use super::*;
    use crate::streaming_memory::{Access, PAGE_BYTES, RangeRequest};

    #[test]
    fn region_zero_source_lease_matches_by_recorded_class() {
        let mut memory = crate::streaming_memory::StartupStreamingMemory::<std::convert::Infallible>::new();
        memory.initialize(PAGE_BYTES * 2).unwrap();
        let owner = memory.owner_mut().unwrap();
        let mut bank = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = bank.reserve_shared_lane().unwrap();
        let reservation = owner
            .reserve(RangeRequest { bytes: 0x2000, alignment: PAGE_BYTES, access: Access::Cpu })
            .unwrap();
        let segment = Segment { node: 0x200, stream_id: 0x36e7, order: 2851, address: 0x40000, bytes: 0x2000 };
        let mut lease = Lease {
            owner: 0x100,
            segment,
            region: 0,
            class: ScratchClass::ResourceStaging,
            logical_bytes: 0x2000,
            reservation,
            lane,
            release_order_floor: 2851,
            read_pinned: false,
            exchanging: false,
        };
        let check = |lease: &Lease, class| {
            source_lease_matches(lease, class, 0x100, 0x200, 0x36e7, 0x40000, 2851, 0x2000)
        };
        assert!(check(&lease, ScratchClass::ResourceStaging));
        assert!(!check(&lease, ScratchClass::Cpu));
        lease.class = ScratchClass::Cpu;
        assert!(check(&lease, ScratchClass::Cpu));
        lease.read_pinned = true;
        assert!(!check(&lease, ScratchClass::Cpu));
        let _ = (CPU_CLASS, RESOURCE_CLASS);
    }

    #[test]
    fn relocation_rows_follow_the_stock_first_match() {
        let rows = [
            RelocationRow { region: 0x5000_0000, base: 0x1000_0000, bytes: 0x610 },
            RelocationRow { region: 0x6000_0000, base: 0x2000_0000, bytes: 0x2_0000 },
            RelocationRow { region: 0x6002_0000, base: 0x3000_0000, bytes: 0xaf00 },
        ];
        assert_eq!(relocate_serialized(&rows, 0x5000_0008), Some(0x1000_0008));
        assert_eq!(relocate_serialized(&rows, 0x6001_fff0), Some(0x2001_fff0));
        assert_eq!(relocate_serialized(&rows, 0x6002_0010), Some(0x3000_0010));
        assert_eq!(relocate_serialized(&rows, 0x5000_0610), None);
        assert_eq!(relocate_serialized(&rows, 0x6002_af00), None);
        assert_eq!(relocate_serialized(&rows, 0), None);
    }

    #[test]
    fn only_the_txd_and_dwd_stores_are_admitted() {
        let image = 0x7ff6_0000_0000;
        let rvas = [(0x0e7a_23b0, 0x0a2c_9a08), (0x0e7a_24d0, 0x0a2c_8c78)];
        assert_eq!(classify_store(image, image + 0x0e7a_23b0, image + 0x0a2c_9a08, rvas), Some(StoreKind::Txd));
        assert_eq!(classify_store(image, image + 0x0e7a_24d0, image + 0x0a2c_8c78, rvas), Some(StoreKind::Dwd));
        // a store with the other store's vtable, or an unrelated store
        assert_eq!(classify_store(image, image + 0x0e7a_24d0, image + 0x0a2c_9a08, rvas), None);
        assert_eq!(classify_store(image, image + 0x0e7a_2000, image + 0x0a2c_8c78, rvas), None);
        assert_eq!(classify_store(image, 0, 0, rvas), None);
    }

    /// Fixture of boot r77t's stream ID 0x36e7 shape (order 2851): one
    /// class-5 row and two class-6 rows, scaled down to two pages.
    #[test]
    fn dwd_generation_pins_its_class6_rows_and_other_stores_keep_the_refusal() {
        let mut memory = STREAMING_MEMORY.lock().unwrap();
        let _ = memory.initialize(PAGE_BYTES * 16);
        let owner = memory.owner_mut().unwrap();
        let mut bank_storage = vec![0u8; SCRATCH_ALLOCATOR + 0x10];
        let mut nodes = vec![[0u8; SLOT_BYTES]; 1];
        let node = nodes[0].as_mut_ptr();
        let stream_id = 0x36e7u32;
        let order = 2851u64;
        let allocator = bank_storage.as_ptr().addr() + SCRATCH_ALLOCATOR;
        let mut apr = crate::startup_apr_bank::StartupAprBank::initialize().unwrap();
        let lane = apr.reserve_shared_lane().unwrap();
        let shape = [(CPU_CLASS, 0x610u64), (RESOURCE_CLASS, 0x2000), (RESOURCE_CLASS + 0x2000, 0xaf0)];
        let mut bases = Vec::new();
        let mut leases = Vec::new();
        for (index, (region, bytes)) in shape.into_iter().enumerate() {
            let reservation = owner
                .reserve(RangeRequest { bytes, alignment: 16, access: Access::Cpu })
                .unwrap();
            owner.publish_cpu(reservation.id).unwrap();
            let base = owner.cpu_bytes_mut(reservation.id).unwrap().as_mut_ptr().addr();
            let row = 0x18 + index * 0x18;
            nodes[0][row..row + 8].copy_from_slice(&region.to_le_bytes());
            nodes[0][row + 8..row + 16].copy_from_slice(&base.to_le_bytes());
            nodes[0][row + 16..row + 24].copy_from_slice(&(bytes as usize).to_le_bytes());
            let segment = Segment { node: node.addr(), stream_id, order, address: base, bytes };
            leases.push((
                base,
                Lease {
                    owner: allocator,
                    segment,
                    region,
                    class: if region >= RESOURCE_CLASS {
                        super::super::ScratchClass::ResourceStaging
                    } else {
                        super::super::ScratchClass::Cpu
                    },
                    logical_bytes: bytes,
                    reservation,
                    lane,
                    release_order_floor: order,
                    read_pinned: false,
                    exchanging: false,
                },
            ));
            if index == 0 {
                // Dwd root inside the class-5 span with one drawable (+0x38).
                owner.cpu_bytes_mut(reservation.id).unwrap()[0x138] = 1;
            }
            bases.push(base);
        }
        let root = bases[0] + 0x100;
        drop(memory);
        LEASES.lock().unwrap().live.extend(leases);
        nodes[0][0..4].copy_from_slice(&stream_id.to_le_bytes());
        nodes[0][8] = 1;
        nodes[0][9] = 2;
        nodes[0][0x10..0x18].copy_from_slice(&root.to_le_bytes());
        nodes[0][0x98..0xa0].copy_from_slice(&order.to_le_bytes());
        let relocation = nodes[0][8..8 + 0x10 + 3 * 0x18].to_vec();
        let descriptor = [relocation.as_ptr()];

        // image + BANK_RVA and the two store objects share one buffer.
        let dwd = *DWD_STORE_RVA;
        let txd = *STORE_RVA;
        let mut window = vec![0u8; dwd.max(txd) - BANK_RVA + 0x10];
        let image = window.as_ptr().wrapping_sub(BANK_RVA);
        window[..8].copy_from_slice(&bank_storage.as_ptr().addr().to_le_bytes());
        let pool = &mut bank_storage[PRIMARY_POOL..PRIMARY_POOL + 0x10];
        pool[..8].copy_from_slice(&node.addr().to_le_bytes());
        pool[8..12].copy_from_slice(&(SLOT_BYTES as u32).to_le_bytes());
        pool[12..16].copy_from_slice(&1u32.to_le_bytes());
        let dwd_vtable = image.addr().wrapping_add(*DWD_STORE_VTABLE_RVA);
        window[dwd - BANK_RVA..dwd - BANK_RVA + 8].copy_from_slice(&dwd_vtable.to_le_bytes());
        window[txd - BANK_RVA..txd - BANK_RVA + 8].copy_from_slice(&dwd_vtable.to_le_bytes());
        let store = |rva: usize| image.wrapping_add(rva);
        let descriptor = descriptor.as_ptr().cast::<u8>();

        let pins = unsafe { pin_dictionary(image, store(dwd), node, descriptor) }
            .unwrap()
            .unwrap();
        assert_eq!(pins.kind, StoreKind::Dwd);
        assert_eq!((pins.object.get(), pins.stream_id, pins.order, pins.expected), (root, stream_id, order, 1));
        assert_eq!(pins.relocate(0x5000_0200), Some(bases[0] + 0x200));
        assert_eq!(pins.relocate(0x6000_2010), Some(bases[2] + 0x10));
        assert!(pins.touches_class6(bases[1] + 0x1ff0, 0x20));
        assert!(pins.span(bases[1] + 0x1ff0, 0x20, false).is_err());
        assert!(pins.span(bases[2], 0xaf0, false).is_ok());
        assert!(!pins.touches_class6(bases[0], 0x610));
        assert!(LEASES.lock().unwrap().live[&bases[1]].read_pinned);
        // A second callback over the same pinned generation is refused.
        assert!(unsafe { pin_dictionary(image, store(dwd), node, descriptor) }.is_err());
        drop(pins);
        assert!(bases.iter().all(|base| !LEASES.lock().unwrap().live[base].read_pinned));

        // The TXD store object with the DWD vtable keeps the refusal.
        let error = unsafe { pin_dictionary(image, store(txd), node, descriptor) }
            .err()
            .unwrap()
            .to_string();
        assert!(error.starts_with("untranslated class-6 store: store ELF 0xe7923b0 vtable ELF 0xa2b8c78, stream ID 0x36e7, order 2851, class5 rows 1, class6 rows 2"), "{error}");
        for base in &bases {
            LEASES.lock().unwrap().live.remove(base);
        }
    }
}
