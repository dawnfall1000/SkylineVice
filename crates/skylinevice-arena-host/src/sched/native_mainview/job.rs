//! Native owner of `MainViewRenderPhase_ExecuteJob` 0369E590 (job type 1, S5 section 5).
//!
//! Prologue = native `BeginRenderPhaseJob(phase, 1, 1)` 011F6070 (shared with the entry cuts,
//! `sched/native_render_phase.rs`): the phase object's vtable slot +0x48 (game core) runs stock;
//! the title-visible cells it writes are written as stock (`E6B4650[tid] = phase+12`,
//! `[fs:0]-4796 = (vtbl[-17] & 4) != 0`, the `011F9BC0` TLS words); the default texture slot
//! rebind becomes a native C0 bind; TLS `[fs:0]-0xA3C = 1` is saved and restored around the
//! body (0369E5xx / 036BF0C6..036BF0D6). Then the pass-list rows run in code order (`plan.rs`):
//! range selects, T0 rows natively, registered group passes at their anchor rows, everything
//! else logged once and skipped. Epilogue = native `EndRenderPhaseJob` (range close) and the
//! A3C restore. No title renderer function runs.

use std::collections::BTreeMap;
use std::sync::Mutex;

use anyhow::{Context as _, Result, bail, ensure};
use sv_frame::frame_graph::{Gate, JobCtx, NativeJob, PassId};
use sv_prim::bind_tables::ring::RingSlice;
use sv_prim::bind_tables::{Bound, FrameRing, Route, SlotClass};

use super::camera::{self, CameraIds, CameraSnapshot, KBlock};
use super::passlist::mv_row;
use super::plan::{CameraSite, Step, T0Op, plan};
use super::registry::PassRegistry;
use super::services::{ArenaBindTables, ArenaConstantRing, JobEnv, job_env};
use super::temporal_scalars::{Activation, RowSelector};
use crate::native_render_phase::{PhaseCells, begin_render_phase_job, end_render_phase_job};
use crate::native_renderer_context::{CameraCells, reset_camera_and_default_constant_binding, update_camera_constant_binding};

pub const MAIN_VIEW_JOB_FN: u32 = 0x0369_E590;
const PE_BIAS: usize = sv_frame::frame_graph::gates::PE_BIAS;

// Title cells [R ELF / pseudo-C, cited per use].
/// `[0BED0AC8]`: cascade scene object; camera at +0x7A0 (0369F954..0369F959).
const CASCADE_OBJECT_VA: usize = 0x0BED_0AC8;
const CASCADE_CAMERA_OFFSET: usize = 0x7A0;
/// Row 289 plane source: `[[0BED1C68] + 0x91F0]` (036BC007, 036BC01B).
const SCENE_PLANE_OBJECT_VA: usize = 0x0BED_1C68;
const SCENE_PLANE_OFFSET: usize = 0x91F0;

// Reach conditions of the `ActivateViewportCameraConstants` sites and rows 69/260 (L §3-4).
/// `sub_63CE900` / inline 036B6D68: `[BF0BFC0]` when `([fs:0]-0xF0 & 6) != 0`, else `[BF0BFB8]`; `!= 1`.
const DISTANT_SELECTOR_SECONDARY_VA: usize = 0x0BF0_BFC0;
const DISTANT_SELECTOR_PRIMARY_VA: usize = 0x0BF0_BFB8;
/// Row 240 enable byte (036B6D93).
const ROW240_ENABLE_VA: usize = 0x0A91_2C54;
/// DistantObjects list `[A912C58]`: count dword at +4, entries at +8, 0x48 bytes each (036B73E5..036B73FF).
const DISTANT_LIST_VA: usize = 0x0A91_2C58;
const DISTANT_ENTRY_BYTES: usize = 0x48;
/// Im records: count `[BDAF814]` (036B7B6C, 036B7D2E), records `[BDAF818]` of 0x60 bytes, kind dword at +0x54.
const IM_COUNT_VA: usize = 0x0BDA_F814;
const IM_RECORDS_VA: usize = 0x0BDA_F818;
const IM_RECORD_BYTES: usize = 0x60;
const IM_KIND_OFFSET: usize = 0x54;
/// Row 47 bracket byte (036A0F9D).
const ROW47_BRACKET_VA: usize = 0x0BF0_C5F1;
/// `ThirdFinishWeakCell` (01967A68): weak shim called by 019678A0 when non-null (null in stock).
const PLACEMENT_SHIM_VA: usize = 0x0A3E_9CC8;

// TLS (`fs:0` = guest TLS base).
const TLS_ACTIVE_CAMERA: usize = 0x20;
const TLS_RENDER_FLAGS: usize = 0xF0;
const TLS_AXIS: usize = 0xA40;
const TLS_MAIN_VIEW: usize = 0xA3C;

fn title<T: Copy>(image: usize, va: usize) -> T {
    // SAFETY: callers pass ELF VAs of title data cells of the mapped image.
    unsafe { ((image + va + PE_BIAS) as *const T).read_unaligned() }
}

fn tls_read<T: Copy>(env: JobEnv, offset: usize) -> T {
    // SAFETY: `env.tls` is this thread's guest TLS base (`guest_thread_context`).
    unsafe { ((env.tls - offset) as *const T).read_unaligned() }
}

fn tls_write<T: Copy>(env: JobEnv, offset: usize, value: T) {
    // SAFETY: as `tls_read`; these cells are the stock TLS markers (S5 section 7).
    unsafe { ((env.tls - offset) as *mut T).write_unaligned(value) }
}

static LOGGED: Mutex<BTreeMap<String, ()>> = Mutex::new(BTreeMap::new());

/// Logs a line once per key for the process.
pub fn log_once(key: impl Into<String>, line: impl FnOnce() -> String) {
    let key = key.into();
    let mut seen = LOGGED.lock().unwrap_or_else(|p| p.into_inner());
    if seen.insert(key, ()).is_none() {
        eprintln!("SkylineVice frame graph mainview: {}", line());
    }
}

/// Resolves the S2b camera semantic ids from the mounted FXDB (startup registration order).
pub(crate) fn resolve_camera_ids() -> Result<CameraIds> {
    // Full-member publication carries the extended CURRENT registry. It is not tied to
    // with_effect_owner's thread-local renderer binding/initial archive owner thread.
    if let Ok(full) = crate::sched::effect_services::full_effects() {
        let id = |class, key| -> Result<u16> {
            Ok(full.semantics.lookup(class, key).with_context(|| format!("FXDB has no class-{class} semantic {key:08X}"))?.value())
        };
        return Ok(CameraIds { t: id(0, camera::T_KEY)?, p: id(3, camera::P_KEY)?, k: id(3, camera::K_KEY)? });
    }
    crate::startup_output::with_effect_owner(|archive, _| {
        let effects = archive.composition.effects.as_ref().context("missing camera semantic registry")?;
        let id = |class, key| -> Result<u16> {
            Ok(effects.semantics.lookup(class, key).with_context(|| format!("FXDB has no class-{class} semantic {key:08X}"))?.value())
        };
        Ok(CameraIds { t: id(0, camera::T_KEY)?, p: id(3, camera::P_KEY)?, k: id(3, camera::K_KEY)? })
    })
}

pub struct MainViewJob {
    passes: PassRegistry,
}

impl MainViewJob {
    pub fn new(passes: PassRegistry) -> Self {
        Self { passes }
    }

    /// Shared with the r415 entry cuts (`native_renderer_context::camera_ids`).
    fn camera_ids(&self) -> Result<CameraIds> {
        // Do not reuse the entry-cut OnceLock across mount replacement.
        resolve_camera_ids()
    }
}

/// The job context's S3 services (disjoint borrows of `ctx.services`).
pub(crate) fn services<'c>(ctx: &'c mut JobCtx<'_>) -> Option<(&'c mut ArenaBindTables, &'c mut ArenaConstantRing)> {
    // Publications queued by title functions the job's stock calls reached come first.
    ctx.sync_deferred();
    let sv_frame::frame_graph::JobServices { binds, constants, .. } = &mut ctx.services;
    let binds = binds.as_deref_mut()?.as_any_mut().downcast_mut::<ArenaBindTables>()?;
    let ring = constants.as_deref_mut()?.as_any_mut().downcast_mut::<ArenaConstantRing>()?;
    Some((binds, ring))
}

/// Shared 0164DB80 publication at 023499xx and 0644F8D1.
pub(crate) fn cascade_resources(ctx: &mut JobCtx<'_>) -> Result<()> {
    let env = job_env()?;
    let mut mem = crate::native_geometry::title_mem::ImageMemory::live()?;
    let (binds, _) = services(ctx).context("cascade graphics tables")?;
    super::water_row::publish_rdp(&mut mem, env.tls, &mut binds.tables)
}

pub(crate) fn cascade_camera(ctx: &mut JobCtx<'_>, view: usize, camera: usize) -> Result<Option<DepthProjection>> {
    let env = job_env()?;
    // The parent MainView job has already opened this frame and entered the ring.
    let recording = unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) }?;
    let mut run = Run {
        env, phase: view, ids: crate::native_renderer_context::camera_ids()?,
        publish: true, recording: recording.map(|r| r.key()), saved_camera: 0,
    };
    let active = run.activate_camera(ctx, camera);
    if active.is_ok() {
        run.frame_dirty(ctx);
    }
    let (binds, ring) = services(ctx).context("cascade camera ring")?;
    ring.flush()?;
    let active = active?;
    let (Some(frame), Some(_), 1) = (run.recording, active.tp, active.mode) else {
        return Ok(None);
    };
    let key = ((frame.slot() as u64) << 56) | frame.generation();
    let slice = binds.camera.depth_projection(&binds.tables, run.ids.p, key)?;
    Ok(Some(DepthProjection { t_id: run.ids.t, p_id: run.ids.p, slice, frame }))
}

struct CameraActivation {
    mode: u8,
    tp: Option<camera::Published>,
    k: &'static str,
}

/// The ordinary lane camera's projection lease, scoped to its recording.
#[derive(Clone)]
pub(crate) struct DepthProjection {
    pub(crate) t_id: u16,
    pub(crate) p_id: u16,
    pub(crate) slice: RingSlice,
    pub(crate) frame: sv_frame::FrameGeneration,
}

/// 02E35E36 -> 011E6BB0. The depth job owns the active lane camera
/// (phase+7C0h+tid*730h) and the surrounding TLS save/restore scope.
pub(crate) fn publish_depth_camera(
    ctx: &mut JobCtx<'_>,
    phase: usize,
    camera: usize,
) -> Result<Option<DepthProjection>> {
    let env = job_env()?;
    ensure!(env.tls != 0, "depth camera activation without guest TLS");
    let ids = crate::native_renderer_context::camera_ids()?;
    // SAFETY: job_env supplies this active worker's mapped title image.
    let recording = unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) }?;
    let frame = recording.map(|r| r.key());
    let publish = if let (Some((binds, ring)), Some(key)) = (services(ctx), frame) {
        ring.enter_frame(key);
        binds.camera.begin_frame(((key.slot() as u64) << 56) | key.generation());
        true
    } else {
        false
    };
    let mut run = Run { env, phase, ids, publish, recording: frame, saved_camera: 0 };
    let result = run.activate_camera(ctx, camera);
    if result.is_ok() {
        run.frame_dirty(ctx);
    }
    // Flush even on a partial publication, as in the MainView epilogue.
    let mut publication = services(ctx);
    let flush = publication.as_mut().map(|(_, ring)| ring.flush()).transpose();
    log_once(if publish { "depth-camera" } else { "depth-camera-cpu" }, || {
        let status = match &result {
            Ok(active) => {
                let state = |published| if published { "published" } else { "reused" };
                let (t, p) = match active.tp {
                    Some(done) => (state(done.t), state(done.p)),
                    None if active.mode != 1 => ("alternate", "alternate"),
                    None => ("unavailable", "unavailable"),
                };
                format!("mode={} T={t} P={p} K={}", active.mode, active.k)
            }
            Err(error) => format!("activation failed {error:#}"),
        };
        format!("job65 depth camera phase={phase:#x} camera={camera:#x} key={frame:?} {status} flush={flush:?}")
    });
    flush?;
    let active = result?;
    let (Some(frame), Some(_), 1) = (frame, active.tp, active.mode) else {
        return Ok(None);
    };
    let (binds, _) = publication.context("depth camera lost its recording services")?;
    let key = ((frame.slot() as u64) << 56) | frame.generation();
    let slice = binds.camera.depth_projection(&binds.tables, ids.p, key)?;
    Ok(Some(DepthProjection { t_id: ids.t, p_id: ids.p, slice, frame }))
}

fn write_depth_records<const N: usize>(ring: &mut FrameRing, records: &[[u8; N]]) -> Result<Vec<RingSlice>> {
    let mut slices = Vec::new();
    slices.try_reserve_exact(records.len())?;
    for record in records {
        slices.push(ring.write(record, N as u64)?);
    }
    Ok(slices)
}

/// Job 65 prepares one storage range per depth record. The caller retains the
/// returned page leases independently of the camera and CPU list traversal.
pub(crate) fn upload_depth_records(ctx: &mut JobCtx<'_>, records: &[[u8; 80]]) -> Result<Vec<RingSlice>> {
    upload_depth_ranges(ctx, records, None, "depth-record-upload", "records")
}

/// One distinct T range per job 65 proxy. The caller retains these leases,
/// leaving the camera's current T binding and generation untouched.
pub(crate) fn upload_depth_transforms(
    ctx: &mut JobCtx<'_>,
    records: &[[u8; 128]],
) -> Result<Vec<RingSlice>> {
    upload_depth_ranges(ctx, records, None, "depth-transform-upload", "transforms")
}

/// Frame and material rows used by an already prepared depth packet must
/// join its exact recording, even when two workers share a frame number.
pub(crate) fn upload_depth_material_rows<const N: usize>(
    ctx: &mut JobCtx<'_>,
    frame: sv_frame::FrameGeneration,
    records: &[[u8; N]],
) -> Result<Vec<RingSlice>> {
    upload_depth_ranges(ctx, records, Some(frame), "depth-material-upload", "material rows")
}

fn upload_depth_ranges<const N: usize>(
    ctx: &mut JobCtx<'_>,
    records: &[[u8; N]],
    expected: Option<sv_frame::FrameGeneration>,
    site: &'static str,
    label: &'static str,
) -> Result<Vec<RingSlice>> {
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let env = job_env()?;
    // SAFETY: job_env supplies this active worker's mapped title image.
    let key = unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) }?
        .context("depth record upload has no recording")?
        .key();
    if let Some(frame) = expected {
        ensure!(frame == key, "depth material recording changed from {frame:?} to {key:?}");
    }
    let (_, ring) = services(ctx).context("depth record upload has no frame ring")?;
    ring.enter_frame(key);
    let result = write_depth_records(&mut ring.ring, records);
    // A later allocation can fail after earlier writes to a non-coherent page.
    ring.flush()?;
    let slices = result?;
    if let Some(first) = slices.first() {
        log_once(site, || {
            format!(
                "job65 depth {label} key={key:?} count={} first_generation={} range={} offset={}",
                slices.len(), first.generation, first.range, first.offset
            )
        });
    }
    Ok(slices)
}

#[cfg(test)]
#[path = "depth_record_tests.rs"]
mod depth_record_tests;

/// State of one main-view run.
struct Run {
    env: JobEnv,
    phase: usize,
    ids: CameraIds,
    /// `false`: no frame recording could be begun (busy) or no S3 services; GPU-side publishes
    /// are skipped, the title-visible CPU writes still happen.
    publish: bool,
    recording: Option<sv_frame::FrameGeneration>,
    saved_camera: usize,
}

impl Run {
    /// Camera activation (011E6BB0 head / 00136AE0): TLS active camera and axis byte, then the
    /// T/P blocks and the K binding of `C`.
    fn activate_camera(&mut self, ctx: &mut JobCtx<'_>, camera: usize) -> Result<CameraActivation> {
        ensure!(camera != 0, "camera activation with a null camera");
        tls_write::<usize>(self.env, TLS_ACTIVE_CAMERA, camera);
        // SAFETY: live title camera object.
        let snapshot = unsafe { CameraSnapshot::read(camera as *const u8) };
        tls_write::<u8>(self.env, TLS_AXIS, snapshot.axis());
        let activation = Activation {
            image: self.env.image, context: self.env.tls, view: self.phase, camera,
            selector: RowSelector { thread: tls_read(self.env, 0x144), lane: tls_read(self.env, 0x3f8) },
            recording: self.recording, requested: true,
            callback_present: title::<usize>(self.env.image, 0x0E3D_03E0) != 0,
        };
        let mut tp = None;
        if let Some((binds, ring)) = services(ctx) {
            // SAFETY: capture the independent CPU row BEFORE attempting a GPU publication.
            let event = match unsafe { binds.camera.temporal.observe_activation(activation, &snapshot, &binds.tables, self.ids.p, false) } {
                Ok(event) => Some(event),
                Err(error) => {
                    // Temporal readiness cannot abort unrelated camera CPU/T/P/K work.
                    // Its missing-source refusal is enforced at acquire before dispatch.
                    binds.camera.temporal.withdraw();
                    log_once("temporal-camera-source-withdrawn", || format!("temporal camera source withdrawn: {error:#}"));
                    None
                }
            };
            if self.publish {
                if snapshot.bytes[0x716] == 1 {
                    let (t, p) = camera::transform_and_projection(&snapshot);
                    let done = binds.camera.publish_tp(&mut binds.tables, &mut ring.ring, self.ids, &t, &p);
                    match done {
                        Ok(done) => tp = Some(done),
                        Err(error) => {
                            binds.camera.temporal.projection_failed();
                            return Err(error);
                        }
                    }
                }
                // Alternate 040A7040 is not owned by the ordinary T/P packer. Its possible
                // binding effect is unproved here: the observer withdraws future P admission
                // while leaving all previously acquired/accepted GPU leases intact.
            }
            // SAFETY: this is the native activation and the effective P was published above
            // from the same coherent snapshot, on the owning job's primary ring and tables.
            if let Some(event) = event.filter(|_| tp.is_some_and(|done| done.p)) {
                if let Err(error) = unsafe { binds.camera.temporal.observe_projection(event, &snapshot, &binds.tables, self.ids.p) } {
                    binds.camera.temporal.projection_failed();
                    log_once("temporal-projection-source-withdrawn", || format!("temporal projection source withdrawn: {error:#}"));
                }
            }
        }
        let k = self.update_k(ctx, camera)?;
        Ok(CameraActivation { mode: snapshot.bytes[0x716], tp, k })
    }

    /// `UpdateCameraConstantBinding(C)` 0196D630 (S2b K steps 1-5): the shared native function
    /// (CPU stores: the `C+0x6C0/0x6C4` mirror) and the K publication on this job's ring.
    fn update_k(&mut self, ctx: &mut JobCtx<'_>, camera: usize) -> Result<&'static str> {
        ensure!(camera != 0, "K update with a null camera");
        let cells = CameraCells::from_image(self.env.image);
        // SAFETY: live title camera object.
        let block = unsafe { update_camera_constant_binding(&cells, camera) }?;
        self.publish_k(ctx, &block)
    }

    fn publish_k(&mut self, ctx: &mut JobCtx<'_>, block: &KBlock) -> Result<&'static str> {
        match services(ctx).filter(|_| self.publish) {
            Some((binds, ring)) => {
                let published = binds.camera.publish_k(&mut binds.tables, &mut ring.ring, self.ids.k, block)?;
                Ok(match block {
                    KBlock::Zero if published => "zero-bound",
                    KBlock::Zero => "zero-reused",
                    KBlock::Unchanged => "unchanged",
                    KBlock::Publish(_) if published => "published",
                    KBlock::Publish(_) => "reused",
                })
            }
            None if *block != KBlock::Unchanged => {
                log_once("k-without-recording", || "K camera block computed without a frame recording; not published".into());
                Ok("unavailable")
            }
            None => Ok("unchanged"),
        }
    }

    /// `ResetCameraAndDefaultConstantBinding()` 011E0630: the shared native function (frame
    /// dirty masks, frame-bit-zero floats, active camera K state), then the context half
    /// natively: every slot re-applied and the zero K record bound.
    fn reset_defaults(&mut self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let cells = CameraCells::from_image(self.env.image);
        // SAFETY: this thread's guest TLS and the mapped title image.
        let outcome = unsafe { reset_camera_and_default_constant_binding(&cells, self.env.tls) };
        self.frame_dirty(ctx);
        if outcome.bind_zero_k {
            self.publish_k(ctx, &KBlock::Zero)?;
        }
        Ok(())
    }

    fn frame_dirty(&self, ctx: &mut JobCtx<'_>) {
        if let Some((binds, _)) = services(ctx).filter(|_| self.publish) {
            // FlushRenderPhaseFrameConstants-style: the binder re-applies every slot.
            binds.tables.mark_frame_dirty();
        }
    }

    fn default_state(&mut self, ctx: &mut JobCtx<'_>, camera: usize, seq: u16) -> Result<()> {
        self.activate_camera(ctx, camera)?;
        self.frame_dirty(ctx);
        log_once(format!("default-state-partial-{seq}"), || {
            format!(
                "row {seq} BindRenderPhaseDefaultState: native camera activation + T/P/K + frame dirty; the rest of 011E6BB0 \
                 (RetailFrameDirtyPhaseMasks |= 0x800 per thread slot, per-context camera generation cells) is not reproduced"
            )
        });
        Ok(())
    }

    /// Site guard of every `ActivateViewportCameraConstants` call (L §3.1): `C = [fs:0]-0x20`;
    /// `if C+0x715 == 0 { 019678A0(C, identity) }; C+0x715 = 1`.
    fn viewport_camera_constants(&mut self, ctx: &mut JobCtx<'_>, site: CameraSite) -> Result<()> {
        let camera: usize = tls_read(self.env, TLS_ACTIVE_CAMERA);
        // Stock reads `C+0x715` at once (036B75D2 etc.); a null camera would fault there.
        ensure!(camera != 0, "{site:?}: ActivateViewportCameraConstants site without an active camera");
        let flag = (camera + camera::MATRICES_VALID) as *mut u8;
        // SAFETY: live title camera object (the TLS active camera).
        let installed = unsafe { flag.read() } == 0;
        let result = if installed { self.activate_viewport_camera_constants(ctx, camera) } else { Ok(()) };
        // 036B75E1 / 036B879D / 036B4B15 / 036B6DD3, on both paths.
        // SAFETY: as above.
        unsafe { flag.write(1) };
        log_once(format!("viewport-camera-{site:?}"), || {
            format!("{site:?}: camera {camera:#x} valid flag was {}; identity placement {}",
                u8::from(!installed), if installed { "installed" } else { "kept (already valid)" })
        });
        result
    }

    /// `ActivateViewportCameraConstants(C, identity)` 019678A0 without the 011E6BB0 activation
    /// stores (no TLS active camera / axis writes, no temporal activation event).
    fn activate_viewport_camera_constants(&mut self, ctx: &mut JobCtx<'_>, camera: usize) -> Result<()> {
        let image = self.env.image;
        let read = |va: u32, out: &mut [u8]| {
            // SAFETY: ELF constants of the mapped title image.
            unsafe { std::ptr::copy_nonoverlapping((image + va as usize + PE_BIAS) as *const u8, out.as_mut_ptr(), out.len()) }
        };
        let constants = camera::PlacementConstants::read(read);
        let record = camera::identity_record(read);
        // SAFETY: live title camera object.
        let mut snapshot = unsafe { CameraSnapshot::read(camera as *const u8) };
        camera::activate_viewport_camera_stores(&mut snapshot.bytes[..], &record, &constants);
        // SAFETY: as above; only the 019678A0 store ranges are written.
        unsafe { camera::write_placement_stores(camera as *mut u8, &snapshot) };
        if title::<usize>(image, PLACEMENT_SHIM_VA) != 0 {
            log_once("viewport-camera-shim", || {
                format!("019678A0: ThirdFinishWeakCell [{PLACEMENT_SHIM_VA:08X}] is non-null; the weak shim at 01967AE5 is not called natively")
            });
        }
        // 01967AEB: the publication tail runs only for the active camera.
        let result = if tls_read::<usize>(self.env, TLS_ACTIVE_CAMERA) == camera {
            self.publish_viewport_camera(ctx, camera, &snapshot)
        } else {
            Ok(())
        };
        // 01967CAD: `C+0x715 = 0` on every path out of 019678A0.
        // SAFETY: live title camera object.
        unsafe { ((camera + camera::MATRICES_VALID) as *mut u8).write(0) };
        result
    }

    /// 01967B01..01967CA7: T/P publication and the conditional K update of the active camera.
    fn publish_viewport_camera(&mut self, ctx: &mut JobCtx<'_>, camera: usize, snapshot: &CameraSnapshot) -> Result<()> {
        log_once("viewport-camera-context-cells", || {
            "019678A0: the per-context camera generation cells (E3D03F0[ctx+0x12110]) and the console T/P slot \
             copies are not reproduced; T/P go through the native camera publisher"
                .into()
        });
        if snapshot.bytes[camera::MODE] == 1 {
            if let Some((binds, ring)) = services(ctx).filter(|_| self.publish) {
                let (t, p) = camera::transform_and_projection(snapshot);
                if let Err(error) = binds.camera.publish_tp(&mut binds.tables, &mut ring.ring, self.ids, &t, &p) {
                    binds.camera.temporal.projection_failed();
                    return Err(error.context("ActivateViewportCameraConstants T/P publication"));
                }
            }
        } else {
            log_once("viewport-camera-alternate-mode", || {
                format!("019678A0: camera {camera:#x} mode {} is not the ordinary T/P packer; T/P not published", snapshot.bytes[camera::MODE])
            });
        }
        // SAFETY: live title camera object (masks read after the stores, as 01967C8E does).
        let current = unsafe { CameraSnapshot::read(camera as *const u8) };
        if camera::k_update_due(&current) {
            self.update_k(ctx, camera)?;
        }
        Ok(())
    }
}

/// `sub_63CE900` (and its inline copy at 036B6D68): `[BF0BFC0]` if `([fs:0]-0xF0 & 6) != 0`, else
/// `[BF0BFB8]`; true when that dword is not 1.
fn distant_objects_selected(env: JobEnv) -> bool {
    let secondary = tls_read::<u8>(env, TLS_RENDER_FLAGS) & 6 != 0;
    let cell = if secondary { DISTANT_SELECTOR_SECONDARY_VA } else { DISTANT_SELECTOR_PRIMARY_VA };
    title::<u32>(env.image, cell) != 1
}

/// Row 47's bracket (036A0E63 `test [fs:0]-0xF0, 6; jne`, 036A0F9D `cmp byte [BF0C5F1], 0; je`).
fn row47_bracket_open(env: JobEnv) -> bool {
    tls_read::<u8>(env, TLS_RENDER_FLAGS) & 6 != 0 && title::<u8>(env.image, ROW47_BRACKET_VA) != 0
}

/// Kinds (`rec+0x54`) of the im records `[BDAF818]`, `[BDAF814]` of them (036B7D2E..036B7DED).
fn im_record_kinds(env: JobEnv) -> Vec<u32> {
    let count = title::<u32>(env.image, IM_COUNT_VA) as usize;
    let records = title::<usize>(env.image, IM_RECORDS_VA);
    if count == 0 || records == 0 {
        return Vec::new();
    }
    // SAFETY: the title's im record array, `count` records of 0x60 bytes.
    (0..count).map(|i| unsafe { ((records + i * IM_RECORD_BYTES + IM_KIND_OFFSET) as *const u32).read_unaligned() }).collect()
}

/// Whether stock reaches the guard of `site` on this frame (see `CameraSite`).
fn camera_site_reached(env: JobEnv, site: CameraSite) -> bool {
    match site {
        CameraSite::Range78 => distant_objects_selected(env),
        CameraSite::Row240 => distant_objects_selected(env) && title::<u8>(env.image, ROW240_ENABLE_VA) != 0,
        CameraSite::DistantObjects => {
            if !distant_objects_selected(env) {
                return false;
            }
            let list = title::<usize>(env.image, DISTANT_LIST_VA);
            if list == 0 {
                log_once("distant-objects-list-null", || format!("[{DISTANT_LIST_VA:08X}] is null at row 245; row 250 guard not reached"));
                return false;
            }
            // SAFETY: the title's DistantObjects list header and its entries (036B73E5..036B7419).
            unsafe {
                let count = ((list + 4) as *const u32).read_unaligned() as usize;
                let entries = ((list + 8) as *const usize).read_unaligned();
                (0..count).any(|i| {
                    let entry = entries + i * DISTANT_ENTRY_BYTES;
                    (entry as *const usize).read_unaligned() != 0 && ((entry + 0x38) as *const u32).read_unaligned() != 0
                })
            }
        }
        CameraSite::ImRecords => im_record_kinds(env).iter().any(|&kind| kind <= 3),
    }
}

/// Native `ActivateViewportCameraConstants` site guard for the passes that replay a call site
/// inside their own record loop (row 242's `sub_63C7780`, the im records after each record).
#[allow(dead_code)] // Callers arrive with the MV-15 draw wiring (brief O3).
pub(crate) fn viewport_camera_constants(ctx: &mut JobCtx<'_>, phase: usize, site: CameraSite) -> Result<()> {
    let env = job_env()?;
    ensure!(env.tls != 0, "viewport camera constants without guest TLS");
    // SAFETY: job_env supplies this active worker's mapped title image.
    let recording = unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) }?;
    let mut run = Run {
        env, phase, ids: crate::native_renderer_context::camera_ids()?,
        publish: recording.is_some(), recording: recording.map(|r| r.key()), saved_camera: 0,
    };
    let result = run.viewport_camera_constants(ctx, site);
    let flushed = services(ctx).map_or(Ok(()), |(_, ring)| ring.flush());
    result?;
    flushed
}

impl NativeJob for MainViewJob {
    fn name(&self) -> &'static str {
        "native MainViewRenderPhase_ExecuteJob (T0)"
    }

    // `domain` stays the default `Unspecified`: the MainView body is genuinely mixed (graphics
    // passes MV-07/09/15, compute passes MV-08 classification/MV-16, mixed MV-05/06/08 and the
    // PO chain); every registered pass declares its own domain through `record_scoped`.

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let env = job_env()?;
        let phase = ctx.job.argument as usize;
        ensure!(phase != 0, "main-view job without a phase object");
        ensure!(env.tls != 0, "main-view job without guest TLS");
        let ids = self.camera_ids()?;

        // Native-only: the frame recording the job's segments go into (begun early if needed),
        // before any title-visible marker is written so an error leaves no marker set.
        let recording = unsafe { crate::startup_output::begin_job_frame_recording(env.image as *mut u8) }?;

        // ---- prologue: BeginRenderPhaseJob(phase, 1, 1) 011F6070
        // SAFETY: the phase object is the live title object the producer enqueued (rec+16).
        let vtable = unsafe { (phase as *const usize).read_unaligned() };
        ensure!(vtable != 0, "phase object {phase:#x} has no vtable");
        // Shared native BeginRenderPhaseJob (game-core virtual +0x48 stock, S5 finding 4).
        let cells = PhaseCells::from_image(env.image);
        let begin = unsafe { begin_render_phase_job(&cells, env.tls, phase, 1, true) };
        let saved_main_view: u32 = tls_read(env, TLS_MAIN_VIEW);
        tls_write::<u32>(env, TLS_MAIN_VIEW, 1);

        if recording.is_none() {
            log_once("mv-no-recording", || {
                "main-view job: the regular frame owner has no recording available (busy or before the first regular frame); \
                 GPU work of this job is skipped, CPU mirrors still run"
                    .into()
            });
        }
        let frame = recording.map(|r| r.key());
        let mut run = Run { env, phase, ids, publish: frame.is_some(), recording: frame, saved_camera: 0 };
        let result = (|| -> Result<()> {
            match services(ctx) {
                Some((binds, ring)) => {
                    if let Some(key) = frame {
                        ring.enter_frame(key);
                        binds.camera.begin_frame(((key.slot() as u64) << 56) | key.generation());
                    }
                }
                None => {
                    log_once("mv-no-services", || "main-view job without S3 bind tables or constant ring: camera blocks are not published".into());
                    run.publish = false;
                }
            }
            // Default texture slot rebind (011F6070): native C0 bind of `[E383EA8]+40`.
            if let (Some(default), true) = (begin.default_bind, run.publish) {
                if let (Some((binds, _)), Some(record)) = (services(ctx), std::num::NonZeroUsize::new(default.record)) {
                    binds.tables.bind(Route::GraphicsOnly, SlotClass::C0, default.id, Bound::Record(record))?;
                }
            }
            log_once("begin-render-phase-job-drops", || {
                "BeginRenderPhaseJob: sub_11E2EE0 camera ticket wait (single serial recording) and \
                 RegisterShadowWorkResourceAccesses 011F9BC0 (S1 bookkeeping) have no native effect"
                    .into()
            });
            self.walk(frame.is_some(), &mut run, ctx)
        })();

        // ---- epilogue: EndRenderPhaseJob 011F61E0 (shared native: TLS words + range close) + A3C restore
        // (036BF0C6..036BF0D6)
        ctx.end_job();
        let ended = unsafe { end_render_phase_job(&cells, env.tls) };
        tls_write::<u32>(env, TLS_MAIN_VIEW, saved_main_view);
        let flushed = services(ctx).map_or(Ok(()), |(_, ring)| ring.flush());
        // Execute every cleanup, then preserve the operation failure even
        // when a separate phase or constant-ring close also fails.
        if let Err(error) = result {
            if ended.is_err() || flushed.is_err() {
                bail!("{error:#}; cleanup errors: phase={:?}, constants={:?}", ended.err(), flushed.err());
            }
            return Err(error);
        }
        ended?;
        flushed
    }
}

impl MainViewJob {
    fn walk(&self, select: bool, run: &mut Run, ctx: &mut JobCtx<'_>) -> Result<()> {
        let registered = |id: PassId| !self.passes.lookup(id).is_empty();
        let steps = plan(ctx.gates, &registered)?;
        let mut unowned: BTreeMap<PassId, Vec<u16>> = BTreeMap::new();
        let mut cascade = false;
        for step in steps {
            match step {
                Step::T0 { op: T0Op::CascadeRoute, .. } => {
                    if select && registered(PassId("MV-07")) {
                        cascade = crate::native_lighting::cascade_route::begin(ctx)
                            .context("MV-07 rows 29..31")?;
                    }
                }
                Step::T0 { op: T0Op::DefaultStateCascadeCamera | T0Op::ResetDefaults | T0Op::RestoreSavedCamera, .. }
                    if !cascade => continue,
                Step::Group { id: PassId("MV-07"), .. } if !cascade => continue,
                Step::SelectRange(range) => {
                    if select {
                        // Re-borrow: the services are disjoint from the range recorder.
                        ctx.select_range(range)?;
                    }
                }
                Step::T0 { seq, op } => self.t0(seq, op, run, ctx)?,
                Step::Group { id, seq } => {
                    if !select {
                        log_once(format!("group-no-recording-{}", id.0), || {
                            format!("{} passes skipped: no frame recording for this job", id.0)
                        });
                        continue;
                    }
                    if id == PassId("MV-08") {
                        let mut m = crate::native_geometry::title_mem::ImageMemory::live()?;
                        let (binds, ring) = services(ctx).context("MV-08 scene constants")?;
                        binds.classification = None;
                        let image = run.env.image;
                        match super::tile_constants128::publish(
                            &mut m, &mut binds.tables, &mut ring.ring,
                            |class, hash| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash),
                        ) {
                            Ok((word, dirty)) => log_once("mv08-constants128", || format!(
                                "MV-08 E1931323 slot={} id={word:#x} refreshed={dirty} frame={:?}",
                                word >> 2, run.recording
                            )),
                            Err(e) => log_once("mv08-constants128-error", || format!(
                                "MV-08 E1931323 constants unavailable: {e:#}"
                            )),
                        }
                    }
                    for registered in self.passes.lookup(id) {
                        let pass = &registered.pass;
                        if pass.gate(ctx.gates) == Gate::Skip {
                            continue;
                        }
                        ctx.select_range(pass.range())?;
                        sv_frame::frame_graph::record_scoped(&**pass, ctx).with_context(|| format!("native pass {} ({:?}) at row {seq}", id.0, registered.source))?;
                    }
                    if id == PassId("MV-08") {
                        ctx.select_range(70)?;
                        super::depth_processing::optical(run.env.image, ctx)?;
                        let mask = super::tile_reset::record(run.env.image, run.recording.context("material reset frame")?, ctx)?;
                        // 036A7BC9 follows the material writers in this same range.
                        crate::native_lighting::finish_classification(ctx, run.env.image, mask)?;
                    }
                }
                Step::Unowned { seq } => {
                    // Rows 7 and 9 are the two profiling arms of the same
                    // operation. Only its argument reset has a native writer.
                    if select && seq == 7 {
                        ctx.select_range(63)?;
                        super::tile_diffuse::record_reset(run.env.image, run.recording.context("diffuse reset frame")?)?;
                    }
                    if select && seq == 212 {
                        ctx.select_range(78)?;
                        if super::tile_aux::record(run.env.image,run.env.tls,run.recording.context("auxiliary mask frame")?)? {
                            continue;
                        }
                    }
                    if select && seq == 234 {
                        ctx.select_range(80)?;
                        ctx.sync_deferred();
                        super::tile_lighting::observe(run.env.image,run.recording,ctx);
                        super::tile_draw::record(run.env.image,run.recording.context("MV-14 frame")?,ctx)?;
                        // Row 234 records each ready pair in plan order and reports its own
                        // omissions. Individual draws do not publish a complete pass receipt.
                        continue;
                    }
                    let row = mv_row(seq);
                    unowned.entry(row.pass).or_default().push(seq);
                }
                Step::Gated { .. } | Step::NotMainLine { .. } => {}
            }
        }
        for (id, seqs) in unowned {
            log_once(format!("unowned-{}", id.0), || {
                let names: Vec<String> = seqs.iter().map(|s| format!("{s}:{}", mv_row(*s).callee)).collect();
                format!("{}: {} rows without a native owner skipped (logged once): {}", id.0, seqs.len(), names.join(" "))
            });
        }
        Ok(())
    }

    fn t0(&self, seq: u16, op: T0Op, run: &mut Run, ctx: &mut JobCtx<'_>) -> Result<()> {
        let env = run.env;
        match op {
            T0Op::CascadeRoute => unreachable!("selected by walk"),
            T0Op::Begin | T0Op::End => {}
            T0Op::DefaultStatePhaseCamera => {
                // Row 3 sits right after the prologue; rbx = phase object (0369E61A).
                run.default_state(ctx, run.phase + 0x770, seq)?;
            }
            T0Op::DefaultStateCascadeCamera | T0Op::ResetDefaults | T0Op::RestoreSavedCamera => {
                let cascade: usize = title(env.image, CASCADE_OBJECT_VA);
                ensure!(cascade != 0, "missing selected cascade camera");
                match op {
                    T0Op::DefaultStateCascadeCamera => {
                        run.saved_camera = tls_read(env, TLS_ACTIVE_CAMERA);
                        run.default_state(ctx, cascade + CASCADE_CAMERA_OFFSET, seq)?;
                    }
                    T0Op::ResetDefaults => {
                        // 011E0630 (shared with the entry cut): title stores as stock; the
                        // context state-id resets become frame dirty (binder defaults).
                        run.reset_defaults(ctx)?;
                    }
                    _ => {
                        // `test rbx,rbx; je` (0369F97D): no saved camera, no activation.
                        if run.saved_camera != 0 {
                            run.activate_camera(ctx, run.saved_camera)?;
                        }
                    }
                }
            }
            T0Op::UpdateKPlaneFromScene => {
                let camera: usize = tls_read(env, TLS_ACTIVE_CAMERA);
                let source: usize = title(env.image, SCENE_PLANE_OBJECT_VA);
                if camera == 0 || source == 0 {
                    log_once("row289-null", || format!("row 289: active camera {camera:#x} or plane source {source:#x} is null; skipped"));
                    return Ok(());
                }
                // SAFETY: live title objects (036BC01B load, 036BC07D/085 stores).
                unsafe {
                    let plane = ((source + SCENE_PLANE_OFFSET) as *const [u8; 16]).read_unaligned();
                    ((camera + camera::PLANES) as *mut [u8; 16]).write_unaligned(plane);
                    let dirty = (camera + camera::MASK_DIRTY) as *mut u8;
                    dirty.write(dirty.read() | 1);
                }
                run.update_k(ctx, camera)?;
            }
            T0Op::UpdateKEnable | T0Op::UpdateKDisable => {
                let camera: usize = tls_read(env, TLS_ACTIVE_CAMERA);
                if camera == 0 {
                    log_once(format!("row{seq}-null"), || format!("row {seq}: no active camera; skipped"));
                    return Ok(());
                }
                // SAFETY: live title camera object.
                let enabled = unsafe {
                    let dirty = (camera + camera::MASK_DIRTY) as *mut u32;
                    let mask = (camera + camera::MASK_ENABLED) as *mut u32;
                    let (e, new_mask) = if op == T0Op::UpdateKEnable {
                        ((mask.read_unaligned() ^ 1) | dirty.read_unaligned(), 1)
                    } else {
                        (dirty.read_unaligned() | mask.read_unaligned(), 0)
                    };
                    dirty.write_unaligned(e);
                    mask.write_unaligned(new_mask);
                    e
                };
                if enabled != 0 {
                    run.update_k(ctx, camera)?;
                }
            }
            T0Op::DefaultStateBracketCamera => {
                // `[rsp+0x380]` = `phase+0x770`, stored by row 47 only when its bracket opened.
                // No native step runs between rows 47 and 69 (both cells are read here), so the
                // condition is the one row 47 saw.
                if row47_bracket_open(env) {
                    run.default_state(ctx, run.phase + 0x770, seq)?;
                } else {
                    log_once("row69-bracket-closed", || {
                        "row 69: row 47 bracket closed (([fs:0]-0xF0 & 6) == 0 or [0BF0C5F1] == 0); \
                         [rsp+0x380] holds no camera, BindRenderPhaseDefaultState skipped"
                            .into()
                    });
                }
            }
            T0Op::DefaultStateStackCamera => {
                log_once(format!("t0-unresolved-{seq}"), || {
                    format!("row {seq} ({op:?}): [rsp+0x380] argument not confirmed (phase+0x770 [I], L §4); skipped")
                });
            }
            T0Op::ViewportCameraConstants(site) => {
                // Rows 258 and 274a/274b/250 run once at their plan position; per-record
                // replays inside pass loops use `viewport_camera_constants`.
                if camera_site_reached(env, site) {
                    run.viewport_camera_constants(ctx, site)?;
                } else {
                    log_once(format!("viewport-camera-unreached-{site:?}"), || {
                        format!("row {seq} {site:?}: stock does not reach the guard on this frame; skipped")
                    });
                }
            }
            T0Op::UpdateKActiveCamera => {
                // Row 260 runs in the kind-0 im record case (036B7E0E) only.
                if im_record_kinds(env).contains(&0) {
                    let camera: usize = tls_read(env, TLS_ACTIVE_CAMERA);
                    ensure!(camera != 0, "row 260: UpdateCameraConstantBinding without an active camera");
                    // SAFETY: live title camera object.
                    let snapshot = unsafe { CameraSnapshot::read(camera as *const u8) };
                    if camera::k_update_due(&snapshot) {
                        run.update_k(ctx, camera)?;
                    }
                    log_once("row260-k", || {
                        "row 260: K of the active camera only; the inlined world setter before it \
                         (036B7E0E..036B82E5, incl. C+0x715 = 0) is not run here"
                            .into()
                    });
                }
            }
            T0Op::TargetSubpasses => {
                let mut mem = crate::native_geometry::title_mem::ImageMemory::live()?;
                let mut emit = |key, range, kind| ctx.declare()?.declare_title(0, key, range, kind);
                let caller = super::water_inputs::declare_caller(&mem, env.tls, &mut emit)?;
                let inputs = super::water_inputs::declare(&mem, env.tls, &mut emit)?;
                let (binds, _) = services(ctx).context("water prefix needs main-view bind tables")?;
                let prefix = super::water::prepare(&mut mem, env, &mut binds.tables)
                    .context("main-view water inputs and constants")?;
                log_once("main-view-water", || format!(
                    "row 10 water prefix frame={:?} declared={caller}+{inputs} {prefix:?}", run.recording
                ));
                if prefix.active() {
                    let branch = super::water::active_inputs(&mut mem, env.tls, &mut binds.tables)?;
                    if branch != 0 {
                        use super::water_depth_batch::{self, Selection};
                        let target = super::water_depth::target(&mem)?;
                        let saved: usize = tls_read(env, TLS_ACTIVE_CAMERA);
                        // Row 10 already owns range 64. The clear precedes all
                        // tile selection, including an entirely empty batch.
                        super::water_depth_clear::record(ctx, env.image, &target)?;
                        let mut index = 0;
                        loop {
                            let view = super::water_depth::view(&mem, index)?;
                            // The CPU selector reads the scene, not the temporary
                            // draw camera. Keep the latter local to a real draw.
                            let selected = water_depth_batch::select(&mem, index, &view)?;
                            if selected != Selection::Empty {
                                bail!("water depth tile {index} needs native camera and draw at 06513668: {selected:?} {view:?} {target:?}");
                            }
                            // 06513C42 reloads the count after each selection.
                            index += 1;
                            use crate::native_geometry::title_mem::TitleMemory;
                            if index >= mem.u32_at(mem.global(0x0BF6_9B40))? {
                                break;
                            }
                        }
                        super::water_inputs::finish_depth(&mem, |key, range, kind|
                            ctx.declare()?.declare_title(0, key, range, kind))?;
                        // 06514288 restores the caller's T/P/K publications.
                        run.activate_camera(ctx, saved)?;
                        log_once("water-depth-empty", || format!("water depth cleared, {index} empty tiles, camera={saved:#x}"));
                    }
                    let reads = super::water_inputs::declare_targets(&mem, |key, range, kind|
                        ctx.declare()?.declare_title(0, key, range, kind))?;
                    log_once("active-water-reads", || format!("row 10 active water declarations={reads}"));
                    ctx.sync_deferred();
                    let segment = *ctx.segment().context("missing water patch segment")?;
                    let sv_frame::frame_graph::JobServices { binds, constants, declare } = &mut ctx.services;
                    let binds = binds.as_deref_mut().and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
                        .context("water targets need main-view bind tables")?;
                    let ring = constants.as_deref_mut().and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>())
                        .context("water targets need constant ring")?;
                    let accesses = declare.as_mut().context("water targets need job declarations")?;
                    super::water::target_row(&mut mem, env, &mut binds.tables, ring.device.handle(), &mut **accesses)?;
                    let member = super::water_inputs::scene_member(&mem, env.tls, 8)?;
                    if member != 0 {
                        bail!("row 10 active water scene callback at 0651215A needs native inputs, member={member:#x}");
                    }
                    super::water_view_constants::publish(&mut mem, env.tls, &mut binds.tables)?;
                    let receiver = super::water_view_constants::begin_scene(&mut mem, env.tls, |key, range, kind|
                        accesses.declare_title(0, key, range, kind))?;
                    use crate::native_geometry::title_mem::TitleMemory;
                    let planes = super::water_patch_camera::build_planes(&mem)?;
                    let view = super::water_patch_generation::scene_view(&mem)?;
                    let reads = super::water_patch_inputs::publish(&mem, env.tls, receiver, &mut binds.tables,
                        |key, range, kind| accesses.declare_title(0, key, range, kind))?;
                    let patches = super::water_patch_reset::reset(&mem, env.image, receiver, segment,
                        run.recording.context("missing water patch frame")?, &mut binds.tables,
                        |key, range, kind| accesses.declare_title(1, key, range, kind))?;
                    let count = mem.u32_at(receiver+0x4c)?;
                    for cull in [false,true] {
                        if !cull && count==0 {continue;}
                        let source = super::water_patch_camera::source(&mem)?;
                        let mut local = super::water_patch_camera::worker(&mem, source)?;
                        let saved: usize = tls_read(env, TLS_ACTIVE_CAMERA);
                        let axis: u8 = tls_read(env, TLS_AXIS);
                        let result = (|| -> Result<()> {
                            let active = run.activate_camera(ctx,local.ptr())?;
                            log_once("patch-camera", ||format!("water patch camera source={source:#x} mode={} T/P={:?} K={} planes={planes:x?} reads={reads:x?}",active.mode,active.tp,active.k));
                            let frame = run.recording.context("missing water patch generation frame")?;
                            if cull {
                                return super::water_patch_cull::record(&mem,env.image,env.tls,ctx,receiver,view,planes,source,frame);
                            }
                            let (binds, ring) = services(ctx).context("water patch viewport services")?;
                            let id = mem.u16_at(mem.global(0x0C03_6A9E))?;
                            let checkpoint = binds.tables.gfx.checkpoint(&[(SlotClass::C0,id)])?;
                            super::water_patch_viewport::publish(&mem,local.ptr(),&mut binds.tables,&mut ring.ring)?;
                            let prepared = super::water_patch_generation::prepare(&mem,env.image,ctx,receiver,view,planes,source,frame);
                            let (binds, _) = services(ctx).context("water patch viewport restore")?;
                            binds.tables.gfx.restore(&checkpoint)?;
                            prepared
                        })();
                        // Never let the TLS active-camera cell outlive this copy,
                        // including when a native binding or publication fails.
                        tls_write(env,TLS_ACTIVE_CAMERA,saved);
                        tls_write(env,TLS_AXIS,axis);
                        let restored = if saved!=0 {run.activate_camera(ctx,saved).map(|_|())}else{Ok(())};
                        result?;
                        restored?;
                        let id=mem.u16_at(mem.global(0x0B3D_39C2))?;
                        if id!=0 {
                            let (binds,_)=services(ctx).context("patch constant release")?;
                            binds.tables.bind(sv_prim::bind_tables::Route::GraphicsOnly,SlotClass::C3,id,sv_prim::bind_tables::Bound::Null)?;
                        }
                    }
                    super::water_scene_targets::prepare(&mem, env.image, ctx)
                        .with_context(|| format!("post-cull targets for {patches}"))?;
                    let table = mem.global_ptr(0x0BF6_3EE0)?;
                    let callback = mem.u64_at(table + 0x88)? as usize;
                    if callback != mem.global(0x062D_9FD0) {
                        bail!("water scene needs native draw at 065143DD slot88={callback:#x}");
                    }
                    let extra = mem.u8_at(mem.global(0x0BF5_F4DF))?;
                    super::water_raster_inputs::publish(&mem,env.image,env.tls,ctx,receiver)?;
                    if mem.u32_at(receiver+0x4c)? != 0 {
                        super::water_raster::prepare(&mem,env.image,receiver,ctx,run.recording.context("water raster frame")?)?;
                    }
                    // 062DA4A8..062DA4E7 selects this span independently of the primary count.
                    if let Some((first, count)) = super::water_raster_inputs::secondary_span(&mem, receiver, extra)? {
                        ctx.sync_deferred();
                        let sv_frame::frame_graph::JobServices { binds, declare, .. } = &mut ctx.services;
                        let binds = binds.as_deref_mut().and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
                            .context("water secondary tables")?;
                        let accesses = declare.as_deref_mut().context("water secondary declarations")?;
                        super::water_patch_inputs::publish_rotating(&mem, env.tls, receiver, &mut binds.tables,
                            |key, span, kind| accesses.declare_title(0, key, span, kind))?;
                        super::water_raster::prepare_secondary(&mem, env.image, receiver, ctx,
                            run.recording.context("water secondary frame")?, first, count)?;
                    }
                    let (binds,_) = services(ctx).context("water scene cleanup")?;
                    super::water_raster_inputs::finish(&mem,&mut binds.tables)?;
                    log_once("water-raster-finished", || format!("water scene returned through 06514466 patches={count} extra={extra}"));
                }
                // 0369EA3D/5E. The next plan row selects range 66.
                if run.recording.is_some() {
                    ctx.select_range(65)?;
                }
            }
            T0Op::ActivateViewport => {
                use super::{water_patch_camera, water_viewport};
                let mut mem = crate::native_geometry::title_mem::ImageMemory::live()?;
                let view = water_viewport::prepare(&mut mem, env, ctx)?;
                let saved: usize = tls_read(env, TLS_ACTIVE_CAMERA);
                let axis: u8 = tls_read(env, TLS_AXIS);
                let mut camera = water_patch_camera::viewport(&mem, view)?;
                let active = camera.ptr();
                let result = run.activate_camera(ctx, active)
                    .and_then(|_| water_viewport::execute(&mem, env, ctx, view, active, run.recording.context("viewport frame")?));
                // Restore TLS before any fallible publication or scratch drop.
                tls_write(env, TLS_ACTIVE_CAMERA, saved);
                tls_write(env, TLS_AXIS, axis);
                let restored = if saved != 0 { run.activate_camera(ctx, saved).map(|_| ()) } else { Ok(()) };
                if let Some((binds, _)) = services(ctx) {
                    water_viewport::flush(env, &mut binds.tables);
                }
                result?;
                restored?;
                water_viewport::finish(&mem, view, ctx)?;
            }
        }
        Ok(())
    }
}
