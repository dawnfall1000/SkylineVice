//! Native sampled view (`014CCAA0`) over every natively backed root.
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence only (no boot).
//!
//! Stock contract (`014CCAA0..014CCBC0`, original ELF):
//! `014CCAA0(RDI=root, RSI=&mut {first, count, selector}, RDX=prior aux) -> RAX aux`. A null root asserts
//! (`014CCC95`). A null `prior` allocates a 0x20-byte aux (vtable `0A398DE0`, `+8` root, `+0x10` 0x14,
//! `+0x12/+0x16` = -1, `+0x18` = 0); a non-null `prior` is reset by `01BCBAB0` and reused. The range is
//! clamped in place to the buffer (`first >= count*stride/width` -> last element; `count` shortened
//! to fit), then `014CA270(aux, root, range)` (`014CCBB9`, return word `014CCBBE`) validates the view
//! against the title format tables and pops a descriptor slot from the legacy pool `0E3BEC80`
//! (console half; empty on PC, INT 41 `014CA5DB`). A false return releases the aux and returns null
//! (`014CCCC7`). The CPU root fields (`+8` count, `+0xC` stride, `+0x10` kind word) carry engine
//! meaning at that call.
//!
//! Cut: the existing byte-checked cut at `014CCBB9` (`attach_ps5_row180_c08_post`, one thunk, no
//! per-caller arm) hands every `014CCAA0` call to `skylinevice_row180_c08_post_view`; after the C08
//! post arm (existing arm, phase-2 debt) declines, that function asks [`bind`]. Admission (r205) is by
//! arguments only: the root resolves in ANY native root registry (`startup_prim_rawview::resolve_root`:
//! typed grid roots, row-252 placement and keyed transient buffers, C08 triple, terrain page table,
//! ambient shell, `startup_prim_misc` roots, `startup_rawview_pool` roots) and the validated window is
//! one the owner can express (verified `vk_formats` element for typed views, inside the root). The
//! validation half of `014CA270` is reproduced exactly (`startup_prim_misc::plan_buffer_view` over the
//! guest tables) and only the console half is replaced: the descriptor slot is never popped, aux `+0x18`
//! stays null, and the view is published natively keyed by (image, aux). A root in no registry, an aux
//! that already carries a stock slot, or a window the owner cannot express returns STOCK and is recorded
//! once (`observe_once`, root fields and caller return word for the log): the stock call then runs (the
//! legacy pool `0E3BEC80` exists natively since `224086e`) with its original failure path and `014CCCC7`
//! release. A failed stock validation also stays stock (original failure path).
//!
//! Consumers: `startup_reader_chokes` resolves the aux through [`reader_resolver`] into a
//! `NativeBinding::Buffer` (aligned storage range + `shader_offset` + the Vulkan format of the one shared
//! `vk_formats` table for typed views). A typed sampled read reaches the bind builder as
//! `UNIFORM_TEXEL_BUFFER` and is served by `startup_texel_views` (root buffers carry the texel usage bits
//! and are registered capable). Structured/raw views stay storage ranges.
//!
//! Retirement: the shared aux destructor cut (`002F272C`, `skylinevice_prim_misc_retire`) calls
//! [`retire`] through `register_aux_retire_hook`; the root destroy hook (`002F0BE0`, `skylinevice_grid_root_retire`) calls
//! [`retire_root`]; device teardown calls [`retire_device`] before the roots. The registry holds the
//! root lease only; recordings retain the binding lease until their fence. A stale aux (freed and
//! reallocated at the same address, wrong vtable/root/null-slot) or a replaced root generation never
//! resolves.
//!
//! Lock audit: `VIEWS` is a leaf mutex. `bind` takes no lock while calling the guest tables, the
//! renderer pool lock (limits) or the grid-root registry; it inserts under `VIEWS` only. The resolver
//! clones an entry under `VIEWS`, releases it, then asks the grid-root registry; it never takes the
//! renderer pool lock (limits were cached at bind). Removed entries are dropped after unlocking.

use crate::{
    startup_prim_rawview::{RootBacking, resolve_root},
    startup_prim_misc::{Layout, Object, Plan, plan_buffer_view, with_guest_tables},
    startup_rawview_pool::storage_range,
    startup_reader_chokes::{Lease, NativeBinding, register_resolver},
    startup_title_memory::read_title_memory,
    vk_device::with_startup_device,
    vk_formats::engine_format_to_vk,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    sync::{Mutex, atomic::{AtomicU64, Ordering}},
};

const SHIFT: usize = 0x10000;
static AUX_VTABLE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable"));
const AUX_TYPE: u8 = 0x14;

pub(crate) const STOCK: u32 = 0;
pub(crate) const NATIVE: u32 = 1;
pub(crate) const STOP: u32 = 2;

#[derive(Clone)]
#[allow(dead_code)] // layout and generation are diagnostics for the next consumer
struct View {
    root: usize,
    root_generation: u64,
    buffer: vk::Buffer,
    /// Absolute byte offset of the first element inside `buffer`.
    offset: u64,
    range: u64,
    format: Option<vk::Format>,
    layout: Layout,
    stride: u32,
    alignment: u64,
    max_range: u64,
    generation: u64,
}

static VIEWS: Mutex<BTreeMap<(usize, usize), View>> = Mutex::new(BTreeMap::new());
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Where a validated plan lands inside the root's native buffer; typed views carry the Vulkan format of
/// the shared table. `Err` (a shape the owner cannot express: stock + observe) for a window outside the
/// root or a format the buffer table cannot express.
fn place(
    plan: &Plan,
    base: u64,
    size: u64,
) -> Result<(u64, u64, Option<vk::Format>)> {
    let end = plan.byte_offset.checked_add(plan.byte_len).context("grid sampled view overflows")?;
    ensure!(plan.byte_len != 0 && end <= size, "grid sampled view [{:#x}, {end:#x}) outside the {size:#x}-byte root", plan.byte_offset);
    let format = match plan.layout {
        Layout::Typed { code, .. } => {
            let mapped = engine_format_to_vk(code, 0)
                .with_context(|| format!("engine selector {code:#x} has no verified buffer format"))?;
            ensure!(
                mapped.block_extent.width == 1 && mapped.block_extent.height == 1 && mapped.aspect == vk::ImageAspectFlags::COLOR,
                "engine selector {code:#x} is not a buffer element format"
            );
            ensure!(
                mapped.bytes_per_block == plan.stride && plan.byte_offset % u64::from(plan.stride.max(1)) == 0 && plan.byte_len % u64::from(plan.stride.max(1)) == 0,
                "engine selector {code:#x}: format width {} differs from the view stride {}",
                mapped.bytes_per_block,
                plan.stride
            );
            Some(mapped.format)
        }
        Layout::Structured | Layout::Raw => None,
    };
    Ok((base + plan.byte_offset, plan.byte_len, format))
}

fn read_aux(aux: usize) -> Result<[u8; 0x20]> {
    let mut bytes = [0u8; 0x20];
    read_title_memory(aux as *const u8, &mut bytes)?;
    Ok(bytes)
}

fn word(bytes: &[u8], at: usize) -> usize {
    usize::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

/// Stock-only `014CCAA0` case, recorded once per (caller, root shape, reason): the root producers and
/// shapes without a native owner. `ret` is the ELF return word of the `014CCAA0` call (log only).
fn observe_stock(why: &'static str, ret: u32, obj: usize, range: *const u32, detail: String) {
    const SITES: [&str; 4] = [
        "sampled view stock/0", "sampled view stock/1", "sampled view stock/2", "sampled view stock/3",
    ];
    let mut fields = [0u8; 0x20];
    let read = obj != 0 && read_title_memory(obj as *const u8, &mut fields).is_ok();
    let (count, stride_word, kind_word, data) = if read {
        (
            u32::from_le_bytes(fields[8..12].try_into().unwrap()),
            u32::from(u16::from_le_bytes(fields[0xC..0xE].try_into().unwrap()) & 0xFFF),
            u32::from_le_bytes(fields[0x10..0x14].try_into().unwrap()),
            word(&fields, 0x18),
        )
    } else {
        (0, 0, 0, 0)
    };
    let recipe = if !range.is_null() && range.addr() & 3 == 0 {
        // SAFETY: cut contract: `range` is the readable clamped recipe.
        Some(unsafe { [range.read(), range.add(1).read(), range.add(2).read()] })
    } else {
        None
    };
    let key = (u64::from(ret) << 32) ^ (u64::from(kind_word) << 12) ^ u64::from(stride_word) ^ (why.len() as u64) << 60;
    sv_core::startup_guard_log::observe_once(SITES[(key ^ (key >> 35)) as usize & 3], key, || {
        format!(
            "014CCAA0 {why}: caller ELF {ret:08X} root {obj:#x} count {count:#x} stride {stride_word:#x} kind {:#x} \
             (word +0x10 {kind_word:#x}) +0x18 {data:#x} recipe {recipe:x?}; {detail}; stock view",
            (kind_word >> 7) & 0x3F,
        )
    });
}

/// Cut at `014CCBB9`: `STOCK` (replay the stock `call 014CA270`), `NATIVE` (AL = 1) or `STOP`
/// (unreadable guest memory or a device query failure only).
/// Claims every root that resolves in a native root registry; `ret` (the caller's ELF return word)
/// is for the stock-only log, never for admission.
///
/// # Safety
/// `aux`/`obj` are the live engine objects at the checked cut and `range` is the readable, already
/// clamped `{first, count, selector}`.
pub(crate) unsafe fn bind(image: usize, aux: usize, obj: usize, range: *const u32) -> u32 {
    // SAFETY: caller contract. Direct in-crate callers (the prerender grid root) have no caller word.
    unsafe { bind_from(image, aux, obj, range, 0) }
}

/// [`bind`] with the caller's ELF return word for the stock-only log (the `014CCBB9` cut).
///
/// # Safety
/// As [`bind`].
pub(crate) unsafe fn bind_from(image: usize, aux: usize, obj: usize, range: *const u32, ret: u32) -> u32 {
    if image == 0 || obj == 0 {
        return STOCK; // stock null-root assertion 014CCC95 stays first
    }
    let root = match resolve_root(image, obj) {
        Ok(Some(root)) => root,
        Ok(None) => {
            observe_stock("root in no native registry", ret, obj, range, String::new());
            return STOCK;
        }
        Err(error) => {
            eprintln!("SkylineVice sampled view owner stopped (root {obj:#x} aux {aux:#x}): {error:#}");
            return STOP;
        }
    };
    match unsafe { publish(image, aux, obj, range, &root) } {
        Ok(Ok(code)) => code,
        Ok(Err((why, detail))) => {
            observe_stock(why, ret, obj, range, detail);
            STOCK
        }
        Err(error) => {
            eprintln!("SkylineVice sampled view owner stopped (root {obj:#x} aux {aux:#x}): {error:#}");
            STOP
        }
    }
}

/// Inner `Err((reason, detail))`: a shape the owner does not serve (stock + observe).
type Served = std::result::Result<u32, (&'static str, String)>;

unsafe fn publish(
    image: usize,
    aux: usize,
    obj: usize,
    range: *const u32,
    root: &RootBacking,
) -> Result<Served> {
    ensure!(aux != 0 && aux & 7 == 0, "missing/misaligned auxiliary view");
    ensure!(!range.is_null() && range.addr() & 3 == 0, "missing/misaligned view range");
    let recipe = [unsafe { range.read() }, unsafe { range.add(1).read() }, unsafe { range.add(2).read() }];
    let guest_aux = read_aux(aux)?;
    if word(&guest_aux, 8) != obj || guest_aux[0x10] != AUX_TYPE {
        return Ok(Err(("aux record not stock-shaped", format!("aux {aux:#x}"))));
    }
    if word(&guest_aux, 0x18) != 0 {
        // A prior stock console view: leave it (and its original failure path) to stock.
        return Ok(Err(("aux already carries a stock slot", format!("aux {aux:#x}"))));
    }
    let mut fields = [0u8; 0x20];
    read_title_memory(obj as *const u8, &mut fields)?;
    let object = Object {
        count: u32::from_le_bytes(fields[8..12].try_into().unwrap()),
        stride: u32::from(u16::from_le_bytes(fields[0xC..0xE].try_into().unwrap()) & 0xFFF),
        kind_word: u32::from_le_bytes(fields[0x10..0x14].try_into().unwrap()),
        backing: word(&fields, 0x18),
    };
    let plan = unsafe { with_guest_tables(image as *const u8, |tables| plan_buffer_view(&object, recipe, tables)) }?;
    let Some(plan) = plan else {
        return Ok(Ok(STOCK)); // stock validation failure: the original release path stays reachable
    };
    let (offset, bytes, format) = match place(&plan, root.base, root.size) {
        Ok(placed) => placed,
        Err(why) => return Ok(Err(("shape not expressible", format!("{why:#}")))),
    };
    let (alignment, max_range) = with_startup_device(|instance, physical, _| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        Ok((limits.min_storage_buffer_offset_alignment, u64::from(limits.max_storage_buffer_range)))
    })?;
    let view = View {
        root: obj,
        root_generation: root.generation,
        buffer: root.buffer,
        offset,
        range: bytes,
        format,
        layout: plan.layout,
        stride: plan.stride,
        alignment,
        max_range,
        generation: GENERATION.fetch_add(1, Ordering::Relaxed) + 1,
    };
    let replaced = lock().insert((image, aux), view);
    drop(replaced); // a reused prior aux: its old entry ends here, outside the lock
    Ok(Ok(NATIVE))
}

fn lock() -> std::sync::MutexGuard<'static, BTreeMap<(usize, usize), View>> {
    VIEWS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reader-choke adapter (`register_resolver`): the native binding behind a live grid sampled aux.
pub(crate) fn reader_resolver(image: usize, record: usize) -> Option<NativeBinding> {
    let view = lock().get(&(image, record)).cloned()?;
    // The aux must still be the object we published for (a freed-and-recycled address never resolves).
    let guest = read_aux(record).ok()?;
    if word(&guest, 0) != image + SHIFT + (*AUX_VTABLE_ELF)
        || word(&guest, 8) != view.root
        || guest[0x10] != AUX_TYPE
        || word(&guest, 0x18) != 0
    {
        return None;
    }
    let root = resolve_root(image, view.root).ok()??;
    if root.generation != view.root_generation || root.buffer != view.buffer {
        return None;
    }
    let window = storage_range(view.offset, view.range, view.alignment, view.max_range)?;
    let lease: Lease = root.lease;
    Some(NativeBinding::Buffer {
        owner: "grid-sampled",
        buffer: view.buffer,
        offset: window.offset,
        range: window.range,
        element_stride: Some(view.stride),
        shader_offset: window.shader_offset,
        format: view.format,
        lease,
    })
}

/// Startup registration: the `014CCBB9` cut claim (after the C08 post arm), the shared aux destructor hook and the reader resolver.
/// Idempotent; call where the other reader owners are registered (device request).
pub(crate) fn register() -> Result<()> {
    crate::startup_row180_c08_post::register_extra_claim(bind_from);
    crate::startup_prim_misc::register_aux_retire_hook(|image, aux| {
        retire(image, aux);
    });
    register_resolver(reader_resolver)
}

/// Aux destruction (shared destructor cut, before stock frees it). True when an entry was removed.
pub(crate) fn retire(image: usize, aux: usize) -> bool {
    let removed = lock().remove(&(image, aux));
    removed.is_some()
}

/// Root destruction: every view of the root ends with it.
pub(crate) fn retire_root(image: usize, root: usize) -> bool {
    let removed: Vec<View> = {
        let mut views = lock();
        let keys: Vec<_> = views.iter().filter(|((i, _), v)| *i == image && v.root == root).map(|(k, _)| *k).collect();
        keys.iter().filter_map(|k| views.remove(k)).collect()
    };
    !removed.is_empty()
}

/// Device teardown: before `startup_prim_grid_roots::retire_device`.
pub(crate) fn retire_device() -> bool {
    let drained = std::mem::take(&mut *lock());
    !drained.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(code: u8, offset: u64, len: u64, stride: u32) -> Plan {
        Plan { layout: Layout::Typed { code, agc: 0 }, byte_offset: offset, byte_len: len, stride, unbacked: false }
    }

    #[test]
    fn typed_views_resolve_through_the_shared_format_table() {
        // 0x2a is R32_UINT (4 bytes) in the shared table.
        let (offset, bytes, format) = place(&typed(0x2a, 16, 64, 4), 0x1000, 0x100).unwrap();
        assert_eq!((offset, bytes, format), (0x1010, 64, Some(vk::Format::R32_UINT)));
    }

    #[test]
    fn views_outside_the_root_or_with_the_wrong_width_are_refused() {
        assert!(place(&typed(0x2a, 0xF0, 0x20, 4), 0, 0x100).is_err()); // past the end
        assert!(place(&typed(0x2a, 0, 0, 4), 0, 0x100).is_err()); // empty
        assert!(place(&typed(0x2a, 0, 64, 8), 0, 0x100).is_err()); // width disagrees with the table
    }

    #[test]
    fn raw_and_structured_views_are_plain_storage_ranges() {
        let plan = Plan { layout: Layout::Raw, byte_offset: 8, byte_len: 32, stride: 1, unbacked: false };
        assert_eq!(place(&plan, 0x40, 0x100).unwrap(), (0x48, 32, None));
        let plan = Plan { layout: Layout::Structured, byte_offset: 0, byte_len: 0x100, stride: 16, unbacked: false };
        assert_eq!(place(&plan, 0, 0x100).unwrap(), (0, 0x100, None));
    }

    #[test]
    fn retire_is_idempotent_and_unknown_is_a_noop() {
        assert!(!retire(0x1000, 0x2000));
        assert!(!retire_root(0x1000, 0x3000));
    }

    #[test]
    fn unowned_roots_replay_stock() {
        assert_eq!(unsafe { bind(0, 0x10, 0x20, std::ptr::null()) }, STOCK);
        assert_eq!(unsafe { bind_from(0x10000, 0x10, 0, std::ptr::null(), 0x0123_4567) }, STOCK);
    }
}
