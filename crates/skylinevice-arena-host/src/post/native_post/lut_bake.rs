//! AS2: the shared native owner of `RecordPostFxLutBake 06492830` (brief
//! `docs/engine/boundary-coverage/batch-live1/AS2-lut-bake-native.md`, maps AO1 section 94 and
//! AO2 rows 172a/b). Used by PO-16 row 94 (nine calls, range 156) and PO-25 row 172 (two calls,
//! range 174). One selector rule, one record fill, one resolution of the bound images.
//!
//! Per call `06492830(O, L, T, s1, edge)` (`O = [0D6FF3F0]`, `L` the layer record, `T` the
//! writable 3D LUT view, `edge = 33` at every PO-16 / PO-25 site):
//!
//! 1. [`selection`]: `t = u8[L+880]` (unmasked), `n = i32[L+884]`, the first special entry
//!    `k = 1..16` (`u32[L+80k] == 97ABD93F`, ordered `f32[L+80k+10] > 0`), the configuration
//!    index `j + (T ? 10 + 9t : 0)` (`0649328C..064932FE`) and the selector `u8[O+98B8+i]`.
//!    The live compute path resolves relative pass zero against the receiver's mounted
//!    `postfx_lut` and checks the guest pass base if that table is present.
//! 2. [`fill_record`]: the 2704 B record at `rbp-0xAC0` (`06492DF8..06493224`, ported from the
//!    ELF instructions, not from Hex-Rays), published by stock to class-3 slot `u16[O+9922]`;
//! 3. the images the stock bind loop leaves bound at the dispatch: candidates
//!    `[L+88+80j]` (`j = 0..15`, null -> `[O+20]` at edge 33, else `[O+28+8*u32[O+30]]`), bound as
//!    `[tex+28]` to texture slot `u16[O+98CE+2j]` when the slot is nonzero, then for `t != 0` the
//!    base `[L+8]` (same fallback) to `u16[O+98EC]` (= layer 15's slot, so it supersedes it);
//!    `T` to the RW slot `u16[O+991E]` with write access 133 on `[T+8]`;
//! 4. resolution of every bound image through the native registries by record identity
//!    ([`LutOwners`]): sampled layers through `startup_reader_chokes::resolve_binding` (texfamily,
//!    keyed and the other reader owners), a generation-matched texfamily upload for a stock
//!    descriptor, or the transient planner owner of `[view+8]`. Resolve `T`
//!    through the postfx transient bank (`startup_transient_postfx`, the writable alias cells
//!    `O+97F0+8k` of the 33^3 volumes `O+9788+8k`, created by `0398B1D0` per slot of
//!    `CreatePostFxLutVolumeBank 0398B0A0`: `0386A690` volume, `01BC9780` writable view at
//!    `0398B28C`). Every missing owner of every call is listed together.
//!
//! The raster arm (`T == 0`: zero colour attachments, null depth, draw 3 at `0649356A`) stays a
//! named refusal. The compute dispatch (`5x5x33` at `06493827`, technique first pass
//! `(u32[effect[397]+4*selector] >> 15) & 0x1FF`, effect `[O+98B0]` = `postfx_lut`) refuses by
//! name until the native dispatch assembles the record, sampled D3 layers, writable volume
//! and producer dependencies (AO1 reflection).
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_vkcore::vk_upload_ring::UploadPoint;

use super::compute::{ComputeProgram, ComputeSelection, ImageFacts, ProgramIdentity, SelectedPass, select_compute_pass};
use super::frame_contract::CpuRecord;
use crate::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry};
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::{Lease, NativeBinding};
use crate::startup_txd_views::{STARTUP_TXD_VIEWS, TxdViewDescription};

#[path = "lut_slots.rs"]
pub(crate) mod lut_slots;

#[path = "lut_record.rs"]
pub(super) mod lut_record;
#[path = "lut_images.rs"]
mod lut_images;
#[path = "lut_dispatch.rs"]
pub(super) mod lut_dispatch;

#[derive(Debug)]
pub(super) struct LutRecordingFailure(pub String);

impl std::fmt::Display for LutRecordingFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LUT recording failed: {}", self.0)
    }
}

impl std::error::Error for LutRecordingFailure {}

/// The special-layer marker (`06492992..06492CA9`).
pub(crate) const SPECIAL_LAYER: u32 = 0x97AB_D93F;
/// The record `06492830` publishes (`ecx = 0xA90` at `06493254`).
pub(crate) const RECORD_BYTES: usize = 0xA90;
/// Bytes of the layer record `L` the body reads (`+0x08 .. +0x888` inclusive).
pub(crate) const LAYER_BYTES: usize = 0x88C;
/// Layer candidates of the bind and fill loops.
pub(crate) const LAYERS: usize = 16;
/// `postfx_lut`, the effect at `[O+98B0]`.
pub(crate) const EFFECT: &str = "postfx_lut";

/// Offsets in the receiver `O`.
pub(crate) mod o {
    /// Fallback texture at edge 33 (`lea rax, [r12+0x20]`, `06492CA9`).
    pub const FALLBACK_33: usize = 0x20;
    /// Fallback table `O+28 + 8 * u32[O+30]` for other edges.
    pub const FALLBACK_TABLE: usize = 0x28;
    pub const FALLBACK_INDEX: usize = 0x30;
    /// `postfx_lut` effect.
    pub const EFFECT: usize = 0x98B0;
    /// Selector bytes `u8[O+98B8+i]`.
    pub const SELECTORS: usize = 0x98B8;
    /// Texture slots `u16[O+98CE+2j]`.
    pub const LAYER_SLOTS: usize = 0x98CE;
    /// Base texture slot (`t != 0`, `06492F86`).
    pub const BASE_SLOT: usize = 0x98EC;
    /// RW slot of `T` (`064928E5`).
    pub const TARGET_SLOT: usize = 0x991E;
    /// Class-3 slot of the 2704 B record (`06493233`).
    pub const RECORD_SLOT: usize = 0x9922;
}

/// Literals of the fill (rip-relative loads, values read from the retail ELF).
mod lit {
    /// `09C94C48` f64 1.0 (`06492DF8`).
    pub(super) const ONE_F64: f64 = 1.0;
    /// `09C7B0AC` -1.0 (`06492FF2`, `0649306A`, `06493152`).
    pub(super) const NEG_ONE: f32 = -1.0;
    /// `09AB71E0` lanes 1..3 `(0.5, 0, 0)` of the extent blend (`vblendps 0xE`).
    pub(super) const HALF: f32 = 0.5;
    /// `09C7A2DC` 1.0 (`06493123`, `064931CE`, `064931D6`).
    pub(super) const ONE: f32 = 1.0;
    /// `09C7B2D8` 0.25 (`0649315B`).
    pub(super) const QUARTER: f32 = 0.25;
}

// ---------------------------------------------------------------- byte helpers

fn u32_le(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn f32_le(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_le(bytes, at))
}
fn u64_le(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"))
}
fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}
fn put_f32(out: &mut [u8], at: usize, v: f32) {
    put(out, at, &v.to_le_bytes());
}
/// `minss a, b`: `a < b ? a : b` (the second operand on NaN).
fn minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// Title memory as the stock body reads it (each row adapts its own memory model).
pub(crate) struct Reader<'a>(pub &'a dyn Fn(usize, &mut [u8]) -> Result<()>);

impl Reader<'_> {
    pub(crate) fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N]> {
        let mut out = [0u8; N];
        (self.0)(at, &mut out)?;
        Ok(out)
    }
    pub(crate) fn u8(&self, at: usize) -> Result<u8> {
        Ok(self.bytes::<1>(at)?[0])
    }
    pub(crate) fn u16(&self, at: usize) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(at)?))
    }
    pub(crate) fn u32(&self, at: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(at)?))
    }
    pub(crate) fn u64(&self, at: usize) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes(at)?))
    }
}

// ---------------------------------------------------------------- selector (AO1 section 94)

/// The configuration `06492830` selects for one call (`06492992..92CA9`, `0649328C..32FE`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LutSelection {
    /// `u8[L+0x880]` (unmasked).
    pub t: u8,
    /// `i32[L+0x884]`.
    pub n: i32,
    /// First `k` in 1..=16 with `u32[L+0x80k] == 97ABD93F` and ordered `f32[L+0x80k+0x10] > 0`.
    pub special: Option<u8>,
    pub j: u32,
    /// `i = j + (target ? 10 + 9t : 0)`; the selector is `u8[O+98B8+i]`.
    pub index: u32,
    pub compute: bool,
}

/// The first special entry (`cmp dword, 97ABD93F; jne` then `vucomiss f32[+0x10], 0; jbe`:
/// NaN fails). Entry 0 is not a candidate.
pub(crate) fn special_entry(layer: &[u8; LAYER_BYTES]) -> Option<u8> {
    (1..=LAYERS as u8).find(|&k| {
        let at = 0x80 * usize::from(k);
        u32_le(layer, at) == SPECIAL_LAYER && f32_le(layer, at + 0x10) > 0.0
    })
}

/// The AO1 section 94 rule: `special` -> 7; `t == 0 && n <= 0` -> 6; else
/// `(n < 5 ? 0 : n < 9 ? 1 : 2) + 3 * s1`; plus `10 + 9t` when the call has a target.
pub(crate) fn config_index(t: u8, n: i32, special: bool, s1: bool, target: bool) -> u32 {
    let j = if special {
        7
    } else if t == 0 && n <= 0 {
        6
    } else {
        (if n < 5 { 0 } else if n < 9 { 1 } else { 2 }) + 3 * u32::from(s1)
    };
    j + if target { 10 + 9 * u32::from(t) } else { 0 }
}

/// The selection of one call over its layer record.
pub(crate) fn selection(layer: &[u8; LAYER_BYTES], target: bool, s1: bool) -> LutSelection {
    let t = layer[0x880];
    let n = u32_le(layer, 0x884) as i32;
    let special = special_entry(layer);
    let index = config_index(t, n, special.is_some(), s1, target);
    let j = index - if target { 10 + 9 * u32::from(t) } else { 0 };
    LutSelection { t, n, special, j, index, compute: target }
}

/// `029A0700` constructor rows (AO1 section 94 table): config index -> technique hash, stage.
/// The explicit selector stores end at index 21; larger indices have no recipe.
pub(crate) fn config_stage(index: u32) -> Option<(u32, &'static str)> {
    Some(match index {
        0 => (0xE311_681D, "LUT3DBlend4Layers PS1921"),
        1 => (0xB50B_CDAC, "LUT3DBlend8Layers PS1922"),
        2 => (0xCCAD_68D7, "LUT3DBlend16Layers PS1923"),
        3 => (0x2698_FA32, "LUT3DBlend4LayersWithTonalAdjustments PS1926"),
        4 => (0xF535_FADE, "LUT3DBlend8LayersWithTonalAdjustments PS1927"),
        5 => (0x86BD_D059, "LUT3DBlend16LayersWithTonalAdjustments PS1928"),
        6 => (0xC95F_4B21, "LUT3DIdentity PS1924"),
        7 => (0x71A5_7C47, "LUTSingleColor PS1925"),
        10 => (0xD1B6_6146, "LUT3DBlend4LayersCompute CS949"),
        11 => (0x885D_330E, "LUT3DBlend8LayersCompute CS950"),
        12 => (0xB11E_6CA8, "LUT3DBlend16LayersCompute CS951"),
        13 => (0xFB63_F763, "LUT3DBlend4LayersWithTonalAdjustmentsCompute CS957"),
        14 => (0xF44E_35AF, "LUT3DBlend8LayersWithTonalAdjustmentsCompute CS958"),
        15 => (0xA64D_FD93, "LUT3DBlend16LayersWithTonalAdjustmentsCompute CS959"),
        16 => (0xA153_3E32, "LUT3DIdentityCompute CS955"),
        17 => (0xE47B_A4F3, "LUTSingleColorCompute CS956"),
        18 => (0xA665_7F3C, "LUT3DBakeColorGradingAdjustments CS960"),
        19 => (0xFA48_CC28, "LUT3DBlend4LayersWithBaseLayerCompute CS952"),
        20 => (0x20E8_9A31, "LUT3DBlend8LayersWithBaseLayerCompute CS953"),
        21 => (0xB5A1_E3F4, "LUT3DBlend16LayersWithBaseLayerCompute CS954"),
        _ => return None,
    })
}

/// Dispatch groups `((edge + 7) >> 3, (edge + 7) >> 3, edge)` (`06493349`, `06493790..9`).
pub(crate) fn groups(edge: i32) -> [u32; 3] {
    let g = (edge as u32).wrapping_add(7) >> 3;
    [g, g, edge as u32]
}

// ---------------------------------------------------------------- the 2704 B record

/// The record ranges stock never writes (stack bytes of `rbp-0xAC0` left as found): written as
/// zero here and absent from [`CpuRecord::defined`].
///
/// | offset | value (`06492DF8..06493224`) |
/// |---|---|
/// | `0x000 + 16j` | 16 B zero, then `f32[L+888] * f32[L+90+80j]` (`w_j`) |
/// | `0x100` | 16 B zero, then `sum < 0 ? 1 : 1 - min(1, sum)` (`sum = w_0 + .. + w_15`, in order) |
/// | `0x110 + 16j` | `(L[B4], L[B8], L[BC], L[B4]) + 80j` (`vmovlhps; vshufps D8; vinsertps 30`) |
/// | `0x210 + 16j` | `(L[C0], L[C4], L[C8], L[C0]) + 80j` |
/// | `0x310 + 16j` | `L[D0..E0] + 80j` |
/// | `0x410 + 16j` | `L[E0..F0] + 80j` |
/// | `0x510 + 16j` | broadcast `x < -1 ? 0.25 : exp2f(2 * min(1, x))`, `x = f32[L+CC+80j]` |
/// | `0x610 + 16j` | broadcast `f32[L+F0+80j]` |
/// | `0x710` | special entry `e`: `(e[20], e[24], e[28], e[10])`, else zero |
/// | `0x720`, `0x724` | `(f32)(1.0 / (f64)(edge - 1))`, `i32 edge` |
/// | `0x730..0x970` | 18 zeroed `ymm` stores (`06492E24..06492EAC`), gaps undefined |
/// | `0x990 + 16j` | `T != 0`: `((w - 1) / w, 0.5 / w, 0, 0)`, `w = u16[tex_j+3A]` |
/// | `0xA80` | `t != 0`: the same lanes of the base texture |
pub(crate) struct RecordInputs<'a> {
    pub layer: &'a [u8; LAYER_BYTES],
    /// `a5` (33 at every PO-16 / PO-25 site).
    pub edge: i32,
    /// `u16[tex_j+3A]` of the sixteen candidates; `Some` iff `T != 0`.
    pub layer_widths: Option<[u16; LAYERS]>,
    /// `u16[base+3A]`; `Some` iff `t != 0`.
    pub base_width: Option<u16>,
}

/// `rbp` offsets of the `vmovupd ymmword [rbp-X], ymm1(0)` stores (`06492E24..06492EAC`).
const ZEROED_YMM: [usize; 18] =
    [0x360, 0x370, 0x390, 0x310, 0x330, 0x300, 0x2B0, 0x2D0, 0x2A0, 0x240, 0x260, 0x230, 0x1E0, 0x200, 0x1D0, 0x180, 0x1A0, 0x170];
/// `rbp` of the record.
const RECORD_RBP: usize = 0xAC0;

/// `vcvtsi2ss(w); vaddss -1; vblendps (0.5, 0, 0); vdivps broadcast(w); vmovq`.
fn extent_lanes(width: u16) -> [u8; 16] {
    let w = f32::from(width);
    let mut out = [0u8; 16];
    put_f32(&mut out, 0, (w + lit::NEG_ONE) / w);
    put_f32(&mut out, 4, lit::HALF / w);
    out
}

/// The exponent lane of `0x510 + 16j` (`06493123..06493177`). `exp2f` is the host libm's (stock
/// calls the title libc `exp2f` through `plt 08F68890`); exact for integral `2 * min(1, x)`.
pub(crate) fn exponent_lane(x: f32) -> f32 {
    if x < lit::NEG_ONE { lit::QUARTER } else { (minss(lit::ONE, x) + minss(lit::ONE, x)).exp2() }
}

fn merge(mut ranges: Vec<std::ops::Range<usize>>) -> Vec<std::ops::Range<usize>> {
    ranges.sort_by_key(|r| r.start);
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// The 2704 B record of one call, stock store for stock store.
pub(crate) fn fill_record(inputs: &RecordInputs<'_>) -> CpuRecord {
    let l = inputs.layer;
    let mut out = vec![0u8; RECORD_BYTES];
    let mut defined = vec![0..0x728];
    let scale = f32_le(l, 0x888);
    let mut sum = 0.0f32;
    for j in 0..LAYERS {
        let (r, e) = (16 * j, 0x80 * j);
        let w = scale * f32_le(l, 0x90 + e);
        put_f32(&mut out, r, w);
        sum = w + sum;
        let lanes = |a: usize, b: usize| [f32_le(l, a), f32_le(l, b), f32_le(l, b + 4), f32_le(l, a)];
        for (k, v) in lanes(0xB4 + e, 0xB8 + e).iter().enumerate() {
            put_f32(&mut out, 0x110 + r + 4 * k, *v);
        }
        for (k, v) in lanes(0xC0 + e, 0xC4 + e).iter().enumerate() {
            put_f32(&mut out, 0x210 + r + 4 * k, *v);
        }
        put(&mut out, 0x310 + r, &l[0xD0 + e..0xE0 + e]);
        put(&mut out, 0x410 + r, &l[0xE0 + e..0xF0 + e]);
        let exponent = exponent_lane(f32_le(l, 0xCC + e));
        for k in 0..4 {
            put_f32(&mut out, 0x510 + r + 4 * k, exponent);
            put(&mut out, 0x610 + r + 4 * k, &l[0xF0 + e..0xF4 + e]);
        }
        if let Some(widths) = inputs.layer_widths {
            put(&mut out, 0x990 + r, &extent_lanes(widths[j]));
        }
    }
    put_f32(&mut out, 0x100, if sum < 0.0 { lit::ONE } else { lit::ONE - minss(lit::ONE, sum) });
    if let Some(k) = special_entry(l) {
        let e = 0x80 * usize::from(k);
        put(&mut out, 0x710, &l[e + 0x20..e + 0x2C]);
        put(&mut out, 0x71C, &l[e + 0x10..e + 0x14]);
    }
    put_f32(&mut out, 0x720, (lit::ONE_F64 / f64::from(inputs.edge.wrapping_sub(1))) as f32);
    put(&mut out, 0x724, &inputs.edge.to_le_bytes());
    defined.extend(ZEROED_YMM.iter().map(|&x| RECORD_RBP - x..RECORD_RBP - x + 32));
    if inputs.layer_widths.is_some() {
        defined.push(0x990..0xA80);
    }
    if let Some(width) = inputs.base_width {
        put(&mut out, 0xA80, &extent_lanes(width));
        defined.push(0xA80..0xA90);
    }
    CpuRecord { bytes: out, defined: merge(defined), unresolved: Vec::new() }
}

// ---------------------------------------------------------------- one call

/// One `06492830(O, L, T, s1, edge)` site.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LutCall {
    pub site: u32,
    /// `L`.
    pub layer: usize,
    /// `T` as read from its cell.
    pub target: u64,
    /// The cell `T` was read from (`O+off`), for the refusal text.
    pub target_cell: usize,
    pub s1: bool,
    pub edge: i32,
    /// The pass range the call runs in (PO-16: 156, PO-25: 174).
    pub pass: u16,
}

/// One texture the bind loop binds (`j < 16`: layer candidate, `j == 16`: the `t != 0` base).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LutTexture {
    pub j: usize,
    pub texture: usize,
    /// The candidate was null and the receiver fallback was used.
    pub fallback: bool,
    /// `[tex+28]`, the record bound to the slot table.
    pub view: usize,
    /// `[view+8]`, the backing the read declaration (access 131) names.
    pub backing: usize,
    /// `[view+18]` identifies a mounted dictionary generation only on an exact registry match.
    pub token: usize,
    /// `u16[tex+3A]`.
    pub width: u16,
    /// The texture slot (`u16[O+98CE+2j]`, base `u16[O+98EC]`); 0 = not bound.
    pub slot: u16,
}

/// Everything stock computes for one call before its dispatch or draw.
#[derive(Clone, Debug)]
pub(crate) struct LutBake {
    pub call: LutCall,
    pub selection: LutSelection,
    /// `u8[O+98B8+index]`.
    pub selector: u8,
    /// Compute arm: `(u32[[O+98B0]+C68 + 4*selector] >> 15) & 0x1FF` when the effect and its
    /// technique table are published.
    pub first_pass: Option<u32>,
    /// Validated live selection, independent of the optional guest table.
    pub mounted: Option<MountedLutPass>,
    /// The sixteen candidates and (for `t != 0`) the base, in stock bind order.
    pub textures: Vec<LutTexture>,
    /// `[T+8]` (compute arm).
    pub target_backing: u64,
    pub target_slot: u16,
    pub record_slot: u16,
    pub record: CpuRecord,
}

impl LutBake {
    /// The images still bound at the dispatch: per slot the last texture stock bound (the base
    /// rebinds layer 15's slot `O+98EC`); slot 0 binds nothing.
    pub(crate) fn bound(&self) -> Vec<&LutTexture> {
        let mut by_slot: Vec<&LutTexture> = Vec::new();
        for texture in self.textures.iter().filter(|t| t.slot != 0) {
            // 06492DA8 and 06492F86 use the upper bits as the array index.
            // The low two bits control dirty tracking, not binding identity.
            by_slot.retain(|t| t.slot >> 2 != texture.slot >> 2);
            by_slot.push(texture);
        }
        by_slot.sort_by_key(|t| t.j);
        by_slot
    }

    pub(crate) fn describe(&self) -> String {
        let s = &self.selection;
        let stage = config_stage(s.index).map_or("no constructor recipe".to_owned(), |(hash, name)| format!("{hash:08X} {name}"));
        format!(
            "{:08X} {} L={:#x} T=[O+{:X}]={:#x} t={} n={} special={:?} -> config {} ({stage}) selector {} first pass {}",
            self.call.site,
            if s.compute { "compute 5x5x33" } else { "raster rel 0, zero colour attachments" },
            self.call.layer,
            self.call.target_cell,
            self.call.target,
            s.t,
            s.n,
            s.special,
            s.index,
            self.selector,
            match &self.mounted {
                Some(m) => format!("{} (mounted CS{}{})", m.selected.absolute_pass, m.selected.stage.ordinal,
                    if self.first_pass.is_some() { ", guest agrees" } else { "" }),
                None => self.first_pass.map_or("unpublished".to_owned(), |p| p.to_string()),
            },
        )
    }
}

/// The candidate texture of the bind loops (`06492CCB..06492CF2`, `06492ECC..06492EF4`).
fn texture(mem: &Reader<'_>, receiver: usize, edge: i32, own: u64, j: usize, slot: u16) -> Result<LutTexture> {
    let (texture, fallback) = if own != 0 {
        (own as usize, false)
    } else {
        let cell = if edge == 33 {
            receiver + o::FALLBACK_33
        } else {
            receiver + o::FALLBACK_TABLE + 8 * mem.u32(receiver + o::FALLBACK_INDEX)? as usize
        };
        (mem.u64(cell)? as usize, true)
    };
    ensure!(texture != 0, "layer texture {j}: candidate and receiver fallback are null (stock dereferences [tex+28])");
    let view = mem.u64(texture + 0x28)? as usize;
    ensure!(view != 0, "layer texture {j} {texture:#x}: [tex+28] is null (stock dereferences [view+8])");
    let backing = mem.u64(view + 8)? as usize;
    let token = mem.u64(view.checked_add(0x18).context("LUT view token address")?)? as usize;
    Ok(LutTexture { j, texture, fallback, view, backing, token, width: mem.u16(texture + 0x3A)?, slot })
}

/// Evaluates one call from title memory as `06492830` does (no title store happens in the body).
pub(crate) fn evaluate(mem: &Reader<'_>, receiver: usize, call: LutCall) -> Result<LutBake> {
    let layer: [u8; LAYER_BYTES] = mem.bytes(call.layer)?;
    let target = call.target != 0;
    let selection = selection(&layer, target, call.s1);
    let selector = mem.u8(receiver + o::SELECTORS + selection.index as usize)?;
    let mut textures = Vec::with_capacity(LAYERS + 1);
    for j in 0..LAYERS {
        let slot = mem.u16(receiver + o::LAYER_SLOTS + 2 * j)?;
        textures.push(texture(mem, receiver, call.edge, u64_le(&layer, 0x88 + 0x80 * j), j, slot)?);
    }
    let base = if selection.t != 0 {
        let slot = mem.u16(receiver + o::BASE_SLOT)?;
        let base = texture(mem, receiver, call.edge, u64_le(&layer, 8), LAYERS, slot)?;
        textures.push(base);
        Some(base.width)
    } else {
        None
    };
    let (target_backing, first_pass) = if target {
        let backing = mem.u64(call.target as usize + 8)?;
        let effect = mem.u64(receiver + o::EFFECT)? as usize;
        let table = if effect == 0 { 0 } else { mem.u64(effect + 0xC68)? as usize };
        let pass = if table == 0 { None } else { Some((mem.u32(table + 4 * usize::from(selector))? >> 15) & 0x1FF) };
        (backing, pass)
    } else {
        (0, None)
    };
    let layer_widths = target.then(|| std::array::from_fn(|j| textures[j].width));
    let record = fill_record(&RecordInputs { layer: &layer, edge: call.edge, layer_widths, base_width: base });
    Ok(LutBake {
        call,
        selection,
        selector,
        first_pass,
        mounted: None,
        textures,
        target_backing,
        target_slot: mem.u16(receiver + o::TARGET_SLOT)?,
        record_slot: mem.u16(receiver + o::RECORD_SLOT)?,
        record,
    })
}

// ---------------------------------------------------------------- native owners

/// Keep the exact catalogue alive for program lowering and dispatch assembly.
#[derive(Clone)]
pub(crate) struct MountedLutPass {
    image: usize,
    pub readiness: Arc<EffectReadiness>,
    pub selection: ComputeSelection,
    pub selected: SelectedPass,
}

fn check_program(selection: ComputeSelection, selected: SelectedPass, actual: ProgramIdentity) -> Result<()> {
    ensure!(
        actual.effect == selection.effect
            && actual.technique_ordinal == selection.technique_ordinal
            && actual.relative_pass == selection.relative_pass
            && actual.technique_hash == selected.technique_hash
            && actual.absolute_pass == selected.absolute_pass
            && actual.stage == selected.stage,
        "LUT program {actual:?} disagrees with mounted {selection:?} {selected:?}"
    );
    Ok(())
}

impl MountedLutPass {
    fn prepare(&self) -> Result<Arc<ComputeProgram>> {
        let device = super::live_env::live_device()?;
        let mut semantic = |class, hash| crate::startup_native_pass_slots::engine_semantic_id(self.image, class, hash);
        let program = ComputeProgram::prepare(
            &self.selection, Arc::clone(&self.readiness), self.image, device.as_ref().clone(), &mut semantic,
        )?;
        check_program(self.selection, self.selected, program.identity())?;
        Ok(program)
    }

    fn same_recipe(&self, other: &Self) -> bool {
        self.image == other.image && self.selection == other.selection && self.selected == other.selected
            && Arc::ptr_eq(&self.readiness, &other.readiness)
    }
}

impl std::fmt::Debug for MountedLutPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MountedLutPass").field("selection", &self.selection).field("selected", &self.selected).finish_non_exhaustive()
    }
}

fn select_lut_pass(bake: &LutBake, effect: &EffectReadinessEntry, bytes: &[u8]) -> Result<(ComputeSelection, SelectedPass)> {
    let (hash, _) = config_stage(bake.selection.index).context("missing LUT constructor technique")?;
    ensure!(bake.selector != 0xff, "postfx_lut technique {hash:08X} has the FF miss selector");
    let selection = ComputeSelection {
        effect: EFFECT,
        technique_ordinal: usize::from(bake.selector),
        technique_hash: Some(hash),
        relative_pass: 0,
    };
    let selected = select_compute_pass(effect, bytes, &selection)?;
    if let Some(guest) = bake.first_pass {
        ensure!(
            guest as usize == selected.absolute_pass,
            "guest first pass {guest} disagrees with mounted first pass {} (CS{})",
            selected.absolute_pass, selected.stage.ordinal
        );
    }
    Ok((selection, selected))
}

/// One owner-resolved native image view.
#[derive(Clone)]
pub(crate) struct ResolvedImage {
    pub owner: String,
    pub image: vk::Image,
    pub view: vk::ImageView,
    /// Creation parameters only. Upload ordering belongs to the recording.
    pub facts: Option<ImageFacts>,
    /// Eager dictionary upload for this exact lease. Other owners carry
    /// their own dependencies. Absence does not imply readiness.
    pub txd_upload: Option<UploadPoint>,
    pub lease: Lease,
}

/// The native registries the bound images resolve through, by record identity.
pub(crate) trait LutOwners {
    /// CPU-only readers have no mounted effect. Live owners must resolve a pass or report a miss.
    fn mounted_pass(&self, _receiver: usize, _bake: &LutBake) -> Result<Option<MountedLutPass>> {
        Ok(None)
    }
    /// A sampled layer / base texture (`[tex+28]` bound to a texture slot).
    fn sampled(&self, texture: &LutTexture, pass: u16) -> Result<ResolvedImage>;
    /// The writable 3D target `T` (`[T+8]` written with access 133).
    fn storage(&self, target: u64, backing: u64, pass: u16) -> Result<ResolvedImage>;
}

/// No registry in this context (unit tests of the CPU rows; the site recorders pass
/// [`LiveOwners`]).
pub(crate) struct Unowned;

impl LutOwners for Unowned {
    fn sampled(&self, texture: &LutTexture, _: u16) -> Result<ResolvedImage> {
        bail!("view {:#x}: no native image registry in this context", texture.view)
    }
    fn storage(&self, target: u64, _: u64, _: u16) -> Result<ResolvedImage> {
        bail!("T {target:#x}: no native image registry in this context")
    }
}

/// The live registries of the mapped title image (PE base).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LiveOwners {
    pub image: usize,
}

fn check_volume_shape(
    view_type: vk::ImageViewType,
    range: vk::ImageSubresourceRange,
    extent: vk::Extent3D,
    layers: u32,
    mips: u32,
) -> Result<()> {
    // D3 slices are part of the mip extent. A Vulkan 3D view has just one array layer.
    ensure!(
        view_type == vk::ImageViewType::TYPE_3D
            && extent.width != 0 && extent.height != 0 && extent.depth != 0
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && layers == 1 && range.base_array_layer == 0 && range.layer_count == 1
            && range.level_count != 0
            && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= mips),
        "expected sampled D3 colour volume, got {view_type:?} {extent:?} layers={layers} mips={mips} {range:?}"
    );
    Ok(())
}

fn check_sampled_volume(
    view_type: vk::ImageViewType,
    range: vk::ImageSubresourceRange,
    extent: vk::Extent3D,
    layers: u32,
    mips: u32,
    layout: Option<vk::ImageLayout>,
) -> Result<()> {
    check_volume_shape(view_type, range, extent, layers, mips)?;
    ensure!(
        layout == Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
        "missing tracked read-only upload layout, got {layout:?}"
    );
    Ok(())
}

fn check_dictionary_volume(desc: TxdViewDescription) -> Result<()> {
    check_volume_shape(desc.view_type, desc.range, desc.extent, desc.array_layers, desc.mip_levels)?;
    let bc = (vk::Format::BC1_RGB_UNORM_BLOCK.as_raw()..=vk::Format::BC7_SRGB_BLOCK.as_raw())
        .contains(&desc.format.as_raw());
    ensure!(
        bc || super::compute::view_comp(desc.format, desc.range.aspect_mask) == Some(sv_shader::Comp::Float),
        "mounted TXD LUT requires float sampling, got {:?}", desc.format
    );
    Ok(())
}

fn dictionary_facts(
    desc: TxdViewDescription,
    image: vk::Image,
    view: vk::ImageView,
    usage: vk::ImageUsageFlags,
    token: usize,
) -> Result<ImageFacts> {
    check_dictionary_volume(desc)?;
    ensure!(image != vk::Image::null() && view != vk::ImageView::null(), "missing TXD image or view");
    ensure!(usage.contains(vk::ImageUsageFlags::SAMPLED), "TXD volume lacks sampled usage");
    ensure!(token != 0, "missing TXD generation token");
    // The eager default view inherits all image usage flags. Each publication
    // receives a fresh token, including reloads of the same stream ID.
    Ok(ImageFacts {
        image, view,
        image_type: vk::ImageType::TYPE_3D,
        view_type: desc.view_type,
        view_format: desc.format,
        extent: desc.extent,
        mips: desc.mip_levels,
        layers: desc.array_layers,
        samples: vk::SampleCountFlags::TYPE_1,
        tiling: vk::ImageTiling::OPTIMAL,
        usage,
        view_usage: usage,
        components: desc.components,
        view_range: desc.range,
        allocation_generation: token as u64,
    })
}

fn dictionary_layer(texture: &LutTexture) -> Result<ResolvedImage> {
    // 0274E60E looks up dictionary hash 2AB4354C, then 0274E641 publishes O+20.
    // Retain the original volume view and its generation, including the published swizzle.
    let (_, lease) = STARTUP_TXD_VIEWS
        .acquire_published(texture.texture, texture.view, texture.token)
        .context("no matching texture, record and token publication")?;
    let image = lease.resource().image();
    let view = lease.view();
    let facts = dictionary_facts(lease.description(), image, view, lease.resource().usage(), texture.token)?;
    Ok(ResolvedImage {
        owner: format!("mounted TXD texture {:#x} token {:#x}", texture.texture, texture.token),
        txd_upload: Some(lease.resource().upload_point()),
        image, view, facts: Some(facts), lease: std::sync::Arc::new(lease),
    })
}

fn uploaded_layer(image: usize, texture: &LutTexture) -> Result<ResolvedImage> {
    // The bank checks the exact [view+8] key, sampled usage, non-depth image and matching
    // backing/content generations under one lock. A descriptor alone cannot attest content.
    ensure!(texture.backing != 0, "null layer backing");
    let read = tex::acquire_sampled_read(image, texture.view, texture.backing)?;
    let native = read.image();
    ensure!(
        native.image != vk::Image::null() && read.view() != vk::ImageView::null() && read.format() != vk::Format::UNDEFINED,
        "missing native sampled image, view or format"
    );
    check_sampled_volume(
        read.view_type(), read.range(), native.extent, native.layers, native.mips,
        tex::tracked_upload_layout(image, native.image)?,
    )
    .with_context(|| format!("layer upload {:?}", read.content().upload_dependency()))?;
    // Retain the generation and upload point with the view. The dispatch owner must still
    // order its read after the upload and retain this lease until completion.
    Ok(ResolvedImage {
        owner: format!("texfamily backing {:#x} generation {} view {}", texture.backing, read.backing_generation(), read.view_generation()),
        image: native.image,
        view: read.view(),
        facts: None,
        txd_upload: None,
        lease: std::sync::Arc::new(read),
    })
}

/// Creation facts for the full storage alias created alongside a Primary volume.
/// The first dispatch must still supply its own layout transition and dependency.
fn storage_facts(
    image: vk::Image,
    view: vk::ImageView,
    extent: vk::Extent3D,
    usage: vk::ImageUsageFlags,
    allocation_generation: u64,
) -> Result<ImageFacts> {
    let spec = crate::startup_postfx_lut_resources::LutVolumeSpec::Primary;
    ensure!(extent == spec.extent(), "unexpected postfx LUT storage extent {extent:?}");
    ensure!(image != vk::Image::null() && view != vk::ImageView::null(), "missing postfx LUT image or storage view");
    ensure!(allocation_generation != 0, "missing postfx LUT allocation generation");
    ensure!(usage.contains(vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED), "incomplete postfx LUT usage {usage:?}");
    Ok(ImageFacts {
        image, view,
        image_type: vk::ImageType::TYPE_3D,
        view_type: vk::ImageViewType::TYPE_3D,
        view_format: spec.format(),
        extent,
        mips: 1,
        layers: 1,
        samples: vk::SampleCountFlags::TYPE_1,
        tiling: vk::ImageTiling::OPTIMAL,
        usage,
        view_usage: vk::ImageUsageFlags::STORAGE,
        components: vk::ComponentMapping::default(),
        view_range: vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        },
        allocation_generation,
    })
}

impl LutOwners for LiveOwners {
    fn mounted_pass(&self, receiver: usize, bake: &LutBake) -> Result<Option<MountedLutPass>> {
        // startup_postfx_lut publishes the selectors but deliberately leaves O+98B0 null.
        let readiness = crate::startup_output::startup_postfx_lut::postfx_lut_inputs(self.image, receiver)?.readiness;
        let effect = readiness.effect(EFFECT).context("missing mounted postfx_lut effect")?;
        let (selection, selected) = select_lut_pass(bake, effect, readiness.catalog().bytes())?;
        Ok(Some(MountedLutPass { image: self.image, readiness, selection, selected }))
    }

    fn sampled(&self, texture: &LutTexture, pass: u16) -> Result<ResolvedImage> {
        let reader = match crate::startup_reader_chokes::resolve_binding(self.image, texture.view) {
            Ok(Some(NativeBinding::Image { owner, image, view, lease, .. })) => {
                return Ok(ResolvedImage { owner: owner.to_owned(), image, view, facts: None, txd_upload: None, lease });
            }
            Ok(Some(NativeBinding::Buffer { owner, .. })) => format!("reader owner {owner} resolves it as a buffer"),
            Ok(None) => match uploaded_layer(self.image, texture) {
                Ok(layer) => return Ok(layer),
                Err(error) => match dictionary_layer(texture) {
                    Ok(layer) => return Ok(layer),
                    Err(txd) => format!(
                        "no reader-registry owner (stock descriptor); texfamily sampled read: {error:#}; mounted TXD token {:#x}: {txd:#}",
                        texture.token
                    ),
                },
            },
            Err(error) => format!("{error:#}"),
        };
        // SAFETY: the mapped title image; `backing` is the record's `+8` backing as stock reads it
        // (the planner registry is keyed by address, never dereferenced unless published).
        let transient = unsafe {
            crate::startup_output::startup_transient_transition::acquire_transient_texture(self.image as *const u8, texture.backing, pass)
        };
        match transient {
            Ok(t) => {
                let view = t.views.sampled.with_context(|| {
                    format!("{reader}; transient ID {:#x} ({}) has no sampled view", t.id, t.describe_owner())
                })?;
                Ok(ResolvedImage { owner: format!("transient ID {:#x}", t.id), image: t.image, view, facts: None, txd_upload: None, lease: t.lease })
            }
            Err(error) => bail!("view {:#x} (backing {:#x}): {reader}; transient planner: {error:#}", texture.view, texture.backing),
        }
    }

    fn storage(&self, target: u64, backing: u64, pass: u16) -> Result<ResolvedImage> {
        // SAFETY: as `sampled`; `backing = [T+8]` (the creator checks it against the volume's).
        let t = unsafe {
            crate::startup_output::startup_transient_transition::acquire_transient_texture(self.image as *const u8, backing as usize, pass)
        }
        .with_context(|| format!("T {target:#x} (backing {backing:#x}) has no postfx transient bank owner"))?;
        let view = t.views.storage.with_context(|| {
            format!("T {target:#x}: transient ID {:#x} ({}) was published without a storage view", t.id, t.describe_owner())
        })?;
        let extent = crate::startup_output::startup_transient_postfx::writable_volume_extent(
            self.image, backing as usize, target as usize, &t,
        ).with_context(|| format!("T {target:#x} backing {backing:#x} transient ID {:#x}", t.id))?;
        let facts = storage_facts(t.image, view, extent, t.image_usage, t.allocation_generation)?;
        Ok(ResolvedImage { owner: format!("postfx bank ID {:#x}", t.id), image: t.image, view, facts: Some(facts), txd_upload: None, lease: t.lease })
    }
}

/// Creator of the writable LUT views `T` (the refusal text when their owner is missing).
pub(crate) const TARGET_CREATOR: &str = "CreatePostFxLutVolumeAndWritableView 0398B1D0 (per slot of CreatePostFxLutVolumeBank \
     0398B0A0: 0386A690 volume O+9788+8k, 01BC9780 writable view at 0398B28C into O+97F0+8k); native owner \
     skylinevice_publish_postfx_transient_bank (startup_transient_postfx)";

/// The owner-resolved images of one compute call.
pub(crate) struct ResolvedBake {
    pub target: ResolvedImage,
    /// `(texture j, slot, image)` of every bound texture.
    pub layers: Vec<(usize, u16, ResolvedImage)>,
    /// Present only after joining every reflected slot to this call's owners.
    pub bindings: Option<Vec<lut_slots::Binding>>,
}

/// Resolves every image a compute call binds; `Err` lists every missing owner of the call.
pub(crate) fn resolve(bake: &LutBake, owners: &dyn LutOwners) -> std::result::Result<ResolvedBake, Vec<String>> {
    let mut misses = Vec::new();
    let pass = bake.call.pass;
    let target = owners
        .storage(bake.call.target, bake.target_backing, pass)
        .map_err(|e| misses.push(format!("T [O+{:X}] {:#x}: {e:#} (created by {TARGET_CREATOR})", bake.call.target_cell, bake.call.target)))
        .ok();
    let mut layers = Vec::new();
    for texture in bake.bound() {
        match owners.sampled(texture, pass) {
            Ok(image) => layers.push((texture.j, texture.slot, image)),
            Err(e) => misses.push(format!(
                "{} {} texture {:#x}{} view {:#x} slot {}: {e:#}",
                if texture.j == LAYERS { "base" } else { "layer" },
                texture.j,
                texture.texture,
                if texture.fallback { " (receiver fallback)" } else { "" },
                texture.view,
                texture.slot
            )),
        }
    }
    match (target, misses.is_empty()) {
        (Some(target), true) => Ok(ResolvedBake { target, layers, bindings: None }),
        _ => Err(misses),
    }
}

/// The compute-dispatch frontier (named in every refusal of a fully resolved call).
pub(crate) const DISPATCH_FRONTIER: &str = "postfx_lut CS949-960 native dispatch assembly pending \
     at 06493827 (5x5x33): bind the record, sampled D3 layers and writable volume with their producer dependencies";

/// The outcome of the calls of one row: per call its evaluation and why it was not dispatched.
pub(crate) struct RowReport {
    pub bakes: Vec<LutBake>,
    /// Prepared independently of the images, including calls with a missing layer.
    pub programs: Vec<Option<Arc<ComputeProgram>>>,
    /// Aligned with bakes. Keep target and layer leases alive for dispatch assembly.
    pub resolved: Vec<Option<ResolvedBake>>,
    pub lines: Vec<String>,
}

impl RowReport {
    /// Row 94 observations only. A receipt identifies an upload, not its completion.
    pub(crate) fn binding_summary(&self) -> String {
        use lut_slots::Source;
        use std::fmt::Write;

        // Nine calls, each with at most sixteen layers, the base, target and record.
        const CALLS: usize = 9;
        const SLOTS: usize = LAYERS + 3;
        let mut out = String::new();
        for (i, bake) in self.bakes.iter().take(CALLS).enumerate() {
            if i != 0 {
                out.push_str(" | ");
            }
            let _ = write!(out, "{:08X}", bake.call.site);
            let Some(images) = self.resolved.get(i).and_then(Option::as_ref) else {
                out.push_str(" missing image join");
                continue;
            };
            let Some(bindings) = images.bindings.as_ref().filter(|b| !b.is_empty()) else {
                out.push_str(" missing slot join");
                continue;
            };
            for &(key, source) in bindings.iter().take(SLOTS) {
                let _ = write!(out, " {:?}{}={source:?}", key.table, key.slot);
                let image = match source {
                    Source::Record => {
                        let _ = write!(out, " {}B", bake.record.bytes.len());
                        continue;
                    }
                    Source::Target => &images.target,
                    Source::Layer(index) => {
                        let Some((j, _, image)) = images.layers.get(index) else {
                            out.push_str(" missing layer join");
                            continue;
                        };
                        let _ = write!(out, " j={j}");
                        image
                    }
                };
                let _ = write!(out, " owner=[{:.96}] txd_receipt={}", image.owner, image.txd_upload.is_some());
                if let Some(f) = image.facts {
                    let _ = write!(out, " facts={:?}/{:?} {}x{}x{} gen={}",
                        f.view_type, f.view_format, f.extent.width, f.extent.height, f.extent.depth, f.allocation_generation);
                } else {
                    out.push_str(" facts=missing");
                }
            }
            if bindings.len() > SLOTS {
                out.push_str(" ... more slots");
            }
        }
        if self.bakes.len() > CALLS {
            out.push_str(" | ... more calls");
        }
        out
    }

    /// Unique queue points in first-use order for successfully joined calls.
    /// Unresolved calls still require their own diagnosis. This neither polls
    /// the queue nor establishes a dependency for any recording.
    pub(crate) fn txd_upload_points(&self) -> Result<Vec<UploadPoint>> {
        self.layer_dependencies(|image| image.txd_upload)
    }

    fn layer_dependencies<P: Eq>(&self, point: impl Fn(&ResolvedImage) -> Option<P>) -> Result<Vec<P>> {
        let mut points = Vec::new();
        for images in self.resolved.iter().flatten() {
            let Some(bindings) = &images.bindings else { continue };
            for &(key, source) in bindings {
                let lut_slots::Source::Layer(index) = source else { continue };
                let (_, _, image) = images.layers.get(index)
                    .with_context(|| format!("LUT descriptor {key:?} refers to missing layer {index}"))?;
                if let Some(upload) = point(image) {
                    if !points.contains(&upload) {
                        points.push(upload);
                    }
                }
            }
        }
        Ok(points)
    }
}

/// Evaluates every call of a row in stock order and names, together, why each one has no native
/// recording: raster arm, missing owners (all of them), or the dispatch frontier.
pub(crate) fn run_row(mem: &Reader<'_>, receiver: usize, calls: &[LutCall], owners: &dyn LutOwners) -> Result<RowReport> {
    let mut bakes = Vec::with_capacity(calls.len());
    for &call in calls {
        bakes.push(evaluate(mem, receiver, call).with_context(|| format!("RecordPostFxLutBake 06492830 at {:08X}", call.site))?);
    }
    // Keep preparations (including failures) local to this row and this catalogue.
    let mut recipes: Vec<(MountedLutPass, Result<Arc<ComputeProgram>, String>)> = Vec::new();
    let mut programs = vec![None; bakes.len()];
    let (lines, resolved) = bakes
        .iter_mut()
        .enumerate()
        .map(|(index, bake)| {
            if !bake.selection.compute {
                return (format!(
                    "{}: raster arm (T null: zero colour attachments, null depth, draw 3 at 0649356A) has no native owner",
                    bake.describe()
                ), None);
            }
            if config_stage(bake.selection.index).is_none() {
                return (format!("{}: configuration index past the constructor rows (no stage)", bake.describe()), None);
            }
            let selection = owners.mounted_pass(receiver, bake).and_then(|mounted| {
                bake.mounted = mounted;
                let Some(pass) = &bake.mounted else { return Ok(String::new()) };
                let prepared = match recipes.iter().find(|(cached, _)| cached.same_recipe(pass)) {
                    Some((_, result)) => result.clone(),
                    None => {
                        let result = pass.prepare().map_err(|error| format!("{error:#}"));
                        recipes.push((pass.clone(), result.clone()));
                        result
                    }
                };
                let program = prepared.map_err(|error| anyhow::anyhow!("prepare mounted LUT: {error}"))?;
                let details = format!(" prepared CS{} groups {:?} required slots {:?};",
                    program.identity().stage.ordinal, groups(bake.call.edge), program.slots().collect::<Vec<_>>());
                programs[index] = Some(program);
                Ok(details)
            });
            match (selection, resolve(bake, owners)) {
                (Err(error), images) => {
                    let mut misses = vec![format!("SelectedShaderUnavailable: {error:#}")];
                    if let Err(missing) = images {
                        misses.push(format!("MissingPublication: {}", missing.join("; ")));
                    }
                    (format!("{}: {}", bake.describe(), misses.join("; ")), None)
                }
                (Ok(details), Err(misses)) => (format!("{}:{details} MissingPublication: {}", bake.describe(), misses.join("; ")), None),
                (Ok(mut details), Ok(mut images)) => {
                    if let Some(program) = &programs[index] {
                        match lut_slots::bind(program, bake, &images) {
                            Ok(bindings) => {
                                details.push_str(&format!(" descriptor sources {bindings:?};"));
                                images.bindings = Some(bindings);
                            }
                            Err(error) => details.push_str(&format!(" LUT binding mismatch: {error:#};")),
                        }
                    }
                    let line = format!(
                        "{}:{details} T {} and {} bound layer images resolved; {DISPATCH_FRONTIER}",
                        bake.describe(),
                        images.target.owner,
                        images.layers.len()
                    );
                    (line, Some(images))
                }
            }
        })
        .unzip();
    Ok(RowReport { bakes, programs, resolved, lines })
}

#[cfg(test)]
#[path = "lut_bake_tests.rs"]
mod tests;
