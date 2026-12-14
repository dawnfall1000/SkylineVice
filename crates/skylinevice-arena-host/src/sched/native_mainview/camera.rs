//! S2b camera / viewport constants for the native main view (T0).
//!
//! The camera object `C` is title CPU data (S2b 2.1). Three blocks reach shaders (S2b 2.2):
//! - **T** transform, FXDB `0x1D970B17` class 0, 0x80 bytes: `C+0x240..0x27F ++ C+0x340..0x37F`;
//! - **P** projection / ambient camera, `0x07487391` class 3, 0x1E0 bytes (layout table in S2b);
//! - **K** clip-plane vectors, `0x0AFC9DFB` class 3, `16 * CameraConstantReflectedVectorCount`
//!   bytes from `UpdateCameraConstantBinding` 0196D630.
//!
//! T and P are built by `startup_output::camera_constant_blocks` over the 0x1D0-byte span
//! `C+0x240..C+0x410`; S2b states that function matches the stock P layout exactly
//! (`01969FC0.c:636-745`), so it is reused. K follows 0196D630 (S2b steps 1-5).
//!
//! Publication is native (S3 BindTables + frame ring); the only title writes are the stock
//! mirror cells of the camera object (`C+0x6C0 = mask`, `C+0x6C4 = 0`, 0196D630 LABEL_8) and the
//! activation TLS cells (`[fs:0]-0x20` active camera, `[fs:0]-0xA40` = `C+0x6CC`, 011E6BB0).

use std::sync::Arc;

use anyhow::{Context as _, Result, ensure};
use sv_prim::bind_tables::table::TransientConst;
use sv_prim::bind_tables::{BindTables, Bound, FrameRing, Route, SlotClass, publish_transient};

pub const T_KEY: u32 = 0x1D97_0B17;
pub const P_KEY: u32 = 0x0748_7391;
pub const K_KEY: u32 = 0x0AFC_9DFB;
pub const T_BYTES: usize = 0x80;
pub const P_BYTES: usize = 0x1E0;
/// Static zero record `CameraTrailingConstantRecord` E3D03A0 bound for a zero mask (128 bytes).
pub const K_ZERO_BYTES: usize = 0x80;

/// `C+0x240..C+0x410`, the input of `camera_constant_blocks`.
pub const SPAN_OFFSET: usize = 0x240;
pub const SPAN_BYTES: usize = 0x1D0;
/// 4x4 scalar matrix A (`C+0x40..0x7F`) and rows B (`C+0x80..0xBF`) of the K transform.
pub const K_A: usize = 0x40;
pub const K_B: usize = 0x80;
/// Clip planes `C+0x640 + 16*i`.
pub const PLANES: usize = 0x640;
/// `C.dword[432]` last published mask, `[433]` dirty bits, `[434]` enabled mask.
pub const MASK_LAST: usize = 0x6C0;
pub const MASK_DIRTY: usize = 0x6C4;
pub const MASK_ENABLED: usize = 0x6C8;
/// Axis byte copied to `[fs:0]-0xA40` on activation (011E6BB0, `*(fs-2624) = C+1740`).
pub const AXIS: usize = 0x6CC;
/// Coherent CPU camera prefix: planes/masks/axis plus temporal row inputs and modes 714/716.
pub const SNAPSHOT_BYTES: usize = 0x718;
/// Upper bound of `CameraConstantReflectedVectorCount` the snapshot supports (planes end at
/// `0x640 + 16*8 = 0x6C0`, where the mask words begin).
pub const MAX_VECTORS: u32 = 8;

/// ELF VA of `CameraConstantReflectedVectorCount` (S2b: `AB1FA00`, retail initial 1).
pub const VECTOR_COUNT_VA: u32 = 0x0AB1_FA00;

/// Shared bridge for the bc-camera CPU/renderer split. Only the matrix setter
/// needs a native T/P touch; the cache refresh arms skip their context-only
/// mirrors and retain the stock conditional K tails. 040A7040 has no CPU work.
///
/// # Safety
/// `camera` is the live camera at the byte-checked 002EB38C cut (ignored at the
/// other sites); `image` is the mapped title image. No title fields are changed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_camera_cache_touch(camera: usize, image: usize, site: u32) {
    use sv_frame::frame_graph::{DeferredJobOp, JobServices, defer_to_running_job, job_running_on_thread};
    use super::services::{ArenaBindTables, ArenaConstantRing};

    sv_core::startup_guard_log::observe_once("camera-cache-cut", u64::from(site), || {
        format!("SkylineVice camera cache: ELF {site:08x}, camera={camera:#x}; console mirror omitted, CPU/K tail retained")
    });
    if site != 0x002E_B38C {
        return;
    }
    if !job_running_on_thread() {
        sv_core::startup_guard_log::observe_once("camera-tp-outside-job", 0, || {
            "SkylineVice camera cache: T/P touch outside native job; no job bind tables (CPU stores retained)".into()
        });
        return;
    }
    // Capture now, before the stock K/dirty tail or another title camera mutation.
    let snapshot = unsafe { CameraSnapshot::read(camera as *const u8) };
    let (t, p) = transform_and_projection(&snapshot);
    let op = DeferredJobOp::Services(Box::new(move |services: &mut JobServices<'_>| {
        let JobServices { binds, constants, .. } = services;
        let (Some(binds), Some(ring)) = (
            binds.as_deref_mut().and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>()),
            constants.as_deref_mut().and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>()),
        ) else {
            anyhow::bail!("camera T/P touch without native S3 services");
        };
        let recording = unsafe { crate::startup_output::begin_job_frame_recording(image as *mut u8) }?
            .context("camera T/P touch without native frame recording")?;
        let key = recording.key();
        ring.enter_frame(key);
        binds.camera.begin_frame(((key.slot() as u64) << 56) | key.generation());
        let ids = crate::native_renderer_context::camera_ids()?;
        binds.camera.publish_tp(&mut binds.tables, &mut ring.ring, ids, &t, &p)?;
        ring.flush()
    }));
    if defer_to_running_job(op).is_err() {
        sv_core::startup_guard_log::observe_once("camera-tp-defer-ended", 0, || {
            "SkylineVice camera cache: job ended before T/P publication queued".into()
        });
    }
}

#[cfg(test)]
mod cache_cut_tests {
    use super::*;

    #[test]
    fn context_only_cuts_never_dereference_camera_or_image() {
        // Refresh arms log only; CPU/K tails remain title code. Activation has
        // no title work at all. Sentinel pointers deliberately cannot be read.
        for site in [0x0366_444C, 0x0198_CBE8, 0x040A_7040] {
            unsafe { skylinevice_camera_cache_touch(1, 1, site) };
        }
    }

    #[test]
    fn matrix_touch_outside_job_does_not_change_camera_or_force_k() {
        let mut bytes = vec![0xA5; 0x720];
        let before = bytes.clone();
        unsafe { skylinevice_camera_cache_touch(bytes.as_mut_ptr() as usize, 0, 0x002E_B38C) };
        assert_eq!(bytes, before, "stock owns all CPU stores and the K dirty gate");
    }
}

/// FXDB-resolved semantic ids of the three blocks (startup registration order, S2b 2.2).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CameraIds {
    pub t: u16,
    pub p: u16,
    pub k: u16,
}

/// A byte copy of the camera object prefix the constants read.
#[derive(Clone)]
pub struct CameraSnapshot {
    pub bytes: Box<[u8; SNAPSHOT_BYTES]>,
}

impl CameraSnapshot {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= SNAPSHOT_BYTES, "camera snapshot needs {SNAPSHOT_BYTES:#x} bytes, got {:#x}", bytes.len());
        let mut out = Box::new([0u8; SNAPSHOT_BYTES]);
        out.copy_from_slice(&bytes[..SNAPSHOT_BYTES]);
        Ok(Self { bytes: out })
    }

    /// # Safety
    /// `camera` is a live title camera object of at least `SNAPSHOT_BYTES` bytes.
    pub unsafe fn read(camera: *const u8) -> Self {
        let mut out = Box::new([0u8; SNAPSHOT_BYTES]);
        unsafe { std::ptr::copy_nonoverlapping(camera, out.as_mut_ptr(), SNAPSHOT_BYTES) };
        Self { bytes: out }
    }

    fn dword(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.bytes[offset..offset + 4].try_into().unwrap())
    }

    fn float(&self, offset: usize) -> f32 {
        f32::from_bits(self.dword(offset))
    }

    pub fn span(&self) -> &[u8; SPAN_BYTES] {
        self.bytes[SPAN_OFFSET..SPAN_OFFSET + SPAN_BYTES].try_into().unwrap()
    }

    pub fn mask_last(&self) -> u32 {
        self.dword(MASK_LAST)
    }

    pub fn mask_dirty(&self) -> u32 {
        self.dword(MASK_DIRTY)
    }

    pub fn mask_enabled(&self) -> u32 {
        self.dword(MASK_ENABLED)
    }

    pub fn axis(&self) -> u8 {
        self.bytes[AXIS]
    }

    fn matrix(&self, offset: usize) -> [[f32; 4]; 4] {
        std::array::from_fn(|r| std::array::from_fn(|c| self.float(offset + 16 * r + 4 * c)))
    }

    fn plane(&self, index: usize) -> [f32; 4] {
        std::array::from_fn(|c| self.float(PLANES + 16 * index + 4 * c))
    }
}

/// T and P blocks (S2b 2.2), shared with the startup/regular camera owners.
pub fn transform_and_projection(camera: &CameraSnapshot) -> ([u8; T_BYTES], [u8; P_BYTES]) {
    crate::startup_output::camera_constant_blocks(camera.span())
}

/// What `UpdateCameraConstantBinding` 0196D630 does with the K slot.
#[derive(Clone, Debug, PartialEq)]
pub enum KBlock {
    /// `mask == 0`: bind the static zero record unless already bound (`.c:94-104`).
    Zero,
    /// `mask & (dirty | ~last) == 0`: nothing published.
    Unchanged,
    /// `16 * N` bytes; vector `i` set only for the `need` bits `i < N` (`.c:240`, `.c:348-379`).
    Publish(Vec<u8>),
}

fn mat_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).fold(0.0f32, |sum, k| a[r][k].mul_add(b[k][c], sum))))
}

/// General 4x4 inverse by cofactors (S2b: adjugate / determinant; IEEE reciprocal natively).
pub fn invert(m: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let a = |r: usize, c: usize| f64::from(m[r][c]);
    let mut inv = [[0f64; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            // Cofactor of (c, r) -> adjugate entry (r, c).
            let rows: Vec<usize> = (0..4).filter(|&x| x != c).collect();
            let cols: Vec<usize> = (0..4).filter(|&x| x != r).collect();
            let minor = a(rows[0], cols[0]) * (a(rows[1], cols[1]) * a(rows[2], cols[2]) - a(rows[1], cols[2]) * a(rows[2], cols[1]))
                - a(rows[0], cols[1]) * (a(rows[1], cols[0]) * a(rows[2], cols[2]) - a(rows[1], cols[2]) * a(rows[2], cols[0]))
                + a(rows[0], cols[2]) * (a(rows[1], cols[0]) * a(rows[2], cols[1]) - a(rows[1], cols[1]) * a(rows[2], cols[0]));
            inv[r][c] = if (r + c) % 2 == 0 { minor } else { -minor };
        }
    }
    let det: f64 = (0..4).map(|c| a(0, c) * inv[c][0]).sum();
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    Some(std::array::from_fn(|r| std::array::from_fn(|c| (inv[r][c] / det) as f32)))
}

/// K block of `camera` with `vectors = CameraConstantReflectedVectorCount` (S2b steps 1-4).
/// `out[i] = p.x*V0 + p.y*V1 + p.z*V2 + p.w*V3`, `V_j` = row `j` of `(A·B)^-1` [R loop shape
/// `.c:348-379`; I: rows, i.e. the plane is transformed as a row vector, `p' = p · M^-1`].
pub fn k_block(camera: &CameraSnapshot, vectors: u32) -> Result<KBlock> {
    let mask = camera.mask_enabled();
    if mask == 0 {
        return Ok(KBlock::Zero);
    }
    let need = mask & (camera.mask_dirty() | !camera.mask_last());
    if need == 0 {
        return Ok(KBlock::Unchanged);
    }
    ensure!(
        (1..=MAX_VECTORS).contains(&vectors),
        "CameraConstantReflectedVectorCount {vectors} outside 1..={MAX_VECTORS} (planes would overlap the mask words)"
    );
    let m = mat_mul(&camera.matrix(K_A), &camera.matrix(K_B));
    let inv = invert(&m).context("camera K transform A·B is singular")?;
    let mut out = vec![0u8; 16 * vectors as usize];
    for i in 0..vectors as usize {
        if need & (1 << i) == 0 {
            continue;
        }
        let p = camera.plane(i);
        for c in 0..4 {
            let v = p[3].mul_add(inv[3][c], p[2].mul_add(inv[2][c], p[0].mul_add(inv[0][c], p[1] * inv[1][c])));
            out[16 * i + 4 * c..16 * i + 4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    Ok(KBlock::Publish(out))
}

/// Title mirror of 0196D630 LABEL_8: `C.dword[432] = C.dword[434]; C.dword[433] = 0`.
///
/// # Safety
/// `camera` is the live title camera object the snapshot was read from.
pub unsafe fn write_k_mirror(camera: *mut u8, snapshot: &CameraSnapshot) {
    unsafe {
        camera.add(MASK_LAST).cast::<u32>().write_unaligned(snapshot.mask_enabled());
        camera.add(MASK_DIRTY).cast::<u32>().write_unaligned(0);
    }
}

// ---------------------------------------------------------------- ActivateViewportCameraConstants

/// `C+0x715`: "camera matrices valid" byte. Every 019678A0 call site guards on it (`== 0` calls,
/// then stores 1: 036B75E1, 036B879D, 036B4B15, 036B6DD3); 019678A0 itself clears it (01967CAD).
pub const MATRICES_VALID: usize = 0x715;
/// `C+0x716`: camera mode (1 = ordinary T/P packer, as in `activate_camera`).
pub const MODE: usize = 0x716;
/// Camera origin `C+0x400` (float xyz, packed int16 sector words in the w lane).
pub const ORIGIN: usize = 0x400;
/// View-projection rows `C+0x5C0..0x5FF`.
pub const VIEWPROJ: usize = 0x5C0;

/// ELF constants of the identity placement record the call sites build on the stack
/// (036B79FE..036B7A40, 036BA873..036BA8A8, 036BA8B7..036BA8EC): `R+0x00 = (f32 [09C7A2DC],0,0,0)`
/// (`vmovss`), `R+0x10 = (qword [09ABEEE0],0)` (`vmovsd`), `R+0x20 = [09AB6460]` (16 B), `R+0x30 = 0`.
pub const IDENTITY_ROW0_VA: u32 = 0x09C7_A2DC;
pub const IDENTITY_ROW1_VA: u32 = 0x09AB_EEE0;
pub const IDENTITY_ROW2_VA: u32 = 0x09AB_6460;
/// 019678A0 constants: `vbroadcastss [09C7A2DC]` (1.0), `vpbroadcastq [09C959A8]` (pshufb mask
/// selecting the int16 sector words of the w lane), `vmovsd [09AABB80]` (sector scale, lanes 2-3 zero).
pub const ONE_VA: u32 = 0x09C7_A2DC;
pub const SECTOR_SHUFFLE_VA: u32 = 0x09C9_59A8;
pub const SECTOR_SCALE_VA: u32 = 0x09AA_BB80;

/// The ranges of `C` that 019678A0 stores (offset, bytes); no other byte of `C` changes before
/// the publication tail.
pub const PLACEMENT_STORES: [(usize, usize); 6] =
    [(0x000, 0x40), (0x510, 0x40), (0x470, 0x10), (0x240, 0x40), (0x100, 0x40), (0x480, 0x10)];
/// T copy `C+0x340..0x37F` (same function, 01967AB5..01967ADD).
pub const PLACEMENT_T_COPY: (usize, usize) = (0x340, 0x40);

/// Constants 019678A0 reads from the image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacementConstants {
    pub one: f32,
    pub shuffle: [u8; 16],
    pub scale: [f32; 4],
}

impl PlacementConstants {
    /// `read(va, buf)` reads ELF VA `va` of the mapped image.
    pub fn read(read: impl Fn(u32, &mut [u8])) -> Self {
        let mut one = [0u8; 4];
        read(ONE_VA, &mut one);
        let mut half = [0u8; 8];
        read(SECTOR_SHUFFLE_VA, &mut half);
        let mut shuffle = [0u8; 16];
        shuffle[..8].copy_from_slice(&half);
        shuffle[8..].copy_from_slice(&half);
        let mut scale = [0u8; 8];
        read(SECTOR_SCALE_VA, &mut scale);
        let f = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
        Self { one: f32::from_le_bytes(one), shuffle, scale: [f(&scale[..4]), f(&scale[4..]), 0.0, 0.0] }
    }
}

/// The 64-byte identity placement record of the call sites, from the image constants.
pub fn identity_record(read: impl Fn(u32, &mut [u8])) -> [u8; 64] {
    let mut record = [0u8; 64];
    read(IDENTITY_ROW0_VA, &mut record[0x00..0x04]);
    read(IDENTITY_ROW1_VA, &mut record[0x10..0x18]);
    read(IDENTITY_ROW2_VA, &mut record[0x20..0x30]);
    record
}

type Lanes = [f32; 4];

fn lanes(bytes: &[u8], offset: usize) -> Lanes {
    std::array::from_fn(|i| f32::from_le_bytes(bytes[offset + 4 * i..offset + 4 * i + 4].try_into().unwrap()))
}

fn store(bytes: &mut [u8], offset: usize, v: Lanes) {
    for (i, x) in v.iter().enumerate() {
        bytes[offset + 4 * i..offset + 4 * i + 4].copy_from_slice(&x.to_le_bytes());
    }
}

fn lane_bytes(v: Lanes) -> [u8; 16] {
    let mut out = [0u8; 16];
    store(&mut out, 0, v);
    out
}

/// `vpshufb src, mask; vpsrad 16; vcvtdq2ps`: the signed int16 words the mask moves into the
/// high halves of each dword, as floats.
fn sector_words(src: &[u8; 16], mask: &[u8; 16]) -> Lanes {
    let shuffled: [u8; 16] = std::array::from_fn(|i| if mask[i] & 0x80 != 0 { 0 } else { src[usize::from(mask[i] & 0x0F)] });
    std::array::from_fn(|i| (i32::from_le_bytes(shuffled[4 * i..4 * i + 4].try_into().unwrap()) >> 16) as f32)
}

fn fma(a: Lanes, b: Lanes, c: Lanes) -> Lanes {
    std::array::from_fn(|i| a[i].mul_add(b[i], c[i]))
}

fn splat(x: f32) -> Lanes {
    [x; 4]
}

/// CPU stores of `ActivateViewportCameraConstants(C, R)` 019678A0..01967ADD, bit-exact (each
/// `vmulps` / `vsubps` is one IEEE op, each `vfmadd` one fused `mul_add`). `camera` is a copy of
/// `C` (at least `SNAPSHOT_BYTES`); the publication tail and the `C+0x715` clear are the caller's.
pub fn activate_viewport_camera_stores(camera: &mut [u8], record: &[u8; 64], k: &PlacementConstants) {
    let r0 = lanes(record, 0x00);
    let r1 = lanes(record, 0x10);
    let r2 = lanes(record, 0x20);
    let r3_bytes: [u8; 16] = record[0x30..0x40].try_into().unwrap();
    let r3 = lanes(record, 0x30);
    // 019678E2..019678EC: s = (R1.w, R1.w, R2.w, R1.w) + 1.
    let s = [r1[3] + k.one, r1[3] + k.one, r2[3] + k.one, r1[3] + k.one];
    let a: Lanes = std::array::from_fn(|i| s[i] * r0[i]);
    let b: Lanes = std::array::from_fn(|i| s[i] * r1[i]);
    let c: Lanes = std::array::from_fn(|i| s[i] * r2[i]);
    // 0196794A: t = scale * sector(R+0x30) + R+0x30.
    let t = fma(k.scale, sector_words(&r3_bytes, &k.shuffle), r3);
    store(camera, 0x00, [a[0], a[1], a[2], 0.0]);
    store(camera, 0x10, [b[0], b[1], b[2], 0.0]);
    store(camera, 0x20, [c[0], c[1], c[2], 0.0]);
    store(camera, 0x30, [t[0], t[1], t[2], k.one]);
    let m0 = lanes(camera, VIEWPROJ);
    let m1 = lanes(camera, VIEWPROJ + 0x10);
    let m2 = lanes(camera, VIEWPROJ + 0x20);
    let m3 = lanes(camera, VIEWPROJ + 0x30);
    let zero = splat(0.0);
    let row = |v: Lanes| {
        let x: Lanes = std::array::from_fn(|i| v[0] * m0[i]);
        let x = fma(m2, splat(v[2]), x);
        let x = fma(m1, splat(v[1]), x);
        fma(m3, zero, x)
    };
    // 0196798E..01967A17 (translation row: M3 + t.y*M1 + t.x*M0 + t.z*M2).
    let translation = fma(m2, splat(t[2]), fma(m0, splat(t[0]), fma(m1, splat(t[1]), m3)));
    store(camera, 0x510, row(a));
    store(camera, 0x520, row(b));
    store(camera, 0x530, row(c));
    store(camera, 0x540, translation);
    // 01967A1F..01967A3D.
    camera[0x470..0x480].copy_from_slice(&r3_bytes);
    camera.copy_within(0x00..0x40, 0x240);
    // 01967A45..01967A84: rel = R+0x30 - origin (float lanes 0-2, `vpsubw` words in lane 3).
    let origin_bytes: [u8; 16] = camera[ORIGIN..ORIGIN + 0x10].try_into().unwrap();
    let origin = lanes(camera, ORIGIN);
    let mut diff = lane_bytes(std::array::from_fn(|i| r3[i] - origin[i]));
    for w in 6..8 {
        let x = u16::from_le_bytes([r3_bytes[2 * w], r3_bytes[2 * w + 1]]);
        let y = u16::from_le_bytes([origin_bytes[2 * w], origin_bytes[2 * w + 1]]);
        diff[2 * w..2 * w + 2].copy_from_slice(&x.wrapping_sub(y).to_le_bytes());
    }
    let rel = fma(k.scale, sector_words(&diff, &k.shuffle), lanes(&diff, 0));
    store(camera, 0x270, [rel[0], rel[1], rel[2], k.one]);
    // 01967A8C..01967ADD.
    camera.copy_within(0x00..0x40, 0x100);
    camera.copy_within(0x470..0x480, 0x480);
    camera.copy_within(0x240..0x280, 0x340);
}

/// Writes the 019678A0 store ranges of `stored` back into the live camera.
///
/// # Safety
/// `camera` is the live title camera object `stored` was read from and computed for.
pub unsafe fn write_placement_stores(camera: *mut u8, stored: &CameraSnapshot) {
    for (offset, bytes) in PLACEMENT_STORES.into_iter().chain([PLACEMENT_T_COPY]) {
        unsafe { std::ptr::copy_nonoverlapping(stored.bytes.as_ptr().add(offset), camera.add(offset), bytes) };
    }
}

/// 01967C8E / 036B82C3: `C+0x6C4 != 0 || C+0x6C0 != C+0x6C8` decides the `UpdateCameraConstantBinding` call.
pub fn k_update_due(camera: &CameraSnapshot) -> bool {
    camera.mask_dirty() != 0 || camera.mask_last() != camera.mask_enabled()
}

/// What a publish did (log lines and tests).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Published {
    pub t: bool,
    pub p: bool,
    pub k: bool,
}

#[derive(Clone, PartialEq)]
enum KSource {
    Zero,
    Bytes(Vec<u8>),
}

/// Per renderer-context camera publisher with the S2b change filter: identical bytes within one
/// frame recording reuse the slice already bound (S2b 2.2 "uploads P once per generation");
/// a new frame or a slot rebound by someone else publishes again.
#[derive(Default)]
pub struct CameraPublisher {
    /// Persistent independent row/P source events, not reset with the per-frame byte filter.
    pub temporal: super::temporal_scalars::TemporalScalars,
    frame: Option<u64>,
    last_t: Option<([u8; T_BYTES], u64)>,
    last_p: Option<([u8; P_BYTES], u64)>,
    last_k: Option<(KSource, u64)>,
}

fn holds_generation(tables: &BindTables, class: SlotClass, id: u16, generation: u64) -> bool {
    let slot = usize::from(id >> 2);
    match tables.gfx.get(class, slot) {
        Some(Bound::Transient(t)) => t.generation == generation,
        _ => false,
    }
}

impl CameraPublisher {
    /// Parent calls before activation with the actual current selected mount/device snapshot.
    /// A newly scoped P must be republished by the numerical owner, not retrospectively
    /// relabelled from an unscoped binding that happens to contain identical bytes.
    pub fn configure_temporal(&mut self, mount: super::temporal_scalars::MountedScalars) -> Result<()> {
        if self.temporal.configure_mount(mount)? { self.last_p = None; }
        Ok(())
    }

    /// Drops the change filter when the recording changes (ring slices retire per recording).
    pub fn begin_frame(&mut self, frame: u64) {
        if self.frame != Some(frame) {
            let temporal = std::mem::take(&mut self.temporal);
            *self = Self { temporal, frame: Some(frame), ..Self::default() };
        }
    }

    /// T into class 0, P into class 3 (graphics context only, as the stock ctx writes).
    pub fn publish_tp(
        &mut self,
        tables: &mut BindTables,
        ring: &mut FrameRing,
        ids: CameraIds,
        t: &[u8; T_BYTES],
        p: &[u8; P_BYTES],
    ) -> Result<Published> {
        // A prior unsupported/failed source event may leave identical bytes in the slot,
        // but those bytes cannot stand in for a new owned publication/provenance receipt.
        if self.temporal.needs_projection_publication() { self.last_p = None; }
        let mut done = Published { t: self.publish_t(tables, ring, ids.t, t)?, ..Published::default() };
        let p_current = self.last_p.as_ref().is_some_and(|(bytes, generation)| {
            bytes == p && holds_generation(tables, SlotClass::C3, ids.p, *generation)
        });
        if !p_current {
            let token = publish_transient(tables, Route::GraphicsOnly, ring, ids.p, p)?
                .context("projection publish returned no token")?;
            self.last_p = Some((*p, token.generation()));
            done.p = true;
        }
        Ok(done)
    }

    /// Snapshot the actual graphics P binding, including a reused publication.
    /// A slot rebound since publish_tp cannot provide this camera's projection.
    pub(super) fn depth_projection(
        &self,
        tables: &BindTables,
        id: u16,
        frame: u64,
    ) -> Result<sv_prim::bind_tables::ring::RingSlice> {
        ensure!(self.frame == Some(frame), "depth projection recording changed");
        let (_, generation) = self.last_p.as_ref().context("missing camera P publication")?;
        let Some(Bound::Transient(bound)) = tables.gfx.get(SlotClass::C3, usize::from(id >> 2)) else {
            anyhow::bail!("depth projection {id:#x} is not a graphics transient");
        };
        let slice = bound.slice.ring().context("depth projection is not ring-backed")?;
        ensure!(
            bound.generation == *generation && slice.generation == *generation,
            "depth projection {id:#x} generation changed"
        );
        ensure!(
            bound.bytes as usize == P_BYTES && slice.range == P_BYTES as u64,
            "depth projection {id:#x} has {} bytes in range {}", bound.bytes, slice.range
        );
        Ok(slice.clone())
    }

    /// Transform half of the ordinary camera publication; not an alternate-mode owner.
    pub fn publish_t(&mut self, tables: &mut BindTables, ring: &mut FrameRing,
        id: u16, t: &[u8; T_BYTES]) -> Result<bool> {
        let t_current = self.last_t.as_ref().is_some_and(|(bytes, generation)| {
            bytes == t && holds_generation(tables, SlotClass::C0, id, *generation)
        });
        if !t_current {
            let slice = ring.write(t, T_BYTES as u64)?;
            let generation = slice.generation;
            let constant = Arc::new(TransientConst { slice: sv_prim::bind_tables::table::TransientSlice::Ring(slice), vec4: (T_BYTES >> 4) as u32, bytes: T_BYTES as u32, generation, view: None });
            tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::Transient(constant))?;
            self.last_t = Some((*t, generation));
        }
        Ok(!t_current)
    }

    /// K per `k_block`; `Unchanged` publishes nothing.
    pub fn publish_k(&mut self, tables: &mut BindTables, ring: &mut FrameRing, id: u16, block: &KBlock) -> Result<bool> {
        let source = match block {
            KBlock::Unchanged => return Ok(false),
            KBlock::Zero => KSource::Zero,
            KBlock::Publish(bytes) => KSource::Bytes(bytes.clone()),
        };
        if let Some((last, generation)) = &self.last_k {
            // The zero record is bound "unless already bound"; equal bytes reuse the slice.
            if *last == source && holds_generation(tables, SlotClass::C3, id, *generation) {
                return Ok(false);
            }
        }
        let bytes: Vec<u8> = match &source {
            KSource::Zero => vec![0; K_ZERO_BYTES],
            KSource::Bytes(bytes) => bytes.clone(),
        };
        let token = publish_transient(tables, Route::GraphicsOnly, ring, id, &bytes)?.context("K publish returned no token")?;
        self.last_k = Some((source, token.generation()));
        Ok(true)
    }
}
