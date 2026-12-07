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

use crate::vk_device::with_startup_device;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub(crate) struct KeyedViews {
    pub(crate) sampled: Option<vk::ImageView>,
    pub(crate) storage: Option<vk::ImageView>,
    pub(crate) attachment: Option<vk::ImageView>,
}

pub(crate) struct KeyedHooks {
    pub(crate) extra_caller: fn(u32, u32) -> bool,
    pub(crate) publish_texture: unsafe fn(usize, usize, u16, u16, vk::Image, KeyedViews, Arc<dyn Send + Sync>) -> Result<()>,
}

const PE: usize = 0x10000;
pub(crate) const TEXTURE_ENTRY: u32 = 0x0386_a690;
pub(crate) const BUFFER_ENTRY: u32 = 0x0386_bc10;
/// Return word of the `0386A676` call inside the `0386A650` wrapper.
const KEY650_RETURN: u32 = 0x0386_a67b;

const COLOR_PICKER_KEY: u32 = 0x000d_000c;
const COLOR_PICKER_COLOR_RETURN: u32 = 0x0386_b3d0;
const COLOR_PICKER_DEPTH_RETURN: u32 = 0x0386_b404;
std::thread_local! {
    static G4_COLOR_PICKER_DEPTH_REPLAY: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The stock KEY650 wrapper is called from Rust by G4. Its outer return is
/// therefore not an ELF VA. Mark only this invocation so we can distinguish
/// it from all the other calls that share the 0386A67B inner return.
pub(crate) fn with_g4_color_picker_depth_replay<T>(image: usize, run: impl FnOnce() -> T) -> T {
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
    if entry != TEXTURE_ENTRY || key != COLOR_PICKER_KEY {
        return None;
    }
    match ret {
        COLOR_PICKER_COLOR_RETURN => Some(COLOR_PICKER_COLOR_RETURN),
        KEY650_RETURN if G4_COLOR_PICKER_DEPTH_REPLAY.get() == Some(image) => {
            Some(COLOR_PICKER_DEPTH_RETURN)
        }
        KEY650_RETURN if rbp != 0 && rbp.is_multiple_of(8) => {
            // SAFETY: KEY650's original prologue has established RBP at this call.
            (unsafe { get::<usize>(rbp, 8) } == image + PE + COLOR_PICKER_DEPTH_RETURN as usize)
                .then_some(COLOR_PICKER_DEPTH_RETURN)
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
const TEXTURE_RETURNS: &[u32] = &[
    0x0252_2f5b,
    0x025d_0404,
    0x0275_190d,
    0x0275_1989,
    0x0275_19f1,
    0x0275_1a5d,
    0x0275_1b59,
    0x0275_1bcd,
    0x0275_1edd,
    0x0275_1fb3,
    0x02f3_2abd,
    0x032f_15ed,
    0x032f_1677,
    0x0386_653d,
    0x0386_85e6,
    0x0386_9241,
    0x0386_927d,
    0x0386_9d50,
    0x0386_9db8,
    0x0386_acf9,
    0x0386_ad5d,
    0x0386_b286,
    0x0386_b2ed,
    0x0386_b772,
    0x0386_b7f3,
    0x0386_c1c5,
    0x0386_c293,
    0x0386_c4eb,
    0x0386_c589,
    0x0386_c849,
    0x0386_c9e8,
    0x0386_d5f7,
    0x0386_d67a,
    0x0386_d703,
    0x0386_d781,
    0x0386_d808,
    0x0386_d88e,
    0x0386_d90a,
    0x0386_d991,
    0x0386_d9d3,
    0x0386_da15,
    0x0386_da51,
    0x0386_dacf,
    0x0386_df07,
    0x0386_e2fa,
    0x0386_e502,
    0x0394_be3e,
    0x0394_f418,
    0x0411_6a68,
    0x041e_aead,
    0x041e_b2f5,
    0x041e_b338,
    0x041f_db6f,
    0x041f_dd08,
    0x041f_efe8,
    0x041f_f0be,
    0x041f_f196,
    0x041f_f276,
    0x041f_f4c0,
    0x041f_f6c6,
    0x0615_4bd9,
    0x0615_4c9a,
    0x0615_4d5e,
    0x0615_4db4,
    0x0615_4e1d,
    0x0615_4eea,
    0x0615_4f34,
    0x0615_535e,
    0x0615_55a7,
    0x0615_5abc,
    0x0615_5b74,
    0x0615_5c32,
    0x0615_5d10,
    0x0615_5d63,
    0x0615_5f4e,
    0x062b_7875,
    0x062b_78b0,
    0x062b_bddf,
    0x062c_60c9,
    0x062e_652c,
    0x062e_65be,
    0x062e_6657,
    0x0632_7370,
    0x0641_7155,
    0x0641_72fa,
    0x0641_7630,
    0x0643_dc27,
    0x0643_dc5c,
    0x0643_dc91,
    0x0649_adab,
    0x0650_0b38,
    0x0652_896f,
    0x0652_89d7,
    0x06aa_4495,
];
/// Outer return words of `0386A650` callers not claimed elsewhere
/// (`0386A55C` g2, `0386ABE5` g5, `0386B3FF`/`0386B4FB` g4 are excluded).
const KEY650_OUTER_RETURNS: &[u32] = &[0x0386_4d36];
/// Return words of every direct `0386BC10` caller not claimed by an existing owner.
const BUFFER_RETURNS: &[u32] = &[
    0x0299_403e,
    0x0299_40d2,
    0x0299_4155,
    // 0x0299_6277 (terrain_geometry 02996272) removed at integration: owned by
    // the row-181 terrain_ped arm (ordinal 5); census owner rule, stock replay.
    0x0386_b89c,
    0x0386_bbc5,
    0x0386_c8e4,
    0x0386_e675,
    0x0386_e6ce,
    0x041f_e708,
    0x041f_e769,
    0x041f_e8a8,
    0x041f_f9c2,
    0x041f_fa1b,
    0x041f_fa70,
    0x041f_fac5,
    0x041f_fb1a,
    0x041f_fb6f,
    0x0420_018e,
    0x0424_aa9e,
    0x0424_abf2,
    0x0424_ac62,
    0x0424_acd2,
    0x0424_ada6,
    0x0424_ae05,
    0x0424_ae64,
    0x0424_aec3,
    0x0424_af22,
    0x0424_af81,
    0x0424_afe0,
    0x0424_b0a4,
    0x0424_b103,
    0x0424_b162,
    0x0424_b1c1,
    0x0424_b22e,
    0x0424_b295,
    0x0424_b2fe,
    0x0424_b36e,
    0x0424_b3a6,
    0x0424_b437,
    0x0424_b4a7,
    0x0424_b509,
    0x0424_b72d,
    0x0424_b793,
    0x0424_b7f5,
    0x0424_b85b,
    0x0424_b8bd,
    0x0424_b930,
    0x0424_bb2d,
    0x0424_bb90,
    0x0424_bd8a,
    0x0424_bded,
    0x0424_be4c,
    0x0424_beae,
    0x0424_bf10,
    0x0424_bf72,
    0x0424_bfd4,
    0x0424_c036,
    0x0424_c0a0,
    0x0424_c101,
    0x0424_c162,
    0x0424_c1c3,
    0x0424_c224,
    0x0424_c28f,
    0x0424_c2f6,
    0x062c_7ab1,
    0x062f_f810,
    0x062f_f881,
    0x062f_fc01,
    0x0630_0ead,
    0x0630_0f16,
    0x0630_104c,
    0x0630_10ae,
    0x0630_1106,
    0x0630_1162,
    0x0630_122a,
    0x0630_147a,
    0x0630_1551,
    0x0630_17bf,
    0x0630_181b,
    0x0632_6f6d,
    0x0632_7563,
    0x0632_76e2,
    0x0632_775c,
    0x0632_77d3,
    0x0632_8a18,
    0x0632_8a8d,
    0x0632_8af9,
    0x0632_8b5b,
    0x0632_8bbd,
    0x0632_8c39,
    0x0632_92f9,
    0x0643_e255,
];

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

/// Which admitted caller (ELF return word) is behind this entry, or `None` for
/// stock replay (host caller such as ph_g4's own stock call, unknown/indirect
/// caller, or a site that an existing module owns).
unsafe fn admitted_caller(image: usize, entry: u32, ret: usize, rbp: usize, extra: fn(u32, u32) -> bool) -> Option<u32> {
    let base = image.checked_add(PE)?;
    let elf = u32::try_from(ret.checked_sub(base)?).ok()?;
    match entry {
        TEXTURE_ENTRY if elf == KEY650_RETURN => {
            // 0386A650 pushed RBP; RBP is still its frame at our entry.
            if rbp == 0 || rbp % 8 != 0 {
                return None;
            }
            let outer: usize = unsafe { get(rbp, 8) };
            let outer = u32::try_from(outer.checked_sub(base)?).ok()?;
            KEY650_OUTER_RETURNS
                .binary_search(&outer)
                .ok()
                .map(|_| outer)
        }
        // 0386AD90's eight extras already publish through the deferred-frame bank at 0386B19A.
        // Only the disjoint C08 return may use the keyed texture fallback here.
        TEXTURE_ENTRY => TEXTURE_RETURNS.binary_search(&elf).ok().map(|_| elf).or_else(|| extra(entry, elf).then_some(elf)),
        BUFFER_ENTRY => BUFFER_RETURNS.binary_search(&elf).ok().map(|_| elf).or_else(|| extra(entry, elf).then_some(elf)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Engine format → Vulkan (local shim of the central vk_formats API)
// ---------------------------------------------------------------------------

/// Same signature and fields as `crate::vk_formats::engine_format_to_vk`
/// (target/prim-formats-api.md). Replace this module with
/// `use crate::vk_formats::{EngineVkFormat, engine_format_to_vk};`
/// once it lands. Rows from target/census/row252-formats.tsv (table 09E8DF00),
/// render-target subset only; `view_mode` 0 (default full view) only.
mod formats_shim {
    //! Integrated: the central title table (`crate::vk_formats`),
    //! restricted to this owner's verified render-target code set. This owner
    //! creates views without a component mapping, so codes whose title lane
    //! route is not identity (15/57/5B/41) are refused (stock path) instead
    //! of being sampled with swapped lanes.
    pub(crate) use crate::vk_formats::EngineVkFormat;

    const OWNER_CODES: &[u8] = &[0x02, 0x03, 0x04, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x12, 0x14, 0x15, 0x18, 0x19, 0x1a, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2a, 0x2b, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x57, 0x5b, 0x73, 0x76];

    pub(crate) fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !OWNER_CODES.contains(&code) {
            return None;
        }
        crate::vk_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| {
                let i = ash::vk::ComponentSwizzle::IDENTITY;
                let c = m.swizzle;
                // 0x73 (B4G4R4A4) has a swizzled sampled row but is always lowered
                // through the shared per-usage fallback (`usage_fallbacks`, r20-b):
                // the native packed format has no colour-attachment support on the
                // RTX 5080 and would write Vulkan lane order, not the title route.
                [c.r, c.g, c.b, c.a] == [i; 4]
                    || (code == 0x73 && !crate::vk_formats::usage_fallbacks(code).is_empty())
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
pub(crate) struct TextureRecipe {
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
    pub(crate) fn from_backing(desc: [u8; 14], backing: [u8; 0x48], usage: u16) -> Result<Self> {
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
pub(crate) struct NativeTexture {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    views: Vec<vk::ImageView>,
    handles: KeyedViews,
    /// See `VkRecipe::quantise_bits`; `[0; 4]` when the image has the engine's own grid.
    pub(crate) quantise_bits: [u8; 4],
    /// Format of the native image (the engine row, or its per-usage fallback).
    pub(crate) format: vk::Format,
}

impl NativeTexture {
    pub(crate) fn binding(&self) -> (vk::Image, KeyedViews) {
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
pub(crate) unsafe fn create_texture(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    recipe: &TextureRecipe,
) -> Result<NativeTexture> {
    let mut vkr = vk_recipe(recipe)?;
    unsafe {
        // Per-usage fallback from the shared vk_formats table (r20-b): only a row
        // that the table marks as a fallback replaces the engine row; every other
        // format keeps the path below untouched.
        if !recipe.depth() {
            if let Ok(chosen) = crate::vk_formats::engine_format_for_usage(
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
        let mutable = vkr.storage_format.is_some_and(|f| f != vkr.format);
        let view_formats = [vkr.format, vkr.storage_format.unwrap_or(vkr.format)];
        if mutable {
            let storage = instance
                .get_physical_device_format_properties(physical, view_formats[1])
                .optimal_tiling_features;
            ensure!(
                storage.contains(vk::FormatFeatureFlags::STORAGE_IMAGE),
                "{:?} storage sibling lacks STORAGE_IMAGE",
                view_formats[1]
            );
        }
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
pub(crate) struct NativeBuffer {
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

pub(crate) unsafe fn create_buffer(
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
                            vk::BufferUsageFlags::STORAGE_BUFFER
                                | vk::BufferUsageFlags::TRANSFER_SRC
                                | vk::BufferUsageFlags::TRANSFER_DST,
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
pub(crate) unsafe fn planner_node(backing: usize, key: u32) -> Result<u16> {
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

struct Generation {
    caller: u32,
    generation: u64,
    image: vk::Image,
    format: vk::Format,
}

/// Texture backings this owner published (the handles live in the shared
/// transient registry; this only tracks ownership and generation).
static TEXTURES: Mutex<BTreeMap<(usize, usize), Generation>> = Mutex::new(BTreeMap::new());

/// The exact 041EB2F0 packed attachment already chooses its shared RGBA8
/// stand-in at allocation. Row 252 must report the *published* image format,
/// not infer the raw packed format from the retained CPU descriptor.
pub(crate) fn packed_color_attachment_is_rgba8(
    title: usize,
    backing: usize,
    image: vk::Image,
) -> Result<bool> {
    Ok(TEXTURES
        .lock()
        .map_err(|_| anyhow::anyhow!("keyed texture registry poisoned"))?
        .get(&(title, backing))
        .is_some_and(|g| {
            g.caller == 0x041e_b2f5 && g.image == image && g.format == vk::Format::R8G8B8A8_UNORM
        }))
}

/// Keep a clone in the recording and in its submission until the fence completes.
#[derive(Clone)]
#[allow(dead_code)] // Consumer API for the planner drain and lowered passes.
pub(crate) struct TransientBuffer {
    pub(crate) id: u16,
    pub(crate) first_pass: u16,
    pub(crate) last_pass: u16,
    pub(crate) buffer: vk::Buffer,
    pub(crate) size: vk::DeviceSize,
    pub(crate) engine_format: u8,
    pub(crate) stride: u32,
    caller: u32,
    generation: u64,
    lease: Arc<NativeBuffer>,
}

#[allow(dead_code)]
impl TransientBuffer {
    /// Storage-buffer range for a descriptor (offset 0, whole allocation).
    pub(crate) fn range(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo {
            buffer: self.buffer,
            offset: 0,
            range: self.size,
        }
    }

    pub(crate) fn lease(&self) -> Arc<dyn Send + Sync> {
        self.lease.clone()
    }
}

static BUFFERS: Mutex<BTreeMap<(usize, usize), TransientBuffer>> = Mutex::new(BTreeMap::new());

#[allow(dead_code)]
/// Lookup for the planner drain / lowered consumers (the buffer counterpart of
/// `acquire_transient_texture`). `pass` must lie in the recorded interval.
pub(crate) fn acquire_transient_buffer(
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
pub(crate) fn find_transient_buffer(image: usize, backing: usize) -> Result<Option<TransientBuffer>> {
    Ok(BUFFERS
        .lock()
        .map_err(|_| anyhow::anyhow!("keyed buffer registry poisoned"))?
        .get(&(image, backing))
        .cloned())
}

#[allow(dead_code)]
/// `(id, first, last)` of a published buffer backing, for the coverage report
/// at `08530C20` (`skylinevice_report_transient_planner_coverage`).
pub(crate) fn transient_buffer_interval(image: usize, backing: usize) -> Option<(u16, u16, u16)> {
    let buffers = BUFFERS.lock().ok()?;
    buffers
        .get(&(image, backing))
        .map(|b| (b.id, b.first_pass, b.last_pass))
}

type TextureRetirement = fn(usize, usize) -> Result<()>;
static RETIRE_TEXTURE: std::sync::OnceLock<TextureRetirement> = std::sync::OnceLock::new();

pub(crate) fn register_texture_retirement(retire: TextureRetirement) {
    RETIRE_TEXTURE.get_or_init(|| retire);
}

/// Retire native storage for a backing the stock planner just unlinked
/// (chain from the existing `skylinevice_retire_unlinked_transient_texture` site).
/// Textures leave the shared registry; GPU users keep their lease clones.
#[unsafe(no_mangle)]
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
pub(crate) fn retire_device() -> bool {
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

pub(crate) struct TextureCall {
    pub(crate) key: u32,
    pub(crate) prior: usize,
    pub(crate) desc: usize,
}

pub(crate) fn publish_texture(image: usize, caller: u32, call: &TextureCall, wrapper: usize, hooks: &KeyedHooks, retire_texture: fn(usize, usize) -> Result<()>) -> Result<()> {
    ensure!(wrapper % 8 == 0, "unaligned stock wrapper");
    let backing: usize = unsafe { get(wrapper, 8) };
    let desc = unsafe { get::<[u8; 14]>(call.desc, 0) };
    ensure!(
        unsafe { get::<u8>(wrapper, 0x13) } == desc[7],
        "wrapper format differs from the description"
    );
    publish_backing(image, caller, call.key, call.prior, desc, backing, hooks, retire_texture)?;
    if caller == 0x041f_dd08 && crate::startup_witness_trace::enabled()
        && crate::startup_witness_trace::first("keyed_depth_publish", backing as u64)
    {
        crate::startup_witness_trace::emit("g9", caller, "keyed_depth_publish", format_args!(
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
    let format = texture.format;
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
        Generation { caller, generation, image: handle, format },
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
pub(crate) unsafe fn entry_bridge(
    image: usize,
    entry: u32,
    spill: usize,
    trampoline: usize,
    rbp: usize,
    hooks: &KeyedHooks,
    retire_texture: fn(usize, usize) -> Result<()>,
) -> u32 {
    if image == 0 || spill == 0 || trampoline == 0 || !matches!(entry, TEXTURE_ENTRY | BUFFER_ENTRY)
    {
        return STOP;
    }
    let reg = |at: usize| unsafe { get::<u64>(spill, at) };
    let ret = crate::startup_witness_trace::elf_va(image, reg(spill::RET) as usize);
    let key = reg(spill::RDI) as u32;
    // G4 owns publication at these callsites. Its inner stock planner call
    // must not allocate a second native image in the generic primitive.
    if let Some(outer) = unsafe { color_picker_replay(image, entry, ret, rbp, key) } {
        if crate::startup_witness_trace::enabled()
            && crate::startup_witness_trace::first("keyedtarget_g4_stock", u64::from(outer))
        {
            crate::startup_witness_trace::emit("g9", ret, "keyedtarget_g4_stock",
                format_args!("ret={ret:08X} outer={outer:08X} entry={entry:08X} key={key:#x}"));
        }
        return STOCK;
    }
    let Some(caller) = (unsafe { admitted_caller(image, entry, reg(spill::RET) as usize, rbp, hooks.extra_caller) })
    else {
        if crate::startup_witness_trace::enabled() {
            if crate::startup_witness_trace::first("keyedtarget_unadmitted", (u64::from(entry) << 32) | u64::from(ret)) {
                crate::startup_witness_trace::emit("g9", ret, "keyedtarget_unadmitted_return",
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
        TEXTURE_ENTRY => {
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
pub(crate) const ROOT_PUBLISH_SITE: u32 = 0x01bc_6691;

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
pub(crate) unsafe fn root_publish_bridge(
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
    if crate::startup_witness_trace::enabled()
        && crate::startup_witness_trace::first("keyedroot_publish", u64::from(caller))
    {
        let state = match &result {
            Ok(Ok(())) => "published".to_string(),
            Ok(Err(e)) => format!("left_stock({e:#})"),
            Err(_) => "panicked".to_string(),
        };
        crate::startup_witness_trace::emit(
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
    const RAW_VIEWS: &[(u32, u32, u32, u32, u32, u32)] = &[
        (0x041F_E792, 0x041F_E769, 0x004f_004f, 0xc, 0, 0x2d),
        (0x041F_E8CE, 0x041F_E8A8, 0, 8, 0, 0x2d),
        (0x041F_F9EA, 0x041F_F9C2, 0x004f_0046, 4, 0, 0x2d),
        (0x041F_FA3F, 0x041F_FA1B, 0x004f_0046, 4, 0, 0x2d),
        (0x041F_FA94, 0x041F_FA70, 0x004f_0046, 4, 0, 0x2d),
        (0x041F_FAE9, 0x041F_FAC5, 0x004f_0046, 4, 0, 0x2d),
        (0x041F_FB3E, 0x041F_FB1A, 0x004f_0046, 4, 0, 0x2d),
        (0x041F_FB93, 0x041F_FB6F, 0x004f_0046, 4, 0, 0x2d),
        (0x0420_01C3, 0x0420_018E, 0x0077_002a, 4, 0x2a, 0xff),
    ];
    /// `0386A690` producers whose roots the texfamily KV/SK/VK rows view.
    const TEXTURE_PRODUCERS: &[u32] = &[
        0x041F_DD08, 0x041F_EFE8, 0x041F_F0BE, 0x041F_F196, 0x041F_F276, 0x041F_F4C0, 0x041F_F6C6,
    ];

    #[test]
    fn w2_00_view_roots_are_admitted_keyed_producers() {
        let image = 0x1000_0000usize;
        let none = |_: u32, _: u32| false;
        assert_eq!(RAW_VIEWS.len(), 9);
        for &(view, producer, key, stride, _, over) in RAW_VIEWS {
            assert!(view > producer && view - producer < 0x40, "{view:08X}");
            let ret = image + PE + producer as usize;
            assert_eq!(unsafe { admitted_caller(image, BUFFER_ENTRY, ret, 0, none) }, Some(producer), "{producer:08X}");
            assert!(stride != 0 && (over == 0x2d || over == 0xff), "{view:08X}");
            assert!(key == 0 || key & 0xffff <= key >> 16, "{view:08X}");
        }
        for &producer in TEXTURE_PRODUCERS {
            let ret = image + PE + producer as usize;
            assert_eq!(unsafe { admitted_caller(image, TEXTURE_ENTRY, ret, 0, none) }, Some(producer), "{producer:08X}");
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
        const ROWS: &[(u32, u32)] = &[
            (0x0615_4BD9, 0x0615_4C44),
            (0x0615_4C9A, 0x0615_4D05),
            (0x0615_4E1D, 0x0615_4E88),
            (0x0615_535E, 0x0615_53C9), // nonzero key arm only
            (0x0615_5ABC, 0x0615_5B28),
            (0x0615_5B74, 0x0615_5BE0),
            (0x0615_5F4E, 0x0615_5FBA),
        ];
        for &(root_ret, alias_ret) in ROWS {
            assert_eq!(unsafe { base_caller(0, TEXTURE_ENTRY, PE + root_ret as usize, 0) }, Some(root_ret));
            assert_eq!(unsafe { base_caller(0, TEXTURE_ENTRY, PE + alias_ret as usize, 0) }, None);
        }
    }

    use ash::Entry;

    #[test]
    fn tables_are_sorted_unique_and_exclude_existing_owners() {
        for table in [TEXTURE_RETURNS, KEY650_OUTER_RETURNS, BUFFER_RETURNS] {
            assert!(table.windows(2).all(|w| w[0] < w[1]));
        }
        // Spot checks of sites owned elsewhere (ph_g4 C11, row189, a9_aa, display_direct).
        for owned in [0x0386_958e, 0x0386_d4b8, 0x040c_3b34, 0x03fc_ffe8] {
            assert!(TEXTURE_RETURNS.binary_search(&owned).is_err());
        }
        assert!(BUFFER_RETURNS.binary_search(&0x0299_6277).is_err());
        assert!(TEXTURE_RETURNS.binary_search(&KEY650_RETURN).is_err());
        assert_eq!(
            (
                TEXTURE_RETURNS.len(),
                KEY650_OUTER_RETURNS.len(),
                BUFFER_RETURNS.len()
            ),
            (94, 1, 92) // 0299_6277 moved to row-181 terrain_ped at integration
        );
    }

    /// w2-10 pins. `BuildSceneRenderTargets` `04236C21`/`04236C64` call `0386A690` with key
    /// `0x00880087` (keyed transient arm: planner node + queued requests, no console memory);
    /// the native image is published by the half-pair cuts after the stock stores
    /// (`04236C3C`/`04236C7B`, `skylinevice_publish_scene_transient_half_pair`) and the queued
    /// views by the row-252 drain, so this owner must keep replaying stock for them.
    /// `032F15E8`/`032F1672` (water reflection pair in `032F1560`) are admitted here.
    const W2_10_HALF_PAIR_RETURNS: [u32; 2] = [0x0423_6c26, 0x0423_6c69];
    const W2_10_WATER_RETURNS: [u32; 2] = [0x032f_15ed, 0x032f_1677];

    #[test]
    fn w2_10_scene_half_pair_stays_with_its_publication_cut() {
        for ret in W2_10_HALF_PAIR_RETURNS {
            assert!(TEXTURE_RETURNS.binary_search(&ret).is_err(), "{ret:08X}");
        }
        for ret in W2_10_WATER_RETURNS {
            assert!(TEXTURE_RETURNS.binary_search(&ret).is_ok(), "{ret:08X}");
        }
    }

    /// w2-15: 062C7AAC (water view setup keyed buffer, key [obj+F0h] = 0x430042 from 040D2E83 /
    /// 0648960C) and 0386E4FD (key [BF69270], zero-fill with no writer: key 0 falls to texfamily).
    #[test]
    fn w2_15_water_returns_are_admitted() {
        assert!(BUFFER_RETURNS.binary_search(&0x062c_7ab1).is_ok());
        // Its 0135DB40 alias (return 0x062C_7ADF) is not a keyed producer; it resolves the root.
        assert!(BUFFER_RETURNS.binary_search(&0x062c_7adf).is_err());
        assert!(TEXTURE_RETURNS.binary_search(&0x0386_e502).is_ok());
    }

    #[test]
    fn admission_follows_return_words() {
        let image = 0x1_0000_0000usize;
        let frame = [0u64, (image + PE + 0x0386_4d36) as u64];
        let rbp = frame.as_ptr() as usize;
        unsafe {
            assert_eq!(
                base_caller(image, TEXTURE_ENTRY, image + PE + 0x0252_2f5b, 0),
                Some(0x0252_2f5b)
            );
            assert_eq!(
                base_caller(image, TEXTURE_ENTRY, image + PE + 0x0386_958e, 0),
                None
            );
            assert_eq!(
                base_caller(
                    image,
                    TEXTURE_ENTRY,
                    image + PE + KEY650_RETURN as usize,
                    rbp
                ),
                Some(0x0386_4d36)
            );
            let other = [0u64, (image + PE + 0x0386_b404) as u64]; // g4's 0386B3FF
            assert_eq!(
                base_caller(
                    image,
                    TEXTURE_ENTRY,
                    image + PE + KEY650_RETURN as usize,
                    other.as_ptr() as usize
                ),
                None
            );
            assert_eq!(
                base_caller(image, BUFFER_ENTRY, image + PE + 0x0424_aa9e, 0),
                Some(0x0424_aa9e)
            );
            assert_eq!(
                base_caller(image, BUFFER_ENTRY, image + PE + 0x0252_2f5b, 0),
                None
            );
            assert_eq!(base_caller(image, TEXTURE_ENTRY, 0x1234, 0), None); // host caller
        }
    }

    // w2-04: existing C07 owners; this is evidence, not an admission table.
    // (view return, view entry, root return, key, format, root mips or buffer
    // stride, first requested mip, requested mip count). See the IDA-derived
    // publication ledger in target/wk-r62-w2-04/handoff.md.
    #[rustfmt::skip]
    const W2_04_VIEWS: &[(u32, u32, u32, u32, u8, u8, u32, u32)] = &[
        (0x062F_F207, 0x01BC_9780, 0x062F_F19D, 0x0051_0046, 0x18, 1, 0, 15),
        (0x062F_F309, 0x01BC_9780, 0x062F_F29E, 0x0051_0046, 0x22, 1, 0, 15),
        (0x062F_F3D6, 0x01BC_9780, 0x062F_F36C, 0x004B_004A, 0x22, 1, 0, 15),
        (0x062F_F846, 0x0135_DB40, 0x062F_F810, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x062F_F8AA, 0x0135_DB40, 0x062F_F881, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x062F_F999, 0x01BC_9780, 0x062F_F930, 0x0049_0046, 0x2A, 1, 0, 15),
        (0x062F_F9E0, 0x01BC_A490, 0x062F_F930, 0x0049_0046, 0x2A, 1, 0, 15),
        (0x062F_FAA6, 0x01BC_9780, 0x062F_FA3D, 0x0049_0046, 0x36, 1, 0, 15),
        (0x062F_FC29, 0x0135_DB40, 0x062F_FC01, 0x004A_0046, 0x39, 2, 0, 0),
        (0x062F_FD52, 0x01BC_9780, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 0, 15),
        (0x062F_FDCA, 0x01BC_A490, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 0, 1),
        (0x062F_FDFA, 0x01BC_A490, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 0, 4),
        (0x062F_FE53, 0x01BC_9780, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 0, 1),
        (0x062F_FE9E, 0x01BC_9780, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 1, 1),
        (0x062F_FEE9, 0x01BC_9780, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 2, 1),
        (0x062F_FF37, 0x01BC_9780, 0x062F_FCDA, 0x0000_0000, 0x2A, 4, 3, 1),
        (0x0630_0015, 0x01BC_9780, 0x062F_FFAC, 0x0000_0000, 0x36, 1, 0, 15),
        (0x0630_025E, 0x01BC_9780, 0x0630_01F5, 0x0000_0000, 0x2A, 1, 0, 15),
        (0x0630_02B4, 0x01BC_A490, 0x0630_01F5, 0x0000_0000, 0x2A, 1, 0, 15),
        (0x0630_0396, 0x01BC_9780, 0x0630_032D, 0x0000_0000, 0x2A, 1, 0, 15),
        (0x0630_03E9, 0x01BC_A490, 0x0630_032D, 0x0000_0000, 0x2A, 1, 0, 15),
        (0x0630_04D2, 0x01BC_9780, 0x0630_0465, 0x0000_0000, 0x36, 1, 0, 15),
        (0x0630_05CF, 0x01BC_9780, 0x0630_0562, 0x0000_0000, 0x31, 1, 0, 15),
        (0x0630_06BF, 0x01BC_9780, 0x0630_0652, 0x0000_0000, 0x3E, 1, 0, 15),
        (0x0630_09DE, 0x01BC_9780, 0x0630_0966, 0x0000_0000, 0x39, 1, 0, 15),
        (0x0630_0B3F, 0x01BC_9780, 0x0630_0AD6, 0x004A_0049, 0x2A, 1, 0, 15),
        (0x0630_0B87, 0x01BC_A490, 0x0630_0AD6, 0x004A_0049, 0x2A, 1, 0, 15),
        (0x0630_0CC4, 0x01BC_9780, 0x0630_0C54, 0x0000_0000, 0x2A, 1, 0, 15),
        (0x0630_0D96, 0x01BC_9780, 0x0630_0D2D, 0x0000_0000, 0x29, 1, 0, 15),
        (0x0630_0E6B, 0x01BC_9780, 0x0630_0E02, 0x0000_0000, 0x29, 1, 0, 15),
        (0x0630_0EE2, 0x0135_DB40, 0x0630_0EAD, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x0630_0F3E, 0x0135_DB40, 0x0630_0F16, 0x004A_0049, 0x39, 2, 0, 0),
        (0x0630_100A, 0x01BC_9780, 0x0630_0FA1, 0x004A_004A, 0x39, 1, 0, 15),
        (0x0630_107A, 0x0135_DB40, 0x0630_104C, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x0630_10D2, 0x0135_DB40, 0x0630_10AE, 0x0049_0046, 0x36, 2, 0, 0),
        (0x0630_112A, 0x0135_DB40, 0x0630_1106, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x0630_1186, 0x0135_DB40, 0x0630_1162, 0x0049_0046, 0x39, 2, 0, 0),
        (0x0630_1252, 0x0135_DB40, 0x0630_122A, 0x004A_0046, 0x2A, 4, 0, 0),
        (0x0630_1314, 0x01BC_9780, 0x0630_12AB, 0x004A_0046, 0x1C, 1, 0, 15),
        (0x0630_14A9, 0x0135_DB40, 0x0630_147A, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x0630_1582, 0x0135_DB40, 0x0630_1551, 0x0049_0046, 0x2A, 4, 0, 0),
        (0x0630_17E3, 0x0135_DB40, 0x0630_17BF, 0x0049_0049, 0x39, 2, 0, 0),
        (0x0630_1843, 0x0135_DB40, 0x0630_181B, 0x0049_0046, 0x39, 2, 0, 0),
        (0x0630_191D, 0x01BC_9780, 0x0630_18AD, 0x004A_004A, 0x2A, 1, 0, 15),
        (0x0630_1964, 0x01BC_A490, 0x0630_18AD, 0x004A_004A, 0x2A, 1, 0, 15),
        (0x0630_1A26, 0x01BC_9780, 0x0630_19BD, 0x004A_004A, 0x1A, 1, 0, 15),
        (0x0630_1AEF, 0x01BC_9780, 0x0630_1A86, 0x004A_004A, 0x1A, 1, 0, 15),
        (0x0630_1BB8, 0x01BC_9780, 0x0630_1B4F, 0x004A_004A, 0x3E, 1, 0, 15),
    ];

    #[test]
    fn w2_04_c07_views_use_existing_root_and_view_owners() {
        use crate::startup_prim_rawview::{self as raw, Recipe, RootGeometry};
        use crate::startup_prim_texfamily::{self as tex, Desc, ViewReq};

        let image = 0x7_0000_0000usize;
        let address = |ret: u32| image + PE + ret as usize;
        let mut routes = [0; 5];
        assert!(W2_04_VIEWS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(ret, sink, root, key, fmt, span, first, count) in W2_04_VIEWS {
            match (sink, key) {
                (raw::RAW_VIEW_ENTRY, 1..) => {
                    assert_eq!(unsafe { base_caller(image, BUFFER_ENTRY, address(root), 0) }, Some(root));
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
                (0x01BC_9780 | 0x01BC_A490, _) => {
                    assert!(tex::return_admitted(image, address(root)), "C07 root {root:08X}");
                    if sink == 0x01BC_A490 {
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
                    routes[base + usize::from(sink == 0x01BC_A490)] += 1;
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
                base_caller(image, TEXTURE_ENTRY, image + PE + 0x041e_b2f5, 0),
                Some(0x041e_b2f5)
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
        set(&mut spill, spill::RET, (image + PE + 0x0252_2f5b) as u64);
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
                test_entry(image, TEXTURE_ENTRY, s, tex, 0),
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
                test_entry(image, TEXTURE_ENTRY, s, tex, 0),
                STOCK
            );
            spill[spill::RDI / 8] = 0x0021_0020;
            spill[spill::RET / 8] = (image + PE + 0x0386_958e) as u64; // ph_g4 C11 site
            assert_eq!(
                test_entry(image, TEXTURE_ENTRY, s, tex, 0),
                STOCK
            );
            assert_eq!(
                test_entry(image, 0x0135_db40, s, tex, 0),
                STOP
            );
            assert!(STOCK_ARGS.with(|a| a.borrow().is_empty()));
            // Buffer arm: override 0xFF selects CL, prior is the first stack argument.
            spill[spill::RET / 8] = (image + PE + 0x0424_aa9e) as u64;
            spill[spill::RSI / 8] = 0x40;
            spill[spill::RDX / 8] = 4;
            spill[spill::RCX / 8] = 0x2a;
            spill[spill::R8 / 8] = 0x88;
            spill[spill::R9 / 8] = 0xff;
            spill[spill::ARG0 / 8] = 0;
            spill[spill::RAX / 8] = 0xdead;
            assert_eq!(
                test_entry(image, BUFFER_ENTRY, s, fake_buffer as usize, 0),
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
        assert!(super::BUFFER_RETURNS.binary_search(&0x0386_c8e4).is_ok());
    }
}
// ---- end w2-09 ----

// ---------------------------------------------------------------- w2-07 census pin (r62 wave 2)
// Package w2-07 (C08 SR/denoising builder `063263F0`, root `064D2A90 > 06325480`): its keyed
// producers are admitted here, so the 12 raw views (`0135DB40`, `RDI = 0386BC10` result) resolve
// through this owner's buffer registry (raw-view `resolve_root` -> `Deferred { materialized: false }`
// -> `STATUS_LATE` -> `publish`), and the two `0386A690` wrappers' `[+8]` backings carry native
// storage for their `01BC9780` views (stock `0E3D1F10` queue -> row-252 drain). Every key is a
// non-zero pass interval: stack stores `06326C67..06326D7C` (slots `+0/+8/+10h` of `[rbx+100h..200h]`)
// and the immediates `4B004B` (`063292F4`), so no call takes the key-0 `025D58D0` arm. No code change.
#[cfg(test)]
mod w2_07_census {
    use super::*;

    /// (raw-view return word = site + 5, `0386BC10` return word, engine format).
    const BUFFERS: &[(u32, u32, u8)] = &[
        (0x0632_6FAC, 0x0632_6F6D, 0x2A), (0x0632_75A5, 0x0632_7563, 0x2A), (0x0632_771B, 0x0632_76E2, 0x2A),
        (0x0632_7797, 0x0632_775C, 0x39), (0x0632_7810, 0x0632_77D3, 0x39), (0x0632_8A51, 0x0632_8A18, 0x2A),
        (0x0632_8AC7, 0x0632_8A8D, 0x2A), (0x0632_8B29, 0x0632_8AF9, 0x2A), (0x0632_8B8B, 0x0632_8B5B, 0x2A),
        (0x0632_8BED, 0x0632_8BBD, 0x2A), (0x0632_8C79, 0x0632_8C39, 0x2A), (0x0632_9323, 0x0632_92F9, 0x2A),
    ];
    /// `0386A690` return words (view sites `06326F0A`, `063273E0`), both format 0x1A.
    const TEXTURES: &[u32] = &[0x0632_6E9A, 0x0632_7370];
    /// Engine formats of the keyed `01BC6540` roots published by `root_publish_bridge`
    /// (`0632702D` 22, `0632714A` 2A, `06327252` 29, `0632749F` 2A, `06327623` 39, `06328210` 0A,
    /// `06328952` 29, `06328ECF` 2A, `0632901B` 31) and of the `0386A690` textures (1A).
    const KEYED_TEXTURE_FORMATS: &[u8] = &[0x0A, 0x1A, 0x22, 0x29, 0x2A, 0x31, 0x39];

    #[test]
    fn w2_07_keyed_producers_are_admitted() {
        let image = 0x1_0000_0000usize;
        let extra = crate::startup_output::startup_row180_next2::extra_keyed_caller;
        for &(view_ret, ret, fmt) in BUFFERS {
            assert!(view_ret > ret && matches!(fmt, 0x2A | 0x39));
            assert_eq!(unsafe { admitted_caller(image, BUFFER_ENTRY, image + PE + ret as usize, 0, extra) }, Some(ret));
        }
        for &ret in TEXTURES {
            assert_eq!(unsafe { admitted_caller(image, TEXTURE_ENTRY, image + PE + ret as usize, 0, extra) }, Some(ret));
        }
        // 06327370 is in the base table; 06326E9A only through the row-180 next2 extra hook.
        assert!(TEXTURE_RETURNS.binary_search(&0x0632_7370).is_ok());
        assert!(TEXTURE_RETURNS.binary_search(&0x0632_6E9A).is_err());
        for &fmt in KEYED_TEXTURE_FORMATS {
            assert!(formats_shim::engine_format_to_vk(fmt, 0).is_some(), "format {fmt:#x}");
        }
        assert_eq!(BUFFERS.len(), 12);
    }
}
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
        assert!(KEY650_OUTER_RETURNS.contains(&0x0386_4d36));
        assert!(TEXTURE_RETURNS.contains(&0x062c_60c9));
        for ret in [0x0386_9eadu32, 0x0386_9f00, 0x0386_9f49, 0x0386_9fbb, 0x0386_a00b, 0x0386_a05b] {
            assert!(!TEXTURE_RETURNS.contains(&ret), "{ret:08X} claimed by the generic keyed arm");
            assert!(!KEY650_OUTER_RETURNS.contains(&ret));
        }
    }
}
// ---- end w2-17 ----
