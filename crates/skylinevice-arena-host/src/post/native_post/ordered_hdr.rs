//! AI2: native owner of the in-game body of `CompositeRetailOrderedUiHdrOutput` 018E4F80
//! (contract `docs/engine/boundary-coverage/batch-live1/AH-ordered-ui-hdr-composite.md`,
//! corrections in `AK-postfx-composite-06493D50.md` and the AI2 handoff).
//!
//! The installer cuts the stock function at its body entry `LABEL_7` (`018E5003`, the
//! `ThirdFinishWeakCell` test), which stock reaches only when `g_retailActiveRenderCallbackRecord`
//! 0E6B7038 is empty and the scheduler once-guard block (`018E4FB6..4FFD`, kept stock) did not
//! skip the body. With the legacy context `TLS-0x28` absent the thunk calls
//! [`run_live`] and resumes at the stack-guard epilogue `018E612F` (`rbx` still holds the guard
//! slot, loaded at `018E4F94`). With a live context the original instruction replays.
//!
//! [`run`] walks the body in stock order (ELF VAs from the original disassembly):
//!
//! | step | stock | here |
//! |---|---|---|
//! | `018E5027` | `SwitchRetailLegacyCommandRange(ctx, 184)` | native ordered range B8 |
//! | `018E503D` | `MarkRetailOrderedUiRenderCallback 018E4CB0(&flags)` | stock CPU function called |
//! | `018E504F..50D3` | destination arm (HDR+transient: `0BF1A5B0`; else `RendererOutputColorTargetArray[sel]`), secondary source | arm decoded; the SDR destination is the primary-output lease (the stock array is null natively and is never read) |
//! | `018E5163..51C5` | `v16 == 0`: capture state machine (`BF0D65C`) with `v20`, `0647FD90` | [`capture_step`] ported; `0647FD90` refused by name when its client gate is armed |
//! | `018E50E1..5170` | zero the 96 B `v152` and 1392 B `v145` records, ping-pong `{v20, BF0E1D0}`, ctx saves | records zeroed; ctx saves/restores have no native state (absent context, symmetric) |
//! | `018E5536` | bit 0: `RecordPostFxComposite 06493D50` (`postfx_footage`, AK) when the layer set `B+F770` is active | named refusal (not ported, AK) |
//! | `018E5770`/`57D8` | bit 0: `PrepareBlurFiltersPyramidLevels` + `RecordBlurFiltersPyramid(v142, .., B3D14D8, 4)` | [`Gpu::blur_pyramid`] |
//! | `018E5815`/`587F` | bit 4: `RecordMosaicPass(B+1F90, cur, BF0E1D0)` + swap; secondary leg | [`Gpu::mosaic`]; secondary leg named refusal |
//! | `018E58EA` | `SwitchRetailLegacyCommandRange(ctx, 185)` | native ordered range B9 |
//! | `018E5913..5B3B` | bit 1: `RecordPostFxTonemapOverlay 062BB670`, the `v145+0x70..0xA0` float block, `012DE6D0` relative 29 + swap | `v145+0x70..0xA0` ported ([`pass29_record_lanes`]); `062BB670` is not CPU-only (binds the easing-curve image into the absent context, `062BB8xx`): the pass is a named refusal |
//! | `018E5BA2` | bit 2: `RecordTurbulentDisplacePass(v142, B+1D30, 0)` (rotates the tuple) | [`Gpu::turbulent`] when [`super::rec_postfx_ops::turbulent_pass_draws`] |
//! | `018E5BD9..5C3D` | bit 3: `0120ACB0(ctx, 15)`, `RecordPostFxComposite(.., B+10590, rect 0, cur)`, `FlushRenderPhaseFrameConstants` | named refusal (`0120ACB0` binds phase-15 frame constants into the context; the composite is `postfx_footage`) |
//! | `018E5C6E` | bit 5: `RecordPostFxFullscreenDrawWithConstants 062A8B60(C31D4A8, cur, B+2020)` | [`Gpu::freeze_frame`] when [`super::rec_postfx_ops::freeze_frame_draws`] |
//! | `018E5CA5..5D93` | capture state machine with `cur`, `0647FD90` | as the short path |
//! | `018E5DB0..5E60` | `cur != v20`: `012DE6D0` relative 25 `cur -> v20` | [`Gpu::postfx_pass`] into the primary lease (`note_output_write` by the recorder) |
//! | `018E5EE6`/`5F0E` | secondary copy | named refusal when reached |
//! | `018E612A` | `011EC030(ctx)`: rebind the selected output | logged by name (see [`REBIND_NOTE`]) |
//!
//! GPU steps run in order on the ping-pong ([`PingPong`]). The first refusal stops the primary
//! chain: later passes would sample a result that was not produced, so they are reported as
//! omitted (each with its own gate evaluated) and the tail copy is not recorded. CPU steps
//! (ranges, capture state machine, readback gate) always continue in stock order. Only the
//! capture callback request and an armed `0647FD90` client stop the title (stock would call
//! console-side code whose state the title then waits on).
#![allow(dead_code)]

use super::frame_contract::{PostFrame, TargetRef};
use super::live_env;
use super::rec_postfx;
use super::rec_postfx_ops::{self, FREEZE_FRAME_RECORD, FreezeFrameOwner, TURBULENT_RECORD};
use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicU32, Ordering};

/// Body entry `LABEL_7` (cut site) and the shared stack-guard epilogue it resumes at.
pub(crate) const BODY_ENTRY: u32 = 0x018E_5003;
pub(crate) const BODY_EXIT: u32 = 0x018E_612F;
/// `MarkRetailOrderedUiRenderCallback` and its first 16 bytes (ELF; RIP-relative operands are
/// unchanged in the PE image, which moves code and data by the same shift).
pub(crate) const MARK: u32 = 0x018E_4CB0;
pub(crate) const MARK_PROLOGUE: [u8; 16] =
    [0x48, 0x8b, 0x05, 0x91, 0x23, 0xdd, 0x0c, 0x48, 0x0b, 0x05, 0x7a, 0x23, 0xdd, 0x0c, 0x0f, 0x85];

/// Call sites of the body (ELF, from the original disassembly).
pub(crate) mod site {
    pub(crate) const RANGE_B8: u32 = 0x018E_5027;
    pub(crate) const MARK: u32 = 0x018E_503D;
    pub(crate) const FOOTAGE_A: u32 = 0x018E_5536;
    pub(crate) const PREPARE_PYRAMID: u32 = 0x018E_5770;
    pub(crate) const PYRAMID: u32 = 0x018E_57D8;
    pub(crate) const MOSAIC: u32 = 0x018E_5815;
    pub(crate) const MOSAIC_SECONDARY: u32 = 0x018E_587F;
    pub(crate) const RANGE_B9: u32 = 0x018E_58EA;
    pub(crate) const TONEMAP_OVERLAY: u32 = 0x018E_5913;
    pub(crate) const PASS_29: u32 = 0x018E_5B3B;
    pub(crate) const TURBULENT: u32 = 0x018E_5BA2;
    pub(crate) const PHASE_CONSTANTS_15: u32 = 0x018E_5BD9;
    pub(crate) const FOOTAGE_B: u32 = 0x018E_5C19;
    pub(crate) const FLUSH_FRAME_CONSTANTS: u32 = 0x018E_5C3D;
    pub(crate) const FREEZE_FRAME: u32 = 0x018E_5C6E;
    pub(crate) const CAPTURE_SHORT: u32 = 0x018E_523B;
    pub(crate) const CAPTURE: u32 = 0x018E_5D06;
    pub(crate) const READBACK_SHORT: u32 = 0x018E_51C0;
    pub(crate) const READBACK: u32 = 0x018E_5D93;
    pub(crate) const TAIL_COPY: u32 = 0x018E_5E60;
    pub(crate) const SECONDARY_COPY: u32 = 0x018E_5F0E;
    pub(crate) const REBIND: u32 = 0x018E_612A;
}

/// Title cells (ELF VAs).
pub(crate) mod cell {
    pub(crate) const ACTIVE_RENDER_CALLBACK_RECORD: u32 = 0x0E6B_7038; // two qwords, +0 / +0x10
    pub(crate) const THIRD_FINISH_WEAK_CELL: u32 = 0x0A3E_9CC0;
    /// `RetailRenderThreadBufferIndex` (`movsxd rbx, [0E6B6FEC]` at 018E502C).
    pub(crate) const BANK_INDEX: u32 = 0x0E6B_6FEC;
    pub(crate) const POST_BANK: u32 = 0x0CD4_E270;
    pub(crate) const SECONDARY_OUTPUT: u32 = 0x0E7B_BAAC;
    pub(crate) const HDR_OUTPUT: u32 = 0x0E7B_BBB4; // read as a dword at 018E5940
    pub(crate) const TRANSIENT_MODE: u32 = 0x0E38_4158;
    /// `v145+0x84` lane 0 source (`mov esi, [0D6FA0B8]` at 018E59A1).
    pub(crate) const PASS29_COUNT: u32 = 0x0D6F_A0B8;
    /// Capture state machine (`qword BF0D65C`: state dword, phase dword at +4).
    pub(crate) const CAPTURE_STATE: u32 = 0x0BF0_D65C;
    pub(crate) const CAPTURE_PHASE: u32 = 0x0BF0_D660;
    pub(crate) const CAPTURE_CALLBACK: u32 = 0x0BF0_D668;
    pub(crate) const CAPTURE_EPOCH: u32 = 0x0BF0_D690;
    pub(crate) const RENDERER_FRAME_EPOCH: u32 = 0x0E7B_B964;
    /// `0647FD90` client gate: both non-null arms it.
    pub(crate) const READBACK_CLIENT_A: u32 = 0x0BF0_D698;
    pub(crate) const READBACK_CLIENT_B: u32 = 0x0BF0_D6A8;
    /// `0647FD90` client state, phase and start epoch.
    pub(crate) const READBACK_STATE: u32 = 0x0BF0_D6B4;
    pub(crate) const READBACK_PHASE: u32 = 0x0BF0_D6B8;
    pub(crate) const READBACK_EPOCH: u32 = 0x0BF0_D6A0;
    /// `qword_C31D4A8`, the FreezeFrame owner of `062A8B60`.
    pub(crate) const FREEZE_FRAME_OWNER: u32 = 0x0C31_D4A8;
}

/// `UiCompositePostBank` record offsets (stride 73296, render-thread index).
pub(crate) mod bank {
    pub(crate) const STRIDE: usize = 73296;
    pub(crate) const CAPTURE_REQUEST: usize = 0x404;
    /// Effect strength floats (`+1414 + 272*i`) and their mode dwords (`+14B4 + 272*i`).
    pub(crate) const STRENGTH: usize = 0x1414;
    pub(crate) const MODE: usize = 0x14B4;
    pub(crate) const SLOT_STRIDE: usize = 272;
    pub(crate) const PASS29: usize = 0x1BC0; // +1BC0..+1BDC
    pub(crate) const TURBULENT: usize = 0x1D30; // 7472
    pub(crate) const MOSAIC: usize = 0x1F90; // 8080
    pub(crate) const FREEZE_FRAME: usize = 0x2020; // 8224
    /// Layer sets of `RecordPostFxComposite` (0x710 B, count at +0x700).
    pub(crate) const FOOTAGE_A: usize = 0xF770; // 63344
    pub(crate) const FOOTAGE_B: usize = 0x1_0590; // 66960
    pub(crate) const LAYER_COUNT: usize = 0x700;
}

/// ELF literals of the `v145+0x70..0xA0` block (bytes checked in the tests).
mod lit {
    pub const F_9C79E64: f32 = -4.0;
    pub const F_9C7B784: f32 = 0.5;
    pub const F_9C7C28C: u32 = 0x3D4C_CCCD; // 0.05
    pub const ONE: f32 = 1.0; // 09C7A2DC
    pub const F_9C7AEA0: u32 = 0x3CCC_CCCD; // 0.025
    pub const F_9C7C2A8: u32 = 0x3F7F_BE77; // 0.999
    pub const F_9C7E280: u32 = 0x3A83_126F; // 0.001
    pub const V_9AB6460: [f32; 4] = [0.0, 0.0, 1.0, 0.0];
    pub const V_9ABBD40: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
    pub const DEPTH_LANES_9ABEEE0: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
}

// ---------------------------------------------------------------- title and GPU interfaces

/// The title state the body reads and writes.
pub(crate) trait Title {
    fn byte(&self, va: u32) -> u8;
    fn dword(&self, va: u32) -> u32;
    fn qword(&self, va: u32) -> u64;
    /// A title pointer read (title pointers are host addresses); a null pointer reads 0.
    fn absolute_qword(&self, address: u64) -> u64;
    fn absolute_byte(&self, address: u64) -> u8;
    /// Bytes of the selected `UiCompositePostBank` record at `offset`.
    fn bank(&self, offset: usize, out: &mut [u8]);
    /// Atomic store (stock `xchg`) / plain store of a title dword.
    fn put_dword(&mut self, va: u32, value: u32);
    /// `018E4CB0(&flags)`: (`v16`, `v155`).
    fn mark(&mut self) -> Result<(bool, u8)>;
    fn switch_range(&mut self, range: u32) -> Result<()>;
}

fn bank_u8(t: &dyn Title, at: usize) -> u8 {
    let mut b = [0u8; 1];
    t.bank(at, &mut b);
    b[0]
}
fn bank_u32(t: &dyn Title, at: usize) -> u32 {
    let mut b = [0u8; 4];
    t.bank(at, &mut b);
    u32::from_le_bytes(b)
}
fn bank_f32(t: &dyn Title, at: usize) -> f32 {
    f32::from_bits(bank_u32(t, at))
}
fn bank_array<const N: usize>(t: &dyn Title, at: usize) -> [u8; N] {
    let mut b = [0u8; N];
    t.bank(at, &mut b);
    b
}

/// One of the two full-size images of the ping-pong (`v142[0]` / `v143[0]`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    /// `v20`: the selected output, natively the primary-output lease.
    Primary,
    /// `qword_BF0E1D0` (`NestedDisplayFullSizeSlot`), the working image.
    Working,
}

/// `{v142, v143, v144}`: `cur = v144 ? v144 : v142[0]` (`v144` is only ever zero here),
/// `free = v143[0]`. Every full pass reads `cur`, writes `free` and swaps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PingPong {
    pub cur: Slot,
    pub free: Slot,
}

impl PingPong {
    pub(crate) fn start() -> Self {
        Self { cur: Slot::Primary, free: Slot::Working }
    }
    /// `018E5822..5853` / `018E5B40..5B80`, and the tuple rotation of `062BA480`.
    pub(crate) fn swap(&mut self) {
        std::mem::swap(&mut self.cur, &mut self.free);
    }
}

/// `012DE6D0` arguments of one pass of this body.
#[derive(Clone, Debug)]
pub(crate) struct PassCall {
    pub site: u32,
    pub relative: u8,
    pub source: Slot,
    pub destination: Slot,
    /// `v145` (1392 B) and `v152` (96 B) as they are before the call.
    pub record: Box<[u8; 1392]>,
    pub constants: [u8; 96],
}

/// The GPU recorders of the body. Each records one stock call or refuses by name; a refusal
/// records nothing.
pub(crate) trait Gpu {
    /// `v20 != 0` natively: the primary-output lease of this frame exists.
    fn destination_present(&self) -> bool;
    fn blur_pyramid(&mut self, site: u32, source: Slot) -> Result<()>;
    fn mosaic(&mut self, site: u32, record: &[u8; 16], source: Slot, destination: Slot) -> Result<()>;
    /// Records `012DE6D0`; returns `v152` after the call (`postfx_constants`).
    fn postfx_pass(&mut self, call: PassCall) -> Result<[u8; 96]>;
    fn turbulent(&mut self, site: u32, record: &[u8; TURBULENT_RECORD], source: Slot, destination: Slot) -> Result<()>;
    fn freeze_frame(&mut self, site: u32, record: &[u8; FREEZE_FRAME_RECORD], destination: Slot) -> Result<()>;
}

// ---------------------------------------------------------------- report

/// One step of the walk, in stock order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Step {
    Range(u32),
    Mark,
    FootageComposite { site: u32 },
    BlurPyramid,
    Mosaic { secondary: bool },
    PostfxPass29,
    Turbulent,
    PhaseConstants15,
    FreezeFrame,
    Capture,
    Readback,
    TailCopy,
    SecondaryCopy,
    Rebind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    /// CPU step done (range switch, Mark, capture state machine, gate not armed).
    Cpu,
    /// GPU work recorded.
    Recorded,
    /// The stock gate selects no work.
    NoWork,
    /// Not recorded; the reason names the missing owner or the earlier refusal.
    Omitted(String),
}

#[derive(Debug, Default)]
pub(crate) struct Report {
    pub v16: bool,
    pub flags: u8,
    pub secondary: bool,
    pub hdr_arm: bool,
    pub steps: Vec<(Step, Outcome)>,
    /// The first refusal of the primary chain.
    pub chain_refusal: Option<String>,
    pub final_slot: Option<Slot>,
}

impl Report {
    fn push(&mut self, step: Step, outcome: Outcome) {
        self.steps.push((step, outcome));
    }
    pub(crate) fn names(&self) -> Vec<String> {
        self.steps.iter().map(|(s, o)| format!("{s:?}={}", outcome_tag(o))).collect()
    }
}

fn outcome_tag(o: &Outcome) -> &'static str {
    match o {
        Outcome::Cpu => "cpu",
        Outcome::Recorded => "recorded",
        Outcome::NoWork => "none",
        Outcome::Omitted(_) => "omitted",
    }
}

// ---------------------------------------------------------------- pure gates

/// `018E5175..5530`: the layer set `B+F770` has layers and one of the five effect slots has
/// mode 2 with strength `> 0` (`vucomiss; ja`, NaN fails).
pub(crate) fn footage_a_active(t: &dyn Title) -> bool {
    (bank_u32(t, bank::FOOTAGE_A + bank::LAYER_COUNT) as i32) > 0
        && (0..5).any(|i| {
            bank_u32(t, bank::MODE + bank::SLOT_STRIDE * i) == 2 && bank_f32(t, bank::STRENGTH + bank::SLOT_STRIDE * i) > 0.0
        })
}

/// `06493D50` returns at once when `count <= 0` (AK 3.5): the second layer set `B+10590`.
pub(crate) fn footage_b_active(t: &dyn Title) -> bool {
    (bank_u32(t, bank::FOOTAGE_B + bank::LAYER_COUNT) as i32) > 0
}

/// Capture state machine (`018E518E..5247` with `v20`, `018E5CA5..5D6E` with `cur`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Capture {
    /// No phase change.
    Keep,
    /// `xchg [BF0D660], phase`.
    Phase(u32),
    /// Phase 0 with `B+404 == 1`: stock sets phase 1, calls `[BF0D668]` and stores the epoch.
    Request,
}

pub(crate) fn capture_step(state: u32, phase: u32, request: u8, epoch: u32, request_epoch: u32) -> Capture {
    if state == 7 {
        return Capture::Phase(0);
    }
    if phase == 0 && request == 1 {
        return Capture::Request;
    }
    if phase == 1 {
        // `sub rax, rcx; cmp rax, 2; jl` on zero-extended dwords.
        return if (u64::from(epoch) as i64 - u64::from(request_epoch) as i64) < 2 { Capture::Keep } else { Capture::Phase(2) };
    }
    if phase == 2 && state == 4 { Capture::Phase(0) } else { Capture::Keep }
}

/// The `v145+0x70..0xA0` stores of `018E5918..5A7D` (bit 1 arm), from the bank bytes
/// `B+1BC0..1BDC`, the HDR dword (`[0E7BBBB4]`) and the dword `[0D6FA0B8]`.
pub(crate) fn pass29_record_lanes(b: &[u8; 0x20], hdr: u32, count: u32) -> [u8; 0x30] {
    let f = |at: usize| f32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"));
    let d = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"));
    let (b1bcc, b1bd8) = (d(0x0C), d(0x18));
    let (b1bda, b1bdb, b1bdc) = (b[0x1A], b[0x1B], b[0x1C]);
    let x0 = if b1bcc as u8 != 0 { f(0x04) } else { lit::F_9C79E64 };
    let mut x1 = lit::F_9C7B784;
    let mut x2 = if b1bdc & 1 == 0 { f32::from_bits(lit::F_9C7C28C) } else { x1 };
    if b1bdb == 0 {
        x1 = x2;
    }
    if hdr as u8 == 0 {
        x1 = lit::ONE;
    }
    x2 = if b1bdc & 1 == 0 { 0.0 } else { lit::ONE };
    let mut x4 = f(0x14) * f32::from_bits(lit::F_9C7AEA0);
    x1 *= f(0x10);
    x4 *= f(0x08);
    x4 -= x4.trunc(); // vroundss imm 0x0B: toward zero
    let x5 = x4.mul_add(f32::from_bits(lit::F_9C7C2A8), f32::from_bits(lit::F_9C7E280));
    let counted = count as i64 as f32; // vcvtsi2ss xmm, rsi (zero-extended dword)
    let mut out = [0u8; 0x30];
    let mut put = |at: usize, v: f32| out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    // +0x70: (x5, 1.0, x0, B+1BC0).
    put(0x00, x5);
    put(0x04, lit::ONE);
    put(0x08, x0);
    put(0x0C, f(0x00));
    // +0x80: x1.
    put(0x10, x1);
    // +0x84: per-lane select of 9ABBD40 / 9AB6460 by bit 0 of (B+1BD8, hdr, B+1BDA, B+1BCC).
    let mask = [b1bd8 & 1, hdr & 1, u32::from(b1bda) & 1, b1bcc & 1];
    for (i, m) in mask.iter().enumerate() {
        put(0x14 + 4 * i, if *m != 0 { lit::V_9ABBD40[i] } else { lit::V_9AB6460[i] });
    }
    // +0x94: (hdr ? float(count) : 1.0, B+1BDB ? depth-lane 1 : 0.0).
    put(0x24, if hdr & 1 != 0 { counted } else { lit::ONE });
    put(0x28, if u32::from(b1bdb) & 1 != 0 { lit::DEPTH_LANES_9ABEEE0[1] } else { 0.0 });
    // +0x9C: x2.
    put(0x2C, x2);
    out
}

/// What `018E612A 011EC030(ctx)` would do and why it is only logged.
pub(crate) const REBIND_NOTE: &str = "011EC030 rebinds the selected output (RendererOutputColorTargetArray[sel], null natively) as colour \
     with the selected depth; the job-30 ordered-UI scope (AD5d) keeps the step-4 records bound, so the ordered banks \
     after 018E4F80 still draw into scene attachment 7: not reproduced (AH 4.H.7 vs AD5d, director decision)";

const PASS29_REFUSAL: &str = "MissingPublication: postfx relative 29 at 018E5B3B: RecordPostFxTonemapOverlay 062BB670 (018E5913) is \
     not CPU-only: it fills v145+0x210..0x250 (sincosf, g_retailStartupEasingCurveOwner) and binds the easing-curve image at \
     slot [BF0D710] into the absent context (062BB8xx); neither has a native port";

const SECONDARY_REFUSAL: &str = "the secondary output leg (RendererConfiguredSecondaryOutputEnable & 1: v130/v131 pair, \
     RendererAlternateOutputTargetArray / BF0F0F0) has no native target";

// ---------------------------------------------------------------- the body

/// Walks the body. `Err` only where stock would run console-side code the title then waits on
/// (capture callback, `0647FD90` client) or a stock function could not be called.
pub(crate) fn run(t: &mut dyn Title, gpu: &mut dyn Gpu) -> Result<Report> {
    let mut report = Report::default();
    if t.qword(cell::THIRD_FINISH_WEAK_CELL) != 0 {
        sv_core::startup_guard_log::observe_once("018E4F80 ThirdFinishWeakCell", 0, || {
            "SkylineVice 018E4F80: ThirdFinishWeakCell (0A3E9CC0) is set; its weak thunk (018E500D) is not called natively".into()
        });
    }
    t.switch_range(0xB8).context("018E5027 SwitchRetailLegacyCommandRange(184)")?;
    report.push(Step::Range(0xB8), Outcome::Cpu);
    let (v16, flags) = t.mark().context("018E503D MarkRetailOrderedUiRenderCallback")?;
    report.push(Step::Mark, Outcome::Cpu);
    report.v16 = v16;
    report.flags = flags;
    let secondary = t.byte(cell::SECONDARY_OUTPUT) & 1 != 0;
    report.secondary = secondary;
    // 018E504F: the HDR + transient arm selects 0BF1A5B0 instead of the selected output.
    let hdr = t.dword(cell::HDR_OUTPUT);
    report.hdr_arm = hdr as u8 == 1 && t.byte(cell::TRANSIENT_MODE) == 1;
    let present = gpu.destination_present();

    if !v16 {
        // 018E5163: with no destination stock goes straight to 0647FD90.
        if present {
            capture(t, &mut report, site::CAPTURE_SHORT)?;
        }
        readback(t, &mut report, site::READBACK_SHORT)?;
        return Ok(report);
    }

    let mut chain = PingPong::start();
    let mut record = Box::new([0u8; 1392]);
    let mut constants = [0u8; 96];
    // `None` while the primary chain may record; the first refusal stops it.
    let mut refusal: Option<String> = if !present {
        Some("MissingPublication: no primary-output lease for v20 (018E507C) in this frame".into())
    } else if report.hdr_arm {
        Some("SelectedShaderUnavailable: HDR + transient destination arm (g_retailSceneModeSelectedColorTarget 0BF1A5B0) has no native target".into())
    } else {
        None
    };

    // Bit 0: footage composite (layer set A) and the blur pyramid.
    if flags & 1 != 0 {
        if footage_a_active(t) {
            gpu_step(&mut report, &mut refusal, Step::FootageComposite { site: site::FOOTAGE_A }, &mut || {
                Err(footage_refusal(site::FOOTAGE_A, bank::FOOTAGE_A))
            });
        } else {
            report.push(Step::FootageComposite { site: site::FOOTAGE_A }, Outcome::NoWork);
        }
        let source = chain.cur;
        gpu_step(&mut report, &mut refusal, Step::BlurPyramid, &mut || gpu.blur_pyramid(site::PYRAMID, source));
    }
    // Bit 4: mosaic cur -> free, swap; then the secondary leg.
    if flags & 0x10 != 0 {
        let mosaic: [u8; 16] = bank_array(t, bank::MOSAIC);
        let (src, dst) = (chain.cur, chain.free);
        if gpu_step(&mut report, &mut refusal, Step::Mosaic { secondary: false }, &mut || gpu.mosaic(site::MOSAIC, &mosaic, src, dst)) {
            chain.swap();
        }
        if secondary {
            report.push(Step::Mosaic { secondary: true }, Outcome::Omitted(SECONDARY_REFUSAL.into()));
        }
    }
    t.switch_range(0xB9).context("018E58EA SwitchRetailLegacyCommandRange(185)")?;
    report.push(Step::Range(0xB9), Outcome::Cpu);
    // Bit 1: tonemap overlay + postfx relative 29 (cur -> free, swap).
    if flags & 2 != 0 {
        let lanes = pass29_record_lanes(&bank_array(t, bank::PASS29), hdr, t.dword(cell::PASS29_COUNT));
        record[0x70..0xA0].copy_from_slice(&lanes);
        gpu_step(&mut report, &mut refusal, Step::PostfxPass29, &mut || bail!(PASS29_REFUSAL));
    }
    // Bit 2: turbulent displace (writes a1[3] = free sampling cur, rotates the tuple).
    if flags & 4 != 0 {
        let turbulent: [u8; TURBULENT_RECORD] = bank_array(t, bank::TURBULENT);
        if rec_postfx_ops::turbulent_pass_draws(&turbulent) {
            let (src, dst) = (chain.cur, chain.free);
            if gpu_step(&mut report, &mut refusal, Step::Turbulent, &mut || gpu.turbulent(site::TURBULENT, &turbulent, src, dst)) {
                chain.swap();
            }
        } else {
            report.push(Step::Turbulent, Outcome::NoWork);
        }
    }
    // Bit 3: phase-15 frame constants, footage composite (layer set B) on cur, flush.
    if flags & 8 != 0 {
        let active = footage_b_active(t);
        gpu_step(&mut report, &mut refusal, Step::PhaseConstants15, &mut || {
            if active {
                Err(footage_refusal(site::FOOTAGE_B, bank::FOOTAGE_B).context(
                    "0120ACB0(ctx, 15) binds the phase-15 frame constants into the absent context (018E5BD9) before it",
                ))
            } else {
                bail!("0120ACB0(ctx, 15) at 018E5BD9 binds the phase-15 frame constants into the absent context; no native owner")
            }
        });
    }
    // Bit 5: FreezeFrame overlay in place on cur.
    if flags & 0x20 != 0 {
        let freeze: [u8; FREEZE_FRAME_RECORD] = bank_array(t, bank::FREEZE_FRAME);
        let owner = t.qword(cell::FREEZE_FRAME_OWNER);
        // `062A8B7F..8BB8`: effect `+0x118`, armed byte `+4` (a null owner draws nothing).
        let owner = FreezeFrameOwner {
            effect_present: owner != 0 && t.absolute_qword(owner + 0x118) != 0,
            armed: if owner != 0 { t.absolute_byte(owner + 4) } else { 0 },
        };
        if rec_postfx_ops::freeze_frame_draws(owner, true, &freeze) {
            let dst = chain.cur;
            gpu_step(&mut report, &mut refusal, Step::FreezeFrame, &mut || gpu.freeze_frame(site::FREEZE_FRAME, &freeze, dst));
        } else {
            report.push(Step::FreezeFrame, Outcome::NoWork);
        }
    }
    capture(t, &mut report, site::CAPTURE)?;
    readback(t, &mut report, site::READBACK)?;
    // Tail copy cur -> v20 (postfx relative 25) when the chain left the result in BF0E1D0.
    match (&refusal, chain.cur) {
        (_, Slot::Primary) => report.push(Step::TailCopy, Outcome::NoWork),
        (Some(why), Slot::Working) => report.push(Step::TailCopy, Outcome::Omitted(format!("primary chain stopped: {why}"))),
        (None, Slot::Working) => {
            let call = PassCall {
                site: site::TAIL_COPY,
                relative: 25,
                source: chain.cur,
                destination: Slot::Primary,
                record: record.clone(),
                constants,
            };
            match gpu.postfx_pass(call) {
                Ok(after) => {
                    constants = after;
                    chain.cur = Slot::Primary;
                    report.push(Step::TailCopy, Outcome::Recorded);
                }
                Err(error) => {
                    let why = format!("TailCopy: {error:#}");
                    report.push(Step::TailCopy, Outcome::Omitted(why.clone()));
                    refusal = Some(why);
                }
            }
        }
    }
    let _ = constants;
    if secondary {
        // `v107 != v21`: v21 is the secondary target, v107 its pair entry; natively neither exists.
        report.push(Step::SecondaryCopy, Outcome::Omitted(SECONDARY_REFUSAL.into()));
    }
    report.push(Step::Rebind, Outcome::Omitted(REBIND_NOTE.into()));
    report.final_slot = Some(chain.cur);
    report.chain_refusal = refusal;
    Ok(report)
}

/// One GPU step of the primary chain: omitted after an earlier refusal, else recorded or
/// refused (the refusal stops the chain).
fn gpu_step(report: &mut Report, refusal: &mut Option<String>, step: Step, work: &mut dyn FnMut() -> Result<()>) -> bool {
    if let Some(why) = refusal.as_ref() {
        report.push(step, Outcome::Omitted(format!("primary chain stopped: {why}")));
        return false;
    }
    match work() {
        Ok(()) => {
            report.push(step, Outcome::Recorded);
            true
        }
        Err(error) => {
            let why = format!("{step:?}: {error:#}");
            report.push(step, Outcome::Omitted(why.clone()));
            *refusal = Some(why);
            false
        }
    }
}

/// `RecordPostFxComposite 06493D50` with an active layer set: the `postfx_footage` blend
/// composite (AK section 0), not ported.
fn footage_refusal(call_site: u32, layers: usize) -> anyhow::Error {
    anyhow::anyhow!(
        "SelectedShaderUnavailable: RecordPostFxComposite 06493D50 at {call_site:08X} (layer set UiCompositePostBank+{layers:#x}, \
         count > 0) draws the postfx_footage blend composite (AK): no native recorder (the 448 B record matrix block, the \
         per-layer technique/pass selection and the PS_PostFXFootage_* slot reflection are not ported)"
    )
}

fn capture(t: &mut dyn Title, report: &mut Report, call_site: u32) -> Result<()> {
    let state = t.dword(cell::CAPTURE_STATE);
    let phase = t.dword(cell::CAPTURE_PHASE);
    let request = bank_u8(t, bank::CAPTURE_REQUEST);
    match capture_step(state, phase, request, t.dword(cell::RENDERER_FRAME_EPOCH), t.dword(cell::CAPTURE_EPOCH)) {
        Capture::Keep => {}
        Capture::Phase(p) => t.put_dword(cell::CAPTURE_PHASE, p),
        Capture::Request => bail!(
            "capture request (UiCompositePostBank +0x404 == 1, phase 0) at {call_site:08X}: stock sets phase 1 and calls the \
             console-side capture hook [BF0D668] = {:#x}, whose completion the state machine then waits on; no native owner",
            t.qword(cell::CAPTURE_CALLBACK)
        ),
    }
    report.push(Step::Capture, Outcome::Cpu);
    Ok(())
}

fn readback(t: &mut dyn Title, report: &mut Report, call_site: u32) -> Result<()> {
    // 0647FD90 ported: with the client armed ([BF0D698] and [BF0D6A8] non-null) it is a state
    // machine on [BF0D6B4] (client state) / [BF0D6B8] (phase). Only state 3 touches the console
    // context (phase 0: ctx+0x12124 = 1; phase 1 after two frames: the growbuffer readback);
    // every other state is CPU (states 8/9/10 reset the phase). live3f stopped the title on the
    // armed client alone, a state-shape refusal.
    let (a, b) = (t.qword(cell::READBACK_CLIENT_A), t.qword(cell::READBACK_CLIENT_B));
    if a != 0 && b != 0 {
        let state = t.dword(cell::READBACK_STATE);
        let phase = t.dword(cell::READBACK_PHASE);
        match readback_step(state, phase, t.dword(cell::RENDERER_FRAME_EPOCH), t.dword(cell::READBACK_EPOCH)) {
            Readback::Keep => {}
            Readback::ResetPhase => t.put_dword(cell::READBACK_PHASE, 0),
            Readback::Context => bail!(
                "0647FD90 at {call_site:08X}: readback client state 3 phase {phase} ([BF0D698] = {a:#x}, [BF0D6A8] = {b:#x}) \
                 sets ctx+0x12124 / runs the growbuffer readback into the absent context; no native owner"
            ),
        }
    }
    report.push(Step::Readback, Outcome::Cpu);
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Readback {
    Keep,
    ResetPhase,
    Context,
}

/// `0647FD90` decision with the client armed (state `[BF0D6B4]`, phase `[BF0D6B8]`,
/// `RendererFrameEpoch`, start epoch `[BF0D6A0]`).
pub(crate) fn readback_step(state: u32, phase: u32, epoch: u32, start: u32) -> Readback {
    match state {
        8 | 9 | 10 => Readback::ResetPhase,
        3 if phase == 0 => Readback::Context,
        3 if phase == 1 && epoch.wrapping_sub(start) >= 2 => Readback::Context,
        _ => Readback::Keep,
    }
}

// ---------------------------------------------------------------- live glue

const SHIFT: usize = 0x1_0000;

struct LiveTitle<'a> {
    image: *const u8,
    bank: usize,
    range: &'a mut dyn FnMut(u32) -> Result<()>,
}

impl LiveTitle<'_> {
    fn at(&self, va: u32) -> *const u8 {
        // SAFETY (callers): `va` is an ELF VA of the mapped title image.
        unsafe { self.image.add(va as usize + SHIFT) }
    }
}

impl Title for LiveTitle<'_> {
    fn byte(&self, va: u32) -> u8 {
        unsafe { self.at(va).read() }
    }
    fn dword(&self, va: u32) -> u32 {
        unsafe { self.at(va).cast::<u32>().read_unaligned() }
    }
    fn qword(&self, va: u32) -> u64 {
        unsafe { self.at(va).cast::<u64>().read_unaligned() }
    }
    // Title pointers are host addresses (as `ImageMemory::read`); the FreezeFrame owner is a
    // title heap object read on the title thread, exactly as stock 062A8B7F does.
    fn absolute_qword(&self, address: u64) -> u64 {
        if address < 0x10000 { 0 } else { unsafe { (address as usize as *const u64).read_unaligned() } }
    }
    fn absolute_byte(&self, address: u64) -> u8 {
        if address < 0x10000 { 0 } else { unsafe { (address as usize as *const u8).read() } }
    }
    fn bank(&self, offset: usize, out: &mut [u8]) {
        // SAFETY: the selected bank record (stride 73296) lies inside the mapped image.
        unsafe { std::ptr::copy_nonoverlapping(self.image.add(self.bank + offset), out.as_mut_ptr(), out.len()) }
    }
    fn put_dword(&mut self, va: u32, value: u32) {
        // SAFETY: a title .bss dword; stock stores it with `xchg`.
        unsafe { (*self.at(va).cast::<AtomicU32>()).swap(value, Ordering::SeqCst) };
    }
    fn mark(&mut self) -> Result<(bool, u8)> {
        let entry = self.at(MARK);
        // SAFETY: the verified prologue of the stock CPU function (it reads the bank and writes
        // only `*a1`); SysV call as at 018E503D.
        unsafe {
            let prologue = std::slice::from_raw_parts(entry, MARK_PROLOGUE.len());
            ensure!(prologue == MARK_PROLOGUE, "unexpected MarkRetailOrderedUiRenderCallback prologue at 018E4CB0: {prologue:02x?}");
            let mark = std::mem::transmute::<*const u8, unsafe extern "sysv64" fn(*mut u8) -> u32>(entry);
            let mut flags = 0u8;
            let v16 = mark(&mut flags) as u8 != 0;
            Ok((v16, flags))
        }
    }
    fn switch_range(&mut self, range: u32) -> Result<()> {
        (self.range)(range)
    }
}

/// The live recorders (AL2): the ping-pong is the primary-output lease of job 30's post frame
/// record and `BF0E1D0` from the keyed-target registry; every draw is prepared and recorded on
/// the live environment (`live_env`) of job 30's step-8 scope.
struct LiveGpu {
    image: usize,
}

/// The two views of one ping-pong slot for one call.
fn slot_target(image: usize, epoch: u64, frame: &PostFrame, slot: Slot) -> Result<live_env::AttestedTarget> {
    let owner = match slot {
        Slot::Primary => live_env::TargetOwner::Primary,
        Slot::Working => live_env::WORKING_SLOT,
    };
    // SAFETY: the mapped retail image (run_live contract).
    unsafe { live_env::attest_target(image, epoch, owner, frame) }
}

fn slot_name(slot: Slot) -> &'static str {
    match slot {
        Slot::Primary => "the primary-output lease (v20)",
        Slot::Working => "NestedDisplayFullSizeSlot BF0E1D0",
    }
}

/// Resolves every input of one draw, reporting all missing ones together.
struct Inputs<'a> {
    image: usize,
    frame: &'a PostFrame,
    misses: Vec<String>,
}

impl<'a> Inputs<'a> {
    fn new(image: usize, frame: &'a PostFrame) -> Self {
        Self { image, frame, misses: Vec::new() }
    }
    fn take<T>(&mut self, value: Result<T>) -> Option<T> {
        value.map_err(|e| self.misses.push(format!("{e:#}"))).ok()
    }
    fn sampled(&mut self, slot: Slot) -> Option<TargetRef> {
        let epoch = self.frame.frame.device_epoch;
        let value = slot_target(self.image, epoch, self.frame, slot).and_then(|t| t.sampled(slot_name(slot)).cloned());
        self.take(value)
    }
    fn attachment(&mut self, slot: Slot) -> Option<TargetRef> {
        let epoch = self.frame.frame.device_epoch;
        let value = slot_target(self.image, epoch, self.frame, slot).and_then(|t| t.attachment(slot_name(slot)).cloned());
        self.take(value)
    }
    fn black(&mut self) -> Option<TargetRef> {
        let epoch = self.frame.frame.device_epoch;
        // SAFETY: the mapped retail image (run_live contract).
        let value = unsafe { live_env::attest_target(self.image, epoch, live_env::black_slot(), self.frame) }
            .and_then(|t| t.sampled("RetailDefaultBlackOpaque2dSlot").cloned());
        self.take(value)
    }
    fn finish(self, what: &str) -> Result<()> {
        ensure!(self.misses.is_empty(), "{what}: {}", self.misses.join("; "));
        Ok(())
    }
}

fn read_cell<T: Copy>(image: usize, va: usize) -> T {
    // SAFETY: a fixed .data/.bss cell of the mapped retail image (run_live contract).
    unsafe { ((image + SHIFT + va) as *const T).read_unaligned() }
}

impl Gpu for LiveGpu {
    fn destination_present(&self) -> bool {
        crate::startup_output::startup_regular_finish::world_frame_end::current_primary_output().is_ok()
    }
    fn blur_pyramid(&mut self, site: u32, _source: Slot) -> Result<()> {
        bail!(
            "SelectedShaderUnavailable: RecordBlurFiltersPyramid at {site:08X} (config B3D14D8, 4 levels): the rec_blur general \
             pyramid (PrepareBlurFiltersPyramidLevels bank levels and the 64 B 39C1323B level record) has no native owner; the \
             BlurFilters raster backend is installed on the rec_postfx core but this site has no pyramid recorder"
        )
    }
    fn mosaic(&mut self, site: u32, record: &[u8; 16], source: Slot, destination: Slot) -> Result<()> {
        let image = self.image;
        live_env::with_job_scope(|_, ring, frame| {
            let mut inputs = Inputs::new(image, frame);
            let (src, dst) = (inputs.sampled(source), inputs.attachment(destination));
            let env = inputs.take(live_env::PostRecordEnv::new(image, frame));
            let state = dst.as_ref().and_then(|dst| {
                // SAFETY: the mapped retail image; 062B0DF0's configuration ids.
                inputs.take(unsafe {
                    rec_postfx::RasterStateFacts::resolve(
                        image,
                        rec_postfx::StockStateIds::configuration_preset2(image, rec_postfx_ops::cells::COLOR_MASK_ALL),
                        None,
                        dst,
                    )
                })
            });
            inputs.finish(&format!("Mosaic at {site:08X}"))?;
            let (Some(src), Some(dst), Some(mut env), Some(state)) = (src, dst, env, state) else { unreachable!("finish") };
            let prepared = env.prepare("Mosaic", ring, |penv| {
                // SAFETY: live env of job 30's recording.
                unsafe { rec_postfx_ops::mosaic_pass(rec_postfx_ops::MosaicCall { site, record, source: &src, destination: &dst }, state, penv) }
            })?;
            env.record(prepared, frame).map(|_| ())
        })
    }
    fn postfx_pass(&mut self, call: PassCall) -> Result<[u8; 96]> {
        let image = self.image;
        live_env::with_job_scope(|_, ring, frame| {
            let mut inputs = Inputs::new(image, frame);
            let (src, dst, black) = (inputs.sampled(call.source), inputs.attachment(call.destination), inputs.black());
            let position = inputs.take(live_env::position_stream());
            let env = inputs.take(live_env::PostRecordEnv::new(image, frame));
            let state = dst.as_ref().and_then(|dst| {
                // SAFETY: the mapped retail image; 012DE9B0's fixed ids and blend constants.
                inputs.take(unsafe {
                    rec_postfx::RasterStateFacts::resolve(
                        image,
                        rec_postfx::StockStateIds::postfx_pass(image),
                        Some(rec_postfx::POSTFX_BLEND_CONSTANTS),
                        dst,
                    )
                })
            });
            inputs.finish(&format!("postfx relative {} at {:08X}", call.relative, call.site))?;
            let (Some(src), Some(dst), Some(black), Some(position), Some(mut env), Some(state)) = (src, dst, black, position, env, state)
            else {
                unreachable!("finish")
            };
            let phase: u32 = read_cell(image, rec_postfx::CELL_POSTFX_PHASE);
            let prepared = env.prepare("postfx", ring, |penv| {
                // SAFETY: live env of job 30's recording.
                unsafe {
                    rec_postfx::postfx_pass(
                        rec_postfx::PostfxPassCall {
                            site: call.site,
                            relative: call.relative,
                            phase,
                            record: &call.record,
                            constants: &call.constants,
                            destination: &dst,
                            input: &src,
                            black: &black,
                            inherited: &[],
                            position: &position,
                        },
                        state,
                        penv,
                    )
                }
            })?;
            let after = *prepared.caller_constants().context("postfx pass returned no caller record")?;
            env.record(prepared, frame)?;
            Ok(after)
        })
    }
    fn turbulent(&mut self, site: u32, record: &[u8; TURBULENT_RECORD], source: Slot, destination: Slot) -> Result<()> {
        let image = self.image;
        live_env::with_job_scope(|_, ring, frame| {
            let mut inputs = Inputs::new(image, frame);
            let (src, dst, black) = (inputs.sampled(source), inputs.attachment(destination), inputs.black());
            let env = inputs.take(live_env::PostRecordEnv::new(image, frame));
            let state = dst.as_ref().and_then(|dst| {
                // SAFETY: the mapped retail image; the Row180InternAltImBind recipe ids.
                inputs.take(unsafe {
                    rec_postfx::RasterStateFacts::resolve(
                        image,
                        rec_postfx::StockStateIds::configuration_preset2(image, rec_postfx_ops::cells::COLOR_MASK_ALL),
                        None,
                        dst,
                    )
                })
            });
            inputs.finish(&format!("TurbulentDisplace at {site:08X}"))?;
            let (Some(src), Some(dst), Some(black), Some(mut env), Some(state)) = (src, dst, black, env, state) else {
                unreachable!("finish")
            };
            let second_depth_extent: i32 = read_cell(image, rec_postfx_ops::cells::SECOND_DEPTH_EXTENT);
            let prepared = env.prepare("TurbulentDisplace", ring, |penv| {
                // SAFETY: live env of job 30's recording.
                unsafe {
                    rec_postfx_ops::turbulent_displace_pass(
                        rec_postfx_ops::TurbulentPassCall {
                            site,
                            record,
                            source: &src,
                            destination: &dst,
                            second: None,
                            black: &black,
                            // RetailTurbulentDisplaceLegacyLookupBuffer 0CD28270 has no native buffer
                            // owner: the recorder refuses by name.
                            lookup: None,
                            second_depth_extent,
                        },
                        state,
                        penv,
                    )
                }
            })?;
            let prepared = prepared.context("TurbulentDisplace gate changed between the walk and the recorder")?;
            env.record(prepared, frame).map(|_| ())
        })
    }
    fn freeze_frame(&mut self, site: u32, record: &[u8; FREEZE_FRAME_RECORD], destination: Slot) -> Result<()> {
        let image = self.image;
        live_env::with_job_scope(|_, ring, frame| {
            let mut inputs = Inputs::new(image, frame);
            let dst = inputs.attachment(destination);
            let env = inputs.take(live_env::PostRecordEnv::new(image, frame));
            let state = dst.as_ref().and_then(|dst| {
                // SAFETY: the mapped retail image; the FreezeFrame owner configuration `+0x138` ids.
                inputs.take(unsafe {
                    rec_postfx::RasterStateFacts::resolve(
                        image,
                        rec_postfx::StockStateIds::configuration_preset2(image, rec_postfx_ops::cells::BLEND_PRESET_2),
                        None,
                        dst,
                    )
                })
            });
            inputs.finish(&format!("FreezeFrame at {site:08X}"))?;
            let (Some(dst), Some(mut env), Some(state)) = (dst, env, state) else { unreachable!("finish") };
            let owner_ptr: u64 = read_cell(image, cell::FREEZE_FRAME_OWNER as usize);
            let at = |off: u64| owner_ptr + off;
            // `062A8B7F..8BB8` on the title owner, as the walk read it.
            let owner = FreezeFrameOwner {
                effect_present: owner_ptr != 0 && unsafe { (at(0x118) as usize as *const u64).read_unaligned() } != 0,
                armed: if owner_ptr != 0 { unsafe { (at(4) as usize as *const u8).read() } } else { 0 },
            };
            let prepared = env.prepare("FreezeFrame", ring, |penv| {
                // SAFETY: live env of job 30's recording.
                unsafe {
                    rec_postfx_ops::freeze_frame_overlay(
                        rec_postfx_ops::FreezeFrameCall {
                            site,
                            owner,
                            record,
                            // The captured image [C31D4A8+0x128] (keyed target of 064B0940) has no
                            // native owner here: the recorder refuses by name.
                            captured: None,
                            destination: Some(&dst),
                        },
                        state,
                        penv,
                    )
                }
            })?;
            let prepared = prepared.context("FreezeFrame gate changed between the walk and the recorder")?;
            env.record(prepared, frame).map(|_| ())
        })
    }
}

/// The body-cut export operation (`startup_ui_composite` op `ORDERED_HDR_BODY`). Returns 0 when
/// the body completed in stock order (GPU refusals are logged by name, never reported as
/// recorded), an error for the hard refusals of [`run`].
/// # Safety
/// `image` is the mapped retail image; called by the byte-checked cut at `018E5003` on the
/// thread whose legacy context is absent. `switch_range` is the native ordered-range switch.
pub(crate) unsafe fn run_live(image: *const u8, switch_range: &mut dyn FnMut(u32) -> Result<()>) -> Result<u32> {
    let index = unsafe { image.add(cell::BANK_INDEX as usize + SHIFT).cast::<i32>().read_unaligned() };
    let bank = (cell::POST_BANK as usize + SHIFT).wrapping_add_signed(bank::STRIDE as isize * index as isize);
    let mut title = LiveTitle { image, bank, range: switch_range };
    let record = [title.qword(cell::ACTIVE_RENDER_CALLBACK_RECORD), title.qword(cell::ACTIVE_RENDER_CALLBACK_RECORD + 0x10)];
    let report = run(&mut title, &mut LiveGpu { image: image as usize })?;
    let key = u64::from(report.flags) | u64::from(report.v16) << 8 | u64::from(report.secondary) << 9 | u64::from(report.hdr_arm) << 10;
    sv_core::startup_guard_log::observe_once("018E4F80 native body", key, || {
        format!(
            "SkylineVice 018E4F80 CompositeRetailOrderedUiHdrOutput body (native, callback record {record:x?}, bank {index}): \
             v16 {} flags {:#04x} secondary {} hdr-arm {}: steps [{}]; final {:?}{}",
            report.v16,
            report.flags,
            report.secondary,
            report.hdr_arm,
            report.names().join(" "),
            report.final_slot,
            report.chain_refusal.as_ref().map(|why| format!("; primary chain omitted by name: {why}")).unwrap_or_default()
        )
    });
    for (step, outcome) in &report.steps {
        if let Outcome::Omitted(why) = outcome {
            let tag = match step {
                Step::FootageComposite { site } => u64::from(*site),
                other => format!("{other:?}").bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b))),
            };
            sv_core::startup_guard_log::observe_once("018E4F80 omitted step", tag, || {
                format!("SkylineVice 018E4F80: {step:?} omitted by name, not recorded: {why}")
            });
        }
    }
    Ok(0)
}

#[cfg(test)]
#[path = "ordered_hdr_tests.rs"]
mod tests;
