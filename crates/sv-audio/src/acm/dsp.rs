//! CPU FFT and uniform partitioned overlap-add. No device or third-party dependency.

use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Default)]
pub(super) struct Complex {
    pub re: f32,
    pub im: f32,
}

impl Add for Complex {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl AddAssign for Complex {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

pub(super) fn transform(values: &mut [Complex], inverse: bool) {
    let n = values.len();
    debug_assert!(n.is_power_of_two());
    let mut reversed = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while reversed & bit != 0 {
            reversed ^= bit;
            bit >>= 1;
        }
        reversed ^= bit;
        if i < reversed {
            values.swap(i, reversed);
        }
    }
    let mut width = 2;
    while width <= n {
        let half = width / 2;
        let angle = if inverse {
            std::f64::consts::TAU
        } else {
            -std::f64::consts::TAU
        } / width as f64;
        let (step_im, step_re) = angle.sin_cos();
        for chunk in values.chunks_exact_mut(width) {
            let (left, right) = chunk.split_at_mut(half);
            let (mut re, mut im) = (1.0, 0.0);
            for (a, b) in left.iter_mut().zip(right) {
                let c = *b
                    * Complex {
                        re: re as f32,
                        im: im as f32,
                    };
                *b = *a - c;
                *a += c;
                (re, im) = (re * step_re - im * step_im, re * step_im + im * step_re);
            }
        }
        width *= 2;
    }
    if inverse {
        let scale = 1.0 / n as f32;
        for value in values {
            value.re *= scale;
            value.im *= scale;
        }
    }
}

pub(super) fn forward_real(samples: &[f32], size: usize) -> Vec<Complex> {
    let mut values = vec![Complex::default(); size];
    for (dst, src) in values.iter_mut().zip(samples) {
        dst.re = *src;
    }
    transform(&mut values, false);
    values
}

/// N floats for an N-point real FFT: DC, Nyquist, then (real, imaginary) pairs.
pub(super) fn pack(spectrum: &[Complex], packed: &mut [f32]) {
    let half = spectrum.len() / 2;
    packed[0] = spectrum[0].re;
    packed[1] = spectrum[half].re;
    for (dst, bin) in packed[2..].chunks_exact_mut(2).zip(&spectrum[1..half]) {
        dst[0] = bin.re;
        dst[1] = bin.im;
    }
}

/// Accumulate X[k] H[k] on the packed half-spectrum (DC and Nyquist are real).
pub(super) fn multiply_add(sum: &mut [f32], x: &[f32], h: &[f32]) {
    sum[0] += x[0] * h[0];
    sum[1] += x[1] * h[1];
    for ((sum, x), h) in sum[2..]
        .chunks_exact_mut(2)
        .zip(x[2..].chunks_exact(2))
        .zip(h[2..].chunks_exact(2))
    {
        sum[0] += x[0] * h[0] - x[1] * h[1];
        sum[1] += x[0] * h[1] + x[1] * h[0];
    }
}

pub(super) fn inverse_real(packed: &[f32]) -> Vec<Complex> {
    let n = packed.len();
    let mut values = vec![Complex::default(); n];
    values[0].re = packed[0];
    values[n / 2].re = packed[1];
    for (index, bin) in packed[2..].chunks_exact(2).enumerate() {
        let k = index + 1;
        values[k] = Complex {
            re: bin[0],
            im: bin[1],
        };
        values[n - k] = Complex {
            re: bin[0],
            im: -bin[1],
        };
    }
    transform(&mut values, true);
    values
}

pub(super) fn from_half(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exponent = u32::from((bits >> 10) & 31);
    let fraction = u32::from(bits & 1023);
    if exponent == 0 {
        return if fraction == 0 {
            f32::from_bits(sign)
        } else {
            let value = fraction as f32 * (1.0 / 16_777_216.0);
            if sign == 0 { value } else { -value }
        };
    }
    let exponent = if exponent == 31 { 255 } else { exponent + 112 };
    f32::from_bits(sign | (exponent << 23) | (fraction << 13))
}

pub(super) fn to_half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let exponent = ((bits >> 23) & 255) as i32 - 112;
    let fraction = bits & 0x7f_ffff;
    if exponent >= 31 {
        return sign | if value.is_nan() { 0x7e00 } else { 0x7c00 };
    }
    if exponent < -10 {
        return sign;
    }
    let round = |value: u32, shift: u32| {
        let truncated = value >> shift;
        let residue = value & ((1 << shift) - 1);
        let half = 1 << (shift - 1);
        truncated + u32::from(residue > half || (residue == half && truncated & 1 != 0))
    };
    if exponent <= 0 {
        return sign | round(fraction | 0x80_0000, (14 - exponent) as u32) as u16;
    }
    sign | (((exponent as u32) << 10) + round(fraction, 13)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_transform_round_trip_and_binary16_special_values() {
        let source = [1.0, -0.5, 0.0, 2.0];
        let mut packed = [0.0; 8];
        pack(&forward_real(&source, 8), &mut packed);
        let actual = inverse_real(&packed);
        for (i, sample) in actual.iter().enumerate() {
            assert!((sample.re - source.get(i).copied().unwrap_or(0.0)).abs() < 1e-5);
            assert!(sample.im.abs() < 1e-5);
        }
        for bits in [
            0x0000, 0x0001, 0x03ff, 0x0400, 0x3c00, 0x7bff, 0x7c00, 0x8000, 0xfc00,
        ] {
            assert_eq!(to_half(from_half(bits)), bits);
        }
        assert!(from_half(to_half(f32::NAN)).is_nan());
    }
}
