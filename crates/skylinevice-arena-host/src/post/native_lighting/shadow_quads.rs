//! Context-free CPU part of 0298FF80 / 029905F0. Four numeric planes per
//! scene quad; this is NEVER the owner+10 indirect allocation. Camera is the
//! game camera (TLS -20), not a manufactured renderer TLS -28 object.
#![allow(dead_code)]

use super::title::{self, Addr, TitleRead};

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

// ---------------------------------------------------------------------------
// 0298FF80 owner+0xB8..+0x108 stores: the 482BFEAF classifier constants.
//
// Stock 0643AC90 publishes `owner+0xB8` (0x50 bytes) right after calling
// 0298FF80. On PC 0643AC90 is native, so neither runs; the block is built
// here exactly as 029901EA..02990435 stores it and ring-uploaded. Bytes the
// function does not store (+0xC8..+0xE3, +0xE8..+0xF7, +0xFC..+0xFF) keep the
// owner's current title bytes, as the stock publication would. The other
// reader of owner+0xB8 (0643B3A0) calls 0298FF80 itself first, so nothing is
// written back to title memory.

/// 0643AC90 `PublishTransientShaderConstantRecord(ctx, id, owner+0xB8, 0x50)`.
pub const CLASSIFIER_CONSTANT_BYTES: usize = 0x50;
/// First owner byte 0298FF80 folds into the +0xB8 flags (owner+0x109..=+0x121).
const OWNER_FLAG_BYTES: u64 = 0x109;

/// Everything 0298FF80 reads for its owner+0xB8.. stores, already selected
/// from title memory in source terms (see `read_classifier_constants`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClassifierConstantInputs {
    /// owner+0xB8..+0x108 before the stores.
    pub previous: [u8; CLASSIFIER_CONSTANT_BYTES],
    /// owner+0x109..=+0x121.
    pub owner: [u8; 25],
    /// WorldBatchScissorScreenWidth (D6FABB0), RetailRegularTailExpectedSecondDepthExtent (D6FABB4).
    pub extent: [u32; 2],
    /// `[rbp-57E8]` low byte: the D6FFD88 handle test (0298FFC7, 02990505..02990564).
    pub handle_live: bool,
    /// dword scene[p^1]+0x6140 (r14, `<< 19`).
    pub cascade_mode: u32,
    /// word scene[p ^ (byte [tls-0xF0] & 6 != 0)]+0x61B0 (r15).
    pub thread_flags: u16,
    /// word scene[p^1]+0x61B0 (bit 1 at 0299016D, bit 5 at 029903E5).
    pub scene_flags: u16,
    /// dword scene[p^1]+0x62A0 (0299015D: accepted 7..=12).
    pub scene_processing: u32,
    /// r12b: `[C167830]+0x248 != 0 && dword [C167830]+8 >= 5`.
    pub ray: bool,
    /// dword +0x10 of sub_6438510's output, read only when `ray` and
    /// `[CC360C0]+0x18D == 1` (02990588..029905C0); `<< 22`.
    pub aux_state_word: Option<u32>,
    /// f32 D79AF38 (02990134..02990144, `> 0.0` ordered).
    pub processing_scale: f32,
    /// dword BE86BF4.
    pub be86bf4: u32,
    /// `[BF1A4C0] != 0` (g_retailSceneTailTextureA4C0).
    pub tail_texture: bool,
    /// r9b: byte BE77800 when the BE779F8 laser condition holds, else 0.
    pub laser: u8,
    /// BE846A0 as 0298FF80 just stored it (029900A0).
    pub quad_count: u32,
    /// dwords BE86BA4, BE86BA8 (029903EB selects one by scene bit 5).
    pub e4: [u32; 2],
    /// `[BF0E628]`: (word `[[+8]+0x38]`, byte `[+0x12]`), None when null.
    pub f8_source: Option<(u16, u8)>,
}

impl ClassifierConstantInputs {
    fn o(&self, offset: u64) -> u32 {
        u32::from(self.owner[(offset - OWNER_FLAG_BYTES) as usize])
    }

    /// owner+0xB8: 029901EA..029903B0 in register order (all ORs except the
    /// `lea r10d,[r13+r10*2]` addition at 02990291).
    pub fn flags(&self) -> u32 {
        let o = |off| self.o(off);
        let live = u8::from(self.handle_live);
        let ray = u32::from(self.ray);
        // 0299012B..02990195 (r13).
        let shadow_ray = if o(0x10D) == 1
            && self.processing_scale > 0.0
            && self.scene_processing.wrapping_sub(13) >= 0xFFFF_FFFA
            && self.scene_flags & 2 != 0
            && self.be86bf4 == 0
        {
            if self.thread_flags & 4 == 0 { 0 } else { (ray ^ 1) << 2 }
        } else {
            0
        };
        // 02990199..0299022D (r8).
        let tail = if o(0x10E) == 0 {
            0
        } else {
            u32::from(self.tail_texture) << 3
        };
        let b10b = live & self.owner[(0x10B - OWNER_FLAG_BYTES) as usize];
        let b10c = live & self.owner[(0x10C - OWNER_FLAG_BYTES) as usize] & self.owner[(0x10B - OWNER_FLAG_BYTES) as usize];
        let low = (shadow_ray | tail).wrapping_add(u32::from(b10c) * 2) | u32::from(b10b);
        let clear = u32::from(self.thread_flags & 4 == 0) | ray;
        let edi = (clear << 5) | (ray << 6) | (o(0x10F) << 4);
        let not_10a = if o(0x109) == 0 { 0 } else { ((!o(0x10A)) & 1) << 8 };
        let not_11c = if o(0x11B) == 0 { 0 } else { ((!o(0x11C)) & 1) << 16 };
        let laser = (u32::from(self.laser) & o(0x11D) & 1) << 14;
        let state = self.aux_state_word.map_or(0, |w| w << 22);
        low | (o(0x110) << 7)
            | not_10a
            | (o(0x111) << 9)
            | (o(0x112) << 10)
            | edi
            | (self.cascade_mode << 19)
            | (o(0x115) << 11)
            | state
            | (o(0x113) << 12)
            | (o(0x114) << 18)
            | laser
            | (o(0x11E) << 15)
            | (o(0x11F) << 29)
            | not_11c
            | (o(0x120) << 17)
            | (o(0x121) << 13)
            | (o(0x116) << 24)
            | (o(0x118) << 26)
            | (o(0x117) << 25)
            | (o(0x11A) << 28)
            | (o(0x119) << 27)
    }
}

/// 02990408..02990422: `max(1, word >> ((byte >> 1) & 15))` converted as a
/// signed dword (`vcvtsi2ss`); a null BF0E628 stores 0.0 (029905C8).
pub fn f8_scale(source: Option<(u16, u8)>) -> f32 {
    source.map_or(0.0, |(extent, byte)| {
        let v = u32::from(extent) >> ((byte >> 1) & 15);
        (if v < 1 { 1 } else { v }) as i32 as f32
    })
}

/// 029904BA..029900A0: 4 planes per scene row, clamped to 1400, /4 (signed).
pub fn quad_count(rows: i32) -> u32 {
    let planes = if rows > 0 { rows.wrapping_mul(4).min(1400) } else { 0 };
    (planes / 4) as u32
}

/// 02990505..02990564: the D6FFD88 handle test (`[rbp-57E8]`).
pub fn handle_live(handle: u64, pool_base: u64, pool_stride: u32, d79ff40: u32) -> Option<bool> {
    if handle == 0 {
        return Some(false);
    }
    let quotient = handle.wrapping_sub(pool_base).checked_div(u64::from(pool_stride))?;
    let index = quotient as u16;
    let high = if d79ff40 < 0x1F { d79ff40 << 18 } else { 0xFFFC_0000 };
    if (index as i16) < 0 {
        return Some(false);
    }
    let packed = u32::from(index) | high;
    let mode = high >> 16;
    Some(if mode & 1 != 0 {
        packed < 0x0400_0000
    } else {
        (mode & 2) != 0 || packed < 0x007C_0000
    })
}

/// owner+0xB8..+0x108 after 0298FF80, as 0643AC90 publishes it.
pub fn classifier_constants(i: &ClassifierConstantInputs) -> [u8; CLASSIFIER_CONSTANT_BYTES] {
    let mut out = i.previous;
    let mut put = |owner_offset: usize, value: u32| {
        let at = owner_offset - 0xB8;
        out[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    let tiles = i.extent.map(|v| v.wrapping_add(15) >> 4);
    // 0299025B stores +0x104 before the flags word; order is not observable.
    put(0x104, i.quad_count);
    put(0xB8, i.flags());
    put(0xBC, tiles[1].wrapping_mul(tiles[0]));
    put(0xC0, tiles[0]);
    put(0xC4, tiles[1]);
    put(0xE4, i.e4[usize::from(i.scene_flags & 0x20 != 0)]);
    put(0xF8, f8_scale(i.f8_source).to_bits());
    put(0x100, 0);
    out
}

/// sub_6438510(out, state): only dword out+0x10 reaches 0298FF80 (029905BD).
pub fn aux_state_word(t: &dyn TitleRead, state: u64) -> anyhow::Result<u32> {
    let at = |off: u64| Addr::Ptr(state.wrapping_add(off));
    if t.u8(at(0x18F))? == 1 && t.u8(at(0x190))? == 1 {
        // 06438522: out[0..0x30] = state[0x210..0x240], so out+0x10 = +0x220.
        let mode = t.u32(at(0x184))?;
        if mode.wrapping_sub(2) < 2 {
            // 064385C1.
            Ok(1)
        } else if mode <= 1 {
            // 0643854E..0643856C: out[0..0x20] = rc[0x44..0x64].
            let rc = if t.u8(at(0x191))? != 0 { 0x30 } else { 0x60 };
            t.u32(at(rc + 0x54))
        } else if t.u8(at(0x1A6))? == 1 {
            // 064385B8.
            Ok(1)
        } else {
            t.u32(at(0x220))
        }
    } else {
        // 06438593: out[0x10..] = state[48*mode + 0x54..] (mode sign-extended).
        let mode = i64::from(t.u32(at(0x184))? as i32);
        t.u32(Addr::Ptr(
            (state as i64).wrapping_add(48 * mode + 0x54) as u64,
        ))
    }
}

/// CascadeShadowSceneState slot `slot` (stride 0x3360) + `offset`, as stock
/// computes it (`movsxd; imul 3360h`, no range check).
fn scene_va(slot: i64, offset: u32) -> u32 {
    (i64::from(title::SCENE_STATE) + slot * title::SCENE_STATE_STRIDE as i64 + i64::from(offset))
        as u32
}

/// Reads every 0298FF80 input of the owner+0xB8 block. `tls` is the job
/// thread's TLS self pointer (`fs:[0]`).
pub fn read_classifier_constants(
    t: &dyn TitleRead,
    owner: u64,
    tls: u64,
) -> anyhow::Result<ClassifierConstantInputs> {
    use anyhow::Context;
    let g = |va| Addr::Global(va);
    let mut previous = [0; CLASSIFIER_CONSTANT_BYTES];
    t.bytes(Addr::Ptr(owner + 0xB8), &mut previous)?;
    let mut owner_bytes = [0; 25];
    t.bytes(Addr::Ptr(owner + OWNER_FLAG_BYTES), &mut owner_bytes)?;
    let handle = t.u64(g(0x0D6F_FD88))?;
    let handle_live = if handle == 0 {
        false
    } else {
        let pool = t.u64(g(0x0C57_ECE8))?;
        handle_live(
            handle,
            t.u64(Addr::Ptr(pool))?,
            t.u32(Addr::Ptr(pool + 8))?,
            t.u32(g(0x0D79_FF40))?,
        )
        .context("0298FF80 D6FFD88 pool stride is zero")?
    };
    let parity = i64::from(t.u32(g(title::SCENE_PARITY_CELL))? as i32);
    let other = parity ^ 1;
    let thread = t.u8(Addr::Ptr(tls.checked_sub(0xF0).context("0298FF80 TLS")?))? & 6 != 0;
    let word = |va| -> anyhow::Result<u16> {
        let mut b = [0; 2];
        t.bytes(g(va), &mut b)?;
        Ok(u16::from_le_bytes(b))
    };
    let aux = t.u64(g(title::AUX_ROOT_CELL))?;
    let ray = t.u64(Addr::Ptr(aux + 0x248))? != 0 && t.u32(Addr::Ptr(aux + 8))? as i32 >= 5;
    let aux_state_word = if ray {
        let state = t.u64(g(AUX_STATE_ROOT))?;
        if t.u8(Addr::Ptr(state + 0x18D))? == 1 {
            Some(aux_state_word(t, state)?)
        } else {
            None
        }
    } else {
        None
    };
    // 029901A6..029901E7.
    let manager = t.u64(g(0x0BE7_79F8))?;
    let laser = if manager != 0 && t.u64(Addr::Ptr(t.u64(Addr::Ptr(manager + 8))?))? != 0 && {
        let bits = t.u32(Addr::Ptr(manager + 0xAC))? | t.u32(Addr::Ptr(manager + 0x9C))?;
        bits != 0 || {
            let secondary = t.u64(Addr::Ptr(manager + 0xD8))?;
            secondary != 0 && t.u32(Addr::Ptr(secondary + 0x114))? != 0
        }
    } {
        t.u8(g(0x0BE7_7800))?
    } else {
        0
    };
    // 0299007F: rows at scene + (p^1)*0x20D60 + 0xED90.
    let rows = t.u32(Addr::Global(
        (i64::from(title::SCENE_STATE) + other * 0x20D60 + 0xED90) as u32,
    ))? as i32;
    let aces = t.u64(g(0x0BF0_E628))?;
    let f8_source = if aces == 0 {
        None
    } else {
        let record = t.u64(Addr::Ptr(aces + 8))?;
        let mut b = [0; 2];
        t.bytes(Addr::Ptr(record + 0x38), &mut b)?;
        Some((u16::from_le_bytes(b), t.u8(Addr::Ptr(aces + 0x12))?))
    };
    Ok(ClassifierConstantInputs {
        previous,
        owner: owner_bytes,
        extent: [t.u32(g(0x0D6F_ABB0))?, t.u32(g(0x0D6F_ABB4))?],
        handle_live,
        cascade_mode: t.u32(g(scene_va(other, 0x6140)))?,
        thread_flags: word(scene_va(parity ^ i64::from(thread), 0x61B0))?,
        scene_flags: word(scene_va(other, 0x61B0))?,
        scene_processing: t.u32(g(scene_va(other, 0x62A0)))?,
        ray,
        aux_state_word,
        processing_scale: t.f32(g(0x0D79_AF38))?,
        be86bf4: t.u32(g(0x0BE8_6BF4))?,
        tail_texture: t.u64(g(0x0BF1_A4C0))? != 0,
        laser,
        quad_count: quad_count(rows),
        e4: [t.u32(g(0x0BE8_6BA4))?, t.u32(g(0x0BE8_6BA8))?],
        f8_source,
    })
}

/// CascadeShadowAuxStateRecordRoot (02990588 `mov rsi,[0CC360C0]`).
pub const AUX_STATE_ROOT: u32 = 0x0CC3_60C0;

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
