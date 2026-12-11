//! Pure CPU kernels for the deferred-lighting worklist outputs: depth bins +
//! f16 normalization footer, the two flag bitsets, and the double-buffered
//! light history (previous/current/aux slots).
//!
//! Contract: `docs/engine/native-firstframe-lightpost-contracts/lighting-worklist-cut.md`
//! lines 15-20 (ELF `062F6D30`, `062F7526-76DA`, `062F7B3F-7BA6`).
//!
//! Scope: this is an explicitly *sorted-input stage*. The caller supplies the
//! already-gathered, already-selected, already-sorted semantic lights (the
//! ordinal is the slice index) and the running maximum `M` produced by the
//! original sort path. Nothing here gathers, sorts, resolves `E414F0` slots,
//! packs `C90510` records, or touches the GPU. It is not a shader ABI.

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
        let lo = depth_bin(l.z_minus_r, inv_m);
        let hi = depth_bin(l.z_plus_r, inv_m);
        let ord = i as i16;
        if lo <= hi {
            for b in lo..=hi {
                low[b] = low[b].min(ord);
                high[b] = high[b].max(ord);
            }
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
    pub fn commit(&mut self, prepared: PreparedWorklist) -> Result<WorklistOutputs, WorklistError> {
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
