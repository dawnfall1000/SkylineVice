//! Read the streaming generation behind a store relocation callback whose
//! node carries class-6 (GPU resource) rows.
//!
//! Two stores are admitted, each with its own native consumer in `sv-prim`:
//! the texture dictionary store (`RetailTxdStore`, vtable slot 4 08BFA4F0)
//! and the drawable dictionary store (`RetailDwdStore`, slot 4 08BDD970 ->
//! functor 00AA6E40). Every other store with class-6 rows is refused with
//! the self-identifying "untranslated class-6 store" message.
//!
//! r152: the rows are the title's own allocations (stock streaming allocator
//! on the base's AMPR). The generation is keyed by the node's title
//! addresses and sizes. It is valid only during the stock relocation
//! callback (08AE5506): the native consumer reads and copies the texels it
//! needs there, before the title can release the rows.
use super::{PRIMARY_POOL, SLOT_BYTES, SLOT_LIMIT, bank_rva};
use anyhow::{Context, Result, ensure};
use std::num::NonZeroUsize;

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

/// The title generation of one relocation callback. Holds no memory; every
/// span is a title address that is valid until the callback returns.
pub struct PinnedDictionary {
    pub kind: StoreKind,
    pub object: NonZeroUsize,
    pub stream_id: u32,
    pub order: u64,
    /// TXD: member count (+0x38). DWD: drawable count (+0x38).
    pub expected: usize,
    rows: Vec<RelocationRow>,
    cpu_count: usize,
}

impl PinnedDictionary {
    fn spans(&self, cpu: bool) -> &[RelocationRow] {
        if cpu {
            &self.rows[..self.cpu_count]
        } else {
            &self.rows[self.cpu_count..]
        }
    }

    pub fn span(&self, address: usize, len: usize, cpu: bool) -> Result<*const u8> {
        for row in self.spans(cpu) {
            if let Some(offset) = address.checked_sub(row.base)
                && offset.checked_add(len).is_some_and(|end| end <= row.bytes)
            {
                return Ok(row.base.wrapping_add(offset) as *const u8);
            }
        }
        anyhow::bail!("TXD address {address:#x} length {len:#x} is outside its generation");
    }

    /// True when any byte of `[address, address + len)` lies in a class-6 row.
    pub fn touches_class6(&self, address: usize, len: usize) -> bool {
        let end = address.saturating_add(len.max(1));
        self.spans(false)
            .iter()
            .any(|row| address < row.base + row.bytes && row.base < end)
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

/// Read the node's rows: CPU rows first, then class 6, each the title's
/// `(region, base, bytes)`. A zero base or size is not a readable span.
fn node_rows(data: &[u8; SLOT_BYTES], cpu_count: usize, gpu_count: usize) -> Result<Vec<RelocationRow>> {
    let mut rows = Vec::with_capacity(cpu_count + gpu_count);
    for index in 0..cpu_count + gpu_count {
        let at = 0x18 + index * 0x18;
        let row = RelocationRow {
            region: word(data, at) as u64,
            base: word(data, at + 8),
            bytes: word(data, at + 16),
        };
        ensure!(
            row.base != 0 && row.bytes != 0 && row.base.checked_add(row.bytes).is_some(),
            "TXD row {index} is not a title span: base {:#x} bytes {:#x}",
            row.base,
            row.bytes
        );
        rows.push(row);
    }
    Ok(rows)
}

/// # Safety
/// Call only from the store callback bridge (08AE5506) with live guest records.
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
    let bank = unsafe { image.add(bank_rva()).cast::<*const u8>().read_unaligned() };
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
    unsafe { pin_node(image, store, &data, descriptor) }
}

/// The node-level half of [`pin_dictionary`], after the pool lookup.
///
/// # Safety
/// `data` is the live node; the descriptor and the dictionary root are
/// readable title memory for the duration of the callback.
unsafe fn pin_node(
    image: *const u8,
    store: *const u8,
    data: &[u8; SLOT_BYTES],
    descriptor: *const u8,
) -> Result<Option<PinnedDictionary>> {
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
        dword(data, 0),
        word(data, 0x98),
        word(data, 0x18 + cpu_count.min(3) * 0x18 + 16)
    );
    ensure!(
        cpu_count != 0 && cpu_count + gpu_count <= 4 && half(data, 0xa) == 0,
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

    let object = NonZeroUsize::new(word(data, 0x10)).context("missing TXD dictionary root")?;
    let stream_id = dword(data, 0);
    let order = word(data, 0x98) as u64;
    let rows = node_rows(data, cpu_count, gpu_count)?;
    let expected = rows[..cpu_count]
        .iter()
        .find_map(|row| {
            let offset = object.get().checked_sub(row.base)?;
            if offset.checked_add(0x3a)? > row.bytes {
                return None;
            }
            let field = row.base.wrapping_add(offset + 0x38) as *const u16;
            Some(unsafe { field.read_unaligned() } as usize)
        })
        .context("TXD dictionary root is outside CPU spans")?;
    // Both dictionaries are pgDictionary<T>: +0x30 entries, +0x38 u16 count.
    ensure!(expected != 0, "empty class-6 {kind:?} dictionary");
    Ok(Some(PinnedDictionary { kind, object, stream_id, order, rows, cpu_count, expected }))
}

#[cfg(test)]
mod tests {
    use super::super::{CPU_CLASS, RESOURCE_CLASS};
    use super::*;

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

    /// Boot r77t's stream ID 0x36e7 shape (order 2851): one class-5 row and
    /// two class-6 rows, at plain title addresses (no native owner).
    #[test]
    fn dwd_generation_is_keyed_by_its_title_rows_and_other_stores_keep_the_refusal() {
        let stream_id = 0x36e7u32;
        let order = 2851u64;
        let shape = [(CPU_CLASS, 0x610usize), (RESOURCE_CLASS, 0x2000), (RESOURCE_CLASS + 0x2000, 0xaf0)];
        let mut storage: Vec<Vec<u8>> = shape.iter().map(|&(_, bytes)| vec![0u8; bytes]).collect();
        // Dwd root inside the class-5 span with one drawable (+0x38).
        storage[0][0x138] = 1;
        let bases: Vec<usize> = storage.iter().map(|span| span.as_ptr().addr()).collect();
        let mut node = [0u8; SLOT_BYTES];
        for (index, &(region, bytes)) in shape.iter().enumerate() {
            let row = 0x18 + index * 0x18;
            node[row..row + 8].copy_from_slice(&region.to_le_bytes());
            node[row + 8..row + 16].copy_from_slice(&bases[index].to_le_bytes());
            node[row + 16..row + 24].copy_from_slice(&bytes.to_le_bytes());
        }
        let root = bases[0] + 0x100;
        node[0..4].copy_from_slice(&stream_id.to_le_bytes());
        node[8] = 1;
        node[9] = 2;
        node[0x10..0x18].copy_from_slice(&root.to_le_bytes());
        node[0x98..0xa0].copy_from_slice(&order.to_le_bytes());
        let relocation = node[8..8 + 0x10 + 3 * 0x18].to_vec();
        let descriptor = [relocation.as_ptr()];
        let descriptor = descriptor.as_ptr().cast::<u8>();

        let dwd = *DWD_STORE_RVA;
        let txd = *STORE_RVA;
        let lowest = dwd.min(txd);
        let mut window = vec![0u8; dwd.max(txd) - lowest + 0x10];
        let image = window.as_ptr().wrapping_sub(lowest);
        let dwd_vtable = image.addr().wrapping_add(*DWD_STORE_VTABLE_RVA);
        window[dwd - lowest..dwd - lowest + 8].copy_from_slice(&dwd_vtable.to_le_bytes());
        window[txd - lowest..txd - lowest + 8].copy_from_slice(&dwd_vtable.to_le_bytes());
        let store = |rva: usize| image.wrapping_add(rva);

        let pins = unsafe { pin_node(image, store(dwd), &node, descriptor) }.unwrap().unwrap();
        assert_eq!(pins.kind, StoreKind::Dwd);
        assert_eq!((pins.object.get(), pins.stream_id, pins.order, pins.expected), (root, stream_id, order, 1));
        assert_eq!(pins.relocate(0x5000_0200), Some(bases[0] + 0x200));
        assert_eq!(pins.relocate(0x6000_2010), Some(bases[2] + 0x10));
        assert!(pins.touches_class6(bases[1] + 0x1ff0, 0x20));
        assert!(pins.span(bases[1] + 0x1ff0, 0x20, false).is_err());
        assert_eq!(pins.span(bases[2], 0xaf0, false).unwrap().addr(), bases[2]);
        assert!(!pins.touches_class6(bases[0], 0x610));
        // The same generation can be read again: nothing is pinned.
        assert!(unsafe { pin_node(image, store(dwd), &node, descriptor) }.is_ok());

        // The TXD store object with the DWD vtable keeps the refusal.
        let error = unsafe { pin_node(image, store(txd), &node, descriptor) }
            .err()
            .unwrap()
            .to_string();
        assert!(error.starts_with("untranslated class-6 store: "), "{error}");
        assert!(error.contains("stream ID 0x36e7, order 2851, class5 rows 1, class6 rows 2"), "{error}");
        drop(window);

        // A zero row is not a title span.
        let mut zero = node;
        zero[0x18 + 0x18 + 8..0x18 + 0x18 + 16].fill(0);
        assert!(node_rows(&zero, 1, 2).is_err());
    }
}
