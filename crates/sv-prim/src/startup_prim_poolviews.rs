//! Native owner of the legacy descriptor-pool buffer-view encoders `025D1FC0` and `025D21D0`
//! (ELF VAs; PE RVA = VA + 0x10000). Static evidence only (original ELF, `target/handoff-r41-h1.md`).
//!
//! # Stock contract
//!
//! Both encoders take `(RDI = view record, RSI = engine buffer root, RDX = &{first, count, stride})`
//! and return nothing their callers read. The record is the 0x20-byte raw-view record of the
//! `0135DB40` family: vtable `0A295F50`, `+8 = root`, `+0x10 = 0x14`, `+0x12/+0x16 = -1`, `+0x18`
//! descriptor slot. Each encoder pops a 16-byte slot from the legacy descriptor pool through
//! `0011FFF0` (`[0E3BEC80]`, head `0E3BECA0`; the PC runtime never initialises the pool, so the stock
//! pop stops at INT 41 `00120072`), stores it at `+0x18` and writes the V# words:
//!
//! * `025D1FC0`: `stride != 0` -> structured view of `count` records of `stride` bytes at
//!   `data + first * stride` (dword3 `0x5204`, stride field `stride & 0x3FFF`); `stride == 0` -> raw
//!   byte view (`0x30005004`, stride 1) of `root_stride * count` bytes at `data + first *
//!   root_stride`.
//! * `025D21D0`: `s = stride ? stride : root_stride`. `s == 2` / `s == 4` -> typed index view through
//!   `025D22C0`/`0135FE50` with AGC format `0x0B` / `0x14` (GFX10 `16_UINT` / `32_UINT`; the title's
//!   `MapRetailBufferViewFormat` maps engine codes `0x39` / `0x2A` to exactly these ids, jump table
//!   `09D4ED38`), `count` records at `data + first * s`; otherwise the raw byte view of `s * count`
//!   bytes.
//!
//! All arithmetic is 32-bit as emitted (`imul esi, edx`, `imul eax, [r14+4]`), the root inputs are
//! the engine fields (`+8` count, `+0xC & 0xFFF` stride, `+0x10` kind word, `+0x18` CPU data) and the
//! recipe was clamped against the root by `025D2120` in both constructors. The inputs therefore
//! still carry engine meaning; only the slot pop and the V# words are console.
//!
//! # Callers
//!
//! Direct calls only (no RELA/RIP reference to either entry): `025D1F8D` (`025D1EF0`, the
//! row-189 stage `03C66630 -> 0299EF10 -> 0299F25D -> 025D6CE0` buffer view over a `02C1F370`
//! object), `025D20ED` (`025D2050`, stage `03C59DE0 -> 025D2340` and `03C5A265`, index views over
//! `02C16D50` objects) and the row-252 F10 drain `08530979` / `085309DC`. The drain belongs to the
//! row-252 placement owner (its native cut replaces `08530747..08530B34`), so those return words keep
//! that callsite arm's precedence and replay stock here. Any other return word replays stock and is
//! named once.
//!
//! # The cut
//!
//! Entry thunk at each encoder. Admitted callers get one native alias keyed by the view record (the
//! engine object), the record stays stock and `+0x18` stays null:
//!
//! * the root has a native owner (`startup_prim_rawview` root resolvers: grid roots, row-252
//!   placement, C08 triple, terrain pages) -> a `NativeRawView` in the raw-view registry over that
//!   owner's buffer;
//! * otherwise the root's CPU data is copied into the shared `startup_prim_misc` [`misc::ViewOwner`]
//!   (one root buffer per engine object, shared with the misc owner's own aliases of `02C1F370` /
//!   `02C16D50` objects).
//!
//! Readers resolve both registries through `startup_reader_chokes::probe` (`rawview::acquire`,
//! `misc::live_descriptor`): the lowered draw/copy owners consume them, the remaining stock
//! slot-table copies stop at `skylinevice_reader_choke_read_slot` instead of dereferencing the null
//! slot. Retirement: `01BCBAB0` / `08521AA0` (prim_rawview retire hook) and the sized free `003A4C90`
//! (vtable `0A295F50` slot 1, texfamily free hook `which 0`).
//!
//! Status protocol: 0 stock (original prologue replayed), 1 native (thunk returns to the caller),
//! 2 focused stop.

#![allow(dead_code)]

use crate::{startup_prim_misc as misc, startup_prim_rawview as rawview};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;

const SHIFT: usize = 0x10000;
fn view_vtable_elf() -> usize {
    sv_core::sym!("PrimPoolviewsViewVtableElf_0A295F50")
}
const VIEW_TYPE_RAW: u8 = 0x14;
pub fn buffer_encoder() -> u32 {
    sv_core::sym!("EncodeRetailRawBufferViewDescriptor") as u32
}
pub fn typed_encoder() -> u32 {
    sv_core::sym!("EncodeRetailTypedBufferViewDescriptor") as u32
}

/// Exact return words (ELF) this owner serves, with the constructor they return into.
pub static ADMITTED: std::sync::LazyLock<[(u32, u32, &str); 2]> = std::sync::LazyLock::new(|| [
    (buffer_encoder(), sv_core::sym!("PoolViewBufferAdmittedReturn") as u32, "025D1EF0 buffer view (call 025D1F8D)"),
    (typed_encoder(), sv_core::sym!("PoolViewTypedAdmittedReturn") as u32, "025D2050 index/raw view (call 025D20ED)"),
]);
/// Callers served by an existing callsite arm (stock replay here keeps that precedence).
pub static PRECEDENCE: std::sync::LazyLock<[(u32, u32, &str); 2]> = std::sync::LazyLock::new(|| [
    (buffer_encoder(), sv_core::sym!("PrimPoolviewsCallerReturn_0853097E") as u32, "row-252 F10 drain 08530979 (startup_row252_placement)"),
    (typed_encoder(), sv_core::sym!("PrimPoolviewsCallerReturn_085309E1") as u32, "row-252 F10 drain 085309DC (startup_row252_placement)"),
]);

/// Engine format codes of the typed index views and their AGC ids (`MapRetailBufferViewFormat`).
const INDEX16: (u8, u32) = (0x39, 0x0B);
const INDEX32: (u8, u32) = (0x2A, 0x14);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoder {
    Buffer,
    Typed,
}

impl Encoder {
    fn entry(self) -> u32 {
        match self {
            Self::Buffer => buffer_encoder(),
            Self::Typed => typed_encoder(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub first: u32,
    pub count: u32,
    pub stride: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Raw,
    Structured { stride: u32 },
    Typed { engine_format: u8, agc: u32, stride: u32 },
}

/// The view the stock V# describes, in bytes relative to the root's CPU data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub offset: u64,
    pub bytes: u64,
    pub records: u32,
    pub class: Class,
}

/// Mirrors the stock V# geometry of both encoders (32-bit arithmetic as emitted).
pub fn shape(encoder: Encoder, root_stride: u32, recipe: Recipe) -> Result<Shape> {
    let root_stride = root_stride & 0xfff;
    let Recipe { first, count, stride } = recipe;
    Ok(match encoder {
        Encoder::Buffer if stride != 0 => {
            // 025D1FE7..025D200C: stride field = (stride << 16) & 0x3FFF0000.
            ensure!(stride <= 0x3fff, "structured stride {stride:#x} exceeds the 14-bit V# field");
            Shape {
                offset: u64::from(first.wrapping_mul(stride)),
                bytes: u64::from(count) * u64::from(stride),
                records: count,
                class: Class::Structured { stride },
            }
        }
        Encoder::Buffer => {
            // 025D2022..025D204E: raw bytes, records = root_stride * count (32-bit).
            let records = root_stride.wrapping_mul(count);
            Shape {
                offset: u64::from(first.wrapping_mul(root_stride)),
                bytes: u64::from(records),
                records,
                class: Class::Raw,
            }
        }
        Encoder::Typed => {
            let s = if stride != 0 { stride } else { root_stride };
            if s == 2 || s == 4 {
                // 025D221D..025D225D: typed index view, base data + first * s.
                let (engine_format, agc) = if s == 2 { INDEX16 } else { INDEX32 };
                Shape {
                    offset: u64::from(first.wrapping_mul(s)),
                    bytes: u64::from(count) * u64::from(s),
                    records: count,
                    class: Class::Typed { engine_format, agc, stride: s },
                }
            } else {
                // 025D2269..025D2290: raw bytes, records = s * count (32-bit).
                let records = s.wrapping_mul(count);
                Shape {
                    offset: u64::from(first.wrapping_mul(s)),
                    bytes: u64::from(records),
                    records,
                    class: Class::Raw,
                }
            }
        }
    })
}

/// Vulkan format of a typed class through the one shared engine-format table.
fn typed_format(engine_format: u8, stride: u32) -> Result<ash::vk::Format> {
    let entry = sv_vkcore::vk_formats::engine_format_to_vk(engine_format, 0)
        .with_context(|| format!("engine format {engine_format:#x} left the shared table"))?;
    ensure!(
        entry.bytes_per_block == stride
            && entry.block_extent.width == 1
            && entry.block_extent.height == 1,
        "engine format {engine_format:#x} is not a {stride}-byte buffer element"
    );
    ensure!(
        misc::engine_format_to_vk(engine_format) == Some(entry.format),
        "misc buffer-view table disagrees with vk_formats for {engine_format:#x}"
    );
    Ok(entry.format)
}

// ------------------------------------------------------------ guest reads

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Root {
    count: u32,
    stride: u32,
    kind_word: u32,
    data: usize,
}

/// The freshly published stock record: vtable, `+8 == root`, type 0x14, cold slot.
fn record_matches(image: usize, view: usize, root: usize) -> bool {
    if view == 0 || root == 0 || view & 7 != 0 || root & 7 != 0 {
        return false;
    }
    // SAFETY: both pointers come from the stock constructor at the checked entry.
    unsafe {
        rd::<usize>(view) == image + SHIFT + view_vtable_elf()
            && rd::<usize>(view + 8) == root
            && rd::<u8>(view + 0x10) == VIEW_TYPE_RAW
            && rd::<usize>(view + 0x18) == 0
    }
}

// ------------------------------------------------------------ registry

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    /// `startup_prim_rawview` registry (native root owner).
    Rawview,
    /// `startup_prim_misc` view owner (CPU root copied into a host-visible buffer).
    Misc,
    /// Zero-byte view: no alias (stock encodes an empty V# no shader can read).
    Empty,
}

static ALIASES: Mutex<BTreeMap<(usize, usize), Home>> = Mutex::new(BTreeMap::new());

fn aliases() -> std::sync::MutexGuard<'static, BTreeMap<(usize, usize), Home>> {
    ALIASES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Retire the alias this owner published for `view` (prior reuse through `01BCBAB0`, deferred
/// destroy `08521AA0`, or the sized free `003A4C90`). `false` = not ours.
pub fn retire(image: usize, view: usize) -> Result<bool> {
    let Some(home) = aliases().remove(&(image, view)) else {
        return Ok(false);
    };
    match home {
        Home::Rawview => {
            rawview::forget(image, view);
        }
        Home::Misc => {
            misc::retire_alias(image, view)?;
        }
        Home::Empty => {}
    }
    Ok(true)
}

pub fn is_ours(image: usize, view: usize) -> bool {
    aliases().contains_key(&(image, view))
}

/// Device teardown: the two registries drop their own resources; forget the identities.
pub fn retire_device() -> bool {
    let mut all = aliases();
    let live = !all.is_empty();
    all.clear();
    live
}

fn note_unadmitted(encoder: Encoder, return_elf: u32) {
    static SEEN: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.contains(&(encoder.entry(), return_elf)) {
        return;
    }
    seen.push((encoder.entry(), return_elf));
    drop(seen);
    let arm = PRECEDENCE
        .iter()
        .find(|(e, r, _)| *e == encoder.entry() && *r == return_elf)
        .map_or("no callsite arm", |(_, _, arm)| *arm);
    eprintln!(
        "SkylineVice pool view: {:#010x} caller return {return_elf:#010x} not admitted ({arm}); stock encoder replayed",
        encoder.entry()
    );
}

// ------------------------------------------------------------ the cut

fn encode(image: usize, encoder: Encoder, view: usize, root: usize, recipe_at: usize, ret: usize) -> Result<u32> {
    ensure!(image != 0, "missing title image");
    let return_elf = ret.wrapping_sub(image + SHIFT) as u32;
    if !ADMITTED.iter().any(|(e, r, _)| *e == encoder.entry() && *r == return_elf) {
        note_unadmitted(encoder, return_elf);
        return Ok(STOCK);
    }
    if !record_matches(image, view, root) || recipe_at == 0 || recipe_at & 3 != 0 {
        // Not the stock record the constructor just published: unrelated owner, replay stock.
        return Ok(STOCK);
    }
    // A reused record (prior) may still carry an alias if the 01BCBAB0 hook was bypassed.
    retire(image, view)?;
    // SAFETY: the clamped recipe and the root are live engine data at the entry.
    let (recipe, root_fields) = unsafe {
        (
            Recipe { first: rd(recipe_at), count: rd(recipe_at + 4), stride: rd(recipe_at + 8) },
            Root {
                count: rd(root + 8),
                stride: u32::from(rd::<u16>(root + 0xc) & 0xfff),
                kind_word: rd(root + 0x10),
                data: rd(root + 0x18),
            },
        )
    };
    let shape = shape(encoder, root_fields.stride, recipe)?;
    if let Class::Typed { engine_format, agc, .. } = shape.class {
        // Prove the AGC id against the title's own pure mapper (01342F90) once per call.
        let mapped = unsafe {
            misc::with_guest_tables(image as *const u8, |tables| Ok((tables.map_format)(i32::from(engine_format), 2)))
        }?;
        ensure!(
            mapped as u32 == agc,
            "MapRetailBufferViewFormat({engine_format:#x}) = {:#x}, encoder uses {agc:#x}",
            mapped as u32
        );
    }
    if shape.bytes == 0 {
        aliases().insert((image, view), Home::Empty);
        return Ok(NATIVE);
    }
    if let Some(backing) = rawview::native_root(image, root)? {
        let class = match shape.class {
            Class::Raw => rawview::ViewClass::Raw,
            Class::Structured { stride } => rawview::ViewClass::Structured { stride },
            Class::Typed { engine_format, stride, .. } => rawview::ViewClass::Typed {
                engine_format,
                format: typed_format(engine_format, stride)?,
                stride,
            },
        };
        let native = rawview::ViewShape { offset: shape.offset, range: shape.bytes, records: shape.records, class };
        let recipe = rawview::Recipe { first: recipe.first, count: recipe.count, selector: recipe.stride };
        return match rawview::publish_shape(image, view, root, recipe, native, backing)? {
            rawview::STATUS_NATIVE => {
                aliases().insert((image, view), Home::Rawview);
                Ok(NATIVE)
            }
            status => {
                eprintln!(
                    "SkylineVice pool view {view:#x}: native root {root:#x} refused {:#x}+{:#x} (status {status})",
                    shape.offset, shape.bytes
                );
                Ok(STOP)
            }
        };
    }
    // Stock CPU root: one native copy per engine object in the shared misc owner.
    if root_fields.data == 0 {
        return Ok(STOCK); // unbacked: stock reaches the pool pop and its INT 41
    }
    let logical = root_fields
        .count
        .checked_mul(root_fields.stride)
        .map(u64::from)
        .context("root byte size wraps the stock 32-bit width")?;
    ensure!(
        shape.offset.checked_add(shape.bytes).is_some_and(|end| end <= logical),
        "view {:#x}+{:#x} exceeds the root's {logical:#x} bytes",
        shape.offset,
        shape.bytes
    );
    let (layout, stride) = match shape.class {
        Class::Raw => (misc::Layout::Raw, 1),
        Class::Structured { stride } => (misc::Layout::Structured, stride),
        Class::Typed { engine_format, agc, stride } => {
            typed_format(engine_format, stride)?;
            (misc::Layout::Typed { code: engine_format, agc }, stride)
        }
    };
    let plan = misc::Plan { layout, byte_offset: shape.offset, byte_len: shape.bytes, stride, unbacked: false };
    let object = misc::Object {
        count: root_fields.count,
        stride: root_fields.stride,
        kind_word: root_fields.kind_word,
        backing: root_fields.data,
    };
    match misc::bind_alias(image, view, root, object, plan)? {
        misc::NATIVE => {
            aliases().insert((image, view), Home::Misc);
            Ok(NATIVE)
        }
        _ => Ok(STOCK), // Vulkan exhaustion: stock (pool pop) is the original failure path
    }
}

fn bridge(name: &str, run: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice pool view {name}: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice pool view {name} panicked");
            STOP
        }
    }
}

/// Entry of `025D1FC0` (RDI view, RSI root, RDX recipe; `ret` = caller return address).
///
/// # Safety
/// Called only from the checked entry thunk with the stock live-ins.
pub unsafe extern "sysv64" fn skylinevice_prim_poolview_buffer(
    image: usize,
    view: usize,
    root: usize,
    recipe: usize,
    ret: usize,
) -> u32 {
    bridge("025D1FC0", || encode(image, Encoder::Buffer, view, root, recipe, ret))
}

/// Entry of `025D21D0` (RDI view, RSI root, RDX recipe; `ret` = caller return address).
///
/// # Safety
/// Called only from the checked entry thunk with the stock live-ins.
pub unsafe extern "sysv64" fn skylinevice_prim_poolview_typed(
    image: usize,
    view: usize,
    root: usize,
    recipe: usize,
    ret: usize,
) -> u32 {
    bridge("025D21D0", || encode(image, Encoder::Typed, view, root, recipe, ret))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(first: u32, count: u32, stride: u32) -> Recipe {
        Recipe { first, count, stride }
    }

    #[test]
    fn buffer_encoder_geometry() {
        // 025D6CE0: root 0x4803 x 0x38, recipe {2, 0x4801, 0x38} -> structured.
        let s = shape(Encoder::Buffer, 0x38, r(2, 0x4801, 0x38)).unwrap();
        assert_eq!((s.offset, s.bytes, s.records), (0x70, 0x4801 * 0x38, 0x4801));
        assert_eq!(s.class, Class::Structured { stride: 0x38 });
        // stride 0: raw bytes over the root stride.
        let s = shape(Encoder::Buffer, 0x10, r(3, 5, 0)).unwrap();
        assert_eq!((s.offset, s.bytes, s.class), (0x30, 0x50, Class::Raw));
        assert!(shape(Encoder::Buffer, 0x10, r(0, 1, 0x4000)).is_err());
    }

    #[test]
    fn typed_encoder_geometry() {
        // 03C5A265: index root of stride 2, recipe {0, n, 0} -> R16 index view.
        let s = shape(Encoder::Typed, 2, r(0, 100, 0)).unwrap();
        assert_eq!(s.class, Class::Typed { engine_format: 0x39, agc: 0x0B, stride: 2 });
        assert_eq!((s.offset, s.bytes), (0, 200));
        let s = shape(Encoder::Typed, 8, r(1, 6, 4)).unwrap();
        assert_eq!(s.class, Class::Typed { engine_format: 0x2A, agc: 0x14, stride: 4 });
        assert_eq!((s.offset, s.bytes), (4, 24));
        // 025D2431: recipe stride 1 -> raw bytes.
        let s = shape(Encoder::Typed, 2, r(0, 0x200, 1)).unwrap();
        assert_eq!((s.offset, s.bytes, s.class), (0, 0x200, Class::Raw));
        // 32-bit wrap of the stock offset is kept.
        let s = shape(Encoder::Typed, 3, r(0x8000_0000, 1, 0)).unwrap();
        assert_eq!(s.offset, u64::from(0x8000_0000u32.wrapping_mul(3)));
    }

    #[test]
    fn shared_format_table_agrees() {
        assert_eq!(typed_format(0x39, 2).unwrap(), ash::vk::Format::R16_UINT);
        assert_eq!(typed_format(0x2A, 4).unwrap(), ash::vk::Format::R32_UINT);
        assert!(typed_format(0x39, 4).is_err());
    }

    #[test]
    fn admission_is_by_exact_return() {
        assert!(ADMITTED.iter().all(|(e, r, _)| PRECEDENCE.iter().all(|(pe, pr, _)| (e, r) != (pe, pr))));
        assert!(!retire(1, 2).unwrap());
    }
}
