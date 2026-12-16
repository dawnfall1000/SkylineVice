//! Native material pass binder: entry cut of `ApplyEffectTechniqueBindingsToContext`
//! (`002EBB00`, E7 1.1, `002EBB00.c:28-635`) for the native thread render state block.
//!
//! # Why
//!
//! Effects served by the native registry (`startup_row180_passtables`) publish `+C78` entries that
//! are 16-byte [`PassHandle`](crate::startup_output::startup_row180_passtables)s. Stock `002EBB00`
//! compares the old and new pass's sub-objects `[pass+0x30..+0x48]` and bytes `[pass+0x50..+0x53]`
//! (`002EBB00.c:156-205`) before it binds anything, which reads past the end of a native handle.
//! This owner serves the whole function on the block: the pass is identified by address
//! (`native_pass_identity`, `native_pass_link`), never dereferenced. Outside the block the thunk
//! replays the stock prologue (`attach_ps5_world_material.py`).
//!
//! # Contract (ELF-verified offsets; `a1` = binding set, `a2` = ctx, `a3` = pass index)
//!
//! * `a1+0` effect `E`, `a1+8` constant sources (`u64[k3]`), `a1+16` texture handles (`u64[k0]`),
//!   `a1+48` prebuilt constant records (16 bytes `{ptr, epoch}`, `k3 + 1` entries) or 0.
//! * `ordinal = a3 + ((E+C68)[fs:-0x944 byte] >> 15 & 0x1FF)`; `pass = (E+C78)[ordinal]`
//!   (`002EBB3A..002EBB65`).
//! * Pass link: `ctx+121D8 != pass` -> `ctx+121D8 = pass`, `ctx+123B0 |= 0x700001F0FF` (the stock
//!   mask for a null old pass and the union of every per-stage mask; a handle has no stage
//!   sub-objects to compare).
//! * Fixed state (`002EBB79..002EBBE4`, `002EC0ED..002EC1C2`, `002EC218..`): `ctx+125D8 =
//!   E+C70 + 24*ordinal`; record byte `+10` = `f`; bit 0: `+6` -> `ctx+1221C` (u8, dirty bit 19 vs
//!   `ctx+1228C`), old -> `ctx+125E0`; bit 1: `+7 + 4*(f&0x40)` -> `ctx+1221E` (u16, bit 20 vs
//!   `ctx+1228E`), old -> `ctx+125E2`; bit 3: `+9` -> `ctx+12218` (u32, bit 25 vs `ctx+12288`),
//!   old -> `ctx+125E8`; bit 2: `+8 + 2*(f&0x80)` -> `ctx+12228` (u16, `ctx+123B2 |= 0x20`), old ->
//!   `ctx+125E4`. Order 0, 1, 3, 2 as in the ELF.
//! * Bind list: `L = *E` (parameter layout, `sv_effects::startup_effect_params`):
//!   `p = [L+0x60] + u16[[L+0x58] + 2*ordinal]` = `{id, flag, nA, A[nA], nD, D[nD]}`.
//!   Texture slot of `A[i]` = `u16[[L+0x30] + 2*A[i]]`; constant slot/size of `D[i]` =
//!   `u16[[L+0x28] + 2*D[i]]` / `u16[[L+0x18] + 2*D[i]]`. `L+0` = k3 count, `L+1` = k0 count.
//! * Path A (`a1+48 == 0`, `002EBB00.c:287-373`, `002EC5A0.c`): `flag != 0` and `n = E+CFD != 0`
//!   and `slot = word_E3F5362 != 0` -> publish `4n` zero bytes to `slot`; textures; constants from
//!   `a1[1][D[i]]`.
//! * Path B (`a1+48 != 0`, `002EBB00.c:375-626`): `id != 0xFF` selects the SH scalar.
//!   When every linked graphics stage excludes its dword, stamp the trailing epoch regardless
//!   of the flag and continue with textures and constants. The model path also snapshots the
//!   active structure, grass and layered model records before the same stamp. The generic prop_batch_slod
//!   mesh path snapshots the T32 1D image ID at +4 and publishes it with its binding set
//!   and effect when the bind commits. Paired prop_batch_lod stages share five image IDs.
//!   Other verified batch pairs use six to eight IDs with the mesh ID at +8,
//!   or twelve IDs with the mesh ID at +4 for two-layer materials.
//!   `id == 0xFF && flag != 0`: trailing record `prebuilt[k3].ptr` (`4n` bytes) into
//!   `word_E3F5362` when `n` and the slot are nonzero, then the epoch stamp
//!   `prebuilt[k3].epoch = RendererFrameEpoch`; `flag == 0`: neither. Textures. Constants from
//!   `prebuilt[D[i]].ptr` with `sz` bytes; every `D[i]` gets its epoch stamp (also for a null slot).
//! * Texture handle: plain pointer, or tagged (bit 63, 15-bit index at `[h & ~bit63] + 6` into
//!   `qword_E76F230` 16-byte entries; `min(low byte of +12, +14)` nonzero -> `[[entry]+40]`, else 0).
//!   Stores: `ctx+0x40+8g = h` when changed, `ctx+0x20 |= 1 << (slot&3)`, release cell
//!   `ctx+0xE780+8g = 0`, pending size `ctx+0x6200+2g = 0`.
//! * Constants route to the native publisher (`transient_publish`, arena copy, stock record stores);
//!   release cell `ctx+0xDAC0+8g = 0`, pending `ctx+0x7080+2g = 0`. No console segment refcount,
//!   rollover or release runs on the block.
//!
//! # Explicit limitations (named, counted refusals; stock is never replayed on the block)
//!
//! * Path B `id != 0xFF`: stock writes `(u32)prebuilt[k3].ptr - RendererLegacyStorageBaseInput` (an
//!   offset into the console legacy storage) as an SH user-data dword through
//!   `WriteComputeScalarArguments` / `CbSetShRegisterRangeDirect`. That value has no native meaning
//!   so scalar writes without a proven consumer return [`Refusal::PrebuiltScalarStorageRelative`].
//! * Every input outside the shapes above (non-native effect or pass, selector or ordinal out of
//!   range, null parameter layout, bind list outside the layout's list array, index outside the
//!   k0/k3 counts, slot group outside the context tables, null constant source or prebuilt record,
//!   tagged handle with a null index or entry object) is refused before any store is made: the call
//!   is answered (`handled = 1`) with nothing applied, logged once per reason and counted.
//! * Apply errors and unwinding panics restore the saved CPU state before refusal. The export
//!   invalidates the pass and pending recipe on refusal; arena uploads live until frame retirement.

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Result, ensure};

use super::title_mem::TitleMemory;
use super::transient_publish::{self, DECLINED, Handled, RawMemory};

/// ELF VA of the cut entry.
pub(crate) const ENTRY_VA: u32 = 0x002E_BB00;

// ------------------------------------------------------------------------- title layout

/// `fs:-0x944` (2372): technique selector byte.
const TLS_TECHNIQUE: usize = 0x944;

const E_LAYOUT: usize = 0x0;
const E_WORDS: usize = 0xC68;
const E_ROWS: usize = 0xC70;
const E_PASSES: usize = 0xC78;
/// `u16` technique count, `u16` pass count (`+CF8`, `+CFA`).
const E_TECHNIQUES: usize = 0xCF8;
const E_PASS_COUNT: usize = 0xCFA;
/// `+CFD` constant param-block size in dwords (the FXDB side-record flag byte).
const E_PARAM_DWORDS: usize = 0xCFD;
const ROW_BYTES: usize = 24;

const L_K3: usize = 0x00;
const L_K0: usize = 0x01;
const L_CONST_SIZES: usize = 0x18;
const L_CONST_SLOTS: usize = 0x28;
const L_TEXTURE_SLOTS: usize = 0x30;
const L_PASS_STARTS: usize = 0x58;
const L_LISTS: usize = 0x60;
const L_PASS_COUNT: usize = 0x68;
const L_LISTS_LEN: usize = 0x6A;

const SET_EFFECT: usize = 0;
const SET_CONSTANTS: usize = 8;
const SET_TEXTURES: usize = 16;
const SET_PREBUILT: usize = 48;
const PREBUILT_BYTES: usize = 16;
const PREBUILT_EPOCH: usize = 8;

const CTX_DIRTY: usize = 0x20;
const CTX_SLOTS_A: usize = 0x40;
const SLOT_A_GROUPS: usize = 1840;
const CTX_SLOTS_F: usize = 0x5540;
const CTX_PENDING_A: usize = 0x6200;
const CTX_PENDING_F: usize = 0x7080;
const CTX_CONST_RECORDS: usize = 0x73C0;
const CONST_RECORD_BYTES: usize = 0x40;
const CONST_GROUPS: usize = 408;
const CTX_RELEASE_CONST: usize = 0xDAC0;
const CTX_RELEASE_TEXTURE: usize = 0xE780;
const CTX_PASS: usize = 0x121D8;
const CTX_STATE_DIRTY: usize = 0x123B0;
const CTX_STATE_DIRTY_B2: usize = 0x123B2;
const CTX_PENDING_RECORD: usize = 0x125D8;
const PASS_CHANGED: u64 = 0x70_0001_F0FF;

const CTX_RASTER: usize = 0x1221C;
const CTX_RASTER_SHADOW: usize = 0x1228C;
const CTX_RASTER_OLD: usize = 0x125E0;
const CTX_DEPTH: usize = 0x1221E;
const CTX_DEPTH_SHADOW: usize = 0x1228E;
const CTX_DEPTH_OLD: usize = 0x125E2;
const CTX_STENCIL: usize = 0x12218;
const CTX_STENCIL_SHADOW: usize = 0x12288;
const CTX_STENCIL_OLD: usize = 0x125E8;
const CTX_MASK: usize = 0x12228;
const CTX_MASK_OLD: usize = 0x125E4;

/// `word_E3F5362`: trailing / zero-default constant slot id (`002EC064`, `002EC5A0`).
const TRAILING_SLOT_VA: u32 = 0x0E3F_5362;
/// `qword_E76F230`: tagged texture entry table (`002EC414`, `002EC4E1`).
const TAG_TABLE_VA: u32 = 0x0E76_F230;
/// `RendererFrameEpoch` (`002EBD64`, `002EBE96`).
const FRAME_EPOCH_VA: u32 = 0x0E7B_B964;

const TAG_BIT: u64 = 1 << 63;
const TAG_VIEW: usize = 40;

/// Zero source of the path-A default block (`002EC5A0` memsets a stack buffer of `4n` bytes).
static ZEROS: [u8; 4 * 256] = [0; 4 * 256];

// ---------------------------------------------------------------------------- refusals

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum Refusal {
    NoTls,
    UnreadableInput,
    EffectNotNative,
    SelectorOutOfRange,
    PassOutsideTechnique,
    OrdinalOutOfRange,
    NullPass,
    PassNotNative,
    NoPassLink,
    NoParameterLayout,
    BindListOutOfRange,
    TextureIndexOutOfRange,
    TextureSlotOutOfRange,
    TaggedTextureNullHandle,
    TaggedTextureNoTable,
    TaggedTextureNullEntry,
    ConstantIndexOutOfRange,
    ConstantSlotOutOfRange,
    NullConstantSource,
    NullPrebuiltRecord,
    /// Path B pass id byte `!= 0xFF`: a console legacy-storage offset written as an SH scalar.
    PrebuiltScalarStorageRelative,
    ApplyFailed,
    Panicked,
}

impl Refusal {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::NoTls => "no-title-tls",
            Self::UnreadableInput => "unreadable-input",
            Self::EffectNotNative => "effect-not-native",
            Self::SelectorOutOfRange => "technique-selector-out-of-range",
            Self::PassOutsideTechnique => "pass-index-outside-technique",
            Self::OrdinalOutOfRange => "pass-ordinal-out-of-range",
            Self::NullPass => "null-pass-entry",
            Self::PassNotNative => "pass-not-native-handle",
            Self::NoPassLink => "no-native-pass-link",
            Self::NoParameterLayout => "no-parameter-layout",
            Self::BindListOutOfRange => "bind-list-out-of-range",
            Self::TextureIndexOutOfRange => "texture-index-out-of-range",
            Self::TextureSlotOutOfRange => "texture-slot-out-of-range",
            Self::TaggedTextureNullHandle => "tagged-texture-null-handle",
            Self::TaggedTextureNoTable => "tagged-texture-no-table",
            Self::TaggedTextureNullEntry => "tagged-texture-null-entry",
            Self::ConstantIndexOutOfRange => "constant-index-out-of-range",
            Self::ConstantSlotOutOfRange => "constant-slot-out-of-range",
            Self::NullConstantSource => "null-constant-source",
            Self::NullPrebuiltRecord => "null-prebuilt-record",
            Self::PrebuiltScalarStorageRelative => "prebuilt-scalar-storage-relative",
            Self::ApplyFailed => "apply-failed",
            Self::Panicked => "panicked",
        }
    }
}

#[derive(Debug)]
pub(crate) struct Skip {
    pub reason: Refusal,
    pub detail: String,
}

fn skip<T>(reason: Refusal, detail: impl Into<String>) -> std::result::Result<T, Skip> {
    Err(Skip { reason, detail: detail.into() })
}

trait Read {
    fn or_skip(self, what: &str) -> std::result::Result<u64, Skip>;
}

impl<T: Into<u64>> Read for Result<T> {
    fn or_skip(self, what: &str) -> std::result::Result<u64, Skip> {
        self.map(Into::into).map_err(|error| Skip { reason: Refusal::UnreadableInput, detail: format!("{what}: {error:#}") })
    }
}

static SERVED: AtomicU64 = AtomicU64::new(0);
static COUNTS: Mutex<Option<HashMap<&'static str, u64>>> = Mutex::new(None);

fn note(skip: &Skip) {
    let reason = skip.reason.name();
    {
        let mut guard = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
        *guard.get_or_insert_with(HashMap::new).entry(reason).or_default() += 1;
    }
    sv_core::startup_guard_log::observe_once("native-material-bind-skip", skip.reason as u64, || {
        format!("SkylineVice 002EBB00 native material bind: {reason}: {} (logged once, counted)", skip.detail)
    });
}

/// Served calls and refusals by name (witness for the boot report).
pub(crate) fn counts() -> (u64, Vec<(&'static str, u64)>) {
    let guard = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
    let mut all: Vec<_> = guard.as_ref().map(|m| m.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default();
    all.sort();
    (SERVED.load(Ordering::Relaxed), all)
}

// ---------------------------------------------------------------------------- seams

/// Material span established by the linked graphics stages for this pass.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProxyLayout {
    Slod,
    Lod,
    Batch { count: usize, layered: usize },
}

/// Keep capture and descriptor remapping on the same verified word layout.
pub(super) fn batch_mesh_word(count: usize, layered: usize) -> Option<usize> {
    match (count, layered) {
        (6, 3) | (7, 3 | 4) | (8 | 9, 4) => Some(2),
        (12 | 13, 3) => Some(1),
        _ => None,
    }
}

/// Identity of native effects and passes (address matching only; nothing is dereferenced).
pub(crate) trait PassRegistry {
    fn effect_name(&self, image: usize, effect: usize) -> Option<&'static str>;
    /// `(effect name, pass ordinal)` of a published `+C78` handle.
    fn pass_identity(&self, image: usize, pass: usize) -> Option<(&'static str, usize)>;
    /// The FXDB link owner can link the handle.
    fn pass_link(&self, image: usize, pass: usize) -> std::result::Result<(), String>;
    /// True only when the linked scalar has no recipient in this graphics pass.
    fn inactive_graphics_scalar(&self, _image: usize, _pass: usize, _id: u8) -> bool {
        false
    }
    fn model_material_scalar(&self, _image: usize, _pass: usize) -> Option<ModelLayout> {
        None
    }
    fn proxy_material_scalar(&self, _image: usize, _pass: usize) -> Option<ProxyLayout> {
        None
    }
    fn read_model_bytes(&self, mem: &dyn TitleMemory, src: usize, bytes: &mut [u8]) -> Result<()> {
        mem.read(src, bytes)
    }
}

/// The native constant publisher (`PublishTransientShaderConstantRecord` on the block).
pub(crate) trait ConstantPublisher {
    fn publish(&mut self, mem: &mut dyn TitleMemory, ctx: usize, slot: u16, src: usize, bytes: u64) -> Result<()>;
}

// ---------------------------------------------------------------------------- the plan

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Op {
    /// Native publish of `bytes` from `src` into constant slot `slot`, then the release/pending cells.
    Constant { slot: u16, src: usize, bytes: u64 },
    /// Table-A store of `view` into texture slot `slot` (only when it differs).
    Texture { slot: u16, view: u64 },
    /// `RendererFrameEpoch` into the prebuilt record's epoch cell.
    Stamp { address: usize },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ModelLayout {
    FourLayer,
    Interior,
    SingleInterior,
    Structure,
    Grass { words: usize },
    Layered { words: usize, layered: usize },
}

fn wetness_identity(name: &str, ordinal: usize) -> Option<ModelLayout> {
    match (name, ordinal) {
        ("structure_lod_wetness", 0..=2) => Some(ModelLayout::Structure),
        ("terrain_lod_grass_wetness", 1..=3) => Some(ModelLayout::Grass { words: 4 }),
        ("terrain_lod_2lyr_grass_wetness", 1..=3) => Some(ModelLayout::Grass { words: 8 }),
        _ => None,
    }
}

// Two-layer variants read mesh word 1 and the array at USER11+C. The
// sixteen-word interior records also have cubes at USER11+10h/+2Ch.
// Pass, mesh and pixel (ordinal, code hash), USER[2] byte offset, layout.
type MaterialPair = (usize, (u32, u64), (u32, u64), u32, ModelLayout);
// world70h: only the pixel stage reads the trailing scalar. USER[2]+560h
// selects the table and USER[11]+0..40h spans seventeen material words.
const FOUR_LAYER_NAME: &str = "standard_uber_4lyr_spx_dm_hbb";
const FOUR_LAYER_PAIRS: &[MaterialPair] = &[
    (2, (5109, 0xa920_f5db_b8d1_9591), (5197, 0xbeed_2aca_e6c3_3d73), 0x560, ModelLayout::FourLayer),
    (5, (5110, 0xf3b3_26b3_7cde_754e), (5199, 0x87be_b392_5dc2_f03b), 0x560, ModelLayout::FourLayer),
    (6, (5109, 0xa920_f5db_b8d1_9591), (5198, 0x87be_b392_5dc2_f03b), 0x560, ModelLayout::FourLayer),
    (7, (5110, 0xf3b3_26b3_7cde_754e), (5199, 0x87be_b392_5dc2_f03b), 0x560, ModelLayout::FourLayer),
];

// City155: UV3 has the same prebuilt[2] scalar and USER[11]+0..40h
// record, but distinct pass ordinals and typed mip access sites.
const UV3_NAME: &str = "standard_uber_4lyr_spx_dm_hbb_uv3";
const UV3_PAIRS: &[MaterialPair] = &[
    (1, (5175, 0xdbf0_6805_8eb2_6666), (5192, 0x3300_1032_98b8_5793), 0x560, ModelLayout::FourLayer),
    (2, (5176, 0xff1f_99ca_3c8a_c437), (5193, 0x318d_3084_6e31_d592), 0x560, ModelLayout::FourLayer),
    (3, (5175, 0xdbf0_6805_8eb2_6666), (5194, 0x318d_3084_6e31_d592), 0x560, ModelLayout::FourLayer),
    (4, (5176, 0xff1f_99ca_3c8a_c437), (5193, 0x318d_3084_6e31_d592), 0x560, ModelLayout::FourLayer),
];

fn four_layer_pairs(name: &str) -> Option<&'static [MaterialPair]> {
    match name {
        FOUR_LAYER_NAME => Some(FOUR_LAYER_PAIRS),
        UV3_NAME => Some(UV3_PAIRS),
        _ => None,
    }
}

fn four_layer_pair(pairs: &[MaterialPair], ordinal: usize, mesh: (u32, u64), pixel: (u32, u64)) -> Option<ModelLayout> {
    pairs.iter().find_map(|&(pass, ms, ps, _, kind)| {
        ((ordinal, mesh, pixel) == (pass, ms, ps)).then_some(kind)
    })
}

fn four_layer_stages(mesh: &sv_shader::StageInput<'_>, pixel: &sv_shader::StageInput<'_>) -> bool {
    use sv_shader::Stage;
    (mesh.stage, mesh.key.family, mesh.user_sgprs) == (Stage::Vertex, 0, 11)
        && (pixel.stage, pixel.key.family, pixel.user_sgprs) == (Stage::Pixel, 1, 12)
}

/// PCs are relative to the mounted pixel body. The other accesses through
/// this same T32 path still use float sampled views.
pub(super) fn four_layer_sites(
    mesh: &sv_shader::StageInput<'_>,
    pixel: &sv_shader::StageInput<'_>,
) -> Option<([u32; 2], u32)> {
    if !four_layer_stages(mesh, pixel) || !FOUR_LAYER_PAIRS.iter().chain(UV3_PAIRS).any(|(_, ms, ps, _, _)|
        (ms.0, ps.0) == (mesh.key.ordinal, pixel.key.ordinal))
    {
        return None;
    }
    four_layer_site_pair(
        (mesh.key.ordinal, sv_shader::fnv1a64(mesh.code)),
        (pixel.key.ordinal, sv_shader::fnv1a64(pixel.code)),
    )
}

fn four_layer_site_pair(mesh: (u32, u64), pixel: (u32, u64)) -> Option<([u32; 2], u32)> {
    if !FOUR_LAYER_PAIRS.iter().chain(UV3_PAIRS).any(|&(_, ms, ps, _, _)| (ms, ps) == (mesh, pixel)) {
        return None;
    }
    match pixel.0 {
        5192 | 5197 => Some(([0x1E2C, 0x1F58], 0x3628)),
        5193 | 5194 => Some(([0x1E28, 0x1F58], 0x35DC)),
        5198 | 5199 => Some(([0x1E24, 0x1F54], 0x35DC)),
        _ => None,
    }
}

const TWO_LAYER: ModelLayout = ModelLayout::Layered { words: 12, layered: 3 };
const TWO_LAYER_FABRIC: ModelLayout = ModelLayout::Layered { words: 13, layered: 3 };
const ANISOTROPY: ModelLayout = ModelLayout::Layered { words: 7, layered: 3 };
const ANISOTROPY_DIRT_NORMAL: ModelLayout = ModelLayout::Layered { words: 9, layered: 4 };
const STANDARD: ModelLayout = ModelLayout::Layered { words: 6, layered: 3 };
const DIRT: ModelLayout = ModelLayout::Layered { words: 7, layered: 4 };
const EMISSIVE_DIRT: ModelLayout = ModelLayout::Layered { words: 8, layered: 4 };
const MATERIAL_PAIRS: &[MaterialPair] = &[
    // standard_2lyr_fabric_anisotropy: mesh 0x92c/0x958 uses word 1 (D1).
    // Pixel 0x2dc -> 0x394 -> 0x58c uses word 3 (D2Array), with D2 reads through +0x30.
    (4, (2752, 0x78af_79da_3e04_f10d), (3054, 0x1b11_c2d2_ed7c_f35c), 0x560, TWO_LAYER_FABRIC),
    (5, (2753, 0x6426_4b08_02a7_bab4), (3055, 0xf1a9_e603_bbcf_04a6), 0x560, TWO_LAYER_FABRIC),
    // Two-sided family. MS4006 PCs 694/738 read word 2. PS4223
    // PC358 reads array word 3, PC58C tests the facing input in v5.
    // standard_doublesided_dirt
    (20, (2772, 0xeb3f_e920_8936_6777), (3070, 0xfa05_2c3c_5e31_6670), 0x560, DIRT),
    (21, (2773, 0x4574_3832_4f06_c05d), (3071, 0x85ca_95cb_896a_f94d), 0x560, DIRT),
    // standard_doublesided_dirt
    (26, (2776, 0x906f_6d2f_2d00_c641), (3070, 0xfa05_2c3c_5e31_6670), 0x560, DIRT),
    (27, (2777, 0xf7f9_9536_4812_c542), (3071, 0x85ca_95cb_896a_f94d), 0x560, DIRT),
    // standard_doublesided_dirt_secmo
    (26, (2788, 0xbfbe_15c0_f926_3d81), (3081, 0xb9e0_2a88_0896_9300), 0x560, DIRT),
    (27, (2789, 0x4e46_50bb_b72d_cf25), (3082, 0x2b7d_7ae7_60d9_f1ec), 0x560, DIRT),
    // standard_doublesided
    (20, (4006, 0xda44_7de0_0904_c02a), (4223, 0xd65b_6d4e_6db5_1c28), 0x560, STANDARD),
    (21, (4007, 0xb175_3a76_2c73_ee6a), (4224, 0x7a61_39e2_5293_7d39), 0x560, STANDARD),
    // standard_doublesided
    (26, (4010, 0x83a5_c87c_f97b_b988), (4223, 0xd65b_6d4e_6db5_1c28), 0x560, STANDARD),
    (27, (4011, 0x474f_7722_2a80_fb7d), (4224, 0x7a61_39e2_5293_7d39), 0x560, STANDARD),
    // standard_doublesided_cutout_secmo
    (26, (4020, 0x1324_3b79_2497_48f2), (4232, 0xf702_9f17_6549_8867), 0x560, STANDARD),
    (27, (4021, 0xd155_ac0a_6003_0964), (4233, 0xfe4d_6481_599e_4931), 0x560, STANDARD),
    // Direct MS variants. Same pixel program as the corresponding
    // list pass, same USER2+560 record and mesh word 2. MS2844 loads
    // at 6D8/738. The meshlet base and stride stay direct-draw inputs.
    // standard_fabric_dirt
    (26, (2805, 0xb8ee_c0c3_8029_c4e2), (3091, 0xf935_2d20_5c3a_e9f6), 0x560, DIRT),
    (27, (2806, 0x8333_6998_0e14_5579), (3092, 0xdb89_cf0f_790a_6092), 0x560, DIRT),
    // standard_lod_ground
    (26, (2844, 0x58b4_6dcc_9387_67ee), (3129, 0xeb34_b598_5d89_992f), 0x560, STANDARD),
    (27, (2845, 0x466b_13ad_5f4c_34a5), (3130, 0x6679_3f30_4e82_b18b), 0x560, STANDARD),
    // standard_anisotropy
    (26, (3335, 0xedfc_c0ff_c2f7_ff57), (3633, 0x91f6_4123_2028_1866), 0x560, ANISOTROPY),
    (27, (3336, 0xda4f_9e95_305a_ed4b), (3634, 0xaa9a_f45a_4c77_407a), 0x560, ANISOTROPY),
    // standard_anisotropy_dirt
    (26, (3382, 0x9c6c_20ab_6708_0f00), (3656, 0xdd54_7f0f_1ac8_01a5), 0x560, EMISSIVE_DIRT),
    (27, (3383, 0x665b_d488_cd14_37a6), (3657, 0x4163_1bdf_2be3_e8ca), 0x560, EMISSIVE_DIRT),
    // standard_anisotropy_dirt_plus_normal
    (26, (3426, 0xec31_8cb5_91ce_29da), (3679, 0xe974_cedf_2bf8_dc04), 0x560, ANISOTROPY_DIRT_NORMAL),
    (27, (3427, 0xcd2b_bd80_23e8_72c7), (3680, 0x097a_25f0_8435_8ce2), 0x560, ANISOTROPY_DIRT_NORMAL),
    // standard_bumpoffset
    (26, (3513, 0xe57b_d559_9ae9_5c64), (3741, 0x2ce8_ca54_c799_792a), 0x560, STANDARD),
    (27, (3514, 0x1798_64c1_be87_6e17), (3742, 0x2b9e_5aac_6498_5d0e), 0x560, STANDARD),
    // standard_cutout_hbb
    (26, (2844, 0x58b4_6dcc_9387_67ee), (3862, 0xeb31_7f10_2b7e_80cf), 0x560, STANDARD),
    (27, (2845, 0x466b_13ad_5f4c_34a5), (3863, 0x9782_9d71_a7b1_8451), 0x560, STANDARD),
    // standard_cutout_hbb_ground
    (26, (2844, 0x58b4_6dcc_9387_67ee), (3874, 0x646b_95c7_6591_9b05), 0x560, STANDARD),
    (27, (2845, 0x466b_13ad_5f4c_34a5), (3875, 0xa05c_57b3_6701_4d3f), 0x560, STANDARD),
    // standard_dirt
    (26, (3805, 0xf24b_c559_1a38_c281), (4044, 0xa10d_6021_9df8_1b60), 0x560, DIRT),
    (27, (3806, 0x4596_b9b4_4395_d5ed), (4045, 0x6b9e_ba31_1440_dd68), 0x560, DIRT),
    // standard_dirt_cutout
    (26, (3911, 0xa3fe_8810_14a5_f2a6), (4111, 0xa012_721f_3c29_eaf0), 0x560, DIRT),
    (27, (3912, 0x60b8_895d_b8ea_edec), (4112, 0x00e5_1dd6_f57c_0008), 0x560, DIRT),
    // standard_dirt_cutout_ground
    (26, (3911, 0xa3fe_8810_14a5_f2a6), (4124, 0x5519_1f29_7c8b_0aff), 0x560, DIRT),
    (27, (3912, 0x60b8_895d_b8ea_edec), (4125, 0x6c1c_ce58_7ead_1103), 0x560, DIRT),
    // standard_dirt_ground
    (26, (3805, 0xf24b_c559_1a38_c281), (4166, 0x2b7a_fa73_f177_1879), 0x560, DIRT),
    (27, (3806, 0x4596_b9b4_4395_d5ed), (4167, 0xb141_044f_dab2_58de), 0x560, DIRT),
    // standard_dirt_pxm
    (27, (3973, 0xb203_a7a7_66e7_c405), (4186, 0xc91a_7034_9c92_a120), 0x560, DIRT),
    // standard_dirt_pxm_ground
    (27, (3973, 0xb203_a7a7_66e7_c405), (4197, 0x5f6a_623c_f591_4b9a), 0x560, DIRT),
    // standard_dynamictint
    (26, (4057, 0xdb46_b0b3_7aae_7c92), (4253, 0x9793_ce45_6e54_8db2), 0x560, STANDARD),
    (27, (4058, 0x37e8_f05b_b82a_d099), (4254, 0xafff_9995_b8f4_0198), 0x560, STANDARD),
    // standard_emissive_layer
    (26, (4203, 0x110f_c429_ddce_95c7), (4329, 0x58b7_be62_be07_713e), 0x560, ANISOTROPY),
    (27, (4204, 0x1692_fe47_56ac_947e), (4330, 0x358b_6eb8_82ab_aa50), 0x560, ANISOTROPY),
    // standard_emissive_layer_dirt
    (26, (4323, 0xb0a4_7aad_5f4d_bf57), (4408, 0x3374_fe0b_1b0a_6983), 0x560, EMISSIVE_DIRT),
    (27, (4324, 0x4686_ffd2_f755_9ed9), (4409, 0xcb86_1398_7619_89c6), 0x560, EMISSIVE_DIRT),
    // standard_fabric
    (26, (4490, 0x9714_e7a8_f2d9_caee), (4519, 0x1cd5_95af_c12b_8bd2), 0x560, STANDARD),
    (27, (4491, 0x0438_a463_be65_ac06), (4520, 0x89db_17c6_488f_4beb), 0x560, STANDARD),
    // standard_fabric_anisotropy
    (26, (3549, 0x047f_ff6f_78f1_82e1), (4536, 0x21e4_d7c0_29ca_6bf3), 0x560, ANISOTROPY),
    (27, (3550, 0x91a1_b3bb_75f8_63aa), (4537, 0x357e_0fe4_8ab1_9f38), 0x560, ANISOTROPY),
    // standard_fabric_pxm
    (27, (4559, 0x3130_15a6_e5a8_af0f), (4575, 0x3232_8b0d_5a12_30c2), 0x560, STANDARD),
    // standard_fabric_pxm_dirt
    (27, (4577, 0x924a_fad8_fe7f_1237), (4587, 0xa752_1bc3_1f03_9156), 0x560, DIRT),
    // standard_glints_dirt
    (26, (3805, 0xf24b_c559_1a38_c281), (4752, 0x3606_609f_12b1_1abc), 0x560, DIRT),
    (27, (3806, 0x4596_b9b4_4395_d5ed), (4753, 0x59be_8dba_52db_4d9f), 0x560, DIRT),
    // standard_interior
    (26, (4847, 0xca86_84c6_10ad_9b9b), (4814, 0xd7ca_e149_07f1_9a76), 0x560, ModelLayout::SingleInterior),
    (27, (4848, 0x891b_b908_e6e4_b842), (4815, 0xfbf9_4c47_7977_f160), 0x560, ModelLayout::SingleInterior),
    // standard_pxm
    (27, (4987, 0x2c13_307c_132e_298f), (4950, 0x2346_8375_44af_a249), 0x560, STANDARD),
    // standard_pxm_ground
    (27, (5015, 0x1f8d_b465_f43e_1b28), (4979, 0xd429_29d8_c01b_9b46), 0x560, STANDARD),
    // standard_pxm_interior
    (26, (5030, 0x40c5_2403_c74d_e14c), (4989, 0xca74_8cdd_7aa1_569a), 0x560, ModelLayout::SingleInterior),
    (27, (5031, 0x5684_6858_b3bd_9b77), (4990, 0x0b72_0b8d_0aed_0836), 0x560, ModelLayout::SingleInterior),
    // standard_window
    (26, (6204, 0x52fc_0a40_23aa_90fe), (5946, 0x13cc_1bfc_c66e_383e), 0x560, DIRT),
    (27, (6205, 0xc79f_cca0_46ba_5618), (5947, 0x4676_cd26_b1a4_28b7), 0x560, DIRT),
    // standard_window_ground
    (26, (6216, 0x3307_db31_4cb8_9b73), (5956, 0xfc73_7874_8b84_cb10), 0x560, DIRT),
    (27, (6217, 0x38d2_526a_a12b_9240), (5957, 0x336b_52a8_b0d7_4d84), 0x560, DIRT),
    // standard_with_fur
    (26, (6232, 0x2a09_d48b_4c17_3a99), (5965, 0x74f9_7293_d0f9_a005), 0x560, STANDARD),
    (27, (6233, 0x5eb7_0c3c_770b_247c), (5966, 0x2668_a3b2_316e_c830), 0x560, STANDARD),
    // standard_with_fur_ground
    (26, (6242, 0x1bc2_d60b_94e8_edfb), (5975, 0x280c_1a4f_e41a_1500), 0x560, STANDARD),
    (27, (6243, 0x2c93_8c81_c815_fad8), (5976, 0x9f3c_b2d6_38cc_6734), 0x560, STANDARD),
    // USER2+560, mesh word 2. Pixel array index at USER11+10h for
    // DIRT, +Ch for STANDARD and ANISOTROPY. All other PS words are D2.
    // standard_bumpoffset
    (20, (3509, 0x2709_668f_43e8_8f12), (3741, 0x2ce8_ca54_c799_792a), 0x560, STANDARD),
    (21, (3510, 0x73c8_7c42_2d40_77f6), (3742, 0x2b9e_5aac_6498_5d0e), 0x560, STANDARD),
    // standard_dirt_secmo
    (20, (3819, 0x4cf2_89b3_b807_1b5b), (4056, 0xcc81_3e5b_5b74_cde7), 0x560, DIRT),
    (21, (3820, 0x2fa2_6b7a_37fc_bde8), (4057, 0x8922_68b8_40c0_2cb3), 0x560, DIRT),
    // standard_dirt_cutout
    (20, (3907, 0xe06f_156d_ee5e_248c), (4111, 0xa012_721f_3c29_eaf0), 0x560, DIRT),
    (21, (3908, 0x8fd5_5463_ae34_dcd4), (4112, 0x00e5_1dd6_f57c_0008), 0x560, DIRT),
    // standard_dirt_cutout_ground
    (20, (3907, 0xe06f_156d_ee5e_248c), (4124, 0x5519_1f29_7c8b_0aff), 0x560, DIRT),
    (21, (3908, 0x8fd5_5463_ae34_dcd4), (4125, 0x6c1c_ce58_7ead_1103), 0x560, DIRT),
    // standard_dirt_cutout_secmo
    (20, (3801, 0x0b25_11b5_da75_cd05), (4135, 0x9b26_1012_74ff_e661), 0x560, DIRT),
    (21, (3802, 0xe704_1f9a_f4c1_0f70), (4136, 0xa3bc_d8b1_d639_c5da), 0x560, DIRT),
    // standard_dirt_ground
    (20, (3801, 0x0b25_11b5_da75_cd05), (4166, 0x2b7a_fa73_f177_1879), 0x560, DIRT),
    (21, (3802, 0xe704_1f9a_f4c1_0f70), (4167, 0xb141_044f_dab2_58de), 0x560, DIRT),
    // standard_dirt_pxm_ground
    (20, (3968, 0x7237_d018_caea_2c4e), (4196, 0x14e8_b7f4_3f58_4302), 0x560, DIRT),
    (21, (3969, 0x575e_5de9_a9f1_423e), (4197, 0x5f6a_623c_f591_4b9a), 0x560, DIRT),
    // standard_dpm
    (20, (4030, 0x27fc_eda6_58d4_49de), (4240, 0x8d1c_2a66_d562_fb35), 0x560, STANDARD),
    (21, (4031, 0x0212_7be8_b760_7c2a), (4241, 0x7b4a_9bc4_e513_4d78), 0x560, STANDARD),
    // standard_dynamictint
    (20, (4053, 0x7f6d_ad14_cb40_9ee9), (4253, 0x9793_ce45_6e54_8db2), 0x560, STANDARD),
    (21, (4054, 0x37f1_c88e_38c7_b80f), (4254, 0xafff_9995_b8f4_0198), 0x560, STANDARD),
    // standard_fabric_anisotropy
    (20, (3545, 0x7efe_c57e_5db8_11ef), (4536, 0x21e4_d7c0_29ca_6bf3), 0x560, ANISOTROPY),
    (21, (3546, 0x11c7_b09e_9b54_485a), (4537, 0x357e_0fe4_8ab1_9f38), 0x560, ANISOTROPY),
    // standard_glints_dirt
    (20, (3801, 0x0b25_11b5_da75_cd05), (4752, 0x3606_609f_12b1_1abc), 0x560, DIRT),
    (21, (3802, 0xe704_1f9a_f4c1_0f70), (4753, 0x59be_8dba_52db_4d9f), 0x560, DIRT),
    // standard_pxm_ground
    (20, (5010, 0x8a67_3583_56c1_dd3e), (4978, 0x5e43_f93c_75ac_9241), 0x560, STANDARD),
    (21, (5011, 0x896b_47a4_6b26_57de), (4979, 0xd429_29d8_c01b_9b46), 0x560, STANDARD),
    // standard_window
    (20, (6200, 0xf224_d609_9d76_3a45), (5946, 0x13cc_1bfc_c66e_383e), 0x560, DIRT),
    (21, (6201, 0x9e60_8b59_34e2_d2e4), (5947, 0x4676_cd26_b1a4_28b7), 0x560, DIRT),
    // standard_window_ground
    (20, (6212, 0x5b40_b1e9_6335_ff95), (5956, 0xfc73_7874_8b84_cb10), 0x560, DIRT),
    (21, (6213, 0x6c51_b13c_bb55_184c), (5957, 0x336b_52a8_b0d7_4d84), 0x560, DIRT),
    // standard_with_fur
    (20, (6228, 0x8c43_61a9_9ba8_9d66), (5965, 0x74f9_7293_d0f9_a005), 0x560, STANDARD),
    (21, (6229, 0xa224_f56e_bf45_ab61), (5966, 0x2668_a3b2_316e_c830), 0x560, STANDARD),
    // standard_with_fur_ground
    (20, (6238, 0xf51b_0444_91d1_5b45), (5975, 0x280c_1a4f_e41a_1500), 0x560, STANDARD),
    (21, (6239, 0xd5ff_5731_f002_1db9), (5976, 0x9f3c_b2d6_38cc_6734), 0x560, STANDARD),
    // standard_fabric_dirt
    (20, (2801, 0x82b4_ce9a_a196_36d8), (3091, 0xf935_2d20_5c3a_e9f6), 0x560, DIRT),
    (21, (2802, 0x3d65_27f0_c863_1cba), (3092, 0xdb89_cf0f_790a_6092), 0x560, DIRT),
    // standard_dirt_pxm
    (20, (3968, 0x7237_d018_caea_2c4e), (4185, 0x3163_fd3f_6a06_b5cc), 0x560, DIRT),
    (21, (3969, 0x575e_5de9_a9f1_423e), (4186, 0xc91a_7034_9c92_a120), 0x560, DIRT),
    // standard_emissive_layer_dirt. Mesh PC814/7CC uses word 2, pixel array at word 4.
    (20, (4319, 0xcd2b_8754_ca9f_77e9), (4408, 0x3374_fe0b_1b0a_6983), 0x560, EMISSIVE_DIRT),
    (21, (4320, 0x72f0_a7b0_bdca_682c), (4409, 0xcb86_1398_7619_89c6), 0x560, EMISSIVE_DIRT),
    // standard_fabric
    (20, (4486, 0xaac6_bb9d_3aab_c646), (4519, 0x1cd5_95af_c12b_8bd2), 0x560, STANDARD),
    (21, (4487, 0x9369_9cd8_8e07_fb02), (4520, 0x89db_17c6_488f_4beb), 0x560, STANDARD),
    // standard_fabric_pxm
    (20, (4554, 0x430b_a258_2bf3_2154), (4574, 0x8228_2d60_e390_6ad0), 0x560, STANDARD),
    (21, (4555, 0x237c_98e3_2ecf_6d0d), (4575, 0x3232_8b0d_5a12_30c2), 0x560, STANDARD),
    // standard_fabric_pxm_dirt
    (20, (4572, 0x3619_7070_c6d3_e6cf), (4586, 0xf29d_2e06_b2cb_65e1), 0x560, DIRT),
    (21, (4573, 0x879d_b064_8f86_2757), (4587, 0xa752_1bc3_1f03_9156), 0x560, DIRT),
    // standard_pxm
    (20, (4982, 0x0957_a36b_9ca5_e027), (4949, 0x3aca_6fd7_ba6f_fe93), 0x560, STANDARD),
    (21, (4983, 0x7a00_bfb6_f07a_fb85), (4950, 0x2346_8375_44af_a249), 0x560, STANDARD),
    // standard_pxm_secmo
    (20, (4982, 0x0957_a36b_9ca5_e027), (5002, 0xa18f_41fc_3fef_40b7), 0x560, STANDARD),
    (21, (4983, 0x7a00_bfb6_f07a_fb85), (5003, 0x1af8_1fca_0f17_6b40), 0x560, STANDARD),
    // standard_anisotropy and secmo share both stages. Mesh word 2
    // (PC790/808) is absent from the PS reads through +18h.
    (20, (3331, 0x645a_ab62_23ab_b6fd), (3633, 0x91f6_4123_2028_1866), 0x560, ANISOTROPY),
    (21, (3332, 0xacc5_0ae0_8f96_a3de), (3634, 0xaa9a_f45a_4c77_407a), 0x560, ANISOTROPY),
    // standard_anisotropy_pxm. Material identity is independent of the
    // pixel lowering checks, including PS3690 whole-quad execution.
    (20, (3441, 0xc541_2b53_4fdb_0722), (3690, 0x21fd_89f2_90dd_640d), 0x560, ANISOTROPY),
    (21, (3442, 0xcfdc_cc86_cc51_bea4), (3691, 0xd5b0_5ae2_4c5c_c16a), 0x560, ANISOTROPY),
    // standard_anisotropy_dirt_plus_normal. Array word 4 and final PS load at +20h.
    (20, (3422, 0x6cd6_ea93_0d26_db2d), (3679, 0xe974_cedf_2bf8_dc04), 0x560, ANISOTROPY_DIRT_NORMAL),
    (21, (3423, 0x8f65_c0e6_e778_03ae), (3680, 0x097a_25f0_8435_8ce2), 0x560, ANISOTROPY_DIRT_NORMAL),
    // standard_2lyr: MS2848 PC92C reads +4. PS3134 PC2DC loads +C
    // into the array path through s28 at PC398 and the sample at PC590.
    (4, (2848, 0x308e_3671_0ebe_752a), (3134, 0x41bd_870a_ba88_5911), 0x560, TWO_LAYER),
    (5, (2849, 0x5204_887e_b7cc_220b), (3135, 0x81c2_c44f_274a_635e), 0x560, TWO_LAYER),
    (21, (2854, 0xf332_f6b0_9b85_f952), (3140, 0x2cc1_d2ac_735a_f7ed), 0x540, TWO_LAYER),
    // standard_2lyr_pxm uses mesh word 1 (PC918 +4). PS3302 E6C/E80
    // feeds word 3 to the layered reads at PC106C and PC1598.
    (4, (2966, 0x6186_d0aa_14fa_7da1), (3302, 0x0843_2b0a_49ff_f004), 0x560, TWO_LAYER),
    (5, (2967, 0xbe4c_b8c8_0a74_5b9f), (3303, 0x40e8_8f1c_2845_94a5), 0x560, TWO_LAYER),
    (21, (2972, 0xe829_16df_1478_4936), (3309, 0x9469_b5f8_7edc_7d61), 0x540, TWO_LAYER),
    // Same twelve FXDB texture declarations. Mesh reads word 1,
    // pixel reads the other eleven with the layer array at word 3.
    // MS2718 PC92C and PS3244 PCs 2DC -> 398 -> 590 are the ground path.
    // standard_2lyr_secmo
    (4, (2856, 0x0a94_c738_8f6f_ba57), (3141, 0xdcf3_3553_0a69_da37), 0x560, TWO_LAYER),
    (5, (2857, 0xde05_67e7_3aee_55d6), (3142, 0x9a61_be5b_0eae_de66), 0x560, TWO_LAYER),
    (21, (2862, 0xb411_c966_42b5_5dfc), (3152, 0x062a_8bfd_cf69_06b6), 0x540, TWO_LAYER),
    // standard_2lyr_cutout_hbb
    (4, (2856, 0x0a94_c738_8f6f_ba57), (3154, 0xa8d8_23ba_9d33_1d33), 0x560, TWO_LAYER),
    (5, (2857, 0xde05_67e7_3aee_55d6), (3155, 0x8c53_06c9_da36_686c), 0x560, TWO_LAYER),
    (21, (2862, 0xb411_c966_42b5_5dfc), (3159, 0x43ba_73d3_0f84_cf52), 0x540, TWO_LAYER),
    // standard_2lyr_cutout_hbb_ground
    (4, (2856, 0x0a94_c738_8f6f_ba57), (3163, 0xb675_ccfe_ec7c_6640), 0x560, TWO_LAYER),
    (5, (2857, 0xde05_67e7_3aee_55d6), (3164, 0x2db4_e5bf_f4be_4413), 0x560, TWO_LAYER),
    (21, (2862, 0xb411_c966_42b5_5dfc), (3168, 0xed8f_50c4_4bfb_8f56), 0x540, TWO_LAYER),
    // standard_2lyr_fabric
    (4, (2848, 0x308e_3671_0ebe_752a), (3223, 0x3d17_e40d_8172_6f42), 0x560, TWO_LAYER),
    (5, (2849, 0x5204_887e_b7cc_220b), (3224, 0x501a_ddc0_c7cf_e209), 0x560, TWO_LAYER),
    (21, (2854, 0xf332_f6b0_9b85_f952), (3229, 0xc969_5210_7c66_6c43), 0x540, TWO_LAYER),
    // standard_2lyr_fabric_pxm
    (5, (2918, 0xde32_0e8c_8dff_dd90), (3237, 0xddf9_1875_5d37_7940), 0x560, TWO_LAYER),
    (21, (2923, 0xa639_3070_284a_2025), (3243, 0x8d40_cb5d_c1d0_e287), 0x540, TWO_LAYER),
    // standard_2lyr_ground
    (4, (2718, 0xeef7_1f6e_4a9f_2bab), (3244, 0x8e86_9b63_16b2_8adc), 0x560, TWO_LAYER),
    (5, (2719, 0xf3b0_a084_117d_2370), (3245, 0x0b41_4fdd_b55a_ab29), 0x560, TWO_LAYER),
    (21, (2728, 0x07ab_ae02_776f_f0a6), (3251, 0x7049_4e5b_5596_491a), 0x540, TWO_LAYER),
    // standard_2lyr_iridescence
    (4, (2718, 0xeef7_1f6e_4a9f_2bab), (3272, 0xcede_04bf_6190_bfdd), 0x560, TWO_LAYER),
    (5, (2719, 0xf3b0_a084_117d_2370), (3273, 0x91cf_8ee4_b288_3619), 0x560, TWO_LAYER),
    (21, (2728, 0x07ab_ae02_776f_f0a6), (3276, 0x2db3_b620_c783_9643), 0x540, TWO_LAYER),
    // standard_2lyr_pxm_ground
    (4, (2966, 0x6186_d0aa_14fa_7da1), (3333, 0x8332_b321_daa4_3928), 0x560, TWO_LAYER),
    (5, (2967, 0xbe4c_b8c8_0a74_5b9f), (3334, 0x22d4_0d80_e931_95a5), 0x560, TWO_LAYER),
    // standard_2lyr_pxm_interior
    (4, (2982, 0x1586_cee0_5b7a_072e), (3339, 0x4910_a642_1ba5_9294), 0x560, ModelLayout::Interior),
    (5, (2983, 0x9ab3_3a76_b944_fde2), (3340, 0x4ad3_7622_be4e_3b45), 0x560, ModelLayout::Interior),
    (21, (2988, 0xd326_164e_5982_338c), (3345, 0x93fa_2779_ea46_344a), 0x540, ModelLayout::Interior),
    // standard_2lyr_interior
    (4, (2938, 0xb26c_41ce_c861_64e6), (3265, 0xe99a_328d_6a7c_8fc9), 0x560, ModelLayout::Interior),
    (5, (2939, 0x33d3_ccfb_e1be_646b), (3266, 0x7ca2_d21c_578f_7900), 0x560, ModelLayout::Interior),
    (21, (2944, 0x1ee1_b0fb_7e2a_a2a9), (3271, 0xc5c5_e12c_613b_689f), 0x540, ModelLayout::Interior),
    // standard_2lyr_curved_interior
    (4, (2731, 0x6247_9dab_d731_04a9), (3019, 0xbdec_b8c3_5f95_a53f), 0x560, ModelLayout::Interior),
    (5, (2732, 0x70f5_156b_4aef_5b4e), (3020, 0xa41a_3783_2916_b04a), 0x560, ModelLayout::Interior),
    (21, (2738, 0x5623_59f9_8cdf_fd95), (3025, 0x085d_0d73_1c2f_179e), 0x540, ModelLayout::Interior),
    // standard_interior and standard_pxm_interior load USER[2]+560h
    // at PC6D0. The mesh lookup at PC7B0/7B4 uses word 2.
    (20, (4843, 0x6ce5_33a4_6c2b_75ae), (4814, 0xd7ca_e149_07f1_9a76), 0x560, ModelLayout::SingleInterior),
    (21, (4844, 0x0bcd_c561_f502_e7db), (4815, 0xfbf9_4c47_7977_f160), 0x560, ModelLayout::SingleInterior),
    (20, (5026, 0xdacd_6868_c2ef_2715), (4989, 0xca74_8cdd_7aa1_569a), 0x560, ModelLayout::SingleInterior),
    (21, (5027, 0xc576_51b7_241e_6fd6), (4990, 0x0b72_0b8d_0aed_0836), 0x560, ModelLayout::SingleInterior),
];

/// Each body loads USER11+1Ch exactly once. Both branches use its T32
/// descriptor, one with an explicit minimum LOD and one without.
pub(super) fn interior_gradient_sites(mesh: (u32, u64), pixel: (u32, u64)) -> Option<[u32; 2]> {
    if !MATERIAL_PAIRS.iter().any(|&(_, m, p, _, kind)|
        kind == ModelLayout::Interior && m == mesh && p == pixel) {
        return None;
    }
    let clamped = match pixel.0 {
        3265 | 3266 => 0x1ce0,
        3271 => 0x1cb4,
        3339 | 3340 => 0x270c,
        3345 => 0x26bc,
        3019 | 3020 => 0x1b18,
        3025 => 0x1c00,
        _ => return None,
    };
    Some([clamped, clamped + 0x18])
}

pub(super) fn material_pair_offset(kind: ModelLayout, mesh: u32, pixel: u32) -> Option<u32> {
    if kind == ModelLayout::FourLayer && super::terrain_pair::shared_record(mesh, pixel) {
        return Some(0x560);
    }
    MATERIAL_PAIRS.iter().chain(FOUR_LAYER_PAIRS).chain(UV3_PAIRS).find_map(|&(_, (ms, _), (ps, _), offset, layout)| {
        ((layout, ms, ps) == (kind, mesh, pixel)).then_some(offset)
    })
}

// 2670 PC738 and 2671 PC708 use USER[2]+560h to read mesh word 2.
// Those paired pixel shaders use word 3 as D2Array. Dirt variants keep
// mesh word 2 and move D2Array to word 4 (PS4044 PC334 and PS3656 PC494).
// Pair the full fingerprints with their pass, including shared programs.
fn layered_model_pair(ordinal: usize, mesh: (u32, u64), pixel: (u32, u64)) -> Option<ModelLayout> {
    if let Some(layout) = MATERIAL_PAIRS.iter().find_map(|&(pass, ms, ps, _, layout)| {
        ((pass, ms, ps) == (ordinal, mesh, pixel)).then_some(layout)
    }) {
        return Some(layout);
    }
    let (words, layered) = match (ordinal, mesh) {
        // Direct 2674/2675: PC6D8 reads USER[2]+560h, PC738 reads
        // word 2. PS2965 uses word 3 at PC358. Only the list variants
        // have verified pairs with PS2996/2997.
        (20, (2670, 0x27fc_eda6_58d4_49de))
        | (26, (2674, 0x4304_3e0b_fd3c_63ac)) => match pixel {
            (2965, 0x3e87_3ada_8ae9_43a9)
            | (3119, 0x9fe5_7798_d77d_22f7)
            | (4606, 0xbff5_4240_4eb3_f164)
            | (4745, 0x60da_3d52_4336_b8bb)
            | (5083, 0x9462_2d6c_a432_c761) => (6, 3),
            (2996, 0x826e_f6f6_6b80_c427) if ordinal == 20 => (6, 3),
            (5024, 0x7f42_fbe8_c5d8_9e0a) => (7, 3),
            _ => return None,
        },
        (21, (2671, 0x0212_7be8_b760_7c2a))
        | (27, (2675, 0x6706_5d64_b9a7_58bf)) => match pixel {
            (2966, 0x8785_14e4_1a35_d9d3)
            | (3120, 0x880d_c682_278a_fc4a)
            | (4607, 0xd75a_2651_70e0_a678)
            | (4746, 0xc9b0_92e0_1281_1225)
            | (5084, 0x15e2_83c0_dd4b_817d) => (6, 3),
            (2997, 0xee5e_8711_33eb_3541) if ordinal == 21 => (6, 3),
            (5025, 0x8825_afac_736e_a13d) => (7, 3),
            _ => return None,
        },
        // Ground meshes 2840/2841 load USER[2]+560h at PC694/690 and
        // read word 2 at PC738/6FC. PS3862/3863 read the array at PC358,
        // PS3129/3130 and PS3874/3875 at PC1A8, all using word 3.
        (20, (2840, 0x7d23_3706_cca5_6356)) => match pixel {
            (3129, 0xeb34_b598_5d89_992f)
            | (3862, 0xeb31_7f10_2b7e_80cf)
            | (3874, 0x646b_95c7_6591_9b05) => (6, 3),
            _ => return None,
        },
        (21, (2841, 0x1aac_224d_ed48_0a0b)) => match pixel {
            (3130, 0x6679_3f30_4e82_b18b)
            | (3863, 0x9782_9d71_a7b1_8451)
            | (3875, 0xa05c_57b3_6701_4d3f) => (6, 3),
            _ => return None,
        },
        // Emissive PS4329/4330 PC7D4 addresses word 3, PC44C word 6.
        (20, (4199, 0xc575_7cf8_10e5_f3a5)) if pixel == (4329, 0x58b7_be62_be07_713e) => (7, 3),
        (21, (4200, 0xc807_1a64_3693_7420)) if pixel == (4330, 0x358b_6eb8_82ab_aa50) => (7, 3),
        (20, (3801, 0x0b25_11b5_da75_cd05)) if pixel == (4044, 0xa10d_6021_9df8_1b60) => (7, 4),
        (21, (3802, 0xe704_1f9a_f4c1_0f70)) if pixel == (4045, 0x6b9e_ba31_1440_dd68) => (7, 4),
        (20, (3378, 0xf838_9353_b0ab_577b)) if pixel == (3656, 0xdd54_7f0f_1ac8_01a5) => (8, 4),
        (21, (3379, 0x2d33_b8c8_ccac_1177)) if pixel == (3657, 0x4163_1bdf_2be3_e8ca) => (8, 4),
        _ => return None,
    };
    Some(ModelLayout::Layered { words, layered })
}

// 002EBB00 prebuilt[2], id 1. MS5142/5160 address words 0, 2, 3 and 4
// through USER[2]+560h. PS5116/5138 reach the same USER[11] record at +40h.
fn shared_terrain_pass(name: &str, ordinal: usize) -> Option<&'static super::terrain_pair::Pair> {
    super::terrain_pair::by_pass(name, ordinal)
        .or_else(|| super::terrain_pair::model_pass(name, ordinal))
        .filter(|pair| super::terrain_pair::shared_record(pair.mesh.0, pair.pixel.0))
}

/// Pass inputs retain the vertex-facing NGG stage and the reflected USER end.
/// Structure reads mesh word 3 and pixel words 0,1,2,4. Grass only uses
/// USER[11] in the pixel stage (PS6063 5C8/E70, PS6064 57C/BDC).
/// PS6057/6058 read through word 7 at F5C/10C8 from USER[2]+540h/560h.
pub(super) fn model_pair(
    name: &str,
    ordinal: usize,
    mesh: &sv_shader::StageInput<'_>,
    pixel: &sv_shader::StageInput<'_>,
) -> Option<ModelLayout> {
    use sv_shader::Stage;
    if let Some(pairs) = four_layer_pairs(name) {
        if !four_layer_stages(mesh, pixel) {
            return None;
        }
        return four_layer_pair(
            pairs,
            ordinal,
            (mesh.key.ordinal, sv_shader::fnv1a64(mesh.code)),
            (pixel.key.ordinal, sv_shader::fnv1a64(pixel.code)),
        );
    }
    if let Some(pair) = shared_terrain_pass(name, ordinal) {
        return ((mesh.user_sgprs, pixel.user_sgprs) == (12, 12)
            && super::terrain_pair::by_stages(mesh, pixel) == Some(pair))
            .then_some(ModelLayout::FourLayer);
    }
    if matches!(ordinal, 4 | 5 | 20 | 21 | 26 | 27) {
        if (mesh.stage, mesh.key.family, mesh.user_sgprs) != (Stage::Vertex, 0, 12)
            || (pixel.stage, pixel.key.family, pixel.user_sgprs) != (Stage::Pixel, 1, 12)
        {
            return None;
        }
        return layered_model_pair(
            ordinal,
            (mesh.key.ordinal, sv_shader::fnv1a64(mesh.code)),
            (pixel.key.ordinal, sv_shader::fnv1a64(pixel.code)),
        );
    }
    let kind = wetness_identity(name, ordinal)?;
    let (mesh_id, mesh_hash, pixel_id, pixel_hash) = match (kind, ordinal) {
        (ModelLayout::Structure, 0) => (6257, 0xc86b_6812_06be_16fd, 5996, 0xd544_8b76_0be4_ced1),
        (ModelLayout::Structure, 1) => (6258, 0xd33d_854a_ac67_c5fd, 5997, 0x0c6e_d66d_8965_7082),
        (ModelLayout::Structure, 2) => (6259, 0xdf4f_c18f_964c_d2c5, 5997, 0x0c6e_d66d_8965_7082),
        (ModelLayout::Grass { words: 4 }, 1) => (6304, 0x0367_c83e_bd44_895e, 6063, 0xee6f_d538_2840_0e04),
        (ModelLayout::Grass { words: 4 }, 2) => (6305, 0xa4c5_8a5a_5b69_fadf, 6064, 0x9c82_7a08_5667_5b2b),
        (ModelLayout::Grass { words: 4 }, 3) => (6306, 0xf531_095d_eec5_fb2c, 6064, 0x9c82_7a08_5667_5b2b),
        (ModelLayout::Grass { words: 8 }, 1) => (6295, 0xe2fc_23d1_c719_d98a, 6057, 0xb5b7_758d_23d7_c344),
        (ModelLayout::Grass { words: 8 }, 2) => (6296, 0xba00_e017_1aa7_b914, 6058, 0x2f97_06e9_0c86_a3cf),
        (ModelLayout::Grass { words: 8 }, 3) => (6297, 0x45e5_9e91_4b22_ca97, 6058, 0x2f97_06e9_0c86_a3cf),
        _ => return None,
    };
    let mesh_end = if matches!(kind, ModelLayout::Grass { .. }) { 11 } else { 12 };
    ((mesh.stage, mesh.key.family, mesh.key.ordinal, mesh.user_sgprs) == (Stage::Vertex, 0, mesh_id, mesh_end)
        && (pixel.stage, pixel.key.family, pixel.key.ordinal, pixel.user_sgprs) == (Stage::Pixel, 1, pixel_id, 12)
        && sv_shader::fnv1a64(mesh.code) == mesh_hash && sv_shader::fnv1a64(pixel.code) == pixel_hash)
        .then_some(kind)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ModelPayload {
    pub(super) kind: ModelLayout,
    pub(super) set: usize,
    pub(super) effect: usize,
    pub(super) bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Plan {
    pub pass: usize,
    pub ordinal: usize,
    /// `E+C70 + 24*ordinal`.
    pub record: usize,
    pub ops: Vec<Op>,
    pub(super) payload: Option<ModelPayload>,
    proxy_image: Option<ProxyImage>,
}

struct Layout {
    k3: usize,
    k0: usize,
    sizes: usize,
    const_slots: usize,
    texture_slots: usize,
}

/// Reads and validates every input of one call; no store is made.
pub(crate) fn plan<M: TitleMemory>(
    mem: &M,
    registry: &dyn PassRegistry,
    image: usize,
    tls: usize,
    set: usize,
    pass_index: u32,
) -> std::result::Result<Plan, Skip> {
    if tls < 0x10000 + TLS_TECHNIQUE {
        return skip(Refusal::NoTls, format!("tls {tls:#x}"));
    }
    let effect = mem.u64_at(set + SET_EFFECT).or_skip("binding set +0")? as usize;
    let Some(name) = registry.effect_name(image, effect) else {
        return skip(Refusal::EffectNotNative, format!("effect {effect:#x} is not a passtables object"));
    };
    let selector = mem.u8_at(tls - TLS_TECHNIQUE).or_skip("fs:-0x944")? as usize;
    let techniques = mem.u16_at(effect + E_TECHNIQUES).or_skip("E+CF8")? as usize;
    if selector >= techniques {
        return skip(Refusal::SelectorOutOfRange, format!("{name}: selector {selector} of {techniques} techniques"));
    }
    let words = mem.u64_at(effect + E_WORDS).or_skip("E+C68")? as usize;
    let word = mem.u32_at(words + 4 * selector).or_skip("technique word")?;
    let (base, count) = (((word >> 15) & 0x1FF) as usize, (word >> 24) as usize);
    let pass_index = pass_index as usize;
    if pass_index >= count {
        return skip(Refusal::PassOutsideTechnique, format!("{name}: pass {pass_index} of {count} in technique {selector}"));
    }
    let ordinal = base + pass_index;
    let passes = mem.u16_at(effect + E_PASS_COUNT).or_skip("E+CFA")? as usize;
    if ordinal >= passes {
        return skip(Refusal::OrdinalOutOfRange, format!("{name}: ordinal {ordinal} of {passes} passes"));
    }
    let pairs = mem.u64_at(effect + E_PASSES).or_skip("E+C78")? as usize;
    let pass = mem.u64_at(pairs + 8 * ordinal).or_skip("E+C78 entry")? as usize;
    if pass == 0 {
        return skip(Refusal::NullPass, format!("{name}: +C78[{ordinal}] is null (compute or unlowered pass)"));
    }
    match registry.pass_identity(image, pass) {
        Some((owner, o)) if owner == name && o == ordinal => {}
        other => {
            return skip(Refusal::PassNotNative, format!("{name}: +C78[{ordinal}] = {pass:#x} identifies as {other:?}"));
        }
    }
    if let Err(why) = registry.pass_link(image, pass) {
        return skip(Refusal::NoPassLink, format!("{name} pass {ordinal}: {why}"));
    }
    let rows = mem.u64_at(effect + E_ROWS).or_skip("E+C70")? as usize;
    let record = rows + ROW_BYTES * ordinal;

    let layout_at = mem.u64_at(effect + E_LAYOUT).or_skip("E+0")? as usize;
    if layout_at == 0 {
        return skip(Refusal::NoParameterLayout, format!("{name}: effect+0 is null (layout refused at registration)"));
    }
    let layout = Layout {
        k3: mem.u8_at(layout_at + L_K3).or_skip("L+0")? as usize,
        k0: mem.u8_at(layout_at + L_K0).or_skip("L+1")? as usize,
        sizes: mem.u64_at(layout_at + L_CONST_SIZES).or_skip("L+18")? as usize,
        const_slots: mem.u64_at(layout_at + L_CONST_SLOTS).or_skip("L+28")? as usize,
        texture_slots: mem.u64_at(layout_at + L_TEXTURE_SLOTS).or_skip("L+30")? as usize,
    };
    let layout_passes = mem.u16_at(layout_at + L_PASS_COUNT).or_skip("L+68")? as usize;
    if ordinal >= layout_passes {
        return skip(Refusal::BindListOutOfRange, format!("{name}: ordinal {ordinal} of {layout_passes} layout passes"));
    }
    let lists = mem.u64_at(layout_at + L_LISTS).or_skip("L+60")? as usize;
    let lists_len = mem.u16_at(layout_at + L_LISTS_LEN).or_skip("L+6A")? as usize;
    let starts = mem.u64_at(layout_at + L_PASS_STARTS).or_skip("L+58")? as usize;
    let start = mem.u16_at(starts + 2 * ordinal).or_skip("L+58 entry")? as usize;
    let mut cursor = Cursor { mem, lists, len: lists_len, at: start, name };

    let id = cursor.byte()?;
    let flag = cursor.byte()?;
    let prebuilt = mem.u64_at(set + SET_PREBUILT).or_skip("binding set +48")? as usize;
    let mut ops = Vec::new();
    let mut payload = None;
    let mut proxy_image = None;
    let param_bytes = 4 * u64::from(mem.u8_at(effect + E_PARAM_DWORDS).or_skip("E+CFD")? as u8);
    let trailing = mem.u16_at(mem.global(TRAILING_SLOT_VA)).or_skip("word_E3F5362")? as u16;

    if prebuilt == 0 {
        // Path A: 002EC5A0 zero default.
        if flag != 0 && param_bytes != 0 && trailing != 0 {
            check_constant_slot(name, trailing)?;
            ops.push(Op::Constant { slot: trailing, src: ZEROS.as_ptr() as usize, bytes: param_bytes });
        }
    } else {
        let active = id != 0xFF && !registry.inactive_graphics_scalar(image, pass, id);
        let trailing_scalar = active && id == 1 && layout.k3 == 1;
        let four_layer = active && id == 1 && layout.k3 == 2
            && (four_layer_pairs(name).is_some_and(|pairs| pairs.iter().any(|pair| pair.0 == ordinal))
                || shared_terrain_pass(name, ordinal).is_some());
        let model = if four_layer {
            registry.model_material_scalar(image, pass).filter(|&kind| kind == ModelLayout::FourLayer)
        } else if trailing_scalar {
            registry.model_material_scalar(image, pass).filter(|&kind| match kind {
                ModelLayout::FourLayer => false,
                ModelLayout::Interior | ModelLayout::Layered { words: 12, layered: 3 } => matches!(ordinal, 4 | 5 | 21),
                TWO_LAYER_FABRIC => matches!(ordinal, 4 | 5),
                ModelLayout::SingleInterior => matches!(ordinal, 20 | 21 | 26 | 27),
                ModelLayout::Layered { words, layered } =>
                    matches!(ordinal, 20 | 21 | 26 | 27) && batch_mesh_word(words, layered) == Some(2),
                _ => wetness_identity(name, ordinal) == Some(kind),
            })
        } else {
            None
        };
        let proxy = if trailing_scalar && model.is_none() {
            registry.proxy_material_scalar(image, pass)
        } else {
            None
        };
        let mesh_word = match proxy {
            Some(ProxyLayout::Batch { count: 9 | 13, .. }) => None, // Model-only shapes.
            Some(ProxyLayout::Batch { count, layered }) => batch_mesh_word(count, layered),
            Some(ProxyLayout::Lod) => Some(2),
            Some(ProxyLayout::Slod) => Some(1),
            None => None,
        };
        if active && mesh_word.is_none() && model.is_none() {
            return skip(
                Refusal::PrebuiltScalarStorageRelative,
                format!(
                    "{name} pass {ordinal}: id {id:#04x} writes a RendererLegacyStorageBaseInput-relative SH scalar \
                     (prebuilt[{}]); no native encoding",
                    layout.k3
                ),
            );
        }
        // 002EBC2F..002EBD3A: even when no stage accepts the scalar, LABEL_27
        // joins the epoch store at LABEL_28. Only the FF arm publishes a constant.
        if id != 0xFF || flag != 0 {
            let Some(entry) = prebuilt.checked_add(PREBUILT_BYTES * layout.k3)
                .filter(|at| at.checked_add(PREBUILT_BYTES).is_some()) else {
                return skip(Refusal::UnreadableInput, "prebuilt trailing record overflow");
            };
            if active {
                // Grass reads four or eight words. Structure and paired LOD read through dword 4.
                // Mesh 2274/75/77/78 shift the ID at +4 by five to index T32.
                let required = match (proxy, model) {
                    (Some(ProxyLayout::Slod), _) => 8,
                    (Some(ProxyLayout::Batch { count, .. }), _) => (count * 4) as u64,
                    (_, Some(ModelLayout::Layered { words, .. })) => (words * 4) as u64,
                    (_, Some(ModelLayout::FourLayer)) => 68,
                    (_, Some(ModelLayout::Interior)) => 64,
                    (_, Some(ModelLayout::SingleInterior)) => 44,
                    (_, Some(ModelLayout::Grass { words })) => (words * 4) as u64,
                    _ => 20,
                };
                if param_bytes < required {
                    return skip(Refusal::UnreadableInput, format!("{name} prebuilt[{}] has only {param_bytes} bytes", layout.k3));
                }
                let mut ptr = [0; 8];
                registry.read_model_bytes(mem, entry, &mut ptr)
                    .map_err(|error| Skip { reason: Refusal::UnreadableInput, detail: format!("{name} prebuilt[{}]: {error:#}", layout.k3) })?;
                let src = u64::from_le_bytes(ptr) as usize;
                if src == 0 {
                    return skip(Refusal::NullPrebuiltRecord, format!("{name} prebuilt[{}] is null", layout.k3));
                }
                if src.checked_add(param_bytes as usize).is_none() {
                    return skip(Refusal::UnreadableInput, "model payload range overflow");
                }
                let read = |address, dest: &mut [u8]| registry.read_model_bytes(mem, address, dest)
                    .map_err(|error| Skip { reason: Refusal::UnreadableInput, detail: format!("{name} payload: {error:#}") });
                if let (Some(ProxyLayout::Batch { .. } | ProxyLayout::Lod), Some(mesh)) = (proxy, mesh_word) {
                    // Copy only the verified span. The unused tail lives solely
                    // in the native snapshot and never aliases adjacent title data.
                    let mut raw = [0; 48];
                    read(src, &mut raw[..required as usize])?;
                    let word = |i: usize| {
                        let at = i * 4;
                        u32::from_le_bytes([raw[at], raw[at + 1], raw[at + 2], raw[at + 3]])
                    };
                    let record = if let Some(ProxyLayout::Batch { count, layered }) = proxy {
                        ProxyRecord::Batch { words: std::array::from_fn(word), count, layered }
                    } else {
                        ProxyRecord::Lod(std::array::from_fn(word))
                    };
                    proxy_image = Some(ProxyImage { set, effect, id: word(mesh), record });
                } else if proxy == Some(ProxyLayout::Slod) {
                    // The checked parameter range above includes bytes 4..8.
                    let mut word = [0; 4];
                    read(src + 4, &mut word)?;
                    proxy_image = Some(ProxyImage { set, effect, id: u32::from_le_bytes(word), record: ProxyRecord::Slod });
                } else if let Some(kind) = model {
                    let mut bytes = vec![0; param_bytes as usize];
                    read(src, &mut bytes)?;
                    payload = Some(ModelPayload { kind, set, effect, bytes });
                } else {
                    return skip(Refusal::PrebuiltScalarStorageRelative, "unowned active material scalar");
                }
            } else if id == 0xFF && param_bytes != 0 && trailing != 0 {
                check_constant_slot(name, trailing)?;
                let src = mem.u64_at(entry).or_skip("prebuilt trailing record")? as usize;
                if src == 0 {
                    return skip(Refusal::NullPrebuiltRecord, format!("{name} pass {ordinal}: prebuilt[{}] (trailing) is null", layout.k3));
                }
                ops.push(Op::Constant { slot: trailing, src, bytes: param_bytes });
            }
            ops.push(Op::Stamp { address: entry + PREBUILT_EPOCH });
        }
    }

    // Textures (identical in both paths).
    let textures = mem.u64_at(set + SET_TEXTURES).or_skip("binding set +16")? as usize;
    let n = cursor.byte()?;
    for _ in 0..n {
        let index = cursor.byte()? as usize;
        if index >= layout.k0 {
            return skip(Refusal::TextureIndexOutOfRange, format!("{name} pass {ordinal}: texture {index} of {}", layout.k0));
        }
        let slot = mem.u16_at(layout.texture_slots + 2 * index).or_skip("L+30 entry")? as u16;
        if slot == 0 {
            continue;
        }
        if usize::from(slot >> 2) >= SLOT_A_GROUPS {
            return skip(Refusal::TextureSlotOutOfRange, format!("{name}: texture slot {slot:#x}"));
        }
        let handle = mem.u64_at(textures + 8 * index).or_skip("texture handle")?;
        let view = resolve_texture(mem, name, handle)?;
        ops.push(Op::Texture { slot, view });
    }

    // Constants.
    let sources = mem.u64_at(set + SET_CONSTANTS).or_skip("binding set +8")? as usize;
    let n = cursor.byte()?;
    for _ in 0..n {
        let index = cursor.byte()? as usize;
        if index >= layout.k3 {
            return skip(Refusal::ConstantIndexOutOfRange, format!("{name} pass {ordinal}: constant {index} of {}", layout.k3));
        }
        let slot = mem.u16_at(layout.const_slots + 2 * index).or_skip("L+28 entry")? as u16;
        let bytes = if slot != 0 { mem.u16_at(layout.sizes + 2 * index).or_skip("L+18 entry")? } else { 0 };
        if prebuilt == 0 {
            if slot == 0 || bytes == 0 {
                continue;
            }
            check_constant_slot(name, slot)?;
            let src = mem.u64_at(sources + 8 * index).or_skip("constant source")? as usize;
            if src == 0 {
                return skip(Refusal::NullConstantSource, format!("{name} pass {ordinal}: constant {index} slot {slot:#x} has a null source"));
            }
            ops.push(Op::Constant { slot, src, bytes });
        } else {
            let entry = prebuilt + PREBUILT_BYTES * index;
            if slot != 0 && bytes != 0 {
                check_constant_slot(name, slot)?;
                let src = mem.u64_at(entry).or_skip("prebuilt record")? as usize;
                if src == 0 {
                    return skip(Refusal::NullPrebuiltRecord, format!("{name} pass {ordinal}: prebuilt[{index}] is null"));
                }
                ops.push(Op::Constant { slot, src, bytes });
            }
            ops.push(Op::Stamp { address: entry + PREBUILT_EPOCH });
        }
    }
    Ok(Plan { pass, ordinal, record, ops, payload, proxy_image })
}

fn check_constant_slot(name: &str, slot: u16) -> std::result::Result<(), Skip> {
    if usize::from(slot >> 2) >= CONST_GROUPS {
        return skip(Refusal::ConstantSlotOutOfRange, format!("{name}: constant slot {slot:#x}"));
    }
    Ok(())
}

struct Cursor<'a, M: TitleMemory> {
    mem: &'a M,
    lists: usize,
    len: usize,
    at: usize,
    name: &'static str,
}

impl<M: TitleMemory> Cursor<'_, M> {
    fn byte(&mut self) -> std::result::Result<u8, Skip> {
        if self.at >= self.len {
            return skip(Refusal::BindListOutOfRange, format!("{}: bind list byte {} of {}", self.name, self.at, self.len));
        }
        let value = self.mem.u8_at(self.lists + self.at).or_skip("bind list")? as u8;
        self.at += 1;
        Ok(value)
    }
}

/// Stock tag resolution (`002EBB00.c:300-315`, `498-512`).
fn resolve_texture<M: TitleMemory>(mem: &M, name: &str, handle: u64) -> std::result::Result<u64, Skip> {
    if handle & TAG_BIT == 0 {
        return Ok(handle);
    }
    let object = handle & !TAG_BIT;
    if object == 0 {
        return skip(Refusal::TaggedTextureNullHandle, format!("{name}: tagged texture handle {handle:#x} has no index object"));
    }
    let index = mem.u16_at(object as usize + 6).or_skip("tag index")? as usize;
    let table = mem.u64_at(mem.global(TAG_TABLE_VA)).or_skip("qword_E76F230")? as usize;
    if table == 0 {
        return skip(Refusal::TaggedTextureNoTable, format!("{name}: qword_E76F230 is null (tag {index})"));
    }
    let entry = table + 16 * index;
    let live = (mem.u8_at(entry + 12).or_skip("tag entry +12")? as u8).min(mem.u8_at(entry + 14).or_skip("tag entry +14")? as u8);
    if live == 0 {
        return Ok(0);
    }
    let owner = mem.u64_at(entry).or_skip("tag entry +0")? as usize;
    if owner == 0 {
        return skip(Refusal::TaggedTextureNullEntry, format!("{name}: tag entry {index} counts {live} but has no object"));
    }
    mem.u64_at(owner + TAG_VIEW).or_skip("tag object +40")
}

// ---------------------------------------------------------------------------- apply

fn put_u16<M: TitleMemory>(mem: &mut M, address: usize, value: u16) -> Result<()> {
    mem.write(address, &value.to_le_bytes())
}

/// `ReplaceLegacy*SlotRefAndRelease(ctx, g, 0)` on the block: the release tables hold 0 (see
/// `transient_publish`), so the store of 0 is the only effect.
fn clear_release<M: TitleMemory>(mem: &mut M, cell: usize) -> Result<()> {
    if mem.u64_at(cell)? != 0 {
        transient_publish::log_once("material-bind-release-cell-nonzero", || {
            format!("002EBB00 native bind: release cell {cell:#x} was not zero; segment release skipped, cell cleared")
        });
    }
    mem.put_u64(cell, 0)
}

/// Pass link + fixed-state staging (E7 1.1 steps 1-2).
pub(crate) fn apply_pass<M: TitleMemory>(mem: &mut M, ctx: usize, pass: usize, record: usize) -> Result<()> {
    if mem.u64_at(ctx + CTX_PASS)? as usize != pass {
        mem.put_u64(ctx + CTX_PASS, pass as u64)?;
        mem.or_u64(ctx + CTX_STATE_DIRTY, PASS_CHANGED)?;
    }
    mem.put_u64(ctx + CTX_PENDING_RECORD, record as u64)?;
    let flags = mem.u8_at(record + 10)?;
    if flags & 0xF == 0 {
        return Ok(());
    }
    let set_bit = |mem: &mut M, bit: u32, on: bool| -> Result<()> {
        let dirty = mem.u64_at(ctx + CTX_STATE_DIRTY)?;
        mem.put_u64(ctx + CTX_STATE_DIRTY, (dirty & !(1u64 << bit)) | (u64::from(on) << bit))
    };
    if flags & 1 != 0 {
        let value = mem.u8_at(record + 6)?;
        let old = mem.u8_at(ctx + CTX_RASTER)?;
        if old != value {
            mem.put_u8(ctx + CTX_RASTER, value)?;
            let on = mem.u8_at(ctx + CTX_RASTER_SHADOW)? != value;
            set_bit(mem, 19, on)?;
        }
        mem.put_u8(ctx + CTX_RASTER_OLD, old)?;
    }
    if flags & 2 != 0 {
        let value = u16::from(mem.u8_at(record + 7)?) + 4 * u16::from(flags & 0x40);
        let old = mem.u16_at(ctx + CTX_DEPTH)?;
        if old != value {
            put_u16(mem, ctx + CTX_DEPTH, value)?;
            let on = mem.u16_at(ctx + CTX_DEPTH_SHADOW)? != value;
            set_bit(mem, 20, on)?;
        }
        put_u16(mem, ctx + CTX_DEPTH_OLD, old)?;
    }
    if flags & 8 != 0 {
        let value = u32::from(mem.u8_at(record + 9)?);
        let old = mem.u32_at(ctx + CTX_STENCIL)?;
        if old != value {
            mem.put_u32(ctx + CTX_STENCIL, value)?;
            let on = mem.u32_at(ctx + CTX_STENCIL_SHADOW)? != value;
            set_bit(mem, 25, on)?;
        }
        mem.put_u32(ctx + CTX_STENCIL_OLD, old)?;
    }
    if flags & 4 != 0 {
        let value = u16::from(mem.u8_at(record + 8)?) + 2 * u16::from(flags & 0x80);
        let old = mem.u16_at(ctx + CTX_MASK)?;
        if old != value {
            put_u16(mem, ctx + CTX_MASK, value)?;
            mem.or_u8(ctx + CTX_STATE_DIRTY_B2, 0x20)?;
        }
        put_u16(mem, ctx + CTX_MASK_OLD, old)?;
    }
    Ok(())
}

/// Applies a validated plan in stock order.
pub(crate) fn apply<M: TitleMemory>(mem: &mut M, publisher: &mut dyn ConstantPublisher, ctx: usize, plan: &Plan) -> Result<()> {
    apply_pass(mem, ctx, plan.pass, plan.record)?;
    let epoch = mem.u32_at(mem.global(FRAME_EPOCH_VA))?;
    for op in &plan.ops {
        match *op {
            Op::Constant { slot, src, bytes } => {
                let group = usize::from(slot >> 2);
                ensure!(group < CONST_GROUPS, "constant slot {slot:#x}");
                publisher.publish(mem, ctx, slot, src, bytes)?;
                clear_release(mem, ctx + CTX_RELEASE_CONST + 8 * group)?;
                put_u16(mem, ctx + CTX_PENDING_F + 2 * group, 0)?;
            }
            Op::Texture { slot, view } => {
                let group = usize::from(slot >> 2);
                ensure!(group < SLOT_A_GROUPS, "texture slot {slot:#x}");
                let cell = ctx + CTX_SLOTS_A + 8 * group;
                if mem.u64_at(cell)? != view {
                    mem.put_u64(cell, view)?;
                    mem.or_u64(ctx + CTX_DIRTY, 1u64 << (slot & 3))?;
                    clear_release(mem, ctx + CTX_RELEASE_TEXTURE + 8 * group)?;
                    put_u16(mem, ctx + CTX_PENDING_A + 2 * group, 0)?;
                }
            }
            Op::Stamp { address } => mem.put_u64(address, u64::from(epoch))?,
        }
    }
    Ok(())
}

/// Pre-apply CPU bytes, addressed in title memory even when the publisher writes via its own
/// `RawMemory`. Arena allocations and upload bytes are frame-owned and are not rolled back.
#[derive(Default)]
struct BindSnapshot {
    spans: Vec<(usize, Range<usize>)>,
    bytes: Vec<u8>,
}

impl BindSnapshot {
    fn capture(mem: &impl TitleMemory, ctx: usize, plan: &Plan) -> Result<Self> {
        let mut snapshot = Self::default();
        let mut save = |address, len| snapshot.save(mem, address, len);
        save(ctx + 0x121C0, 0x122B0 - 0x121C0)?;
        // Pass/fixed-state dirty bits are outside the current/shadow fixed-state span.
        save(ctx + CTX_STATE_DIRTY, 8)?;
        save(ctx + CTX_DIRTY, 8)?;
        save(ctx + CTX_PENDING_RECORD, 0x125EC - CTX_PENDING_RECORD)?;
        for op in &plan.ops {
            match *op {
                Op::Constant { slot, .. } => {
                    let group = usize::from(slot >> 2);
                    save(ctx + CTX_SLOTS_F + 8 * group, 8)?;
                    save(ctx + CTX_CONST_RECORDS + CONST_RECORD_BYTES * group, CONST_RECORD_BYTES)?;
                    save(ctx + CTX_PENDING_F + 2 * group, 2)?;
                    save(ctx + CTX_RELEASE_CONST + 8 * group, 8)?;
                }
                Op::Texture { slot, .. } => {
                    let group = usize::from(slot >> 2);
                    save(ctx + CTX_SLOTS_A + 8 * group, 8)?;
                    save(ctx + CTX_PENDING_A + 2 * group, 2)?;
                    save(ctx + CTX_RELEASE_TEXTURE + 8 * group, 8)?;
                }
                Op::Stamp { address } => save(address, 8)?,
            }
        }
        Ok(snapshot)
    }

    fn save(&mut self, mem: &impl TitleMemory, address: usize, len: usize) -> Result<()> {
        let range = self.bytes.len()..self.bytes.len() + len;
        self.bytes.resize(range.end, 0);
        mem.read(address, &mut self.bytes[range.clone()])
            .map_err(|error| error.context(format!("snapshot {len:#x} bytes at {address:#x}")))?;
        self.spans.push((address, range));
        Ok(())
    }

    fn restore(self, mem: &mut impl TitleMemory) -> Result<()> {
        let mut first_error = None;
        for (address, range) in self.spans.into_iter().rev() {
            if let Err(error) = mem.write(address, &self.bytes[range]) {
                if first_error.is_none() {
                    first_error = Some(error.context(format!("restore at {address:#x}")));
                }
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}

/// One call on the block: plan, snapshot, then apply. An apply refusal restores the CPU bytes;
/// the export separately invalidates the previous pass and pending recipe before a draw can run.
pub(crate) fn serve<M: TitleMemory>(
    mem: &mut M,
    registry: &dyn PassRegistry,
    publisher: &mut dyn ConstantPublisher,
    image: usize,
    tls: usize,
    set: usize,
    ctx: usize,
    pass_index: u32,
) -> std::result::Result<Plan, Skip> {
    let plan = plan(mem, registry, image, tls, set, pass_index)?;
    let snapshot = BindSnapshot::capture(mem, ctx, &plan)
        .map_err(|error| Skip { reason: Refusal::UnreadableInput, detail: format!("{error:#}") })?;
    let result = catch_unwind(AssertUnwindSafe(|| apply(mem, publisher, ctx, &plan)));
    if matches!(&result, Ok(Ok(()))) {
        return Ok(plan);
    }
    let restored = snapshot.restore(mem);
    let (reason, mut detail) = match result {
        Ok(Err(error)) => (Refusal::ApplyFailed, format!("{error:#}")),
        Err(_) => (Refusal::Panicked, "native material bind apply panicked".into()),
        Ok(Ok(())) => unreachable!(),
    };
    if let Err(error) = restored {
        detail.push_str(&format!("; CPU rollback failed: {error:#}"));
    }
    skip(reason, detail)
}

// ---------------------------------------------------------------------------- live export

/// Stock emits a scalar only for an absolute dword below the stage's exclusive
/// user-data end. A present stage without reflection cannot prove inactivity.
fn scalar_outside_stages(id: u8, window: Option<(u8, u8)>, ends: impl IntoIterator<Item = Option<u16>>) -> bool {
    let Some((base, count)) = window else { return false };
    if id >= 0x80 || id >= count {
        return false;
    }
    let at = u16::from(base) + u16::from(id);
    let mut ends = ends.into_iter().peekable();
    ends.peek().is_some() && ends.all(|end| end.is_some_and(|end| at >= end))
}

enum LiveRegistry {
    Generic,
    Model,
}

/// Shared reflection proof for a linked graphics pass. Missing metadata is
/// insufficient to discard a storage-relative scalar.
pub(crate) fn inactive_graphics_scalar(image: usize, pass: usize, id: u8) -> bool {
    LiveRegistry::Generic.inactive_graphics_scalar(image, pass, id)
}

impl PassRegistry for LiveRegistry {
    fn effect_name(&self, image: usize, effect: usize) -> Option<&'static str> {
        crate::startup_output::startup_row180_passtables::owned_effect_name(image, effect)
    }
    fn pass_identity(&self, image: usize, pass: usize) -> Option<(&'static str, usize)> {
        crate::startup_output::startup_row180_passtables::native_pass_identity(image, pass).map(|(name, _, _, ordinal)| (name, ordinal))
    }
    fn inactive_graphics_scalar(&self, image: usize, pass: usize, id: u8) -> bool {
        use crate::startup_effect_readiness::PassStages;
        use crate::startup_native_pass_slots::{linked_scalar_window, native_pass_user_bytes};
        use crate::startup_output::startup_row180_passtables::native_pass_identity;

        let Some((_, ready, effect_ordinal, ordinal)) = native_pass_identity(image, pass) else { return false };
        let Some(entry) = ready.effects().iter().find(|e| e.ordinal == effect_ordinal) else { return false };
        let Some(PassStages::Graphics { vertex, fragment, .. }) = entry.passes.get(ordinal).map(|p| &p.stages) else {
            return false;
        };
        let window = native_pass_user_bytes(image, pass).as_ref().and_then(linked_scalar_window);
        let ends = std::iter::once(*vertex).chain(*fragment).map(|stage| {
            let program = ready.stage(stage)?.program.as_ref()?;
            Some(program.reflection.user_data_dwords.end)
        });
        scalar_outside_stages(id, window, ends)
    }

    fn model_material_scalar(&self, image: usize, pass: usize) -> Option<ModelLayout> {
        use crate::startup_effect_readiness::PassStages;
        use crate::startup_native_pass_slots::{linked_scalar_window, native_pass_user_bytes};
        use crate::startup_output::startup_row180_passtables::native_pass_identity;

        if !matches!(self, Self::Model) {
            return None;
        }
        let window = native_pass_user_bytes(image, pass).as_ref().and_then(linked_scalar_window);
        if !matches!(window, Some((10, count)) if count > 1) {
            return None;
        }
        let (name, ready, effect_ordinal, ordinal) = native_pass_identity(image, pass)?;
        let entry = ready.effects().iter().find(|e| e.ordinal == effect_ordinal)?;
        let row = entry.passes.get(ordinal)?;
        let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &row.stages else {
            return None;
        };
        let mesh = sv_shader::fxdb::pass_stage_input(&ready, &row.stages, *vertex).ok()?;
        let pixel = sv_shader::fxdb::pass_stage_input(&ready, &row.stages, *pixel).ok()?;
        model_pair(name, ordinal, &mesh, &pixel)
    }

    fn proxy_material_scalar(&self, image: usize, pass: usize) -> Option<ProxyLayout> {
        use super::mesh_route::proxy_contract;
        use crate::startup_effect_readiness::PassStages;
        use crate::startup_native_pass_slots::{linked_scalar_window, native_pass_user_bytes};
        use crate::startup_output::startup_row180_passtables::native_pass_identity;

        if !matches!(self, Self::Generic) || proxy_invocation(image).is_none() {
            return None;
        }
        let (name, ready, effect, ordinal) = native_pass_identity(image, pass)?;
        let window = native_pass_user_bytes(image, pass).as_ref().and_then(linked_scalar_window)?;
        if window.0 != 10 || window.1 < 2 {
            return None;
        }
        let entry = ready.effects().iter().find(|e| e.ordinal == effect)?;
        let row = entry.passes.get(ordinal)?;
        let PassStages::Graphics { vertex, fragment, .. } = &row.stages else { return None };
        let input = sv_shader::fxdb::pass_stage_input(&ready, &row.stages, *vertex).ok()?;
        let user_end = |stage| ready.stage(stage).and_then(|s| s.program.as_ref())
            .map(|p| p.reflection.user_data_dwords.end);
        if name == "prop_batch_slod" {
            return (proxy_contract::slod_material(&input)
                && fragment.is_none_or(|pixel| user_end(pixel).is_some_and(|end| end <= 11)))
                .then_some(ProxyLayout::Slod);
        }
        let pixel = (*fragment)?;
        if user_end(*vertex)? != 12 || user_end(pixel)? != 12 {
            return None;
        }
        let pixel = sv_shader::fxdb::pass_stage_input(&ready, &row.stages, pixel).ok()?;
        if name == "prop_batch_lod" {
            return proxy_contract::lod_pair(&input, &pixel).then_some(ProxyLayout::Lod);
        }
        // A shared shader pair can serve more than one effect. Require its
        // selection and queue fields in the same linked global block.
        let fields = if vertex.ordinal == 1846 { (0x540, 0x300) } else { (0x560, 0x320) };
        if proxy_contract::offsets(&ready, entry, row).ok() != Some(fields) {
            return None;
        }
        let (count, layered) = proxy_contract::batch_layout(&input, &pixel)?;
        Some(ProxyLayout::Batch { count, layered })
    }

    fn read_model_bytes(&self, _: &dyn TitleMemory, src: usize, bytes: &mut [u8]) -> Result<()> {
        // RawMemory assumes stock CPU access. This record was only addressed
        // by the console shader, so validate the entire span at the copy.
        sv_core::startup_title_memory::read_title_memory(src as *const u8, bytes)
    }

    fn pass_link(&self, image: usize, pass: usize) -> std::result::Result<(), String> {
        match crate::startup_native_pass_slots::native_pass_link(image, pass) {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err("passtables did not publish the handle".into()),
            Err(error) => Err(format!("{error:#}")),
        }
    }
}

/// Uses the checked block publisher before the ABI maps errors to a guest release word.
struct LivePublisher;

/// 0009B44A inlines the same binding list and fixed-state operations as 002EBB00.
/// A failed bind must stop before 0009BB00 can consume stale material state.
pub(super) fn bind_model(image: usize, tls: usize, set: usize, ctx: usize, variation: u32) -> Result<Plan> {
    serve(&mut RawMemory(image), &LiveRegistry::Model, &mut LivePublisher, image, tls, set, ctx, variation)
        .map_err(|why| anyhow::anyhow!("{}: {}", why.reason.name(), why.detail))
}

impl ConstantPublisher for LivePublisher {
    fn publish(&mut self, _mem: &mut dyn TitleMemory, ctx: usize, slot: u16, src: usize, bytes: u64) -> Result<()> {
        ensure!(transient_publish::is_block(ctx), "native constant publisher declined ctx {ctx:#x}");
        // Path B stock can publish a borrowed pointer without reading it here. The native
        // owner copies now: make an unreadable/short span a transactional refusal, not an AV.
        let mut payload = vec![0u8; usize::try_from(bytes)?];
        if !payload.is_empty() {
            sv_core::startup_title_memory::read_title_memory(src as *const u8, &mut payload)?;
        }
        // SAFETY: the caller owns this checked block and the arena copies our snapshot synchronously.
        unsafe { transient_publish::publish_live_constant(ctx, slot, payload.as_ptr() as usize, bytes) }.map(drop)
    }
}

/// Paired records preserve engine order including the mesh ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProxyRecord {
    Slod,
    Lod([u32; 5]),
    Batch { words: [u32; 12], count: usize, layered: usize },
}

/// The material image lookup uses the original binding set and effect when
/// resolving the 1D image behind the T32 index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ProxyImage {
    pub(super) set: usize,
    pub(super) effect: usize,
    pub(super) id: u32,
    pub(super) record: ProxyRecord,
}

#[derive(Clone, Copy)]
struct ProxyMaterial {
    invocation: u64,
    image: usize,
    tls: usize,
    ctx: usize,
    pass: usize,
    source: ProxyImage,
}

thread_local! {
    static PROXY_MATERIAL: Cell<Option<ProxyMaterial>> = const { Cell::new(None) };
}

fn proxy_invocation(image: usize) -> Option<u64> {
    sv_frame::recording_scope::current_native_recording()
        .filter(|scope| scope.image == image)
        .map(|scope| scope.producer_invocation)
}

/// A bind may drive several segments. Only a committed bind in this producer
/// invocation can supply the material image for its linked mesh pass.
pub(super) fn proxy_material_image(image: usize, tls: usize, ctx: usize, pass: usize) -> Result<ProxyImage> {
    PROXY_MATERIAL.get()
        .filter(|r| (r.image, r.tls, r.ctx, r.pass) == (image, tls, ctx, pass)
            && proxy_invocation(image) == Some(r.invocation))
        .map(|r| r.source)
        .ok_or_else(|| anyhow::anyhow!("missing proxy material for context {ctx:#x} pass {pass:#x}"))
}

fn generic_bind(
    image: usize, tls: usize, ctx: usize, bind: impl FnOnce() -> std::result::Result<Plan, Skip>,
) -> std::result::Result<(), Skip> {
    PROXY_MATERIAL.set(None);
    let plan = bind()?;
    if let Some(source) = plan.proxy_image {
        let Some(invocation) = proxy_invocation(image) else {
            return skip(Refusal::PrebuiltScalarStorageRelative, "proxy material outside its native recording");
        };
        PROXY_MATERIAL.set(Some(ProxyMaterial { invocation, image, tls, ctx, pass: plan.pass, source }));
    }
    Ok(())
}

/// Entry cut of `ApplyEffectTechniqueBindingsToContext` (`002EBB00`): `rdi` binding set, `rsi` ctx,
/// `edx` pass index; the thunk adds `rcx` = PE image base and `r8` = title TLS (`fs:0`). A ctx that
/// is not a native state block returns `handled = 0` and the thunk replays stock. On the block every
/// call is answered (`handled = 1`): served, or refused by name with the pass and recipe invalidated.
///
/// # Safety
/// The arguments are the caller's live engine objects (as for the stock body); `tls` is the calling
/// title thread's `fs:0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_apply_effect_technique_bindings(
    set: usize,
    ctx: usize,
    pass_index: u32,
    image: usize,
    tls: usize,
) -> Handled {
    if !transient_publish::is_block(ctx) {
        PROXY_MATERIAL.set(None);
        return DECLINED;
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        generic_bind(image, tls, ctx, || {
            serve(&mut RawMemory(image), &LiveRegistry::Generic, &mut LivePublisher, image, tls, set, ctx, pass_index)
        })
    }));
    match result {
        Ok(Ok(_)) => {
            SERVED.fetch_add(1, Ordering::Relaxed);
        }
        Ok(Err(why)) => {
            // A void bind is followed by a draw. Never let a refused bind draw the previous
            // material, and never let the stock post-item commit replay its previous state row.
            let _ = invalidate_pass(&mut RawMemory(image), ctx);
            note(&why);
        }
        Err(_) => {
            let _ = invalidate_pass(&mut RawMemory(image), ctx);
            note(&Skip { reason: Refusal::Panicked, detail: "native material bind panicked".into() });
        }
    }
    Handled { value: 0, handled: 1 }
}

fn invalidate_pass(mem: &mut dyn TitleMemory, ctx: usize) -> Result<()> {
    mem.put_u64(ctx + CTX_PASS, 0)?;
    mem.put_u64(ctx + CTX_PENDING_RECORD, 0)
}

// ---------------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::super::transient_publish::{Arena, publish_constant};
    use super::*;

    #[test]
    fn refused_bind_invalidates_previous_pass_and_state_row() {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x200000 + 0x121D8, 0x1234).unwrap();
        mem.put_u64(0x200000 + 0x125D8, 0x5678).unwrap();
        invalidate_pass(&mut mem, 0x200000).unwrap();
        assert_eq!(mem.u64_at(0x200000 + 0x121D8).unwrap(), 0);
        assert_eq!(mem.u64_at(0x200000 + 0x125D8).unwrap(), 0);
    }

    const IMAGE: usize = 0x7000_0000;
    const TLS: usize = 0x4000_0000;
    const SET: usize = 0x1100_0000;
    const CTX: usize = 0x2000_0000;
    const E: usize = 0x3000_0000;
    const LAYOUT: usize = 0x3100_0000;
    const WORDS: usize = 0x3200_0000;
    const ROWS: usize = 0x3300_0000;
    const PAIRS: usize = 0x3400_0000;
    const STARTS: usize = 0x3500_0000;
    const LISTS: usize = 0x3600_0000;
    const SIZES: usize = 0x3700_0000;
    const CSLOTS: usize = 0x3800_0000;
    const TSLOTS: usize = 0x3900_0000;
    const SOURCES: usize = 0x3A00_0000;
    const TEXTURES: usize = 0x3B00_0000;
    const PREBUILT: usize = 0x3C00_0000;
    const DATA: usize = 0x3D00_0000;
    const PASS0: usize = 0x5000_0000;
    const PASS1: usize = 0x5000_0010;

    struct Registry {
        linked: bool,
    }

    impl PassRegistry for Registry {
        fn effect_name(&self, image: usize, effect: usize) -> Option<&'static str> {
            (image == IMAGE && effect == E).then_some("fx")
        }
        fn pass_identity(&self, image: usize, pass: usize) -> Option<(&'static str, usize)> {
            if image != IMAGE {
                return None;
            }
            match pass {
                PASS0 => Some(("fx", 0)),
                PASS1 => Some(("fx", 1)),
                _ => None,
            }
        }
        fn inactive_graphics_scalar(&self, _: usize, pass: usize, id: u8) -> bool {
            pass == PASS0 && scalar_outside_stages(id, Some((10, 2)), [Some(11)])
        }
        fn pass_link(&self, _: usize, _: usize) -> std::result::Result<(), String> {
            if self.linked { Ok(()) } else { Err("unlinked".into()) }
        }
    }

    struct Publisher(Arena<u64>, Vec<(u16, usize, u64)>);

    impl ConstantPublisher for Publisher {
        fn publish(&mut self, mem: &mut dyn TitleMemory, ctx: usize, slot: u16, src: usize, bytes: u64) -> Result<()> {
            self.1.push((slot, src, bytes));
            publish_constant(mem, &mut self.0, ctx, slot, src, bytes).map(|_| ())
        }
    }

    fn publisher() -> Publisher {
        Publisher(Arena::new(64 << 10), Vec::new())
    }

    fn put16(mem: &mut FakeMemory, a: usize, v: u16) {
        mem.write(a, &v.to_le_bytes()).unwrap();
    }

    /// One effect, technique 0 = passes 0..2 (base 0), technique 1 = pass 1 (base 1).
    /// k0 = 3 textures (slots 0x14, 0, 0x22), k3 = 2 constants (slots 0x2B/48 B, 0x31/32 B).
    fn world(lists: &[u8], side_dwords: u8) -> FakeMemory {
        let mut m = FakeMemory::default();
        m.put_u64(SET, E as u64).unwrap();
        m.put_u64(SET + 8, SOURCES as u64).unwrap();
        m.put_u64(SET + 16, TEXTURES as u64).unwrap();
        m.put_u64(E, LAYOUT as u64).unwrap();
        m.put_u64(E + 0xC68, WORDS as u64).unwrap();
        m.put_u64(E + 0xC70, ROWS as u64).unwrap();
        m.put_u64(E + 0xC78, PAIRS as u64).unwrap();
        m.put_u64(E + 0xCF8, 2 | (2 << 16)).unwrap();
        m.put_u8(E + 0xCFD, side_dwords).unwrap();
        m.put_u32(WORDS, 2 << 24).unwrap(); // base 0, two passes
        m.put_u32(WORDS + 4, (1 << 24) | (1 << 15)).unwrap();
        m.put_u64(PAIRS, PASS0 as u64).unwrap();
        m.put_u64(PAIRS + 8, PASS1 as u64).unwrap();
        m.put_u8(LAYOUT, 2).unwrap();
        m.put_u8(LAYOUT + 1, 3).unwrap();
        m.put_u64(LAYOUT + 0x18, SIZES as u64).unwrap();
        m.put_u64(LAYOUT + 0x28, CSLOTS as u64).unwrap();
        m.put_u64(LAYOUT + 0x30, TSLOTS as u64).unwrap();
        m.put_u64(LAYOUT + 0x58, STARTS as u64).unwrap();
        m.put_u64(LAYOUT + 0x60, LISTS as u64).unwrap();
        put16(&mut m, LAYOUT + 0x68, 2);
        put16(&mut m, LAYOUT + 0x6A, lists.len() as u16);
        // Pass 0 starts at 0, pass 1 at 0 too (same list) unless a test rewrites it.
        put16(&mut m, STARTS, 0);
        put16(&mut m, STARTS + 2, 0);
        m.write(LISTS, lists).unwrap();
        for (i, (slot, size)) in [(0x2Bu16, 48u16), (0x31, 32)].into_iter().enumerate() {
            put16(&mut m, CSLOTS + 2 * i, slot);
            put16(&mut m, SIZES + 2 * i, size);
        }
        for (i, slot) in [0x14u16, 0, 0x22].into_iter().enumerate() {
            put16(&mut m, TSLOTS + 2 * i, slot);
        }
        // Constant sources.
        for i in 0..2 {
            let src = DATA + 0x100 * i;
            m.put_u64(SOURCES + 8 * i, src as u64).unwrap();
            m.write(src, &vec![0x10 + i as u8; 64]).unwrap();
        }
        // Plain texture handles.
        m.put_u64(TEXTURES, 0xAAAA_0000).unwrap();
        m.put_u64(TEXTURES + 8, 0xBBBB_0000).unwrap();
        m.put_u64(TEXTURES + 16, 0xCCCC_0000).unwrap();
        // Selector byte 0; epoch; trailing slot 0x3C (group 15).
        m.put_u8(TLS - 0x944, 0).unwrap();
        let (epoch, trailing) = (m.g(FRAME_EPOCH_VA), m.g(TRAILING_SLOT_VA));
        m.put_u32(epoch, 0x55).unwrap();
        put16(&mut m, trailing, 0x3C);
        m
    }

    fn run(m: &mut FakeMemory, p: &mut Publisher, linked: bool, pass: u32) -> std::result::Result<Plan, Skip> {
        serve(m, &Registry { linked }, p, IMAGE, TLS, SET, CTX, pass)
    }

    struct FailingPublisher {
        arena: Arena<u64>,
        uploads: Vec<usize>,
        before_second: Option<(u64, u64, u64)>,
        panic: bool,
    }

    impl ConstantPublisher for FailingPublisher {
        fn publish(&mut self, mem: &mut dyn TitleMemory, ctx: usize, slot: u16, src: usize, bytes: u64) -> Result<()> {
            if self.uploads.len() == 1 {
                self.before_second = Some((
                    mem.u64_at(ctx + 0x40 + 8 * 5)?,
                    mem.u64_at(ctx + 0x5540 + 8 * 10)?,
                    mem.u64_at(PREBUILT + 8)?,
                ));
            }
            publish_constant(mem, &mut self.arena, ctx, slot, src, bytes)?;
            let group = usize::from(slot >> 2);
            self.uploads.push(mem.u64_at(ctx + 0x73C0 + 64 * group + 0x18)? as usize);
            if self.uploads.len() == 2 {
                // Fail after CPU publication, so the partly completed operation needs undo too.
                if self.panic {
                    panic!("injected publisher panic");
                }
                anyhow::bail!("injected publisher error");
            }
            Ok(())
        }
    }

    fn check_publish_rollback(panic: bool, reason: Refusal) {
        // Texture, first constant, its stamp, then the failing second constant.
        let mut m = world(&[0xFF, 0, 1, 0, 2, 0, 1], 0);
        m.put_u64(SET + 48, PREBUILT as u64).unwrap();
        m.put_u64(PREBUILT, DATA as u64).unwrap();
        m.put_u64(PREBUILT + 16, (DATA + 0x100) as u64).unwrap();
        m.write(ROWS + 6, &[7, 3, 5, 9, 0xCF]).unwrap();

        // Seed all CPU spans, including the previous pass, recipe, and touched records.
        for (address, len) in [
            (CTX + 0x121C0, 0xF0),
            (CTX + 0x123B0, 8),
            (CTX + 0x20, 8),
            (CTX + 0x125D8, 0x14),
            (CTX + 0x40 + 8 * 5, 8),
            (CTX + 0x6200 + 2 * 5, 2),
            (CTX + 0xE780 + 8 * 5, 8),
            (PREBUILT + 8, 8),
            (PREBUILT + 24, 8),
        ] {
            m.write(address, &vec![0xA6; len]).unwrap();
        }
        for group in [10, 12] {
            m.write(CTX + 0x5540 + 8 * group, &[0xB1; 8]).unwrap();
            m.write(CTX + 0x73C0 + 64 * group, &[0xB2; 64]).unwrap();
            m.write(CTX + 0x7080 + 2 * group, &[0xB3; 2]).unwrap();
            m.write(CTX + 0xDAC0 + 8 * group, &[0xB4; 8]).unwrap();
        }
        m.put_u64(CTX + CTX_PASS, PASS1 as u64).unwrap();
        m.put_u64(CTX + CTX_DIRTY, 1 << 40).unwrap();
        m.put_u64(CTX + CTX_PENDING_RECORD, (ROWS + ROW_BYTES) as u64).unwrap();
        let mut expected = FakeMemory { bytes: m.bytes.clone() };
        let mut p = FailingPublisher { arena: Arena::new(64 << 10), uploads: Vec::new(), before_second: None, panic };
        let err = serve(&mut m, &Registry { linked: true }, &mut p, IMAGE, TLS, SET, CTX, 0).unwrap_err();
        assert_eq!(err.reason, reason, "{}", err.detail);
        assert_eq!(p.before_second, Some((0xAAAA_0000, (CTX + 0x73C0 + 64 * 10) as u64, 0x55)));
        assert_eq!(p.uploads.len(), 2);

        // CPU memory returns to the previous bind; the two frame-owned uploads survive.
        expected.write(p.uploads[0], &[0x10; 48]).unwrap();
        expected.write(p.uploads[1], &[0x11; 32]).unwrap();
        assert_eq!(m.bytes, expected.bytes);
    }

    #[test]
    fn publisher_error_rolls_back_cpu_bind() {
        check_publish_rollback(false, Refusal::ApplyFailed);
    }

    #[test]
    fn publisher_panic_rolls_back_cpu_bind() {
        check_publish_rollback(true, Refusal::Panicked);
    }

    #[test]
    fn path_a_zero_default_textures_and_constants() {
        // {id, flag=1, nA=3 [0,1,2], nD=2 [1,0]}
        let mut m = world(&[0xFF, 1, 3, 0, 1, 2, 2, 1, 0], 8);
        let mut p = publisher();
        m.put_u64(CTX + 0x40 + 8 * 8, 0xCCCC_0000).unwrap(); // slot 0x22 already bound: no store
        m.put_u64(CTX + 0xE780 + 8 * 5, 0).unwrap();
        m.write(CTX + 0x6200 + 10, &[9, 9]).unwrap();
        let plan = run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(plan.pass, PASS0);
        assert_eq!(plan.record, ROWS);
        // Zero default first (32 bytes into 0x3C), then constants in list order 1, 0.
        assert_eq!(p.1[0], (0x3C, ZEROS.as_ptr() as usize, 32));
        assert_eq!(p.1[1], (0x31, DATA + 0x100, 32));
        assert_eq!(p.1[2], (0x2B, DATA, 48));
        // Constant record of 0x2B (group 10) holds a copy of the engine bytes.
        let rec = CTX + 0x73C0 + 0x40 * 10;
        assert_eq!(m.u64_at(CTX + 0x5540 + 8 * 10).unwrap(), rec as u64);
        let dst = m.u64_at(rec + 0x18).unwrap() as usize;
        let mut b = [0u8; 48];
        m.read(dst, &mut b).unwrap();
        assert_eq!(b, [0x10; 48]);
        assert_eq!(m.u32_at(rec + 8).unwrap(), 3);
        // Textures: slot 0x14 (group 5) stored, slot 0 skipped, 0x22 unchanged.
        assert_eq!(m.u64_at(CTX + 0x40 + 8 * 5).unwrap(), 0xAAAA_0000);
        assert_eq!(m.u16_at(CTX + 0x6200 + 10).unwrap(), 0);
        let dirty = m.u64_at(CTX + 0x20).unwrap();
        assert_eq!(dirty & 0xF, 1, "only slot 0x14 (bit 0) changed");
        assert_eq!(dirty & (0x1000 << 3), 0x1000 << 3);
        // Release tables stay zero.
        for g in 0..0x40 {
            assert_eq!(m.u64_at(CTX + 0xDAC0 + 8 * g).unwrap(), 0);
            assert_eq!(m.u64_at(CTX + 0xE780 + 8 * g).unwrap(), 0);
        }
        // Path A writes no epoch.
        assert_eq!(m.u64_at(PREBUILT + 8).unwrap(), 0);
    }

    #[test]
    fn path_a_no_zero_default_without_flag_size_or_slot() {
        for (flag, side, slot) in [(0u8, 8u8, 0x3Cu16), (1, 0, 0x3C), (1, 8, 0)] {
            let mut m = world(&[0xFF, flag, 0, 0], side);
            let g = m.g(TRAILING_SLOT_VA);
            put16(&mut m, g, slot);
            let mut p = publisher();
            run(&mut m, &mut p, true, 0).unwrap();
            assert!(p.1.is_empty(), "flag {flag} side {side} slot {slot}");
        }
    }

    #[test]
    fn pass_link_sets_dirty_only_on_change() {
        let mut m = world(&[0xFF, 0, 0, 0], 0);
        let mut p = publisher();
        run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(m.u64_at(CTX + 0x121D8).unwrap(), PASS0 as u64);
        assert_eq!(m.u64_at(CTX + 0x123B0).unwrap(), 0x70_0001_F0FF);
        assert_eq!(m.u64_at(CTX + 0x125D8).unwrap(), ROWS as u64);
        m.put_u64(CTX + 0x123B0, 0).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(m.u64_at(CTX + 0x123B0).unwrap(), 0, "same pass: no dirty bits");
        run(&mut m, &mut p, true, 1).unwrap();
        assert_eq!(m.u64_at(CTX + 0x121D8).unwrap(), PASS1 as u64);
        assert_eq!(m.u64_at(CTX + 0x125D8).unwrap(), (ROWS + 24) as u64);
        // Technique 1 selects base 1: pass index 0 is ordinal 1.
        m.put_u8(TLS - 0x944, 1).unwrap();
        let plan = run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!((plan.ordinal, plan.pass), (1, PASS1));
    }

    #[test]
    fn fixed_state_record_follows_flag_byte() {
        let mut m = world(&[0xFF, 0, 0, 0], 0);
        let mut p = publisher();
        // flags: all four + 0x40 + 0x80.
        m.write(ROWS + 6, &[7, 3, 5, 9, 0xCF]).unwrap();
        m.put_u8(CTX + 0x1221C, 1).unwrap();
        m.put_u8(CTX + 0x1228C, 7).unwrap(); // shadow equals new: bit 19 cleared
        put16(&mut m, CTX + 0x1221E, 2);
        put16(&mut m, CTX + 0x1228E, 0); // differs: bit 20 set
        m.put_u32(CTX + 0x12218, 9).unwrap(); // unchanged: no store, old staged
        put16(&mut m, CTX + 0x12228, 4);
        m.put_u64(CTX + 0x121D8, PASS0 as u64).unwrap();
        m.put_u64(CTX + 0x123B0, 1 << 19).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(m.u8_at(CTX + 0x1221C).unwrap(), 7);
        assert_eq!(m.u8_at(CTX + 0x125E0).unwrap(), 1);
        assert_eq!(m.u16_at(CTX + 0x1221E).unwrap(), 3 + 0x100);
        assert_eq!(m.u16_at(CTX + 0x125E2).unwrap(), 2);
        assert_eq!(m.u32_at(CTX + 0x12218).unwrap(), 9);
        assert_eq!(m.u32_at(CTX + 0x125E8).unwrap(), 9);
        assert_eq!(m.u16_at(CTX + 0x12228).unwrap(), 5 + 0x100);
        assert_eq!(m.u16_at(CTX + 0x125E4).unwrap(), 4);
        assert_eq!(m.u64_at(CTX + 0x123B0).unwrap(), (1 << 20) | (0x20 << 16));
        // Flags with an empty low nibble touch nothing but the pending record.
        let mut m = world(&[0xFF, 0, 0, 0], 0);
        m.write(ROWS + 6, &[7, 3, 5, 9, 0xC0]).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(m.u8_at(CTX + 0x1221C).unwrap(), 0);
        assert_eq!(m.u16_at(CTX + 0x1221E).unwrap(), 0);
    }

    #[test]
    fn tagged_texture_resolves_through_the_entry_table() {
        let mut m = world(&[0xFF, 0, 1, 2, 0], 0);
        let mut p = publisher();
        let tag_object = 0x6100_0000usize;
        let table = 0x6200_0000usize;
        let owner = 0x6300_0000usize;
        m.put_u64(TEXTURES + 16, TAG_BIT | tag_object as u64).unwrap();
        put16(&mut m, tag_object + 6, 3);
        let g = m.g(TAG_TABLE_VA);
        m.put_u64(g, table as u64).unwrap();
        m.put_u64(table + 48, owner as u64).unwrap();
        m.put_u32(table + 48 + 12, 0x0102).unwrap(); // low byte 2
        m.put_u8(table + 48 + 14, 5).unwrap();
        m.put_u64(owner + 40, 0xDEAD_0000).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(m.u64_at(CTX + 0x40 + 8 * 8).unwrap(), 0xDEAD_0000);
        // A zero count resolves to 0 (unbind).
        m.put_u8(table + 48 + 14, 0).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(m.u64_at(CTX + 0x40 + 8 * 8).unwrap(), 0);
        // Tag bit with no object is refused.
        m.put_u64(TEXTURES + 16, TAG_BIT).unwrap();
        let err = run(&mut m, &mut p, true, 0).unwrap_err();
        assert_eq!(err.reason, Refusal::TaggedTextureNullHandle);
    }

    #[test]
    fn path_b_trailing_record_textures_prebuilt_constants_and_stamps() {
        // {id 0xFF, flag 1, nA 1 [0], nD 2 [0, 1]}; constant 1's slot is null -> stamp only.
        let mut m = world(&[0xFF, 1, 1, 0, 2, 0, 1], 8);
        put16(&mut m, CSLOTS + 2, 0);
        let mut p = publisher();
        m.put_u64(SET + 48, PREBUILT as u64).unwrap();
        let (r0, trailing) = (DATA + 0x400, DATA + 0x800);
        m.write(r0, &[0x77; 48]).unwrap();
        m.write(trailing, &[0x66; 32]).unwrap();
        m.put_u64(PREBUILT, r0 as u64).unwrap();
        m.put_u64(PREBUILT + 32, trailing as u64).unwrap(); // index k3 = 2
        let plan = run(&mut m, &mut p, true, 0).unwrap();
        assert_eq!(p.1, vec![(0x3C, trailing, 32), (0x2B, r0, 48)]);
        assert_eq!(
            plan.ops.iter().filter(|op| matches!(op, Op::Stamp { .. })).count(),
            3,
            "trailing + both listed constants"
        );
        assert_eq!(m.u64_at(PREBUILT + 32 + 8).unwrap(), 0x55);
        assert_eq!(m.u64_at(PREBUILT + 8).unwrap(), 0x55);
        assert_eq!(m.u64_at(PREBUILT + 16 + 8).unwrap(), 0x55);
        let rec = CTX + 0x73C0 + 0x40 * 15;
        let dst = m.u64_at(rec + 0x18).unwrap() as usize;
        let mut b = [0u8; 32];
        m.read(dst, &mut b).unwrap();
        assert_eq!(b, [0x66; 32]);
        assert_eq!(m.u32_at(rec + 8).unwrap(), 2, "4n bytes -> n>>2 vec4");
        assert_eq!(m.u64_at(CTX + 0x40 + 8 * 5).unwrap(), 0xAAAA_0000);
    }

    #[test]
    fn path_b_without_flag_neither_publishes_nor_stamps_the_trailing_record() {
        let mut m = world(&[0xFF, 0, 0, 0], 8);
        let mut p = publisher();
        m.put_u64(SET + 48, PREBUILT as u64).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert!(p.1.is_empty());
        assert_eq!(m.u64_at(PREBUILT + 32 + 8).unwrap(), 0);
        // flag set, zero param block: stamp, no publish.
        let mut m = world(&[0xFF, 1, 0, 0], 0);
        m.put_u64(SET + 48, PREBUILT as u64).unwrap();
        run(&mut m, &mut p, true, 0).unwrap();
        assert!(p.1.is_empty());
        assert_eq!(m.u64_at(PREBUILT + 32 + 8).unwrap(), 0x55);
    }

    #[test]
    fn path_b_mounted_world_depth_scalar_reflection() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_one};
        use crate::startup_effect_readiness::{EffectReadiness, PassStages};
        use crate::startup_native_pass_slots::{link_graphics_pass, linked_scalar_window};
        use std::io::{Read, Seek, SeekFrom};
        use std::sync::Arc;

        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);

        // VS 5136 copies s19 to s45 at PC 14h and consumes it at
        // 738h/7C0h/7C8h. Its last user dword must remain live.
        for (name, vs, end, inactive) in [
            ("standard", 552, 11, true),
            ("standard_uber_4lyr_spx_dm_hbb", 5108, 11, true),
            ("standard_uber_4lyr_dpm_dfm_dm_hbb", 5136, 12, false),
        ] {
            let ready = EffectReadiness::build_for_effect(Arc::clone(&db), false, name)?;
            let effect = ready.effect(name).unwrap();
            let PassStages::Graphics { vertex, fragment, .. } = &effect.passes[0].stages else {
                panic!("{name} pass 0 expected graphics");
            };
            assert_eq!((vertex.family, vertex.ordinal), (0, vs), "{name}");
            // Only the layout matters. Give each semantic a stable test slot
            // without a live title registry or publishing any bindings.
            let mut ids = HashMap::new();
            let link = link_graphics_pass(&ready, effect, name, 0, &mut |class, hash| {
                let next = (ids.len() as u16 + 1) << 2;
                *ids.entry((class, hash)).or_insert(next)
            })?;
            assert_eq!(link.tables.len(), 3, "{name}");
            let window = linked_scalar_window(&link.user);
            assert_eq!(window, Some((10, 2)), "{name}");
            let ends: Vec<_> = std::iter::once(*vertex)
                .chain(*fragment)
                .map(|stage| {
                    let program = ready.stage(stage)?.program.as_ref()?;
                    Some(program.reflection.user_data_dwords.end)
                })
                .collect();
            assert_eq!(ends[0], Some(end), "{name}");
            assert!(ends.iter().all(Option::is_some), "{name}: {ends:?}");
            assert_eq!(scalar_outside_stages(1, window, ends), inactive, "{name}");
        }
        Ok(())
    }

    #[test]
    fn path_b_scalar_requires_a_linked_index_beyond_every_present_stage() {
        let window = Some((10, 2));
        assert!(scalar_outside_stages(1, window, [Some(11)]));
        assert!(scalar_outside_stages(1, window, [Some(11), Some(10)]));
        assert!(!scalar_outside_stages(0, window, [Some(11)]));
        assert!(!scalar_outside_stages(1, window, [Some(11), Some(12)]));
        assert!(!scalar_outside_stages(1, window, [Some(11), None]));
        assert!(!scalar_outside_stages(1, window, []));
        assert!(!scalar_outside_stages(1, None, [Some(11)]));
        assert!(!scalar_outside_stages(2, window, [Some(11)]));
        assert!(!scalar_outside_stages(0x80, Some((0, 0xff)), [Some(11)]));
    }

    #[test]
    fn path_b_inactive_scalar_stamps_with_either_flag_and_continues_normal_binds() {
        for flag in [0, 1] {
            let mut m = world(&[1, flag, 1, 0, 1, 0], 8);
            let mut p = publisher();
            m.put_u64(SET + SET_PREBUILT, PREBUILT as u64).unwrap();
            m.put_u64(PREBUILT, DATA as u64).unwrap();
            // The console pointer is not a native constant source.
            m.put_u64(PREBUILT + 32, 0xdead_beef).unwrap();
            let plan = run(&mut m, &mut p, true, 0).unwrap();
            assert_eq!(plan.ops.first(), Some(&Op::Stamp { address: PREBUILT + 40 }));
            assert_eq!(m.u64_at(PREBUILT + 40).unwrap(), 0x55);
            assert_eq!(m.u64_at(PREBUILT + 32).unwrap(), 0xdead_beef);
            assert_eq!(m.u64_at(PREBUILT + 8).unwrap(), 0x55);
            assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0);
            assert_eq!(m.u64_at(CTX + 0x40 + 8 * 5).unwrap(), 0xAAAA_0000);
            assert_eq!(p.1, vec![(0x2B, DATA, 48)]);
        }
    }

    struct ProxyRegistry(&'static str, Option<ProxyLayout>);

    impl PassRegistry for ProxyRegistry {
        fn effect_name(&self, image: usize, effect: usize) -> Option<&'static str> {
            (image == IMAGE && effect == E).then_some(self.0)
        }
        fn pass_identity(&self, image: usize, pass: usize) -> Option<(&'static str, usize)> {
            (image == IMAGE && pass == PASS0).then_some((self.0, 0))
        }
        fn pass_link(&self, _: usize, _: usize) -> std::result::Result<(), String> {
            Ok(())
        }
        fn proxy_material_scalar(&self, _: usize, _: usize) -> Option<ProxyLayout> {
            self.1
        }
    }

    #[test]
    fn proxy_material_requires_a_complete_owned_scalar_before_stores() {
        for (owned, size, src, id, k3, reason) in [
            (true, 1, DATA, 1, 1, Refusal::UnreadableInput),
            (true, 2, 0, 1, 1, Refusal::NullPrebuiltRecord),
            (true, 2, usize::MAX - 4, 1, 1, Refusal::UnreadableInput),
            (true, 2, DATA, 0, 1, Refusal::PrebuiltScalarStorageRelative),
            (true, 2, DATA, 1, 2, Refusal::PrebuiltScalarStorageRelative),
            (false, 2, DATA, 1, 1, Refusal::PrebuiltScalarStorageRelative),
        ] {
            let mut m = wetness(size, src);
            m.put_u8(LISTS, id).unwrap();
            m.put_u8(LAYOUT + L_K3, k3).unwrap();
            let before = m.bytes.clone();
            let registry = ProxyRegistry("prop_batch_slod", owned.then_some(ProxyLayout::Slod));
            let err = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0).unwrap_err();
            assert_eq!(err.reason, reason, "{}", err.detail);
            assert_eq!(m.bytes, before);
        }
    }

    #[test]
    fn proxy_material_paired_lod_snapshots_five_images_before_epoch_stamp() {
        use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, with_native_recording};
        let scope = ScopeRequest {
            image: IMAGE, frame: None, domain: Domain::Graphics,
            bind_owner: BindOwner::ActiveFrame, producer: Producer::Region(ENTRY_VA),
        };
        let words = [0x11335577, 0x246, 0x82004321, 0, 0xfedcba98];
        let mut m = wetness(5, DATA);
        for (i, word) in words.iter().enumerate() {
            m.put_u32(DATA + i * 4, *word).unwrap();
        }
        let bind = |m: &mut FakeMemory, owned: bool| generic_bind(IMAGE, TLS, CTX, || {
            let registry = ProxyRegistry("prop_batch_lod", owned.then_some(ProxyLayout::Lod));
            serve(m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0)
        });
        with_native_recording(scope, || {
            let read = || proxy_material_image(IMAGE, TLS, CTX, PASS0);
            bind(&mut m, true).unwrap();
            assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x55);
            m.write(DATA, &[0; 20]).unwrap();
            assert_eq!(read().unwrap(), ProxyImage { set: SET, effect: E, id: words[2], record: ProxyRecord::Lod(words) });
            for (owned, size, src, reason) in [
                (true, 4, DATA, Refusal::UnreadableInput),
                (true, 5, 0, Refusal::NullPrebuiltRecord),
                (true, 5, usize::MAX - 16, Refusal::UnreadableInput),
                (false, 5, DATA, Refusal::PrebuiltScalarStorageRelative),
            ] {
                let mut invalid = wetness(size, src);
                let before = invalid.bytes.clone();
                assert_eq!(bind(&mut invalid, owned).unwrap_err().reason, reason);
                assert_eq!(invalid.bytes, before);
                assert!(read().is_err());
            }
        });
    }

    #[test]
    fn proxy_material_batch_preserves_verified_ids_and_refuses_short_records() {
        let source = [
            7, 0x8123, 0x2070_1020, 0x4000_0000, 0xaaff_0044, 0x0123_4567,
            0xfe12_3456, 0x8765_4321, 0x57, 0x58, 0x59, 0xabcd_1234,
        ];
        for (name, count, layered) in [
            ("prop_batch", 6usize, 3),
            ("prop_batch_retroreflection", 7, 3),
            ("standard_retroreflection_batch", 7, 3),
            ("prop_batch_dirt", 7, 4),
            ("prop_batch_retroreflection_dirt", 8, 4),
            ("prop_2lyr_batch", 12, 3),
        ] {
            let bind = |m: &mut FakeMemory, owned: bool| {
                let registry = ProxyRegistry(name, owned.then_some(ProxyLayout::Batch { count, layered }));
                serve(m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0)
            };
            let size = count as u8;
            let mut words = source;
            words[count..].fill(0);
            for available in [size, size + 1] {
                let mut m = wetness(available, DATA);
                for (i, word) in source.iter().enumerate() {
                    m.put_u32(DATA + i * 4, *word).unwrap();
                }
                let plan = bind(&mut m, true).unwrap();
                assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x55);
                assert!(plan.payload.is_none());
                assert_eq!(m.u32_at(DATA + 44).unwrap(), source[11]);
                m.write(DATA, &[0; 48]).unwrap();
                assert_eq!(plan.proxy_image, Some(ProxyImage {
                    set: SET, effect: E, id: words[if count == 12 { 1 } else { 2 }],
                    record: ProxyRecord::Batch { words, count, layered },
                }), "{name}");
            }
            for (owned, size, src, reason) in [
                (true, size - 1, DATA, Refusal::UnreadableInput),
                (true, size, 0, Refusal::NullPrebuiltRecord),
                (true, size, usize::MAX - 20, Refusal::UnreadableInput),
                (false, size, DATA, Refusal::PrebuiltScalarStorageRelative),
            ] {
                let mut invalid = wetness(size, src);
                let before = invalid.bytes.clone();
                assert_eq!(bind(&mut invalid, owned).unwrap_err().reason, reason, "{name}");
                assert_eq!(invalid.bytes, before);
            }
        }
    }

    #[test]
    fn proxy_material_batch_refuses_missing_or_invalid_proof_before_stores() {
        for (name, proof) in [
            ("prop_batch_unknown", None),
            ("prop_batch_um_wind", None),
            ("prop_batch_dirt_um_wind", None),
            ("standard_retroreflection_batch", None),
            ("prop_batch", Some(ProxyLayout::Batch { count: 5, layered: 3 })),
            ("prop_batch", Some(ProxyLayout::Batch { count: 9, layered: 3 })),
            ("prop_batch", Some(ProxyLayout::Batch { count: 6, layered: 6 })),
            ("prop_batch", Some(ProxyLayout::Batch { count: 6, layered: 2 })),
            ("prop_2lyr_batch", Some(ProxyLayout::Batch { count: 11, layered: 3 })),
            ("prop_2lyr_batch", Some(ProxyLayout::Batch { count: 12, layered: 4 })),
            ("prop_2lyr_batch", Some(ProxyLayout::Batch { count: 13, layered: 3 })),
        ] {
            let mut m = wetness(8, DATA);
            let before = m.bytes.clone();
            let registry = ProxyRegistry(name, proof);
            let err = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0).unwrap_err();
            assert_eq!(err.reason, Refusal::PrebuiltScalarStorageRelative);
            assert_eq!(m.bytes, before);
        }
    }

    #[test]
    fn proxy_material_matches_committed_bind_and_recording_invocation() {
        use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, with_native_recording};
        let scope = || ScopeRequest {
            image: IMAGE, frame: None, domain: Domain::Graphics,
            bind_owner: BindOwner::ActiveFrame, producer: Producer::Region(ENTRY_VA),
        };
        let read = || proxy_material_image(IMAGE, TLS, CTX, PASS0);
        let expected = ProxyImage { set: SET, effect: E, id: 0xa1234567, record: ProxyRecord::Slod };
        let mut m = wetness(2, DATA);
        m.put_u64(DATA, 0xa1234567_99887766).unwrap();
        let bind = |m: &mut FakeMemory| generic_bind(IMAGE, TLS, CTX, || {
            let registry = ProxyRegistry("prop_batch_slod", Some(ProxyLayout::Slod));
            serve(m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0)
        });
        with_native_recording(scope(), || {
            bind(&mut m).unwrap();
            assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x55);
            m.put_u32(DATA + 4, 42).unwrap();
            assert_eq!(read().unwrap(), expected);
            assert_eq!(read().unwrap(), expected);
            assert!(proxy_material_image(IMAGE + 1, TLS, CTX, PASS0).is_err());
            assert!(proxy_material_image(IMAGE, TLS + 1, CTX, PASS0).is_err());
            assert!(proxy_material_image(IMAGE, TLS, CTX + 1, PASS0).is_err());
            assert!(proxy_material_image(IMAGE, TLS, CTX, PASS1).is_err());
            with_native_recording(scope(), || assert!(read().is_err()));
            bind(&mut m).unwrap();
            assert_eq!(read().unwrap(), ProxyImage { id: 42, ..expected });
            m.put_u8(E + E_PARAM_DWORDS, 1).unwrap();
            assert!(bind(&mut m).is_err());
            assert!(read().is_err());
            m.put_u8(E + E_PARAM_DWORDS, 2).unwrap();
            bind(&mut m).unwrap();
            assert!(catch_unwind(|| generic_bind(IMAGE, TLS, CTX, || panic!("test bind"))).is_err());
            assert!(read().is_err());
            bind(&mut m).unwrap();
            m.put_u8(LISTS, 0xFF).unwrap();
            bind(&mut m).unwrap();
            assert!(read().is_err());
            m.put_u8(LISTS, 1).unwrap();
            bind(&mut m).unwrap();
        });
        assert!(read().is_err());
        with_native_recording(scope(), || assert!(read().is_err()));
    }

    struct ModelRegistry(&'static str, usize, Option<ModelLayout>);

    impl PassRegistry for ModelRegistry {
        fn effect_name(&self, image: usize, effect: usize) -> Option<&'static str> {
            (image == IMAGE && effect == E).then_some(self.0)
        }
        fn pass_identity(&self, image: usize, pass: usize) -> Option<(&'static str, usize)> {
            (image == IMAGE && pass == PASS0).then_some((self.0, self.1))
        }
        fn pass_link(&self, _: usize, _: usize) -> std::result::Result<(), String> {
            Ok(())
        }
        fn model_material_scalar(&self, _: usize, _: usize) -> Option<ModelLayout> {
            self.2
        }
    }

    #[test]
    fn material_pair_requires_both_fingerprints_and_the_selected_pass() {
        for &(pass, mesh, pixel, _, layout) in MATERIAL_PAIRS {
            assert_eq!(layered_model_pair(pass, mesh, pixel), Some(layout));
            assert!(layered_model_pair(pass ^ 1, mesh, pixel).is_none());
            assert!(layered_model_pair(pass, (mesh.0, mesh.1 ^ 1), pixel).is_none());
            assert!(layered_model_pair(pass, mesh, (pixel.0, pixel.1 ^ 1)).is_none());
            assert!(layered_model_pair(pass, (mesh.0 + 1, mesh.1), pixel).is_none());
            assert!(layered_model_pair(pass, mesh, (pixel.0 + 1, pixel.1)).is_none());
            // PXM and PXM secmo share the mesh, with distinct validated pixels.
            for &(other_pass, other_mesh, other_pixel, _, _) in MATERIAL_PAIRS {
                if other_pass == pass && other_mesh != mesh && other_pixel != pixel {
                    assert!(layered_model_pair(pass, mesh, other_pixel).is_none());
                    assert!(material_pair_offset(layout, mesh.0, other_pixel.0).is_none());
                }
            }
        }
    }

    fn wetness(dwords: u8, src: usize) -> FakeMemory {
        let mut m = world(&[1, 0, 0, 0], dwords);
        m.put_u8(LAYOUT + L_K3, 1).unwrap();
        m.put_u64(SET + SET_PREBUILT, PREBUILT as u64).unwrap();
        m.put_u64(PREBUILT + 16, src as u64).unwrap();
        m.put_u64(PREBUILT + 24, 0x44).unwrap();
        m
    }

    fn four_layer_fixture(ordinal: usize, dwords: u8) -> FakeMemory {
        let mut m = wetness(dwords, DATA + 0x100);
        m.put_u32(WORDS, (1 << 24) | ((ordinal as u32) << 15)).unwrap();
        put16(&mut m, E + E_PASS_COUNT, 16);
        put16(&mut m, LAYOUT + L_PASS_COUNT, 16);
        m.put_u64(PAIRS + 8 * ordinal, PASS0 as u64).unwrap();
        put16(&mut m, STARTS + 2 * ordinal, 0);
        m.put_u8(LAYOUT + L_K3, 2).unwrap();
        m.put_u64(PREBUILT + 32, DATA as u64).unwrap();
        m.put_u64(PREBUILT + 40, 0x33).unwrap();
        m
    }

    #[test]
    fn four_layer_shared_terrain_captures_word_sixteen_only_on_verified_passes() {
        let kind = ModelLayout::FourLayer;
        for (name, mesh, pixel) in [
            ("standard_uber_4lyr_dpm_dfm_dm_hbb", 5142, 5116),
            ("standard_uber_4lyr_dpm_dm_hbb", 5160, 5138),
        ] {
            assert_eq!(material_pair_offset(kind, mesh, pixel), Some(0x560));
            assert_eq!(material_pair_offset(ModelLayout::Interior, mesh, pixel), None);
            for ordinal in [9, 11] {
                let pair = shared_terrain_pass(name, ordinal).unwrap();
                assert_eq!((pair.mesh.0, pair.pixel.0), (mesh, pixel));
                let registry = ModelRegistry(name, ordinal, Some(kind));
                let mut m = four_layer_fixture(ordinal, 17);
                let expected: Vec<u8> = (0..68).collect();
                m.write(DATA, &expected).unwrap();
                let plan = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0).unwrap();
                assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x44);
                assert_eq!(m.u64_at(PREBUILT + 40).unwrap(), 0x55);
                m.write(DATA, &[0; 68]).unwrap();
                assert_eq!(plan.payload, Some(ModelPayload { kind, set: SET, effect: E, bytes: expected }));
            }
            for (ordinal, words, reason) in [
                (9, 16, Refusal::UnreadableInput),
                (11, 16, Refusal::UnreadableInput),
                (10, 17, Refusal::PrebuiltScalarStorageRelative),
                (13, 17, Refusal::PrebuiltScalarStorageRelative),
            ] {
                let registry = ModelRegistry(name, ordinal, Some(kind));
                let mut m = four_layer_fixture(ordinal, words);
                let before = m.bytes.clone();
                let mut p = publisher();
                let error = serve(&mut m, &registry, &mut p, IMAGE, TLS, SET, CTX, 0).unwrap_err();
                assert_eq!(error.reason, reason, "{}", error.detail);
                assert!(p.1.is_empty());
                assert_eq!(m.bytes, before);
            }
        }
        for (mesh, pixel) in [(5142, 5138), (5160, 5116), (5143, 5117), (5161, 5139), (5122, 5101)] {
            assert_eq!(material_pair_offset(kind, mesh, pixel), None);
        }
    }

    #[test]
    fn four_layer_typed_sites_require_the_linked_stage_shapes_and_both_hashes() {
        use sv_shader::{Stage, StageInput, StageKey};
        for &(_, ms, ps, _, _) in FOUR_LAYER_PAIRS.iter().chain(UV3_PAIRS) {
            let sites = match ps.0 {
                5192 | 5197 => ([0x1E2C, 0x1F58], 0x3628),
                5193 | 5194 => ([0x1E28, 0x1F58], 0x35DC),
                5198 | 5199 => ([0x1E24, 0x1F54], 0x35DC),
                _ => panic!("missing typed image sites"),
            };
            assert_eq!(four_layer_site_pair(ms, ps), Some(sites));
            assert!(four_layer_site_pair((ms.0, ms.1 ^ 1), ps).is_none());
            assert!(four_layer_site_pair(ms, (ps.0, ps.1 ^ 1)).is_none());
            assert!(four_layer_site_pair(ms, (ps.0 ^ 1, ps.1)).is_none());
        }
        let mut mesh = StageInput::new(StageKey { family: 0, ordinal: 5109 }, Stage::Vertex, &[]);
        let mut ps = StageInput::new(StageKey { family: 1, ordinal: 5197 }, Stage::Pixel, &[]);
        mesh.user_sgprs = 11;
        ps.user_sgprs = 12;
        assert!(four_layer_stages(&mesh, &ps));
        assert!(four_layer_sites(&mesh, &ps).is_none());
        mesh.user_sgprs = 12;
        assert!(!four_layer_stages(&mesh, &ps));
        mesh.user_sgprs = 11;
        ps.user_sgprs = 11;
        assert!(!four_layer_stages(&mesh, &ps));
        ps.user_sgprs = 12;
        ps.stage = Stage::Vertex;
        assert!(!four_layer_stages(&mesh, &ps));
    }

    #[test]
    fn four_layer_checks_both_keys_and_copies_through_word_sixteen_before_stamp() {
        for (name, other, &(ordinal, mesh, pixel, _, kind)) in FOUR_LAYER_PAIRS.iter()
            .map(|pair| (FOUR_LAYER_NAME, UV3_NAME, pair))
            .chain(UV3_PAIRS.iter().map(|pair| (UV3_NAME, FOUR_LAYER_NAME, pair)))
        {
            let pairs = four_layer_pairs(name).unwrap();
            assert_eq!(four_layer_pair(pairs, ordinal, mesh, pixel), Some(ModelLayout::FourLayer));
            assert!(four_layer_pair(four_layer_pairs(other).unwrap(), ordinal, mesh, pixel).is_none());
            assert_eq!(material_pair_offset(kind, mesh.0, pixel.0), Some(0x560));
            assert!(four_layer_pair(pairs, ordinal ^ 1, mesh, pixel).is_none());
            assert!(four_layer_pair(pairs, ordinal, (mesh.0, mesh.1 ^ 1), pixel).is_none());
            assert!(four_layer_pair(pairs, ordinal, mesh, (pixel.0, pixel.1 ^ 1)).is_none());
            assert!(four_layer_pair(pairs, ordinal, mesh, (pixel.0 ^ 1, pixel.1)).is_none());
            assert!(layered_model_pair(ordinal, mesh, pixel).is_none());
            let registry = ModelRegistry(name, ordinal, Some(kind));
            for size in [17, 20] {
                let mut m = four_layer_fixture(ordinal, size);
                let expected: Vec<u8> = (0..4 * size).collect();
                m.write(DATA, &expected).unwrap();
                let plan = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0).unwrap();
                assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x44);
                assert_eq!(m.u64_at(PREBUILT + 40).unwrap(), 0x55);
                m.write(DATA, &vec![0; expected.len()]).unwrap();
                assert_eq!(plan.payload, Some(ModelPayload { kind, set: SET, effect: E, bytes: expected }));
            }
        }
    }

    #[test]
    fn four_layer_refuses_short_or_mismatched_trailing_records_before_stores() {
        use ModelLayout::{FourLayer, Interior};
        for (name, ordinal, kind, id, k3, size, reason) in [
            (FOUR_LAYER_NAME, 2, FourLayer, 1, 2, 16, Refusal::UnreadableInput),
            (FOUR_LAYER_NAME, 2, FourLayer, 1, 1, 17, Refusal::PrebuiltScalarStorageRelative),
            (FOUR_LAYER_NAME, 5, Interior, 1, 2, 17, Refusal::PrebuiltScalarStorageRelative),
            (FOUR_LAYER_NAME, 6, FourLayer, 0, 2, 17, Refusal::PrebuiltScalarStorageRelative),
            (FOUR_LAYER_NAME, 4, FourLayer, 1, 2, 17, Refusal::PrebuiltScalarStorageRelative),
            (UV3_NAME, 1, FourLayer, 1, 2, 16, Refusal::UnreadableInput),
            (UV3_NAME, 5, FourLayer, 1, 2, 17, Refusal::PrebuiltScalarStorageRelative),
            ("other", 7, FourLayer, 1, 2, 17, Refusal::PrebuiltScalarStorageRelative),
        ] {
            let mut m = four_layer_fixture(ordinal, size);
            m.put_u8(LAYOUT + L_K3, k3).unwrap();
            m.put_u8(LISTS, id).unwrap();
            let before = m.bytes.clone();
            let mut p = publisher();
            let registry = ModelRegistry(name, ordinal, Some(kind));
            let err = serve(&mut m, &registry, &mut p, IMAGE, TLS, SET, CTX, 0).unwrap_err();
            assert_eq!(err.reason, reason, "{}", err.detail);
            assert!(err.detail.contains(&format!("prebuilt[{k3}]")), "{}", err.detail);
            assert!(p.1.is_empty());
            assert_eq!(m.bytes, before);
        }
    }

    #[test]
    fn model_layered_checks_both_stage_fingerprints_and_pass_order() {
        let a = (2670, 0x27fc_eda6_58d4_49de);
        let b = (2671, 0x0212_7be8_b760_7c2a);
        let direct26 = (2674, 0x4304_3e0b_fd3c_63ac);
        let direct27 = (2675, 0x6706_5d64_b9a7_58bf);
        let ground20 = (2840, 0x7d23_3706_cca5_6356);
        let ground21 = (2841, 0x1aac_224d_ed48_0a0b);
        for (ordinal, mesh, pixel, words, layered) in [
            (20, a, (2965, 0x3e87_3ada_8ae9_43a9), 6, 3),
            (21, b, (5084, 0x15e2_83c0_dd4b_817d), 6, 3),
            (20, a, (5024, 0x7f42_fbe8_c5d8_9e0a), 7, 3),
            (21, b, (5025, 0x8825_afac_736e_a13d), 7, 3),
            (26, direct26, (2965, 0x3e87_3ada_8ae9_43a9), 6, 3),
            (27, direct27, (2966, 0x8785_14e4_1a35_d9d3), 6, 3),
            (26, direct26, (5024, 0x7f42_fbe8_c5d8_9e0a), 7, 3),
            (27, direct27, (5025, 0x8825_afac_736e_a13d), 7, 3),
            (20, ground20, (3129, 0xeb34_b598_5d89_992f), 6, 3),
            (20, ground20, (3862, 0xeb31_7f10_2b7e_80cf), 6, 3),
            (20, ground20, (3874, 0x646b_95c7_6591_9b05), 6, 3),
            (21, ground21, (3130, 0x6679_3f30_4e82_b18b), 6, 3),
            (21, ground21, (3863, 0x9782_9d71_a7b1_8451), 6, 3),
            (21, ground21, (3875, 0xa05c_57b3_6701_4d3f), 6, 3),
            (20, (4199, 0xc575_7cf8_10e5_f3a5), (4329, 0x58b7_be62_be07_713e), 7, 3),
            (21, (4200, 0xc807_1a64_3693_7420), (4330, 0x358b_6eb8_82ab_aa50), 7, 3),
            (20, (3801, 0x0b25_11b5_da75_cd05), (4044, 0xa10d_6021_9df8_1b60), 7, 4),
            (21, (3802, 0xe704_1f9a_f4c1_0f70), (4045, 0x6b9e_ba31_1440_dd68), 7, 4),
            (20, (3378, 0xf838_9353_b0ab_577b), (3656, 0xdd54_7f0f_1ac8_01a5), 8, 4),
            (21, (3379, 0x2d33_b8c8_ccac_1177), (3657, 0x4163_1bdf_2be3_e8ca), 8, 4),
        ] {
            assert_eq!(layered_model_pair(ordinal, mesh, pixel), Some(ModelLayout::Layered { words, layered }));
            assert!(layered_model_pair(ordinal ^ 1, mesh, pixel).is_none());
            assert!(layered_model_pair(ordinal, (mesh.0, mesh.1 ^ 1), pixel).is_none());
            assert!(layered_model_pair(ordinal, mesh, (pixel.0, pixel.1 ^ 1)).is_none());
            assert!(layered_model_pair(ordinal, mesh, (pixel.0 + 1, pixel.1)).is_none());
        }
        assert!(layered_model_pair(20, a, (5047, 0xa78b_c950_b156_e71e)).is_none());
        assert!(layered_model_pair(20, direct26, (2965, 0x3e87_3ada_8ae9_43a9)).is_none());
        assert!(layered_model_pair(27, b, (2966, 0x8785_14e4_1a35_d9d3)).is_none());
        assert!(layered_model_pair(26, direct26, (2996, 0x826e_f6f6_6b80_c427)).is_none());
        assert!(layered_model_pair(27, direct27, (2997, 0xee5e_8711_33eb_3541)).is_none());
        assert!(layered_model_pair(26, direct26, (5047, 0xa78b_c950_b156_e71e)).is_none());
        assert!(layered_model_pair(27, direct27, (5048, 0x3014_b4e0_c212_ad77)).is_none());
        assert!(layered_model_pair(21, b, (5048, 0x3014_b4e0_c212_ad77)).is_none());
        assert!(layered_model_pair(20, a, (2966, 0x8785_14e4_1a35_d9d3)).is_none());
        assert!(layered_model_pair(20, ground20, (3130, 0x6679_3f30_4e82_b18b)).is_none());
        assert!(layered_model_pair(21, ground21, (3862, 0xeb31_7f10_2b7e_80cf)).is_none());
        assert!(layered_model_pair(20, a, (3874, 0x646b_95c7_6591_9b05)).is_none());
        assert!(layered_model_pair(20, (3801, 0x0b25_11b5_da75_cd05), (3656, 0xdd54_7f0f_1ac8_01a5)).is_none());
        assert!(layered_model_pair(21, (3379, 0x2d33_b8c8_ccac_1177), (4045, 0x6b9e_ba31_1440_dd68)).is_none());
    }

    #[test]
    fn model_layered_preserves_payload_tail_and_rejects_short_records_before_epoch() {
        for ordinal in [4usize, 5, 20, 21, 26, 27] {
            for (words, layered) in [(6usize, 3), (7, 3), (7, 4), (8, 4), (9, 4), (12, 3), (12, 4), (13, 3), (13, 4)] {
                let kind = ModelLayout::Layered { words, layered };
                let registry = ModelRegistry("shared_effect", ordinal, Some(kind));
                for size in [words - 1, words, words + 2] {
                    let mut m = wetness(size as u8, DATA);
                    m.put_u32(WORDS, (1 << 24) | ((ordinal as u32) << 15)).unwrap();
                    put16(&mut m, E + E_PASS_COUNT, 28);
                    put16(&mut m, LAYOUT + L_PASS_COUNT, 28);
                    m.put_u64(PAIRS + 8 * ordinal, PASS0 as u64).unwrap();
                    put16(&mut m, STARTS + 2 * ordinal, 0);
                    let expected: Vec<u8> = (0..(4 * size) as u8).collect();
                    m.write(DATA, &expected).unwrap();
                    let before = m.bytes.clone();
                    let result = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0);
                    let supported = match words {
                        13 => layered == 3 && matches!(ordinal, 4 | 5),
                        12 => layered == 3 && matches!(ordinal, 4 | 5 | 21),
                        _ => matches!(ordinal, 20 | 21 | 26 | 27),
                    };
                    if !supported {
                        assert_eq!(result.unwrap_err().reason, Refusal::PrebuiltScalarStorageRelative);
                        assert_eq!(m.bytes, before);
                        continue;
                    }
                    if size < words {
                        assert_eq!(result.unwrap_err().reason, Refusal::UnreadableInput);
                        assert_eq!(m.bytes, before);
                        continue;
                    }
                    let plan = result.unwrap();
                    assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x55);
                    m.write(DATA, &vec![0; expected.len()]).unwrap();
                    assert_eq!(plan.payload, Some(ModelPayload { kind, set: SET, effect: E, bytes: expected }));
                }
            }
        }
    }

    #[test]
    fn model_wetness_owns_full_snapshot_and_stamps_trailing_epoch() {
        let mut m = wetness(8, DATA);
        let mut p = publisher();
        let expected: Vec<u8> = (0..32).collect();
        m.write(DATA, &expected).unwrap();
        let registry = ModelRegistry("structure_lod_wetness", 0, Some(ModelLayout::Structure));
        let plan = serve(&mut m, &registry, &mut p, IMAGE, TLS, SET, CTX, 0).unwrap();
        m.write(DATA, &[0; 32]).unwrap();
        assert_eq!(plan.payload, Some(ModelPayload { kind: ModelLayout::Structure, set: SET, effect: E, bytes: expected }));
        assert_eq!(plan.ops, vec![Op::Stamp { address: PREBUILT + 24 }]);
        assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x55);
        assert_eq!(m.u64_at(PREBUILT + 16).unwrap(), DATA as u64);
        assert!(p.1.is_empty());
    }

    #[test]
    fn model_wetness_grass_pass_two_captures_each_layout_and_preserves_surplus() {
        for (name, words, size) in [
            ("terrain_lod_grass_wetness", 4, 4),
            ("terrain_lod_grass_wetness", 4, 6),
            ("terrain_lod_2lyr_grass_wetness", 8, 8),
            ("terrain_lod_2lyr_grass_wetness", 8, 10),
        ] {
            let kind = ModelLayout::Grass { words };
            let registry = ModelRegistry(name, 2, Some(kind));
            let mut m = wetness(size, DATA);
            m.put_u32(WORDS, (1 << 24) | (2 << 15)).unwrap();
            put16(&mut m, E + E_PASS_COUNT, 3);
            put16(&mut m, LAYOUT + L_PASS_COUNT, 3);
            m.put_u64(PAIRS + 16, PASS0 as u64).unwrap();
            put16(&mut m, STARTS + 4, 0);
            let expected: Vec<u8> = (0..4 * size).collect();
            m.write(DATA, &expected).unwrap();
            let plan = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, 0).unwrap();
            m.write(DATA, &vec![0; expected.len()]).unwrap();
            assert_eq!(plan.ordinal, 2);
            assert_eq!(plan.payload, Some(ModelPayload { kind, set: SET, effect: E, bytes: expected }));
            assert_eq!(plan.ops, vec![Op::Stamp { address: PREBUILT + 24 }]);
            assert_eq!(m.u64_at(PREBUILT + 24).unwrap(), 0x55);
        }
    }

    #[test]
    fn model_wetness_rejects_short_grass_and_mismatched_identity_before_stores() {
        let grass = "terrain_lod_grass_wetness";
        let two = "terrain_lod_2lyr_grass_wetness";
        let four = ModelLayout::Grass { words: 4 };
        let eight = ModelLayout::Grass { words: 8 };
        for (name, ordinal, kind, size, reason) in [
            (grass, 1, four, 3, Refusal::UnreadableInput),
            (two, 1, eight, 7, Refusal::UnreadableInput),
            (two, 1, four, 8, Refusal::PrebuiltScalarStorageRelative),
            (grass, 1, eight, 8, Refusal::PrebuiltScalarStorageRelative),
            (grass, 0, four, 5, Refusal::PrebuiltScalarStorageRelative),
            (grass, 1, ModelLayout::Structure, 5, Refusal::PrebuiltScalarStorageRelative),
            ("structure_lod_wetness", 1, four, 5, Refusal::PrebuiltScalarStorageRelative),
            ("unknown", 1, four, 5, Refusal::PrebuiltScalarStorageRelative),
        ] {
            let mut m = wetness(size, DATA);
            m.put_u64(PAIRS + 8 * ordinal, PASS0 as u64).unwrap();
            let before = m.bytes.clone();
            let registry = ModelRegistry(name, ordinal, Some(kind));
            let err = serve(&mut m, &registry, &mut publisher(), IMAGE, TLS, SET, CTX, ordinal as u32).unwrap_err();
            assert_eq!(err.reason, reason, "{}", err.detail);
            assert_eq!(m.bytes, before);
        }
    }

    #[test]
    fn model_wetness_refuses_bad_sources_and_unowned_scalars_before_stores() {
        for (model, size, src, id, k3, reason) in [
            (true, 5, 0, 1, 1, Refusal::NullPrebuiltRecord),
            (true, 4, DATA, 1, 1, Refusal::UnreadableInput),
            (true, 5, usize::MAX - 4, 1, 1, Refusal::UnreadableInput),
            (true, 5, DATA, 0, 1, Refusal::PrebuiltScalarStorageRelative),
            (true, 5, DATA, 1, 2, Refusal::PrebuiltScalarStorageRelative),
            (false, 5, DATA, 1, 1, Refusal::PrebuiltScalarStorageRelative),
        ] {
            let mut m = wetness(size, src);
            m.put_u8(LISTS, id).unwrap();
            m.put_u8(LAYOUT + L_K3, k3).unwrap();
            let mut p = publisher();
            let before = m.bytes.clone();
            let registry = ModelRegistry("structure_lod_wetness", 0, model.then_some(ModelLayout::Structure));
            let err = serve(&mut m, &registry, &mut p, IMAGE, TLS, SET, CTX, 0).unwrap_err();
            assert_eq!(err.reason, reason, "{}", err.detail);
            assert!(p.1.is_empty());
            assert_eq!(m.bytes, before);
        }
    }

    #[test]
    fn path_b_scalar_is_refused_before_any_store() {
        let mut m = world(&[0x83, 1, 1, 0, 1, 0], 8);
        let mut p = publisher();
        m.put_u64(SET + 48, PREBUILT as u64).unwrap();
        m.put_u64(PREBUILT + 32, DATA as u64).unwrap();
        let before = m.bytes.clone();
        let err = run(&mut m, &mut p, true, 0).unwrap_err();
        assert_eq!(err.reason, Refusal::PrebuiltScalarStorageRelative);
        assert!(p.1.is_empty());
        assert_eq!(m.bytes, before, "nothing applied");
    }

    #[test]
    fn out_of_shape_inputs_are_refused_by_name() {
        let cases: Vec<(Refusal, Box<dyn Fn(&mut FakeMemory)>)> = vec![
            (Refusal::EffectNotNative, Box::new(|m: &mut FakeMemory| m.put_u64(SET, 0x1234_0000).unwrap())),
            (Refusal::SelectorOutOfRange, Box::new(|m: &mut FakeMemory| m.put_u8(TLS - 0x944, 2).unwrap())),
            (Refusal::NullPass, Box::new(|m: &mut FakeMemory| m.put_u64(PAIRS, 0).unwrap())),
            (Refusal::PassNotNative, Box::new(|m: &mut FakeMemory| m.put_u64(PAIRS, PASS1 as u64).unwrap())),
            (Refusal::NoParameterLayout, Box::new(|m: &mut FakeMemory| m.put_u64(E, 0).unwrap())),
            (Refusal::BindListOutOfRange, Box::new(|m: &mut FakeMemory| put16(m, LAYOUT + 0x6A, 3))),
            (Refusal::TextureIndexOutOfRange, Box::new(|m: &mut FakeMemory| m.put_u8(LISTS + 3, 3).unwrap())),
            (Refusal::ConstantIndexOutOfRange, Box::new(|m: &mut FakeMemory| m.put_u8(LISTS + 5, 2).unwrap())),
            (Refusal::NullConstantSource, Box::new(|m: &mut FakeMemory| m.put_u64(SOURCES, 0).unwrap())),
            (Refusal::ConstantSlotOutOfRange, Box::new(|m: &mut FakeMemory| put16(m, CSLOTS, 0x7000))),
            (Refusal::TextureSlotOutOfRange, Box::new(|m: &mut FakeMemory| put16(m, TSLOTS, 0x2000))),
        ];
        for (reason, mutate) in cases {
            let mut m = world(&[0xFF, 0, 1, 0, 1, 0], 0);
            mutate(&mut m);
            let before = m.bytes.clone();
            let mut p = publisher();
            let err = run(&mut m, &mut p, true, 0).unwrap_err();
            assert_eq!(err.reason, reason, "{}", err.detail);
            assert_eq!(m.bytes, before, "{reason:?}: nothing applied");
        }
        let mut m = world(&[0xFF, 0, 0, 0], 0);
        assert_eq!(run(&mut m, &mut publisher(), false, 0).unwrap_err().reason, Refusal::NoPassLink);
        let mut m = world(&[0xFF, 0, 0, 0], 0);
        assert_eq!(run(&mut m, &mut publisher(), true, 2).unwrap_err().reason, Refusal::PassOutsideTechnique);
        let mut m = world(&[0xFF, 0, 0, 0], 0);
        let err = serve(&mut m, &Registry { linked: true }, &mut publisher(), IMAGE, 0, SET, CTX, 0).unwrap_err();
        assert_eq!(err.reason, Refusal::NoTls);
    }

    #[test]
    fn refusal_names_are_distinct() {
        use std::collections::HashSet;
        let all = [
            Refusal::NoTls, Refusal::UnreadableInput, Refusal::EffectNotNative, Refusal::SelectorOutOfRange,
            Refusal::PassOutsideTechnique, Refusal::OrdinalOutOfRange, Refusal::NullPass, Refusal::PassNotNative,
            Refusal::NoPassLink, Refusal::NoParameterLayout, Refusal::BindListOutOfRange, Refusal::TextureIndexOutOfRange,
            Refusal::TextureSlotOutOfRange, Refusal::TaggedTextureNullHandle, Refusal::TaggedTextureNoTable,
            Refusal::TaggedTextureNullEntry, Refusal::ConstantIndexOutOfRange, Refusal::ConstantSlotOutOfRange,
            Refusal::NullConstantSource, Refusal::NullPrebuiltRecord, Refusal::PrebuiltScalarStorageRelative,
            Refusal::ApplyFailed, Refusal::Panicked,
        ];
        assert_eq!(all.iter().map(|r| r.name()).collect::<HashSet<_>>().len(), all.len());
    }

    #[test]
    fn live_material_constant_accepts_zero_guest_word_and_propagates_publisher_errors() -> Result<()> {
        // The block registry keys by TLS base for the life of the process.
        let tls = Box::leak(Box::new([0usize; 64])).as_mut_ptr() as usize + 0x100;
        let lane = sv_frame::renderer_context::thread_context_id();
        let ctx = unsafe { sv_frame::thread_render_state::block_for_publication(IMAGE, tls, lane)? };
        let mut mem = RawMemory(0);
        let id = 0x152u16;
        let group = usize::from(id >> 2);
        let slot = ctx + 0x5540 + 8 * group;
        let record = ctx + 0x73c0 + 0x40 * group;
        let data = [0x5au8; 192];
        let source = data.as_ptr() as usize;
        let guest = unsafe { transient_publish::skylinevice_render_state_publish_constant(ctx, id.into(), source, 192) };
        assert_eq!(guest, Handled { value: 0, handled: 1 });
        let previous = mem.u64_at(record + 0x18)?;
        assert_ne!(previous, 0);

        let next = [0xc3u8; 192];
        LivePublisher.publish(&mut mem, ctx, id, next.as_ptr() as usize, 192)?;
        assert_eq!(mem.u64_at(slot)?, record as u64);
        assert_eq!(mem.u32_at(record + 8)?, 12);
        let dst = mem.u64_at(record + 0x18)?;
        assert_ne!(dst, previous);
        let mut copy = [0; 192];
        mem.read(dst as usize, &mut copy)?;
        assert_eq!(copy, next);

        let err = LivePublisher.publish(&mut mem, ctx, 0x4000, source, 192).unwrap_err();
        assert!(err.to_string().contains("outside the 408 record cells"), "{err:#}");
        assert_eq!(mem.u64_at(record + 0x18)?, dst);
        assert!(LivePublisher.publish(&mut mem, 0, id, source, 192).is_err());
        Ok(())
    }

    #[test]
    fn non_block_context_is_declined() {
        // SAFETY: the export returns before touching the arguments for a non-block ctx.
        unsafe {
            assert_eq!(skylinevice_apply_effect_technique_bindings(SET, 0, 0, IMAGE, TLS), DECLINED);
            assert_eq!(skylinevice_apply_effect_technique_bindings(SET, 0x1234_5000, 0, IMAGE, TLS), DECLINED);
        }
    }
}
