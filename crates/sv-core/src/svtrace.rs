//! SkylineVice side of the svtrace ground-truth tracer (docs/howto/kyty-trace.md,
//! "Arena emitter").
//!
//! Native owners record `native.draw`, `native.clear`, `native.dispatch`,
//! `native.present` (and `native.skip` when an owner declines and replays
//! stock) in the same JSONL envelope the Kyty core writes, so
//! `tools/kyty/trace/svtrace_diff.py` can align them with a stock capture by
//! engine site.
//!
//! The capture window belongs to the Kyty side. Under the KytyPS5 host the
//! events go through the host's C ABI (`sv_trace_*`, resolved at runtime from
//! the emulator executable); both writers then share one `seq` and cut at the
//! same flips. Without that ABI the emitter is off, unless
//! `KYTY_SVTRACE_STANDALONE=1` selects the file backend (same directory
//! layout and `KYTY_SVTRACE*` variables as the Kyty core; also used by tests).
//!
//! Cost when off: [`on`] is one relaxed atomic load; [`emit`] does not call
//! its closure, allocate or format. The active flag is refreshed at
//! [`on_flip`], which the present owner calls once per title flip.
//!
//! ```ignore
//! sv_core::svtrace::emit("native.draw", |e| {
//!     e.site(sv_core::sym!("SubmitRetailUiIndexedBatch") as u64)
//!         .owner("ui.indexed")
//!         .u("count", 4341)
//!         .target(token as u64, vk_format, 3840, 2160);
//! });
//! ```

use std::ffi::{c_char, c_void};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Channel mask the arena asks the host about. The core's C ABI treats 0 as
/// "any capture active"; native events follow every capture window.
pub const CHANNEL_NATIVE: u32 = 0;
/// Host ABI version this backend speaks (`sv_trace_abi_version`).
pub const HOST_ABI: u32 = 1;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static FLIPS: AtomicU64 = AtomicU64::new(0);
static BACKEND: OnceLock<Option<Box<dyn Backend>>> = OnceLock::new();

/// Writer behind the emitter.
pub trait Backend: Send + Sync {
    /// A capture is in progress and the native channel is selected.
    fn capture_active(&self) -> bool;
    /// Commit one event. `fields` are JSON object members without braces or a
    /// leading comma (`"site":{..},"count":3`). Returns the event `seq`, 0 when dropped.
    fn emit(&self, kind: &str, fields: &str) -> u64;
    /// One title flip presented by the arena.
    fn on_flip(&self, _flip: u64) {}
    /// Directory of the capture in progress.
    fn capture_dir(&self) -> Option<PathBuf> {
        None
    }
}

/// True while a capture is recording native events. One relaxed load.
#[inline(always)]
pub fn on() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Build and commit one event when a capture is active; returns its `seq` (0 when off).
#[inline(always)]
pub fn emit(kind: &str, build: impl FnOnce(&mut Event)) -> u64 {
    if !on() {
        return 0;
    }
    emit_active(kind, build)
}

#[cold]
#[inline(never)]
fn emit_active(kind: &str, build: impl FnOnce(&mut Event)) -> u64 {
    let Some(backend) = backend() else {
        return 0;
    };
    let mut event = Event::new();
    build(&mut event);
    backend.emit(kind, &event.fields)
}

/// Called by the arena's present owner once per presented title flip:
/// forwards the flip to the backend (capture window control) and refreshes
/// the active flag. The first call selects the backend.
pub fn on_flip() -> u64 {
    let flip = FLIPS.fetch_add(1, Ordering::Relaxed) + 1;
    match backend() {
        Some(b) => {
            b.on_flip(flip);
            ACTIVE.store(b.capture_active(), Ordering::Relaxed);
        }
        None => ACTIVE.store(false, Ordering::Relaxed),
    }
    flip
}

/// Re-read the capture state without a flip (e.g. before the first present).
pub fn refresh() {
    let active = backend().is_some_and(|b| b.capture_active());
    ACTIVE.store(active, Ordering::Relaxed);
}

/// Number of flips seen by [`on_flip`].
pub fn flips() -> u64 {
    FLIPS.load(Ordering::Relaxed)
}

/// Directory of the capture in progress, if any.
pub fn capture_dir() -> Option<PathBuf> {
    backend().and_then(|b| b.capture_dir())
}

/// Install a backend before first use (tests, embedders). False when one is already selected.
pub fn install(backend: Box<dyn Backend>) -> bool {
    let mut slot = Some(backend);
    BACKEND.get_or_init(|| slot.take());
    let installed = slot.is_none();
    refresh();
    installed
}

fn backend() -> Option<&'static dyn Backend> {
    BACKEND.get_or_init(select_backend).as_deref()
}

fn select_backend() -> Option<Box<dyn Backend>> {
    if let Some(host) = HostBackend::resolve() {
        return host.enabled().then(|| Box::new(host) as Box<dyn Backend>);
    }
    let standalone = std::env::var_os("KYTY_SVTRACE_STANDALONE").is_some_and(|v| v == "1");
    if standalone {
        return FileBackend::from_env().map(|b| Box::new(b) as Box<dyn Backend>);
    }
    None
}

// ---------------------------------------------------------------- event builder

/// JSON members of one event (the envelope is added by the backend).
#[derive(Default)]
pub struct Event {
    fields: String,
}

impl Event {
    fn new() -> Self {
        Self { fields: String::with_capacity(256) }
    }

    /// Members written so far (tests, custom backends).
    pub fn fields(&self) -> &str {
        &self.fields
    }

    fn key(&mut self, key: &str) -> &mut String {
        if !self.fields.is_empty() {
            self.fields.push(',');
        }
        self.fields.push('"');
        escape_into(&mut self.fields, key);
        self.fields.push_str("\":");
        &mut self.fields
    }

    /// Unsigned decimal.
    pub fn u(&mut self, key: &str, v: u64) -> &mut Self {
        let _ = write!(self.key(key), "{v}");
        self
    }

    /// Signed decimal.
    pub fn i(&mut self, key: &str, v: i64) -> &mut Self {
        let _ = write!(self.key(key), "{v}");
        self
    }

    /// Hex string (lowercase, no prefix), as the Kyty core's `X`.
    pub fn x(&mut self, key: &str, v: u64) -> &mut Self {
        let _ = write!(self.key(key), "\"{v:x}\"");
        self
    }

    /// Escaped string.
    pub fn s(&mut self, key: &str, v: &str) -> &mut Self {
        let out = self.key(key);
        out.push('"');
        escape_into(out, v);
        out.push('"');
        self
    }

    pub fn f(&mut self, key: &str, v: f64) -> &mut Self {
        if v.is_finite() {
            let _ = write!(self.key(key), "{v}");
        } else {
            self.key(key).push_str("null");
        }
        self
    }

    pub fn b(&mut self, key: &str, v: bool) -> &mut Self {
        self.key(key).push_str(if v { "true" } else { "false" });
        self
    }

    /// Caller-built JSON value.
    pub fn raw(&mut self, key: &str, json: &str) -> &mut Self {
        self.key(key).push_str(json);
        self
    }

    /// Guest code address of the main image (`{"m":0,"va":"%08X"}`).
    pub fn guest(&mut self, key: &str, elf_va: u64) -> &mut Self {
        let _ = write!(self.key(key), "{{\"m\":0,\"va\":\"{elf_va:08X}\"}}");
        self
    }

    /// Engine site: ELF VA of the instruction the owner's hook is installed at.
    pub fn site(&mut self, elf_va: u64) -> &mut Self {
        self.guest("site", elf_va)
    }

    /// ELF VA of the stock call this owner replaces when the hook sits
    /// elsewhere (e.g. at the function entry); the diff matches it first.
    pub fn replaces(&mut self, elf_va: u64) -> &mut Self {
        self.guest("replaces", elf_va)
    }

    /// Guest return chain (ELF VAs, innermost first).
    pub fn chain(&mut self, elf_vas: &[u64]) -> &mut Self {
        let out = self.key("chain");
        out.push('[');
        for (i, va) in elf_vas.iter().enumerate() {
            if i != 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"m\":0,\"va\":\"{va:08X}\"}}");
        }
        out.push(']');
        self
    }

    /// Native owner name (`ui.indexed`, `toolkit.default_clear`, ...).
    pub fn owner(&mut self, name: &str) -> &mut Self {
        self.s("owner", name)
    }

    /// Frame generation of the native recording.
    pub fn generation(&mut self, generation: u64) -> &mut Self {
        self.u("gen", generation)
    }

    /// Colour target: engine identity (token/object), Vulkan format (raw), extent.
    pub fn target(&mut self, id: u64, vk_format: i32, w: u32, h: u32) -> &mut Self {
        let _ = write!(
            self.key("target"),
            "{{\"id\":\"{id:x}\",\"fmt\":{vk_format},\"w\":{w},\"h\":{h}}}"
        );
        self
    }

    /// Colour target with the engine format code (compared against stock `rt[].fmt`).
    pub fn target_engine(&mut self, id: u64, vk_format: i32, engine_format: u32, w: u32, h: u32) -> &mut Self {
        let _ = write!(
            self.key("target"),
            "{{\"id\":\"{id:x}\",\"fmt\":{vk_format},\"engine_fmt\":{engine_format},\"w\":{w},\"h\":{h}}}"
        );
        self
    }

    /// Shader identities (ids, hashes or handles; 0 omits the stage).
    pub fn shaders(&mut self, vs: u64, ps: u64) -> &mut Self {
        let out = self.key("shaders");
        out.push('{');
        let mut first = true;
        for (stage, v) in [("vs", vs), ("ps", ps)] {
            if v == 0 {
                continue;
            }
            if !first {
                out.push(',');
            }
            first = false;
            let _ = write!(out, "\"{stage}\":\"{v:x}\"");
        }
        out.push('}');
        self
    }

    /// Pipeline handle or key.
    pub fn pipeline(&mut self, handle: u64) -> &mut Self {
        self.x("pipeline", handle)
    }
}

fn escape_into(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

// ---------------------------------------------------------------- host backend

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

type VersionFn = unsafe extern "C" fn() -> u32;
type EnabledFn = unsafe extern "C" fn() -> i32;
type ActiveFn = unsafe extern "C" fn(u32) -> i32;
type EmitFn = unsafe extern "C" fn(*const c_char, *const c_char) -> u64;
type DirFn = unsafe extern "C" fn(*mut c_char, usize) -> usize;
type FlipFn = unsafe extern "C" fn(i32);

/// Host C ABI exported by the Kyty emulator executable (core worker).
struct HostBackend {
    enabled: EnabledFn,
    active: ActiveFn,
    emit: EmitFn,
    dir: Option<DirFn>,
    flip: Option<FlipFn>,
}

impl HostBackend {
    fn resolve() -> Option<Self> {
        let get = |name: &std::ffi::CStr| -> *const c_void {
            // SAFETY: GetModuleHandleW(null) is the process executable;
            // GetProcAddress tolerates an executable without exports.
            unsafe {
                let host = crate::startup_core_win32::GetModuleHandleW(std::ptr::null());
                if host.is_null() {
                    return std::ptr::null();
                }
                crate::startup_core_win32::GetProcAddress(host, name.as_ptr())
            }
        };
        let version = get(c"sv_trace_abi_version");
        // SAFETY: documented host signature.
        if !version.is_null() && unsafe { std::mem::transmute::<*const c_void, VersionFn>(version)() } != HOST_ABI {
            return None;
        }
        let (enabled, active, emit) = (
            get(c"sv_trace_enabled"),
            get(c"sv_trace_capture_active"),
            get(c"sv_trace_emit"),
        );
        if enabled.is_null() || active.is_null() || emit.is_null() {
            return None;
        }
        let (dir, flip) = (get(c"sv_trace_capture_dir"), get(c"sv_trace_on_flip"));
        // SAFETY: the host exports these symbols with the documented signatures.
        unsafe {
            Some(Self {
                enabled: std::mem::transmute::<*const c_void, EnabledFn>(enabled),
                active: std::mem::transmute::<*const c_void, ActiveFn>(active),
                emit: std::mem::transmute::<*const c_void, EmitFn>(emit),
                dir: (!dir.is_null()).then(|| std::mem::transmute::<*const c_void, DirFn>(dir)),
                flip: (!flip.is_null()).then(|| std::mem::transmute::<*const c_void, FlipFn>(flip)),
            })
        }
    }

    fn enabled(&self) -> bool {
        // SAFETY: documented host signature.
        unsafe { (self.enabled)() != 0 }
    }
}

impl Backend for HostBackend {
    fn capture_active(&self) -> bool {
        // SAFETY: documented host signature.
        unsafe { (self.active)(CHANNEL_NATIVE) != 0 }
    }

    fn emit(&self, kind: &str, fields: &str) -> u64 {
        let mut name = [0u8; 64];
        let n = kind.len().min(name.len() - 1);
        name[..n].copy_from_slice(&kind.as_bytes()[..n]);
        // The builder escapes control characters, so `fields` holds no NUL.
        let mut members = Vec::with_capacity(fields.len() + 1);
        members.extend_from_slice(fields.as_bytes());
        members.push(0);
        // SAFETY: both strings are NUL-terminated and outlive the call.
        unsafe { (self.emit)(name.as_ptr().cast(), members.as_ptr().cast()) }
    }

    fn on_flip(&self, flip: u64) {
        if let Some(f) = self.flip {
            // SAFETY: documented host signature.
            unsafe { f(flip.min(i32::MAX as u64) as i32) }
        }
    }

    fn capture_dir(&self) -> Option<PathBuf> {
        let f = self.dir?;
        let mut buf = vec![0u8; 1024];
        // SAFETY: the host writes at most `size` bytes (NUL included) and returns the length.
        let n = unsafe { f(buf.as_mut_ptr().cast(), buf.len()) };
        (n != 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf8_lossy(&buf[..n]).into_owned()))
    }
}

// ---------------------------------------------------------------- file backend

/// Standalone writer with the Kyty core's layout: `<root>/cap-<seq>-flip<n>/`
/// with `events.jsonl` and `meta.json`, capture windows from
/// `KYTY_SVTRACE_AT`/`KYTY_SVTRACE_FRAMES` and the `<root>/control` file
/// (`capture [frames]`, `stop`).
pub struct FileBackend {
    root: PathBuf,
    state: Mutex<FileState>,
    active: AtomicBool,
}

struct FileState {
    seq: u64,
    capture_seq: u32,
    frames_default: u32,
    frames_left: u32,
    pending: u32,
    capture_at: Vec<u64>,
    writer: Option<BufWriter<File>>,
    dir: Option<PathBuf>,
    start: Instant,
}

impl FileBackend {
    pub fn new(root: impl Into<PathBuf>, frames: u32, capture_at: Vec<u64>) -> Self {
        let root = root.into();
        let _ = fs::create_dir_all(&root);
        Self {
            root,
            state: Mutex::new(FileState {
                seq: 0,
                capture_seq: 0,
                frames_default: frames.max(1),
                frames_left: 0,
                pending: 0,
                capture_at,
                writer: None,
                dir: None,
                start: Instant::now(),
            }),
            active: AtomicBool::new(false),
        }
    }

    pub fn from_env() -> Option<Self> {
        let root = std::env::var_os("KYTY_SVTRACE").filter(|v| !v.is_empty())?;
        let channels = std::env::var("KYTY_SVTRACE_CHANNELS").unwrap_or_default();
        if !channels.is_empty() && !channels.split(',').any(|c| c.trim() == "native") {
            // An explicit channel list must name `native`.
            return None;
        }
        let frames = std::env::var("KYTY_SVTRACE_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
        let at = std::env::var("KYTY_SVTRACE_AT")
            .unwrap_or_default()
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        Some(Self::new(PathBuf::from(root), frames, at))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Queue a capture starting at the next flip.
    pub fn request_capture(&self, frames: u32) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.pending = if frames == 0 { s.frames_default } else { frames };
    }

    fn frame_event(s: &mut FileState, flip: u64, phase: &str) {
        s.seq += 1;
        let seq = s.seq;
        if let Some(w) = s.writer.as_mut() {
            let _ = writeln!(w, "{{\"seq\":{seq},\"k\":\"frame\",\"flip\":{flip},\"phase\":\"{phase}\"}}");
        }
    }

    fn begin(&self, s: &mut FileState, flip: u64, frames: u32) {
        s.capture_seq += 1;
        let dir = self.root.join(format!("cap-{:03}-flip{flip}", s.capture_seq));
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let Ok(file) = File::create(dir.join("events.jsonl")) else {
            return;
        };
        let _ = fs::write(
            dir.join("meta.json"),
            format!(
                "{{\"flip\":{flip},\"frames\":{frames},\"channels\":[\"native\"],\"mode\":\"arena\",\"writer\":\"sv-core svtrace\",\"modules\":[]}}\n"
            ),
        );
        s.writer = Some(BufWriter::with_capacity(1 << 20, file));
        s.dir = Some(dir);
        s.frames_left = frames;
        s.start = Instant::now();
        self.active.store(true, Ordering::Relaxed);
        Self::frame_event(s, flip, "begin");
    }

    fn end(&self, s: &mut FileState) {
        self.active.store(false, Ordering::Relaxed);
        if let Some(mut w) = s.writer.take() {
            let _ = w.flush();
        }
    }

    fn poll_control(&self, s: &mut FileState) {
        let path = self.root.join("control");
        let Ok(file) = File::open(&path) else {
            return;
        };
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("capture") {
                let n = rest.trim().parse().unwrap_or(0);
                s.pending = if n == 0 { s.frames_default } else { n };
            } else if line.starts_with("stop") {
                self.end(s);
            }
        }
        let _ = fs::remove_file(path);
    }
}

impl Backend for FileBackend {
    fn capture_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    fn emit(&self, kind: &str, fields: &str) -> u64 {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.writer.is_none() {
            return 0;
        }
        s.seq += 1;
        let seq = s.seq;
        let t = s.start.elapsed().as_nanos();
        // SAFETY: plain Win32 query.
        let tid = unsafe { GetCurrentThreadId() };
        let mut kind_escaped = String::with_capacity(kind.len());
        escape_into(&mut kind_escaped, kind);
        let sep = if fields.is_empty() { "" } else { "," };
        let w = s.writer.as_mut().expect("writer checked above");
        let _ = writeln!(w, "{{\"seq\":{seq},\"t\":{t},\"tid\":{tid},\"k\":\"{kind_escaped}\"{sep}{fields}}}");
        seq
    }

    fn on_flip(&self, flip: u64) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.writer.is_some() {
            Self::frame_event(&mut s, flip, "end");
            s.frames_left = s.frames_left.saturating_sub(1);
            if s.frames_left == 0 {
                self.end(&mut s);
            } else if let Some(w) = s.writer.as_mut() {
                let _ = w.flush();
            }
        }
        self.poll_control(&mut s);
        if s.capture_at.contains(&flip) {
            s.pending = s.frames_default;
        }
        if s.writer.is_none() && s.pending > 0 {
            let frames = std::mem::take(&mut s.pending);
            self.begin(&mut s, flip, frames);
        }
    }

    fn capture_dir(&self) -> Option<PathBuf> {
        self.state.lock().ok()?.dir.clone()
    }
}

impl Drop for FileBackend {
    fn drop(&mut self) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.end(&mut s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serializes the tests that touch the process-wide emitter state.
    static GLOBAL: Mutex<()> = Mutex::new(());

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sv-svtrace-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn builder_writes_the_shared_schema() {
        let mut e = Event::new();
        e.site(0x1A21276)
            .replaces(0x22EE37D)
            .owner("ui.\"indexed\"")
            .u("count", 4341)
            .i("delta", -2)
            .x("cb", 0x104c420324)
            .b("indexed", true)
            .f("depth", 1.0)
            .chain(&[0x1A2127B, 0x51544F])
            .target_engine(0x1055c20000, 37, 10, 3840, 2160)
            .shaders(0x1059c04200, 0)
            .pipeline(0xabc)
            .generation(7);
        assert_eq!(
            e.fields(),
            concat!(
                r#""site":{"m":0,"va":"01A21276"},"replaces":{"m":0,"va":"022EE37D"},"owner":"ui.\"indexed\"","#,
                r#""count":4341,"delta":-2,"cb":"104c420324","indexed":true,"depth":1,"#,
                r#""chain":[{"m":0,"va":"01A2127B"},{"m":0,"va":"0051544F"}],"#,
                r#""target":{"id":"1055c20000","fmt":37,"engine_fmt":10,"w":3840,"h":2160},"#,
                r#""shaders":{"vs":"1059c04200"},"pipeline":"abc","gen":7"#
            )
        );
    }

    #[test]
    fn off_path_skips_the_closure() {
        let _g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        // No backend selected in tests unless installed: the closure must not run.
        if on() {
            return; // another test installed a capturing backend
        }
        let mut ran = false;
        assert_eq!(emit("native.draw", |_| ran = true), 0);
        assert!(!ran);
    }

    #[test]
    fn file_backend_layout_and_window() {
        let root = scratch("file");
        let b = FileBackend::new(&root, 2, vec![3]);
        assert!(!b.capture_active());
        assert_eq!(b.emit("native.draw", ""), 0, "dropped outside a capture");
        b.on_flip(1);
        b.on_flip(2);
        assert!(!b.capture_active());
        b.on_flip(3); // KYTY_SVTRACE_AT=3 opens cap-001-flip3
        assert!(b.capture_active());
        let mut e = Event::new();
        e.site(0x113D213).owner("ui.composite").u("count", 3);
        assert!(b.emit("native.draw", e.fields()) > 0);
        b.on_flip(4);
        b.emit("native.present", r#""site":{"m":0,"va":"01A1E599"}"#);
        b.on_flip(5); // second frame ends the capture
        assert!(!b.capture_active());
        fs::write(root.join("control"), "capture 1\n").unwrap();
        b.on_flip(6);
        assert!(b.capture_active());
        b.on_flip(7);
        assert!(!b.capture_active());

        let cap = root.join("cap-001-flip3");
        let text = fs::read_to_string(cap.join("events.jsonl")).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 5, "{text}");
        assert!(lines[0].contains(r#""k":"frame","flip":3,"phase":"begin""#));
        assert!(lines[1].starts_with(r#"{"seq":2,"t":"#));
        assert!(lines[1].contains(r#""k":"native.draw","site":{"m":0,"va":"0113D213"},"owner":"ui.composite","count":3}"#));
        assert!(lines[2].contains(r#""flip":4,"phase":"end""#));
        assert!(lines[3].contains(r#""k":"native.present""#));
        assert!(lines[4].contains(r#""flip":5,"phase":"end""#));
        assert!(fs::read_to_string(cap.join("meta.json")).unwrap().contains(r#""flip":3"#));
        assert!(root.join("cap-002-flip6").join("events.jsonl").is_file());
        assert!(!root.join("control").exists());
        drop(b);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_emitter_through_installed_backend() {
        let _g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        let root = scratch("global");
        let backend = FileBackend::new(&root, 1, vec![]);
        backend.request_capture(1);
        if !install(Box::new(backend)) {
            return; // the process already selected a backend
        }
        assert!(!on(), "capture opens at the next flip");
        let flip = on_flip();
        assert!(on());
        assert!(emit("native.clear", |e| {
            e.site(0x22EDE80).owner("toolkit.default_clear").generation(flip);
        }) > 0);
        assert!(capture_dir().is_some_and(|d| d.ends_with(format!("cap-001-flip{flip}"))));
        on_flip();
        assert!(!on());
        let text = fs::read_to_string(root.join(format!("cap-001-flip{flip}")).join("events.jsonl")).unwrap();
        assert!(text.contains(r#""k":"native.clear","site":{"m":0,"va":"022EDE80"}"#), "{text}");
        let _ = fs::remove_dir_all(&root);
    }
}
