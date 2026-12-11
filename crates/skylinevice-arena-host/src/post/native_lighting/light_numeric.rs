//! Exact scalar/layout kernels for the native N1 producer.
//! Authority: contracts/cpu.md; original 062F6D30 and C90510.
//! No original C90510 invocation, fake descriptor argument, or index clearing.
#[path = "numeric_abi.rs"]
pub mod numeric_api;
pub use numeric_api::{NumericArgs, NumericEnvironment, TimecycleNumeric};

#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
core::arch::global_asm!(include_str!("numeric_kernel.S"));

#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
unsafe extern "sysv64" {
    fn sv_lighting_numeric_n1(
        out: *mut numeric_api::NumericN1,
        light: *const [u8; 976],
        args: *const NumericArgs,
        environment: *const NumericEnvironment,
    );
}

use super::interface::{NumericLightN1, ProxyRecord};
use super::worklists::{cvttss2si, sse_max, sse_min};

pub const PROXY_TYPES: [u32; 4] = [1, 4, 32, 2];
pub const PROXY_VARIATIONS: [u16; 4] = [1, 5, 7, 3];
pub const PROXY_INDEX_ROOTS: [u16; 4] = [36, 36, 36, 42];

/// One immutable title light snapshot. CPU pointers/descriptor indices must
/// never be interpreted as native GPU handles.
#[derive(Clone)]
pub struct LightBytes(pub Box<[u8; 976]>);
impl LightBytes {
    pub fn byte(&self, offset: usize) -> u8 {
        self.0[offset]
    }
    pub fn u16(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.0[offset], self.0[offset + 1]])
    }
    pub fn u32(&self, offset: usize) -> u32 {
        u32::from_le_bytes(
            self.0[offset..offset + 4]
                .try_into()
                .expect("fixed light field"),
        )
    }
    pub fn u64(&self, offset: usize) -> u64 {
        u64::from_le_bytes(
            self.0[offset..offset + 8]
                .try_into()
                .expect("fixed light field"),
        )
    }
    pub fn f32(&self, offset: usize) -> f32 {
        f32::from_bits(self.u32(offset))
    }
    pub fn kind(&self) -> u32 {
        self.u32(0x84)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub axis: [f32; 4],
    pub origin: [f32; 4],
}

/// vhaddps twice after blending lane3 to +0, NOT an FMA dot reduction.
pub fn projected_depth(relative: [f32; 3], axis: [f32; 4]) -> f32 {
    let x = relative[0] * axis[0];
    let y = relative[1] * axis[1];
    let z = relative[2] * axis[2];
    (x + y) + (z + 0.0)
}
pub fn relative_position(light: &LightBytes, camera: Camera) -> [f32; 3] {
    std::array::from_fn(|i| light.f32(i * 4) - camera.origin[i])
}
/// Comparator quantity is z-r, maximum is z+r. Preserve separate operations.
pub fn depth_interval(light: &LightBytes, camera: Camera) -> [f32; 2] {
    let mut r = light.f32(0x40);
    if light.kind() == 4 {
        r = 0.5f32.mul_add(light.f32(0x70), r);
    }
    r = sse_max(r, r * light.f32(0x33c));
    let z = projected_depth(relative_position(light, camera), camera.axis);
    [z - r, r + z]
}

/// ELF 00C9108E..00C910B6: ordered clamps, otherwise one f32 FMA and
/// CVTTSS2SI low byte. Resource presence is deliberately not an argument.
pub fn quantize_scalar(value: f32) -> u8 {
    if value > 1.0 {
        255
    } else if value < 0.0 {
        0
    } else {
        cvttss2si(255.0f32.mul_add(value, 0.5)) as u8
    }
}

pub fn f16_to_f32(value: u16) -> f32 {
    let sign = ((value & 0x8000) as u32) << 16;
    let exponent = (value >> 10) & 31;
    let fraction = value & 1023;
    let bits = if exponent == 31 {
        sign | 0x7f800000 | ((fraction as u32) << 13)
    } else if exponent != 0 {
        sign | (((exponent as u32) + 112) << 23) | ((fraction as u32) << 13)
    } else if fraction == 0 {
        sign
    } else {
        let shift = (fraction as u32).leading_zeros() - 21;
        let normalized = (fraction as u32) << shift;
        sign | ((113 - shift) << 23) | ((normalized & 1023) << 13)
    };
    f32::from_bits(bits)
}

/// ELF 062F97CA..9858, ordered half comparisons.
pub fn proxy_high_flag(light: &LightBytes) -> u32 {
    let a = light.byte(0x80) & 0x80 != 0
        && ((light.byte(0x302) == 2 && f16_to_f32(light.u16(0x300)) < 1.0)
            || f16_to_f32(light.u16(0x2f0)) > 0.0);
    let b = light.byte(0x3c3) & 2 != 0 && light.u32(0x7c) & 0x08000000 != 0;
    if light.byte(0x3c0) != 0xff && (a || b) {
        0x80000000
    } else {
        0
    }
}

/// Producer values from CPU 01FA93A0 and the base sincosf call; they are
/// evaluated from the same borrowed light, never from loading-screen constants.
#[derive(Clone, Copy)]
pub struct ProxyInputs {
    pub radius: f32,
    pub sincos: Option<[f32; 2]>,
    pub viewport_default_lane1: f32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NumericError {
    OrdinalOutOfRange(usize),
    UnsupportedLightType(u32),
    MissingType2SinCos,
    UnsupportedCpuFeatures,
    InvalidFrameHalf(u8),
}

/// Exact 136-byte proxy stream, including all defined zero lanes.
pub fn proxy_record(
    light: &LightBytes,
    camera: Camera,
    ordinal: usize,
    source_flags: Option<u32>,
    inputs: ProxyInputs,
) -> Result<(usize, ProxyRecord), NumericError> {
    if ordinal >= 384 {
        return Err(NumericError::OrdinalOutOfRange(ordinal));
    }
    let bucket = match light.kind() {
        1 => 0,
        4 => 1,
        32 => 2,
        2 => 3,
        other => return Err(NumericError::UnsupportedLightType(other)),
    };
    let mut words = [0u32; 34];
    let relative = relative_position(light, camera);
    for i in 0..3 {
        words[i] = relative[i].to_bits();
        words[4 + i] = light.u32(0x20 + i * 4);
        words[8 + i] = light.u32(0x30 + i * 4);
    }
    words[3] = (ordinal as u32 & 0x1ff) | proxy_high_flag(light);
    words[11] = source_flags.unwrap_or(0);
    let r0 = sse_max(inputs.radius, 0.01);
    let r = sse_max(r0, r0 * light.f32(0x33c));
    let (near, far) = if light.kind() == 4 {
        let half_length = 0.5 * light.f32(0x70);
        let offset: [f32; 3] = std::array::from_fn(|i| half_length * light.f32(0x20 + i * 4));
        let minus = projected_depth(
            std::array::from_fn(|i| relative[i] - offset[i]),
            camera.axis,
        );
        let plus = projected_depth(
            std::array::from_fn(|i| offset[i] + relative[i]),
            camera.axis,
        );
        (sse_min(minus, plus), sse_max(minus, plus))
    } else {
        let z = projected_depth(relative, camera.axis);
        (z, z)
    };
    let tail = match light.kind() {
        4 => {
            words[7] = light.u32(0x2c);
            light.f32(0x70)
        }
        32 => {
            words[7] = light.u32(0x2c);
            0.0
        }
        2 => {
            let [sin, cos] = inputs.sincos.ok_or(NumericError::MissingType2SinCos)?;
            words[7] = sin.to_bits();
            cos
        }
        1 => inputs.viewport_default_lane1,
        _ => unreachable!("type checked above"),
    };
    for word in &mut words[28..31] {
        *word = r.to_bits();
    }
    words[31] = tail.to_bits();
    words[32] = (near - r).to_bits();
    words[33] = (far + r).to_bits();
    Ok((bucket, ProxyRecord { words }))
}

/// Native instruction-ordered kernel admission, not a title CPU-state gate.
/// No fallback zero record on unsupported platforms or hardware.
pub fn numeric_capable() -> bool {
    #[cfg(all(target_arch = "x86_64", target_os = "windows"))]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("fma")
            && std::is_x86_feature_detected!("f16c")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(all(target_arch = "x86_64", target_os = "windows")))]
    {
        false
    }
}

/// Produce all 512 bytes using owned numerical inputs only. FP control is never
/// changed; NaNs, signed zeros, reciprocal estimates and instruction FMA order
/// remain those of the source-derived kernel. Resources are retained separately.
pub fn emit_numeric(
    light: &LightBytes,
    args: &NumericArgs,
    environment: &NumericEnvironment,
) -> Result<NumericLightN1, NumericError> {
    if !matches!(light.kind(), 1 | 2 | 4 | 32) {
        return Err(NumericError::UnsupportedLightType(light.kind()));
    }
    if 0x3bc + 2 * usize::from(args.frame_half_index) + 2 > light.0.len() {
        return Err(NumericError::InvalidFrameHalf(args.frame_half_index));
    }
    if !numeric_capable() {
        return Err(NumericError::UnsupportedCpuFeatures);
    }
    let mut out = numeric_api::NumericN1([0; 512]);
    #[cfg(all(target_arch = "x86_64", target_os = "windows"))]
    // SAFETY: feature checks precede entry. Fixed-size owned snapshots match the
    // compile-asserted ABI; the indexed source-half read is checked in-record.
    // SysV64 is explicit even on Windows, with fixed-stack SEH unwind metadata.
    unsafe {
        sv_lighting_numeric_n1(&mut out, &*light.0, args, environment);
    }
    #[cfg(not(all(target_arch = "x86_64", target_os = "windows")))]
    let _ = (light, args, environment, &mut out);
    // Decode fields rather than transmuting an array to a differently aligned type.
    let w = |at: usize| u32::from_le_bytes(out.0[at..at + 4].try_into().expect("N1 field"));
    Ok(NumericLightN1 {
        words_00_2f: std::array::from_fn(|i| w(i * 4)),
        scalar_30_u8: w(0x30),
        words_34_4b: std::array::from_fn(|i| w(0x34 + i * 4)),
        scalar_4c_u8: w(0x4c),
        words_50_5f: std::array::from_fn(|i| w(0x50 + i * 4)),
        scalar_60_u8: w(0x60),
        words_64_1ff: std::array::from_fn(|i| w(0x64 + i * 4)),
    })
}

/// Exact per-item scalar predicate at the deferred producer callsite, not a
/// renderer-context predicate or loading-screen constant.
pub fn classified_tail_gate(light: &LightBytes) -> bool {
    let flags = light.u32(0x7c);
    if flags & 8 != 0 {
        light.byte(0x3cb) & 0x0c == 0 && light.u32(0x80) & 0x800000 == 0
    } else if flags & 0x400 != 0 {
        light.byte(0x368) & 1 != 0
    } else {
        flags & 0x10 != 0
    }
}

#[cfg(test)]
#[path = "cpu_test_inputs.rs"]
pub(crate) mod test_inputs;

#[cfg(test)]
#[path = "cpu_numeric_tests.rs"]
mod numeric_tests;

#[cfg(test)]
#[path = "light_numeric_tests.rs"]
mod tests;
