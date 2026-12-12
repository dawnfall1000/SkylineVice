//! Transient publishers on the native thread render state block (design
//! `docs/design/renderer-thread-state.md`, order of work item 4).
//!
//! Three title functions put CPU data "into the command buffer" and publish a record for it:
//!
//! | function | ELF VA | native export |
//! |---|---|---|
//! | `PublishTransientShaderConstantRecord(ctx, id, src, bytes)` | `00090520` | [`skylinevice_render_state_publish_constant`] |
//! | `UploadAndBindTransientBufferViewDcb(ctx, slot, src, bytes, stride, fmt)` | `00090C10` | [`skylinevice_render_state_publish_buffer_view`] |
//! | `UploadAndBindTransientTypedBufferViewDcb(ctx+0x12610, slot, src, fill, size, stride, fmt)` | `08535B30` | [`skylinevice_render_state_publish_typed_buffer_view`] |
//!
//! Stock reserves the memory top-down from the command buffer (`p = ([ctx+0x12628] - size) & ~0xF`,
//! rollover against `ctx+0x12620/+0x12640`), bumps the refcount of the command segment that holds `p`
//! (`RendererLegacyStorageBaseInput+1` entry `+32`), copies the data and fills the slot record. On the
//! thread render state block no command memory exists, so the only change here is the memory source:
//! the same size at the same 16-byte alignment comes from a native per-thread arena (CPU memory owned
//! by Rust, stable addresses, chained chunks that never move). Rollover, segment refcount and segment
//! release are console code and are dropped. Every engine-visible store (slot tables, record cells,
//! dirty bits, descriptor words) is the stock store with the stock value.
//!
//! # Return value
//!
//! Stock returns the reserved address and every caller hands it to
//! `ReplaceLegacy{Constant,Texture}SlotRefAndRelease(ctx, group, rec)` (207 of 227 constant call sites
//! and 26 of 60 buffer-view call sites; `002EBB00.c:359-362`, `002EC5A0.c:40-43`), which stores it in the
//! per-slot release table (`ctx+0xDAC0+8*group` / `ctx+0xE780+8*group`). A non-null entry makes the
//! next replace (an inlined copy in title code) compute `(rec - RendererLegacyStorageBaseInput) %
//! CommandSegmentSize` and decrement a segment refcount of the console pool, so an arena address there
//! corrupts title memory. The block keeps those tables zero: the exports return 0 for the `rec` value
//! ([`RETURN_PUBLISHED_ADDRESS`] = false). The published address is `record+0x18` (constants) or the
//! descriptor words (buffer views), which is what the reader resolves.
//!
//! # Lifetime
//!
//! The draw path copies constant bytes into Vulkan buffers when it builds a draw, so a frame's bytes
//! stay valid until its recording retired: [`Arena::enter_frame`] moves the chunks of the previous
//! generation to an in-flight list and recycles them once `frame_generation_retired` reports the
//! generation done (aborted generations count as done).

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, Once};

use anyhow::{Context, Result, ensure};
use sv_prim::startup_reader_draws::{SlotKey, SlotView, Table};

use super::title_mem::TitleMemory;

// ---------------------------------------------------------------- context layout (engine class)

/// `ctx+0x20` dirty mask 1: bit `slot&3` = class-0 (table A) route, `0x1000 << (id&3)` = class-3.
const CTX_DIRTY: usize = 0x20;
/// `ctx+0x40+8*group`: class-0 bound-pointer table A (1,840 groups, to `0x39C0`).
const CTX_SLOTS_A: usize = 0x40;
const SLOT_A_GROUPS: usize = 1840;
/// `ctx+0x5540+8*group`: class-3 bound-pointer table F (408 groups, to `0x6200`).
const CTX_SLOTS_F: usize = 0x5540;
/// `ctx+0x6200+2*group`: per-slot length cells A (zeroed on every bind).
const CTX_PENDING_A: usize = 0x6200;
/// `ctx+0x7080+2*group`: per-slot length cells B (zeroed on every bind).
const CTX_PENDING_F: usize = 0x7080;
/// `ctx+0x73C0+0x40*group`: raw-range constant resource records, 408 x 64 B.
const CTX_CONST_RECORDS: usize = 0x73C0;
const CONST_GROUPS: usize = 408;
const RECORD_BYTES: usize = 0x40;
/// Constant record cells: `+8` vec4 count, `+0xC` flags, `+0x18` address.
const REC_VEC4: usize = 8;
const REC_FLAGS: usize = 0xC;
const REC_ADDRESS: usize = 0x18;
/// `ctx+0xDAC0+8*group`: previous-record table written by `ReplaceLegacyConstantSlotRefAndRelease`
/// (`009308D0`: `*(a1 + 8*a2 + 56000)`).
const CTX_RELEASE_CONST: usize = 0xDAC0;
/// `ctx+0xE780+8*group`: per-slot record table written by `ReplaceLegacyTextureSlotRefAndRelease`
/// (`0092E0D0`: `*(a1 + 8*a2 + 59264)`).
const CTX_RELEASE_TEXTURE: usize = 0xE780;
/// `ctx+0x1E840+32*group`: inline buffer-view records; `+0x18` is the descriptor pointer.
const CTX_INLINE_RECORDS: usize = 0x1E840;
const INLINE_BYTES: usize = 32;
const INLINE_DESCRIPTOR: usize = 0x18;
/// The DCB sub-object address handed to `08535B30` is `ctx + 0x12610` (`a1 - 9410` qwords).
pub(crate) const DCB_OFFSET: usize = 0x12610;

/// Engine format code of the raw branch (`fmt == 39`).
const FORMAT_RAW: u8 = 39;
const W3_RAW: u32 = 0x3000_5004;
const W3_STRUCTURED: u32 = 0x0000_5204;

/// Stock returns the reserved address; the callers store it in the console release tables (see the
/// module documentation), so the block returns 0 instead.
pub(crate) const RETURN_PUBLISHED_ADDRESS: bool = false;

// ---------------------------------------------------------------------------------- the arena

const CHUNK_ALIGN: usize = 4096;
/// First and growth chunk size (start 32 MiB, chained).
pub(crate) const DEFAULT_CHUNK_BYTES: usize = 32 << 20;
/// Log once when a thread holds this many chunks without a frame reset.
const GROWTH_WARNING: usize = 8;
/// Retired chunks kept for reuse.
const MAX_FREE_CHUNKS: usize = 8;

struct Chunk {
    base: usize,
    cap: usize,
    used: usize,
}

// SAFETY: a chunk is an owned heap allocation; access goes through its arena.
unsafe impl Send for Chunk {}

impl Chunk {
    fn new(cap: usize) -> Result<Self> {
        let cap = cap.checked_next_multiple_of(CHUNK_ALIGN).context("arena chunk size")?;
        let layout = std::alloc::Layout::from_size_align(cap, CHUNK_ALIGN)?;
        // SAFETY: non-zero size; freed in Drop.
        let base = unsafe { std::alloc::alloc(layout) } as usize;
        ensure!(base != 0, "transient arena chunk of {cap:#x} bytes: allocation failed");
        Ok(Self { base, cap, used: 0 })
    }

    /// `(end - size) & ~0xF` of the stock reserve, bump-up: 16-byte aligned start.
    fn take(&mut self, size: usize) -> Option<usize> {
        let start = self.used.checked_next_multiple_of(16)?;
        let end = start.checked_add(size)?;
        (end <= self.cap).then(|| {
            self.used = end;
            self.base + start
        })
    }

    fn contains(&self, address: usize) -> bool {
        address >= self.base && address < self.base + self.cap
    }
}

impl Drop for Chunk {
    fn drop(&mut self) {
        if let Ok(layout) = std::alloc::Layout::from_size_align(self.cap, CHUNK_ALIGN) {
            // SAFETY: allocated in `new` with the same layout.
            unsafe { std::alloc::dealloc(self.base as *mut u8, layout) };
        }
    }
}

/// One guest thread's transient memory. `K` is the frame generation key.
pub(crate) struct Arena<K: Copy + PartialEq> {
    chunk_bytes: usize,
    active: Vec<Chunk>,
    in_flight: VecDeque<(K, Vec<Chunk>)>,
    free: Vec<Chunk>,
    open: Option<K>,
    /// 16 bytes per inline buffer-view record (the descriptor storage `[record+0x18]` points to).
    descriptors: Option<Chunk>,
    warned: bool,
}

impl<K: Copy + PartialEq> Arena<K> {
    pub(crate) fn new(chunk_bytes: usize) -> Self {
        Self { chunk_bytes, active: Vec::new(), in_flight: VecDeque::new(), free: Vec::new(), open: None, descriptors: None, warned: false }
    }

    /// `size` bytes at a 16-byte aligned stable address.
    pub(crate) fn alloc(&mut self, size: u32) -> Result<usize> {
        let size = (size as usize).max(1);
        if let Some(address) = self.active.last_mut().and_then(|chunk| chunk.take(size)) {
            return Ok(address);
        }
        let mut chunk = match self.free.iter().position(|chunk| chunk.cap >= size) {
            Some(index) => {
                let mut chunk = self.free.swap_remove(index);
                chunk.used = 0;
                chunk
            }
            None => Chunk::new(self.chunk_bytes.max(size))?,
        };
        let address = chunk.take(size).context("fresh arena chunk cannot hold the request")?;
        self.active.push(chunk);
        if self.active.len() >= GROWTH_WARNING && !self.warned {
            self.warned = true;
            eprintln!(
                "SkylineVice transient publish: {} arena chunks live without a frame reset (enter_frame is not reaching this thread); \
                 memory keeps growing (logged once)",
                self.active.len()
            );
        }
        Ok(address)
    }

    /// Descriptor storage for inline buffer-view group `group` (16 bytes, stable).
    pub(crate) fn descriptor(&mut self, group: usize) -> Result<usize> {
        ensure!(group < SLOT_A_GROUPS, "buffer-view group {group:#x} is outside the 1,840 inline records");
        if self.descriptors.is_none() {
            let mut chunk = Chunk::new(SLOT_A_GROUPS * 16)?;
            // SAFETY: freshly allocated chunk.
            unsafe { std::ptr::write_bytes(chunk.base as *mut u8, 0, chunk.cap) };
            chunk.used = chunk.cap;
            self.descriptors = Some(chunk);
        }
        Ok(self.descriptors.as_ref().map_or(0, |chunk| chunk.base) + 16 * group)
    }

    /// A new frame generation begins: the previous generation's chunks become in flight and the
    /// in-flight ones whose recording retired are recycled. `retired(key)` is a poll, never a wait.
    pub(crate) fn enter_frame(&mut self, key: K, retired: &mut dyn FnMut(K) -> bool) {
        if self.open != Some(key) {
            if let Some(previous) = self.open.replace(key) {
                let chunks = std::mem::take(&mut self.active);
                if !chunks.is_empty() {
                    self.in_flight.push_back((previous, chunks));
                }
            }
        }
        while let Some(&(front, _)) = self.in_flight.front() {
            if !retired(front) {
                break;
            }
            if let Some((_, chunks)) = self.in_flight.pop_front() {
                for mut chunk in chunks {
                    chunk.used = 0;
                    if self.free.len() < MAX_FREE_CHUNKS {
                        self.free.push(chunk);
                    }
                }
            }
        }
        if self.active.is_empty() {
            self.warned = false;
        }
    }

    /// `address` lies in memory this arena owns (live or in flight).
    pub(crate) fn owns(&self, address: usize) -> bool {
        self.active.iter().any(|c| c.contains(address))
            || self.in_flight.iter().any(|(_, chunks)| chunks.iter().any(|c| c.contains(address)))
    }

    pub(crate) fn chunk_count(&self) -> usize {
        self.active.len()
    }

    pub(crate) fn in_flight_count(&self) -> usize {
        self.in_flight.len()
    }
}

// -------------------------------------------------------------------------------- allocation seam

/// The memory source of the publishers: the live per-thread arena, or a test double.
pub(crate) trait Transient {
    fn alloc(&mut self, size: u32) -> Result<usize>;
    fn descriptor(&mut self, group: usize) -> Result<usize>;
}

impl<K: Copy + PartialEq> Transient for Arena<K> {
    fn alloc(&mut self, size: u32) -> Result<usize> {
        Arena::alloc(self, size)
    }
    fn descriptor(&mut self, group: usize) -> Result<usize> {
        Arena::descriptor(self, group)
    }
}

// ----------------------------------------------------------------------------------- the ports

pub(crate) fn log_once(key: &'static str, detail: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once(key, 0, || format!("SkylineVice transient publish: {} (logged once)", detail()));
}

/// Copies `len` bytes `src -> dst` through `mem` (a null `src` zero-fills: stock would fault).
fn copy_bytes<M: TitleMemory + ?Sized>(mem: &mut M, dst: usize, src: usize, len: usize) -> Result<()> {
    const STEP: usize = 64 << 10;
    let mut buffer = vec![0u8; len.min(STEP)];
    let mut done = 0;
    while done < len {
        let n = (len - done).min(STEP);
        if src == 0 {
            buffer[..n].fill(0);
        } else {
            mem.read(src + done, &mut buffer[..n])?;
        }
        mem.write(dst + done, &buffer[..n])?;
        done += n;
    }
    Ok(())
}

fn put_u16<M: TitleMemory + ?Sized>(mem: &mut M, address: usize, value: u16) -> Result<()> {
    mem.write(address, &value.to_le_bytes())
}

/// The caller's `ReplaceLegacy*SlotRefAndRelease(ctx, group, 0)` of the unpublish arm: the release
/// tables hold 0 on the block (see the module documentation), so the stock "release the old segment"
/// is nothing to release; the store of the new value (0) is the only effect.
fn clear_release_cell<M: TitleMemory + ?Sized>(mem: &mut M, cell: usize) -> Result<()> {
    if mem.u64_at(cell)? != 0 {
        log_once("release-cell-nonzero", || format!("release table cell {cell:#x} was not zero; segment release skipped, cell cleared"));
    }
    mem.put_u64(cell, 0)
}

fn reserve(bytes: u64) -> Result<u32> {
    // Stock reserves `(unsigned int)bytes` and copies `bytes`.
    ensure!(bytes <= u64::from(u32::MAX), "transient publish of {bytes:#x} bytes");
    Ok(bytes as u32)
}

fn returned(dst: usize) -> u64 {
    if RETURN_PUBLISHED_ADDRESS { dst as u64 } else { 0 }
}

/// `PublishTransientShaderConstantRecord(ctx, id, src, bytes)` (`00090520`, `00090520.c:51-379`).
///
/// `bytes != 0`: copy to arena memory, `ctx[0x5540+8*g] = rec`, `rec+0x18 = dst`, `rec+8 = bytes>>4`,
/// `rec+0xC = old & 0xF000 | 0x10`, `ctx+0x20 |= 0x1000 << (id&3)`. `bytes == 0`: unpublish.
pub(crate) fn publish_constant<M: TitleMemory + ?Sized, T: Transient + ?Sized>(
    mem: &mut M,
    arena: &mut T,
    ctx: usize,
    id: u16,
    src: usize,
    bytes: u64,
) -> Result<u64> {
    let group = usize::from(id >> 2);
    ensure!(group < CONST_GROUPS, "constant slot id {id:#x} is outside the 408 record cells");
    let slot_cell = ctx + CTX_SLOTS_F + 8 * group;
    if bytes == 0 {
        if mem.u64_at(slot_cell)? == 0 {
            return Ok(0);
        }
        mem.put_u64(slot_cell, 0)?;
        mem.or_u64(ctx + CTX_DIRTY, 0x1000u64 << (id & 3))?;
        clear_release_cell(mem, ctx + CTX_RELEASE_CONST + 8 * group)?;
        put_u16(mem, ctx + CTX_PENDING_F + 2 * group, 0)?;
        return Ok(0);
    }
    let size = reserve(bytes)?;
    let dst = arena.alloc(size)?;
    if src == 0 {
        log_once("publish-constant-null-source", || format!("constant slot {id:#x} published from a null source ({bytes} bytes): zero-filled"));
    }
    copy_bytes(mem, dst, src, bytes as usize)?;
    let record = ctx + CTX_CONST_RECORDS + RECORD_BYTES * group;
    mem.put_u64(slot_cell, record as u64)?;
    mem.put_u64(record + REC_ADDRESS, dst as u64)?;
    mem.put_u32(record + REC_VEC4, (bytes >> 4) as u32)?;
    let flags = mem.u16_at(record + REC_FLAGS)?;
    put_u16(mem, record + REC_FLAGS, (flags & 0xF000) | 0x10)?;
    mem.or_u64(ctx + CTX_DIRTY, 0x1000u64 << (id & 3))?;
    Ok(returned(dst))
}

/// The four descriptor dwords (V#) of an inline buffer view, in the encodings the reader decodes
/// (`sv_prim::startup_ctx_inline_buffer::decode`): raw (`fmt == 39`), structured (`stride != 0`) and
/// typed (engine format code through `TYPED`). `None` = no branch writes a descriptor.
pub(crate) fn descriptor_words(dst: usize, bytes: u64, stride: u64, format: u8) -> Option<[u32; 4]> {
    let lo = dst as u32;
    let hi = ((dst as u64) >> 32) as u32 & 0xFFFF;
    if format == FORMAT_RAW {
        // `*(a1+8) = a4; *(a1+12) = 805326852; *a1 = dst; *(a1+4) = WORD2(dst) | 0x10000`.
        return Some([lo, hi | 0x10000, bytes as u32, W3_RAW]);
    }
    if stride != 0 {
        let field = stride as u32;
        if field == 0 {
            return None;
        }
        // `*(a1+8) = a4 / a5; *(a1+12) = 20996; *(a1+4) = WORD2(dst) | (a5 << 16) & 0x3FFF0000`.
        return Some([lo, hi | ((field << 16) & 0x3FFF_0000), (bytes / u64::from(field)) as u32, W3_STRUCTURED]);
    }
    let code = match format {
        40 | 41 => 20,
        56 => 55,
        other => other,
    };
    let (gfx, route, _) = sv_prim::startup_ctx_inline_buffer::TYPED.iter().find(|(_, _, c)| *c == code).copied()?;
    let native = sv_vkcore::vk_formats::engine_format_to_vk(code, 0)?;
    let element = native.bytes_per_block;
    if element == 0 {
        return None;
    }
    Some([lo, hi | (element << 16), (bytes / u64::from(element)) as u32, (u32::from(gfx) << 12) | u32::from(route)])
}

/// Publishes the descriptor of group `group` and binds the inline record (the common tail of
/// `00090C10` / `08535B30`): `ctx[0x40+8g] = ctx+0x1E840+32g`, descriptor words through
/// `[record+0x18]`, `ctx+0x20 |= 1 << (slot&3)`.
fn bind_inline_view<M: TitleMemory + ?Sized, T: Transient + ?Sized>(
    mem: &mut M,
    arena: &mut T,
    ctx: usize,
    slot: u16,
    dst: usize,
    bytes: u64,
    stride: u64,
    format: u8,
) -> Result<()> {
    let group = usize::from(slot >> 2);
    let record = ctx + CTX_INLINE_RECORDS + INLINE_BYTES * group;
    mem.put_u64(ctx + CTX_SLOTS_A + 8 * group, record as u64)?;
    let mut descriptor = mem.u64_at(record + INLINE_DESCRIPTOR)? as usize;
    if descriptor == 0 {
        // Console descriptor storage does not exist on the block: the arena owns 16 bytes per record.
        descriptor = arena.descriptor(group)?;
        mem.put_u64(record + INLINE_DESCRIPTOR, descriptor as u64)?;
    }
    match descriptor_words(dst, bytes, stride, format) {
        Some(words) => {
            let mut raw = [0u8; 16];
            for (i, word) in words.iter().enumerate() {
                raw[4 * i..4 * i + 4].copy_from_slice(&word.to_le_bytes());
            }
            mem.write(descriptor, &raw)?;
        }
        None => log_once("buffer-view-no-descriptor", || {
            format!("buffer view format {format:#x} stride {stride:#x} has no descriptor branch; the previous words stay")
        }),
    }
    mem.or_u64(ctx + CTX_DIRTY, 1u64 << (slot & 3))?;
    Ok(())
}

fn unbind_inline_view<M: TitleMemory + ?Sized>(mem: &mut M, ctx: usize, slot: u16) -> Result<u64> {
    let group = usize::from(slot >> 2);
    let cell = ctx + CTX_SLOTS_A + 8 * group;
    if mem.u64_at(cell)? != 0 {
        mem.put_u64(cell, 0)?;
        mem.or_u64(ctx + CTX_DIRTY, 1u64 << (slot & 3))?;
        clear_release_cell(mem, ctx + CTX_RELEASE_TEXTURE + 8 * group)?;
        put_u16(mem, ctx + CTX_PENDING_A + 2 * group, 0)?;
    }
    Ok(0)
}

/// `UploadAndBindTransientBufferViewDcb(ctx, slot, src, bytes, stride, format)` (`00090C10`,
/// `00090C10.c:98-369`, sizes and branch order of the descriptor as in the pseudo-C).
pub(crate) fn publish_buffer_view<M: TitleMemory + ?Sized, T: Transient + ?Sized>(
    mem: &mut M,
    arena: &mut T,
    ctx: usize,
    slot: u16,
    src: usize,
    bytes: u64,
    stride: u64,
    format: u8,
) -> Result<u64> {
    let group = usize::from(slot >> 2);
    ensure!(group < SLOT_A_GROUPS, "buffer-view slot {slot:#x} is outside the 1,840 inline records");
    if bytes == 0 {
        return unbind_inline_view(mem, ctx, slot);
    }
    let size = reserve(bytes)?;
    let dst = arena.alloc(size)?;
    if src == 0 {
        log_once("publish-view-null-source", || format!("buffer view slot {slot:#x} published from a null source ({bytes} bytes): zero-filled"));
    }
    copy_bytes(mem, dst, src, bytes as usize)?;
    bind_inline_view(mem, arena, ctx, slot, dst, bytes, stride, format)?;
    Ok(returned(dst))
}

/// `UploadAndBindTransientTypedBufferViewDcb(dcb = ctx+0x12610, slot, source object, fill, size,
/// stride, format)` (`08535B30`, `08535B30.c`): the data is produced by the caller's `fill`
/// callback instead of a memcpy: `fill(source, dst, size)` for a non-null source object,
/// `fill(dst, size)` otherwise. `fill` writes into the arena block it is handed.
pub(crate) fn publish_typed_buffer_view<M: TitleMemory + ?Sized, T: Transient + ?Sized>(
    mem: &mut M,
    arena: &mut T,
    ctx: usize,
    slot: u16,
    source: usize,
    fill: &mut dyn FnMut(usize, usize, u64),
    size: u64,
    stride: u64,
    format: u8,
) -> Result<u64> {
    let group = usize::from(slot >> 2);
    ensure!(group < SLOT_A_GROUPS, "buffer-view slot {slot:#x} is outside the 1,840 inline records");
    if size == 0 {
        return unbind_inline_view(mem, ctx, slot);
    }
    let reserved = reserve(size)?;
    let dst = arena.alloc(reserved)?;
    fill(source, dst, size);
    bind_inline_view(mem, arena, ctx, slot, dst, size, stride, format)?;
    Ok(returned(dst))
}

// -------------------------------------------------------------------------- live state and exports

/// Raw memory: the state block and the arena are ordinary process memory. The field is the title
/// image base for `global` (0 where no title global is read).
pub(crate) struct RawMemory(pub(crate) usize);

impl TitleMemory for RawMemory {
    fn global(&self, va: u32) -> usize {
        self.0 + super::title_mem::PE_BIAS + va as usize
    }
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        ensure!(address >= 0x10000, "transient publish read at {address:#x}");
        // SAFETY: addresses come from the live state block, the arena or the title's own source buffer.
        unsafe { std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len()) };
        Ok(())
    }
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
        ensure!(address >= 0x10000, "transient publish write at {address:#x}");
        // SAFETY: as `read`; the stock body performs the same store.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
        Ok(())
    }
}

type FrameKey = sv_frame::FrameGeneration;

struct Arenas(Mutex<Option<HashMap<usize, Box<Arena<FrameKey>>>>>);

/// One arena per state block (= per guest thread), kept for the life of the process.
static ARENAS: Arenas = Arenas(Mutex::new(None));
static REGISTER: Once = Once::new();

fn with_arena<R>(ctx: usize, work: impl FnOnce(&mut Arena<FrameKey>) -> R) -> R {
    let mut guard = ARENAS.0.lock().unwrap_or_else(|p| p.into_inner());
    let arena = guard.get_or_insert_with(HashMap::new).entry(ctx).or_insert_with(|| Box::new(Arena::new(DEFAULT_CHUNK_BYTES)));
    work(arena)
}

fn frame_retired(key: FrameKey) -> bool {
    match crate::startup_output::frame_generation_retired(key) {
        Ok(done) => done,
        // An aborted recording never executed: its memory is reusable.
        Err(error) => format!("{error:#}").contains("aborted"),
    }
}

/// A frame generation begins on the thread whose state block is `ctx`: previous generation's arena
/// memory is recycled after its recording retired. Called by the job owner next to
/// `ArenaConstantRing::enter_frame`.
pub(crate) fn enter_frame(ctx: usize, key: FrameKey) {
    with_arena(ctx, |arena| arena.enter_frame(key, &mut frame_retired));
}

/// [`enter_frame`] for the block installed on this thread (no-op without a live scope).
pub(crate) fn enter_frame_current(key: FrameKey) {
    if let Some(ctx) = sv_frame::thread_render_state::current() {
        enter_frame(ctx, key);
    }
}

/// The live arena of one state block. Locks only for the allocation itself, so a fill callback
/// (title code) never runs under the lock.
struct LiveArena {
    ctx: usize,
}

impl LiveArena {
    fn new(ctx: usize) -> Self {
        REGISTER.call_once(|| {
            if let Err(error) = sv_prim::startup_reader_draws::register_slot_resolver(resolve_slot) {
                eprintln!("SkylineVice transient publish: slot resolver registration failed: {error:#}");
            }
        });
        // The recording that is open now is the frame these bytes belong to; a failed query (outside a
        // frame owner, inside a worker-context borrow) leaves the arena as it is (enter_frame_current).
        if let Ok(key) = crate::startup_output::active_frame_generation() {
            enter_frame(ctx, key);
        }
        Self { ctx }
    }
}

impl Transient for LiveArena {
    fn alloc(&mut self, size: u32) -> Result<usize> {
        with_arena(self.ctx, |arena| arena.alloc(size))
    }
    fn descriptor(&mut self, group: usize) -> Result<usize> {
        with_arena(self.ctx, |arena| arena.descriptor(group))
    }
}

/// Slot resolver of the reader (`register_slot_resolver`): a class-3 slot whose word is a constant
/// record of a state block and whose `+0x18` address lies in that thread's arena is the engine's CPU
/// constants: `SlotView::Cpu { ptr, len = vec4 * 16 }` (`bind_tables::resolve` -> `Resolution::Cpu`).
fn resolve_slot(_image: usize, ctx: usize, key: SlotKey, word: usize) -> Option<SlotView> {
    if key.table != Table::F || ctx == 0 || word < ctx + CTX_CONST_RECORDS {
        return None;
    }
    let offset = word - ctx - CTX_CONST_RECORDS;
    if offset >= CONST_GROUPS * RECORD_BYTES || offset % RECORD_BYTES != 0 || !sv_frame::thread_render_state::is_state_block(ctx) {
        return None;
    }
    let mem = RawMemory(0);
    let ptr = mem.u64_at(word + REC_ADDRESS).ok()? as usize;
    let vec4 = mem.u32_at(word + REC_VEC4).ok()? as usize;
    let owned = with_arena(ctx, |arena| arena.owns(ptr));
    (owned && vec4 != 0).then_some(SlotView::Cpu { ptr, len: vec4 * 16 })
}

pub(crate) fn is_block(ctx: usize) -> bool {
    ctx != 0 && (sv_frame::thread_render_state::current() == Some(ctx) || sv_frame::thread_render_state::is_state_block(ctx))
}

/// `rax` = value, `rdx` = 1 when the native owner served the call (0 = replay the stock body).
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Handled {
    pub value: u64,
    pub handled: u64,
}

pub(crate) const DECLINED: Handled = Handled { value: 0, handled: 0 };

fn served(result: Result<u64>, what: &'static str) -> Handled {
    match result {
        Ok(value) => Handled { value, handled: 1 },
        Err(error) => {
            log_once(what, || format!("{what}: {error:#}; nothing published for this call"));
            Handled { value: 0, handled: 1 }
        }
    }
}

/// Checked publication for native callers. The guest value is a release-table
/// word and can be zero on success, so keep the error until the ABI boundary.
///
/// # Safety
/// `ctx` must be the calling thread's live state block. For a non-null
/// `src`, the source must remain readable for `bytes` through the copy.
pub(crate) unsafe fn publish_live_constant(ctx: usize, id: u16, src: usize, bytes: u64) -> Result<u64> {
    let mut arena = LiveArena::new(ctx);
    publish_constant(&mut RawMemory(0), &mut arena, ctx, id, src, bytes)
}

/// Entry cut of `PublishTransientShaderConstantRecord` (`00090520`): `rdi` ctx, `esi` id, `rdx` src,
/// `rcx` bytes. A ctx that is not a state block returns `handled = 0` and the thunk replays stock.
///
/// # Safety
/// `src` is the caller's readable source of `bytes` bytes (as for the stock memcpy); `ctx` is the
/// caller's renderer context.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_state_publish_constant(ctx: usize, id: u32, src: usize, bytes: u64) -> Handled {
    if !is_block(ctx) {
        return DECLINED;
    }
    served(unsafe { publish_live_constant(ctx, id as u16, src, bytes) }, "publish-constant")
}

/// Entry cut of `UploadAndBindTransientBufferViewDcb` (`00090C10`): `rdi` ctx, `esi` slot, `rdx` src,
/// `rcx` bytes, `r8` stride, `r9b` format.
///
/// # Safety
/// As [`skylinevice_render_state_publish_constant`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_state_publish_buffer_view(
    ctx: usize,
    slot: u32,
    src: usize,
    bytes: u64,
    stride: u64,
    format: u32,
) -> Handled {
    if !is_block(ctx) {
        return DECLINED;
    }
    let mut arena = LiveArena::new(ctx);
    served(publish_buffer_view(&mut RawMemory(0), &mut arena, ctx, slot as u16, src, bytes, stride, format as u8), "publish-buffer-view")
}

/// Entry cut of `UploadAndBindTransientTypedBufferViewDcb` (`08535B30`): `rdi` = `ctx + 0x12610`,
/// `esi` slot, `rdx` source object, `rcx` fill callback, `r8` size, `r9` stride, stack: format byte.
///
/// # Safety
/// `fill` is the caller's title function (`fill(source, dst, size)` or `fill(dst, size)`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_state_publish_typed_buffer_view(
    dcb: usize,
    slot: u32,
    source: usize,
    fill: usize,
    size: u64,
    stride: u64,
    format: u64,
) -> Handled {
    let Some(ctx) = dcb.checked_sub(DCB_OFFSET) else { return DECLINED };
    if !is_block(ctx) || fill == 0 {
        return DECLINED;
    }
    let mut arena = LiveArena::new(ctx);
    let mut run = |source: usize, dst: usize, size: u64| {
        // SAFETY: the stock body makes this call with the same arguments; `fill` is the caller's callback.
        unsafe {
            if source != 0 {
                let f: extern "sysv64" fn(usize, usize, u64) = std::mem::transmute(fill);
                f(source, dst, size);
            } else {
                let f: extern "sysv64" fn(usize, u64) = std::mem::transmute(fill);
                f(dst, size);
            }
        }
    };
    served(
        publish_typed_buffer_view(&mut RawMemory(0), &mut arena, ctx, slot as u16, source, &mut run, size, stride, format as u8),
        "publish-typed-buffer-view",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CTX: usize = 0x2000_0000;
    const SRC: usize = 0x3000_0000;

    fn arena() -> Arena<u64> {
        Arena::new(64 << 10)
    }

    fn rd32(mem: &FakeMemory, a: usize) -> u32 {
        mem.u32_at(a).unwrap()
    }

    /// Golden of the constant record after `PublishTransientShaderConstantRecord(ctx, 0x2B, src, 48)`:
    /// `00090520.c:373-377` (`rec = ctx + (id>>2<<6) + 29632`, `+24 = dst`, `+8 = bytes>>4`,
    /// `+12 = old & 0xF000 | 0x10`, `ctx[0x5540 + 8*(id>>2)] = rec`, `ctx+0x20 |= 0x1000 << (id&3)`).
    #[test]
    fn constant_record_matches_the_stock_stores() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        let data: Vec<u8> = (0..48u8).collect();
        mem.write(SRC, &data).unwrap();
        // The old flags keep their top nibble.
        let id = 0x2Bu16;
        let rec = CTX + 0x73C0 + 0x40 * 10;
        put_u16(&mut mem, rec + 12, 0xA123).unwrap();
        mem.put_u64(CTX + 0x20, 0x4).unwrap();
        let ret = publish_constant(&mut mem, &mut arena, CTX, id, SRC, 48).unwrap();
        assert_eq!(ret, 0, "release tables stay zero: callers store the return value there");
        let dst = mem.u64_at(rec + 24).unwrap() as usize;
        assert!(arena.owns(dst));
        assert_eq!(dst % 16, 0);
        let mut copied = vec![0u8; 48];
        mem.read(dst, &mut copied).unwrap();
        assert_eq!(copied, data);
        assert_eq!(mem.u64_at(CTX + 0x5540 + 8 * 10).unwrap(), rec as u64);
        assert_eq!(rd32(&mem, rec + 8), 3);
        assert_eq!(mem.u16_at(rec + 12).unwrap(), 0xA010);
        assert_eq!(mem.u64_at(CTX + 0x20).unwrap(), 0x4 | (0x1000 << 3));
    }

    #[test]
    fn constant_unpublish_clears_slot_and_leaves_release_tables_zero() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        mem.write(SRC, &[1u8; 16]).unwrap();
        publish_constant(&mut mem, &mut arena, CTX, 8, SRC, 16).unwrap();
        mem.write(CTX + 0x7080 + 4, &[7, 7]).unwrap();
        mem.put_u64(CTX + 0x20, 0).unwrap();
        assert_eq!(publish_constant(&mut mem, &mut arena, CTX, 8, 0, 0).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0x5540 + 16).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0x20).unwrap(), 0x1000);
        assert_eq!(mem.u16_at(CTX + 0x7080 + 4).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0xDAC0 + 16).unwrap(), 0);
        // A second unpublish of a null slot changes nothing (no dirty bit).
        mem.put_u64(CTX + 0x20, 0).unwrap();
        assert_eq!(publish_constant(&mut mem, &mut arena, CTX, 8, 0, 0).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0x20).unwrap(), 0);
    }

    #[test]
    fn publishers_never_write_the_release_tables() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        mem.write(SRC, &[5u8; 256]).unwrap();
        publish_constant(&mut mem, &mut arena, CTX, 12, SRC, 64).unwrap();
        publish_buffer_view(&mut mem, &mut arena, CTX, 20, SRC, 256, 16, 0).unwrap();
        for table in [0xDAC0usize, 0xE780] {
            for g in 0..0x100 {
                assert_eq!(mem.u64_at(CTX + table + 8 * g).unwrap(), 0, "release table {table:#x}[{g}]");
            }
        }
    }

    #[test]
    fn buffer_view_descriptor_branches() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        mem.write(SRC, &[9u8; 512]).unwrap();
        let slot = 0x14u16; // group 5
        let record = CTX + 0x1E840 + 32 * 5;
        // fmt 39: raw.
        publish_buffer_view(&mut mem, &mut arena, CTX, slot, SRC, 256, 0, 39).unwrap();
        let desc = mem.u64_at(record + 0x18).unwrap() as usize;
        assert_eq!(desc, arena.descriptor(5).unwrap());
        let data = mem.u64_at(CTX + 0x40 + 8 * 5).unwrap();
        assert_eq!(data, record as u64);
        let w: Vec<u32> = (0..4).map(|i| rd32(&mem, desc + 4 * i)).collect();
        let address = u64::from(w[0]) | (u64::from(w[1] & 0xFFFF) << 32);
        assert!(arena.owns(address as usize));
        assert_eq!((w[1] >> 16) & 0x3FFF, 1);
        assert_eq!(w[2], 256);
        assert_eq!(w[3], 0x3000_5004);
        // stride != 0: structured.
        publish_buffer_view(&mut mem, &mut arena, CTX, slot, SRC, 512, 32, 0).unwrap();
        let w: Vec<u32> = (0..4).map(|i| rd32(&mem, desc + 4 * i)).collect();
        assert_eq!((w[1] >> 16) & 0x3FFF, 32);
        assert_eq!(w[2], 16);
        assert_eq!(w[3], 0x5204);
        // typed: engine code 24 = (gfx 0x32, route 0xFAC), 4-byte element.
        publish_buffer_view(&mut mem, &mut arena, CTX, slot, SRC, 512, 0, 24).unwrap();
        let w: Vec<u32> = (0..4).map(|i| rd32(&mem, desc + 4 * i)).collect();
        assert_eq!(w[3], (0x32 << 12) | 0xFAC);
        assert_eq!((w[1] >> 16) & 0x3FFF, 4);
        assert_eq!(w[2], 128);
        assert_eq!(mem.u64_at(CTX + 0x20).unwrap(), 1 << (slot & 3));
        // The decoder the reader uses accepts all three words.
        let decoded = sv_prim::startup_ctx_inline_buffer::decode([w[0], w[1], w[2], w[3]]).unwrap();
        assert_eq!(decoded.count, 128);
    }

    #[test]
    fn buffer_view_unpublish_zeroes_table_and_pending_cell() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        mem.write(SRC, &[1u8; 64]).unwrap();
        publish_buffer_view(&mut mem, &mut arena, CTX, 8, SRC, 64, 16, 0).unwrap();
        mem.put_u64(CTX + 0x20, 0).unwrap();
        mem.write(CTX + 0x6200 + 4, &[3, 0]).unwrap();
        assert_eq!(publish_buffer_view(&mut mem, &mut arena, CTX, 8, 0, 0, 0, 0).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0x40 + 16).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0x20).unwrap(), 1);
        assert_eq!(mem.u16_at(CTX + 0x6200 + 4).unwrap(), 0);
        assert_eq!(mem.u64_at(CTX + 0xE780 + 16).unwrap(), 0);
    }

    #[test]
    fn typed_view_runs_the_fill_callback_on_arena_memory() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        let mut seen = Vec::new();
        let mut fill = |source: usize, dst: usize, size: u64| seen.push((source, dst, size));
        publish_typed_buffer_view(&mut mem, &mut arena, CTX, 0x24, 0xABC0, &mut fill, 64, 0, 24).unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].0, 0xABC0);
        assert!(arena.owns(seen[0].1));
        assert_eq!(seen[0].2, 64);
        let record = CTX + 0x1E840 + 32 * 9;
        let desc = mem.u64_at(record + 0x18).unwrap() as usize;
        assert_eq!(rd32(&mem, desc + 8), 16);
    }

    #[test]
    fn arena_alignment_growth_and_stable_addresses() {
        let mut arena: Arena<u64> = Arena::new(4096);
        let a = arena.alloc(17).unwrap();
        let b = arena.alloc(1).unwrap();
        assert_eq!(a % 16, 0);
        assert_eq!(b % 16, 0);
        assert_eq!(b - a, 32, "17 bytes round up to the next 16-byte boundary");
        // Fill the chunk: a new chained chunk appears, the first chunk's addresses stay valid.
        let first = arena.chunk_count();
        let big = arena.alloc(4050).unwrap();
        assert!(arena.chunk_count() > first);
        assert!(arena.owns(a) && arena.owns(big));
        // A request larger than the chunk size gets its own chunk.
        let huge = arena.alloc(100_000).unwrap();
        assert!(arena.owns(huge));
        // SAFETY: `huge` is a live arena block of 100,000 bytes.
        unsafe { std::ptr::write_bytes(huge as *mut u8, 0xCD, 100_000) };
        assert_eq!(arena.alloc(17).unwrap() % 16, 0);
    }

    #[test]
    fn arena_resets_only_after_the_previous_generation_retired() {
        let mut arena: Arena<u64> = Arena::new(4096);
        let mut done = false;
        arena.enter_frame(1, &mut |_| done);
        let a = arena.alloc(64).unwrap();
        // Frame 2 begins while frame 1 is still executing: its memory stays in flight, not reused.
        arena.enter_frame(2, &mut |_| done);
        assert_eq!(arena.in_flight_count(), 1);
        let b = arena.alloc(64).unwrap();
        assert_ne!(a, b);
        assert!(arena.owns(a), "in-flight memory is still owned");
        // The recording retired: the chunk is recycled for later frames.
        done = true;
        arena.enter_frame(2, &mut |_| done);
        assert_eq!(arena.in_flight_count(), 0);
        arena.enter_frame(3, &mut |_| done);
        let c = arena.alloc(64).unwrap();
        assert_eq!(c, a, "the retired chunk is reused from its start");
        // The same generation again does not reset.
        let d = arena.alloc(64).unwrap();
        arena.enter_frame(3, &mut |_| done);
        assert_ne!(c, d);
    }

    #[test]
    fn descriptor_storage_is_stable_per_group() {
        let mut arena = arena();
        let a = arena.descriptor(3).unwrap();
        let b = arena.descriptor(4).unwrap();
        assert_eq!(b - a, 16);
        assert_eq!(arena.descriptor(3).unwrap(), a);
        assert!(arena.descriptor(1840).is_err());
    }

    #[test]
    fn out_of_range_groups_are_refused_by_name() {
        let mut mem = FakeMemory::default();
        let mut arena = arena();
        assert!(publish_constant(&mut mem, &mut arena, CTX, 0x4000, SRC, 16).is_err());
        assert!(publish_buffer_view(&mut mem, &mut arena, CTX, 0x4000, SRC, 16, 0, 39).is_err());
    }

    #[test]
    fn non_block_context_is_declined() {
        // No state block exists for these addresses: the export hands the call back to the stock body.
        // SAFETY: the export returns before touching the arguments.
        unsafe {
            assert_eq!(skylinevice_render_state_publish_constant(0, 8, 0, 16), DECLINED);
            assert_eq!(skylinevice_render_state_publish_constant(0x1234_5000, 8, 0, 16), DECLINED);
            assert_eq!(skylinevice_render_state_publish_buffer_view(0x1234_5000, 8, 0, 16, 0, 39), DECLINED);
            assert_eq!(skylinevice_render_state_publish_typed_buffer_view(0x1234_5000 + DCB_OFFSET, 8, 0, 0x10, 16, 0, 39), DECLINED);
            assert_eq!(skylinevice_render_state_publish_typed_buffer_view(0x10, 8, 0, 0x10, 16, 0, 39), DECLINED);
        }
    }

    #[test]
    fn descriptor_words_refuse_unknown_typed_codes() {
        assert!(descriptor_words(0x1000, 64, 0, 0xEE).is_none());
        assert!(descriptor_words(0x1000, 64, 0x1_0000_0000, 0).is_none());
    }
}
