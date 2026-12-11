//! Pure CPU kernels for the deferred-lighting worklist outputs: depth bins +
//! f16 normalization footer, the two flag bitsets, and the double-buffered
//! light history (previous/current/aux slots).
//!
//! Contract: `docs/engine/native-firstframe-lightpost-contracts/lighting-worklist-cut.md`
//! lines 15-20 (ELF `062F6D30`, `062F7526-76DA`, `062F7B3F-7BA6`).
//!
//! Bins/flags/history kernels plus the original-CPU-sort gather boundary below.
//! No GPU commands, heap descriptor arithmetic or renderer continuation. The
//! native N1 packer remains a separate, checked admission requirement.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// Maximum number of selected lights (384 x 512 record ring).
pub const MAX_WORKLIST_LIGHTS: usize = 384;
/// Number of depth bins.
pub const DEPTH_BIN_COUNT: usize = 1024;
/// Copied byte length: 1024 packed RG16 texels + one f16 footer.
pub const BINS_COPY_BYTES: usize = 0x1002;
/// Byte offset of the f16 footer.
pub const BINS_FOOTER_OFFSET: usize = 0x1000;
/// Initial low halfword (earliest ordinal, signed min).
pub const BIN_LOW_INIT: i16 = 384;
/// Initial high halfword (latest ordinal, signed max).
pub const BIN_HIGH_INIT: i16 = 0;
/// Words per flags bitset (384 / 32).
pub const FLAG_WORDS: usize = 12;

/// One already-selected, already-sorted semantic light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SortedLight {
    /// `z - r` (sort comparator quantity).
    pub z_minus_r: f32,
    /// `z + r` (folded into `M`).
    pub z_plus_r: f32,
    /// `L.u32@0x7C`.
    pub flags124: u32,
    /// `L.f32@0x338`.
    pub scalar338: f32,
    /// `L.u8@0x3C2`.
    pub byte3c2: u8,
    /// `L+0x340` light key.
    pub key: u64,
    /// Engine slot (`E414F0` result or -1), supplied by the caller.
    pub engine_slot: i32,
    /// Override `p` (`BE77800==1 && bit(BE77700[b], idx)`).
    pub override_p: bool,
    /// `L.u32@0x80` (flags128).
    pub flags128: u32,
    /// Signed `BE77100[384*b+idx]` halfword, used only when `override_p`.
    pub aux_word: i16,
}

/// Sorted input. `max_z_plus_r` is the original sort's running max `M`; it is
/// taken as given (no re-derivation, no tie or NaN ordering invented here).
#[derive(Clone, Copy, Debug)]
pub struct SortedWorklistInput<'a> {
    pub max_z_plus_r: f32,
    pub lights: &'a [SortedLight],
}

/// Per-light slot outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightSlots {
    pub previous_slot: i32,
    pub current_slot: i32,
    pub aux_slot: i32,
}

/// Exact published CPU data (before any GPU upload).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorklistOutputs {
    /// Exactly `0x1002` bytes: 1024 x (u16 low, u16 high) LE, then f16 LE.
    pub bins: [u8; BINS_COPY_BYTES],
    /// `B9AAB20` bitset.
    pub flags_a: [u32; FLAG_WORDS],
    /// `B9AAB28` bitset.
    pub flags_b: [u32; FLAG_WORDS],
    pub slots: Vec<LightSlots>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorklistError {
    TooManyLights { count: usize },
    StalePrepared { expected: u64, found: u64 },
    ForeignHistory,
    HistoryVersionExhausted,
}

impl fmt::Display for WorklistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForeignHistory => write!(f, "prepared worklist belongs to another history owner"),
            Self::HistoryVersionExhausted => write!(f, "light history version exhausted"),
            Self::TooManyLights { count } => {
                write!(
                    f,
                    "worklist has {count} lights, maximum is {MAX_WORKLIST_LIGHTS}"
                )
            }
            Self::StalePrepared { expected, found } => write!(
                f,
                "stale prepared worklist: history version {found}, prepared against {expected}"
            ),
        }
    }
}

impl std::error::Error for WorklistError {}

// ---------------------------------------------------------------------------
// Scalar primitives
// ---------------------------------------------------------------------------

/// SSE `minss(a, b)`: returns `b` when unordered or equal.
#[inline]
pub fn sse_min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// SSE `maxss(a, b)`: returns `b` when unordered or equal.
#[inline]
pub fn sse_max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// `cvttss2si` (32-bit): truncate; NaN / out of range gives `i32::MIN`.
#[inline]
pub fn cvttss2si(x: f32) -> i32 {
    if x.is_nan() || x >= 2_147_483_648.0 || x < -2_147_483_648.0 {
        i32::MIN
    } else {
        x as i32
    }
}

/// `VCVTPS2PH imm=3` (round toward zero, MXCSR ignored). Overflow saturates
/// to the largest finite half; infinities stay infinite; NaNs are quieted.
pub fn f32_to_f16_toward_zero(f: f32) -> u16 {
    let bits = f.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let man = bits & 0x007F_FFFF;
    if exp == 0xFF {
        if man == 0 {
            return sign | 0x7C00;
        }
        return sign | 0x7E00 | ((man >> 13) as u16 & 0x03FF);
    }
    let e = exp - 127 + 15;
    if e >= 31 {
        return sign | 0x7BFF;
    }
    if e >= 1 {
        return sign | ((e as u16) << 10) | (man >> 13) as u16;
    }
    let shift = 14 - e;
    if shift >= 24 || exp == 0 {
        return sign;
    }
    sign | (((1u32 << 23) | man) >> shift) as u16
}

/// Original pre-address clamp, C62F7598..75E3: only an ordered-negative
/// normalized float forces zero. NaN's integer-indefinite remains negative
/// through the original early range comparison.
fn source_depth_bin(x: f32, inv_m: f32) -> i32 {
    let normalized = x * inv_m;
    let raw = cvttss2si(1024.0 * sse_min(1.0, normalized));
    if normalized < 0.0 { 0 } else { raw.min(1023) }
}

/// Final nonnegative address clamp only; the original production range gate
/// must run first (see build_depth_bins), particularly for unordered far depth.
/// `bin(x) = clamp(cvttss2si(f32(1024 * min(1, f32(x * invM)))), 0, 1023)`.
#[inline]
pub fn depth_bin(x: f32, inv_m: f32) -> usize {
    let normalized = x * inv_m;
    let m = sse_min(1.0, normalized);
    let raw = cvttss2si(1024.0 * m);
    raw.clamp(0, (DEPTH_BIN_COUNT - 1) as i32) as usize
}

// ---------------------------------------------------------------------------
// Bins / flags
// ---------------------------------------------------------------------------

/// Build the exact `0x1002`-byte bins + footer image.
pub fn build_depth_bins(
    input: &SortedWorklistInput<'_>,
) -> Result<[u8; BINS_COPY_BYTES], WorklistError> {
    check_count(input.lights.len())?;
    let inv_m = 1.0f32 / input.max_z_plus_r;
    let mut low = [BIN_LOW_INIT; DEPTH_BIN_COUNT];
    let mut high = [BIN_HIGH_INIT; DEPTH_BIN_COUNT];
    for (i, l) in input.lights.iter().enumerate() {
        let near = source_depth_bin(l.z_minus_r, inv_m);
        let far = source_depth_bin(l.z_plus_r, inv_m);
        // C62F7606..7615 compares near against max(far,0) BEFORE clamping
        // near for addressing. Do not silently clamp an unordered far to bin0.
        if near > far.max(0) {
            continue;
        }
        let lo = near.max(0);
        // C62F7637/763A CMOVLE replaces far by lo when far<=lo:
        // the inclusive end is max(far,lo), including unordered far at bin0.
        let hi = far.max(lo);
        let ord = i as i16;
        for b in lo as usize..=hi as usize {
            low[b] = low[b].min(ord);
            high[b] = high[b].max(ord);
        }
    }
    let mut out = [0u8; BINS_COPY_BYTES];
    for b in 0..DEPTH_BIN_COUNT {
        out[b * 4..b * 4 + 2].copy_from_slice(&(low[b] as u16).to_le_bytes());
        out[b * 4 + 2..b * 4 + 4].copy_from_slice(&(high[b] as u16).to_le_bytes());
    }
    let half = f32_to_f16_toward_zero(input.max_z_plus_r);
    out[BINS_FOOTER_OFFSET..BINS_FOOTER_OFFSET + 2].copy_from_slice(&half.to_le_bytes());
    Ok(out)
}

/// `B9AAB20` predicate: `(flags124 & 0x1000) != 0 && scalar338 > 0.0` (ordered).
#[inline]
pub fn flag_a_predicate(l: &SortedLight) -> bool {
    (l.flags124 & 0x1000) != 0 && l.scalar338 > 0.0
}

/// `B9AAB28` predicate: `byte3c2 & 0x40`.
#[inline]
pub fn flag_b_predicate(l: &SortedLight) -> bool {
    (l.byte3c2 & 0x40) != 0
}

/// Both bitsets: bit `i & 31` of word `i >> 5`.
pub fn build_flags(
    lights: &[SortedLight],
) -> Result<([u32; FLAG_WORDS], [u32; FLAG_WORDS]), WorklistError> {
    check_count(lights.len())?;
    let mut a = [0u32; FLAG_WORDS];
    let mut b = [0u32; FLAG_WORDS];
    for (i, l) in lights.iter().enumerate() {
        if flag_a_predicate(l) {
            a[i >> 5] |= 1u32 << (i & 31);
        }
        if flag_b_predicate(l) {
            b[i >> 5] |= 1u32 << (i & 31);
        }
    }
    Ok((a, b))
}

fn check_count(count: usize) -> Result<(), WorklistError> {
    if count > MAX_WORKLIST_LIGHTS {
        Err(WorklistError::TooManyLights { count })
    } else {
        Ok(())
    }
}

/// Current-slot assignment predicate:
/// `p || ((~slot | (flags128 & 0x200000)) != 0) || (flags128 & 2) != 0`.
#[inline]
pub fn current_slot_predicate(l: &SortedLight) -> bool {
    l.override_p
        || ((!(l.engine_slot as u32)) | (l.flags128 & 0x0020_0000)) != 0
        || (l.flags128 & 2) != 0
}

// ---------------------------------------------------------------------------
// History
// ---------------------------------------------------------------------------

/// Double-buffered `u64 key -> i32 current slot` history.
#[derive(Debug, Default)]
pub struct LightHistory {
    banks: [BTreeMap<u64, i32>; 2],
    parity: usize,
    count: i32,
    version: u64,
    identity: Arc<()>,
}

impl LightHistory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Published count after the last commit (`B3EFB14`).
    pub fn count(&self) -> i32 {
        self.count
    }

    /// Opaque monotonically increasing version token.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Bank index being read (`1 - parity`) and written (`parity`).
    pub fn parity(&self) -> usize {
        self.parity
    }

    /// Read bank lookup (missing -> -1).
    pub fn previous_slot(&self, key: u64) -> i32 {
        self.banks[1 - self.parity].get(&key).copied().unwrap_or(-1)
    }

    /// Compute all outputs without mutating history.
    pub fn prepare(
        &self,
        input: &SortedWorklistInput<'_>,
    ) -> Result<PreparedWorklist, WorklistError> {
        let bins = build_depth_bins(input)?;
        let (flags_a, flags_b) = build_flags(input.lights)?;
        let mut pending = BTreeMap::new();
        let mut slots = Vec::with_capacity(input.lights.len());
        let mut next: i32 = 0;
        for l in input.lights {
            let previous_slot = self.previous_slot(l.key);
            let current_slot = if current_slot_predicate(l) {
                let s = next;
                next += 1;
                s
            } else {
                -1
            };
            let aux_slot = if l.override_p {
                i32::from(l.aux_word)
            } else {
                -1
            };
            pending.insert(l.key, current_slot); // last duplicate wins, -1 stored
            slots.push(LightSlots {
                previous_slot,
                current_slot,
                aux_slot,
            });
        }
        Ok(PreparedWorklist {
            outputs: WorklistOutputs {
                bins,
                flags_a,
                flags_b,
                slots,
            },
            pending,
            next_count: next,
            base_version: self.version,
            history_identity: self.identity.clone(),
        })
    }

    /// Publish: install pending bank, flip parity, set count. Stale prepared
    /// values are rejected and leave history untouched.
    pub fn validate_pending(&self, prepared: &PreparedWorklist) -> Result<(), WorklistError> {
        if !Arc::ptr_eq(&self.identity, &prepared.history_identity) {
            return Err(WorklistError::ForeignHistory);
        }
        if prepared.base_version != self.version {
            return Err(WorklistError::StalePrepared {
                expected: prepared.base_version,
                found: self.version,
            });
        }
        self.version
            .checked_add(1)
            .ok_or(WorklistError::HistoryVersionExhausted)?;
        Ok(())
    }

    pub fn commit(&mut self, prepared: PreparedWorklist) -> Result<WorklistOutputs, WorklistError> {
        self.validate_pending(&prepared)?;
        if !Arc::ptr_eq(&self.identity, &prepared.history_identity) {
            return Err(WorklistError::ForeignHistory);
        }
        if prepared.base_version != self.version {
            return Err(WorklistError::StalePrepared {
                expected: prepared.base_version,
                found: self.version,
            });
        }
        let next_version = self
            .version
            .checked_add(1)
            .ok_or(WorklistError::HistoryVersionExhausted)?;
        self.banks[self.parity] = prepared.pending;
        self.parity = 1 - self.parity;
        self.count = prepared.next_count;
        self.version = next_version;
        Ok(prepared.outputs)
    }

    /// Abort: drops the prepared value; history is never touched.
    pub fn abort(&self, prepared: PreparedWorklist) {
        drop(prepared);
    }
}

/// Result of [`LightHistory::prepare`]; carries pending history.
#[derive(Debug)]
pub struct PreparedWorklist {
    outputs: WorklistOutputs,
    pending: BTreeMap<u64, i32>,
    next_count: i32,
    base_version: u64,
    history_identity: Arc<()>,
}

impl PreparedWorklist {
    pub fn outputs(&self) -> &WorklistOutputs {
        &self.outputs
    }

    pub fn next_count(&self) -> i32 {
        self.next_count
    }

    pub fn base_version(&self) -> u64 {
        self.base_version
    }
}

#[cfg(test)]
#[path = "worklists_tests.rs"]
mod worklists_tests;

// ---------------------------------------------------------------------------
// Whole inline producer: native snapshots, original CPU sort, checked handoff
// ---------------------------------------------------------------------------
use super::interface::{
    FrameIdentity, LightResources, PreparedLightBatch, SelectedPass, SortClosure, SortRow,
    StockCpuSort,
};
use super::light_numeric::{
    self, Camera, LightBytes, NumericArgs, NumericEnvironment, NumericError, ProxyInputs,
};
use super::light_resources::{self, ResourceError, ResourceLease, SourceResources};
use std::{marker::PhantomData, rc::Rc};

#[derive(Debug)]
pub enum PrepareError {
    SourceRange { index: usize, field: &'static str },
    Resource(ResourceError),
    Numeric(NumericError),
    Worklist(WorklistError),
    InvalidSortPermutation,
}
impl From<ResourceError> for PrepareError {
    fn from(e: ResourceError) -> Self {
        Self::Resource(e)
    }
}
impl From<NumericError> for PrepareError {
    fn from(e: NumericError) -> Self {
        Self::Numeric(e)
    }
}
impl From<WorklistError> for PrepareError {
    fn from(e: WorklistError) -> Self {
        Self::Worklist(e)
    }
}

/// Every input is from the selected SHIDWORD buffer. Selection is a signed
/// high-dword, NOT the low render-thread buffer or an invented parity.
pub struct GatherInputs<'a> {
    pub frame: FrameIdentity,
    pub update_thread_buffer_index: i64,
    pub buffered_bank: i32,
    pub reverse_indices: &'a [u16],
    pub lights: &'a [LightBytes],
    pub source_bit_a: &'a [u32],
    pub source_bit_b: &'a [u32],
    pub flags_gate_u32: u32,
    pub source_flags: &'a [u32],
    pub flags_mode_byte: u8,
    pub override_mode_byte: u8,
    pub override_bits: &'a [u32],
    pub separate_flag_bits: &'a [u32],
    pub aux_words: &'a [i16],
    pub camera: Camera,
    /// Captured during this same producer exclusion interval, including FP bits.
    pub numeric_environment: NumericEnvironment,
}

/// Only CPU helpers: original E414F0 (including dirty/a2 effects), 01FA93A0,
/// and base sincosf. Never the enclosing renderer 062F6D30 or C90510.
#[path = "cpu_helpers.rs"]
pub mod cpu_helpers;

pub trait CpuHelpers {
    fn engine_slot(&mut self, title_index: u32, source_bit_b: bool) -> Result<i32, PrepareError>;
    fn proxy_inputs(
        &mut self,
        title_index: u32,
        light: &LightBytes,
    ) -> Result<ProxyInputs, PrepareError>;
}

/// Exclusive scheduling-interval borrow of the ORIGINAL title light array.
/// !Send/!Sync prevents moving it to another CPU job while the primitive reads
/// original indices. Owned native resource leases alone do not provide this.
pub struct ProducerBorrow<'a> {
    sort: StockCpuSort,
    inputs: &'a GatherInputs<'a>,
    _interval: PhantomData<&'a mut ()>,
    _same_thread: PhantomData<Rc<()>>,
}
impl<'a> ProducerBorrow<'a> {
    /// # Safety
    /// `sort` is the build-resolved original 062FBA30 CPU-only primitive with
    /// its verified original helpers and SysV64 ABI. For this borrow's entire
    /// lifetime A918C50 and every addressed light stay alive, immutable, and
    /// match `GatherInputs.lights` byte-for-byte; the caller owns the original
    /// producer scheduling interval on this thread. No patches to original
    /// roots, TLS, FP rounding, DAZ/FTZ or NaN canonicalization are permitted.
    pub unsafe fn new(
        sort: StockCpuSort,
        inputs: &'a GatherInputs<'a>,
        _interval: &'a mut (),
    ) -> Self {
        Self {
            sort,
            inputs,
            _interval: PhantomData,
            _same_thread: PhantomData,
        }
    }
    fn sort(&mut self, rows: &mut [SortRow]) -> f32 {
        let inputs = self.inputs;
        let mut maximum = 1.0;
        if rows.len() == 1 {
            maximum = sse_max(
                1.0,
                light_numeric::depth_interval(
                    &inputs.lights[rows[0].title_light_index as usize],
                    inputs.camera,
                )[1],
            );
        }
        let begin = rows.as_mut_ptr();
        let closure = SortClosure {
            axis: inputs.camera.axis,
            origin: inputs.camera.origin,
            running_max: &mut maximum,
            copied_tail: 0,
        };
        // SAFETY: new() carries the original producer borrow and function ABI;
        // every row index was validated against that generation before entry.
        unsafe {
            (self.sort)(begin, begin.add(rows.len()), rows.len(), closure);
        }
        maximum
    }
}

pub struct GatheredLight<R> {
    pub title_index: u32,
    pub light: LightBytes,
    pub resources: LightResources<ResourceLease<R>>,
    pub dimensions: [u32; 2],
    pub resource_mode_byte: u8,
    pub lookup_slot: i32,
    pub lookup_a2: bool,
    pub source_bit_a: bool,
    pub separate_history_flag: bool,
    pub override_p: bool,
    pub aux_word: i16,
    pub source_flag_word: u32,
    pub proxy_inputs: ProxyInputs,
}
pub struct SortedGather<R> {
    pub frame: FrameIdentity,
    pub camera: Camera,
    pub flags_mode_byte: u8,
    pub maximum: f32,
    pub numeric_environment: NumericEnvironment,
    pub lights: Vec<GatheredLight<R>>,
}
fn source_bit(words: &[u32], index: usize, field: &'static str) -> Result<bool, PrepareError> {
    let word = words
        .get(index >> 5)
        .ok_or(PrepareError::SourceRange { index, field })?;
    Ok(word & (1u32 << (index & 31)) != 0)
}

pub fn gather_and_sort<R: Clone>(
    borrow: &mut ProducerBorrow<'_>,
    resources: &mut impl SourceResources<R>,
    helpers: &mut impl CpuHelpers,
) -> Result<SortedGather<R>, PrepareError> {
    let inputs = borrow.inputs;
    if inputs.camera.origin.map(f32::to_bits)
        != inputs.numeric_environment.camera_origin.map(f32::to_bits)
    {
        return Err(PrepareError::SourceRange {
            index: 0,
            field: "camera/environment snapshot",
        });
    }
    let actual_bank = (inputs.update_thread_buffer_index >> 32) as i32;
    if inputs.buffered_bank != actual_bank || actual_bank < 0 {
        return Err(PrepareError::SourceRange {
            index: actual_bank as usize,
            field: "SHIDWORD buffer selection",
        });
    }
    let mut snapshots = Vec::new();
    let mut rows = Vec::new();
    let mut scene_snapshot = None;
    for &index in inputs.reverse_indices.iter().rev() {
        if rows.len() == 384 {
            break;
        }
        let i = index as usize;
        let light = inputs.lights.get(i).ok_or(PrepareError::SourceRange {
            index: i,
            field: "light array",
        })?;
        if !matches!(light.kind(), 1 | 2 | 4 | 32) {
            continue;
        }
        let flags = if inputs.flags_gate_u32 != 0 || inputs.flags_mode_byte == 1 {
            *inputs
                .source_flags
                .get(i)
                .ok_or(PrepareError::SourceRange {
                    index: i,
                    field: "flag table",
                })?
        } else {
            0
        };
        if inputs.flags_gate_u32 != 0
            && flags & 1 != 0
            && inputs.flags_mode_byte == 1
            && flags & 0x0ffc0000 == 0
        {
            continue;
        }
        let a = source_bit(inputs.source_bit_a, i, "source bitset A")?;
        let b = source_bit(inputs.source_bit_b, i, "source bitset B")?;
        let slot = if light.u32(0x7c) & 0x1c0 != 0 && light.u64(0x340) != 0 {
            helpers.engine_slot(index as u32, b)?
        } else {
            -1
        };
        if scene_snapshot.is_none() {
            let scene = resources.resource2_snapshot()?;
            if scene.frame != inputs.frame || scene.enabled_bits != inputs.override_mode_byte {
                return Err(ResourceError::PublicationMismatch.into());
            }
            scene_snapshot = Some(scene);
        }
        let selected = light_resources::select_resources(
            light,
            resources,
            scene_snapshot.as_ref().expect("scene captured above"),
            inputs.frame,
            &inputs.numeric_environment,
        )?;
        let override_bit = source_bit(inputs.override_bits, i, "override bitset")?;
        let separate_bit = source_bit(inputs.separate_flag_bits, i, "separate history bitset")?;
        let override_p = inputs.override_mode_byte == 1 && override_bit;
        let aux_word = if override_p {
            *inputs.aux_words.get(i).ok_or(PrepareError::SourceRange {
                index: i,
                field: "aux halfwords",
            })?
        } else {
            -1
        };
        let proxy_inputs = helpers.proxy_inputs(index as u32, light)?;
        rows.push(SortRow {
            title_light_index: index as u32,
            snapshot_ordinal: snapshots.len() as u32,
            carried: [0; 6],
        });
        snapshots.push(Some(GatheredLight {
            title_index: index as u32,
            light: light.clone(),
            resources: selected.resources,
            dimensions: selected.dimensions,
            resource_mode_byte: selected.resource_mode_byte,
            lookup_slot: slot,
            lookup_a2: b,
            source_bit_a: a,
            separate_history_flag: separate_bit || !override_bit,
            override_p,
            aux_word,
            source_flag_word: flags,
            proxy_inputs,
        }));
    }
    let maximum = borrow.sort(&mut rows);
    // Validate the transport join. This is native correctness, not a title
    // state-shape refusal or an alternative ordering algorithm.
    let mut sorted = Vec::with_capacity(rows.len());
    for row in rows {
        let slot = snapshots
            .get_mut(row.snapshot_ordinal as usize)
            .ok_or(PrepareError::InvalidSortPermutation)?;
        let snapshot = slot.take().ok_or(PrepareError::InvalidSortPermutation)?;
        if snapshot.title_index != row.title_light_index {
            return Err(PrepareError::InvalidSortPermutation);
        }
        sorted.push(snapshot);
    }
    Ok(SortedGather {
        frame: inputs.frame,
        camera: inputs.camera,
        flags_mode_byte: inputs.flags_mode_byte,
        maximum,
        numeric_environment: inputs.numeric_environment,
        lights: sorted,
    })
}

/// Deferred caller C62F76E3..799E: only its four initialized zero selector
/// bytes are fixed. Every scene/light/history-dependent value remains input.
pub fn deferred_numeric_args<R>(
    s: &GatheredLight<R>,
    sorted: &SortedLight,
    slots: LightSlots,
) -> NumericArgs {
    NumericArgs {
        engine_slot: s.lookup_slot,
        current_slot: slots.current_slot,
        light_lane_30c: s.light.u32(0x30c),
        unused: [0; 8],
        source_dimensions: s.dimensions,
        resource_mode: u32::from(s.resource_mode_byte),
        previous_slot: slots.previous_slot,
        aux_slot: slots.aux_slot,
        override_selected: u8::from(s.override_p),
        depth_bin_gate: u8::from(flag_a_predicate(sorted)),
        alternate_scalar: 0,
        caller_zero_2b: 0,
        source_bit1: ((s.light.u32(0x80) >> 1) & 1) as u8,
        shadow_list_admission: u8::from(s.separate_history_flag),
        classified_tail_gate: u8::from(light_numeric::classified_tail_gate(&s.light)),
        frame_half_index: 0,
        unscaled_radius: 0,
        reserved_tail: [0; 3],
    }
}

/// Prepare never mutates history, and failure drops all temporary leases. The
/// numeric kernel rejects unsupported native capabilities rather than uploading
/// zeroed N1 records. Empty batches still initialize bins/flags and flip history
/// when the complete selected producer later commits.
pub fn prepare_batch<R>(
    gather: SortedGather<R>,
    history: &LightHistory,
    consumer_manifest: Vec<SelectedPass>,
) -> Result<PreparedLightBatch<ResourceLease<R>, PreparedWorklist>, PrepareError> {
    if gather.camera.origin.map(f32::to_bits)
        != gather.numeric_environment.camera_origin.map(f32::to_bits)
    {
        return Err(PrepareError::SourceRange {
            index: 0,
            field: "camera/environment snapshot",
        });
    }
    let sorted = gather
        .lights
        .iter()
        .map(|s| {
            let [z_minus_r, z_plus_r] = light_numeric::depth_interval(&s.light, gather.camera);
            SortedLight {
                z_minus_r,
                z_plus_r,
                flags124: s.light.u32(0x7c),
                scalar338: s.light.f32(0x338),
                byte3c2: s.light.byte(0x3c2),
                key: s.light.u64(0x340),
                engine_slot: s.lookup_slot,
                override_p: s.override_p,
                flags128: s.light.u32(0x80),
                aux_word: s.aux_word,
            }
        })
        .collect::<Vec<_>>();
    let transaction = history.prepare(&SortedWorklistInput {
        max_z_plus_r: gather.maximum,
        lights: &sorted,
    })?;
    let mut proxies = std::array::from_fn(|_| Vec::new());
    let mut numeric = Vec::with_capacity(sorted.len());
    for (i, s) in gather.lights.iter().enumerate() {
        let slots = transaction.outputs().slots[i];
        let args = deferred_numeric_args(s, &sorted[i], slots);
        numeric.push(light_numeric::emit_numeric(
            &s.light,
            &args,
            &gather.numeric_environment,
        )?);
        let (bucket, record) = light_numeric::proxy_record(
            &s.light,
            gather.camera,
            i,
            (gather.flags_mode_byte == 1).then_some(s.source_flag_word),
            s.proxy_inputs,
        )?;
        proxies[bucket].push(record);
    }
    let mut title_light_ids = Vec::new();
    let mut resources = Vec::new();
    for source in gather.lights {
        title_light_ids.push(source.title_index);
        resources.push(source.resources);
    }
    Ok(PreparedLightBatch {
        frame: gather.frame,
        title_light_ids,
        numeric,
        resources,
        depth_bins_and_footer: Box::new(transaction.outputs.bins),
        flags_a: transaction.outputs.flags_a,
        flags_b: transaction.outputs.flags_b,
        proxies,
        max_depth_bits: gather.maximum.to_bits(),
        consumer_manifest,
        history: transaction,
    })
}

#[cfg(test)]
#[path = "cpu_producer_tests.rs"]
mod producer_tests;
