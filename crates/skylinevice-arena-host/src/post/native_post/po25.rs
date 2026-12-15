//! AP2: per-row site recorders of PO-25 (`03837D00` rows 166-180, ranges 173/174), brief
//! `docs/engine/boundary-coverage/batch-live1/AP-output-pass-sites.md` section AP2 over the call
//! map `AO2-po25-calls.md`. All addresses are original-ELF VAs; gates were re-read from
//! `diagnosis/data/elf/outer.asm` (`03852A20..03853572`, late gate `0385313F..56` /
//! `038536CC..704`).
//!
//! Notation (AO2): `V = 0CD4E270 + 0x11E50 * i32[0E6B6FEC]` (the `[rsp+18]` settings row,
//! `03837ED4..03837EFA`), `W = [0BF0E1D0]`, `F = [0BF0F208]`, `L = [0D6FF3F0]`, `S` the staging
//! tuple (`PostState::staging`), `cur(S) = G ?: A`, `P(S) = (D,E,F,A,B,C,0)`.
//!
//! | seq | stock | native |
//! |---|---|---|
//! | 166 | `02BDA8A0` context constants (160 B / 104 B ambient publications) | no PO-25 native consumer reads `C153FE56`/`9A489633`: `Ok(false)`, named |
//! | 167 | `06493D50` footage `F -> W` | gate; null/identity shortcut `Ok(false)` (return kept for 169); else named refusal |
//! | 168 | `062BADF0` noise into `W` | gate; `rec_postfx_ops::turbulent_displace_composite`; `view(W)` kept for 169 |
//! | 169 | `062B3070` | CPU (`rec_blur::prepare_levels`) |
//! | 170 | `062B3420` mode 2 | no positive layer: `Ok(false)`; else named refusal (no native 062B3420) |
//! | 171 | `062A1300` raw 0 local tuple | G25 fade replay (title stores), `rec_blur::raw_pass` |
//! | 172 | `06492830` x2 | range 174; LUT selector (AO1 section 94 rule, [`lut_selection`]); named refusal under `K` |
//! | 173 | `064939E0` set 2 `F -> [L+9868]` | as 167; replays the `L+9888` store on the null/identity arms |
//! | 174 | `062BADF0` into `[L+9868]` | gate; named refusal (no native owner of `[L+9868]`) |
//! | 175 | `062BB670` | CPU record of the 1392 B publication: `Ok(false)`, named |
//! | 176 | `06495C20` | 276 B upload / slot binds without a PO-25 native consumer: `Ok(false)`, named |
//! | 177 | `012DE6D0` rel 29 `PS_LateComposite` `cur(S) -> D`, then `P` | named refusal under `K` (96 B / 1392 B caller records have no native producer) |
//! | 178 | `062BA480` `cur(S) -> D`, `P` on the draw arm | `rec_postfx_ops::turbulent_displace_pass` |
//! | 179 | `06493D50` footage `F -> cur(S)` | gate; no admitted layer `Ok(false)`, else named refusal |
//! | 180 | `062B0FD0` Mosaic `cur(S) -> D`, then `P` | `rec_postfx_ops::mosaic_pass` |
//!
//! `P` is applied exactly where stock applies it (after 177's draw `03853468`, on 178's draw arm
//! `062BAA8x`, after an enabled Mosaic `03853572`), never by call count ([`Po25Gpu::publish_p`]).
//! Stack-saved inputs of earlier POs that the native frame does not carry (`[rsp+60]`,
//! `[rsp+90]`, the 96 B `[rsp+320]` and 1392 B `[rsp+380]` records) are named when a live branch
//! needs them. `[rsp+3F]` is `byte[V+10DF0]` (saved at `03838A3B` from `r12 = V`) and
//! `[rsp+C0]` is `V+27B0` (`0383E81B/0383E822` with `r13 = [rsp+18]` from `0383E6C5`); the native
//! chain writes neither cell, so the live reads equal the saved values.
//!
//! The LUT selector helper [`lut_selection`] is implemented here; AP1 (PO-16) may carry its own
//! copy of the same AO1 section 94 rule (director dedupes).
#![allow(dead_code)]

use super::chain::{self, SiteRecorder};
use super::frame_contract::{FrameKey, PostFrame, PostTuple, TargetRef};
use super::rec_blur::{self, BankShape, BlurOutcome, BlurParams, BlurRaw, CfgRoot, PrepareArgs, RawCall};
use super::rec_postfx_ops::{self, TURBULENT_RECORD, turbulent_composite_draws, turbulent_pass_draws};
use super::{live_env, rec_postfx};
use anyhow::{Context, Result, bail, ensure};
use std::sync::{Arc, Mutex};
use sv_frame::frame_graph::JobCtx;

pub(crate) const PO: &str = "PO-25";
pub(crate) const FIRST_SEQ: u16 = 166;
pub(crate) const LAST_SEQ: u16 = 180;
/// Range `0xAE` selected at `03853131` before the late gate (rows 172-180).
pub(crate) const LATE_RANGE: u16 = 174;

/// Engine cells (original-ELF VAs).
pub(crate) mod cell {
    pub const VIEW_ROWS: u32 = 0x0CD4_E270;
    pub const VIEW_INDEX: u32 = 0x0E6B_6FEC;
    pub const VIEW_STRIDE: usize = 0x11E50;
    /// `NestedDisplayFullSizeSlot` `W`.
    pub const WORKING: u32 = 0x0BF0_E1D0;
    /// Keyed intermediate `F` (key 11403427, format 0x1A).
    pub const FOOTAGE_F: u32 = 0x0BF0_F208;
    /// `postfx_lut` owner `L`.
    pub const LUT_OWNER: u32 = 0x0D6F_F3F0;
    /// G25 fade cells (`03852F84..0385301C`).
    pub const FADE_MODE: u32 = 0x0BF0_D454;
    pub const FADE_START: u32 = 0x0BF0_D458;
    pub const FADE_PREVIOUS: u32 = 0x0BF0_D45C;
    pub const FADE: u32 = 0x0BF0_D460;
    pub const FRAME_COUNTER: u32 = 0x0E76_F238;
    /// Row 171 local tuple `A = [rsp+50]` (saved `[0CD4E250]` at `0384AE3A/4D`), `D = [0BF1A628]`.
    pub const SAVED_COLOUR: u32 = 0x0CD4_E250;
    pub const SCENE_SECOND: u32 = 0x0BF1_A628;
    /// Second colour bank `T[0..4]` / `U[0..4]` (key 0xAD00AD), rows 170/171 `rsp+D90`.
    pub const BANK_T: u32 = 0x0BF0_F2E0;
    pub const BANK_U: u32 = 0x0BF0_F310;
    /// UI video frame banks of the footage layer search (AK section 3.3).
    pub const VIDEO_A_COUNT: u32 = 0x0BF1_4734;
    pub const VIDEO_A: u32 = 0x0BF1_4738;
    pub const VIDEO_B_COUNT: u32 = 0x0BF1_593C;
    pub const VIDEO_B: u32 = 0x0BF1_5940;
    pub const VIDEO_FALLBACK_0: u32 = 0x0BF1_89D0;
    pub const VIDEO_FALLBACK_1: u32 = 0x0BF1_89D8;
    /// Row 177 configuration cells (`03853413` / `03853423`).
    pub const LATE_CFG_A: u32 = 0x0B3D_1520;
    pub const LATE_CFG_B: u32 = 0x0B3D_1528;
}

/// Offsets in the settings row `V`.
pub(crate) mod v {
    pub const FOOTAGE_167: usize = 0xE240;
    pub const BLUR_LAYERS: usize = 0xEC0;
    pub const BLUR_LAYER_STRIDE: usize = 0x110;
    pub const TURBULENT_NOISE: usize = 0x1E80;
    pub const LATE_F32: usize = 0x1A10;
    pub const LATE_BYTE: usize = 0x1BAC;
    pub const LATE_PAIR_A: usize = 0x8010;
    pub const LATE_PAIR_B: usize = 0x99F0;
    pub const LUT_A: usize = 0x7790;
    pub const LUT_B: usize = 0x9170;
    pub const LAYER_ROOT: usize = 0x27B0;
    pub const TURBULENT_PASS: usize = 0x1CC0;
    pub const SAVED_3F: usize = 0x10DF0;
    pub const FOOTAGE_179: usize = 0xF060;
    pub const MOSAIC: usize = 0x1F80;
    pub const RAW_171: usize = 0x11C40;
}

/// Offsets in the LUT owner `L`.
pub(crate) mod l {
    pub const TARGET_A: usize = 0x9830;
    pub const TARGET_B: usize = 0x9848;
    pub const LAYER_TARGET: usize = 0x9868;
    pub const LAYER_RESULT: usize = 0x9888;
    pub const SELECTORS: usize = 0x98B8;
}

/// Layer set 2 of `064939E0` (`a3 + 0x8920`).
pub(crate) const LAYER_SET_2: usize = 0x8920;

// ---------------------------------------------------------------- title memory

/// Title memory as stock reads it: engine cells at `image + PE_SHIFT + va`, heap pointers as
/// stored. Unit tests use a sparse fake.
pub(crate) trait Title {
    fn image(&self) -> usize;
    fn read(&self, addr: usize, out: &mut [u8]) -> Result<()>;
    fn write(&mut self, addr: usize, bytes: &[u8]) -> Result<()>;
}

fn cell_addr(t: &dyn Title, va: u32) -> usize {
    t.image() + rec_postfx::PE_SHIFT + va as usize
}

fn bytes<const N: usize>(t: &dyn Title, addr: usize) -> Result<[u8; N]> {
    let mut out = [0u8; N];
    t.read(addr, &mut out)?;
    Ok(out)
}
fn u8_at(t: &dyn Title, addr: usize) -> Result<u8> {
    Ok(bytes::<1>(t, addr)?[0])
}
fn u16_at(t: &dyn Title, addr: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(bytes(t, addr)?))
}
fn u32_at(t: &dyn Title, addr: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(t, addr)?))
}
fn i32_at(t: &dyn Title, addr: usize) -> Result<i32> {
    Ok(i32::from_le_bytes(bytes(t, addr)?))
}
fn f32_at(t: &dyn Title, addr: usize) -> Result<f32> {
    Ok(f32::from_le_bytes(bytes(t, addr)?))
}
fn u64_at(t: &dyn Title, addr: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(bytes(t, addr)?))
}
fn cell_u64(t: &dyn Title, va: u32) -> Result<u64> {
    u64_at(t, cell_addr(t, va))
}

/// The live mapped title image.
struct LiveTitle {
    image: usize,
}

impl Title for LiveTitle {
    fn image(&self) -> usize {
        self.image
    }
    fn read(&self, addr: usize, out: &mut [u8]) -> Result<()> {
        ensure!(addr >= 0x10000, "PO-25 title read through a null pointer ({addr:#x})");
        // SAFETY: an engine cell of the mapped image or a heap record stock reads at this site.
        unsafe { std::ptr::copy_nonoverlapping(addr as *const u8, out.as_mut_ptr(), out.len()) };
        Ok(())
    }
    fn write(&mut self, addr: usize, bytes: &[u8]) -> Result<()> {
        ensure!(addr >= 0x10000, "PO-25 title write through a null pointer ({addr:#x})");
        // SAFETY: a stock store of this row replayed on the title thread (cell or heap record).
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, bytes.len()) };
        Ok(())
    }
}

/// `V` (`03837ED4..03837EF6`: `movsxd`, `imul 0x11E50`, `lea [rcx+rax]`).
fn settings_row(t: &dyn Title) -> Result<usize> {
    let index = i32_at(t, cell_addr(t, cell::VIEW_INDEX))?;
    let offset = i64::from(index) * cell::VIEW_STRIDE as i64;
    Ok((cell_addr(t, cell::VIEW_ROWS) as i64 + offset) as usize)
}

// ---------------------------------------------------------------- stock gates

/// Late gate `K` (`0385313F..56`, `038536CC..704`): ordered `f32[V+1A10] > 0`, or
/// `byte[V+1BAC] != 0`, or a nonzero byte / positive signed count at `V+8010/8014` or `V+99F0/99F4`.
pub(crate) fn late_gate(t: &dyn Title, v: usize) -> Result<bool> {
    Ok(f32_at(t, v + v::LATE_F32)? > 0.0
        || u8_at(t, v + v::LATE_BYTE)? != 0
        || u8_at(t, v + v::LATE_PAIR_A)? != 0
        || i32_at(t, v + v::LATE_PAIR_A + 4)? > 0
        || u8_at(t, v + v::LATE_PAIR_B)? != 0
        || i32_at(t, v + v::LATE_PAIR_B + 4)? > 0)
}

/// The five 272 B blur layers at `V+EC0` (stock `cmp [r13+F64+i*110], kind; vucomiss
/// [r13+EC4+i*110], 0; ja`): some layer of `kind` with ordered strength `> 0`.
fn blur_kind_live(t: &dyn Title, v: usize, kind: u32) -> Result<bool> {
    for i in 0..5 {
        let layer = v + v::BLUR_LAYERS + i * v::BLUR_LAYER_STRIDE;
        if u32_at(t, layer + 0xA4)? == kind && f32_at(t, layer + 4)? > 0.0 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn blur_layers(t: &dyn Title, v: usize) -> Result<[BlurParams; 5]> {
    let mut out = [BlurParams::zeroed(); 5];
    for (i, layer) in out.iter_mut().enumerate() {
        t.read(v + v::BLUR_LAYERS + i * v::BLUR_LAYER_STRIDE, &mut layer.0)?;
    }
    Ok(out)
}

fn turbulent_record(t: &dyn Title, at: usize) -> Result<[u8; TURBULENT_RECORD]> {
    bytes(t, at)
}

/// The colour bank shape of rows 170/171 (`T = [BF0F2E0+8i]`, `U = [BF0F310+8i]`, mask half zero
/// at `03852F69..77` / `038530B6..C6`).
fn bank_shape(t: &dyn Title) -> Result<BankShape> {
    let mut colour = true;
    for i in 0..5u32 {
        colour &= cell_u64(t, cell::BANK_T + 8 * i)? != 0 && cell_u64(t, cell::BANK_U + 8 * i)? != 0;
    }
    Ok(BankShape { colour_complete: colour, mask_complete: false })
}

// ---------------------------------------------------------------- footage (06493D50) admission

/// What stock `06493D50` does for one call (AK sections 3.3 / 3.5).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Footage {
    /// `a4 == 0`, `a5 == 0` or `count == 0` (`06493D7B..D98`): returns 0, no work.
    Null,
    /// The one-layer identity shortcut (`06493DA3..DD6`, `06495534..565D`): no draw, returns
    /// the layer image `L[0x90]`.
    Identity(u64),
    /// GPU work: the up-front target prepare (`a6 != 0`, `06493EE9`) and/or the admitted layers.
    Work { upfront_prepare: bool, admitted: Vec<usize> },
}

impl Footage {
    /// GPU work stock records.
    pub fn records(&self) -> bool {
        matches!(self, Self::Work { upfront_prepare, admitted } if *upfront_prepare || !admitted.is_empty())
    }
}

const IDENTITY_KINDS: [u16; 7] = [2, 4, 8, 32, 64, 0x100, 0x200];

fn footage_identity(t: &dyn Title, set: usize) -> Result<Option<u64>> {
    if !IDENTITY_KINDS.contains(&u16_at(t, set + 0x704)?) {
        return Ok(None);
    }
    let f = |o: usize| f32_at(t, set + o);
    let all_eq = |offsets: &[usize], value: f32| -> Result<bool> {
        for &o in offsets {
            if f(o)? != value {
                return Ok(false);
            }
        }
        Ok(true)
    };
    let shape = all_eq(&[0x00, 0x04, 0x40, 0x44, 0x20], 0.0)?
        && all_eq(&[0x10, 0x14, 0x30, 0x34, 0x64, 0x70, 0x74, 0x78, 0x7C, 0xB0], 1.0)?
        && u8_at(t, set + 0x50)? == 0
        && u32_at(t, set + 0x8C)? <= 1
        && i32_at(t, set + 0xA8)? == -1
        && f(0xAC)? == 0.5;
    if !shape {
        return Ok(None);
    }
    let image = u64_at(t, set + 0x90)?;
    if image == 0 {
        return Ok(None);
    }
    let plane = u8_at(t, image as usize + 0x3E)? == 3 || u16_at(t, image as usize + 0x3C)? == 1;
    Ok(plane.then_some(image))
}

/// The bank frame image of a layer with a UI-video id (AK section 3.3 step 3); 0 = skip.
fn footage_video_frame(t: &dyn Title, id: u32) -> Result<u64> {
    for (count_cell, base_cell) in [(cell::VIDEO_A_COUNT, cell::VIDEO_A), (cell::VIDEO_B_COUNT, cell::VIDEO_B)] {
        let count = u32_at(t, cell_addr(t, count_cell))?;
        let base = cell_addr(t, base_cell);
        for k in 0..count as usize {
            let r = base + k * 0x90;
            if u32_at(t, r)? != id {
                continue;
            }
            let mut image = if u8_at(t, r + 0x75)? & 0xC != 0 { 0 } else { u64_at(t, r + 0x48)? };
            if image == 0 && (u8_at(t, r + 0x77)? as i8) < 0 {
                image = match u8_at(t, r + 0x78)? {
                    0 => cell_u64(t, cell::VIDEO_FALLBACK_0)?,
                    1 => cell_u64(t, cell::VIDEO_FALLBACK_1)?,
                    _ => 0,
                };
            }
            return Ok(image);
        }
    }
    Ok(0)
}

/// Per-layer admission of the `06493FDC` loop: skip when `0 >= opacity` (`vucomiss; jae`: NaN
/// passes), when no tint lane is `!(lane <= 0)` (`vcmpnleps`: NaN passes), when a UI-video id
/// finds no frame image, or when there is neither an id nor a layer image.
fn footage_layer_admitted(t: &dyn Title, layer: usize) -> Result<bool> {
    if 0.0 >= f32_at(t, layer + 0x64)? {
        return Ok(false);
    }
    let mut tint = false;
    for lane in 0..4 {
        tint |= !(f32_at(t, layer + 0x70 + 4 * lane)? <= 0.0);
    }
    if !tint {
        return Ok(false);
    }
    let id = u32_at(t, layer + 0x9C)?;
    Ok(if id != 0 { footage_video_frame(t, id)? != 0 } else { u64_at(t, layer + 0x90)? != 0 })
}

/// Stock `06493D50(owner, set, flag, a4 destination, a5 backdrop, a6, aux)` decision.
pub(crate) fn footage(t: &dyn Title, set: usize, a4: u64, a5: u64, upfront: bool) -> Result<Footage> {
    let count = i32_at(t, set + 0x700)?;
    if a5 == 0 || a4 == 0 || count == 0 {
        return Ok(Footage::Null);
    }
    if count == 1
        && let Some(image) = footage_identity(t, set)?
    {
        return Ok(Footage::Identity(image));
    }
    let mut admitted = Vec::new();
    for i in 0..count.max(0) as usize {
        if footage_layer_admitted(t, set + i * 0xE0)? {
            admitted.push(i);
        }
    }
    Ok(Footage::Work { upfront_prepare: upfront, admitted })
}

fn footage_refusal(seq: u16, site: u32, what: &str, outcome: &Footage) -> anyhow::Error {
    anyhow::anyhow!(
        "SelectedShaderUnavailable: PO-25 row {seq} postfx_footage 06493D50 at {site:08X} ({what}) has no native recorder \
         and its gate holds: {outcome:?} (448 B layer constants, IM pre-copy 06495670, PrepareSelectedRenderTargets(ctx,255,0,0) \
         on the destination when a6 is non-null; AO2 / AK section 3)"
    )
}

// ---------------------------------------------------------------- LUT selector (AO1 section 94)

/// The configuration index `06492830` selects for one call (`06492992..92CA9`,
/// `0649328C..32FE`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LutSelection {
    /// `u8[R+0x880]` (unmasked).
    pub t: u8,
    /// `i32[R+0x884]`.
    pub n: i32,
    /// First `k` in 1..=16 with `u32[R+0x80k] == 97ABD93F` and ordered `f32[R+0x80k+0x10] > 0`.
    pub special: Option<u8>,
    pub j: u32,
    /// `i = j + (target ? 10 + 9t : 0)`; the selector is `u8[L+98B8+i]`.
    pub index: u32,
    pub compute: bool,
}

pub(crate) const LUT_SPECIAL_HASH: u32 = 0x97AB_D93F;
/// Bytes of the layer record the selector reads.
pub(crate) const LUT_RECORD_SELECTOR_BYTES: usize = 0x888;

/// The AO1 section 94 rule: `j = 7` for a special entry, else `6` if `t == 0 && n <= 0`, else
/// `(n < 5 ? 0 : n < 9 ? 1 : 2) + 3 * flag`; `i = j + (target ? 10 + 9t : 0)`.
pub(crate) fn lut_selection(record: &[u8; LUT_RECORD_SELECTOR_BYTES], target: bool, flag: bool) -> LutSelection {
    let u32_at = |o: usize| u32::from_le_bytes(record[o..o + 4].try_into().expect("four bytes"));
    let t = record[0x880];
    let n = u32_at(0x884) as i32;
    let special = (1..=16u8).find(|&k| {
        let at = 0x80 * usize::from(k);
        u32_at(at) == LUT_SPECIAL_HASH && f32::from_bits(u32_at(at + 0x10)) > 0.0
    });
    let j = if special.is_some() {
        7
    } else if t == 0 && n <= 0 {
        6
    } else {
        (if n < 5 { 0 } else if n < 9 { 1 } else { 2 }) + 3 * u32::from(flag)
    };
    let index = j + if target { 10 + 9 * u32::from(t) } else { 0 };
    LutSelection { t, n, special, j, index, compute: target }
}

/// `029A0700` constructor rows (AO1 section 94 table): config index -> technique hash, stage.
pub(crate) fn lut_config(index: u32) -> Option<(u32, &'static str)> {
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

// ---------------------------------------------------------------- tuple parity

/// `P(S) = (D,E,F,A,B,C,0)` over a tuple model (the same rotation as `PostTuple::swap_triplets`).
pub(crate) fn publish_p<T>(tuple: &mut [Option<T>; 7]) {
    rec_postfx_ops::turbulent_rotate_tuple(tuple);
}

/// `cur(S) = G ?: A`.
pub(crate) fn current<T>(tuple: &[Option<T>; 7]) -> Option<&T> {
    tuple[6].as_ref().or(tuple[0].as_ref())
}

// ---------------------------------------------------------------- GPU side

/// Destination of a `062BADF0` noise draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NoiseDestination {
    /// Row 168: `W = [0BF0E1D0]`.
    Working,
    /// Row 174: `[L+9868]`.
    LutLayerTarget,
}

/// The native recordings the rows hand off (the live implementation records on the job's frame
/// recording; tests use a fake with a tuple model).
pub(crate) trait Po25Gpu {
    fn select_range(&mut self, range: u16) -> Result<()>;
    /// `062BADF0` after its gate held.
    fn noise_composite(&mut self, site: u32, record: &[u8; TURBULENT_RECORD], destination: NoiseDestination) -> Result<()>;
    /// Row 171 `062A1300` raw 0 on the local tuple `([CD4E250], 0, 0, [BF1A628], 0, 0, 0)`.
    fn blur_local_raw(&mut self, params: &BlurParams, bank: BankShape) -> Result<BlurOutcome>;
    /// Row 177 `012DE6D0` rel 29 `cur(S) -> D`.
    fn late_composite(&mut self, cfg: [u64; 2]) -> Result<()>;
    /// Row 178 `062BA480` after its gate held; `second` = `byte[V+1CF4] != 0` selects `[rsp+90]`.
    fn turbulent_pass(&mut self, record: &[u8; TURBULENT_RECORD], second: bool) -> Result<()>;
    /// Row 180 `062B0FD0` `view(cur(S)) -> D`.
    fn mosaic(&mut self, record: &[u8; 16]) -> Result<()>;
    /// `P` on the staging tuple.
    fn publish_p(&mut self);
}

// ---------------------------------------------------------------- the rows

/// Per-call state carried between the rows of one PO-25 segment.
#[derive(Clone, Debug, Default)]
pub(crate) struct Po25State {
    /// Row 167's return (row 169 `a3`).
    pub footage_167: u64,
    /// Row 168's `view(W)` on success (row 169 `a7`).
    pub noise_168: u64,
    /// Row 169's prepared layers (`rsp+14C0`).
    pub layers: Option<[BlurParams; 5]>,
    /// `[rsp+60]` (PO-12, `03841FF6` / `03842020`) when an owner publishes it.
    pub stack_60: Option<bool>,
}

fn row_name(seq: u16) -> &'static str {
    match seq {
        166 => "BuildRetailRegularContextConstantPayloads 02BDA8A0 (03852A20)",
        167 => "postfx_footage 06493D50 (03852B7E)",
        168 => "RecordTurbulentDisplaceComposite 062BADF0 (03852E35)",
        169 => "PrepareBlurFiltersPyramidLevels 062B3070 (03852F11)",
        170 => "RecordBlurFiltersPyramid 062B3420 mode 2 (03852F7F)",
        171 => "RecordBlurFiltersPass 062A1300 raw 0 (03853104)",
        172 => "RecordPostFxLutBake 06492830 x2 (03853183, 038531A4)",
        173 => "RecordPostFxCompositeLayers 064939E0 set 2 (038531C4)",
        174 => "RecordTurbulentDisplaceComposite 062BADF0 (038531DA)",
        175 => "RecordPostFxTonemapOverlay 062BB670 (038531F1)",
        176 => "RecordPostFxCompositeCompute 06495C20 (0385336F)",
        177 => "postfx PS_LateComposite rel 29 012DE6D0 (03853463)",
        178 => "RecordTurbulentDisplacePass 062BA480 (038534E4)",
        179 => "postfx_footage 06493D50 (03853532)",
        180 => "RecordMosaicPass 062B0FD0 (0385356D)",
        _ => "not a PO-25 row",
    }
}

fn no_work(seq: u16, key: u64, why: impl FnOnce() -> String) -> Result<bool> {
    sv_core::startup_guard_log::observe_once("PO-25 row records nothing", u64::from(seq) << 32 | (key & 0xFFFF_FFFF), || {
        format!("PO-25 row {seq} {}: {}", row_name(seq), why())
    });
    Ok(false)
}

/// One row of PO-25 in stock order. `Ok(true)` when it recorded GPU work.
pub(crate) fn record_row(seq: u16, t: &mut dyn Title, gpu: &mut dyn Po25Gpu, st: &mut Po25State) -> Result<bool> {
    let v = settings_row(t)?;
    match seq {
        166 => {
            gate_census(t, v)?;
            no_work(166, 0, || {
                "the 160 B (class-3 slot 0BF0D700, C153FE56) and 104 B (0BF0D702, 9A489633) ambient context publications \
                 have no native producer outside the stock 02BDAC15 shim and no native consumer inside PO-25 (rel 29 \
                 PS_LateComposite does not reflect them); a native consumer that reflects them refuses on its own binding"
                    .into()
            })
        }
        167 => {
            let count = i32_at(t, v + v::FOOTAGE_167 + 0x700)?;
            if !(count > 0 && blur_kind_live(t, v, 2)?) {
                st.footage_167 = 0;
                return no_work(167, u64::from(count > 0), || format!("gate false (count [V+E940] = {count}, kind-2 blur layer live = false)"));
            }
            let w = cell_u64(t, cell::WORKING)?;
            let f = cell_u64(t, cell::FOOTAGE_F)?;
            let outcome = footage(t, v + v::FOOTAGE_167, w, f, true)?;
            match outcome {
                Footage::Null => {
                    st.footage_167 = 0;
                    no_work(167, 1, || format!("06493D50 early return (W {w:#x}, F {f:#x}, count {count})"))
                }
                Footage::Identity(image) => {
                    st.footage_167 = image;
                    no_work(167, 2, || format!("06493D50 identity shortcut, returns layer image {image:#x}"))
                }
                other => Err(footage_refusal(167, 0x0385_2B7E, "F -> W, flag 1, upfront prepare of W", &other)),
            }
        }
        168 => {
            st.noise_168 = 0;
            let record = turbulent_record(t, v + v::TURBULENT_NOISE)?;
            if !(record[0x62] == 1 && blur_kind_live(t, v, 5)?) {
                return no_work(168, u64::from(record[0x62]), || format!("gate false (byte [V+1EE2] = {})", record[0x62]));
            }
            if !turbulent_composite_draws(&record) {
                return no_work(168, 0x100, || "062BADF0 inner gate false (no draw, returns 0)".into());
            }
            gpu.noise_composite(0x0385_2E35, &record, NoiseDestination::Working)?;
            let w = cell_u64(t, cell::WORKING)?;
            st.noise_168 = if w == 0 { 0 } else { u64_at(t, w as usize + 8)? };
            Ok(true)
        }
        169 => {
            let source = blur_layers(t, v)?;
            let kind3 = blur_kind_live(t, v, 3)?;
            let a4 = match (kind3, st.stack_60) {
                (false, _) | (true, Some(false)) => 0,
                (true, Some(true)) => {
                    let w = cell_u64(t, cell::WORKING)?;
                    if w == 0 { 0 } else { u64_at(t, w as usize + 8)? }
                }
                (true, None) => bail!(
                    "MissingPublication: PO-25 row 169 {}: a kind-3 blur layer is live and its view(W) argument is gated by \
                     [rsp+60] (PO-12 flag stored at 03841FF6 / 03842020), which no native owner publishes to the post frame",
                    row_name(169)
                ),
            };
            let args = PrepareArgs { a3: st.footage_167, a4, a5: 0, a6: 0, a7: st.noise_168 };
            st.layers = Some(rec_blur::prepare_levels(&source, args));
            no_work(169, a4.min(1) | st.footage_167.min(1) << 1 | st.noise_168.min(1) << 2, || {
                format!("CPU only: layers prepared with a3 {:#x}, a4 {a4:#x}, a7 {:#x}", st.footage_167, st.noise_168)
            })
        }
        170 => {
            let layers = st.layers.as_ref().context("PO-25 row 170 ran before row 169 prepared its layers")?;
            let live: Vec<(usize, u8)> =
                layers.iter().enumerate().filter(|(_, p)| p.strength() > 0.0).map(|(i, p)| (i, p.first())).collect();
            if live.is_empty() {
                return no_work(170, 0, || "no prepared layer has ordered strength > 0 (062B3487..34DE)".into());
            }
            bail!(
                "SelectedShaderUnavailable: PO-25 row 170 {}: live layers (raw index, byte +2 private-copy selector) {live:?}; \
                 rec_blur owns only 062A1300, not the 062B3420 mode-2 wrapper (private pair B3D1240/B3D1248 copy 48, HdrCopy \
                 49/50, direct raw calls on S with bank BF0F2E0/BF0F310)",
                row_name(170)
            )
        }
        171 => {
            let mode = u32_at(t, cell_addr(t, cell::FADE_MODE))?;
            let counter = u32_at(t, cell_addr(t, cell::FRAME_COUNTER))?;
            let mut fade = rec_blur::BlurFade {
                start: u32_at(t, cell_addr(t, cell::FADE_START))?,
                previous_mode: u32_at(t, cell_addr(t, cell::FADE_PREVIOUS))?,
                fade: f32_at(t, cell_addr(t, cell::FADE))?,
            };
            let value = fade.update(mode, counter);
            // Stock stores of 03852FAE / 03852FBA / 0385300A (unchanged cells keep their value).
            let (start_at, previous_at, fade_at) =
                (cell_addr(t, cell::FADE_START), cell_addr(t, cell::FADE_PREVIOUS), cell_addr(t, cell::FADE));
            t.write(start_at, &fade.start.to_le_bytes())?;
            t.write(previous_at, &fade.previous_mode.to_le_bytes())?;
            t.write(fade_at, &fade.fade.to_le_bytes())?;
            if !(value > 0.0) {
                return no_work(171, 0, || format!("G25 fade [BF0D460] = {value} <= 0 (03853024)"));
            }
            let mut params = BlurParams::zeroed();
            t.read(v + v::RAW_171, &mut params.0)?;
            params.set_strength(value * params.strength());
            let bank = bank_shape(t)?;
            match gpu.blur_local_raw(&params, bank)? {
                BlurOutcome::NoWork => no_work(171, 1, || format!("062A1300 selects no draw ({params:?}, fade {value})")),
                BlurOutcome::Drew { .. } => Ok(true),
            }
        }
        172 => {
            gpu.select_range(LATE_RANGE)?;
            if !late_gate(t, v)? {
                return no_work(172, 0, || "late gate K false".into());
            }
            let lut = cell_u64(t, cell::LUT_OWNER)? as usize;
            ensure!(lut != 0, "MissingPublication: PO-25 row 172: the postfx_lut owner [0D6FF3F0] is null under K (stock dereferences it)");
            let mut calls = Vec::new();
            for (site, record_at, target_at, flag) in
                [(0x0385_3183u32, v + v::LUT_A, l::TARGET_A, false), (0x0385_31A4, v + v::LUT_B, l::TARGET_B, true)]
            {
                let record = bytes::<LUT_RECORD_SELECTOR_BYTES>(t, record_at)?;
                let target = u64_at(t, lut + target_at)?;
                let sel = lut_selection(&record, target != 0, flag);
                let selector = u8_at(t, lut + l::SELECTORS + sel.index as usize)?;
                calls.push(format!(
                    "{site:08X}: target [L+{target_at:X}] = {target:#x} ({}), config {} {:?} (t {}, n {}, special {:?}, j {}), selector \
                     byte {selector}",
                    if sel.compute { "compute 5x5x33" } else { "raster rel 0, zero colour attachments" },
                    sel.index,
                    lut_config(sel.index).map(|c| c.1),
                    sel.t,
                    sel.n,
                    sel.special,
                    sel.j
                ));
            }
            bail!(
                "SelectedShaderUnavailable: PO-25 row 172 {} under K: {}; the 2704 B grading/layer record (06492830 rbp-AC0, \
                 Hex-Rays lines 177-706) has no transcription and the LUT targets [L+9830]/[L+9848] have no native 3D image owner",
                row_name(172),
                calls.join("; ")
            )
        }
        173 => {
            if !late_gate(t, v)? {
                return no_work(173, 0, || "late gate K false".into());
            }
            let set = v + v::LAYER_ROOT + LAYER_SET_2;
            let count = i32_at(t, set + 0x700)?;
            if count <= 0 {
                return no_work(173, 1, || format!("layer set 2 count {count} <= 0 (06493C42)"));
            }
            let lut = cell_u64(t, cell::LUT_OWNER)? as usize;
            ensure!(lut != 0, "MissingPublication: PO-25 row 173: the postfx_lut owner [0D6FF3F0] is null under K");
            let a4 = u64_at(t, lut + l::LAYER_TARGET)?;
            let f = cell_u64(t, cell::FOOTAGE_F)?;
            let result = match footage(t, set, a4, f, true)? {
                Footage::Null => 0,
                Footage::Identity(image) => image,
                other => return Err(footage_refusal(173, 0x0385_31C4, "F -> [L+9868], flag 1, upfront prepare", &other)),
            };
            // 06493C84 / 06493CD4: the return is stored at L+9888.
            t.write(lut + l::LAYER_RESULT, &result.to_le_bytes())?;
            no_work(173, 2 | result.min(1), || format!("06493D50 records nothing; [L+9888] = {result:#x}"))
        }
        174 => {
            if !late_gate(t, v)? {
                return no_work(174, 0, || "late gate K false".into());
            }
            let record = turbulent_record(t, v + v::TURBULENT_NOISE)?;
            if !turbulent_composite_draws(&record) {
                return no_work(174, 1, || "062BADF0 inner gate false".into());
            }
            gpu.noise_composite(0x0385_31DA, &record, NoiseDestination::LutLayerTarget)?;
            Ok(true)
        }
        175 => {
            if !late_gate(t, v)? {
                return no_work(175, 0, || "late gate K false".into());
            }
            no_work(175, 1, || {
                "CPU only: the 28 B tonemap overlay fields at rsp+590 feed only row 177's 1392 B publication, which has no \
                 native producer (062BB670 stores nothing into title memory)"
                    .into()
            })
        }
        176 => {
            if !late_gate(t, v)? {
                return no_work(176, 0, || "late gate K false".into());
            }
            no_work(176, 1, || {
                "access declarations, slot binds and the 276 B 94FEE02A upload only (no draw or dispatch); no PO-25 native \
                 consumer reads them (rel 29 does not reflect 94FEE02A / 3E728908), the postfx rel 0-11 consumers bind their \
                 own resources"
                    .into()
            })
        }
        177 => {
            if !late_gate(t, v)? {
                return no_work(177, 0, || "late gate K false".into());
            }
            gpu.late_composite([cell_u64(t, cell::LATE_CFG_A)?, cell_u64(t, cell::LATE_CFG_B)?])?;
            // 03853468: P after the draw.
            gpu.publish_p();
            Ok(true)
        }
        178 => {
            let saved = u8_at(t, v + v::SAVED_3F)?;
            if saved != 0 {
                return no_work(178, 0, || format!("[rsp+3F] = byte [V+10DF0] = {saved} != 0 (038534BD)"));
            }
            let record = turbulent_record(t, v + v::TURBULENT_PASS)?;
            if !turbulent_pass_draws(&record) {
                return no_work(178, 1, || "062BA480 inner gate false (no draw, no P)".into());
            }
            gpu.turbulent_pass(&record, record[0x34] != 0)?;
            // 062BAA8x: P on the drawing arm.
            gpu.publish_p();
            Ok(true)
        }
        179 => {
            let set = v + v::FOOTAGE_179;
            let count = i32_at(t, set + 0x700)?;
            if count <= 0 {
                return no_work(179, 0, || format!("count [V+F760] = {count} <= 0 (038534F1)"));
            }
            // a4 = cur(S) is a tuple field stock always passes; its null arm records nothing either.
            let f = cell_u64(t, cell::FOOTAGE_F)?;
            match footage(t, set, u64::MAX, f, false)? {
                outcome if outcome.records() => Err(footage_refusal(179, 0x0385_3532, "F -> cur(S), flag 0", &outcome)),
                outcome => no_work(179, 1, || format!("06493D50 records nothing ({outcome:?})")),
            }
        }
        180 => {
            let record = bytes::<16>(t, v + v::MOSAIC)?;
            if record[0] != 1 {
                return no_work(180, 0, || format!("byte [V+1F80] = {} != 1", record[0]));
            }
            gpu.mosaic(&record)?;
            // 03853572: P after the Mosaic.
            gpu.publish_p();
            Ok(true)
        }
        other => bail!("PO-25 has no row {other}"),
    }
}

/// Logs the stock gate inputs of every PO-25 row once per distinct value set (row 166, before
/// any refusal can stop the walk). Values the native frame does not carry are named.
fn gate_census(t: &dyn Title, v: usize) -> Result<()> {
    let k = late_gate(t, v)?;
    let noise = turbulent_record(t, v + v::TURBULENT_NOISE)?;
    let pass = turbulent_record(t, v + v::TURBULENT_PASS)?;
    let lut = cell_u64(t, cell::LUT_OWNER)? as usize;
    let targets = if lut == 0 { [0, 0] } else { [u64_at(t, lut + l::TARGET_A)?, u64_at(t, lut + l::TARGET_B)?] };
    let bits = [
        i32_at(t, v + v::FOOTAGE_167 + 0x700)? > 0 && blur_kind_live(t, v, 2)?,
        noise[0x62] == 1 && blur_kind_live(t, v, 5)? && turbulent_composite_draws(&noise),
        blur_kind_live(t, v, 3)?,
        f32_at(t, cell_addr(t, cell::FADE))? > 0.0,
        k,
        targets[0] != 0,
        targets[1] != 0,
        i32_at(t, v + v::LAYER_ROOT + LAYER_SET_2 + 0x700)? > 0,
        turbulent_composite_draws(&noise),
        u8_at(t, v + v::SAVED_3F)? == 0 && turbulent_pass_draws(&pass),
        i32_at(t, v + v::FOOTAGE_179 + 0x700)? > 0,
        u8_at(t, v + v::MOSAIC)? == 1,
    ];
    let key = bits.iter().enumerate().fold(0u64, |acc, (i, &b)| acc | u64::from(b) << i);
    sv_core::startup_guard_log::observe_once("PO-25 row gates", key, || {
        format!(
            "PO-25 gates: 167 footage {}, 168 noise {}, 169 kind-3 layer {} (needs [rsp+60]), 171 previous fade > 0 {}, K {}, \
             172 LUT targets [{:#x}, {:#x}], 173 set-2 count > 0 {}, 174 noise {}, 178 turbulent {}, 179 footage count > 0 {}, \
             180 mosaic {} (V {v:#x})",
            bits[0], bits[1], bits[2], bits[3], bits[4], targets[0], targets[1], bits[7], bits[8], bits[9], bits[10], bits[11]
        )
    });
    Ok(())
}

// ---------------------------------------------------------------- live GPU

struct LiveGpu<'a, 'b> {
    ctx: &'a mut JobCtx<'b>,
    frame: &'a mut PostFrame,
    image: usize,
}

fn staging_fields(frame: &PostFrame, what: &str) -> Result<(TargetRef, TargetRef)> {
    let s = frame.state.staging.as_ref().with_context(|| {
        format!("MissingPublication: {what}: the post staging tuple (outer rsp+280) has no native owner in the post frame")
    })?;
    let source = s.source().with_context(|| format!("{what}: cur(S)"))?.clone();
    let destination = s.d.clone().with_context(|| format!("MissingPublication: {what}: staging tuple D"))?;
    Ok((source, destination))
}

impl LiveGpu<'_, '_> {
    fn read_cell<T: Copy>(&self, va: usize) -> T {
        // SAFETY: a fixed .data/.bss cell of the mapped retail image.
        unsafe { ((self.image + rec_postfx::PE_SHIFT + va) as *const T).read_unaligned() }
    }
    fn black(&self, misses: &mut Vec<String>) -> Option<TargetRef> {
        // SAFETY: the mapped retail image.
        unsafe { live_env::attest_target(self.image, self.frame.frame.device_epoch, live_env::black_slot(), self.frame) }
            .and_then(|t| t.sampled("RetailDefaultBlackOpaque2dSlot").cloned())
            .map_err(|e| misses.push(format!("{e:#}")))
            .ok()
    }
    fn preset2_state(&self, destination: &TargetRef, misses: &mut Vec<String>) -> Option<rec_postfx::RasterStateFacts> {
        // SAFETY: the mapped retail image; colour mask all, clear-disabled depth, raster preset 2
        // (062B0DF0 Mosaic configurations / the TurbulentDisplace recipes).
        unsafe {
            rec_postfx::RasterStateFacts::resolve(
                self.image,
                rec_postfx::StockStateIds::configuration_preset2(self.image, rec_postfx_ops::cells::COLOR_MASK_ALL),
                None,
                destination,
            )
        }
        .map_err(|e| misses.push(format!("{e:#}")))
        .ok()
    }
}

const LOOKUP_MISSING: &str = "MissingPublication: RetailTurbulentDisplaceLegacyLookupBuffer 0CD28270 has no native buffer owner";

impl Po25Gpu for LiveGpu<'_, '_> {
    fn select_range(&mut self, range: u16) -> Result<()> {
        if self.ctx.current_range() != Some(range) {
            self.ctx.select_range(range)?;
        }
        Ok(())
    }

    fn noise_composite(&mut self, site: u32, record: &[u8; TURBULENT_RECORD], destination: NoiseDestination) -> Result<()> {
        let mut misses = Vec::new();
        let target = match destination {
            NoiseDestination::Working => {
                // SAFETY: the mapped retail image.
                unsafe { live_env::attest_target(self.image, self.frame.frame.device_epoch, live_env::WORKING_SLOT, self.frame) }
                    .and_then(|t| t.attachment("NestedDisplayFullSizeSlot BF0E1D0").cloned())
                    .map_err(|e| misses.push(format!("{e:#}")))
                    .ok()
            }
            NoiseDestination::LutLayerTarget => {
                misses.push("MissingPublication: [L+9868] (postfx_lut owner D6FF3F0 layer target) has no native TargetRef owner".into());
                None
            }
        };
        let state = target.as_ref().and_then(|t| self.preset2_state(t, &mut misses));
        let env = live_env::PostRecordEnv::new(self.image, self.frame).map_err(|e| misses.push(format!("{e:#}"))).ok();
        let second_depth_extent: i32 = self.read_cell(rec_postfx_ops::cells::SECOND_DEPTH_EXTENT);
        let ring = crate::native_mainview::job::services(self.ctx).map(|(_, ring)| ring);
        if ring.is_none() {
            misses.push("MissingPublication: the job context has no constant ring (ContextServices.ring)".into());
        }
        let (Some(target), Some(state), Some(mut env), Some(ring), true) = (target, state, env, ring, misses.is_empty()) else {
            // The recorder itself also refuses the unowned lookup buffer: name it with the rest.
            misses.push(LOOKUP_MISSING.into());
            bail!("PO-25 TurbulentDisplace noise at {site:08X} ({destination:?}): {}", misses.join("; "));
        };
        let prepared = env.prepare("TurbulentDisplace", ring, |penv| {
            // SAFETY: live env of this job's recording.
            unsafe {
                rec_postfx_ops::turbulent_displace_composite(
                    rec_postfx_ops::TurbulentCompositeCall { site, record, destination: &target, lookup: None, second_depth_extent },
                    state,
                    penv,
                )
            }
        })?;
        let prepared = prepared.context("TurbulentDisplace noise gate changed between the row and the recorder")?;
        env.record(prepared, self.frame).map(|_| ())
    }

    fn blur_local_raw(&mut self, params: &BlurParams, bank: BankShape) -> Result<BlurOutcome> {
        let bindings = &self.frame.state.inherited_blur_bindings;
        let (a, d) = (bindings.get(&cell::SAVED_COLOUR).cloned(), bindings.get(&cell::SCENE_SECOND).cloned());
        let mut misses = Vec::new();
        if a.is_none() {
            misses.push("[rsp+50] = [0CD4E250] (A) has no TargetRef publication".to_owned());
        }
        if d.is_none() {
            misses.push("[0BF1A628] (D) has no TargetRef publication".to_owned());
        }
        let mut tuple = PostTuple { a, d, ..PostTuple::default() };
        let call = RawCall {
            site: 0x0385_3104,
            raw: BlurRaw::General,
            tuple: &mut tuple,
            bank: Some(bank),
            params,
            cfg: CfgRoot::B3D14D8,
            // `frame.camera` carries no owner-published scheduler camera row (as PO-18 row 101).
            camera: None,
        };
        rec_blur::blur_ops()
            .raw_pass(self.ctx, self.frame, call)
            .map_err(|e| if misses.is_empty() { e } else { anyhow::anyhow!("PO-25 row 171 local tuple: {}; {e:#}", misses.join("; ")) })
    }

    fn late_composite(&mut self, cfg: [u64; 2]) -> Result<()> {
        let staging = staging_fields(self.frame, "PO-25 row 177").err().map(|e| format!("{e:#}"));
        bail!(
            "SelectedShaderUnavailable: PO-25 row 177 {} under K: the 96 B caller record (rsp+320) and the 1392 B frame record \
             (rsp+380; only its 175 and 038531F6..3366 lanes are mapped) have no native producer{}; configuration cells \
             [B3D1520] = {:#x}, [B3D1528] = {:#x} (chosen by the D wrapper format byte +13)",
            row_name(177),
            staging.map(|s| format!("; {s}")).unwrap_or_default(),
            cfg[0],
            cfg[1]
        )
    }

    fn turbulent_pass(&mut self, record: &[u8; TURBULENT_RECORD], second: bool) -> Result<()> {
        let site = 0x0385_34E4;
        let mut misses = Vec::new();
        let fields = staging_fields(self.frame, "PO-25 row 178").map_err(|e| misses.push(format!("{e:#}"))).ok();
        if second {
            misses.push(
                "MissingPublication: byte [V+1CF4] != 0 selects [rsp+90] (the saved 0646CA00 EntityMask result, 0384B7B6/7C2), \
                 which no native owner publishes"
                    .into(),
            );
        }
        let black = self.black(&mut misses);
        let state = fields.as_ref().and_then(|(_, d)| self.preset2_state(d, &mut misses));
        let env = live_env::PostRecordEnv::new(self.image, self.frame).map_err(|e| misses.push(format!("{e:#}"))).ok();
        let second_depth_extent: i32 = self.read_cell(rec_postfx_ops::cells::SECOND_DEPTH_EXTENT);
        let ring = crate::native_mainview::job::services(self.ctx).map(|(_, ring)| ring);
        if ring.is_none() {
            misses.push("MissingPublication: the job context has no constant ring (ContextServices.ring)".into());
        }
        let (Some((source, destination)), Some(black), Some(state), Some(mut env), Some(ring), true) =
            (fields, black, state, env, ring, misses.is_empty())
        else {
            misses.push(LOOKUP_MISSING.into());
            bail!("PO-25 row 178 TurbulentDisplace at {site:08X}: {}", misses.join("; "));
        };
        let prepared = env.prepare("TurbulentDisplace", ring, |penv| {
            // SAFETY: live env of this job's recording.
            unsafe {
                rec_postfx_ops::turbulent_displace_pass(
                    rec_postfx_ops::TurbulentPassCall {
                        site,
                        record,
                        source: &source,
                        destination: &destination,
                        second: None,
                        black: &black,
                        lookup: None,
                        second_depth_extent,
                    },
                    state,
                    penv,
                )
            }
        })?;
        let prepared = prepared.context("TurbulentDisplace gate changed between the row and the recorder")?;
        env.record(prepared, self.frame).map(|_| ())
    }

    fn mosaic(&mut self, record: &[u8; 16]) -> Result<()> {
        let site = 0x0385_356D;
        let mut misses = Vec::new();
        let fields = staging_fields(self.frame, "PO-25 row 180").map_err(|e| misses.push(format!("{e:#}"))).ok();
        let state = fields.as_ref().and_then(|(_, d)| self.preset2_state(d, &mut misses));
        let env = live_env::PostRecordEnv::new(self.image, self.frame).map_err(|e| misses.push(format!("{e:#}"))).ok();
        let ring = crate::native_mainview::job::services(self.ctx).map(|(_, ring)| ring);
        if ring.is_none() {
            misses.push("MissingPublication: the job context has no constant ring (ContextServices.ring)".into());
        }
        let (Some((source, destination)), Some(state), Some(mut env), Some(ring), true) = (fields, state, env, ring, misses.is_empty())
        else {
            bail!("PO-25 row 180 Mosaic at {site:08X}: {}", misses.join("; "));
        };
        let prepared = env.prepare("Mosaic", ring, |penv| {
            // SAFETY: live env of this job's recording.
            unsafe {
                rec_postfx_ops::mosaic_pass(rec_postfx_ops::MosaicCall { site, record, source: &source, destination: &destination }, state, penv)
            }
        })?;
        // PreparedPostfx::record reports a write of the selected output (note_output_write).
        env.record(prepared, self.frame).map(|_| ())
    }

    fn publish_p(&mut self) {
        if let Some(tuple) = self.frame.state.staging.as_mut() {
            tuple.swap_triplets();
        }
    }
}

// ---------------------------------------------------------------- site recorder

/// The PO-25 site recorder: rows 166-180 in tsv order, one state per chain call.
#[derive(Default)]
pub(crate) struct Po25Sites {
    state: Mutex<Option<((FrameKey, i32), Po25State)>>,
}

impl SiteRecorder for Po25Sites {
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        // The job's image, else the post chain's own recording scope (frame-thread entry).
        let image = crate::native_mainview::services::job_env()
            .map(|env| env.image)
            .ok()
            .or_else(|| sv_frame::recording_scope::current_native_recording().map(|scope| scope.image))
            .filter(|&image| image != 0)
            .with_context(|| format!("MissingPublication: PO-25 row {seq}: no title image (no native render job or post recording scope)"))?;
        let key = (frame.frame, frame.view);
        let mut guard = self.state.lock().map_err(|_| anyhow::anyhow!("PO-25 site state poisoned"))?;
        if seq == FIRST_SEQ || guard.as_ref().map(|(k, _)| *k) != Some(key) {
            *guard = Some((key, Po25State::default()));
        }
        let (_, st) = guard.as_mut().expect("set above");
        let mut title = LiveTitle { image };
        let mut gpu = LiveGpu { ctx, frame, image };
        record_row(seq, &mut title, &mut gpu, st)
    }
}

/// Registers rows 166-180 of PO-25 (before the first native chain run).
pub(crate) fn register_po25_sites() -> Result<()> {
    let seqs: Vec<u16> = (FIRST_SEQ..=LAST_SEQ).collect();
    chain::register_site(PO, &seqs, Arc::new(Po25Sites::default()))
}

#[cfg(test)]
#[path = "po25_tests.rs"]
mod tests;
