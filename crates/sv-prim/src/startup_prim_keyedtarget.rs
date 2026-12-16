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
//! caller unchanged. Admission is by the call's arguments for every title caller
//! (`route`): a nonzero key whose description the native half can create gets the
//! native resource; any other shape keeps the stock record and is logged once
//! (`observe_once`). Only call sites an existing arm of another module already
//! publishes for (`*_ARM_RETURNS`, phase-2 debt) and host replays stay stock.

mod water_depth;
pub use water_depth::{water_depth_attachment, water_scene_depth_attachment};

use crate::device_service::with_startup_device;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

#[derive(Clone, Copy)]
pub struct KeyedViews {
    pub sampled: Option<vk::ImageView>,
    pub storage: Option<vk::ImageView>,
    pub attachment: Option<vk::ImageView>,
}

pub struct KeyedHooks {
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

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

// ---------------------------------------------------------------------------
// Caller routing: arguments decide, existing arms keep precedence (phase-2 debt)
// ---------------------------------------------------------------------------
//
// Every title caller with a nonzero key gets the stock record plus the native
// image/buffer keyed by its backing; what the native half creates is decided by
// the descriptor alone (`TextureRecipe` / `publish_buffer`). The only exception
// is an existing per-callsite or post-return arm of another module that already
// publishes for that exact call (a second publication of the same backing is
// refused by the shared transient registry): those return words are listed
// below and replay stock. The lists are the census of direct callers whose call
// is patched in the integrated stage or whose result another module publishes
// (display context/direct, postfx, TAA pair, A9-AA bank, deferred-frame bank,
// scene half pair, G5 C20); phase 2 deletes entries as it deletes the arms.
// Generated by target/wk-r205-keyed/gen_arms.py from the stock/staged PE pair.

/// `0386A690` direct callers whose existing per-callsite or post-return arm owns the result.
static TEXTURE_ARM_RETURNS: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| {
    let mut v = vec![
    sv_core::sym!("PrimKeyedtargetArmReturn0302389F") as u32, // 0302389F
    sv_core::sym!("PrimKeyedtargetArmReturn030238DE") as u32, // 030238DE
    sv_core::sym!("PrimKeyedtargetArmReturn03868D95") as u32, // 03868D95
    sv_core::sym!("PrimKeyedtargetArmReturn0386900F") as u32, // 0386900F
    sv_core::sym!("PrimKeyedtargetArmReturn03869086") as u32, // 03869086
    sv_core::sym!("PrimKeyedtargetArmReturn038690C2") as u32, // 038690C2
    sv_core::sym!("PrimTexfamilySite03869EAD") as u32, // 03869EAD
    sv_core::sym!("PrimTexfamilySite03869F00") as u32, // 03869F00
    sv_core::sym!("PrimTexfamilySite03869F49") as u32, // 03869F49
    sv_core::sym!("PrimTexfamilySite03869FBB") as u32, // 03869FBB
    sv_core::sym!("PrimTexfamilySite0386A00B") as u32, // 0386A00B
    sv_core::sym!("PrimTexfamilySite0386A05B") as u32, // 0386A05B
    sv_core::sym!("PrimKeyedtargetArmReturn0386AA93") as u32, // 0386AA93
    sv_core::sym!("PrimKeyedtargetArmReturn0386AACB") as u32, // 0386AACB
    sv_core::sym!("PrimKeyedtargetArmReturn0386AB04") as u32, // 0386AB04
    sv_core::sym!("PrimKeyedtargetArmReturn0386AB4D") as u32, // 0386AB4D
    sv_core::sym!("PrimKeyedtargetArmReturn0386B63E") as u32, // 0386B63E
    sv_core::sym!("PrimKeyedtargetArmReturn0386B687") as u32, // 0386B687
    sv_core::sym!("PrimKeyedtargetArmReturn0386B980") as u32, // 0386B980
    sv_core::sym!("PrimKeyedtargetArmReturn0386B9E6") as u32, // 0386B9E6
    sv_core::sym!("Row189VisibilityAttachmentChecksAnchor29") as u32, // 0386D4B8
    sv_core::sym!("Row180SubsurfaceHalfTargetAnchorsAnchor13") as u32, // 0386E8B3
    sv_core::sym!("PrimKeyedtargetArmReturn0398B23A") as u32, // 0398B23A
    sv_core::sym!("PrimKeyedtargetArmReturn03FD13A8") as u32, // 03FD13A8
    sv_core::sym!("PrimKeyedtargetArmReturn03FD14AB") as u32, // 03FD14AB
    sv_core::sym!("PrimKeyedtargetArmReturn03FD1648") as u32, // 03FD1648
    sv_core::sym!("PrimKeyedtargetArmReturn03FD1681") as u32, // 03FD1681
    sv_core::sym!("PrimKeyedtargetArmReturn03FD16F6") as u32, // 03FD16F6
    sv_core::sym!("PrimKeyedtargetAddress040C3B34") as u32, // 040C3B34
    sv_core::sym!("PrimKeyedtargetArmReturn040C3B71") as u32, // 040C3B71
    sv_core::sym!("PrimKeyedtargetArmReturn040C3BD2") as u32, // 040C3BD2
    sv_core::sym!("PrimKeyedtargetArmReturn040C3C87") as u32, // 040C3C87
    sv_core::sym!("PrimKeyedtargetArmReturn040C3D3C") as u32, // 040C3D3C
    sv_core::sym!("PrimKeyedtargetArmReturn040C3DF1") as u32, // 040C3DF1
    sv_core::sym!("PrimKeyedtargetArmReturn040C3EA3") as u32, // 040C3EA3
    sv_core::sym!("PrimKeyedtargetAddress04236C26") as u32, // 04236C26
    sv_core::sym!("PrimKeyedtargetAddress04236C69") as u32, // 04236C69
    sv_core::sym!("PrimKeyedtargetArmReturn04237566") as u32, // 04237566
    sv_core::sym!("PrimKeyedtargetArmReturn0423773A") as u32, // 0423773A
    sv_core::sym!("PrimKeyedtargetArmReturn04237801") as u32, // 04237801
    sv_core::sym!("PrimKeyedtargetArmReturn0423786A") as u32, // 0423786A
    sv_core::sym!("PrimKeyedtargetArmReturn04237941") as u32, // 04237941
    sv_core::sym!("PrimKeyedtargetArmReturn04237A49") as u32, // 04237A49
    sv_core::sym!("PrimKeyedtargetArmReturn04237B29") as u32, // 04237B29
    sv_core::sym!("PrimKeyedtargetArmReturn04237C03") as u32, // 04237C03
    sv_core::sym!("PrimKeyedtargetArmReturn04237CEA") as u32, // 04237CEA
    sv_core::sym!("PrimKeyedtargetArmReturn0423821C") as u32, // 0423821C
    sv_core::sym!("PrimKeyedtargetArmReturn042382EE") as u32, // 042382EE
    sv_core::sym!("PrimKeyedtargetArmReturn042383C2") as u32, // 042383C2
    sv_core::sym!("PrimKeyedtargetArmReturn04238586") as u32, // 04238586
    sv_core::sym!("PrimKeyedtargetArmReturn042388BC") as u32, // 042388BC
    sv_core::sym!("PrimKeyedtargetArmReturn0423896C") as u32, // 0423896C
    sv_core::sym!("PrimKeyedtargetArmReturn04238B3D") as u32, // 04238B3D
    sv_core::sym!("PrimKeyedtargetArmReturn04238C1E") as u32, // 04238C1E
    sv_core::sym!("PrimKeyedtargetArmReturn04238D32") as u32, // 04238D32
    sv_core::sym!("PrimKeyedtargetArmReturn04238F10") as u32, // 04238F10
    sv_core::sym!("PrimKeyedtargetArmReturn04238F56") as u32, // 04238F56
    sv_core::sym!("PrimKeyedtargetArmReturn04238F9A") as u32, // 04238F9A
    sv_core::sym!("PrimKeyedtargetArmReturn042390EF") as u32, // 042390EF
    sv_core::sym!("PrimKeyedtargetArmReturn0423915F") as u32, // 0423915F
    sv_core::sym!("PrimKeyedtargetArmReturn042391C3") as u32, // 042391C3
    sv_core::sym!("PrimKeyedtargetArmReturn04239229") as u32, // 04239229
    sv_core::sym!("PrimKeyedtargetArmReturn04239295") as u32, // 04239295
    sv_core::sym!("PrimKeyedtargetArmReturn042392F8") as u32, // 042392F8
    sv_core::sym!("PrimKeyedtargetArmReturn05307B8B") as u32, // 05307B8B
    sv_core::sym!("ArenaAttachSite798") as u32, // 05307C7B
    sv_core::sym!("ArenaAttachSite802") as u32, // 05307DE7
    sv_core::sym!("PrimKeyedtargetArmReturn05307ED3") as u32, // 05307ED3
    sv_core::sym!("PrimKeyedtargetArmReturn0532D7FA") as u32, // 0532D7FA
    sv_core::sym!("PrimKeyedtargetArmReturn0532D82F") as u32, // 0532D82F
    sv_core::sym!("PrimKeyedtargetArmReturn0532D878") as u32, // 0532D878
    sv_core::sym!("PrimKeyedtargetArmReturn0532D8E5") as u32, // 0532D8E5
    sv_core::sym!("PublishRetailB2B5FinalColorWrapper") as u32, // 0532D971
    sv_core::sym!("Row179PostEffectsRow179PostEffectsSite10") as u32, // 064B0D89
    ];
    v.sort_unstable();
    v
});

/// Outer return words of `0386A650` callers owned by an existing arm (G4 callsites, G5 C20).
static KEY650_ARM_OUTER_RETURNS: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| {
    let mut v = vec![
    ];
    v.sort_unstable();
    v
});

/// `0386BC10` direct callers owned by an existing per-callsite arm.
static BUFFER_ARM_RETURNS: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| {
    let mut v = vec![
    sv_core::sym!("PrimKeyedtargetArmReturn0386EBA0") as u32, // 0386EBA0
    sv_core::sym!("PrimKeyedtargetArmReturn0386EC07") as u32, // 0386EC07
    sv_core::sym!("PrimKeyedtargetArmReturn0386EC70") as u32, // 0386EC70
    sv_core::sym!("PrimKeyedtargetArmReturn0386ECDF") as u32, // 0386ECDF
    sv_core::sym!("Row180ComputeGraphAnchorsAnchor17") as u32, // 03871563
    sv_core::sym!("Row180ComputeGraphAnchorsAnchor19") as u32, // 038715A2
    ];
    v.sort_unstable();
    v
});

/// `01BC6540` direct callers owned by an existing per-callsite arm (members of texfamily
/// `EXISTING_ARM_RETURNS` on this factory, mirrored here so the keyed root does not depend on it).
static ROOT_ARM_RETURNS: std::sync::LazyLock<Vec<u32>> = std::sync::LazyLock::new(|| {
    let mut v = vec![
    sv_core::sym!("PrimTexfamilySite01BC5E6F") as u32, // 01BC5E6F
    sv_core::sym!("PrimTexfamilySite01BC6013") as u32, // 01BC6013
    sv_core::sym!("PrimTexfamilySite0386E991") as u32, // 0386E991
    sv_core::sym!("Row180ScaledTargetsAnchorsSite20") as u32, // 041FFD70
    sv_core::sym!("Row180ScaledTargetsAnchorsSite23") as u32, // 041FFF60
    sv_core::sym!("PrimTexfamilySite04236F8A") as u32, // 04236F8A
    sv_core::sym!("PrimTexfamilySite042371DC") as u32, // 042371DC
    sv_core::sym!("PrimTexfamilySite04237438") as u32, // 04237438
    sv_core::sym!("PrimTexfamilySite042386AF") as u32, // 042386AF
    sv_core::sym!("PrimTexfamilySite0423876C") as u32, // 0423876C
    sv_core::sym!("PrimTexfamilySite042389E9") as u32, // 042389E9
    sv_core::sym!("PrimTexfamilySite04239482") as u32, // 04239482
    sv_core::sym!("PrimTexfamilySite04239519") as u32, // 04239519
    sv_core::sym!("PrimTexfamilySite042395B4") as u32, // 042395B4
    sv_core::sym!("PrimTexfamilySite042397B4") as u32, // 042397B4
    sv_core::sym!("PrimTexfamilySite0423999D") as u32, // 0423999D
    sv_core::sym!("PrimTexfamilySite04239B6C") as u32, // 04239B6C
    sv_core::sym!("PrimTexfamilySite04239C2E") as u32, // 04239C2E
    sv_core::sym!("PrimTexfamilySite04239E0F") as u32, // 04239E0F
    ];
    v.sort_unstable();
    v
});

/// ELF text (`.elf0`) is `0..08F6A000`; installer thunks and host code are outside.
const ELF_TEXT_END: u32 = 0x08F6_A000;

/// Who is behind one primitive call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// Rust/host or installer-thunk return word: an existing owner's own stock call.
    Host,
    /// Title call site owned by an existing arm of another module (ELF return word).
    Arm(u32),
    /// Any other title call site (ELF return word; for `0386A650` the outer one).
    Title(u32),
}

fn listed(table: &[u32], elf: u32) -> bool {
    table.binary_search(&elf).is_ok()
}

/// Route a call by its return word. Only arm precedence and host replays are
/// decided here; admission itself is by the primitive's arguments.
#[doc(hidden)]
pub unsafe fn route(image: usize, entry: u32, ret: usize, rbp: usize) -> Caller {
    let Some(elf) = image
        .checked_add(PE)
        .and_then(|base| ret.checked_sub(base))
        .and_then(|elf| u32::try_from(elf).ok())
        .filter(|&elf| elf < ELF_TEXT_END)
    else {
        return Caller::Host;
    };
    match entry {
        candidate if candidate == texture_entry_site() && elf == *KEY650_RETURN => {
            // 0386A650 pushed RBP; RBP is still its frame at our entry.
            if rbp == 0 || rbp % 8 != 0 {
                return Caller::Title(elf);
            }
            let outer: usize = unsafe { get(rbp, 8) };
            match unsafe { route(image, 0, outer, 0) } {
                Caller::Title(outer) if listed(&KEY650_ARM_OUTER_RETURNS, outer) => Caller::Arm(outer),
                other => other,
            }
        }
        candidate if candidate == texture_entry_site() && listed(&TEXTURE_ARM_RETURNS, elf) => Caller::Arm(elf),
        candidate if candidate == buffer_entry_site() && listed(&BUFFER_ARM_RETURNS, elf) => Caller::Arm(elf),
        candidate if candidate == root_entry_site() && listed(&ROOT_ARM_RETURNS, elf) => Caller::Arm(elf),
        _ => Caller::Title(elf),
    }
}

fn root_entry_site() -> u32 {
    sv_core::sym!("CreateRetailColorTargetBacking") as u32
}

/// Test view of `route`: `Some(elf)` when the call reaches the argument rule.
#[cfg(test)]
pub(crate) unsafe fn title_caller(image: usize, entry: u32, ret: usize, rbp: usize) -> Option<u32> {
    match unsafe { route(image, entry, ret, rbp) } {
        Caller::Title(elf) => Some(elf),
        Caller::Host | Caller::Arm(_) => None,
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
    // At 041FDD03 (key 00550046, flags C8), 009231B9/06333AF6 consume
    // sampled aliases. The tag-2 plane selectors keep their depth/stencil
    // sampled views. The depth attachment itself has no Vulkan storage view.
    if recipe.usage & 0x80 != 0 && recipe.depth() {
        ensure!(
            recipe.usage & !0xc8 == 0 && recipe.dimension == 1 && recipe.depth_or_layers == 1 && recipe.mips == 1,
            "storage depth root outside the proven shape (usage {:#x}, dim {}, layers {}, mips {})",
            recipe.usage, recipe.dimension, recipe.depth_or_layers, recipe.mips
        );
        if recipe.engine_format == 0x76 && recipe.usage == 0xc8 {
            // 036A6DC1 binds B9AAB98 over BF6DFC8 at CS2705 USER2 +0x60.
            // Its conditional stores require seeding the writable scratch
            // image with existing depth. Copy back only the depth aspect.
            usage |= vk::ImageUsageFlags::TRANSFER_SRC;
            features |= vk::FormatFeatureFlags::TRANSFER_SRC;
        }
    } else if recipe.usage & 0x80 != 0 {
        usage |= vk::ImageUsageFlags::STORAGE;
        // r221: an sRGB root written as a console UAV gets its UNORM sibling from the
        // shared table (`vk_formats::storage_sibling`); the image becomes MUTABLE_FORMAT +
        // EXTENDED_USAGE with the format list {root, sibling} (`plan_image`).
        storage_format = Some(match srgb_storage_sibling(recipe.engine_format, format) {
            Some(sibling) => sibling,
            None => {
                features |= vk::FormatFeatureFlags::STORAGE_IMAGE;
                format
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

/// sRGB formats of the shared engine table (`vk_formats::engine_format_to_vk`).
/// Vulkan devices generally do not expose STORAGE_IMAGE on sRGB formats.
fn is_srgb(format: vk::Format) -> bool {
    use vk::Format as F;
    matches!(format, F::R8G8B8A8_SRGB | F::B8G8R8A8_SRGB | F::BC1_RGBA_SRGB_BLOCK
        | F::BC2_SRGB_BLOCK | F::BC3_SRGB_BLOCK | F::BC7_SRGB_BLOCK)
}

/// UNORM storage sibling of an sRGB root, taken from the one shared table
/// (`vk_formats::storage_sibling`, e.g. 0x1D R8G8B8A8_SRGB -> R8G8B8A8_UNORM = 0x1C's row).
/// Only same-class sRGB/UNORM pairs qualify (no second map here).
fn srgb_storage_sibling(code: u8, root: vk::Format) -> Option<vk::Format> {
    use sv_vkcore::vk_formats as f;
    if !is_srgb(root) {
        return None;
    }
    let (sibling, _) = f::storage_sibling(code)?;
    let root_row = f::engine_format_to_vk(code, 0)?;
    // The sibling must itself be a row of the shared table, in the root's class.
    let sibling_row = (0..=u8::MAX)
        .filter_map(|c| f::engine_format_to_vk(c, 0))
        .find(|row| row.format == sibling)?;
    (root_row.format == root && sibling != root && !is_srgb(sibling)
        && f::recipe_view_formats_compatible(root_row, sibling_row))
    .then_some(sibling)
}

/// One view the owner creates. `usage` is chained as `VkImageViewUsageCreateInfo`
/// so a view never inherits image usage its format does not support
/// (Vulkan spec, Image Views: VUID-VkImageViewCreateInfo-usage-02274/02275, pNext-02662).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ViewPlan {
    format: vk::Format,
    usage: vk::ImageUsageFlags,
}

/// Create-info decisions of one keyed image, device queries passed in.
#[derive(Debug, PartialEq, Eq)]
struct ImagePlan {
    flags: vk::ImageCreateFlags,
    /// `VkImageFormatListCreateInfo::pViewFormats` (chained only when `flags` is mutable).
    view_formats: Vec<vk::Format>,
    reinterpret: [vk::Format; 3],
    sampled: ViewPlan,
    storage: Option<ViewPlan>,
    attachment: Option<ViewPlan>,
}

/// `features(f)`: optimal-tiling features; `list_ok(list)`: whether
/// vkGetPhysicalDeviceImageFormatProperties2 accepts the image with
/// MUTABLE_FORMAT | EXTENDED_USAGE and this `VkImageFormatListCreateInfo`.
///
/// Vulkan spec (Resources, Images): with VK_IMAGE_CREATE_EXTENDED_USAGE_BIT a usage
/// bit is valid if it is supported for at least one format a view of the image can
/// have, so STORAGE on an sRGB root is valid when the listed UNORM sibling supports
/// it; VK_IMAGE_CREATE_MUTABLE_FORMAT_BIT + VkImageFormatListCreateInfo restrict view
/// formats to the list (VUID-VkImageViewCreateInfo-pNext-01585).
fn plan_image(
    vkr: &VkRecipe,
    depth: bool,
    features: impl Fn(vk::Format) -> vk::FormatFeatureFlags,
    list_ok: impl Fn(&[vk::Format]) -> bool,
) -> Result<ImagePlan> {
    let mut view_formats = vec![vkr.format];
    let mut reinterpret = [vk::Format::UNDEFINED; 3];
    let mut extra = 0;
    if let Some(sibling) = vkr.storage_format.filter(|f| *f != vkr.format) {
        ensure!(
            features(sibling).contains(vk::FormatFeatureFlags::STORAGE_IMAGE),
            "{sibling:?} storage sibling lacks STORAGE_IMAGE"
        );
        view_formats.push(sibling);
        ensure!(
            list_ok(&view_formats),
            "{:?} usage {:?} with format list {view_formats:?} (MUTABLE_FORMAT|EXTENDED_USAGE) unsupported",
            vkr.format, vkr.usage
        );
        // r221: published so the placement may view this exact image as the sibling
        // (Storage role: `KeyedImageInfo::views_as_storage`).
        reinterpret[extra] = sibling;
        extra += 1;
    }
    for &candidate in sampled_reinterpretations(vkr.format) {
        if depth || extra == reinterpret.len() || !features(candidate).contains(vk::FormatFeatureFlags::SAMPLED_IMAGE) {
            continue;
        }
        // Query with the complete list; an unsupported combination just means the
        // owner does not promise the view (the placement refuses explicitly).
        let mut trial = view_formats.clone();
        trial.push(candidate);
        if list_ok(&trial) {
            view_formats.push(candidate);
            reinterpret[extra] = candidate;
            extra += 1;
        }
    }
    let flags = if view_formats.len() > 1 {
        vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE
    } else {
        vk::ImageCreateFlags::empty()
    };
    let attachment_usage = vkr.usage
        & (vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
    Ok(ImagePlan {
        flags,
        view_formats,
        reinterpret,
        sampled: ViewPlan { format: vkr.format, usage: vk::ImageUsageFlags::SAMPLED },
        storage: vkr.storage_format.map(|format| ViewPlan { format, usage: vk::ImageUsageFlags::STORAGE }),
        attachment: (!attachment_usage.is_empty()).then_some(ViewPlan { format: vkr.format, usage: attachment_usage }),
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
    /// Range of the shared device sub-allocator (r398), returned after the image is destroyed.
    memory: Option<sv_vkcore::vk_memory::MemoryAllocation>,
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
    /// AL2: exact create-info of the image and its published views ([`factory_view_facts`]).
    creation: KeyedViewCreation,
}

/// AL2: the create-info this owner used for one keyed image and its published sampled and
/// attachment views (`create_texture`), so a native consumer can attest them exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyedViewCreation {
    /// `VkImageCreateInfo::imageType` (tiling OPTIMAL, samples 1: fixed by `create_texture`).
    pub image_type: vk::ImageType,
    /// `VkImageViewCreateInfo::viewType` of every published view.
    pub view_type: vk::ImageViewType,
    /// Sampled view: format and `VkImageViewUsageCreateInfo::usage` (mapping
    /// `KeyedImageInfo::sampled_swizzle`, aspect `sampled_aspect`, mips `0..mips`, all layers).
    pub sampled: (vk::Format, vk::ImageUsageFlags),
    /// Attachment view: format, view usage and aspect (identity mapping, mip 0, all layers).
    pub attachment: Option<(vk::Format, vk::ImageUsageFlags, vk::ImageAspectFlags)>,
}

/// AL2: one published keyed image generation with its exact view create-info, its sampled
/// and attachment views and a strong lease (taken under the registry lock).
#[derive(Clone)]
pub struct KeyedViewFacts {
    pub image: vk::Image,
    pub generation: u64,
    pub info: KeyedImageInfo,
    pub creation: KeyedViewCreation,
    pub sampled: vk::ImageView,
    pub attachment: Option<vk::ImageView>,
    pub lease: Arc<dyn Send + Sync>,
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
        }
        drop(self.memory.take());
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
        let plan = plan_image(
            &vkr,
            recipe.depth(),
            |f| instance.get_physical_device_format_properties(physical, f).optimal_tiling_features,
            |list| {
                let mut list = vk::ImageFormatListCreateInfo::default().view_formats(list);
                let info = vk::PhysicalDeviceImageFormatInfo2::default()
                    .format(vkr.format)
                    .ty(vkr.image_type)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vkr.usage)
                    .flags(vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE)
                    .push_next(&mut list);
                let mut out = vk::ImageFormatProperties2::default();
                instance.get_physical_device_image_format_properties2(physical, &info, &mut out).is_ok()
            },
        )?;
        let (flags, view_formats, reinterpret) = (plan.flags, &plan.view_formats, plan.reinterpret);
        let mutable = !flags.is_empty();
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
        let mut list = vk::ImageFormatListCreateInfo::default().view_formats(view_formats);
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
            memory: None,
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
            creation: KeyedViewCreation {
                image_type: vkr.image_type,
                view_type: vkr.view_type,
                sampled: (plan.sampled.format, plan.sampled.usage),
                attachment: plan.attachment.map(|view| (view.format, view.usage, vkr.attachment_aspect)),
            },
        };
        let memory = instance.get_physical_device_memory_properties(physical);
        texture.memory = Some(
            sv_vkcore::vk_memory::allocate_image(
                device,
                &memory,
                texture.image,
                sv_vkcore::vk_memory::ResourceTiling::Optimal,
                |requirements| {
                    memory_type(
                        &memory,
                        requirements.memory_type_bits,
                        vk::MemoryPropertyFlags::DEVICE_LOCAL,
                    )
                },
            )
            .context("allocate keyed image memory")?,
        );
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
            plan.sampled.format,
            vkr.sampled_swizzle,
            vkr.sampled_aspect,
            plan.sampled.usage,
            vkr.mips,
        )?;
        // The published storage view covers mip 0 (all layers); per-mip storage views are the consumer's.
        let storage = match plan.storage {
            Some(view) => Some(make(
                &mut texture,
                view.format,
                vk::ComponentMapping::default(),
                vkr.sampled_aspect,
                view.usage,
                1,
            )?),
            None => None,
        };
        let attachment = match plan.attachment {
            Some(view) => Some(make(
                &mut texture,
                view.format,
                vk::ComponentMapping::default(),
                vkr.attachment_aspect,
                view.usage,
                1,
            )?),
            None => None,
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
    /// Range of the shared device sub-allocator (r398), returned after the buffer is destroyed.
    memory: Option<sv_vkcore::vk_memory::MemoryAllocation>,
    size: vk::DeviceSize,
}

impl Drop for NativeBuffer {
    fn drop(&mut self) {
        unsafe {
            if self.buffer != vk::Buffer::null() {
                self.device.destroy_buffer(self.buffer, None);
            }
        }
        drop(self.memory.take());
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
            memory: None,
            size,
        };
        let memory = instance.get_physical_device_memory_properties(physical);
        native.memory = Some(
            sv_vkcore::vk_memory::allocate_buffer(device, &memory, native.buffer, |requirements| {
                memory_type(
                    &memory,
                    requirements.memory_type_bits,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            })
            .context("allocate keyed buffer memory")?,
        );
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
    /// r221: also holds the UNORM storage sibling of an sRGB writable root.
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

    /// r221: true when the image lists `format` and was created with STORAGE usage
    /// (MUTABLE_FORMAT + EXTENDED_USAGE). The caller must still check the view
    /// format's STORAGE_IMAGE feature and chain `VkImageViewUsageCreateInfo{STORAGE}`
    /// (VUID-VkImageViewCreateInfo-usage-02275).
    pub fn views_as_storage(&self, format: vk::Format) -> bool {
        self.views_as(format) && self.usage.contains(vk::ImageUsageFlags::STORAGE)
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
    /// AL2: view create-info of the published image (`None` only for test fixtures).
    creation: Option<KeyedViewCreation>,
    wrapper: Option<usize>,
    sampled: Option<vk::ImageView>,
    attachment: Option<vk::ImageView>,
    lease: Weak<dyn Send + Sync>,
    caller: u32,
    generation: u64,
    image: vk::Image,
    info: KeyedImageInfo,
}

/// Texture backings this owner published (the handles live in the shared
/// transient registry; this only tracks ownership and generation).
static TEXTURES: Mutex<BTreeMap<(usize, usize), Generation>> = Mutex::new(BTreeMap::new());

/// 0386A690 factory roots carry their own sampled record at backing+60h.
/// The wrapper, handle, sampled view and retained lease must all come from
/// the same publication, including after reuse of a title address.
pub fn sampled_depth_root(title: usize, backing: usize, wrapper: usize, record: usize)
    -> Result<Option<(crate::startup_reader_chokes::NativeBinding, KeyedImageInfo)>>
{
    sampled_root(title, backing, wrapper, record, true, |info| info.format == vk::Format::D16_UNORM)
}

/// B257 samples the depth plane of the 0386B4BA top-down root. B258 samples
/// the smaller R16F target created at 041EAB6E.
pub fn sampled_top_down_root(title: usize, backing: usize, wrapper: usize, record: usize, depth: bool)
    -> Result<Option<(crate::startup_reader_chokes::NativeBinding, KeyedImageInfo)>>
{
    sampled_root(title, backing, wrapper, record, depth, |info| {
        if depth {
            info.key == 0x0044_0024 && info.extent.width == 1024 && info.extent.height == 1024
                && matches!(info.format, vk::Format::D16_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT)
        } else {
            info.key == 0x0044_000C && info.extent.width == 256 && info.extent.height == 256
                && info.format == vk::Format::R16_SFLOAT
        }
    })
}

/// The two frame wrappers selected by CS280. The inline sampled record can
/// carry a null guest descriptor. Resolve its current factory generation.
pub fn sampled_frame_color(title: usize, backing: usize, wrapper: usize, record: usize, index: u32)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    let (key, format) = match index {
        0 => (0x00aa_0028, vk::Format::R8G8B8A8_SRGB), // 0386AE1C
        3 => (0x00bb_0028, vk::Format::R8G8B8A8_UNORM), // 0386AF11
        _ => return Ok(None),
    };
    Ok(sampled_root(title, backing, wrapper, record, false, |i| i.key == key && i.format == format)?
        .map(|(binding, _)| binding))
}

/// A live engine wrapper selected its own primary inline sampled view.
/// Keep the factory generation, aspect and sampled usage checks in sampled_root.
pub fn sampled_wrapper(title: usize, backing: usize, wrapper: usize, record: usize)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    for depth in [false, true] {
        if let Some((view, _)) = sampled_root(title, backing, wrapper, record, depth, |_| true)? {
            return Ok(Some(view));
        }
    }
    Ok(None)
}

/// B95E05A2 comes from the bare 01BC6540 publication at 041FD982.
/// The caller checks the current B9AAB60 wrapper's +8 backing and that
/// backing's +28 record. This leases the primary view, without establishing
/// that the volume's producer has written it.
pub fn sampled_tile_volume(title: usize, backing: usize, record: usize)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    let caller = sv_core::sym!("PrimTexfamilySite041FD982") as u32;
    sampled_tile_root(title, backing, record, caller, 0x0050_0046, vk::Format::R32_UINT, 1, |info, creation| {
        creation.image_type == vk::ImageType::TYPE_3D && creation.view_type == vk::ImageViewType::TYPE_3D
            && info.extent.depth == 13 && info.usage.contains(vk::ImageUsageFlags::STORAGE)
    })
}

/// C07 publishes B427 and the B423 history fallback through 01BC6540.
/// The caller checks the selected wrapper's +8 backing and its +28 record.
/// The lease establishes view identity only, independent of producer completion.
pub fn sampled_tile_history(title: usize, backing: usize, record: usize, previous: bool)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    let (caller, key, format) = if previous {
        (sv_core::sym!("PrimKeyedtargetAddress063018AD") as u32, 0x004a_004a, vk::Format::R32_UINT)
    } else {
        (sv_core::sym!("PrimKeyedtargetAddress062FF19D") as u32, 0x0051_0046, vk::Format::A2B10G10R10_UNORM_PACK32)
    };
    sampled_tile_root(title, backing, record, caller, key, format, 1, |info, creation| {
        creation.image_type == vk::ImageType::TYPE_2D && creation.view_type == vk::ImageViewType::TYPE_2D
            && info.extent.depth == 1
    })
}

/// CS123 B499 reads the primary eight-level cascade mask selected at 00931024.
/// The caller checks wrapper+8 and backing+28. This leases the whole sampled
/// view without establishing which levels have been written.
pub fn sampled_cascade_mask(title: usize, backing: usize, record: usize)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    // The G4 symbol names the E8 instruction. The bare root stores its return VA.
    let caller = sv_core::sym!("G4_keyed_image_R16G16_mip8_site") as u32 + 5;
    sampled_tile_root(title, backing, record, caller, 0x007b_0036, vk::Format::R16G16_UNORM, 8, |info, creation| {
        creation.image_type == vk::ImageType::TYPE_2D && creation.view_type == vk::ImageViewType::TYPE_2D
            && info.extent.depth == 1 && info.usage.contains(vk::ImageUsageFlags::STORAGE)
    })
}

fn sampled_tile_root(
    title: usize, backing: usize, record: usize, caller: u32, key: u32, format: vk::Format, mips: u32,
    matches_shape: impl FnOnce(&KeyedImageInfo, &KeyedViewCreation) -> bool,
) -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    if title == 0 || backing == 0 || backing.checked_add(0x60) != Some(record) {
        return Ok(None);
    }
    let owned = TEXTURES.lock().ok().context("keyed texture registry poisoned")?;
    let Some(g) = owned.get(&(title, backing)) else { return Ok(None) };
    let info = g.info;
    let Some(creation) = g.creation else { return Ok(None) };
    if g.wrapper.is_some() || g.caller != caller || info.caller != caller || info.key != key
        || !matches_shape(&info, &creation)
        || creation.sampled != (format, vk::ImageUsageFlags::SAMPLED)
        || info.format != format || info.sampled_aspect != vk::ImageAspectFlags::COLOR
        || !info.usage.contains(vk::ImageUsageFlags::SAMPLED)
        || info.mips != mips || info.layers != 1
        || info.extent.width == 0 || info.extent.height == 0
    {
        return Ok(None);
    }
    leased_sampled_view(g, || format!(
        "keyed tile root caller={caller:08X} backing={backing:#x} record={record:#x} generation={}", g.generation
    )).map(Some)
}

fn sampled_root(
    title: usize, backing: usize, wrapper: usize, record: usize, depth: bool,
    matches_recipe: impl FnOnce(&KeyedImageInfo) -> bool,
) -> Result<Option<(crate::startup_reader_chokes::NativeBinding, KeyedImageInfo)>>
{
    if title == 0 || backing == 0 || wrapper == 0 || backing.checked_add(0x60) != Some(record) {
        return Ok(None);
    }
    let owned = TEXTURES.lock().ok().context("keyed texture registry poisoned")?;
    let Some(g) = owned.get(&(title, backing)) else { return Ok(None) };
    let info = g.info;
    // TextureRecipe::from_backing admits only single-sample images.
    let (label, attachment, aspect) = if depth {
        ("depth", vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, vk::ImageAspectFlags::DEPTH)
    } else {
        ("colour", vk::ImageUsageFlags::COLOR_ATTACHMENT, vk::ImageAspectFlags::COLOR)
    };
    if g.wrapper != Some(wrapper) || !matches_recipe(&info)
        || !info.usage.contains(vk::ImageUsageFlags::SAMPLED | attachment) || info.sampled_aspect != aspect
        || info.mips != 1 || info.layers != 1 || info.extent.depth != 1
        || info.extent.width == 0 || info.extent.height == 0
    {
        return Ok(None);
    }
    let binding = leased_sampled_view(g, || format!(
        "keyed {label} wrapper={wrapper:#x} backing={backing:#x} generation={}", g.generation
    ))?;
    Ok(Some((binding, info)))
}

fn leased_sampled_view(g: &Generation, identity: impl Fn() -> String)
    -> Result<crate::startup_reader_chokes::NativeBinding>
{
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    let info = g.info;
    ensure!(g.image != vk::Image::null(), "{} missing image", identity());
    let view = g.sampled.filter(|v| *v != vk::ImageView::null())
        .with_context(|| format!("{} missing sampled view", identity()))?;
    let lease = g.lease.upgrade().with_context(|| format!("{} expired", identity()))?;
    Ok(NativeBinding::Image {
        owner: "keyedtarget", role: ImageRole::Sampled, image: g.image, view,
        format: info.format, extent: info.extent, usage: info.usage,
        dimensions: (info.mips, info.layers),
        range: vk::ImageSubresourceRange {
            aspect_mask: info.sampled_aspect, base_mip_level: 0, level_count: info.mips,
            base_array_layer: 0, layer_count: info.layers,
        },
        clear: None, lease,
    })
}

/// 0386AE1C/0386AE3E retain the 0386A690 factory wrapper itself. 011E3B20
/// passes it as an attachment, unlike a sampled alias on the same backing.
pub fn color_attachment(title: usize, backing: usize, wrapper: usize)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    factory_attachment(title, backing, wrapper, false)
}

/// 0644F7F1 selects the keyed depth wrapper from 02F2DEEC. The factory's
/// attachment covers both planes on combined formats, unlike its sampled view.
pub fn depth_attachment(title: usize, backing: usize, wrapper: usize)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    factory_attachment(title, backing, wrapper, true)
}

fn factory_attachment(title: usize, backing: usize, wrapper: usize, depth: bool)
    -> Result<Option<crate::startup_reader_chokes::NativeBinding>>
{
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    let owned = TEXTURES.lock().ok().context("keyed texture registry poisoned")?;
    let Some(g) = owned.get(&(title, backing)) else { return Ok(None) };
    let info = g.info;
    let (label, role, required, aspect) = if depth {
        let aspect = crate::startup_reader_chokes::aspect_of(info.format);
        if !aspect.contains(vk::ImageAspectFlags::DEPTH) {
            return Ok(None);
        }
        ("depth", ImageRole::Depth, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, aspect)
    } else {
        ("colour", ImageRole::Color, vk::ImageUsageFlags::COLOR_ATTACHMENT, vk::ImageAspectFlags::COLOR)
    };
    if g.wrapper != Some(wrapper) || !info.usage.contains(required) {
        return Ok(None);
    }
    let identity = || format!("keyed {label} wrapper={wrapper:#x} backing={backing:#x} generation={}", g.generation);
    ensure!(g.image != vk::Image::null(), "{} missing attachment image", identity());
    let view = g.attachment.filter(|v| *v != vk::ImageView::null())
        .with_context(|| format!("{} missing attachment view", identity()))?;
    let lease = g.lease.upgrade().with_context(|| format!("{} expired", identity()))?;
    Ok(Some(NativeBinding::Image {
        owner: "keyedtarget", role, image: g.image, view,
        format: info.format, extent: info.extent, usage: info.usage,
        dimensions: (info.mips, info.layers),
        range: vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: 0, level_count: 1,
            base_array_layer: 0, layer_count: info.layers,
        },
        clear: None, lease,
    }))
}

/// A packed 0x73 colour attachment (first seen at 041EB2F0) chooses its shared
/// RGBA8 stand-in at allocation. Row 252 must report the *published* image format,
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
        // Argument-derived: the 0x73 colour attachment chose the shared RGBA8
        // stand-in (`create_texture` per-usage fallback), whoever the caller was.
        .is_some_and(|g| g.image == image && g.info.format == vk::Format::R8G8B8A8_UNORM))
}

/// AL2: the published generation of the `0386A690` factory root `(title, backing)` with its
/// engine wrapper, with the exact create-info of its image and views and a strong lease, for
/// owner attestations of native consumers. `None`: no native image for this backing, another
/// wrapper, an expired lease or a generation published without create-info.
pub fn factory_view_facts(title: usize, backing: usize, wrapper: usize) -> Result<Option<KeyedViewFacts>> {
    let owned = TEXTURES.lock().ok().context("keyed texture registry poisoned")?;
    let Some(g) = owned.get(&(title, backing)) else { return Ok(None) };
    if g.wrapper != Some(wrapper) || g.image == vk::Image::null() {
        return Ok(None);
    }
    let (Some(creation), Some(sampled), Some(lease)) = (g.creation, g.sampled, g.lease.upgrade()) else {
        return Ok(None);
    };
    Ok(Some(KeyedViewFacts {
        image: g.image,
        generation: g.generation,
        info: g.info,
        creation,
        sampled,
        attachment: g.attachment.filter(|v| *v != vk::ImageView::null()),
        lease,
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
    publish_backing(image, caller, call.key, call.prior, desc, backing, Some(wrapper), hooks, retire_texture)?;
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
fn publish_backing(image: usize, caller: u32, key: u32, prior: usize, desc: [u8; 14], backing: usize, wrapper: Option<usize>, hooks: &KeyedHooks, retire_texture: fn(usize, usize) -> Result<()>) -> Result<()> {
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
    // The title can recycle a wrapper before its old backing is retired.
    // Revoke only its wrapper association, leaving the backing owner intact.
    if let Some(record) = wrapper {
        for ((title, _), old) in owned.range_mut((image, 0)..=(image, usize::MAX)) {
            if *title == image && old.wrapper == Some(record) {
                old.wrapper = None;
            }
        }
    }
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
    let (handle, views, creation) = (texture.image, texture.handles, texture.creation);
    let info = KeyedImageInfo {
        format: texture.format, usage: texture.image_usage, extent: texture.extent,
        layers: texture.layers, mips: texture.mips,
        reinterpret_formats: texture.reinterpret_formats,
        caller, key,
        sampled_swizzle: texture.sampled_swizzle,
        sampled_aspect: texture.sampled_aspect,
    };
    let lease: Arc<dyn Send + Sync> = Arc::new(texture);
    let weak = Arc::downgrade(&lease);
    // r306: a keyed transient texture never receives initial data; queue its first
    // initialisation (zero: the stock transient has no creation clear) for the next frame begin.
    register_fresh_keyed(image, &recipe, &info, handle, &lease);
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
        Generation { caller, generation, image: handle, info, wrapper, sampled: views.sampled,
            attachment: views.attachment, lease: weak, creation: Some(creation) },
    );
    Ok(())
}

/// r306: creation-time registration of a keyed texture in the shared pending first-init queue
/// (`startup_reader_chokes::register_fresh_target`). Every keyed image has TRANSFER_DST
/// (`vk_recipe`). A registration failure is logged once; creation continues.
fn register_fresh_keyed(image: usize, recipe: &TextureRecipe, info: &KeyedImageInfo, handle: vk::Image, lease: &Arc<dyn Send + Sync>) {
    let aspect = match info.format {
        vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT => {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        }
        vk::Format::D16_UNORM | vk::Format::D32_SFLOAT | vk::Format::X8_D24_UNORM_PACK32 => vk::ImageAspectFlags::DEPTH,
        _ => vk::ImageAspectFlags::COLOR,
    };
    let target = crate::startup_reader_chokes::FreshTarget {
        owner: "keyedtarget",
        image_base: image,
        image: handle,
        image_type: if recipe.dimension == 3 { vk::ImageType::TYPE_3D } else { vk::ImageType::TYPE_2D },
        format: info.format,
        extent: info.extent,
        range: vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: 0,
            level_count: info.mips,
            base_array_layer: 0,
            layer_count: info.layers,
        },
        usage: info.usage,
        clear: None,
    };
    if let Err(error) = crate::startup_reader_chokes::register_fresh_target(target, lease) {
        sv_core::startup_guard_log::observe_once("keyedtarget fresh target registration", vk::Handle::as_raw(handle), || {
            format!("keyed image {handle:?} {:?}: first-init registration failed: {error:#}", info.format)
        });
    }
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
/// anything else stops (UD2) before any guest state changes (only for a call
/// that is not one of the two hooked entries: a broken installer contract).
///
/// Every title caller with a nonzero key takes the trampoline; the native half
/// is added when the description can be served, otherwise the stock record
/// stays alone and the shape is logged once. Stock results reach the caller.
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
    let caller = match unsafe { route(image, entry, reg(spill::RET) as usize, rbp) } {
        // An existing arm publishes for this exact call, or a host owner replays stock.
        Caller::Host | Caller::Arm(_) => return STOCK,
        Caller::Title(caller) => caller,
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
                let result = std::panic::catch_unwind(|| publish_texture(image, caller, &call, wrapper, hooks, retire_texture));
                let desc = unsafe { get::<[u8; 14]>(call.desc, 0) };
                // Log only: the stock backing's usage word (`+0x0E`) when the wrapper carries one.
                let usage = Some(wrapper)
                    .filter(|w| w % 8 == 0)
                    .map(|w| unsafe { get::<usize>(w, 8) })
                    .filter(|&b| b != 0 && b % 8 == 0)
                    .map(|b| unsafe { get::<u16>(b, 0x0e) });
                report("texture", caller, shape_key(&desc, usage.unwrap_or(0)), result, || {
                    format!("key={key:#010x} prior={:#x} desc={desc:02x?} backing_usage={usage:#x?} flags={:#x}", call.prior, stack(0))
                });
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
                let result = std::panic::catch_unwind(|| publish_buffer(image, caller, &call, backing));
                let shape = (u64::from(call.count) << 32) ^ (u64::from(call.stride & 0xfff) << 16)
                    ^ (u64::from(call.format) << 8) ^ u64::from(call.usage & 0xff);
                report("buffer", caller, shape, result, || {
                    format!("key={key:#010x} count={} stride={:#x} format={:#x} usage={:#x} prior={:#x}",
                        call.count, call.stride, call.format, call.usage, call.prior)
                });
            }
            backing
        }
    };
    unsafe { ((spill + spill::RAX) as *mut u64).write_unaligned(result as u64) };
    DONE
}

/// Arguments the native half cannot serve keep the stock record alone (the
/// planner drain coverage check then names the backing). Logged once per shape,
/// with the caller's ELF return word for the log only.
fn report(what: &'static str, caller: u32, shape: u64, result: std::thread::Result<Result<()>>, args: impl FnOnce() -> String) {
    let error = match result {
        Ok(Ok(())) => return,
        Ok(Err(error)) => format!("{error:#}"),
        Err(_) => "panicked".to_string(),
    };
    let site = match what {
        "texture" => "keyedtarget_texture_left_stock",
        "buffer" => "keyedtarget_buffer_left_stock",
        _ => "keyedtarget_root_left_stock",
    };
    sv_core::startup_guard_log::observe_once(site, shape, || {
        format!("{what} caller={caller:08X} {} -> stock record only: {error}", args())
    });
}

/// One log line per description shape (format, dimension, samples, mips,
/// extent, layers, usage), not per caller.
fn shape_key(desc: &[u8; 14], usage: u16) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for byte in desc.iter().copied().chain(usage.to_le_bytes()) {
        h = (h ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    h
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
/// Every title caller is served by the description (`publish_backing`); only
/// callers owned by an existing per-callsite arm (`ROOT_ARM_RETURNS`, phase-2
/// debt) and host/thunk return words keep their own publication, so no backing
/// is published twice.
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
    let caller = match unsafe { route(image, root_entry_site(), ret, 0) } {
        Caller::Host | Caller::Arm(_) => return STOCK,
        Caller::Title(caller) => caller,
    };
    let backing = unsafe { get::<u64>(spill, spill::RAX) } as usize;
    let key = unsafe { node_key(backing) };
    let result = std::panic::catch_unwind(|| -> Result<()> {
        let key = key?;
        let desc = unsafe { get::<[u8; 14]>(backing, 0x38) };
        publish_backing(image, caller, key, prior, desc, backing, None, hooks, retire_texture)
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
    let desc = if backing != 0 && backing % 8 == 0 { unsafe { get::<[u8; 14]>(backing, 0x38) } } else { [0; 14] };
    let usage = if backing != 0 && backing % 8 == 0 { unsafe { get::<u16>(backing, 0x0e) } } else { 0 };
    report("root texture", caller, shape_key(&desc, usage), result, || {
        format!("backing={backing:#x} prior={prior:#x} desc={desc:02x?} usage={usage:#x}")
    });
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
        assert_eq!((&*RAW_VIEWS as &[(u32, u32, u32, u32, u32, u32)]).len(), 9);
        for &(view, producer, key, stride, _, over) in (&*RAW_VIEWS as &[(u32, u32, u32, u32, u32, u32)]) {
            assert!(view > producer && view - producer < 0x40, "{view:08X}");
            let ret = image + PE + producer as usize;
            assert_eq!(unsafe { title_caller(image, buffer_entry_site(), ret, 0) }, Some(producer), "{producer:08X}");
            assert!(stride != 0 && (over == 0x2d || over == 0xff), "{view:08X}");
            assert!(key == 0 || key & 0xffff <= key >> 16, "{view:08X}");
        }
        for &producer in (&*TEXTURE_PRODUCERS as &[u32]) {
            let ret = image + PE + producer as usize;
            assert_eq!(unsafe { title_caller(image, texture_entry_site(), ret, 0) }, Some(producer), "{producer:08X}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depth_generation(wrapper: usize, lease: &Arc<dyn Send + Sync>) -> Generation {
        use ash::vk::Handle;
        Generation {
            creation: None,
            caller: 0x02F2_DC18, generation: 1, image: vk::Image::from_raw(201),
            wrapper: Some(wrapper), sampled: Some(vk::ImageView::from_raw(202)),
            attachment: Some(vk::ImageView::from_raw(203)), lease: Arc::downgrade(lease),
            info: KeyedImageInfo {
                format: vk::Format::D16_UNORM,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                extent: vk::Extent3D { width: 1024, height: 512, depth: 1 },
                layers: 1, mips: 1, reinterpret_formats: [vk::Format::UNDEFINED; 3],
                caller: 0x02F2_DC18, key: 0x0082_0036, sampled_swizzle: Default::default(),
                sampled_aspect: vk::ImageAspectFlags::DEPTH,
            },
        }
    }

    #[test]
    fn cascade_mask_retains_all_eight_levels_of_the_live_bare_root() -> Result<()> {
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let (title, backing) = (0xff01_01bc_74b5, 0xff02_01bc_74b5);
        let record = backing + 0x60;
        let caller = sv_core::sym!("PrimTexfamilySite01BC74B5") as u32;
        assert_eq!(unsafe { route(title, root_entry_site(), title + PE + caller as usize, 0) },
            Caller::Title(caller));
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let mut g = depth_generation(0, &lease);
        g.caller = caller;
        g.wrapper = None;
        g.attachment = None;
        g.info = KeyedImageInfo {
            caller, key: 0x007b_0036, format: vk::Format::R16G16_UNORM, mips: 8,
            sampled_aspect: vk::ImageAspectFlags::COLOR,
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE, ..g.info
        };
        g.creation = Some(KeyedViewCreation {
            image_type: vk::ImageType::TYPE_2D, view_type: vk::ImageViewType::TYPE_2D,
            sampled: (g.info.format, vk::ImageUsageFlags::SAMPLED), attachment: None,
        });
        let lookup = || sampled_cascade_mask(title, backing, record);
        let wrong: &[fn(&mut Generation)] = &[
            |g| g.wrapper = Some(0x1234),
            |g| g.caller -= 5,
            |g| g.info.caller -= 5,
            |g| g.info.key += 1,
            |g| g.info.mips = 1,
            |g| g.info.mips = 9,
            |g| g.info.layers = 2,
            |g| g.info.extent.depth = 2,
            |g| g.info.format = vk::Format::R16G16_UINT,
            |g| g.info.sampled_aspect = vk::ImageAspectFlags::DEPTH,
            |g| g.info.usage = vk::ImageUsageFlags::SAMPLED,
            |g| g.info.usage = vk::ImageUsageFlags::STORAGE,
            |g| g.creation.as_mut().unwrap().view_type = vk::ImageViewType::TYPE_2D_ARRAY,
            |g| g.creation.as_mut().unwrap().image_type = vk::ImageType::TYPE_3D,
        ];
        for (i, change) in wrong.iter().enumerate() {
            let mut other = Generation { lease: g.lease.clone(), ..g };
            change(&mut other);
            TEXTURES.lock().unwrap().insert((title, backing), other);
            assert!(lookup()?.is_none(), "accepted case {i}");
        }
        let expected = (g.image, g.sampled.unwrap());
        TEXTURES.lock().unwrap().insert((title, backing), g);
        assert!(sampled_cascade_mask(title, backing, record + 8)?.is_none());
        assert!(sampled_cascade_mask(title + 1, backing, record)?.is_none());
        let Some(NativeBinding::Image { image, view, role: ImageRole::Sampled,
            format: vk::Format::R16G16_UNORM, dimensions, range, lease: retained, .. }) = lookup()?
        else { panic!("missing cascade mask") };
        assert_eq!((image, view), expected);
        assert_eq!(dimensions, (8, 1));
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::COLOR);
        assert_eq!((range.base_mip_level, range.level_count, range.base_array_layer, range.layer_count), (0, 8, 0, 1));
        assert!(Arc::ptr_eq(&lease, &retained));
        drop(lease);
        assert!(weak.upgrade().is_some());
        drop(retained);
        assert!(lookup().unwrap_err().to_string().contains("expired"));
        retire(title, backing, |_, _| Ok(()))?;
        assert!(lookup()?.is_none());
        Ok(())
    }

    #[test]
    fn tile_history_leases_only_the_selected_c07_primary_view() -> Result<()> {
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let (title, backing) = (0xff01_062f_f19d, 0xff02_062f_f19d);
        let record = backing + 0x60;
        for (previous, caller, key, format) in [
            (false, 0x062f_f19d, 0x0051_0046, vk::Format::A2B10G10R10_UNORM_PACK32),
            (true, 0x0630_18ad, 0x004a_004a, vk::Format::R32_UINT),
        ] {
            assert_eq!(unsafe { route(title, root_entry_site(), title + PE + caller as usize, 0) },
                Caller::Title(caller));
            let lease: Arc<dyn Send + Sync> = Arc::new(());
            let weak = Arc::downgrade(&lease);
            let mut g = depth_generation(0, &lease);
            g.caller = caller;
            g.wrapper = None;
            g.attachment = None;
            g.info = KeyedImageInfo {
                caller, key, format, sampled_aspect: vk::ImageAspectFlags::COLOR,
                usage: vk::ImageUsageFlags::SAMPLED, ..g.info
            };
            g.creation = Some(KeyedViewCreation {
                image_type: vk::ImageType::TYPE_2D, view_type: vk::ImageViewType::TYPE_2D,
                sampled: (format, vk::ImageUsageFlags::SAMPLED), attachment: None,
            });
            let lookup = || sampled_tile_history(title, backing, record, previous);
            let wrong: &[fn(&mut Generation)] = &[
                |g| g.caller += 1,
                |g| g.info.caller += 1,
                |g| g.info.key += 1,
                |g| g.info.format = vk::Format::R32_SFLOAT,
                |g| g.creation.as_mut().unwrap().sampled.0 = vk::Format::R32_SFLOAT,
                |g| g.creation.as_mut().unwrap().image_type = vk::ImageType::TYPE_3D,
                |g| g.creation.as_mut().unwrap().view_type = vk::ImageViewType::TYPE_2D_ARRAY,
                |g| g.info.extent.depth = 13,
                |g| g.info.mips = 2,
                |g| g.info.layers = 2,
                |g| g.info.sampled_aspect = vk::ImageAspectFlags::DEPTH,
                |g| g.info.usage = vk::ImageUsageFlags::STORAGE,
                |g| g.wrapper = Some(0x1234),
            ];
            for (i, change) in wrong.iter().enumerate() {
                let mut other = Generation { lease: g.lease.clone(), ..g };
                change(&mut other);
                TEXTURES.lock().unwrap().insert((title, backing), other);
                assert!(lookup()?.is_none(), "accepted case {i} previous={previous}");
            }
            let expected = (g.image, g.sampled.unwrap());
            TEXTURES.lock().unwrap().insert((title, backing), g);
            assert!(sampled_tile_history(title, backing, record, !previous)?.is_none());
            assert!(sampled_tile_history(title, backing, record + 8, previous)?.is_none());
            assert!(sampled_tile_volume(title, backing, record)?.is_none());
            let Some(NativeBinding::Image { image, view, role: ImageRole::Sampled,
                format: actual, dimensions, range, lease: retained, .. }) = lookup()?
            else { panic!("missing C07 primary view") };
            assert_eq!((image, view), expected);
            assert_eq!(actual, format);
            assert_eq!(dimensions, (1, 1));
            assert_eq!(range.aspect_mask, vk::ImageAspectFlags::COLOR);
            assert!(Arc::ptr_eq(&lease, &retained));
            drop(lease);
            retire(title, backing, |_, _| Ok(()))?;
            assert!(lookup()?.is_none());
            assert!(weak.upgrade().is_some());
            drop(retained);
            assert!(weak.upgrade().is_none());
        }
        Ok(())
    }

    fn tile_volume_generation(lease: &Arc<dyn Send + Sync>) -> Generation {
        let mut g = depth_generation(0, lease);
        g.caller = 0x041f_d982;
        g.wrapper = None;
        g.attachment = None;
        g.creation = Some(KeyedViewCreation {
            image_type: vk::ImageType::TYPE_3D,
            view_type: vk::ImageViewType::TYPE_3D,
            sampled: (vk::Format::R32_UINT, vk::ImageUsageFlags::SAMPLED),
            attachment: None,
        });
        g.info = KeyedImageInfo {
            caller: g.caller, key: 0x0050_0046, format: vk::Format::R32_UINT,
            extent: vk::Extent3D { width: 80, height: 45, depth: 13 },
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_DST,
            sampled_aspect: vk::ImageAspectFlags::COLOR,
            ..g.info
        };
        g
    }

    #[test]
    fn tile_volume_routes_to_bare_root_and_leases_its_sampled_view() -> Result<()> {
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let (title, backing) = (0xff01_041f_d982, 0xff02_041f_d982);
        assert_eq!(
            unsafe { route(title, root_entry_site(), title + PE + 0x041f_d982, 0) },
            Caller::Title(0x041f_d982)
        );
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let g = tile_volume_generation(&lease);
        let (expected_image, expected_view) = (g.image, g.sampled.unwrap());
        TEXTURES.lock().unwrap().insert((title, backing), g);
        let lookup = || sampled_tile_volume(title, backing, backing + 0x60);
        assert!(sampled_tile_volume(title, backing, backing + 0x68)?.is_none());
        assert!(sampled_tile_volume(title + 1, backing, backing + 0x60)?.is_none());
        assert!(sampled_wrapper(title, backing, 0x1234, backing + 0x60)?.is_none());
        let Some(NativeBinding::Image { image, view, role: ImageRole::Sampled,
            format: vk::Format::R32_UINT, extent, range, dimensions, lease: retained, .. }) = lookup()?
        else { panic!("missing tile volume") };
        assert_eq!((image, view), (expected_image, expected_view));
        assert_eq!((extent.width, extent.height, extent.depth), (80, 45, 13));
        assert_eq!(dimensions, (1, 1));
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::COLOR);
        assert_eq!((range.base_mip_level, range.level_count, range.base_array_layer, range.layer_count), (0, 1, 0, 1));
        assert!(Arc::ptr_eq(&lease, &retained));
        drop(lease);
        retire(title, backing, |_, _| Ok(()))?;
        assert!(lookup()?.is_none());
        assert!(weak.upgrade().is_some());
        drop(retained);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn tile_volume_rejects_other_recipes_and_broken_publications() -> Result<()> {
        let (title, backing) = (0xff03_041f_d982, 0xff04_041f_d982);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let check = |change: fn(&mut Generation)| {
            let mut g = tile_volume_generation(&lease);
            change(&mut g);
            TEXTURES.lock().unwrap().insert((title, backing), g);
            let result = sampled_tile_volume(title, backing, backing + 0x60);
            TEXTURES.lock().unwrap().remove(&(title, backing));
            result
        };
        let wrong: &[fn(&mut Generation)] = &[
            |g| g.wrapper = Some(0x1234),
            |g| g.caller += 1,
            |g| g.info.caller += 1,
            |g| g.info.key += 1,
            |g| g.creation = None,
            |g| g.creation.as_mut().unwrap().image_type = vk::ImageType::TYPE_2D,
            |g| g.creation.as_mut().unwrap().view_type = vk::ImageViewType::TYPE_2D_ARRAY,
            |g| g.creation.as_mut().unwrap().sampled.0 = vk::Format::R32_SFLOAT,
            |g| g.creation.as_mut().unwrap().sampled.1 = vk::ImageUsageFlags::STORAGE,
            |g| g.info.format = vk::Format::R32_SFLOAT,
            |g| g.info.sampled_aspect = vk::ImageAspectFlags::DEPTH,
            |g| g.info.usage = vk::ImageUsageFlags::STORAGE,
            |g| g.info.usage = vk::ImageUsageFlags::SAMPLED,
            |g| g.info.extent.width = 0,
            |g| g.info.extent.height = 0,
            |g| g.info.extent.depth = 1,
            |g| g.info.layers = 13,
            |g| g.info.mips = 2,
        ];
        for (i, &change) in wrong.iter().enumerate() {
            assert!(check(change)?.is_none(), "accepted case {i}");
        }
        assert!(check(|g| g.image = vk::Image::null()).is_err());
        assert!(check(|g| g.sampled = None).is_err());
        assert!(check(|g| g.sampled = Some(vk::ImageView::null())).is_err());
        assert!(check(|g| g.lease = Arc::downgrade(&(Arc::new(()) as Arc<dyn Send + Sync>))).is_err());
        Ok(())
    }

    #[test]
    fn keyed_depth_attachment_keeps_the_factory_view_alive() -> Result<()> {
        use ash::vk::Handle;
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let (title, backing, wrapper) = (0xff01_0000_0036, 0xff02_0000_0036, 0xff03_0000_0036);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let mut generation = depth_generation(wrapper, &lease);
        generation.info.key = 0x0045_0036;
        TEXTURES.lock().unwrap().insert((title, backing), generation);
        let lookup = || depth_attachment(title, backing, wrapper);
        assert!(depth_attachment(title, backing, wrapper + 8)?.is_none());
        assert!(depth_attachment(title + 1, backing, wrapper)?.is_none());
        assert!(depth_attachment(title, backing + 1, wrapper)?.is_none());
        assert!(color_attachment(title, backing, wrapper)?.is_none());
        let Some(NativeBinding::Image { role: ImageRole::Depth, image, view, format, range,
            lease: retained, clear: None, .. }) = lookup()? else { panic!("missing keyed depth attachment") };
        assert_eq!(image, vk::Image::from_raw(201));
        assert_eq!(view, vk::ImageView::from_raw(203));
        assert_eq!(format, vk::Format::D16_UNORM);
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!((range.base_mip_level, range.level_count), (0, 1));
        assert_eq!((range.base_array_layer, range.layer_count), (0, 1));
        assert!(Arc::ptr_eq(&lease, &retained));
        drop(lease);
        retire(title, backing, |_, _| Ok(()))?;
        assert!(lookup()?.is_none());
        assert!(weak.upgrade().is_some());
        drop(retained);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn keyed_depth_attachment_validates_aspect_usage_and_generation() -> Result<()> {
        use crate::startup_reader_chokes::NativeBinding;
        let (title, backing, wrapper) = (0xff01_0000_0037, 0xff02_0000_0037, 0xff03_0000_0037);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let key = (title, backing);
        let publish = |change: fn(&mut Generation)| {
            let mut generation = depth_generation(wrapper, &lease);
            change(&mut generation);
            TEXTURES.lock().unwrap().insert(key, generation);
        };
        let lookup = || depth_attachment(title, backing, wrapper);
        publish(|g| {
            g.info.format = vk::Format::D32_SFLOAT_S8_UINT;
            g.info.layers = 2;
            g.info.mips = 3;
            g.sampled = None;
        });
        {
            let Some(NativeBinding::Image { range, dimensions, .. }) = lookup()? else { panic!("missing combined attachment") };
            assert_eq!(range.aspect_mask, vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
            assert_eq!(dimensions, (3, 2));
            assert_eq!((range.level_count, range.layer_count), (1, 2));
        }
        publish(|g| g.info.usage = vk::ImageUsageFlags::SAMPLED);
        assert!(lookup()?.is_none());
        publish(|g| g.info.format = vk::Format::R16_UNORM);
        assert!(lookup()?.is_none());
        publish(|g| g.attachment = None);
        assert!(lookup().is_err());
        publish(|g| g.attachment = Some(vk::ImageView::null()));
        assert!(lookup().is_err());
        publish(|g| g.image = vk::Image::null());
        assert!(lookup().is_err());
        publish(|_| {});
        drop(lease);
        assert!(lookup().is_err());
        TEXTURES.lock().unwrap().remove(&key);
        Ok(())
    }

    #[test]
    fn keyed_sampled_depth_retains_sampled_generation_through_retirement() -> Result<()> {
        use ash::vk::Handle;
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let (title, backing, wrapper) = (0xff01_0000_0002, 0xff02_0000_0002, 0xff03_0000_0002);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let weak = Arc::downgrade(&lease);
        TEXTURES.lock().unwrap().insert((title, backing), depth_generation(wrapper, &lease));
        let lookup = || sampled_depth_root(title, backing, wrapper, backing + 0x60);
        let Some((NativeBinding::Image {
            owner: "keyedtarget", role: ImageRole::Sampled, image, view, format, extent, usage,
            dimensions, range, clear: None, lease: retained,
        }, info)) = lookup()? else { panic!("missing keyed sampled depth") };
        assert_eq!(image, vk::Image::from_raw(201));
        assert_eq!(view, vk::ImageView::from_raw(202));
        assert_eq!(info.key, 0x0082_0036);
        assert_eq!((format, extent, usage), (info.format, info.extent, info.usage));
        assert_eq!(dimensions, (1, 1));
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!((range.base_mip_level, range.level_count), (0, 1));
        assert_eq!((range.base_array_layer, range.layer_count), (0, 1));
        assert!(Arc::ptr_eq(&lease, &retained));
        drop(lease);
        retire(title, backing, |_, _| Ok(()))?;
        assert!(lookup()?.is_none());
        assert!(weak.upgrade().is_some());
        drop(retained);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn keyed_sampled_depth_requires_matching_root_and_compatible_image() -> Result<()> {
        let (title, backing, wrapper) = (0xff01_0000_0003, 0xff02_0000_0003, 0xff03_0000_0003);
        let record = backing + 0x60;
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let key = (title, backing);
        let publish = |change: fn(&mut Generation)| {
            let mut generation = depth_generation(wrapper, &lease);
            change(&mut generation);
            TEXTURES.lock().unwrap().insert(key, generation);
        };
        let lookup = || sampled_depth_root(title, backing, wrapper, record);
        publish(|_| {});
        assert!(sampled_depth_root(title + 1, backing, wrapper, record)?.is_none());
        assert!(sampled_depth_root(title, backing + 1, wrapper, record + 1)?.is_none());
        assert!(sampled_depth_root(title, backing, wrapper + 1, record)?.is_none());
        assert!(sampled_depth_root(title, backing, wrapper, record + 1)?.is_none());
        assert!(sampled_depth_root(title, usize::MAX, wrapper, 0x5f)?.is_none());
        let mismatches: &[fn(&mut Generation)] = &[
            |g| g.wrapper = None,
            |g| g.info.format = vk::Format::D32_SFLOAT,
            |g| g.info.sampled_aspect |= vk::ImageAspectFlags::STENCIL,
            |g| g.info.usage = vk::ImageUsageFlags::SAMPLED,
            |g| g.info.usage = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            |g| g.info.layers = 2,
            |g| g.info.mips = 2,
            |g| g.info.extent.depth = 2,
            |g| g.info.extent.width = 0,
            |g| g.info.extent.height = 0,
        ];
        for &change in mismatches {
            publish(change);
            assert!(lookup()?.is_none());
        }
        publish(|g| g.sampled = None);
        assert!(lookup().is_err());
        publish(|g| g.sampled = Some(vk::ImageView::null()));
        assert!(lookup().is_err());
        publish(|g| g.image = vk::Image::null());
        assert!(lookup().is_err());
        publish(|_| {});
        drop(lease);
        assert!(lookup().is_err());
        TEXTURES.lock().unwrap().remove(&key);
        Ok(())
    }

    #[test]
    fn keyed_frame_color_checks_wrapper_slot_and_generation() -> Result<()> {
        let (title, backing, wrapper) = (0xff01_0000_0082, 0xff02_0000_0082, 0xff03_0000_0082);
        for (index, key, format) in [(0, 0x00aa_0028, vk::Format::R8G8B8A8_SRGB),
                                     (3, 0x00bb_0028, vk::Format::R8G8B8A8_UNORM)] {
            let lease: Arc<dyn Send + Sync> = Arc::new(());
            let mut generation = depth_generation(wrapper, &lease);
            generation.info = KeyedImageInfo {
                key, format, sampled_aspect: vk::ImageAspectFlags::COLOR,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
                ..generation.info
            };
            TEXTURES.lock().unwrap().insert((title, backing), generation);
            let get = |w, i| sampled_frame_color(title, backing, w, backing + 0x60, i);
            assert!(get(wrapper, index)?.is_some());
            assert!(sampled_wrapper(title, backing, wrapper, backing + 0x60)?.is_some());
            assert!(sampled_wrapper(title, backing, wrapper + 1, backing + 0x60)?.is_none());
            assert!(sampled_wrapper(title, backing, wrapper, backing + 0x68)?.is_none());
            assert!(get(wrapper, 3 - index)?.is_none());
            assert!(get(wrapper + 1, index)?.is_none());
            TEXTURES.lock().unwrap().remove(&(title, backing));
            assert!(get(wrapper, index)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn keyed_top_down_roots_select_the_sampled_generation_and_plane() -> Result<()> {
        use ash::vk::Handle;
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let (title, backing, wrapper) = (0xff01_0000_0004, 0xff02_0000_0004, 0xff03_0000_0004);
        let record = backing + 0x60;
        let lookup = |depth| sampled_top_down_root(title, backing, wrapper, record, depth);
        for (depth, format) in [
            (true, vk::Format::D16_UNORM_S8_UINT),
            (true, vk::Format::D32_SFLOAT_S8_UINT),
            (false, vk::Format::R16_SFLOAT),
        ] {
            let lease: Arc<dyn Send + Sync> = Arc::new(());
            let mut generation = depth_generation(wrapper, &lease);
            let (key, size, aspect, usage) = if depth {
                (0x0044_0024, 1024, vk::ImageAspectFlags::DEPTH, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            } else {
                (0x0044_000C, 256, vk::ImageAspectFlags::COLOR, vk::ImageUsageFlags::COLOR_ATTACHMENT)
            };
            let extent = vk::Extent3D { width: size, height: size, depth: 1 };
            generation.info = KeyedImageInfo {
                key, format, extent, sampled_aspect: aspect, usage: vk::ImageUsageFlags::SAMPLED | usage,
                ..generation.info
            };
            TEXTURES.lock().unwrap().insert((title, backing), generation);
            let Some((NativeBinding::Image {
                role: ImageRole::Sampled, view, range, lease: retained, ..
            }, info)) = lookup(depth)? else { panic!("missing top-down sampled root {format:?}") };
            assert_eq!((info.key, info.format, info.extent), (key, format, extent));
            assert_eq!(view, vk::ImageView::from_raw(202));
            assert_eq!(range.aspect_mask, aspect);
            assert!(Arc::ptr_eq(&lease, &retained));
            assert!(lookup(!depth)?.is_none());
            assert!(sampled_depth_root(title, backing, wrapper, record)?.is_none());
            assert!(sampled_top_down_root(title, backing, wrapper + 1, record, depth)?.is_none());
            assert!(sampled_top_down_root(title, backing, wrapper, record + 1, depth)?.is_none());

            let mismatches: &[fn(&mut KeyedImageInfo)] = &[
                |i| i.key ^= 1,
                |i| i.format = vk::Format::D16_UNORM,
                |i| i.extent.width /= 2,
                |i| i.extent.height /= 2,
                |i| i.sampled_aspect |= vk::ImageAspectFlags::STENCIL,
                |i| i.usage = vk::ImageUsageFlags::SAMPLED,
                |i| i.usage &= !vk::ImageUsageFlags::SAMPLED,
                |i| i.layers = 2,
                |i| i.mips = 2,
            ];
            for change in mismatches {
                let mut changed = info;
                change(&mut changed);
                TEXTURES.lock().unwrap().get_mut(&(title, backing)).unwrap().info = changed;
                assert!(lookup(depth)?.is_none());
            }
            TEXTURES.lock().unwrap().remove(&(title, backing));
        }
        Ok(())
    }

    #[test]
    fn keyed_color_attachment_requires_live_factory_pair() -> Result<()> {
        use ash::vk::Handle;
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        let title = 0xff01_0000_0001;
        let backing = 0xff02_0000_0001;
        let wrapper = 0xff03_0000_0001;
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let view = vk::ImageView::from_raw(101);
        let mut generation = Generation {
            creation: None,
            caller: 0, generation: 1, image: vk::Image::from_raw(100),
            wrapper: None, sampled: None, attachment: Some(view), lease: weak.clone(),
            info: KeyedImageInfo {
                format: vk::Format::R8G8B8A8_UNORM, usage: vk::ImageUsageFlags::COLOR_ATTACHMENT,
                extent: vk::Extent3D { width: 48, height: 24, depth: 1 },
                layers: 2, mips: 3, reinterpret_formats: [vk::Format::UNDEFINED; 3],
                caller: 0, key: 1, sampled_swizzle: Default::default(),
                sampled_aspect: vk::ImageAspectFlags::COLOR,
            },
        };
        let key = (title, backing);
        let lookup = || color_attachment(title, backing, wrapper);
        TEXTURES.lock().unwrap().insert(key, generation);
        assert!(lookup()?.is_none()); // bare 01BC6540 root
        generation = TEXTURES.lock().unwrap().remove(&key).unwrap();
        generation.wrapper = Some(wrapper);
        generation.info.usage = vk::ImageUsageFlags::SAMPLED;
        TEXTURES.lock().unwrap().insert(key, generation);
        assert!(lookup()?.is_none());
        {
            let mut all = TEXTURES.lock().unwrap();
            let g = all.get_mut(&key).unwrap();
            g.info.usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
            g.attachment = None;
        }
        assert!(lookup().is_err());
        TEXTURES.lock().unwrap().get_mut(&key).unwrap().attachment = Some(view);
        assert!(color_attachment(title, backing, wrapper + 0x60)?.is_none());
        assert!(color_attachment(title + 1, backing, wrapper)?.is_none());
        assert!(color_attachment(title, backing + 1, wrapper)?.is_none());
        let Some(NativeBinding::Image { role: ImageRole::Color, view: actual, dimensions, range,
            lease: retained, clear: None, .. }) = lookup()? else { panic!("missing keyed attachment") };
        assert_eq!(actual, view);
        assert_eq!(dimensions, (3, 2));
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::COLOR);
        assert_eq!((range.base_mip_level, range.level_count, range.layer_count), (0, 1, 2));
        drop(lease);
        retire(title, backing, |_, _| Ok(()))?;
        assert!(lookup()?.is_none());
        assert!(weak.upgrade().is_some());
        drop(retained);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    unsafe fn test_entry(image: usize, entry: u32, spill: usize, trampoline: usize, rbp: usize) -> u32 {
        unsafe {
            entry_bridge(image, entry, spill, trampoline, rbp, &KeyedHooks {
                publish_texture: |_, _, _, _, _, _, _| panic!("unexpected texture publication"),
            }, |_, _| Ok(()))
        }
    }

    unsafe fn base_caller(image: usize, entry: u32, ret: usize, rbp: usize) -> Option<u32> {
        unsafe { title_caller(image, entry, ret, rbp) }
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
            // The alias enqueue is a different primitive (01BC9780); only its root is keyed here.
            assert!(root_ret < alias_ret && !listed(&TEXTURE_ARM_RETURNS, root_ret));
        }
    }

    use ash::Entry;

    #[test]
    fn arm_tables_are_sorted_unique_and_hold_only_existing_owners() {
        for table in [&*TEXTURE_ARM_RETURNS, &*KEY650_ARM_OUTER_RETURNS, &*BUFFER_ARM_RETURNS, &*ROOT_ARM_RETURNS] {
            assert!(table.windows(2).all(|w| w[0] < w[1]));
            assert!(table.iter().all(|&r| r < ELF_TEXT_END));
        }
        // Phase 2 (world): the terrain/PED 0386BC10 arms (02996277, 05B99141, 05B991F0) are gone.
        assert!(!listed(&BUFFER_ARM_RETURNS, sv_core::sym!("PrimKeyedtargetAddress02996277") as u32));
        assert!(!listed(&TEXTURE_ARM_RETURNS, *KEY650_RETURN));
        assert_eq!(
            (TEXTURE_ARM_RETURNS.len(), KEY650_ARM_OUTER_RETURNS.len(), BUFFER_ARM_RETURNS.len(), ROOT_ARM_RETURNS.len()),
            (74, 0, 6, 19)
        );
    }

    #[test]
    fn unlisted_title_callers_reach_the_argument_rule() {
        // r205: any title return word that no existing arm owns is served by its arguments,
        // including callers no census listed (indirect calls, new game states).
        let image = 0x1_0000_0000usize;
        for entry in [texture_entry_site(), buffer_entry_site(), root_entry_site()] {
            for elf in [0x0000_1000u32, 0x0123_4567, 0x040B_9992, 0x040B_9A26, ELF_TEXT_END - 1] {
                assert_eq!(unsafe { route(image, entry, image + PE + elf as usize, 0) }, Caller::Title(elf));
            }
            // Installer thunk and host return words stay with their owner's stock replay.
            assert_eq!(unsafe { route(image, entry, image + PE + ELF_TEXT_END as usize, 0) }, Caller::Host);
            assert_eq!(unsafe { route(image, entry, 0x1234, 0) }, Caller::Host);
        }
        // The former next2 extras are plain title callers now.
        assert_eq!(unsafe { base_caller(image, texture_entry_site(), image + PE + 0x0632_6E9A, 0) }, Some(0x0632_6E9A));
        let g1 = sv_core::sym!("Row180PhG1AnchorsAnchor81") as u32;
        assert_eq!(unsafe { base_caller(image, buffer_entry_site(), image + PE + g1 as usize, 0) }, Some(g1));
        // Arm lists are per primitive: a texture arm word is a title caller of the buffer entry.
        let arm = sv_core::sym!("PrimKeyedtargetAddress040C3B34") as u32;
        assert_eq!(unsafe { route(image, texture_entry_site(), image + PE + arm as usize, 0) }, Caller::Arm(arm));
        assert_eq!(unsafe { route(image, buffer_entry_site(), image + PE + arm as usize, 0) }, Caller::Title(arm));
        // Root arms mirror texfamily's EXISTING_ARM_RETURNS members on 01BC6540.
        let root_arm = ROOT_ARM_RETURNS[0]; // any member still owned by an arm
        assert_eq!(unsafe { route(image, root_entry_site(), image + PE + root_arm as usize, 0) }, Caller::Arm(root_arm));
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
            assert!(listed(&TEXTURE_ARM_RETURNS, ret), "{ret:08X}");
        }
        for ret in *W2_10_WATER_RETURNS {
            assert!(unsafe { base_caller(0, texture_entry_site(), PE + ret as usize, 0) } == Some(ret), "{ret:08X}");
        }
    }

    /// w2-15: 062C7AAC (water view setup keyed buffer, key [obj+F0h] = 0x430042 from 040D2E83 /
    /// 0648960C) and 0386E4FD (key [BF69270], zero-fill with no writer: key 0 falls to texfamily).
    #[test]
    fn w2_15_water_returns_are_admitted() {
        let water = sv_core::sym!("PrimKeyedtargetAddress062C7AB1") as u32;
        assert_eq!(unsafe { base_caller(0, buffer_entry_site(), PE + water as usize, 0) }, Some(water));
        let zero_fill = sv_core::sym!("PrimKeyedtargetAddress0386E502") as u32;
        assert_eq!(unsafe { base_caller(0, texture_entry_site(), PE + zero_fill as usize, 0) }, Some(zero_fill));
    }

    #[test]
    fn routing_keeps_existing_arms_and_admits_the_rest() {
        let image = 0x1_0000_0000usize;
        let frame = [0u64, (image + PE + sv_core::sym!("PrimKeyedtargetAddress03864D36")) as u64];
        let rbp = frame.as_ptr() as usize;
        unsafe {
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress02522F5B"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress02522F5B") as u32)
            );
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress040C3B34"), 0),
                None
            );
            // p2/phg45: the former ph_g4 C11 arm is a plain title caller now.
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress0386958E"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress0386958E") as u32)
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
            // g4's 0386B3FF: no arm since p2/phg45 (the ColorPicker pair stays stock through
            // `color_picker_replay` in `entry_bridge`, before routing).
            let other = [0u64, (image + PE + sv_core::sym!("PrimKeyedtargetColorPickerDepthReturn")) as u64];
            assert_eq!(
                base_caller(
                    image,
                    texture_entry_site(),
                    image + PE + *KEY650_RETURN as usize,
                    other.as_ptr() as usize
                ),
                Some(sv_core::sym!("PrimKeyedtargetColorPickerDepthReturn") as u32)
            );
            let arm = [0u64, (image + PE + sv_core::sym!("PrimKeyedtargetArmReturn0386A561")) as u64]; // G2
            assert_eq!(
                base_caller(image, texture_entry_site(), image + PE + *KEY650_RETURN as usize, arm.as_ptr() as usize),
                Some(sv_core::sym!("PrimKeyedtargetArmReturn0386A561") as u32) // phase 2: the G2 arm is gone
            );
            assert_eq!(
                base_caller(image, buffer_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress0424AA9E"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress0424AA9E") as u32)
            );
            // Arguments decide: a texture caller's return word is not a buffer arm.
            assert_eq!(
                base_caller(image, buffer_entry_site(), image + PE + sv_core::sym!("PrimKeyedtargetAddress02522F5B"), 0),
                Some(sv_core::sym!("PrimKeyedtargetAddress02522F5B") as u32)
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
    fn material_depth_round_trip_is_limited_to_c8_0x76() -> Result<()> {
        use vk::{FormatFeatureFlags as F, ImageUsageFlags as U};
        for (format, flags, round_trip) in [(0x76, 0xc8, true), (0x76, 0x48, false), (0x37, 0xc8, false)] {
            let d = desc(128, 64, 1, 1, format, 1);
            let recipe = TextureRecipe::from_backing(d, backing_with(d), flags)?;
            let vkr = vk_recipe(&recipe)?;
            let usage = U::SAMPLED | U::DEPTH_STENCIL_ATTACHMENT | U::TRANSFER_DST;
            let features = F::SAMPLED_IMAGE | F::DEPTH_STENCIL_ATTACHMENT | F::TRANSFER_DST;
            assert_eq!(vkr.usage, if round_trip { usage | U::TRANSFER_SRC } else { usage });
            assert_eq!(vkr.features, if round_trip { features | F::TRANSFER_SRC } else { features });
            assert!(vkr.storage_format.is_none());
        }
        Ok(())
    }

    /// RTX-5080-like features: sRGB has no STORAGE_IMAGE, every other format does.
    fn r221_features(format: vk::Format) -> vk::FormatFeatureFlags {
        use vk::FormatFeatureFlags as F;
        let all = F::SAMPLED_IMAGE | F::TRANSFER_DST | F::TRANSFER_SRC | F::COLOR_ATTACHMENT;
        if format == vk::Format::R8G8B8A8_SRGB { all } else { all | F::STORAGE_IMAGE }
    }

    #[test]
    fn r221_srgb_writable_root_is_mutable_with_its_unorm_sibling() {
        use vk::{Format as F, ImageCreateFlags as C, ImageUsageFlags as U};
        // 0x1D with color attachment + UAV (0xA0): the r220a 064AE2E8 / 0386AE21 shape.
        let d = desc(64, 64, 1, 1, 0x1d, 1);
        let vkr = vk_recipe(&TextureRecipe::from_backing(d, backing_with(d), 0xa0).unwrap()).unwrap();
        assert_eq!(vkr.format, F::R8G8B8A8_SRGB);
        assert_eq!(vkr.storage_format, Some(F::R8G8B8A8_UNORM));
        assert_eq!(vkr.usage, U::TRANSFER_DST | U::SAMPLED | U::STORAGE | U::COLOR_ATTACHMENT);
        // The sRGB root itself is never required to support STORAGE_IMAGE.
        assert!(!vkr.features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE));
        let plan = plan_image(&vkr, false, r221_features, |list| {
            assert_eq!(list, [F::R8G8B8A8_SRGB, F::R8G8B8A8_UNORM]);
            true
        })
        .unwrap();
        assert_eq!(plan.flags, C::MUTABLE_FORMAT | C::EXTENDED_USAGE);
        assert_eq!(plan.view_formats, [F::R8G8B8A8_SRGB, F::R8G8B8A8_UNORM]);
        assert_eq!(plan.reinterpret, [F::R8G8B8A8_UNORM, F::UNDEFINED, F::UNDEFINED]);
        // Per-view usage: sRGB views never carry STORAGE.
        assert_eq!(plan.sampled, ViewPlan { format: F::R8G8B8A8_SRGB, usage: U::SAMPLED });
        assert_eq!(plan.storage, Some(ViewPlan { format: F::R8G8B8A8_UNORM, usage: U::STORAGE }));
        assert_eq!(plan.attachment, Some(ViewPlan { format: F::R8G8B8A8_SRGB, usage: U::COLOR_ATTACHMENT }));
        let info = KeyedImageInfo {
            format: vkr.format, usage: vkr.usage, extent: vkr.extent, layers: 1, mips: 1,
            reinterpret_formats: plan.reinterpret, caller: 0x064a_e2e8, key: 0x004d_003d,
            sampled_swizzle: vk::ComponentMapping::default(), sampled_aspect: vk::ImageAspectFlags::COLOR,
        };
        assert!(info.views_as_storage(F::R8G8B8A8_UNORM));
        assert!(!info.views_as_storage(F::R8G8B8A8_SRGB));
        // Device refuses the list or the sibling's STORAGE: an error (left stock, observe_once).
        assert!(plan_image(&vkr, false, r221_features, |_| false).is_err());
        assert!(plan_image(&vkr, false, |f| r221_features(f) & !vk::FormatFeatureFlags::STORAGE_IMAGE, |_| true).is_err());
    }

    #[test]
    fn r221_srgb_root_without_uav_is_unchanged() {
        use vk::{Format as F, ImageUsageFlags as U};
        let d = desc(64, 64, 1, 1, 0x1d, 1);
        let vkr = vk_recipe(&TextureRecipe::from_backing(d, backing_with(d), 0x20).unwrap()).unwrap();
        assert_eq!(vkr.storage_format, None);
        assert!(!vkr.usage.contains(U::STORAGE));
        let plan = plan_image(&vkr, false, r221_features, |_| panic!("no format list query")).unwrap();
        assert!(plan.flags.is_empty());
        assert_eq!(plan.view_formats, [F::R8G8B8A8_SRGB]);
        assert_eq!(plan.reinterpret, [F::UNDEFINED; 3]);
        assert_eq!(plan.storage, None);
        assert_eq!(plan.sampled, ViewPlan { format: F::R8G8B8A8_SRGB, usage: U::SAMPLED });
        assert_eq!(plan.attachment, Some(ViewPlan { format: F::R8G8B8A8_SRGB, usage: U::COLOR_ATTACHMENT }));
        // A UNORM writable root needs no sibling: native STORAGE, immutable.
        let d = desc(64, 64, 1, 1, 0x1c, 1);
        let unorm = vk_recipe(&TextureRecipe::from_backing(d, backing_with(d), 0xa0).unwrap()).unwrap();
        assert_eq!(unorm.storage_format, Some(F::R8G8B8A8_UNORM));
        assert!(unorm.features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE));
        let plan = plan_image(&unorm, false, r221_features, |_| panic!("no format list query")).unwrap();
        assert!(plan.flags.is_empty());
        assert_eq!(plan.reinterpret, [F::UNDEFINED; 3]);
        // Sibling rule comes from the shared table: only sRGB roots with a same-class UNORM row.
        assert_eq!(srgb_storage_sibling(0x1d, F::R8G8B8A8_SRGB), Some(F::R8G8B8A8_UNORM));
        assert_eq!(srgb_storage_sibling(0x1c, F::R8G8B8A8_UNORM), None);
        assert_eq!(srgb_storage_sibling(0x55, F::R5G6B5_UNORM_PACK16), None);
    }

    /// r390: stock `0649AA30` (decoration blend manager) creates its images through the shared
    /// factories. Colour: `03868860(1, 2, ..., flags 0x1A8)`, 2048², engine 0x1D/0x1C, 12 mips
    /// (keyedextra publishes through `publish_texture`). Depth: `0386A690(0x20001, ..., flags
    /// 0x148)` at return `0649ADAB`, 2048 >> k, engine 0x14, 1 mip (argument rule). The recipes
    /// keep what the retired dedicated owner created: SAMPLED|COLOR_ATTACHMENT|STORAGE, the sRGB
    /// root MUTABLE_FORMAT|EXTENDED_USAGE with the {SRGB, UNORM} list; D32S8 depth attachment.
    #[test]
    fn r390_decoration_manager_images_reach_the_shared_owner() {
        use vk::{Format as F, ImageCreateFlags as C, ImageUsageFlags as U};
        let color = U::SAMPLED | U::COLOR_ATTACHMENT | U::STORAGE;
        for (fmt, root) in [(0x1d, F::R8G8B8A8_SRGB), (0x1c, F::R8G8B8A8_UNORM)] {
            let d = desc(2048, 2048, 1, 1, fmt, 12);
            let vkr = vk_recipe(&TextureRecipe::from_backing(d, backing_with(d), 0x1a8).unwrap()).unwrap();
            assert_eq!((vkr.format, vkr.mips, vkr.extent.width, vkr.layers), (root, 12, 2048, 1));
            assert!(vkr.usage.contains(color | U::TRANSFER_SRC), "{fmt:#x} {:?}", vkr.usage);
            assert_eq!(vkr.storage_format, Some(F::R8G8B8A8_UNORM));
            let plan = plan_image(&vkr, false, r221_features, |_| true).unwrap();
            if root == F::R8G8B8A8_SRGB {
                assert_eq!(plan.flags, C::MUTABLE_FORMAT | C::EXTENDED_USAGE);
                assert_eq!(plan.view_formats[..2], [F::R8G8B8A8_SRGB, F::R8G8B8A8_UNORM]);
            }
            assert_eq!(plan.storage, Some(ViewPlan { format: F::R8G8B8A8_UNORM, usage: U::STORAGE }));
            assert_eq!(plan.attachment, Some(ViewPlan { format: root, usage: U::COLOR_ATTACHMENT }));
        }
        for k in 0..5u16 {
            let d = desc(2048 >> k, 2048 >> k, 1, 1, 0x14, 1);
            let vkr = vk_recipe(&TextureRecipe::from_backing(d, backing_with(d), 0x148).unwrap()).unwrap();
            assert_eq!(vkr.format, F::D32_SFLOAT_S8_UINT);
            assert!(vkr.usage.contains(U::SAMPLED | U::DEPTH_STENCIL_ATTACHMENT));
            assert!(!vkr.usage.intersects(U::STORAGE | U::COLOR_ATTACHMENT));
        }
        // The depth call is a plain title caller: admitted by its arguments, no arm owns it.
        let ret = sv_core::sym!("PrimKeyedtargetAddress0649ADAB") as u32;
        assert_eq!(ret, 0x0649_adab);
        let image = 0x4000_0000usize;
        assert_eq!(unsafe { title_caller(image, texture_entry_site(), image + PE + ret as usize, 0) }, Some(ret));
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
            spill[spill::RET / 8] = (image + PE + sv_core::sym!("PrimKeyedtargetAddress040C3B34")) as u64; // existing A9-AA arm
            assert_eq!(
                test_entry(image, texture_entry_site(), s, tex, 0),
                STOCK
            );
            assert_eq!(
                test_entry(image, sv_core::sym!("PrimRawviewRaw") as u32, s, tex, 0),
                STOP
            );
            assert!(STOCK_ARGS.with(|a| a.borrow().is_empty()));
            // r205: a title caller no list names takes the trampoline too; the refused
            // publication (null backing) leaves the stock result and logs the shape once.
            spill[spill::RET / 8] = (image + PE + 0x0123_4567) as u64;
            assert_eq!(test_entry(image, texture_entry_site(), s, tex, 0), DONE);
            assert_eq!(spill[spill::RAX / 8], FAKE_WRAPPER.as_ptr() as u64);
            assert_eq!(STOCK_ARGS.with(|a| a.borrow()[0]), 0x210020);
            // Host return word (an owner's own stock call): replayed untouched.
            spill[spill::RET / 8] = 0x1234;
            assert_eq!(test_entry(image, texture_entry_site(), s, tex, 0), STOCK);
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
// is a title caller served by its arguments; its raw view at `0386C911` (return `0x0386_C916`) resolves through
// `startup_row180_c07c08::keyed_buffer_root` (pin in `startup_prim_rawview` w2-09).
#[cfg(test)]
mod w2_09_census {
    #[test]
    fn w2_09_water_keyed_buffer_is_admitted() {
        let ret = sv_core::sym!("PrimKeyedtargetAddress0386C8E4") as u32;
        assert_eq!(unsafe { super::title_caller(0, super::buffer_entry_site(), super::PE + ret as usize, 0) }, Some(ret));
    }
}
// ---- end w2-09 ----


// ---------------------------------------------------------------- end w2-07

// ---- w2-17 (wave-2 package w2-17): keyed rows served without a generic return arm ----
// `03864D31` (C26 bank, `0386A650` keyed depth, key 0x270025) is served through the inner call
// (outer return not an arm). `062C6102`'s producer call `062C60C4` is a plain title caller.
// The six `03869E00` calls (key 0xA40094 / 0x9E0094, roots 0C62C1D0..F8) are owned by
// `startup_display_context` after `03FD0D08` returns (hook `03FD0D0D`); they must stay out of the
// generic texture owner (`TEXTURE_ARM_RETURNS`) so the transient arm stays stock and there is one native owner.
#[cfg(test)]
mod w2_17_keyed {
    use super::*;

    #[test]
    fn w2_17_keyed_rows_have_exactly_one_owner() {
        assert!(!listed(&KEY650_ARM_OUTER_RETURNS, sv_core::sym!("PrimKeyedtargetAddress03864D36") as u32));
        let producer = sv_core::sym!("PrimKeyedtargetAddress062C60C9") as u32;
        assert_eq!(unsafe { title_caller(0, texture_entry_site(), PE + producer as usize, 0) }, Some(producer));
        for ret in [sv_core::sym!("PrimKeyedtargetAddress03869EAD") as u32, sv_core::sym!("PrimKeyedtargetAddress03869F00") as u32, sv_core::sym!("PrimKeyedtargetAddress03869F49") as u32, sv_core::sym!("PrimKeyedtargetAddress03869FBB") as u32, sv_core::sym!("PrimKeyedtargetAddress0386A00B") as u32, sv_core::sym!("PrimKeyedtargetAddress0386A05B") as u32] {
            assert!(listed(&TEXTURE_ARM_RETURNS, ret), "{ret:08X} must stay with startup_display_context");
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
            assert_eq!(unsafe { title_caller(0, texture_entry_site(), PE + elf as usize, 0) }, Some(elf), "{elf:#x}");
        }
        assert_eq!(sv_core::sym!("PrimKeyedtargetAddress042384A5"), 0x0423_84a5);
        assert_eq!(sv_core::sym!("PrimKeyedtargetAddress04238E02"), 0x0423_8e02);
    }
}
