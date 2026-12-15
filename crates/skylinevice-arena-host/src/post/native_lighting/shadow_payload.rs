//! MV-16 CPU payloads, built natively per frame (brief P1, contract N §5):
//!
//! - `064398F0`: the 560-byte constants record published to `word_BE85DC4`
//!   (class-3 hash `37F2F968`, owner word `+0x9E`), transcribed from the ELF
//!   instructions `06439ACC..0643A3E3`, plus that function's own camera stores
//!   (`+0x6CC`, `fs:-0xA40`, the `+0x714 != 1` viewport rebuild
//!   `0643A4D9..0643A609`).
//! - `0298FF80`: `BE846A0` (quad count), `BE7EF20` (CascadeShadowRevealCpuPayload,
//!   64 bytes per quad) and the `owner+0xB8` classifier block, through the
//!   existing `shadow_quads` port.
//!
//! Callee boundary (not ported here, see the handoff): `064398F0` calls
//! `ActivateViewportCore 0196C4A0` (camera `+0x714 == 1`; its projection
//! rebuild IS ported, [`viewport_core_projection`]) or
//! `ComputeDerivedCameraMatrices 01959C50` + `UpdateRendererForActiveCamera
//! 0195A3D0` (rebuild path), then `ActivateRetailCameraConstants 01969FC0` on a
//! 0x730-byte camera copy. The block reads the copy's `+0x40..+0x7F` (written
//! by `01969FC0` from camera `+0xC0..+0xEF`; that straight-line transform,
//! `01969FF2..0196A098`, IS ported in [`view_rows`]) and `+0x80..+0xBF` (the
//! projection: rebuilt here on both paths, see [`ProjectionSource`]). The
//! remaining callee side effects are not replayed (logged once).
//!
//! Numerics: every FMA is `f32::mul_add` in the operand order of the
//! instruction form (132/213/231); `vrsqrtss`/`vrcpps` use the host SSE
//! estimate instructions, as `shadow_quads.rs` does (bit-identical to the
//! title only on a host whose estimate tables match the PS5's Zen 2).
#![allow(dead_code)]

use super::shadow_quads::{self, QuadPolicy, SceneQuad, ShadowQuad};
use super::title::{self, Addr, TitleRead};
use anyhow::{Context, Result, ensure};

/// `PublishTransientShaderConstantRecord(ctx, word_BE85DC4, &D, 0x230)` at 0643A434.
pub const REVEAL_CONSTANT_BYTES: usize = 0x230;
pub const REVEAL_CONSTANT_HASH: u32 = 0x37F2_F968;
/// `word_BE85DC4`: the class-3 semantic id of the block (0 = stock skips the publication).
pub const REVEAL_CONSTANT_SLOT_CELL: u32 = 0x0BE8_5DC4;
/// D+0x130: `memcpy(D+0x130, S+0x3024, count << 6)` (0643A3D9). Four 64-byte
/// rows end exactly at D+0x230; a larger count overruns the stack canary.
pub const MAX_CASCADE_ROWS: i32 = 4;
/// Bytes of D that 064398F0 neither zeroes nor stores (stack leftovers in stock).
pub const UNWRITTEN: std::ops::Range<usize> = 0x12C..0x130;

/// Rodata constants read by 064398F0 / 01969FC0 / 0298FF80, as binary32 bits
/// from the pinned ELF (checked by `rodata_constants_match_elf`).
pub(crate) mod k {
    pub const ONE: u32 = 0x3F80_0000; // 09C7A2DC
    pub const TWO: u32 = 0x4000_0000; // 09C7B9A8
    pub const HALF: u32 = 0x3F00_0000; // 09C7B784
    pub const RAY_SCALE: u32 = 0x3BA3_D70A; // 09C7E4A4 (0.005)
    pub const SIGN: u32 = 0x8000_0000; // 09C7BE20
    pub const ABS: u32 = 0x7FFF_FFFF; // 09C7DDC0
    pub const MIN_TILT: u32 = 0xBEB3_3333; // 09C7A0CC (-0.35)
    pub const TILT_SCALE: u32 = 0x3F8E_38E3; // 09C7E138 (1.1111111)
    pub const TILT_BIAS: u32 = 0x3FB1_C71C; // 09C7B42C (1.3888888)
    pub const TILT_LIMIT: u32 = 0xBF4C_CCCD; // 09C7AE9C (-0.8)
    pub const LANE1_SCALE: [u32; 4] = [0, 0x3CCC_CCCD, 0, 0]; // 09AB3510 (0.025)
    pub const MINUS_THREE: u32 = 0xC040_0000; // 09C7C980
    pub const MINUS_HALF: u32 = 0xBF00_0000; // 09C7BC04
    pub const ONE_AND_HALF: u32 = 0x3FC0_0000; // 09C7AE80
    /// 09C94DC0: indexed by `(flags & 0x20) == 0`.
    pub const FLAG_TABLE: [u32; 2] = [0x3FC0_0000, 0x3F80_0000];
    pub const RAMP_0: u32 = 0x3E80_0000; // 09C7B2D8 (0.25)
    pub const RAMP_1: u32 = 0x3E8A_AAAB; // 09C7A62C (0.27083334)
    pub const RAMP_2: u32 = 0x3EB5_5556; // 09C7D1A8 (0.35416669)
    pub const RAMP_3: u32 = 0x3F2A_AAAB; // 09C7B9EC (0.6666667)
    pub const RAMP_4: u32 = 0x3F40_0000; // 09C7D2E0 (0.75)
    pub const RAMP_5: u32 = 0x3F45_5555; // 09C7A630 (0.7708333)
    pub const FORTY_EIGHT: u32 = 0x4240_0000; // 09C7AF68
    pub const TWELVE: u32 = 0x4140_0000; // 09C7E014
    pub const MINUS_TWELVE: u32 = 0xC140_0000; // 09C7BE60
    pub const MINUS_3_25: u32 = 0xC050_0000; // 09C7E584
    pub const MINUS_EIGHT: u32 = 0xC100_0000; // 09C7C06C
    pub const MINUS_36: u32 = 0xC210_0000; // 09C7B1A8
    pub const DEGREES: u32 = 0x3C0E_FA35; // 09C7E2AC (pi/180)
    pub const MINUS_ONE: u32 = 0xBF80_0000; // 09C7B0AC

    /// (VA, bits) of every scalar above, for the ELF check.
    pub const SCALARS: [(u32, u32); 27] = [
        (0x09C7_A2DC, ONE),
        (0x09C7_B9A8, TWO),
        (0x09C7_B784, HALF),
        (0x09C7_E4A4, RAY_SCALE),
        (0x09C7_BE20, SIGN),
        (0x09C7_DDC0, ABS),
        (0x09C7_A0CC, MIN_TILT),
        (0x09C7_E138, TILT_SCALE),
        (0x09C7_B42C, TILT_BIAS),
        (0x09C7_AE9C, TILT_LIMIT),
        (0x09C7_C980, MINUS_THREE),
        (0x09C7_BC04, MINUS_HALF),
        (0x09C7_AE80, ONE_AND_HALF),
        (0x09C7_B2D8, RAMP_0),
        (0x09C7_A62C, RAMP_1),
        (0x09C7_D1A8, RAMP_2),
        (0x09C7_B9EC, RAMP_3),
        (0x09C7_D2E0, RAMP_4),
        (0x09C7_A630, RAMP_5),
        (0x09C7_AF68, FORTY_EIGHT),
        (0x09C7_E014, TWELVE),
        (0x09C7_BE60, MINUS_TWELVE),
        (0x09C7_E584, MINUS_3_25),
        (0x09C7_C06C, MINUS_EIGHT),
        (0x09C7_B1A8, MINUS_36),
        (0x09C7_E2AC, DEGREES),
        (0x09C7_B0AC, MINUS_ONE),
    ];
}

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

type X = [f32; 4];

fn bc(v: f32) -> X {
    [v; 4]
}
fn mulp(a: X, b: X) -> X {
    std::array::from_fn(|i| a[i] * b[i])
}
/// Lane-wise `a * b + c`, single rounding.
fn fmap(a: X, b: X, c: X) -> X {
    std::array::from_fn(|i| a[i].mul_add(b[i], c[i]))
}
/// `vminss d, a, b`: `a < b ? a : b` (NaN or equal -> b).
fn minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
/// `vmaxss d, a, b`: `a > b ? a : b` (NaN or equal -> b).
fn maxss(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}
/// `vucomiss a, b; jb`: taken when `a < b` or unordered.
fn below(a: f32, b: f32) -> bool {
    !(a >= b)
}

fn rsqrt_estimate(x: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: SSE is baseline on x86_64; register-only intrinsic.
    unsafe {
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rsqrt_ss, _mm_set_ss};
        _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(x)))
    }
    #[cfg(not(target_arch = "x86_64"))]
    compile_error!("064398F0 rsqrt contract requires x86_64");
}

fn rcp_estimate(x: X) -> X {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: SSE is baseline on x86_64; register-only intrinsics.
    unsafe {
        use std::arch::x86_64::{_mm_loadu_ps, _mm_rcp_ps, _mm_storeu_ps};
        let mut out = [0.0f32; 4];
        _mm_storeu_ps(out.as_mut_ptr(), _mm_rcp_ps(_mm_loadu_ps(x.as_ptr())));
        out
    }
    #[cfg(not(target_arch = "x86_64"))]
    compile_error!("064398F0 rcp contract requires x86_64");
}

// ---------------------------------------------------------------------------
// Camera side (064398F0 own stores, 01969FC0 view rows).

/// Camera object fields 064398F0 and its ported callee parts read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraFields {
    /// byte `+0x714` (`== 1`: ActivateViewportCore path).
    pub viewport_core: u8,
    /// `+0x80..+0xBF` as currently in the camera (used on the ActivateViewportCore path).
    pub projection: [X; 4],
    /// `+0xC0..+0xEF`: the three rows copied to the 01969FC0 argument (row 3 = 0).
    pub basis: [X; 3],
    /// `+0x550`, `+0x554`, `+0x558`, `+0x55C`.
    pub extent: [f32; 4],
    /// `+0x6D0`, `+0x6D4`.
    pub depth: [f32; 2],
    /// `+0x6F8`, `+0x6FC`.
    pub offset: [f32; 2],
    /// `+0x6F0`, `+0x6DC` (`vdivss xmm11, [+6F0], [+6DC]`).
    pub ratio: [f32; 2],
    /// ActivateViewportCore inputs: `+0x6D8` (vertical FOV, degrees), `+0x710`,
    /// `+0x708`, `+0x70C`.
    pub viewport: [f32; 4],
}

/// Where the block's projection rows come from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionSource {
    /// `+0x714 != 1`: rebuilt by 064398F0 itself (0643A4D9..0643A5A9), exact.
    Rebuilt,
    /// `+0x714 == 1`: stock calls `ActivateViewportCore 0196C4A0`; its projection
    /// rebuild (`+0x6CC == 1` arm, 0196C4D5..0196C5E9 via 0196D31B) is ported in
    /// [`viewport_core_projection`] with the title's own `tanf`. The rest of
    /// 0196C4A0 (second matrix from `+0x6E0`, context publication) is not replayed.
    ActivateViewportCore,
}

/// 064398F0's own title-visible camera stores, in stock order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraStores {
    /// `[fs:0]-0x20` at entry.
    pub camera: u64,
    pub source: ProjectionSource,
    /// `+0x80..+0xBF` after the rebuild (064398F0's own or 0196C4A0's), also
    /// mirrored to `+0x2C0..+0x2FF` by both.
    pub rebuilt: Option<[u8; 0x40]>,
}

impl CameraStores {
    /// Replays the stores of 064398F0 (0643995B/06439999, 0643A52D..0643A609):
    /// `camera+0x6CC = 1`, `[fs:0]-0xA40 = 1`, then the rebuilt rows and their
    /// `+0x2C0` mirror. The callees that follow in stock (0196C4A0 or
    /// 01959C50+0195A3D0, then 01969FC0) are NOT run here.
    pub(crate) fn apply(
        &self,
        mem: &mut dyn crate::native_geometry::title_mem::TitleMemory,
        tls: usize,
    ) -> Result<()> {
        let camera = usize::try_from(self.camera)?;
        mem.put_u8(camera + 0x6CC, 1)?;
        mem.put_u8(tls.checked_sub(0xA40).context("064398F0 TLS")?, 1)?;
        if let Some(rows) = self.rebuilt {
            mem.write(camera + 0x80, &rows)?;
            mem.write(camera + 0x2C0, &rows)?;
        }
        Ok(())
    }
}

/// 0643A4D9..0643A5A9 (`+0x714 != 1`). `+0x6CC` was just stored as 1, so the
/// `cmp byte [r12], 0` at 0643A4F9 always takes the `xmm3 = +6D4, xmm2 = +6D0` arm.
pub fn rebuilt_projection(c: &CameraFields) -> [X; 4] {
    let [x550, x554, x558, x55c] = c.extent;
    let (x3, x2) = (c.depth[1], c.depth[0]);
    let a = f(k::ONE) / (x3 - x2);
    let row3_z = a * x3;
    let m00 = f(k::TWO) / (x554 - x550);
    let m11 = f(k::TWO) / (x558 - x55c);
    // vaddps xmm0, xmm2, xmm0 / vsubps xmm1, xmm0, xmm2 / vdivps.
    let tx = (x554 + x550) / (x550 - x554);
    let ty = (x558 + x55c) / (x55c - x558);
    [
        [m00, 0.0, 0.0, 0.0],
        [0.0, m11, 0.0, 0.0],
        [c.offset[0], c.offset[1], a, 0.0],
        [tx, ty, row3_z, f(k::ONE)],
    ]
}

/// The executing base's `tanf` (PLT 08F689B0).
pub type Tan<'a> = &'a dyn Fn(f32) -> f32;

/// 0196C4A0 with `+0x6CC == 1` (064398F0 stored it just before the call):
/// 0196C4D5..0196C501, 0196D31B..0196D339, 0196C521..0196C5CC.
pub fn viewport_core_projection(c: &CameraFields, tan: Tan<'_>) -> [X; 4] {
    let [fov, bias, add_x, add_y] = c.viewport;
    let aspect = c.ratio[1]; // [rsp+8] = +0x6DC
    let far = c.depth[1] - bias; // [rsp+0x30]
    let near = c.depth[0] - bias; // [rsp+0x28]
    let t = tan(fov * f(k::DEGREES));
    let y = f(k::ONE) / t;
    let z = near / (far - near);
    let x = y / aspect;
    let w = z * far;
    [
        [x, 0.0, 0.0, 0.0],
        [0.0, y, 0.0, 0.0],
        [c.offset[0] + add_x, c.offset[1] + add_y, z, f(k::MINUS_ONE)],
        [0.0, 0.0, w, 0.0],
    ]
}

/// 01969FF2..0196A098 on the 064398F0 argument (camera `+0xC0..+0xEF`, row 3
/// zeroed at 06439AC2): the copy's `+0x40..+0x7F`.
pub fn view_rows(basis: [X; 3]) -> [X; 4] {
    let [a, b, c] = basis;
    let r0 = [a[0], b[0], c[0], 0.0];
    let r1 = [a[1], b[1], c[1], 0.0];
    let r2 = [a[2], b[2], c[2], 0.0];
    // Broadcasts of the zero row at rsi+0x30.
    let t = [0.0f32; 3];
    let mut r3 = mulp(r0, bc(t[0]));
    r3 = fmap(r1, bc(t[1]), r3);
    // vfnmsub231ps: -(r2 * t2) - r3.
    r3 = std::array::from_fn(|i| (-r2[i]).mul_add(t[2], -r3[i]));
    r3[3] = f(k::ONE);
    [r0, r1, r2, r3]
}

fn row_bytes(rows: &[X; 4]) -> [u8; 0x40] {
    let mut out = [0; 0x40];
    for (i, v) in rows.iter().flatten().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_bits().to_le_bytes());
    }
    out
}

// ---------------------------------------------------------------------------
// The 560-byte block.

/// `CascadeShadowSceneState` bank `p^1` + 0x2F50 (`r12`, 064399D2) fields.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneFields {
    /// `S+0x00..+0x40`.
    pub head: [u8; 0x40],
    /// `S+0x80..+0x90`.
    pub row80: [u8; 0x10],
    /// `S+0x2EE0..+0x2EF0` (scene +0x5E30 direction).
    pub direction: X,
    /// `S+0x3228`, `S+0x322C`, `S+0x3230`.
    pub s3228: f32,
    pub s322c: f32,
    pub s3230: f32,
    /// dword `S+0x3260` (scene flags +0x61B0; word bits 5 and 9, bextr bit 8).
    pub flags: u32,
    /// signed dword `S+0x30E4`.
    pub cascade_count: i32,
    /// `S+0x3024 .. + 64*count` (only `count` rows, `count <= 4`).
    pub cascades: Vec<u8>,
}

/// Globals of 064398F0 (title data, read per frame).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Globals {
    pub d79af2c: f32,
    pub d79af30: f32,
    pub d79af34: f32,
    pub d79af38: f32,
    pub d51bbd0: f32,
    pub be87678: f32,
    pub be87684: f32,
    pub be87690: f32,
    pub be8769c: f32,
    pub be876a0: f32,
    pub be876dc: f32,
    pub be876e8: f32,
    pub be876f8: f32,
    pub be876fc: f32,
    pub be87708: f32,
    pub be87714: f32,
    pub be87720: f32,
    pub be87724: f32,
    pub be87728: f32,
    pub be8772c: f32,
    pub be87730: f32,
    pub be87734: f32,
    pub be87738: f32,
    pub be8773c: u8,
    pub be87740: u32,
    pub be87758: f32,
    pub be8775c: f32,
    pub be87760: f32,
    pub be87764: f32,
    pub be87768: f32,
    /// dwords E773DF0, E773DF4, E773DF8 (g_frameClassifyZBound0).
    pub z_low: [i32; 3],
    /// dwords E773DFC, E773E00, E773E04 (g_frameClassifyZBound1).
    pub z_high: [i32; 3],
    /// `[BED0A60]+0x128` (f32), `[BED0A60]+0x109` (byte).
    pub bed0a60_128: f32,
    pub bed0a60_109: u8,
}

/// The aux-selected values (`[C167830]` at 06439C59 and 0643A2DD).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AuxFields {
    /// 06439C8F: 0.005 if `aux+0x248 != 0 && aux+8 >= 5`, else f32 at
    /// `BE876C8` (`aux+8 != 0 && aux+0x248 != 0`) / `BE876F4`.
    pub scale: f32,
    /// `[rcx+0x1D04]`, `[rcx+0x1D10]`, `[rcx+0x1CF8]`, `[rcx+0x1D20]` with
    /// `rcx = BE859AC` (same condition as `BE876C8`) else `BE859D8`.
    pub block: [f32; 4],
    /// ecx at 0643A352: 0 or `2*(aux+8 >= 5) + 1` (laser manager conditions).
    pub laser: u32,
    /// byte `aux+0x17`.
    pub b17: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RevealInputs {
    pub camera: CameraFields,
    pub scene: SceneFields,
    pub globals: Globals,
    pub aux: AuxFields,
}

fn put(d: &mut [u8], at: usize, v: f32) {
    d[at..at + 4].copy_from_slice(&v.to_bits().to_le_bytes());
}
fn put_u32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_x(d: &mut [u8], at: usize, v: X) {
    for (i, lane) in v.iter().enumerate() {
        put(d, at + 4 * i, *lane);
    }
}

/// 0643A1E8..0643A291 when word flag bit 9 is set: weight of the
/// `max(BE876DC, BE87738)` blend, piecewise in `D51BBD0`.
pub fn ramp(q: f32) -> f32 {
    let one = f(k::ONE);
    // 0643A221: (x < 0) ? 0 : min(1, x).
    let rising = |x: f32| if x < 0.0 { 0.0 } else { minss(one, x) };
    // 0643A265: (x < 0) ? 1 : 1 - min(1, x).
    let falling = |x: f32| if x < 0.0 { one } else { one - minss(one, x) };
    if !below(q, f(k::RAMP_0)) && !below(f(k::RAMP_1), q) {
        rising(q.mul_add(f(k::FORTY_EIGHT), f(k::MINUS_TWELVE)))
    } else if !below(q, f(k::RAMP_1)) && !below(f(k::RAMP_2), q) {
        falling(q.mul_add(f(k::TWELVE), f(k::MINUS_3_25)))
    } else if !below(q, f(k::RAMP_3)) && !below(f(k::RAMP_4), q) {
        rising(q.mul_add(f(k::TWELVE), f(k::MINUS_EIGHT)))
    } else if !below(q, f(k::RAMP_4)) && !below(f(k::RAMP_5), q) {
        falling(q.mul_add(f(k::FORTY_EIGHT), f(k::MINUS_36)))
    } else {
        0.0
    }
}

/// The 0x230-byte record as 064398F0 publishes it. `projection` is the camera
/// `+0x80..+0xBF` after the camera stores (see [`ProjectionSource`]).
pub fn reveal_constants(i: &RevealInputs, projection: [X; 4]) -> Result<[u8; REVEAL_CONSTANT_BYTES]> {
    let s = &i.scene;
    let g = &i.globals;
    let a = &i.aux;
    ensure!(
        (0..=MAX_CASCADE_ROWS).contains(&s.cascade_count),
        "064398F0 cascade row count {} outside 0..=4 (stock memcpy would overrun D+0x230)",
        s.cascade_count
    );
    ensure!(s.cascades.len() == 64 * s.cascade_count as usize, "064398F0 cascade rows not captured");
    let one = f(k::ONE);
    let mut d = [0u8; REVEAL_CONSTANT_BYTES];

    // 06439ACC..06439BD1: D+0x1F0..0x230 = view rows x projection.
    let p = projection;
    let v = view_rows(i.camera.basis);
    for (r, vr) in v.iter().enumerate() {
        let mut acc = mulp(bc(vr[1]), p[1]);
        acc = fmap(p[3], bc(vr[3]), acc);
        acc = fmap(p[0], bc(vr[0]), acc);
        acc = fmap(p[2], bc(vr[2]), acc);
        put_x(&mut d, 0x1F0 + 16 * r, acc);
    }
    // 06439BBF..06439BF4.
    d[0..0x40].copy_from_slice(&s.head);
    d[0x40..0x50].copy_from_slice(&s.row80);

    let ac0 = one - g.d79af38; // 0643991A
    let x8 = s.s3228;
    let ab0 = if 0.0 < x8 { one } else { 0.0 }; // vcmpltss & 1.0
    let a14 = if g.be87740 & 0x80 != 0 { one } else { 0.0 };
    let x11 = i.camera.ratio[0] / i.camera.ratio[1];
    let x3s = g.d79af30;
    let flags = s.flags & 0xFFFF;
    let x5 = x11 * g.d79af34;
    let mut a10 = x5 * g.be87684;
    if flags & 0x20 != 0 {
        a10 *= f(k::ONE_AND_HALF);
    }
    let x1 = x3s * g.be8769c;
    let x0 = g.be87690;
    let a0c = (-x3s).mul_add(a.scale, x1); // vfnmadd213ss
    let dir = s.direction;
    let x15 = dir[2];
    let x10s = dir[1];
    let table = f(k::FLAG_TABLE[usize::from(flags & 0x20 == 0)]);
    let [r1d04, r1d10, r1cf8, r1d20] = a.block;
    let x5b = x5.mul_add(r1d04, -a10); // vfmsub132ss
    let a08 = one - x1;
    let x1c = r1d10 - x0;
    let a90 = [x0 * x8, g.d79af2c * f(k::LANE1_SCALE[1])];
    let aa0 = x8 * x1c;
    let n0 = [-dir[0], dir[1], -dir[2], -dir[3]];
    let x2m = minss(f(k::MIN_TILT), x15);
    let x4f = x2m.mul_add(f(k::TILT_SCALE), f(k::TILT_BIAS));
    let sel = if x15 < f(k::TILT_LIMIT) { f(k::HALF) } else { x4f };
    let a70 = g.be8775c * sel;
    let a80 = [sel * g.be87764, g.be87760 / g.be87758, x8 * g.be87714, one / g.be87728];
    let dz = std::array::from_fn::<f32, 3, _>(|j| g.z_high[j] as f32 - g.z_low[j] as f32);
    let dl = [dz[0], dz[1], dz[2], dz[0]];
    let rz = rcp_estimate(dl); // a30
    let abs = |x: f32| f32::from_bits(x.to_bits() & k::ABS);
    let gt = abs(dir[0]) > abs(x15); // vucomiss + ja
    let rb = rcp_estimate(bc(g.be87758));
    let x4q = (-s.s322c).mul_add(s.s322c, one);
    let x12a = fmap(rb, bc(g.be87758), bc(-one));
    let x13 = x3s * g.be876a0;
    let a04 = x11 * table;
    let x12b = fmap(x12a, rb, rb.map(|v| -v));
    let (vx, vy, vz) = if gt { (-x10s, dir[0], 0.0) } else { (0.0, -x15, x10s) };
    let a50 = mulp(x12b, n0);
    let mut l = vx * vx;
    let x8m = x8 * g.be87734;
    l = vy.mul_add(vy, l);
    l = vz.mul_add(vz, l);
    let r0 = rsqrt_estimate(l);
    let t = r0.mul_add(l * r0, f(k::MINUS_THREE));
    let rr = t * (f(k::MINUS_HALF) * r0);
    let (nx, ny, nz) = (rr * vx, rr * vy, rr * vz);
    put(&mut d, 0xD0, nx);
    put(&mut d, 0xD4, ny);
    put(&mut d, 0xD8, nz);
    let c1 = nz.mul_add(dir[0], -(x15 * nx));
    let c2 = ny.mul_add(x15, -(x10s * nz));
    let c0 = nx.mul_add(x10s, -(dir[0] * ny));
    let mut m = c0 * c0;
    m = c1.mul_add(c1, m);
    m = c2.mul_add(c2, m);
    let q = rsqrt_estimate(m);
    let r2 = (q * f(k::MINUS_HALF)) * q.mul_add(m * q, f(k::MINUS_THREE));
    let (e1, e2, e0) = (r2 * c1, r2 * c2, r2 * c0);
    let f4 = (-x3s).mul_add(r1d20, x13); // vfnmadd132ss
    put(&mut d, 0xE0, e2);
    put(&mut d, 0xE4, e1);
    put(&mut d, 0xE8, e0);
    put_x(&mut d, 0x50, [0.0, ab0, ac0, g.be87678]);
    put(&mut d, 0x60, a10);
    put(&mut d, 0x64, a08);
    put(&mut d, 0x68, a90[0]);
    put(&mut d, 0x6C, a90[1]);
    let e = fmap(dl, rz, bc(-one));
    let b2 = a04 * g.be87708;
    put(&mut d, 0x70, x5b);
    put(&mut d, 0x74, a0c);
    put_x(&mut d, 0x78, [aa0, r1cf8, g.be8775c, one]);
    put(&mut d, 0x88, g.be87758);
    put(&mut d, 0x8C, g.be8772c);
    let sq = x4q.sqrt();
    put_x(&mut d, 0x90, a80);
    let x6v = if g.be8773c != 0 { s.s322c } else { 0.0 };
    // D+0xA0..0xA8 = 0 (0643A125).
    put(&mut d, 0xA8, x6v);
    put(&mut d, 0xAC, sq);
    put(&mut d, 0xB0, g.be876fc);
    put(&mut d, 0xB4, b2);
    put(&mut d, 0xB8, one - g.be87720);
    let x3v = mulp(bc(a70), a50);
    put(&mut d, 0xBC, a14);
    let r30 = fmap(e, rz, rz.map(|v| -v));
    put(&mut d, 0x100, (g.be8772c - g.be87730) + s.s3230);
    put(&mut d, 0x104, s.s3230);
    put(&mut d, 0x108, one - g.be876f8);
    let mut x4 = g.be876dc;
    if flags & 0x200 != 0 {
        let w = ramp(g.d51bbd0);
        let diff = maxss(x4, g.be87738) - x4;
        x4 = w.mul_add(diff, x4);
    }
    let x6f = mulp(x3v, r30);
    put(&mut d, 0x10C, x4 * x11);
    put(&mut d, 0x110, g.be876e8);
    put(&mut d, 0xF0, one - x13);
    put(&mut d, 0xF4, f4);
    put(&mut d, 0xF8, one - g.be87724);
    put(&mut d, 0x114, x8m);
    put_u32(&mut d, 0xFC, g.be87740);
    put_u32(&mut d, 0x118, a.laser.wrapping_add(4 * u32::from(a.b17)));
    put(&mut d, 0x11C, g.bed0a60_128);
    put(&mut d, 0xC0, x6f[0]);
    put(&mut d, 0xC4, x6f[1]);
    put(&mut d, 0xC8, x6f[2]);
    put(&mut d, 0xCC, one / g.be8772c);
    put(&mut d, 0xDC, g.be8775c / g.be87758);
    put(&mut d, 0xEC, g.be87768);
    put_u32(&mut d, 0x128, u32::from(g.bed0a60_109));
    put_u32(&mut d, 0x120, s.cascade_count as u32);
    // 0643A3D9: rows overwrite D+0x1F0.. when count == 4 (after the matrix stores).
    d[0x130..0x130 + s.cascades.len()].copy_from_slice(&s.cascades);
    put_u32(&mut d, 0x124, (s.flags >> 8) & 1);
    Ok(d)
}

// ---------------------------------------------------------------------------
// Title reads.

fn scene_va(parity: u32, offset: u32) -> u32 {
    let bank = i64::from(parity as i32) ^ 1;
    (i64::from(title::SCENE_STATE) + bank * title::SCENE_STATE_STRIDE as i64 + 0x2F50 + i64::from(offset))
        as u32
}

fn xmm(t: &dyn TitleRead, addr: Addr) -> Result<X> {
    let mut b = [0u8; 16];
    t.bytes(addr, &mut b)?;
    Ok(std::array::from_fn(|i| {
        f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().expect("lane"))
    }))
}

fn ptr(base: u64, off: u64) -> Addr {
    Addr::Ptr(base.wrapping_add(off))
}

pub fn read_camera(t: &dyn TitleRead, camera: u64) -> Result<CameraFields> {
    ensure!(camera != 0, "064398F0 active camera [fs:0]-0x20 is null");
    let fl = |off| t.f32(ptr(camera, off));
    Ok(CameraFields {
        viewport_core: t.u8(ptr(camera, 0x714))?,
        projection: [
            xmm(t, ptr(camera, 0x80))?,
            xmm(t, ptr(camera, 0x90))?,
            xmm(t, ptr(camera, 0xA0))?,
            xmm(t, ptr(camera, 0xB0))?,
        ],
        basis: [
            xmm(t, ptr(camera, 0xC0))?,
            xmm(t, ptr(camera, 0xD0))?,
            xmm(t, ptr(camera, 0xE0))?,
        ],
        extent: [fl(0x550)?, fl(0x554)?, fl(0x558)?, fl(0x55C)?],
        depth: [fl(0x6D0)?, fl(0x6D4)?],
        offset: [fl(0x6F8)?, fl(0x6FC)?],
        ratio: [fl(0x6F0)?, fl(0x6DC)?],
        viewport: [fl(0x6D8)?, fl(0x710)?, fl(0x708)?, fl(0x70C)?],
    })
}

/// 0643A2DD..0643A352 (ecx).
pub fn laser_mode(t: &dyn TitleRead, aux: u64) -> Result<u32> {
    let slot0 = t.u64(ptr(aux, 0x248))? != 0;
    let mode = t.u32(ptr(aux, 8))? as i32;
    if !(slot0 && mode != 0) {
        return Ok(0);
    }
    let set = 2 * u32::from(mode >= 5) + 1;
    let active = |m: u64| -> Result<bool> {
        if t.u32(ptr(m, 0xAC))? | t.u32(ptr(m, 0x9C))? != 0 {
            return Ok(true);
        }
        let s = t.u64(ptr(m, 0xD8))?;
        Ok(s != 0 && t.u32(ptr(s, 0x114))? != 0)
    };
    let manager = t.u64(Addr::Global(title::LASER_MANAGER_CELL))?;
    if t.u8(ptr(aux, 0x1C))? == 1 {
        // 0643A639..0643A6DE.
        let a = t.u64(Addr::Global(0x0BE7_EEE0))?;
        if a != 0 && t.u64(Addr::Ptr(t.u64(ptr(a, 8))?))? != 0 && active(a)? {
            return Ok(set);
        }
        if manager == 0 {
            return Ok(0);
        }
        let idx = u64::from(t.u8(Addr::Global(0x0BED_1C32))?);
        let table = t.u64(ptr(manager, 8))?;
        if t.u64(ptr(table, 8 * idx))? == 0 {
            return Ok(0);
        }
        return Ok(if active(manager)? { set } else { 0 });
    }
    // 0643A30D..0643A34E, 0643A6E0..0643A718.
    if manager == 0 {
        return Ok(0);
    }
    let idx = u64::from(t.u8(Addr::Global(0x0BED_1C32))?);
    let table = t.u64(ptr(manager, 8))?;
    if t.u64(ptr(table, 8 * idx))? == 0 {
        return Ok(0);
    }
    Ok(if active(manager)? && t.u64(Addr::Ptr(table))? != 0 { set } else { 0 })
}

pub fn read_reveal_inputs(t: &dyn TitleRead, camera: u64, aux: u64) -> Result<RevealInputs> {
    use anyhow::bail;
    ensure!(aux != 0, "064398F0 aux root [C167830] is null");
    let gf = |va| t.f32(Addr::Global(va));
    let parity = t.u32(Addr::Global(title::SCENE_PARITY_CELL))?;
    let sv = |off| Addr::Global(scene_va(parity, off));
    let mut head = [0u8; 0x40];
    t.bytes(sv(0), &mut head)?;
    let mut row80 = [0u8; 0x10];
    t.bytes(sv(0x80), &mut row80)?;
    let cascade_count = t.u32(sv(0x30E4))? as i32;
    if !(0..=MAX_CASCADE_ROWS).contains(&cascade_count) {
        bail!("064398F0 S+0x30E4 cascade row count {cascade_count} outside 0..=4");
    }
    let mut cascades = vec![0u8; 64 * cascade_count as usize];
    t.bytes(sv(0x3024), &mut cascades)?;
    let scene = SceneFields {
        head,
        row80,
        direction: xmm(t, sv(0x2EE0))?,
        s3228: t.f32(sv(0x3228))?,
        s322c: t.f32(sv(0x322C))?,
        s3230: t.f32(sv(0x3230))?,
        flags: t.u32(sv(0x3260))?,
        cascade_count,
        cascades,
    };
    let bed = t.u64(Addr::Global(0x0BED_0A60))?;
    ensure!(bed != 0, "064398F0 [BED0A60] is null");
    let zi = |va| t.u32(Addr::Global(va)).map(|v| v as i32);
    let globals = Globals {
        d79af2c: gf(0x0D79_AF2C)?,
        d79af30: gf(0x0D79_AF30)?,
        d79af34: gf(0x0D79_AF34)?,
        d79af38: gf(0x0D79_AF38)?,
        d51bbd0: gf(0x0D51_BBD0)?,
        be87678: gf(0x0BE8_7678)?,
        be87684: gf(0x0BE8_7684)?,
        be87690: gf(0x0BE8_7690)?,
        be8769c: gf(0x0BE8_769C)?,
        be876a0: gf(0x0BE8_76A0)?,
        be876dc: gf(0x0BE8_76DC)?,
        be876e8: gf(0x0BE8_76E8)?,
        be876f8: gf(0x0BE8_76F8)?,
        be876fc: gf(0x0BE8_76FC)?,
        be87708: gf(0x0BE8_7708)?,
        be87714: gf(0x0BE8_7714)?,
        be87720: gf(0x0BE8_7720)?,
        be87724: gf(0x0BE8_7724)?,
        be87728: gf(0x0BE8_7728)?,
        be8772c: gf(0x0BE8_772C)?,
        be87730: gf(0x0BE8_7730)?,
        be87734: gf(0x0BE8_7734)?,
        be87738: gf(0x0BE8_7738)?,
        be8773c: t.u8(Addr::Global(0x0BE8_773C))?,
        be87740: t.u32(Addr::Global(0x0BE8_7740))?,
        be87758: gf(0x0BE8_7758)?,
        be8775c: gf(0x0BE8_775C)?,
        be87760: gf(0x0BE8_7760)?,
        be87764: gf(0x0BE8_7764)?,
        be87768: gf(0x0BE8_7768)?,
        z_low: [zi(0x0E77_3DF0)?, zi(0x0E77_3DF4)?, zi(0x0E77_3DF8)?],
        z_high: [zi(0x0E77_3DFC)?, zi(0x0E77_3E00)?, zi(0x0E77_3E04)?],
        bed0a60_128: t.f32(ptr(bed, 0x128))?,
        bed0a60_109: t.u8(ptr(bed, 0x109))?,
    };
    // 06439C70..06439CAA, 06439D17..06439D2B.
    let slot0 = t.u64(ptr(aux, 0x248))? != 0;
    let mode = t.u32(ptr(aux, 8))? as i32;
    let cl = slot0 && mode != 0;
    let scale = if slot0 && mode >= 5 {
        f(k::RAY_SCALE)
    } else {
        gf(if cl { 0x0BE8_76C8 } else { 0x0BE8_76F4 })?
    };
    let rcx: u32 = if cl { 0x0BE8_59AC } else { 0x0BE8_59D8 };
    let aux_fields = AuxFields {
        scale,
        block: [gf(rcx + 0x1D04)?, gf(rcx + 0x1D10)?, gf(rcx + 0x1CF8)?, gf(rcx + 0x1D20)?],
        laser: laser_mode(t, aux)?,
        b17: t.u8(ptr(aux, 0x17))?,
    };
    Ok(RevealInputs {
        camera: read_camera(t, camera)?,
        scene,
        globals,
        aux: aux_fields,
    })
}

// ---------------------------------------------------------------------------
// 0298FF80 payloads.

/// The executing base's `sincosf` (PLT 08F68980), `(angle) -> (sine, cosine)`.
pub type SinCos<'a> = &'a dyn Fn(f32) -> (f32, f32);

/// 0298FFCF..02990060: policy of the 029905F0 plane builder.
pub fn read_quad_policy(t: &dyn TitleRead, camera: u64, aux: u64, sincos: SinCos<'_>) -> Result<QuadPolicy> {
    let fallback = t.f32(Addr::Global(0x0BE8_7778))?;
    let mode = t.u32(ptr(aux, 8))? as i32;
    let slot0 = t.u64(ptr(aux, 0x248))? != 0;
    let scale = if mode >= 5 && slot0 { f(k::ONE) } else { fallback };
    let angle = (t.f32(Addr::Global(0x0BE8_7774))? * f(k::DEGREES)) * scale;
    let (sine, cosine) = sincos(angle);
    let parity = t.u32(Addr::Global(title::SCENE_PARITY_CELL))?;
    let mut packed = [0u8; 16];
    t.bytes(ptr(camera, 0x400), &mut packed)?;
    Ok(QuadPolicy {
        camera_origin: shadow_quads::camera_origin(packed),
        scene_direction: xmm(t, Addr::Global(scene_va(parity, 0x2EE0)))?,
        cosine,
        sine,
    })
}

/// 0299007F, 0299045E..029904B8: scene rows `BE85980 + (p^1)*0x20D60 + 0x9610`,
/// count at `+0x5780`; rows past the 1400-plane clamp contribute nothing.
pub fn read_scene_quads(t: &dyn TitleRead) -> Result<(i32, Vec<SceneQuad>)> {
    let parity = t.u32(Addr::Global(title::SCENE_PARITY_CELL))?;
    let bank = i64::from(parity as i32) ^ 1;
    let base = (i64::from(title::SCENE_STATE) + bank * 0x20D60 + 0x9610) as u32;
    let count = t.u32(Addr::Global(base + 0x5780))? as i32;
    let n = count.clamp(0, shadow_quads::MAX_SHADOW_QUADS as i32) as u32;
    let rows = (0..n)
        .map(|r| -> Result<SceneQuad> {
            let at = base + 0x40 * r;
            Ok(SceneQuad {
                corners: [
                    xmm(t, Addr::Global(at))?,
                    xmm(t, Addr::Global(at + 0x10))?,
                    xmm(t, Addr::Global(at + 0x20))?,
                    xmm(t, Addr::Global(at + 0x30))?,
                ],
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((count, rows))
}

/// Everything MV-16 and CS123 need from 0298FF80 + 064398F0, for ring upload.
#[derive(Clone, Debug)]
pub struct ShadowPayloads {
    /// 37F2F968 record (word_BE85DC4), 0x230 bytes.
    pub reveal_constants: [u8; REVEAL_CONSTANT_BYTES],
    /// `word_BE85DC4` (0: stock does not publish the record).
    pub reveal_slot: u16,
    /// 482BFEAF owner+0xB8..+0x107 after 0298FF80 (`+0x100 = 0`; CS123 sets `2n`).
    pub classifier_constants: [u8; shadow_quads::CLASSIFIER_CONSTANT_BYTES],
    /// BE846A0.
    pub quad_count: u32,
    pub quads: Vec<ShadowQuad>,
    /// BE7EF20 `[0, 64 * quad_count)` (277A0A74, stride 16).
    pub plane_bytes: Vec<u8>,
    /// 064398F0's own camera stores (not applied by `payloads`).
    pub camera: CameraStores,
}

/// Context-free core of [`payloads`]: `tls` is the job thread's `fs:[0]`.
pub fn payloads_at(
    t: &dyn TitleRead,
    owner: u64,
    aux: u64,
    tls: u64,
    sincos: SinCos<'_>,
    tan: Tan<'_>,
) -> Result<ShadowPayloads> {
    ensure!(owner != 0, "0298FF80 classifier owner [BE846A8] is null");
    let camera = t.u64(Addr::Ptr(tls.checked_sub(0x20).context("064398F0 TLS")?))?;
    // Weak hook cells (A3E9CC8 around the camera stores, A3E9CC0 after the
    // memcpy): stock calls them when set; they cannot run natively.
    for cell in [0x0A3E_9CC8u32, 0x0A3E_9CC0] {
        let hook = t.u64(Addr::Global(cell))?;
        if hook != 0 {
            sv_core::startup_guard_log::observe_once("064398F0 weak hook set", u64::from(cell), || {
                format!("cell {cell:#x} = {hook:#x}; native block built without it")
            });
        }
    }
    let inputs = read_reveal_inputs(t, camera, aux)?;
    let (source, projection) = if inputs.camera.viewport_core == 1 {
        (ProjectionSource::ActivateViewportCore, viewport_core_projection(&inputs.camera, tan))
    } else {
        (ProjectionSource::Rebuilt, rebuilt_projection(&inputs.camera))
    };
    sv_core::startup_guard_log::observe_once("064398F0 camera callees not replayed", camera, || {
        format!(
            "camera {camera:#x} {source:?}: projection ported; 0196C4A0 remainder / 01959C50 / 0195A3D0 / \
             01969FC0 side effects not replayed"
        )
    });
    let rebuilt = Some(row_bytes(&projection));
    let reveal_constants = reveal_constants(&inputs, projection)?;
    let mut slot = [0u8; 2];
    t.bytes(Addr::Global(REVEAL_CONSTANT_SLOT_CELL), &mut slot)?;

    let policy = read_quad_policy(t, camera, aux, sincos)?;
    let (rows, scene) = read_scene_quads(t)?;
    let quads = shadow_quads::build_quads(&scene, policy);
    let quad_count = shadow_quads::quad_count(rows);
    ensure!(quads.len() == quad_count as usize, "0298FF80 quad count {quad_count} != {} built", quads.len());
    let classifier = shadow_quads::read_classifier_constants(t, owner, tls)?;
    ensure!(classifier.quad_count == quad_count, "0298FF80 classifier quad count disagrees");
    Ok(ShadowPayloads {
        reveal_constants,
        reveal_slot: u16::from_le_bytes(slot),
        classifier_constants: shadow_quads::classifier_constants(&classifier),
        quad_count,
        plane_bytes: shadow_quads::bytes(&quads),
        quads,
        camera: CameraStores { camera, source, rebuilt },
    })
}

/// Per-frame payloads for the running native job (TLS from the job env;
/// `sincosf` / `tanf` are the title's PLT imports 08F68980 / 08F689B0 in `image`).
/// `aux` is `[C167830]`, `owner` is `[BE846A8]`.
pub fn payloads(title: &dyn TitleRead, image: usize, owner: u64, aux: u64) -> Result<ShadowPayloads> {
    ensure!(image != 0, "shadow payloads: no title image bound");
    let tls = crate::native_mainview::services::job_env()?.tls as u64;
    let cell = t_aux(title)?;
    if cell != aux {
        sv_core::startup_guard_log::observe_once("shadow payload aux differs from [C167830]", aux, || {
            format!("caller aux {aux:#x}, [C167830] {cell:#x}; using the caller's")
        });
    }
    type BaseSinCos = unsafe extern "sysv64" fn(f32, *mut f32, *mut f32);
    // SAFETY: 08F68980 is the title's sincosf PLT entry (also called by
    // light_live); it only writes the two out-pointers.
    let base: BaseSinCos = unsafe { std::mem::transmute(image + title::PE_BIAS + 0x08F6_8980) };
    let sincos = |angle: f32| {
        let (mut sine, mut cosine) = (0.0f32, 0.0f32);
        // SAFETY: as above; both out-pointers are valid locals.
        unsafe { base(angle, &mut sine, &mut cosine) };
        (sine, cosine)
    };
    type BaseTan = unsafe extern "sysv64" fn(f32) -> f32;
    // SAFETY: 08F689B0 is the title's tanf PLT entry (called by 0196C4A0); pure.
    let base_tan: BaseTan = unsafe { std::mem::transmute(image + title::PE_BIAS + 0x08F6_89B0) };
    // SAFETY: as above.
    let tan = |x: f32| unsafe { base_tan(x) };
    payloads_at(title, owner, aux, tls, &sincos, &tan)
}

fn t_aux(t: &dyn TitleRead) -> Result<u64> {
    t.u64(Addr::Global(title::AUX_ROOT_CELL))
}

#[cfg(test)]
#[path = "shadow_payload_tests.rs"]
mod tests;
