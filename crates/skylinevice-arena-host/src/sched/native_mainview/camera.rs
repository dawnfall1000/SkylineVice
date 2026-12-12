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
