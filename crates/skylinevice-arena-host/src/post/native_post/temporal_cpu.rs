//! Native CPU producers for the temporal receiver's constant blocks (no GPU, no guest context).
//!
//! - `TemporalCpuOwner`: the selected owner's persistent CPU state. It holds constant A (owner
//!   `[B8,188)`, 208 bytes) and the owner lanes outside A that its producers read or write
//!   (`+0C..+34` projection jitter, `+44..+50` extents, `+A0..+B4` reset/bias/policy,
//!   `+190..+1BC` raw jitter ring, mode and sequence slots).
//! - `TemporalCpuOwner::record_normal`: normal vslot13 `062EAE60` up to the upload at
//!   `062EB342..346` (exactly D0 bytes of owner `[B8,188)`).
//! - `TemporalCpuOwner::generate_jitter`: `062EAB90`.
//! - `TemporalCpuOwner::{owner_init, sampler_policy_event}`: the bias mode and the sampler
//!   policy/bias publication (`062E9411..94B5` and `062EBAC5`/`062ECD9C..062ECEC5`).
//! - `TemporalCpuOwner::apply_settings_vslot15`: `062ECF50`, the owner+16C/+170 (A+B4/+B8) part.
//! - `nested_b208`: the independent outer B record (`038429AF..03842A80`).
//! - `Input176Fields::assemble`: the typed 176-byte copied input with per-field provenance.
//!
//! Evidence: `temporal_access_evidence/{CONSTANT-A.md, cpu/*.asm, cpu/constant-a-initial.json,
//! cpu/literals.json, nested/{B208.tsv,input176.tsv,DIAGNOSIS.md}}`. Addresses are ELF VAs.
//!
//! Float policy: all arithmetic is f32 (binary32, round-to-nearest) in the original operation
//! order, with each intermediate rounded as the SSE/AVX instructions do. The x86-64 Rust target
//! has no excess precision. `f32::sin`/`f32::log2` call the host libm `sinf`/`log2f`; bit
//! parity with the title's libm is NOT claimed (numeric regression obligation only). The guest
//! thread's MXCSR (FTZ/DAZ, rounding) is not in the evidence; the host default is used.
//! `f32::mul_add` is a correctly rounded fused multiply-add, as `vfmsub132ps` is.
#![allow(dead_code)]

use super::frame_contract::{ConstantPublication, PublicationKey};
use super::producer_state::{InputOrigin, TemporalInput176};
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};

pub(crate) const CONSTANT_LEN: usize = 0xD0;
pub(crate) type ConstantBytes = [u8; CONSTANT_LEN];
pub(crate) const SAMPLER_ROWS: usize = 0x80;
pub(crate) const SAMPLER_ROW_BYTES: usize = 0x24;
pub(crate) type SamplerRow = [u8; SAMPLER_ROW_BYTES];
/// owner+1C0 written by the constructor at 02AFC0E7 (qword 0x0000000800000000 at owner+1BC).
/// The parent's `TemporalProducer::normal_tail` modulus must be the live owner+1C0 value.
pub(crate) const SEQUENCE_MODULUS_CONSTRUCTED: u32 = 8;

/// Exact binary32/binary64 literals (ELF rodata cited per constant).
mod lit {
    /// 09C7A2DC.
    pub const ONE: u32 = 0x3F80_0000;
    /// 09C7B9A8 (filter clamp, minss second operand).
    pub const TWO: u32 = 0x4000_0000;
    /// 09C7D534 (radical-inverse base 3).
    pub const THREE: u32 = 0x4040_0000;
    /// 09C7BC04.
    pub const MINUS_HALF: u32 = 0xBF00_0000;
    /// 09C7B784.
    pub const HALF: u32 = 0x3F00_0000;
    /// 09C7B0AC (bias mode 1 addend).
    pub const MINUS_ONE: u32 = 0xBF80_0000;
    /// 09C7D760.
    pub const PI: u32 = 0x4049_0FDB;
    /// 09C7C050.
    pub const HALF_PI: u32 = 0x3FC9_0FDB;
    /// 09C94888, binary64 1e-6 compared with `vucomisd eps, f64(t); ja`.
    pub const FILTER_EPS_F64: u64 = 0x3EB0_C6F7_A0B5_ED8D;
    /// 09C7DDC0 abs mask.
    pub const ABS_MASK: u32 = 0x7FFF_FFFF;
    /// 09C7A2F8, continuity lane value (NOT u32 one or float 1).
    pub const CONTINUITY: u32 = 0x3F66_6666;
    /// 09C7CBC8, four copies at A+C0.
    pub const ONE_OVER_255: u32 = 0x3B80_8081;
    /// 09AC1C20 lanes 0/1 (mode-3 sequence scale).
    pub const R2_SCALE: [u32; 2] = [0x3F41_3FA9, 0x3F11_E10D];
    /// 09AB41E0 lanes 0/1, projection jitter scale.
    pub const PROJECTION_SCALE: [u32; 2] = [0x4000_0000, 0xC000_0000];
    /// 09AC0F90 lane 1, written to owner+A4 by 02AFC031 (owner+A0 gets lane 0 = 0.0).
    pub const RESET_THRESHOLD_CONSTRUCTED: u32 = 0x3E4C_CCCD;
    /// 09AB0F20.
    pub const VEC_90: [u32; 4] = [0x3F66_6666, 0x3F78_51EC, 0x3F80_0000, 0x3F80_0000];
    /// Immediate 0x000000013CA3D70A (02AFC09F / 038429C0).
    pub const QWORD_A0: u64 = 0x0000_0001_3CA3_D70A;
    /// 09AAC190.
    pub const VEC_A8: [u32; 4] = [0x3F00_0000, 0x3EAA_7EFA, 0x3F80_0000, 0x3F80_0000];
    /// Mode-1 table: 09C8E620 (pairs 0..3) then 09C80D40 (pairs 4..7), raw bits.
    pub const JITTER_TABLE: [[u32; 2]; 8] = [
        [0x3D80_0000, 0xBE40_0000],
        [0xBD80_0000, 0x3E40_0000],
        [0x3EA0_0000, 0x3D80_0000],
        [0xBE40_0000, 0xBEA0_0000],
        [0xBEA0_0000, 0x3EA0_0000],
        [0xBEE0_0000, 0x3D80_0000],
        [0x3E40_0000, 0x3EE0_0000],
        [0x3EE0_0000, 0xBEE0_0000],
    ];
    /// BSS stencil B3D2000 filled by 062954C0: 09C829E0 (32 bytes), 09C8B5E0 (32 bytes), then
    /// qword 0000000100000001. Signed i32 (sx, sy) in that order.
    pub const STENCIL: [[i32; 2]; 9] = [
        [-1, -1],
        [-1, 0],
        [-1, 1],
        [0, -1],
        [0, 0],
        [0, 1],
        [1, -1],
        [1, 0],
        [1, 1],
    ];
}

/// Constant A as written by the constructor stores, in their recorded order
/// (`cpu/constant-a-initial.json`, 02AFC04F..02AFC0C4, full 208-byte coverage).
pub(crate) fn constructed_a() -> ConstantBytes {
    const STORES: [(u32, usize, &[u8]); 13] = [
        (0x02AF_C04F, 0x20, &[0; 32]),
        (0x02AF_C057, 0x00, &[0; 32]),
        (0x02AF_C05F, 0x2C, &[0; 32]),
        (0x02AF_C067, 0x4C, &[0xFF; 8]),
        (0x02AF_C072, 0x54, &[0; 8]),
        (0x02AF_C079, 0x5C, &[3, 0, 0, 0]),
        (0x02AF_C07F, 0x70, &[0; 32]),
        (0x02AF_C087, 0x60, &[0; 32]),
        (
            0x02AF_C08F,
            0x90,
            &[
                0x66, 0x66, 0x66, 0x3F, 0xEC, 0x51, 0x78, 0x3F, 0, 0, 0x80, 0x3F, 0, 0, 0x80, 0x3F,
            ],
        ),
        (0x02AF_C09F, 0xA0, &[0x0A, 0xD7, 0xA3, 0x3C, 1, 0, 0, 0]),
        (
            0x02AF_C0B0,
            0xA8,
            &[
                0, 0, 0, 0x3F, 0xFA, 0x7E, 0xAA, 0x3E, 0, 0, 0x80, 0x3F, 0, 0, 0x80, 0x3F,
            ],
        ),
        (0x02AF_C0BC, 0xB8, &[0; 16]),
        (0x02AF_C0C4, 0xC8, &[0; 8]),
    ];
    let mut a = [0u8; CONSTANT_LEN];
    for (_site, off, bytes) in STORES {
        a[off..off + bytes.len()].copy_from_slice(bytes);
    }
    a
}

/// Nested B208 (`nested/B208.tsv`): independent outer record at stack `[14C0,1590)`, never
/// owner+B8 and never the later 240-byte exposure block. Extents are the actual globals
/// `i32[D6FABB0/B4]` (render) and `i32[D6FF360/364]` (output).
/// Publication is gated by the caller: relative2 runs iff `B3D2140 != 0 || outer input3E == 1`,
/// and the upload at 03842AA5 happens only when `u16[B3D3156] != 0`.
pub(crate) fn nested_b208(render: [i32; 2], output: [i32; 2]) -> ConstantBytes {
    let one = f32::from_bits(lit::ONE);
    let mut b = [0u8; CONSTANT_LEN];
    // 03842991/0384299A zero [10,4C) (ymm stores); 038429A3 qword -1 at 4C.
    b[0x4C..0x54].fill(0xFF);
    // 038429F4/29F6 qword 0 at 54; 038429FE dword 3 at 5C; 03842A09/2A12 zero [60,90).
    put_u32(&mut b, 0x5C, 3);
    // 03842A1B/2A27.
    for (i, w) in lit::VEC_90.into_iter().enumerate() {
        put_u32(&mut b, 0x90 + 4 * i, w);
    }
    // 03842A38.
    b[0xA0..0xA8].copy_from_slice(&lit::QWORD_A0.to_le_bytes());
    // 03842A30/2A40.
    for (i, w) in lit::VEC_A8.into_iter().enumerate() {
        put_u32(&mut b, 0xA8 + 4 * i, w);
    }
    // 03842A49/2A4D/2A5A zero [B8,D0).
    // 03842A23 vcvtdq2ps, 03842A56 vdivps(1.0, rf), 03842A62/2A6A.
    let rf = [render[0] as f32, render[1] as f32];
    put_f32(&mut b, 0x00, rf[0]);
    put_f32(&mut b, 0x04, rf[1]);
    put_f32(&mut b, 0x08, one / rf[0]);
    put_f32(&mut b, 0x0C, one / rf[1]);
    // 03842A66/2A73/2A77/2A80; the last dword overwrites the zero written at 0384299A.
    let of = [output[0] as f32, output[1] as f32];
    put_f32(&mut b, 0x20, of[0]);
    put_f32(&mut b, 0x24, of[1]);
    put_f32(&mut b, 0x28, one / of[0]);
    put_f32(&mut b, 0x2C, one / of[1]);
    b
}

/// Upload A and (optionally) B as two independent immutable ring slices.
pub(crate) fn publish_record_constants(
    a: ConstantBytes,
    b: Option<ConstantBytes>,
    ring: &mut sv_prim::bind_tables::FrameRing,
) -> Result<(
    ConstantPublication<CONSTANT_LEN>,
    Option<ConstantPublication<CONSTANT_LEN>>,
)> {
    let a = ConstantPublication::upload(a, ring)?;
    let b = b
        .map(|b| ConstantPublication::upload(b, ring))
        .transpose()?;
    if let Some(b) = &b {
        let (x, y) = (&a.slice, &b.slice);
        ensure!(
            x.buffer != y.buffer
                || x.offset
                    .checked_add(x.range)
                    .is_some_and(|end| end <= y.offset)
                || y.offset
                    .checked_add(y.range)
                    .is_some_and(|end| end <= x.offset),
            "temporal constants A and B overlap"
        );
    }
    Ok((a, b))
}

/// Owner+44/+48 render and +4C/+50 output extents (signed i32), as passed to 029A0330 at
/// 062E938F. Their writer is outside this evidence; the parent supplies the attested values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OwnerExtents {
    pub render: [i32; 2],
    pub output: [i32; 2],
}

/// Original 062E8074..80A4. CVTTSS2SI is signed64, then only EAX is published.
pub(crate) fn init_sequence_modulus(jitter_mode: u32, extents: OwnerExtents) -> u32 {
    if jitter_mode == 1 {
        return 8;
    }
    let ratio = (extents.output[0] as f32) / (extents.render[0] as f32);
    let squared = ratio * ratio;
    let value = squared * 8.0f32;
    // x86 indefinite signed integer on NaN/infinity/out-of-range (unlike Rust's saturating cast).
    let integer = if value.is_finite()
        && (value as f64) >= -9223372036854775808.0
        && (value as f64) < 9223372036854775808.0
    {
        value.trunc() as i64
    } else {
        i64::MIN
    };
    integer as u32
}

/// Owner-init inputs consumed by the ported init writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OwnerInit {
    pub extents: OwnerExtents,
    /// owner+9C at 062E81B9 (constructor 02AFC022 writes 0; live writer not in evidence).
    pub owner_9c: u32,
    /// settings-object +DE4 obtained through the type-getter branch 062E9411..9432.
    pub settings_de4: f32,
}

/// i32 slots at `E6B6F90+58` and `E6B6F90+5C`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SchedulerRecord {
    pub slot_58: i32,
    pub slot_5c: i32,
}
impl SchedulerRecord {
    /// 062EAF97..062EAFA4 / 062EAD05..062EAD12: `+5C` iff post-hook TLS flags `& 0x26 != 0`.
    pub fn select(&self, post_hook_tls_flags: u32) -> i32 {
        if post_hook_tls_flags & 0x26 != 0 {
            self.slot_5c
        } else {
            self.slot_58
        }
    }
}

/// Record-time inputs of normal vslot13 sampled at the actual event.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NormalRecordEvent {
    /// `i32[C042D18]`, `i32[CD74850]` (062EB02C/062EB048).
    pub depth_extent: [i32; 2],
    /// Raw `byte[B3D1808]` (062EAF17), not normalized.
    pub b3d1808: u8,
    /// TLS `[fs:0 - F0]` at 062EAF91.
    pub post_hook_tls_flags: u32,
    pub scheduler: SchedulerRecord,
    /// `u32[E7BB964]` (renderer frame epoch) at 062EB2AF; not a GPU completion.
    pub renderer_frame_epoch: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NormalRecord {
    /// Exactly the D0 bytes uploaded at 062EB342..346.
    pub a: ConstantBytes,
    /// Effective reset (A+64); the copied input's +3D now carries it for setup A.
    pub effective_reset: u8,
    /// Scheduler index used for the raw jitter read (E6B6F90+58/+5C selection).
    pub scheduler_index: usize,
}

/// Global sampler policy byte `0E392A44` and bias float `0E392A48`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SamplerGlobals {
    pub policy: u8,
    pub bias: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RepackedSampler {
    pub row: u8,
    /// Row copy passed to 0394D3F0 (create/update), after the optional +4 bias replacement.
    pub description: SamplerRow,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SamplerPublication {
    Unchanged,
    /// Every active row (`byte0 != 0`) of `0E391808[128]`, stride 0x24, in row order. The
    /// native sampler owner creates/reuses samplers from these and retains old leases.
    Repacked(Vec<RepackedSampler>),
}

/// One entry of the sorted `D0B5198` table (u32 hash, f32 value at +4).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingEntry {
    pub hash: u32,
    pub value_bits: u32,
}

/// Persistent native CPU state of the selected temporal owner.
#[derive(Clone, Debug)]
pub(crate) struct TemporalCpuOwner {
    /// owner `[B8,188)`.
    a: ConstantBytes,
    /// owner+A0 previous scale; constructor 0.0 (02AFC031), init 0.0 (062E94B5).
    previous_scale: f32,
    /// owner+A4 reset threshold; constructor bits 3E4CCCCD (02AFC031, 09AC0F90 lane 1).
    reset_threshold: f32,
    /// owner+A8 bias mode, +AC bias, +B0 setting bias, +B4 desired policy byte.
    /// Constructor zero (02AFC041/02AFC048).
    bias_mode: u32,
    bias: f32,
    bias_setting: f32,
    sampler_policy: u8,
    /// owner+44..+50; None until `owner_init`.
    extents: Option<OwnerExtents>,
    /// owner+C+8*s projection jitter, +1C previous projection, +24+8*s half delta.
    /// Not constructor-written; zero as BSS (owner B3D2DB0 sits in the B3D2000 BSS region).
    projection: [[f32; 2]; 2],
    projection_previous: [f32; 2],
    projection_delta: [[f32; 2]; 2],
    /// owner+190+16*i raw jitter ring (bits; ZW preserved). Constructor zero (02AFC0CB).
    raw_jitter: [[u32; 4]; 2],
    /// owner+1B0; constructor 3 (02AFC0D3).
    jitter_mode: u32,
    /// owner+1B4+4*i; constructor 0 (02AFC0E0). Written by the normal tail (062ECB75).
    sequence_slots: [u32; 2],
    sequence_modulus: u32,
}

impl Default for TemporalCpuOwner {
    fn default() -> Self {
        Self::constructed()
    }
}

impl TemporalCpuOwner {
    /// Constructor 02AFBFC0 state. Native device recreation must NOT call this again; the
    /// owner persists across rebuilds like the title object does.
    pub fn constructed() -> Self {
        Self {
            a: constructed_a(),
            previous_scale: 0.0,
            reset_threshold: f32::from_bits(lit::RESET_THRESHOLD_CONSTRUCTED),
            bias_mode: 0,
            bias: 0.0,
            bias_setting: 0.0,
            sampler_policy: 0,
            extents: None,
            projection: [[0.0; 2]; 2],
            projection_previous: [0.0; 2],
            projection_delta: [[0.0; 2]; 2],
            raw_jitter: [[0; 4]; 2],
            jitter_mode: 3,
            sequence_slots: [0; 2],
            sequence_modulus: SEQUENCE_MODULUS_CONSTRUCTED,
        }
    }

    pub fn a(&self) -> &ConstantBytes {
        &self.a
    }
    pub fn extents(&self) -> Option<OwnerExtents> {
        self.extents
    }
    pub fn previous_scale(&self) -> f32 {
        self.previous_scale
    }
    pub fn reset_threshold(&self) -> f32 {
        self.reset_threshold
    }
    pub fn bias(&self) -> (u32, f32, f32) {
        (self.bias_mode, self.bias, self.bias_setting)
    }
    pub fn sequence_modulus(&self) -> u32 {
        self.sequence_modulus
    }

    pub fn jitter_mode(&self) -> u32 {
        self.jitter_mode
    }
    pub fn raw_jitter(&self, index: usize) -> Option<[f32; 2]> {
        self.raw_jitter
            .get(index)
            .map(|e| [f32::from_bits(e[0]), f32::from_bits(e[1])])
    }
    pub fn projection_jitter(&self, scheduler_index: usize) -> Option<([f32; 2], [f32; 2])> {
        Some((
            *self.projection.get(scheduler_index)?,
            *self.projection_delta.get(scheduler_index)?,
        ))
    }

    /// Attested writers that are outside this evidence (owner+A4, +A8, +B4, +1B0): the parent
    /// passes values read from the live title owner, never guesses.
    pub fn adopt_reset_threshold(&mut self, owner_a4: f32) {
        self.reset_threshold = owner_a4;
    }
    pub fn adopt_bias_mode(&mut self, owner_a8: u32) {
        self.bias_mode = owner_a8;
    }
    pub fn adopt_sampler_policy(&mut self, owner_b4: u8) {
        self.sampler_policy = owner_b4;
    }
    pub fn adopt_jitter_mode(&mut self, owner_1b0: u32) {
        self.jitter_mode = owner_1b0;
    }
    pub fn adopt_extents(&mut self, extents: OwnerExtents) {
        self.extents = Some(extents);
    }

    /// Normal-tail write 062ECB43..062ECB75: owner+1B4[scheduler] = seq % owner+1C0, with the
    /// value returned by `TemporalProducer::normal_tail`.
    pub fn publish_sequence_slot(
        &mut self,
        scheduler: SchedulerRecord,
        post_hook_tls_flags: u32,
        value: u32,
    ) -> Result<()> {
        let s = ring_slot(scheduler.select(post_hook_tls_flags), "sequence slot")?;
        self.sequence_slots[s] = value;
        Ok(())
    }

    /// Init writes of 062E8040 ported here: owner+120 (A+68) at 062E81B9..C4, then the
    /// +DE4/bias/policy block 062E9411..062E94A8 (incl. repack), then owner+A0 = 0 at 062E94B5.
    pub fn owner_init(
        &mut self,
        init: OwnerInit,
        globals: &mut SamplerGlobals,
        rows: &[SamplerRow; SAMPLER_ROWS],
    ) -> SamplerPublication {
        self.extents = Some(init.extents);
        self.sequence_modulus = init_sequence_modulus(self.jitter_mode, init.extents);
        put_u32(&mut self.a, 0x68, u32::from(init.owner_9c == 2));
        // 062E9442: owner+B0 = value. Nonzero or NaN (jne/jp) selects mode 2 and bias=value.
        let de4 = init.settings_de4;
        self.bias_setting = de4;
        let new_bias = if de4 == 0.0 {
            match self.bias_mode {
                0 => {
                    self.bias = 0.0;
                    0.0
                }
                1 => {
                    let v = self.log2_ratio_bias(init.extents);
                    self.bias = v;
                    v
                }
                // 062E9874: stores xmm0, which is the +DE4 value (== B0) on this arm.
                2 => {
                    self.bias = de4;
                    de4
                }
                _ => self.bias,
            }
        } else {
            self.bias_mode = 2;
            self.bias = de4;
            de4
        };
        let published = publish_policy(self.sampler_policy, new_bias, globals, rows);
        self.previous_scale = 0.0;
        published
    }

    /// Normal-path sampler policy/bias mutation at 062EBAC5 (after the A upload, between
    /// recipe 6 and 0). Mode 0 -> +AC=+0; 1 -> log2f ratio - 1; 2 -> copy +B0; other -> keep.
    pub fn sampler_policy_event(
        &mut self,
        globals: &mut SamplerGlobals,
        rows: &[SamplerRow; SAMPLER_ROWS],
    ) -> Result<SamplerPublication> {
        let extents = self
            .extents
            .context("MissingPublication: temporal owner init (extents)")?;
        let new_bias = match self.bias_mode {
            0 => {
                self.bias = 0.0;
                0.0
            }
            1 => {
                let v = self.log2_ratio_bias(extents);
                self.bias = v;
                v
            }
            2 => {
                self.bias = self.bias_setting;
                self.bias_setting
            }
            _ => self.bias,
        };
        Ok(publish_policy(self.sampler_policy, new_bias, globals, rows))
    }

    /// 062ECDA5..062ECDBA: `f32(log2f(f32(i32 +44) / f32(i32 +4C)) + (-1.0))`.
    fn log2_ratio_bias(&self, e: OwnerExtents) -> f32 {
        let ratio = (e.render[0] as f32) / (e.output[0] as f32);
        ratio.log2() + f32::from_bits(lit::MINUS_ONE)
    }

    /// Settings vslot15 062ECF50, owner+16C (A+B4) and owner+170 (A+B8). For each, the first
    /// hash found by the original lower_bound wins, otherwise the old value is preserved.
    /// The four owner+34/+38/+3C/+40 setting pairs read by the same slot are NOT ported here.
    pub fn apply_settings_vslot15(&mut self, table: &[SettingEntry]) -> Result<()> {
        ensure!(
            table.len() <= usize::from(u16::MAX),
            "settings table count is u16[D0B51A0]"
        );
        for (off, keys) in [
            (0xB4usize, [0x0858_D88Du32, 0x08EB_39EA]),
            (0xB8, [0x5E15_6CA7, 0x689C_6BD5]),
        ] {
            if let Some(bits) = keys.iter().find_map(|&k| settings_lookup(table, k)) {
                put_u32(&mut self.a, off, bits);
            }
        }
        Ok(())
    }

    /// Persistent raw jitter producer 062EAB90.
    /// `jitter_index` = `i32[E6B6FE8]`; the projection slot uses the scheduler selection.
    /// Returns the raw XY written to owner+190+16*jitter_index.
    pub fn generate_jitter(
        &mut self,
        jitter_index: i32,
        scheduler: SchedulerRecord,
        post_hook_tls_flags: u32,
    ) -> Result<[f32; 2]> {
        let i = ring_slot(jitter_index, "jitter generation index E6B6FE8")?;
        let s = ring_slot(scheduler.select(post_hook_tls_flags), "projection slot")?;
        let seq = self.sequence_slots[i];
        let xy = match self.jitter_mode {
            1 => {
                // 062EACA9..062EACC3: qword [table + seq*8]; the original has no bound, and
                // seq >= 8 would read past the 64-byte stack copy.
                let e = lit::JITTER_TABLE
                    .get(seq as usize)
                    .with_context(|| format!("jitter mode1 sequence {seq} outside table"))?;
                [f32::from_bits(e[0]), f32::from_bits(e[1])]
            }
            3 => r2_jitter(seq),
            2 => {
                if seq == 0 {
                    [f32::from_bits(lit::MINUS_HALF); 2]
                } else {
                    let m = f32::from_bits(lit::MINUS_HALF);
                    [radical_inverse_2(seq) + m, radical_inverse_3(seq) + m]
                }
            }
            _ => [0.0, 0.0],
        };
        // 062EACE0 vblendps 0xC: XY replaced, ZW preserved.
        self.raw_jitter[i][0] = xy[0].to_bits();
        self.raw_jitter[i][1] = xy[1].to_bits();
        // 062EAD17..062EAD4C.
        let p = [
            xy[0] * f32::from_bits(lit::PROJECTION_SCALE[0]),
            xy[1] * f32::from_bits(lit::PROJECTION_SCALE[1]),
        ];
        let half = f32::from_bits(lit::HALF);
        self.projection[s] = p;
        self.projection_delta[s] = [
            (p[0] - self.projection_previous[0]) * half,
            (p[1] - self.projection_previous[1]) * half,
        ];
        self.projection_previous = p;
        Ok(xy)
    }

    /// Normal vslot13 062EAE60 from the copy at 062EAEC0 to the upload at 062EB342.
    /// `input` is the copied record; its +3D is updated to the effective reset in place
    /// (setup A's black substitution reads that copy). Returns the immutable A snapshot.
    pub fn record_normal(
        &mut self,
        input: &mut TemporalInput176,
        ev: &NormalRecordEvent,
    ) -> Result<NormalRecord> {
        // Fallible lookups first, so a refusal leaves owner and input untouched.
        let extents = self
            .extents
            .context("MissingPublication: temporal owner init (extents)")?;
        let s = ring_slot(
            ev.scheduler.select(ev.post_hook_tls_flags),
            "scheduler index E6B6F90",
        )?;

        // 062EAEC5..062EAF43 effective reset (ordered compare), A+64 at 062EB0A2.
        let x =
            input.apply_history_reset_to_a(&mut self.a, self.previous_scale, self.reset_threshold);
        let h = input.byte(0x3D);
        // 062EAF10..062EAF3C: (old & ~4) + (u32(raw byte) << 2), 32-bit wrap (lea).
        let old = get_u32(&self.a, 0x5C);
        put_u32(
            &mut self.a,
            0x5C,
            (old & 0xFFFF_FFFB).wrapping_add(u32::from(ev.b3d1808) << 2),
        );
        // 062EAF43.
        self.previous_scale = x;
        // 062EAF4C original +3E (the copy only differs at +3D), 062EAF58 copied +60.
        put_u32(&mut self.a, 0x60, u32::from(input.byte(0x3E)));
        let input60 = input.byte(0x60);
        put_u32(&mut self.a, 0x48, u32::from(input60));

        let one = f32::from_bits(lit::ONE);
        let rf = [extents.render[0] as f32, extents.render[1] as f32];
        let inv_r = [one / rf[0], one / rf[1]];
        let of = [extents.output[0] as f32, extents.output[1] as f32];
        let inv_o = [one / of[0], one / of[1]];
        // 062EAFF0.
        put_f32x4(&mut self.a, 0x00, [rf[0], rf[1], inv_r[0], inv_r[1]]);
        // 062EB017 (vmulps 1/render, output), 062EB023.
        let ratio = [inv_r[0] * of[0], inv_r[1] * of[1]];
        put_f32x4(&mut self.a, 0x20, [of[0], of[1], inv_o[0], inv_o[1]]);
        // 062EB02C..062EB066 depth.
        let df = [ev.depth_extent[0] as f32, ev.depth_extent[1] as f32];
        put_f32x4(&mut self.a, 0x10, [df[0], df[1], one / df[0], one / df[1]]);
        // 062EB06F raw jitter (not projection jitter).
        let j = self.raw_jitter[s];
        put_u32(&mut self.a, 0x40, j[0]);
        put_u32(&mut self.a, 0x44, j[1]);
        // 062EB080..062EB09B: copied input+50,+54,+58 raw bits, A+3C zero.
        let raw = input.bytes();
        self.a[0x30..0x3C].copy_from_slice(&raw[0x50..0x5C]);
        put_u32(&mut self.a, 0x3C, 0);

        // 062EB0BF..062EB269: nine separable products, no normalization.
        let jitter = [f32::from_bits(j[0]), f32::from_bits(j[1])];
        let weights = filter_weights(jitter, ratio);
        for (i, w) in weights.into_iter().enumerate() {
            put_f32(&mut self.a, 0x6C + 4 * i, w);
        }

        // 062EB272..062EB28B / 062ECCD6..062ECD90.
        if input60 == 0 {
            put_u32(&mut self.a, 0x54, 0);
            put_u32(&mut self.a, 0x58, 0);
            put_u32(&mut self.a, 0x4C, u32::MAX);
            put_u32(&mut self.a, 0x50, u32::MAX);
        } else {
            let low = raw[0xA0];
            let new = entity_lanes(low);
            for lane in 0..2 {
                let old = get_u32(&self.a, 0x4C + 4 * lane) as i32;
                let eq = if old == new[lane] { u32::MAX } else { 0 };
                put_u32(&mut self.a, 0x54 + 4 * lane, eq & lit::CONTINUITY);
            }
            put_u32(&mut self.a, 0x4C, new[0] as u32);
            put_u32(&mut self.a, 0x50, new[1] as u32);
        }

        // 062EB296..062EB2B5.
        for i in 0..4 {
            put_u32(&mut self.a, 0xC0 + 4 * i, lit::ONE_OVER_255);
        }
        put_u32(&mut self.a, 0xBC, ev.renderer_frame_epoch);

        Ok(NormalRecord {
            a: self.a,
            effective_reset: h,
            scheduler_index: s,
        })
    }
}

/// Owner ring slots (owner+190 16-byte jitter entries, +1B4 sequence, +C/+24 projection)
/// have two entries each; the next owner field follows directly (+1B0, +1BC, +1C, +34).
fn ring_slot(index: i32, what: &str) -> Result<usize> {
    match index {
        0 | 1 => Ok(index as usize),
        _ => bail!("{what} {index} outside the owner's two slots"),
    }
}

/// Global policy/bias compare and optional repack (062EBAE3..062EBB08, 062ECDC7..062ECE65;
/// init copy 062E9483..062E94A8, 062E97B1..062E9843).
fn publish_policy(
    owner_policy: u8,
    new_bias: f32,
    globals: &mut SamplerGlobals,
    rows: &[SamplerRow; SAMPLER_ROWS],
) -> SamplerPublication {
    let old_bias = globals.bias;
    let ordinary = |globals: &mut SamplerGlobals| -> bool {
        // vucomiss new, old; jne/jp -> store + repack.
        if new_bias == old_bias {
            false
        } else {
            globals.bias = new_bias;
            true
        }
    };
    let repack = if globals.policy != owner_policy {
        globals.policy = owner_policy;
        if old_bias == 0.0 {
            ordinary(globals)
        } else {
            // 062ECDDD: assign on not-equal or unordered (`!=` is true for NaN).
            if new_bias != old_bias {
                globals.bias = new_bias;
            }
            true
        }
    } else {
        ordinary(globals)
    };
    if !repack {
        return SamplerPublication::Unchanged;
    }
    let bias = globals.bias;
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if row[0] == 0 {
            continue;
        }
        let mut d = *row;
        // 062ECE26: ordered-equal zero keeps the row's own bias.
        if bias != 0.0 && (globals.policy != 1 || d[8] & 0x20 != 0) {
            d[4..8].copy_from_slice(&bias.to_le_bytes());
        }
        out.push(RepackedSampler {
            row: i as u8,
            description: d,
        });
    }
    SamplerPublication::Repacked(out)
}

/// lower_bound over (hash, value) with unsigned compare, as at 062ECF6C..062ECFAF.
fn settings_lookup(table: &[SettingEntry], key: u32) -> Option<u32> {
    let mut first = 0usize;
    let mut len = table.len();
    while len > 0 {
        let half = len >> 1;
        if table[first + half].hash >= key {
            len = half;
        } else {
            first += half + 1;
            len = len - half - 1;
        }
    }
    table
        .get(first)
        .filter(|e| e.hash == key)
        .map(|e| e.value_bits)
}

/// 062ECCD6..062ECD5A: low byte of input+A0 split into nibbles. A nonzero nibble n is admitted
/// iff unsigned byte `((n-1)^n) > (n-1)`; admitted -> `31 - lzcnt(n & -n)`, otherwise -1.
pub(crate) fn entity_lanes(low_byte: u8) -> [i32; 2] {
    fn lane(n: u8) -> i32 {
        let m1 = n.wrapping_sub(1);
        if n != 0 && (m1 ^ n) > m1 {
            let lowest = u32::from(n & n.wrapping_neg());
            31 - lowest.leading_zeros() as i32
        } else {
            -1
        }
    }
    [lane(low_byte & 0x0F), lane(low_byte >> 4)]
}

/// Nine products at A+6C in stencil order (062EB0BF..062EB250).
fn filter_weights(jitter: [f32; 2], ratio: [f32; 2]) -> [f32; 9] {
    let two = f32::from_bits(lit::TWO);
    let mut out = [0.0f32; 9];
    for (i, [sx, sy]) in lit::STENCIL.into_iter().enumerate() {
        let tx = sse_minss(abs_bits((sx as f32 + jitter[0]) * ratio[0]), two);
        let wx = filter_w(tx);
        let ty = sse_minss(abs_bits((sy as f32 + jitter[1]) * ratio[1]), two);
        let wy = filter_w(ty);
        out[i] = wy * wx;
    }
    out
}

fn filter_w(t: f32) -> f32 {
    // vucomisd eps, f64(t); ja -> 1.0 (ordered only).
    if f64::from_bits(lit::FILTER_EPS_F64) > f64::from(t) {
        return f32::from_bits(lit::ONE);
    }
    let a = t * f32::from_bits(lit::PI);
    let sa = a.sin();
    let b = t * f32::from_bits(lit::HALF_PI);
    let sb = b.sin();
    (sb * sa) / (b * a)
}

/// SSE minss: returns the second operand unless first < second (so NaN -> second).
fn sse_minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn abs_bits(v: f32) -> f32 {
    f32::from_bits(v.to_bits() & lit::ABS_MASK)
}

/// 062EABE4..062EAC13.
fn radical_inverse_2(index: u32) -> f32 {
    let mut denom = f32::from_bits(lit::TWO);
    let mut acc = 0.0f32;
    let mut n = index;
    loop {
        let term = ((n & 1) as i32 as f32) / denom;
        denom = denom + denom;
        acc = term + acc;
        let old = n;
        n = old >> 1;
        if old <= 1 {
            break acc;
        }
    }
}

/// 062EAC15..062EAC54 (0xAAAAAAAB multiply-shift is exact u32 division by 3).
fn radical_inverse_3(index: u32) -> f32 {
    let three = f32::from_bits(lit::THREE);
    let mut denom = three;
    let mut acc = 0.0f32;
    let mut n = index;
    loop {
        let q = n / 3;
        let r = n - 3 * q;
        let term = (r as i32 as f32) / denom;
        denom = denom * three;
        acc = term + acc;
        let old = n;
        n = q;
        if old <= 2 {
            break acc;
        }
    }
}

/// 062EAC67..062EACA3: fract_trunc(fma(f32(index), C, +0.5)) + (-0.5).
fn r2_jitter(index: u32) -> [f32; 2] {
    let f = index as f32;
    let half = f32::from_bits(lit::HALF);
    let m = f32::from_bits(lit::MINUS_HALF);
    let lane = |c: u32| {
        let v = f.mul_add(f32::from_bits(c), half);
        (v - v.trunc()) + m
    };
    [lane(lit::R2_SCALE[0]), lane(lit::R2_SCALE[1])]
}

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_f32(buf: &mut [u8], off: usize, v: f32) {
    put_u32(buf, off, v.to_bits());
}
fn put_f32x4(buf: &mut [u8], off: usize, v: [f32; 4]) {
    for (i, x) in v.into_iter().enumerate() {
        put_f32(buf, off + 4 * i, x);
    }
}
fn get_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

// ---------------------------------------------------------------------------------------
// Input176 assembler (`nested/input176.tsv`).
// ---------------------------------------------------------------------------------------

/// A field value plus the publication generation of the source it was read from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sourced<T> {
    pub value: T,
    pub generation: PublicationKey,
}

/// Raw guest engine integer (wrapper/registry/view identity). Never a Vulkan handle and never
/// dereferenced natively.
pub(crate) type EngineIdentity = u64;

/// Typed 176-byte copied input. Floats are carried as raw bits.
#[derive(Clone)]
pub(crate) struct Input176Fields {
    /// +00 tuple.G ?: tuple.A.
    pub source_wrapper: Sourced<EngineIdentity>,
    /// +08 [BF1A428].
    pub depth_wrapper: Sourced<EngineIdentity>,
    /// +10 [D6FABF8].
    pub sampled_depth_view: Sourced<EngineIdentity>,
    /// +18 [[D6FABC0]+8].
    pub registry_18: Sourced<EngineIdentity>,
    /// +20 [[B3D1858]+8].
    pub registry_20: Sourced<EngineIdentity>,
    /// +28 [D6FABE0] motion wrapper (not backing).
    pub motion_wrapper: Sourced<EngineIdentity>,
    /// +30 prior BF0DE50 bit0 ? [[BF0E718]+8] : [E769EF0].
    pub registry_30: Sourced<EngineIdentity>,
    /// +38 f32([E79118C]) * 1000.0f32, final bits.
    pub scale_38_bits: Sourced<u32>,
    /// +3C raw byte (also B3D2140).
    pub byte_3c: Sourced<u8>,
    /// +3D raw BF0E5F2[view] ^ 1 (see `raw_reset_byte`); reset forcing happens in record.
    pub raw_reset_3d: Sourced<u8>,
    /// +3E raw BF0E5F0[view].
    pub byte_3e: Sourced<u8>,
    /// +40 two raw f32 lanes DCC8350[sched*730+6D0].
    pub lanes_40_bits: Sourced<[u32; 2]>,
    /// +48 f32(DCC8350[sched*730+6D8]) * f32(3C8EFA35), final bits.
    pub value_48_bits: Sourced<u32>,
    /// +50 raw vector BF0E0F0[view*10] incl. the fourth lane.
    pub vector_50_bits: Sourced<[u32; 4]>,
    /// +60 raw gate byte (outer stack60).
    pub gate_60: Sourced<u8>,
    /// +68 optional registry (0 when the producer gate is off).
    pub optional_68: Sourced<EngineIdentity>,
    /// +70 [BF6DF20], +78 [BF6DF28].
    pub wrapper_70: Sourced<EngineIdentity>,
    pub companion_78: Sourced<EngineIdentity>,
    /// +80 optional registry [[BF6DD28]+8] or 0.
    pub optional_80: Sourced<EngineIdentity>,
    /// +88 [BF6DF30], +90 [BF6DF38].
    pub wrapper_88: Sourced<EngineIdentity>,
    pub companion_90: Sourced<EngineIdentity>,
    /// +98 optional sampled view [BF6DF40] or 0 (see `optional_view_98_selected`).
    pub optional_view_98: Sourced<EngineIdentity>,
    /// +A0 view mask, bits 0..5 (see `view_mask_a0`).
    pub view_mask_a0: Sourced<u32>,
    pub retained: Vec<Lease>,
}

impl Input176Fields {
    /// Last cited store site per field in `input176.tsv`.
    pub const SITES: [(usize, usize, u32); 23] = [
        (0x00, 8, 0x0384_20E5),
        (0x08, 8, 0x0384_20FD),
        (0x10, 8, 0x0384_2105),
        (0x18, 8, 0x0384_211D),
        (0x20, 8, 0x0384_2125),
        (0x28, 8, 0x0384_2147),
        (0x30, 8, 0x0384_2169),
        (0x38, 4, 0x0384_2178),
        (0x3C, 1, 0x0384_20BC),
        (0x3D, 1, 0x0384_2187),
        (0x3E, 1, 0x0384_219C),
        (0x40, 8, 0x0384_21B3),
        (0x48, 4, 0x0384_21EC),
        (0x50, 16, 0x0384_21F5),
        (0x60, 1, 0x0384_21FE),
        (0x68, 8, 0x0384_2205),
        (0x70, 8, 0x0384_220D),
        (0x78, 8, 0x0384_2215),
        (0x80, 8, 0x0384_221D),
        (0x88, 8, 0x0384_2233),
        (0x90, 8, 0x0384_223B),
        (0x98, 8, 0x0384_22B9),
        (0xA0, 4, 0x0384_2881),
    ];

    /// Exact 176-byte record; padding 3F, 4C..50, 61..68, A4..B0 stays zero.
    fn assemble(self) -> Result<TemporalInput176> {
        let mask = self.view_mask_a0.value;
        ensure!(mask & !0x3F == 0, "input+A0 carries bits beyond 0..5");
        if self.gate_60.value == 0 {
            ensure!(
                mask == 0 && self.optional_view_98.value == 0,
                "input+60==0 defines +A0 and +98 as zero"
            );
        }
        let mut b = [0u8; 176];
        let mut gens: Vec<PublicationKey> = Vec::with_capacity(Self::SITES.len());
        let mut q = |off: usize, v: EngineIdentity, g: PublicationKey, b: &mut [u8; 176]| {
            b[off..off + 8].copy_from_slice(&v.to_le_bytes());
            gens.push(g);
        };
        q(
            0x00,
            self.source_wrapper.value,
            self.source_wrapper.generation,
            &mut b,
        );
        q(
            0x08,
            self.depth_wrapper.value,
            self.depth_wrapper.generation,
            &mut b,
        );
        q(
            0x10,
            self.sampled_depth_view.value,
            self.sampled_depth_view.generation,
            &mut b,
        );
        q(
            0x18,
            self.registry_18.value,
            self.registry_18.generation,
            &mut b,
        );
        q(
            0x20,
            self.registry_20.value,
            self.registry_20.generation,
            &mut b,
        );
        q(
            0x28,
            self.motion_wrapper.value,
            self.motion_wrapper.generation,
            &mut b,
        );
        q(
            0x30,
            self.registry_30.value,
            self.registry_30.generation,
            &mut b,
        );
        let mut tail: Vec<PublicationKey> = Vec::new();
        put_u32(&mut b, 0x38, self.scale_38_bits.value);
        tail.push(self.scale_38_bits.generation);
        b[0x3C] = self.byte_3c.value;
        tail.push(self.byte_3c.generation);
        b[0x3D] = self.raw_reset_3d.value;
        tail.push(self.raw_reset_3d.generation);
        b[0x3E] = self.byte_3e.value;
        tail.push(self.byte_3e.generation);
        put_u32(&mut b, 0x40, self.lanes_40_bits.value[0]);
        put_u32(&mut b, 0x44, self.lanes_40_bits.value[1]);
        tail.push(self.lanes_40_bits.generation);
        put_u32(&mut b, 0x48, self.value_48_bits.value);
        tail.push(self.value_48_bits.generation);
        for (i, w) in self.vector_50_bits.value.into_iter().enumerate() {
            put_u32(&mut b, 0x50 + 4 * i, w);
        }
        tail.push(self.vector_50_bits.generation);
        b[0x60] = self.gate_60.value;
        tail.push(self.gate_60.generation);
        for (off, f) in [
            (0x68usize, &self.optional_68),
            (0x70, &self.wrapper_70),
            (0x78, &self.companion_78),
            (0x80, &self.optional_80),
            (0x88, &self.wrapper_88),
            (0x90, &self.companion_90),
            (0x98, &self.optional_view_98),
        ] {
            b[off..off + 8].copy_from_slice(&f.value.to_le_bytes());
            tail.push(f.generation);
        }
        put_u32(&mut b, 0xA0, mask);
        tail.push(self.view_mask_a0.generation);
        gens.extend(tail);
        ensure!(gens.len() == Self::SITES.len(), "input176 field count");
        let provenance = Self::SITES
            .iter()
            .zip(gens)
            .map(|(&(offset, length, source_site), generation)| InputOrigin {
                offset,
                length,
                source_site,
                generation,
            })
            .collect();
        TemporalInput176::capture(b, provenance, self.retained)
    }
}

/// Raw non-renderer CPU inputs captured at the exact outer producer event. No renderer context
/// mirror is consulted. Weak-callback callers supply the flags/row re-sampled at the final arm.
pub(crate) struct OuterInputEvent {
    pub source_generation: PublicationKey,
    pub elapsed: f32,               // E79118C
    pub camera_scale: f32,          // selected DCC8350+6D8
    pub history_byte: u8,           // BF0E5F2[view]
    pub eligible_row_nonzero: bool, // BED1F90[scheduler*38+10]
    pub owner_753: u8,              // [D4E5ED8]+753
    pub stack_3e: u8,               // BF0E388, NOT copied input3E
    pub override_disable: u8,       // E3BDD41
    pub override_enable: u8,        // B3D2128
    pub selected_title_mode: u32,   // B3D2130 (native policy stays separate)
    pub final_tls_flags: u32,
    pub bed1f80_85: [u8; 6],
    pub bed1f86: u8,
    pub view_counts: [i32; 6],
}
/// Produce final outer arithmetic/selection and pack exactly176B. The input field set contains
/// current candidate real registries/views; unselected optional fields are zeroed by their exact
/// producer gates, not supplied as fake images. Pointer origins keep their own allocation epochs.
/// # Safety
/// Caller owns one serialized view/scheduler capture. Every source pointer in `fields` came
/// from the named original publication in input176.tsv and its retained owner; all scalar fields
/// and `event` belong to that same call (different resource generations are allowed). Optional
/// candidates were acquired with their generation/lease before this call, never separately looked up.
pub(crate) unsafe fn capture_outer_input(
    mut fields: Input176Fields,
    event: OuterInputEvent,
) -> Result<TemporalInput176> {
    let g = event.source_generation;
    ensure!(
        g.device_epoch != 0 && g.owner_instance != 0 && g.generation != 0,
        "missing outer CPU capture identity"
    );
    fields.scale_38_bits = Sourced {
        value: (event.elapsed * f32::from_bits(0x447a0000)).to_bits(),
        generation: g,
    };
    fields.value_48_bits = Sourced {
        value: (event.camera_scale * f32::from_bits(0x3c8efa35)).to_bits(),
        generation: g,
    };
    fields.raw_reset_3d = Sourced {
        value: raw_reset_byte(event.history_byte),
        generation: g,
    };
    let eligible = event.eligible_row_nonzero && event.owner_753 == 1;
    let gate = if !eligible {
        0
    } else if event.stack_3e == 0 && event.override_disable == 0 && event.override_enable != 0 {
        u8::from(event.selected_title_mode >= 2)
    } else {
        1
    };
    fields.gate_60 = Sourced {
        value: gate,
        generation: g,
    };
    if !eligible {
        fields.optional_68.value = 0;
        fields.optional_80.value = 0;
    }
    if !optional_view_98_selected(
        gate,
        event.final_tls_flags,
        event.bed1f80_85,
        event.bed1f86,
        event.eligible_row_nonzero,
    ) {
        fields.optional_view_98.value = 0;
    }
    fields.view_mask_a0 = Sourced {
        value: view_mask_a0(gate, event.view_counts),
        generation: g,
    };
    // Every current scalar generation is checked for the device; resource epochs need not equal.
    let result = fields.assemble()?;
    ensure!(
        result
            .provenance
            .iter()
            .all(|p| p.generation.device_epoch == g.device_epoch),
        "GenerationChanged: outer source capture device"
    );
    Ok(result)
}

/// +3D: `BF0E5F2[view_idx] xor 1` (03842171..87).
pub(crate) fn raw_reset_byte(bf0e5f2_view: u8) -> u8 {
    bf0e5f2_view ^ 1
}

/// +A0: zero when input60 == 0; otherwise bit i iff the signed dword at
/// view+(4C54/54F4/5D94/6634/6ED4/7774)[i] > 0.
pub(crate) fn view_mask_a0(input60: u8, view_counts: [i32; 6]) -> u32 {
    if input60 == 0 {
        return 0;
    }
    view_counts
        .iter()
        .enumerate()
        .filter(|(_, c)| **c > 0)
        .fold(0, |m, (i, _)| m | (1 << i))
}

/// +98 normal weak-null route: input60 == 0 -> absent. TLS flags (the value actually sampled
/// on that route) `& 6 == 0`: any BED1F80..85 byte != 0 or BED1F86 == 1; otherwise the
/// scheduler row `BED1F90[idx*38+10] != 0` (row index from E6B6F90+58/+5C).
pub(crate) fn optional_view_98_selected(
    input60: u8,
    tls_flags: u32,
    bed1f80_85: [u8; 6],
    bed1f86: u8,
    scheduler_row_nonzero: bool,
) -> bool {
    if input60 == 0 {
        return false;
    }
    if tls_flags & 6 == 0 {
        bed1f80_85.iter().any(|b| *b != 0) || bed1f86 == 1
    } else {
        scheduler_row_nonzero
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: PublicationKey = PublicationKey {
        device_epoch: 1,
        owner_instance: 1,
        generation: 1,
    };

    #[test]
    fn live_init_modulus_follows_scaled_width_not_submit_count() {
        let extents = OwnerExtents {
            render: [1280, 720],
            output: [2560, 1440],
        };
        assert_eq!(init_sequence_modulus(1, extents), 8);
        assert_eq!(init_sequence_modulus(3, extents), 32);
        assert_eq!(
            init_sequence_modulus(
                2,
                OwnerExtents {
                    render: [1920, 1080],
                    output: [1920, 1080]
                }
            ),
            8
        );
        assert_eq!(
            init_sequence_modulus(
                3,
                OwnerExtents {
                    render: [0, 0],
                    output: [0, 0]
                }
            ),
            0
        );
    }

    fn s<T>(value: T) -> Sourced<T> {
        Sourced {
            value,
            generation: KEY,
        }
    }

    fn fields(gate60: u8, mask: u32, x48: f32, raw3d: u8, v50: [u32; 4]) -> Input176Fields {
        Input176Fields {
            source_wrapper: s(0x1000),
            depth_wrapper: s(0x1008),
            sampled_depth_view: s(0x1010),
            registry_18: s(0x1018),
            registry_20: s(0x1020),
            motion_wrapper: s(0x1028),
            registry_30: s(0x1030),
            scale_38_bits: s(0x447A_0000),
            byte_3c: s(0),
            raw_reset_3d: s(raw3d),
            byte_3e: s(0),
            lanes_40_bits: s([0x3F00_0000, 0xBF00_0000]),
            value_48_bits: s(x48.to_bits()),
            vector_50_bits: s(v50),
            gate_60: s(gate60),
            optional_68: s(0),
            wrapper_70: s(0x1070),
            companion_78: s(0x1078),
            optional_80: s(0),
            wrapper_88: s(0x1088),
            companion_90: s(0x1090),
            optional_view_98: s(0),
            view_mask_a0: s(mask),
            retained: Vec::new(),
        }
    }

    fn rows() -> [SamplerRow; SAMPLER_ROWS] {
        [[0u8; SAMPLER_ROW_BYTES]; SAMPLER_ROWS]
    }

    fn owner(render: [i32; 2], output: [i32; 2]) -> TemporalCpuOwner {
        let mut o = TemporalCpuOwner::constructed();
        let mut g = SamplerGlobals {
            policy: 0,
            bias: 0.0,
        };
        o.owner_init(
            OwnerInit {
                extents: OwnerExtents { render, output },
                owner_9c: 2,
                settings_de4: 0.0,
            },
            &mut g,
            &rows(),
        );
        o
    }

    fn event(flags: u32, b3d1808: u8) -> NormalRecordEvent {
        NormalRecordEvent {
            depth_extent: [1024, 512],
            b3d1808,
            post_hook_tls_flags: flags,
            scheduler: SchedulerRecord {
                slot_58: 0,
                slot_5c: 1,
            },
            renderer_frame_epoch: 0xDEAD_BEEF,
        }
    }

    fn f(a: &ConstantBytes, off: usize) -> f32 {
        f32::from_bits(get_u32(a, off))
    }

    #[test]
    fn constructed_a_matches_initial_json() {
        let a = constructed_a();
        let mut expect = [0u8; CONSTANT_LEN];
        expect[0x4C..0x54].fill(0xFF);
        expect[0x5C] = 3;
        expect[0x90..0xA0].copy_from_slice(&[
            0x66, 0x66, 0x66, 0x3F, 0xEC, 0x51, 0x78, 0x3F, 0, 0, 0x80, 0x3F, 0, 0, 0x80, 0x3F,
        ]);
        expect[0xA0..0xA8].copy_from_slice(&[0x0A, 0xD7, 0xA3, 0x3C, 1, 0, 0, 0]);
        expect[0xA8..0xB8].copy_from_slice(&[
            0, 0, 0, 0x3F, 0xFA, 0x7E, 0xAA, 0x3E, 0, 0, 0x80, 0x3F, 0, 0, 0x80, 0x3F,
        ]);
        assert_eq!(a, expect);
    }

    #[test]
    fn b208_exact_recipe() {
        let b = nested_b208([1920, 1080], [3840, 2160]);
        assert_eq!(f(&b, 0x00), 1920.0);
        assert_eq!(f(&b, 0x04), 1080.0);
        assert_eq!(get_u32(&b, 0x08), (1.0f32 / 1920.0).to_bits());
        assert_eq!(get_u32(&b, 0x0C), (1.0f32 / 1080.0).to_bits());
        assert!(b[0x10..0x20].iter().all(|x| *x == 0));
        assert_eq!(f(&b, 0x20), 3840.0);
        assert_eq!(f(&b, 0x24), 2160.0);
        assert_eq!(get_u32(&b, 0x2C), (1.0f32 / 2160.0).to_bits());
        assert!(b[0x30..0x4C].iter().all(|x| *x == 0));
        assert_eq!(&b[0x4C..0x54], &[0xFF; 8]);
        assert!(b[0x54..0x5C].iter().all(|x| *x == 0));
        assert_eq!(get_u32(&b, 0x5C), 3);
        assert!(b[0x60..0x90].iter().all(|x| *x == 0));
        assert_eq!(get_u32(&b, 0x90), 0x3F66_6666);
        assert_eq!(get_u32(&b, 0xA0), 0x3CA3_D70A);
        assert_eq!(get_u32(&b, 0xA4), 1);
        assert_eq!(get_u32(&b, 0xAC), 0x3EAA_7EFA);
        assert!(b[0xB8..0xD0].iter().all(|x| *x == 0));
        // B is not A: no persistent/entity/filter state leaks in.
        assert_ne!(b, constructed_a());
    }

    #[test]
    fn entity_nibbles_single_bit_only() {
        let expect = [-1, 0, 1, -1, 2, -1, -1, -1, 3, -1, -1, -1, -1, -1, -1, -1];
        for n in 0u8..16 {
            assert_eq!(entity_lanes(n)[0], expect[n as usize], "low nibble {n}");
            assert_eq!(
                entity_lanes(n << 4)[1],
                expect[n as usize],
                "high nibble {n}"
            );
        }
    }

    #[test]
    fn record_entity_continuity_and_gate() {
        let mut o = owner([1024, 512], [1024, 512]);
        let v = [0; 4];
        let mut inp = fields(1, 0x21, 0.0, 0, v).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        // old (-1,-1) vs new (0,1): no continuity.
        assert_eq!(get_u32(&r.a, 0x4C) as i32, 0);
        assert_eq!(get_u32(&r.a, 0x50) as i32, 1);
        assert_eq!(get_u32(&r.a, 0x54), 0);
        assert_eq!(get_u32(&r.a, 0x58), 0);
        // Same selection: 0.9 bits, not 1.
        let mut inp = fields(1, 0x21, 0.0, 0, v).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(get_u32(&r.a, 0x54), 0x3F66_6666);
        assert_eq!(get_u32(&r.a, 0x58), 0x3F66_6666);
        // Multi-bit low nibble 3 -> -1, not lowest bit.
        let mut inp = fields(1, 0x03, 0.0, 0, v).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(get_u32(&r.a, 0x4C) as i32, -1);
        assert_eq!(get_u32(&r.a, 0x50) as i32, -1);
        assert_eq!(get_u32(&r.a, 0x54), 0);
        // input60 == 0: both -1, both continuity zero, A+48 == 0.
        let mut inp = fields(0, 0, 0.0, 0, v).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(get_u32(&r.a, 0x48), 0);
        assert_eq!(get_u32(&r.a, 0x4C), u32::MAX);
        assert_eq!(get_u32(&r.a, 0x54), 0);
        assert_eq!(get_u32(&r.a, 0x58), 0);
    }

    #[test]
    fn record_reset_is_ordered_and_separate_from_integer_flag() {
        let mut o = owner([1024, 512], [1024, 512]);
        assert_eq!(get_u32(o.a(), 0x68), 1);
        let mut inp = fields(1, 0, 0.5, 0, [0; 4]).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(r.effective_reset, 1);
        assert_eq!(inp.byte(0x3D), 1);
        assert_eq!(get_u32(&r.a, 0x64), 1);
        assert_eq!(get_u32(&r.a, 0x68), 1);
        assert_eq!(o.previous_scale(), 0.5);
        let mut inp = fields(1, 0, 0.5, 0, [0; 4]).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(get_u32(&r.a, 0x64), 0);
        // NaN never forces a reset.
        let mut inp = fields(1, 0, f32::NAN, 0, [0; 4]).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(get_u32(&r.a, 0x64), 0);
        // Raw nonzero h is kept unnormalized when the compare is false.
        let mut inp = fields(1, 0, 0.5, 7, [0; 4]).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0)).unwrap();
        assert_eq!(get_u32(&r.a, 0x64), 7);
    }

    #[test]
    fn record_flags_word_and_raw_lanes() {
        let mut o = owner([1024, 512], [2048, 1024]);
        let v = [0x3F80_0000, 0x4000_0000, 0x4040_0000, 0x7FC0_1234];
        let mut inp = fields(1, 0, 0.0, 0, v).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 1)).unwrap();
        assert_eq!(get_u32(&r.a, 0x5C), 7);
        assert_eq!(&r.a[0x30..0x3C], &inp.bytes()[0x50..0x5C]);
        assert_eq!(get_u32(&r.a, 0x3C), 0);
        assert_eq!(get_u32(&r.a, 0xBC), 0xDEAD_BEEF);
        for i in 0..4 {
            assert_eq!(get_u32(&r.a, 0xC0 + 4 * i), 0x3B80_8081);
        }
        assert_eq!(f(&r.a, 0x20), 2048.0);
        assert_eq!(f(&r.a, 0x10), 1024.0);
        let mut inp = fields(1, 0, 0.0, 0, v).assemble().unwrap();
        let r = o.record_normal(&mut inp, &event(0, 0xFF)).unwrap();
        assert_eq!(get_u32(&r.a, 0x5C), 3 + (0xFF << 2));
    }

    #[test]
    fn filter_order_clamp_and_no_normalization() {
        let w = |t: f32| filter_w(t);
        // jitter (0.5, 0), ratio 1: pair1 (-1,0) = W(0)*W(0.5); pair3 (0,-1) = W(1)*W(0.5).
        let out = filter_weights([0.5, 0.0], [1.0, 1.0]);
        assert_eq!(out[1].to_bits(), (1.0f32 * w(0.5)).to_bits());
        assert_eq!(out[3].to_bits(), (w(1.0) * w(0.5)).to_bits());
        assert!(out[3].abs() < 1e-6 && out[1] > 0.5);
        let out = filter_weights([0.5, 0.5], [1.0, 1.0]);
        let sum: f32 = out.iter().sum();
        assert!((sum - 1.0).abs() > 1e-3, "no normalization sum");
        // Center with zero jitter is exactly 1.0 (near-zero branch).
        assert_eq!(filter_weights([0.0, 0.0], [1.0, 1.0])[4], 1.0);
        // Large and NaN jitter both clamp to t = 2.0 (minss second operand).
        let big = filter_weights([100.0, 0.0], [1.0, 1.0]);
        let nan = filter_weights([f32::NAN, 0.0], [1.0, 1.0]);
        for i in 0..9 {
            assert_eq!(big[i].to_bits(), nan[i].to_bits());
        }
    }

    #[test]
    fn jitter_modes() {
        let sched = SchedulerRecord {
            slot_58: 0,
            slot_5c: 1,
        };
        let mut o = TemporalCpuOwner::constructed();
        o.raw_jitter[0][2] = 0x1234_5678;
        o.adopt_jitter_mode(2);
        assert_eq!(o.generate_jitter(0, sched, 0).unwrap(), [-0.5, -0.5]);
        assert_eq!(o.raw_jitter[0][2], 0x1234_5678);
        let (p, d) = o.projection_jitter(0).unwrap();
        assert_eq!(p, [-1.0, 1.0]);
        assert_eq!(d, [-0.5, 0.5]);
        o.publish_sequence_slot(sched, 0, 1).unwrap();
        let xy = o.generate_jitter(0, sched, 0).unwrap();
        assert_eq!(xy[0], 0.0);
        assert_eq!(xy[1], (1.0f32 / 3.0) + -0.5);
        o.adopt_jitter_mode(1);
        assert_eq!(o.generate_jitter(0, sched, 0).unwrap(), [-0.0625, 0.1875]);
        o.publish_sequence_slot(sched, 0, 9).unwrap();
        assert!(o.generate_jitter(0, sched, 0).is_err());
        o.adopt_jitter_mode(7);
        assert_eq!(o.generate_jitter(0, sched, 0x20).unwrap(), [0.0, 0.0]);
        assert!(o.generate_jitter(2, sched, 0).is_err());
        o.adopt_jitter_mode(3);
        o.publish_sequence_slot(sched, 0, 0).unwrap();
        // index 0: fract(0.5) - 0.5 = 0.
        assert_eq!(o.generate_jitter(0, sched, 0).unwrap(), [0.0, 0.0]);
    }

    #[test]
    fn settings_first_hash_wins_else_preserve() {
        let mut o = TemporalCpuOwner::constructed();
        let t = [
            SettingEntry {
                hash: 0x0858_D88D,
                value_bits: 0x4000_0000,
            },
            SettingEntry {
                hash: 0x08EB_39EA,
                value_bits: 0x4040_0000,
            },
            SettingEntry {
                hash: 0x689C_6BD5,
                value_bits: 0x4080_0000,
            },
        ];
        o.apply_settings_vslot15(&t).unwrap();
        assert_eq!(get_u32(o.a(), 0xB4), 0x4000_0000);
        assert_eq!(get_u32(o.a(), 0xB8), 0x4080_0000);
        o.apply_settings_vslot15(&[]).unwrap();
        assert_eq!(get_u32(o.a(), 0xB4), 0x4000_0000);
    }

    #[test]
    fn sampler_policy_publication() {
        let mut r = rows();
        r[3][0] = 1;
        r[3][4..8].copy_from_slice(&0.25f32.to_le_bytes());
        r[5][0] = 1;
        r[5][8] = 0x20;
        let mut g = SamplerGlobals {
            policy: 0,
            bias: 0.0,
        };
        // Same policy, both zero: no repack.
        assert_eq!(
            publish_policy(0, 0.0, &mut g, &r),
            SamplerPublication::Unchanged
        );
        // Policy change with old bias 0 and equal new bias: ordinary compare skips.
        assert_eq!(
            publish_policy(1, 0.0, &mut g, &r),
            SamplerPublication::Unchanged
        );
        assert_eq!(g.policy, 1);
        // Bias change under policy 1: only rows with byte8 bit 0x20 get the bias.
        let SamplerPublication::Repacked(out) = publish_policy(1, -1.0, &mut g, &r) else {
            panic!("repack expected");
        };
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].row, 3);
        assert_eq!(&out[0].description[4..8], &0.25f32.to_le_bytes());
        assert_eq!(&out[1].description[4..8], &(-1.0f32).to_le_bytes());
        // Policy change with old nonzero bias repacks even when the bias is equal.
        let SamplerPublication::Repacked(out) = publish_policy(0, -1.0, &mut g, &r) else {
            panic!("repack expected");
        };
        assert_eq!(&out[0].description[4..8], &(-1.0f32).to_le_bytes());
        assert_eq!(g.bias, -1.0);
    }

    #[test]
    fn init_de4_selects_mode2() {
        let mut o = TemporalCpuOwner::constructed();
        let mut g = SamplerGlobals {
            policy: 0,
            bias: 0.0,
        };
        o.owner_init(
            OwnerInit {
                extents: OwnerExtents {
                    render: [1024, 512],
                    output: [2048, 1024],
                },
                owner_9c: 0,
                settings_de4: f32::NAN,
            },
            &mut g,
            &rows(),
        );
        assert_eq!(o.bias().0, 2);
        assert_eq!(get_u32(o.a(), 0x68), 0);
        assert_eq!(o.previous_scale(), 0.0);
        o.adopt_bias_mode(1);
        o.sampler_policy_event(&mut g, &rows()).unwrap();
        assert_eq!(o.bias().1, -2.0);
    }

    #[test]
    fn input_assembler_provenance_and_padding() {
        let inp = fields(1, 0x3F, 0.0, 1, [0; 4]).assemble().unwrap();
        assert_eq!(inp.provenance.len(), 23);
        assert_eq!(inp.bytes()[0x3D], 1);
        assert!(fields(1, 0x40, 0.0, 0, [0; 4]).assemble().is_err());
        assert!(fields(0, 0x01, 0.0, 0, [0; 4]).assemble().is_err());
        assert_eq!(view_mask_a0(1, [1, 0, -1, 5, 0, 2]), 0b10_1001);
        assert_eq!(view_mask_a0(0, [1; 6]), 0);
        assert_eq!(raw_reset_byte(0), 1);
        assert!(optional_view_98_selected(
            1,
            0,
            [0, 0, 0, 0, 0, 0],
            1,
            false
        ));
        assert!(!optional_view_98_selected(1, 2, [1; 6], 1, false));
        assert!(!optional_view_98_selected(0, 0, [1; 6], 1, true));
    }
}
