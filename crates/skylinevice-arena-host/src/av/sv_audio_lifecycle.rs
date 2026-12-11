//! Normal-host lifecycle and executing-base kernel hooks for the native audio owner.
//! No device teardown runs in DllMain, TLS destructors or a fatal exception handler.
use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;
use sv_audio::avplayer::{WorkerBody, WorkerHost, WorkerJoin};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}
type Spawn = unsafe extern "C" fn(extern "C" fn(*mut c_void), *mut c_void, *mut *mut c_void) -> i32;
type Join = unsafe extern "C" fn(*mut c_void) -> i32;
type Resolve = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> usize;
struct Hooks {
    spawn: Spawn,
    join: Join,
    resolve: Resolve,
}
static HOOKS: OnceLock<Hooks> = OnceLock::new();

fn symbol(name: &'static [u8]) -> Option<*mut c_void> {
    // SAFETY: null selects the executable, and every caller supplies a static NUL name.
    let p = unsafe { GetProcAddress(GetModuleHandleW(std::ptr::null()), name.as_ptr().cast()) };
    (!p.is_null()).then_some(p)
}
struct GuestWorkers;
struct GuestJoin {
    thread: *mut c_void,
    join: Join,
}
// SAFETY: the base accepts a joinable pthread handle from any host thread.
unsafe impl Send for GuestJoin {}
impl WorkerJoin for GuestJoin {
    fn join(self: Box<Self>) {
        // SAFETY: the successful spawn transfers exactly one joinable handle here.
        let rc = unsafe { (self.join)(self.thread) };
        if rc != 0 {
            eprintln!("[audio-native] guest worker join failed: {rc}");
        }
    }
}
extern "C" fn worker_entry(raw: *mut c_void) {
    // SAFETY: spawn transferred this single boxed WorkerBody on success.
    let body = unsafe { Box::from_raw(raw.cast::<WorkerBody>()) };
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).is_err() {
        eprintln!("[audio-native] media worker panicked");
    }
}
impl WorkerHost for GuestWorkers {
    fn spawn(&self, _name: &'static str, body: WorkerBody) -> Result<Box<dyn WorkerJoin>, String> {
        let h = HOOKS.get().ok_or("audio kernel hooks not initialized")?;
        let job = Box::into_raw(Box::new(body));
        let mut thread = std::ptr::null_mut();
        // SAFETY: the job stays owned here on error and is consumed by worker_entry on success.
        let rc = unsafe { (h.spawn)(worker_entry, job.cast(), &mut thread) };
        if rc != 0 {
            unsafe {
                drop(Box::from_raw(job));
            }
            return Err(format!("guest media pthread create: {rc}"));
        }
        Ok(Box::new(GuestJoin {
            thread,
            join: h.join,
        }))
    }
}
fn resolve_path(path: &str) -> Option<PathBuf> {
    let h = HOOKS.get()?;
    let path = CString::new(path).ok()?;
    // SAFETY: a null output is the base's required-size query.
    let len = unsafe { (h.resolve)(path.as_ptr(), std::ptr::null_mut(), 0) };
    if len == 0 || len > 1024 * 1024 {
        return None;
    }
    let mut bytes = vec![0u8; len];
    let got = unsafe { (h.resolve)(path.as_ptr(), bytes.as_mut_ptr().cast(), bytes.len()) };
    if got != len || bytes.last() != Some(&0) {
        return None;
    }
    bytes.pop();
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

/// Called by the base after attachment and outside the loader lock, before title execution.
#[unsafe(no_mangle)]
pub extern "C" fn skylinevice_native_audio_initialize() -> i32 {
    let result = (|| -> Result<(), String> {
        if HOOKS.get().is_none() {
            let spawn = symbol(b"skylinevice_kyty_audio_spawn\0")
                .ok_or("missing guest audio spawn hook")?;
            let join =
                symbol(b"skylinevice_kyty_audio_join\0").ok_or("missing guest audio join hook")?;
            let resolve = symbol(b"skylinevice_kyty_audio_resolve\0")
                .ok_or("missing guest audio mount resolver")?;
            // SAFETY: the three bridge exports have these exact versioned Win64 signatures.
            let hooks = unsafe {
                Hooks {
                    spawn: std::mem::transmute::<*mut c_void, Spawn>(spawn),
                    join: std::mem::transmute::<*mut c_void, Join>(join),
                    resolve: std::mem::transmute::<*mut c_void, Resolve>(resolve),
                }
            };
            let _ = HOOKS.set(hooks);
            let _ = sv_audio::avplayer::set_worker_host(Box::new(GuestWorkers));
            let _ = sv_audio::avplayer::set_path_resolver(resolve_path);
        }
        sv_audio::guest::initialize()
    })();
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("[audio-native] initialize: {e}");
            -1
        }
    }
}

/// Call only after title audio submissions stop, before the base releases guest TLS/files.
#[unsafe(no_mangle)]
pub extern "C" fn skylinevice_native_audio_shutdown() {
    sv_audio::avplayer::shutdown();
    let report = sv_audio::guest::shutdown();
    eprintln!("[audio-native] shutdown: {report:?}");
}
