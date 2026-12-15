//! Context-embedded raw-address buffer binds (`00936560`, twin `01342DE0`) at the shared reader
//! slot choke. ELF VAs; PE RVA = VA + 0x10000. Static evidence: `target/pseudoc/00/00936560.c`,
//! `00933580.c`, `009252B0.c`, `01/01342DE0.c`, `01/0135FE50.c`.
//!
//! # Stock contract
//!
//! `00933580(ctx, u16 semantic, ptr, bytes, stride)` (41 direct callers: billboards, weather
//! particles `0014D220`, terrain `0091F1A0`, `MainViewRenderPhase_ExecuteJob` x9, SMH scratch
//! `00933580(ctx, slot, [E676620], 176*[E676628], 176)`, ...) is the engine's generic "bind this CPU
//! array as a structured buffer at a semantic slot" primitive. For `semantic != 0` it calls
//! `00936560(ctx, semantic, ptr, bytes, stride, 0)`, releases the slot's previous segment through
//! `0092E0D0(ctx, slot, 0)` and clears the pending-constants size `ctx+0x6200+2*slot`
//! (`slot = semantic >> 2`). `009252B0` is the same shape over `01342DE0` / `00930790`.
//!
//! `00936560` is pure CPU (no console context, no import):
//!
//! * `ctx+0x40+8*slot := ctx+0x1E840+32*slot` (the slot now names the context's own inline
//!   32-byte record; `01342DE0` uses `ctx+0x1E3E0+32*slot`);
//! * it writes a 16-byte buffer descriptor through the pointer `[record+0x18]`
//!   (`ctx+0x1E858+32*slot`, twin `ctx+0x1E3F8+32*slot`):
//!   * `fmt == 39`: `d0 = lo32(ptr)`, `d1 = hi16(ptr) | 0x10000`, `d2 = bytes`,
//!     `d3 = 0x30005004` (raw bytes, stride 1);
//!   * `stride != 0`: `d0 = lo32(ptr)`, `d1 = hi16(ptr) | (stride << 16 & 0x3FFF0000)`,
//!     `d2 = bytes / stride`, `d3 = 0x5204` (`0x30005204` only when `(u32)stride == 0`, which the
//!     preceding 32-bit division by `stride` makes unreachable);
//!   * otherwise the typed switch on the engine format code: `d2 = bytes >> log2(element)` (or
//!     `bytes / v23` on the default path), `d3 = gfx_format << 12 | dst_sel`, `d1 = hi16(ptr) |
//!     element_size << 16`, written only when the `01364420` validator accepts it (otherwise the
//!     previous words stay). `0135FE50` (twin typed path) packs the same layout with OOB bits 0.
//!
//! # Native meaning
//!
//! A class-A slot whose word is exactly `ctx + area + 32*slot` with a non-null `[word+0x18]` is
//! this class. The reader snapshots the bytes the descriptor names (the engine wrote them on the
//! CPU before the bind; stock binds by address, so the bytes at bind/flush time are what the GPU
//! would have read) into the frame upload owner (`startup_reader_draws::upload`, host-visible,
//! retired with the recording) and binds that slice. Stock code is untouched: no hook on
//! `00933580` / `009252B0` / `00936560`, no caller identity, and the pending word keeps its stock
//! meaning (`classify_slot` tests it first, exactly as the stock flush `0008E4E4` does).

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use sv_frame::FrameGeneration;

use crate::startup_reader_chokes::{Lease, NativeBinding};

/// `00936597`: `ctx+0x40+8*slot := ctx+0x1E840+32*slot` (124992).
pub const CTX_INLINE_RECORDS: usize = 0x1E840;
/// `01342DE0`: `ctx+0x40+8*slot := ctx+0x1E3E0+32*slot` (123872).
pub const CTX_INLINE_RECORDS_TWIN: usize = 0x1E3E0;
pub const RECORD_BYTES: usize = 32;
/// Descriptor pointer inside the inline record (125016 - 124992 = 123896 - 123872 = 0x18).
pub const RECORD_DESCRIPTOR: usize = 0x18;
/// 11-bit slot index of the class-A table (`startup_reader_draws::SLOT_COUNT`).
const SLOT_COUNT: usize = 0x800;

pub const W3_STRUCTURED: u32 = 0x0000_5204;
pub const W3_RAW: u32 = 0x3000_5004;
pub const W3_STRIDE_ZERO: u32 = 0x3000_5204;
/// No CPU array bound through this primitive comes near this; larger is a stray descriptor.
const MAX_BYTES: u64 = 256 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// `00936560` (via `00933580` and its direct callers).
    Context,
    /// `01342DE0` (via `009252B0`).
    Twin,
}

impl Area {
    pub fn base(self) -> usize {
        match self {
            Area::Context => CTX_INLINE_RECORDS,
            Area::Twin => CTX_INLINE_RECORDS_TWIN,
        }
    }
}

/// Structural recognition from the slot value alone: the word is the context's own inline record
/// for exactly this slot (one of the two encoders' areas).
pub fn recognise(ctx: usize, slot: u16, word: usize) -> Option<Area> {
    let slot = usize::from(slot);
    if ctx == 0 || word == 0 || slot >= SLOT_COUNT {
        return None;
    }
    [Area::Context, Area::Twin]
        .into_iter()
        .find(|area| ctx.checked_add(area.base() + RECORD_BYTES * slot) == Some(word))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// `fmt == 39`: `d3 = 0x30005004`, stride field 1, `d2` bytes.
    Raw,
    /// `stride != 0`: `d3 = 0x5204`, `d2` records of the stride field.
    Structured,
    /// Typed switch of `00936560` / `0135FE50`: engine format code recovered from (format, dst_sel).
    Typed { code: u8 },
}

impl Class {
    fn key(self) -> u64 {
        match self {
            Class::Raw => 0,
            Class::Structured => 1,
            Class::Typed { code } => 0x100 | u64::from(code),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub addr: u64,
    pub class: Class,
    /// Bytes per element the GPU steps by (stride field).
    pub stride: u32,
    /// Records the descriptor bounds (`d2`, bytes for Raw).
    pub count: u32,
    /// Bytes the GPU can read: `count * stride` (Raw: `count`).
    pub bytes: u64,
    pub format: Option<vk::Format>,
}

/// `(gfx buffer format, dst_sel, engine format code)` of every typed arm of `00936560` that writes
/// a descriptor. Duplicate arms (20/40/41 -> 0x16, 55/56 -> 0x07) keep their first code, which
/// `vk_formats` maps to the same native format. Case 29 (`0x82`) is absent: `v17 > 0x4D` skips the
/// write in stock. (0x05, 0x204) (code 62, R8_UINT) is the structured word `0x5204`: see `decode`.
pub const TYPED: &[(u8, u16, u8)] = &[
    (0x4D, 0xFAC, 2),
    (0x4B, 0xFAC, 3),
    (0x4C, 0xFAC, 4),
    (0x4A, 0x3AC, 6),
    (0x48, 0x3AC, 7),
    (0x49, 0x3AC, 8),
    (0x47, 0xFAC, 10),
    (0x41, 0xFAC, 11),
    (0x45, 0xFAC, 12),
    (0x42, 0xFAC, 13),
    (0x46, 0xFAC, 14),
    (0x40, 0x22C, 16),
    (0x3E, 0x22C, 17),
    (0x3F, 0x22C, 18),
    (0x16, 0x204, 20),
    (0x32, 0xF2E, 21),
    (0x33, 0xFAC, 22),
    (0x32, 0xFAC, 24),
    (0x36, 0xFAC, 25),
    (0x24, 0x3AC, 26),
    (0x38, 0xFAC, 28),
    (0x3C, 0xFAC, 30),
    (0x39, 0xFAC, 31),
    (0x3D, 0xFAC, 32),
    (0x1D, 0x22C, 34),
    (0x17, 0x22C, 35),
    (0x1B, 0x22C, 36),
    (0x18, 0x22C, 37),
    (0x1C, 0x22C, 38),
    (0x14, 0x204, 42),
    (0x15, 0x204, 43),
    (0x0E, 0x22C, 49),
    (0x12, 0x22C, 50),
    (0x0F, 0x22C, 51),
    (0x13, 0x22C, 52),
    (0x0D, 0x204, 54),
    (0x07, 0x204, 55),
    (0x0B, 0x204, 57),
    (0x08, 0x204, 58),
    (0x0C, 0x204, 59),
    (0x01, 0x204, 61),
    (0x05, 0x204, 62),
];

fn words(d: [u32; 4]) -> String {
    format!("{:08x} {:08x} {:08x} {:08x}", d[0], d[1], d[2], d[3])
}

/// Inverse of every descriptor-writing branch of `00936560` (and the twin's identical arms).
/// An encoding that is not one of them is a named refusal carrying the four dwords.
pub fn decode(d: [u32; 4]) -> Result<Decoded> {
    let addr = u64::from(d[0]) | (u64::from(d[1] & 0xFFFF) << 32);
    let stride = (d[1] >> 16) & 0x3FFF;
    let high = d[1] >> 30;
    ensure!(high == 0, "ctx-inline V# {}: d1 bits 30..31 set (no 00936560 branch writes them)", words(d));
    let count = d[2];
    match d[3] {
        W3_RAW => {
            ensure!(stride == 1, "ctx-inline V# {}: raw word 0x30005004 with stride field {stride} (fmt-39 branch writes 1)", words(d));
            Ok(Decoded { addr, class: Class::Raw, stride: 1, count, bytes: u64::from(count), format: None })
        }
        W3_STRUCTURED => {
            ensure!(stride != 0, "ctx-inline V# {}: structured word 0x5204 with stride field 0 (stride a multiple of 0x4000)", words(d));
            // (0x05, 0x204) is also typed code 62 (8_UINT, element 1): same bytes either way, and a
            // texel reader of a stride-1 view gets the format the typed arm would have named.
            let format = (stride == 1).then_some(vk::Format::R8_UINT);
            Ok(Decoded {
                addr,
                class: Class::Structured,
                stride,
                count,
                bytes: u64::from(count) * u64::from(stride),
                format,
            })
        }
        W3_STRIDE_ZERO => bail!("ctx-inline V# {}: stride-0 structured word (unreachable in 00936560)", words(d)),
        w3 => {
            ensure!(w3 >> 19 == 0, "ctx-inline V# {}: word 3 is not a 00936560 typed encoding", words(d));
            let gfx = ((w3 >> 12) & 0x7F) as u8;
            let dst = (w3 & 0xFFF) as u16;
            let code = TYPED
                .iter()
                .find(|(g, s, _)| *g == gfx && *s == dst)
                .map(|(_, _, code)| *code)
                .with_context(|| format!("ctx-inline V# {}: typed format {gfx:#x} route {dst:#x} is no 00936560 arm", words(d)))?;
            let native = sv_vkcore::vk_formats::engine_format_to_vk(code, 0)
                .with_context(|| format!("ctx-inline V# {}: engine format {code:#x} has no native format", words(d)))?;
            let id = vk::ComponentSwizzle::IDENTITY;
            let sw = native.swizzle;
            ensure!(
                [sw.r, sw.g, sw.b, sw.a] == [id; 4],
                "ctx-inline V# {}: engine format {code:#x} needs a lane route {:?} a texel buffer cannot express",
                words(d),
                native.swizzle
            );
            ensure!(
                stride == native.bytes_per_block,
                "ctx-inline V# {}: typed element size field {stride} != native {:?} {} bytes",
                words(d),
                native.format,
                native.bytes_per_block
            );
            Ok(Decoded {
                addr,
                class: Class::Typed { code },
                stride,
                count,
                bytes: u64::from(count) * u64::from(stride),
                format: Some(native.format),
            })
        }
    }
}

/// Engine format code of the raw branch of `00936560` (`fmt == 39`).
pub const ENGINE_FORMAT_RAW: u8 = 39;
/// Typed arms that duplicate an earlier arm's gfx word (`20/40/41 -> 0x16`, `55/56 -> 0x07`).
const TYPED_ALIASES: &[u8] = &[40, 41, 56];

/// Which `00936560` branch a CPU buffer bind takes (branch order: `fmt == 39`, `stride != 0`, typed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineFormat {
    Raw,
    Structured,
    Typed { code: u8 },
}

/// S3 BN-C native form of a CPU structured/raw/typed buffer bind: the engine inputs of
/// `00933580` / `00936560` / `009252B0` (no context record, no V#). Bytes are read at resolve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InlineBuffer {
    pub ptr: usize,
    pub bytes: u32,
    pub stride: u32,
    pub format: InlineFormat,
}

impl InlineBuffer {
    /// `00936560(ctx, semantic, ptr, bytes, stride, fmt)`: the branch the encoder takes, refused
    /// where no branch writes a descriptor (validator failure: the caller keeps the previous bind).
    pub fn from_engine(ptr: usize, bytes: u32, stride: u32, fmt: u8) -> Result<Self> {
        let format = if fmt == ENGINE_FORMAT_RAW {
            InlineFormat::Raw
        } else if stride != 0 {
            InlineFormat::Structured
        } else {
            InlineFormat::Typed { code: fmt }
        };
        let buffer = InlineBuffer { ptr, bytes, stride, format };
        buffer.decoded()?;
        Ok(buffer)
    }

    /// What the descriptor `00936560` would write bounds: the same [`Decoded`] the title-record
    /// path recovers from the V# words.
    pub fn decoded(&self) -> Result<Decoded> {
        let addr = self.ptr as u64;
        match self.format {
            InlineFormat::Raw => Ok(Decoded { addr, class: Class::Raw, stride: 1, count: self.bytes, bytes: u64::from(self.bytes), format: None }),
            InlineFormat::Structured => {
                ensure!(self.stride != 0, "structured CPU buffer with stride 0");
                // d1 keeps (stride << 16) & 0x3FFF0000; d2 = bytes / stride (full stride).
                let field = self.stride & 0x3FFF;
                ensure!(field != 0, "structured CPU buffer stride {:#x} leaves a zero stride field (multiple of 0x4000)", self.stride);
                let count = self.bytes / self.stride;
                Ok(Decoded {
                    addr,
                    class: Class::Structured,
                    stride: field,
                    count,
                    bytes: u64::from(count) * u64::from(field),
                    format: (field == 1).then_some(vk::Format::R8_UINT),
                })
            }
            InlineFormat::Typed { code } => {
                ensure!(
                    TYPED.iter().any(|(_, _, c)| *c == code) || TYPED_ALIASES.contains(&code),
                    "engine format {code:#x} is no typed arm of 00936560"
                );
                let native = sv_vkcore::vk_formats::engine_format_to_vk(code, 0).with_context(|| format!("engine format {code:#x} has no native format"))?;
                let id = vk::ComponentSwizzle::IDENTITY;
                let sw = native.swizzle;
                ensure!([sw.r, sw.g, sw.b, sw.a] == [id; 4], "engine format {code:#x} needs a lane route {sw:?} a texel buffer cannot express");
                let elem = native.bytes_per_block;
                let count = self.bytes / elem;
                Ok(Decoded { addr, class: Class::Typed { code }, stride: elem, count, bytes: u64::from(count) * u64::from(elem), format: Some(native.format) })
            }
        }
    }
}

#[derive(Clone, Copy)]
struct StructuredEntry {
    buffer: InlineBuffer,
    owner: usize,
}

thread_local! {
    // The title slot stores the stable address of its native metadata. HashMap
    // growth and subsequent binds must not change that address.
    static STRUCTURED: RefCell<HashMap<(usize, u16), Box<StructuredEntry>>> = RefCell::new(HashMap::new());
}

/// Publish the engine inputs of the four inlined structured array binds in
/// 001A8C70. The continuation owns the dirty bit, old reference and pending
/// length. A non-native context replays the original descriptor writer.
///
/// # Safety
/// The caller owns the current thread's block and must keep any nonempty CPU
/// range readable through its last consumer or until the slot is overwritten.
pub unsafe fn publish_structured(ctx: usize, slot: u32, ptr: usize, count: u32, stride: u32) -> Result<bool> {
    // SAFETY: identical slot and span requirements. An ordinary bind clears the owner.
    unsafe { publish_structured_with_owner(ctx, slot, ptr, count, stride, 0) }
}

/// Publish a structured array and its originating engine object together.
/// A zero owner removes any previous association for this slot.
///
/// # Safety
/// As for [`publish_structured`]. The owner is a borrowed identity and must
/// remain valid through the last consumer that follows its fields.
pub unsafe fn publish_structured_with_owner(
    ctx: usize, slot: u32, ptr: usize, count: u32, stride: u32, owner: usize,
) -> Result<bool> {
    if !sv_frame::thread_render_state::is_state_block(ctx) {
        return Ok(false);
    }
    unsafe { store_structured(ctx, slot, ptr, count, stride, owner)? };
    Ok(true)
}

unsafe fn store_structured(ctx: usize, slot: u32, ptr: usize, count: u32, stride: u32, owner: usize) -> Result<()> {
    ensure!((slot as usize) < crate::bind_tables::table::C0_SLOTS, "structured CPU slot {slot:#x} outside C0");
    ensure!((1..=0x3fff).contains(&stride), "invalid structured CPU stride {stride}");
    let bytes = count.checked_mul(stride).context("structured CPU byte count overflow")?;
    ensure!(bytes == 0 || (ptr != 0 && ptr.checked_add(bytes as usize).is_some()),
        "invalid structured CPU span {ptr:#x}+{bytes:#x}");
    let buffer = InlineBuffer::from_engine(ptr, bytes, stride, 0)?;
    let word = STRUCTURED.with_borrow_mut(|entries| {
        let value = StructuredEntry { buffer, owner };
        let entry = entries.entry((ctx, slot as u16)).or_insert_with(|| Box::new(value));
        **entry = value;
        std::ptr::from_ref(&entry.buffer) as usize
    });
    unsafe { ((ctx + 0x40 + 8 * slot as usize) as *mut usize).write_unaligned(word) };
    Ok(())
}

/// Copy the calling thread's structured metadata only when the current slot
/// word matches its native publication. Read the word from `ctx + 0x40 + 8*slot`
/// at consumption. Rebinding keeps this identity but changes the source range.
/// The returned metadata does not extend the lifetime of the engine's bytes.
pub fn structured_source(ctx: usize, slot: u16, word: usize) -> Option<InlineBuffer> {
    structured_entry(ctx, slot, word).map(|entry| entry.buffer)
}

/// Look up the current producer identity using the same worker, slot and
/// live word as [`structured_source`]. The object remains engine-owned.
pub fn structured_owner(ctx: usize, slot: u16, word: usize) -> Option<usize> {
    let owner = structured_entry(ctx, slot, word)?.owner;
    (owner != 0).then_some(owner)
}

fn structured_entry(ctx: usize, slot: u16, word: usize) -> Option<StructuredEntry> {
    STRUCTURED.with_borrow(|entries| {
        let entry = entries.get(&(ctx, slot))?;
        (std::ptr::from_ref(&entry.buffer) as usize == word).then_some(**entry)
    })
}

/// The CPU bytes a recognised inline record describes, read at bind time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub area: Area,
    pub descriptor: [u32; 4],
    pub decoded: Decoded,
    /// `decoded.bytes` bytes; a zero-record descriptor becomes one zeroed element (reads of record
    /// 0 return 0 on the console range check and natively alike; Vulkan has no empty range).
    pub bytes: Vec<u8>,
}

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Recognise and snapshot the slot. `Ok(None)` = not this class (other owners / stock decide).
/// `readable(addr, len)` must answer whether every byte is committed readable memory.
///
/// # Safety
/// `ctx` is the live renderer context whose class-A slot `slot` held `word`.
pub unsafe fn snapshot(
    ctx: usize,
    slot: u16,
    word: usize,
    readable: &dyn Fn(usize, usize) -> bool,
) -> Result<Option<Snapshot>> {
    let Some(area) = recognise(ctx, slot, word) else { return Ok(None) };
    // The record lives inside the context itself.
    let descriptor_at = unsafe { rd::<usize>(word + RECORD_DESCRIPTOR) };
    if descriptor_at == 0 {
        return Ok(None);
    }
    ensure!(
        readable(descriptor_at, 16),
        "ctx-inline record {word:#x} (slot {slot:#x}): descriptor pointer {descriptor_at:#x} is not readable"
    );
    let descriptor: [u32; 4] = unsafe { rd(descriptor_at) };
    let decoded = decode(descriptor)?;
    let bytes = unsafe { snapshot_bytes(&decoded, &words(descriptor), readable) }?;
    Ok(Some(Snapshot { area, descriptor, decoded, bytes }))
}

/// Keep the guest borrow inside the callback, including on a cache hit.
///
/// # Safety
/// `readable` must attest the range for the duration of the read.
unsafe fn with_nonempty_bytes<R>(
    decoded: &Decoded,
    what: impl std::fmt::Display,
    readable: &dyn Fn(usize, usize) -> bool,
    consume: impl FnOnce(&[u8]) -> R,
) -> Result<R> {
    ensure!(decoded.bytes <= MAX_BYTES, "ctx-inline V# {what}: {} bytes exceed the {MAX_BYTES:#x} snapshot cap", decoded.bytes);
    let addr = usize::try_from(decoded.addr).context("descriptor address")?;
    let len = decoded.bytes as usize;
    ensure!(addr != 0 && len != 0 && readable(addr, len), "ctx-inline V# {what}: title range {addr:#x}+{len:#x} is not readable memory");
    Ok(consume(unsafe { std::slice::from_raw_parts(addr as *const u8, len) }))
}

/// # Safety
/// As [`with_nonempty_bytes`]. Empty descriptors supply one zero element.
unsafe fn snapshot_bytes(decoded: &Decoded, what: impl std::fmt::Display, readable: &dyn Fn(usize, usize) -> bool) -> Result<Vec<u8>> {
    if decoded.bytes == 0 {
        return Ok(vec![0; decoded.stride.max(4) as usize]);
    }
    unsafe { with_nonempty_bytes(decoded, what, readable, <[u8]>::to_vec) }
}

/// S3 BN-C: snapshot of a native [`InlineBuffer`] (no context record).
///
/// # Safety
/// As [`snapshot`]: `readable` must answer for the CPU range.
pub unsafe fn snapshot_cpu(buffer: &InlineBuffer, readable: &dyn Fn(usize, usize) -> bool) -> Result<(Decoded, Vec<u8>)> {
    let decoded = buffer.decoded()?;
    let bytes = unsafe { snapshot_bytes(&decoded, format_args!("{buffer:?}"), readable) }?;
    Ok((decoded, bytes))
}

// ------------------------------------------------------------- stride query

/// Element stride of live inline bindings by (buffer, offset), also used as
/// the fallback for bindings without a captured stride.
static STRIDES: Mutex<Option<HashMap<(u64, u64), u32>>> = Mutex::new(None);

struct InlineLease {
    key: (u64, u64),
    _slice: Lease,
}

impl Drop for InlineLease {
    fn drop(&mut self) {
        if let Ok(mut all) = STRIDES.lock() {
            if let Some(all) = all.as_mut() {
                all.remove(&self.key);
            }
        }
    }
}

/// Stride of a binding this owner produced (None for every other owner's binding).
pub fn inline_stride(binding: &NativeBinding) -> Option<u32> {
    let NativeBinding::Buffer { owner: OWNER, buffer, offset, .. } = binding else { return None };
    STRIDES.lock().ok()?.as_ref()?.get(&(vk::Handle::as_raw(*buffer), *offset)).copied()
}

pub const OWNER: &str = "ctx-inline";

/// Native binding of a recognised context-inline record: upload the snapshot into the frame
/// upload owner and bind it. `Ok(None)` = not this class.
///
/// # Safety
/// As [`snapshot`].
pub unsafe fn bind(image: usize, ctx: usize, slot: u16, word: usize) -> Result<Option<NativeBinding>> {
    // Copy metadata only. Release the thread-local borrow before snapshot and upload.
    if let Some(buffer) = structured_source(ctx, slot, word) {
        return unsafe { bind_cpu(image, &buffer) }.map(Some);
    }
    let readable = |addr: usize, len: usize| crate::startup_rawview_pool::readable(addr, len);
    let Some(snap) = (unsafe { snapshot(ctx, slot, word, &readable) })? else { return Ok(None) };
    let area_key = match snap.area {
        Area::Context => 0,
        Area::Twin => 1 << 32,
    };
    let describe = || {
        format!(
            "{:?} inline record (ctx+{:#x}+32*slot) class {:?}: slot {slot:#x} V# {} -> {} bytes stride {} format {:?} at {:#x}; bound native from the frame upload owner",
            snap.area,
            snap.area.base(),
            snap.decoded.class,
            words(snap.descriptor),
            snap.bytes.len(),
            snap.decoded.stride,
            snap.decoded.format,
            snap.decoded.addr
        )
    };
    upload_snapshot(image, &snap.decoded, &snap.bytes, area_key | snap.decoded.class.key(), describe).map(Some)
}

/// S3 BN-C native resolve of `Bound::Inline`: the CPU bytes the buffer names, uploaded now
/// (stock binds by address, so the bytes at resolve time are what the GPU would read).
///
/// # Safety
/// The CPU range is read after the committed-memory check.
pub unsafe fn bind_cpu(image: usize, buffer: &InlineBuffer) -> Result<NativeBinding> {
    unsafe { bind_cpu_snapshot(image, buffer, None) }
}

const READ_ONLY_BYTES: usize = 8 << 20;
const READ_ONLY_ENTRIES: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
struct ReadKey {
    frame: FrameGeneration,
    image: usize,
    input: InlineBuffer,
}

struct ReadUpload {
    key: ReadKey,
    bytes: Box<[u8]>,
    buffer: vk::Buffer,
    offset: u64,
    range: u64,
    stride: u32,
    format: Option<vk::Format>,
    // Upgrade the original InlineLease so its STRIDES entry and upload
    // remain live together. Only the recording and its consumers own it.
    lease: Weak<dyn Send + Sync>,
}

#[derive(Default)]
struct ReadUploads(VecDeque<ReadUpload>);

impl ReadUploads {
    fn find(&self, key: ReadKey, bytes: &[u8]) -> Option<NativeBinding> {
        let hit = self.0.iter().find(|row| row.key == key && row.bytes.as_ref() == bytes)?;
        Some(NativeBinding::Buffer {
            owner: OWNER,
            buffer: hit.buffer,
            offset: hit.offset,
            range: hit.range,
            element_stride: Some(hit.stride),
            shader_offset: 0,
            format: hit.format,
            lease: hit.lease.upgrade()?,
        })
    }

    fn insert(&mut self, key: ReadKey, bytes: Vec<u8>, binding: &NativeBinding) {
        let NativeBinding::Buffer {
            owner: OWNER, buffer, offset, range, element_stride: Some(stride),
            shader_offset: 0, format, lease,
        } = binding else { return };
        if key.input.format != InlineFormat::Structured
            || !(0x1_0001..=READ_ONLY_BYTES).contains(&bytes.len()) || *range != bytes.len() as u64
        {
            return;
        }
        self.0.retain(|row| row.key.frame == key.frame && row.key != key && row.lease.strong_count() != 0);
        let mut total = bytes.len() + self.0.iter().map(|row| row.bytes.len()).sum::<usize>();
        while self.0.len() >= READ_ONLY_ENTRIES || total > READ_ONLY_BYTES {
            let Some(old) = self.0.pop_front() else { return };
            total -= old.bytes.len();
        }
        self.0.push_back(ReadUpload {
            key, bytes: bytes.into_boxed_slice(), buffer: *buffer, offset: *offset, range: *range,
            stride: *stride, format: *format,
            lease: Arc::downgrade(lease),
        });
    }
}

thread_local! {
    static READ_UPLOADS: RefCell<ReadUploads> = RefCell::new(ReadUploads::default());
}

enum ReadSource {
    Reuse(NativeBinding),
    Upload(Vec<u8>),
}

/// # Safety
/// As [`with_nonempty_bytes`]. Only a miss copies the guest range. The
/// resulting owned bytes feed both the upload and the cache.
unsafe fn read_source(key: ReadKey, decoded: &Decoded, readable: &dyn Fn(usize, usize) -> bool) -> Result<ReadSource> {
    unsafe {
        with_nonempty_bytes(decoded, format_args!("{:?}", key.input), readable, |bytes| {
            match READ_UPLOADS.with_borrow(|rows| rows.find(key, bytes)) {
                Some(hit) => ReadSource::Reuse(hit),
                None => ReadSource::Upload(bytes.to_vec()),
            }
        })
    }
}

/// Reuse a large structured upload only after comparing the current bytes at
/// consumption time. A CPU writer can change the array between two draws.
///
/// # Safety
/// As [`bind_cpu`]. The caller must supply the active recording identity and
/// prove that every consumer of this binding only reads the slice.
pub unsafe fn bind_cpu_read_only(image: usize, buffer: &InlineBuffer, frame: FrameGeneration) -> Result<NativeBinding> {
    unsafe { bind_cpu_snapshot(image, buffer, Some(frame)) }
}

unsafe fn bind_cpu_snapshot(image: usize, buffer: &InlineBuffer, frame: Option<FrameGeneration>) -> Result<NativeBinding> {
    let readable = |addr: usize, len: usize| crate::startup_rawview_pool::readable(addr, len);
    let decoded = buffer.decoded()?;
    let key = frame
        .filter(|_| decoded.class == Class::Structured && (0x1_0001..=READ_ONLY_BYTES as u64).contains(&decoded.bytes))
        .map(|frame| ReadKey { frame, image, input: *buffer });
    let bytes = if let Some(key) = key {
        match unsafe { read_source(key, &decoded, &readable) }? {
            ReadSource::Reuse(hit) => {
                sv_core::startup_guard_log::observe_once("ctx-inline read-only reuse", 0, || {
                    format!("ptr={:#x} bytes={} frame={:?}", buffer.ptr, decoded.bytes, key.frame)
                });
                return Ok(hit);
            }
            ReadSource::Upload(bytes) => bytes,
        }
    } else {
        unsafe { snapshot_bytes(&decoded, format_args!("{buffer:?}"), &readable) }?
    };
    let describe = || {
        format!(
            "native CPU buffer {buffer:?} class {:?} -> {} bytes stride {} format {:?}; bound native from the frame upload owner",
            decoded.class,
            bytes.len(),
            decoded.stride,
            decoded.format
        )
    };
    let binding = upload_snapshot(image, &decoded, &bytes, (2 << 32) | decoded.class.key(), describe)?;
    if let Some(key) = key {
        READ_UPLOADS.with_borrow_mut(|rows| rows.insert(key, bytes, &binding));
    }
    Ok(binding)
}

fn upload_snapshot(image: usize, decoded: &Decoded, bytes: &[u8], log_key: u64, describe: impl FnOnce() -> String) -> Result<NativeBinding> {
    let snap_bytes = bytes;
    let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    if decoded.format.is_some() {
        usage |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
    }
    // The consumer's descriptor type is not known here. Try a uniform-capable slice first; the
    // uploader refuses ranges above the device's maxUniformBufferRange, then storage only.
    let slice = if snap_bytes.len() <= 0x1_0000 {
        crate::startup_reader_draws::upload(image, snap_bytes, usage | vk::BufferUsageFlags::UNIFORM_BUFFER)
            .or_else(|_| crate::startup_reader_draws::upload(image, snap_bytes, usage))?
    } else {
        crate::startup_reader_draws::upload(image, snap_bytes, usage)?
    };
    let key = (vk::Handle::as_raw(slice.buffer), slice.offset);
    STRIDES
        .lock()
        .ok()
        .context("ctx-inline stride lock poisoned")?
        .get_or_insert_with(HashMap::new)
        .insert(key, decoded.stride);
    let (buffer, offset, range) = (slice.buffer, slice.offset, slice.range);
    let lease: Lease = Arc::new(InlineLease { key, _slice: slice.lease });
    sv_core::startup_guard_log::observe_once("ctx-inline buffer bind", log_key, describe);
    Ok(NativeBinding::Buffer {
        owner: OWNER,
        buffer,
        offset,
        range,
        element_stride: Some(decoded.stride),
        shader_offset: 0,
        format: decoded.format,
        lease,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_key(ptr: usize, len: usize) -> ReadKey {
        ReadKey {
            image: 1,
            frame: FrameGeneration::synthetic(1, 2),
            input: InlineBuffer::from_engine(ptr, len as u32, 16, 0).unwrap(),
        }
    }

    fn fake_upload(len: usize) -> NativeBinding {
        NativeBinding::Buffer {
            owner: OWNER, buffer: vk::Buffer::null(), offset: 128, range: len as u64,
            shader_offset: 0, element_stride: Some(16), format: None, lease: Arc::new(()),
        }
    }

    #[test]
    fn read_only_upload_requires_same_source_frame_bytes_and_live_lease() {
        let mut rows = ReadUploads::default();
        let mut bytes = vec![3; 96_000];
        let key = read_key(4096, bytes.len());
        let original = fake_upload(bytes.len());
        rows.insert(key, bytes.clone(), &original);
        let hit = rows.find(key, &bytes).unwrap();
        let NativeBinding::Buffer { lease: first, .. } = &original else { unreachable!() };
        let NativeBinding::Buffer { lease, offset, range, element_stride, .. } = &hit else { unreachable!() };
        assert!(Arc::ptr_eq(first, lease));
        assert_eq!((*offset, *range, *element_stride), (128, 96_000, Some(16)));
        for different in [
            ReadKey { frame: FrameGeneration::synthetic(2, 2), ..key },
            ReadKey { frame: FrameGeneration::synthetic(1, 3), ..key },
            ReadKey { image: 2, ..key },
            read_key(8192, bytes.len()),
            ReadKey { input: InlineBuffer { stride: 32, ..key.input }, ..key },
            ReadKey { input: InlineBuffer { format: InlineFormat::Raw, ..key.input }, ..key },
        ] {
            assert!(rows.find(different, &bytes).is_none());
        }
        bytes[1234] ^= 1;
        assert!(rows.find(key, &bytes).is_none());
        bytes[1234] ^= 1;
        drop(original);
        assert!(rows.find(key, &bytes).is_some());
        drop(hit);
        assert!(rows.find(key, &bytes).is_none());
    }

    #[test]
    fn read_only_upload_checks_live_bytes_and_owns_only_the_miss() {
        let mut data = vec![3u8; 96_000];
        let len = data.len();
        let ptr = data.as_mut_ptr();
        let key = read_key(ptr as usize, len);
        let decoded = key.input.decoded().unwrap();
        let upload = fake_upload(len);
        READ_UPLOADS.with_borrow_mut(|rows| rows.insert(key, data.clone(), &upload));
        let readable = |addr, size| addr == ptr as usize && size == len;
        // SAFETY: data remains allocated throughout and writes occur between reads.
        let read = || unsafe { read_source(key, &decoded, &readable) }.unwrap();
        assert!(matches!(read(), ReadSource::Reuse(_)));
        unsafe { ptr.add(len - 1).write(7) };
        let ReadSource::Upload(bytes) = read() else { panic!("changed last byte reused the old upload") };
        unsafe { ptr.add(len - 1).write(3) };
        assert_eq!(bytes[len - 1], 7);
        assert!(matches!(read(), ReadSource::Reuse(_)));
        READ_UPLOADS.with_borrow_mut(|rows| rows.0.clear());
    }

    #[test]
    fn read_only_upload_revalidates_range_before_cache_hit() {
        let data = vec![5u8; 96_000];
        let key = read_key(data.as_ptr() as usize, data.len());
        let decoded = key.input.decoded().unwrap();
        let upload = fake_upload(data.len());
        READ_UPLOADS.with_borrow_mut(|rows| rows.insert(key, data.clone(), &upload));
        let deny = |addr, len| {
            assert_eq!((addr, len), (data.as_ptr() as usize, data.len()));
            false
        };
        // SAFETY: the validator denies access even though the cache has a live lease.
        let error = unsafe { read_source(key, &decoded, &deny) }.err().expect("unreadable range");
        assert!(error.to_string().contains("is not readable memory"));
        READ_UPLOADS.with_borrow_mut(|rows| rows.0.clear());
    }

    #[test]
    fn read_only_upload_bounds_snapshot_storage_and_entry_count() {
        let mut rows = ReadUploads::default();
        for len in [65536, READ_ONLY_BYTES + 16] {
            rows.insert(read_key(1, len), vec![0; len], &fake_upload(len));
            assert!(rows.0.is_empty());
        }
        let small = fake_upload(96_000);
        for ptr in 1..=READ_ONLY_ENTRIES + 1 {
            rows.insert(read_key(ptr, 96_000), vec![1; 96_000], &small);
        }
        assert_eq!(rows.0.len(), READ_ONLY_ENTRIES);
        assert_eq!(rows.0.front().unwrap().key.input.ptr, 2);
        let full = fake_upload(READ_ONLY_BYTES);
        rows.insert(read_key(1, READ_ONLY_BYTES), vec![0; READ_ONLY_BYTES], &full);
        assert_eq!(rows.0.len(), 1);
        assert_eq!(rows.0[0].bytes.len(), READ_ONLY_BYTES);
    }

    const ADDR: u64 = 0x0000_7FF6_1234_5670;

    fn lo(addr: u64) -> u32 {
        addr as u32
    }
    fn hi(addr: u64) -> u32 {
        (addr >> 32) as u32 & 0xFFFF
    }

    #[test]
    fn phase_structured_rebind_keeps_identity_and_snapshots_only_at_consumption() {
        let mut block = vec![0usize; 0x800];
        let ctx = block.as_mut_ptr() as usize;
        let slot = 0x2ddu16;
        let at = 0x40 / 8 + usize::from(slot);
        let mut data = [1u8; 31 * 64];
        let ptr = data.as_mut_ptr() as usize;
        unsafe { store_structured(ctx, slot.into(), ptr, 31, 64, 0) }.unwrap();
        let word = block[at];
        let source = structured_source(ctx, slot, word).unwrap();
        assert_eq!((source.bytes, source.stride), (31 * 64, 64));
        data[0] = 77;
        let (_, snap) = unsafe { snapshot_cpu(&source, &|p, n| p == ptr && n == data.len()) }.unwrap();
        assert_eq!(snap, data);
        unsafe { store_structured(ctx, slot.into(), ptr + 64, 2, 32, 0) }.unwrap();
        assert_eq!(block[at], word);
        let rebound = structured_source(ctx, slot, word).unwrap();
        assert_eq!((rebound.ptr, rebound.bytes, rebound.stride), (ptr + 64, 64, 32));
        assert!(structured_source(ctx, slot, ctx + CTX_INLINE_RECORDS + 32 * usize::from(slot)).is_none());
        assert!(structured_source(ctx, slot + 1, word).is_none());
        assert!(structured_source(ctx + 8, slot, word).is_none());
        assert!(std::thread::spawn(move || structured_source(ctx, slot, word)).join().unwrap().is_none());
    }

    #[test]
    fn structured_owner_rebinds_with_the_range_and_clears_on_ordinary_publication() {
        let mut block = [0usize; 16];
        let ctx = block.as_mut_ptr() as usize;
        let bytes = [0u8; 128];
        let ptr = bytes.as_ptr() as usize;
        unsafe { store_structured(ctx, 1, ptr, 1, 64, 0x30000) }.unwrap();
        let word = block[9];
        assert_eq!(structured_owner(ctx, 1, word), Some(0x30000));
        assert_eq!(structured_owner(ctx, 1, 0), None);
        assert_eq!(structured_owner(ctx, 2, word), None);
        assert_eq!(structured_owner(ctx + 8, 1, word), None);
        assert_eq!(std::thread::spawn(move || structured_owner(ctx, 1, word)).join().unwrap(), None);
        unsafe { store_structured(ctx, 1, ptr + 64, 1, 64, 0x40000) }.unwrap();
        assert_eq!(block[9], word);
        assert_eq!(structured_source(ctx, 1, word).unwrap().ptr, ptr + 64);
        assert_eq!(structured_owner(ctx, 1, word), Some(0x40000));
        unsafe { store_structured(ctx, 1, ptr + 64, 1, 64, 0) }.unwrap();
        assert_eq!(structured_owner(ctx, 1, word), None);
        assert_eq!(structured_source(ctx, 1, word).unwrap().ptr, ptr + 64);
    }

    #[test]
    fn phase_structured_sizes_and_replay_preserve_unrelated_slots() {
        let mut block = vec![0usize; 0x800];
        let ctx = block.as_mut_ptr() as usize;
        assert!(!unsafe { publish_structured(ctx, 1, 0, 0, 0) }.unwrap());
        for (slot, ptr, count, stride) in [
            (1, 0, 1, 64), (1, 8, u32::MAX, 64), (1, 8, 1, 0),
            (1, usize::MAX, 1, 64), (crate::bind_tables::table::C0_SLOTS as u32, 0, 0, 64),
        ] {
            assert!(unsafe { store_structured(ctx, slot, ptr, count, stride, 0) }.is_err());
        }
        assert!(block.iter().all(|word| *word == 0));
        unsafe { store_structured(ctx, 1, 0, 0, 64, 0) }.unwrap();
        let empty = structured_source(ctx, 1, block[9]).unwrap();
        let (_, bytes) = unsafe { snapshot_cpu(&empty, &|_, _| false) }.unwrap();
        assert_eq!(bytes, vec![0; 64]);
    }

    #[test]
    fn raw_branch_fmt_39() {
        // fmt 39, bytes 0x123: d1 = hi16 | 0x10000, d2 = 0x123, d3 = 805326852.
        let d = [lo(ADDR), hi(ADDR) | 0x1_0000, 0x123, 805_326_852];
        let got = decode(d).unwrap();
        assert_eq!(got, Decoded { addr: ADDR, class: Class::Raw, stride: 1, count: 0x123, bytes: 0x123, format: None });
    }

    #[test]
    fn structured_branch_smh_scratch() {
        // 00933580(ctx, slot, ptr, 176*5, 176): d1 = hi16 | (176 << 16), d2 = 5, d3 = 20996.
        let d = [lo(ADDR), hi(ADDR) | (176 << 16), 880 / 176, 20_996];
        let got = decode(d).unwrap();
        assert_eq!(got.class, Class::Structured);
        assert_eq!((got.addr, got.stride, got.count, got.bytes, got.format), (ADDR, 176, 5, 880, None));
        // bytes not a multiple of stride: d2 floors, the GPU reads count * stride.
        let d = [lo(ADDR), hi(ADDR) | (0x80 << 16), 0x1FF / 0x80, 20_996];
        assert_eq!(decode(d).unwrap().bytes, 3 * 0x80);
        // stride above 0x3FFF: the stride field keeps (stride << 16) & 0x3FFF0000.
        let d = [lo(ADDR), hi(ADDR) | ((0x4010u32 << 16) & 0x3FFF_0000), 2, 20_996];
        assert_eq!(decode(d).unwrap().stride, 0x10);
        // stride 1 doubles as typed code 62 (8_UINT).
        let d = [lo(ADDR), hi(ADDR) | (1 << 16), 9, 20_996];
        assert_eq!(decode(d).unwrap().format, Some(vk::Format::R8_UINT));
    }

    #[test]
    fn typed_branches() {
        // case 2: 0xFAC0000004D, a4 >>= 4, element 16 -> d3 = 0x4D << 12 | 0xFAC.
        let d = [lo(ADDR), hi(ADDR) | (16 << 16), 0x40 >> 4, (0x4D << 12) | 0xFAC];
        let got = decode(d).unwrap();
        assert_eq!(got.class, Class::Typed { code: 2 });
        assert_eq!((got.format, got.stride, got.count, got.bytes), (Some(vk::Format::R32G32B32A32_SFLOAT), 16, 4, 0x40));
        // case 42: 0x20400000014, a4 >>= 2 -> R32_UINT.
        let d = [lo(ADDR), hi(ADDR) | (4 << 16), 8, (0x14 << 12) | 0x204];
        assert_eq!(decode(d).unwrap().format, Some(vk::Format::R32_UINT));
        // case 57: 0x2040000000B, a4 >>= 1 -> R16_UINT.
        let d = [lo(ADDR), hi(ADDR) | (2 << 16), 8, (0x0B << 12) | 0x204];
        let got = decode(d).unwrap();
        assert_eq!((got.class, got.format, got.bytes), (Class::Typed { code: 57 }, Some(vk::Format::R16_UINT), 16));
        // case 16: 0x22C00000040, a4 >>= 3 -> R32G32_SFLOAT.
        let d = [lo(ADDR), hi(ADDR) | (8 << 16), 3, (0x40 << 12) | 0x22C];
        assert_eq!(decode(d).unwrap().format, Some(vk::Format::R32G32_SFLOAT));
        // case 61: v21 = 1, no shift -> R8_UNORM.
        let d = [lo(ADDR), hi(ADDR) | (1 << 16), 7, (0x01 << 12) | 0x204];
        assert_eq!(decode(d).unwrap().format, Some(vk::Format::R8_UNORM));
        // case 6: a4 = 0 -> zero records.
        let d = [lo(ADDR), hi(ADDR) | (12 << 16), 0, (0x4A << 12) | 0x3AC];
        let got = decode(d).unwrap();
        assert_eq!((got.class, got.bytes), (Class::Typed { code: 6 }, 0));
    }

    #[test]
    fn refusals_name_the_words() {
        // case 21 BGRA route: no texel-buffer swizzle.
        let d = [lo(ADDR), hi(ADDR) | (4 << 16), 1, (0x32 << 12) | 0xF2E];
        assert!(format!("{:#}", decode(d).unwrap_err()).contains("lane route"));
        // unknown typed word.
        let d = [lo(ADDR), hi(ADDR) | (4 << 16), 1, (0x7F << 12) | 0x123];
        let e = format!("{:#}", decode(d).unwrap_err());
        assert!(e.contains(&format!("{:08x}", (0x7F << 12) | 0x123)), "{e}");
        // stride-0 structured word (unreachable) and element-size mismatch.
        assert!(decode([lo(ADDR), hi(ADDR), 1, 805_327_364]).is_err());
        assert!(decode([lo(ADDR), hi(ADDR) | (8 << 16), 1, (0x4D << 12) | 0xFAC]).is_err());
        assert!(decode([lo(ADDR), hi(ADDR) | (2 << 16), 1, W3_RAW]).is_err());
        assert!(decode([lo(ADDR), hi(ADDR) | 0x8000_0000 | (4 << 16), 1, W3_STRUCTURED]).is_err());
    }

    #[test]
    fn every_typed_arm_maps_or_refuses_by_name() {
        for &(gfx, dst, code) in TYPED {
            let Some(native) = sv_vkcore::vk_formats::engine_format_to_vk(code, 0) else {
                panic!("code {code} unmapped");
            };
            let d = [lo(ADDR), hi(ADDR) | (native.bytes_per_block << 16), 1, (u32::from(gfx) << 12) | u32::from(dst)];
            match decode(d) {
                Ok(got) if code == 62 => assert_eq!(got.class, Class::Structured),
                Ok(got) => assert_eq!(got.class, Class::Typed { code }),
                Err(e) => assert!(code == 21, "code {code}: {e:#}"),
            }
        }
    }

    /// Fake context: inline area at +0x1E840 / +0x1E3E0 and a descriptor block outside it.
    struct Ctx {
        mem: Vec<u8>,
        desc: Box<[u32; 4]>,
    }

    impl Ctx {
        fn new(area: usize, slot: u16, d: [u32; 4]) -> Self {
            let mut ctx = Ctx { mem: vec![0; 0x2F000], desc: Box::new(d) };
            let record = area + RECORD_BYTES * usize::from(slot) + RECORD_DESCRIPTOR;
            let ptr = ctx.desc.as_ptr() as usize;
            ctx.mem[record..record + 8].copy_from_slice(&ptr.to_le_bytes());
            ctx
        }
        fn base(&self) -> usize {
            self.mem.as_ptr() as usize
        }
    }

    #[test]
    fn recognition_is_structural() {
        let ctx = 0x1000_0000usize;
        assert_eq!(recognise(ctx, 3, ctx + 0x1E840 + 96), Some(Area::Context));
        assert_eq!(recognise(ctx, 3, ctx + 0x1E3E0 + 96), Some(Area::Twin));
        assert_eq!(recognise(ctx, 4, ctx + 0x1E840 + 96), None);
        assert_eq!(recognise(ctx, 3, 0x2000_0000), None);
        assert_eq!(recognise(ctx, 0x800, ctx + 0x1E840 + 32 * 0x800), None);
        assert_eq!(recognise(0, 0, 0x1E840), None);
    }

    #[test]
    fn snapshot_copies_the_described_bytes() {
        let data: Vec<u8> = (0..=255u8).cycle().take(176 * 3).collect();
        let addr = data.as_ptr() as u64;
        let d = [lo(addr), hi(addr) | (176 << 16), 3, W3_STRUCTURED];
        for (area, which) in [(CTX_INLINE_RECORDS, Area::Context), (CTX_INLINE_RECORDS_TWIN, Area::Twin)] {
            let ctx = Ctx::new(area, 5, d);
            let word = ctx.base() + area + 32 * 5;
            let snap = unsafe { snapshot(ctx.base(), 5, word, &|_, _| true) }.unwrap().unwrap();
            assert_eq!(snap.area, which);
            assert_eq!(snap.bytes, data);
            // not this slot's record -> not this class
            assert!(unsafe { snapshot(ctx.base(), 6, word, &|_, _| true) }.unwrap().is_none());
        }
        // null descriptor pointer -> not this class
        let ctx = Ctx { mem: vec![0; 0x2F000], desc: Box::new([0; 4]) };
        let word = ctx.base() + CTX_INLINE_RECORDS;
        assert!(unsafe { snapshot(ctx.base(), 0, word, &|_, _| true) }.unwrap().is_none());
    }

    #[test]
    fn zero_records_bind_one_zero_element() {
        let d = [lo(ADDR), hi(ADDR) | (176 << 16), 0, W3_STRUCTURED];
        let ctx = Ctx::new(CTX_INLINE_RECORDS, 1, d);
        let word = ctx.base() + CTX_INLINE_RECORDS + 32;
        // ADDR is never read: only the descriptor block must be readable.
        let desc = ctx.desc.as_ptr() as usize;
        let snap = unsafe { snapshot(ctx.base(), 1, word, &move |a, _| a == desc) }.unwrap().unwrap();
        assert_eq!(snap.bytes, vec![0; 176]);
    }

    #[test]
    fn unreadable_range_is_a_named_refusal() {
        let d = [lo(ADDR), hi(ADDR) | (176 << 16), 4, W3_STRUCTURED];
        let ctx = Ctx::new(CTX_INLINE_RECORDS, 2, d);
        let word = ctx.base() + CTX_INLINE_RECORDS + 64;
        let desc = ctx.desc.as_ptr() as usize;
        let only_desc = move |a: usize, _: usize| a == desc;
        let e = format!("{:#}", unsafe { snapshot(ctx.base(), 2, word, &only_desc) }.unwrap_err());
        assert!(e.contains("not readable memory") && e.contains("00005204"), "{e}");
        // the real guarded-read helper refuses an unmapped low address
        assert!(!crate::startup_rawview_pool::readable(0x10, 16));
        let low = [0x10, 176 << 16, 1, W3_STRUCTURED];
        let ctx = Ctx::new(CTX_INLINE_RECORDS, 2, low);
        let real = |a: usize, l: usize| crate::startup_rawview_pool::readable(a, l);
        let e = format!("{:#}", unsafe { snapshot(ctx.base(), 2, word_of(&ctx, 2), &real) }.unwrap_err());
        assert!(e.contains("0x10+0xb0"), "{e}");
    }

    /// S3 §7 group 3 (inline_cpu_snapshot): the native engine-input form decodes to exactly what
    /// the V# words of the same `00936560` branch decode to (W3_* words become the expected
    /// header), and its snapshot copies the same bytes.
    #[test]
    fn native_inline_buffer_matches_the_descriptor_branches() {
        let data: Vec<u8> = (0..=255u8).cycle().take(176 * 5).collect();
        let addr = data.as_ptr() as u64;
        let ptr = data.as_ptr() as usize;
        // structured: 00933580(ctx, slot, ptr, 176*5, 176) == d3 0x5204, d2 5.
        let b = InlineBuffer::from_engine(ptr, 880, 176, 0).unwrap();
        assert_eq!(b.format, InlineFormat::Structured);
        assert_eq!(b.decoded().unwrap(), decode([lo(addr), hi(addr) | (176 << 16), 5, W3_STRUCTURED]).unwrap());
        // count truncation: bytes not a multiple of the stride.
        assert_eq!(InlineBuffer::from_engine(ptr, 0x1FF, 0x80, 0).unwrap().decoded().unwrap().bytes, 3 * 0x80);
        // raw (fmt 39) == d3 0x30005004.
        let raw = InlineBuffer::from_engine(ptr, 0x123, 0, ENGINE_FORMAT_RAW).unwrap();
        assert_eq!(raw.decoded().unwrap(), decode([lo(addr), hi(addr) | 0x1_0000, 0x123, W3_RAW]).unwrap());
        // fmt 39 wins over a nonzero stride (branch order).
        assert_eq!(InlineBuffer::from_engine(ptr, 64, 16, ENGINE_FORMAT_RAW).unwrap().format, InlineFormat::Raw);
        // typed: case 2 (R32G32B32A32_SFLOAT), 0x40 bytes -> 4 records.
        let t = InlineBuffer::from_engine(ptr, 0x40, 0, 2).unwrap();
        assert_eq!(t.decoded().unwrap(), decode([lo(addr), hi(addr) | (16 << 16), 4, (0x4D << 12) | 0xFAC]).unwrap());
        // invalid (fmt, stride): no typed arm, BGRA route, zero stride field.
        assert!(InlineBuffer::from_engine(ptr, 16, 0, 29).is_err());
        assert!(InlineBuffer::from_engine(ptr, 16, 0, 21).is_err());
        assert!(InlineBuffer::from_engine(ptr, 16, 0x4000, 0).is_err());
        // snapshot: identical bytes; zero bytes -> one zeroed element.
        let (_, bytes) = unsafe { snapshot_cpu(&b, &|_, _| true) }.unwrap();
        assert_eq!(bytes, data);
        let empty = InlineBuffer::from_engine(ptr, 0, 176, 0).unwrap();
        let (_, bytes) = unsafe { snapshot_cpu(&empty, &|_, _| false) }.unwrap();
        assert_eq!(bytes, vec![0; 176]);
        // unreadable CPU range is a named refusal.
        let e = format!("{:#}", unsafe { snapshot_cpu(&b, &|_, _| false) }.unwrap_err());
        assert!(e.contains("not readable memory"), "{e}");
    }

    fn word_of(ctx: &Ctx, slot: usize) -> usize {
        ctx.base() + CTX_INLINE_RECORDS + 32 * slot
    }
}
