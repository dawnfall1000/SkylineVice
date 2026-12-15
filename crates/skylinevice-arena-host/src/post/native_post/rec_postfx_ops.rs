//! AI1: native recorders for the postfx operations of `CompositeRetailOrderedUiHdrOutput`
//! 018E4F80 (AH section 4) and the post chain (AB5), on AD1's shared raster core in `rec_postfx`.
//!
//! Each recorder is a port of its stock constant / binding build (original-ELF VAs, bytes read
//! from `_decomp/ps5-retail/eboot.elf`), one 3-vertex `RendererDrawAuto(ctx, 3, 0)` into one colour
//! target with no depth (`SelectRenderPhaseDepthTarget(ctx, 0, 1, 0)`) and no vertex recipe
//! (`ctx+121D0` cleared before the draw):
//!
//! 1. [`mosaic_pass`]: `RecordMosaicPass 062B0FD0(a1 record, a2 source texture, a3 destination)`.
//!    Effect `Mosaic` (`g_MosaicEffect 0BF0EFE0`), technique `4BC4D82B` (`InitMosaicEffect
//!    02993590` selector byte `[BF0EFE8]`), variation `a1+4 != 0` (`062B114F setne r9b`). The bound
//!    configuration is `[BF0EFF0 + 24*variation + 8*lane]` (lane 2 for target format byte `0x1A`,
//!    1 for `0x1C`, else 0), built by `062B0DF0` from `StartupColorMaskAllStateId`,
//!    `ClearDisabledDepthStencilStateId` and `StartupRasterPreset2StateId` (`062B0E22..062B0E3F`):
//!    [`StockStateIds::configuration_preset2`]. Source view `a2+0x28` at semantic `CA9160AC`
//!    (`[BF0EFEA]` low word, class 0), the 16 B record [`mosaic_constants`] at `2BA1FD76`
//!    (`[BF0EFEC]`, class 3).
//! 2. [`turbulent_displace_pass`]: `RecordTurbulentDisplacePass 062BA480(a1 tuple, a2 record,
//!    a3 second input)`. Destination `a1[3]`, source `a1[6] ? a1[6] : a1[0]` (view `+8 -> +0x28`)
//!    at `CA9160AC` (`[CD28264]`), `a3` or `RetailDefaultBlackOpaque2dSlot` at `0E3738BB`
//!    (`[CD28266]`), the lookup buffer `RetailTurbulentDisplaceLegacyLookupBuffer 0CD28270` at
//!    `A19D39F7` (`[CD28268]`), the 80 B record [`turbulent_constants`] at `22534F59`
//!    (`[CD2826A]`, class 3). State record `[CD28278 + 8*mode]` bound by `Row180InternAltImBind`
//!    (the `startup_turbulent_displace` CPU recipes: colour mask all, clear-disabled depth, raster
//!    preset 2), technique `SELECTORS[mode]` relative 0 with `mode = i32 a2+0x64`. Afterwards the
//!    tuple rotates ([`turbulent_rotate_tuple`]).
//! 3. [`turbulent_displace_composite`]: `RecordTurbulentDisplaceComposite 062BADF0(a1 record,
//!    a2 destination)`. Gate [`turbulent_composite_draws`]; the same 80 B record (extent of `a2`);
//!    state record `[CD28350/58/60]` by destination format byte `0x57/0x18/0x1A` (recipes 27..29),
//!    technique `SELECTORS[27]` (`[CD28263]`) relative 0; no sampled input. Returns 1 when it drew.
//! 4. [`freeze_frame_overlay`]: `RecordPostFxFullscreenDrawWithConstants 062A8B60(a1, a2
//!    destination, a3 record)`. `a1` is `qword_C31D4A8`, the 320 B `FreezeFrame` owner allocated by
//!    `02522BC0` and initialised by `InitFreezeFrameEffect 02522C60`: effect `+0x118` =
//!    `RequireRetailRegisteredShaderEffect("FreezeFrame")`, selector `+0x121` = technique
//!    `D8E03D79`, texture slot `+0x122` (`CA9160AC`, class 0), constant slot `+0x124`
//!    (`9D51B18C`, class 3), captured image `+0x128` (keyed target from
//!    `RebuildRetailPostFxResources 064B0940`), configuration `+0x138` (colour
//!    `StartupBlendPreset2StateId`, `ClearDisabledDepthStencilStateId`,
//!    `StartupRasterPreset2StateId`). The 32 B record is [`freeze_frame_constants`].
//!
//! `RecordPostFxComposite 06493D50` is **not** ported here: its 25 reflected `PS_Composite*`
//! resources have no established slot-to-semantic map, its 448 B record has no transcribed layout
//! and its technique / variation selection (owner selectors `+8..+38`, layer bits) is [I] in AB5
//! section 3 ([`refuse_postfx_composite`]).
//!
//! The context stores of the stock bodies (`ctx+1222C/123B2/12124` target selection, sample mask
//! `ctx+12210 = -1`, stencil reference `ctx+12218 = 255`, primitive byte `ctx+1222D = 4`, the
//! variation-row restores, `ctx+122A8`, the bound-target reset) are CPU bookkeeping of the console
//! context; the native draw carries their effect as its pipeline and scope. Every draw goes
//! through `rec_postfx::prepare`: program joined by effect / technique hash / relative pass, every
//! reflected descriptor bound by its linked semantic (all misses reported together), the selected
//! output reported with `note_output_write` by `PreparedPostfx::record`.
#![allow(dead_code)] // Called by the AI2 018E4F80 owner and the PO-16/PO-25 site recorders.

use super::frame_contract::{BufferRef, TargetRef};
use super::rec_postfx::{
    PostfxProgram, PreparedPostfx, PrepareEnv, RasterStateFacts, Request, SemanticBuffer, SemanticImage, StockStateIds,
    Vertex, prepare,
};
use anyhow::{Context, Result, bail};

// ---------------------------------------------------------------- stock literals (ELF)

/// `dword_9C7A544` (`0000b444`): 1440.0.
const ELF_9C7A544: f32 = 1440.0;
/// `dword_9C7E280` (`6f12833a`): 0.001.
const ELF_9C7E280: f32 = f32::from_bits(0x3A83_126F);
/// `dword_9C7B53C` (`6f12033a`): 0.0005.
const ELF_9C7B53C: f32 = f32::from_bits(0x3A03_126F);
/// `InitialAuxiliaryClearOne 09C7A2DC`.
const ONE: f32 = 1.0;

/// Cells (original-ELF VAs; read at `image + PE_SHIFT + va` as `rec_postfx`).
pub(crate) mod cells {
    /// `RetailRegularTailExpectedSecondDepthExtent` (i32), the divisor of the turbulent record
    /// `+0x08` (`062BAC62 vcvtsi2ss`).
    pub(crate) const SECOND_DEPTH_EXTENT: usize = 0x0D6F_ABB4;
    pub(crate) const COLOR_MASK_ALL: usize = 0x0E76_93F0; // u16 StartupColorMaskAllStateId
    pub(crate) const BLEND_PRESET_2: usize = 0x0E76_91C8; // u16 StartupBlendPreset2StateId
    pub(crate) const RASTER_PRESET_2: usize = 0x0E76_91C6; // u8 StartupRasterPreset2StateId
    pub(crate) const CLEAR_DISABLED_DEPTH: usize = 0x0E7B_B7C0; // u16 ClearDisabledDepthStencilStateId
}

/// Semantic hashes (`LookupClassedFxdbSemanticId` arguments of the effect initialisers).
pub(crate) mod semantic {
    /// Class 0: `InitMosaicEffect` low word, `TurbulentDisplace` word 0, `FreezeFrame +0x122`.
    pub(crate) const SOURCE: u32 = 0xCA91_60AC;
    /// Class 3, `InitMosaicEffect` high word.
    pub(crate) const MOSAIC_CONSTANTS: u32 = 0x2BA1_FD76;
    /// Class 0, `TurbulentDisplace` word 1 (`a3` or the default black slot).
    pub(crate) const TURBULENT_SECOND: u32 = 0x0E37_38BB;
    /// Class 0, `TurbulentDisplace` word 2 (the lookup buffer).
    pub(crate) const TURBULENT_LOOKUP: u32 = 0xA19D_39F7;
    /// Class 3, `TurbulentDisplace` word 3.
    pub(crate) const TURBULENT_CONSTANTS: u32 = 0x2253_4F59;
    /// Class 3, `FreezeFrame +0x124`.
    pub(crate) const FREEZE_FRAME_CONSTANTS: u32 = 0x9D51_B18C;
}

/// Index of the `TurbulentDisplace` noise technique in the selector table (`[CD28263]`).
pub(crate) const TURBULENT_NOISE_SELECTOR: usize = 27;

fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn put(out: &mut [u8], at: usize, v: [u8; 4]) {
    out[at..at + 4].copy_from_slice(&v);
}

unsafe fn read<T: Copy>(image: usize, elf: usize) -> T {
    // SAFETY: caller contract (live mapped title image, fixed .data/.bss cell).
    unsafe { ((image + super::rec_postfx::PE_SHIFT + elf) as *const T).read_unaligned() }
}

impl StockStateIds {
    /// A state record built from `StartupRasterPreset2StateId`, `ClearDisabledDepthStencilStateId`
    /// and the colour id at `color_cell`: the Mosaic configurations (`062B0DF0`, colour
    /// [`cells::COLOR_MASK_ALL`]), the TurbulentDisplace recipes (colour mask all) and the
    /// FreezeFrame overlay configuration `+0x138` (colour [`cells::BLEND_PRESET_2`]).
    /// # Safety
    /// `image` is the live mapped title image.
    pub(crate) unsafe fn configuration_preset2(image: usize, color_cell: usize) -> Self {
        unsafe {
            Self {
                raster: read(image, cells::RASTER_PRESET_2),
                depth: read(image, cells::CLEAR_DISABLED_DEPTH),
                color: read(image, color_cell),
            }
        }
    }
}

/// `max(1, extent >> base mip)` of a target's selected view (`shrx`, `cmp 1`, `adc 0` of
/// `062BA5F3..062BA617` / `062BAE9F..062BAEC1`; the mip is the target record's `(+0x12 >> 1) & 15`).
pub(crate) fn view_extent(t: &TargetRef) -> [u32; 2] {
    let f = t.facts.fact();
    let mip = f.view_range.base_mip_level;
    [f.extent.width, f.extent.height].map(|v| (v.checked_shr(mip).unwrap_or(0)).max(1))
}

// ---------------------------------------------------------------- 1. RecordMosaicPass

/// `062B0FD0` variation: `cmp dword [a1+4], 0; setne r9b`.
pub(crate) fn mosaic_variation(record: &[u8; 16]) -> u8 {
    u8::from(u32_at(record, 4) != 0)
}

/// The 16 B record at `rbp-48h`: `+0 = a1[+8]`, `+4 = float(u16 a2+0x3A) / float(u16 a2+0x38)`
/// (height / width of the source texture record, `vcvtsi2ss`, `vdivss`), `+8 = a1[+0xC]`,
/// `+0xC = 0` (`mov dword [rbp-3Ch], 0`).
pub(crate) fn mosaic_constants(record: &[u8; 16], source_extent: [u16; 2]) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&record[8..12]);
    put(&mut out, 4, (f32::from(source_extent[1]) / f32::from(source_extent[0])).to_le_bytes());
    out[8..12].copy_from_slice(&record[12..16]);
    out
}

pub(crate) struct MosaicCall<'a> {
    /// `018E5815`, `018E587F`, `0384D903`, `0385356D`.
    pub site: u32,
    /// `a1[0..16]`.
    pub record: &'a [u8; 16],
    /// `a2`: the source texture (stock reads its record `+0x38/+0x3A`, the full extent).
    pub source: &'a TargetRef,
    /// `a3`.
    pub destination: &'a TargetRef,
}

/// `062B0FD0`: one Mosaic draw. `state` is resolved from
/// [`StockStateIds::configuration_preset2`]`(image, cells::COLOR_MASK_ALL)`.
/// # Safety
/// As `rec_postfx::postfx_pass`.
pub(crate) unsafe fn mosaic_pass(call: MosaicCall<'_>, state: RasterStateFacts, env: PrepareEnv<'_>) -> Result<PreparedPostfx> {
    let f = call.source.facts.fact();
    let extent = [u16::try_from(f.extent.width)?, u16::try_from(f.extent.height)?];
    let request = Request {
        site: call.site,
        program: PostfxProgram::Mosaic { variation: mosaic_variation(call.record) },
        images: vec![SemanticImage { hash: semantic::SOURCE, target: call.source.clone() }],
        buffers: Vec::new(),
        records: vec![(semantic::MOSAIC_CONSTANTS, mosaic_constants(call.record, extent).to_vec())],
        vertex: Vertex::None,
        destination: call.destination.clone(),
        state,
    };
    unsafe { prepare(request, env) }
}

// ---------------------------------------------------------------- 2./3. TurbulentDisplace

/// Bytes of the TurbulentDisplace record the stock code reads (`a2 = B+7472` in 018E4F80):
/// `+0` byte, `+4..+0x34` floats / words, `+0x60..+0x62` bytes, `+0x64` mode, `+0x68` float.
pub(crate) const TURBULENT_RECORD: usize = 0x6C;

/// `062BA480` gate (`062BA4A3..062BA4DC`): `[+8] > 0 && [+0xC] > 0 && [+0x68] > 0` (`vucomiss`,
/// `jbe`: NaN skips) and `byte [+0] == 1`.
pub(crate) fn turbulent_pass_draws(record: &[u8; TURBULENT_RECORD]) -> bool {
    f32_at(record, 8) > 0.0 && f32_at(record, 0xC) > 0.0 && f32_at(record, 0x68) > 0.0 && record[0] == 1
}

/// `062BADF0` gate (`062BAE13..062BAE6C`): `(byte [+0x62] != 0 || byte [+0x61] & 1)` and the
/// three strengths `> 0`. No `[+0]` test.
pub(crate) fn turbulent_composite_draws(record: &[u8; TURBULENT_RECORD]) -> bool {
    (record[0x62] != 0 || record[0x61] & 1 != 0)
        && f32_at(record, 8) > 0.0
        && f32_at(record, 0xC) > 0.0
        && f32_at(record, 0x68) > 0.0
}

/// `BindTurbulentDisplaceConstants 062BABE0(record, xmm0 = width, xmm1 = height)`: the 80 B
/// record at `rbp-70h` (`PublishTransientShaderConstantRecord(.., 0x50)` at `062BAD58`):
///
/// | off | value |
/// |---|---|
/// | 0x00, 0x04 | width, height (destination view, `>= 1`) |
/// | 0x08 | `1440.0 / float(i32 RetailRegularTailExpectedSecondDepthExtent)` |
/// | 0x0C | `0.001 * [+8]` |
/// | 0x10 | `(width * 0.0005) * [+0xC]` (`vinsertps 0x10`, `vmulps`) |
/// | 0x14..0x20 | `[+0x10], [+0x14], [+0x18]` |
/// | 0x20 | `[+0x68]` |
/// | 0x24 | `[+0x20]` |
/// | 0x28 | u32 `[+0x2C]` |
/// | 0x2C | u32 `byte [+0x34]` |
/// | 0x30 | `byte [+0x60] ? 1.0 : 0.0` |
/// | 0x34 | `[+0x30]` |
/// | 0x38 | `[+4]` |
/// | 0x3C | `byte [+0x24] ? 1.0 : 0.0` |
/// | 0x40 | `[+0x28]` |
/// | 0x44..0x50 | 0 (`mov qword [rbp-2Ch], 0`, `mov dword [rbp-24h], 0`) |
pub(crate) fn turbulent_constants(record: &[u8; TURBULENT_RECORD], extent: [u32; 2], second_depth_extent: i32) -> [u8; 80] {
    let r = |at| f32_at(record, at);
    let (w, h) = (extent[0] as f32, extent[1] as f32);
    let mut out = [0u8; 80];
    put(&mut out, 0x00, w.to_le_bytes());
    put(&mut out, 0x04, h.to_le_bytes());
    put(&mut out, 0x08, (ELF_9C7A544 / second_depth_extent as f32).to_le_bytes());
    put(&mut out, 0x0C, (ELF_9C7E280 * r(8)).to_le_bytes());
    put(&mut out, 0x10, ((w * ELF_9C7B53C) * r(0xC)).to_le_bytes());
    out[0x14..0x20].copy_from_slice(&record[0x10..0x1C]);
    put(&mut out, 0x20, r(0x68).to_le_bytes());
    put(&mut out, 0x24, r(0x20).to_le_bytes());
    out[0x28..0x2C].copy_from_slice(&record[0x2C..0x30]);
    put(&mut out, 0x2C, u32::from(record[0x34]).to_le_bytes());
    put(&mut out, 0x30, if record[0x60] != 0 { ONE } else { 0.0 }.to_le_bytes());
    put(&mut out, 0x34, r(0x30).to_le_bytes());
    put(&mut out, 0x38, r(4).to_le_bytes());
    put(&mut out, 0x3C, if record[0x24] != 0 { ONE } else { 0.0 }.to_le_bytes());
    put(&mut out, 0x40, r(0x28).to_le_bytes());
    out
}

/// The selector index of `062BA480` (`movsxd [r15+64h]`), bounded by the 28-entry selector table
/// `[CD28248..CD28264)`; beyond it stock reads the semantic words as a selector.
pub(crate) fn turbulent_mode(record: &[u8; TURBULENT_RECORD]) -> Result<usize> {
    let mode = i32::from_le_bytes(record[0x64..0x68].try_into().expect("four bytes"));
    usize::try_from(mode)
        .ok()
        .filter(|&m| m < crate::startup_turbulent_displace::SELECTORS.len())
        .with_context(|| format!("SelectedShaderUnavailable: TurbulentDisplace mode {mode} is outside the 28-entry selector table CD28248"))
}

/// The tuple rotation at the end of `062BA480` (`062BAA8x`): `a1[0..3] = old[3..6]`,
/// `a1[3..6] = old[0..3]`, `a1[6] = 0`.
pub(crate) fn turbulent_rotate_tuple<T>(tuple: &mut [Option<T>; 7]) {
    let [a, b, c, d, e, f, g] = std::mem::replace(tuple, Default::default());
    drop(g);
    *tuple = [d, e, f, a, b, c, None];
}

pub(crate) struct TurbulentPassCall<'a> {
    /// `018E5BA2`, `0384D8CC`, `038534E4`.
    pub site: u32,
    pub record: &'a [u8; TURBULENT_RECORD],
    /// `a1[6] ? a1[6] : a1[0]`.
    pub source: &'a TargetRef,
    /// `a1[3]`.
    pub destination: &'a TargetRef,
    /// `a3` (null in 018E4F80: the default black slot is bound).
    pub second: Option<&'a TargetRef>,
    /// `RetailDefaultBlackOpaque2dSlot`.
    pub black: &'a TargetRef,
    /// `RetailTurbulentDisplaceLegacyLookupBuffer` (0x300 x 4 B, stock `014C9990`).
    pub lookup: Option<&'a BufferRef>,
    /// `[RetailRegularTailExpectedSecondDepthExtent]`.
    pub second_depth_extent: i32,
}

/// `062BA480`: one TurbulentDisplace blend-mode draw. `None` when the stock gate skips the body
/// (no draw, no tuple rotation). The caller rotates its tuple with [`turbulent_rotate_tuple`]
/// after recording. `state` from [`StockStateIds::configuration_preset2`]`(image,
/// cells::COLOR_MASK_ALL)` (the recipe bound by `Row180InternAltImBind`).
/// # Safety
/// As `rec_postfx::postfx_pass`.
pub(crate) unsafe fn turbulent_displace_pass(
    call: TurbulentPassCall<'_>,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<Option<PreparedPostfx>> {
    if !turbulent_pass_draws(call.record) {
        return Ok(None);
    }
    let mut misses = Vec::new();
    let mode = turbulent_mode(call.record).map_err(|e| misses.push(e.to_string())).ok();
    if call.lookup.is_none() {
        misses.push(lookup_missing());
    }
    if !misses.is_empty() {
        bail!("TurbulentDisplace pass at {:08X}: {}", call.site, misses.join("; "));
    }
    let technique = crate::startup_turbulent_displace::SELECTORS[mode.expect("checked")];
    let constants = turbulent_constants(call.record, view_extent(call.destination), call.second_depth_extent);
    let request = Request {
        site: call.site,
        program: PostfxProgram::TurbulentDisplace { technique },
        images: vec![
            SemanticImage { hash: semantic::SOURCE, target: call.source.clone() },
            SemanticImage { hash: semantic::TURBULENT_SECOND, target: call.second.unwrap_or(call.black).clone() },
        ],
        buffers: vec![SemanticBuffer { hash: semantic::TURBULENT_LOOKUP, buffer: call.lookup.expect("checked").clone() }],
        records: vec![(semantic::TURBULENT_CONSTANTS, constants.to_vec())],
        vertex: Vertex::None,
        destination: call.destination.clone(),
        state,
    };
    unsafe { prepare(request, env) }.map(Some)
}

pub(crate) struct TurbulentCompositeCall<'a> {
    /// `0384CF75`, `03852E35`, `038531DA`.
    pub site: u32,
    pub record: &'a [u8; TURBULENT_RECORD],
    /// `a2`.
    pub destination: &'a TargetRef,
    pub lookup: Option<&'a BufferRef>,
    pub second_depth_extent: i32,
}

/// `062BADF0`: the TurbulentDisplace noise draw. `None` = stock returns 0 (no draw).
/// # Safety
/// As `rec_postfx::postfx_pass`.
pub(crate) unsafe fn turbulent_displace_composite(
    call: TurbulentCompositeCall<'_>,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<Option<PreparedPostfx>> {
    if !turbulent_composite_draws(call.record) {
        return Ok(None);
    }
    let Some(lookup) = call.lookup else {
        bail!("TurbulentDisplace composite at {:08X}: {}", call.site, lookup_missing());
    };
    let constants = turbulent_constants(call.record, view_extent(call.destination), call.second_depth_extent);
    let request = Request {
        site: call.site,
        program: PostfxProgram::TurbulentDisplace {
            technique: crate::startup_turbulent_displace::SELECTORS[TURBULENT_NOISE_SELECTOR],
        },
        images: Vec::new(),
        buffers: vec![SemanticBuffer { hash: semantic::TURBULENT_LOOKUP, buffer: lookup.clone() }],
        records: vec![(semantic::TURBULENT_CONSTANTS, constants.to_vec())],
        vertex: Vertex::None,
        destination: call.destination.clone(),
        state,
    };
    unsafe { prepare(request, env) }.map(Some)
}

fn lookup_missing() -> String {
    "MissingPublication: RetailTurbulentDisplaceLegacyLookupBuffer 0CD28270 (0x300 x 4 B, created by stock 014C9990, \
     semantic A19D39F7) has no native buffer owner"
        .into()
}

// ---------------------------------------------------------------- 4. 062A8B60 FreezeFrame

/// Bytes of the `a3` record `062A8B60` reads (`B+8224` in 018E4F80).
pub(crate) const FREEZE_FRAME_RECORD: usize = 0x38;

/// The FreezeFrame owner fields `062A8B60` tests (`qword_C31D4A8`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FreezeFrameOwner {
    /// `+0x118` effect (non-zero).
    pub effect_present: bool,
    /// `byte +4`.
    pub armed: u8,
}

/// `062A8B7F..062A8BB8`: effect `+0x118` present, `a2` non-null, `byte a1+4 != 0`,
/// `byte a3[0] == 1`, and `vucomiss 0, [a3+0x34]; jae skip` (draws when `!(0 >= x)`, NaN draws).
pub(crate) fn freeze_frame_draws(owner: FreezeFrameOwner, destination_present: bool, record: &[u8; FREEZE_FRAME_RECORD]) -> bool {
    owner.effect_present
        && destination_present
        && owner.armed != 0
        && record[0] == 1
        && !(0.0 >= f32_at(record, 0x34))
}

/// The 32 B record at `rbp-60h` (`062A8CE5..062A8CFC`): `a3[0x10..0x20]`, `a3[0x20..0x28]`,
/// `a3[0x30..0x38]`.
pub(crate) fn freeze_frame_constants(record: &[u8; FREEZE_FRAME_RECORD]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[0..24].copy_from_slice(&record[0x10..0x28]);
    out[24..32].copy_from_slice(&record[0x30..0x38]);
    out
}

pub(crate) struct FreezeFrameCall<'a> {
    /// `018E5C6E`, `0384D064`, `0385563D`.
    pub site: u32,
    pub owner: FreezeFrameOwner,
    pub record: &'a [u8; FREEZE_FRAME_RECORD],
    /// The captured image `[C31D4A8 + 0x128]` (stock binds a null view when it is null).
    pub captured: Option<&'a TargetRef>,
    /// `a2`.
    pub destination: Option<&'a TargetRef>,
}

/// `062A8B60`: the FreezeFrame overlay draw. `None` when the stock gate skips the body.
/// `state` from [`StockStateIds::configuration_preset2`]`(image, cells::BLEND_PRESET_2)`
/// (`062A8B60` sets no blend constants: resolve with `None`).
/// # Safety
/// As `rec_postfx::postfx_pass`.
pub(crate) unsafe fn freeze_frame_overlay(
    call: FreezeFrameCall<'_>,
    state: RasterStateFacts,
    env: PrepareEnv<'_>,
) -> Result<Option<PreparedPostfx>> {
    if !freeze_frame_draws(call.owner, call.destination.is_some(), call.record) {
        return Ok(None);
    }
    let Some(captured) = call.captured else {
        bail!(
            "MissingPublication: FreezeFrame overlay at {:08X}: the captured image [C31D4A8+0x128] (keyed target of \
             064B0940) has no native owner; stock would sample a null view",
            call.site
        );
    };
    let request = Request {
        site: call.site,
        program: PostfxProgram::FreezeFrameOverlay,
        images: vec![SemanticImage { hash: semantic::SOURCE, target: captured.clone() }],
        buffers: Vec::new(),
        records: vec![(semantic::FREEZE_FRAME_CONSTANTS, freeze_frame_constants(call.record).to_vec())],
        vertex: Vertex::None,
        destination: call.destination.expect("gate").clone(),
        state,
    };
    unsafe { prepare(request, env) }.map(Some)
}

// ---------------------------------------------------------------- 06493D50 (not ported)

/// `RecordPostFxComposite 06493D50`: named refusal until its binding contract exists.
pub(crate) fn refuse_postfx_composite(site: u32) -> anyhow::Error {
    anyhow::anyhow!(
        "SelectedShaderUnavailable: RecordPostFxComposite 06493D50 at {site:08X} has no native recorder: the slot map of \
         the 25 reflected PS_Composite* resources, the 448 B record layout and the technique/variation selection are not \
         established (AB5 section 3)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::name_hash;

    fn f32s(bytes: &[u8]) -> Vec<f32> {
        bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    }

    #[test]
    fn literals_and_hashes_match_the_elf() {
        assert_eq!(ELF_9C7A544.to_bits(), u32::from_le_bytes([0x00, 0x00, 0xb4, 0x44]));
        assert_eq!(ELF_9C7E280.to_le_bytes(), [0x6f, 0x12, 0x83, 0x3a]);
        assert_eq!(ELF_9C7B53C.to_le_bytes(), [0x6f, 0x12, 0x03, 0x3a]);
        // LookupClassedFxdbSemanticId / technique compare literals (decimal in the decompile).
        assert_eq!(semantic::SOURCE, 3398525100);
        assert_eq!(semantic::MOSAIC_CONSTANTS, 732036470);
        assert_eq!(semantic::FREEZE_FRAME_CONSTANTS, 2639376780);
        assert_eq!(PostfxProgram::Mosaic { variation: 0 }.technique_hash(), 1271191595);
        assert_eq!(PostfxProgram::FreezeFrameOverlay.technique_hash() as i32, -656392839);
        assert_eq!(PostfxProgram::Mosaic { variation: 1 }.relative(), 1);
        assert_eq!(PostfxProgram::FreezeFrameOverlay.effect(), "FreezeFrame");
        let sel = crate::startup_turbulent_displace::SELECTORS;
        assert_eq!(PostfxProgram::TurbulentDisplace { technique: sel[3] }.technique_hash(), sel[3]);
        assert_eq!(name_hash(b"PostFx"), 0x6E41_3D11, "same hash family as the AD1 join");
    }

    #[test]
    fn mosaic_record_is_the_stock_stack_record() {
        let mut a1 = [0u8; 16];
        a1[4..8].copy_from_slice(&7u32.to_le_bytes());
        a1[8..12].copy_from_slice(&0.25f32.to_le_bytes());
        a1[12..16].copy_from_slice(&(-3.5f32).to_le_bytes());
        let out = mosaic_constants(&a1, [1920, 1080]);
        assert_eq!(f32s(&out[0..4]), [0.25]);
        assert_eq!(out[4..8], (1080.0f32 / 1920.0f32).to_le_bytes(), "height / width");
        assert_eq!(f32s(&out[8..12]), [-3.5]);
        assert_eq!(&out[12..], &[0u8; 4]);
        assert_eq!(mosaic_variation(&a1), 1);
        a1[4..8].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(mosaic_variation(&a1), 0);
    }

    fn turbulent_record() -> [u8; TURBULENT_RECORD] {
        let mut r = [0u8; TURBULENT_RECORD];
        for at in (4..0x34).step_by(4) {
            r[at..at + 4].copy_from_slice(&(at as f32 * 0.5).to_le_bytes());
        }
        r[0] = 1;
        r[0x24] = 1;
        r[0x2C..0x30].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
        r[0x34] = 0xC3;
        r[0x60] = 0;
        r[0x64..0x68].copy_from_slice(&5i32.to_le_bytes());
        r[0x68..0x6C].copy_from_slice(&0.75f32.to_le_bytes());
        r
    }

    #[test]
    fn turbulent_record_matches_the_062babe0_stores() {
        let r = turbulent_record();
        let out = turbulent_constants(&r, [1920, 1080], 1080);
        let f = f32s(&out);
        assert_eq!(f[0], 1920.0);
        assert_eq!(f[1], 1080.0);
        assert_eq!(out[8..12], (1440.0f32 / 1080.0f32).to_le_bytes());
        assert_eq!(out[12..16], (f32::from_bits(0x3A83_126F) * f32_at(&r, 8)).to_le_bytes());
        assert_eq!(out[16..20], ((1920.0f32 * f32::from_bits(0x3A03_126F)) * f32_at(&r, 0xC)).to_le_bytes());
        assert_eq!(&out[0x14..0x20], &r[0x10..0x1C]);
        assert_eq!(f[8], 0.75, "+0x20 = [+0x68]");
        assert_eq!(f[9], f32_at(&r, 0x20));
        assert_eq!(u32_at(&out, 0x28), 0xDEAD_BEEF);
        assert_eq!(u32_at(&out, 0x2C), 0xC3);
        assert_eq!(f[12], 0.0, "byte +0x60 clear");
        assert_eq!(f[13], f32_at(&r, 0x30));
        assert_eq!(f[14], f32_at(&r, 4));
        assert_eq!(f[15], 1.0, "byte +0x24 set");
        assert_eq!(f[16], f32_at(&r, 0x28));
        assert_eq!(&out[0x44..], &[0u8; 12]);
        assert_eq!(turbulent_mode(&r).unwrap(), 5);
    }

    #[test]
    fn turbulent_gates_follow_the_stock_branches() {
        let mut r = turbulent_record();
        assert!(turbulent_pass_draws(&r));
        assert!(!turbulent_composite_draws(&r), "composite needs +0x62 or +0x61 bit 0");
        r[0x61] = 3;
        assert!(turbulent_composite_draws(&r));
        r[0] = 2;
        assert!(!turbulent_pass_draws(&r));
        assert!(turbulent_composite_draws(&r), "composite has no +0 test");
        r[0x68..0x6C].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(!turbulent_composite_draws(&r), "NaN strength skips (jbe)");
        r[0x64..0x68].copy_from_slice(&28i32.to_le_bytes());
        assert!(turbulent_mode(&r).is_err());
        r[0x64..0x68].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(turbulent_mode(&r).is_err());
    }

    #[test]
    fn turbulent_tuple_rotation_is_the_stock_swap() {
        let mut t = [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)];
        turbulent_rotate_tuple(&mut t);
        assert_eq!(t, [Some(3), Some(4), Some(5), Some(0), Some(1), Some(2), None]);
    }

    #[test]
    fn freeze_frame_record_and_gate() {
        let mut r: [u8; FREEZE_FRAME_RECORD] = std::array::from_fn(|i| i as u8);
        let out = freeze_frame_constants(&r);
        assert_eq!(&out[..24], &r[0x10..0x28]);
        assert_eq!(&out[24..], &r[0x30..0x38]);
        let owner = FreezeFrameOwner { effect_present: true, armed: 1 };
        r[0] = 1;
        r[0x34..0x38].copy_from_slice(&0.5f32.to_le_bytes());
        assert!(freeze_frame_draws(owner, true, &r));
        assert!(!freeze_frame_draws(owner, false, &r));
        assert!(!freeze_frame_draws(FreezeFrameOwner { armed: 0, ..owner }, true, &r));
        r[0x34..0x38].copy_from_slice(&0.0f32.to_le_bytes());
        assert!(!freeze_frame_draws(owner, true, &r), "0 >= 0 skips");
        r[0x34..0x38].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(freeze_frame_draws(owner, true, &r), "unordered: jae not taken");
    }
}
