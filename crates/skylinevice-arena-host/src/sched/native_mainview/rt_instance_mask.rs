//! RT instance visibility at the placement and scene instance producers.

/// 00193531, 001937C9..00193804. Bit 22 enables the token's high-byte
/// level. The supplied high bit is independent of the seven visibility bits.
pub(super) fn instance_mask(enabled: bool, token: u32, supplied: u8) -> u8 {
    if !enabled {
        return supplied;
    }
    let n = if token & (1 << 22) != 0 {
        // Binary32 coefficient at 09C7CAB4. Conversion truncates toward zero.
        ((token >> 24) as f32 * 0.027450982_f32) as u8
    } else {
        7
    };
    (supplied & 0x80) | ((1u8 << n) - 1)
}

/// 06400589..064005B2. An empty placement field inherits the scene mask.
pub(super) fn placement_mask(flags: u32, default: u8) -> u8 {
    if flags & 0x3fc0 != 0 {
        (flags >> 6) as u8
    } else {
        default
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_preserves_every_bit_and_unscaled_enables_all_seven() {
        for supplied in 0..=u8::MAX {
            assert_eq!(instance_mask(false, 1 << 22, supplied), supplied);
            assert_eq!(instance_mask(true, 0x0080_0000, supplied), supplied | 0x7f);
        }
    }

    #[test]
    fn scaled_levels_change_at_the_retail_thresholds() {
        for byte in 0..=255u32 {
            let token = (byte << 24) | (1 << 22);
            let mask = match byte {
                0..=36 => 0,
                37..=72 => 1,
                73..=109 => 3,
                110..=145 => 7,
                146..=182 => 15,
                183..=218 => 31,
                219..=254 => 63,
                _ => 127,
            };
            assert_eq!(instance_mask(true, token, 0x7f), mask);
            assert_eq!(instance_mask(true, token, 0x80), mask | 0x80);
        }
    }

    #[test]
    fn placement_uses_only_bits_six_through_thirteen() {
        let unrelated = !0x3fc0u32;
        assert_eq!(placement_mask(unrelated, 0x5a), 0x5a);
        for mask in 1..=u8::MAX {
            assert_eq!(placement_mask(unrelated | (u32::from(mask) << 6), 0), mask);
        }
    }
}
