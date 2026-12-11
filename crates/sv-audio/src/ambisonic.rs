//! Fifth-order ambisonic decode for the title's object-port bus.
//!
//! The title feeds 36 mono ports tagged with ambisonic channel numbers 64..99: ACN order,
//! SN3D normalisation, orders 0 to 5. The decoder is a fixed matrix per output layout. It is
//! built once by projecting a panning function for that layout onto the spherical harmonics
//! (sampling the sphere on an equal-area grid), tapered per order with max-rE weights to
//! keep side lobes down, and scaled so a source on the horizon comes out at unit power.
//!
//! Angles: azimuth counterclockwise from the front (left is +90 degrees), elevation up.

use crate::layout::{OutputType, bus_azimuths};

pub const ORDER: usize = 5;
pub const CHANNELS: usize = (ORDER + 1) * (ORDER + 1);

/// First ACN/SN3D channel number in port attribute 8. Values 0..15 are FuMa.
pub const ACN_BASE: u32 = 64;

/// Real SN3D spherical harmonics up to order 5 in ACN order, without the Condon-Shortley
/// phase.
pub fn sh_sn3d(azimuth: f64, elevation: f64) -> [f64; CHANNELS] {
    let x = elevation.sin();
    let cos_el = elevation.cos().max(0.0);
    let mut out = [0.0; CHANNELS];
    // Associated Legendre functions P_n^m(x) by upward recurrence in n, for each m.
    let mut pmm = 1.0; // P_m^m
    for m in 0..=ORDER {
        if m > 0 {
            pmm *= (2 * m - 1) as f64 * cos_el;
        }
        let mut prev = 0.0;
        let mut cur = pmm;
        for n in m..=ORDER {
            if n > m {
                let next = ((2 * n - 1) as f64 * x * cur - (n + m - 1) as f64 * prev) / (n - m) as f64;
                prev = cur;
                cur = next;
            }
            // SN3D: sqrt((2 - delta_m0) (n-m)! / (n+m)!)
            let mut ratio = if m == 0 { 1.0 } else { 2.0 };
            for k in (n - m + 1)..=(n + m) {
                ratio /= k as f64;
            }
            let value = ratio.sqrt() * cur;
            let centre = n * (n + 1);
            out[centre + m] = value * (m as f64 * azimuth).cos();
            if m > 0 {
                out[centre - m] = value * (m as f64 * azimuth).sin();
            }
        }
    }
    out
}

/// Ambisonic order of an ACN channel.
pub fn acn_order(acn: usize) -> usize {
    (acn as f64).sqrt() as usize
}

/// Map a port's ambisonic attribute to `(ACN channel, scale to SN3D)`.
/// 64..99 are ACN/SN3D; 0..15 are FuMa channels (W X Y Z R S T U V K L M N O P Q, MaxN).
pub fn channel_from_attribute(value: u32) -> Option<(usize, f32)> {
    const FUMA_TO_ACN: [usize; 16] = [0, 3, 1, 2, 6, 7, 5, 8, 4, 12, 13, 11, 14, 10, 15, 9];
    match value {
        0..=15 => {
            let scale = match value {
                0 => 2.0_f64.sqrt(),
                5..=8 => 0.75_f64.sqrt(),
                10 | 11 => (32.0_f64 / 45.0).sqrt(),
                12 | 13 => 5.0_f64.sqrt() / 3.0,
                14 | 15 => (5.0_f64 / 8.0).sqrt(),
                _ => 1.0,
            };
            Some((FUMA_TO_ACN[value as usize], scale as f32))
        }
        64..=99 => Some(((value - ACN_BASE) as usize, 1.0)),
        _ => None,
    }
}

fn legendre(n: usize, x: f64) -> f64 {
    let (mut prev, mut cur) = (1.0, x);
    if n == 0 {
        return 1.0;
    }
    for k in 2..=n {
        let next = ((2 * k - 1) as f64 * x * cur - (k - 1) as f64 * prev) / k as f64;
        prev = cur;
        cur = next;
    }
    cur
}

/// Max-rE weight of order `n` for a decoder of order [`ORDER`].
fn max_re_weight(n: usize) -> f64 {
    let angle = (137.9_f64 / (ORDER as f64 + 1.51)).to_radians();
    legendre(n, angle.cos())
}

/// Decode matrix from ambisonic channels to an interleaved speaker bus.
#[derive(Clone, Debug)]
pub struct AmbiDecoder {
    outs: usize,
    /// `m[acn * outs + speaker]`
    m: Vec<f32>,
}

const RINGS: usize = 96;
const SLICES: usize = 96;

impl AmbiDecoder {
    /// Build from a panning function: for a direction it fills one amplitude gain per
    /// speaker.
    fn project(outs: usize, pan: impl Fn(f64, f64, &mut [f64])) -> Self {
        let mut matrix = vec![0.0_f64; CHANNELS * outs];
        let mut gains = vec![0.0_f64; outs];
        // Rings uniform in sin(elevation) cover equal solid angles.
        for ring in 0..RINGS {
            let elevation = ((2 * ring + 1) as f64 / RINGS as f64 - 1.0).asin();
            for slice in 0..SLICES {
                let azimuth = (slice as f64 + 0.5) * std::f64::consts::TAU / SLICES as f64;
                pan(azimuth, elevation, &mut gains);
                let basis = sh_sn3d(azimuth, elevation);
                for (acn, value) in basis.iter().enumerate() {
                    // (2n+1) turns the SN3D encoding basis into its dual.
                    let n = acn_order(acn);
                    let weight = (2 * n + 1) as f64 * max_re_weight(n) * value;
                    for (cell, gain) in matrix[acn * outs..][..outs].iter_mut().zip(&gains) {
                        *cell += weight * gain;
                    }
                }
            }
        }
        for cell in &mut matrix {
            *cell /= (RINGS * SLICES) as f64;
        }
        // Unit mean power for sources on the horizon.
        let mut power = 0.0;
        for step in 0..72 {
            let basis = sh_sn3d(step as f64 * std::f64::consts::TAU / 72.0, 0.0);
            for speaker in 0..outs {
                let amp: f64 = (0..CHANNELS).map(|acn| matrix[acn * outs + speaker] * basis[acn]).sum();
                power += amp * amp;
            }
        }
        let scale = if power > 0.0 { (72.0 / power).sqrt() } else { 0.0 };
        Self { outs, m: matrix.iter().map(|cell| (cell * scale) as f32).collect() }
    }

    /// Two channels by a left-right constant-power law. Used for television speakers and
    /// headphones: there is no binaural rendering.
    pub fn stereo() -> Self {
        Self::project(2, |azimuth, elevation, gains| {
            // +1 fully left, -1 fully right; front, back, above and below are centred.
            let side = azimuth.sin() * elevation.cos();
            let angle = (1.0 - side) * std::f64::consts::FRAC_PI_4;
            gains[0] = angle.cos();
            gains[1] = angle.sin();
        })
    }

    /// A horizontal ring of speakers at the given azimuths in degrees. `None` entries (LFE)
    /// get nothing. Fewer than three speakers fall back to [`Self::stereo`] over the first
    /// two.
    pub fn ring(azimuths: &[Option<f32>]) -> Self {
        let mut ring: Vec<(f64, usize)> = azimuths
            .iter()
            .enumerate()
            .filter_map(|(index, azimuth)| {
                azimuth.map(|degrees| (f64::from(degrees).to_radians().rem_euclid(std::f64::consts::TAU), index))
            })
            .collect();
        ring.sort_by(|a, b| a.0.total_cmp(&b.0));
        if ring.len() < 3 {
            let stereo = Self::stereo();
            let mut m = vec![0.0; CHANNELS * azimuths.len()];
            // Left is the speaker with the positive azimuth.
            let mut pair: Vec<(f32, usize)> =
                azimuths.iter().enumerate().filter_map(|(i, a)| a.map(|a| (a, i))).collect();
            pair.sort_by(|a, b| b.0.total_cmp(&a.0));
            for acn in 0..CHANNELS {
                for (side, (_, index)) in pair.iter().enumerate().take(2) {
                    m[acn * azimuths.len() + index] = stereo.m[acn * 2 + side];
                }
            }
            return Self { outs: azimuths.len(), m };
        }
        let count = ring.len() as f64;
        Self::project(azimuths.len(), move |azimuth, elevation, gains| {
            gains.fill(0.0);
            // Neighbours around the source: `left` is the last speaker at or before it.
            let after = ring.iter().position(|(angle, _)| *angle > azimuth).unwrap_or(0);
            let before = (after + ring.len() - 1) % ring.len();
            let (a, b) = (ring[before], ring[after]);
            let gap = (b.0 - a.0).rem_euclid(std::f64::consts::TAU);
            let offset = (azimuth - a.0).rem_euclid(std::f64::consts::TAU);
            let (ga, gb) = if gap >= std::f64::consts::PI - 1e-6 {
                // No positive basis across half a circle or more: constant power along it.
                let t = std::f64::consts::FRAC_PI_2 * offset / gap;
                (t.cos(), t.sin())
            } else {
                ((gap - offset).sin(), offset.sin())
            };
            let norm = (ga * ga + gb * gb).sqrt().max(1e-12);
            // Towards the poles the azimuth loses meaning: spread over the whole ring.
            let direct = elevation.cos().clamp(0.0, 1.0);
            let ambient = (1.0 - direct) / count;
            for (_, index) in &ring {
                gains[*index] = ambient.sqrt();
            }
            gains[a.1] = (direct * (ga / norm).powi(2) + ambient).sqrt();
            gains[b.1] = (direct * (gb / norm).powi(2) + ambient).sqrt();
        })
    }

    /// Decoder for a mix bus.
    pub fn for_bus(output: OutputType, bus_channels: u32) -> Self {
        if bus_channels <= 2 { Self::stereo() } else { Self::ring(bus_azimuths(output, bus_channels)) }
    }

    pub fn outs(&self) -> usize {
        self.outs
    }

    /// Speaker gains of one ambisonic channel.
    pub fn row(&self, acn: usize) -> &[f32] {
        &self.m[acn * self.outs..][..self.outs]
    }

    /// Add one ambisonic channel's grain, scaled by `gain`, onto the interleaved bus.
    pub fn decode_add(&self, acn: usize, gain: f32, mono: &[f32], bus: &mut [f32]) {
        let row = self.row(acn);
        for (sample, frame) in mono.iter().zip(bus.chunks_exact_mut(self.outs)) {
            let value = sample * gain;
            for (out, coefficient) in frame.iter_mut().zip(row) {
                *out += value * coefficient;
            }
        }
    }

    /// Speaker amplitudes for a unit source encoded at a direction (test and tuning aid).
    pub fn response(&self, azimuth: f64, elevation: f64) -> Vec<f32> {
        let basis = sh_sn3d(azimuth, elevation);
        (0..self.outs)
            .map(|speaker| (0..CHANNELS).map(|acn| self.row(acn)[speaker] * basis[acn] as f32).sum())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deg(value: f64) -> f64 {
        value.to_radians()
    }

    fn power(gains: &[f32]) -> f32 {
        gains.iter().map(|gain| gain * gain).sum()
    }

    #[test]
    fn low_orders_match_the_closed_forms() {
        let (azimuth, elevation) = (deg(40.0), deg(25.0));
        let sh = sh_sn3d(azimuth, elevation);
        let (x, y, z) =
            (azimuth.cos() * elevation.cos(), azimuth.sin() * elevation.cos(), elevation.sin());
        let expected = [
            1.0,
            y,
            z,
            x,
            3.0_f64.sqrt() * x * y,
            3.0_f64.sqrt() * y * z,
            0.5 * (3.0 * z * z - 1.0),
            3.0_f64.sqrt() * x * z,
            3.0_f64.sqrt() / 2.0 * (x * x - y * y),
        ];
        for (acn, value) in expected.iter().enumerate() {
            assert!((sh[acn] - value).abs() < 1e-12, "acn {acn}: {} vs {value}", sh[acn]);
        }
    }

    #[test]
    fn harmonics_are_orthogonal_with_sn3d_norms() {
        let mut gram = vec![0.0_f64; CHANNELS * CHANNELS];
        let (rings, slices) = (256, 64);
        for ring in 0..rings {
            // The midpoint rule in sin(elevation) converges quadratically with the ring count.
            let elevation = ((2 * ring + 1) as f64 / rings as f64 - 1.0).asin();
            for slice in 0..slices {
                let sh = sh_sn3d((slice as f64 + 0.5) * std::f64::consts::TAU / slices as f64, elevation);
                for i in 0..CHANNELS {
                    for j in 0..CHANNELS {
                        gram[i * CHANNELS + j] += sh[i] * sh[j] / (rings * slices) as f64;
                    }
                }
            }
        }
        for i in 0..CHANNELS {
            for j in 0..CHANNELS {
                let expected = if i == j { 1.0 / (2 * acn_order(i) + 1) as f64 } else { 0.0 };
                assert!(
                    (gram[i * CHANNELS + j] - expected).abs() < 2e-3,
                    "<{i},{j}> = {} expected {expected}",
                    gram[i * CHANNELS + j]
                );
            }
        }
    }

    #[test]
    fn attribute_values_map_to_channels() {
        assert_eq!(channel_from_attribute(64), Some((0, 1.0)));
        assert_eq!(channel_from_attribute(99), Some((35, 1.0)));
        assert_eq!(channel_from_attribute(100), None);
        assert_eq!(channel_from_attribute(16), None);
        // FuMa W is 3 dB down; X is ACN 3.
        let (acn, scale) = channel_from_attribute(0).unwrap();
        assert_eq!(acn, 0);
        assert!((scale - std::f32::consts::SQRT_2).abs() < 1e-6);
        assert_eq!(channel_from_attribute(1), Some((3, 1.0)));
        assert_eq!(acn_order(0), 0);
        assert_eq!(acn_order(3), 1);
        assert_eq!(acn_order(4), 2);
        assert_eq!(acn_order(35), 5);
    }

    #[test]
    fn stereo_decode_pans_left_and_right() {
        let decoder = AmbiDecoder::stereo();
        let front = decoder.response(0.0, 0.0);
        assert!((front[0] - front[1]).abs() < 1e-4, "{front:?}");
        let back = decoder.response(deg(180.0), 0.0);
        assert!((back[0] - back[1]).abs() < 1e-4, "{back:?}");
        let left = decoder.response(deg(90.0), 0.0);
        assert!(left[0] > 0.9 && left[1].abs() < 0.12, "{left:?}");
        let right = decoder.response(deg(-90.0), 0.0);
        assert!((right[1] - left[0]).abs() < 1e-4 && (right[0] - left[1]).abs() < 1e-4);
        let half_left = decoder.response(deg(30.0), 0.0);
        assert!(half_left[0] > half_left[1] && half_left[1] > 0.2, "{half_left:?}");
        // Power stays near unity all the way round.
        for step in 0..36 {
            let p = power(&decoder.response(deg(step as f64 * 10.0), 0.0));
            assert!((0.8..1.25).contains(&p), "azimuth {}: power {p}", step * 10);
        }
    }

    #[test]
    fn surround_decode_peaks_at_the_speaker_nearest_the_source() {
        for (output, channels) in [(OutputType::SoundBar, 6_u32), (OutputType::AvReceiver, 8)] {
            let azimuths = bus_azimuths(output, channels);
            let decoder = AmbiDecoder::for_bus(output, channels);
            assert_eq!(decoder.outs(), channels as usize);
            for (speaker, azimuth) in azimuths.iter().enumerate() {
                let Some(azimuth) = azimuth else {
                    // The LFE takes no part in the decode.
                    assert!((0..CHANNELS).all(|acn| decoder.row(acn)[speaker] == 0.0));
                    continue;
                };
                let response = decoder.response(deg(f64::from(*azimuth)), 0.0);
                let loudest = (0..response.len())
                    .max_by(|a, b| response[*a].total_cmp(&response[*b]))
                    .unwrap();
                assert_eq!(loudest, speaker, "{channels} ch, source at {azimuth}: {response:?}");
                assert!(response[speaker] > 0.6, "{channels} ch at {azimuth}: {response:?}");
            }
            for step in 0..72 {
                let p = power(&decoder.response(deg(step as f64 * 5.0), 0.0));
                assert!((0.6..1.5).contains(&p), "{channels} ch azimuth {}: power {p}", step * 5);
            }
        }
    }

    #[test]
    fn surround_decode_is_left_right_symmetric() {
        let decoder = AmbiDecoder::for_bus(OutputType::AvReceiver, 8);
        // Bus order FL FR FC LFE BL BR SL SR.
        for azimuth in [10.0, 45.0, 100.0, 160.0] {
            let left = decoder.response(deg(azimuth), deg(10.0));
            let right = decoder.response(deg(-azimuth), deg(10.0));
            for (a, b) in [(0, 1), (4, 5), (6, 7)] {
                assert!((left[a] - right[b]).abs() < 1e-3, "{azimuth}: {left:?} {right:?}");
                assert!((left[b] - right[a]).abs() < 1e-3, "{azimuth}: {left:?} {right:?}");
            }
            assert!((left[2] - right[2]).abs() < 1e-3);
        }
    }

    #[test]
    fn omni_channel_feeds_every_speaker_equally_per_side() {
        let decoder = AmbiDecoder::for_bus(OutputType::AvReceiver, 8);
        let w = decoder.row(0);
        assert!(w[0] > 0.0 && (w[0] - w[1]).abs() < 1e-4 && (w[4] - w[5]).abs() < 1e-4);
        assert_eq!(w[3], 0.0);
        let mut bus = vec![0.0_f32; 2 * 8];
        decoder.decode_add(0, 0.5, &[1.0, -1.0], &mut bus);
        assert!((bus[0] - 0.5 * w[0]).abs() < 1e-7 && (bus[8] + 0.5 * w[0]).abs() < 1e-7);
    }

    #[test]
    fn two_speaker_ring_is_the_stereo_decoder() {
        let ring = AmbiDecoder::ring(&[Some(-90.0), Some(90.0)]);
        let stereo = AmbiDecoder::stereo();
        // The first listed speaker is the right one here.
        for acn in 0..CHANNELS {
            assert_eq!(ring.row(acn)[0], stereo.row(acn)[1]);
            assert_eq!(ring.row(acn)[1], stereo.row(acn)[0]);
        }
    }
}
