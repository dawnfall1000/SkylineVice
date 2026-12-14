//! VS30 can skip the A609 rotation stream only if no vertex can request it.

/// The caller supplies the entire initialized vertex buffer, including its header.
pub(super) fn excludes_rotation(bytes: &[u8]) -> bool {
    let Some(header) = bytes.get(0x20..0x24) else {
        return false;
    };
    let mut words = bytes.chunks_exact(4);
    if !words.remainder().is_empty() {
        return false;
    }

    // PC 294, 2C8..320: low nibble five selects MTBUF format 60 (u8x4).
    // Its fourth component has a zero high byte regardless of the stored bytes.
    if header[0] & 0x0f == 5 {
        return true;
    }

    // Raw base and stride are both dword aligned. Include even the header and
    // unreferenced words to avoid depending on the runtime index stream.
    // PC 4F8..5A4 tests byte 3 and bits 20..23 of the same little-endian v3.
    !words.any(|word| word[3] == 0xb2 && (1..=4).contains(&(word[2] >> 4)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_input_never_proves_exclusion() {
        let bytes = [5; 40];
        for size in [0, 4, 32, 33, 35, 37, 38, 39] {
            assert!(!excludes_rotation(&bytes[..size]));
        }
    }

    #[test]
    fn typed_load_zero_extends_even_with_matching_raw_bytes() {
        let mut bytes = [0; 36];
        bytes[32..].copy_from_slice(&0xb240_00f5u32.to_le_bytes());
        assert!(excludes_rotation(&bytes));
        bytes[32] = 0xf6;
        assert!(!excludes_rotation(&bytes));
    }

    #[test]
    fn raw_load_requires_both_tests_in_one_aligned_word() {
        let mut bytes = [0; 48];
        bytes[..4].copy_from_slice(&0xb200_0000u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&0xb140_0000u32.to_le_bytes());
        bytes[9..13].copy_from_slice(&0xb210_0000u32.to_le_bytes());
        for nibble in 0u8..16 {
            bytes[44..].copy_from_slice(&[0xff, 0xff, (nibble << 4) | 15, 0xb2]);
            assert_eq!(excludes_rotation(&bytes), !(1..=4).contains(&nibble));
        }
        bytes.fill(0);
        bytes[..4].copy_from_slice(&0xb210_0000u32.to_le_bytes());
        assert!(!excludes_rotation(&bytes));
    }
}
