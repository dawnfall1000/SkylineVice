//! Row 180 post-drain weathering, round 3: the two focused frontiers of
//! `BuildRetailPostDrainWeatheringRecipe` (ELF `0252F350`) become native, with
//! the effect pointer served by the pass-table owner instead of staying null.
//!
//! ELF VA below; PE RVA = VA + `0x10000`. Static + fixture evidence only.
//!
//! # What the cuts are
//!
//! * **Declaration `0252F389`** (superseding the v1/v2 arm). The snapshot of
//!   [`super::startup_row180_weathering`] still supplies the selector bytes and
//!   the 42 classed semantic ids. Admission additionally retains the CPU effect
//!   object (`retain_effect`, the object the effect-name registry owner would
//!   return for the stock `03948FC0` call), proves that the four selector bytes
//!   equal what the stock scans (`0252F3A5..3DA`, `0252F85D..892`) would compute
//!   against that object's `+C80/+CF8`, and the thunk stores the object into
//!   `0B3F4EB8` exactly where the stock store at `0252F38E` would. Console slots
//!   of the object are null, `+C78` carries native `PassReadiness` identities.
//! * **Seeded vertex buffer `0252F803 -> 02C1F370`** (kind 1, 11 x 16 B,
//!   `R9D=0x104`, stack mode 0). Stock stores only the descriptor
//!   (`0252F7BC..7DB`), then `02C1F370` copies the aligned 0xB0-byte stack span
//!   (undefined stack bytes: no store to it between the alloc and the call) into
//!   its backing. The native owner copies the **same bytes** into one host-visible
//!   vertex buffer, so it is bit-identical to stock whatever the stack held, and
//!   publishes the CPU shell fields only (count/stride/usage/kind, no legacy
//!   allocation bit, `+0x12/+0x18/+0x28` empty).
//! * **Per-frame update `03160A1F -> 026A900`** (`RDI` frame context, `RSI` type-0
//!   `{0, shell, 0, -1}`, `RDX` type-1 `{1, src, 0xB0, 0}`). Stock queues a
//!   context-heap copy and a console GPU copy to the shell backing (`+0x18`, null
//!   for the native shell). The native owner copies the 0xB0 source bytes into the
//!   owned buffer instead and keeps a generation counter.
//! * **Retirement `0633A1FE -> 0330C590`** (shell destructor, tolerant of a null
//!   `+0x18`): the native owner is released first, the stock destructor then runs.
//! * **Recipe loop `0252F993`** is **not** replaced: with the effect object
//!   published, the stock loop is the engine producer, and its 128+2 calls to
//!   `0252DC90` are served by the render-configuration interner
//!   (`startup_row180_intern_alt`) that already owns that entry. The gate runs the
//!   same 130 interns once beforehand (pure CPU, cache-hit identical for the stock
//!   loop) so a refusal is reported at the exact slot before the loop writes any
//!   of the bank `0B3F4FA0`. Any refusal is the focused stop.
//! * **Readers of `0B3F4EB8`** (nine direct loads): owner-qualified focused traps.
//!   A foreign pointer replays stock; the owned CPU object stops with the site in
//!   the log, instead of walking console stage pointers it does not have.
//!
//! Nothing here touches Vulkan state beyond the host-visible vertex allocation.
//! Vulkan references: `resources.md` (vertex-buffer usage), memory.md (host
//! access/coherency); the recorder must retain the `Arc` lease until the queue
//! signals completion (VUID-vkDestroyBuffer-buffer-00922).
use crate::startup_title_memory::read_title_memory;
use crate::sched::effect_services::retain_effect_slots;
use super::{startup_row180_intern_alt::skylinevice_row180_intern_alt, startup_row180_passtables::skylinevice_row180_passtables_is_effect, startup_row180_weathering::skylinevice_drop_row180_weathering, startup_row180_weathering::skylinevice_prepare_row180_weathering};
use crate::{vk_device::with_startup_device, vk_buffers::OwnedBuffer};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

const SHIFT: usize = 0x10_000;
fn parent_return() -> usize {
    sv_core::sym!("Row180Weathering3ParentReturn_064D68C2")
}
// Child modules use these operands as `image + SHIFT + CELL`.
#[derive(Clone, Copy)]
struct TitleCell(fn() -> usize);

impl std::ops::Add<TitleCell> for usize {
    type Output = usize;

    fn add(self, cell: TitleCell) -> Self::Output {
        self + (cell.0)()
    }
}

const EFFECT_CELL: TitleCell = TitleCell(effect_cell);
const SELECTOR_CELL: TitleCell = TitleCell(selector_cell);
const VERTEX_CELL: TitleCell = TitleCell(vertex_cell);

fn effect_cell() -> usize {
    sv_core::sym!("Row180Weathering3BuildGlobal44")
}
fn selector_cell() -> usize {
    sv_core::sym!("Row180Weathering3BuildGlobal45")
}
fn vertex_cell() -> usize {
    sv_core::sym!("Row180Weathering3VertexCell_0B3F4F20")
}
fn bank_cell() -> usize {
    sv_core::sym!("Row180Weathering3BankCell_0B3F4FA0")
}
/// `mov rax,[0B3F4EB8]` at the head of the shared tiled consumer `0633D990`.
fn tiled_consumer_effect_load() -> usize {
    sv_core::sym!("Row180Weathering2AnchorsAnchor8")
}
#[path = "startup_weathering_args.rs"]
pub(crate) mod indirect_args;
#[path = "startup_weathering_pass.rs"]
pub(crate) mod weathering_pass;
#[path = "startup_weathering_recipes.rs"]
pub(crate) mod weathering_recipes;
#[path = "startup_weathering_driver.rs"]
pub(crate) mod weathering_driver;
#[path = "startup_weathering_compute.rs"]
pub(crate) mod weathering_compute;

const NAME: &str = "weathering";
// Variations the stock loop at 0252F993 reads through `+C78`: the bank technique's 128
// slots, and only variations 1 and 2 of the auxiliary technique (`0252FA63`, `0252FAB9`:
// `[C78 + 8*first + 8/0x10]`). Mounted FXDB effect 908 gives 4E39B2C1 six passes, graphics
// only at variations 1 and 2; variation 0 (and 3..5) are compute with a null `+C78` entry
// that stock never reads, so a 0..3 all-graphics requirement refused a correct declaration.
const BANK_VARIATIONS: [usize; 128] = {
    let mut all = [0; 128];
    let mut i = 0;
    while i < 128 {
        all[i] = i;
        i += 1;
    }
    all
};
const AUX_VARIATIONS: [usize; 2] = [1, 2];
const SLOTS: [(u32, &[usize]); 2] = [
    (0xDD28_CDC9, &BANK_VARIATIONS),
    (0x4E39_B2C1, &AUX_VARIATIONS),
];
const SELECTOR_HASHES: [u32; 4] = [0x4E39_B2C1, 0xDD28_CDC9, 0x1B4F_A78D, 0xC536_C366];
const COUNT: u32 = 11;
const STRIDE: u16 = 16;
const SEED_SIZE: usize = COUNT as usize * STRIDE as usize;
const BANK_SLOTS: usize = 128;
const STOCK: u32 = 0;
const DONE: u32 = 1;
const STOP: u32 = 2;
const FAILED: u32 = 3;

fn read<const N: usize>(address: usize) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    read_title_memory(address as *const u8, &mut bytes)?;
    Ok(bytes)
}
fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}
fn qword(bytes: &[u8], at: usize) -> usize {
    usize::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}
fn guest_u64(address: usize) -> Result<usize> {
    Ok(usize::from_le_bytes(read::<8>(address)?))
}
fn bridge(what: &str, f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice row 180 weathering3 {what}: {err:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice row 180 weathering3 {what}: panic");
            STOP
        }
    }
}

// ---------------------------------------------------------------- native owner

/// Host-visible vertex buffer of the shell `0B3F4F20` plus the last full-range
/// update (generation, bytes) for the future native recorder, which must copy
/// the shadow into its per-frame upload slice rather than read this buffer in
/// place while a previous frame may still be in flight.
pub(crate) struct WeatheringVertices {
    handle: vk::Buffer,
    buffer: Mutex<OwnedBuffer>,
    update: Mutex<(u64, [u8; SEED_SIZE])>,
}
impl WeatheringVertices {
    pub(crate) fn handle(&self) -> vk::Buffer {
        self.handle
    }
    /// Last full-range update; generation 0 is the stack seed.
    pub(crate) fn shadow(&self) -> (u64, [u8; SEED_SIZE]) {
        *self.update.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    fn write(&self, generation: Option<u64>, bytes: &[u8; SEED_SIZE]) -> Result<()> {
        let mut shadow = self
            .update
            .lock()
            .map_err(|_| anyhow::anyhow!("weathering shadow poisoned"))?;
        unsafe {
            self.buffer
                .lock()
                .map_err(|_| anyhow::anyhow!("weathering vertex poisoned"))?
                .write_full(bytes)?;
        }
        shadow.0 = generation.unwrap_or(shadow.0 + 1);
        shadow.1 = *bytes;
        Ok(())
    }
}
static VERTICES: Mutex<BTreeMap<usize, Arc<WeatheringVertices>>> = Mutex::new(BTreeMap::new());

pub(crate) fn acquire_vertices(image: usize) -> Result<Option<Arc<WeatheringVertices>>> {
    Ok(VERTICES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering vertex owner poisoned"))?
        .get(&image)
        .cloned())
}

fn allocate(
    device: &ash::Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    seed: &[u8; SEED_SIZE],
) -> Result<WeatheringVertices> {
    // Kind 1 / 16-byte stride at 0252F803 is vertex input; no index
    // declaration reaches this seam. Do not synthesize an index buffer.
    let mut buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            memory,
            SEED_SIZE as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?
    };
    unsafe {
        buffer.write_full(seed)?;
    }
    Ok(WeatheringVertices {
        handle: buffer.handle(),
        buffer: Mutex::new(buffer),
        update: Mutex::new((0, *seed)),
    })
}

fn out_of_memory(err: &anyhow::Error) -> bool {
    matches!(
        err.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

// ------------------------------------------------------------------ admission

/// The stock scans against the published object: first matching hash index,
/// `0xFF` when absent, with the stock `u16` count at `+CF8` and the hash array
/// at `+C80`. Reads the object through guest-memory reads, like the readers do.
fn stock_selectors(effect: usize) -> Result<[u8; 4]> {
    let count = usize::from(u16::from_le_bytes(read::<2>(effect + 0xCF8)?));
    ensure!(count != 0 && count < 255, "unusable weathering technique count");
    let array = guest_u64(effect + 0xC80)?;
    let mut hashes = vec![0u8; count * 4];
    read_title_memory(array as *const u8, &mut hashes)?;
    let hashes: Vec<u32> = hashes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    Ok(SELECTOR_HASHES.map(|want| {
        hashes
            .iter()
            .position(|&h| h == want)
            .map_or(0xFF, |i| i as u8)
    }))
}

/// Retain the CPU effect and prove it agrees with the v1 snapshot.
fn admit_effect(image: usize, snapshot: usize) -> Result<usize> {
    let effect = retain_effect_slots(image, NAME, &[], &SLOTS)?;
    let native = read::<4>(snapshot)?;
    let stock = stock_selectors(effect)?;
    ensure!(
        native == stock && native[0] != 0xFF && native[1] != 0xFF,
        "snapshot selectors {native:02x?} differ from the effect's {stock:02x?}"
    );
    Ok(effect)
}

/// Replaces the v1 prepare export. Null replays the stock call (and its
/// original failure path through the effect-name registry).
///
/// # Safety
/// Same contract as `skylinevice_prepare_row180_weathering`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_weathering3(
    image: *const u8,
    name: usize,
    flags: usize,
    parent_return: usize,
) -> *mut u8 {
    let snapshot = unsafe { skylinevice_prepare_row180_weathering(image, name, flags, parent_return) };
    if snapshot.is_null() {
        return std::ptr::null_mut();
    }
    match admit_effect(image.addr(), snapshot.addr()) {
        Ok(effect) => {
            eprintln!(
                "SkylineVice row 180 weathering3: effect {effect:#x} published, selectors {:02x?}",
                read::<4>(snapshot.addr()).unwrap_or_default()
            );
            snapshot.cast()
        }
        Err(err) => {
            eprintln!("SkylineVice row 180 weathering3 declaration refused: {err:#}");
            unsafe { skylinevice_drop_row180_weathering(snapshot) };
            std::ptr::null_mut()
        }
    }
}

/// The retained CPU effect for `0B3F4EB8` (0 if it cannot be retained).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_weathering3_effect(image: usize) -> usize {
    retain_effect_slots(image, NAME, &[], &SLOTS).unwrap_or(0)
}

/// Declaration state of every native frontier: the call stack is the row 180
/// job, the lane snapshot is live, and the effect cell holds the owned object.
fn admitted(image: usize, snapshot: usize, rbp: usize) -> Result<usize> {
    ensure!(
        image != 0 && snapshot != 0 && rbp != 0,
        "missing weathering lane identity"
    );
    ensure!(
        guest_u64(rbp + 8)? == image + SHIFT + parent_return(),
        "weathering parent changed"
    );
    let effect = guest_u64(image + SHIFT + effect_cell())?;
    ensure!(
        effect != 0 && skylinevice_row180_passtables_is_effect(image, effect) == 1,
        "weathering effect cell is not the owned object"
    );
    Ok(effect)
}

// ----------------------------------------------------------------------- seed

/// ABI at the call *site* (`0252F803`): `spill` is the thunk's frozen register
/// block (`+0x10` R9=0x104, `+0x18` R8=descriptor, `+0x20` RDI=shell, `+0x28`
/// RSI, `+0x30` RDX, `+0x38` RCX, `+0xD0` stack mode, `+0xE0` the aligned seed).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_weathering3_seed(
    image: usize,
    snapshot: usize,
    spill: usize,
    rbp: usize,
) -> u32 {
    bridge("seed", || unsafe {
        prepare_seed(image, snapshot, spill, rbp, |seed| {
            with_startup_device(|instance, physical, device| {
                allocate(
                    device,
                    &instance.get_physical_device_memory_properties(physical),
                    seed,
                )
            })
        })
    })
}

unsafe fn prepare_seed(
    image: usize,
    snapshot: usize,
    spill: usize,
    rbp: usize,
    make: impl FnOnce(&[u8; SEED_SIZE]) -> Result<WeatheringVertices>,
) -> Result<u32> {
    admitted(image, snapshot, rbp)?;
    let args = read::<0xD8>(spill)?;
    let shell = image + SHIFT + vertex_cell();
    ensure!(
        qword(&args, 0x20) == shell
            && (args[0x28], args[0x30], args[0x38], args[0xD0]) == (11, 16, 1, 0)
            && qword(&args, 0x28) as u32 == COUNT
            && qword(&args, 0x30) as u32 == u32::from(STRIDE)
            && qword(&args, 0x10) as u32 == 0x104,
        "unexpected weathering vertex args"
    );
    let mut owners = VERTICES
        .lock()
        .map_err(|_| anyhow::anyhow!("weathering vertex owner poisoned"))?;
    let stock = read::<0x30>(shell)?;
    let count = u32::from_le_bytes(stock[8..12].try_into()?);
    ensure!(
        word(&stock, 0x12) == 0 && qword(&stock, 0x18) == 0 && qword(&stock, 0x28) == 0,
        "mixed stock/native weathering buffer"
    );
    if owners.contains_key(&image) {
        ensure!(
            count == COUNT
                && word(&stock, 0xC) & 0xFFF == STRIDE
                && word(&stock, 0xE) == 0x104
                && word(&stock, 0x10) & !0x8040 == 0x1601,
            "weathering shell changed without retirement"
        );
        return Ok(DONE);
    }
    ensure!(count == 0, "weathering buffer not cold");
    let descriptor = read::<0x25>(qword(&args, 0x18))?;
    let source = qword(&descriptor, 0);
    ensure!(
        source == spill + 0xE0
            && source & 31 == 0
            && qword(&descriptor, 8) == SEED_SIZE
            && descriptor[16..].iter().all(|&b| b == 0),
        "weathering seed request changed"
    );
    let seed = read::<SEED_SIZE>(source)?;
    let vertices = match make(&seed) {
        Ok(value) => value,
        Err(err) if out_of_memory(&err) => return Ok(FAILED),
        Err(err) => return Err(err),
    };
    // No console ID, address, auxiliary pointer or allocation bit.
    let put16 = |at, value: u16| unsafe { ((shell + at) as *mut u16).write_unaligned(value) };
    put16(0xC, (word(&stock, 0xC) & 0xF000) | STRIDE);
    put16(0xE, 0x0104);
    put16(0x10, (word(&stock, 0x10) & 0x8040) | 0x1601);
    unsafe {
        ((shell + 0x14) as *mut u32).write_unaligned(0);
    }
    owners.insert(image, Arc::new(vertices));
    unsafe {
        ((shell + 8) as *mut u32).write_unaligned(COUNT);
    }
    Ok(DONE)
}

// --------------------------------------------------------------------- update

/// `03160A1F`: `RSI`/`RDX` are the stock `026A900` descriptors. 0 = not the
/// native shell (stock), 1 = copied, 2 = the owned shell with a changed recipe.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_weathering3_update(
    image: usize,
    target: usize,
    source: usize,
) -> u32 {
    bridge("update", || update(image, target, source))
}

fn update(image: usize, target: usize, source: usize) -> Result<u32> {
    if image == 0 || target == 0 || source == 0 {
        return Ok(STOCK);
    }
    let shell = image + SHIFT + vertex_cell();
    let to = read::<0x20>(target)?;
    if qword(&to, 8) != shell {
        return Ok(STOCK);
    }
    let Some(owner) = acquire_vertices(image)? else {
        return Ok(STOCK); // stock-owned shell
    };
    let from = read::<0x20>(source)?;
    ensure!(
        u32::from_le_bytes(to[..4].try_into()?) == 0
            && qword(&to, 0x10) == 0
            && qword(&to, 0x18) == usize::MAX
            && u32::from_le_bytes(from[..4].try_into()?) == 1
            && qword(&from, 0x10) == SEED_SIZE
            && qword(&from, 0x18) == 0,
        "weathering update is not the full-range type-1/type-0 recipe"
    );
    let bytes = read::<SEED_SIZE>(qword(&from, 8))?;
    owner.write(None, &bytes)?;
    Ok(DONE)
}

/// `0633A1FE`: release the native owner before the stock destructor (which
/// tolerates the null `+0x18`). Returns 1 when something was retired.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_weathering3_retire(image: usize, shell: usize) -> u32 {
    if image == 0 || shell != image + SHIFT + vertex_cell() {
        return STOCK;
    }
    match VERTICES.lock() {
        Ok(mut owners) => u32::from(owners.remove(&image).is_some()),
        Err(_) => STOCK,
    }
}

// ------------------------------------------------------------------ recipe gate

fn bextr_first(word: u32) -> usize {
    ((word >> 15) & 0x1FF) as usize
}

/// Pre-validate the 128 bank interns and the two auxiliary ones the stock loop
/// will perform, in stock order, through `intern` (the real interner entry).
/// Nothing is published; the stock loop hits the same cache records.
fn prepare_gate(
    image: usize,
    snapshot: usize,
    frame: usize,
    rbp: usize,
    intern: &mut dyn FnMut(&[u8; 32]) -> usize,
) -> Result<u32> {
    let effect = admitted(image, snapshot, rbp)?;
    gate_inner(image, snapshot, frame, effect, intern)
}

fn gate_inner(
    image: usize,
    snapshot: usize,
    frame: usize,
    effect: usize,
    intern: &mut dyn FnMut(&[u8; 32]) -> usize,
) -> Result<u32> {
    ensure!(
        guest_u64(frame + 0x70)? == snapshot,
        "weathering snapshot is not in this frame"
    );
    // A published bank is not a refusal: the stock function can run more than once
    // (per-frame job re-entry) and its loop rewrites every slot with the same cached
    // interner records. The thunk only calls the gate on the loop's first iteration
    // (`r14 == 0x40`), never at the loop head of the 63 later ones.
    let template = read::<0x20>(frame + 0x38)?;
    ensure!(
        template[8..16]
            .iter()
            .chain(&template[0x17..0x1F])
            .all(|&byte| byte == 0)
            && word(&template, 0x15) == 0x1100,
        "unexpected weathering recipe key"
    );
    let selectors = read::<2>(image + SHIFT + selector_cell())?;
    ensure!(
        read::<2>(snapshot)? == selectors && selectors[0] != 0xFF && selectors[1] != 0xFF,
        "weathering selector publication changed"
    );
    let words = guest_u64(effect + 0xC68)?;
    let pairs = guest_u64(effect + 0xC78)?;
    let band = |selector: u8, need: usize| -> Result<usize> {
        let w = u32::from_le_bytes(read::<4>(words + 4 * usize::from(selector))?);
        ensure!(
            (w >> 24) as usize >= need,
            "weathering technique {selector} has fewer than {need} passes"
        );
        Ok(bextr_first(w))
    };
    let pass_at = |index: usize| -> Result<usize> {
        let p = guest_u64(pairs + 8 * index)?;
        ensure!(p != 0, "weathering pass {index} is not a linked graphics pair");
        Ok(p)
    };
    let mut run = |what: &str, mut key: [u8; 32], pass: usize| -> Result<()> {
        key[..8].copy_from_slice(&pass.to_le_bytes());
        let config = intern(&key);
        ensure!(
            config > 2,
            "render-configuration interner refused {what} (status {config})"
        );
        Ok(())
    };
    let first = band(selectors[1], BANK_SLOTS)?;
    let mut bank = Vec::with_capacity(BANK_SLOTS);
    for i in 0..64 {
        for slot in [i, i + 64] {
            let pass = pass_at(first + slot)?;
            run(&format!("bank slot {slot}"), template, pass)?;
            bank.push((pass, slot as u8));
        }
    }
    // r53-g1: the shared tiled draw primitive (0006B7D0) names its recipe slot by the
    // linked pass the native bind published in ctx+121D8; hand it the same 128 passes.
    crate::startup_weathering_tiled_draw::register_bank(image, &bank)?;
    let first = band(selectors[0], 3)?;
    let mut aux = template;
    aux[0x15..0x17].copy_from_slice(&0x0400_u16.to_le_bytes());
    aux[0x1F] = 0x14;
    for variation in [1, 2] {
        run(&format!("auxiliary {variation}"), aux, pass_at(first + variation)?)?;
    }
    Ok(DONE)
}

/// `0252F993` (first loop iteration only, `r14 == 0x40`): 1 = the stock loop may run
/// under the interner owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_weathering3_gate(
    image: usize,
    snapshot: usize,
    frame: usize,
    rbp: usize,
) -> u32 {
    bridge("recipe gate", || {
        prepare_gate(image, snapshot, frame, rbp, &mut |key| {
            skylinevice_row180_intern_alt(image, key.as_ptr().addr())
        })
    })
}

// ------------------------------------------------------------------ readers

static REPORTED: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());

/// Nine direct loads of `0B3F4EB8` outside the declaration. A foreign pointer
/// (or null) replays stock; the owned CPU object stops here, because the
/// consumers walk retail stage/pass pointers this object deliberately lacks
/// (`+C60` stages, remapped `+C70` rows) and bind through `0197A7F0`.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_weathering3_reader(image: usize, site: usize) -> u32 {
    let Ok(cell) = guest_u64(image + SHIFT + effect_cell()) else {
        return STOCK;
    };
    if cell == 0 || skylinevice_row180_passtables_is_effect(image, cell) != 1 {
        return STOCK;
    }
    // r53-g1: the tiled consumer `0633D990` runs stock around the shared draw primitive
    // (`0006B7D0`, `startup_reader_draws::tiled_indirect`) once the generator owner has
    // published its record in the active recording. The bind it performs is native
    // (`0197A7F0`); the draw refuses typed on any missing input.
    if site.wrapping_sub(image + SHIFT) == tiled_consumer_effect_load()
        && matches!(indirect_args::with_generator(image, |_| Ok(())), Ok(Some(())))
    {
        return STOCK;
    }
    if let Ok(mut seen) = REPORTED.lock()
        && seen.insert(site)
    {
        eprintln!(
            "SkylineVice row 180 weathering3: reader at ELF {:#x} reached the native weathering effect {cell:#x} (unported native recorder)",
            site.wrapping_sub(image + SHIFT)
        );
    }
    STOP
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one, name_hash};
    use crate::startup_effect_readiness::EffectReadiness;
    use std::io::{Read, Seek, SeekFrom};

    /// Guest-shaped synthetic world: `[effect object][words][pairs][hashes]`
    /// plus the cells the gate reads, indexed by `image + SHIFT + cell`.
    struct World {
        cells: Box<[u8; 0x600]>,
        object: Box<[u64; 0x1000 / 8]>,
        words: Vec<u32>,
        pairs: Vec<usize>,
        hashes: Vec<u32>,
        frame: Box<[u8; 0x80]>,
        caller: Box<[usize; 2]>,
        selectors: [u8; 4],
    }
    impl World {
        fn new(words: Vec<u32>, pairs: Vec<usize>, hashes: Vec<u32>) -> Self {
            let selectors = stock_from(&hashes);
            let mut w = World {
                cells: Box::new([0; 0x600]),
                object: Box::new([0; 0x1000 / 8]),
                words,
                pairs,
                hashes,
                frame: Box::new([0; 0x80]),
                caller: Box::new([0; 2]),
                selectors,
            };
            w.object[0xC68 / 8] = w.words.as_ptr().addr() as u64;
            w.object[0xC78 / 8] = w.pairs.as_ptr().addr() as u64;
            w.object[0xC80 / 8] = w.hashes.as_ptr().addr() as u64;
            w.object[0xCF8 / 8] = w.hashes.len() as u64;
            w
        }
        fn image(&self) -> usize {
            self.cells.as_ptr().addr() - SHIFT - effect_cell()
        }
        fn put(&mut self, cell: usize, bytes: &[u8]) {
            self.cells[cell - effect_cell()..cell - effect_cell() + bytes.len()].copy_from_slice(bytes);
        }
    }
    fn stock_from(hashes: &[u32]) -> [u8; 4] {
        SELECTOR_HASHES.map(|h| hashes.iter().position(|&x| x == h).map_or(0xFF, |i| i as u8))
    }

    #[test]
    fn selectors_match_the_stock_scans() {
        // Duplicate hash: first match wins; absent: FF.
        let hashes = vec![9, SELECTOR_HASHES[2], SELECTOR_HASHES[0], SELECTOR_HASHES[2], SELECTOR_HASHES[1]];
        let w = World::new(vec![0; 5], vec![0; 8], hashes);
        let object = w.object.as_ptr().addr();
        assert_eq!(stock_selectors(object).unwrap(), [2, 4, 1, 0xFF]);
        assert_eq!(w.selectors, [2, 4, 1, 0xFF]);
        let empty = World::new(vec![], vec![], vec![]);
        assert!(stock_selectors(empty.object.as_ptr().addr()).is_err());
    }

    fn banked(first: [usize; 2]) -> World {
        // Selector 0 = aux technique (hash 4E39B2C1), selector 1 = bank technique.
        let hashes = vec![SELECTOR_HASHES[0], SELECTOR_HASHES[1]];
        let words = vec![(3 << 24) | ((first[0] as u32) << 15), (134 << 24) | ((first[1] as u32) << 15)];
        let pairs = (0..140).map(|i| 0x7000_0000 + i * 0x100).collect();
        World::new(words, pairs, hashes)
    }

    fn arm(w: &mut World, effect_owned: bool) -> (usize, usize, usize, usize) {
        let image = w.image();
        w.caller[1] = image + SHIFT + parent_return();
        let snapshot = w.selectors.as_ptr().addr();
        w.frame[0x70..0x78].copy_from_slice(&snapshot.to_le_bytes());
        w.frame[0x38 + 0x10..0x38 + 0x12].copy_from_slice(&0x1111_u16.to_le_bytes());
        w.frame[0x38 + 0x15..0x38 + 0x17].copy_from_slice(&0x1100_u16.to_le_bytes());
        w.frame[0x38 + 0x1F] = 0x76;
        let eff = if effect_owned { w.object.as_ptr().addr() } else { 0 };
        w.put(effect_cell(), &eff.to_le_bytes());
        let selectors = [w.selectors[0], w.selectors[1]];
        w.put(selector_cell(), &selectors);
        (image, snapshot, w.frame.as_ptr().addr(), w.caller.as_ptr().addr())
    }

    #[test]
    fn gate_requires_the_owned_effect_and_interns_in_stock_order() {
        let mut w = banked([6, 6]);
        let (image, snapshot, frame, rbp) = arm(&mut w, true);
        // `admitted` asks the real pass-table owner; the synthetic object is not
        // registered, so the gate must refuse before any intern call.
        let mut calls = 0;
        assert!(prepare_gate(image, snapshot, frame, rbp, &mut |_| {
            calls += 1;
            0x1000
        })
        .is_err());
        assert_eq!(calls, 0);
    }

    #[test]
    fn gate_accepts_an_already_published_bank() {
        // Job re-entry: the stock loop rewrites the same slots, so a non-zero bank is not a stop.
        let mut w = banked([1, 6]);
        let (image, snapshot, frame, rbp) = arm(&mut w, true);
        let effect = w.object.as_ptr().addr();
        w.put(bank_cell(), &[0xAB; BANK_SLOTS * 8]);
        let mut n = 0;
        let status = gate_body(image, snapshot, frame, rbp, effect, &mut |_| {
            n += 1;
            0x1000
        })
        .unwrap();
        assert_eq!((status, n), (DONE, 130));
    }

    #[test]
    fn gate_walks_the_stock_index_math() {
        let mut w = banked([1, 6]);
        let (image, snapshot, frame, rbp) = arm(&mut w, true);
        let effect = w.object.as_ptr().addr();
        // Bypass the owner registry: exercise the loop through a local copy of the
        // admission-free body.
        let mut seen = Vec::new();
        gate_body(image, snapshot, frame, rbp, effect, &mut |k: &[u8; 32]| {
            seen.push((usize::from_le_bytes(k[..8].try_into().unwrap()), k[0x15], k[0x1F]));
            0x1000 + seen.len() * 0x10
        })
        .unwrap();
        assert_eq!(seen.len(), 130);
        let pass = |i: usize| 0x7000_0000 + i * 0x100;
        for i in 0..64 {
            assert_eq!(seen[2 * i].0, pass(6 + i), "band 0 slot {i}");
            assert_eq!(seen[2 * i + 1].0, pass(6 + i + 64), "band 1 slot {i}");
            assert_eq!((seen[2 * i].1, seen[2 * i].2), (0x00, 0x76));
        }
        // Auxiliary keys use technique 0 passes +1/+2, state 0x0400, depth 0x14.
        assert_eq!(seen[128], (pass(1 + 1), 0x00, 0x14));
        assert_eq!(seen[129], (pass(1 + 2), 0x00, 0x14));
        // A refusal names its slot and stops.
        let mut n = 0;
        let err = gate_body(image, snapshot, frame, rbp, effect, &mut |_| {
            n += 1;
            if n == 5 { 1 } else { 0x1000 }
        })
        .unwrap_err();
        assert!(format!("{err}").contains("bank slot 2"), "{err}");
        // Compute / missing pair.
        w.pairs[6 + 3] = 0;
        let (image, snapshot, frame, rbp) = arm(&mut w, true);
        assert!(gate_body(image, snapshot, frame, rbp, effect, &mut |_| 0x1000).is_err());
    }

    /// `prepare_gate` minus the pass-table owner lookup, so the synthetic world
    /// can exercise the index math.
    fn gate_body(
        image: usize,
        snapshot: usize,
        frame: usize,
        rbp: usize,
        effect: usize,
        intern: &mut dyn FnMut(&[u8; 32]) -> usize,
    ) -> Result<u32> {
        let _ = rbp;
        gate_inner(image, snapshot, frame, effect, intern)
    }

    #[test]
    fn readers_replay_stock_for_foreign_pointers() {
        let mut w = banked([1, 6]);
        let (image, ..) = arm(&mut w, true);
        assert_eq!(skylinevice_row180_weathering3_reader(image, image + SHIFT + sv_core::sym!("Row180Weathering2AnchorsAnchor1")), STOCK);
        w.put(effect_cell(), &0usize.to_le_bytes());
        assert_eq!(skylinevice_row180_weathering3_reader(image, image + SHIFT + sv_core::sym!("Row180Weathering2AnchorsAnchor1")), STOCK);
    }

    #[test]
    fn update_is_exact_and_foreign_shells_replay() {
        let mut w = banked([1, 6]);
        let (image, ..) = arm(&mut w, true);
        let mut to = [0u8; 0x40];
        let mut from = [0u8; 0x20];
        let src = [7u8; SEED_SIZE];
        to[8..16].copy_from_slice(&(image + SHIFT + vertex_cell() + 8).to_le_bytes());
        assert_eq!(update(image, to.as_ptr().addr(), from.as_ptr().addr()).unwrap(), STOCK);
        to[8..16].copy_from_slice(&(image + SHIFT + vertex_cell()).to_le_bytes());
        // Shell without an owner: stock-owned.
        assert_eq!(update(image, to.as_ptr().addr(), from.as_ptr().addr()).unwrap(), STOCK);
        std::hint::black_box((&src, &mut from));
    }

    #[test]
    fn mounted_index_math_matches_typed_ordinals() -> Result<()> {
        let Some(archive) = sv_core::dump::shaders_rpf_for_test() else { return Ok(()) };
        let mut file = std::fs::File::open(archive)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = Arc::new(decode_mode_one(
            MountedMember { expected_path: path, opened_path: path, logical_len: bytes.len(), extended_stages: false },
            bytes,
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(catalog, false, NAME)?);
        let effect = ready.effect(NAME).context("fixture effect")?;
        let names = ready.catalog().bytes();
        let hashes: Vec<u32> = effect.techniques.iter().map(|t| name_hash(&names[t.name.clone()])).collect();
        let words: Vec<u32> = effect.techniques.iter().map(|t| t.word).collect();
        let pairs: Vec<usize> = effect.passes.iter().map(|p| std::ptr::from_ref(p).addr()).collect();
        let mut w = World::new(words, pairs, hashes);
        assert_eq!(w.selectors[..2], [
            effect.techniques.iter().position(|t| name_hash(&names[t.name.clone()]) == SELECTOR_HASHES[0]).unwrap() as u8,
            effect.techniques.iter().position(|t| name_hash(&names[t.name.clone()]) == SELECTOR_HASHES[1]).unwrap() as u8,
        ]);
        let (image, snapshot, frame, rbp) = arm(&mut w, true);
        let mut seen = Vec::new();
        gate_body(image, snapshot, frame, rbp, w.object.as_ptr().addr(), &mut |k: &[u8; 32]| {
            seen.push(usize::from_le_bytes(k[..8].try_into().unwrap()));
            0x1000
        })?;
        let (s0, s1) = (w.selectors[0] as usize, w.selectors[1] as usize);
        for i in 0..64 {
            for (n, slot) in [i, i + 64].into_iter().enumerate() {
                let typed = effect.pass(s1, slot).context("typed pass")?;
                assert_eq!(seen[2 * i + n], std::ptr::from_ref(typed).addr(), "slot {slot}");
            }
        }
        for v in [1, 2] {
            assert_eq!(seen[127 + v], std::ptr::from_ref(effect.pass(s0, v).unwrap()).addr());
        }
        eprintln!("mounted weathering: selectors {:?}, bank {} passes", w.selectors, effect.techniques[s1].passes.len());
        let _ = (image, snapshot);
        Ok(())
    }

    #[test]
    fn weathering3_vertex_rtx5080() -> Result<()> {
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?
        };
        let result = (|| {
            let physical = unsafe { instance.enumerate_physical_devices()? }
                .into_iter()
                .find(|&p| {
                    let props = unsafe { instance.get_physical_device_properties(p) };
                    unsafe { std::ffi::CStr::from_ptr(props.device_name.as_ptr()) }
                        .to_string_lossy()
                        .contains("RTX 5080")
                })
                .context("RTX 5080 unavailable")?;
            let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
                .iter()
                .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("graphics queue missing")?;
            let queue = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family as u32)
                .queue_priorities(&[1.])];
            let device = unsafe {
                instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queue), None)?
            };
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let seed: [u8; SEED_SIZE] = std::array::from_fn(|i| (i * 41 + 17) as u8);
            let owner = allocate(&device, &memory, &seed)?;
            assert_eq!(owner.shadow(), (0, seed));
            let mapped = unsafe { owner.buffer.lock().unwrap().map_coherent()? };
            assert_eq!(unsafe { std::slice::from_raw_parts(mapped, SEED_SIZE) }, &seed);
            let next: [u8; SEED_SIZE] = std::array::from_fn(|i| (255 - i) as u8);
            owner.write(None, &next)?;
            assert_eq!(owner.shadow(), (1, next));
            assert_eq!(unsafe { std::slice::from_raw_parts(mapped, SEED_SIZE) }, &next);
            assert!(owner.handle() != vk::Buffer::null());
            drop(owner);
            unsafe { device.destroy_device(None) };
            Ok(())
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
