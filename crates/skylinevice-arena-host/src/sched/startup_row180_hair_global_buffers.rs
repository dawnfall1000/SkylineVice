//! Row 180 hair tail B, part 1: the two global buffer/view pairs of retail
//! ELF 08B895E0 (docs/history/ps5-row180-hair-resource-tails.md §B and
//! docs/history/ps5-row180-hair-history-transfer.md).
//!
//! | index | root / alias cells | root call → store | alias call → store | stride, tag |
//! |---|---|---|---|---|
//! | 0 | 0E676640 / 0E676648 | 08B8969B → 08B896A4 | 08B896CD → 08B896D2 | 4, 0x27 |
//! | 1 | 0E676630 / 0E676638 | 08B896FE → 08B89707 | 08B89723 → 08B89728 | 0x24, 0x2D |
//!
//! Both roots are `025D58D0(count, stride, kind 1, null source, 0x88, 0,
//! stack (tag, 0, prior root))`; both aliases are the full `{0, UINT_MAX, 0}`
//! view from `0135DB40` over the returned root. Counts come from config
//! selector u32(+0xC8) read at 08B89644 (table `SELECTIONS`). The stock raw
//! views cannot be served (0135E49C / 0135E038 raw-view pool diagnostics), so
//! an admitted pair is owned here and the guest cells stay null, exactly like
//! `startup_row180_tiled_raw_buffers`: every direct stock reader is guarded by
//! ownership status and traps until lowered.
//!
//! Representation: one device-local `VkBuffer` per pair. Root and alias are
//! distinct leases over the same backing and bind as storage-buffer ranges
//! `(buffer, 0, count * stride)`. They are not `VkBufferView` texel buffers:
//! up to 0x1E00000 elements far exceeds the guaranteed `maxTexelBufferElements`
//! (65536). No CPU writer is proven and no content is defined by the producer,
//! so the storage is never mapped, cleared or marked initialized.
//!
//! The history stamps / countdown after the stores (08B89755..08B897A6) and
//! the TLS -1 skip remain stock; they are CPU invalidation, not a generation
//! or completion epoch of these buffers.

use std::sync::LazyLock;
use crate::sched::renderer_banks::with_startup_row180_hair_global_buffers;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Instance, vk};
use std::collections::BTreeMap;
use std::sync::Arc;

const ELF_TO_PE: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;
/// Native allocation failed before any publication. The thunk stores the same
/// null root the failed stock factory returns, and the alias edge then takes
/// the original null-root diagnostic (0135DB6C → 0135E038).
const FAILED: u32 = 3;

/// (first count, second count) for selector default, 1, 2, 3. ELF 08B89651–
/// 08B89670 and the dword table at 09EA63AC; byte lengths are count × stride:
/// 02D00000/005265C0, 03C00000/00895440, 05A00000/00C042C0, 07800000/011DA500.
const SELECTIONS: [(u32, u32); 4] = [
    (0x00b4_0000, 0x0002_49f0),
    (0x00f0_0000, 250_000),
    (0x0168_0000, 350_000),
    (0x01e0_0000, 520_000),
];

type Key = (usize, Kind);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Wide,
    Records,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Wide, Self::Records];

    fn parse(index: u32) -> Result<Self> {
        Self::ALL
            .get(index as usize)
            .copied()
            .context("unknown row 180 hair global buffer index")
    }

    /// ELF cells, root then alias.
    fn cells(self) -> [usize; 2] {
        match self {
            Self::Wide => [sv_core::sym!("Row180HairGlobalBuffersCell0E676640"), sv_core::sym!("Row180HairGlobalBuffersPairsGlobal21")],
            Self::Records => [sv_core::sym!("Row180HairGlobalBuffersCell0E676630"), sv_core::sym!("Row180HairGlobalBuffersPairsGlobal24")],
        }
    }

    const fn stride(self) -> u32 {
        match self {
            Self::Wide => 4,
            Self::Records => 0x24,
        }
    }

    fn range(self, count: u32) -> Result<vk::DeviceSize> {
        let range = u64::from(count) * u64::from(self.stride());
        ensure!(range != 0, "zero row 180 hair global buffer range");
        Ok(range)
    }
}

/// Map the first root's (count, companion count) to its selector slot. The
/// companion is the live RBX at 08B8969B, already loaded for the second root.
fn select(first: u32, second: u32) -> Result<usize> {
    SELECTIONS
        .iter()
        .position(|&pair| pair == (first, second))
        .with_context(|| {
            format!("hair global buffer counts {first:#x}/{second:#x} match no retail selector")
        })
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

fn read_guest(address: usize, output: &mut [u8]) -> Result<()> {
    let mut read = 0;
    // ReadProcessMemory checks readability; `output` is writable for its length.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            output.as_mut_ptr(),
            output.len(),
            &mut read,
        )
    };
    ensure!(
        ok != 0 && read == output.len(),
        "unreadable hair global buffer cell at {address:#x}"
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum Part {
    Alias,
    Root,
}

impl Part {
    fn parse(part: u32) -> Result<Self> {
        match part {
            0 => Ok(Self::Alias),
            1 => Ok(Self::Root),
            _ => bail!("unknown row 180 hair global buffer part {part}"),
        }
    }
}

struct Backing {
    buffer: OwnedBuffer,
    count: u32,
    stride: u32,
    range: vk::DeviceSize,
}

/// A full-range storage view over one pair's backing. Root and alias are
/// separate leases of the same backing; a lease is not a GPU visibility or
/// completion check. Native submitters retain the `Arc` through GPU
/// completion (e.g. `FrameCommands::retain`).
pub(crate) struct HairGlobalBuffer {
    backing: Arc<Backing>,
}

impl HairGlobalBuffer {
    fn full_view(backing: Arc<Backing>) -> Self {
        Self { backing }
    }

    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.backing.buffer.handle()
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.backing.count, self.backing.stride)
    }

    /// The stock `{0, UINT_MAX, 0}` full view as a storage-buffer range.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.buffer.handle())
            .offset(0)
            .range(self.backing.range)
    }
}

enum Alias<T> {
    Pending,
    Published(Arc<T>),
    Retired,
}

struct Pair<T> {
    alias: Alias<T>,
    root: Option<Arc<T>>,
}

impl<T> Pair<T> {
    fn new(root: Arc<T>) -> Self {
        Self {
            alias: Alias::Pending,
            root: Some(root),
        }
    }

    fn publish_alias(&mut self, create: impl FnOnce(&T) -> Result<Arc<T>>) -> Result<()> {
        ensure!(
            matches!(self.alias, Alias::Pending),
            "hair global alias already published or retired"
        );
        let root = self
            .root
            .as_deref()
            .context("hair global root already retired")?;
        self.alias = Alias::Published(create(root)?);
        Ok(())
    }

    fn retire(&mut self, part: Part) -> Result<u32> {
        match part {
            Part::Alias => self.alias = Alias::Retired,
            Part::Root => {
                ensure!(
                    !matches!(self.alias, Alias::Published(_)),
                    "retire the hair global alias before its root"
                );
                self.root.take();
            }
        }
        Ok(NATIVE)
    }

    fn acquire(&self, part: Part) -> Option<Arc<T>> {
        match part {
            Part::Root => self.root.clone(),
            Part::Alias => match &self.alias {
                Alias::Published(alias) => Some(alias.clone()),
                Alias::Pending | Alias::Retired => None,
            },
        }
    }
}

/// CPU shadow of the console root's two scalar fields. The stock CPU readers
/// in the close callback 06288250 only read `root+8` (u32 count) and `root+0xC`
/// (u16, low 12 bits = stride; 025D5A11/025D5A23 store them). Static register
/// tracking over every def-use path from the five loads found no other field
/// access. The record is leaked and immutable, so a pointer a reader holds in a
/// callee-saved register stays valid across a generation swap; it is only ever
/// handed to those loads, never published to a guest cell.
#[repr(C)]
#[derive(Debug)]
struct Shadow {
    reserved: u64,
    count: u32,
    stride: u16,
    flags: u16,
}

impl Shadow {
    const COUNT_OFFSET: usize = 8;
    const STRIDE_OFFSET: usize = 0xC;

    fn leak(count: u32, stride: u32) -> &'static Self {
        Box::leak(Box::new(Self {
            reserved: 0,
            count,
            stride: stride as u16,
            flags: 0,
        }))
    }
}

/// One enumeration-callback state request that stock would have delivered to
/// the console resource tracker with the root cell's value. Native roots have
/// no registry id (`[root+0x12]`), so the request is recorded here for the
/// native recorder instead of being delivered.
#[allow(dead_code)] // Awaiting the first native barrier consumer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StateRequest {
    /// ELF address of the reader that produced the request.
    pub(crate) site: u32,
    /// Access mode passed to the callback (low 5 bits: 1 or 5).
    pub(crate) mode: u8,
    /// Callback flag argument (R8 bit 0; 1 at the inline view).
    pub(crate) flag: u8,
    /// ELF address of the stock callback, 0 when the site has none.
    pub(crate) callback: u32,
    /// Recorder context word `[descriptor]`, 0 when the site has none.
    pub(crate) context: u64,
    /// Generation of the root that the request names.
    pub(crate) generation: u32,
}

/// (reader ELF address, buffer index, mode, flag, has callback descriptor).
/// Ranges are always the stock full range 0xFFFFFFFFFFFF; at 06405A0D it is the
/// inline view's `{0, UINT_MAX, 0}` recipe over the whole root.
static STATE_SITES: LazyLock<[(u32, u32, u8, u8, bool); 6]> = LazyLock::new(|| [
    (sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 0, 1, 0, true),
    (sv_core::sym!("Row180HairGlobalBuffersReadsAnchor64") as u32, 1, 1, 0, true),
    (sv_core::sym!("Row180HairGlobalBuffersReadsAnchor35") as u32, 0, 5, 0, true),
    (sv_core::sym!("Row180HairGlobalBuffersReadsAnchor36") as u32, 1, 5, 0, true),
    (sv_core::sym!("Row180HairGlobalBuffersReadsAnchor61") as u32, 0, 1, 1, true),
    (sv_core::sym!("Row180HairGlobalBuffersReadsAnchor37") as u32, 0, 1, 0, false),
]);
/// Callbacks at `[descriptor+8]` that are state recorders with the
/// `(context, root, range, mode, flag)` shape and no other effect on the
/// root: 00123540 (0x81/0x85 bookkeeping), 00220730, 00208620, 00220E40.
/// 00836050 is the descriptor's copy helper (`[+0x10]`), not a callback.
static STATE_CALLBACKS: LazyLock<[u32; 4]> = LazyLock::new(|| [sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00220730") as u32, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00208620") as u32, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00220E40") as u32]);
const MAX_REQUESTS: usize = 256;

/// Tombstones keep unlowered readers and repeated destructors on the native
/// path after retirement. Store in RendererPool; clear after device idle and
/// before device destruction, with frame leases already drained.
#[derive(Default)]
pub(crate) struct HairGlobalBuffers {
    pairs: BTreeMap<Key, Pair<HairGlobalBuffer>>,
    /// Selector slot chosen by the current generation's first root.
    selections: BTreeMap<usize, usize>,
    /// Scalar shadow of each live generation's root (see `Shadow`).
    shadows: BTreeMap<Key, &'static Shadow>,
    /// Generation counter per key; bumped by every native root.
    generations: BTreeMap<Key, u32>,
    /// Pending state requests per key, oldest first, bounded.
    requests: BTreeMap<Key, Vec<StateRequest>>,
}

impl HairGlobalBuffers {
    pub(crate) fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.pairs.clear();
        self.selections.clear();
        self.shadows.clear();
        self.generations.clear();
        self.requests.clear();
    }

    fn begin_generation(&mut self, key: Key, count: u32) {
        let generation = self.generations.entry(key).or_insert(0);
        *generation = generation.wrapping_add(1);
        self.shadows
            .insert(key, Shadow::leak(count, key.1.stride()));
        self.requests.remove(&key);
    }

    fn drop_generation(&mut self, key: Key) {
        self.shadows.remove(&key);
        self.requests.remove(&key);
    }
}

/// Drain the pending state requests of one buffer for the native recorder.
#[allow(dead_code)] // Awaiting the first native barrier consumer.
pub(crate) fn take_state_requests(image: usize, slot_elf: usize) -> Result<Vec<StateRequest>> {
    let kind = Kind::ALL
        .into_iter()
        .find(|kind| kind.cells().contains(&slot_elf))
        .context("unknown row 180 hair global buffer cell")?;
    Ok(with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
        Ok(buffers.requests.remove(&(image, kind)).unwrap_or_default())
    })?
    .unwrap_or_default())
}

/// Look up a lease by original ELF cell. Never returns a guest object.
#[allow(dead_code)] // Awaiting the first lowered consumer.
pub(crate) fn acquire(image: usize, slot_elf: usize) -> Result<Option<Arc<HairGlobalBuffer>>> {
    let (kind, part) = Kind::ALL
        .into_iter()
        .find_map(|kind| {
            let [root, alias] = kind.cells();
            if root == slot_elf {
                Some((kind, Part::Root))
            } else if alias == slot_elf {
                Some((kind, Part::Alias))
            } else {
                None
            }
        })
        .context("unknown row 180 hair global buffer cell")?;
    Ok(with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
        let key = (image, kind);
        let Some(pair) = buffers.pairs.get(&key) else {
            return Ok(None);
        };
        ensure!(!stock_occupied(key)?, "mixed hair global buffer ownership");
        Ok(pair.acquire(part))
    })?
    .flatten())
}

/// Device limits that bound one full-range storage view. Each must hold or
/// the native path fails without truncating the stock byte length.
#[derive(Clone, Copy, Debug)]
struct Limits {
    max_storage_buffer_range: u64,
    max_memory_allocation_size: u64,
    max_buffer_size: Option<u64>,
}

impl Limits {
    fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        let mut maintenance3 = vk::PhysicalDeviceMaintenance3Properties::default();
        let mut maintenance4 = vk::PhysicalDeviceMaintenance4Properties::default();
        // SAFETY: physical belongs to instance (pool lock held by the caller).
        let api = unsafe { instance.get_physical_device_properties(physical) }.api_version;
        let has4 = vk::api_version_major(api) > 1 || vk::api_version_minor(api) >= 3;
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance3);
        if has4 {
            properties = properties.push_next(&mut maintenance4);
        }
        // SAFETY: Vulkan 1.1 core query with valid chained output structs.
        unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
        let max_storage_buffer_range =
            u64::from(properties.properties.limits.max_storage_buffer_range);
        Self {
            max_storage_buffer_range,
            max_memory_allocation_size: maintenance3.max_memory_allocation_size,
            max_buffer_size: has4.then_some(maintenance4.max_buffer_size),
        }
    }

    fn check(self, range: vk::DeviceSize) -> Result<()> {
        ensure!(
            range <= self.max_storage_buffer_range,
            "hair global buffer {range:#x} bytes exceeds maxStorageBufferRange {:#x}",
            self.max_storage_buffer_range
        );
        ensure!(
            range <= self.max_memory_allocation_size,
            "hair global buffer {range:#x} bytes exceeds maxMemoryAllocationSize {:#x}",
            self.max_memory_allocation_size
        );
        if let Some(max) = self.max_buffer_size {
            ensure!(
                range <= max,
                "hair global buffer {range:#x} bytes exceeds maxBufferSize {max:#x}"
            );
        }
        Ok(())
    }
}

fn allocate(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    kind: Kind,
    count: u32,
) -> Result<Arc<Backing>> {
    let range = kind.range(count)?;
    Limits::query(instance, physical).check(range)?;
    // SAFETY: same pool ownership; nothing else can reference the new buffer.
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            range,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )
    }
    .context("hair global buffer device-local allocation failed")?;
    Ok(Arc::new(Backing {
        buffer,
        count,
        stride: kind.stride(),
        range,
    }))
}

fn key(image: usize, index: u32) -> Result<Key> {
    ensure!(image != 0, "missing title image for hair global buffer");
    Ok((image, Kind::parse(index)?))
}

fn stock_occupied((image, kind): Key) -> Result<bool> {
    for cell in kind.cells() {
        let address = image
            .checked_add(ELF_TO_PE + cell)
            .context("hair global cell address overflow")?;
        let mut bytes = [0; 8];
        read_guest(address, &mut bytes)?;
        if bytes != [0; 8] {
            return Ok(true);
        }
    }
    Ok(false)
}

fn tri_state(op: &str, index: u32, work: impl FnOnce() -> Result<Option<u32>>) -> u32 {
    match work() {
        Ok(result) => result.unwrap_or(STOCK),
        Err(error) => {
            eprintln!("SkylineVice row 180 hair global buffer {index} {op}: {error:#}");
            REFUSE
        }
    }
}

/// Registry decision for one admitted root constructor. `allocate` is
/// separated so the state rules are testable without a device.
fn prepare_in(
    buffers: &mut HairGlobalBuffers,
    key: Key,
    occupied: bool,
    count: u32,
    companion: u32,
    allocate: impl FnOnce(Kind, u32) -> Result<Arc<Backing>>,
) -> Result<u32> {
    let (image, kind) = key;
    let prior = buffers.pairs.get(&key);
    if occupied {
        ensure!(prior.is_none(), "mixed hair global buffer ownership");
        return Ok(STOCK);
    }
    ensure!(
        prior.is_none_or(|pair| pair.root.is_none()),
        "duplicate hair global root"
    );
    match kind {
        Kind::Wide => {
            let selection = select(count, companion)?;
            buffers.selections.insert(image, selection);
        }
        Kind::Records => {
            // Only follow a native first root of the same generation; a stock
            // first pair keeps the second pair stock as well.
            let current = buffers
                .pairs
                .get(&(image, Kind::Wide))
                .is_some_and(|pair| pair.root.is_some());
            let Some(&selection) = buffers.selections.get(&image).filter(|_| current) else {
                return Ok(STOCK);
            };
            let expected = SELECTIONS[selection].1;
            ensure!(
                count == expected,
                "hair global record count {count:#x} differs from selector {expected:#x}"
            );
        }
    }
    match allocate(kind, count) {
        Ok(backing) => {
            let range = backing.range;
            buffers.pairs.insert(
                key,
                Pair::new(Arc::new(HairGlobalBuffer::full_view(backing))),
            );
            buffers.begin_generation(key, count);
            eprintln!(
                "SkylineVice row 180 hair global buffer {kind:?} root count={count:#x} bytes={range:#x}"
            );
            Ok(NATIVE)
        }
        Err(error) => {
            // No mixed state: a failed generation leaves neither a pending
            // root nor a selection the second constructor could follow.
            buffers.pairs.remove(&key);
            buffers.drop_generation(key);
            if kind == Kind::Wide {
                buffers.selections.remove(&image);
            }
            eprintln!(
                "SkylineVice row 180 hair global buffer {kind:?} native allocation failed: {error:#}"
            );
            Ok(FAILED)
        }
    }
}

/// Root constructor at ELF 08B8969B (index 0) or 08B896FE (index 1).
/// STOCK replays the original call, NATIVE/FAILED publish the null root the
/// stock store expects, REFUSE traps.
///
/// # Safety
/// The shim passes the live retail PE base after checking the exact
/// 08B895E0 return word, cold/null cells, and the pinned stride, kind,
/// options and stack recipe. `companion` is the live RBX (second count) at
/// index 0 and zero at index 1. Calls are serialized by the title producer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_hair_global_buffer(
    image: usize,
    index: u32,
    count: u32,
    companion: u32,
) -> u32 {
    tri_state("prepare", index, || {
        let key = key(image, index)?;
        with_startup_row180_hair_global_buffers(|instance, physical, device, buffers| {
            let occupied = stock_occupied(key)?;
            prepare_in(buffers, key, occupied, count, companion, |kind, count| {
                allocate(instance, physical, device, kind, count)
            })
        })
    })
}

/// Full-range alias at ELF 08B896CD (index 0) or 08B89723 (index 1).
///
/// # Safety
/// Pass the live retail PE base from the checked full-view producer cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_row180_hair_global_buffer_alias(
    image: usize,
    index: u32,
) -> u32 {
    tri_state("publish alias", index, || {
        let key = key(image, index)?;
        with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
            let Some(pair) = buffers.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(!stock_occupied(key)?, "mixed hair global buffer ownership");
            pair.publish_alias(|root| {
                Ok(Arc::new(HairGlobalBuffer::full_view(root.backing.clone())))
            })?;
            eprintln!("SkylineVice row 180 hair global buffer {index} alias published");
            Ok(NATIVE)
        })
    })
}

/// Retire one part (0 alias, 1 root) at the stock release loads in
/// 064DECB9–064DED82, or before a native recreation. Only the registry lease
/// is dropped; in-flight GPU users hold their own.
///
/// # Safety
/// Pass the live retail PE base; calls must be serialized against stock writes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_hair_global_buffer(
    image: usize,
    index: u32,
    part: u32,
) -> u32 {
    tri_state("retire", index, || {
        let key = key(image, index)?;
        let part = Part::parse(part)?;
        with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
            let Some(pair) = buffers.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(!stock_occupied(key)?, "mixed hair global buffer ownership");
            pair.retire(part)
        })
    })
}

/// Ownership guard, not a content-readiness test. Pending or retired native
/// pairs still return native so unported readers cannot enter the stock path.
///
/// # Safety
/// Pass the live retail PE base; calls must be serialized against stock writes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_hair_global_buffer_status(
    image: usize,
    index: u32,
) -> u32 {
    tri_state("status", index, || {
        let key = key(image, index)?;
        with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
            if !buffers.pairs.contains_key(&key) {
                return Ok(STOCK);
            }
            ensure!(!stock_occupied(key)?, "mixed hair global buffer ownership");
            Ok(NATIVE)
        })
    })
}

/// Pure decision for the CPU geometry readers: `Ok(None)` stock, `Ok(Some)`
/// the shadow record of the live native root, `Err` a retired root (the stock
/// cell is null after teardown, so the read would fault there too).
fn geometry_record_in(
    buffers: &HairGlobalBuffers,
    key: Key,
    occupied: bool,
) -> Result<Option<&'static Shadow>> {
    let Some(pair) = buffers.pairs.get(&key) else {
        return Ok(None);
    };
    ensure!(!occupied, "mixed hair global buffer ownership");
    ensure!(
        pair.root.is_some(),
        "hair global buffer geometry read after root retirement"
    );
    buffers
        .shadows
        .get(&key)
        .copied()
        .context("native hair global root has no geometry shadow")
        .map(Some)
}

/// Geometry record for the CPU count/stride readers of 06288250
/// (0628834A/062883DD/06288BED/06288FA9/06289654).
///
/// Returns 0 STOCK (reader replays its original load), 1 REFUSE (reader
/// traps), or the address of an immutable 16-byte record with the root's
/// `+8` count and `+0xC` stride word. The record is not a guest object and is
/// never stored to a cell.
///
/// # Safety
/// Pass the live retail PE base. Calls are serialized against stock writes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_hair_global_buffer_geometry_record(
    image: usize,
    index: u32,
) -> usize {
    let result = (|| -> Result<Option<usize>> {
        let key = key(image, index)?;
        with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
            let occupied = if buffers.pairs.contains_key(&key) {
                stock_occupied(key)?
            } else {
                false
            };
            Ok(geometry_record_in(buffers, key, occupied)?
                .map(|shadow| std::ptr::from_ref(shadow) as usize))
        })
        .map(Option::flatten)
    })();
    match result {
        Ok(None) => STOCK as usize,
        Ok(Some(record)) => record,
        Err(error) => {
            eprintln!("SkylineVice row 180 hair global buffer {index} geometry: {error:#}");
            REFUSE as usize
        }
    }
}

/// Pure state-request log step. `live` is `Some(root present)` for a
/// registered pair and `None` for stock. Returns STOCK, NATIVE or an error.
#[allow(clippy::too_many_arguments)]
fn log_state(
    requests: &mut BTreeMap<Key, Vec<StateRequest>>,
    generation: u32,
    key: Key,
    live: Option<bool>,
    occupied: bool,
    site: u32,
    context: u64,
    callback: u32,
) -> Result<u32> {
    let Some(live) = live else {
        return Ok(STOCK);
    };
    ensure!(!occupied, "mixed hair global buffer ownership");
    ensure!(live, "hair global buffer state request after root retirement");
    let &(_, index, mode, flag, has_callback) = STATE_SITES
        .iter()
        .find(|entry| entry.0 == site)
        .with_context(|| format!("unknown hair global state site {site:#x}"))?;
    ensure!(
        Kind::parse(index)? == key.1,
        "hair global state site {site:#x} belongs to another buffer"
    );
    if has_callback {
        ensure!(context != 0, "hair global state site {site:#x} has no context");
        ensure!(
            STATE_CALLBACKS.contains(&callback),
            "hair global state site {site:#x} callback {callback:#x} is not a known state recorder"
        );
    }
    let log = requests.entry(key).or_default();
    if log.len() == MAX_REQUESTS {
        log.remove(0);
    }
    log.push(StateRequest {
        site,
        mode,
        flag,
        callback: if has_callback { callback } else { 0 },
        context: if has_callback { context } else { 0 },
        generation,
    });
    Ok(NATIVE)
}

/// Native-aware enumeration/state edge. `descriptor` is the live RBX (the
/// enumeration descriptor: `[+0]` recorder context, `[+8]` callback) at the
/// five callback sites and 0 at 02AB54A3, which has none.
///
/// Returns STOCK (replay the original load and call), NATIVE (the state
/// request was recorded; the thunk skips the stock callback, or at 02AB54A3
/// replays the load, which reads the null cell and takes the stock null path)
/// or REFUSE (unknown site or callback, or a retired root: trap).
///
/// # Safety
/// Pass the live retail PE base and the descriptor RBX of a site in
/// `STATE_SITES`; the descriptor must be readable for 16 bytes when the
/// site has a callback.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_record_row180_hair_global_buffer_state(
    image: usize,
    index: u32,
    site: u32,
    descriptor: usize,
) -> u32 {
    tri_state("state request", index, || {
        let key = key(image, index)?;
        with_startup_row180_hair_global_buffers(|_, _, _, buffers| {
            let live = buffers.pairs.get(&key).map(|pair| pair.root.is_some());
            let occupied = live.is_some() && stock_occupied(key)?;
            let (mut context, mut callback) = (0, 0);
            let has_callback = STATE_SITES
                .iter()
                .any(|entry| entry.0 == site && entry.4);
            if live.is_some() && has_callback {
                ensure!(descriptor != 0, "hair global state site {site:#x} has no descriptor");
                let mut words = [0u8; 16];
                read_guest(descriptor, &mut words)?;
                context = u64::from_le_bytes(words[..8].try_into()?);
                let target = u64::from_le_bytes(words[8..].try_into()?);
                // A callback outside the image is never in the table.
                callback = target
                    .checked_sub((image + ELF_TO_PE) as u64)
                    .and_then(|elf| u32::try_from(elf).ok())
                    .unwrap_or(0);
            }
            let generation = buffers.generations.get(&key).copied().unwrap_or(0);
            log_state(
                &mut buffers.requests,
                generation,
                key,
                live,
                occupied,
                site,
                context,
                callback,
            )
            .map(Some)
        })
        .map(Option::flatten)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_layout_matches_the_root_scalar_fields() {
        let shadow = Shadow::leak(0x00b4_0000, 4);
        let base = std::ptr::from_ref(shadow) as *const u8;
        // SAFETY: `shadow` is a live 16-byte repr(C) record.
        unsafe {
            assert_eq!(std::mem::size_of::<Shadow>(), 16);
            assert_eq!(
                base.add(Shadow::COUNT_OFFSET).cast::<u32>().read_unaligned(),
                0x00b4_0000
            );
            // `movzx eax, word [root+0xC]; and eax, 0xFFF` yields the stride.
            assert_eq!(
                u32::from(base.add(Shadow::STRIDE_OFFSET).cast::<u16>().read_unaligned()) & 0xfff,
                4
            );
        }
        let records = Shadow::leak(0x249f0, 0x24);
        let base = std::ptr::from_ref(records) as *const u8;
        // SAFETY: as above.
        assert_eq!(unsafe { base.add(0xC).cast::<u16>().read_unaligned() }, 0x24);
        assert_eq!(Kind::Wide.stride(), 4);
        assert_eq!(Kind::Records.stride(), 0x24);
    }

    #[test]
    fn geometry_record_rules() {
        let image = 0x1000;
        let wide = (image, Kind::Wide);
        let mut buffers = HairGlobalBuffers::default();
        // Stock: no pair, no record.
        assert!(geometry_record_in(&buffers, wide, false).unwrap().is_none());
        // A tombstone (root retired) refuses.
        buffers.pairs.insert(
            wide,
            Pair {
                alias: Alias::Retired,
                root: None,
            },
        );
        assert!(geometry_record_in(&buffers, wide, false).is_err());
        assert!(geometry_record_in(&buffers, wide, true).is_err());
        // Generations bump and replace the shadow without freeing the old one.
        buffers.begin_generation(wide, 0xb4_0000);
        let first = buffers.shadows[&wide];
        buffers.begin_generation(wide, 0xf0_0000);
        let second = buffers.shadows[&wide];
        assert_eq!((first.count, second.count), (0xb4_0000, 0xf0_0000));
        assert_eq!(buffers.generations[&wide], 2);
        buffers.drop_generation(wide);
        assert!(buffers.shadows.is_empty());
        assert_eq!(first.stride, 4); // still valid after the drop
    }

    #[test]
    fn state_requests_are_recorded_only_for_known_sites_and_callbacks() {
        let image = 0x1000;
        let wide = (image, Kind::Wide);
        let records = (image, Kind::Records);
        let mut log = BTreeMap::new();
        let step = |log: &mut _, key, live, site, context, callback| {
            log_state(log, 3, key, live, false, site, context, callback)
        };
        // Stock pair: nothing recorded.
        assert_eq!(step(&mut log, wide, None, sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 1, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).unwrap(), STOCK);
        assert!(log.is_empty());
        // Every callback site records its mode and the stock callback.
        for &(site, index, mode, flag, has_callback) in STATE_SITES.iter() {
            let key = (image, Kind::parse(index).unwrap());
            let callback = if has_callback { STATE_CALLBACKS[site as usize % 4] } else { 0 };
            assert_eq!(step(&mut log, key, Some(true), site, 0x77, callback).unwrap(), NATIVE);
            let last = *log[&key].last().unwrap();
            assert_eq!(
                (last.site, last.mode, last.flag, last.callback, last.generation),
                (site, mode, flag, callback, 3)
            );
            assert_eq!(last.context, if has_callback { 0x77 } else { 0 });
        }
        // Unknown callback, missing context, wrong buffer, unknown site and a
        // retired root are refused rather than skipped.
        assert!(step(&mut log, wide, Some(true), sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 1, sv_core::sym!("Row180HairGlobalBuffersSite00836050") as u32).is_err());
        assert!(step(&mut log, wide, Some(true), sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 0, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).is_err());
        assert!(step(&mut log, records, Some(true), sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 1, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).is_err());
        assert!(step(&mut log, wide, Some(true), 0x0645_3D33, 1, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).is_err());
        assert!(step(&mut log, wide, Some(false), sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 1, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).is_err());
        assert!(log_state(&mut log, 3, wide, Some(true), true, sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, 1, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).is_err());
        // The log is bounded, oldest first.
        for n in 0..(MAX_REQUESTS as u64 + 10) {
            step(&mut log, wide, Some(true), sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32, n + 1, sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00123540") as u32).unwrap();
        }
        assert_eq!(log[&wide].len(), MAX_REQUESTS);
        assert_eq!(log[&wide].last().unwrap().context, MAX_REQUESTS as u64 + 10);
        // Sites partition the readers: indices and the five-callback shape.
        assert_eq!(STATE_SITES.iter().filter(|s| s.4).count(), 5);
        assert!(STATE_CALLBACKS.iter().all(|&cb| cb != sv_core::sym!("Row180HairGlobalBuffersSite00836050") as u32));
    }

    #[test]
    fn selector_table_matches_retail_byte_lengths() {
        let expected = [
            (0x02d0_0000u64, 0x0052_65c0u64),
            (0x03c0_0000, 0x0089_5440),
            (0x05a0_0000, 0x00c0_42c0),
            (0x0780_0000, 0x011d_a500),
        ];
        for (index, &(first, second)) in SELECTIONS.iter().enumerate() {
            assert_eq!(select(first, second).unwrap(), index);
            assert_eq!(Kind::Wide.range(first).unwrap(), expected[index].0);
            assert_eq!(Kind::Records.range(second).unwrap(), expected[index].1);
            if index > 0 {
                let selector = index as u32;
                assert_eq!(first, 0xf0_0000 + (selector - 1) * 0x78_0000);
            }
        }
        // Mixed selector pairs and bare byte lengths are refused.
        assert!(select(0xb4_0000, 250_000).is_err());
        assert!(select(0x02d0_0000, 0x0052_65c0).is_err());
        assert!(Kind::Wide.range(0).is_err());
        // Everything fits the guaranteed 2^27 maxStorageBufferRange minimum.
        let minimum = Limits {
            max_storage_buffer_range: 1 << 27,
            max_memory_allocation_size: 1 << 30,
            max_buffer_size: Some(1 << 30),
        };
        assert!(minimum.check(0x0780_0000).is_ok());
        assert!(minimum.check((1 << 27) + 1).is_err());
        let small_alloc = Limits {
            max_memory_allocation_size: 0x0780_0000 - 1,
            ..minimum
        };
        assert!(small_alloc.check(0x0780_0000).is_err());
        let small_buffer = Limits {
            max_buffer_size: Some(0x011d_a500 - 1),
            ..minimum
        };
        assert!(small_buffer.check(0x011d_a500).is_err());
    }

    #[test]
    fn published_alias_blocks_root_retirement_and_leases_survive() {
        let mut pair = Pair::new(Arc::new(1));
        assert!(
            pair.publish_alias(|_| bail!("view creation failed"))
                .is_err()
        );
        assert!(pair.acquire(Part::Alias).is_none());
        pair.publish_alias(|_| Ok(Arc::new(2))).unwrap();
        assert!(pair.publish_alias(|_| unreachable!()).is_err());
        assert!(pair.retire(Part::Root).is_err());
        let alias = pair.acquire(Part::Alias).unwrap();
        assert_eq!(pair.retire(Part::Alias).unwrap(), NATIVE);
        assert_eq!(pair.retire(Part::Root).unwrap(), NATIVE);
        assert_eq!(pair.retire(Part::Root).unwrap(), NATIVE);
        assert!(pair.acquire(Part::Root).is_none());
        assert!(pair.publish_alias(|_| unreachable!()).is_err());
        assert_eq!(*alias, 2);
    }

    fn no_device(_: Kind, _: u32) -> Result<Arc<Backing>> {
        bail!("no device in this test")
    }

    #[test]
    fn registry_rules_without_a_device() {
        let image = 0x1000;
        let wide = (image, Kind::Wide);
        let records = (image, Kind::Records);
        let mut buffers = HairGlobalBuffers::default();

        // Stock-occupied cold cells stay stock; second pair follows a stock first pair.
        assert_eq!(
            prepare_in(&mut buffers, wide, true, 0xb4_0000, 0x249f0, no_device).unwrap(),
            STOCK
        );
        assert_eq!(
            prepare_in(&mut buffers, records, false, 0x249f0, 0, no_device).unwrap(),
            STOCK
        );
        assert!(buffers.is_empty());

        // Native allocation failure leaves no root and no selection.
        assert_eq!(
            prepare_in(&mut buffers, wide, false, 0xf0_0000, 250_000, no_device).unwrap(),
            FAILED
        );
        assert!(buffers.is_empty() && buffers.selections.is_empty());
        assert_eq!(
            prepare_in(&mut buffers, records, false, 250_000, 0, no_device).unwrap(),
            STOCK
        );

        // Unknown selector counts are refused rather than guessed.
        assert!(prepare_in(&mut buffers, wide, false, 0x123, 0x456, no_device).is_err());

        // Simulate an admitted first root without Vulkan to check the
        // second-root rules (a backing needs a device; use the pair state).
        buffers.selections.insert(image, 2);
        buffers.pairs.insert(
            wide,
            Pair {
                alias: Alias::Retired,
                root: None,
            },
        );
        // Tombstoned first root: the second pair does not follow it.
        assert_eq!(
            prepare_in(&mut buffers, records, false, 350_000, 0, no_device).unwrap(),
            STOCK
        );
        // A tombstone of the same key can be replaced; a mixed one cannot.
        assert!(prepare_in(&mut buffers, wide, true, 0x168_0000, 350_000, no_device).is_err());
    }

    /// Real-device check: allocation, limits, two distinct leases over one
    /// backing, alias-before-root retirement, and recreation over tombstones.
    #[test]
    #[ignore = "needs a Vulkan device"]
    fn vulkan_largest_selector_pairs() {
        unsafe {
            let entry = ash::Entry::load().unwrap();
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )
                .unwrap();
            let physical = instance.enumerate_physical_devices().unwrap()[0];
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|family| family.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let priority = [1.0];
            let queue = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priority)];
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queue),
                    None,
                )
                .unwrap();
            let limits = Limits::query(&instance, physical);
            eprintln!("{limits:?}");
            let image = 0x2000;
            let mut buffers = HairGlobalBuffers::default();
            let (first, second) = SELECTIONS[3];
            let mut alloc = |kind, count| allocate(&instance, physical, &device, kind, count);
            assert_eq!(
                prepare_in(
                    &mut buffers,
                    (image, Kind::Wide),
                    false,
                    first,
                    second,
                    &mut alloc
                )
                .unwrap(),
                NATIVE
            );
            assert_eq!(
                prepare_in(
                    &mut buffers,
                    (image, Kind::Records),
                    false,
                    second,
                    0,
                    &mut alloc
                )
                .unwrap(),
                NATIVE
            );
            // Geometry shadow and state log follow the live native roots.
            let wide = geometry_record_in(&buffers, (image, Kind::Wide), false)
                .unwrap()
                .unwrap();
            assert_eq!((wide.count, wide.stride), (first, 4));
            let records = geometry_record_in(&buffers, (image, Kind::Records), false)
                .unwrap()
                .unwrap();
            assert_eq!((records.count, records.stride), (second, 0x24));
            assert_eq!(
                log_state(
                    &mut buffers.requests,
                    buffers.generations[&(image, Kind::Wide)],
                    (image, Kind::Wide),
                    Some(buffers.pairs[&(image, Kind::Wide)].root.is_some()),
                    false,
                    sv_core::sym!("Row180HairGlobalBuffersReadsAnchor63") as u32,
                    0x55,
                    sv_core::sym!("Row180HairGlobalBuffersStateCallbacks00208620") as u32,
                )
                .unwrap(),
                NATIVE
            );
            assert_eq!(buffers.requests[&(image, Kind::Wide)][0].generation, 1);
            for kind in Kind::ALL {
                let pair = buffers.pairs.get_mut(&(image, kind)).unwrap();
                pair.publish_alias(|root| {
                    Ok(Arc::new(HairGlobalBuffer::full_view(root.backing.clone())))
                })
                .unwrap();
                let root = pair.acquire(Part::Root).unwrap();
                let alias = pair.acquire(Part::Alias).unwrap();
                assert!(!Arc::ptr_eq(&root, &alias));
                assert_eq!(root.buffer(), alias.buffer());
                assert_eq!(
                    alias.binding().range,
                    u64::from(alias.geometry().0) * u64::from(alias.geometry().1)
                );
                assert_eq!(alias.binding().offset, 0);
            }
            assert_eq!(
                buffers.pairs[&(image, Kind::Wide)]
                    .acquire(Part::Alias)
                    .unwrap()
                    .binding()
                    .range,
                0x0780_0000
            );
            assert_eq!(
                buffers.pairs[&(image, Kind::Records)]
                    .acquire(Part::Root)
                    .unwrap()
                    .binding()
                    .range,
                0x011d_a500
            );
            // Stock teardown order: both aliases, then both roots.
            let held = buffers.pairs[&(image, Kind::Wide)]
                .acquire(Part::Alias)
                .unwrap();
            for part in [Part::Alias, Part::Root] {
                for kind in Kind::ALL {
                    buffers
                        .pairs
                        .get_mut(&(image, kind))
                        .unwrap()
                        .retire(part)
                        .unwrap();
                }
            }
            // Recreation over tombstones with a smaller selector.
            let (first, second) = SELECTIONS[0];
            assert_eq!(
                prepare_in(
                    &mut buffers,
                    (image, Kind::Wide),
                    false,
                    first,
                    second,
                    &mut alloc
                )
                .unwrap(),
                NATIVE
            );
            assert_eq!(
                prepare_in(
                    &mut buffers,
                    (image, Kind::Records),
                    false,
                    second,
                    0,
                    &mut alloc
                )
                .unwrap(),
                NATIVE
            );
            assert_eq!(held.binding().range, 0x0780_0000); // old lease survives
            drop(held);
            buffers.clear();
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
    }
}
