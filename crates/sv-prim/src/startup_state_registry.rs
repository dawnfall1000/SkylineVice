//! Native draw-state and sampler registry keyed by the engine's own state
//! description (primitive PR2).
//!
//! Where the cut is. Four retail producers turn an *engine* state description
//! into console register words:
//!
//! | ELF | role | engine key | stock output |
//! |---|---|---|---|
//! | `0135D4B0` | `InternColorTargetWriteState` | 68 bytes (rdi) | cache id, 96-byte record of CB_BLEND pairs + write mask |
//! | `02F34470` | `InternDepthStencilState` | 24 bytes (rdi) | cache id, 48-byte record of DB_DEPTH/STENCIL words |
//! | `02F35760` | `InternRasterState` | 16 bytes (rdi) | cache id, 96-byte record of PA_SU/PA_CL words |
//! | `0394D3F0` | `PackSamplerDescriptorForSlot` | 36 bytes (rdi), slot (esi) | 16-byte S# at `[0E3BECD0]+16*slot` |
//!
//! The three interners are CPU caches (hash table + refcounts + a verbatim copy
//! of every key, see [`Interner`]). Their ids, dedup, growth, refcounts and the
//! key copy are title data that engine readers (`FlushRetailPendingDrawState`
//! 00129BB0, `HashRenderConfiguration` 0252EB20, the release/erase helpers
//! 085141E0/08513F10/085144A0) consume, so they stay stock. The console half
//! is the register image in the record. After explicit owner admission the miss
//! cuts skip register encoding, leave the guest CPU header and publication on
//! stock continuations, and zero the unused register area. The registry decodes
//! each distinct engine key and resolves `id -> stock key copy -> native state`.
//!
//! The sampler packer has no CPU object of its own to keep: it exists only to
//! write the S# into the legacy table whose base (`0E3BECD0`) is retired in the
//! native device cut, so stock would fault. The native device stage (which
//! replaces `InitializeAgcDeviceState`, the table's only allocator) claims it
//! through [`claim_sampler_table`]; the packer then records
//! `slot -> SamplerSpec` and returns without touching the table. When a live
//! table exists the stock body runs unchanged. With a null table and no claim
//! the packer stops at its thunk instead of faulting in the stock body.
//!
//! Evidence for every field below is in `target/handoff-state-registry.md`.
//! Where a mapping is an inference it is marked `inferred`; references: the
//! pinned AnyPS5 `GuestSamplerResource.cpp` decode and KytyPS5 gpu_defs.h
//! (hardware enumerations; they agree with the title's own tables).

use std::collections::{BTreeMap, HashMap};
use std::panic::catch_unwind;
use std::sync::Mutex;

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

pub const PE_SHIFT: usize = 0x10000;

/// Native statuses a thunk maps to a continuation.
pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;

// ---------------------------------------------------------------------------
// Guest layout (ELF VAs; the image maps VA + PE_SHIFT)
// ---------------------------------------------------------------------------

/// One stock interner table (header at `base`: u32 capacity, u32 count, hash
/// table pointer at +8, record pointers `+0x10+8*id`).
#[derive(Clone, Copy, Debug)]
pub struct Interner {
    pub base: usize,
    /// Offset of the verbatim key copy of id 0 (written on a miss only).
    pub key_off: usize,
    pub key_len: usize,
    /// Offset of the u16 refcount of id 0 (0 means the id is free).
    pub refcount_off: usize,
    pub ids: usize,
}

pub static COLOR: std::sync::LazyLock<Interner> = std::sync::LazyLock::new(|| Interner {
    base: sv_core::sym!("WitnessR51S11ProbesG86"),
    key_off: 0x1812,
    key_len: 68,
    refcount_off: 0x1010,
    ids: 512,
});
pub static DEPTH: std::sync::LazyLock<Interner> = std::sync::LazyLock::new(|| Interner {
    base: sv_core::sym!("StateRegistryDepthInternerBase_0E3851E0"),
    key_off: 0x0CBA,
    key_len: 24,
    refcount_off: 0x0880,
    ids: 270,
});
pub static RASTER: std::sync::LazyLock<Interner> = std::sync::LazyLock::new(|| Interner {
    base: sv_core::sym!("StateRegistryRasterInternerBase_0E384990"),
    key_off: 0x036C,
    key_len: 16,
    refcount_off: 0x0280,
    ids: 78,
});

/// `SamplerDescriptorCpuTable`: pointer to the 0x800-byte console S# table.
pub static SAMPLER_TABLE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SamplerDescriptorCpuTable"));
/// AGC global resource table, allocated only by `InitializeAgcDeviceState`
/// (`0851A1C5`) alongside [`SAMPLER_TABLE_CELL`].
pub static AGC_GLOBAL_TABLE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180GpuScratchGlobalTableCell"));

/// Unqueued diagnostic sink for lines emitted right before a likely fault.
/// The process stderr relay registers its direct writer here; without it
/// (fixtures, relay disabled) the line goes through `eprintln!`.
pub static DIRECT_LOG: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

fn direct_log(line: &str) {
    match DIRECT_LOG.get() {
        Some(write) => write(line),
        None => eprintln!("{line}"),
    }
}
/// 16-byte descriptors in the stock table (0x800 bytes).
pub const SAMPLER_SLOTS: u32 = 0x80;
/// Title constant pool read by the packer at `0394D453` (`flags >> 7` index).
pub static REDUCTION_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StateRegistryTablesAnchor20"));

const KIND_COLOR: u32 = 0;
const KIND_DEPTH: u32 = 1;
const KIND_RASTER: u32 = 2;

pub type ColorKey = [u8; 68];
pub type DepthKey = [u8; 24];
pub type RasterKey = [u8; 16];
pub type SamplerKey = [u8; 36];

// ---------------------------------------------------------------------------
// Shared startup descriptions: the existing renderer publication remains the
// owner; these helpers do not allocate another slot, record, or Vulkan object.
pub const DEFAULT_SAMPLER_KEY: SamplerKey = [
    0, 1, 1, 1, 0, 0, 0, 0, 1, 1, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0x40, 0x41,
];

pub fn default_sampler() -> (SamplerSpec, f32) {
    let spec = SamplerSpec::from_key(&DEFAULT_SAMPLER_KEY, &|index| {
        assert_eq!(index, 0);
        0
    });
    (
        spec.expect("verified default sampler key"),
        f32::from_bits(0x4140_0000),
    )
}

/// The stock key preserves eight channel requests even though the hardware
/// packet broadcasts slot zero when the independent-target bit is clear.
pub fn default_color_requests(mask: u8) -> [bool; 8] {
    std::array::from_fn(|slot| mask & (1 << slot) != 0)
}

pub fn default_blends() -> [AttachmentBlend; 12] {
    // Slot-zero bytes of the twelve original calls at 08544104..085442CB.
    // Other slots are irrelevant to effective state (independent byte zero).
    static BLENDS: std::sync::OnceLock<[AttachmentBlend; 12]> = std::sync::OnceLock::new();
    *BLENDS.get_or_init(|| {
        [
            [1, 2, 2, 1, 2, 2, 1, 15],
            [1, 5, 6, 1, 5, 6, 1, 15],
            [1, 2, 2, 2, 2, 2, 2, 15],
            [1, 2, 2, 4, 2, 2, 4, 15],
            [1, 2, 2, 5, 2, 2, 5, 15],
            [1, 2, 6, 1, 2, 6, 1, 15],
            [1, 5, 2, 1, 5, 2, 1, 15],
            [1, 5, 2, 3, 5, 2, 3, 15],
            [1, 2, 1, 1, 2, 2, 1, 15],
            [1, 5, 6, 1, 8, 2, 1, 15],
            [1, 2, 6, 1, 8, 2, 1, 15],
            [1, 5, 2, 1, 1, 2, 1, 15],
        ]
        .map(|slot| {
            let mut key = [0; 68];
            key[4..12].copy_from_slice(&slot);
            ColorBlendState::from_key(&key)
                .expect("verified startup blend key")
                .blends[0]
                .expect("enabled startup blend")
        })
    })
}

// ---------------------------------------------------------------------------
// Shared engine enumerations
// ---------------------------------------------------------------------------

/// Engine compare code, used by the depth, stencil and sampler keys. The stock
/// packers compute `(code-2) < 7 ? code-1 : 0` into the hardware enumeration
/// NEVER, LESS, EQUAL, LEQUAL, GREATER, NOTEQUAL, GEQUAL, ALWAYS.
pub fn compare_op(code: u8) -> vk::CompareOp {
    use vk::CompareOp as C;
    if code.wrapping_sub(2) < 7 {
        [
            C::LESS,
            C::EQUAL,
            C::LESS_OR_EQUAL,
            C::GREATER,
            C::NOT_EQUAL,
            C::GREATER_OR_EQUAL,
            C::ALWAYS,
        ][usize::from(code - 2)]
    } else {
        C::NEVER
    }
}

// ---------------------------------------------------------------------------
// Colour target write state (0135D4B0)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlendEq {
    pub src: vk::BlendFactor,
    pub dst: vk::BlendFactor,
    pub op: vk::BlendOp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AttachmentBlend {
    pub color: BlendEq,
    pub alpha: BlendEq,
}

/// Same shape as `startup_output::StartupColorState` so the published startup
/// defaults can be adopted field for field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ColorBlendState {
    /// Key `+1`: nonzero selects per-target data, zero broadcasts target 0.
    pub independent_targets: bool,
    pub blends: [Option<AttachmentBlend>; 8],
    /// RGBA write mask per target (bit0 R .. bit3 A).
    pub masks: [u8; 8],
    /// Any factor is a SRC1 factor (stock sets the record `+0x58` flag).
    pub dual_source: bool,
    /// Key `+0` and `+0x40..0x44`: hashed by the engine, no role recovered.
    pub opaque_head: u8,
}

/// Hardware blend factor to Vulkan (hardware codes are the AGC/GCN CB_BLEND
/// enumeration; KytyPS5 `Prospero::BlendFactor`).
fn hw_blend_factor(hw: u8) -> Option<vk::BlendFactor> {
    use vk::BlendFactor as F;
    Some(match hw {
        0x00 | 0x0b | 0x0c => F::ZERO, // 0x0b/0x0c (BOTH_*) are never produced by the title tables
        0x01 => F::ONE,
        0x02 => F::SRC_COLOR,
        0x03 => F::ONE_MINUS_SRC_COLOR,
        0x04 => F::SRC_ALPHA,
        0x05 => F::ONE_MINUS_SRC_ALPHA,
        0x06 => F::DST_ALPHA,
        0x07 => F::ONE_MINUS_DST_ALPHA,
        0x08 => F::DST_COLOR,
        0x09 => F::ONE_MINUS_DST_COLOR,
        0x0a => F::SRC_ALPHA_SATURATE,
        0x0d => F::CONSTANT_COLOR,
        0x0e => F::ONE_MINUS_CONSTANT_COLOR,
        0x0f => F::SRC1_COLOR,
        0x10 => F::ONE_MINUS_SRC1_COLOR,
        0x11 => F::SRC1_ALPHA,
        0x12 => F::ONE_MINUS_SRC1_ALPHA,
        _ => return None,
    })
}

/// Engine factor code. The stock tables (`09E8CE84/CDA0/CDEC/CED0` for the
/// dual-source path, `09E8CF1C/CE4C/CF54` + a switch for the plain path) are
/// all `hw = code - 1` for codes 1..=11 and 14..=19, zero for 12/13. The plain
/// path yields zero for every other code; the dual path indexes past its
/// tables for codes 0 and >=20, which has no defined result here.
fn engine_blend_factor(code: u8, dual: bool) -> Result<vk::BlendFactor> {
    let hw = match code {
        1..=11 | 14..=19 => code - 1,
        12 | 13 => 0,
        _ if !dual => 0,
        _ => bail!("blend factor code {code:#x} indexes past the dual-source tables"),
    };
    hw_blend_factor(hw).context("blend factor")
}

/// Engine blend op: tables `09E8CE38`/`09E8CF8C` hold 0, ADD.. as hardware
/// (ADD, SUBTRACT, MIN, MAX, REVERSE_SUBTRACT) for codes 1..=5 only.
fn engine_blend_op(code: u8) -> Result<vk::BlendOp> {
    Ok(match code {
        1 => vk::BlendOp::ADD,
        2 => vk::BlendOp::SUBTRACT,
        3 => vk::BlendOp::REVERSE_SUBTRACT,
        4 => vk::BlendOp::MIN,
        5 => vk::BlendOp::MAX,
        _ => bail!("blend op code {code:#x} indexes past the op tables"),
    })
}

impl ColorBlendState {
    /// Decode the 68-byte engine key. Slot `k` lives at `+4+8k`: `[0]` blend
    /// enable (==1), `[1..=3]` colour src/dst/op, `[4..=6]` alpha src/dst/op,
    /// `[7]` write mask.
    pub fn from_key(key: &ColorKey) -> Result<Self> {
        let independent = key[1] != 0;
        let slot_bytes =
            |slot: usize| -> &[u8] { &key[4 + 8 * (if independent { slot } else { 0 })..][..8] };
        let mut blends = [None; 8];
        let mut dual_source = false;
        let mut composite = 0u32;
        let mut masks = [0u8; 8];
        for slot in 0..8 {
            let s = slot_bytes(slot);
            let dual = [s[1], s[2], s[4], s[5]].iter().any(|f| f & 0xfc == 0x10);
            if s[0] == 1 {
                dual_source |= dual;
                blends[slot] = Some(AttachmentBlend {
                    color: BlendEq {
                        src: engine_blend_factor(s[1], dual)?,
                        dst: engine_blend_factor(s[2], dual)?,
                        op: engine_blend_op(s[3])?,
                    },
                    alpha: BlendEq {
                        src: engine_blend_factor(s[4], dual)?,
                        dst: engine_blend_factor(s[5], dual)?,
                        op: engine_blend_op(s[6])?,
                    },
                });
            }
            // The stock loop ORs the whole byte, shifted by 4 per target.
            composite |= u32::from(s[7]) << (4 * slot);
        }
        for (slot, mask) in masks.iter_mut().enumerate() {
            *mask = ((composite >> (4 * slot)) & 0xf) as u8;
        }
        Ok(Self {
            independent_targets: independent,
            blends,
            masks,
            dual_source,
            opaque_head: key[0],
        })
    }

    /// Vulkan attachment state for target `slot`.
    pub fn attachment(&self, slot: usize) -> vk::PipelineColorBlendAttachmentState {
        let state = vk::PipelineColorBlendAttachmentState::default().color_write_mask(
            vk::ColorComponentFlags::from_raw(u32::from(self.masks[slot])),
        );
        match self.blends[slot] {
            None => state.blend_enable(false),
            Some(b) => state
                .blend_enable(true)
                .src_color_blend_factor(b.color.src)
                .dst_color_blend_factor(b.color.dst)
                .color_blend_op(b.color.op)
                .src_alpha_blend_factor(b.alpha.src)
                .dst_alpha_blend_factor(b.alpha.dst)
                .alpha_blend_op(b.alpha.op),
        }
    }
}

// ---------------------------------------------------------------------------
// Depth / stencil state (02F34470)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StencilFace {
    pub fail: vk::StencilOp,
    pub pass: vk::StencilOp,
    pub depth_fail: vk::StencilOp,
    pub compare: vk::CompareOp,
    pub read_mask: u8,
    pub write_mask: u8,
    /// Hardware STENCILOPVAL: operand of the ADD/SUB ops. The test reference
    /// itself is supplied per draw (129BB0 `ApplyStencilReferenceToBothFaces`).
    pub op_value: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DepthStencilState {
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_compare: vk::CompareOp,
    pub stencil_test: bool,
    pub depth_bounds: bool,
    /// Key `+14` (DB_DEPTH_CONTROL.BACKFACE_ENABLE): separate back state.
    pub two_sided: bool,
    pub front: StencilFace,
    pub back: StencilFace,
    /// Bytes `+16/+17/+20/+21`: hashed, role unknown.
    pub opaque: [u8; 4],
}

/// `09C883E0`-family maps: engine code 1..=8 to hardware KEEP, ZERO,
/// REPLACE_TEST, ADD_CLAMP, SUB_CLAMP, INVERT, ADD_WRAP, SUB_WRAP. Anything
/// else leaves the stock default (hardware 1 = ZERO) in every field.
fn stencil_op(code: u8) -> vk::StencilOp {
    use vk::StencilOp as S;
    match code.wrapping_sub(1) {
        0 => S::KEEP,
        1 => S::ZERO,
        2 => S::REPLACE,
        3 => S::INCREMENT_AND_CLAMP,
        4 => S::DECREMENT_AND_CLAMP,
        5 => S::INVERT,
        6 => S::INCREMENT_AND_WRAP,
        7 => S::DECREMENT_AND_WRAP,
        _ => S::ZERO,
    }
}

impl DepthStencilState {
    pub fn from_key(key: &DepthKey) -> Result<Self> {
        ensure!(
            key[0] <= 1 && key[1] <= 1 && key[3] <= 1 && key[14] <= 1 && key[15] <= 1,
            "depth/stencil flag byte is not boolean; stock would add it into neighbouring bits"
        );
        Ok(Self {
            depth_test: key[0] == 1,
            depth_write: key[1] == 1,
            depth_compare: compare_op(key[2]),
            stencil_test: key[3] == 1,
            depth_bounds: key[15] == 1,
            two_sided: key[14] == 1,
            front: StencilFace {
                fail: stencil_op(key[6]),
                depth_fail: stencil_op(key[7]),
                pass: stencil_op(key[8]),
                compare: compare_op(key[9]),
                read_mask: key[4],
                write_mask: key[5],
                op_value: key[22],
            },
            back: StencilFace {
                fail: stencil_op(key[10]),
                depth_fail: stencil_op(key[11]),
                pass: stencil_op(key[12]),
                compare: compare_op(key[13]),
                read_mask: key[18],
                write_mask: key[19],
                op_value: key[23],
            },
            opaque: [key[16], key[17], key[20], key[21]],
        })
    }

    /// Vulkan description. The stencil reference is dynamic (set per draw), so
    /// it is zero here; the ADD/SUB operand is only representable as 1.
    pub fn to_vk(&self) -> Result<vk::PipelineDepthStencilStateCreateInfo<'static>> {
        let face = |f: &StencilFace| -> Result<vk::StencilOpState> {
            let uses_operand = [f.fail, f.pass, f.depth_fail].iter().any(|op| {
                matches!(
                    *op,
                    vk::StencilOp::INCREMENT_AND_CLAMP
                        | vk::StencilOp::DECREMENT_AND_CLAMP
                        | vk::StencilOp::INCREMENT_AND_WRAP
                        | vk::StencilOp::DECREMENT_AND_WRAP
                )
            });
            ensure!(
                !uses_operand || f.op_value == 1,
                "stencil ADD/SUB with operand {} has no Vulkan equivalent",
                f.op_value
            );
            Ok(vk::StencilOpState::default()
                .fail_op(f.fail)
                .pass_op(f.pass)
                .depth_fail_op(f.depth_fail)
                .compare_op(f.compare)
                .compare_mask(u32::from(f.read_mask))
                .write_mask(u32::from(f.write_mask))
                .reference(0))
        };
        let front = face(&self.front)?;
        let back = if self.two_sided {
            face(&self.back)?
        } else {
            front
        };
        Ok(vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(self.depth_test)
            .depth_write_enable(self.depth_write)
            .depth_compare_op(self.depth_compare)
            .depth_bounds_test_enable(self.depth_bounds)
            .stencil_test_enable(self.stencil_test)
            .front(front)
            .back(back)
            .min_depth_bounds(0.0)
            .max_depth_bounds(1.0))
    }
}

// ---------------------------------------------------------------------------
// Raster state (02F35760)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RasterState {
    pub polygon_mode: vk::PolygonMode,
    pub cull_mode: vk::CullModeFlags,
    /// Console FACE bit: key `+2 == 1` is counter-clockwise (hardware FACE 0).
    /// The draw lowerer owns the viewport flip.
    pub front_face: vk::FrontFace,
    /// Key `+3` as a signed byte: nonzero forces polygon offset on, and is the
    /// constant offset in hardware units (stored as f32 bits for hashing).
    pub bias_constant_bits: u32,
    pub force_bias: bool,
    /// Key `+8`: slope scale (stock stores it times 16, the hardware unit).
    pub bias_slope_bits: u32,
    /// Key `+4`: raw float register slot after the four POLY_OFFSET pairs
    /// (inferred: PA_SU_POLY_OFFSET_CLAMP).
    pub bias_clamp_bits: u32,
    /// Key `+12 == 0` clears the near/far clip-disable bits (inferred: depth clamp on).
    pub depth_clamp: bool,
    /// Key `+15` bit 2 controls the separate state+54/+5C pair at 02F35BB1.
    pub conservative: bool,
    /// 02F35B7E..91 copies key +15 bit 1 to context 0313 bit 0.
    pub overestimate: bool,
    pub opaque_flags: u8,
}

impl RasterState {
    pub fn from_key(key: &RasterKey) -> Result<Self> {
        let slope = f32::from_le_bytes(key[8..12].try_into().unwrap());
        let clamp = f32::from_le_bytes(key[4..8].try_into().unwrap());
        Ok(Self {
            polygon_mode: match key[0] {
                1 => vk::PolygonMode::POINT,
                2 => vk::PolygonMode::LINE,
                _ => vk::PolygonMode::FILL,
            },
            cull_mode: match key[1] {
                1 => vk::CullModeFlags::NONE,
                3 => vk::CullModeFlags::BACK,
                _ => vk::CullModeFlags::FRONT,
            },
            front_face: if key[2] == 1 {
                vk::FrontFace::COUNTER_CLOCKWISE
            } else {
                vk::FrontFace::CLOCKWISE
            },
            bias_constant_bits: f32::from(key[3] as i8).to_bits(),
            force_bias: key[3] != 0,
            bias_slope_bits: slope.to_bits(),
            bias_clamp_bits: clamp.to_bits(),
            depth_clamp: key[12] == 0,
            conservative: key[15] & 4 != 0,
            overestimate: key[15] & 2 != 0,
            opaque_flags: key[15] & 1,
        })
    }

    pub fn bias_enabled(&self) -> bool {
        self.force_bias || f32::from_bits(self.bias_slope_bits) != 0.0
    }

    pub fn to_vk(&self) -> vk::PipelineRasterizationStateCreateInfo<'static> {
        vk::PipelineRasterizationStateCreateInfo::default()
            .depth_clamp_enable(self.depth_clamp)
            .rasterizer_discard_enable(false)
            .polygon_mode(self.polygon_mode)
            .cull_mode(self.cull_mode)
            .front_face(self.front_face)
            .depth_bias_enable(self.bias_enabled())
            .depth_bias_constant_factor(f32::from_bits(self.bias_constant_bits))
            .depth_bias_clamp(f32::from_bits(self.bias_clamp_bits))
            .depth_bias_slope_factor(f32::from_bits(self.bias_slope_bits))
            .line_width(1.0)
    }
}

// ---------------------------------------------------------------------------
// Sampler (0394D3F0)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Border {
    TransparentBlack,
    OpaqueBlack,
    OpaqueWhite,
    /// f32 bits; the stock packer dedups these in a 4096-entry table at 0E3BF370.
    Custom([u32; 4]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SamplerSpec {
    pub mag: vk::Filter,
    pub min: vk::Filter,
    pub mipmap: vk::SamplerMipmapMode,
    pub address: [vk::SamplerAddressMode; 3],
    /// LOD_BIAS_SEC: signed, 1/16 units, clamped to -32..=31 by the packer.
    pub lod_bias_sixteenths: i8,
    /// `Some(ratio)` only when the filter is the anisotropic one.
    pub anisotropy: Option<u8>,
    pub compare: Option<vk::CompareOp>,
    pub border: Border,
    pub reduction: vk::SamplerReductionMode,
}

pub const SAMPLER_MAX_LOD: f32 = 4095.0 / 256.0;

fn engine_address_mode(code: u8) -> Result<vk::SamplerAddressMode> {
    use vk::SamplerAddressMode as A;
    // Tables 09E8CFA0/CFF0/CFC8 hold hardware CLAMP 0,1,2,6,3 for codes 1..=5.
    Ok(match code {
        1 => A::REPEAT,
        2 => A::MIRRORED_REPEAT,
        3 => A::CLAMP_TO_EDGE,
        4 => A::CLAMP_TO_BORDER,
        5 => A::MIRROR_CLAMP_TO_EDGE,
        _ => bail!("sampler address code {code:#x} indexes past the axis tables"),
    })
}

impl SamplerSpec {
    /// Decode the 36-byte engine sampler description: `+1/+2/+3` address axes
    /// (U/V/W), `+4` LOD bias f32, `+8` anisotropy (`& 0x1f`), `+9` compare,
    /// `+10` u16 flags (bit0 linear mip, bit2 linear mag, bit4 linear min,
    /// bit6 anisotropic filter, bit7 compare enable, `>> 7` selects the
    /// reduction mode through `reduction_table`), `+12` border RGBA f32x4.
    /// `+0` (slot tag), `+0x1c` and `+0x20` are identity only: the packer never
    /// reads the last two and the LOD range is fixed at 0..4095/256.
    pub fn from_key(
        key: &SamplerKey,
        reduction_table: &dyn Fn(usize) -> u32,
    ) -> Result<Self> {
        use vk::{Filter as F, SamplerMipmapMode as M};
        let flags = u16::from_le_bytes([key[10], key[11]]);
        let address = [
            engine_address_mode(key[1])?,
            engine_address_mode(key[2])?,
            engine_address_mode(key[3])?,
        ];
        let aniso_filter = flags & 0x40 != 0;
        let class = match key[8] & 0x1f {
            0..=1 => 0u8,
            2..=3 => 1,
            4..=7 => 2,
            8..=15 => 3,
            _ => 4,
        };
        let (mag, min) = if aniso_filter {
            (F::LINEAR, F::LINEAR)
        } else {
            (
                if flags & 0x04 != 0 {
                    F::LINEAR
                } else {
                    F::NEAREST
                },
                if flags & 0x10 != 0 {
                    F::LINEAR
                } else {
                    F::NEAREST
                },
            )
        };
        let mipmap = if flags & 1 != 0 {
            M::LINEAR
        } else {
            M::NEAREST
        };
        let reduction_index = usize::from(flags >> 7);
        ensure!(
            reduction_index < 9,
            "sampler reduction index is outside the verified pool"
        );
        let reduction = match reduction_table(reduction_index) & 3 {
            0 => vk::SamplerReductionMode::WEIGHTED_AVERAGE,
            1 => vk::SamplerReductionMode::MIN,
            2 => vk::SamplerReductionMode::MAX,
            other => bail!("reduction mode {other} is reserved"),
        };
        ensure!(
            reduction == vk::SamplerReductionMode::WEIGHTED_AVERAGE || mipmap == M::NEAREST,
            "min/max reduction with a linear mip filter is undefined on the console"
        );
        // cvttss2si(bias * 16) truncated to a byte; below -31 the packer stores -32.
        let scaled = {
            let v = f32::from_le_bytes(key[4..8].try_into().unwrap()) * 16.0;
            if v.is_nan() || v >= 2147483648.0 || v < -2147483648.0 {
                i32::MIN
            } else {
                v as i32
            }
        };
        let byte = scaled as i8;
        let lod_bias_sixteenths = (if byte >= -31 { byte } else { -32 }).min(31);
        let rgba: [u32; 4] = std::array::from_fn(|i| {
            u32::from_le_bytes(key[12 + 4 * i..16 + 4 * i].try_into().unwrap())
        });
        let f = |bits: u32| f32::from_bits(bits);
        let border = if rgba.iter().all(|&b| f(b) == 1.0) {
            Border::OpaqueWhite
        } else if f(rgba[0]) == 0.0 && f(rgba[1]) == 0.0 && f(rgba[2]) == 0.0 {
            if f(rgba[3]) == 1.0 {
                Border::OpaqueBlack
            } else if f(rgba[3]) == 0.0 {
                Border::TransparentBlack
            } else {
                Border::Custom(rgba)
            }
        } else {
            Border::Custom(rgba)
        };
        let reads_border = address.contains(&vk::SamplerAddressMode::CLAMP_TO_BORDER);
        Ok(Self {
            mag,
            min,
            mipmap,
            address,
            lod_bias_sixteenths,
            anisotropy: (aniso_filter && class > 0).then(|| 1u8 << class),
            compare: (flags & 0x80 != 0).then(|| compare_op(key[9])),
            // The title encodes the border type regardless; only a border axis reads it.
            border: if reads_border {
                border
            } else {
                Border::TransparentBlack
            },
            reduction,
        })
    }

    pub fn mip_lod_bias(&self) -> f32 {
        f32::from(self.lod_bias_sixteenths) / 16.0
    }
}

/// What the device the sampler is created on actually enabled.
#[derive(Clone, Copy, Debug, Default)]
pub struct SamplerCaps {
    /// `Some(maxSamplerAnisotropy)` when `samplerAnisotropy` is enabled.
    pub anisotropy: Option<f32>,
    /// `maxSamplerLodBias` from the selected physical device.
    pub max_lod_bias: f32,
    /// Both `customBorderColors` and `customBorderColorWithoutFormat` enabled.
    pub custom_border: bool,
    /// `samplerFilterMinmax` (core 1.2) enabled.
    pub minmax: bool,
    /// `samplerMirrorClampToEdge` (core 1.2) enabled.
    pub mirror_clamp: bool,
}

/// Create the Vulkan sampler for `spec`. Requirements the device lacks fail
/// here (Vulkan spec, `VkSamplerCreateInfo` valid usage); nothing is approximated.
pub fn create_sampler(
    device: &Device,
    caps: &SamplerCaps,
    spec: &SamplerSpec,
) -> Result<vk::Sampler> {
    ensure!(
        spec.mip_lod_bias().abs() <= caps.max_lod_bias,
        "sampler LOD bias exceeds device limit"
    );
    let mut border_color = vk::BorderColor::FLOAT_TRANSPARENT_BLACK;
    let mut custom =
        vk::SamplerCustomBorderColorCreateInfoEXT::default().format(vk::Format::UNDEFINED);
    match spec.border {
        Border::TransparentBlack => {}
        Border::OpaqueBlack => border_color = vk::BorderColor::FLOAT_OPAQUE_BLACK,
        Border::OpaqueWhite => border_color = vk::BorderColor::FLOAT_OPAQUE_WHITE,
        Border::Custom(bits) => {
            ensure!(
                caps.custom_border,
                "custom border colour needs VK_EXT_custom_border_color"
            );
            border_color = vk::BorderColor::FLOAT_CUSTOM_EXT;
            custom = custom.custom_border_color(vk::ClearColorValue {
                float32: bits.map(f32::from_bits),
            });
        }
    }
    if spec
        .address
        .contains(&vk::SamplerAddressMode::MIRROR_CLAMP_TO_EDGE)
    {
        ensure!(
            caps.mirror_clamp,
            "mirror-clamp-to-edge needs samplerMirrorClampToEdge"
        );
    }
    let reduced = spec.reduction != vk::SamplerReductionMode::WEIGHTED_AVERAGE;
    if reduced {
        ensure!(caps.minmax, "min/max reduction needs samplerFilterMinmax");
        ensure!(
            spec.compare.is_none(),
            "reduction mode and depth compare cannot be combined"
        );
    }
    let anisotropy = match spec.anisotropy {
        None => None,
        Some(ratio) => {
            let max = caps
                .anisotropy
                .context("anisotropic filter needs samplerAnisotropy")?;
            let ratio = f32::from(ratio);
            ensure!(ratio <= max, "sampler anisotropy exceeds device limit");
            Some(ratio)
        }
    };
    let mut reduction =
        vk::SamplerReductionModeCreateInfo::default().reduction_mode(spec.reduction);
    let mut info = vk::SamplerCreateInfo::default()
        .mag_filter(spec.mag)
        .min_filter(spec.min)
        .mipmap_mode(spec.mipmap)
        .address_mode_u(spec.address[0])
        .address_mode_v(spec.address[1])
        .address_mode_w(spec.address[2])
        .mip_lod_bias(spec.mip_lod_bias())
        .anisotropy_enable(anisotropy.is_some())
        .max_anisotropy(anisotropy.unwrap_or(1.0))
        .compare_enable(spec.compare.is_some())
        .compare_op(spec.compare.unwrap_or(vk::CompareOp::NEVER))
        .min_lod(0.0)
        .max_lod(SAMPLER_MAX_LOD)
        .border_color(border_color)
        .unnormalized_coordinates(false);
    if reduced {
        info = info.push_next(&mut reduction);
    }
    if matches!(spec.border, Border::Custom(_)) {
        info = info.push_next(&mut custom);
    }
    unsafe { device.create_sampler(&info, None) }
        .context("create native sampler from engine description")
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

struct Entry<T> {
    state: Result<T, String>,
    observed: u64,
}

struct SamplerSlot {
    key: SamplerKey,
    spec: Result<SamplerSpec, String>,
    claimed: bool,
}

#[derive(Default)]
struct Registry {
    image: usize,
    colors: HashMap<ColorKey, Entry<ColorBlendState>>,
    depths: HashMap<DepthKey, Entry<DepthStencilState>>,
    rasters: HashMap<RasterKey, Entry<RasterState>>,
    slots: BTreeMap<u32, SamplerSlot>,
    sampler_owner: bool,
    draw_owner: bool,
    owned_records: HashMap<(u32, u32), usize>,
    /// (device handle, spec) -> sampler. Spec-deduplicated across slots.
    samplers: HashMap<(u64, SamplerSpec), vk::Sampler>,
    /// Full native banks, invalidated on a change to any slot key.
    sampler_banks: HashMap<u64, std::sync::Arc<[vk::Sampler]>>,
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

fn with_registry<T>(image: usize, work: impl FnOnce(&mut Registry) -> Result<T>) -> Result<T> {
    let mut guard = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    let registry = guard.get_or_insert_with(|| Registry {
        image,
        ..Registry::default()
    });
    ensure!(
        registry.image == image,
        "state registry bound to another title image ({:#x}, asked {image:#x})",
        registry.image
    );
    work(registry)
}

/// # Safety
/// `image` maps the title at `VA + PE_SHIFT`; `va..va+N` must be readable.
unsafe fn read_guest<const N: usize>(image: usize, va: usize) -> [u8; N] {
    unsafe { ((image + va + PE_SHIFT) as *const [u8; N]).read_unaligned() }
}

/// # Safety
/// As [`read_guest`]; `image` must be the title image.
unsafe fn guest_reduction(image: usize) -> impl Fn(usize) -> u32 {
    move |idx| u32::from_le_bytes(unsafe { read_guest::<4>(image, (*REDUCTION_TABLE) + 4 * idx) })
}

/// The published record pointer of a live ID; free IDs have zero references.
///
/// # Safety
/// `image` must be the title image with the interner tables mapped.
unsafe fn live_record(image: usize, table: Interner, id: u32) -> Option<usize> {
    let id = id as usize;
    if id >= table.ids {
        return None;
    }
    let refs = u16::from_le_bytes(unsafe {
        read_guest::<2>(image, table.base + table.refcount_off + 2 * id)
    });
    let record =
        usize::from_le_bytes(unsafe { read_guest::<8>(image, table.base + 0x10 + 8 * id) });
    (refs != 0 && record != 0).then_some(record)
}

/// The authoritative stock key for the ID, including on stock hash collisions.
unsafe fn live_key<const N: usize>(image: usize, table: Interner, id: u32) -> Option<[u8; N]> {
    if N != table.key_len {
        return None;
    }
    unsafe { live_record(image, table, id)? };
    Some(unsafe { read_guest::<N>(image, table.base + table.key_off + N * id as usize) })
}

macro_rules! observe_fn {
    ($name:ident, $field:ident, $key:ty, $state:ty) => {
        fn $name(registry: &mut Registry, key: &$key) {
            let entry = registry.$field.entry(*key).or_insert_with(|| Entry {
                state: <$state>::from_key(key).map_err(|e| format!("{e:#}")),
                observed: 0,
            });
            entry.observed += 1;
        }
    };
}
observe_fn!(observe_color, colors, ColorKey, ColorBlendState);
observe_fn!(observe_depth, depths, DepthKey, DepthStencilState);
observe_fn!(observe_raster, rasters, RasterKey, RasterState);

fn entry_state<T: Copy>(entry: &Entry<T>) -> Result<T> {
    entry.state.clone().map_err(|e| anyhow::anyhow!("{e}"))
}

/// Native colour state of the stock cache id `id`.
///
/// # Safety
/// `image` must be the title image.
pub unsafe fn color_state(image: usize, id: u32) -> Result<Option<ColorBlendState>> {
    let Some(key) = (unsafe { live_key::<68>(image, *COLOR, id) }) else {
        return Ok(None);
    };
    with_registry(image, |r| {
        observe_color_once(r, &key);
        entry_state(&r.colors[&key]).map(Some)
    })
}

/// Native depth/stencil state of the stock cache id `id`.
///
/// # Safety
/// `image` must be the title image.
pub unsafe fn depth_state(image: usize, id: u32) -> Result<Option<DepthStencilState>> {
    let Some(key) = (unsafe { live_key::<24>(image, *DEPTH, id) }) else {
        return Ok(None);
    };
    with_registry(image, |r| {
        r.depths.entry(key).or_insert_with(|| Entry {
            state: DepthStencilState::from_key(&key).map_err(|e| format!("{e:#}")),
            observed: 0,
        });
        entry_state(&r.depths[&key]).map(Some)
    })
}

/// Native raster state of the stock cache id `id`.
///
/// # Safety
/// `image` must be the title image.
pub unsafe fn raster_state(image: usize, id: u32) -> Result<Option<RasterState>> {
    let Some(key) = (unsafe { live_key::<16>(image, *RASTER, id) }) else {
        return Ok(None);
    };
    with_registry(image, |r| {
        r.rasters.entry(key).or_insert_with(|| Entry {
            state: RasterState::from_key(&key).map_err(|e| format!("{e:#}")),
            observed: 0,
        });
        entry_state(&r.rasters[&key]).map(Some)
    })
}

fn observe_color_once(registry: &mut Registry, key: &ColorKey) {
    registry.colors.entry(*key).or_insert_with(|| Entry {
        state: ColorBlendState::from_key(key).map_err(|e| format!("{e:#}")),
        observed: 0,
    });
}

/// Native sampler description of console slot `slot`, as last packed.
pub fn sampler_spec(image: usize, slot: u32) -> Result<Option<SamplerSpec>> {
    with_registry(image, |r| match r.slots.get(&slot) {
        None => Ok(None),
        Some(s) => s.spec.clone().map(Some).map_err(|e| anyhow::anyhow!("{e}")),
    })
}

/// Coherent CPU snapshot of all published sampler specs. The caller owns any
/// Vulkan samplers it materializes from these values; no registry handle escapes.
pub fn sampler_specs(image: usize) -> Result<Vec<SamplerSpec>> {
    with_registry(image, |r| {
        (0..SAMPLER_SLOTS).map(|slot| {
            let entry = r.slots.get(&slot)
                .with_context(|| format!("global sampler bank slot {slot} not published"))?;
            let mut spec = entry.spec.clone().map_err(|e| anyhow::anyhow!("{e}"))?;
            // Global-bank binder rejects Dref instructions; compare use is not inferred.
            spec.compare = None;
            Ok(spec)
        }).collect()
    })
}

/// Vulkan sampler of engine slot `slot`. The binding, not the packed compare
/// bits, determines whether the shader performs depth comparison. Dedup is by
/// the effective description (including compare use) and the Vulkan device.
pub fn sampler_for_slot(
    device: &Device,
    caps: &SamplerCaps,
    image: usize,
    slot: u32,
    depth_compare_binding: bool,
) -> Result<Option<vk::Sampler>> {
    with_registry(image, |r| sampler_in_registry(r, device, caps, slot, depth_compare_binding))
}

/// Compare and acquire under one lock: a later interner publication must not
/// substitute a different sampler for a receipt's selected slot.
pub fn sampler_for_published_slot(
    device: &Device, caps: &SamplerCaps, image: usize, slot: u32, expected: &SamplerSpec,
) -> Result<vk::Sampler> {
    ensure!(slot < SAMPLER_SLOTS, "engine sampler ID {slot} outside the bank");
    with_registry(image, |r| {
        let current = r.slots.get(&slot).with_context(|| format!("engine sampler ID {slot} not published"))?;
        // The engine's interned sampler state for this ID is the authority (it follows the
        // title's settings and re-interning); the caller's expectation is a prediction made
        // from the fill's control word. A difference is observed once and the published
        // state is used.
        let published = current.spec.as_ref().map_err(|error| anyhow::anyhow!("{error}"))?;
        if published != expected {
            sv_core::startup_guard_log::observe_once("published sampler differs from the fill's predicted state", u64::from(slot), || {
                format!("sampler ID {slot}: published {published:?}, predicted {expected:?}; the published state is used")
            });
        }
        sampler_in_registry(r, device, caps, slot, false)?.context("validated sampler slot disappeared")
    })
}

fn sampler_in_registry(
    r: &mut Registry, device: &Device, caps: &SamplerCaps, slot: u32, depth_compare_binding: bool,
) -> Result<Option<vk::Sampler>> {
    use ash::vk::Handle;
    let Some(spec) = r.slots.get(&slot).map(|s| s.spec.clone()) else {
        return Ok(None);
    };
    let mut spec = spec.map_err(|e| anyhow::anyhow!("{e}"))?;
    spec.compare = depth_compare_binding.then_some(spec.compare.unwrap_or(vk::CompareOp::NEVER));
    let key = (device.handle().as_raw(), spec);
    if let Some(&sampler) = r.samplers.get(&key) {
        return Ok(Some(sampler));
    }
    let sampler = create_sampler(device, caps, &spec)?;
    r.samplers.insert(key, sampler);
    Ok(Some(sampler))
}

/// A coherent snapshot of the 0x80 native slots. No shader-side proof bounds
/// selection to observed slots yet, so refuse holes (including slot zero).
/// The handles are owned by the registry until the device is idle at retirement.
pub fn sampler_bank(
    device: &Device, caps: &SamplerCaps, image: usize,
) -> Result<std::sync::Arc<[vk::Sampler]>> {
    use ash::vk::Handle;
    with_registry(image, |r| {
        let owner = device.handle().as_raw();
        if let Some(bank) = r.sampler_banks.get(&owner) {
            return Ok(bank.clone());
        }
        let mut bank = Vec::with_capacity(SAMPLER_SLOTS as usize);
        for slot in 0..SAMPLER_SLOTS {
            bank.push(sampler_in_registry(r, device, caps, slot, false)
                .with_context(|| format!("global sampler bank slot {slot} cannot be represented"))?
                .with_context(|| format!("global sampler bank slot {slot} has not been published"))?);
        }
        let bank: std::sync::Arc<[_]> = bank.into();
        r.sampler_banks.insert(owner, bank.clone());
        Ok(bank)
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub colors: usize,
    pub depths: usize,
    pub rasters: usize,
    pub sampler_slots: usize,
    pub sampler_specs: usize,
    pub vk_samplers: usize,
    pub observed: u64,
}

pub fn stats(image: usize) -> Stats {
    with_registry(image, |r| {
        let mut specs: Vec<&SamplerSpec> = r
            .slots
            .values()
            .filter_map(|s| s.spec.as_ref().ok())
            .collect();
        specs.sort_by_key(|s| format!("{s:?}"));
        specs.dedup();
        Ok(Stats {
            colors: r.colors.len(),
            depths: r.depths.len(),
            rasters: r.rasters.len(),
            sampler_slots: r.slots.len(),
            sampler_specs: specs.len(),
            vk_samplers: r.samplers.len(),
            observed: r.colors.values().map(|e| e.observed).sum::<u64>()
                + r.depths.values().map(|e| e.observed).sum::<u64>()
                + r.rasters.values().map(|e| e.observed).sum::<u64>(),
        })
    })
    .unwrap_or_default()
}

/// Device teardown (device idle): destroy the samplers, drop every record.
/// Returns whether the registry held anything.
pub fn retire_device(device: &Device) -> bool {
    let mut guard = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    use ash::vk::Handle;
    let Some(registry) = guard.as_mut() else {
        return false;
    };
    let handle = device.handle().as_raw();
    registry.sampler_banks.remove(&handle);
    let mut retired = false;
    registry.samplers.retain(|(owner, _), sampler| {
        if *owner != handle {
            return true;
        }
        unsafe { device.destroy_sampler(*sampler, None) };
        retired = true;
        false
    });
    if registry.samplers.is_empty() {
        *guard = None;
        return true;
    }
    retired
}

// ---------------------------------------------------------------------------
// Bridges called by the PE thunks
// ---------------------------------------------------------------------------

/// Entry observer of the three interners (`kind` 0 colour, 1 depth, 2 raster).
/// Records the engine key and always lets the stock interner run: its ids,
/// dedup and tables are the engine-visible contract.
///
/// # Safety
/// `image` is the title image; `key` is the interner's `rdi` (readable for the
/// key size of `kind`).
pub unsafe extern "sysv64" fn skylinevice_state_registry_intern(
    image: *const u8,
    key: *const u8,
    kind: u32,
) -> u32 {
    catch_unwind(|| {
        if image.is_null() || key.is_null() {
            return STOP;
        }
        let result = with_registry(image.addr(), |r| {
            match kind {
                KIND_COLOR => observe_color(r, &unsafe { key.cast::<ColorKey>().read_unaligned() }),
                KIND_DEPTH => observe_depth(r, &unsafe { key.cast::<DepthKey>().read_unaligned() }),
                KIND_RASTER => {
                    observe_raster(r, &unsafe { key.cast::<RasterKey>().read_unaligned() })
                }
                _ => bail!("unknown interner kind {kind}"),
            }
            Ok(())
        });
        let _ = result;
        STOCK
    })
    .unwrap_or(STOP)
}

/// Called only by the owner that has retired the legacy table and owns its
/// descriptor consumers: the native device stage that replaces
/// `InitializeAgcDeviceState` (`0854399C -> 08517CA0`, whose `0851A3BB` is the
/// only allocating writer of `[0E3BECD0]`). A null guest cell alone does not
/// establish ownership. The claim lasts until the renderer has quiesced and
/// the registry is retired. The cell stays null: no table pointer is published.
/// # Safety
/// `image` is the title image. Every route that would use the absent
/// descriptor table must be native or guarded.
pub unsafe fn claim_sampler_table(image: usize) -> Result<()> {
    ensure!(image != 0, "missing title image");
    with_registry(image, |r| {
        let table =
            u64::from_le_bytes(unsafe { read_guest::<8>(image, *SAMPLER_TABLE_CELL) });
        ensure!(
            table == 0,
            "legacy sampler table [0E3BECD0]={table:#x} is live; the native owner cannot claim it"
        );
        r.sampler_owner = true;
        Ok(())
    })
}

fn publish_sampler_slot(r: &mut Registry, slot: u32, key: SamplerKey, spec: Result<SamplerSpec, String>, claimed: bool) {
    if !r.slots.get(&slot).is_some_and(|s| s.key == key && s.spec == spec) {
        r.sampler_banks.clear();
    }
    r.slots.insert(slot, SamplerSlot { key, spec, claimed });
}

/// Observe the packer's CPU inputs without reading or claiming its console table.
/// # Safety
/// `image` is the title image; `key` points at the 36-byte description.
pub unsafe extern "sysv64" fn skylinevice_state_registry_observe_sampler(
    image: *const u8, key: *const u8, slot: u32,
) {
    let _ = catch_unwind(|| {
        if image.is_null() || key.is_null() || slot >= SAMPLER_SLOTS {
            return;
        }
        let key = unsafe { key.cast::<SamplerKey>().read_unaligned() };
        let spec = SamplerSpec::from_key(&key, &unsafe { guest_reduction(image.addr()) })
            .map_err(|e| format!("{e:#}"));
        let _ = with_registry(image.addr(), |r| {
            publish_sampler_slot(r, slot, key, spec, false);
            Ok(())
        });
    });
}

/// Entry of `PackSamplerDescriptorForSlot` (all six callers: interner miss
/// `0394D33D`, PSML refresh `062E63FA/062E7BBC/062E9830/062ECE52`, LOD-bias
/// rebuild `08514677`). Native (1) only when the device stage has claimed the
/// retired table and the key and slot can be represented: the slot is
/// published to the registry and the stock body (S# words and the border
/// palette `0E3BF340/0E3BF360/0E3BF370`, which only this body touches) is
/// skipped. A live table always replays stock (0). With a null table every
/// other case stops (2) at the thunk UD2, since the stock body would fault.
///
/// # Safety
/// `image` is the title image; `key` points at the 36-byte description.
pub unsafe extern "sysv64" fn skylinevice_state_registry_pack_sampler(
    image: *const u8,
    key: *const u8,
    slot: u32,
) -> u32 {
    catch_unwind(|| {
        if image.is_null() || key.is_null() {
            return STOP;
        }
        let key = unsafe { key.cast::<SamplerKey>().read_unaligned() };
        let table =
            u64::from_le_bytes(unsafe { read_guest::<8>(image.addr(), (*SAMPLER_TABLE_CELL)) });
        let spec = SamplerSpec::from_key(&key, &unsafe { guest_reduction(image.addr()) })
            .map_err(|e| format!("{e:#}"));
        let key_error = spec.as_ref().err().cloned();
        // The S# table is allocated only by `InitializeAgcDeviceState`
        // (`0851A3A0`/`0851A3BB`). Its single caller `0854399C` is retargeted to
        // the native device stage, which claims the table explicitly through
        // [`claim_sampler_table`]. The ELF holds five direct `[0E3BECD0]` sites:
        // this load (`0394D3F7`), the retired initializer (`0851A3BB` write,
        // `0851A4DB` bank V# build) and the null-tolerant teardown
        // (`08532179` test/free, `085321C3` clear). The S# contents reach the GPU
        // only through that bank V#, whose shader reader is lowered by the
        // binder onto `sampler_bank`/`sampler_for_published_slot`.
        // `[0E3BF128]` is logged only; it does not decide ownership (a
        // discovery debugger sink can back it without allocating an S# table).
        let global =
            u64::from_le_bytes(unsafe { read_guest::<8>(image.addr(), (*AGC_GLOBAL_TABLE_CELL)) });
        let decision = with_registry(image.addr(), |r| {
            let admitted = r.sampler_owner && table == 0;
            if slot >= SAMPLER_SLOTS {
                // Stock would write past the 0x800-byte table.
                return Ok(if table == 0 { STOP } else { STOCK });
            }
            let claimed = admitted && spec.is_ok();
            publish_sampler_slot(r, slot, key, spec, claimed);
            Ok(if claimed {
                NATIVE
            } else if table == 0 {
                // Unrepresentable key under the owner, or no owner at all: the
                // stock body would fault on the null table. Stop at the thunk.
                STOP
            } else {
                STOCK
            })
        });
        let status = match &decision {
            Ok(status) => *status,
            Err(_) if table == 0 => STOP,
            Err(_) => STOCK,
        };
        static TRACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if TRACE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 8 {
            direct_log(&format!(
                "SkylineVice state registry pack_sampler call: slot {slot}, image {:#x}, table [0E3BECD0]={table:#x}, global [0E3BF128]={global:#x}, status {status}, registry {:?}",
                image.addr(),
                decision.as_ref().err().map(|e| format!("{e:#}"))
            ));
        }
        if status == STOP {
            // The thunk is about to UD2: record why, unqueued.
            let owner = REGISTRY
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .is_some_and(|r| r.image == image.addr() && r.sampler_owner);
            direct_log(&format!(
                "SkylineVice state registry pack_sampler stops over the null table [0E3BECD0]: slot {slot}, owner claimed {owner}, key error {:?}, global [0E3BF128]={global:#x}, image {:#x}, registry {:?}",
                key_error,
                image.addr(),
                decision.as_ref().err().map(|e| format!("{e:#}"))
            ));
        }
        status
    })
    .unwrap_or(STOP)
}

/// Reader guard for consumers of `SamplerDescriptorCpuTable[slot]`: 1 when the
/// slot is owned by the registry, 0 otherwise.
pub extern "sysv64" fn skylinevice_state_registry_sampler_is_native(
    image: *const u8,
    slot: u32,
) -> u32 {
    REGISTRY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|r| {
            r.image == image.addr()
                && r.sampler_owner
                && r.slots.get(&slot).is_some_and(|s| s.claimed)
        }) as u32
}

/// # Safety
/// The renderer owner must have replaced or guarded all console-image readers
/// for the lifetime of the live interner caches. Observe-only is the default.
pub unsafe fn claim_draw_records(image: usize) -> Result<()> {
    ensure!(image != 0, "missing title image");
    with_registry(image, |r| {
        r.draw_owner = true;
        Ok(())
    })
}

/// The allocating interner miss has constructed the CPU header and will still
/// publish the pointer, hash, key, and ID via its original continuation.
/// # Safety
/// `key` is the current title key, and `record` is a fresh writable title record
/// (48 bytes for depth, 96 otherwise) or null on the stock failure branch.
pub unsafe extern "sysv64" fn skylinevice_state_registry_record(
    image: *const u8,
    key: *const u8,
    record: *mut u8,
    kind: u32,
    id: u32,
) -> u32 {
    if image.is_null() || key.is_null() || record.is_null() {
        return STOCK;
    }
    catch_unwind(|| {
        with_registry(image.addr(), |r| {
            let identity = (kind, id);
            r.owned_records.remove(&identity);
            if !r.draw_owner {
                return Ok(STOCK);
            }
            let (len, color) = match kind {
                KIND_COLOR => {
                    let key = unsafe { key.cast::<ColorKey>().read_unaligned() };
                    let Some(state) = r.colors.get(&key).and_then(|e| e.state.as_ref().ok()) else {
                        return Ok(STOCK);
                    };
                    (96, Some(*state))
                }
                KIND_DEPTH => {
                    let key = unsafe { key.cast::<DepthKey>().read_unaligned() };
                    let Some(state) = r.depths.get(&key).and_then(|e| e.state.as_ref().ok()) else {
                        return Ok(STOCK);
                    };
                    if state.to_vk().is_err() {
                        return Ok(STOCK);
                    }
                    (48, None)
                }
                KIND_RASTER => {
                    let key = unsafe { key.cast::<RasterKey>().read_unaligned() };
                    let Some(state) = r.rasters.get(&key).and_then(|e| e.state.as_ref().ok())
                    else {
                        return Ok(STOCK);
                    };
                    if !f32::from_bits(state.bias_slope_bits).is_finite()
                        || !f32::from_bits(state.bias_clamp_bits).is_finite()
                    {
                        return Ok(STOCK);
                    }
                    (96, None)
                }
                _ => return Ok(STOCK),
            };
            r.owned_records.insert(identity, record.addr());
            unsafe { record.add(16).write_bytes(0, len - 16) };
            if let Some(state) = color {
                let mask = state
                    .masks
                    .iter()
                    .enumerate()
                    .fold(0, |all, (i, &m)| all | (u32::from(m) << (4 * i)));
                unsafe {
                    record.add(0x58).write(u8::from(state.dual_source));
                    record.add(0x5c).cast::<u32>().write_unaligned(mask);
                }
            }
            Ok(NATIVE)
        })
        .unwrap_or(STOCK)
    })
    .unwrap_or(STOP)
}

/// Reader guard: true only for a live record whose console payload was retired,
/// not a stock record which happens to have a mirrored engine description.
/// The caller must precede every read of the console payload with this check.
///
/// # Safety
/// `image` must be the title image.
pub unsafe extern "sysv64" fn skylinevice_state_registry_state_is_native(
    image: *const u8,
    kind: u32,
    id: u32,
) -> u32 {
    catch_unwind(|| {
        let image = image.addr();
        let registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
        let Some(r) = registry.as_ref().filter(|r| r.image == image) else {
            return 0;
        };
        let table = match kind {
            KIND_COLOR => *COLOR,
            KIND_DEPTH => *DEPTH,
            KIND_RASTER => *RASTER,
            _ => return 0,
        };
        u32::from(
            r.draw_owner
                && unsafe { live_record(image, table, id) }
                    .is_some_and(|record| r.owned_records.get(&(kind, id)) == Some(&record)),
        )
    })
    .unwrap_or(0)
}
