//! `JobServices` of the native render-job dispatcher (S5 D5), per job context key.
//!
//! - **Segments**: the frame's primary recording (`StartupFirstFrame::commands`, the regular frame
//!   owner). Render jobs drain on the renderer worker *before* its scheduler callback runs
//!   `RunInitialFrameSetup` (08BD10E0: ring drain to the null marker, then `call [worker+0xC0]`
//!   at 08BD1925 [R `q_08BD10E0.txt` 1896-1925]), so the first segment begins the regular
//!   recording early (`startup_output::begin_job_frame_recording`) and the regular begin adopts
//!   it. Every segment of the frame is that one command buffer: recording order is submission
//!   order (S5 3.4 phase 1); the range recorder keeps the order check and its violation log.
//! - **S1 declare**: `sv_prim::startup_resource_access::declare_engine` on the active recording.
//! - **S3 BindTables + constant ring**: owned here per `ContextKey::native(thread_context_id())`;
//!   the ring retires a recording's pages once its frame generation retired.
//! - **Job environment**: thread-local `(image, tls)` for passes that call title-memory or
//!   recording helpers (`job_env()`, `with_job_recording()`).

use std::any::Any;
use std::cell::Cell;
use std::collections::VecDeque;

use anyhow::{Context as _, Result};
use ash::vk;
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::{BindTablesHandle, ConstantRing, JobKey, RangeId, ResourceDeclare, SegmentSource};
use sv_prim::bind_tables::{BindTables, FrameRing, RingLimits, VkRingMemory};
use sv_prim::startup_resource_access::{Sink, declare_engine};

use super::camera::CameraPublisher;

/// Mapped title image and guest TLS base (`fs:0`) of the job being dispatched.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JobEnv {
    pub image: usize,
    pub tls: usize,
}

thread_local! {
    static ENV: Cell<Option<JobEnv>> = const { Cell::new(None) };
}

/// Restores `ENV` and `JOB_TABLES` when a `with_job_env` scope ends (also on unwind).
///
/// The tables pointer names a `HashMap` value owned by the consumer's services map, which may
/// rehash on insertion between jobs. It is therefore valid only until the enclosing env exits:
/// it is cleared on entry and exit, and restored only for a nested live outer env.
struct JobScope {
    previous_env: Option<JobEnv>,
    previous_tables: *const BindTables,
}

impl JobScope {
    fn enter(env: JobEnv) -> Self {
        let previous_env = ENV.replace(Some(env));
        let previous_tables = JOB_TABLES.replace(std::ptr::null());
        Self { previous_env, previous_tables }
    }
}

impl Drop for JobScope {
    fn drop(&mut self) {
        ENV.set(self.previous_env);
        // Only an outer scope that is still live keeps its tables; otherwise clear.
        let tables = if self.previous_env.is_some() { self.previous_tables } else { std::ptr::null() };
        JOB_TABLES.set(tables);
    }
}

/// Sets the job environment for the duration of `work` (the dispatcher's job call). The job
/// tables are cleared on entry (a job without `reset_for_job` sees none) and on exit.
pub fn with_job_env<R>(env: JobEnv, work: impl FnOnce() -> R) -> R {
    let _scope = JobScope::enter(env);
    work()
}

/// The environment of the job running on this thread (for B2/B3/B4 passes).
pub fn job_env() -> Result<JobEnv> {
    ENV.get().context("no native render job is running on this thread")
}

/// Runs `work` on the frame recording the job records into (the regular frame owner's primary).
#[track_caller]
pub fn with_job_recording(work: &mut dyn FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> Result<()> {
    let env = job_env()?;
    crate::startup_reader_chokes::with_recording(env.image, work)
}

/// Active primary opened by the JobCtx segment source; no implicit begin.
pub(crate) fn try_job_resource_access_recording(work: &mut dyn FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
    let env = job_env()?;
    crate::startup_output::try_resource_access_recording(env.image, work)
}

// ------------------------------------------------------------------------- segments

/// Segment source: the regular frame recording, begun early when the first job needs it.
pub struct FrameSegments {
    pub image: usize,
    /// The recording the job's segments went into (constant ring / camera filter key).
    pub frame: Option<FrameGeneration>,
}

impl SegmentSource<vk::CommandBuffer> for FrameSegments {
    fn open_segment(&mut self, range: RangeId, job: JobKey) -> Result<vk::CommandBuffer> {
        let recording = unsafe { crate::startup_output::begin_job_frame_recording(self.image as *mut u8) }?
            .with_context(|| {
                format!("no native frame recording is available for command range {range} (job type {}): the regular frame owner refused an early begin", job.job_type)
            })?;
        self.frame = Some(recording.key());
        Ok(recording.command_buffer())
    }
}

// ------------------------------------------------------------------------- S1 declare

/// S1 `declare()` for title-encoded declarations made by native passes.
pub struct ArenaDeclare {
    pub image: usize,
}

impl ResourceDeclare for ArenaDeclare {
    fn declare_title(&mut self, lane: u32, key: u64, range_word: u64, kind_word: u32) -> Result<()> {
        let lane = u8::try_from(lane).context("declare lane")?;
        let image = self.image;
        crate::startup_reader_chokes::with_recording(image, &mut |rec| {
            // SAFETY: `key` is the stock resource record the title passed (0023F890 a3).
            unsafe { declare_engine(image, Sink::Record(rec), lane, lane, key as usize, range_word, kind_word) }?;
            Ok(())
        })
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// ------------------------------------------------------------------------- S3 bind tables

/// The job context's S3 bind tables and its camera publisher.
pub struct ArenaBindTables {
    pub tables: BindTables,
    pub camera: CameraPublisher,
    pub(crate) classification: Option<Box<crate::native_lighting::PendingClassification>>,
}

impl ArenaBindTables {
    /// `companion` = mode-zero compute twin (`RendererPostDeviceFlag` 0E7BBB11 == 1).
    pub fn new(companion: bool) -> Self {
        Self { tables: BindTables::new(companion), camera: CameraPublisher::default(), classification: None }
    }
}

impl BindTablesHandle for ArenaBindTables {
    /// Stock per-job worker reset (08BD2200..08BD2368): every dirty bit set; native state ids
    /// are re-applied by the binder from the tables, so only the dirty mask is mirrored.
    ///
    /// te3ff (c): also names these tables as the running job's S3 tables on this thread, so the
    /// reader draw entries reached from title code inside the job see the natively published
    /// graphics entries (camera T/P/K, frame constants) ahead of the thread render state block.
    fn reset_for_job(&mut self) {
        self.classification = None;
        self.tables.mark_frame_dirty();
        self.tables.mark_worker_dirty();
        JOB_TABLES.set(&self.tables as *const BindTables);
        sv_prim::startup_reader_draws::register_job_graphics_entry(job_graphics_entry);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

thread_local! {
    /// Tables of the job whose `reset_for_job` ran inside the enclosing `with_job_env`. The
    /// pointer borrows a services-map value: valid only until that enclosing env exits.
    static JOB_TABLES: Cell<*const BindTables> = const { Cell::new(std::ptr::null()) };
}

/// The running job's S3 graphics-domain entry for `key` (te3ff (c)); `None` outside a job.
///
/// Lifetime: the dispatcher (`skylinevice_dispatch_render_job`) calls `reset_for_job` at the start
/// of every job of a context that has services, and holds the consumer lock (which owns the
/// services map) for the whole job, so the pointer names live tables whenever a job runs on this
/// thread; a context's services, once created, exist for every later job of the same thread
/// context. The reader runs synchronously inside a title call the job owner made; no owner
/// mutates the tables during that call (publications from title cuts are deferred job ops).
fn job_graphics_entry(key: crate::startup_reader_draws::SlotKey) -> Option<sv_prim::bind_tables::SlotEntry> {
    if !sv_frame::frame_graph::job_running_on_thread() {
        return None;
    }
    let tables = JOB_TABLES.get();
    if tables.is_null() {
        return None;
    }
    // SAFETY: see the lifetime note above.
    unsafe { (*tables).gfx.entry(key) }
}

// ------------------------------------------------------------------------- S3 constant ring

/// The job context's transient constant ring, retired by frame generation.
pub struct ArenaConstantRing {
    pub ring: FrameRing,
    pub(super) device: ash::Device,
    /// Recording whose pages are active, and the ring serial it will close with.
    open: Option<FrameGeneration>,
    serial: u64,
    in_flight: VecDeque<(u64, FrameGeneration)>,
}

impl ArenaConstantRing {
    pub fn create() -> Result<Self> {
        crate::vk_device::with_startup_device(|instance, physical, device| {
            // SAFETY: plain physical-device queries on the live renderer instance.
            let (memory, limits) = unsafe {
                (
                    instance.get_physical_device_memory_properties(physical),
                    instance.get_physical_device_properties(physical).limits,
                )
            };
            Ok(Self {
                ring: FrameRing::new(
                    Box::new(VkRingMemory::new(device.clone(), memory)),
                    RingLimits::from_limits(&limits),
                    sv_prim::bind_tables::ring::DEFAULT_PAGE_BYTES,
                ),
                device: device.clone(),
                open: None,
                serial: 0,
                in_flight: VecDeque::new(),
            })
        })
    }

    /// Called before a job records: closes the previous recording's pages when the frame
    /// changed and recycles pages whose recording retired (polled, never waited).
    pub fn enter_frame(&mut self, frame: FrameGeneration) {
        if self.open != Some(frame) {
            if let Some(previous) = self.open.replace(frame) {
                self.serial += 1;
                self.ring.end_frame(self.serial);
                self.in_flight.push_back((self.serial, previous));
            }
        }
        while let Some(&(serial, key)) = self.in_flight.front() {
            match crate::startup_output::frame_generation_retired(key) {
                Ok(true) => {
                    self.ring.retire(serial);
                    self.in_flight.pop_front();
                }
                Ok(false) => break,
                Err(error) => {
                    // An aborted recording never executed: its pages are reusable.
                    if format!("{error:#}").contains("aborted") {
                        self.ring.retire(serial);
                        self.in_flight.pop_front();
                    } else {
                        sv_core::startup_guard_log::observe_once("native mainview ring retire", 0, || {
                            format!("SkylineVice frame graph: constant ring retirement poll failed: {error:#}; pages stay in flight")
                        });
                        break;
                    }
                }
            }
        }
    }

    /// Non-coherent pages: flush the written ranges before the recording is submitted.
    pub fn flush(&self) -> Result<()> {
        let ranges = self.ring.flush_ranges();
        if !ranges.is_empty() {
            // SAFETY: ranges are inside live mapped pages of this device.
            unsafe { self.device.flush_mapped_memory_ranges(&ranges) }.context("flush constant ring")?;
        }
        Ok(())
    }
}

impl ConstantRing for ArenaConstantRing {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Everything one job context key owns across jobs and frames.
pub struct ContextServices {
    pub binds: ArenaBindTables,
    pub ring: ArenaConstantRing,
}

impl ContextServices {
    pub fn create(companion: bool) -> Result<Self> {
        Ok(Self { binds: ArenaBindTables::new(companion), ring: ArenaConstantRing::create()? })
    }
}

#[cfg(test)]
mod job_scope_tests {
    use super::*;

    const A: JobEnv = JobEnv { image: 1, tls: 2 };
    const B: JobEnv = JobEnv { image: 3, tls: 4 };

    #[test]
    fn tables_cleared_on_entry_and_exit() {
        let tables = BindTables::new(false);
        let p = &tables as *const BindTables;
        with_job_env(A, || {
            assert!(JOB_TABLES.get().is_null());
            JOB_TABLES.set(p);
        });
        assert!(JOB_TABLES.get().is_null());
        assert!(ENV.get().is_none());
    }

    #[test]
    fn nested_scope_restores_outer_only() {
        let tables = BindTables::new(false);
        let p = &tables as *const BindTables;
        with_job_env(A, || {
            JOB_TABLES.set(p);
            with_job_env(B, || {
                assert!(JOB_TABLES.get().is_null());
                assert_eq!(ENV.get(), Some(B));
            });
            assert_eq!(ENV.get(), Some(A));
            assert_eq!(JOB_TABLES.get(), p);
        });
        assert!(JOB_TABLES.get().is_null());
    }

    #[test]
    fn panic_restores_state() {
        let tables = BindTables::new(false);
        let p = &tables as *const BindTables;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_job_env(A, || {
                JOB_TABLES.set(p);
                panic!("job failed");
            })
        }));
        assert!(result.is_err());
        assert!(ENV.get().is_none());
        assert!(JOB_TABLES.get().is_null());
    }
}
