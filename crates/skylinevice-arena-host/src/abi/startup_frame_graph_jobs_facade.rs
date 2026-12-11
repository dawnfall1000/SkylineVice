//! Render-job consumer cut (spec S5 D1/D4): exports for
//! `tools/title-startup/installers/frame/attach_ps5_frame_graph_jobs.py`.
//!
//! `SKYLINEVICE_NATIVE_JOBS=1` arms the dispatcher. Default off: the thunk at
//! 08BD23B0 tests `skylinevice_native_jobs_enabled` and replays the stock
//! `call [r12+8]`, and the fan-out test at 08BD1BD3 runs stock.
//!
//! Status protocol of `skylinevice_dispatch_render_job`: 0 replays the stock
//! body, 1 = handled (native owner ran, or unowned body skipped): the thunk
//! replays the profiler weak hook 08BD23BF and `mov r15,r13`, skips the context
//! span close 08BD23CE..08BD24E2 and resumes the stock bookkeeping at 08BD24E9
//! (TLS clears, freelist return); 2 stops at the focused UD2 after the named
//! log line. The context restarts at 08BD1F48 / 08BD270F are skipped while armed.
//!
//! Recording scope (t_44dcb2dd, contract null-ctx-constants-and-release.md section 1): a native
//! job's body and its deferred drain run inside an owner scope (`Producer::Job`, bind owner = the
//! job context's `JobServices`); an armed stock-replayed body (status 0 on an armed consumer) is
//! bracketed by the `stock_body` thunk through `skylinevice_stock_job_scope_enter` / `_exit`
//! (`Producer::StockJob`, bind owner = the worker's active frame: the facade's `JobServices` have
//! ended by then). Unarmed and observe replays advertise no recorder. The frame generation binds
//! lazily at the first consumer that records; no frame is begun for a refusal or a CPU-only body.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex};

use sv_frame::frame_graph::jobs::layout;
use sv_frame::frame_graph::{
    EngineGlobals, JobCtx, JobDispatcher, JobKey, JobRecord, JobRef, JobRegistry, JobServices, RangeRecorder,
    native_jobs_enabled,
};

use crate::native_mainview::services::{ArenaDeclare, ContextServices, FrameSegments, JobEnv, with_job_env};
use sv_frame::recording_scope::{self as recording_scope, BindOwner, Domain, Producer, ScopeRequest, ScopeToken, with_native_recording};

thread_local! {
    /// Scopes the `stock_body` bracket opened on this worker (LIFO; a stock body never pops a job).
    static STOCK_JOB_SCOPES: std::cell::RefCell<Vec<ScopeToken>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `stock_body` bracket entry (08BD23B0 thunk, armed consumer, status 0): open the recording scope
/// of the stock-replayed job body `call [r12+8]` (original 08BD23BA). Returns 1 when a scope was
/// opened, 0 when none is advertised (consumer disarmed/observe, no image or record).
///
/// # Safety
/// `image` is the mapped title image; `record` the popped 48-byte job record (`r12`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_stock_job_scope_enter(image: *const u8, record: *const JobRecord) -> u32 {
    if skylinevice_native_jobs_enabled.load(Ordering::Acquire) & 1 == 0 || image.is_null() || record.is_null() {
        return 0;
    }
    let record = unsafe { record.read_unaligned() };
    let Ok(job) = JobRef::from_record(&record, image as usize) else {
        eprintln!("SkylineVice frame graph: stock job scope for a body outside the image ({:#x})", record.function);
        return 0;
    };
    let token = recording_scope::enter(ScopeRequest {
        image: image as usize,
        frame: None,
        domain: Domain::Unspecified,
        bind_owner: BindOwner::ActiveFrame,
        producer: Producer::StockJob { fn_va: job.fn_va, serial: job.serial },
    });
    STOCK_JOB_SCOPES.with_borrow_mut(|scopes| scopes.push(token));
    1
}

/// `stock_body` bracket exit, right after the stock body returned: close the scope the paired
/// entry opened (its close resets the scope's compute item and bind tables). Returns 1 when one
/// was closed.
///
/// # Safety
/// Called by the 08BD23B0 thunk only, after `skylinevice_stock_job_scope_enter`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_stock_job_scope_exit(_image: *const u8) -> u32 {
    let Some(token) = STOCK_JOB_SCOPES.with_borrow_mut(Vec::pop) else { return 0 };
    if let Err(error) = recording_scope::exit(token) {
        eprintln!("SkylineVice frame graph: stock job scope: {error:#}");
    }
    1
}

/// 1 while native jobs are armed; read by both thunks through the IAT.
#[unsafe(no_mangle)]
pub static skylinevice_native_jobs_enabled: AtomicU8 = AtomicU8::new(0);

#[used]
#[unsafe(link_section = ".CRT$XCU")]
static ARM: extern "C" fn() = arm;

/// Bit 0: native dispatch (owners run, unowned bodies skipped, fan-out inline).
/// Bit 1: observe (every job body runs stock; type/fn/order are logged).
const OBSERVE: u8 = 2;

extern "C" fn arm() {
    let value = std::env::var("SKYLINEVICE_NATIVE_JOBS").ok();
    if value.as_deref().map(str::trim) == Some("observe") {
        skylinevice_native_jobs_enabled.store(OBSERVE, Ordering::Release);
        eprintln!("SkylineVice frame graph: SKYLINEVICE_NATIVE_JOBS=observe, job bodies run stock and are logged");
    } else if native_jobs_enabled(value.as_deref()) {
        skylinevice_native_jobs_enabled.store(1, Ordering::Release);
        eprintln!(
            "SkylineVice frame graph: SKYLINEVICE_NATIVE_JOBS=1, render-job bodies go through the native dispatcher \
             (unowned bodies are skipped; Subrender fan-out off)"
        );
    }
}

struct Consumer {
    dispatcher: JobDispatcher,
    /// Per-drain-batch range bookkeeping. Segments are the regular frame recording's primary
    /// command buffer (r372: begun early by the first job, adopted by the regular begin), so the
    /// recorder keeps the S5 3.4 phase-1 order check; submission order is recording order.
    ranges: RangeRecorder<ash::vk::CommandBuffer>,
    seq: u32,
    /// S3 bind tables + constant ring per job context key (`thread_context_id`).
    services: HashMap<u32, ContextServices>,
}

/// Live registry: the r372 MainView owner (0369E590) with the pass modules' passes.
static CONSUMER: LazyLock<Mutex<Consumer>> = LazyLock::new(|| {
    let mut registry = JobRegistry::new();
    if let Err(error) = crate::native_mainview::install(&mut registry) {
        eprintln!("SkylineVice frame graph: native MainView owner not registered: {error:#}");
    }
    // r393: job 36 (RenderPhaseType36_PreBuildDrawListJob 02BB3B70) -> native decoration owner.
    let (fn_va, owner) = crate::startup_decoration_scene_lists::job::owner();
    if let Err(error) = registry.register(fn_va, owner) {
        eprintln!("SkylineVice frame graph: decoration job owner {fn_va:#010x} not registered: {error:#}");
    }
    for (fn_va, owner) in crate::native_geometry::native_jobs() {
        if let Err(error) = registry.register(fn_va, owner) {
            eprintln!("SkylineVice frame graph: geometry job owner {fn_va:#010x} not registered: {error:#}");
        }
    }
    Mutex::new(Consumer {
        dispatcher: JobDispatcher::new(registry),
        ranges: RangeRecorder::new(),
        seq: 0,
        services: HashMap::new(),
    })
});

fn print(lines: Vec<String>) {
    for line in lines {
        eprintln!("SkylineVice frame graph: {line}");
    }
}

/// Owner registration for later pass waves (before the first job is popped).
#[allow(dead_code)]
pub(crate) fn register_job_owner(
    fn_va: u32,
    owner: std::sync::Arc<dyn sv_frame::frame_graph::NativeJob>,
) -> anyhow::Result<()> {
    let mut consumer = CONSUMER.lock().map_err(|_| anyhow::anyhow!("render-job consumer poisoned"))?;
    consumer.dispatcher.registry_mut().register(fn_va, owner)
}

/// Replaces `mov rdi,[r12+10h]; mov esi,[r12+18h]; call [r12+8]` at 08BD23B0
/// in `FrameMarkerWorkerThreadEntry` when native jobs are armed.
///
/// # Safety
/// `image` is the mapped title image; `record` is the popped 48-byte job record
/// (`r12`), owned by the consumer until its stock completion tail.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_render_job(image: *const u8, record: *const JobRecord) -> u32 {
    let mode = skylinevice_native_jobs_enabled.load(Ordering::Acquire);
    if mode == 0 {
        return 0;
    }
    if mode == OBSERVE {
        if !record.is_null() {
            unsafe { observe(image, record.read_unaligned()) };
        }
        return 0;
    }
    if image.is_null() || record.is_null() {
        eprintln!("SkylineVice frame graph: render-job dispatch without image or record");
        return 2;
    }
    let record = unsafe { record.read_unaligned() };
    let job = match JobRef::from_record(&record, image as usize) {
        Ok(job) => job,
        Err(error) => {
            eprintln!("SkylineVice frame graph: {error:#} (type {})", record.job_type);
            return 2;
        }
    };
    let gates = unsafe { EngineGlobals::sample_image(image) };
    let queue = unsafe {
        image
            .add(layout::QUEUE_CELL_VA as usize + sv_frame::frame_graph::gates::PE_BIAS)
            .cast::<*const u8>()
            .read_unaligned()
    };
    let Ok(mut guard) = CONSUMER.lock() else {
        eprintln!("SkylineVice frame graph: render-job consumer poisoned");
        return 2;
    };
    let consumer = &mut *guard;
    let key = JobKey { seq: consumer.seq, job_type: job.job_type };
    consumer.seq = consumer.seq.wrapping_add(1);
    // Job context services (S5 D5): S3 tables + ring per job context key, S1 declare, and the
    // frame recording as segment source.
    let context_key = sv_frame::renderer_context::thread_context_id();
    if !consumer.services.contains_key(&context_key) {
        // RendererPostDeviceFlag 0E7BBB11 == 1: the mode-zero compute companion exists.
        let companion = gates.byte(0x0E7B_BB11).is_ok_and(|flag| flag == 1);
        match ContextServices::create(companion) {
            Ok(created) => {
                consumer.services.insert(context_key, created);
            }
            Err(error) => eprintln!("SkylineVice frame graph: job context {context_key} has no S3 services: {error:#}"),
        }
    }
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image as usize) };
    let env = JobEnv { image: image as usize, tls };
    crate::native_geometry::title_mem::set_guest_tls(tls);
    crate::native_lighting::bind_title_image(image as usize);
    let mut declare = ArenaDeclare { image: image as usize };
    let mut segments = FrameSegments { image: image as usize, frame: None };
    let (outcome, violations) = with_job_env(env, || {
        let (binds, constants) = match consumer.services.get_mut(&context_key) {
            Some(services) => (
                Some(&mut services.binds as &mut dyn sv_frame::frame_graph::BindTablesHandle),
                Some(&mut services.ring as &mut dyn sv_frame::frame_graph::ConstantRing),
            ),
            None => (None, None),
        };
        let services = JobServices { declare: Some(&mut declare), binds, constants };
        let mut ctx = JobCtx::new(job, key, &gates, &mut consumer.ranges)
            .with_segments(&mut segments)
            .with_services(services);
        // Stock worker context reset before every job (08BD2200..08BD2368).
        ctx.reset_for_job();
        let request = ScopeRequest {
            image: image as usize,
            frame: None,
            domain: Domain::Unspecified,
            bind_owner: BindOwner::JobServices { context_key },
            producer: Producer::Job { fn_va: job.fn_va, serial: job.serial },
        };
        let outcome = with_native_recording(request, || {
            let outcome = consumer.dispatcher.dispatch(&mut ctx);
            // The deferred drain is part of the job's recording scope.
            ctx.end_job();
            outcome
        });
        (outcome, (ctx.take_violations(), ctx.take_deferred_errors()))
    });
    let (violations, deferred_errors) = violations;
    for error in deferred_errors {
        eprintln!("SkylineVice frame graph: deferred job op of a title function (r415 entry cut) failed: {error}");
    }
    for violation in violations {
        eprintln!(
            "SkylineVice frame graph: command range order violation: type {} range {} after range {}",
            violation.job_type, violation.range, violation.previous
        );
    }
    // The pop at 08BD1B58 already decremented the count: 0 = ring drained.
    let drained = !queue.is_null() && unsafe { queue.add(layout::COUNT).cast::<u32>().read_volatile() } == 0;
    if drained {
        consumer.dispatcher.note_drained();
        consumer.ranges.reset();
        consumer.seq = 0;
    }
    print(consumer.dispatcher.take_log());
    outcome.status()
}

struct Observed {
    seen: std::collections::HashSet<(u32, u64)>,
    batch: Vec<String>,
    batches: u32,
}

static OBSERVED: LazyLock<Mutex<Observed>> =
    LazyLock::new(|| Mutex::new(Observed { seen: Default::default(), batch: Vec::new(), batches: 0 }));

/// Observe mode: log each new (type, body) once, and the (type, body) order of the first 12
/// drain batches, then let the stock body run.
unsafe fn observe(image: *const u8, record: JobRecord) {
    let base = image as u64;
    let body = record.function.wrapping_sub(base).wrapping_sub(sv_frame::frame_graph::gates::PE_BIAS as u64);
    let Ok(mut o) = OBSERVED.lock() else { return };
    if o.seen.insert((record.job_type, body)) {
        eprintln!(
            "SkylineVice frame graph observe: new job type {} body ELF {body:#010x} arg {:#x}",
            record.job_type, record.argument
        );
    }
    if o.batches < 12 {
        let item = format!("{}:{body:08X}", record.job_type);
        o.batch.push(item);
        let queue = unsafe {
            image
                .add(layout::QUEUE_CELL_VA as usize + sv_frame::frame_graph::gates::PE_BIAS)
                .cast::<*const u8>()
                .read_unaligned()
        };
        let drained = !queue.is_null() && unsafe { queue.add(layout::COUNT).cast::<u32>().read_volatile() } == 0;
        if drained {
            let n = o.batches;
            let line = o.batch.join(" ");
            eprintln!("SkylineVice frame graph observe: batch {n}: {line}");
            o.batch.clear();
            o.batches += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_job_scope_is_advertised_only_while_armed() {
        std::thread::spawn(|| {
            let record = JobRecord::default();
            // Disarmed: no recorder advertised, exit is a no-op.
            assert_eq!(unsafe { skylinevice_stock_job_scope_enter(0x1000 as *const u8, &record) }, 0);
            assert!(recording_scope::current_native_recording().is_none());
            assert_eq!(unsafe { skylinevice_stock_job_scope_exit(std::ptr::null()) }, 0);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn disarmed_dispatch_replays_stock() {
        assert_eq!(skylinevice_native_jobs_enabled.load(Ordering::Acquire), 0);
        let record = JobRecord::default();
        assert_eq!(unsafe { skylinevice_dispatch_render_job(std::ptr::null(), &record) }, 0);
    }
}
