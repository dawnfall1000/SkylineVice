//! Validate and pin the streaming generation backing a TXD callback.
use super::{
    BANK_RVA, LEASES, PRIMARY_POOL, SCRATCH_ALLOCATOR, SLOT_BYTES, SLOT_LIMIT, STREAMING_MEMORY,
    ScratchClass, ScratchReadLease,
};
use anyhow::{Context, Result, ensure};
use std::num::NonZeroUsize;
use std::ptr::NonNull;

static STORE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTxdStore") + 0x10000);
static STORE_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTxdStoreVtable") + 0x10000);

pub struct PinnedDictionary {
    pub object: NonZeroUsize,
    pub stream_id: u32,
    pub order: u64,
    pub expected: usize,
    spans: Vec<ScratchReadLease>,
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

/// # Safety
/// Call only from the pinned TxdStore callback with live guest records.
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
    ensure!(
        store.addr() == image.addr() + (*STORE_RVA)
            && store_vtable == image.addr() + (*STORE_VTABLE_RVA),
        "untranslated class-6 store: store ELF {:#x} vtable ELF {:#x}, stream ID {:#x}, order {}, class5 rows {cpu_count}, class6 rows {gpu_count} (first class-6 bytes {:#x})",
        store.addr().wrapping_sub(image.addr()).wrapping_sub(0x10000),
        store_vtable.wrapping_sub(image.addr()).wrapping_sub(0x10000),
        dword(&data, 0),
        word(&data, 0x98),
        word(&data, 0x18 + cpu_count.min(3) * 0x18 + 16)
    );
    ensure!(
        cpu_count != 0 && cpu_count + gpu_count <= 4 && half(&data, 0xa) == 0,
        "unsupported TXD relocation span counts"
    );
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
        ensure!(
            !lease.read_pinned
                && class.regions().contains(&region)
                && lease.region == region
                && lease.owner == allocator
                && lease.segment.node == node.addr()
                && lease.segment.stream_id == stream_id
                && lease.segment.address == base
                && lease.segment.order <= callback_order
                && *order.get_or_insert(lease.segment.order) == lease.segment.order
                && bytes != 0
                && bytes as u64 == lease.logical_bytes
                && bytes as u64 <= lease.reservation.requested_bytes
                && !checked.iter().any(|&(address, _, _, _)| address == base),
            "TXD source lease does not match the current relocation generation"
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
    ensure!(expected != 0, "empty class-6 TXD dictionary");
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
    Ok(Some(PinnedDictionary { object, stream_id, order, spans, cpu_count, expected }))
}
