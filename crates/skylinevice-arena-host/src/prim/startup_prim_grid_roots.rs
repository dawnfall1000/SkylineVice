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
//! Lock audit: `ROOTS` is a leaf mutex. Order on creation: renderer pool (only
//! while creating the buffer) -> released; engine allocator call without any
//! lock; `ROOTS` for insert only. The resolver, `retire` and `retire_device`
//! take only `ROOTS`; removed entries are dropped after unlock (a last release
//! may destroy a `VkBuffer`). No title callback runs under a lock.

use crate::{
    startup_prim_rawview::{RootBacking, register_root_resolver},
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

const SHIFT: usize = 0x10000;
const ALLOC_ENTRY: usize = 0x005D_0100;
const ROOT_VTABLE_ELF: usize = 0x0A3D_B2F0;
const AUX_VTABLE_ELF: usize = 0x0A39_8DE0;
/// Largest admitted native root (host-visible, persistently mapped).
pub(crate) const MAX_BYTES: u64 = 64 << 20;

pub(crate) const STOCK: u32 = 0;
pub(crate) const STOP: u32 = 2;
/// Native root published: the guest RAX is the new record (spill + 0x40).
pub(crate) const ROOT: u32 = 3;

/// Return words (ELF) of the admitted `call 025D58D0` sites. Each root is only
/// viewed through `0135DB40` afterwards (p1 handoff r21; static walk in
/// `target/handoff-r22-p2.md`). Siblings extend this list only after the same
/// proof for their callers.
pub(crate) const ADMITTED_CALLS: &[u32] = &[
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
    0x0311_40AB,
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
];

struct RootBuffer {
    buffer: OwnedBuffer,
}

#[derive(Clone)]
struct Entry {
    store: Arc<RootBuffer>,
    size: u64,
    generation: u64,
}

static ROOTS: Mutex<BTreeMap<(usize, usize), Entry>> = Mutex::new(BTreeMap::new());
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

    fn admitted(&self) -> bool {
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
fn create_store(bytes: u64) -> Result<Option<(Arc<RootBuffer>, usize)>> {
    let made = with_startup_device(|instance, physical, device| {
        // SAFETY: the pool lock keeps the device live; nothing else references the new buffer.
        unsafe {
            let memory = instance.get_physical_device_memory_properties(physical);
            let mut buffer = OwnedBuffer::allocate(
                device,
                &memory,
                bytes,
                vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                    | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_SRC
                    | vk::BufferUsageFlags::TRANSFER_DST,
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
        note_unadmitted_caller(return_elf);
        return STOCK;
    }
    let inputs = unsafe { Inputs::from_spill(spill) };
    if !inputs.admitted() {
        return STOCK;
    }
    match unsafe { publish(image, &inputs, spill) } {
        Ok(code) => code,
        Err(error) => {
            eprintln!("SkylineVice grid root owner stopped at return {return_elf:#x}: {error:#}");
            STOP
        }
    }
}

unsafe fn publish(image: usize, inputs: &Inputs, spill: *const u8) -> Result<u32> {
    let Some(record) = (unsafe { publish_record(image, inputs) })? else {
        return Ok(STOCK);
    };
    // The thunk restores RAX from here: the stock constructor's return value.
    unsafe { spill.add(0x40).cast_mut().cast::<usize>().write_unaligned(record) };
    Ok(ROOT)
}

/// Builds and registers one native root record for `inputs` (the constructor
/// arguments of a `025D58D0` call) and returns the engine record, which the
/// caller publishes as the constructor's RAX. `Ok(None)`: a borrowed/oversized
/// source span, Vulkan exhaustion or an engine allocation failure; nothing was
/// published or registered. Shared by the entry fallback above and by call-site
/// cuts that recognise their caller from the enclosing frame (row 180 G5
/// `RootShape::record`, `startup_row180_ph_g5`).
///
/// Lock order: renderer pool only inside `create_store`, the engine allocator
/// with no lock held, `ROOTS` for the insert. Callers must hold neither the
/// renderer pool nor any lock the engine allocator could take.
///
/// # Safety
/// `image` is the live PE base.
pub(crate) unsafe fn publish_record(image: usize, inputs: &Inputs) -> Result<Option<usize>> {
    ensure!(inputs.admitted(), "grid root inputs outside the native shape");
    let bytes = inputs.bytes().expect("checked by admitted()");
    let Some(seed) = inputs.seed()? else {
        return Ok(None);
    };
    let Some((store, host)) = create_store(bytes)? else {
        return Ok(None);
    };
    // SAFETY: `host` maps `bytes` bytes and `seed` is at most that long; the
    // buffer is not yet published to the GPU or the title.
    unsafe { std::ptr::copy_nonoverlapping(seed.as_ptr(), host as *mut u8, seed.len()) };
    // Engine allocator `005D0100(size, align)` (SysV), no lock held.
    let allocate: unsafe extern "sysv64" fn(usize, usize) -> usize =
        unsafe { std::mem::transmute(image + SHIFT + ALLOC_ENTRY) };
    let record = unsafe { allocate(inputs.record_bytes(), 8) };
    if record == 0 {
        return Ok(None); // the buffer drops here; nothing was published or written
    }
    let bytes_of_record = root_record(
        record,
        image + SHIFT + ROOT_VTABLE_ELF,
        image + SHIFT + AUX_VTABLE_ELF,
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
            !roots.contains_key(&(image, record)),
            "engine reused a live native grid root record"
        );
        roots.insert(
            (image, record),
            Entry {
                store,
                size: bytes,
                generation: GENERATION.fetch_add(1, Ordering::Relaxed) + 1,
            },
        );
    }
    register_root_resolver(resolve_root)?;
    Ok(Some(record))
}

/// Raw-view owner root resolver: the native buffer behind a live admitted root.
pub(crate) fn resolve_root(image: usize, root: usize) -> Option<RootBacking> {
    let entry = ROOTS.lock().ok()?.get(&(image, root)).cloned()?;
    // A freed record whose destroy hook did not run must not resolve.
    let mut vtable = [0u8; 8];
    read_title_memory(root as *const u8, &mut vtable).ok()?;
    if usize::from_le_bytes(vtable) != image + SHIFT + ROOT_VTABLE_ELF {
        return None;
    }
    Some(RootBacking {
        buffer: entry.store.buffer.handle(),
        base: 0,
        size: entry.size,
        generation: entry.generation,
        lease: entry.store,
    })
}

/// Root destruction: drop the registry lease (frame leases persist).
pub(crate) fn retire(image: usize, root: usize) -> bool {
    // Sampled views of the root end with it (leaf lock of their own, taken before ROOTS).
    crate::startup_grid_sampled::retire_root(image, root);
    let removed = match ROOTS.lock() {
        Ok(mut roots) => roots.remove(&(image, root)),
        Err(poisoned) => poisoned.into_inner().remove(&(image, root)),
    };
    removed.is_some() // dropped here, outside the lock
}

/// Device teardown: after frames drain, before the device is destroyed.
pub(crate) fn retire_device() -> bool {
    let drained = {
        let mut roots = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *roots)
    };
    !drained.is_empty()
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
    fn retire_is_idempotent_and_unknown_is_noop() {
        assert!(!retire(0x1000, 0x2000));
        assert_eq!(unsafe { skylinevice_grid_root_retire(0, 0) }, STOCK);
    }
}
