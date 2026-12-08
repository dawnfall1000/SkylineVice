//! Read the streaming generation behind a store relocation callback whose
//! node carries class-6 (GPU resource) rows.
//!
//! Three stores are admitted, each with its own native consumer in `sv-prim`:
//! the texture dictionary store (`RetailTxdStore`, vtable slot 4 08BFA4F0),
//! the drawable dictionary store (`RetailDwdStore`, slot 4 08BDD970 ->
//! functor 00AA6E40) and the single-drawable store (`RetailDrawableStore`
//! 0E792598, vtable 0A2B8B48; r163a stream ID 0x2b86a). Any other store with
//! class-6 rows (RetailFragmentStore 0E799630, RetailPtFxAssetStore 0E7926F0,
//! and whatever follows) gets a Generic scope: only the node's rows are
//! pinned, no root is walked and nothing is expected; the store-independent
//! texture and buffer primitives admit what lies in those rows on demand and
//! leave everything else stock. A Generic node that cannot be pinned is
//! observed once and runs stock, unscoped (AGENTS.md "Let the game's code run").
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
// r165: the single-drawable store (12 code references, e.g.
// GetParentTxdForStreamingIndex 00AA47E0); its resource root is one
// drawable, laid out like each entry of a DWD dictionary.
static DRAWABLE_STORE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDrawableStore") + 0x10000);
static DRAWABLE_STORE_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDrawableStoreVtable") + 0x10000);

/// Observation site: a store without a layout got the generic class-6 scope.
pub const GENERIC_CLASS6_STORE: &str = "class-6 store without a store layout: generic class-6 scope opened";
/// Observation site: a store without a layout whose node cannot be pinned.
pub const UNSCOPED_CLASS6_STORE: &str =
    "class-6 store node not pinnable for the generic scope (runs stock, unscoped)";

/// The store whose slot-4 placement callback the worker is about to run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreKind {
    /// pgDictionary<grcTexture>: 08BFA4F0 places every member via 00AC3720.
    Txd,
    /// pgDictionary<gtaDrawable>: 00AA6E40 places each drawable via 00AA6790.
    Dwd,
    /// One gtaDrawable as the resource root (RetailDrawableStore).
    Drawable,
    /// Any other store with class-6 rows (no store layout): rows only.
    /// `store` and `vtable` are ELF VAs, for logging.
    Generic { store: usize, vtable: usize },
}

impl StoreKind {
    /// A store whose layout the bridge walks (TXD, DWD, Drawable).
    pub fn is_owned(self) -> bool {
        !matches!(self, StoreKind::Generic { .. })
    }
}

/// Identify an admitted store from its live address and vtable (PE RVAs).
pub fn classify_store(
    image: usize,
    store: usize,
    vtable: usize,
    rvas: [(usize, usize); 3],
) -> Option<StoreKind> {
    let [txd, dwd, drawable] = rvas;
    let matches = |(object, table): (usize, usize)| {
        store == image.wrapping_add(object) && vtable == image.wrapping_add(table)
    };
    if matches(txd) {
        Some(StoreKind::Txd)
    } else if matches(dwd) {
        Some(StoreKind::Dwd)
    } else if matches(drawable) {
        Some(StoreKind::Drawable)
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
    /// TXD: member count (+0x38). DWD: drawable count (+0x38). Drawable: 1.
    /// Generic: 0 (nothing is expected).
    pub expected: usize,
    rows: Vec<RelocationRow>,
    cpu_count: usize,
}

impl PinnedDictionary {
    /// A generation over explicit rows (CPU rows first). For synthetic
    /// scopes in the consumers' GPU-free tests; the bridge uses `pin_dictionary`.
    pub fn from_rows(
        kind: StoreKind,
        object: NonZeroUsize,
        stream_id: u32,
        order: u64,
        expected: usize,
        rows: Vec<RelocationRow>,
        cpu_count: usize,
    ) -> Self {
        assert!(cpu_count <= rows.len());
        PinnedDictionary { kind, object, stream_id, order, expected, rows, cpu_count }
    }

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
/// A class-6 store the bridge has no scope for: its identity for the log.
fn describe_unscoped(image: usize, store: usize, store_vtable: usize, data: &[u8; SLOT_BYTES]) -> String {
    let cpu_count = data[8] as usize;
    let gpu_count = data[9] as usize;
    format!(
        "store ELF {:#x} vtable ELF {:#x}, stream ID {:#x}, order {}, class5 rows {cpu_count}, class6 rows {gpu_count} (first class-6 bytes {:#x})",
        store.wrapping_sub(image).wrapping_sub(0x10000),
        store_vtable.wrapping_sub(image).wrapping_sub(0x10000),
        dword(data, 0),
        word(data, 0x98),
        word(data, 0x18 + cpu_count.min(3) * 0x18 + 16)
    )
}

/// Pin the node's rows (CPU rows first, then class 6) and its root for
/// `kind`, after checking them against the relocation descriptor. Every
/// failure is a node whose spans the native consumers could not trust.
///
/// # Safety
/// `data` is the live node; the descriptor is readable title memory.
unsafe fn pin_rows(kind: StoreKind, data: &[u8; SLOT_BYTES], descriptor: *const u8) -> Result<PinnedDictionary> {
    let cpu_count = data[8] as usize;
    let gpu_count = data[9] as usize;
    // The rows beyond node+0x78 are not readable from the node.
    ensure!(
        cpu_count != 0 && cpu_count + gpu_count <= 4 && half(data, 0xa) == 0,
        "unsupported {kind:?} relocation span counts"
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
    let object = NonZeroUsize::new(word(data, 0x10)).context("missing TXD dictionary root")?;
    let rows = node_rows(data, cpu_count, gpu_count)?;
    Ok(PinnedDictionary {
        kind,
        object,
        stream_id: dword(data, 0),
        order: word(data, 0x98) as u64,
        expected: 0,
        rows,
        cpu_count,
    })
}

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
        [
            (*STORE_RVA, *STORE_VTABLE_RVA),
            (*DWD_STORE_RVA, *DWD_STORE_VTABLE_RVA),
            (*DRAWABLE_STORE_RVA, *DRAWABLE_STORE_VTABLE_RVA),
        ],
    );
    let Some(kind) = kind else {
        // No store layout: a Generic scope over the node's rows. A node that
        // cannot be pinned is observed and runs stock: for a store without
        // a layout the bridge must not refuse stock.
        let generic = StoreKind::Generic {
            store: store.addr().wrapping_sub(image.addr()).wrapping_sub(0x10000),
            vtable: store_vtable.wrapping_sub(image.addr()).wrapping_sub(0x10000),
        };
        let key = store.addr().wrapping_sub(image.addr()) as u64;
        return match unsafe { pin_rows(generic, data, descriptor) } {
            Ok(pins) => {
                sv_core::startup_guard_log::observe_once(GENERIC_CLASS6_STORE, key, || {
                    describe_unscoped(image.addr(), store.addr(), store_vtable, data)
                });
                Ok(Some(pins))
            }
            Err(error) => {
                sv_core::startup_guard_log::observe_once(UNSCOPED_CLASS6_STORE, key, || {
                    format!("{}: {error:#}", describe_unscoped(image.addr(), store.addr(), store_vtable, data))
                });
                Ok(None)
            }
        };
    };
    let pins = unsafe { pin_rows(kind, data, descriptor) }?;
    let PinnedDictionary { object, stream_id, order, rows, .. } = pins;
    if kind == StoreKind::Drawable {
        // The root is the drawable itself: no dictionary count to read. Its
        // shader group field is read (and bounded) by the native floor walk.
        ensure!(
            rows[..cpu_count].iter().any(|row| {
                object.get().checked_sub(row.base).is_some_and(|offset| offset.saturating_add(8) <= row.bytes)
            }),
            "Drawable root is outside CPU spans"
        );
        return Ok(Some(PinnedDictionary { kind, object, stream_id, order, rows, cpu_count, expected: 1 }));
    }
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
    fn only_the_txd_dwd_and_drawable_stores_are_admitted() {
        let image = 0x7ff6_0000_0000;
        let rvas = [(0x0e7a_23b0, 0x0a2c_9a08), (0x0e7a_24d0, 0x0a2c_8c78), (0x0e7a_2598, 0x0a2c_8b48)];
        assert_eq!(classify_store(image, image + 0x0e7a_23b0, image + 0x0a2c_9a08, rvas), Some(StoreKind::Txd));
        assert_eq!(classify_store(image, image + 0x0e7a_24d0, image + 0x0a2c_8c78, rvas), Some(StoreKind::Dwd));
        assert_eq!(classify_store(image, image + 0x0e7a_2598, image + 0x0a2c_8b48, rvas), Some(StoreKind::Drawable));
        // a store with another store's vtable, or an unrelated store
        assert_eq!(classify_store(image, image + 0x0e7a_24d0, image + 0x0a2c_9a08, rvas), None);
        assert_eq!(classify_store(image, image + 0x0e7a_2598, image + 0x0a2c_8c78, rvas), None);
        assert_eq!(classify_store(image, image + 0x0e7a_2000, image + 0x0a2c_8c78, rvas), None);
        assert_eq!(classify_store(image, 0, 0, rvas), None);
    }

    #[test]
    fn symbol_table_names_the_three_stores() {
        assert_eq!(*DRAWABLE_STORE_RVA, 0x0e79_2598 + 0x10000);
        assert_eq!(*DRAWABLE_STORE_VTABLE_RVA, 0x0a2b_8b48 + 0x10000);
        assert_eq!(*DWD_STORE_RVA, 0x0e79_24d0 + 0x10000);
        assert_eq!(*STORE_RVA, 0x0e79_23b0 + 0x10000);
    }

    /// A worker node with rows `(region, bytes)` over freshly allocated
    /// spans, root at `bases[0] + root_offset`.
    struct Generation {
        storage: Vec<Vec<u8>>,
        bases: Vec<usize>,
        node: [u8; SLOT_BYTES],
        relocation: Vec<u8>,
    }

    impl Generation {
        fn new(stream_id: u32, order: u64, shape: &[(u64, usize)], cpu: u8, root_offset: usize, init: impl FnOnce(&mut [Vec<u8>])) -> Self {
            let mut storage: Vec<Vec<u8>> = shape.iter().map(|&(_, bytes)| vec![0u8; bytes]).collect();
            init(&mut storage);
            let bases: Vec<usize> = storage.iter().map(|span| span.as_ptr().addr()).collect();
            let mut node = [0u8; SLOT_BYTES];
            for (index, &(region, bytes)) in shape.iter().enumerate() {
                let row = 0x18 + index * 0x18;
                node[row..row + 8].copy_from_slice(&region.to_le_bytes());
                node[row + 8..row + 16].copy_from_slice(&bases[index].to_le_bytes());
                node[row + 16..row + 24].copy_from_slice(&bytes.to_le_bytes());
            }
            let root = bases[0] + root_offset;
            node[0..4].copy_from_slice(&stream_id.to_le_bytes());
            node[8] = cpu;
            node[9] = shape.len() as u8 - cpu;
            node[0x10..0x18].copy_from_slice(&root.to_le_bytes());
            node[0x98..0xa0].copy_from_slice(&order.to_le_bytes());
            let relocation = node[8..8 + 0x10 + shape.len() * 0x18].to_vec();
            Generation { storage, bases, node, relocation }
        }
    }

    /// An image window holding the three store objects, each with `vtable(rva)`.
    struct Stores {
        window: Vec<u8>,
        lowest: usize,
    }

    impl Stores {
        fn new(vtable: impl Fn(usize) -> usize) -> Self {
            let objects = [*STORE_RVA, *DWD_STORE_RVA, *DRAWABLE_STORE_RVA];
            let lowest = *objects.iter().min().unwrap();
            let highest = *objects.iter().max().unwrap();
            let mut window = vec![0u8; highest - lowest + 0x10];
            let image = window.as_ptr().wrapping_sub(lowest).addr();
            for object in objects {
                let table = image.wrapping_add(vtable(object));
                window[object - lowest..object - lowest + 8].copy_from_slice(&table.to_le_bytes());
            }
            Stores { window, lowest }
        }
        fn image(&self) -> *const u8 {
            self.window.as_ptr().wrapping_sub(self.lowest)
        }
        fn store(&self, rva: usize) -> *const u8 {
            self.image().wrapping_add(rva)
        }
    }

    fn own_vtable(object: usize) -> usize {
        if object == *STORE_RVA {
            *STORE_VTABLE_RVA
        } else if object == *DWD_STORE_RVA {
            *DWD_STORE_VTABLE_RVA
        } else {
            *DRAWABLE_STORE_VTABLE_RVA
        }
    }

    /// Boot r77t's stream ID 0x36e7 shape (order 2851): one class-5 row and
    /// two class-6 rows, at plain title addresses (no native owner).
    #[test]
    fn dwd_generation_is_keyed_by_its_title_rows() {
        let shape = [(CPU_CLASS, 0x610usize), (RESOURCE_CLASS, 0x2000), (RESOURCE_CLASS + 0x2000, 0xaf0)];
        // Dwd root inside the class-5 span with one drawable (+0x38).
        let generation = Generation::new(0x36e7, 2851, &shape, 1, 0x100, |storage| storage[0][0x138] = 1);
        let (bases, node) = (&generation.bases, &generation.node);
        let descriptor = [generation.relocation.as_ptr()];
        let descriptor = descriptor.as_ptr().cast::<u8>();
        let stores = Stores::new(own_vtable);

        let pins = unsafe { pin_node(stores.image(), stores.store(*DWD_STORE_RVA), node, descriptor) }.unwrap().unwrap();
        assert_eq!(pins.kind, StoreKind::Dwd);
        assert_eq!((pins.object.get(), pins.stream_id, pins.order, pins.expected), (bases[0] + 0x100, 0x36e7, 2851, 1));
        assert_eq!(pins.relocate(0x5000_0200), Some(bases[0] + 0x200));
        assert_eq!(pins.relocate(0x6000_2010), Some(bases[2] + 0x10));
        assert!(pins.touches_class6(bases[1] + 0x1ff0, 0x20));
        assert!(pins.span(bases[1] + 0x1ff0, 0x20, false).is_err());
        assert_eq!(pins.span(bases[2], 0xaf0, false).unwrap().addr(), bases[2]);
        assert!(!pins.touches_class6(bases[0], 0x610));
        // The same generation can be read again: nothing is pinned.
        assert!(unsafe { pin_node(stores.image(), stores.store(*DWD_STORE_RVA), node, descriptor) }.is_ok());

        // A zero row is not a title span.
        let mut zero = *node;
        zero[0x18 + 0x18 + 8..0x18 + 0x18 + 16].fill(0);
        assert!(node_rows(&zero, 1, 2).is_err());
        drop(generation.storage);
    }

    /// Boot r163a's stream ID 0x2b86a shape (order 6518): one class-5 row
    /// and one 0xd700-byte class-6 row; the root is one drawable.
    #[test]
    fn drawable_generation_has_one_drawable_root() {
        let shape = [(CPU_CLASS, 0x400usize), (RESOURCE_CLASS, 0xd700)];
        let generation = Generation::new(0x2b86a, 6518, &shape, 1, 0x40, |_| {});
        let (bases, node) = (&generation.bases, &generation.node);
        let descriptor = [generation.relocation.as_ptr()];
        let descriptor = descriptor.as_ptr().cast::<u8>();
        let stores = Stores::new(own_vtable);

        let pins = unsafe { pin_node(stores.image(), stores.store(*DRAWABLE_STORE_RVA), node, descriptor) }
            .unwrap()
            .unwrap();
        assert_eq!(pins.kind, StoreKind::Drawable);
        // No dictionary count is read from the drawable (+0x38 is zero here).
        assert_eq!((pins.object.get(), pins.stream_id, pins.order, pins.expected), (bases[0] + 0x40, 0x2b86a, 6518, 1));
        assert_eq!(pins.relocate(0x6000_0010), Some(bases[1] + 0x10));
        assert!(pins.touches_class6(bases[1], 0xd700));
        assert_eq!(pins.span(bases[1], 0xd700, false).unwrap().addr(), bases[1]);

        // A drawable root outside the CPU spans is a malformed owned scope.
        let mut outside = *node;
        outside[0x10..0x18].copy_from_slice(&(bases[1] + 0x10).to_le_bytes());
        let relocation = outside[8..8 + 0x10 + 2 * 0x18].to_vec();
        let moved = [relocation.as_ptr()];
        let error = unsafe { pin_node(stores.image(), stores.store(*DRAWABLE_STORE_RVA), &outside, moved.as_ptr().cast()) }
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("Drawable root is outside CPU spans"), "{error}");
        drop(generation.storage);
    }

    /// r163a's stop, then r184a: a class-6 store without a store layout
    /// opens a Generic scope over its node's rows (begin returns 1).
    #[test]
    fn untranslated_class6_store_opens_a_generic_scope() {
        let shape = [(CPU_CLASS, 0x400usize), (RESOURCE_CLASS, 0xd700)];
        let generation = Generation::new(0x2b86a, 6518, &shape, 1, 0x40, |_| {});
        let (bases, node) = (&generation.bases, &generation.node);
        let descriptor = [generation.relocation.as_ptr()];
        let descriptor = descriptor.as_ptr().cast::<u8>();
        // Every store object carries the DWD vtable: TXD and Drawable objects
        // with a foreign vtable are not admitted as owned stores.
        let stores = Stores::new(|_| *DWD_STORE_VTABLE_RVA);
        for rva in [*STORE_RVA, *DRAWABLE_STORE_RVA] {
            let pins = unsafe { pin_node(stores.image(), stores.store(rva), node, descriptor) }.unwrap().unwrap();
            assert_eq!(
                pins.kind,
                StoreKind::Generic { store: rva - 0x10000, vtable: *DWD_STORE_VTABLE_RVA - 0x10000 }
            );
            assert!(!pins.kind.is_owned());
            assert_eq!((pins.object.get(), pins.stream_id, pins.order, pins.expected), (bases[0] + 0x40, 0x2b86a, 6518, 0));
            assert!(pins.span(bases[0] + 0x40, 0x60, true).is_ok());
            assert!(pins.span(bases[1], 0xd700, false).is_ok());
        }

        let image = stores.image().addr();
        let text = describe_unscoped(image, image + *DRAWABLE_STORE_RVA, image + *DWD_STORE_VTABLE_RVA, node);
        assert_eq!(
            text,
            "store ELF 0xe792598 vtable ELF 0xa2b8c78, stream ID 0x2b86a, order 6518, class5 rows 1, class6 rows 1 (first class-6 bytes 0xd700)"
        );
        drop(generation.storage);
    }

    /// A Generic node the scope cannot trust is not refused: no scope (0).
    #[test]
    fn malformed_generic_nodes_run_stock_unscoped() {
        let shape = [(CPU_CLASS, 0x400usize), (RESOURCE_CLASS, 0xd700)];
        let generation = Generation::new(0x2b86a, 6518, &shape, 1, 0x40, |_| {});
        let node = &generation.node;
        let descriptor = [generation.relocation.as_ptr()];
        let descriptor = descriptor.as_ptr().cast::<u8>();
        let stores = Stores::new(|_| *DWD_STORE_VTABLE_RVA);
        let txd = stores.store(*STORE_RVA);
        let unscoped = |node: &[u8; SLOT_BYTES], descriptor: *const u8| {
            unsafe { pin_node(stores.image(), txd, node, descriptor) }.unwrap().is_none()
        };
        // row count > 4
        let mut wide = *node;
        wide[9] = 7;
        assert!(unscoped(&wide, descriptor));
        // node+0xa != 0
        let mut flagged = *node;
        flagged[0xa] = 1;
        assert!(unscoped(&flagged, descriptor));
        // descriptor rows differ from the node
        let mut differing = generation.relocation.clone();
        differing[0x10 + 0x10] ^= 1;
        let other = [differing.as_ptr()];
        assert!(unscoped(node, other.as_ptr().cast()));
        // zero row (descriptor agrees with the node)
        let mut zero = *node;
        zero[0x18 + 0x18 + 8..0x18 + 0x18 + 16].fill(0);
        let zero_relocation = zero[8..8 + 0x10 + 2 * 0x18].to_vec();
        let zero_descriptor = [zero_relocation.as_ptr()];
        assert!(unscoped(&zero, zero_descriptor.as_ptr().cast()));
        // overflowing row
        let mut overflow = *node;
        overflow[0x18 + 0x18 + 16..0x18 + 0x18 + 24].copy_from_slice(&usize::MAX.to_le_bytes());
        let overflow_relocation = overflow[8..8 + 0x10 + 2 * 0x18].to_vec();
        let overflow_descriptor = [overflow_relocation.as_ptr()];
        assert!(unscoped(&overflow, overflow_descriptor.as_ptr().cast()));
        // missing descriptor
        assert!(unscoped(node, std::ptr::null()));
        // The same malformations stay refusals for an owned store.
        let dwd = Stores::new(own_vtable);
        assert!(unsafe { pin_node(dwd.image(), dwd.store(*DWD_STORE_RVA), &flagged, descriptor) }.is_err());
        drop(generation.storage);
    }

    /// r184a's two live shapes: RetailFragmentStore stream 0x40458 (order
    /// 8916; 2 class-5 rows, 1 class-6 row of 0x3b0) and RetailPtFxAssetStore
    /// stream 0x11c787 (order 8899; 2 class-5 rows, 2 class-6 rows, first
    /// 0x1f0000). Neither store is classified; both open a Generic scope.
    #[test]
    fn r184a_fragment_and_ptfx_nodes_open_generic_scopes() {
        let fragment = [(CPU_CLASS, 0x800usize), (CPU_CLASS + 0x800, 0x200), (RESOURCE_CLASS, 0x3b0)];
        let ptfx = [
            (CPU_CLASS, 0x1000usize),
            (CPU_CLASS + 0x1000, 0x400),
            (RESOURCE_CLASS, 0x1f_0000),
            (RESOURCE_CLASS + 0x1f_0000, 0x2000),
        ];
        // Store objects at the symbol-table RVAs, vtables at theirs.
        let stores = [
            (0x0e79_9630 + 0x10000usize, 0x0a2b_8ec8 + 0x10000usize, 0x40458u32, 8916u64, &fragment[..], 0x3b0usize),
            (0x0e79_26f0 + 0x10000, 0x0a2c_e138 + 0x10000, 0x11c787, 8899, &ptfx[..], 0x1f_0000),
        ];
        for (object, table, stream_id, order, shape, first) in stores {
            let generation = Generation::new(stream_id, order, shape, 2, 0x10, |_| {});
            let descriptor = [generation.relocation.as_ptr()];
            let mut window = vec![0u8; 0x10];
            let image = window.as_ptr().wrapping_sub(object);
            let vtable = image.addr().wrapping_add(table);
            window[..8].copy_from_slice(&vtable.to_le_bytes());
            let pins = unsafe { pin_node(image, image.wrapping_add(object), &generation.node, descriptor.as_ptr().cast()) }
                .unwrap()
                .unwrap();
            assert_eq!(pins.kind, StoreKind::Generic { store: object - 0x10000, vtable: table - 0x10000 });
            assert_eq!((pins.stream_id, pins.order, pins.expected), (stream_id, order, 0));
            let bases = &generation.bases;
            assert!(pins.span(bases[1], shape[1].1, true).is_ok());
            assert!(pins.span(bases[2], first, false).is_ok());
            assert!(pins.span(bases[2], first, true).is_err());
            assert!(pins.touches_class6(bases[shape.len() - 1], 1));
            assert!(describe_unscoped(image.addr(), image.addr() + object, vtable, &generation.node)
                .ends_with(&format!("class5 rows 2, class6 rows {} (first class-6 bytes {first:#x})", shape.len() - 2)));
            drop(window);
        }
    }
}
