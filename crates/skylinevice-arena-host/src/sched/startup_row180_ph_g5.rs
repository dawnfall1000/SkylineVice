//! Row 180 post-hair group G5 after cut rework phase 2 (p2/phg45).
//!
//! Only C25 (`064D2A90`, enclosing return word `064E8D2D`) keeps its producer cuts:
//! `064D864B/8683/86B7` roots, `86F0/8718` raw views, `876A/87A3` loop roots, `880E` seeded
//! root. Its consumer `startup_c25_post_admission` (another family) uploads into these
//! native roots and refuses unless the eight C25 guest cells are null and owned here, so
//! the cuts, the reader guards of those cells and their teardown loads stay until that
//! consumer is migrated (phase-2 debt).
//!
//! Gone (phase 2): C15 (`0637ECE3..EE43`), C20 (`0386A676`/`0386AC3D`), C22 (`014CCE3B`),
//! C24 (`06480424..06480656`), C27 (`025D4533..4751`), C29 (`0409126F`) and every
//! `025D3360` triple caller (`025D3426/3458/3483`: C08, C16, C20, C24, readback rings,
//! water readback, WindNew, s8c0, named grids, paired, deferred lighting, lightning,
//! triangle clip). Those calls run stock; the shared owners (`startup_prim_grid_roots`,
//! `startup_prim_misc`, `startup_prim_rawview`, `startup_grid_sampled`,
//! `startup_prim_keyedtarget`, `startup_prim_texfamily`) serve them by their arguments and
//! key the native half by the engine record the stock store publishes. Their teardown
//! loads and the reader guards whose stock continuation stays on the CPU are deleted; the
//! guards in front of a console continuation (AGC import or `fs:[0]-0x28`) remain and
//! [`skylinevice_row180_ph_g5_status`] answers them from the record in the cell
//! (`startup_row180_render_family::native_record`).
//!
//! Representation of the C25 roots (unchanged): leased slices of renderer-owned slabs;
//! raw full-range views are storage-buffer ranges `(buffer, slice_base, count*stride)`.

use crate::sched::renderer_banks::with_startup_g5_slices;
#[cfg(test)]
use crate::startup_row180_g5_slices::Limits;
use crate::startup_row180_g5_slices::{BufferSlice, Class, SlicePool};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const ELF_TO_PE: usize = 0x10000;
/// Replay the stock call (original return word and stack arguments).
pub const STOCK: u32 = 0;
/// Native owner admitted; the stock store publishes null.
pub const NATIVE: u32 = 1;
/// Recognised caller, changed recipe or mixed ownership: focused UD2.
pub const REFUSE: u32 = 2;
/// Native allocation failed before any publication; stock stores null.
pub const FAILED: u32 = 3;

// Saved-register frame written by attach_ps5_txd_views._SAVE: the address in
// [spill+0x200] points at the pushed R11; the original RSP is +0xD0.
const F_R9: usize = 2;
const F_R8: usize = 3;
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_RDX: usize = 6;
const F_RCX: usize = 7;
/// Original RSP is the frame address + 0xD0 (not a stored value).
const F_SP_BYTES: u64 = 0xd0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Count {
    Fixed(u32),
    /// `mult * dword[cell]`, with the cell an ELF address of a title config dword.
    GuestTimes(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seed {
    /// RCX must be null.
    None,
    /// RCX is `{payload, size, backing=0}`; size must equal `exact`.
    Exact(u32),
    /// RCX is null or an inline-copy descriptor no larger than the buffer.
    Optional,
}

#[derive(Clone, Copy, Debug)]
struct RootShape {
    count: Count,
    stride: u32,
    kind: u32,
    opts: u32,
    stack0: u64,
    stack1: u64,
    seed: Seed,
}

#[derive(Clone, Copy, Debug)]
enum Role {
    Root(RootShape),
    /// Array element root; cell is the array-base cell, index is R13.
    Loop(RootShape),
    View {
        root: u32,
        structured: bool,
    },
}

#[derive(Clone, Copy, Debug)]
struct Row {
    va: u32,
    ret: u32,
    cell: u32,
    role: Role,
}

const fn shape(
    count: Count,
    stride: u32,
    kind: u32,
    opts: u32,
    tag: (u64, u64),
    seed: Seed,
) -> RootShape {
    RootShape {
        count,
        stride,
        kind,
        opts,
        stack0: tag.0,
        stack1: tag.1,
        seed,
    }
}

/// Resolved ELF VA of a retail 1.0 title symbol, narrowed to the `u32` coordinates of the cut tables.
macro_rules! elf32 {
    ($name:literal) => {
        sv_core::sym!($name) as u32
    };
}

/// C25 enclosing return word (`064E8D2D`).
fn c25() -> u32 {
    elf32!("Row180PhG1AncestrySite93")
}
const C25_TAG: (u64, u64) = (0x2d, 0);

const fn view(va: u32, ret: u32, cell: u32, root: u32, structured: bool) -> Row {
    Row {
        va,
        ret,
        cell,
        role: Role::View { root, structured },
    }
}

const fn root(va: u32, ret: u32, cell: u32, s: RootShape) -> Row {
    Row {
        va,
        ret,
        cell,
        role: Role::Root(s),
    }
}

static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| vec![
    // C25: inline in the row function; the second count is 3 * dword[0C62B9E0].
    root(
        elf32!("Row180PhG5CutsAnchor37"),
        c25(),
        elf32!("Row180PhG5ReadsGlobal120"),
        shape(Count::Fixed(0x1_ADC0), 0x64, 1, 0x188, C25_TAG, Seed::None),
    ),
    root(
        elf32!("Row180PhG5CutsAnchor38"),
        c25(),
        elf32!("Row180PhG5ReadsGlobal122"),
        shape(
            Count::GuestTimes(elf32!("Row180PhG5C25ConfigCountDword"), 3),
            0x4c,
            1,
            0x188,
            C25_TAG,
            Seed::None,
        ),
    ),
    root(
        elf32!("Row180PhG5CutsAnchor39"),
        c25(),
        elf32!("Row180PhG5ReadsGlobal124"),
        shape(Count::Fixed(0xffff), 0x40, 1, 0x108, C25_TAG, Seed::None),
    ),
    view(elf32!("Row180PhG5CutsAnchor40"), c25(), elf32!("Row180PhG5ReadsGlobal56"), elf32!("Row180PhG5ReadsGlobal120"), false),
    view(elf32!("Row180PhG5CutsAnchor41"), c25(), elf32!("Row180PhG5ReadsGlobal58"), elf32!("Row180PhG5ReadsGlobal122"), false),
    Row {
        va: elf32!("Row180PhG5CutsAnchor42"),
        ret: c25(),
        cell: elf32!("Row180PhG5ReadsGlobal100"),
        role: Role::Loop(shape(
            Count::Fixed(0x104),
            4,
            1,
            0x108,
            C25_TAG,
            Seed::Optional,
        )),
    },
    Row {
        va: elf32!("Row180PhG5CutsAnchor43"),
        ret: c25(),
        cell: elf32!("Row180PhG5ReadsGlobal104"),
        role: Role::Loop(shape(
            Count::Fixed(0x100),
            0x10,
            1,
            0x108,
            C25_TAG,
            Seed::Optional,
        )),
    },
    root(
        elf32!("Row180PhG5CutsAnchor44"),
        c25(),
        elf32!("Row180PhG5ReadsGlobal108"),
        shape(Count::Fixed(1), 0x44, 1, 0x108, C25_TAG, Seed::Exact(0x44)),
    ),
]);

/// ELF call sites cut by this owner (tests compare against the installer).
pub fn cut_sites() -> Vec<u32> {
    let mut sites: Vec<u32> = ROWS.iter().map(|row| row.va).collect();
    sites.sort_unstable();
    sites.dedup();
    sites
}

/// Guest cells this owner keeps null (C25); every other cell a guard reads holds a stock
/// record whose native half, if any, belongs to a shared owner.
fn owned_cell(cell: u32) -> bool {
    ROWS.iter().any(|row| row.cell == cell)
}

// ---------------------------------------------------------------------------
// Guest access
// ---------------------------------------------------------------------------

trait Guest {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;

    fn u64_at(&self, address: usize) -> Result<u64> {
        let mut bytes = [0; 8];
        self.read(address, &mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn u32_at(&self, address: usize) -> Result<u32> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn cell(&self, image: usize, elf: u32) -> Result<u64> {
        self.u64_at(image + ELF_TO_PE + elf as usize)
    }
}

#[cfg(windows)]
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

struct Process;

#[cfg(windows)]
impl Guest for Process {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        let mut read = 0;
        // ReadProcessMemory checks readability; `out` is writable for its length.
        let ok = unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                address as *const u8,
                out.as_mut_ptr(),
                out.len(),
                &mut read,
            )
        };
        ensure!(
            ok != 0 && read == out.len(),
            "unreadable G5 title span at {address:#x}"
        );
        Ok(())
    }
}

#[cfg(not(windows))]
impl Guest for Process {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        // Non-Windows hosts have no retail image; refuse rather than deref.
        bail!(
            "G5 guest read unsupported off Windows: {address:#x}+{}",
            out.len()
        )
    }
}

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

/// Backing store of one root. `buffer` is `None` only in device-less tests.
pub(crate) struct Backing {
    buffer: Option<BufferSlice>,
    count: u32,
    stride: u32,
    range: vk::DeviceSize,
    seeded: bool,
}

impl Backing {
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.binding().buffer
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.count, self.stride)
    }

    /// Full `{0, UINT_MAX, 0}` view as a storage-buffer range.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        self.buffer.as_ref().map_or_else(
            || vk::DescriptorBufferInfo::default().range(self.range),
            BufferSlice::binding,
        )
    }

    pub(crate) fn seeded(&self) -> bool {
        self.seeded
    }

    /// Host address of the coherent mapping (0 for device-local or fixture buffers).
    pub(crate) fn host_ptr(&self) -> usize {
        self.buffer.as_ref().map_or(0, BufferSlice::host_ptr)
    }
}

enum Res {
    Buffer(Arc<Backing>),
    View {
        backing: Arc<Backing>,
        #[allow(dead_code)]
        structured: bool,
    },
}

enum Entry {
    Live(Res),
    /// Retired: stays native for the status guard until recreated or cleared.
    Tombstone,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Handle {
    image: usize,
    owner: usize,
    cell: u32,
    index: u32,
}

#[derive(Default)]
pub(crate) struct Bank {
    map: BTreeMap<Handle, Entry>,
    /// View handle -> root handle, so a root recreation drops its views.
    parents: BTreeMap<Handle, Handle>,
    #[cfg(test)]
    slices: SlicePool,
}

impl Bank {
    fn cell_range(image: usize, cell: u32) -> std::ops::RangeInclusive<Handle> {
        Handle {
            image,
            owner: 0,
            cell,
            index: 0,
        }..=Handle {
            image,
            owner: 0,
            cell,
            index: u32::MAX,
        }
    }

    fn owns_cell(&self, image: usize, cell: u32) -> bool {
        self.map
            .range(Self::cell_range(image, cell))
            .next()
            .is_some()
    }

    fn retire_cell(&mut self, image: usize, cell: u32) -> bool {
        let handles: Vec<Handle> = self
            .map
            .range(Self::cell_range(image, cell))
            .map(|(h, _)| *h)
            .collect();
        for handle in &handles {
            self.map.insert(*handle, Entry::Tombstone);
        }
        !handles.is_empty()
    }

    fn drop_views_of(&mut self, root: Handle) {
        let views: Vec<Handle> = self
            .parents
            .iter()
            .filter(|(_, r)| **r == root)
            .map(|(v, _)| *v)
            .collect();
        for view in views {
            self.parents.remove(&view);
            self.map.remove(&view);
        }
    }

    fn insert_root(&mut self, handle: Handle, resource: Res) {
        self.drop_views_of(handle);
        self.map.insert(handle, Entry::Live(resource));
    }

    fn buffer_of(&self, handle: Handle) -> Option<Arc<Backing>> {
        match self.map.get(&handle) {
            Some(Entry::Live(Res::Buffer(backing))) => Some(backing.clone()),
            _ => None,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.parents.clear();
        self.map.clear();
        #[cfg(test)]
        self.slices.retire();
    }
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

/// Device idle and frame/borrowed aliases retired. No Vulkan-backed publication
/// survives into the next renderer generation.
pub(crate) fn retire_device() {
    let mut guard = BANK.lock().unwrap_or_else(|e| e.into_inner());
    drop(guard.take());
}

fn with_bank<T>(work: impl FnOnce(&mut Bank) -> Result<T>) -> Result<T> {
    let mut guard = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("G5 bank lock poisoned"))?;
    work(guard.get_or_insert_with(Bank::default))
}

/// Lease of a C25 root (or the root behind a C25 view) for its native consumer
/// (`startup_c25_post_admission`); never returns guest objects.
pub(crate) fn acquire_buffer(image: usize, cell: u32, index: u32) -> Result<Option<Arc<Backing>>> {
    with_bank(|bank| {
        let h = Handle {
            image,
            owner: 0,
            cell,
            index,
        };
        Ok(match bank.map.get(&h) {
            Some(Entry::Live(Res::Buffer(b))) | Some(Entry::Live(Res::View { backing: b, .. })) => {
                Some(b.clone())
            }
            _ => None,
        })
    })
}

/// The C08 triple (`063294F8 call 025D3360`) is no longer cut here: its three roots are
/// stock records the shared grid-root owner serves, so there is never a pending G5 slot.
/// Kept for `startup_row180_c08_triple`'s `G5Source` (another family), which then skips
/// its own publication on the non-null roots.
pub(crate) fn acquire_triple_slot(
    _image: usize,
    _shell: usize,
    _slot: u32,
) -> Result<Option<crate::startup_row180_c08_triple::TripleSlot>> {
    Ok(None)
}

/// See [`acquire_triple_slot`]: nothing is pending, so nothing is handed over.
pub(crate) fn finish_c08_slots(_image: usize, _shell: usize) -> Result<bool> {
    Ok(false)
}

trait Alloc {
    fn buffer(&mut self, bank: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>>;
}

struct DeviceAlloc<'a> {
    instance: &'a Instance,
    physical: vk::PhysicalDevice,
    device: &'a Device,
}

impl DeviceAlloc<'_> {
    fn buffer(&self, pool: &mut SlicePool, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
        let range = u64::from(count) * u64::from(stride);
        let class = if seed.is_some() { Class::HostStorage } else { Class::DeviceStorage };
        let buffer = pool.allocate(self.instance, self.physical, self.device, class, range, seed.unwrap_or_default())?;
        Ok(Arc::new(Backing {
            buffer: Some(buffer),
            count,
            stride,
            range,
            seeded: seed.is_some(),
        }))
    }
}

// ---------------------------------------------------------------------------
// Admission
// ---------------------------------------------------------------------------

struct RendererAlloc<'a> {
    device: DeviceAlloc<'a>,
    slices: &'a mut SlicePool,
}

impl Alloc for RendererAlloc<'_> {
    fn buffer(&mut self, _: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
        self.device.buffer(self.slices, count, stride, seed)
    }
}

#[cfg(test)]
impl Alloc for DeviceAlloc<'_> {
    fn buffer(&mut self, bank: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
        DeviceAlloc::buffer(self, &mut bank.slices, count, stride, seed)
    }
}

struct Regs {
    rdi: u64,
    rsi: u64,
    rdx: u64,
    rcx: u64,
    r8: u64,
    r9: u64,
    sp: u64,
    rbp: u64,
    r13: u64,
}

/// A recognised cut whose recipe diverges is an error (UD2); an unrecognised
/// caller is STOCK.
fn decide<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    alloc: &mut A,
    image: usize,
    va: u32,
    regs: &Regs,
) -> Result<u32> {
    ensure!(image != 0, "missing title image for G5");
    let ret_word = guest
        .u64_at(regs.rbp as usize + 8)
        .context("read enclosing return word")?;
    let Some(ret) = (ret_word as usize).checked_sub(image + ELF_TO_PE) else {
        return Ok(STOCK);
    };
    let Some(row) = ROWS
        .iter()
        .find(|row| row.va == va && row.ret as usize == ret)
    else {
        return Ok(STOCK);
    };
    match row.role {
        Role::Root(shape) | Role::Loop(shape) => decide_root(bank, guest, alloc, image, row, shape, regs),
        Role::View { root, structured } => {
            decide_view(bank, guest, alloc, image, row, root, structured, regs)
        }
    }
}

fn stack<G: Guest>(guest: &G, regs: &Regs, slot: usize) -> Result<u64> {
    guest.u64_at(regs.sp as usize + slot * 8)
}

fn require(condition: bool, what: &str, va: u32) -> Result<()> {
    ensure!(condition, "G5 cut {va:#010x}: {what}");
    Ok(())
}

fn decide_root<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    alloc: &mut A,
    image: usize,
    row: &Row,
    shape: RootShape,
    regs: &Regs,
) -> Result<u32> {
    let va = row.va;
    let (cell, index) = match row.role {
        Role::Root(_) => (row.cell, 0u32),
        Role::Loop(_) => (row.cell, u32::try_from(regs.r13).context("G5 loop index")?),
        Role::View { .. } => unreachable!(),
    };
    let handle = Handle {
        image,
        owner: 0,
        cell,
        index,
    };

    // Cold guest storage. A non-null guest root means stock owns this slot.
    let slot_value = match row.role {
        Role::Root(_) => guest.cell(image, cell)?,
        Role::Loop(_) => {
            let array = guest.cell(image, cell)?;
            require(array != 0, "loop array not allocated", va)?;
            guest.u64_at(array as usize + 8 * index as usize)?
        }
        Role::View { .. } => unreachable!(),
    };
    let existing = bank.map.contains_key(&handle);
    if slot_value != 0 {
        require(!existing, "mixed native and stock ownership", va)?;
        return Ok(STOCK);
    }

    let count = match shape.count {
        Count::Fixed(n) => n,
        Count::GuestTimes(config, mult) => {
            let n = guest.u32_at(image + ELF_TO_PE + config as usize)?;
            mult.checked_mul(n)
                .context("G5 configured count overflow")?
        }
    };
    // Recipe: every register and stack word of the stock call.
    require(regs.rdi as u32 == count, "count", va)?;
    require(regs.rsi as u32 == shape.stride, "stride", va)?;
    require(regs.rdx as u32 == shape.kind, "kind", va)?;
    require(regs.r8 as u32 == shape.opts, "options", va)?;
    require(regs.r9 as u32 == 0, "r9", va)?;
    require(stack(guest, regs, 0)? == shape.stack0, "stack tag", va)?;
    require(
        stack(guest, regs, 1)? == shape.stack1,
        "stack secondary",
        va,
    )?;
    require(stack(guest, regs, 2)? == 0, "prior root", va)?;
    if count == 0 {
        // The stock factory rejects zero-sized buffers without touching the
        // descriptor pools; keep that failure path.
        return Ok(STOCK);
    }
    let total = u64::from(count) * u64::from(shape.stride);
    let seed = read_seed(guest, regs.rcx, shape.seed, total, va)?;
    if existing {
        eprintln!("SkylineVice row 180 G5 recreate {va:#010x} cell {cell:#010x}");
    }
    match alloc.buffer(bank, count, shape.stride, seed.as_deref()) {
        Ok(backing) => {
            bank.insert_root(handle, Res::Buffer(backing));
            if !matches!(row.role, Role::Loop(_)) || index == 0 ||
                (index.is_power_of_two() && crate::startup_witness_trace::enabled()) {
                eprintln!(
                    "SkylineVice row 180 G5 root {va:#010x} cell {cell:#010x} index {index} bytes {total:#x} tid={:x}",
                    crate::startup_witness_trace::tid()
                );
            }
            Ok(NATIVE)
        }
        Err(error) => {
            bank.drop_views_of(handle);
            bank.map.remove(&handle);
            eprintln!("SkylineVice row 180 G5 root {va:#010x} native allocation failed: {error:#}");
            Ok(FAILED)
        }
    }
}

fn read_seed<G: Guest>(
    guest: &G,
    rcx: u64,
    seed: Seed,
    total: u64,
    va: u32,
) -> Result<Option<Vec<u8>>> {
    match seed {
        Seed::None => {
            require(rcx == 0, "unexpected seed descriptor", va)?;
            Ok(None)
        }
        Seed::Exact(_) | Seed::Optional => {
            if rcx == 0 {
                require(
                    matches!(seed, Seed::Optional),
                    "missing seed descriptor",
                    va,
                )?;
                return Ok(None);
            }
            let payload = guest.u64_at(rcx as usize)?;
            let size = guest.u64_at(rcx as usize + 8)?;
            let backing = guest.u64_at(rcx as usize + 0x10)?;
            // A non-null backing makes the stock factory borrow title memory.
            require(backing == 0, "seed descriptor borrows title memory", va)?;
            if let Seed::Exact(expected) = seed {
                require(size == u64::from(expected) && payload != 0, "seed size", va)?;
            }
            if payload == 0 || size == 0 {
                // Stock skips the copy and leaves the storage untouched.
                return Ok(None);
            }
            require(size <= total, "seed larger than buffer", va)?;
            let mut bytes = vec![0; size as usize];
            guest.read(payload as usize, &mut bytes)?;
            Ok(Some(bytes))
        }
    }
}

fn decide_view<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    _alloc: &mut A,
    image: usize,
    row: &Row,
    root_cell: u32,
    structured: bool,
    regs: &Regs,
) -> Result<u32> {
    let va = row.va;
    let root = Handle {
        image,
        owner: 0,
        cell: root_cell,
        index: 0,
    };
    let view = Handle {
        image,
        owner: 0,
        cell: row.cell,
        index: 0,
    };
    if !bank.map.contains_key(&root) {
        // Stock root: the stock view path follows with its non-null root.
        return Ok(STOCK);
    }
    let Some(backing) = bank.buffer_of(root) else {
        // Tombstoned or failed root: the stock null-root diagnostic is the
        // original continuation, never a fabricated view.
        require(
            guest.cell(image, row.cell)? == 0,
            "view cell not null over retired root",
            va,
        )?;
        return Ok(STOCK);
    };
    require(
        regs.rdi == 0 && guest.cell(image, root_cell)? == 0,
        "root cell not null",
        va,
    )?;
    require(regs.rdx == 0, "prior alias", va)?;
    require(guest.cell(image, row.cell)? == 0, "view cell not cold", va)?;
    let mut recipe = [0u8; 12];
    guest.read(regs.rsi as usize, &mut recipe)?;
    require(
        recipe == [0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0],
        "view recipe is not the full-range {0, UINT_MAX, 0}",
        va,
    )?;
    bank.map.insert(
        view,
        Entry::Live(Res::View {
            backing,
            structured,
        }),
    );
    bank.parents.insert(view, root);
    eprintln!(
        "SkylineVice row 180 G5 view {va:#010x} cell {:#010x} structured {structured}",
        row.cell
    );
    Ok(NATIVE)
}

fn tri_state(op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice row 180 G5 {op}: {error:#}");
            REFUSE
        }
    }
}

// ---------------------------------------------------------------------------
// Exports
// ---------------------------------------------------------------------------

/// One C25 producer cut. Returns STOCK (replay the stock call), NATIVE or FAILED
/// (resume after the call with RAX = 0) or REFUSE (UD2).
///
/// # Safety
/// `frame` is the saved-register frame of the detoured call (R11 at [0], R9 at
/// +0x10, R8 +0x18, RDI +0x20, RSI +0x28, RDX +0x30, RCX +0x38, original RSP
/// +0xD0). `rbp`, `rbx` and `r13` are the live values at the call. `image` is
/// the retail PE base. Calls are serialized by the title producers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_cut(
    image: usize,
    site: u32,
    frame: *const u64,
    rbp: usize,
    _rbx: usize,
    r13: usize,
) -> u32 {
    tri_state(&format!("cut {site:#010x}"), || {
        ensure!(!frame.is_null(), "null G5 frame");
        // SAFETY: the shim passes its own saved-register frame (0xD8+ bytes).
        let f = |i: usize| unsafe { *frame.add(i) };
        // The original RSP is the frame address + 0xD0, not a stored value.
        let regs = Regs {
            rdi: f(F_RDI),
            rsi: f(F_RSI),
            rdx: f(F_RDX),
            rcx: f(F_RCX),
            r8: f(F_R8),
            r9: f(F_R9),
            sp: frame as u64 + F_SP_BYTES,
            rbp: rbp as u64,
            r13: r13 as u64,
        };
        match with_startup_g5_slices(|instance, physical, device, slices| {
            let mut alloc = RendererAlloc { device: DeviceAlloc { instance, physical, device }, slices };
            with_bank(|bank| decide(bank, &Process, &mut alloc, image, site, &regs))
        })? {
            Some(result) => Ok(result),
            // Still distinguish invalid recipes, stock callers and native null.
            None => with_bank(|bank| decide(bank, &Process, &mut NoDevice, image, site, &regs)),
        }
    })
}

struct NoDevice;

impl Alloc for NoDevice {
    fn buffer(&mut self, _: &mut Bank, _: u32, _: u32, _: Option<&[u8]>) -> Result<Arc<Backing>> {
        anyhow::bail!("no renderer device")
    }
}

/// Retire every native resource published into guest cell `cell` (all array
/// indices for loop cells), at the stock teardown load of that cell. The load
/// is replayed afterwards and reads the null the guest always held.
///
/// # Safety
/// Pass the live PE base; serialized against the producers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_retire(image: usize, cell: u32) -> u32 {
    tri_state("retire", || {
        ensure!(image != 0, "missing title image");
        with_bank(|bank| {
            Ok(if bank.retire_cell(image, cell) {
                NATIVE
            } else {
                STOCK
            })
        })
    })
}

/// ELF 053B9DD0, the stock `025D3360` triple destructor. G5 owns no triple slot any more;
/// the water readback ring is such a shell (`025D35E0`, `[owner+220740h]`) and its CS 1409
/// receipts end with it. The original destructor then runs unchanged.
/// # Safety
/// The hook passes the live module base and the stock destructor's shell value.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_retire_shell(image: usize, shell: usize) {
    if image == 0 || shell == 0 {
        return;
    }
    crate::startup_ctx_interface::water_readback::retire_ring(image, shell);
}

/// Guard of a direct stock reader of a cell. C25 cells: NATIVE while this owner holds
/// (or retired) them, so unported console readers trap. Every other cell holds a stock
/// record: NATIVE when a shared owner holds its native half (the console continuation
/// would bind a record without a console descriptor), STOCK for a stock record or null.
///
/// # Safety
/// Pass the live PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_status(image: usize, cell: u32) -> u32 {
    tri_state("status", || {
        ensure!(image != 0, "missing title image");
        if owned_cell(cell) {
            return with_bank(|bank| {
                Ok(if bank.owns_cell(image, cell) {
                    NATIVE
                } else {
                    STOCK
                })
            });
        }
        // SAFETY: `cell` is a mapped global of the live retail image.
        let record = unsafe { ((image + ELF_TO_PE + cell as usize) as *const usize).read_unaligned() };
        let native = crate::startup_row180_render_family::native_record(image, record)
            .with_context(|| format!("cell {cell:#010x} record {record:#x}"))?;
        if native {
            eprintln!(
                "SkylineVice row 180 G5 cell {cell:#010x} record {record:#x} is native; its console reader is not lowered"
            );
        }
        Ok(if native { NATIVE } else { STOCK })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: usize = 0x4000_0000;
    const SP: u64 = 0x1000_0000;
    const RBP: u64 = 0x2000_0000;
    const DESC: u64 = 0x3000_0000;

    #[derive(Default)]
    struct Fake {
        mem: BTreeMap<usize, u8>,
    }

    impl Fake {
        fn put(&mut self, address: usize, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(address + i, *b);
            }
        }

        fn put64(&mut self, address: usize, value: u64) {
            self.put(address, &value.to_le_bytes());
        }

        fn elf(&mut self, cell: u32, value: u64) {
            self.put64(IMAGE + ELF_TO_PE + cell as usize, value);
        }
    }

    impl Guest for Fake {
        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            for (i, slot) in out.iter_mut().enumerate() {
                *slot = *self
                    .mem
                    .get(&(address + i))
                    .context("unmapped fake guest byte")?;
            }
            Ok(())
        }
    }

    struct Counting {
        buffers: Vec<(u32, u32, Option<Vec<u8>>)>,
        fail: bool,
    }

    impl Alloc for Counting {
        fn buffer(&mut self, _: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
            ensure!(!self.fail, "injected allocation failure");
            self.buffers.push((count, stride, seed.map(<[u8]>::to_vec)));
            Ok(Arc::new(Backing {
                buffer: None,
                count,
                stride,
                range: u64::from(count) * u64::from(stride),
                seeded: seed.is_some(),
            }))
        }
    }

    fn counting() -> Counting {
        Counting {
            buffers: vec![],
            fail: false,
        }
    }

    /// Build the registers and guest memory of the stock call for a row.
    fn setup(row: &Row, count: u32) -> (Fake, Regs) {
        let mut g = Fake::default();
        g.put64(
            RBP as usize + 8,
            (IMAGE + ELF_TO_PE) as u64 + u64::from(row.ret),
        );
        let mut regs = Regs {
            rdi: 0,
            rsi: 0,
            rdx: 0,
            rcx: 0,
            r8: 0,
            r9: 0,
            sp: SP,
            rbp: RBP,
            r13: 3,
        };
        g.put64(SP as usize + 16, 0);
        match row.role {
            Role::Root(s) | Role::Loop(s) => {
                regs.rdi = u64::from(count);
                regs.rsi = u64::from(s.stride);
                regs.rdx = u64::from(s.kind);
                regs.r8 = u64::from(s.opts);
                g.put64(SP as usize, s.stack0);
                g.put64(SP as usize + 8, s.stack1);
                match row.role {
                    Role::Root(_) => g.elf(row.cell, 0),
                    _ => {
                        g.elf(row.cell, 0x6000_0000);
                        g.put64(0x6000_0000 + 8 * 3, 0);
                    }
                }
                match s.seed {
                    Seed::None | Seed::Optional => {}
                    Seed::Exact(size) => {
                        regs.rcx = DESC;
                        g.put64(DESC as usize, DESC + 0x100);
                        g.put64(DESC as usize + 8, u64::from(size));
                        g.put64(DESC as usize + 0x10, 0);
                        g.put(DESC as usize + 0x100, &vec![0xAB; size as usize]);
                    }
                }
            }
            Role::View { root, .. } => {
                regs.rsi = DESC;
                g.put(
                    DESC as usize,
                    &[0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0],
                );
                g.elf(row.cell, 0);
                g.elf(root, 0);
            }
        }
        (g, regs)
    }

    fn row(va: u32, ret: u32) -> Row {
        *ROWS
            .iter()
            .find(|r| r.va == va && r.ret == ret)
            .expect("row")
    }

    // Synthetic Vulkan dispatch: count real DeviceAlloc backing calls without
    // loading Vulkan, substituting only the driver, not the allocator.
    mod counting_vk {
        use super::*;
        use ash::vk::Handle as _;
        use std::{cell::RefCell, ffi::c_void};

        #[derive(Default)]
        struct Driver {
            next: u64,
            allocations: usize,
            buffers: BTreeMap<u64, u64>,
            memories: BTreeMap<u64, Vec<u8>>,
        }

        thread_local! {
            static DRIVER: RefCell<Driver> = RefCell::new(Driver::default());
        }

        unsafe extern "system" fn properties(
            _: vk::PhysicalDevice,
            out: *mut vk::PhysicalDeviceProperties,
        ) {
            let mut props = vk::PhysicalDeviceProperties {
                api_version: vk::API_VERSION_1_1,
                ..Default::default()
            };
            props.limits.max_storage_buffer_range = 1 << 27;
            props.limits.min_storage_buffer_offset_alignment = 256;
            props.limits.non_coherent_atom_size = 64;
            unsafe { out.write(props) };
        }

        unsafe extern "system" fn properties2(
            physical: vk::PhysicalDevice,
            out: *mut vk::PhysicalDeviceProperties2<'_>,
        ) {
            unsafe {
                properties(physical, &mut (*out).properties);
                let mut next = (*out).p_next.cast::<vk::BaseOutStructure<'_>>();
                while !next.is_null() {
                    if (*next).s_type == vk::StructureType::PHYSICAL_DEVICE_MAINTENANCE_3_PROPERTIES {
                        (*next.cast::<vk::PhysicalDeviceMaintenance3Properties<'_>>())
                            .max_memory_allocation_size = 1 << 30;
                    }
                    next = (*next).p_next;
                }
            }
        }

        unsafe extern "system" fn memory_properties(
            _: vk::PhysicalDevice,
            out: *mut vk::PhysicalDeviceMemoryProperties,
        ) {
            let mut props = vk::PhysicalDeviceMemoryProperties {
                memory_type_count: 1,
                memory_heap_count: 1,
                ..Default::default()
            };
            props.memory_types[0].property_flags = vk::MemoryPropertyFlags::HOST_VISIBLE
                | vk::MemoryPropertyFlags::HOST_COHERENT
                | vk::MemoryPropertyFlags::DEVICE_LOCAL;
            props.memory_heaps[0].size = 1 << 30;
            unsafe { out.write(props) };
        }

        unsafe extern "system" fn create_buffer(
            _: vk::Device,
            info: *const vk::BufferCreateInfo<'_>,
            _: *const vk::AllocationCallbacks<'_>,
            out: *mut vk::Buffer,
        ) -> vk::Result {
            DRIVER.with_borrow_mut(|d| {
                d.next += 1;
                let id = d.next;
                d.buffers.insert(id, unsafe { (*info).size });
                unsafe { out.write(vk::Buffer::from_raw(id)) };
            });
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn requirements(
            _: vk::Device,
            buffer: vk::Buffer,
            out: *mut vk::MemoryRequirements,
        ) {
            let size = DRIVER.with_borrow(|d| d.buffers[&buffer.as_raw()]);
            unsafe {
                out.write(vk::MemoryRequirements {
                    size: size.next_multiple_of(256),
                    alignment: 256,
                    memory_type_bits: 1,
                });
            }
        }

        unsafe extern "system" fn requirements2(
            device: vk::Device,
            info: *const vk::BufferMemoryRequirementsInfo2<'_>,
            out: *mut vk::MemoryRequirements2<'_>,
        ) {
            // Chained dedicated requirements are false, their initial values.
            unsafe { requirements(device, (*info).buffer, &mut (*out).memory_requirements) };
        }

        unsafe extern "system" fn allocate_memory(
            _: vk::Device,
            info: *const vk::MemoryAllocateInfo<'_>,
            _: *const vk::AllocationCallbacks<'_>,
            out: *mut vk::DeviceMemory,
        ) -> vk::Result {
            DRIVER.with_borrow_mut(|d| {
                d.next += 1;
                d.allocations += 1;
                let id = d.next;
                d.memories.insert(id, vec![0; unsafe { (*info).allocation_size } as usize]);
                unsafe { out.write(vk::DeviceMemory::from_raw(id)) };
            });
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn bind(
            _: vk::Device,
            _: vk::Buffer,
            _: vk::DeviceMemory,
            _: vk::DeviceSize,
        ) -> vk::Result {
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn map(
            _: vk::Device,
            memory: vk::DeviceMemory,
            offset: vk::DeviceSize,
            _: vk::DeviceSize,
            _: vk::MemoryMapFlags,
            out: *mut *mut c_void,
        ) -> vk::Result {
            DRIVER.with_borrow_mut(|d| {
                let bytes = d.memories.get_mut(&memory.as_raw()).unwrap();
                unsafe { out.write(bytes.as_mut_ptr().add(offset as usize).cast()) };
            });
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn unmap(_: vk::Device, _: vk::DeviceMemory) {}

        unsafe extern "system" fn free(
            _: vk::Device,
            memory: vk::DeviceMemory,
            _: *const vk::AllocationCallbacks<'_>,
        ) {
            DRIVER.with_borrow_mut(|d| d.memories.remove(&memory.as_raw()));
        }

        unsafe extern "system" fn destroy(
            _: vk::Device,
            buffer: vk::Buffer,
            _: *const vk::AllocationCallbacks<'_>,
        ) {
            DRIVER.with_borrow_mut(|d| d.buffers.remove(&buffer.as_raw()));
        }

        #[test]
        fn g5_loop_roots_share_backing_not_ranges() {
            DRIVER.with_borrow_mut(|d| *d = Driver::default());
            let instance = unsafe {
                Instance::load_with(
                    |name| match name.to_bytes() {
                        b"vkGetPhysicalDeviceProperties" => properties as *const c_void,
                        b"vkGetPhysicalDeviceProperties2" => properties2 as *const c_void,
                        b"vkGetPhysicalDeviceMemoryProperties" => memory_properties as *const c_void,
                        _ => std::ptr::null(),
                    },
                    vk::Instance::from_raw(1),
                )
            };
            let device = unsafe {
                Device::load_with(
                    |name| match name.to_bytes() {
                        b"vkCreateBuffer" => create_buffer as *const c_void,
                        b"vkGetBufferMemoryRequirements" => requirements as *const c_void,
                        b"vkGetBufferMemoryRequirements2" => requirements2 as *const c_void,
                        b"vkAllocateMemory" => allocate_memory as *const c_void,
                        b"vkBindBufferMemory" => bind as *const c_void,
                        b"vkMapMemory" => map as *const c_void,
                        b"vkUnmapMemory" => unmap as *const c_void,
                        b"vkFreeMemory" => free as *const c_void,
                        b"vkDestroyBuffer" => destroy as *const c_void,
                        _ => std::ptr::null(),
                    },
                    vk::Device::from_raw(1),
                )
            };
            let mut bank = Bank::default();
            let mut alloc = DeviceAlloc {
                instance: &instance,
                physical: vk::PhysicalDevice::from_raw(1),
                device: &device,
            };
            let mut live = Vec::new();
            for index in 0..32_u32 {
                for (site, count, size, seed_len) in [
                    (elf32!("Row180PhG5CutsAnchor42"), 0x104, 0x410, 0x404),
                    (elf32!("Row180PhG5CutsAnchor43"), 0x100, 0x1000, 0x1000),
                ] {
                    let row = row(site, c25());
                    let (mut guest, mut regs) = setup(&row, count);
                    regs.r13 = u64::from(index);
                    guest.put64(0x6000_0000 + 8 * index as usize, 0);
                    regs.rcx = DESC;
                    let marker = index as u8 + 1;
                    guest.put64(DESC as usize, DESC + 0x100);
                    guest.put64(DESC as usize + 8, seed_len as u64);
                    guest.put64(DESC as usize + 0x10, 0);
                    guest.put(DESC as usize + 0x100, &vec![marker; seed_len]);
                    assert_eq!(decide(&mut bank, &guest, &mut alloc, IMAGE, site, &regs).unwrap(), NATIVE);
                    let root = bank.buffer_of(super::Handle {
                        image: IMAGE,
                        owner: 0,
                        cell: row.cell,
                        index,
                    }).unwrap();
                    live.push((root, size, seed_len, marker));
                }
            }
            let allocations = DRIVER.with_borrow(|d| d.allocations);
            assert!(allocations <= 2, "64 live roots used {allocations} backing allocations; expected at most two slabs");
            let mut by_buffer = BTreeMap::<u64, Vec<(u64, u64)>>::new();
            for (root, size, seed_len, marker) in live {
                let binding = root.binding();
                assert_eq!(binding.range, size);
                assert_eq!(binding.offset % 256, 0);
                assert_ne!(root.host_ptr(), 0);
                let bytes = unsafe { std::slice::from_raw_parts(root.host_ptr() as *const u8, seed_len) };
                assert!(bytes.iter().all(|&b| b == marker), "a later reservation overwrote a live seed");
                by_buffer.entry(binding.buffer.as_raw()).or_default()
                    .push((binding.offset, binding.offset + binding.range));
            }
            assert!(by_buffer.len() <= 2);
            for spans in by_buffer.values_mut() {
                spans.sort_unstable();
                assert!(spans.windows(2).all(|pair| pair[0].1 <= pair[1].0));
            }
        }
    }

    #[test]
    fn only_c25_rows_remain_and_views_have_roots() {
        let mut seen = std::collections::BTreeSet::new();
        for r in ROWS.iter() {
            assert!(seen.insert((r.va, r.ret)), "duplicate {:#x}/{:#x}", r.va, r.ret);
            assert_eq!(r.ret, c25());
            if let Role::View { root, .. } = r.role {
                assert!(
                    ROWS.iter().any(|p| matches!(p.role, Role::Root(_)) && p.cell == root),
                    "view {:#x} has no root",
                    r.va
                );
            }
        }
        assert_eq!(ROWS.len(), 8);
        assert_eq!(cut_sites().len(), 8);
        assert!(owned_cell(elf32!("Row180PhG5ReadsGlobal108")));
        assert!(!owned_cell(elf32!("Row180PhG5ReadsGlobal130")), "C22 is a shared-owner record now");
    }

    #[test]
    fn every_c25_row_admits_and_a_wrong_return_word_is_stock() {
        for r in ROWS.iter() {
            let count = match r.role {
                Role::Root(RootShape { count: Count::Fixed(n), .. })
                | Role::Loop(RootShape { count: Count::Fixed(n), .. }) => n,
                _ => 12,
            };
            let mut bank = Bank::default();
            let mut alloc = counting();
            if let Role::View { root, .. } = r.role {
                let parent = ROWS
                    .iter()
                    .find(|p| matches!(p.role, Role::Root(_)) && p.cell == root)
                    .unwrap();
                let parent_count = match parent.role {
                    Role::Root(RootShape { count: Count::Fixed(n), .. }) => n,
                    _ => 12,
                };
                let (mut pg, pregs) = setup(parent, parent_count);
                pg.elf(elf32!("Row180PhG5C25ConfigCountDword"), 4);
                assert_eq!(decide(&mut bank, &pg, &mut alloc, IMAGE, parent.va, &pregs).unwrap(), NATIVE);
            }
            let (mut g, regs) = setup(r, count);
            g.elf(elf32!("Row180PhG5C25ConfigCountDword"), 4);
            assert_eq!(decide(&mut bank, &g, &mut alloc, IMAGE, r.va, &regs).unwrap(), NATIVE, "{:#x}", r.va);
            g.put64(RBP as usize + 8, 0xdead_beef);
            assert_eq!(decide(&mut Bank::default(), &g, &mut counting(), IMAGE, r.va, &regs).unwrap(), STOCK);
        }
    }

    #[test]
    fn root_recipe_mismatches_refuse() {
        let r = row(elf32!("Row180PhG5CutsAnchor39"), c25());
        let mut mutate: Vec<Box<dyn Fn(&mut Fake, &mut Regs)>> = vec![
            Box::new(|_, regs| regs.rdi = 0x11),
            Box::new(|_, regs| regs.rsi = 8),
            Box::new(|_, regs| regs.rdx = 2),
            Box::new(|_, regs| regs.r8 = 0x88),
            Box::new(|_, regs| regs.r9 = 1),
            Box::new(|_, regs| regs.rcx = 0x1234),
            Box::new(|g, _| g.put64(SP as usize, 0x27)),
            Box::new(|g, _| g.put64(SP as usize + 8, 7)),
            Box::new(|g, _| g.put64(SP as usize + 16, 0xdead)),
        ];
        for (i, m) in mutate.drain(..).enumerate() {
            let (mut g, mut regs) = setup(&r, 0xffff);
            m(&mut g, &mut regs);
            let mut bank = Bank::default();
            assert!(decide(&mut bank, &g, &mut counting(), IMAGE, r.va, &regs).is_err(), "mutation {i}");
            assert!(bank.is_empty(), "mutation {i} must not register anything");
        }
    }

    #[test]
    fn occupied_cell_is_stock_failure_is_null_and_zero_count_is_stock() {
        let r = row(elf32!("Row180PhG5CutsAnchor37"), c25());
        let (mut g, regs) = setup(&r, 0x1_ADC0);
        let mut bank = Bank::default();
        g.elf(r.cell, 0x1234_5678);
        assert_eq!(decide(&mut bank, &g, &mut counting(), IMAGE, r.va, &regs).unwrap(), STOCK);
        g.elf(r.cell, 0);
        let mut failing = counting();
        failing.fail = true;
        assert_eq!(decide(&mut bank, &g, &mut failing, IMAGE, r.va, &regs).unwrap(), FAILED);
        assert!(bank.is_empty());
        // Config-derived zero count (C25 second root) keeps the stock rejection.
        let r2 = row(elf32!("Row180PhG5CutsAnchor38"), c25());
        let (mut g2, mut regs2) = setup(&r2, 0);
        g2.elf(elf32!("Row180PhG5C25ConfigCountDword"), 0);
        regs2.rdi = 0;
        assert_eq!(decide(&mut bank, &g2, &mut counting(), IMAGE, r2.va, &regs2).unwrap(), STOCK);
        assert!(bank.is_empty());
    }

    #[test]
    fn views_need_a_native_root_and_the_full_range_recipe() {
        let root = row(elf32!("Row180PhG5CutsAnchor37"), c25());
        let v = row(elf32!("Row180PhG5CutsAnchor40"), c25());
        let mut bank = Bank::default();
        let (gv, regs_v) = setup(&v, 0);
        assert_eq!(decide(&mut bank, &gv, &mut counting(), IMAGE, v.va, &regs_v).unwrap(), STOCK);
        let (gr, regs_r) = setup(&root, 0x1_ADC0);
        assert_eq!(decide(&mut bank, &gr, &mut counting(), IMAGE, root.va, &regs_r).unwrap(), NATIVE);
        assert_eq!(decide(&mut bank, &gv, &mut counting(), IMAGE, v.va, &regs_v).unwrap(), NATIVE);
        assert!(bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal56")));
        // A partial recipe over a native root refuses.
        let (mut gp, regs_p) = setup(&v, 0);
        gp.put(DESC as usize + 8, &[1, 0, 0, 0]);
        let mut fresh = Bank::default();
        assert_eq!(decide(&mut fresh, &gr, &mut counting(), IMAGE, root.va, &regs_r).unwrap(), NATIVE);
        assert!(decide(&mut fresh, &gp, &mut counting(), IMAGE, v.va, &regs_p).is_err());
        // Root recreation drops its views.
        assert_eq!(decide(&mut bank, &gr, &mut counting(), IMAGE, root.va, &regs_r).unwrap(), NATIVE);
        assert!(!bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal56")));
    }

    #[test]
    fn seeds_are_copied_borrowed_memory_refuses_and_loops_key_by_index() {
        let r = row(elf32!("Row180PhG5CutsAnchor44"), c25());
        let (mut g, regs) = setup(&r, 1);
        let mut alloc = counting();
        let mut bank = Bank::default();
        assert_eq!(decide(&mut bank, &g, &mut alloc, IMAGE, r.va, &regs).unwrap(), NATIVE);
        assert_eq!(alloc.buffers[0].2.as_ref().unwrap(), &vec![0xAB; 0x44]);
        g.put64(DESC as usize + 0x10, 0x9999);
        assert!(decide(&mut Bank::default(), &g, &mut counting(), IMAGE, r.va, &regs).is_err());
        // Loop element roots: distinct indices coexist and retire together.
        let l = row(elf32!("Row180PhG5CutsAnchor42"), c25());
        let (mut gl, mut regs_l) = setup(&l, 0x104);
        let mut bank = Bank::default();
        for idx in [3u64, 4] {
            regs_l.r13 = idx;
            gl.put64(0x6000_0000 + 8 * idx as usize, 0);
            assert_eq!(decide(&mut bank, &gl, &mut counting(), IMAGE, l.va, &regs_l).unwrap(), NATIVE);
        }
        assert_eq!(bank.map.len(), 2);
        assert!(bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal100")));
        assert!(bank.retire_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal100")));
        assert!(bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal100")), "tombstones keep readers trapped");
        assert!(!bank.retire_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal104")));
    }

    #[test]
    fn extern_status_and_retire_follow_the_registry_for_c25_cells() {
        // Separate synthetic image id: the shared static is only touched here.
        let image = 0x7000_0000usize;
        let cell = elf32!("Row180PhG5ReadsGlobal108");
        unsafe {
            assert_eq!(skylinevice_row180_ph_g5_status(image, cell), STOCK);
            assert_eq!(skylinevice_row180_ph_g5_retire(image, cell), STOCK);
            assert_eq!(skylinevice_row180_ph_g5_status(0, 1), REFUSE);
        }
        with_bank(|bank| {
            bank.map.insert(
                Handle { image, owner: 0, cell, index: 0 },
                Entry::Live(Res::Buffer(Arc::new(Backing {
                    buffer: None,
                    count: 1,
                    stride: 1,
                    range: 1,
                    seeded: false,
                }))),
            );
            Ok(())
        })
        .unwrap();
        unsafe {
            assert_eq!(skylinevice_row180_ph_g5_status(image, cell), NATIVE);
            assert_eq!(skylinevice_row180_ph_g5_retire(image, cell), NATIVE);
            assert_eq!(skylinevice_row180_ph_g5_status(image, cell), NATIVE);
        }
        assert!(acquire_triple_slot(image, 0x1000, 0).unwrap().is_none());
        assert!(!finish_c08_slots(image, 0x1000).unwrap());
        with_bank(|bank| {
            bank.clear();
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn limits_follow_the_vulkan_buffer_range_rules() {
        let minimum = Limits {
            max_storage_buffer_range: 1 << 27,
            max_memory_allocation_size: 1 << 30,
            max_buffer_size: Some(1 << 30),
            storage_alignment: 256,
            texel_alignment: 256,
        };
        // Largest G5 buffer: C25 first root 0x1ADC0 * 0x64.
        assert!(minimum.check(0x1_ADC0 * 0x64).is_ok());
        assert!(minimum.check(0).is_err());
        assert!(minimum.check((1 << 27) + 1).is_err());
    }
}
