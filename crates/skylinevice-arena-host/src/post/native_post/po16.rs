//! AP1: the row sites of PO-16 (`03837D00` seq 90-98, ranges 152/156/157), brief
//! `docs/engine/boundary-coverage/batch-live1/AP-output-pass-sites.md` section AP1 over the call
//! map `AO1-po16-calls.md` (footage gate: `AK-postfx-composite-06493D50.md` sections 3.3-3.6).
//!
//! Every row evaluates its stock gate from title memory as the ELF does and logs the inputs once
//! per distinct value set. Rows whose stock work is CPU-only replay it; rows that would record
//! GPU work without a native owner return a named [`OutputRefusal`] (pass, seq, callee, call VA,
//! the gate that fired); a gate that is false returns `Ok(false)` (stock records nothing).
//!
//! | seq | stock call | native |
//! |---|---|---|
//! | 90 | `03847EDF PreparePostFxFrameConstants 064B0080(B, rsp+610)` | [`prepare_frame_constants`]: the 0x94-byte record into `PostFrame::cpu_records[03847EDF]` |
//! | 91 | `03847EF8 RecordPostFxTonemapOverlay 062BB670(BF0D820, rsp+5D0, B+1AA0)` | [`tonemap_overlay`]: the 64 B record into `cpu_records[03847EF8]`; the easing-image slot bind (`ctx+0x40` slot table) has no native slot table and is logged |
//! | 92 | `03847F8C` / `03847FC9 RecordPostFxPhaseComputePass 06479FE0` | `CameraGate` true: named refusal (profile-selected item programs unresolved, AO1 section 92); else `Ok(false)` |
//! | 93 | `0384814C 01FED3A0(O, 0)` | any embedded (`u8[E+0x188]`) or main (`u16[O+39196] && [O+40656]`) bake gate: named refusal; else the stock CPU stores (`CD260F8`, `O+39392`, `O+39393`) and `Ok(false)` |
//! | 94 | nine `RecordPostFxLutBake 06492830` calls | [`lut_selection`] (AO1 section 94) for all nine; compute arm (`T != 0`) and raster arm (`T == 0`) both refuse by name (stock records work on every call) |
//! | 95 | `03848289 RecordPostFxCompositeLayers 064939E0(O, 1, B+27B0, [BF0F200])` | a set whose layer draws ([`footage_layer_draws`]): named refusal; else the stock result stores `O+9878` / `O+9880` |
//! | 96 | `038482AB RecordTurbulentDisplaceComposite 062BADF0(B+1E10, [O+9858])` | [`rec_postfx_ops::turbulent_composite_draws`] true: named refusal (lookup buffer and `[O+9858]` have no native owner); else `Ok(false)` |
//! | 97 | `03848385 064B0080(B, rsp+D90)` | gate `u8[BF0D600]==1 && u8[B3CF8F8]==1 && u8[B3CF8F9]&1`: the 0x110-byte caller record into `cpu_records[03848385]` |
//! | 98 | `03848397 062BB670(BF0D820, rsp+E30, B+1AA0)` | same gate as 97: `cpu_records[03848397]` |
//!
//! `B = 0CD4E270 + 0x11E50 * i32[0E6B6FEC]` (`[rsp+18]`, held in `r13`/`r14` at these calls),
//! `O = [0D6FF3F0]`, `Weak = qword[0A3E9CC0] != 0` (selects the 92a/92b arm only).
#![allow(dead_code)]

use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use sv_frame::frame_graph::JobCtx;

use super::chain::{self, OutputRefusal, SiteRecorder};
use super::frame_contract::{CpuRecord, PostFrame};
use super::rec_postfx_ops::{self, TURBULENT_RECORD};
use crate::native_geometry::title_mem::{PE_BIAS, TitleMemory, tls};

pub(crate) const PO: &str = "PO-16";
pub(crate) const TITLE: &str = "PO-16 (tonemap overlay, LUT bakes, composite layers)";
/// The tsv rows this file owns (all rows of PO-16).
pub(crate) const ROWS: [u16; 9] = [90, 91, 92, 93, 94, 95, 96, 97, 98];

/// Title cells (original-ELF VAs).
pub(crate) mod cell {
    /// `PostFxFrameRecordingBank` base and stride; index `i32[0E6B6FEC]` (`03837ED4..EF6`).
    pub(crate) const BANK_BASE: u32 = 0x0CD4_E270;
    pub(crate) const BANK_STRIDE: i64 = 0x11E50;
    pub(crate) const BANK_INDEX: u32 = 0x0E6B_6FEC;
    /// `O`, the postfx receiver (`03848143 mov rdi, [0D6FF3F0]`).
    pub(crate) const RECEIVER: u32 = 0x0D6F_F3F0;
    /// Weak symbol probe selecting the 92a arm (`03847F4C`).
    pub(crate) const WEAK: u32 = 0x0A3E_9CC0;
    /// Camera rows (`03847F37`) and the per-thread scheduler index table (`03847F2C`).
    pub(crate) const CAMERA_ROWS: u32 = 0x0DCC_8350;
    pub(crate) const CAMERA_INDEX: u32 = 0x0E6B_6F90;
    /// `062BB670` a1: u16 texture slot, `+2` u8 HDR request.
    pub(crate) const TONEMAP_BINDINGS: u32 = 0x0BF0_D820;
    pub(crate) const HDR_OUTPUT_ENABLE: u32 = 0x0E7B_BBB4;
    pub(crate) const EASING_OWNER: u32 = 0x0D82_70F0;
    pub(crate) const IM_OPTIONAL_IMAGE: u32 = 0x0E76_9EE8;
    pub(crate) const PAPER_WHITE: u32 = 0x0B3D_2B48;
    pub(crate) const PAPER_WHITE_GUARD: u32 = 0x0B3D_2B50;
    pub(crate) const PAPER_WHITE_DIVISOR: u32 = 0x0CD2_6110;
    /// Range-157 gate (`038482D9..038482FA`).
    pub(crate) const RANGE157_A: u32 = 0x0BF0_D600;
    pub(crate) const RANGE157_B: u32 = 0x0B3C_F8F8;
    pub(crate) const RANGE157_C: u32 = 0x0B3C_F8F9;
    /// View cells whose `+8` backings the seq-97 caller copies (`0384832B..03848376`).
    pub(crate) const VIEW_F168: u32 = 0x0BF0_F168;
    pub(crate) const VIEW_3750: u32 = 0x0BF0_3750;
    pub(crate) const VIEW_F158: u32 = 0x0BF0_F158;
    /// Footage backdrop `[BF0F200]` (`03848275`).
    pub(crate) const FOOTAGE_BACKDROP: u32 = 0x0BF0_F200;
    /// Embedded LUT backing publication of `01FED3A0` (qword store into the xmmword).
    pub(crate) const LUT_BACKING: u32 = 0x0CD2_60F8;
    /// `RetailUiVideoFrameBankA/B` (count, records stride 0x90) and the fallback frames.
    pub(crate) const VIDEO_A_COUNT: u32 = 0x0BF1_4734;
    pub(crate) const VIDEO_A: u32 = 0x0BF1_4738;
    pub(crate) const VIDEO_B_COUNT: u32 = 0x0BF1_593C;
    pub(crate) const VIDEO_B: u32 = 0x0BF1_5940;
    pub(crate) const VIDEO_FALLBACK_0: u32 = 0x0BF1_89D0;
    pub(crate) const VIDEO_FALLBACK_1: u32 = 0x0BF1_89D8;
}

/// Stock call VAs (the `cpu_records` keys and the refusal names).
pub(crate) mod site {
    pub(crate) const CONSTANTS_152: u32 = 0x0384_7EDF;
    pub(crate) const TONEMAP_152: u32 = 0x0384_7EF8;
    pub(crate) const PHASE_WEAK: u32 = 0x0384_7F8C;
    pub(crate) const PHASE: u32 = 0x0384_7FC9;
    pub(crate) const LUT_BAKES: u32 = 0x0384_814C;
    pub(crate) const FOOTAGE: u32 = 0x0384_8289;
    pub(crate) const TURBULENT: u32 = 0x0384_82AB;
    pub(crate) const CONSTANTS_157: u32 = 0x0384_8385;
    pub(crate) const TONEMAP_157: u32 = 0x0384_8397;
}

// ---------------------------------------------------------------- stock literals (ELF)

/// `064B0080` literals (rip-relative loads, values read from the retail ELF; see the test).
mod lit {
    pub(super) const EXP_MASK: u32 = 0xFF; // 09C7A0C0
    pub(super) const EXP_BIAS: i32 = -127; // 09C7C99C
    pub(super) const MANT_MASK: u32 = 0x007F_FFFF; // 09C79E48
    pub(super) const ONE_BITS: u32 = 0x3F80_0000; // 09C7A2DC
    pub(super) const LOG_P0: f32 = f32::from_bits(0x3D74_552F); // 09C7AE88
    pub(super) const LOG_P1: f32 = f32::from_bits(0xBEEE_7397); // 09C7E01C
    pub(super) const LOG_P2: f32 = f32::from_bits(0x3FBD_96DD); // 09C7B0C4
    pub(super) const LOG_P3: f32 = f32::from_bits(0xC021_53F6); // 09C7A984
    pub(super) const LOG_P4: f32 = f32::from_bits(0x4038_D96C); // 09C7A988
    pub(super) const NEG_ONE: f32 = -1.0; // 09C7B0AC
    pub(super) const NEG_INF: f32 = f32::NEG_INFINITY; // 09C7A98C
    pub(super) const EXP_MAX: f32 = 129.0; // 09C7E4B0
    pub(super) const EXP_MIN: f32 = f32::from_bits(0xC2FD_FFFF); // 09C7A734
    pub(super) const NEG_HALF: f32 = -0.5; // 09C7BC04
    pub(super) const EXP_Q0: f32 = f32::from_bits(0x3C5D_BE69); // 09C7A738
    pub(super) const EXP_Q1: f32 = f32::from_bits(0x3D55_09F9); // 09C7BC38
    pub(super) const EXP_Q2: f32 = f32::from_bits(0x3E77_3CC5); // 09C7D2E4
    pub(super) const EXP_Q3: f32 = f32::from_bits(0x3F31_68B3); // 09C7AC3C
    pub(super) const EXP_Q4: f32 = f32::from_bits(0x3F80_0016); // 09C7D9B4
    pub(super) const TWO: f32 = 2.0; // 09C7B9A8
    pub(super) const ONE: f32 = 1.0; // 09C7A2DC
    /// `062BB670` literals.
    pub(super) const EPSILON: f32 = f32::from_bits(0x3727_C5AC); // 09C7DFFC
    pub(super) const DEG_TO_RAD: f32 = f32::from_bits(0x3C8E_FA35); // 09C7E294
    pub(super) const INV_255: f32 = f32::from_bits(0x3B80_8081); // 09C7CBC8
    pub(super) const PAPER_WHITE_SCALE: f32 = f32::from_bits(0x3DCC_CCCD); // 09C7D2C8
    /// `06495649` / `0649562D` identity literals.
    pub(super) const HALF: f32 = 0.5; // 09C7B784
}

// ---------------------------------------------------------------- SSE semantics

/// `minps/minss a, b`: `a < b ? a : b` (the second operand on NaN).
fn minps(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
/// `maxps/maxss a, b`: `a > b ? a : b` (the second operand on NaN).
fn maxps(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}
/// `cvtps2dq` under the default MXCSR (round to nearest even; the clamped inputs never overflow).
fn cvtps2dq(v: f32) -> i32 {
    let r = v.round_ties_even();
    if r.is_nan() || r >= 2_147_483_648.0 || r < -2_147_483_648.0 { i32::MIN } else { r as i32 }
}
/// `rcpps` of the host CPU: the stock body executes on the same x86 host, so the approximation
/// is the one stock gets.
fn rcpps(v: [f32; 4]) -> [f32; 4] {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_loadu_ps, _mm_rcp_ps, _mm_storeu_ps};
        let mut out = [0f32; 4];
        // SAFETY: SSE is baseline on x86_64; both pointers address four f32.
        unsafe { _mm_storeu_ps(out.as_mut_ptr(), _mm_rcp_ps(_mm_loadu_ps(v.as_ptr()))) };
        out
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        v.map(|x| 1.0 / x)
    }
}

fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn put_f32(out: &mut [u8], at: usize, v: f32) {
    out[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

// ---------------------------------------------------------------- 064B0080

/// Bytes of the `064B0080` input the body reads (`+0x44`, `+0x310..+0x3B4`).
pub(crate) const CONSTANTS_INPUT: usize = 0x3B4;
/// The output footprint (`064B0080..064B05D2` stores through `+0x90` inclusive).
pub(crate) const CONSTANTS_RECORD: usize = 0x94;

/// `log2` approximation lanes (`064B00F3..064B013A`): exponent + polynomial of the mantissa.
fn log2_lanes(bits: [u32; 4]) -> [f32; 4] {
    bits.map(|x| {
        let e = (((x >> 23) & lit::EXP_MASK) as i32).wrapping_add(lit::EXP_BIAS) as f32;
        let m = f32::from_bits((x & lit::MANT_MASK) | lit::ONE_BITS);
        let mut p = lit::LOG_P0;
        for c in [lit::LOG_P1, lit::LOG_P2, lit::LOG_P3, lit::LOG_P4] {
            p = m.mul_add(p, c);
        }
        p.mul_add(m + lit::NEG_ONE, e)
    })
}

/// One `pow(x, s) * scale` group of `064B0080`: `exp2(clamp(s * log2(x)))` (`x == 0` -> `-inf`
/// before the scale), the integer part as an exponent times `scale`, the fraction through the
/// `exp2` polynomial. Returns `(scale * 2^i, poly(f))` per lane (the caller multiplies).
fn pow_lanes(bits: [u32; 4], s: f32, scale: f32) -> [(f32, f32); 4] {
    let lg = log2_lanes(bits);
    std::array::from_fn(|i| {
        let x = f32::from_bits(bits[i]);
        let a = if x == 0.0 { lit::NEG_INF } else { lg[i] };
        let a = maxps(minps(a * s, lit::EXP_MAX), lit::EXP_MIN);
        let n = cvtps2dq(lit::NEG_HALF + a);
        let f = a - n as f32;
        let pow = f32::from_bits((n << 23).wrapping_add(lit::ONE_BITS as i32) as u32);
        let mut q = lit::EXP_Q0;
        for c in [lit::EXP_Q1, lit::EXP_Q2, lit::EXP_Q3, lit::EXP_Q4] {
            q = f.mul_add(q, c);
        }
        (scale * pow, q)
    })
}

fn vec4_bits(input: &[u8], at: usize) -> [u32; 4] {
    std::array::from_fn(|i| u32_at(input, at + 4 * i))
}

/// `PreparePostFxFrameConstants 064B0080(input, out)`: the 0x94-byte record, lane for lane
/// (FMA where the body uses `vfmadd`/`vfnmadd`, SSE min/max/convert semantics):
///
/// | out | value |
/// |---|---|
/// | 0x00..0x0C | `pow(in[310+4k], in[44]) * in[340]` (k = 0..2) |
/// | 0x0C | `1 - 2 * in[31C]` |
/// | 0x10..0x1C | `in[344] * in[320+4k]` |
/// | 0x1C | `in[32C]` |
/// | 0x20..0x2C | `pow(in[330+4k], in[44]) * in[348]` |
/// | 0x2C | `1 - 2 * in[33C]` |
/// | 0x30, 0x34 | `1 / (1 - in[32C])`, `1 / in[32C]` |
/// | 0x38, 0x3C, 0x40 | `in[350]`, `in[354]`, `in[358]` |
/// | 0x44..0x50 | `pow(in[360+4k], in[44]) * in[390]` |
/// | 0x50 | `1 - 2 * in[36C]` |
/// | 0x54..0x60 | `in[394] * in[370+4k]` |
/// | 0x60 | `in[37C]` |
/// | 0x64..0x70 | `pow(in[380+4k], in[44]) * in[398]` |
/// | 0x70 | `1 - 2 * in[38C]` |
/// | 0x74, 0x78 | `1 / (1 - in[37C])`, `1 / in[37C]` |
/// | 0x7C, 0x80, 0x84 | `in[3A0]`, `in[3A4]`, `in[3A8]` |
/// | 0x88, 0x8C, 0x90 | `in[34C]`, `in[39C]`, `in[3B0]` |
pub(crate) fn prepare_frame_constants(input: &[u8; CONSTANTS_INPUT]) -> [u8; CONSTANTS_RECORD] {
    let r = |at: usize| f32_at(input, at);
    let s = r(0x44);
    let mut out = [0u8; CONSTANTS_RECORD];
    // Four pow groups: (input vector, scale cell, output offset).
    for (src, scale, dst) in [(0x310, 0x340, 0x00), (0x330, 0x348, 0x20), (0x360, 0x390, 0x44), (0x380, 0x398, 0x64)] {
        let lanes = pow_lanes(vec4_bits(input, src), s, r(scale));
        for (k, (a, b)) in lanes.iter().take(3).enumerate() {
            put_f32(&mut out, dst + 4 * k, a * b);
        }
    }
    let one_minus_two = |at: usize| (-lit::TWO).mul_add(r(at), lit::ONE);
    put_f32(&mut out, 0x0C, one_minus_two(0x31C));
    put_f32(&mut out, 0x2C, one_minus_two(0x33C));
    put_f32(&mut out, 0x50, one_minus_two(0x36C));
    put_f32(&mut out, 0x70, one_minus_two(0x38C));
    for k in 0..3 {
        put_f32(&mut out, 0x10 + 4 * k, r(0x344) * r(0x320 + 4 * k));
        put_f32(&mut out, 0x54 + 4 * k, r(0x394) * r(0x370 + 4 * k));
    }
    put_f32(&mut out, 0x1C, r(0x32C));
    put_f32(&mut out, 0x60, r(0x37C));
    for (c, dst) in [(0x32C, 0x30), (0x37C, 0x74)] {
        put_f32(&mut out, dst, lit::ONE / (lit::ONE - r(c)));
        put_f32(&mut out, dst + 4, lit::ONE / r(c));
    }
    for (src, dst) in [
        (0x350, 0x38),
        (0x354, 0x3C),
        (0x358, 0x40),
        (0x3A0, 0x7C),
        (0x3A4, 0x80),
        (0x3A8, 0x84),
        (0x34C, 0x88),
        (0x39C, 0x8C),
        (0x3B0, 0x90),
    ] {
        out[dst..dst + 4].copy_from_slice(&input[src..src + 4]);
    }
    out
}

// ---------------------------------------------------------------- 062BB670

/// Bytes of the `062BB670` input record the body reads (`+0x00..+0x38`).
pub(crate) const TONEMAP_INPUT: usize = 0x38;
pub(crate) const TONEMAP_RECORD: usize = 0x40;

/// HDR scale of `062BB670` lane `0x38` (`062BB78E..062BB7BB`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PaperWhite {
    /// `u8[BF0D822] != 1 || u8[E7BBBB4] != 1`: the lane is `0.0`.
    Off,
    /// The guard `B3D2B50` is set: `f32[B3D2B48] * 0.1 / f32[CD26110]`.
    Ready { paper_white: f32, divisor: f32 },
    /// The guard is clear: stock runs `BuildHdrPaperWhiteConstants 062BB920` under
    /// `__cxa_guard_acquire` first (no native port).
    Uninitialized,
}

/// `RecordPostFxTonemapOverlay 062BB670` CPU fill: the 64 B record (`sincosf` of the host libm
/// for `sincosf` at `062BB6D1`; `rcpps` of the host CPU). Returns the bytes and whether lane
/// `0x38` is unresolved ([`PaperWhite::Uninitialized`]).
///
/// | out | value |
/// |---|---|
/// | 0x00, 0x04 | `in[0]`, `in[4]` |
/// | 0x08, 0x0C | `2 * rcp1(max(in[20+4k], 1e-5))` (one Newton step on `rcpps`) |
/// | 0x10..0x1C | `u8 in[34+k] * (1/255)` |
/// | 0x1C | `in[30]` |
/// | 0x20..0x2C | `cos, -sin, sin, cos` of `in[1C] * pi/180` |
/// | 0x30 | `w = max(min(in[10], in[14]), 1e-5)^2` |
/// | 0x34 | `d = max(fma(in[14], in[14], -w), 1e-5)` |
/// | 0x38 | [`PaperWhite`] |
/// | 0x3C | `1 / d` |
pub(crate) fn tonemap_overlay(input: &[u8; TONEMAP_INPUT], hdr: PaperWhite) -> ([u8; TONEMAP_RECORD], bool) {
    let r = |at: usize| f32_at(input, at);
    let w = maxps(minps(r(0x10), r(0x14)), lit::EPSILON);
    let w = w * w;
    let d = maxps(r(0x14).mul_add(r(0x14), -w), lit::EPSILON);
    let (sin, cos) = (r(0x1C) * lit::DEG_TO_RAD).sin_cos();
    let clamped: [f32; 4] = std::array::from_fn(|k| maxps(r(0x20 + 4 * k), lit::EPSILON));
    let approx = rcpps(clamped);
    let refined: [f32; 4] = std::array::from_fn(|k| {
        let e = approx[k].mul_add(clamped[k], -lit::ONE);
        let x = (-e).mul_add(approx[k], approx[k]);
        x + x
    });
    let mut out = [0u8; TONEMAP_RECORD];
    out[0..8].copy_from_slice(&input[0..8]);
    put_f32(&mut out, 0x08, refined[0]);
    put_f32(&mut out, 0x0C, refined[1]);
    for k in 0..3 {
        put_f32(&mut out, 0x10 + 4 * k, input[0x34 + k] as i32 as f32 * lit::INV_255);
    }
    put_f32(&mut out, 0x1C, r(0x30));
    put_f32(&mut out, 0x20, cos);
    put_f32(&mut out, 0x24, -sin);
    put_f32(&mut out, 0x28, sin);
    put_f32(&mut out, 0x2C, cos);
    put_f32(&mut out, 0x30, w);
    put_f32(&mut out, 0x34, d);
    let (lane, unresolved) = match hdr {
        PaperWhite::Off => (0.0, false),
        PaperWhite::Ready { paper_white, divisor } => (paper_white * lit::PAPER_WHITE_SCALE / divisor, false),
        PaperWhite::Uninitialized => (0.0, true),
    };
    put_f32(&mut out, 0x38, lane);
    put_f32(&mut out, 0x3C, lit::ONE / d);
    (out, unresolved)
}

// ---------------------------------------------------------------- 06492830 selector (AO1 section 94)

/// The special-layer marker (`06492992..06492CA9`).
pub(crate) const LUT_SPECIAL_LAYER: u32 = 0x97AB_D93F;

/// Configuration index of `RecordPostFxLutBake` (AO1 section 94): `special` -> 7; `t == 0 &&
/// n <= 0` -> 6; else `n < 5 ? 0 : n < 9 ? 1 : 2` (`+3` for the `S1` call); plus `10 + 9t` when
/// the call has a target `T`. Shared with PO-25's LUT rows (AP2).
pub(crate) fn lut_config_index(t: u8, n: i32, special: bool, s1: bool, target: bool) -> usize {
    let j = if special {
        7
    } else if t == 0 && n <= 0 {
        6
    } else {
        (if n < 5 { 0 } else if n < 9 { 1 } else { 2 }) + if s1 { 3 } else { 0 }
    };
    j + if target { 10 + 9 * t as usize } else { 0 }
}

/// The `029A0700` constructor recipe at configuration index `i` (AO1 section 94 table):
/// `(technique hash, stage)`; `None` for indices without an explicit constructor store.
pub(crate) fn lut_config_stage(i: usize) -> Option<(u32, &'static str)> {
    Some(match i {
        0 => (0xE311_681D, "Blend4Layers PS1921"),
        1 => (0xB50B_CDAC, "Blend8Layers PS1922"),
        2 => (0xCCAD_68D7, "Blend16Layers PS1923"),
        3 => (0x2698_FA32, "Blend4WithTonalAdjustments PS1926"),
        4 => (0xF535_FADE, "Blend8WithTonalAdjustments PS1927"),
        5 => (0x86BD_D059, "Blend16WithTonalAdjustments PS1928"),
        6 => (0xC95F_4B21, "Identity PS1924"),
        7 => (0x71A5_7C47, "SingleColor PS1925"),
        10 => (0xD1B6_6146, "Blend4Compute CS949"),
        11 => (0x885D_330E, "Blend8Compute CS950"),
        12 => (0xB11E_6CA8, "Blend16Compute CS951"),
        13 => (0xFB63_F763, "Blend4WithTonalAdjustmentsCompute CS957"),
        14 => (0xF44E_35AF, "Blend8WithTonalAdjustmentsCompute CS958"),
        15 => (0xA64D_FD93, "Blend16WithTonalAdjustmentsCompute CS959"),
        16 => (0xA153_3E32, "IdentityCompute CS955"),
        17 => (0xE47B_A4F3, "SingleColorCompute CS956"),
        18 => (0xA665_7F3C, "BakeColorGradingAdjustmentsCompute CS960"),
        19 => (0xFA48_CC28, "Blend4WithBaseLayerCompute CS952"),
        20 => (0x20E8_9A31, "Blend8WithBaseLayerCompute CS953"),
        21 => (0xB5A1_E3F4, "Blend16WithBaseLayerCompute CS954"),
        _ => return None,
    })
}

/// One evaluated `06492830` call.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LutSelection {
    pub call: u32,
    pub layer: usize,
    pub target: u64,
    pub s1: bool,
    pub t: u8,
    pub n: i32,
    pub special: bool,
    pub config: usize,
    /// `u8[O+0x98B8+config]`, the mounted selector byte.
    pub selector: u8,
}

impl LutSelection {
    fn describe(&self) -> String {
        let stage = lut_config_stage(self.config).map_or("no constructor recipe".to_owned(), |(hash, name)| format!("{hash:08X} {name}"));
        format!(
            "{:08X} {} L={:#x} T={:#x} t={} n={} special={} -> config {} ({stage}) selector {}",
            self.call,
            if self.target != 0 { "compute" } else { "raster" },
            self.layer,
            self.target,
            self.t,
            self.n,
            self.special,
            self.config,
            self.selector
        )
    }
}

/// The selector of one `06492830(O, L, T, s1, 33)` call from title memory (AO1 section 94).
pub(crate) fn lut_selection(mem: &dyn TitleMemory, receiver: usize, layer: usize, target: u64, s1: bool, call: u32) -> Result<LutSelection> {
    let t = mem.u8_at(layer + 0x880)?;
    let n = mem.u32_at(layer + 0x884)? as i32;
    let mut special = false;
    for j in 1..=16usize {
        let entry = layer + 0x80 * j;
        // `cmp dword, 97ABD93F; jne` then `vucomiss f32[+0x10], 0; jbe` (NaN fails).
        if mem.u32_at(entry)? == LUT_SPECIAL_LAYER && mem.f32_at(entry + 0x10)? > 0.0 {
            special = true;
            break;
        }
    }
    let config = lut_config_index(t, n, special, s1, target != 0);
    let selector = mem.u8_at(receiver + 0x98B8 + config)?;
    Ok(LutSelection { call, layer, target, s1, t, n, special, config, selector })
}

/// The nine PO-16 calls: `(call VA, L offset from B, T offset from O, S1)` (`03848151..03848269`).
pub(crate) const LUT_CALLS: [(u32, usize, usize, bool); 9] = [
    (0x0384_8176, 0x3290, 0x97F0, false),
    (0x0384_8194, 0x3B30, 0x97F8, false),
    (0x0384_81B2, 0x43D0, 0x9800, false),
    (0x0384_81D0, 0x4C70, 0x9808, false),
    (0x0384_81EE, 0x5510, 0x9810, false),
    (0x0384_820C, 0x5DB0, 0x9818, false),
    (0x0384_822A, 0x6650, 0x9820, false),
    (0x0384_8248, 0x6EF0, 0x9828, false),
    (0x0384_8269, 0x88D0, 0x9840, true),
];

// ---------------------------------------------------------------- 064939E0 / 06493D50 gate

/// The outcomes of one `RecordPostFxComposite 06493D50` call of `064939E0` for PO-16.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FootageSet {
    /// `i32[set+0x700] <= 0`: `064939E0` does not call (no result store).
    NotCalled,
    /// Early return 0 (`06493D7B..06493D98`: null backdrop or destination).
    Early,
    /// AK 3.5 identity shortcut: no draw, returns the layer image.
    Identity(u64),
    /// The layer loop ran and no layer passed the gate: returns `[dest+8]` (`064954BE`). Stock
    /// selected the destination and ran `PrepareSelectedRenderTargets(ctx, 0xFF)` before the
    /// loop (`06493E73..06493F23`, the nonnull rect pointer).
    NoLayerDrawn(u64),
    /// Layer `index` draws (IM precursor `06495670` and the footage draw).
    Draws { index: usize },
}

impl FootageSet {
    /// The value `064939E0` stores into `O+0x9878+8k`, if it calls.
    pub(crate) fn result(self) -> Option<u64> {
        match self {
            Self::NotCalled | Self::Draws { .. } => None,
            Self::Early => Some(0),
            Self::Identity(v) | Self::NoLayerDrawn(v) => Some(v),
        }
    }
}

/// AK section 3.5 identity shortcut (`06495534..0649565D`) on layer 0 of a one-layer set whose
/// kind `u16[set+0x704]` is one of `2,4,8,32,64,0x100,0x200`: returns the layer image.
fn footage_identity(mem: &dyn TitleMemory, set: usize) -> Result<Option<u64>> {
    let kind = mem.u16_at(set + 0x704)? as u32;
    let listed = kind.wrapping_sub(2) <= 0x3E && (0x4000_0000_4000_0045u64 >> kind.wrapping_sub(2)) & 1 != 0;
    if !(listed || kind == 0x200 || kind == 0x100) {
        return Ok(None);
    }
    let f = |at: usize| mem.f32_at(set + at);
    let pair_eq = |at: usize, v: f32| -> Result<bool> { Ok(f(at)? == v && f(at + 4)? == v) };
    if !(pair_eq(0x00, 0.0)? && pair_eq(0x10, lit::ONE)? && pair_eq(0x30, lit::ONE)? && pair_eq(0x40, 0.0)?) {
        return Ok(None);
    }
    if f(0x20)? != 0.0 || mem.u8_at(set + 0x50)? != 0 || mem.u32_at(set + 0x8C)? > 1 || f(0x64)? != lit::ONE {
        return Ok(None);
    }
    for k in 0..4 {
        if f(0x70 + 4 * k)? != lit::ONE {
            return Ok(None);
        }
    }
    let image = mem.u64_at(set + 0x90)?;
    if image == 0 {
        return Ok(None);
    }
    let image_ok = mem.u8_at(image as usize + 0x3E)? == 3 || mem.u16_at(image as usize + 0x3C)? == 1;
    if !image_ok || mem.u32_at(set + 0xA8)? as i32 != -1 || f(0xAC)? != lit::HALF || f(0xB0)? != lit::ONE {
        return Ok(None);
    }
    Ok(Some(image))
}

/// AK section 3.3 per-layer gate of `06493D50` (`06493FE3..06494168`, `a3flag = 1`): whether
/// layer `l` reaches the IM precursor and the footage draw.
pub(crate) fn footage_layer_draws(mem: &dyn TitleMemory, l: usize) -> Result<bool> {
    // `vucomiss 0, f32[L+0x64]; jae skip`: an unordered strength does not skip.
    if 0.0 >= mem.f32_at(l + 0x64)? {
        return Ok(false);
    }
    // `vcmpnleps [L+0x70], 0; vtestps; je skip`: some lane not <= 0 (NaN counts).
    let mut tint = false;
    for k in 0..4 {
        tint |= !(mem.f32_at(l + 0x70 + 4 * k)? <= 0.0);
    }
    if !tint {
        return Ok(false);
    }
    let id = mem.u32_at(l + 0x9C)?;
    if id == 0 {
        return Ok(mem.u64_at(l + 0x90)? != 0);
    }
    let mut found = None;
    for (count, records) in [(cell::VIDEO_A_COUNT, cell::VIDEO_A), (cell::VIDEO_B_COUNT, cell::VIDEO_B)] {
        // `mov edi, dword; test rdi, rdi; ... dec rdi; jne`: an unsigned 32-bit count.
        let count = mem.u32_at(mem.global(count))? as usize;
        let base = mem.global(records);
        if let Some(i) = (0..count).find_map(|i| match mem.u32_at(base + 0x90 * i) {
            Ok(v) if v == id => Some(Ok(i)),
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        }) {
            found = Some(base + 0x90 * i?);
            break;
        }
    }
    let Some(r) = found else { return Ok(false) };
    let mut frame = if mem.u8_at(r + 0x75)? & 0xC != 0 { 0 } else { mem.u64_at(r + 0x48)? };
    if frame == 0 && (mem.u8_at(r + 0x77)? as i8) < 0 {
        frame = match mem.u8_at(r + 0x78)? {
            0 => mem.u64_at(mem.global(cell::VIDEO_FALLBACK_0))?,
            1 => mem.u64_at(mem.global(cell::VIDEO_FALLBACK_1))?,
            _ => return Ok(false),
        };
    }
    Ok(frame != 0)
}

/// One `06493D50(owner, set, 1, dest, backdrop, &rect, 0)` call as `064939E0` makes it.
pub(crate) fn footage_set(mem: &dyn TitleMemory, set: usize, destination: u64, backdrop: u64) -> Result<FootageSet> {
    let count = mem.u32_at(set + 0x700)? as i32;
    if count <= 0 {
        return Ok(FootageSet::NotCalled);
    }
    if backdrop == 0 || destination == 0 {
        return Ok(FootageSet::Early);
    }
    if count == 1
        && let Some(image) = footage_identity(mem, set)?
    {
        return Ok(FootageSet::Identity(image));
    }
    for index in 0..count as usize {
        if footage_layer_draws(mem, set + 0xE0 * index)? {
            return Ok(FootageSet::Draws { index });
        }
    }
    Ok(FootageSet::NoLayerDrawn(mem.u64_at(destination as usize + 8)?))
}

// ---------------------------------------------------------------- the rows

fn refusal(seq: u16, call: u32, callee: &str, gate: &str, why: impl std::fmt::Display) -> anyhow::Error {
    OutputRefusal { pass: PO, why: format!("{TITLE} row {seq} {callee} at {call:08X} ({gate}): {why}") }.into()
}

/// FNV-1a of the gate inputs (the `observe_once` key of one distinct value set).
fn key(values: &[u64]) -> u64 {
    values.iter().flat_map(|v| v.to_le_bytes()).fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3))
}

fn observe(site: &'static str, values: &[u64], line: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once(site, key(values), line);
}

fn read_array<const N: usize>(mem: &dyn TitleMemory, address: usize) -> Result<[u8; N]> {
    let mut out = [0u8; N];
    mem.read(address, &mut out)?;
    Ok(out)
}

/// `B` (`[rsp+18]`).
fn bank(mem: &dyn TitleMemory) -> Result<usize> {
    let index = mem.u32_at(mem.global(cell::BANK_INDEX))? as i32;
    Ok((mem.global(cell::BANK_BASE) as i64 + cell::BANK_STRIDE * i64::from(index)) as usize)
}

/// `O = [0D6FF3F0]`; stock dereferences it without a null test.
fn receiver(mem: &dyn TitleMemory, seq: u16) -> Result<usize> {
    let o = mem.global_ptr(cell::RECEIVER)?;
    ensure!(o != 0, "MissingPublication: PO-16 row {seq}: the postfx receiver [0D6FF3F0] is null (stock dereferences it)");
    Ok(o)
}

/// Range-157 gate (`038482D9..038482FA`): `u8[BF0D600]==1 && u8[B3CF8F8]==1 && u8[B3CF8F9]&1`.
fn range157(mem: &dyn TitleMemory, seq: u16) -> Result<bool> {
    let (a, b, c) = (
        mem.u8_at(mem.global(cell::RANGE157_A))?,
        mem.u8_at(mem.global(cell::RANGE157_B))?,
        mem.u8_at(mem.global(cell::RANGE157_C))?,
    );
    let on = a == 1 && b == 1 && c & 1 != 0;
    observe("PO-16 range-157 gate", &[u64::from(seq), u64::from(a), u64::from(b), u64::from(c)], || {
        format!("PO-16 row {seq}: u8[BF0D600]={a} u8[B3CF8F8]={b} u8[B3CF8F9]={c:#x} -> range-157 064B0080/062BB670 {}", if on { "run" } else { "skipped" })
    });
    Ok(on)
}

fn constants_row(mem: &dyn TitleMemory, frame: &mut PostFrame, seq: u16, call: u32) -> Result<()> {
    let b = bank(mem)?;
    let input: [u8; CONSTANTS_INPUT] = read_array(mem, b)?;
    let constants = prepare_frame_constants(&input);
    let mut record = CpuRecord::default();
    if call == site::CONSTANTS_157 {
        // `rsp+D90` caller record: `+0x90..+0xA0` zeroed (`03848314`) before the call, `+0xE4`
        // = 8 B of `B+0x14C`, `+0xF0..+0x110` the `+8` backings of W, [BF0F168], [BF03750],
        // [BF0F158] (`03848327..0384837D`).
        record.bytes = vec![0u8; 0x110];
        record.bytes[0xE4..0xEC].copy_from_slice(&read_array::<8>(mem, b + 0x14C)?);
        record.defined = vec![0..0xA0, 0xE4..0xEC];
        record.unresolved.push(
            "+0xF0: [W+8], W = [rsp+310] ?: [rsp+2E0] (the working tuple G ?: A): the native chain carries no guest view \
             record of W"
                .into(),
        );
        for (cell, at) in [(cell::VIEW_F168, 0xF8), (cell::VIEW_3750, 0x100), (cell::VIEW_F158, 0x108)] {
            let view = mem.global_ptr(cell)?;
            if view == 0 {
                record.unresolved.push(format!("+{at:#x}: [{cell:08X}] is null (stock reads [view+8] unguarded)"));
                continue;
            }
            let backing = mem.u64_at(view + 8)?;
            record.bytes[at..at + 8].copy_from_slice(&backing.to_le_bytes());
            record.defined.push(at..at + 8);
        }
    } else {
        record.bytes = vec![0u8; CONSTANTS_RECORD];
        record.defined = vec![0..CONSTANTS_RECORD];
    }
    record.bytes[..CONSTANTS_RECORD].copy_from_slice(&constants);
    observe("PO-16 frame constants", &[u64::from(call), key(&[u64::from_le_bytes(constants[..8].try_into()?)])], || {
        format!(
            "PO-16 row {seq}: PreparePostFxFrameConstants 064B0080 at {call:08X} filled the 0x94-byte record natively (bank {b:#x}); \
             kept in the post frame record for later passes{}",
            if record.unresolved.is_empty() { String::new() } else { format!("; unresolved: {}", record.unresolved.join("; ")) }
        )
    });
    frame.cpu_records.insert(call, record);
    Ok(())
}

fn tonemap_row(mem: &dyn TitleMemory, frame: &mut PostFrame, seq: u16, call: u32) -> Result<()> {
    let input_at = bank(mem)? + 0x1AA0;
    let input: [u8; TONEMAP_INPUT] = read_array(mem, input_at)?;
    let bindings = mem.global(cell::TONEMAP_BINDINGS);
    let (slot, hdr_request) = (mem.u16_at(bindings)?, mem.u8_at(bindings + 2)?);
    let hdr_enable = mem.u8_at(mem.global(cell::HDR_OUTPUT_ENABLE))?;
    let hdr = if hdr_request == 1 && hdr_enable == 1 {
        if mem.u8_at(mem.global(cell::PAPER_WHITE_GUARD))? == 0 {
            PaperWhite::Uninitialized
        } else {
            PaperWhite::Ready {
                paper_white: mem.f32_at(mem.global(cell::PAPER_WHITE))?,
                divisor: mem.f32_at(mem.global(cell::PAPER_WHITE_DIVISOR))?,
            }
        }
    } else {
        PaperWhite::Off
    };
    // Easing image `[[0D8270F0] + 0x208 + 8 * i32 in[0x18]]`, else `[E769EE8]`; bound handle
    // = `image+0x28`.
    let owner = mem.global_ptr(cell::EASING_OWNER)?;
    ensure!(owner != 0, "MissingPublication: PO-16 row {seq}: g_retailStartupEasingCurveOwner [0D8270F0] is null (stock reads it unguarded)");
    let index = i64::from(u32_at(&input, 0x18) as i32);
    let mut image = mem.u64_at((owner as i64 + 0x208 + 8 * index) as usize)?;
    if image == 0 {
        image = mem.global_ptr(cell::IM_OPTIONAL_IMAGE)? as u64;
    }
    ensure!(image != 0, "MissingPublication: PO-16 row {seq}: easing image {index} and RetailImOptionalContextImage are null");
    let handle = mem.u64_at(image as usize + 0x28)?;
    let (bytes, unresolved) = tonemap_overlay(&input, hdr);
    let mut record = CpuRecord { bytes: bytes.to_vec(), defined: vec![0..0x38, 0x3C..0x40], unresolved: Vec::new() };
    if unresolved {
        record.unresolved.push(
            "+0x38: the HDR paper-white guard B3D2B50 is clear; stock first runs BuildHdrPaperWhiteConstants 062BB920 under \
             __cxa_guard_acquire (stores B3D2B48), which has no native port"
                .into(),
        );
    } else {
        record.defined.push(0x38..0x3C);
    }
    observe("PO-16 tonemap overlay", &[u64::from(call), u64::from(slot), handle, u64::from(hdr_request), u64::from(hdr_enable), u64::from(unresolved)], || {
        format!(
            "PO-16 row {seq}: RecordPostFxTonemapOverlay 062BB670 at {call:08X} filled the 64 B record natively (input {input_at:#x}, \
             HDR {hdr:?}); easing image {index} -> {image:#x} handle {handle:#x} for slot u16[BF0D820]={slot}: stock binds it into \
             the renderer context's texture slot table only when the slot and handle are nonzero and the handle changed; the \
             native post owners bind by resource owner, so no slot store is replayed{}",
            if unresolved { "; lane +0x38 unresolved (paper-white guard clear)" } else { "" }
        )
    });
    frame.cpu_records.insert(call, record);
    Ok(())
}

/// `CameraGate` of seq 92 (`03847F0B..03847F46`).
fn camera_gate(mem: &dyn TitleMemory, guest_tls: Option<usize>, seq: u16) -> Result<(bool, u32, u8)> {
    let tls_base = guest_tls.with_context(|| {
        format!("MissingPublication: PO-16 row {seq}: no guest TLS on this thread (CameraGate reads u32[fs:0 - 0xF0])")
    })?;
    let flags = mem.u32_at(tls_base - tls::THREAD_FLAGS)?;
    let k = if flags & 0x26 != 0 { 0x5C } else { 0x58 };
    let index = mem.u32_at(mem.global(cell::CAMERA_INDEX) + k)? as i32;
    let byte = mem.u8_at((mem.global(cell::CAMERA_ROWS) as i64 + i64::from(index) + 0x25C1) as usize)?;
    Ok((byte == 1, flags, byte))
}

fn phase_row(mem: &dyn TitleMemory, guest_tls: Option<usize>, seq: u16) -> Result<bool> {
    let (on, flags, byte) = camera_gate(mem, guest_tls, seq)?;
    let weak = mem.global_ptr(cell::WEAK)? != 0;
    observe("PO-16 phase-list gate", &[u64::from(on), u64::from(flags & 0x26), u64::from(byte), u64::from(weak)], || {
        format!("PO-16 row 92: CameraGate camera byte +0x25C1 = {byte} (thread flags {flags:#x}), Weak {weak} -> phase lists {}", if on { "run" } else { "skipped" })
    });
    if !on {
        return Ok(false);
    }
    let call = if weak { site::PHASE_WEAK } else { site::PHASE };
    Err(refusal(
        seq,
        call,
        "RecordPostFxPhaseComputePass 06479FE0",
        &format!("CameraGate u8[camera+0x25C1]==1, {}", if weak { "92a Weak" } else { "92b !Weak" }),
        "the FPWeaponRedDot / FPWeaponRedDotMotionBlurMask phase-list lanes run profile-selected item programs whose \
         effects, passes and draw/dispatch mix are unresolved (AO1 section 92); no native owner",
    ))
}

fn lut_bake_row(mem: &mut dyn TitleMemory, seq: u16) -> Result<bool> {
    let o = receiver(mem, seq)?;
    let mut fired = Vec::new();
    for (offset, technique) in [(40232usize, "BakeHDRUIColorLUT 4725E341 CS948"), (39816, "BakeHDRColorLUT 87AC14BF CS947"), (39400, "BakeColorLUT 0747677E CS946")] {
        let gate = mem.u8_at(o + offset + 0x188)?;
        if gate != 0 {
            fired.push(format!(
                "embedded {technique} (E=O+{offset}, u8[E+0x188]={gate}): the 240 B record of 01FEE1D0 (rbp-0x120) is not \
                 transcribed and the writable LUT view [E+0x128] has no attested native owner"
            ));
        }
    }
    let main_slot = mem.u16_at(o + 39196)?;
    let main_alias = mem.u64_at(o + 40656)?;
    if main_slot != 0 && main_alias != 0 {
        fired.push(format!(
            "main LUT3DBakeColorGradingAdjustments A6657F3C CS960 (u16[O+39196]={main_slot}, [O+40656]={main_alias:#x}): the \
             2704 B (01FED6DA) and 124 B (01FED88A) records of 01FED3A0 are not transcribed and the 33^3 LUT alias O+40656 has \
             no attested native owner"
        ));
    }
    observe("PO-16 LUT bake gates", &[key(&fired.iter().map(|s| s.len() as u64).collect::<Vec<_>>()), u64::from(main_slot), main_alias], || {
        format!("PO-16 row 93: 01FED3A0 bake gates: {}", if fired.is_empty() { "none (no bake)".to_owned() } else { fired.join(" | ") })
    });
    if !fired.is_empty() {
        return Err(refusal(seq, site::LUT_BAKES, "01FED3A0 postfx_lut bakes", "bake gate", fired.join(" | ")));
    }
    // The stock CPU stores of 01FED3A0 on the no-bake path (01FED41A..01FED460, LABEL_68).
    if mem.u8_at(o + 39392)? == 0 {
        let embedded = mem.u64_at(o + 39688)?;
        let backing = if mem.u8_at(o + 39792)? == 1 && embedded != 0 { mem.u64_at(embedded as usize + 8)? } else { 0 };
        let at = mem.global(cell::LUT_BACKING);
        mem.put_u64(at, backing)?;
        mem.put_u8(o + 39392, 1)?;
    }
    mem.put_u8(o + 39393, 1)?;
    Ok(false)
}

fn lut_blend_row(mem: &dyn TitleMemory, seq: u16) -> Result<bool> {
    let o = receiver(mem, seq)?;
    let b = bank(mem)?;
    let mut selections = Vec::new();
    for (call, layer, target, s1) in LUT_CALLS {
        let t = mem.u64_at(o + target)?;
        selections.push(lut_selection(mem, o, b + layer, t, s1, call)?);
    }
    let lines: Vec<String> = selections.iter().map(LutSelection::describe).collect();
    observe(
        "PO-16 LUT blend selections",
        &selections.iter().map(|s| (s.config as u64) << 32 | u64::from(s.target != 0) << 8 | u64::from(s.selector)).collect::<Vec<_>>(),
        || format!("PO-16 row 94: RecordPostFxLutBake 06492830 x9: {}", lines.join(" | ")),
    );
    // Stock records GPU work on every call (no early return in 06492830): the compute arm
    // dispatches 5x5x33 at 06493827, the raster arm draws 3 at 0649356A.
    let why = selections
        .iter()
        .map(|s| {
            if s.target != 0 {
                format!(
                    "{}: compute arm needs the 2704 B record of 06492830 (rbp-0xAC0, Hex-Rays lines 177-706, not transcribed) \
                     and native owners of T [T+8] (postfx transient bank) and the 16 layer textures [L+0x88+0x80j]",
                    s.describe()
                )
            } else {
                format!("{}: raster arm (T null: zero colour attachments, null depth, draw 3) has no native owner", s.describe())
            }
        })
        .collect::<Vec<_>>();
    Err(refusal(seq, LUT_CALLS[0].0, "RecordPostFxLutBake 06492830", "reached unconditionally in range 156", why.join(" | ")))
}

fn footage_row(mem: &mut dyn TitleMemory, seq: u16) -> Result<bool> {
    let o = receiver(mem, seq)?;
    // `a3 = [rsp+C0] = B + 0x27B0` (`0383E81B..0383E822`); sets `a3+0x7B00`, `a3+0x8210`.
    let sets = bank(mem)? + 0x27B0;
    let backdrop = mem.global_ptr(cell::FOOTAGE_BACKDROP)? as u64;
    let mut outcomes = Vec::new();
    for (k, (set, destination, result)) in [(sets + 0x7B00, 0x9858usize, 0x9878usize), (sets + 0x8210, 0x9860, 0x9880)].into_iter().enumerate() {
        let dest = mem.u64_at(o + destination)?;
        outcomes.push((k, set, dest, result, footage_set(mem, set, dest, backdrop)?));
    }
    let summary = |o: &FootageSet| match *o {
        FootageSet::NotCalled => 0u64,
        FootageSet::Early => 1,
        FootageSet::Identity(_) => 2,
        FootageSet::NoLayerDrawn(_) => 3,
        FootageSet::Draws { index } => 4 + index as u64,
    };
    observe("PO-16 footage gate", &outcomes.iter().map(|(_, _, dest, _, o)| summary(o) << 1 | u64::from(*dest != 0)).chain([u64::from(backdrop != 0)]).collect::<Vec<_>>(), || {
        format!(
            "PO-16 row 95: RecordPostFxCompositeLayers 064939E0 backdrop [BF0F200]={backdrop:#x}: {}",
            outcomes.iter().map(|(k, set, dest, _, o)| format!("set {k} {set:#x} -> dest {dest:#x}: {o:?}")).collect::<Vec<_>>().join("; ")
        )
    });
    let drawn: Vec<String> = outcomes
        .iter()
        .filter_map(|(k, set, dest, _, o)| match o {
            FootageSet::Draws { index } => Some(format!(
                "set {k} ({set:#x}) layer {index} passes the AK 3.3 gate: RecordPostFxComposite 06493D50 (postfx_footage, \
                 448 B record) and its IM precursor 06495670 into dest {dest:#x} / backdrop {backdrop:#x} have no native owner"
            )),
            _ => None,
        })
        .collect();
    if !drawn.is_empty() {
        return Err(refusal(seq, site::FOOTAGE, "RecordPostFxCompositeLayers 064939E0", "layer set count > 0", drawn.join(" | ")));
    }
    // The result stores of 064939E0 (06493A8A / 06493B2E), in set order.
    for (k, _, dest, result, outcome) in outcomes {
        let Some(value) = outcome.result() else { continue };
        mem.put_u64(o + result, value)?;
        if matches!(outcome, FootageSet::NoLayerDrawn(_)) {
            observe("PO-16 footage up-front prepare", &[k as u64], || {
                format!(
                    "PO-16 row 95 set {k}: no layer passes the AK 3.3 gate; stock still selects dest {dest:#x} and runs \
                     PrepareSelectedRenderTargets 01989580(ctx, 0xFF) at 06493EE9 (pending legacy colour clears of the \
                     selected target) before the empty layer loop; not replayed natively (no draw), result {value:#x} stored"
                )
            });
        }
    }
    Ok(false)
}

fn turbulent_row(mem: &dyn TitleMemory, seq: u16) -> Result<bool> {
    let record: [u8; TURBULENT_RECORD] = read_array(mem, bank(mem)? + 0x1E10)?;
    let draws = rec_postfx_ops::turbulent_composite_draws(&record);
    let (a, b, c) = (f32_at(&record, 8), f32_at(&record, 0xC), f32_at(&record, 0x68));
    observe("PO-16 turbulent gate", &[u64::from(record[0x61]), u64::from(record[0x62]), u64::from(a.to_bits()), u64::from(b.to_bits()), u64::from(c.to_bits())], || {
        format!(
            "PO-16 row 96: 062BADF0 r=B+1E10: u8[+62]={} u8[+61]={:#x} f32[+8]={a} [+C]={b} [+68]={c} -> {}",
            record[0x62],
            record[0x61],
            if draws { "draws" } else { "no draw" }
        )
    });
    if !draws {
        return Ok(false);
    }
    let o = receiver(mem, seq)?;
    let destination = mem.u64_at(o + 0x9858)?;
    Err(refusal(
        seq,
        site::TURBULENT,
        "RecordTurbulentDisplaceComposite 062BADF0",
        "(u8[r+62]!=0 || u8[r+61]&1) && f32[r+8], [r+C], [r+68] > 0",
        format!(
            "TurbulentDisplace noise (selector [0CD28263], 80 B record) into [O+9858]={destination:#x}: \
             RetailTurbulentDisplaceLegacyLookupBuffer 0CD28270 has no native buffer owner (rec_postfx_ops refuses the same) \
             and the receiver-relative scratch [O+9858] has no TargetOwner attestation in live_env"
        ),
    ))
}

/// One PO-16 row over title memory (`guest_tls` = `fs:[0]` of the title thread).
pub(crate) fn record_row(mem: &mut dyn TitleMemory, guest_tls: Option<usize>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
    match seq {
        90 => constants_row(mem, frame, seq, site::CONSTANTS_152).map(|()| false),
        91 => tonemap_row(mem, frame, seq, site::TONEMAP_152).map(|()| false),
        92 => phase_row(mem, guest_tls, seq),
        93 => lut_bake_row(mem, seq),
        94 => lut_blend_row(mem, seq),
        95 => footage_row(mem, seq),
        96 => turbulent_row(mem, seq),
        97 => {
            if range157(mem, seq)? {
                constants_row(mem, frame, seq, site::CONSTANTS_157)?;
            }
            Ok(false)
        }
        98 => {
            if range157(mem, seq)? {
                tonemap_row(mem, frame, seq, site::TONEMAP_157)?;
            }
            Ok(false)
        }
        other => bail!("{PO} has no row {other}"),
    }
}

// ---------------------------------------------------------------- live site

/// The job's mapped title image (`JobEnv::image`, PE base; globals at `image + 0x10000 + va`).
struct JobImage {
    image: usize,
}

impl TitleMemory for JobImage {
    fn global(&self, va: u32) -> usize {
        self.image + PE_BIAS + va as usize
    }
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        ensure!(address >= 0x10000, "PO-16 title read at {address:#x}");
        // SAFETY: globals lie in the mapped image; pointers were loaded from title memory and are
        // read on the title thread running the native job, as the stock body reads them.
        unsafe { std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len()) };
        Ok(())
    }
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
        ensure!(address >= 0x10000, "PO-16 title write at {address:#x}");
        // SAFETY: as `read`; the stock body performs the same store at the same program point.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
        Ok(())
    }
}

/// The `SiteRecorder` of all nine rows.
pub(crate) struct Po16Sites;

impl SiteRecorder for Po16Sites {
    fn record_site(&self, _ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        let env = crate::native_mainview::services::job_env()
            .map_err(|error| refusal(seq, 0, "PO-16 site", "no native render job", format!("MissingPublication: {error:#}")))?;
        let mut mem = JobImage { image: env.image };
        record_row(&mut mem, (env.tls != 0).then_some(env.tls), frame, seq)
    }
}

/// Registers [`Po16Sites`] for every row of PO-16.
pub(crate) fn register_sites() -> Result<()> {
    chain::register_site(PO, &ROWS, Arc::new(Po16Sites))
}
