//! Native thread render state block (design `docs/design/renderer-thread-state.md`).
//!
//! One zeroed block per guest render thread with the title's layout for the engine-state fields
//! of the renderer context (class `engine` in `docs/engine/renderer-boundary/fields.tsv`): slot
//! tables, dirty words, linked pass, declaration, streams, state ids, targets, viewport, scissor,
//! user-data dwords. Game-core code above the console frontier (render proxies, model drivers,
//! material binds, state helpers) stores into it unchanged; the native draw, dispatch and publish
//! owners read it.
//!
//! No console state is initialised: the DCB/ACB sub-objects, command backing, segment records,
//! descriptor arrays and deferred-operation records stay zero, so title code that encodes console
//! commands faults at its first packet write instead of running. The AGC imports the title reaches
//! with a command buffer inside a block are owned at their PLT entries (`skylinevice-arena-host`
//! `abi/startup_render_state_imports.rs`); those thunks test `rdi` against [`BLOCK_BOUNDS`].
//!
//! The block is installed at `[fs:0]-0x28` only inside a [`Scope`]; outside it the slot is null as
//! before.
//!
//! # Constructor stores ported (engine class only)
//!
//! Pseudo-C `D:/SkylineVice/target/pseudoc/<AA>/<ADDR>.c`, line numbers of that dump.
//!
//! | field | value | stock store |
//! |---|---|---|
//! | `+0x0` vptr | `DerivedRendererContextVtable 0A399028` | `03B2A6F0.c:27` stores the base vtable `0A398FA8`; `03B2A590.c:26` / `03B2A640.c:26` overwrite it with the derived one (final value) |
//! | `+0x73C0 + 0x40*i`, `i < 408` | `CameraConstantResourceRecordVtable 0A3DB3B0`, rest of each record zero | `03B2A6F0.c:28-36` (loop `0x73C8..0xD9C8` step 0x40, vptr at `rax-8`, two ymm zero stores) |
//! | `+0x8` (dword) | `-1` | `02C1FFD0.c:49` (class `unknown` in fields.tsv; it is the command-range word `SwitchRetailLegacyCommandRange` tests at `011F514A`) |
//! | `+0x12108` chain link | 0 | `03B2A6F0.c:70-72` only reads it (links a neighbour when non-zero) |
//! | `+0x12110` context id | native lane id | `03B2A6F0.c:57-69` claims the lowest free bit of `RendererContextFreeIdBitmap 0E3CF388` |
//! | `+0x12118` | `&RendererPackedSubmissionAccounting 0E384150` | `0851BED1..0851BEE2` (console-object class; deliberate exception, see [`ACCOUNTING_POINTER`]) |
//! | `+0x1218C` (byte) | 1 | `03B2A6F0.c:73` (`0023F890` tests `== 1`) |
//! | `+0x121E0`, `+0x12250`, `+0x122A0`, `+0x122A8`, `+0x12530`/`+0x12548` (32 B each), `+0x40..+0x58` | 0 | `03B2A590.c:14-23`, `03B2A2D0.c:44-49` (the block is zero already) |
//!
//! Not ported (console class): `+0x12130..+0x12160` command backing and credit words
//! (`03B2A6F0.c:40-44`, `02C20100` at `02C1FFD0.c:81-86`), `+0x12160` semaphore, `+0x12168`,
//! `+0x12178` release list, `+0x12192` mode byte, `+0x121B0` ACB slot, `+0x12528` embedded
//! `RetailVertexBufferOwnerVtable 0A3DB270` (`03B2A590.c:24`; class `console-object` in fields.tsv,
//! its backing is the 0x20000-byte count/stride buffer of `02C1FFD0.c:48`), `+0x12610..` DCB
//! sub-object and descriptor arrays (`03B2A2D0`, `08513E50`), `+0x49xxx` (`03B2A820.c:30-124`).
//!
//! # Credit words stay zero (deliberate)
//!
//! Stock sets `+0x12140 = 4` (`03B2A6F0.c:42`). The inlined post-draw credit check (106 copies;
//! `002EA36A..002EA38D`):
//! ```text
//! 002EA36A mov ecx,[r10+0x12140]      ; credit end
//! 002EA371 mov eax,[r10+0x12138]      ; backing size
//! 002EA378 sub ecx,[r10+0x1213C]      ; - credit start   (CF on borrow)
//! 002EA37F mov edx,0
//! 002EA384 cmovb edx,eax              ; wrapped: + size
//! 002EA387 shr eax,1
//! 002EA389 add ecx,edx
//! 002EA38B cmp ecx,eax
//! 002EA38D jbe 002E9DF5               ; used <= size/2: no rollover
//! 002EA393 ... call 011F7180          ; rollover (console)
//! ```
//! All three words zero: `ecx = 0`, `eax = 0`, `0 <= 0` takes the no-rollover branch. With the stock
//! `+0x12140 = 4` and no backing (size 0): `ecx = 4 > 0`, the rollover would be called. The gate in
//! front of it (`002EA358..002EA368`) reads byte 1 of `[[ctx+0x12118]]` (r15 loaded at `002E9E58`),
//! which is why `+0x12118` keeps the stock pointer.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Result, ensure};

/// Size and alignment of the title's context object (`03B2A59D`: `edi=0x49100, esi=0x100`).
pub const BLOCK_BYTES: usize = 0x49100;
pub const BLOCK_ALIGN: usize = 0x100;
/// Blocks in the slab. The title caps live contexts at 10 (`RendererContextFreeIdBitmap` seeded
/// `0x03FF` at `08504FBE`); one block per guest render thread stays below this.
pub const MAX_BLOCKS: usize = 16;
/// `[fs:0]-0x28`: the thread's renderer context slot.
pub const TLS_CONTEXT: usize = 0x28;
const PE_BIAS: usize = 0x10000;

// Engine-state fields the constructors set.
/// `+0x0`: vptr, `DerivedRendererContextVtable` (`03B2A590.c:26`).
pub const VPTR: usize = 0x0;
const DERIVED_VTABLE_VA: usize = 0x0A39_9028;
/// `+0x73C0`: 408 raw-range / camera-constant records of 0x40 bytes (`03B2A6F0.c:28-36`).
pub const CAMERA_RECORDS: usize = 0x73C0;
pub const CAMERA_RECORD_COUNT: usize = 408;
pub const CAMERA_RECORD_STRIDE: usize = 0x40;
const CAMERA_RECORD_VTABLE_VA: usize = 0x0A3D_B3B0;
/// `+0x8 = -1`: command-range / pass-kind word (`02C1FFD0.c:49`).
pub const PASS_KIND: usize = 0x8;
/// `+0x12110`: context id (lane id read by game code).
pub const CONTEXT_ID: usize = 0x12110;
/// `+0x12118`: pointer to the packed submission-accounting word (stock `&0E384150`, `0851BEE2`).
/// Console-object class, kept on purpose: the inlined post-draw credit check dereferences it
/// (`002E9E58 mov r15,[r10+0x12118]`, `002EA35E mov ecx,[r15]`).
pub const ACCOUNTING_POINTER: usize = 0x12118;
const ACCOUNTING_WORD_VA: usize = 0x0E38_4150;
/// `+0x1218C = 1` (`03B2A6F0.c:73`).
pub const BOOKKEEPING_ENABLE: usize = 0x1218C;

// Engine state the job-begin path resets ([`reset_job_state`]).
/// `+0x18`: last-flushed state pointer.
pub const LAST_FLUSHED_STATE: usize = 0x18;
/// `+0x20`: dirty mask 1.
pub const DIRTY_MASK_1: usize = 0x20;
/// `+0x121C0`: four f32, compared against `+0x12230`.
pub const BLEND_CONSTANT: usize = 0x121C0;
/// `+0x121E0..+0x12200` and `+0x12200..+0x12220`: cached state the reset inverts into the compare
/// caches `+0x12250` / `+0x12270`.
pub const CACHED_STATE: usize = 0x121E0;
pub const CACHED_STATE_HIGH: usize = 0x12200;
/// `+0x12210`: qword state word (all ones by default).
pub const STATE_MASK: usize = 0x12210;
/// `+0x12218`: dword, `0xFF` by default.
pub const STENCIL_MASKS: usize = 0x12218;
/// `+0x1221C`: byte raster state id.
pub const RASTER_STATE_ID: usize = 0x1221C;
/// `+0x1221E`: word depth-stencil state id.
pub const DEPTH_STENCIL_STATE_ID: usize = 0x1221E;
/// `+0x12228`: word blend / colour-mask state id.
pub const BLEND_STATE_ID: usize = 0x12228;
/// `+0x1222C`: dword toggle word (inverted into `+0x1229C` by the reset).
pub const TOGGLE_WORD: usize = 0x1222C;
/// Compare caches written by the reset.
pub const COMPARE_BLEND_CONSTANT: usize = 0x12230;
pub const COMPARE_ZERO_12240: usize = 0x12240;
pub const COMPARE_CACHED_STATE: usize = 0x12250;
pub const COMPARE_CACHED_STATE_HIGH: usize = 0x12270;
pub const COMPARE_STENCIL_MASKS: usize = 0x12288;
pub const COMPARE_RASTER_STATE_ID: usize = 0x1228C;
pub const COMPARE_DEPTH_STENCIL_STATE_ID: usize = 0x1228E;
pub const COMPARE_ZERO_12290: usize = 0x12290;
pub const COMPARE_12298: usize = 0x12298;
pub const COMPARE_TOGGLE_WORD: usize = 0x1229C;
pub const COMPARE_1229D: usize = 0x1229D;
/// `+0x123B0`: dirty mask 2 (the reset writes it as a qword); `+0x123B8`: pending merge word.
pub const DIRTY_MASK_2: usize = 0x123B0;
pub const DIRTY_MERGE: usize = 0x123B8;
/// `+0x12568`: dword of the derived target metrics.
pub const TARGET_METRIC_12568: usize = 0x12568;
/// `+0x12590..+0x125D0`: four 16-byte rows of derived target values.
pub const TARGET_RECIPROCALS: usize = 0x12590;
/// `+0x12608`: recipe-cache byte.
pub const RECIPE_BYTE_12608: usize = 0x12608;
/// `+0x1E728`: user-data slot-valid ymm; `+0x1E748`: min word.
pub const USER_DATA_VALID: usize = 0x1E728;
pub const USER_DATA_MIN: usize = 0x1E748;

/// `dword_9C7B790` (ELF rodata, broadcast at `011F5517`): f32 bits `0x34000000` (2^-23).
const RESET_EPSILON_BITS: u32 = 0x3400_0000;
/// `InitialAuxiliaryClearOne 09C7A2DC` (rodata, broadcast at `011E0685`): f32 bits `0x3F800000`.
const ONE: f32 = 1.0;
/// Title globals `ResetCameraAndDefaultConstantBinding 011E0630` reads (runtime state ids).
const STARTUP_COLOR_MASK_ALL_STATE_ID_VA: usize = 0x0E76_93F0; // word, 011E065C
const DEFAULT_DEPTH_STENCIL_STATE_ID_VA: usize = 0x0C03_6A3C; // word, 011E06CC
const STARTUP_RASTER_PRESET1_STATE_ID_VA: usize = 0x0E76_91C2; // byte, 011E075D

/// `[lo, hi)` of the allocated blocks. All blocks sit in one slab and `hi` grows with each block,
/// so the range covers blocks only; both are zero before the first block. The console-import
/// thunks compare their `rdi` against it.
pub static BLOCK_BOUNDS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

struct Slab {
    base: usize,
    /// Block index by guest TLS base. A block lives for the process (render threads are permanent).
    by_tls: HashMap<usize, usize>,
}

static SLAB: Mutex<Option<Slab>> = Mutex::new(None);

thread_local! {
    static INSTALLED: Cell<usize> = const { Cell::new(0) };
}

unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

/// Writes the constructor values of the engine-class fields into a zeroed block.
///
/// # Safety
/// `block` is a zeroed allocation of [`BLOCK_BYTES`]. `image` is only used for address arithmetic.
unsafe fn construct(block: usize, image: usize, lane: u32) {
    let at = |va: usize| image + PE_BIAS + va;
    unsafe {
        wr::<usize>(block + VPTR, at(DERIVED_VTABLE_VA));
        for record in 0..CAMERA_RECORD_COUNT {
            wr::<usize>(block + CAMERA_RECORDS + record * CAMERA_RECORD_STRIDE, at(CAMERA_RECORD_VTABLE_VA));
        }
        wr::<i32>(block + PASS_KIND, -1);
        wr::<u32>(block + CONTEXT_ID, lane);
        wr::<usize>(block + ACCOUNTING_POINTER, at(ACCOUNTING_WORD_VA));
        wr::<u8>(block + BOOKKEEPING_ENABLE, 1);
    }
}

fn block_for(image: usize, tls: usize, lane: u32) -> Result<usize> {
    let mut guard = SLAB.lock().unwrap_or_else(|p| p.into_inner());
    if guard.is_none() {
        let layout = std::alloc::Layout::from_size_align(BLOCK_BYTES * MAX_BLOCKS, BLOCK_ALIGN)?;
        // SAFETY: non-zero size; the slab is never freed.
        let base = unsafe { std::alloc::alloc_zeroed(layout) } as usize;
        ensure!(base != 0, "thread render state slab allocation failed");
        *guard = Some(Slab { base, by_tls: HashMap::new() });
    }
    let slab = guard.as_mut().expect("slab initialised above");
    if let Some(&index) = slab.by_tls.get(&tls) {
        return Ok(slab.base + index * BLOCK_BYTES);
    }
    let index = slab.by_tls.len();
    ensure!(index < MAX_BLOCKS, "thread render state: more than {MAX_BLOCKS} guest render threads");
    let block = slab.base + index * BLOCK_BYTES;
    // SAFETY: a zeroed, unused block of the slab.
    unsafe { construct(block, image, lane) };
    slab.by_tls.insert(tls, index);
    // The block is initialised before the bounds the thunks read include it.
    BLOCK_BOUNDS[0].store(slab.base, Ordering::Release);
    BLOCK_BOUNDS[1].store(block + BLOCK_BYTES, Ordering::Release);
    eprintln!("SkylineVice thread render state: block {block:#x} for guest thread tls {tls:#x} lane {lane} (engine state only, no console state)");
    Ok(block)
}

/// Return this guest thread's persistent block for an engine binding published
/// outside a render job. Leave TLS and the job's reset state untouched.
///
/// # Safety
/// `image` must identify the current title and `tls` the calling guest thread's
/// TLS base. Use the same lane as [`enter`]. Only the owning thread may access
/// the returned block, and only for engine state, never console commands.
pub unsafe fn block_for_publication(image: usize, tls: usize, lane: u32) -> Result<usize> {
    ensure!(image != 0 && tls != 0, "thread render publication without a title image or guest TLS");
    block_for(image, tls, lane)
}

/// The block that contains `addr`, if any (lock-free; any thread's block).
pub fn block_containing(addr: usize) -> Option<usize> {
    let lo = BLOCK_BOUNDS[0].load(Ordering::Acquire);
    let hi = BLOCK_BOUNDS[1].load(Ordering::Acquire);
    (lo != 0 && addr >= lo && addr < hi).then(|| lo + (addr - lo) / BLOCK_BYTES * BLOCK_BYTES)
}

/// Title values the job-begin reset stores (read from the title image at each reset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobDefaults {
    /// `StartupColorMaskAllStateId 0E7693F0` (word) -> `+0x12228`.
    pub blend_state_id: u16,
    /// `word_C036A3C` (word) -> `+0x1221E`.
    pub depth_stencil_state_id: u16,
    /// `StartupRasterPreset1StateId 0E7691C2` (byte) -> `+0x1221C`.
    pub raster_state_id: u8,
}

impl JobDefaults {
    /// Reads the three title globals.
    ///
    /// # Safety
    /// `image` is the mapped title image.
    pub unsafe fn from_image(image: usize) -> Self {
        let at = |va: usize| image + PE_BIAS + va;
        unsafe {
            Self {
                blend_state_id: rd(at(STARTUP_COLOR_MASK_ALL_STATE_ID_VA)),
                depth_stencil_state_id: rd(at(DEFAULT_DEPTH_STENCIL_STATE_ID_VA)),
                raster_state_id: rd(at(STARTUP_RASTER_PRESET1_STATE_ID_VA)),
            }
        }
    }
}

/// The engine-state resets a context gets when a job begins: render job type 32
/// `SwitchRangeAndResetRetailCameraBindings 011F50E0` runs `SwitchRetailLegacyCommandRange(ctx, 0)`
/// (`011F5100`) and tail-jumps to `ResetCameraAndDefaultConstantBinding 011E0630` (`011F5106`).
/// Only the engine-class stores of both are applied; the console stores in the same blocks
/// (`+0x12140`, `+0x12178/+0x12180`, the `+0x125F0/+0x125F8` segment-record pointers, `+0x12658`,
/// `+0x49040..+0x49067`, the segment record itself) are not. Does nothing unless `ctx` is a block.
///
/// `BindRenderPhaseDefaultState 011E6BB0` is not a fixed reset: its context stores are the
/// camera's viewport (`011E7A97..011E7AFB`: `+0x121E8..+0x12200` from `camera+0x718`, bit 27 of
/// `+0x123B0`) and the camera constant binding; the title (or the job owner) runs it itself.
///
/// `image` must be the mapped title image (the three default state ids are read from it).
pub fn reset_job_state(ctx: usize, image: usize) {
    if !is_state_block(ctx) || image == 0 {
        return;
    }
    // SAFETY: `ctx` is a live block; `image` per the contract above.
    unsafe {
        let defaults = JobDefaults::from_image(image);
        reset_job_state_with(ctx, defaults);
    }
}

/// [`reset_job_state`] with explicit title defaults; no block check.
///
/// # Safety
/// `ctx` points to [`BLOCK_BYTES`] writable bytes.
pub unsafe fn reset_job_state_with(ctx: usize, defaults: JobDefaults) {
    unsafe {
        // SwitchRetailLegacyCommandRange 011F5120, state reset block (011F5449..011F55BD), in order.
        let epsilon = f32::from_bits(RESET_EPSILON_BITS);
        wr::<[u64; 4]>(ctx + USER_DATA_VALID, [0; 4]); // 011F54D5 (ymm0 zeroed at 011F5449)
        wr::<u32>(ctx + USER_DATA_MIN, 0); // 011F54DE
        let cached: [u64; 4] = rd(ctx + CACHED_STATE); // 011F54F3: vpxor with all ones
        wr::<[u64; 4]>(ctx + COMPARE_CACHED_STATE, cached.map(|q| !q)); // 011F54FC
        let cached_high: [u64; 4] = rd(ctx + CACHED_STATE_HIGH); // 011F5505
        wr::<[u64; 4]>(ctx + COMPARE_CACHED_STATE_HIGH, cached_high.map(|q| !q)); // 011F550E
        let toggle: u32 = rd(ctx + TOGGLE_WORD); // 011F5520
        wr::<u32>(ctx + COMPARE_TOGGLE_WORD, !toggle); // 011F5529
        wr::<u8>(ctx + COMPARE_RASTER_STATE_ID, 0xFF); // 011F553A (sil = 0xFF at 011F546D)
        wr::<u16>(ctx + COMPARE_DEPTH_STENCIL_STATE_ID, 0x1FF); // 011F5541
        wr::<u32>(ctx + COMPARE_12298, 0x0100_01FF); // 011F554B
        wr::<u8>(ctx + COMPARE_1229D, 0xFF); // 011F5556
        wr::<[u64; 2]>(ctx + COMPARE_ZERO_12240, [0; 2]); // 011F555D (xmm1 zeroed at 011F5470)
        wr::<[f32; 4]>(ctx + COMPARE_BLEND_CONSTANT, [epsilon; 4]); // 011F5517 / 011F5569
        wr::<u64>(ctx + COMPARE_ZERO_12290, 0); // 011F5572 (rax = 0 at 011F5495)
        wr::<u64>(ctx + DIRTY_MASK_2, 0x3FF_FFFD_FFFF); // 011F54B2 / 011F5579
        wr::<u64>(ctx + DIRTY_MERGE, 0x372_0002_F0FF); // 011F5530 / 011F5580
        wr::<u32>(ctx + TARGET_METRIC_12568, 0); // 011F5587
        for row in 0..4 {
            wr::<[f32; 4]>(ctx + TARGET_RECIPROCALS + 16 * row, [epsilon; 4]); // 011F558E..011F55A9
        }
        wr::<u8>(ctx + RECIPE_BYTE_12608, 0); // 011F55B2
        wr::<u64>(ctx + LAST_FLUSHED_STATE, 0); // 011F55B9
        let dirty: u64 = rd(ctx + DIRTY_MASK_1);
        wr::<u64>(ctx + DIRTY_MASK_1, dirty | 0xFF_FFFF_FFFF); // 011F54E9 / 011F55BD

        // ResetCameraAndDefaultConstantBinding 011E0630, context state ids (011E0653..011E076F).
        let or_dirty_byte_2 = |ctx: usize| {
            let byte: u8 = rd(ctx + DIRTY_MASK_2 + 2);
            wr::<u8>(ctx + DIRTY_MASK_2 + 2, byte | 0x20);
        };
        let set_dirty_bit = |ctx: usize, bit: u32, set: bool| {
            let mask: u64 = rd(ctx + DIRTY_MASK_2);
            wr::<u64>(ctx + DIRTY_MASK_2, if set { mask | 1 << bit } else { mask & !(1u64 << bit) });
        };
        if rd::<u16>(ctx + BLEND_STATE_ID) != defaults.blend_state_id {
            wr::<u16>(ctx + BLEND_STATE_ID, defaults.blend_state_id); // 011E0806
            or_dirty_byte_2(ctx); // 011E080D
        }
        // 011E068E vcmpneqps: an unordered lane counts as not equal, as `!=` on f32 does.
        let blend: [f32; 4] = rd(ctx + BLEND_CONSTANT);
        if blend.iter().any(|&lane| lane != ONE) {
            wr::<[f32; 4]>(ctx + BLEND_CONSTANT, [ONE; 4]); // 011E0845
            let compare: [f32; 4] = rd(ctx + COMPARE_BLEND_CONSTANT);
            set_dirty_bit(ctx, 26, compare.iter().any(|&lane| lane != ONE)); // 011E084D..011E086F / 011E0E66
        }
        if rd::<u64>(ctx + STATE_MASK) != u64::MAX {
            wr::<u64>(ctx + STATE_MASK, u64::MAX); // 011E08B9
            or_dirty_byte_2(ctx); // 011E08C4
        }
        if rd::<u16>(ctx + DEPTH_STENCIL_STATE_ID) != defaults.depth_stencil_state_id {
            wr::<u16>(ctx + DEPTH_STENCIL_STATE_ID, defaults.depth_stencil_state_id); // 011E06DC
            let differs = rd::<u16>(ctx + COMPARE_DEPTH_STENCIL_STATE_ID) != defaults.depth_stencil_state_id;
            set_dirty_bit(ctx, 20, differs); // 011E06EA..011E06FE / 011E0C79
        }
        if rd::<u32>(ctx + STENCIL_MASKS) != 0xFF {
            wr::<u32>(ctx + STENCIL_MASKS, 0xFF); // 011E0724
            let differs = rd::<u32>(ctx + COMPARE_STENCIL_MASKS) != 0xFF;
            set_dirty_bit(ctx, 25, differs); // 011E072A..011E0748 / 011E0C85
        }
        if rd::<u8>(ctx + RASTER_STATE_ID) != defaults.raster_state_id {
            wr::<u8>(ctx + RASTER_STATE_ID, defaults.raster_state_id); // 011E0819
            let differs = rd::<u8>(ctx + COMPARE_RASTER_STATE_ID) != defaults.raster_state_id;
            set_dirty_bit(ctx, 19, differs); // 011E0826..011E0839 / 011E0E5A
        }
    }
}

/// The installed block for the lifetime of the value; the previous slot value is restored on drop.
pub struct Scope {
    tls: usize,
    previous: usize,
    previous_installed: usize,
    block: usize,
}

impl Scope {
    /// Address game code sees as its renderer context.
    pub fn ctx(&self) -> usize {
        self.block
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        // SAFETY: `tls` is this thread's guest TLS base (checked by `enter`'s caller contract).
        unsafe { ((self.tls - TLS_CONTEXT) as *mut usize).write_unaligned(self.previous) };
        INSTALLED.set(self.previous_installed);
    }
}

/// Installs this thread's block at `[fs:0]-0x28` and applies the job-begin resets
/// ([`reset_job_state`]).
///
/// `image` is the mapped title image; `tls` must be the guest TLS base (`fs:0`) of the calling
/// thread; `lane` is the native lane id published as the context id.
pub fn enter(image: usize, tls: usize, lane: u32) -> Result<Scope> {
    ensure!(image != 0 && tls != 0, "thread render state without a title image or guest TLS");
    let block = block_for(image, tls, lane)?;
    // SAFETY: caller contract; the slot is a qword of the thread's static TLS block.
    let previous = unsafe { ((tls - TLS_CONTEXT) as *const usize).read_unaligned() };
    // A fresh job starts without a selected pass kind, as a fresh context does.
    // SAFETY: live block.
    unsafe {
        ((block + PASS_KIND) as *mut i32).write_unaligned(-1);
        ((tls - TLS_CONTEXT) as *mut usize).write_unaligned(block);
    }
    reset_job_state(block, image);
    let previous_installed = INSTALLED.replace(block);
    Ok(Scope { tls, previous, previous_installed, block })
}

/// The block installed on this thread, if a [`Scope`] is live.
pub fn current() -> Option<usize> {
    let block = INSTALLED.get();
    (block != 0).then_some(block)
}

/// `ctx` is a native state block (of any thread).
pub fn is_state_block(ctx: usize) -> bool {
    ctx != 0 && block_containing(ctx) == Some(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    const IDS: JobDefaults = JobDefaults { blend_state_id: 0x0123, depth_stencil_state_id: 0x0045, raster_state_id: 0x07 };

    /// A fake title image: one zeroed buffer spanning the three default-id globals
    /// (`0C036A3C..0E7693F0`), with the image base computed so those VAs land inside it.
    fn fake_image() -> usize {
        static IMAGE: OnceLock<usize> = OnceLock::new();
        *IMAGE.get_or_init(|| {
            let lo = PE_BIAS + DEFAULT_DEPTH_STENCIL_STATE_ID_VA;
            let span = STARTUP_COLOR_MASK_ALL_STATE_ID_VA - DEFAULT_DEPTH_STENCIL_STATE_ID_VA + 0x10;
            let buffer = Box::leak(vec![0u8; span].into_boxed_slice()).as_mut_ptr() as usize;
            assert!(buffer > lo, "test buffer below the fake image bias");
            let image = buffer - lo;
            unsafe {
                wr::<u16>(image + PE_BIAS + STARTUP_COLOR_MASK_ALL_STATE_ID_VA, IDS.blend_state_id);
                wr::<u16>(image + PE_BIAS + DEFAULT_DEPTH_STENCIL_STATE_ID_VA, IDS.depth_stencil_state_id);
                wr::<u8>(image + PE_BIAS + STARTUP_RASTER_PRESET1_STATE_ID_VA, IDS.raster_state_id);
            }
            image
        })
    }

    /// A fake guest TLS base (leaked, so every test gets its own block): the slot sits 0x28 below.
    fn fake_tls() -> usize {
        Box::leak(vec![0usize; 64].into_boxed_slice()).as_mut_ptr() as usize + 32 * 8
    }

    #[test]
    fn publication_preserves_tls_and_carries_storage_and_dirty_bits_into_the_next_job() {
        let image = fake_image();
        let tls = fake_tls();
        let slot = 0x40 + 8 * 0x11;
        unsafe {
            let block = block_for_publication(image, tls, 3).unwrap();
            wr::<i32>(block + PASS_KIND, 7);
            wr::<usize>(block + slot, 0x1234);
            wr::<u64>(block + 0x20, 4);
            assert_eq!(block_for_publication(image, tls, 3).unwrap(), block);
            assert_eq!(rd::<i32>(block + PASS_KIND), 7, "no job reset at publication");
            assert_eq!(rd::<usize>(tls - TLS_CONTEXT), 0);
            assert_eq!(current(), None);
            let scope = enter(image, tls, 3).unwrap();
            assert_eq!(scope.ctx(), block);
            assert_eq!(rd::<i32>(block + PASS_KIND), -1);
            assert_eq!(rd::<usize>(block + slot), 0x1234);
            assert_eq!(rd::<u64>(block + 0x20) & 4, 4);
        }
    }

    #[test]
    fn scope_installs_and_restores_the_slot() {
        let image = fake_image();
        let tls = fake_tls();
        assert!(current().is_none());
        {
            let scope = enter(image, tls, 3).unwrap();
            let ctx = scope.ctx();
            assert_eq!(unsafe { rd::<usize>(tls - TLS_CONTEXT) }, ctx);
            assert_eq!(current(), Some(ctx));
            assert!(is_state_block(ctx));
            assert_eq!(unsafe { rd::<u32>(ctx + CONTEXT_ID) }, 3);
            assert_eq!(unsafe { rd::<i32>(ctx + PASS_KIND) }, -1);
            assert_eq!(unsafe { rd::<usize>(ctx + ACCOUNTING_POINTER) }, image + PE_BIAS + ACCOUNTING_WORD_VA);
            // Console state stays zero: DCB cursor and reserve tail.
            assert_eq!(unsafe { rd::<[u64; 2]>(ctx + 0x12620) }, [0, 0]);
            // The same thread gets the same block again.
            let inner = enter(image, tls, 3).unwrap();
            assert_eq!(inner.ctx(), ctx);
        }
        assert_eq!(unsafe { rd::<usize>(tls - TLS_CONTEXT) }, 0);
        assert!(current().is_none());
        assert!(!is_state_block(0));
    }

    #[test]
    fn constructor_values_on_engine_fields_only() {
        let image = fake_image();
        let scope = enter(image, fake_tls(), 5).unwrap();
        let ctx = scope.ctx();
        unsafe {
            assert_eq!(rd::<usize>(ctx + VPTR), image + PE_BIAS + DERIVED_VTABLE_VA);
            for record in [0, 1, 200, CAMERA_RECORD_COUNT - 1] {
                let at = ctx + CAMERA_RECORDS + record * CAMERA_RECORD_STRIDE;
                assert_eq!(rd::<usize>(at), image + PE_BIAS + CAMERA_RECORD_VTABLE_VA);
                assert_eq!(rd::<[u64; 7]>(at + 8), [0; 7]);
            }
            // 0xD9C0, after the last record, is not a record.
            assert_eq!(rd::<usize>(ctx + CAMERA_RECORDS + CAMERA_RECORD_COUNT * CAMERA_RECORD_STRIDE), 0);
            assert_eq!(rd::<u8>(ctx + BOOKKEEPING_ENABLE), 1);
            // Console fields stay zero: credit words, semaphore, mode byte, ACB slot, embedded
            // vertex-buffer owner vptr, claim counter.
            assert_eq!(rd::<[u32; 3]>(ctx + 0x12138), [0, 0, 0]);
            assert_eq!(rd::<u64>(ctx + 0x12160), 0);
            assert_eq!(rd::<u8>(ctx + 0x12192), 0);
            assert_eq!(rd::<u32>(ctx + 0x121B0), 0);
            assert_eq!(rd::<u64>(ctx + 0x12528), 0);
            assert_eq!(rd::<u64>(ctx + 0x490C8), 0);
        }
    }

    #[test]
    fn credit_check_takes_the_no_rollover_branch() {
        // 002EA36A..002EA38D on the block's credit words: true = `jbe` taken (no rollover).
        let check = |end: u32, size: u32, start: u32| {
            let (used, borrow) = end.overflowing_sub(start);
            used.wrapping_add(if borrow { size } else { 0 }) <= size >> 1
        };
        let scope = enter(fake_image(), fake_tls(), 6).unwrap();
        let ctx = scope.ctx();
        let (size, start, end) = unsafe { (rd::<u32>(ctx + 0x12138), rd::<u32>(ctx + 0x1213C), rd::<u32>(ctx + 0x12140)) };
        assert!(check(end, size, start));
        // The stock constructor value (+0x12140 = 4) would roll over.
        assert!(!check(4, 0, 0));
    }

    #[test]
    fn job_reset_on_enter_and_again() {
        let image = fake_image();
        let scope = enter(image, fake_tls(), 7).unwrap();
        let ctx = scope.ctx();
        let epsilon = f32::from_bits(RESET_EPSILON_BITS);
        unsafe {
            // `enter` applied the defaults.
            assert_eq!(rd::<u16>(ctx + BLEND_STATE_ID), IDS.blend_state_id);
            assert_eq!(rd::<[f32; 4]>(ctx + BLEND_CONSTANT), [1.0; 4]);
            assert_eq!(rd::<u64>(ctx + STATE_MASK), u64::MAX);
            assert_eq!(rd::<u16>(ctx + DEPTH_STENCIL_STATE_ID), IDS.depth_stencil_state_id);
            assert_eq!(rd::<u32>(ctx + STENCIL_MASKS), 0xFF);
            assert_eq!(rd::<u8>(ctx + RASTER_STATE_ID), IDS.raster_state_id);
            // Title state written during a job.
            wr::<u64>(ctx + CACHED_STATE, 0x1122_3344_5566_7788);
            wr::<u64>(ctx + STATE_MASK, 0);
            wr::<u32>(ctx + TOGGLE_WORD, 0x0000_0101);
            wr::<u64>(ctx + DIRTY_MASK_1, 0x100_0000_0000);
            wr::<u64>(ctx + LAST_FLUSHED_STATE, 0xDEAD);
            wr::<[u32; 8]>(ctx + USER_DATA_VALID, [9; 8]);
            wr::<u32>(ctx + USER_DATA_MIN, 9);
            reset_job_state(ctx, image);

            assert_eq!(rd::<[u64; 4]>(ctx + USER_DATA_VALID), [0; 4]);
            assert_eq!(rd::<u32>(ctx + USER_DATA_MIN), 0);
            assert_eq!(rd::<u64>(ctx + COMPARE_CACHED_STATE), !0x1122_3344_5566_7788u64);
            // The inverted copy of +0x12210 is taken before 011E0630 sets it to all ones.
            assert_eq!(rd::<u64>(ctx + COMPARE_CACHED_STATE_HIGH + 0x10), u64::MAX);
            assert_eq!(rd::<u64>(ctx + STATE_MASK), u64::MAX);
            assert_eq!(rd::<u32>(ctx + COMPARE_TOGGLE_WORD), 0xFFFF_FFFE);
            assert_eq!(rd::<u8>(ctx + COMPARE_RASTER_STATE_ID), 0xFF);
            assert_eq!(rd::<u16>(ctx + COMPARE_DEPTH_STENCIL_STATE_ID), 0x1FF);
            assert_eq!(rd::<u32>(ctx + COMPARE_12298), 0x0100_01FF);
            assert_eq!(rd::<[f32; 4]>(ctx + COMPARE_BLEND_CONSTANT), [epsilon; 4]);
            assert_eq!(rd::<[f32; 4]>(ctx + TARGET_RECIPROCALS + 0x30), [epsilon; 4]);
            assert_eq!(rd::<u64>(ctx + DIRTY_MERGE), 0x372_0002_F0FF);
            assert_eq!(rd::<u64>(ctx + LAST_FLUSHED_STATE), 0);
            assert_eq!(rd::<u64>(ctx + DIRTY_MASK_1), 0x1FF_FFFF_FFFF);
        }
        // Not a block: untouched.
        let mut other = vec![0u8; 0x200];
        reset_job_state(other.as_mut_ptr() as usize, image);
        assert!(other.iter().all(|&b| b == 0));
    }

    #[test]
    fn job_reset_dirty_bits_follow_the_compare_caches() {
        // A zeroed context: every default differs from the stored value. The compare caches after
        // the 011F5120 block hold 0x1FF (depth-stencil) and 0xFF (raster), so defaults equal to
        // those clear bits 20 and 19; the blend compare (2^-23) and the stencil compare
        // (~0 from the inverted zero) differ, so bits 26 and 25 stay set.
        let mut ctx = vec![0u8; BLOCK_BYTES];
        let base = ctx.as_mut_ptr() as usize;
        let defaults = JobDefaults { blend_state_id: 1, depth_stencil_state_id: 0x1FF, raster_state_id: 0xFF };
        unsafe {
            reset_job_state_with(base, defaults);
            let expected = 0x3FF_FFFD_FFFFu64 & !(1 << 20) & !(1 << 19);
            assert_eq!(rd::<u64>(base + DIRTY_MASK_2), expected);
            assert_eq!(rd::<u16>(base + BLEND_STATE_ID), 1);
            assert_eq!(rd::<u32>(base + COMPARE_STENCIL_MASKS), u32::MAX);
        }
        drop(ctx);
    }

    #[test]
    fn block_containing_maps_interior_addresses() {
        let scope = enter(fake_image(), fake_tls(), 8).unwrap();
        let ctx = scope.ctx();
        assert_eq!(block_containing(ctx), Some(ctx));
        assert_eq!(block_containing(ctx + 0x12610), Some(ctx));
        assert_eq!(block_containing(ctx + BLOCK_BYTES - 1), Some(ctx));
        assert!(!is_state_block(ctx + 0x12610));
        let lo = BLOCK_BOUNDS[0].load(Ordering::Acquire);
        let hi = BLOCK_BOUNDS[1].load(Ordering::Acquire);
        assert_eq!((hi - lo) % BLOCK_BYTES, 0);
        assert_eq!(block_containing(hi), None);
        assert_eq!(block_containing(lo - 1), None);
        assert_eq!(block_containing(0x1234), None);
    }
}
