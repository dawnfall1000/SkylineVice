//! Primitive owner `keyedtarget`: the engine's keyed render-target factory.
//!
//! Retail ELF VAs throughout; PE RVA = ELF + 0x10000. Evidence is static
//! (original ELF, IDA 9.3 decompilation of a private copy, Capstone); nothing
//! here has been witnessed in a title boot.
//!
//! * `0386A690 (key, prior, desc, clear, r8b, r9d, [flags], [b8], [a9])` declares
//!   one engine texture. `key = (last_pass << 16) | first_pass`. With `key != 0`
//!   it is a frame-graph transient: `040D4180` fills a heap backing (`+0x10 ==
//!   0x0981`, registry ID `+0x12`, usage `+0x0E`, the 14-byte description copied
//!   to `+0x38`), links a tag-2 node in `RetailTransientRendererSlots` (`node+0x10`
//!   backing, `+0x20/+0x24` pass interval, materialised byte `+0x28 = 0`) and
//!   queues the sampled-view request in `0E3D1F08`; `08516FE0` (color) or
//!   `085177B0` (`flags & 0x40`, depth) builds the wrapper (`+0x08` backing) and
//!   queues its descriptor request in `0E3D1F18`. No console memory, pool slot or
//!   descriptor word is produced on this arm: those appear only when the planner
//!   drain (`08530C20`, `0852FF57`, `08530B9E`) materialises the node. The inputs
//!   still carry engine meaning here (format code, extent, layers, mips, usage,
//!   interval), so this is the engine boundary.
//!   With `key == 0` replay keeps the stock wrapper and its error branches.
//!   In particular the C16 pair (`02F2DE3A` / `02F2DE83`) reaches the texfamily
//!   backing primitive at `01BC7E10` and publishes its native attachment at
//!   `08517340`; it has no planner node or transient owner here.
//! * `0386A650 (key, prior, desc, clear, extra)` only computes
//!   `flags = extra | 0x48 | ((desc[13] & 0x10) << 3)` and calls `0386A690` at
//!   `0386A676`; it is covered through that inner call (outer caller = `[rbp+8]`).
//! * `0386BC10 (key, count, stride, fmt, usage, fmt_override, [prior])` with
//!   `key != 0` creates a transient buffer backing (vtable `0A3DB2F0`, count `+0x08`,
//!   stride `+0x0C & 0xFFF`, usage `+0x0E = usage | 0x80`, format `(+0x10 >> 7) & 0x3F`)
//!   with the same tag-2 node and returns the backing. `key == 0` calls
//!   `025D58D0` (owned by the `typedgrid` primitive) and is replayed stock here.
//!
//! The owner keeps the stock planner record (the engine reads it) and adds the
//! native Vulkan storage under the backing identity: textures through the shared
//! transient registry (`publish_transient_texture`), buffers through this
//! module's buffer registry. Stock results, including null failures, reach the
//! caller unchanged. Existing per-callsite owners are excluded by exact return word.

use crate::device_service::with_startup_device;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub struct KeyedViews {
    pub sampled: Option<vk::ImageView>,
    pub storage: Option<vk::ImageView>,
    pub attachment: Option<vk::ImageView>,
}

pub struct KeyedHooks {
    pub extra_caller: fn(u32, u32) -> bool,
    pub publish_texture: unsafe fn(usize, usize, u16, u16, vk::Image, KeyedViews, Arc<dyn Send + Sync>) -> Result<()>,
}

#[doc(hidden)]
pub const PE: usize = 0x10000;
// Compatibility for callers outside this migration shard.
pub const TEXTURE_ENTRY: u32 = 0x0386_a690;

pub fn texture_entry_site() -> u32 {
    sv_core::sym!("PrimKeyedtargetTexture") as u32
}
// Compatibility for callers outside this migration shard.
pub const BUFFER_ENTRY: u32 = 0x0386_bc10;

pub fn buffer_entry_site() -> u32 {
    sv_core::sym!("PrimKeyedtargetBuffer") as u32
}
/// Return word of the `0386A676` call inside the `0386A650` wrapper.
static KEY650_RETURN: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimKeyedtargetKey650Return") as u32);

const COLOR_PICKER_KEY: u32 = 0x000d_000c;
static COLOR_PICKER_COLOR_RETURN: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimKeyedtargetColorPickerColorReturn") as u32);
static COLOR_PICKER_DEPTH_RETURN: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimKeyedtargetColorPickerDepthReturn") as u32);
std::thread_local! {
    static G4_COLOR_PICKER_DEPTH_REPLAY: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The stock KEY650 wrapper is called from Rust by G4. Its outer return is
/// therefore not an ELF VA. Mark only this invocation so we can distinguish
/// it from all the other calls that share the 0386A67B inner return.
pub fn with_g4_color_picker_depth_replay<T>(image: usize, run: impl FnOnce() -> T) -> T {
    struct Reset(Option<usize>);
    impl Drop for Reset {
        fn drop(&mut self) {
            G4_COLOR_PICKER_DEPTH_REPLAY.set(self.0);
        }
    }
    let _reset = Reset(G4_COLOR_PICKER_DEPTH_REPLAY.replace(Some(image)));
    run()
}

unsafe fn color_picker_replay(
    image: usize, entry: u32, ret: u32, rbp: usize, key: u32,
) -> Option<u32> {
    if entry != texture_entry_site() || key != COLOR_PICKER_KEY {
        return None;
    }
    match ret {
        candidate if candidate == *COLOR_PICKER_COLOR_RETURN => Some(*COLOR_PICKER_COLOR_RETURN),
        candidate if (candidate == *KEY650_RETURN) && (G4_COLOR_PICKER_DEPTH_REPLAY.get() == Some(image)) => {
            Some(*COLOR_PICKER_DEPTH_RETURN)
        }
        candidate if (candidate == *KEY650_RETURN) && (rbp != 0 && rbp.is_multiple_of(8)) => {
            // SAFETY: KEY650's original prologue has established RBP at this call.
            (unsafe { get::<usize>(rbp, 8) } == image + PE + *COLOR_PICKER_DEPTH_RETURN as usize)
                .then_some(*COLOR_PICKER_DEPTH_RETURN)
        }
        _ => None,
    }
}

const STOCK: u32 = 0;
const DONE: u32 = 1;
const STOP: u32 = 2;

/// `_SAVE` spill block (`attach_ps5_txd_views._SAVE`), offsets from its base.
mod spill {
    pub const R9: usize = 0x10;
    pub const R8: usize = 0x18;
    pub const RDI: usize = 0x20;
    pub const RSI: usize = 0x28;
    pub const RDX: usize = 0x30;
    pub const RCX: usize = 0x38;
    pub const RAX: usize = 0x40;
    /// Guest `[rsp]` at the entry JMP: the caller's return word.
    pub const RET: usize = 0xd0;
    /// First stack argument (`[rsp+8]` at entry).
    pub const ARG0: usize = 0xd8;
}

// ---------------------------------------------------------------------------
// Admission tables (generated from IDA xrefs; see target/handoff-prim-keyedtarget.md)
// ---------------------------------------------------------------------------

/// Return words (call site + 5) of every direct `0386A690` caller not claimed by
/// an existing owner. 172 other sites stay with their modules (ph_g2/g4/g5,
/// display_*, nested_display_*, transient_*, taa, mirror, hair, ...).
#[doc(hidden)]
pub static TEXTURE_RETURNS: std::sync::LazyLock<[u32; 96]> = std::sync::LazyLock::new(|| {
    let mut returns = [
    // r85: the scene targets the regular selection holds in transient mode 1
    // (042384A0 depth [0BF1A5C8], 04238DFD colour [0BF1A5C0]; key 0x00BF0085).
    // Their native scene owner is withdrawn; the scene registry adopts the
    // stock wrapper at the return cut once this owner published the image.
    sv_core::sym!("PrimKeyedtargetAddress042384A5") as u32,
    sv_core::sym!("PrimKeyedtargetAddress04238E02") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02522F5B") as u32,
    sv_core::sym!("PrimKeyedtargetAddress025D0404") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0275190D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02751989") as u32,
    sv_core::sym!("PrimKeyedtargetAddress027519F1") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02751A5D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02751B59") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02751BCD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02751EDD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02751FB3") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02F32ABD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress032F15ED") as u32,
    sv_core::sym!("PrimKeyedtargetAddress032F1677") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386653D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress038685E6") as u32,
    sv_core::sym!("PrimKeyedtargetAddress03869241") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386927D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress03869D50") as u32,
    sv_core::sym!("PrimKeyedtargetAddress03869DB8") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386ACF9") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386AD5D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386B286") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386B2ED") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386B772") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386B7F3") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C1C5") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C293") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C4EB") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C589") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C849") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C9E8") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D5F7") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D67A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D703") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D781") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D808") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D88E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D90A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D991") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386D9D3") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386DA15") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386DA51") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386DACF") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386DF07") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386E2FA") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386E502") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0394BE3E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0394F418") as u32,
    sv_core::sym!("PrimKeyedtargetAddress04116A68") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041EAEAD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041EB2F5") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041EB338") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FDB6F") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FDD08") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FEFE8") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FF0BE") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FF196") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FF276") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FF4C0") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FF6C6") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154BD9") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154C9A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154D5E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154DB4") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154E1D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154EEA") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06154F34") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0615535E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress061555A7") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06155ABC") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06155B74") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06155C32") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06155D10") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06155D63") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06155F4E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062B7875") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062B78B0") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062BBDDF") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062C60C9") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062E652C") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062E65BE") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062E6657") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06327370") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06417155") as u32,
    sv_core::sym!("PrimKeyedtargetAddress064172FA") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06417630") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0643DC27") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0643DC5C") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0643DC91") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0649ADAB") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06500B38") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0652896F") as u32,
    sv_core::sym!("PrimKeyedtargetAddress065289D7") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06AA4495") as u32,
];
    returns.sort_unstable();
    returns
});
/// Outer return words of `0386A650` callers not claimed elsewhere
/// (`0386A55C` g2, `0386ABE5` g5, `0386B3FF`/`0386B4FB` g4 are excluded).
static KEY650_OUTER_RETURNS: std::sync::LazyLock<[u32; 1]> = std::sync::LazyLock::new(|| {
    let mut returns = [sv_core::sym!("PrimKeyedtargetAddress03864D36") as u32];
    returns.sort_unstable();
    returns
});
/// Return words of every direct `0386BC10` caller not claimed by an existing owner.
static BUFFER_RETURNS: std::sync::LazyLock<[u32; 92]> = std::sync::LazyLock::new(|| {
    let mut returns = [
    sv_core::sym!("PrimKeyedtargetAddress0299403E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress029940D2") as u32,
    sv_core::sym!("PrimKeyedtargetAddress02994155") as u32,
    // 0x0299_6277 (terrain_geometry 02996272) removed at integration: owned by
    // the row-181 terrain_ped arm (ordinal 5); census owner rule, stock replay.
    sv_core::sym!("PrimKeyedtargetAddress0386B89C") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386BBC5") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386C8E4") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386E675") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0386E6CE") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FE708") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FE769") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FE8A8") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FF9C2") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FFA1B") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FFA70") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FFAC5") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FFB1A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress041FFB6F") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0420018E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AA9E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424ABF2") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AC62") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424ACD2") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424ADA6") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AE05") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AE64") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AEC3") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AF22") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AF81") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424AFE0") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B0A4") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B103") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B162") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B1C1") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B22E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B295") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B2FE") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B36E") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B3A6") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B437") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B4A7") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B509") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B72D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B793") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B7F5") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B85B") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B8BD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424B930") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BB2D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BB90") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BD8A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BDED") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BE4C") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BEAE") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BF10") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BF72") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424BFD4") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C036") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C0A0") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C101") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C162") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C1C3") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C224") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C28F") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0424C2F6") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062C7AB1") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062FF810") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062FF881") as u32,
    sv_core::sym!("PrimKeyedtargetAddress062FFC01") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06300EAD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06300F16") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0630104C") as u32,
    sv_core::sym!("PrimKeyedtargetAddress063010AE") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06301106") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06301162") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0630122A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0630147A") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06301551") as u32,
    sv_core::sym!("PrimKeyedtargetAddress063017BF") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0630181B") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06326F6D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06327563") as u32,
    sv_core::sym!("PrimKeyedtargetAddress063276E2") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0632775C") as u32,
    sv_core::sym!("PrimKeyedtargetAddress063277D3") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06328A18") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06328A8D") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06328AF9") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06328B5B") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06328BBD") as u32,
    sv_core::sym!("PrimKeyedtargetAddress06328C39") as u32,
    sv_core::sym!("PrimKeyedtargetAddress063292F9") as u32,
    sv_core::sym!("PrimKeyedtargetAddress0643E255") as u32,
];
    returns.sort_unstable();
    returns
});

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

/// Which admitted caller (ELF return word) is behind this entry, or `None` for
/// stock replay (host caller such as ph_g4's own stock call, unknown/indirect
/// caller, or a site that an existing module owns).
#[doc(hidden)]
pub unsafe fn admitted_caller(image: usize, entry: u32, ret: usize, rbp: usize, extra: fn(u32, u32) -> bool) -> Option<u32> {
    let base = image.checked_add(PE)?;
    let elf = u32::try_from(ret.checked_sub(base)?).ok()?;
    match entry {
        candidate if (candidate == texture_entry_site()) && (elf == *KEY650_RETURN) => {
            // 0386A650 pushed RBP; RBP is still its frame at our entry.
            if rbp == 0 || rbp % 8 != 0 {
                return None;
            }
            let outer: usize = unsafe { get(rbp, 8) };
            let outer = u32::try_from(outer.checked_sub(base)?).ok()?;
            (&*KEY650_OUTER_RETURNS as &[u32])
                .binary_search(&outer)
                .ok()
                .map(|_| outer)
        }
        // 0386AD90's eight extras already publish through the deferred-frame bank at 0386B19A.
        // Only the disjoint C08 return may use the keyed texture fallback here.
        candidate if candidate == texture_entry_site() => (&*TEXTURE_RETURNS as &[u32]).binary_search(&elf).ok().map(|_| elf).or_else(|| extra(entry, elf).then_some(elf)),
        candidate if candidate == buffer_entry_site() => (&*BUFFER_RETURNS as &[u32]).binary_search(&elf).ok().map(|_| elf).or_else(|| extra(entry, elf).then_some(elf)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Engine format → Vulkan (local shim of the central vk_formats API)
// ---------------------------------------------------------------------------

/// Same signature and fields as `sv_vkcore::vk_formats::engine_format_to_vk`
/// (target/prim-formats-api.md). Replace this module with
/// `use sv_vkcore::vk_formats::{EngineVkFormat, engine_format_to_vk};`
/// once it lands. Rows from target/census/row252-formats.tsv (table 09E8DF00),
/// render-target subset only; `view_mode` 0 (default full view) only.
#[doc(hidden)]
pub mod formats_shim {
    //! Integrated: the central title table (`sv_vkcore::vk_formats`),
    //! restricted to this owner's verified render-target code set. This owner
    //! creates views without a component mapping, so codes whose title lane
    //! route is not identity (15/57/5B/41) are refused (stock path) instead
    //! of being sampled with swapped lanes.
    pub use sv_vkcore::vk_formats::EngineVkFormat;

    const OWNER_CODES: &[u8] = &[0x02, 0x03, 0x04, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x12, 0x14, 0x15, 0x18, 0x19, 0x1a, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2a, 0x2b, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x57, 0x5b, 0x73, 0x76];

    pub fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !OWNER_CODES.contains(&code) {
            return None;
        }
        sv_vkcore::vk_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| {
                let i = ash::vk::ComponentSwizzle::IDENTITY;
                let c = m.swizzle;
                // 0x73 (B4G4R4A4) has a swizzled sampled row but is always lowered
                // through the shared per-usage fallback (`usage_fallbacks`, r20-b):
                // the native packed format has no colour-attachment support on the
                // RTX 5080 and would write Vulkan lane order, not the title route.
                [c.r, c.g, c.b, c.a] == [i; 4]
                    || (code == 0x73 && !sv_vkcore::vk_formats::usage_fallbacks(code).is_empty())
            })
    }
}
use formats_shim::engine_format_to_vk;

/// Depth-class codes the stock factory tests with `bt 0x80010000100000` or `== 0x76`
/// (`0386A70E`, `040D4180`). With usage `0x40` the root is a depth attachment;
/// the color-table row is its sampled interpretation. Depth formats: row252
/// "depth attachment ... candidate" rows and `startup_row180_ph_g4::engine_format`.
fn depth_format(code: u8) -> Option<(vk::Format, bool)> {
    Some(match code {
        0x14 => (vk::Format::D32_SFLOAT_S8_UINT, true),
        0x28 => (vk::Format::D32_SFLOAT, false),
        0x37 | 0x76 => (vk::Format::D16_UNORM, false),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Texture recipe (from the stock backing the factory just initialised)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureRecipe {
    pub width: u32,
    pub height: u32,
    /// Array layers (2D) or depth (3D), backing `+0x3C`.
    pub depth_or_layers: u32,
    /// Engine dimension byte `+0x3E`: 1 = 2D, 3 = 3D (0 1D and 2 cube refused).
    pub dimension: u8,
    pub engine_format: u8,
    pub mips: u32,
    /// Backing usage word `+0x0E` (stock adds `0x20` on the color arm).
    pub usage: u16,
}

/// Usage bits with a native effect: 0x08 auxiliary sampled view, 0x20 color
/// attachment, 0x40 depth attachment, 0x80 storage. 0x100 is carried by stock
/// color targets without a native effect (`startup_row180_ph_g4`). Others refuse.
const KNOWN_USAGE: u16 = 0x1e8;

impl TextureRecipe {
    /// `01BCC370` copies the engine description at `01BCC453/57`, then
    /// unconditionally overwrites backing `+0x40` with the console layout
    /// selected by `03819340` (`01BCC45B`). Compare all other bytes; the Vulkan
    /// recipe uses the engine description and never consumes that layout byte.
    pub fn from_backing(desc: [u8; 14], backing: [u8; 0x48], usage: u16) -> Result<Self> {
        ensure!(
            backing[0x38..0x40] == desc[..8] && backing[0x41..0x46] == desc[9..],
            "backing description differs from the caller's"
        );
        let word = |at: usize| u32::from(u16::from_le_bytes([desc[at], desc[at + 1]]));
        let recipe = Self {
            width: word(0),
            height: word(2),
            depth_or_layers: word(4),
            dimension: desc[6],
            engine_format: desc[7],
            mips: u32::from(desc[10]),
            usage,
        };
        ensure!(recipe.width != 0 && recipe.height != 0, "empty extent");
        ensure!(
            matches!(recipe.dimension, 1 | 3),
            "engine dimension {} not lowered (1D/cube)",
            recipe.dimension
        );
        ensure!(
            desc[9] == 0,
            "multisampled root (samples byte {:#x}) not lowered",
            desc[9]
        );
        ensure!(
            recipe.depth_or_layers != 0 && recipe.mips != 0,
            "zero layers or mips"
        );
        ensure!(
            usage & !KNOWN_USAGE == 0,
            "usage {usage:#x} has unlowered bits"
        );
        ensure!(
            usage & 0x60 != 0x60,
            "usage {usage:#x} asks for both color and depth attachment"
        );
        Ok(recipe)
    }

    fn depth(&self) -> bool {
        self.usage & 0x40 != 0
    }
}

#[derive(Debug)]
struct VkRecipe {
    image_type: vk::ImageType,
    view_type: vk::ImageViewType,
    format: vk::Format,
    /// UNORM sibling for sRGB storage (storage images cannot be sRGB).
    storage_format: Option<vk::Format>,
    extent: vk::Extent3D,
    layers: u32,
    mips: u32,
    usage: vk::ImageUsageFlags,
    attachment_aspect: vk::ImageAspectFlags,
    sampled_aspect: vk::ImageAspectFlags,
    features: vk::FormatFeatureFlags,
    /// Sampled-view component mapping (identity except for a swizzled fallback row).
    sampled_swizzle: vk::ComponentMapping,
    /// Per-channel grid the engine format keeps when the image is a wider
    /// stand-in (`[0; 4]` = none). Writers must quantise with `vk_formats::quantise_unorm`.
    quantise_bits: [u8; 4],
}

fn vk_recipe(recipe: &TextureRecipe) -> Result<VkRecipe> {
    let color = engine_format_to_vk(recipe.engine_format, 0).with_context(|| {
        format!(
            "engine format {:#x} has no verified Vulkan row",
            recipe.engine_format
        )
    })?;
    let (format, stencil) = if recipe.depth() {
        depth_format(recipe.engine_format).with_context(|| {
            format!(
                "engine format {:#x} is not a depth class",
                recipe.engine_format
            )
        })?
    } else {
        ensure!(
            depth_format(recipe.engine_format).is_none() || recipe.usage & 0x20 == 0,
            "depth-class format {:#x} as color attachment",
            recipe.engine_format
        );
        (color.format, false)
    };
    let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
    let mut features = vk::FormatFeatureFlags::SAMPLED_IMAGE | vk::FormatFeatureFlags::TRANSFER_DST;
    if recipe.usage & 0x20 != 0 {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
        features |= vk::FormatFeatureFlags::COLOR_ATTACHMENT;
    }
    if recipe.usage & 0x40 != 0 {
        usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        features |= vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT;
    }
    if recipe.mips > 1 {
        // The native mip-generation owner (startup_mipgen.rs) blits level N-1 -> N.
        usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        features |= vk::FormatFeatureFlags::TRANSFER_SRC;
    }
    let mut storage_format = None;
    // r27-t9: the 0x80 bit on a depth-class root (041FDD03, key 00550046, flags C8) is the
    // console's "readable as a texture" request, not a UAV. Static proof (ELF): the caller
    // builds only a 01BCA490 sampled alias (0B9AABA8), a 01BCA250 depth attachment alias
    // and two 01BC9780 plane selectors (+0x18 = 1/2), never a 01BC71C0 aux/storage view,
    // and the alias consumers 009231B9/06333AF6 install it in the shared resource-slot
    // table at +0x40 by pointer with no store path. Vulkan cannot create a D32/D16 STORAGE
    // image, so the depth root keeps SAMPLED|DEPTH_STENCIL_ATTACHMENT with no storage view.
    // The tag-2 plane selectors resolve to depth/stencil sampled views of the same image.
    if recipe.usage & 0x80 != 0 && recipe.depth() {
        ensure!(
            recipe.usage & !0xc8 == 0 && recipe.dimension == 1 && recipe.depth_or_layers == 1 && recipe.mips == 1,
            "storage depth root outside the proven shape (usage {:#x}, dim {}, layers {}, mips {})",
            recipe.usage, recipe.dimension, recipe.depth_or_layers, recipe.mips
        );
    } else if recipe.usage & 0x80 != 0 {
        usage |= vk::ImageUsageFlags::STORAGE;
        storage_format = Some(match format {
            vk::Format::R8G8B8A8_SRGB => vk::Format::R8G8B8A8_UNORM,
            other => {
                features |= vk::FormatFeatureFlags::STORAGE_IMAGE;
                other
            }
        });
    }
    let (image_type, view_type, extent, layers) = match recipe.dimension {
        1 => (
            vk::ImageType::TYPE_2D,
            if recipe.depth_or_layers > 1 {
                vk::ImageViewType::TYPE_2D_ARRAY
            } else {
                vk::ImageViewType::TYPE_2D
            },
            vk::Extent3D {
                width: recipe.width,
                height: recipe.height,
                depth: 1,
            },
            recipe.depth_or_layers,
        ),
        3 => {
            ensure!(!recipe.depth(), "3D depth root not lowered");
            (
                vk::ImageType::TYPE_3D,
                vk::ImageViewType::TYPE_3D,
                vk::Extent3D {
                    width: recipe.width,
                    height: recipe.height,
                    depth: recipe.depth_or_layers,
                },
                1,
            )
        }
        other => bail!("engine dimension {other} not lowered"),
    };
    let (attachment_aspect, sampled_aspect) = if recipe.depth() {
        let all = if stencil {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        } else {
            vk::ImageAspectFlags::DEPTH
        };
        (all, vk::ImageAspectFlags::DEPTH)
    } else {
        (vk::ImageAspectFlags::COLOR, vk::ImageAspectFlags::COLOR)
    };
    Ok(VkRecipe {
        image_type,
        view_type,
        format,
        storage_format,
        extent,
        layers,
        mips: recipe.mips,
        usage,
        attachment_aspect,
        sampled_aspect,
        features,
        sampled_swizzle: vk::ComponentMapping::default(),
        quantise_bits: [0; 4],
    })
}

// ---------------------------------------------------------------------------
// Native resources
// ---------------------------------------------------------------------------

fn memory_type(
    memory: &vk::PhysicalDeviceMemoryProperties,
    bits: u32,
    required: vk::MemoryPropertyFlags,
) -> Result<u32> {
    memory
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .find(|(index, ty)| {
            bits & (1 << index) != 0
                && ty.property_flags.contains(required)
                && !ty.property_flags.intersects(
                    vk::MemoryPropertyFlags::PROTECTED | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
                )
        })
        .map(|(index, _)| index as u32)
        .context("no device-local memory type")
}

/// Everything one published texture keeps alive. The transient registry holds a
/// clone of the `Arc` until retirement; recordings clone it until their fence.
pub struct NativeTexture {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    views: Vec<vk::ImageView>,
    handles: KeyedViews,
    /// See `VkRecipe::quantise_bits`; `[0; 4]` when the image has the engine's own grid.
    pub quantise_bits: [u8; 4],
    /// Format of the native image (the engine row, or its per-usage fallback).
    pub format: vk::Format,
    image_usage: vk::ImageUsageFlags,
    extent: vk::Extent3D,
    layers: u32,
    mips: u32,
    reinterpret_formats: [vk::Format; 3],
    /// r104: the published SAMPLED view's mapping and aspect (its format is
    /// `format`, its mips `mips`). The attachment view is restricted by
    /// `VkImageViewUsageCreateInfo` to the attachment usage and must never be
    /// sampled; consumers that sample use `KeyedViews::sampled`.
    sampled_swizzle: vk::ComponentMapping,
    sampled_aspect: vk::ImageAspectFlags,
}

impl NativeTexture {
    pub fn binding(&self) -> (vk::Image, KeyedViews) {
        (self.image, self.handles)
    }
}

impl Drop for NativeTexture {
    fn drop(&mut self) {
        unsafe {
            for view in self.views.drain(..) {
                self.device.destroy_image_view(view, None);
            }
            if self.image != vk::Image::null() {
                self.device.destroy_image(self.image, None);
            }
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }
    }
}

/// Create the device-local image and its sampled / storage / attachment views.
/// Format features and image limits are checked before creation; a refusal is
/// an error, never a substituted format.
pub unsafe fn create_texture(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    recipe: &TextureRecipe,
) -> Result<NativeTexture> {
    let mut vkr = vk_recipe(recipe)?;
    unsafe {
        // Engine 0x76 depth roots are D16+S8 (stencil plane sampled as mode 2): allocate
        // the stencil-capable stand-in the device supports instead of plain D16.
        if recipe.depth() && recipe.engine_format == 0x76 {
            vkr.format = sv_vkcore::vk_formats::stencil_depth_format_0x76(|f| {
                instance.get_physical_device_format_properties(physical, f).optimal_tiling_features
            })
            .context("no stencil-capable depth format for engine 0x76")?;
            vkr.attachment_aspect = vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL;
        }
        // Per-usage fallback from the shared vk_formats table (r20-b): only a row
        // that the table marks as a fallback replaces the engine row; every other
        // format keeps the path below untouched.
        if !recipe.depth() {
            if let Ok(chosen) = sv_vkcore::vk_formats::engine_format_for_usage(
                recipe.engine_format,
                vkr.usage,
                |f| instance.get_physical_device_format_properties(physical, f).optimal_tiling_features,
            ) {
                if chosen.fallback.is_some() {
                    vkr.format = chosen.format;
                    vkr.sampled_swizzle = chosen.sampled_swizzle;
                    vkr.quantise_bits = chosen.quantise_bits;
                    // Storage on the wide stand-in is native (no sRGB sibling needed).
                    vkr.storage_format = vkr.storage_format.map(|_| chosen.format);
                }
            }
        }
        let features = instance
            .get_physical_device_format_properties(physical, vkr.format)
            .optimal_tiling_features;
        ensure!(
            features.contains(vkr.features),
            "{:?} lacks {:?} (has {:?})",
            vkr.format,
            vkr.features,
            features
        );
        let mutable_storage = vkr.storage_format.is_some_and(|f| f != vkr.format);
        if mutable_storage {
            let storage = instance
                .get_physical_device_format_properties(physical, vkr.storage_format.unwrap_or(vkr.format))
                .optimal_tiling_features;
            ensure!(
                storage.contains(vk::FormatFeatureFlags::STORAGE_IMAGE),
                "{:?} storage sibling lacks STORAGE_IMAGE",
                vkr.storage_format.unwrap_or(vkr.format)
            );
        }
        // Format list: root, storage sibling, and sampled reinterpretations.
        let mut view_formats = vec![vkr.format];
        if let Some(sibling) = vkr.storage_format.filter(|f| *f != vkr.format) {
            view_formats.push(sibling);
        }
        let mut reinterpret = [vk::Format::UNDEFINED; 3];
        let mut extra = Vec::new();
        for &candidate in sampled_reinterpretations(vkr.format) {
            let features = instance
                .get_physical_device_format_properties(physical, candidate)
                .optimal_tiling_features;
            if recipe.depth() || !features.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE) {
                continue;
            }
            // Query with the complete list; an unsupported combination just means the
            // owner does not promise the view (the placement refuses explicitly).
            let mut trial = view_formats.clone();
            trial.push(candidate);
            let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&trial);
            let info = vk::PhysicalDeviceImageFormatInfo2::default()
                .format(vkr.format)
                .ty(vkr.image_type)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vkr.usage)
                .flags(vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE)
                .push_next(&mut list);
            let mut out = vk::ImageFormatProperties2::default();
            if instance
                .get_physical_device_image_format_properties2(physical, &info, &mut out)
                .is_ok()
            {
                view_formats.push(candidate);
                reinterpret[extra.len()] = candidate;
                extra.push(candidate);
            }
        }
        let mutable = view_formats.len() > 1;
        let flags = if mutable {
            vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE
        } else {
            vk::ImageCreateFlags::empty()
        };
        let limits = instance
            .get_physical_device_image_format_properties(
                physical,
                vkr.format,
                vkr.image_type,
                vk::ImageTiling::OPTIMAL,
                vkr.usage,
                flags,
            )
            .with_context(|| {
                format!(
                    "{:?} {:?} usage {:?} unsupported",
                    vkr.format, vkr.image_type, vkr.usage
                )
            })?;
        ensure!(
            vkr.extent.width <= limits.max_extent.width
                && vkr.extent.height <= limits.max_extent.height
                && vkr.extent.depth <= limits.max_extent.depth
                && vkr.mips <= limits.max_mip_levels
                && vkr.layers <= limits.max_array_layers,
            "{recipe:?} exceeds {limits:?}"
        );
        let full_mips = 32
            - vkr
                .extent
                .width
                .max(vkr.extent.height)
                .max(vkr.extent.depth)
                .leading_zeros();
        ensure!(
            vkr.mips <= full_mips,
            "{} mips exceed the chain of {:?}",
            vkr.mips,
            vkr.extent
        );
        let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&view_formats);
        let mut info = vk::ImageCreateInfo::default()
            .flags(flags)
            .image_type(vkr.image_type)
            .format(vkr.format)
            .extent(vkr.extent)
            .mip_levels(vkr.mips)
            .array_layers(vkr.layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vkr.usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        if mutable {
            info = info.push_next(&mut list);
        }
        let mut texture = NativeTexture {
            device: device.clone(),
            image: device
                .create_image(&info, None)
                .context("create keyed image")?,
            memory: vk::DeviceMemory::null(),
            views: Vec::new(),
            handles: KeyedViews {
                sampled: None,
                storage: None,
                attachment: None,
            },
            quantise_bits: vkr.quantise_bits,
            format: vkr.format,
            image_usage: vkr.usage,
            extent: vkr.extent,
            layers: vkr.layers,
            mips: vkr.mips,
            reinterpret_formats: reinterpret,
            sampled_swizzle: vkr.sampled_swizzle,
            sampled_aspect: vkr.sampled_aspect,
        };
        let requirements = device.get_image_memory_requirements(texture.image);
        let memory = instance.get_physical_device_memory_properties(physical);
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(texture.image);
        texture.memory = device
            .allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(memory_type(
                        &memory,
                        requirements.memory_type_bits,
                        vk::MemoryPropertyFlags::DEVICE_LOCAL,
                    )?)
                    .push_next(&mut dedicated),
                None,
            )
            .context("allocate keyed image memory")?;
        device
            .bind_image_memory(texture.image, texture.memory, 0)
            .context("bind keyed image memory")?;
        let make = |texture: &mut NativeTexture,
                    format: vk::Format,
                    swizzle: vk::ComponentMapping,
                    aspect: vk::ImageAspectFlags,
                    usage: vk::ImageUsageFlags,
                    mips: u32|
         -> Result<vk::ImageView> {
            let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
            let info = vk::ImageViewCreateInfo::default()
                .image(texture.image)
                .view_type(vkr.view_type)
                .format(format)
                .components(swizzle)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(aspect)
                        .level_count(mips)
                        .layer_count(vkr.layers),
                )
                .push_next(&mut view_usage);
            let view = device
                .create_image_view(&info, None)
                .context("create keyed view")?;
            texture.views.push(view);
            Ok(view)
        };
        let sampled = make(
            &mut texture,
            vkr.format,
            vkr.sampled_swizzle,
            vkr.sampled_aspect,
            vk::ImageUsageFlags::SAMPLED,
            vkr.mips,
        )?;
        // The published storage view covers mip 0 (all layers); per-mip storage views are the consumer's.
        let storage = match vkr.storage_format {
            Some(format) => Some(make(
                &mut texture,
                format,
                vk::ComponentMapping::default(),
                vkr.sampled_aspect,
                vk::ImageUsageFlags::STORAGE,
                1,
            )?),
            None => None,
        };
        let attachment_usage = vkr.usage
            & (vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
        let attachment = if attachment_usage.is_empty() {
            None
        } else {
            Some(make(
                &mut texture,
                vkr.format,
                vk::ComponentMapping::default(),
                vkr.attachment_aspect,
                attachment_usage,
                1,
            )?)
        };
        texture.handles = KeyedViews {
            sampled: Some(sampled),
            storage,
            attachment,
        };
        Ok(texture)
    }
}

/// Native storage for one transient buffer backing: a device-local
/// storage-buffer range (offset 0, full size). No texel view is created.
const KEYED_BUFFER_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER.as_raw()
        | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER.as_raw()
        | vk::BufferUsageFlags::TRANSFER_SRC.as_raw()
        | vk::BufferUsageFlags::TRANSFER_DST.as_raw()
);

pub struct NativeBuffer {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: vk::DeviceSize,
}

impl Drop for NativeBuffer {
    fn drop(&mut self) {
        unsafe {
            if self.buffer != vk::Buffer::null() {
                self.device.destroy_buffer(self.buffer, None);
            }
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }
    }
}

pub unsafe fn create_buffer(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    size: u64,
) -> Result<NativeBuffer> {
    ensure!(size != 0, "empty transient buffer");
    unsafe {
        let limit = instance
            .get_physical_device_properties(physical)
            .limits
            .max_storage_buffer_range;
        ensure!(
            size <= u64::from(limit),
            "{size} bytes exceed maxStorageBufferRange {limit}"
        );
        let mut native = NativeBuffer {
            device: device.clone(),
            buffer: device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(
                            KEYED_BUFFER_USAGE,
                        )
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .context("create keyed buffer")?,
            memory: vk::DeviceMemory::null(),
            size,
        };
        let requirements = device.get_buffer_memory_requirements(native.buffer);
        let memory = instance.get_physical_device_memory_properties(physical);
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(native.buffer);
        native.memory = device
            .allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(memory_type(
                        &memory,
                        requirements.memory_type_bits,
                        vk::MemoryPropertyFlags::DEVICE_LOCAL,
                    )?)
                    .push_next(&mut dedicated),
                None,
            )
            .context("allocate keyed buffer memory")?;
        device
            .bind_buffer_memory(native.buffer, native.memory, 0)
            .context("bind keyed buffer memory")?;
        Ok(native)
    }
}

// ---------------------------------------------------------------------------
// Stock backing validation (planner node written by 040D4180 / 0386BC10)
// ---------------------------------------------------------------------------

/// Returns the live ID after checking the tag-2 transient node that links
/// the backing (`+0x30`) to its pass interval.
pub unsafe fn planner_node(backing: usize, key: u32) -> Result<u16> {
    ensure!(
        backing != 0 && backing % 8 == 0,
        "missing or unaligned stock backing"
    );
    unsafe {
        let id: u16 = get(backing, 0x12);
        let link: usize = get(backing, 0x30);
        ensure!(
            id != 0 && link != 0 && get::<usize>(link, 0) & 7 == 2,
            "backing has no tag-2 planner node"
        );
        let node = link - 0x18;
        let (first, last) = (key & 0xffff, key >> 16);
        ensure!(
            get::<usize>(node, 0x10) == backing
                && get::<u32>(node, 0x20) == first
                && get::<u32>(node, 0x24) == last,
            "planner node does not carry interval {first:#x}..={last:#x}"
        );
        Ok(id)
    }
}

// ---------------------------------------------------------------------------
// Registries
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct KeyedImageInfo {
    pub format: vk::Format,
    pub usage: vk::ImageUsageFlags,
    pub extent: vk::Extent3D,
    pub layers: u32,
    pub mips: u32,
    /// Extra formats of the image's `VkImageFormatListCreateInfo` that are not the
    /// root format (`UNDEFINED` pads). The image was created MUTABLE_FORMAT +
    /// EXTENDED_USAGE with exactly these, so a SAMPLED view in any of them is valid.
    pub reinterpret_formats: [vk::Format; 3],
    /// Creating call-site ELF VA (the admitted keyed producer's return) and the
    /// planner key `(last << 16) | first`; identifies the engine producer in refusals.
    pub caller: u32,
    pub key: u32,
    /// r104: the SAMPLED view (`KeyedViews::sampled`): format `format`, this
    /// component mapping and aspect, mips `mips`.
    pub sampled_swizzle: vk::ComponentMapping,
    pub sampled_aspect: vk::ImageAspectFlags,
}

impl KeyedImageInfo {
    /// True when this exact image may be viewed (SAMPLED only) as `format`.
    pub fn views_as(&self, format: vk::Format) -> bool {
        format != vk::Format::UNDEFINED && self.reinterpret_formats.contains(&format)
    }
}

/// Texel-class-compatible sampled reinterpretations the engine requests over a
/// keyed root (`row 252` F08/F10 explicit view format, e.g. RGB9E5 `0x43` over a typed
/// `R32_UINT` root `0x2a`). Only SAMPLED is ever promised: RGB9E5 has no STORAGE or
/// COLOR_ATTACHMENT feature, so storage/attachment roles on it stay refused.
fn sampled_reinterpretations(root: vk::Format) -> &'static [vk::Format] {
    match root {
        vk::Format::R32_UINT => &[vk::Format::E5B9G9R9_UFLOAT_PACK32],
        _ => &[],
    }
}

struct Generation {
    caller: u32,
    generation: u64,
    image: vk::Image,
    info: KeyedImageInfo,
}

/// Texture backings this owner published (the handles live in the shared
/// transient registry; this only tracks ownership and generation).
static TEXTURES: Mutex<BTreeMap<(usize, usize), Generation>> = Mutex::new(BTreeMap::new());

/// The exact 041EB2F0 packed attachment already chooses its shared RGBA8
/// stand-in at allocation. Row 252 must report the *published* image format,
/// not infer the raw packed format from the retained CPU descriptor.
pub fn packed_color_attachment_is_rgba8(
    title: usize,
    backing: usize,
    image: vk::Image,
) -> Result<bool> {
    Ok(TEXTURES
        .lock()
        .map_err(|_| anyhow::anyhow!("keyed texture registry poisoned"))?
        .get(&(title, backing))
        .is_some_and(|g| {
            g.caller == sv_core::sym!("PrimKeyedtargetAddress041EB2F5") as u32 && g.image == image && g.info.format == vk::Format::R8G8B8A8_UNORM
        }))
}

/// Only returns metadata for the exact published image generation.
pub fn keyed_image_info(title: usize, backing: usize, image: vk::Image) -> Result<Option<KeyedImageInfo>> {
    Ok(TEXTURES.lock().map_err(|_| anyhow::anyhow!("keyed texture registry poisoned"))?
        .get(&(title, backing)).filter(|g| g.image == image).map(|g| g.info))
}

/// Keep a clone in the recording and in its submission until the fence completes.
#[derive(Clone)]
#[allow(dead_code)] // Consumer API for the planner drain and lowered passes.
pub struct TransientBuffer {
    pub id: u16,
    pub first_pass: u16,
    pub last_pass: u16,
    pub buffer: vk::Buffer,
    pub size: vk::DeviceSize,
    pub engine_format: u8,
    pub stride: u32,
    caller: u32,
    generation: u64,
    lease: Arc<NativeBuffer>,
}

#[allow(dead_code)]
impl TransientBuffer {
    pub fn usage(&self) -> vk::BufferUsageFlags {
        KEYED_BUFFER_USAGE
    }

    /// Storage-buffer range for a descriptor (offset 0, whole allocation).
    pub fn range(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo {
            buffer: self.buffer,
            offset: 0,
            range: self.size,
        }
    }

    pub fn lease(&self) -> Arc<dyn Send + Sync> {
        self.lease.clone()
    }
}

static BUFFERS: Mutex<BTreeMap<(usize, usize), TransientBuffer>> = Mutex::new(BTreeMap::new());

#[allow(dead_code)]
/// Lookup for the planner drain / lowered consumers (the buffer counterpart of
/// `acquire_transient_texture`). `pass` must lie in the recorded interval.
pub fn acquire_transient_buffer(
    image: usize,
    backing: usize,
    pass: u16,
) -> Result<TransientBuffer> {
    let buffers = BUFFERS
        .lock()
        .ok()
        .context("keyed buffer registry poisoned")?;
    let known = buffers
        .get(&(image, backing))
        .context("missing native transient buffer owner")?;
    ensure!(
        (known.first_pass..=known.last_pass).contains(&pass),
        "transient buffer {:#x} used outside {:02x}..={:02x}",
        known.id,
        known.first_pass,
        known.last_pass
    );
    Ok(known.clone())
}

/// Unqualified lookup only for the placement owner at the row-252 drain.
/// The drain must check the stock planner row's ID, interval and byte layout.
pub fn find_transient_buffer(image: usize, backing: usize) -> Result<Option<TransientBuffer>> {
    Ok(BUFFERS
        .lock()
        .map_err(|_| anyhow::anyhow!("keyed buffer registry poisoned"))?
        .get(&(image, backing))
        .cloned())
}

#[allow(dead_code)]
/// `(id, first, last)` of a published buffer backing, for the coverage report
/// at `08530C20` (`skylinevice_report_transient_planner_coverage`).
pub fn transient_buffer_interval(image: usize, backing: usize) -> Option<(u16, u16, u16)> {
    let buffers = BUFFERS.lock().ok()?;
    buffers
        .get(&(image, backing))
        .map(|b| (b.id, b.first_pass, b.last_pass))
}

type TextureRetirement = fn(usize, usize) -> Result<()>;
static RETIRE_TEXTURE: std::sync::OnceLock<TextureRetirement> = std::sync::OnceLock::new();

pub fn register_texture_retirement(retire: TextureRetirement) {
    RETIRE_TEXTURE.get_or_init(|| retire);
}

/// Retire native storage for a backing the stock planner just unlinked
/// (chain from the existing `skylinevice_retire_unlinked_transient_texture` site).
/// Textures leave the shared registry; GPU users keep their lease clones.
pub extern "sysv64" fn skylinevice_prim_keyedtarget_retire(image: usize, backing: usize) -> bool {
    std::panic::catch_unwind(|| {
        retire(image, backing, |image, backing| {
            // Invoked only for an already-published texture generation. The
            // renderer registers the adapter before exposing its device.
            let retire = RETIRE_TEXTURE.get().context("missing keyed texture retirement adapter")?;
            retire(image, backing)
        }).is_ok()
    }).unwrap_or(false)
}

fn retire(image: usize, backing: usize, retire_texture: fn(usize, usize) -> Result<()>) -> Result<()> {
    let removed = TEXTURES
        .lock()
        .ok()
        .context("keyed texture registry poisoned")?
        .remove(&(image, backing));
    if removed.is_some() {
        retire_texture(image, backing)?;
    }
    drop(
        BUFFERS
            .lock()
            .ok()
            .context("keyed buffer registry poisoned")?
            .remove(&(image, backing)),
    );
    Ok(())
}

/// Device teardown: drop the native buffer owners and texture generations.
/// Texture handles themselves live in the shared transient registry, which
/// retires with its placement owner.
pub fn retire_device() -> bool {
    let mut buffers = BUFFERS.lock().unwrap_or_else(|e| e.into_inner());
    let mut textures = TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
    let live = !buffers.is_empty() || !textures.is_empty();
    buffers.clear();
    textures.clear();
    live
}

// ---------------------------------------------------------------------------
// Publication after the stock factory returned
// ---------------------------------------------------------------------------

pub struct TextureCall {
    pub key: u32,
    pub prior: usize,
    pub desc: usize,
}

pub fn publish_texture(image: usize, caller: u32, call: &TextureCall, wrapper: usize, hooks: &KeyedHooks, retire_texture: fn(usize, usize) -> Result<()>) -> Result<()> {
    ensure!(wrapper % 8 == 0, "unaligned stock wrapper");
    let backing: usize = unsafe { get(wrapper, 8) };
    let desc = unsafe { get::<[u8; 14]>(call.desc, 0) };
    ensure!(
        unsafe { get::<u8>(wrapper, 0x13) } == desc[7],
        "wrapper format differs from the description"
    );
    publish_backing(image, caller, call.key, call.prior, desc, backing, hooks, retire_texture)?;
    if caller == sv_core::sym!("PrimKeyedtargetAddress041FDD08") as u32 && sv_frame::startup_witness_trace::enabled()
        && sv_frame::startup_witness_trace::first("keyed_depth_publish", backing as u64)
    {
        sv_frame::startup_witness_trace::emit("g9", caller, "keyed_depth_publish", format_args!(
            "wrapper={wrapper:#x} backing={backing:#x} key={:#x} desc={desc:02x?}", call.key));
    }
    Ok(())
}

/// Native storage for one stock transient texture backing (`040D4180` tag-2
/// arm). Shared by the `0386A690` factory and the `01BC6540` root factory:
/// both queue the same planner node and differ only in the wrapper they build.
fn publish_backing(image: usize, caller: u32, key: u32, prior: usize, desc: [u8; 14], backing: usize, hooks: &KeyedHooks, retire_texture: fn(usize, usize) -> Result<()>) -> Result<()> {
    let id = unsafe { planner_node(backing, key) }?;
    let (fields, usage, kind) = unsafe {
        (
            get::<[u8; 0x48]>(backing, 0),
            get::<u16>(backing, 0x0e),
            get::<u16>(backing, 0x10),
        )
    };
    ensure!(
        kind == 0x0981,
        "backing kind {kind:#x} is not a transient texture"
    );
    let recipe = TextureRecipe::from_backing(desc, fields, usage)?;
    let mut owned = TEXTURES
        .lock()
        .ok()
        .context("keyed texture registry poisoned")?;
    let generation = match owned.get(&(image, backing)) {
        Some(old) => old.generation + 1,
        None if prior != 0 => {
            bail!(
                "prior wrapper {:#x} reuses backing {backing:#x} this owner never published",
                prior
            )
        }
        None => 1,
    };
    // prior == 0: stock just allocated this backing, so any registration at the
    // address is stale (heap reuse). prior != 0: stock re-initialised it in place.
    retire_texture(image, backing)?;
    owned.remove(&(image, backing));
    let texture = with_startup_device(|instance, physical, device| unsafe {
        create_texture(instance, physical, device, &recipe)
    })?;
    let (handle, views) = (texture.image, texture.handles);
    let info = KeyedImageInfo {
        format: texture.format, usage: texture.image_usage, extent: texture.extent,
        layers: texture.layers, mips: texture.mips,
        reinterpret_formats: texture.reinterpret_formats,
        caller, key,
        sampled_swizzle: texture.sampled_swizzle,
        sampled_aspect: texture.sampled_aspect,
    };
    let lease: Arc<dyn Send + Sync> = Arc::new(texture);
    unsafe {
        (hooks.publish_texture)(
            image,
            backing,
            (key & 0xffff) as u16,
            (key >> 16) as u16,
            handle,
            views,
            lease,
        )
    }?;
    debug_assert!(u32::from(id) != 0);
    owned.insert(
        (image, backing),
        Generation { caller, generation, image: handle, info },
    );
    Ok(())
}

struct BufferCall {
    key: u32,
    count: u32,
    stride: u32,
    format: u8,
    usage: u32,
    prior: usize,
}

fn publish_buffer(image: usize, caller: u32, call: &BufferCall, backing: usize) -> Result<()> {
    let id = unsafe { planner_node(backing, call.key) }?;
    let (count, stride, usage, kind) = unsafe {
        (
            get::<u32>(backing, 8),
            get::<u16>(backing, 0x0c),
            get::<u16>(backing, 0x0e),
            get::<u16>(backing, 0x10),
        )
    };
    ensure!(
        count == call.count
            && u32::from(stride & 0xfff) == call.stride & 0xfff
            && u32::from(usage) == (call.usage | 0x80) & 0xffff
            && kind & 1 == 1
            && ((kind >> 7) & 0x3f) as u8 == call.format & 0x3f,
        "buffer backing fields differ from the call ({count}x{stride:#x} usage {usage:#x} kind {kind:#x})"
    );
    let stride = call.stride & 0xfff;
    // Stock multiplies these in 32 bits (0386BEF4); refuse a wrapped product.
    let size = u64::from(
        count
            .checked_mul(stride)
            .context("count*stride overflows the stock width")?,
    );
    let mut buffers = BUFFERS
        .lock()
        .ok()
        .context("keyed buffer registry poisoned")?;
    let generation = match buffers.get(&(image, backing)) {
        Some(old) => old.generation + 1,
        None if call.prior != 0 => {
            bail!("prior backing {backing:#x} was never published by this owner")
        }
        None => 1,
    };
    buffers.remove(&(image, backing));
    let native = with_startup_device(|instance, physical, device| unsafe {
        create_buffer(instance, physical, device, size)
    })?;
    buffers.insert(
        (image, backing),
        TransientBuffer {
            id,
            first_pass: (call.key & 0xffff) as u16,
            last_pass: (call.key >> 16) as u16,
            buffer: native.buffer,
            size: native.size,
            engine_format: call.format,
            stride,
            caller,
            generation,
            lease: Arc::new(native),
        },
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Entry
// ---------------------------------------------------------------------------

type TextureFn =
    unsafe extern "sysv64" fn(u32, usize, usize, usize, u32, u32, u64, u64, u64) -> usize;
type BufferFn = unsafe extern "sysv64" fn(u32, u32, u32, u32, u32, u32, u64) -> usize;

/// Hooked entry of `0386A690` and `0386BC10`.
///
/// Returns 0 to replay the original prologue (stock, untouched), 1 when the
/// stock factory ran through `trampoline` and its result is in the spill RAX,
/// anything else stops (UD2) before any guest state changes.
///
/// # Safety
/// `spill` is the live `_SAVE` block of the checked thunk, `trampoline` the
/// emitted original-prologue continuation, `image` the mapped retail image.
pub unsafe fn entry_bridge(
    image: usize,
    entry: u32,
    spill: usize,
    trampoline: usize,
    rbp: usize,
    hooks: &KeyedHooks,
    retire_texture: fn(usize, usize) -> Result<()>,
) -> u32 {
    if image == 0 || spill == 0 || trampoline == 0 || ![texture_entry_site(), buffer_entry_site()].contains(&entry)
    {
        return STOP;
    }
    let reg = |at: usize| unsafe { get::<u64>(spill, at) };
    let ret = sv_frame::startup_witness_trace::elf_va(image, reg(spill::RET) as usize);
    let key = reg(spill::RDI) as u32;
    // G4 owns publication at these callsites. Its inner stock planner call
    // must not allocate a second native image in the generic primitive.
    if let Some(outer) = unsafe { color_picker_replay(image, entry, ret, rbp, key) } {
        if sv_frame::startup_witness_trace::enabled()
            && sv_frame::startup_witness_trace::first("keyedtarget_g4_stock", u64::from(outer))
        {
            sv_frame::startup_witness_trace::emit("g9", ret, "keyedtarget_g4_stock",
                format_args!("ret={ret:08X} outer={outer:08X} entry={entry:08X} key={key:#x}"));
        }
        return STOCK;
    }
    let Some(caller) = (unsafe { admitted_caller(image, entry, reg(spill::RET) as usize, rbp, hooks.extra_caller) })
    else {
        if sv_frame::startup_witness_trace::enabled() {
            if sv_frame::startup_witness_trace::first("keyedtarget_unadmitted", (u64::from(entry) << 32) | u64::from(ret)) {
                sv_frame::startup_witness_trace::emit("g9", ret, "keyedtarget_unadmitted_return",
                    format_args!("ret={ret:08X} entry={entry:08X} key={:#x}", reg(spill::RDI)));
            }
        }
        return STOCK;
    };
    if key == 0 {
        // Standalone backing/view ownership is decided by texfamily below this wrapper.
        return STOCK;
    }
    let stack = |n: usize| unsafe { get::<u64>(spill, spill::ARG0 + 8 * n) };
    let result = match entry {
        candidate if candidate == texture_entry_site() => {
            let call = TextureCall {
                key,
                prior: reg(spill::RSI) as usize,
                desc: reg(spill::RDX) as usize,
            };
            let stock: TextureFn = unsafe { std::mem::transmute(trampoline) };
            let wrapper = unsafe {
                stock(
                    key,
                    call.prior,
                    call.desc,
                    reg(spill::RCX) as usize,
                    reg(spill::R8) as u32,
                    reg(spill::R9) as u32,
                    stack(0),
                    stack(1),
                    stack(2),
                )
            };
            if wrapper != 0 {
                // Null keeps the title's own failure path (invalid extent/format class).
                report(
                    "texture",
                    caller,
                    std::panic::catch_unwind(|| publish_texture(image, caller, &call, wrapper, hooks, retire_texture)),
                );
            }
            wrapper
        }
        _ => {
            let call = BufferCall {
                key,
                count: reg(spill::RSI) as u32,
                stride: reg(spill::RDX) as u32,
                format: if reg(spill::R9) as u8 == 0xff {
                    reg(spill::RCX) as u8
                } else {
                    reg(spill::R9) as u8
                },
                usage: reg(spill::R8) as u32,
                prior: stack(0) as usize,
            };
            let stock: BufferFn = unsafe { std::mem::transmute(trampoline) };
            let backing = unsafe {
                stock(
                    key,
                    call.count,
                    call.stride,
                    reg(spill::RCX) as u32,
                    call.usage,
                    reg(spill::R9) as u32,
                    stack(0),
                )
            };
            if backing != 0 {
                report(
                    "buffer",
                    caller,
                    std::panic::catch_unwind(|| publish_buffer(image, caller, &call, backing)),
                );
            }
            backing
        }
    };
    unsafe { ((spill + spill::RAX) as *mut u64).write_unaligned(result as u64) };
    DONE
}

fn report(what: &str, caller: u32, result: std::thread::Result<Result<()>>) {
    // A refused publication leaves the stock record only: the planner drain
    // coverage check names the backing as the first missing native producer.
    match result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!(
            "SkylineVice keyedtarget {what} for caller {caller:#010x} left stock: {error:#}"
        ),
        Err(_) => eprintln!(
            "SkylineVice keyedtarget {what} for caller {caller:#010x} panicked; left stock"
        ),
    }
}

/// ELF of the instruction after `call 040D4180` in the `01BC6540` root factory's
/// keyed (`key != 0`) arm (`add rsp,0x20; test byte [rax+0x10],4`, 8 bytes).
/// Mid-function hook; the keyed arm is the only way to reach it.
pub static ROOT_PUBLISH_SITE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("RetailRootFactory_AfterPlannerCall_NativePublishHook") as u32);

/// Pass interval of the tag-2 planner node `040D4180` linked to `backing`,
/// rebuilt as the factory key (`last << 16 | first`). The root factory consumes
/// its key register before this hook, so the node is the only carrier.
unsafe fn node_key(backing: usize) -> Result<u32> {
    ensure!(backing != 0 && backing % 8 == 0, "missing or unaligned stock backing");
    unsafe {
        let link: usize = get(backing, 0x30);
        ensure!(
            link > 0x18 && link % 8 == 0 && get::<usize>(link, 0) & 7 == 2,
            "backing has no tag-2 planner node"
        );
        let node = link - 0x18;
        let (first, last) = (get::<u32>(node, 0x20), get::<u32>(node, 0x24));
        ensure!(first <= 0xffff && last <= 0xffff, "planner interval {first:#x}..={last:#x} exceeds 16 bits");
        Ok((last << 16) | first)
    }
}

/// Native storage for the transient backing of a keyed `01BC6540` root, the
/// producer the `0386A690` owner does not see (the root factory calls the
/// planner `040D4180` itself). Runs after the stock planner call and never
/// changes stock state: the planner node, wrapper record and queued view
/// requests stay the engine's; this only adds the Vulkan image under the
/// backing identity so the planner drain finds a native producer.
///
/// Callers owned by an existing per-callsite arm (texfamily
/// `EXISTING_ARM_RETURNS`, host and scene-code return words) keep their own
/// publication and are skipped here, so no backing is published twice.
///
/// `prior` is the live `RBX` (the caller's existing wrapper, 0 for a fresh
/// root), `rbp` the factory's own frame. Always returns 0: stock continues.
///
/// # Safety
/// `spill` is the live `_SAVE` block of the checked thunk (guest RAX = the
/// stock backing at `spill::RAX`); `rbp` is the `01BC6540` frame.
pub unsafe fn root_publish_bridge(
    image: usize,
    spill: usize,
    prior: usize,
    rbp: usize,
    hooks: &KeyedHooks,
    retire_texture: fn(usize, usize) -> Result<()>,
) -> u32 {
    if image == 0 || spill == 0 || rbp == 0 || rbp % 8 != 0 {
        return STOCK;
    }
    let ret: usize = unsafe { get(rbp, 8) };
    if !crate::startup_prim_texfamily::return_admitted(image, ret) {
        return STOCK;
    }
    let caller = (ret - image - PE) as u32;
    let backing = unsafe { get::<u64>(spill, spill::RAX) } as usize;
    let key = unsafe { node_key(backing) };
    let result = std::panic::catch_unwind(|| -> Result<()> {
        let key = key?;
        let desc = unsafe { get::<[u8; 14]>(backing, 0x38) };
        publish_backing(image, caller, key, prior, desc, backing, hooks, retire_texture)
    });
    if sv_frame::startup_witness_trace::enabled()
        && sv_frame::startup_witness_trace::first("keyedroot_publish", u64::from(caller))
    {
        let state = match &result {
            Ok(Ok(())) => "published".to_string(),
            Ok(Err(e)) => format!("left_stock({e:#})"),
            Err(_) => "panicked".to_string(),
        };
        sv_frame::startup_witness_trace::emit(
            "g9",
            caller,
            "keyedroot_publish",
            format_args!("ret={caller:08X} backing={backing:#x} prior={prior:#x} {state}"),
        );
    }
    report("root texture", caller, result);
    STOCK
}

#[allow(dead_code)]
fn owner_of(image: usize, backing: usize) -> Option<(u32, u64)> {
    if let Some(g) = TEXTURES.lock().ok()?.get(&(image, backing)) {
        return Some((g.caller, g.generation));
    }
    BUFFERS
        .lock()
        .ok()?
        .get(&(image, backing))
        .map(|b| (b.caller, b.generation))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

// ---- w2-00 (wave 2, package w2-00): keyed producers of the 041FD000 raw-view rows ----
/// `0135DB40` rows of `041FD000` (row 180 deferred-tiled initializer). Each view's root is the
/// keyed transient buffer this owner publishes for the preceding `0386BC10` call (key != 0,
/// usage 0x88, fmt-override 0x2D structured or fmt 0x2A typed). The raw-view entry resolves the
/// root through `startup_row252_prim_roots::prim_row252_root -> startup_row180_c07c08::keyed_buffer_root`
/// and takes `STATUS_LATE` (stock record + `0E3D1F10` node, native storage-buffer range); recipe
/// `{first 0, count 0xFFFFFFFF, selector 0}` is clamped by stock before publication.
/// The texture-family views over this owner's `0386A690` roots are pinned in
/// `startup_prim_texfamily::w2_00_census`.
#[cfg(test)]
mod w2_00_buffer_census {
    use super::*;

    /// (raw-view return, producing `0386BC10` return, key, stride, fmt, fmt override).
    /// 041FE8A8's key is `[rbx+0x10] = 9 * level + 0x4F0046` (runtime; first pass 0x46).
    static RAW_VIEWS: std::sync::LazyLock<[(u32, u32, u32, u32, u32, u32); 9]> = std::sync::LazyLock::new(|| [
        (sv_core::sym!("PrimKeyedtargetAddress041FE792") as u32, sv_core::sym!("PrimKeyedtargetAddress041FE769") as u32, 0x004f_004f, 0xc, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FE8CE") as u32, sv_core::sym!("PrimKeyedtargetAddress041FE8A8") as u32, 0, 8, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FF9EA") as u32, sv_core::sym!("PrimKeyedtargetAddress041FF9C2") as u32, 0x004f_0046, 4, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FFA3F") as u32, sv_core::sym!("PrimKeyedtargetAddress041FFA1B") as u32, 0x004f_0046, 4, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FFA94") as u32, sv_core::sym!("PrimKeyedtargetAddress041FFA70") as u32, 0x004f_0046, 4, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FFAE9") as u32, sv_core::sym!("PrimKeyedtargetAddress041FFAC5") as u32, 0x004f_0046, 4, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FFB3E") as u32, sv_core::sym!("PrimKeyedtargetAddress041FFB1A") as u32, 0x004f_0046, 4, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress041FFB93") as u32, sv_core::sym!("PrimKeyedtargetAddress041FFB6F") as u32, 0x004f_0046, 4, 0, 0x2d),
        (sv_core::sym!("PrimKeyedtargetAddress042001C3") as u32, sv_core::sym!("PrimKeyedtargetAddress0420018E") as u32, 0x0077_002a, 4, 0x2a, 0xff),
    ]);
    /// `0386A690` producers whose roots the texfamily KV/SK/VK rows view.
    static TEXTURE_PRODUCERS: std::sync::LazyLock<[u32; 7]> = std::sync::LazyLock::new(|| [
        sv_core::sym!("PrimKeyedtargetAddress041FDD08") as u32, sv_core::sym!("PrimKeyedtargetAddress041FEFE8") as u32, sv_core::sym!("PrimKeyedtargetAddress041FF0BE") as u32, sv_core::sym!("PrimKeyedtargetAddress041FF196") as u32, sv_core::sym!("PrimKeyedtargetAddress041FF276") as u32, sv_core::sym!("PrimKeyedtargetAddress041FF4C0") as u32, sv_core::sym!("PrimKeyedtargetAddress041FF6C6") as u32,
    ]);

    #[test]
    fn w2_00_view_roots_are_admitted_keyed_producers() {
        let image = 0x1000_0000usize;
        let none = |_: u32, _: u32| false;
        assert_eq!((&*RAW_VIEWS as &[(u32, u32, u32, u32, u32, u32)]).len(), 9);
        for &(view, producer, key, stride, _, over) in (&*RAW_VIEWS as &[(u32, u32, u32, u32, u32, u32)]) {
            assert!(view > producer && view - producer < 0x40, "{view:08X}");
            let ret = image + PE + producer as usize;
            assert_eq!(unsafe { admitted_caller(image, buffer_entry_site(), ret, 0, none) }, Some(producer), "{producer:08X}");
            assert!(stride != 0 && (over == 0x2d || over == 0xff), "{view:08X}");
            assert!(key == 0 || key & 0xffff <= key >> 16, "{view:08X}");
        }
        for &producer in (&*TEXTURE_PRODUCERS as &[u32]) {
            let ret = image + PE + producer as usize;
            assert_eq!(unsafe { admitted_caller(image, texture_entry_site(), ret, 0, none) }, Some(producer), "{producer:08X}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn test_entry(image: usize, entry: u32, spill: usize, trampoline: usize, rbp: usize) -> u32 {
        unsafe {
            entry_bridge(image, entry, spill, trampoline, rbp, &KeyedHooks {
                extra_caller: |_, _| false,
                publish_texture: |_, _, _, _, _, _, _| panic!("unexpected texture publication"),
            }, |_, _| Ok(()))
        }
    }

    unsafe fn base_caller(image: usize, entry: u32, ret: usize, rbp: usize) -> Option<u32> {
        unsafe { admitted_caller(image, entry, ret, rbp, |_, _| false) }
    }

    // ---------------------------------------------------------------- w2-08
    #[test]
    fn water_texture_returns_are_already_owned_before_alias_enqueue() {
        static ROWS: std::sync::LazyLock<[(u32, u32); 7]> = std::sync::LazyLock::new(|| [
            (sv_core::sym!("PrimKeyedtargetAddress06154BD9") as u32, sv_core::sym!("PrimKeyedtargetAddress06154C44") as u32),
            (sv_core::sym!("PrimKeyedtargetAddress06154C9A") as u32, sv_core::sym!("PrimKeyedtargetAddress06154D05") as u32),
            (sv_core::sym!("PrimKeyedtargetAddress06154E1D") as u32, sv_core::sym!("PrimKeyedtargetAddress06154E88") as u32),
            (sv_core::sym!("PrimKeyedtargetAddress0615535E") as u32, sv_core::sym!("PrimKeyedtargetAddress061553C9") as u32), // nonzero key arm only
            (sv_core::sym!("PrimKeyedtargetAddress06155ABC") as u32, sv_core::sym!("PrimKeyedtargetAddress06155B28") as u32),
            (sv_core::sym!("PrimKeyedtargetAddress06155B74") as u32, sv_core::sym!("PrimKeyedtargetAddress06155BE0") as u32),
            (sv_core::sym!("PrimKeyedtargetAddress06155F4E") as u32, sv_core::sym!("PrimKeyedtargetAddress06155FBA") as u32),
        ]);
        for &(root_ret, alias_ret) in (&*ROWS as &[(u32, u32)]) {
            assert_eq!(unsafe { base_caller(0, texture_entry_site(), PE + root_ret as usize, 0) }, Some(root_ret));
            assert_eq!(unsafe { base_caller(0, texture_entry_site(), PE + alias_ret as usize, 0) }, None);
        }
    }

    use ash::Entry;

    #[test]
    fn tables_are_sorted_unique_and_exclude_existing_owners() {
        for table in [(&*TEXTURE_RETURNS as &[u32]), (&*KEY650_OUTER_RETURNS as &[u32]), (&*BUFFER_RETURNS as &[u32])] {
            assert!(table.windows(2).all(|w| w[0] < w[1]));
        }
        // Spot checks of sites owned elsewhere (ph_g4 C11, row189, a9_aa, display_direct).
        for owned in [sv_core::sym!("PrimKeyedtargetAddress0386958E") as u32, sv_core::sym!("Row189VisibilityAttachmentChecksAnchor29") as u32, sv_core::sym!("PrimKeyedtargetAddress040C3B34") as u32, sv_core::sym!("PrimKeyedtargetAddress03FCFFE8") as u32] {
            assert!((&*TEXTURE_RETURNS as &[u32]).binary_search(&owned).is_err());
        }
        assert!((&*BUFFER_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedtargetAddress02996277") as u32)).is_err());
        assert!((&*TEXTURE_RETURNS as &[u32]).binary_search(&*KEY650_RETURN).is_err());
        assert_eq!(
            (
                (&*TEXTURE_RETURNS as &[u32]).len(),
                (&*KEY650_OUTER_RETURNS as &[u32]).len(),
                (&*BUFFER_RETURNS as &[u32]).len()
            ),
            (96, 1, 92) // 0299_6277 moved to row-181 terrain_ped at integration; r85 +042384A5/04238E02
        );
    }

    /// w2-10 pins. `BuildSceneRenderTargets` `04236C21`/`04236C64` call `0386A690` with key
    /// `0x00880087` (keyed transient arm: planner node + queued requests, no console memory);
    /// the native image is published by the half-pair cuts after the stock stores
    /// (`04236C3C`/`04236C7B`, `skylinevice_publish_scene_transient_half_pair`) and the queued
    /// views by the row-252 drain, so this owner must keep replaying stock for them.
    /// `032F15E8`/`032F1672` (water reflection pair in `032F1560`) are admitted here.
    static W2_10_HALF_PAIR_RETURNS: std::sync::LazyLock<[u32; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("PrimKeyedtargetAddress04236C26") as u32, sv_core::sym!("PrimKeyedtargetAddress04236C69") as u32]);
    static W2_10_WATER_RETURNS: std::sync::LazyLock<[u32; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("PrimKeyedtargetAddress032F15ED") as u32, sv_core::sym!("PrimKeyedtargetAddress032F1677") as u32]);

    #[test]
    fn w2_10_scene_half_pair_stays_with_its_publication_cut() {
        for ret in *W2_10_HALF_PAIR_RETURNS {
            assert!((&*TEXTURE_RETURNS as &[u32]).binary_search(&ret).is_err(), "{ret:08X}");
        }
        for ret in *W2_10_WATER_RETURNS {
            assert!((&*TEXTURE_RETURNS as &[u32]).binary_search(&ret).is_ok(), "{ret:08X}");
        }
    }

    /// w2-15: 062C7AAC (water view setup keyed buffer, key [obj+F0h] = 0x430042 from 040D2E83 /
    /// 0648960C) and 0386E4FD (key [BF69270], zero-fill with no writer: key 0 falls to texfamily).
    #[test]
    fn w2_15_water_returns_are_admitted() {
        assert!((&*BUFFER_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedtargetAddress062C7AB1") as u32)).is_ok());
        // Its 0135DB40 alias (return 0x062C_7ADF) is not a keyed producer; it resolves the root.
        assert!((&*BUFFER_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedtargetAddress062C7ADF") as u32)).is_err());
        assert!((&*TEXTURE_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedtargetAddress0386E502") as u32)).is_ok());
    }

    #[test]
    fn admission_follows_return_words() {
        let image = 0x1_0000_0000usize;
        let frame = [0u64, (image + PE + sv_core::sym!("PrimKeyedtargetAddress03864D36")) as u64];
        let rbp = frame.as_ptr() as usize;
        unsafe {
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress02522F5B"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress02522F5B") as u32)
            );
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress0386958E"), 0),
                None
            );
            assert_eq!(
                base_caller(
                    image,
                    texture_entry_site(),
                    image + PE + *KEY650_RETURN as usize,
                    rbp
                ),
                Some(sv_core::sym!("PrimKeyedtargetAddress03864D36") as u32)
            );
            let other = [0u64, (image + PE + sv_core::sym!("PrimKeyedtargetColorPickerDepthReturn")) as u64]; // g4's 0386B3FF
            assert_eq!(
                base_caller(
                    image,
                    texture_entry_site(),
                    image + PE + *KEY650_RETURN as usize,
                    other.as_ptr() as usize
                ),
                None
            );
            assert_eq!(
                base_caller(image, buffer_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress0424AA9E"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress0424AA9E") as u32)
            );
            assert_eq!(
                base_caller(image, buffer_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress02522F5B"), 0),
                None
            );
            assert_eq!(base_caller(image, texture_entry_site(), 0x1234, 0), None); // host caller
        }
    }

    // w2-04: existing C07 owners; this is evidence, not an admission table.
    // (view return, view entry, root return, key, format, root mips or buffer
    // stride, first requested mip, requested mip count). See the IDA-derived
    // publication ledger in target/wk-r62-w2-04/handoff.md.
    #[rustfmt::skip]
    static W2_04_VIEWS: std::sync::LazyLock<[(u32, u32, u32, u32, u8, u8, u32, u32); 48]> = std::sync::LazyLock::new(|| [
        (sv_core::sym!("PrimKeyedtargetAddress062FF207") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF19D") as u32, 0x0051_0046, 0x18, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FF309") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF29E") as u32, 0x0051_0046, 0x22, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FF3D6") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF36C") as u32, 0x004B_004A, 0x22, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FF846") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF810") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress062FF8AA") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF881") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress062FF999") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF930") as u32, 0x0049_0046, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FF9E0") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress062FF930") as u32, 0x0049_0046, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FFAA6") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFA3D") as u32, 0x0049_0046, 0x36, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FFC29") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFC01") as u32, 0x004A_0046, 0x39, 2, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress062FFD52") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress062FFDCA") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 0, 1),
        (sv_core::sym!("PrimKeyedtargetAddress062FFDFA") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 0, 4),
        (sv_core::sym!("PrimKeyedtargetAddress062FFE53") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 0, 1),
        (sv_core::sym!("PrimKeyedtargetAddress062FFE9E") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 1, 1),
        (sv_core::sym!("PrimKeyedtargetAddress062FFEE9") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 2, 1),
        (sv_core::sym!("PrimKeyedtargetAddress062FFF37") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFCDA") as u32, 0x0000_0000, 0x2A, 4, 3, 1),
        (sv_core::sym!("PrimKeyedtargetAddress06300015") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress062FFFAC") as u32, 0x0000_0000, 0x36, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress0630025E") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress063001F5") as u32, 0x0000_0000, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063002B4") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress063001F5") as u32, 0x0000_0000, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300396") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress0630032D") as u32, 0x0000_0000, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063003E9") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress0630032D") as u32, 0x0000_0000, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063004D2") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300465") as u32, 0x0000_0000, 0x36, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063005CF") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300562") as u32, 0x0000_0000, 0x31, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063006BF") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300652") as u32, 0x0000_0000, 0x3E, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063009DE") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300966") as u32, 0x0000_0000, 0x39, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300B3F") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300AD6") as u32, 0x004A_0049, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300B87") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress06300AD6") as u32, 0x004A_0049, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300CC4") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300C54") as u32, 0x0000_0000, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300D96") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300D2D") as u32, 0x0000_0000, 0x29, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300E6B") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300E02") as u32, 0x0000_0000, 0x29, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06300EE2") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress06300EAD") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress06300F3E") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress06300F16") as u32, 0x004A_0049, 0x39, 2, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress0630100A") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06300FA1") as u32, 0x004A_004A, 0x39, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress0630107A") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress0630104C") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress063010D2") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress063010AE") as u32, 0x0049_0046, 0x36, 2, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress0630112A") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress06301106") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress06301186") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress06301162") as u32, 0x0049_0046, 0x39, 2, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress06301252") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress0630122A") as u32, 0x004A_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress06301314") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress063012AB") as u32, 0x004A_0046, 0x1C, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress063014A9") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress0630147A") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress06301582") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress06301551") as u32, 0x0049_0046, 0x2A, 4, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress063017E3") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress063017BF") as u32, 0x0049_0049, 0x39, 2, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress06301843") as u32, sv_core::sym!("PrimRawviewRaw") as u32, sv_core::sym!("PrimKeyedtargetAddress0630181B") as u32, 0x0049_0046, 0x39, 2, 0, 0),
        (sv_core::sym!("PrimKeyedtargetAddress0630191D") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress063018AD") as u32, 0x004A_004A, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06301964") as u32, sv_core::sym!("PrimTexfamilyEntriesSite3") as u32, sv_core::sym!("PrimKeyedtargetAddress063018AD") as u32, 0x004A_004A, 0x2A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06301A26") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress063019BD") as u32, 0x004A_004A, 0x1A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06301AEF") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06301A86") as u32, 0x004A_004A, 0x1A, 1, 0, 15),
        (sv_core::sym!("PrimKeyedtargetAddress06301BB8") as u32, sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32, sv_core::sym!("PrimKeyedtargetAddress06301B4F") as u32, 0x004A_004A, 0x3E, 1, 0, 15),
    ]);

    #[test]
    fn w2_04_c07_views_use_existing_root_and_view_owners() {
        use crate::startup_prim_rawview::{self as raw, Recipe, RootGeometry};
        use crate::startup_prim_texfamily::{self as tex, Desc, ViewReq};

        let image = 0x7_0000_0000usize;
        let address = |ret: u32| image + PE + ret as usize;
        let mut routes = [0; 5];
        assert!((&*W2_04_VIEWS as &[(u32, u32, u32, u32, u8, u8, u32, u32)]).windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(ret, sink, root, key, fmt, span, first, count) in (&*W2_04_VIEWS as &[(u32, u32, u32, u32, u8, u8, u32, u32)]) {
            match (sink, key) {
                (candidate, 1..) if candidate == sv_core::sym!("PrimRawviewRaw") as u32 => {
                    assert_eq!(unsafe { base_caller(image, buffer_entry_site(), address(root), 0) }, Some(root));
                    // Stock 0135DB40 clamps the whole-root request (0, MAX, 0)
                    // before the range publisher. Use a nonempty synthetic root.
                    let shape = raw::shape(
                        image,
                        RootGeometry { count: 16, stride: u32::from(span), flags: (u16::from(fmt) << 7) | 1 },
                        Recipe { first: 0, count: 16, selector: 0 },
                    ).unwrap_or_else(|e| panic!("C07 {ret:08X}: {e:#}"));
                    assert_eq!((shape.offset, shape.range), (0, 16 * u64::from(span)));
                    routes[0] += 1;
                }
                (candidate, _) if candidate == sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32 || candidate == sv_core::sym!("PrimTexfamilyEntriesSite3") as u32 => {
                    assert!(tex::return_admitted(image, address(root)), "C07 root {root:08X}");
                    if sink == sv_core::sym!("PrimTexfamilyEntriesSite3") as u32 {
                        assert!(tex::return_admitted(image, address(ret)), "C07 sampled {ret:08X}");
                    }
                    if key == 0 {
                        assert!(tex::formats::engine_format_to_vk_mapped(fmt, 0).is_some());
                        let desc = Desc { w: 16, h: 16, cnt: 1, kind: 1, fmt, tile: 0xff,
                            samples: 0, mips: span, f11: 0, f13: 0 };
                        let mut req = ViewReq { w0: 2, first_mip: first, mips: count, first_layer: 0,
                            layers: 0xfff, w5: 0, b24: 0, ty: 0, fmt: 0 };
                        tex::normalize_view_request(&desc, &mut req);
                        assert_eq!((req.first_mip, req.mips, req.layers),
                            (first, count.min(u32::from(span) - first), 1));
                    } else {
                        // The keyed root publishes native storage; a fresh tag-2 node
                        // queues the view for F10 (01BC9780) or F08 (01BCA490).
                        assert!(engine_format_to_vk(fmt, 0).is_some());
                    }
                    let base = if key == 0 { 1 } else { 3 };
                    routes[base + usize::from(sink == sv_core::sym!("PrimTexfamilyEntriesSite3") as u32)] += 1;
                }
                _ => panic!("unexpected C07 route at {ret:08X}"),
            }
        }
        assert_eq!(routes, [14, 15, 4, 12, 3]); // w2-04 only
    }

    #[test]
    fn caller_041eb2f5_is_admitted_with_the_packed_4444_target() {
        let image = 0x1_0000_0000usize;
        unsafe {
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress041EB2F5"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress041EB2F5") as u32)
            );
        }
        // Recipe as written at 041EB2AF..2B3 (2D, format 0x73, 1 mip) with flags 0x28.
        let d = desc(480, 270, 1, 1, 0x73, 1);
        let recipe = TextureRecipe::from_backing(d, backing_with(d), 0x28).unwrap();
        assert!(engine_format_to_vk(0x73, 0).is_some(), "owner shim admits 0x73");
        let v = vk_recipe(&recipe).unwrap();
        assert_eq!(v.format, vk::Format::B4G4R4A4_UNORM_PACK16); // engine row; fallback is chosen against the device
        assert!(v.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT));
        // No other packed or non-identity row slipped through the filter.
        for code in [0x55u8, 0x56, 0x7f, 0x15] {
            assert!(engine_format_to_vk(code, 0).is_none(), "{code:#x}");
        }
    }

    #[test]
    fn device_lowers_0x73_attachment_through_the_shared_fallback() -> Result<()> {
        let t = test_device()?;
        let d = desc(480, 270, 1, 1, 0x73, 1);
        let recipe = TextureRecipe::from_backing(d, backing_with(d), 0x28)?;
        let texture = unsafe { create_texture(&t.instance, t.physical, &t.device, &recipe) }
            .context("0x73 sampled+color target")?;
        let native = unsafe {
            t.instance.get_physical_device_format_properties(t.physical, vk::Format::B4G4R4A4_UNORM_PACK16)
        }
        .optimal_tiling_features
        .contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT);
        eprintln!("0x73: native 4444 colour attachment={native}, image format {:?}", texture.format);
        // Forced wide stand-in whether or not the device renders 4444 (lane order).
        assert_eq!(texture.format, vk::Format::R8G8B8A8_UNORM);
        assert_eq!(texture.quantise_bits, [4; 4]);
        assert!(texture.handles.sampled.is_some() && texture.handles.attachment.is_some());
        assert!(texture.handles.storage.is_none());
        drop(texture);
        // Sampled-only 0x73 (usage without 0x20) keeps the bit-exact packed row.
        let sampled = unsafe { create_texture(&t.instance, t.physical, &t.device, &TextureRecipe::from_backing(d, backing_with(d), 0x08)?) }?;
        assert_eq!(sampled.format, vk::Format::B4G4R4A4_UNORM_PACK16);
        assert_eq!(sampled.quantise_bits, [0; 4]);
        unsafe { t.device.device_wait_idle()? };
        Ok(())
    }

    fn desc(w: u16, h: u16, layers: u16, dim: u8, fmt: u8, mips: u8) -> [u8; 14] {
        let mut d = [0u8; 14];
        d[0..2].copy_from_slice(&w.to_le_bytes());
        d[2..4].copy_from_slice(&h.to_le_bytes());
        d[4..6].copy_from_slice(&layers.to_le_bytes());
        d[6] = dim;
        d[7] = fmt;
        d[8] = 0xff;
        d[10] = mips;
        d
    }

    fn backing_with(d: [u8; 14]) -> [u8; 0x48] {
        let mut b = [0u8; 0x48];
        b[0x38..0x46].copy_from_slice(&d);
        b
    }

    #[test]
    fn keyed_backing_may_have_a_resolved_console_layout() {
        let d = desc(1280, 720, 1, 1, 0x1a, 1);
        let mut backing = backing_with(d);
        backing[0x40] = 5; // Retail 01BCC45B can replace the request byte (0xff).
        let recipe = TextureRecipe::from_backing(d, backing, 0xa8).unwrap();
        let native = vk_recipe(&recipe).unwrap();
        assert_eq!(native.storage_format, Some(vk::Format::B10G11R11_UFLOAT_PACK32));
        assert_eq!(native.extent.width, 1280);
        assert_eq!(native.extent.height, 720);
        backing[0x45] = 0x10;
        assert!(TextureRecipe::from_backing(d, backing, 0xa8).is_err());
    }

    #[test]
    fn recipes_accept_and_refuse() {
        let d = desc(1920, 1080, 1, 1, 0x0a, 1);
        assert!(TextureRecipe::from_backing(d, backing_with(d), 0xa8).is_ok());
        let other = desc(1920, 1081, 1, 1, 0x0a, 1);
        assert!(TextureRecipe::from_backing(d, backing_with(other), 0xa8).is_err());
        for (bad, usage) in [
            (desc(0, 1080, 1, 1, 0x0a, 1), 0x28),
            (desc(64, 64, 6, 2, 0x0a, 1), 0x28),
            (desc(64, 64, 1, 1, 0x0a, 1), 0x228),
            (desc(64, 64, 1, 1, 0x0a, 1), 0x68),
        ] {
            assert!(
                TextureRecipe::from_backing(bad, backing_with(bad), usage).is_err(),
                "{bad:02x?} {usage:#x}"
            );
        }
        let mut ms = desc(64, 64, 1, 1, 0x0a, 1);
        ms[9] = 1;
        assert!(TextureRecipe::from_backing(ms, backing_with(ms), 0x28).is_err());
        let depth = TextureRecipe::from_backing(
            desc(64, 64, 1, 1, 0x14, 1),
            backing_with(desc(64, 64, 1, 1, 0x14, 1)),
            0x48,
        )
        .unwrap();
        assert_eq!(
            vk_recipe(&depth).unwrap().format,
            vk::Format::D32_SFLOAT_S8_UINT
        );
        let not_depth = TextureRecipe::from_backing(
            desc(64, 64, 1, 1, 0x0a, 1),
            backing_with(desc(64, 64, 1, 1, 0x0a, 1)),
            0x48,
        )
        .unwrap();
        assert!(vk_recipe(&not_depth).is_err());
        // r27-t9: 041FDD03 (flags 0xC8, depth + readable): no STORAGE usage, no storage view.
        let d = desc(64, 64, 1, 1, 0x37, 1);
        let readable = vk_recipe(&TextureRecipe::from_backing(d, backing_with(d), 0xc8).unwrap()).unwrap();
        assert!(!readable.usage.contains(vk::ImageUsageFlags::STORAGE));
        assert!(readable.usage.contains(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT));
        assert!(readable.storage_format.is_none());
        // Outside the proven shape (layers/mips) the refusal stays.
        let d2 = desc(64, 64, 2, 1, 0x37, 1);
        assert!(vk_recipe(&TextureRecipe::from_backing(d2, backing_with(d2), 0xc8).unwrap()).is_err());
    }

    #[test]
    fn planner_node_checks_interval() {
        // backing (0x80) | node (0x30): node+0x18 is the tagged link stored at backing+0x30.
        let mut backing = vec![0u64; 16];
        let mut node = vec![0u64; 6];
        let b = backing.as_mut_ptr() as usize;
        let n = node.as_mut_ptr() as usize;
        unsafe {
            *((b + 0x12) as *mut u16) = 7;
            *((b + 0x30) as *mut usize) = n + 0x18;
            *((n + 0x10) as *mut usize) = b;
            *((n + 0x18) as *mut usize) = 2;
            *((n + 0x20) as *mut u32) = 0x20;
            *((n + 0x24) as *mut u32) = 0x2c;
            assert_eq!(planner_node(b, 0x002c_0020).unwrap(), 7);
            assert!(planner_node(b, 0x002c_0021).is_err());
            *((n + 0x18) as *mut usize) = 5;
            assert!(planner_node(b, 0x002c_0020).is_err());
        }
    }

    thread_local! {
        static STOCK_ARGS: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "sysv64" fn fake_texture(
        key: u32,
        prior: usize,
        desc: usize,
        clear: usize,
        r8: u32,
        r9: u32,
        a: u64,
        b: u64,
        c: u64,
    ) -> usize {
        STOCK_ARGS.with(|s| {
            *s.borrow_mut() = vec![
                key.into(),
                prior as u64,
                desc as u64,
                clear as u64,
                r8.into(),
                r9.into(),
                a,
                b,
                c,
            ]
        });
        // A live wrapper whose backing slot is null: publication refuses, result kept.
        FAKE_WRAPPER.as_ptr() as usize
    }

    static FAKE_WRAPPER: [u64; 4] = [0; 4];

    unsafe extern "sysv64" fn fake_buffer(
        key: u32,
        n: u32,
        s: u32,
        f: u32,
        u: u32,
        o: u32,
        prior: u64,
    ) -> usize {
        STOCK_ARGS.with(|v| {
            *v.borrow_mut() = vec![
                key.into(),
                n.into(),
                s.into(),
                f.into(),
                u.into(),
                o.into(),
                prior,
            ]
        });
        0
    }

    #[test]
    fn entry_runs_stock_once_and_returns_its_result() {
        let image = 0x7_0000_0000usize;
        let desc = [0u8; 14];
        let mut spill = vec![0u64; 0x40];
        let set = |s: &mut Vec<u64>, at: usize, v: u64| s[at / 8] = v;
        set(&mut spill, spill::RET, (image + PE + sv_core::sym!("PrimKeyedtargetAddress02522F5B")) as u64);
        set(&mut spill, spill::RDI, 0x0021_0020);
        set(&mut spill, spill::RDX, desc.as_ptr() as u64);
        set(&mut spill, spill::RCX, 0x1111);
        set(&mut spill, spill::R8, 1);
        set(&mut spill, spill::ARG0, 0xa8);
        set(&mut spill, spill::ARG0 + 16, 0x2222);
        let s = spill.as_mut_ptr() as usize;
        let tex = fake_texture as usize;
        unsafe {
            assert_eq!(
                test_entry(image, texture_entry_site(), s, tex, 0),
                DONE
            );
            assert_eq!(spill[spill::RAX / 8], FAKE_WRAPPER.as_ptr() as u64);
            let args = STOCK_ARGS.with(|a| a.borrow().clone());
            assert_eq!(
                args,
                vec![
                    0x210020,
                    0,
                    desc.as_ptr() as u64,
                    0x1111,
                    1,
                    0,
                    0xa8,
                    0,
                    0x2222
                ]
            );
            // Standalone arm, unknown caller and foreign entry: no stock call from Rust.
            STOCK_ARGS.with(|a| a.borrow_mut().clear());
            spill[spill::RDI / 8] = 0;
            assert_eq!(
                test_entry(image, texture_entry_site(), s, tex, 0),
                STOCK
            );
            spill[spill::RDI / 8] = 0x0021_0020;
            spill[spill::RET / 8] = (image + PE + sv_core::sym!("PrimKeyedtargetAddress0386958E")) as u64; // ph_g4 C11 site
            assert_eq!(
                test_entry(image, texture_entry_site(), s, tex, 0),
                STOCK
            );
            assert_eq!(
                test_entry(image, sv_core::sym!("PrimRawviewRaw") as u32, s, tex, 0),
                STOP
            );
            assert!(STOCK_ARGS.with(|a| a.borrow().is_empty()));
            // Buffer arm: override 0xFF selects CL, prior is the first stack argument.
            spill[spill::RET / 8] = (image + PE + sv_core::sym!("PrimKeyedtargetAddress0424AA9E")) as u64;
            spill[spill::RSI / 8] = 0x40;
            spill[spill::RDX / 8] = 4;
            spill[spill::RCX / 8] = 0x2a;
            spill[spill::R8 / 8] = 0x88;
            spill[spill::R9 / 8] = 0xff;
            spill[spill::ARG0 / 8] = 0;
            spill[spill::RAX / 8] = 0xdead;
            assert_eq!(
                test_entry(image, buffer_entry_site(), s, fake_buffer as usize, 0),
                DONE
            );
            assert_eq!(spill[spill::RAX / 8], 0);
            let args = STOCK_ARGS.with(|a| a.borrow().clone());
            assert_eq!(args, vec![0x210020, 0x40, 4, 0x2a, 0x88, 0xff, 0]);
        }
    }

    struct TestDevice {
        _entry: Entry,
        instance: Instance,
        physical: vk::PhysicalDevice,
        device: Device,
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_device(None);
                self.instance.destroy_instance(None);
            }
        }
    }

    fn test_device() -> Result<TestDevice> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .max_by_key(|&p| {
                    (instance.get_physical_device_properties(p).device_type
                        == vk::PhysicalDeviceType::DISCRETE_GPU) as u8
                })
                .context("no Vulkan device")?;
            let name = instance.get_physical_device_properties(physical);
            eprintln!(
                "keyedtarget device test on {:?}",
                name.device_name_as_c_str()?
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("no graphics queue")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?;
            Ok(TestDevice {
                _entry: entry,
                instance,
                physical,
                device,
            })
        }
    }

    #[test]
    fn device_r32_uint_root_lists_and_views_as_rgb9e5() -> Result<()> {
        let t = test_device()?;
        for usage in [0x28u16, 0x88] {
            let d = desc(256, 128, 1, 1, 0x2a, 1);
            let recipe = TextureRecipe::from_backing(d, backing_with(d), usage)?;
            let texture = unsafe { create_texture(&t.instance, t.physical, &t.device, &recipe) }?;
            assert_eq!(texture.format, vk::Format::R32_UINT);
            let list = texture.reinterpret_formats;
            assert_eq!(list[0], vk::Format::E5B9G9R9_UFLOAT_PACK32, "usage {usage:#x}");
            // The owner promises exactly a SAMPLED RGB9E5 view of this image.
            let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
            let view = unsafe {
                t.device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(texture.image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(vk::Format::E5B9G9R9_UFLOAT_PACK32)
                        .subresource_range(vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1))
                        .push_next(&mut view_usage),
                    None,
                )
            }?;
            unsafe { t.device.destroy_image_view(view, None) };
            // Root views and usage are unchanged by the format list.
            assert!(texture.handles.sampled.is_some());
            assert_eq!(texture.handles.storage.is_some(), usage & 0x80 != 0);
        }
        // A non-R32_UINT root carries no list.
        let d = desc(64, 64, 1, 1, 0x0a, 1);
        let recipe = TextureRecipe::from_backing(d, backing_with(d), 0x28)?;
        let texture = unsafe { create_texture(&t.instance, t.physical, &t.device, &recipe) }?;
        assert_eq!(texture.reinterpret_formats, [vk::Format::UNDEFINED; 3]);
        drop(texture);
        unsafe { t.device.device_wait_idle()? };
        Ok(())
    }

    #[test]
    fn device_0x76_depth_root_is_stencil_capable() -> Result<()> {
        let t = test_device()?;
        let d = desc(128, 64, 1, 1, 0x76, 1);
        let recipe = TextureRecipe::from_backing(d, backing_with(d), 0x48)?;
        let texture = unsafe { create_texture(&t.instance, t.physical, &t.device, &recipe) }?;
        assert!(matches!(texture.format,
            vk::Format::D16_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT), "{:?}", texture.format);
        assert!(texture.handles.sampled.is_some() && texture.handles.attachment.is_some());
        // The stencil plane must be viewable (mode 2).
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
        let view = unsafe {
            t.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(texture.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(texture.format)
                    .subresource_range(vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::STENCIL).level_count(1).layer_count(1))
                    .push_next(&mut usage),
                None,
            )
        }?;
        unsafe { t.device.destroy_image_view(view, None) };
        drop(texture);
        unsafe { t.device.device_wait_idle()? };
        Ok(())
    }

    #[test]
    fn device_creates_representative_roots() -> Result<()> {
        let t = test_device()?;
        let cases = [
            (desc(1920, 1080, 1, 1, 0x0a, 1), 0xa8u16), // RGBA16F color + storage
            (desc(1920, 1080, 1, 1, 0x1a, 5), 0x28),    // R11G11B10 color, mip chain
            (desc(1920, 1080, 1, 1, 0x1d, 1), 0x1a8),   // sRGB color + storage via UNORM
            (desc(1920, 1080, 1, 1, 0x14, 1), 0x48),    // D32S8 depth
            (desc(1024, 1024, 1, 1, 0x76, 1), 0x48),    // D16 depth
            (desc(160, 90, 64, 3, 0x36, 1), 0x88),      // 3D R16F storage
            (desc(512, 512, 4, 1, 0x2a, 1), 0x88),      // R32_UINT array storage
        ];
        for (d, usage) in cases {
            let recipe = TextureRecipe::from_backing(d, backing_with(d), usage)?;
            let texture = unsafe { create_texture(&t.instance, t.physical, &t.device, &recipe) }
                .with_context(|| format!("{recipe:?}"))?;
            assert!(texture.image != vk::Image::null() && texture.handles.sampled.is_some());
            assert_eq!(texture.handles.storage.is_some(), usage & 0x80 != 0);
            assert_eq!(texture.handles.attachment.is_some(), usage & 0x60 != 0);
        }
        let buffer = unsafe { create_buffer(&t.instance, t.physical, &t.device, 0x2304 * 4) }?;
        assert!(buffer.buffer != vk::Buffer::null() && buffer.size == 0x2304 * 4);
        drop(buffer);
        unsafe { t.device.device_wait_idle()? };
        Ok(())
    }
}

// ---- w2-09: wave-2 census pin ----
// `0386C8DF -> 0386BC10` (return `0386C8E4`, `0386C1F0` WaterGridRoots, key 0x670067, count `32 * gx * gy`, stride 4)
// is a `BUFFER_RETURNS` caller; its raw view at `0386C911` (return `0x0386_C916`) resolves through
// `startup_row180_c07c08::keyed_buffer_root` (pin in `startup_prim_rawview` w2-09).
#[cfg(test)]
mod w2_09_census {
    #[test]
    fn w2_09_water_keyed_buffer_is_admitted() {
        assert!(super::BUFFER_RETURNS.binary_search(&(sv_core::sym!("PrimKeyedtargetAddress0386C8E4") as u32)).is_ok());
    }
}
// ---- end w2-09 ----


// ---------------------------------------------------------------- end w2-07

// ---- w2-17 (wave-2 package w2-17): keyed rows served without a generic return arm ----
// `03864D31` (C26 bank, `0386A650` keyed depth, key 0x270025) is served through the inner call by
// `KEY650_OUTER_RETURNS`. `062C6102`'s producer call `062C60C4` is a `TEXTURE_RETURNS` member.
// The six `03869E00` calls (key 0xA40094 / 0x9E0094, roots 0C62C1D0..F8) are owned by
// `startup_display_context` after `03FD0D08` returns (hook `03FD0D0D`); they must stay out of the
// generic texture admission so the transient arm stays stock and there is one native owner.
#[cfg(test)]
mod w2_17_keyed {
    use super::*;

    #[test]
    fn w2_17_keyed_rows_have_exactly_one_owner() {
        assert!((&*KEY650_OUTER_RETURNS as &[u32]).contains(&(sv_core::sym!("PrimKeyedtargetAddress03864D36") as u32)));
        assert!((&*TEXTURE_RETURNS as &[u32]).contains(&(sv_core::sym!("PrimKeyedtargetAddress062C60C9") as u32)));
        for ret in [sv_core::sym!("PrimKeyedtargetAddress03869EAD") as u32, sv_core::sym!("PrimKeyedtargetAddress03869F00") as u32, sv_core::sym!("PrimKeyedtargetAddress03869F49") as u32, sv_core::sym!("PrimKeyedtargetAddress03869FBB") as u32, sv_core::sym!("PrimKeyedtargetAddress0386A00B") as u32, sv_core::sym!("PrimKeyedtargetAddress0386A05B") as u32] {
            assert!(!(&*TEXTURE_RETURNS as &[u32]).contains(&ret), "{ret:08X} claimed by the generic keyed arm");
            assert!(!(&*KEY650_OUTER_RETURNS as &[u32]).contains(&ret));
        }
    }
}
// ---- end w2-17 ----


#[cfg(test)]
mod r85_scene_keyed_shapes {
    use super::*;

    /// Backing image of `040D4180` for a description: kind 0x0981 at +0x10, usage at
    /// +0x0E, the description copied to +0x38 (byte +0x40 is the console layout).
    fn backing(desc: [u8; 14], usage: u16) -> [u8; 0x48] {
        let mut b = [0u8; 0x48];
        b[0x0e..0x10].copy_from_slice(&usage.to_le_bytes());
        b[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
        b[0x38..0x46].copy_from_slice(&desc);
        b[0x40] = 0x2a;
        b
    }

    // ELF 0423845C..0423847E (042384A0, flags 0x48) and 04238DBB..04238DDD (04238DFD,
    // flags 0x28); extents from the r84a native-owner lines (1920x1080).
    const DEPTH: [u8; 14] = [0x80, 0x07, 0x38, 0x04, 1, 0, 1, 0x14, 0xff, 0, 1, 0, 0, 0];
    const COLOR: [u8; 14] = [0x80, 0x07, 0x38, 0x04, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 3];

    #[test]
    fn scene_depth_recipe_is_the_engine_depth_stencil_class() {
        // 0386A7BE..0386A94C: the keyed depth arm keeps flags 0x48 (backing usage 0x48).
        // Engine 0x14 reserves a 64-bit stride (D32 + S8): one image for the regular pass
        // attachment (both planes) and the placement's mode-1 sampled view (depth plane).
        let recipe = TextureRecipe::from_backing(DEPTH, backing(DEPTH, 0x48), 0x48).unwrap();
        assert!(recipe.depth());
        let vk = vk_recipe(&recipe).unwrap();
        assert_eq!(vk.format, vk::Format::D32_SFLOAT_S8_UINT);
        assert_eq!(vk.attachment_aspect, vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
        assert_eq!(vk.sampled_aspect, vk::ImageAspectFlags::DEPTH);
        assert!(vk.usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED));
        assert_eq!(vk.extent, vk::Extent3D { width: 1920, height: 1080, depth: 1 });
        // r86a placement view 599 of this backing: sampled, format 0x14, mode 1.
        let placed = sv_vkcore::vk_formats::engine_format_to_vk(0x14, 1).unwrap();
        assert_eq!((placed.format, placed.aspect), (vk::Format::D32_SFLOAT_S8_UINT, vk::ImageAspectFlags::DEPTH));
        assert_eq!(placed.format, vk.format, "the placement's mode-1 view must find the published image format");
    }

    #[test]
    fn scene_colour_recipe_is_an_rgba8_attachment() {
        // 0386A8D5 ORs 0x20 on the keyed colour arm: 0x28 | 0x20.
        let recipe = TextureRecipe::from_backing(COLOR, backing(COLOR, 0x28), 0x28).unwrap();
        assert!(!recipe.depth());
        let vk = vk_recipe(&recipe).unwrap();
        assert_eq!(vk.format, vk::Format::R8G8B8A8_UNORM);
        assert!(vk.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED));
        assert_eq!(vk.attachment_aspect, vk::ImageAspectFlags::COLOR);
    }

    #[test]
    fn scene_callers_are_admitted() {
        for elf in [0x0423_84a5u32, 0x0423_8e02] {
            assert!(TEXTURE_RETURNS.binary_search(&elf).is_ok(), "{elf:#x}");
        }
        assert_eq!(sv_core::sym!("PrimKeyedtargetAddress042384A5"), 0x0423_84a5);
        assert_eq!(sv_core::sym!("PrimKeyedtargetAddress04238E02"), 0x0423_8e02);
    }
}
