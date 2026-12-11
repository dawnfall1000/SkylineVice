//! Context-free CPU part of 0298FF80 / 029905F0. Four numeric planes per
//! scene quad; this is NEVER the owner+10 indirect allocation. Camera is the
//! game camera (TLS -20), not a manufactured renderer TLS -28 object.
#![allow(dead_code)]

pub const MAX_SHADOW_QUADS: usize = 350;
pub const QUAD_BYTES: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct ShadowQuad {
    pub planes: [[u32; 4]; 4],
}
const _: () = assert!(size_of::<ShadowQuad>() == QUAD_BYTES);

#[derive(Clone, Copy, Debug)]
pub struct SceneQuad {
    pub corners: [[f32; 4]; 4],
}

/// One immutable, already source-selected scene-row/camera snapshot. Origin is
/// decoded from the active game camera, direction from scene +5E30. The original
/// corner[1].w is retained: it scales each reconstructed direction before its
/// second normalization and must not be replaced by an arbitrary radius.
#[derive(Clone, Copy, Debug)]
pub struct QuadPolicy {
    pub camera_origin: [f32; 4],
    pub scene_direction: [f32; 4],
    pub cosine: f32,
    pub sine: f32,
}

/// 0298FF80: selected aux slot0 present AND aux mode >=5 selects 1, otherwise
/// BE8776C.w. Multiply in source order. The passed sincos function is the same
/// executing-base scalar primitive, returning `(sine, cosine)`, allowing the
/// parent to preserve its scalar policy.
pub fn select_policy(
    camera_origin: [f32; 4],
    scene_direction: [f32; 4],
    slot0_present: bool,
    aux_mode: i32,
    fallback_scale: f32,
    angle_degrees: f32,
    sincos: fn(f32) -> (f32, f32),
) -> QuadPolicy {
    let scale = if slot0_present && aux_mode >= 5 {
        1.0
    } else {
        fallback_scale
    };
    // ELF 09C7E2AC = 0x3c0efa35 (binary32 pi/180), read from the pinned ELF.
    let angle = (angle_degrees * f32::from_bits(0x3c0e_fa35)) * scale;
    let (sine, cosine) = sincos(angle);
    QuadPolicy {
        camera_origin,
        scene_direction,
        sine,
        cosine,
    }
}

/// Exact numeric camera +400 decode: low float lanes plus signed packed halves
/// at bytes 12/14 times (32,32,0,0), fused as in 029905F0.
pub fn camera_origin(packed: [u8; 16]) -> [f32; 4] {
    let words: [u32; 4] = std::array::from_fn(|i| {
        u32::from_le_bytes(packed[4 * i..4 * i + 4].try_into().expect("fixed lane"))
    });
    let x = i16::from_le_bytes([packed[12], packed[13]]) as f32;
    let y = i16::from_le_bytes([packed[14], packed[15]]) as f32;
    [
        x.mul_add(32.0, f32::from_bits(words[0])),
        y.mul_add(32.0, f32::from_bits(words[1])),
        x.mul_add(0.0, f32::from_bits(words[2])),
        y.mul_add(0.0, f32::from_bits(words[3])),
    ]
}

fn mul(a: [f32; 4], b: f32) -> [f32; 4] {
    a.map(|v| v * b)
}
fn sub(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn sum3(a: [f32; 4]) -> f32 {
    (a[0] + a[1]) + (a[2] + 0.0)
}
fn dot3(a: [f32; 4], b: [f32; 4]) -> f32 {
    sum3(std::array::from_fn(|i| a[i] * b[i]))
}

/// Preserve vrsqrtps estimate plus two fused refinement operations. A sqrt/div
/// substitute changes boundary plane bits. SSE rsqrt is baseline on this x64
/// runtime; f32::mul_add has single-rounding FMA semantics without a host FMA
/// feature requirement. No finite-only clamp: original exceptional lanes flow.
fn refined_rsqrt(x: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    let r = unsafe {
        // SAFETY: SSE is mandatory on x86_64, only a register scalar is used.
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rsqrt_ss, _mm_set_ss};
        _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(x)))
    };
    #[cfg(not(target_arch = "x86_64"))]
    compile_error!("Retail shadow-plane rsqrt contract requires x86_64");
    let square = r * r;
    let product = x * square;
    let correction = product.mul_add(-0.5, 0.5);
    correction.mul_add(r, r)
}
fn normalize(a: [f32; 4]) -> [f32; 4] {
    mul(a, refined_rsqrt(dot3(a, a)))
}
fn cross(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    // PSHUFD C9/D2 + MUL followed by VFN MADD, not a dot/cross library
    // whose compiler may choose the opposite product as its fused operand.
    [
        (-a[2]).mul_add(b[1], a[1] * b[2]),
        (-a[0]).mul_add(b[2], a[2] * b[0]),
        (-a[1]).mul_add(b[0], a[0] * b[1]),
        (-a[3]).mul_add(b[3], a[3] * b[3]),
    ]
}

fn expanded_ray(mixed: [f32; 4], radius: f32) -> [f32; 4] {
    // 029905F0 computes squared length BEFORE radius multiplication, then
    // multiplies the radius-scaled direction by that unscaled rsqrt. Reversing
    // those operations cancels radius and changes binary32 rounding/sign paths.
    let inverse = refined_rsqrt(dot3(mixed, mixed));
    mul(mul(mixed, radius), inverse)
}
pub fn build_quad(row: SceneQuad, policy: QuadPolicy) -> ShadowQuad {
    let c = row.corners;
    // Source adds (0+1), (2+3), then both, then scales by .25.
    let center = std::array::from_fn(|i| ((c[0][i] + c[1][i]) + (c[2][i] + c[3][i])) * 0.25);
    let directional = mul(policy.scene_direction, policy.cosine);
    let rays: [[f32; 4]; 4] = c.map(|corner| {
        let delta = sub(corner, center);
        let radial = mul(delta, policy.sine);
        let inv_length = refined_rsqrt(dot3(delta, delta));
        let mixed = std::array::from_fn(|i| inv_length.mul_add(radial[i], directional[i]));
        expanded_ray(mixed, c[1][3])
    });
    let planes = std::array::from_fn(|i| {
        let edge = sub(c[(i + 1) % 4], c[i]);
        let normal = normalize(cross(edge, rays[i]));
        let relative = sub(c[i], policy.camera_origin);
        let distance = dot3(normal, relative).to_bits() ^ 0x8000_0000;
        [
            normal[0].to_bits(),
            normal[1].to_bits(),
            normal[2].to_bits(),
            distance,
        ]
    });
    ShadowQuad { planes }
}

/// Original append order followed by 1400 sixteen-byte-plane clamp /4. It does
/// not reorder, AABB-fit, zero padding, or substitute a frame label for count.
pub fn build_quads(rows: &[SceneQuad], policy: QuadPolicy) -> Vec<ShadowQuad> {
    rows.iter()
        .take(MAX_SHADOW_QUADS)
        .map(|row| build_quad(*row, policy))
        .collect()
}
pub fn bytes(quads: &[ShadowQuad]) -> Vec<u8> {
    quads
        .iter()
        .flat_map(|q| {
            q.planes
                .iter()
                .flat_map(|p| p.iter().flat_map(|v| v.to_le_bytes()))
        })
        .collect()
}

/// Shader v_cmpx_nlt_f32 is unordered OR not-less; an ordered >= loses NaNs.
pub fn unordered_or_not_less(value: f32, reference: f32) -> bool {
    !matches!(
        value.partial_cmp(&reference),
        Some(std::cmp::Ordering::Less)
    )
}

#[cfg(test)]
#[path = "shadow_quads_tests.rs"]
mod tests;
