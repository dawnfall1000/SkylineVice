//! Constants of the original SR denoise programs, read from the retail ISA (every value below occurs as a 32-bit literal
//! in the mounted `sr_denoising` compute stages; the count/pass columns come from
//! `target/wk-rtsrlower/denoise_constants.tsv`). They replace the guessed constants of the stand-in kernel
//! (`rt-trace-shaders/sr_denoise_bilateral.comp`): the original filters are NOT a Gaussian/normal-power joint bilateral.
//! They are Rec.709-weighted-luma, hash-sampled, tile-masked filters, so the lowered ISA (not the stand-in) is the
//! denoiser. Roles are inferences from where the literal is used; `bits` are exact.

pub(crate) struct IsaConstant {
    pub bits: u32,
    pub role: &'static str,
    /// Number of literal uses across the 27 denoise programs / number of programs.
    pub uses: u32,
    pub programs: u32,
}

pub(crate) const ISA_CONSTANTS: &[IsaConstant] = &[
    IsaConstant { bits: 0x3e59_999a, role: "luma weight R = 0.2125 (colour -> luminance; with G/B below)", uses: 137, programs: 25 },
    IsaConstant { bits: 0x3f37_2474, role: "luma weight G = 0.7154", uses: 137, programs: 25 },
    IsaConstant { bits: 0x3d93_a92a, role: "luma weight B = 0.0721", uses: 137, programs: 25 },
    IsaConstant { bits: 0x437f_0000, role: "255.0 (unorm8 packing of normals/flags)", uses: 208, programs: 15 },
    IsaConstant { bits: 0x3b80_8081, role: "1/255", uses: 24, programs: 3 },
    IsaConstant { bits: 0x3a00_0801, role: "2/4095 (12-bit unorm -> [-1, 1] as x*c-1: octahedral normal decode, 12+12 bit pairs)", uses: 176, programs: 16 },
    IsaConstant { bits: 0x0019_660d, role: "LCG multiplier 1664525 (per-pixel hash sampling)", uses: 89, programs: 16 },
    IsaConstant { bits: 0x3c6e_f35f, role: "LCG increment 1013904223 (per-pixel hash sampling)", uses: 113, programs: 20 },
    IsaConstant { bits: 0x915f_77f5, role: "hash multiplier (sample jitter)", uses: 30, programs: 10 },
    IsaConstant { bits: 0x461c_4000, role: "10000.0 (luminance / variance clamp)", uses: 99, programs: 15 },
    IsaConstant { bits: 0x477f_8000, role: "65408.0 (largest finite f16-range value used as clamp)", uses: 60, programs: 17 },
    IsaConstant { bits: 0x38d1_b717, role: "1e-4 (epsilon)", uses: 48, programs: 8 },
    IsaConstant { bits: 0x3a83_126f, role: "1e-3 (epsilon / depth tolerance)", uses: 46, programs: 12 },
    IsaConstant { bits: 0x3727_c5ac, role: "1e-5 (epsilon)", uses: 43, programs: 17 },
    IsaConstant { bits: 0x3780_0000, role: "2^-16 (16-bit fraction scale)", uses: 30, programs: 25 },
    IsaConstant { bits: 0x3e80_0000, role: "0.25", uses: 111, programs: 9 },
    IsaConstant { bits: 0x3f35_04f3, role: "sqrt(0.5)", uses: 21, programs: 3 },
    IsaConstant { bits: 0x3fc9_0fdb, role: "pi/2", uses: 12, programs: 10 },
    IsaConstant { bits: 0x3f49_0fdb, role: "pi/4", uses: 10, programs: 10 },
];

/// Little-endian byte pattern of a literal, for searching a program image.
pub(crate) fn literal_bytes(bits: u32) -> [u8; 4] {
    bits.to_le_bytes()
}
