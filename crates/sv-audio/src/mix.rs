//! Sample conversion and software gain. Everything inside the owner is 32-bit float.

use crate::layout::BedMatrix;

/// Unity of the legacy integer volume and of the pad-speaker mix level.
pub const UNITY_VOLUME: i32 = 32768;

/// Decode one grain of guest PCM (`s16` little-endian or float) into `out`.
/// Non-finite float samples become silence so one bad sample cannot poison the mix.
pub fn decode_pcm(bytes: &[u8], s16: bool, out: &mut Vec<f32>) {
    out.clear();
    if s16 {
        out.extend(
            bytes.chunks_exact(2).map(|raw| f32::from(i16::from_le_bytes([raw[0], raw[1]])) / 32768.0),
        );
    } else {
        out.extend(bytes.chunks_exact(4).map(|raw| {
            let sample = f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
            if sample.is_finite() { sample } else { 0.0 }
        }));
    }
}

/// Scale of a legacy integer volume or mix level (unity 32768).
pub fn volume_scale(volume: i32) -> f32 {
    volume as f32 / UNITY_VOLUME as f32
}

/// Apply one gain per channel to interleaved PCM in place.
pub fn apply_channel_gains(pcm: &mut [f32], channels: usize, gains: &[f32]) {
    if channels == 0 || gains.iter().take(channels).all(|gain| *gain == 1.0) {
        return;
    }
    for frame in pcm.chunks_exact_mut(channels) {
        for (sample, gain) in frame.iter_mut().zip(gains) {
            *sample *= gain;
        }
    }
}

/// Add an interleaved bed, with one gain per bed channel, onto the interleaved bus.
pub fn mix_bed(bed: &[f32], gains: &[f32], matrix: &BedMatrix, bus: &mut [f32]) {
    // Fold the per-channel gains into the matrix once per grain.
    let mut m = matrix.m;
    for row in m.iter_mut().take(matrix.outs) {
        for (cell, gain) in row.iter_mut().zip(gains).take(matrix.ins) {
            *cell *= gain;
        }
    }
    for (frame, out) in bed.chunks_exact(matrix.ins).zip(bus.chunks_exact_mut(matrix.outs)) {
        for (sample, row) in out.iter_mut().zip(&m) {
            let mut acc = 0.0;
            for (value, cell) in frame.iter().zip(row) {
                acc += value * cell;
            }
            *sample += acc;
        }
    }
}

/// Peak magnitude of a block.
pub fn peak(pcm: &[f32]) -> f32 {
    pcm.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::bed_matrix;

    #[test]
    fn decodes_both_sample_formats() {
        let mut out = Vec::new();
        let s16: Vec<u8> = [0_i16, -32768, 16384].iter().flat_map(|s| s.to_le_bytes()).collect();
        decode_pcm(&s16, true, &mut out);
        assert_eq!(out, [0.0, -1.0, 0.5]);
        let float: Vec<u8> =
            [0.25_f32, f32::NAN, -2.0, f32::INFINITY].iter().flat_map(|s| s.to_le_bytes()).collect();
        decode_pcm(&float, false, &mut out);
        assert_eq!(out, [0.25, 0.0, -2.0, 0.0]);
    }

    #[test]
    fn channel_gains_and_integer_volume() {
        let mut pcm = vec![1.0, 1.0, 1.0, 1.0];
        apply_channel_gains(&mut pcm, 2, &[0.5, 2.0]);
        assert_eq!(pcm, [0.5, 2.0, 0.5, 2.0]);
        assert_eq!(volume_scale(32768), 1.0);
        assert_eq!(volume_scale(16384), 0.5);
        assert_eq!(volume_scale(0), 0.0);
    }

    #[test]
    fn bed_mix_applies_gains_and_accumulates() {
        let matrix = bed_matrix(2, false, 2);
        let mut bus = vec![0.25, 0.25, 0.0, 0.0];
        mix_bed(&[1.0, 1.0, -1.0, 0.5], &[0.5, 1.0], &matrix, &mut bus);
        assert_eq!(bus, [0.75, 1.25, -0.5, 0.5]);
        assert_eq!(peak(&bus), 1.25);
    }
}
