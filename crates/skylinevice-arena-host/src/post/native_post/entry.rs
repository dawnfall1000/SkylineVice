//! Entry cut of `RenderFrameWithTemporalReconstruction` 03837D00 (S5 FD-POST):
//! export for `tools/title-startup/installers/post/attach_ps5_native_post.py`.
//!
//! `skylinevice_native_post_frame(image, view, return_address)` status:
//! 0 replays the stock body (default, and every caller the owner does not
//! claim), 1 = the native post owner served the call (the thunk returns to
//! the caller; 03837D00 returns void), 2 = named refusal (focused UD2).
//!
//! `SKYLINEVICE_NATIVE_POST`:
//! - unset / `0`: stock, nothing evaluated;
//! - `observe`: stock body runs; the owner logs, once per distinct
//!   (caller, view, gate vector, predicted mode), which PO passes its gates
//!   would run and the temporal mode it would record. Read-only: no title
//!   writes, no title calls;
//! - `1`: the main-view call from the regular callback (view -1, return
//!   address 0113D6E6) and the job-30 call (`RecordRetailOrderedUiCompositePass_Phase30Job`
//!   `02DA50E4`, return address 02DA50E9, view `*(u32*)(phase+8)`) and the job-15 call
//!   (`RunRetailSecondaryTemporalReconstruction` `011F5D78`, return address 011F5D7D, view
//!   `*(u32*)(a1+8)`) run the native chain (unclaimed callers replay stock). When job 30 or job 15
//!   is native (`job30.rs`, `job15.rs`) it calls [`run_native_post_call`] directly and this thunk
//!   is not reached from its return address.
//!
//! W0 (U3, director decision): inside job 30 (and, AN, job 15) a `RefuseOutput` pass is an
//! omission by name of the whole chain (the job and the frame continue, nothing is counted as
//! recorded) until the output recorders (W5/W7) exist; the regular-callback call keeps the named
//! refusal (status 2).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex};

use sv_frame::frame_graph::gates::PE_BIAS;
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, JobKey, JobRef, RangeRecorder};

use super::chain::{FrameRecord, OutputRefusal, PostChain, PostRunReport};
use super::table::{PASSES, segments};
use super::temporal::{self, TemporalTitle};

pub(crate) const RENDER_FRAME_WITH_TEMPORAL_RECONSTRUCTION: u32 = 0x03837D00;

/// Return addresses of the three callers [R ELF].
pub(crate) const CALLER_REGULAR: u32 = 0x0113D6E6; // RenderRetailRegularCallback @0113D6E1
pub(crate) const CALLER_SECONDARY: u32 = 0x011F5D7D; // RunRetailSecondaryTemporalReconstruction @011F5D78
pub(crate) const CALLER_UI_COMPOSITE: u32 = 0x02DA50E9; // RecordRetailOrderedUiCompositePass_Phase30Job @02DA50E4

pub(crate) const MODE_STOCK: u8 = 0;
pub(crate) const MODE_NATIVE: u8 = 1;
pub(crate) const MODE_OBSERVE: u8 = 2;

pub(crate) fn parse_mode(value: Option<&str>) -> u8 {
    match value.map(str::trim) {
        Some("1") => MODE_NATIVE,
        Some("observe") => MODE_OBSERVE,
        _ => MODE_STOCK,
    }
}

/// Which calls the native owner claims: the main view (-1) of the regular callback, the job-30
/// call whose view argument is `*(u32*)(phase+8)` (U3 section 2), and the job-15 call whose view
/// argument is `*(u32*)(a1+8)` (AN). The job claims are by their argument, not by a value check:
/// whatever view the phase carries is the record's view.
pub(crate) fn claims(view: i32, caller: u32) -> bool {
    (view == -1 && caller == CALLER_REGULAR) || world_frame_job(caller)
}

/// The world-frame job callers (job 30 and job 15): a refusing output pass omits their chain by
/// name, and their last native write onto the selected output is the world frame's terminal
/// write (the later one wins; `hand_off_world_output_write` tracks the superseded write).
pub(crate) fn world_frame_job(caller: u32) -> bool {
    caller == CALLER_UI_COMPOSITE || caller == CALLER_SECONDARY
}

pub(crate) fn caller_name(caller: u32) -> &'static str {
    match caller {
        CALLER_REGULAR => "RenderRetailRegularCallback",
        CALLER_SECONDARY => "RunRetailSecondaryTemporalReconstruction",
        CALLER_UI_COMPOSITE => "RecordRetailOrderedUiCompositePass_Phase30Job",
        _ => "unknown caller",
    }
}

static MODE: AtomicU8 = AtomicU8::new(MODE_STOCK);

/// The armed `SKYLINEVICE_NATIVE_POST` mode (job 30 follows it for its 02DA50E4 call).
pub(crate) fn mode() -> u8 {
    MODE.load(Ordering::Acquire)
}

#[used]
#[unsafe(link_section = ".CRT$XCU")]
static ARM: extern "C" fn() = arm;

extern "C" fn arm() {
    let mode = parse_mode(std::env::var("SKYLINEVICE_NATIVE_POST").ok().as_deref());
    MODE.store(mode, Ordering::Release);
    match mode {
        MODE_NATIVE => eprintln!(
            "SkylineVice native post: SKYLINEVICE_NATIVE_POST=1, RenderFrameWithTemporalReconstruction 03837D00 \
             (view -1 from the regular callback, job 30's call from 02DA50E9 and job 15's from 011F5D7D) runs \
             the native PO-01..PO-28 chain; other callers replay stock"
        ),
        MODE_OBSERVE => eprintln!(
            "SkylineVice native post: SKYLINEVICE_NATIVE_POST=observe, 03837D00 runs stock; gates and temporal mode are logged"
        ),
        _ => {}
    }
}

/// Live title memory and the stock CPU helpers the chain calls.
pub(crate) struct LiveTitle {
    image: *const u8,
}

impl LiveTitle {
    pub(crate) fn new(image: *const u8) -> Self {
        Self { image }
    }
}

/// `QueryTemporalReconstructionCapabilityFlags` 02AFC290 and its prologue [R ELF].
const QUERY_CAPABILITY_FLAGS: u32 = 0x02AFC290;
const QUERY_PROLOGUE: [u8; 7] = [0x55, 0x48, 0x89, 0xE5, 0x41, 0x56, 0x53];
/// `g_hasTrinityModeInitializationGuard` and the PLT stubs the inline copies call [R ELF 03841ACF..03841AF8].
const TRINITY_GUARD: u32 = 0x0E0E7658;
const PLT_CXA_GUARD_ACQUIRE: u32 = 0x08F66530;
const PLT_CXA_GUARD_RELEASE: u32 = 0x08F66540;
const PLT_HAS_TRINITY_MODE: u32 = 0x08F67550;

impl LiveTitle {
    fn at(&self, va: u32) -> *mut u8 {
        self.image.wrapping_add(va as usize + PE_BIAS).cast_mut()
    }
}

impl TemporalTitle for LiveTitle {
    fn scene_inputs(&self, seq: u16, frame: &mut super::frame_contract::PostFrame) {
        super::scene_seed::publish(self.image as usize, seq, frame);
    }

    fn byte(&self, va: u32) -> u8 {
        // SAFETY: title data cell inside the mapped image.
        unsafe { self.at(va).read_volatile() }
    }

    fn dword(&self, va: u32) -> u32 {
        // SAFETY: as above.
        unsafe { self.at(va).cast::<u32>().read_unaligned() }
    }

    fn write_dword(&mut self, va: u32, value: u32) {
        // SAFETY: as above; the stock copy stores the same cell.
        unsafe { self.at(va).cast::<u32>().write_unaligned(value) }
    }

    fn query_capability_flags(&mut self) -> u32 {
        let entry = self.at(QUERY_CAPABILITY_FLAGS);
        // SAFETY: reads the verified title prologue, then calls the stock CPU
        // function (SysV, no arguments, returns the flag word).
        unsafe {
            if std::slice::from_raw_parts(entry, QUERY_PROLOGUE.len()) != QUERY_PROLOGUE {
                eprintln!("SkylineVice native post: unexpected prologue at 02AFC290; capability flags left 0");
                return 0;
            }
            let query = std::mem::transmute::<*mut u8, unsafe extern "sysv64" fn() -> u32>(entry);
            query()
        }
    }

    fn ensure_has_trinity_mode(&mut self) {
        if self.byte(TRINITY_GUARD) != 0 {
            return;
        }
        let guard = self.at(TRINITY_GUARD);
        // SAFETY: the same PLT stubs and guard protocol as the inline copy
        // (03841ACF..03841AF8): acquire, store `sceKernelHasTrinityMode() != 0`
        // into E0E7650, release.
        unsafe {
            let acquire =
                std::mem::transmute::<*mut u8, unsafe extern "sysv64" fn(*mut u8) -> i32>(self.at(PLT_CXA_GUARD_ACQUIRE));
            let release =
                std::mem::transmute::<*mut u8, unsafe extern "sysv64" fn(*mut u8)>(self.at(PLT_CXA_GUARD_RELEASE));
            let has_trinity =
                std::mem::transmute::<*mut u8, unsafe extern "sysv64" fn() -> i32>(self.at(PLT_HAS_TRINITY_MODE));
            if acquire(guard) != 0 {
                self.at(temporal::CELL_HAS_TRINITY).write_volatile(u8::from(has_trinity() != 0));
                release(guard);
            }
        }
    }
}

static OBSERVED: LazyLock<Mutex<BTreeSet<(u32, i32, Vec<bool>, Option<u32>)>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));

/// The run/skip vector of the PO list for a snapshot (code order of first segments).
pub(crate) fn gate_vector(globals: &EngineGlobals) -> Vec<bool> {
    PASSES.iter().map(|def| def.gate(globals) == Gate::Run).collect()
}

pub(crate) fn observe(image: *const u8, view: i32, caller: u32) {
    // SAFETY: `image` is the mapped title image; every gate cell is in its data.
    let globals = unsafe { EngineGlobals::sample_image(image) };
    let title = LiveTitle { image };
    let mode = temporal::predict(|va| title.byte(va), |va| title.dword(va));
    let gates = gate_vector(&globals);
    let key = (caller, view, gates.clone(), mode);
    if !OBSERVED.lock().is_ok_and(|mut seen| seen.insert(key)) {
        return;
    }
    let run: Vec<&str> = PASSES.iter().zip(&gates).filter(|(_, run)| **run).map(|(def, _)| def.id).collect();
    let skip: Vec<&str> = PASSES.iter().zip(&gates).filter(|(_, run)| !**run).map(|(def, _)| def.id).collect();
    eprintln!(
        "SkylineVice native post observe: caller {} ({caller:08X}) view {view}: gates run [{}] skip [{}]; \
         temporal mode {} -> native {}",
        caller_name(caller),
        run.join(" "),
        skip.join(" "),
        mode.map_or("unresolved".into(), |m| m.to_string()),
        mode.map_or("unresolved".into(), |m| temporal::force_taa2(m).to_string()),
    );
}

static UNCLAIMED: Mutex<BTreeSet<(u32, i32)>> = Mutex::new(BTreeSet::new());

/// Replaces the 03837D00 prologue when the installer is present.
///
/// # Safety
/// `image` is the mapped title image; `view` is the stock `edi` argument;
/// `return_address` is the caller's return address (absolute).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_post_frame(image: *const u8, view: i32, return_address: u64) -> u32 {
    let mode = MODE.load(Ordering::Acquire);
    if mode == MODE_STOCK || image.is_null() {
        return 0;
    }
    let caller = (return_address as usize)
        .checked_sub(image as usize + PE_BIAS)
        .and_then(|va| u32::try_from(va).ok())
        .unwrap_or(0);
    if mode == MODE_OBSERVE {
        observe(image, view, caller);
        return 0;
    }
    if !claims(view, caller) {
        if UNCLAIMED.lock().is_ok_and(|mut seen| seen.insert((caller, view))) {
            eprintln!(
                "SkylineVice native post: 03837D00 from {} ({caller:08X}) view {view} is not claimed by the native \
                 post owner (it owns view -1 of the regular callback and the job-30 and job-15 calls); stock replays",
                caller_name(caller)
            );
        }
        return 0;
    }
    // SAFETY: as above.
    let globals = unsafe { EngineGlobals::sample_image(image) };
    let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
    let job = JobRef {
        fn_va: RENDER_FRAME_WITH_TEMPORAL_RECONSTRUCTION,
        job_type: 0,
        argument: view as i64 as u64,
        flags: 0,
        serial: 0,
    };
    let result = {
        let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 0 }, &globals, &mut ranges);
        let result = run_native_post_call(image, view, caller, &mut ctx, false);
        ctx.end_job();
        result
    };
    match result {
        Ok(_) => 1,
        Err(error) => {
            match error.downcast_ref::<OutputRefusal>() {
                Some(refusal) => eprintln!("SkylineVice native post refusal: {refusal}"),
                None => eprintln!("SkylineVice native post: native post chain failed: {error:#}"),
            }
            2
        }
    }
}

/// Result of one claimed native 03837D00 call.
#[derive(Debug)]
pub(crate) enum PostCall {
    /// The chain ran; `report.recorded` names the passes a recorder recorded.
    Ran(PostRunReport),
    /// Job 30 / job 15 only: an output pass without a recorder; the whole chain is omitted by name.
    Omitted(OutputRefusal),
}

static OMITTED: Mutex<BTreeSet<(u32, &'static str)>> = Mutex::new(BTreeSet::new());

/// One claimed 03837D00 call: lease the post frame record (selected output = the active
/// recording's primary lease), run the chain on `ctx` (`in_job`: as a child of the running job's
/// scope), then hand the last native write onto the selected output to the frame's
/// terminal-write owner (job 30 or job 15 in a world frame: `record_world_terminal_write`).
pub(crate) fn run_native_post_call(
    image: *const u8,
    view: i32,
    caller: u32,
    ctx: &mut JobCtx<'_>,
    in_job: bool,
) -> anyhow::Result<PostCall> {
    let mut record: FrameRecord = super::output_select::frame_record(view, None);
    let mut title = LiveTitle::new(image);
    let result = if in_job {
        PostChain::run_in_job(view, &mut record, ctx, &mut title)
    } else {
        PostChain::run(image as usize, view, &mut record, ctx, &mut title)
    };
    let call = match result {
        Ok(report) => PostCall::Ran(report),
        Err(error) if world_frame_job(caller) && error.downcast_ref::<OutputRefusal>().is_some() => {
            let refusal = error.downcast::<OutputRefusal>().expect("checked above");
            if OMITTED.lock().is_ok_and(|mut seen| seen.insert((caller, refusal.pass))) {
                eprintln!(
                    "SkylineVice native post: {} ({caller:08X}) view {view}: RenderFrameWithTemporalReconstruction \
                     03837D00 omitted by name (logged once per caller and first refusing pass, not recorded): {refusal}",
                    caller_name(caller)
                );
            }
            PostCall::Omitted(refusal)
        }
        Err(error) => return Err(error),
    };
    if let Ok(frame) = &mut record {
        let (last, superseded) = frame.take_output_writes();
        if let Some(write) = last {
            anyhow::ensure!(
                world_frame_job(caller),
                "native post wrote the selected output from {} ({caller:08X}); only job 30 and job 15 hand a \
                 terminal write to the world frame (the regular frame composites through startup_composition)",
                caller_name(caller)
            );
            crate::startup_output::startup_regular_finish::world_frame_end::hand_off_world_output_write(
                caller_name(caller), write, superseded,
            )?;
        }
    }
    Ok(call)
}

/// Segment count, for the installer/handoff self-check.
#[allow(dead_code)]
pub(crate) fn segment_count() -> usize {
    segments().len()
}
