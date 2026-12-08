//! Shared native owner of the console half of `025D58D0`
//! (`CreateRetailTypedDisplayGridBuffer`) roots for call sites whose only
//! consumers are raw/structured views (`0135DB40`) lowered through the
//! raw-view owner. ELF VAs; PE RVA = VA + 0x10000. Static evidence only.
//!
//! Stock contract (original ELF, `025D58D0..025D5BFF`):
//! `025D58D0(RDI=count, RSI=stride, RDX=kind, RCX=source span*, R8=flags,
//! R9=mode; stack: tag byte, alt tag byte, prior root)`.
//! * Allocates a 0x40-byte record (0x60 if `flags & 8`) with `005D0100`, zeroes
//!   `+8..+0x40`, stores vtable `0A3DB2F0`, then calls the legacy registry
//!   initializer `01BCB3A0` (console half, free-list id at `+0x12`).
//! * Stores `+8 count`, `+0xC stride & 0xFFF`, `+0xE flags|0x80`, `+0x10 =
//!   (tag & 0x3F) << 7 | (mode << 3) & 0x18 | kind & 3`, `+0x14 = 0`.
//! * Data: with a null source, allocates `count * stride` bytes (32-bit
//!   product; zero returns null) from the engine allocator, sets flag 4 of
//!   `+0x10` (owning) and stores the pointer at `+0x18`. With `flags & 8` it
//!   also embeds an auxiliary view object at `+0x40` (`+0x28` points at it) and
//!   fills it through `014CA270` (legacy descriptor pool pop, `025D5AED`).
//! * `+0x18` is the CPU data pointer the engine itself reads and writes.
//!
//! Native cut: the whole constructor is replaced for admitted call sites. The
//! engine record is rebuilt with exactly the fields above (the same shape the
//! row-180 C08 triple publishes, `startup_row180_c08_triple::root_record`),
//! except: the registry id stays 0 (no `01BCB3A0` entry; the bookkeeping guard
//! skips id 0), flag 4 stays clear (the stock destructors then skip freeing
//! `+0x18`), the embedded auxiliary view keeps a null descriptor slot (no pool
//! pop), and `+0x18` is the persistent coherent host mapping of one native
//! `VkBuffer`. CPU writers keep writing through `+0x18`; GPU readers use the
//! same buffer through the raw-view owner's root resolver. Guest view `+0x18`
//! stays null, so no console word is fabricated.
//!
//! Admission: exact call-site return word in [`ADMITTED_CALLS`] (the sites the
//! menu-x1 run showed taking only raw views of the root, see
//! `target/handoff-r22-p2.md`), null prior root, a null or copied (not
//! borrowed) source span no longer than the buffer, nonzero non-wrapping byte
//! size within [`MAX_BYTES`], allocation success. Anything
//! else, including every other caller, replays stock unchanged.
//!
//! Lifetime: the registry holds a lease per root; `retire` runs at the default
//! destroy `002F0BE0` and at the shared base release `0330C590` (also reached
//! when a native root is passed as `prior` to a stock constructor), before the
//! stock code runs. Frame submissions retain `RootBacking::lease` until their
//! fence. Device teardown clears the registry (`retire_device`).
//!
//! G5 record mapping provider (consumer: the CS 1409 water readback owner,
//! `startup_ctx_water_readback::RecordMapping`). Pooled records (published by
//! `publish_g5_record` from the row-180 G5 triple cuts, e.g. the water readback
//! triple `025D35E0`, return words 025D3426/3458/3483) keep their
//! `Arc<BufferSlice>`, so [`g5_record_mapping`] answers from the same registry
//! entry `resolve_root` returns: `buffer`/`base`/`size`/`generation`/`lease` are
//! the entry's `RootBacking` (one lock, one snapshot), `host` is the slice's live
//! persistent mapping and must still equal the `+18h` written at publication, and
//! `coherent` is the slab's HOST_COHERENT property. `generation` is the global
//! publication counter, so a recycled engine record address or a reused slab
//! range is always a new identity. The provider registers itself on the first
//! pooled publication, before any pooled record exists.
//!
//! Retirement: the engine destroy hook (`retire`) drops the registry lease; a
//! recording that bound the slice keeps its own lease to its fence, so the range
//! is not returned to the slab before the GPU write completes. Device teardown
//! (`retire_device`) drops every entry, but the engine records it published stay
//! alive with a `+18h` into the destroyed slab: their keys stay in a tombstone set
//! ([`retired_g5_record`]) until the engine destroys them or reuses the address,
//! so a reader can refuse them instead of treating them as stock records.
//!
//! Lock audit: `ROOTS` is a leaf mutex. Order on creation: renderer pool (only
//! while creating the buffer) -> released; engine allocator call without any
//! lock; `ROOTS` for insert only. The resolver, `retire` and `retire_device`
//! take only `ROOTS`; removed entries are dropped after unlock (a last release
//! may destroy a `VkBuffer`). No title callback runs under a lock.

use crate::{
    sched::renderer_banks::with_startup_g5_slices,
    startup_prim_rawview::{RootBacking, register_root_resolver},
    startup_row180_g5_slices::{BufferSlice, Class},
    startup_title_memory::read_title_memory,
    vk_buffers::OwnedBuffer,
    vk_device::with_startup_device,
};
use anyhow::{Result, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[path = "startup_prim_grid_row189.rs"]
mod row189;

const SHIFT: usize = 0x10000;
const ALLOC_ENTRY: usize = 0x005D_0100;
static ROOT_VTABLE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTypedGridRootVtable"));
static AUX_VTABLE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable"));
/// Largest admitted native root (host-visible, persistently mapped).
pub(crate) const MAX_BYTES: u64 = 64 << 20;

pub(crate) const STOCK: u32 = 0;
/// The constructor returns null (entry thunk `xor eax,eax; ret`), the stock
/// result of `025D58D0` when it has no backing.
pub(crate) const NULL_ROOT: u32 = 1;
pub(crate) const STOP: u32 = 2;
/// Native root published: the guest RAX is the new record (spill + 0x40).
pub(crate) const ROOT: u32 = 3;

/// Return words (ELF) of the admitted `call 025D58D0` sites. Each root is only
/// viewed through `0135DB40` afterwards (p1 handoff r21; static walk in
/// `target/handoff-r22-p2.md`). Siblings extend this list only after the same
/// proof for their callers.
pub(crate) static ADMITTED_CALLS: std::sync::LazyLock<Vec<u32>> =
    std::sync::LazyLock::new(|| vec![
    // 02993F90 (six typed/raw roots, views 029941E3..0299441E)
    0x0299_41C3,
    0x0299_4295,
    0x0299_42F1,
    0x0299_434F,
    0x0299_43A7,
    0x0299_43FF,
    // 025D5540 / 025D57A0 / 025DAC70 (views 025D5616, 025D5890, 025DB757, 025DB79F)
    0x025D_55EA,
    0x025D_585E,
    0x025D_B717,
    // 029A17C0 (029A1F6B) and 03113D70 (031140A6): 16-byte seeded bank
    0x029A_1F70,
    (sv_core::sym!("PostgroupSitesWindowsAnchor100") as _),
    // r43-j3: `0532612E`, the `call 025D58D0` inside the closure thunk `053260E0` that
    // `02F3FB60` (initialized structured/typed bank ring) hands to `08541E80` once per lane
    // (`02F3FC6D lea rcx,[053260E0]`; the thunk has no other xref). Its arguments are the
    // closure fields written at `02F3FC32..69`: count, stride, kind byte, source span (null
    // for the menu callers 02992389/0386750F/025D373C/041D9EDE; 0394FFAC forwards its R8),
    // flags (8/0xFF/0x88), mode byte 1, tag 0x2D / [rbp+18], alt tag, prior 0 -- the same
    // contract as a direct call, so `Inputs::admitted` still decides shape and every refusal
    // replays stock. Callers claimed at their own call site never reach the thunk.
    // Static proof only (no witness): the first title run logs `grid root ...` per lane; any
    // later stop names the reader that bypassed `0135DB40`/`014CCAA0`.
    0x0532_612E,
    // r197: the row-180 primary UINT16 three-lane root (shell cell `0E4B53C8`) is created through
    // this same return: `025D1E02 call 02F3FB60(shell, mode 3, 0x3598, stride 2, kind 1, source 0;
    // flags 0x88, tag 0xFF, alt 0x39)`, so each of its three lanes is a 0x6B30-byte native root
    // (word +0x10 = 0x1C89, kind 0x39 = R16_UINT). Stock 08541E80 stores the lanes at shell+0/8/10
    // and mode 3 at +0x18; stock 0133E600 maps `+0x18` (this coherent mapping) for the CPU writers.
    // r43-j3: water/terrain-subtree direct callers under 0650C910 (r39-f3 walk, 14 sites in 5
    // functions with no site window and no entry owner). All have the grid-root shape: null source
    // (`xor ecx,ecx`), kind 1, stride 4, flags 0x88/0x90/0x98, mode 0, the previous cell value as
    // `prior` (0 on first creation, a nonzero prior replays stock), and the next instruction
    // sequence is `call 0135DB40` on the new root (checked by byte scan, tools/census/r43_j3_*).
    // 062C7830 (water view setup): 062C7A3C, 062C7B24; 0386C1F0: 0386C94A, 0386CCF0, 0386CDA6,
    // 0386CE04, 0386CE5C; 0386E5A0: 0386E735, 0386E785; 06154860: 06154F70, 06154FEB, 06155048;
    // 062C8020: 062C8410, 062C84A3. Static proof only.
    0x062C_7A3C,
    0x062C_7B24,
    0x0386_C94A,
    0x0386_CCF0,
    0x0386_CDA6,
    0x0386_CE04,
    0x0386_CE5C,
    0x0386_E735,
    0x0386_E785,
    0x0615_4F70,
    0x0615_4FEB,
    0x0615_5048,
    0x062C_8410,
    0x062C_84A3,
]);

struct RootBuffer {
    buffer: OwnedBuffer,
}

#[derive(Clone)]
struct Entry {
    store: RootBacking,
    /// Pooled G5 record: its slice (also `store.lease`) and the host address
    /// published at `+18h`. `None` for dedicated typed-grid roots.
    g5: Option<(Arc<BufferSlice>, usize)>,
    post_shell: Option<PostShell>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PostShell {
    ParticlePrerender,
    Row189Grid,
    WaterGrid, // w2-08
}

struct RootRegistry {
    entries: BTreeMap<(usize, usize), Entry>,
    // Pooled records whose backing was dropped while the engine record lives on.
    retired_g5: std::collections::BTreeSet<(usize, usize)>,
}

static ROOTS: Mutex<RootRegistry> = Mutex::new(RootRegistry {
    entries: BTreeMap::new(),
    retired_g5: std::collections::BTreeSet::new(),
});
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Constructor inputs decoded from the typed-grid entry spill (same layout as
/// `startup_prim_typedgrid::Spill`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Inputs {
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) kind: u32,
    pub(crate) source: usize,
    pub(crate) flags: u32,
    pub(crate) mode: u32,
    pub(crate) tag: u8,
    pub(crate) alt_tag: u8,
    pub(crate) prior: usize,
}

impl Inputs {
    unsafe fn from_spill(spill: *const u8) -> Self {
        let word = |offset: usize| unsafe { spill.add(offset).cast::<usize>().read_unaligned() };
        Self {
            count: word(0x20) as u32,
            stride: word(0x28) as u32,
            kind: word(0x30) as u32,
            source: word(0x38),
            flags: word(0x18) as u32,
            mode: word(0x10) as u32,
            tag: word(0xd8) as u8,
            alt_tag: word(0xe0) as u8,
            prior: word(0xe8),
        }
    }

    /// `025D5B20`: 32-bit `stride & 0xFFF` x `count`; zero returns null.
    pub(crate) fn bytes(&self) -> Option<u64> {
        let wide = u64::from(self.count) * u64::from(self.stride & 0xfff);
        (wide != 0 && wide <= u64::from(u32::MAX) && wide <= MAX_BYTES).then_some(wide)
    }

    pub(crate) fn admitted(&self) -> bool {
        self.prior == 0 && self.flags <= 0xffff && self.bytes().is_some()
    }

    /// Initial contents from the stock source span `{ptr, len, borrowed}`
    /// (`025D5A67..025D5BA4`): a borrowed (`+0x10 != 0`) or oversized span is
    /// left to stock; a null pointer or zero length copies nothing.
    fn seed(&self) -> Result<Option<Vec<u8>>> {
        if self.source == 0 {
            return Ok(Some(Vec::new()));
        }
        let mut span = [0u8; 0x18];
        read_title_memory(self.source as *const u8, &mut span)?;
        let word = |at: usize| u64::from_le_bytes(span[at..at + 8].try_into().unwrap());
        let (pointer, len, borrowed) = (word(0), word(8), word(0x10));
        let bytes = self.bytes().unwrap_or(0);
        if borrowed != 0 || len > bytes {
            return Ok(None);
        }
        if pointer == 0 || len == 0 {
            return Ok(Some(Vec::new()));
        }
        let mut data = vec![0u8; len as usize];
        read_title_memory(pointer as *const u8, &mut data)?;
        Ok(Some(data))
    }

    /// Record size passed to the engine allocator (`025D5968..025D5971`).
    pub(crate) fn record_bytes(&self) -> usize {
        0x40 | ((self.flags as usize & 8) << 2)
    }

    fn effective_tag(&self) -> u8 {
        if self.tag == 0xff { self.alt_tag } else { self.tag }
    }
}

/// The 0x40/0x60-byte engine record the stock constructor leaves for a
/// no-source root without the console half (see module docs).
pub(crate) fn root_record(
    record: usize,
    root_vtable: usize,
    aux_vtable: usize,
    inputs: &Inputs,
    host: usize,
) -> Vec<u8> {
    let mut r = vec![0u8; inputs.record_bytes()];
    r[0..8].copy_from_slice(&(root_vtable as u64).to_le_bytes());
    r[8..12].copy_from_slice(&inputs.count.to_le_bytes());
    r[0xc..0xe].copy_from_slice(&((inputs.stride & 0xfff) as u16).to_le_bytes());
    r[0xe..0x10].copy_from_slice(&((inputs.flags | 0x80) as u16).to_le_bytes());
    let word = (u16::from(inputs.effective_tag() & 0x3f) << 7)
        | (((inputs.mode << 3) & 0x18) as u16)
        | ((inputs.kind & 3) as u16);
    r[0x10..0x12].copy_from_slice(&word.to_le_bytes());
    // +0x12 registry id stays 0; +0x14 = 0; flag 4 (owning data) stays clear.
    r[0x18..0x20].copy_from_slice(&(host as u64).to_le_bytes());
    if inputs.flags & 8 != 0 {
        r[0x28..0x30].copy_from_slice(&((record + 0x40) as u64).to_le_bytes());
        r[0x40..0x48].copy_from_slice(&(aux_vtable as u64).to_le_bytes());
        r[0x48..0x50].copy_from_slice(&(record as u64).to_le_bytes());
        r[0x50..0x52].copy_from_slice(&0x14u16.to_le_bytes());
        r[0x52..0x56].copy_from_slice(&u32::MAX.to_le_bytes());
        r[0x56..0x58].copy_from_slice(&u16::MAX.to_le_bytes());
        // aux +0x18 descriptor slot stays null: the pool pop is the console half.
    }
    r
}

fn exhaustion(error: &anyhow::Error) -> bool {
    matches!(
        error.root_cause().downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// Host-visible zeroed buffer with a persistent mapping; `Ok(None)` on Vulkan
/// exhaustion (stock then runs its own failure handling with no writes).
fn create_store(bytes: u64, indirect: bool) -> Result<Option<(Arc<RootBuffer>, usize)>> {
    let made = with_startup_device(|instance, physical, device| {
        // SAFETY: the pool lock keeps the device live; nothing else references the new buffer.
        unsafe {
            let memory = instance.get_physical_device_memory_properties(physical);
            let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER
                | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                | vk::BufferUsageFlags::TRANSFER_SRC
                | vk::BufferUsageFlags::TRANSFER_DST;
            if indirect {
                usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
            }
            let mut buffer = OwnedBuffer::allocate(
                device,
                &memory,
                bytes,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            buffer.zero()?;
            let host = buffer.map_coherent()? as usize;
            let store = Arc::new(RootBuffer { buffer });
            // Typed sampled views (`startup_grid_sampled`) bind this buffer as a texel buffer.
            let owner: std::sync::Weak<dyn Send + Sync> = {
                let shared: Arc<dyn Send + Sync> = store.clone();
                Arc::downgrade(&shared)
            };
            crate::startup_texel_views::mark_texel_capable(store.buffer.handle(), owner);
            Ok((store, host))
        }
    });
    match made {
        Ok(pair) => Ok(Some(pair)),
        Err(error) if exhaustion(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Names every `025D58D0` caller that reaches the shared owner without an admission, once per return
/// word. The stock constructor then runs: its console half (legacy descriptor pool, registry entry)
/// is not served by a native buffer. Row 189 stage callers (r37 d3 census) were never executed by the
/// stock menu run, so any line here is a first-use witness of an unlowered producer. Cold path only:
/// one lock and one line per distinct return, never per frame.
fn note_unadmitted_caller(return_elf: u32) {
    static SEEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.contains(&return_elf) {
        return;
    }
    seen.push(return_elf);
    drop(seen);
    // r46-m1: the attach pass `attach_ps5_return_words` gives every relocated stock `call; jmp back` its
    // original ELF return word, so a return outside the ELF text (>= 08F6A000) is a thunk that keeps
    // working after the call; name it as such instead of as an engine caller.
    let origin = if return_elf >= 0x08F6_A000 { " (installer thunk return, not an ELF site)" } else { "" };
    eprintln!(
        "SkylineVice grid root: unadmitted 025D58D0 caller, return {return_elf:#010x}{origin}; stock constructor replayed"
    );
}

/// Typed-grid entry fallback for `site == 025D58D0` when no direct/indirect
/// pair rule matched. Returns `STOCK`, `ROOT` (record written to spill+0x40) or `STOP`.
///
/// # Safety
/// `spill` is the live `_SAVE` spill of the hooked prologue; `image` is the PE base.
pub(crate) unsafe fn admit(image: usize, return_elf: u32, spill: *const u8) -> u32 {
    if !ADMITTED_CALLS.contains(&return_elf) {
        // The post-shell owner must replay the original prologue before
        // taking its own cut; do not report those direct rows as uncovered.
        if prerender_shape(return_elf, None).is_none() {
            note_unadmitted_caller(return_elf);
        }
        return STOCK;
    }
    let inputs = unsafe { Inputs::from_spill(spill) };
    if !inputs.admitted() {
        return STOCK;
    }
    match unsafe { publish(image, return_elf, &inputs, spill) } {
        Ok(code) => code,
        Err(error) => {
            eprintln!("SkylineVice grid root owner stopped at return {return_elf:#x}: {error:#}");
            STOP
        }
    }
}

/// Return word of the `call 025D58D0` in the bank-ring lane thunk `053260E0`.
pub(crate) const BANK_RING_LANE_RETURN: u32 = 0x0532_612E;

/// What one publication produced.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Made {
    Record(usize),
    /// Borrowed/oversized source span or an engine record allocation failure:
    /// nothing was published; stock keeps the constructor.
    Stock,
    /// Vulkan exhaustion (out of host/device memory, too many objects).
    Exhausted,
}

/// What `admit` answers when Vulkan cannot back an admitted root. A bank-ring
/// lane (`053260E0`) returns the constructor's own null result: `08541E80`
/// destroys the lanes it built and returns 0, `02F3FB60` returns AL = 0 and
/// its caller takes its own failure path. Replaying the stock constructor
/// there would pop the legacy descriptor pool (flags & 8), the console half.
/// Other admitted sites keep their existing stock replay.
fn exhausted_status(return_elf: u32) -> u32 {
    if return_elf == BANK_RING_LANE_RETURN { NULL_ROOT } else { STOCK }
}

unsafe fn publish(image: usize, return_elf: u32, inputs: &Inputs, spill: *const u8) -> Result<u32> {
    let record = match unsafe { publish_record_with(image, inputs, false) }? {
        Made::Record(record) => record,
        Made::Stock => return Ok(STOCK),
        Made::Exhausted => {
            eprintln!(
                "SkylineVice grid root at return {return_elf:#010x}: Vulkan exhaustion for {:#x} bytes",
                inputs.bytes().unwrap_or(0)
            );
            return Ok(exhausted_status(return_elf));
        }
    };
    // The thunk restores RAX from here: the stock constructor's return value.
    unsafe { spill.add(0x40).cast_mut().cast::<usize>().write_unaligned(record) };
    Ok(ROOT)
}

/// Publish a G5 readback record with a coherent slice, not standalone memory.
/// Safety: `image` is the live PE base, as in `publish_record_with`.
pub(crate) unsafe fn publish_g5_record(image: usize, inputs: &Inputs) -> Result<Option<usize>> {
    Ok(match unsafe { publish_record_with(image, inputs, true) }? {
        Made::Record(record) => Some(record),
        Made::Stock | Made::Exhausted => None,
    })
}

/// Builds and registers one native root record for `inputs` (the constructor
/// arguments of a `025D58D0` call) and returns the engine record, which the
/// caller publishes as the constructor's RAX. `Made::Stock`: a borrowed/oversized
/// source span or an engine allocation failure; `Made::Exhausted`: Vulkan
/// exhaustion. In both cases nothing was published or registered. The
/// typed-grid fallback (`pooled == false`) keeps its dedicated backing; the G5
/// readback cuts use the same record publication with a pooled backing.
///
/// Lock order: renderer pool only inside `create_store`, the engine allocator
/// with no lock held, `ROOTS` for the insert. Callers must hold neither the
/// renderer pool nor any lock the engine allocator could take.
///
/// # Safety
/// `image` is the live PE base.
unsafe fn publish_record_with(image: usize, inputs: &Inputs, pooled: bool) -> Result<Made> {
    ensure!(inputs.admitted(), "grid root inputs outside the native shape");
    let bytes = inputs.bytes().expect("checked by admitted()");
    let Some(seed) = inputs.seed()? else {
        return Ok(Made::Stock);
    };
    register_root_resolver(resolve_root)?;
    if pooled {
        crate::startup_ctx_interface::water_readback::register_record_mapping(g5_record_mapping)?;
    }
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let (store, host, g5) = if pooled {
        let Some(slice) = with_startup_g5_slices(|instance, physical, device, pool| {
            pool.allocate(instance, physical, device, Class::HostRecord, bytes, &seed)
        })? else { return Ok(Made::Exhausted) };
        let slice: Arc<BufferSlice> = Arc::new(slice);
        let binding = slice.binding();
        // A record's `+18h` must be a coherent persistent mapping (the stock copy
        // `028465E7..028465EE` and CPU writers have no flush/invalidate).
        let Some((host, true)) = slice.host_mapping() else {
            anyhow::bail!("G5 record slice is not a live HOST_COHERENT mapping");
        };
        ensure!(
            binding.buffer != vk::Buffer::null() && binding.range == bytes,
            "G5 record slice {:?}+{:#x} covers {:#x} bytes, expected {bytes:#x}",
            binding.buffer,
            binding.offset,
            binding.range
        );
        let lease: Arc<dyn Send + Sync> = slice.clone();
        (
            RootBacking { buffer: binding.buffer, base: binding.offset, size: binding.range, generation, lease },
            host,
            Some((slice, host)),
        )
    } else {
        let Some((store, host)) = create_store(bytes, false)? else { return Ok(Made::Exhausted) };
        // SAFETY: dedicated coherent mapping has not been published; seed fits.
        unsafe { std::ptr::copy_nonoverlapping(seed.as_ptr(), host as *mut u8, seed.len()) };
        (RootBacking { buffer: store.buffer.handle(), base: 0, size: bytes, generation, lease: store }, host, None)
    };
    // Engine allocator `005D0100(size, align)` (SysV), no lock held.
    let allocate: unsafe extern "sysv64" fn(usize, usize) -> usize =
        unsafe { std::mem::transmute(image + SHIFT + ALLOC_ENTRY) };
    let record = unsafe { allocate(inputs.record_bytes(), 8) };
    if record == 0 {
        return Ok(Made::Stock); // the buffer drops here; nothing was published or written
    }
    let bytes_of_record = root_record(
        record,
        image + SHIFT + (*ROOT_VTABLE_ELF),
        image + SHIFT + (*AUX_VTABLE_ELF),
        inputs,
        host,
    );
    // SAFETY: fresh engine allocation of exactly `record_bytes()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(bytes_of_record.as_ptr(), record as *mut u8, bytes_of_record.len()) };
    {
        let mut roots = ROOTS
            .lock()
            .map_err(|_| anyhow::anyhow!("grid root registry poisoned"))?;
        ensure!(
            !roots.entries.contains_key(&(image, record)),
            "engine reused a live native grid root record"
        );
        roots.entries.insert(
            (image, record),
            Entry { store, g5, post_shell: None },
        );
        // A reused engine address is a new record, not a retired G5 record.
        roots.retired_g5.remove(&(image, record));
    }
    Ok(Made::Record(record))
}

// `025D5B20` owns the backing after the original constructor has destroyed
// `prior`, allocated/initialized the shell and assigned the state-block ID.
// This also keeps the raw alias call, its reuse, range clamp and stores stock.
pub(crate) const PRERENDER_STORE: u32 = sv_prim::startup_prim_typedgrid::GRID_PRERENDER_STORE;
const PRERENDER_READY: u32 = 1;
const PRERENDER_ALLOC_FAILED: u32 = 3;
const PRERENDER_VIEW_REJECTED: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PrerenderShape { count: Option<u32>, stride: u32, flags: u16, tag: u16 }

impl PrerenderShape {
    fn matches(self, count: u32, stride: u32, flags: u16, kind_word: u16) -> bool {
        count != 0 && self.count.is_none_or(|fixed| fixed == count)
            && self.stride == stride && self.flags == flags && kind_word == (self.tag << 7) | 1
    }
}

fn prerender_shape(ret: u32, outer: Option<u32>) -> Option<PrerenderShape> {
    let (count, stride, flags, tag) = match ret {
        0x029a_2c50 | 0x029a_2cb6 | 0x029a_2d0e => (Some(8), 4, 0x88, 0x2a),
        0x029a_2d66 => (Some(0x600), 4, 0x88, 0x2a),
        0x029a_2dc4 => (Some(0x600), 8, 0x88, 0x2d),
        0x029a_2e1c => (Some(0x200), 12, 0x88, 0x2d),
        0x029a_2eae => (Some(0x1000), 4, 0x90, 0x27),
        0x029a_2f06 => (Some(8), 4, 0x90, 0x27),
        0x029a_2f5e => (Some(0x3000), 4, 0x90, 0x27),
        // s5misc: mode-2 named scene grids (03C55780) and visibility grid
        // (0394C8C0). The common post-shell cut keeps prior release, the ID,
        // and the live +18h mapping. Effective tag below is the stock FF
        // fallback to the second tag, not the literal first tag byte.
        // Each adjacent 0135DB40 call passes {0, UINT_MAX, 0} and the prior
        // view; it is owned by physical root identity, not a second return gate.
        0x03c5_5afe => (None, 0x44, 0x88, 0x2d), // alias return 0x03c5_5b33
        0x03c5_5c0c => (None, 4, 0x88, 0x2a),    // alias return 0x03c5_5c41
        0x03c5_5c7f => (Some(0x21), 4, 0x88, 0x2a), // alias return 0x03c5_5caa
        0x03c5_5ce9 => (None, 4, 0x88, 0x2a),    // alias return 0x03c5_5d14
        0x03c5_5d52 => (Some(1), 4, 0x88, 0x2a), // alias return 0x03c5_5d7d
        0x03c5_5dbc => (None, 4, 0x88, 0x2a),    // alias return 0x03c5_5de7
        0x03c5_5e25 => (Some(1), 4, 0x88, 0x2a), // alias return 0x03c5_5e50
        0x03c5_5e8e => (Some(8), 4, 0x90, 0x2a), // alias return 0x03c5_5eb9
        0x03c5_5ef7 => (Some(8), 4, 0x90, 0x2a), // alias return 0x03c5_5f22
        0x03c5_5f5c => (Some(4), 4, 0x90, 0x2a), // alias return 0x03c5_5f87
        0x03c5_5fbb => (Some(5), 4, 0x90, 0x27), // alias return 0x03c5_5fe6
        0x03c5_601e => (Some(0x20000), 0x10, 0x88, 2), // alias return 0x03c5_6049
        0x03c5_6087 => (Some(1), 4, 0x88, 0x2a), // alias return 0x03c5_60b2
        0x03c5_60f0 => (Some(0x20000), 4, 0x88, 0x2a), // alias return 0x03c5_611b
        0x03c5_6153 => (Some(1), 4, 0x88, 0x2a), // alias return 0x03c5_617e
        0x0394_cc22 => (Some(0x300), 0x10, 0x88, 0x2d), // alias return 0x0394_cc58
        0x025d_56a2 | 0x025d_56fd | 0x025d_574b => {
            let count = match outer? {
                0x029a_2fa3 => None, // renderer context +0x29530
                0x029a_2fb4 => Some(0xc800),
                _ => return None,
            };
            (count, 8, 0x88, 0x2d)
        }
        _ => return None,
    };
    Some(PrerenderShape { count, stride, flags, tag })
}

/// r62-s8c0: the eleven direct `025D58D0` calls of the row-189 volume bank `064149E0`
/// (`BuildVolumeTextureAndGridResourceBank`, called by stage `03C589F0` at 03C58CE0 and on rebuild by
/// 06419A65). Every call is the no-source lane (`xor ecx,ecx`), kind 1, mode 0 (`xor r9d,r9d`), prior =
/// the root cell's previous value, and is followed by exactly one `0135DB40` full-range raw alias
/// (`{0, UINT_MAX, 0}`, prior = the alias cell). Flags 0x88 roots also carry the embedded sampled aux at
/// `+0x40` that the stock constructor fills through `014CA270` (the r61grid first stop, INT41 `014CA5DB`
/// via `025D5AF2` <- `06415828`). Keyed by the exact return word; effective tag = stack tag, or the alt
/// tag when the stack tag is 0xFF. Root cell / alias cell per return:
/// 06415828 BE45580/BE45588, 06416511 BE456C8/BE456D0, 06416581 BE456D8/BE456E0,
/// 06417053 BE45808/BE45810, 064170CE BE45818/BE45820, 06417FA0 BE45960/BE45968,
/// 06418006 BE45970/BE45978, 064180BB BE45980/BE45988, 0641811D BE45990/BE45998,
/// 06418182 BE459A0/BE459A8, 064181D9 BE459B0/BE459B8. Release: `06420840` (loads, destroys, zeroes).
/// Dynamic counts (064170CE: `2*x*y` of the eighth-resolution grid at 06417094..064170A1;
/// 064180BB..064181D9: `ebx` from 06418064..0641807C, 0x20 when `[BE458E0]` is null) are not clamped:
/// zero replays the stock null path and an extent above `MAX_BYTES` stops.

// ---------------------------------------------------------------- w2-08
// WaterGridRoots_06154860 loads old root cells +2B1B0/+C8/+D8. The entry
// owner keeps cold calls; stock reaches this cut when a prior root is set.
// Keep the 025D58D0 prior release (025D594E -> 0330C590) and stock shell.
// This shared 025D5B20 cut replaces only backing allocation / the embedded
// view. The following 0135DB40 calls resolve the new backing by root identity.
fn water_grid_shape(ret: u32) -> Option<PrerenderShape> {
    let (count, stride, flags, tag) = match ret {
        0x0615_4F70 => (Some(1), 4, 0x88, 0x2a),
        0x0615_4FEB => (None, 16, 0x88, 0x2d),
        0x0615_5048 => (Some(8), 4, 0x90, 0x27),
        // ---- w2-15: 062C8020 WaterGridRoots (0386E390 tail call) ----
        // 3*W*H and 3*(W+H+1) R32 grids (tags FF/2A), null source, prior = [obj+258h]/[obj+270h].
        // Prior 0 stays with ADMITTED_CALLS (whole-constructor arm); a rebuild with a prior replays
        // the stock constructor (prior released at 025D594E -> 0330C590) and lands at this cut.
        0x062C_8410 | 0x062C_84A3 => (None, 4, 0x88, 0x2a),
        // ---- end w2-15 ----
        _ => return None,
    };
    Some(PrerenderShape { count, stride, flags, tag })
}

fn title_word(addr: usize) -> Result<usize> {
    let mut bytes = [0; 8];
    read_title_memory(addr as *const u8, &mut bytes)?;
    Ok(usize::from_le_bytes(bytes))
}

pub(crate) fn prerender_store(image: usize, frame: usize, record: usize) -> u32 {
    let result = (|| -> Result<u32> {
        let elf = |address: usize| address.checked_sub(image + SHIFT).and_then(|v| u32::try_from(v).ok());
        let Some(ret) = elf(title_word(frame + 8)?) else { return Ok(STOCK) };
        let outer = if matches!(ret, 0x025d_56a2 | 0x025d_56fd | 0x025d_574b)
            || row189::uses_outer(ret)
        {
            elf(row189::outer_pc(frame)?)
        } else {
            None
        };
        let (shape, seed_policy, owner) = if let Some(shape) = prerender_shape(ret, outer) {
            (shape, row189::Seed::Null, PostShell::ParticlePrerender)
        } else if let Some((shape, seed)) = row189::shape(ret, outer) {
            (shape, seed, PostShell::Row189Grid)
        } else if let Some(shape) = water_grid_shape(ret) {
            (shape, row189::Seed::Null, PostShell::WaterGrid)
        } else {
            return Ok(STOCK);
        };
        let source = title_word(frame - 0x50)?;
        if seed_policy == row189::Seed::Null && source != 0 {
            return Ok(STOCK);
        }
        let mut header = [0u8; 0x40];
        read_title_memory(record as *const u8, &mut header)?;
        let q = |at: usize| usize::from_le_bytes(header[at..at + 8].try_into().unwrap());
        let w = |at: usize| u16::from_le_bytes(header[at..at + 2].try_into().unwrap());
        let count = u32::from_le_bytes(header[8..12].try_into().unwrap());
        let stride = u32::from(w(0xc)) & 0xfff;
        if count == 0 { return Ok(STOCK) } // stock product-zero branch
        ensure!(q(0) == image + SHIFT + (*ROOT_VTABLE_ELF) && q(0x18) == 0
            && w(0x10) & row189::MODE_BITS == row189::mode(ret) << 3
            && shape.matches(count, stride, w(0xe), w(0x10) & !row189::MODE_BITS),
            "unexpected post-shell root recipe at {ret:#x}");
        let bytes = u64::from(count) * u64::from(stride);
        // Preserve the original product-zero path (even if its 32-bit IMUL wrapped).
        if matches!(owner, PostShell::Row189Grid | PostShell::WaterGrid) && bytes as u32 == 0 {
            return Ok(STOCK);
        }
        ensure!(bytes <= MAX_BYTES, "post-shell grid root {ret:#x} byte extent {bytes:#x}");
        let Some(seed) = row189::seed_pointer(seed_policy, source, bytes)? else {
            return Ok(STOCK);
        };
        let aux = q(0x28);
        ensure!(aux == if shape.flags & 8 == 0 { 0 } else { record + 0x40 }, "unexpected embedded post-shell view");
        register_root_resolver(resolve_root)?;
        // 02F93C29/02F93E6E (offset 0/0x20) and the sibling's 02F946D8/02F94929
        // sequences consume these two 16-dword grids as indirect arguments.
        let indirect = matches!(ret, 0x03C6_7769 | 0x03C6_77C5);
        let Some((store, host)) = create_store(bytes, indirect)? else {
            // Preserve the allocator/diagnostic route for the new admissions.
            return Ok(if owner == PostShell::Row189Grid { STOCK } else { PRERENDER_ALLOC_FAILED });
        };
        // SAFETY: this is our fresh mapping covering exactly the checked extent.
        unsafe { row189::copy_seed(host, seed, bytes)? };
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        let store = RootBacking { buffer: store.buffer.handle(), base: 0, size: bytes, generation, lease: store };
        {
            let mut roots = ROOTS.lock().map_err(|_| anyhow::anyhow!("grid root registry poisoned"))?;
            ensure!(!roots.entries.contains_key(&(image, record)), "post-shell cut reused a live root record");
            roots.entries.insert((image, record), Entry { store, g5: None, post_shell: Some(owner) });
            roots.retired_g5.remove(&(image, record));
        }
        // This is the fresh stock shell before RAX publication. Leave the host
        // ownership bit clear; stock destruction must never free the Vk mapping.
        // The stock constructor populated the embedded header except its root link.
        unsafe {
            ((record + 0x18) as *mut usize).write(host);
            if aux != 0 { ((aux + 8) as *mut usize).write(record); }
        }
        if aux != 0 {
            // Both allocation lanes supply {0, count, 0} after the full-range clamp.
            let recipe = [0, count, 0];
            match unsafe { crate::startup_grid_sampled::bind(image, aux, record, recipe.as_ptr()) } {
                crate::startup_grid_sampled::NATIVE => {},
                // Stock keeps the allocated root on embedded-view validation
                // failure and takes its original assertion at 025D5BBF.
                crate::startup_grid_sampled::STOCK => return Ok(PRERENDER_VIEW_REJECTED),
                _ => {
                    retire_post_shell(image, record);
                    unsafe {
                        ((record + 0x18) as *mut usize).write(0);
                        ((aux + 8) as *mut usize).write(0);
                    }
                    anyhow::bail!("embedded post-shell view failed at {ret:#x}");
                }
            }
        }
        if owner == PostShell::Row189Grid {
            // Cold: mode-2 stage init and the 06419A65 rebuild only.
            eprintln!("SkylineVice row-189 grid root {ret:#010x} record {record:#x} bytes {bytes:#x} aux {}", aux != 0);
        }
        Ok(PRERENDER_READY)
    })();
    result.unwrap_or_else(|error| {
        eprintln!("SkylineVice post-shell grid store: {error:#}");
        STOP
    })
}

/// `00C95770` inlines the outer typed-root destruction when vtable slot 1 is
/// `002F0BE0` (`00C957C8..00C957D6`), so the `002F0BE0` destroy hook never runs
/// on that path; it still calls `002F2630`, where the texfamily cut observes the
/// release without changing the stock destructor. Retire every registered root
/// here (post-shell, whole-constructor and pooled alike): bank-ring lanes
/// (`0532612E`) are destroyed only through `00C95770` (`02F3FB60` prior lanes,
/// e.g. the row-180 primary UINT16 teardown at `064DFBF3/C08/C1E`). Objects
/// that are not in the registry replay unchanged.
pub(crate) fn retire_post_shell(image: usize, root: usize) {
    let owned = ROOTS.lock().unwrap_or_else(|e| e.into_inner())
        .entries.contains_key(&(image, root));
    if owned { retire(image, root); }
}

/// Raw-view owner root resolver: the native buffer behind a live admitted root.
pub(crate) fn resolve_root(image: usize, root: usize) -> Option<RootBacking> {
    resolve_root_impl(image, root, false)
}

pub(crate) fn resolve_g5_root(image: usize, root: usize) -> Option<RootBacking> {
    resolve_root_impl(image, root, true)
}

// Exact row-189 identity, not merely a buffer from a generic root resolver.
pub(crate) fn resolve_prerender_root(image: usize, root: usize) -> Option<RootBacking> {
    let entry = live_entry(image, root)?;
    (entry.post_shell == Some(PostShell::ParticlePrerender)).then_some(entry.store)
}

fn resolve_root_impl(image: usize, root: usize, g5_only: bool) -> Option<RootBacking> {
    let entry = live_entry(image, root)?;
    if g5_only && entry.g5.is_none() {
        return None;
    }
    Some(entry.store)
}

/// The registry entry of a live record (one `ROOTS` snapshot).
fn live_entry(image: usize, root: usize) -> Option<Entry> {
    let entry = ROOTS.lock().ok()?.entries.get(&(image, root)).cloned()?;
    // A freed record whose destroy hook did not run must not resolve.
    let mut vtable = [0u8; 8];
    read_title_memory(root as *const u8, &mut vtable).ok()?;
    if usize::from_le_bytes(vtable) != image + SHIFT + (*ROOT_VTABLE_ELF) {
        return None;
    }
    Some(entry)
}

/// G5 record mapping provider (module docs). `None`: not a live pooled record, or its
/// slab was taken by renderer retirement (no live mapping), or the live mapping is no
/// longer the address published at `+18h`. The consumer still checks every field against
/// `resolve_root` and the engine record.
pub(crate) fn g5_record_mapping(
    image: usize,
    root: usize,
) -> Option<crate::startup_ctx_interface::water_readback::RecordMapping> {
    let entry = live_entry(image, root)?;
    let (slice, published) = entry.g5?;
    let (host, coherent) = slice.host_mapping()?;
    let binding = slice.binding();
    if host != published
        || binding.buffer == vk::Buffer::null()
        || binding.buffer != entry.store.buffer
        || binding.offset != entry.store.base
    {
        return None;
    }
    Some(crate::startup_ctx_interface::water_readback::RecordMapping {
        buffer: entry.store.buffer,
        base: entry.store.base,
        size: entry.store.size,
        generation: entry.store.generation,
        host,
        coherent,
        lease: entry.store.lease,
    })
}

/// A pooled record whose backing was retired with its renderer device while the engine
/// record (and its dangling `+18h`) lives on. Readers must not treat it as stock.
pub(crate) fn retired_g5_record(image: usize, root: usize) -> bool {
    ROOTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retired_g5
        .contains(&(image, root))
}

/// Root destruction: drop the registry lease (frame leases persist).
pub(crate) fn retire(image: usize, root: usize) -> bool {
    crate::startup_row180_c08_triple::retire_root(image, root);
    // No locks are nested. The recording holds separate binding leases through its fence.
    crate::startup_grid_sampled::retire_root(image, root);
    let removed = {
        let mut roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        roots.retired_g5.remove(&(image, root));
        roots.entries.remove(&(image, root))
    };
    if removed.as_ref().is_some_and(|entry| entry.post_shell.is_some()) {
        crate::startup_prim_rawview::forget_root(image, root);
    }
    removed.is_some() // dropped here, outside the lock
}

/// Device teardown: after frames drain, before the device is destroyed. Pooled records
/// stay tombstoned ([`retired_g5_record`]) until the engine destroys or reuses them.
pub(crate) fn retire_device() -> bool {
    let drained = {
        let mut roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        let drained = std::mem::take(&mut roots.entries);
        roots.retired_g5.extend(
            drained.iter().filter(|(_, entry)| entry.g5.is_some()).map(|(key, _)| *key),
        );
        drained
    };
    !drained.is_empty() // entries and slice leases drop after unlocking
}

/// Exact-root destroy hook at `002F0BE0` (`op` 0) / `0330C590` (via the seeded
/// uniform export); returns 0 so stock destruction always continues.
///
/// # Safety
/// `image` is the live PE base; `root` is the destroyed engine record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_grid_root_retire(image: usize, root: usize) -> u32 {
    if image != 0 && root != 0 {
        retire(image, root);
    }
    STOCK
}

// ---------------------------------------------------------------- w2-08
#[cfg(test)]
mod w2_08_tests {
    use super::*;

    #[test]
    fn water_keeps_cold_admission_and_accepts_rebuild_shapes() {
        // (root return, raw alias return, count, stride, flags, effective tag)
        for (root, alias, count, stride, flags, tag) in [
            (0x0615_4F70, 0x0615_4F9E, Some(1), 4, 0x88, 0x2a),
            (0x0615_4FEB, 0x0615_5013, None, 16, 0x88, 0x2d),
            (0x0615_5048, 0x0615_506D, Some(8), 4, 0x90, 0x27),
        ] {
            let shape = water_grid_shape(root).unwrap_or_else(|| panic!("missing {root:08X}"));
            assert_eq!(shape, PrerenderShape { count, stride, flags, tag });
            assert!(shape.matches(count.unwrap_or(3), stride, flags, (tag << 7) | 1));
            assert!(!shape.matches(0, stride, flags, (tag << 7) | 1));
            assert!(!shape.matches(count.unwrap_or(3), stride, flags ^ 8, (tag << 7) | 1));
            assert!(ADMITTED_CALLS.contains(&root), "retain the already-owned cold lane");
            assert!(water_grid_shape(alias).is_none(), "an alias is not a root");
        }
        assert!(water_grid_shape(0x0615_4F71).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(flags: u32) -> Inputs {
        Inputs {
            count: 16,
            stride: 4,
            kind: 1,
            source: 0,
            flags,
            mode: 0,
            tag: 0xff,
            alt_tag: 0x2a,
            prior: 0,
        }
    }

    #[test]
    fn record_matches_the_stock_stores() {
        // 025D58D0 for count 0x2000, stride 8, kind 2, mode 2, flags 0x88, tag 0x2D
        // is the C08 root: flags word 0x1692, options 0x88, aux at +0x40.
        let c08 = Inputs {
            count: 0x2000,
            stride: 8,
            kind: 2,
            mode: 2,
            tag: 0x2d,
            alt_tag: 0,
            ..inputs(0x88)
        };
        let r = root_record(0x1000, 0x7000, 0x8000, &c08, 0x9000);
        assert_eq!(r.len(), 0x60);
        assert_eq!(u16::from_le_bytes([r[0x10], r[0x11]]), 0x1692);
        assert_eq!(u16::from_le_bytes([r[0xe], r[0xf]]), 0x88);
        assert_eq!(u64::from_le_bytes(r[0x28..0x30].try_into().unwrap()), 0x1040);
        assert_eq!(&r[0x12..0x14], &[0, 0]);
        assert_eq!(u64::from_le_bytes(r[0x18..0x20].try_into().unwrap()), 0x9000);
        // Alt tag is used when the primary tag byte is 0xFF; no aux without flag 8.
        let plain = root_record(0x1000, 0x7000, 0x8000, &inputs(0x10), 0x9000);
        assert_eq!(plain.len(), 0x40);
        assert_eq!(u16::from_le_bytes([plain[0x10], plain[0x11]]), (0x2a << 7) | 1);
        assert_eq!(u16::from_le_bytes([plain[0xe], plain[0xf]]), 0x90);
    }

    #[test]
    fn s5misc_post_shell_shapes_keep_stock_count_and_format() {
        let scene = prerender_shape(0x03c5_5afe, None).unwrap();
        assert!(scene.matches(1, 0x44, 0x88, (0x2d << 7) | 1));
        assert!(!scene.matches(0, 0x44, 0x88, (0x2d << 7) | 1));
        let raw = prerender_shape(0x03c5_5fbb, None).unwrap();
        assert!(raw.matches(5, 4, 0x90, (0x27 << 7) | 1));
        assert!(!raw.matches(5, 4, 0x88, (0x27 << 7) | 1));
        let visibility = prerender_shape(0x0394_cc22, None).unwrap();
        assert!(visibility.matches(0x300, 0x10, 0x88, (0x2d << 7) | 1));
        assert!(!visibility.matches(0x301, 0x10, 0x88, (0x2d << 7) | 1));
        assert!(prerender_shape(0x0394_cc23, None).is_none());
    }

    #[test]
    fn admission_shape() {
        assert!(inputs(0x88).admitted());
        assert!(!Inputs { prior: 8, ..inputs(0x88) }.admitted());
        assert!(!Inputs { count: 0, ..inputs(0x88) }.admitted());
        assert!(!Inputs { count: u32::MAX, stride: 0xfff, ..inputs(0x88) }.admitted());
        assert!(!Inputs { count: 1 << 25, stride: 4, ..inputs(0x88) }.admitted());
        assert!(!inputs(0x1_0000).admitted());
        assert_eq!(inputs(0x88).record_bytes(), 0x60);
        assert_eq!(inputs(0x90).record_bytes(), 0x40);
    }

    #[test]
    fn row189_prerender_owner_checks_every_sibling_and_shared_parent() {
        let direct = [
            (0x029a_2c50, 8, 4, 0x88, 0x2a),
            (0x029a_2cb6, 8, 4, 0x88, 0x2a),
            (0x029a_2d0e, 8, 4, 0x88, 0x2a),
            (0x029a_2d66, 0x600, 4, 0x88, 0x2a),
            (0x029a_2dc4, 0x600, 8, 0x88, 0x2d),
            (0x029a_2e1c, 0x200, 12, 0x88, 0x2d),
            (0x029a_2eae, 0x1000, 4, 0x90, 0x27),
            (0x029a_2f06, 8, 4, 0x90, 0x27),
            (0x029a_2f5e, 0x3000, 4, 0x90, 0x27),
        ];
        for (ret, count, stride, flags, tag) in direct {
            let shape = prerender_shape(ret, None).unwrap();
            assert!(shape.matches(count, stride, flags, (tag << 7) | 1));
            assert!(!shape.matches(count + 1, stride, flags, (tag << 7) | 1));
            assert!(!shape.matches(count, stride, flags, (tag << 7) | 5));
            assert_ne!(prerender_shape(ret + 1, None), Some(shape));
        }
        for ret in [0x025d_56a2, 0x025d_56fd, 0x025d_574b] {
            assert!(prerender_shape(ret, None).is_none());
            assert!(prerender_shape(ret, Some(0x029a_2fa0)).is_none());
            let dynamic = prerender_shape(ret, Some(0x029a_2fa3)).unwrap();
            assert!(dynamic.matches(0x401, 8, 0x88, 0x1681));
            assert!(!dynamic.matches(0, 8, 0x88, 0x1681));
            let fixed = prerender_shape(ret, Some(0x029a_2fb4)).unwrap();
            assert!(fixed.matches(0xc800, 8, 0x88, 0x1681));
            assert!(!fixed.matches(0x401, 8, 0x88, 0x1681));
        }
        assert!(prerender_shape(0x029a_1f70, Some(0x029a_2fa3)).is_none());
    }

    /// r62-s8c0: every `025D58D0` return of `064149E0` is a volume post-shell root with the exact
    /// stock recipe; neighbours, other stages and particle returns never match it.
    #[test]
    fn row189_volume_bank_owner_checks_all_eleven_sites() {
        let fixed = [
            (0x0641_5828, 1, 8, 0x88, 0x0a),
            (0x0641_6511, 0x140, 8, 0x88, 0x0a),
            (0x0641_6581, 0x140, 8, 0x88, 0x0a),
            (0x0641_7053, 0x10, 4, 0x90, 0x27),
            (0x0641_7fa0, 0x100, 4, 0x90, 0x27),
            (0x0641_8006, 0x100, 4, 0x90, 0x27),
        ];
        for (ret, count, stride, flags, tag) in fixed {
            let shape = row189::shape(ret, None).unwrap().0;
            assert!(prerender_shape(ret, None).is_none());
            assert!(shape.matches(count, stride, flags, (tag << 7) | 1));
            assert!(!shape.matches(count + 1, stride, flags, (tag << 7) | 1));
            assert!(!shape.matches(count, stride, flags ^ 0x18, (tag << 7) | 1));
            assert!(!shape.matches(count, stride, flags, (tag << 7) | 2), "kind 2 is not this lane");
            assert!(!shape.matches(count, stride, flags, (tag << 7) | 0x11), "mode 2 is not this lane");
            assert!(row189::shape(ret + 1, None).is_none());
        }
        for ret in [0x0641_70ce, 0x0641_80bb, 0x0641_811d, 0x0641_8182, 0x0641_81d9] {
            let shape = row189::shape(ret, None).unwrap().0;
            assert!(shape.matches(0x20, 4, 0x88, (0x2a << 7) | 1));
            assert!(shape.matches(0x1_2340, 4, 0x88, (0x2a << 7) | 1));
            assert!(!shape.matches(0, 4, 0x88, (0x2a << 7) | 1), "zero keeps the stock null path");
            assert!(!shape.matches(0x20, 8, 0x88, (0x2a << 7) | 1));
            assert!(!shape.matches(0x20, 4, 0x90, (0x2a << 7) | 1));
        }
        for ret in [0x029a_2c50, 0x0532_612e, 0x025d_342b, (sv_core::sym!("CreateVolumeOneElementGridRoot") as _), 0x0641_585a] {
            assert!(row189::shape(ret, None).is_none());
        }
    }

    /// r62-s5ba: `063D793C` is the only mode-1 post-shell row.
    #[test]
    fn row189_s5ba_voxel_grid_is_mode_one_and_exact() {
        let (shape, seed) = row189::shape((sv_core::sym!("MenuWitnessR63VoxelGridReturn") as _), None).unwrap();
        assert!(seed == row189::Seed::Null);
        assert_eq!(row189::mode((sv_core::sym!("MenuWitnessR63VoxelGridReturn") as _)), 1);
        assert!(prerender_shape((sv_core::sym!("MenuWitnessR63VoxelGridReturn") as _), None).is_none());
        let word: u16 = (0x2d << 7) | (1 << 3) | 1;
        for count in [15 * 32 * 32 * 36, 15 * 64 * 64] {
            assert!(shape.matches(count, 4, 0x188, word & !row189::MODE_BITS));
            assert!(!shape.matches(count, 4, 0x88, word & !row189::MODE_BITS));
            assert!(!shape.matches(count, 8, 0x188, word & !row189::MODE_BITS));
        }
        assert!(!shape.matches(0, 4, 0x188, word & !row189::MODE_BITS));
        for ret in [0x03C5_A43D, 0x03C5_BDBB, 0x029a_2c50] {
            assert_eq!(row189::mode(ret), 0);
        }
    }

    /// w2-15: post-shell rows of 02522950 (row189 table) / 062C8020 (water table) and the whole-constructor
    /// water roots whose raw aliases (062C7A6E, 062C7B53, 062C8446, 062C84D6) resolve by root identity.
    #[test]
    fn w2_15_post_shell_rows_and_water_roots() {
        for ret in [0x0252_29AF, 0x0252_2A15] {
            let (shape, seed) = row189::shape(ret, None).unwrap();
            assert!(seed == row189::Seed::Null);
            assert_eq!(row189::mode(ret), 0);
            assert!(!row189::uses_outer(ret) && prerender_shape(ret, None).is_none());
            assert!(!ADMITTED_CALLS.contains(&ret));
            assert!(shape.matches(0x180, 16, 0x88, (0x2d << 7) | 1));
            assert!(!shape.matches(0x181, 16, 0x88, (0x2d << 7) | 1));
            assert!(!shape.matches(0x180, 16, 0x90, (0x2d << 7) | 1));
            assert!(!shape.matches(0x180, 16, 0x88, (0x2a << 7) | 1));
            assert!(row189::shape(ret + 1, None).is_none());
        }
        for ret in [0x062C_8410, 0x062C_84A3] {
            let shape = water_grid_shape(ret).unwrap();
            assert!(row189::shape(ret, None).is_none() && prerender_shape(ret, None).is_none());
            // Prior 0: whole-constructor arm first; rebuilds reach the post-shell cut.
            assert!(ADMITTED_CALLS.contains(&ret));
            for count in [3, 3 * 240 * 135, 3 * (240 + 135 + 1)] {
                assert!(shape.matches(count, 4, 0x88, (0x2a << 7) | 1));
            }
            assert!(!shape.matches(0, 4, 0x88, (0x2a << 7) | 1), "zero keeps the stock null path");
            assert!(!shape.matches(3, 4, 0x98, (0x2a << 7) | 1));
            assert!(!shape.matches(3, 8, 0x88, (0x2a << 7) | 1));
        }
        for ret in [0x062C_7A3C, 0x062C_7B24] {
            assert!(ADMITTED_CALLS.contains(&ret));
        }
        // (0135DB40 alias return, root return): the raw-view owner admits by `resolve_root`, so each
        // alias is native exactly when its root is (no alias-return gate).
        const RAW_ALIASES: &[(u32, u32)] = &[
            (0x0252_29E1, 0x0252_29AF), (0x0252_2A39, 0x0252_2A15),
            (0x062C_7A6E, 0x062C_7A3C), (0x062C_7B53, 0x062C_7B24),
            (0x062C_8446, 0x062C_8410), (0x062C_84D6, 0x062C_84A3),
        ];
        for &(alias, root) in RAW_ALIASES {
            assert!(alias > root && alias - root < 0x40, "{alias:08X}");
            let owned = ADMITTED_CALLS.contains(&root)
                || row189::shape(root, None).is_some()
                || water_grid_shape(root).is_some();
            assert!(owned, "root {root:08X} of alias {alias:08X} has no owner");
            assert!(!ADMITTED_CALLS.contains(&alias) && row189::shape(alias, None).is_none());
        }
    }

    /// r197: a whole-constructor root (bank-ring lane `0532612E`) destroyed through the inlined
    /// `00C95770` path leaves the registry; an unknown object is not touched.
    #[test]
    fn inlined_destroy_retires_whole_constructor_roots() {
        let key = (0x5200_0000usize, 0x5200_0040usize);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let store = RootBacking { buffer: vk::Buffer::null(), base: 0, size: 0x6b30, generation: 1, lease };
        ROOTS.lock().unwrap().entries.insert(key, Entry { store, g5: None, post_shell: None });
        retire_post_shell(key.0, key.1 + 8);
        assert!(ROOTS.lock().unwrap().entries.contains_key(&key), "other objects replay unchanged");
        retire_post_shell(key.0, key.1);
        assert!(!ROOTS.lock().unwrap().entries.contains_key(&key));
        assert!(!retire(key.0, key.1), "already retired");
    }

    /// r197: Vulkan exhaustion of a bank-ring lane is the constructor's null result (AL = 0
    /// from 02F3FB60); other admitted sites keep stock replay.
    #[test]
    fn bank_ring_lane_exhaustion_returns_the_null_root() {
        assert_eq!(exhausted_status(BANK_RING_LANE_RETURN), NULL_ROOT);
        assert!(ADMITTED_CALLS.contains(&BANK_RING_LANE_RETURN));
        assert_eq!(exhausted_status(0x0299_41C3), STOCK);
    }

    #[test]
    fn retire_is_idempotent_and_unknown_is_noop() {
        assert!(!retire(0x1000, 0x2000));
        assert_eq!(unsafe { skylinevice_grid_root_retire(0, 0) }, STOCK);
    }

    /// A pooled record tombstoned by device teardown stays refused until the engine destroys
    /// it; an unknown record is never tombstoned and never mapped.
    #[test]
    fn device_retired_g5_record_stays_refused_until_engine_destroy() {
        let key = (0x5100_0000usize, 0x5100_0040usize);
        assert!(!retired_g5_record(key.0, key.1));
        assert!(g5_record_mapping(key.0, key.1).is_none());
        ROOTS.lock().unwrap().retired_g5.insert(key);
        assert!(retired_g5_record(key.0, key.1));
        assert!(g5_record_mapping(key.0, key.1).is_none(), "a retired record has no mapping");
        retire(key.0, key.1);
        assert!(!retired_g5_record(key.0, key.1));
    }
}
