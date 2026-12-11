//! Batch scissor service recovered from `0648E750 -> 064245E0`.
//! Pure CPU: no title memory, TLS, guest context or Vulkan. The raster owner
//! consumes the logical pending rect. See `native-world-list-contract/lists.md`.

use std::fmt;

/// Batch-key bit that selects the source-bounds scissor.
pub const BATCH_SCISSOR_BIT: u16 = 8;
/// Original `9ABF440` default: x, y, width, height.
pub const DEFAULT_RECT: ScissorRect = ScissorRect {
    x: 0,
    y: 0,
    width: 0x3fff,
    height: 0x3fff,
};

const BOUNDS_LO_BIAS: [u32; 2] = [0xBC0C_CCCD, 0xBC08_8889]; // 9AB7570
const BOUNDS_HI_BIAS: [u32; 2] = [0xBF7D_DDDE, 0xBF7D_CCCD]; // 9AB4E10

/// Logical scissor, x/y/width/height (not x0,y0,x1,y1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScissorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Inputs read by the original when the new key has bit3 set:
/// float4 at `E6F9C20` and signed i32 width/height at `D6FABB0/B4`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScissorSource {
    pub bounds: [f32; 4],
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScissorError {
    /// Bounds lane holds NaN/inf; MAXPS/MINPS would be operand dependent.
    NonFiniteBounds { lane: usize },
    /// New key has bit3 set but no source was supplied.
    MissingSource,
    /// A CVTTPS2DQ lane is NaN/out of i32 range (hardware gives 0x80000000).
    UnrepresentableConversion,
}

impl fmt::Display for ScissorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteBounds { lane } => write!(f, "scissor bounds lane {lane} is not finite"),
            Self::MissingSource => f.write_str("scissor bit3 set without source bounds"),
            Self::UnrepresentableConversion => {
                f.write_str("scissor f32 -> i32 conversion out of range")
            }
        }
    }
}

impl std::error::Error for ScissorError {}

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// MAXPS(a, b): `a > b ? a : b` (second operand on equal/unordered).
fn maxps(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// MINPS(a, b): `a < b ? a : b`.
fn minps(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// CVTTPS2DQ, rejecting the indefinite-integer cases. -2^31 is valid,
/// +2^31 (including the f32 rounding of i32::MAX) is not.
fn cvtt(v: f32) -> Result<i32, ScissorError> {
    if v.is_nan() || v >= 2_147_483_648.0 || v < -2_147_483_648.0 {
        return Err(ScissorError::UnrepresentableConversion);
    }
    Ok(v as i32) // in range: truncation toward zero
}

/// Exact recovered calculation for a bit3-set key.
pub fn scissor_from_source(src: &ScissorSource) -> Result<ScissorRect, ScissorError> {
    for (lane, v) in src.bounds.iter().enumerate() {
        if !v.is_finite() {
            return Err(ScissorError::NonFiniteBounds { lane });
        }
    }
    let half = [0.5f32, -0.5, 0.5, -0.5];
    let mut t = [0f32; 4];
    for i in 0..4 {
        let c = minps(maxps(src.bounds[i], -1.0), 1.0);
        t[i] = c.mul_add(half[i], 0.5);
    }
    let dim = [src.width as f32, src.height as f32]; // cvtdq2ps, round-nearest

    // start: lanes [t0, t3], masked by ordered 0 <= lo + bias.
    let lo = [t[0], t[3]];
    let mut start = [0i32; 2];
    for i in 0..2 {
        let keep = 0.0 <= lo[i] + f(BOUNDS_LO_BIAS[i]);
        let v = if keep { lo[i] } else { 0.0 };
        start[i] = cvtt(v * dim[i])?;
    }

    // end: z=[t1, t2], blended to 1.0 where 0 <= z + bias, then swapped.
    let mut z = [t[1], t[2]];
    for i in 0..2 {
        if 0.0 <= z[i] + f(BOUNDS_HI_BIAS[i]) {
            z[i] = 1.0;
        }
    }
    let z = [z[1], z[0]];
    let mut rect = [0i32; 2];
    for i in 0..2 {
        let a = cvtt(dim[i])?;
        let b = cvtt(z[i].mul_add(dim[i], 1.0))?;
        let end = a.min(b);
        rect[i] = end.wrapping_sub(start[i]).max(0);
    }
    Ok(ScissorRect {
        x: start[0],
        y: start[1],
        width: rect[0],
        height: rect[1],
    })
}

/// Result of `0648E750` for `previous -> new` batch keys. `Ok(None)` means
/// bit3 is unchanged and the incoming pending scissor is left untouched.
pub fn batch_scissor_transition(
    previous: u16,
    new: u16,
    source: Option<&ScissorSource>,
) -> Result<Option<ScissorRect>, ScissorError> {
    if previous & BATCH_SCISSOR_BIT == new & BATCH_SCISSOR_BIT {
        return Ok(None);
    }
    if new & BATCH_SCISSOR_BIT == 0 {
        return Ok(Some(DEFAULT_RECT));
    }
    let src = source.ok_or(ScissorError::MissingSource)?;
    scissor_from_source(src).map(Some)
}

/// End-of-list `previous -> 0` restore (caller emits only when previous != 0
/// and the key callback exists). Default only if previous had bit3.
pub fn batch_scissor_end(previous: u16) -> Option<ScissorRect> {
    // Infallible: new key 0 never reads the source.
    batch_scissor_transition(previous, 0, None).ok().flatten()
}

/// Job 69/70/71 post-`01203FF0` default-scissor gate:
/// `!byte[BF6DF00] && u16[BF6DF04+12] == 511`.
pub fn job_reset_default_scissor(flag_bf6df00: u8, word_bf6df04_plus12: u16) -> bool {
    flag_bf6df00 == 0 && word_bf6df04_plus12 == 511
}

/// Logical `064245E0` state. Dirty (bit28) iff pending != committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScissorState {
    pending: ScissorRect,
    committed: ScissorRect,
}

impl ScissorState {
    pub fn new(committed: ScissorRect) -> Self {
        Self {
            pending: committed,
            committed,
        }
    }

    pub fn pending(&self) -> ScissorRect {
        self.pending
    }

    pub fn committed(&self) -> ScissorRect {
        self.committed
    }

    pub fn dirty(&self) -> bool {
        self.pending != self.committed
    }

    /// Store only when changed; returns whether pending changed.
    pub fn set_pending(&mut self, rect: ScissorRect) -> bool {
        if self.pending == rect {
            return false;
        }
        self.pending = rect;
        true
    }

    /// The raster owner consumed the pending rect.
    pub fn commit(&mut self) {
        self.committed = self.pending;
    }

    /// Apply `previous -> new`; returns whether pending changed.
    pub fn apply_transition(
        &mut self,
        previous: u16,
        new: u16,
        source: Option<&ScissorSource>,
    ) -> Result<bool, ScissorError> {
        Ok(match batch_scissor_transition(previous, new, source)? {
            Some(r) => self.set_pending(r),
            None => false,
        })
    }

    /// Apply the end-of-list restore for `previous`.
    pub fn apply_end(&mut self, previous: u16) -> bool {
        batch_scissor_end(previous).is_some_and(|r| self.set_pending(r))
    }
}

#[cfg(test)]
mod tests;
