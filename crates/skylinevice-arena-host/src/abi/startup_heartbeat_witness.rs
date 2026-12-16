//! Frame-end heartbeat witness for the title's own hang watchdog.
//!
//! The title watchdog thread (`0847C190`, started by `04495D20` from the title
//! init `041987F0`, entered through the generic thread trampoline `0847C630`)
//! sleeps one second per iteration and compares `RetailFrameEndGlobalClockSample`
//! (`0E0E75D0`). With the pause count `PumpWatchdogPauseGuard` (`0E0E75CC`)
//! at zero and the suspend byte `0E0E75C8` clear, 30 consecutive unchanged
//! samples execute the deliberate `mov dword [0], 0` at `0847C55A`. A nonzero
//! pause count switches it to the per-thread 300 s table at `0AAF0A00`.
//! Writers of `0E0E75D0`: `FinishRetailFrameEnd` (`01A1D802`, `01A1DA08`; the
//! native finish facades replay both), the blocking streaming drain
//! `DrainRetailStreamingCompletions` (`021D15D1/168E/17E8/197F`) and the
//! watchdog's own resets (`0847C30D/324/486/49F`).
//!
//! Boot r64-195618 died on that crash with the native frame-end publishing
//! normally: the stale sample was the epoch-82 frame-end tick, and epoch 83
//! began about 45 s later. The frame producer itself stopped, so publishing
//! the clock without a frame would only hide the stall. This witness names
//! the stall instead: once the clock has not advanced for the configured time
//! (well inside the 30 s window) it logs the last native frame end and writes
//! one minidump with every thread stack, so one boot identifies the wait.
//!
//! Off unless `SKYLINEVICE_HEARTBEAT_WITNESS` is set (seconds, default 12).
//! Set `SKYLINEVICE_HEARTBEAT_DUMP=0` to skip in-process minidumps when
//! suspended workers may hold heap locks. Stall reports and the optional pause
//! bracket keep their existing timing.
//! `SKYLINEVICE_HEARTBEAT_DUMP_DIR` selects the dump directory (default: the
//! working directory). `SKYLINEVICE_HEARTBEAT_PAUSE=1` additionally holds the
//! engine's own pause bracket (`lock inc/dec [0E0E75CC]`, as its effect and
//! geometry initializers do) until the clock moves again, bounded by
//! `PAUSE_LIMIT`; the per-thread 300 s check stays armed. Diagnostic use only.
//! The witness runs on its own thread; the frame path publishes only counters.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// PE RVAs (ELF VA + 0x10000).
static CLOCK_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailFrameEndGlobalClockSample") + 0x10000);
static PAUSE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PumpWatchdogPauseGuard") + 0x10000);
static SUSPEND_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("HeartbeatWitnessSuspendRva") + 0x10000);
static STOP_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("HeartbeatWitnessStopRva") + 0x10000);

const POLL: Duration = Duration::from_millis(250);
const DEFAULT_THRESHOLD: Duration = Duration::from_secs(12);
const PAUSE_LIMIT: Duration = Duration::from_secs(120);
const REPORT_EVERY: Duration = Duration::from_secs(5);

static STARTED: OnceLock<()> = OnceLock::new();
static WORLD: OnceLock<WorldProgress> = OnceLock::new();

/// Last epoch to reach each CPU boundary. These are independent observations,
/// not a GPU completion guarantee. A zero indicates no observation.
#[derive(Default, Debug)]
pub(crate) struct WorldProgress {
    pub begin: AtomicU64,
    pub timing_done: AtomicU64,
    pub submit_enter: AtomicU64,
    pub submit_return: AtomicU64,
    pub receipt: AtomicU64,
    pub pacing_done: AtomicU64,
    pub advanced: AtomicU64,
    pub tail_enter: AtomicU64,
    pub tail_ok: AtomicU64,
}

pub(crate) fn mark(epoch: u64, field: fn(&WorldProgress) -> &AtomicU64) {
    if let Some(progress) = WORLD.get() {
        field(progress).store(epoch, Ordering::Relaxed);
    }
}
static LAST_EPOCH: AtomicU64 = AtomicU64::new(0);
static LAST_THREAD: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Config {
    threshold: Duration,
    pause: bool,
    dump: bool,
}

fn parse_config(witness: Option<&str>, pause: Option<&str>, dump: Option<&str>) -> Option<Config> {
    let witness = witness?.trim();
    let threshold = match witness {
        "" | "1" | "on" => DEFAULT_THRESHOLD,
        "0" | "off" => return None,
        seconds => Duration::from_secs(seconds.parse::<u64>().ok().filter(|s| (1..30).contains(s))?),
    };
    let pause = matches!(pause.map(str::trim), Some("1" | "on"));
    let dump = dump.map(str::trim) != Some("0");
    Some(Config { threshold, pause, dump })
}

/// Record a native frame-end publication. Starts the witness on first use when
/// enabled. `image` is the retail PE base; `epoch` is the frame being finished.
pub(crate) fn note_frame_end(image: *mut u8, epoch: u64) {
    LAST_EPOCH.store(epoch, Ordering::Relaxed);
    LAST_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
    if STARTED.get().is_some() || image.is_null() {
        return;
    }
    let _ = STARTED.get_or_init(|| {
        let config = parse_config(
            std::env::var("SKYLINEVICE_HEARTBEAT_WITNESS").ok().as_deref(),
            std::env::var("SKYLINEVICE_HEARTBEAT_PAUSE").ok().as_deref(),
            std::env::var("SKYLINEVICE_HEARTBEAT_DUMP").ok().as_deref(),
        );
        if let Some(config) = config {
            WORLD.get_or_init(WorldProgress::default);
            let image = image as usize;
            let spawned = std::thread::Builder::new()
                .name("sv-heartbeat".into())
                .spawn(move || watch(image, config));
            match spawned {
                Ok(_) => eprintln!(
                    "SkylineVice heartbeat witness armed: threshold {} s, pause {}",
                    config.threshold.as_secs(),
                    config.pause
                ),
                Err(error) => eprintln!("SkylineVice heartbeat witness failed to start: {error}"),
            }
        }
    });
}

/// Pure stall bookkeeping, separated from the guest reads for tests.
#[derive(Debug)]
struct Tracker {
    clock: u64,
    since: Instant,
    reported: Option<Instant>,
    dumped: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Moving,
    Quiet,
    Report { stalled: Duration, first: bool },
}

impl Tracker {
    fn new(clock: u64, now: Instant) -> Self {
        Self { clock, since: now, reported: None, dumped: false }
    }

    fn step(&mut self, clock: u64, armed: bool, threshold: Duration, now: Instant) -> Step {
        if clock != self.clock || !armed {
            self.clock = clock;
            self.since = now;
            self.reported = None;
            self.dumped = false;
            return Step::Moving;
        }
        let stalled = now.saturating_duration_since(self.since);
        if stalled < threshold {
            return Step::Quiet;
        }
        let due = self.reported.is_none_or(|last| now.saturating_duration_since(last) >= REPORT_EVERY);
        if !due {
            return Step::Quiet;
        }
        let first = self.reported.is_none();
        self.reported = Some(now);
        Step::Report { stalled, first }
    }
}

fn watch(image: usize, config: Config) {
    let clock = || unsafe { ((image + (*CLOCK_RVA)) as *const u64).read_volatile() };
    let byte = |rva: usize| unsafe { ((image + rva) as *const u8).read_volatile() };
    // SAFETY: the pause count is the engine's own `lock inc/dec` dword.
    let pause = unsafe { &*((image + (*PAUSE_RVA)) as *const AtomicI32) };
    let mut tracker = Tracker::new(clock(), Instant::now());
    let mut held: Option<Instant> = None;
    loop {
        std::thread::sleep(POLL);
        if byte((*STOP_RVA)) != 0 {
            break;
        }
        let now = Instant::now();
        let value = clock();
        // The title watchdog counts only with no pause and no suspend.
        let armed = held.is_some() || (pause.load(Ordering::Acquire) == 0 && byte((*SUSPEND_RVA)) == 0);
        match tracker.step(value, armed, config.threshold, now) {
            Step::Moving | Step::Quiet => {}
            Step::Report { stalled, first } => {
                eprintln!(
                    "SkylineVice heartbeat witness: frame-end clock {value:#x} unchanged for {} s; last native frame end epoch {} on thread {}, pause count {}",
                    stalled.as_secs(),
                    LAST_EPOCH.load(Ordering::Relaxed),
                    LAST_THREAD.load(Ordering::Relaxed),
                    pause.load(Ordering::Relaxed)
                );
                // Never wait on a renderer lock or issue a driver call here.
                if let Some(progress) = WORLD.get() {
                    eprintln!("SkylineVice heartbeat witness: CPU epochs {progress:?}");
                }
                eprintln!("SkylineVice heartbeat witness: commands {}", sv_frame::startup_frame_commands::heartbeat_snapshot());
                eprintln!("SkylineVice heartbeat witness: ledger {}", sv_frame::startup_frame_completion::heartbeat_snapshot());
                if config.dump && first && !tracker.dumped {
                    tracker.dumped = true;
                    match write_dump() {
                        Ok(path) => eprintln!("SkylineVice heartbeat witness: wrote all-thread minidump {path}"),
                        Err(error) => eprintln!("SkylineVice heartbeat witness: minidump failed: {error}"),
                    }
                }
                // One bounded bracket per stall: after PAUSE_LIMIT the title's
                // own 30 s count resumes and a real hang still ends the boot.
                if config.pause && first {
                    pause.fetch_add(1, Ordering::AcqRel);
                    held = Some(now);
                    eprintln!("SkylineVice heartbeat witness: holding the engine pause bracket until the clock moves");
                }
            }
        }
        // `reported` is cleared exactly when the clock moved (Step::Moving).
        if let Some(since) = held
            && (tracker.reported.is_none() || now.saturating_duration_since(since) >= PAUSE_LIMIT)
        {
            pause.fetch_sub(1, Ordering::AcqRel);
            held = None;
            eprintln!(
                "SkylineVice heartbeat witness: released the engine pause bracket after {} s",
                now.saturating_duration_since(since).as_secs()
            );
        }
    }
    if held.is_some() {
        pause.fetch_sub(1, Ordering::AcqRel);
    }
}

fn write_dump() -> Result<String, String> {
    use std::os::windows::ffi::OsStrExt;
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::var_os("SKYLINEVICE_HEARTBEAT_DUMP_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let pid = std::process::id();
    let path = dir.join(format!(
        "skylinevice-heartbeat-{pid}-{}.dmp",
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: plain Win32 calls on a NUL-terminated path; the handle is closed below.
    unsafe {
        let file = CreateFileW(wide.as_ptr(), GENERIC_WRITE, 0, std::ptr::null(), CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, 0);
        if file == INVALID_HANDLE_VALUE {
            return Err(format!("cannot create {}", path.display()));
        }
        let ok = MiniDumpWriteDump(
            CURRENT_PROCESS,
            pid,
            file,
            MINIDUMP_NORMAL | MINIDUMP_WITH_THREAD_INFO | MINIDUMP_WITH_UNLOADED_MODULES,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        );
        CloseHandle(file);
        if ok == 0 {
            return Err(format!("MiniDumpWriteDump failed for {}", path.display()));
        }
    }
    Ok(path.display().to_string())
}

/// Win32 handles as `isize`, matching the crate's other kernel32 declarations.
type Handle = isize;
const GENERIC_WRITE: u32 = 0x4000_0000;
const CREATE_ALWAYS: u32 = 2;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const INVALID_HANDLE_VALUE: Handle = -1;
/// The `GetCurrentProcess()` pseudo handle; the crate already declares that
/// import with two different signatures, so it is not redeclared here.
const CURRENT_PROCESS: Handle = -1;
const MINIDUMP_NORMAL: u32 = 0;
const MINIDUMP_WITH_UNLOADED_MODULES: u32 = 0x20;
const MINIDUMP_WITH_THREAD_INFO: u32 = 0x1000;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn CloseHandle(handle: Handle) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *const core::ffi::c_void,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
}

#[link(name = "dbghelp")]
unsafe extern "system" {
    fn MiniDumpWriteDump(
        process: Handle,
        pid: u32,
        file: Handle,
        kind: u32,
        exception: *const core::ffi::c_void,
        user_stream: *const core::ffi::c_void,
        callback: *const core::ffi::c_void,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_is_off_unless_requested() {
        assert_eq!(parse_config(None, Some("1"), None), None);
        assert_eq!(parse_config(Some("0"), None, None), None);
        assert_eq!(
            parse_config(Some("1"), None, None),
            Some(Config { threshold: DEFAULT_THRESHOLD, pause: false, dump: true })
        );
        assert_eq!(
            parse_config(Some("8"), Some("1"), None),
            Some(Config { threshold: Duration::from_secs(8), pause: true, dump: true })
        );
        // Thresholds at or past the title's 30 s window would report too late.
        assert_eq!(parse_config(Some("30"), None, None), None);
        assert_eq!(parse_config(Some("x"), None, None), None);
    }

    #[test]
    fn dump_zero_only_disables_minidumps() {
        let config = |dump| parse_config(Some("8"), Some("1"), dump).unwrap();
        let default = config(None);
        assert_eq!(config(Some("1")), default);
        assert_eq!(config(Some("")), default);
        assert_eq!(config(Some("0")), Config { dump: false, ..default });
        assert_eq!(config(Some(" 0 ")), config(Some("0")));
        assert_eq!(parse_config(None, None, Some("1")), None);
    }

    #[test]
    fn tracker_reports_once_per_window_and_rearms_on_change() {
        let t0 = Instant::now();
        let threshold = Duration::from_secs(12);
        let mut tracker = Tracker::new(7, t0);
        assert_eq!(tracker.step(7, true, threshold, t0 + Duration::from_secs(11)), Step::Quiet);
        assert_eq!(
            tracker.step(7, true, threshold, t0 + Duration::from_secs(12)),
            Step::Report { stalled: Duration::from_secs(12), first: true }
        );
        assert_eq!(tracker.step(7, true, threshold, t0 + Duration::from_secs(14)), Step::Quiet);
        assert_eq!(
            tracker.step(7, true, threshold, t0 + Duration::from_secs(17)),
            Step::Report { stalled: Duration::from_secs(17), first: false }
        );
        // A new frame-end sample re-arms the window.
        assert_eq!(tracker.step(8, true, threshold, t0 + Duration::from_secs(18)), Step::Moving);
        assert_eq!(tracker.step(8, true, threshold, t0 + Duration::from_secs(29)), Step::Quiet);
        // The engine pause or suspend disarms the title count; so does the witness.
        assert_eq!(tracker.step(8, false, threshold, t0 + Duration::from_secs(40)), Step::Moving);
        assert_eq!(tracker.step(8, true, threshold, t0 + Duration::from_secs(45)), Step::Quiet);
    }
}
