//! Opaque scene render jobs 69 / 70 / 71: E9 job contract and E1 list runner.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Result;
use sv_frame::frame_graph::{JobCtx, NativeJob};
use sv_frame::{renderer_context, thread_render_state};

use crate::native_mainview::camera::{self, CameraSnapshot};
use crate::native_mainview::services::{ArenaBindTables, ArenaConstantRing, JobEnv, job_env};
use crate::native_render_phase::{PhaseCells, begin_opaque_effect_phase, end_render_phase_job};
use crate::native_renderer_context::{self, CameraCells};
use crate::native_rotating_rows::skylinevice_rotating_rows_bind_1208090;

use super::list_run;
use super::title_mem::{ImageMemory, PE_BIAS, TitleMemory, tls};

const PHASE_RECORDS: u32 = 0x0D4B_61A8;
const UPDATE_BUFFER: u32 = 0x0E6B_6FE8;
const RENDER_QUEUE: u32 = 0x0E6B_70A0;
const VISIBILITY_DISABLED: usize = 0x0B3F_4EB0;
const VISIBILITY_LANE: usize = 0x0AB1_FA10;
const VISIBILITY_MODE: usize = 0x0E3D_1D30;
const DRAW_ORDINAL: usize = 0x0E3D_1D20;
const DIRTY_MASKS: usize = 0x0C03_6A00;
const BLOCK_DIRTY: usize = 0x123B0;
const WORKER_DIRTY: u64 = 1 << 40;
const TITLE_ALLOC: usize = 0x005D_0100;
const TITLE_FREE: usize = 0x003A_4CA0;
const THIRD_FINISH: usize = 0x0A3E_9CC0;

#[derive(Clone, Copy)]
struct OpaqueListJob {
    va: u32,
    ty: u32,
    lane: u32,
    offset: usize,
    marker: u32,
    before_rows: Option<usize>,
    name: &'static str,
}

const JOBS: [OpaqueListJob; 3] = [
    OpaqueListJob {
        va: 0x011F_D3C0,
        ty: 69,
        lane: 8,
        offset: 280,
        marker: 0x265B_D524,
        before_rows: None,
        name: "type 69 opaque world list",
    },
    OpaqueListJob {
        va: 0x0120_0FF0,
        ty: 70,
        lane: 4,
        offset: 320,
        marker: 0x47D2_50E2,
        before_rows: None,
        name: "type 70 opaque world list",
    },
    OpaqueListJob {
        va: 0x011F_C350,
        ty: 71,
        lane: 6,
        offset: 360,
        marker: 0x6E1D_6E96,
        before_rows: Some(0x011F_C9A0),
        name: "type 71 opaque world list",
    },
];

static OBSERVATIONS: AtomicU64 = AtomicU64::new(0);

impl OpaqueListJob {
    fn note(self, reason: &str) {
        OBSERVATIONS.fetch_add(1, Ordering::Relaxed);
        crate::native_mainview::job::log_once(format!("opaque-list-{}:{reason}", self.ty), || {
            format!("{} ({:08X}): {reason}", self.name, self.va)
        });
    }
}

pub(super) fn owners() -> impl Iterator<Item = (u32, Arc<dyn NativeJob>)> {
    JOBS.into_iter()
        .map(|job| (job.va, Arc::new(job) as Arc<dyn NativeJob>))
}

/// The two buffer banks are indexed by the signed high dword (11FD5B7/11FD5C8).
pub(super) fn list_address(mem: &dyn TitleMemory, phase: usize, list_offset: usize) -> Result<Option<usize>> {
    let buffer = mem.u32_at(mem.global(UPDATE_BUFFER) + 4)? as i32;
    let phase_id = mem.u32_at(phase + 12)?;
    if phase_id == u32::MAX {
        return Ok(None); // 011E1150: no registered phase slot.
    }
    let slot = i64::from(buffer) * 338 + 132 + 6 * i64::from(phase_id);
    let cell = mem
        .global(PHASE_RECORDS)
        .wrapping_add_signed((4 * slot) as isize);
    let record = mem.u64_at(cell)? as usize;
    Ok((record != 0).then(|| record + list_offset))
}

fn rd<T: Copy>(addr: usize) -> T {
    // SAFETY: this module uses mapped title data, current guest TLS, and the scoped engine block.
    unsafe { (addr as *const T).read_unaligned() }
}

fn wr<T: Copy>(addr: usize, value: T) {
    // SAFETY: same ownership as rd; every field is from the stock contract.
    unsafe { (addr as *mut T).write_unaligned(value) }
}

fn or<T: Copy + std::ops::BitOr<Output = T>>(addr: usize, bits: T) {
    wr(addr, rd::<T>(addr) | bits);
}

#[derive(Clone, Copy)]
struct Live {
    env: JobEnv,
    ctx: usize,
    tid: usize,
}

impl Live {
    fn at(self, va: usize) -> usize {
        self.env.image + PE_BIAS + va
    }
    fn tls(self, offset: usize) -> usize {
        self.env.tls - offset
    }
    fn selector(self) -> usize {
        rd::<u8>(self.tls(tls::STACK)) as usize
    }

    fn call(self, va: usize) {
        // SAFETY: verified no-argument SysV entry; the title thread has the state block installed.
        unsafe {
            let f: extern "sysv64" fn() = std::mem::transmute(self.at(va));
            f();
        }
    }

    fn declare(self, domain: u32, resource: usize, range: u64) {
        wr(self.ctx + 0x12124, 1u8);
        // SAFETY: 0023F890 is owned by the wave's bookkeeping cut before these jobs run.
        unsafe {
            let f: extern "sysv64" fn(usize, u32, usize, u64, u32) =
                std::mem::transmute(self.at(0x0023_F890));
            f(self.ctx, domain, resource, range, 129);
        }
    }

    fn resource_valid(self, ptr: usize) -> bool {
        ptr != 0 && rd::<u16>(ptr + 18).wrapping_sub(1) < rd::<u16>(self.at(0x0E7B_BC50))
    }

    fn dirty_constant(self, bit: u32, broadcast: usize) {
        or(self.ctx + 0x20, WORKER_DIRTY);
        let companion = rd::<usize>(self.tls(tls::COMPANION));
        if companion != 0 {
            or(companion + 0x20, WORKER_DIRTY);
        }
        let masks = self.at(DIRTY_MASKS);
        if self.selector() == 1 {
            for bank in [0, 5, 10] {
                or(masks + 4 * (self.tid + 1 + bank), bit);
            }
        } else {
            let word = rd::<u32>(self.at(broadcast));
            for i in 0..12 {
                or(masks + 4 * i, word);
            }
            for at in [0x30, 0x34, 0x38] {
                or(masks + at, bit);
            }
        }
    }

    fn set_state<T: Copy + Eq>(self, offset: usize, shadow: usize, bit: u32, value: T) {
        if rd::<T>(self.ctx + offset) != value {
            wr(self.ctx + offset, value);
            let dirty = self.ctx + BLOCK_DIRTY;
            let mask = 1u64 << bit;
            wr(
                dirty,
                (rd::<u64>(dirty) & !mask)
                    | if rd::<T>(self.ctx + shadow) != value {
                        mask
                    } else {
                        0
                    },
            );
        }
    }

    fn first_frame_scissor(self) -> bool {
        rd::<u8>(self.at(0x0BF6_DF00)) == 0 && rd::<u16>(self.at(0x0BF6_DF10)) == 511
    }
}

/// A short-lived title allocation: stock proxy slot 6 borrows `record+0x10`, never a Rust pointer.
struct TitleScratch {
    record: usize,
    free: extern "sysv64" fn(usize),
}

impl TitleScratch {
    fn allocate(live: Live, bytes: usize) -> Option<Self> {
        // SAFETY: paired engine allocator/free exports (same pair as legacy pool creation).
        unsafe {
            let alloc: extern "sysv64" fn(usize, usize) -> usize =
                std::mem::transmute(live.at(TITLE_ALLOC));
            let free = std::mem::transmute::<usize, extern "sysv64" fn(usize)>(live.at(TITLE_FREE));
            let record = alloc(bytes, 16);
            (record != 0).then(|| Self { record, free })
        }
    }
}

impl Drop for TitleScratch {
    fn drop(&mut self) {
        (self.free)(self.record);
    }
}

fn mark_native_frame(job: OpaqueListJob, jc: &mut JobCtx<'_>) {
    jc.sync_deferred();
    if let Some(binds) = jc
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
    {
        binds.tables.mark_frame_dirty(); // Native 01202760 owner used by MainView.
    } else {
        job.note("01202760: no native bind tables for frame-constant invalidation");
    }
}

/// The same camera activation / T,P,K publisher as the MainView recovery of 011E6BB0.
fn bind_default_state(live: Live, job: OpaqueListJob, jc: &mut JobCtx<'_>, camera: usize) {
    // 011E6BB0: TLS camera and axis, followed by the CPU K update even without GPU services.
    wr(live.tls(32), camera);
    // SAFETY: this is the title's embedded camera row (011E1A13..1A1D).
    let snapshot = unsafe { CameraSnapshot::read(camera as *const u8) };
    wr(live.tls(2624), snapshot.axis());
    let cells = CameraCells::from_image(live.env.image);
    let k = unsafe { native_renderer_context::update_camera_constant_binding(&cells, camera) };
    mark_native_frame(job, jc);
    let publish = || -> Result<()> {
        let recording =
            unsafe { crate::startup_output::begin_job_frame_recording(live.env.image as *mut u8) }?;
        let Some(recording) = recording else {
            job.note("011E6BB0: no native recording for T/P/K publication");
            return Ok(());
        };
        let (Some(binds), Some(ring)) = (
            jc.services
                .binds
                .as_deref_mut()
                .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>()),
            jc.services
                .constants
                .as_deref_mut()
                .and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>()),
        ) else {
            job.note("011E6BB0: no native bind/constant services for T/P/K publication");
            return Ok(());
        };
        let ids = native_renderer_context::camera_ids()?;
        let key = recording.key();
        ring.enter_frame(key);
        binds
            .camera
            .begin_frame(((key.slot() as u64) << 56) | key.generation());
        let (t, p) = camera::transform_and_projection(&snapshot);
        binds
            .camera
            .publish_tp(&mut binds.tables, &mut ring.ring, ids, &t, &p)?;
        binds
            .camera
            .publish_k(&mut binds.tables, &mut ring.ring, ids.k, &k?)?;
        ring.flush()
    };
    if let Err(error) = publish() {
        job.note(&format!(
            "011E6BB0: native camera publication failed: {error:#}"
        ));
    }
    // 011E6BB0 LABEL_99: copy the six camera words and compare against the state shadow.
    live.set_state(0x121E8, 0x12258, 27, rd::<[u32; 6]>(camera + 0x718));
}

fn begin_effect(
    live: Live,
    job: OpaqueListJob,
    jc: &mut JobCtx<'_>,
    phase: usize,
    cells: &PhaseCells,
) {
    if unsafe { begin_opaque_effect_phase(cells, live.env.tls, phase, job.ty, live.ctx) } {
        for va in [0x0BDB_0510, 0x0BDB_0518] {
            let root = rd::<usize>(live.at(va));
            if live.resource_valid(root) {
                live.declare(1, root, 0xFFFF_FFFF_FFFF);
            }
        }
    }
    // 011E1150: the console pass-change flush is not run. The native block starts at -1.
    wr(live.ctx + thread_render_state::PASS_KIND, 40i32);
    let linked = rd::<usize>(live.ctx + 73992);
    if linked != 0 {
        wr(linked + 8, 40i32);
    }
    let camera_dirty = rd::<f32>(live.at(0x0C03_21B0) + 128 * (live.tid + live.selector())) != 1.0;
    // Mirror 011E0630:104-194, normally unnecessary for the null-context owner.
    let color = rd::<u16>(live.at(0x0E76_93F0));
    if rd::<u16>(live.ctx + 74280) != color {
        wr(live.ctx + 74280, color);
        or(live.ctx + 74674, 0x20u8);
    }
    let one = rd::<u32>(live.at(0x09C7_A2DC));
    live.set_state(0x121C0, 0x12230, 26, [one; 4]);
    if rd::<u64>(live.ctx + 74256) != u64::MAX {
        wr(live.ctx + 74256, u64::MAX);
        or(live.ctx + 74674, 0x20u8);
    }
    live.set_state(74270, 74382, 20, rd::<u16>(live.at(0x0C03_6A3C)));
    live.set_state(74264, 74376, 25, 255u32);
    live.set_state(74268, 74380, 19, rd::<u8>(live.at(0x0E76_91C2)));
    // Shared 011E0630 native owner, including its zero-K publication to this job.
    unsafe {
        native_renderer_context::skylinevice_reset_camera_and_default_constant_binding(
            live.env.image,
        )
    };
    if camera_dirty {
        or(live.ctx + 0x20, WORKER_DIRTY);
    }
    wr(live.tls(4240), 1u8);

    // The camera is embedded in the passed phase; see 011E130E, 011E180C, 011E1848.
    let camera = phase + 0x7C0 + 1840 * live.tid;
    unsafe {
        let prepare: extern "sysv64" fn(usize, u32, u32) =
            std::mem::transmute(live.at(0x011E_47F0));
        prepare(camera, rd(phase + 8), 0);
    }
    let scale = rd::<f32>(live.at(0x0A91_D310));
    let weather = rd::<f32>(live.at(0x0D79_6DB0));
    let strength = rd::<f32>(live.at(0x0BF1_3AD4));
    let factor = (-weather).mul_add(strength, 1.0);
    let ambient = (if factor > 0.0 { factor } else { 0.0 }) * scale;
    let slots = live.selector();
    let pool = live.at(0x0C03_2C40);
    let lanes = if slots == 0 {
        0..5
    } else {
        live.tid + slots..live.tid + slots + 1
    };
    for i in lanes {
        wr(pool + 2044 * i + 232, ambient);
        live.dirty_constant(8, 0x09C7_D04C);
    }

    live.call(0x011E_3B20); // Stock default scene MRT, depth, viewport.
    bind_default_state(live, job, jc, camera);
    let width: i32 = rd(live.at(0x0D6F_ABB0));
    let height: i32 = rd(live.at(0x0D6F_ABB4));
    let extent = live.at(0x0C03_6140) + 288 * (live.tid + live.selector()) + 0x44;
    let (w, h) = (width as f32, height as f32);
    if rd::<f32>(extent) != w || rd::<f32>(extent + 4) != h {
        wr(extent, [w, h, 1.0 / w, 1.0 / h]);
        live.dirty_constant(0x800, 0x09C7_E33C);
    }
    live.call(0x011E_3040); // Default state IDs, tier save/set, frame float +0xC.
    // 019889D0 -> 01989525 seeds pending state before 011E1150 can
    // replace it with a job-local crop. Preserve even an empty worker crop.
    if let Some((frame, rect)) = ImageMemory::live().ok()
        .and_then(|mem| super::depth_lists::opaque_scissor(&mem))
    {
        live.set_state(0x12200, 0x12270, 28, [rect.x, rect.y, rect.width, rect.height]);
        sv_core::startup_guard_log::observe_once("opaque list inherited scissor", u64::from(job.ty), || {
            format!("job={} key={frame:?} scissor={rect:?}", job.ty)
        });
    }
    if live.first_frame_scissor() {
        if let Some(rect) = TitleScratch::allocate(live, 16) {
            // SAFETY: title-owned temporary rect; state-only stock helper and scissor setter.
            unsafe {
                let derive: extern "sysv64" fn(usize, i32, i32) =
                    std::mem::transmute(live.at(0x0472_C760));
                let apply: extern "sysv64" fn(usize, usize) =
                    std::mem::transmute(live.at(0x0642_45E0));
                derive(rect.record, width, height);
                apply(live.ctx, rect.record);
            }
        } else {
            job.note("011E1150: title allocation failed for initial scissor");
        }
    }
    // SAFETY: state-only stock camera projection/ambient finalization, same embedded camera.
    unsafe {
        let finalize: extern "sysv64" fn(usize) = std::mem::transmute(live.at(0x011D_F080));
        finalize(camera);
    }
    declare_rotating_shell(live, job);
}

fn declare_rotating_shell(live: Live, job: OpaqueListJob) {
    let shell: usize = rd(live.at(0x0B10_CAD8));
    if shell == 0 {
        job.note("011E1150: missing rotating startup slot shell");
        return;
    }
    let flags: u32 = rd(shell + 24);
    let serial_cell = if rd::<u8>(live.tls(tls::THREAD_FLAGS)) & 6 != 0 {
        rd(live.at(0x0E7C_53C8))
    } else {
        live.at(0x0E7C_53BC)
    };
    if serial_cell == 0 {
        return;
    }
    let mut serial: u32 = rd(serial_cell);
    let count = if flags & 2 != 0 { 3 } else { 2 };
    if flags & 1 != 0 {
        let stamp: u64 = rd(shell + 32);
        serial = (stamp as u32).wrapping_add(if (stamp >> 32) as u32 > serial {
            count - 1
        } else {
            0
        });
    }
    let entry = rd::<usize>(shell + 8 * (serial % count) as usize);
    if entry == 0 {
        return;
    }
    let view = rd::<usize>(entry + 40);
    if view == 0 {
        return;
    }
    let root = rd::<usize>(view + 8);
    if live.resource_valid(root) {
        let range = u64::from(rd::<u32>(view + 18)) | (u64::from(rd::<u16>(view + 22)) << 32);
        live.declare(0, root, range);
    }
}

fn run_list(live: Live, job: OpaqueListJob, phase: usize) -> Result<()> {
    let mut mem = ImageMemory::live()?;
    let Some(list) = list_address(&mem, phase, job.offset)? else {
        job.note("AF2A0: missing per-phase render-list record");
        return Ok(());
    };
    let queue = mem.global_ptr(RENDER_QUEUE)?;
    let slot = if queue == 0 {
        0
    } else {
        mem.u64_at(queue + 1312)? as usize
    };
    let index = if slot == 0 {
        job.note("AF2A0: missing render-job queue view index; using zero");
        0
    } else {
        mem.u32_at(slot + 140)?
    };
    let Some(record) = TitleScratch::allocate(live, list_run::RECORD_BYTES) else {
        job.note("AF2A0: title allocation failed for the run record");
        return Ok(());
    };
    list_run::init_record(
        &mut mem,
        record.record,
        live.at(0x0648_E750),
        rd(live.at(0x09AB_6910)),
    )?;
    list_run::run_opaque(
        &mut mem,
        live.env.tls,
        list,
        record.record,
        job.ty,
        index,
        |reason| job.note(reason),
    )
}

fn flush_frame_constants(live: Live, job: OpaqueListJob, jc: &mut JobCtx<'_>) {
    mark_native_frame(job, jc);
    // 01202760 CPU half; the two legacy command-related clears at +0x1E818/+0x1E7F8 are omitted.
    or(live.ctx + 0x20, 0x1011u16);
    for (bit, word) in [
        (8, 0x09C7_D04C),
        (0x10, 0x09C7_BC7C),
        (0x200, 0x09C7_A38C),
        (0x400, 0x09C7_C5F0),
    ] {
        live.dirty_constant(bit, word);
    }
    let count: i32 = rd(live.at(0x0E3D_1C28));
    let selector = live.selector();
    let rows = live.at(0x0E3D_1BE0);
    for i in 0..count {
        let row = rows + 24 * i as usize;
        if selector == 0 {
            for col in 0..rd::<i32>(row + 20) {
                wr(row + 4 * col as usize, -1i32);
            }
        } else {
            wr(row + 4 * (selector + live.tid), -1i32);
        }
    }
    wr(live.at(0x0E63_A7E0) + selector + live.tid, 1u8);
}

fn finish_effect(live: Live, job: OpaqueListJob, jc: &mut JobCtx<'_>, cells: &PhaseCells) {
    // 011FF744..750, 011FF885..88F and their weak-hook arms null-check fs:-1008.
    unsafe {
        let finish: extern "sysv64" fn(f32) = std::mem::transmute(live.at(0x011F_F620));
        finish(1.0);
    }
    live.set_state(74268, 74380, 19, rd::<u8>(live.at(0x0E76_91C2)));
    if rd::<u8>(live.at(VISIBILITY_DISABLED)) == 0 {
        wr(live.at(VISIBILITY_LANE) + 4 * live.tid, -1i32);
        wr(live.at(VISIBILITY_MODE) + 4 * live.tid, 0u32);
        wr(live.tls(4816), rd::<u32>(live.tls(4588)));
    }
    flush_frame_constants(live, job, jc);
    wr(live.tls(tls::MAIN_VIEW), 0u32);
    live.set_state(74270, 74382, 20, rd::<u16>(live.at(0x0C03_6A3C)));
    live.set_state(74264, 74376, 25, 255u32);
    let tier: i32 = rd(live.tls(4920));
    wr(live.ctx + 75217, 0u8);
    wr(live.ctx + 75218, if tier < 0 { 2 } else { tier as u8 });
    wr(live.tls(4920), -1i32);
    if rd::<u8>(live.ctx + 74284) == 1 {
        wr(live.ctx + 74284, 0u8);
    }
    wr(live.tls(4600), 0u32);
    wr(live.tls(32), 0usize);
    live.call(0x0120_3FF0); // State-only frame-constant tail, no incoming SIMD value read.
    if live.first_frame_scissor() {
        live.set_state(0x12200, 0x12270, 28, rd::<[u32; 4]>(live.at(0x09AB_F440)));
    }
    wr(live.tls(4240), 0u8);
    if let Err(refusal) = unsafe { end_render_phase_job(cells, live.env.tls) } {
        job.note(&format!("011F61E0: {refusal}; skipped console ring close"));
        // Preserve the phase-visible tail; don't consume another owner's console ring.
        wr(live.tls(4796), 0u8);
        wr(cells.phase_ids + 4 * live.tid, u32::MAX);
    }
    jc.sync_deferred();
}

impl NativeJob for OpaqueListJob {
    fn name(&self) -> &'static str {
        self.name
    }

    fn run(&self, jc: &mut JobCtx<'_>) -> Result<()> {
        let env = job_env()?;
        let scope =
            thread_render_state::enter(env.image, env.tls, renderer_context::thread_context_id())?;
        let phase = jc.job.argument as usize;
        if phase == 0 {
            self.note("missing title phase object");
            return Ok(());
        }
        let live = Live {
            env,
            ctx: scope.ctx(),
            tid: rd::<u8>(env.tls - tls::LANE) as usize,
        };
        let cells = PhaseCells::from_image(env.image);
        if rd::<u8>(live.at(VISIBILITY_DISABLED)) == 0 {
            wr(live.at(VISIBILITY_LANE) + 4 * live.tid, self.lane);
            wr(live.at(VISIBILITY_MODE) + 4 * live.tid, 0u32);
            wr(live.at(DRAW_ORDINAL) + 4 * live.tid, 0u32);
            wr(live.tls(4588), rd::<u32>(live.tls(4816)));
            wr(live.tls(4816), 4u32);
            self.note("011FE0F0: skipped legacy visibility texture rebind and indirect access declaration (direct mode 0)");
        }
        if rd::<usize>(live.at(THIRD_FINISH)) != 0 {
            self.note("skipped ThirdFinishWeakCell profiler hooks");
        }
        if rd::<u32>(live.at(0x0E3F_5374)) == self.marker {
            self.note("skipped console frame-progress label write");
        }
        begin_effect(live, *self, jc, phase, &cells);
        wr(live.tls(tls::MAIN_VIEW), 1u32);
        live.call(0x011F_EB10);
        wr(
            live.tls(4816),
            4u32.wrapping_sub(u32::from(rd::<u8>(live.tls(4899)))),
        );
        if let Some(helper) = self.before_rows {
            live.call(helper);
        } else {
            live.call(0x0120_0E10);
        }
        let mut unused_rax = 0u64;
        // SAFETY: this is the Rust owner itself, not the title entry which may trap on a refusal.
        unsafe {
            skylinevice_rotating_rows_bind_1208090(env.image, live.ctx, 0, 0, &mut unused_rax)
        };
        if self.before_rows.is_some() {
            live.call(0x0120_0E10);
        }
        jc.sync_deferred();
        if let Err(error) = run_list(live, *self, phase) {
            self.note(&format!(
                "AF2A0: list run failed: {error:#}; running the job tail"
            ));
        }
        finish_effect(live, *self, jc, &cells);
        drop(scope);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[test]
    fn list_address_uses_high_buffer_word_phase_stride_and_job_offset() {
        let mut m = FakeMemory::default();
        let phase = 0xAB00;
        let record = 0x10_0000;
        m.put_u32(phase + 12, 9).unwrap();
        m.put_u64(m.g(UPDATE_BUFFER), 0x0000_0001_DEAD_BEEF)
            .unwrap();
        let at = m.g(PHASE_RECORDS) + 4 * (338 + 132 + 6 * 9);
        assert_eq!(list_address(&m, phase, 280).unwrap(), None);
        m.put_u64(at, record as u64).unwrap();
        for (job, expected) in JOBS.into_iter().zip([280, 320, 360]) {
            assert_eq!(
                list_address(&m, phase, job.offset).unwrap(),
                Some(record + expected)
            );
        }
    }
}
