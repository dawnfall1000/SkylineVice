//! Non-blocking process stderr relay.
//!
//! Boot r66c-211005 proved the title's frame thread stalled 39 s inside
//! `NtWriteFile` on stderr (minidump: `skylinevice_begin_regular_frame` ->
//! `begin_owned_frame` -> `eprintln!` -> `Handle::synchronous_write`), with a
//! second title thread queued on the stderr lock. The boot harness redirects
//! stderr to a file on a pooled volume whose writes can stall for tens of
//! seconds; the stalled frame-end clock then trips the title's own 30 s hang
//! watchdog (ELF 0847C55A). Logging must never put disk latency on a title
//! thread.
//!
//! At DLL initialisation this replaces the process stderr handle with an
//! anonymous pipe. A reader thread drains the pipe into memory immediately; a
//! writer thread performs the slow writes to the original handle. Rust's
//! `eprintln!` resolves `GetStdHandle(STD_ERROR_HANDLE)` on every write, so all
//! crate log sites use the relay. Memory is bounded: beyond the cap, chunks are
//! dropped and the drop is reported in-band once the writer catches up.
//! `SKYLINEVICE_STDERR_RELAY=0` disables the relay.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

type Handle = isize;
const STD_ERROR_HANDLE: u32 = -12i32 as u32;
const INVALID_HANDLE_VALUE: Handle = -1;
const PIPE_BYTES: u32 = 1 << 20;
const CHUNK: usize = 64 << 10;
const QUEUE_CAP: usize = 256 << 20;

struct Queue {
    chunks: VecDeque<Vec<u8>>,
    bytes: usize,
    dropped: u64,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue { chunks: VecDeque::new(), bytes: 0, dropped: 0 });
static READY: Condvar = Condvar::new();
/// Original stderr handle once the relay is installed (0 otherwise).
static ORIGINAL: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Write a diagnostic straight to the original stderr, bypassing the relay
/// queue. Blocking: only for rare lines emitted right before a likely fault,
/// which a queued relay write could lose when the debugger freezes the process.
pub(crate) fn write_now(line: &str) {
    let original = ORIGINAL.load(std::sync::atomic::Ordering::Acquire);
    if original == 0 {
        eprintln!("{line}");
        return;
    }
    write_all(original, line.as_bytes());
    write_all(original, b"\n");
}

#[used]
#[unsafe(link_section = ".CRT$XCU")]
static INSTALL: extern "C" fn() = install;

extern "C" fn install() {
    if std::env::var_os("SKYLINEVICE_STDERR_RELAY").is_some_and(|value| value == "0") {
        return;
    }
    // SAFETY: plain Win32 handle calls; on any failure the original handle stays installed.
    unsafe {
        let original = GetStdHandle(STD_ERROR_HANDLE);
        if original == 0 || original == INVALID_HANDLE_VALUE {
            return;
        }
        let (mut read, mut write) = (0, 0);
        if CreatePipe(&mut read, &mut write, std::ptr::null(), PIPE_BYTES) == 0 {
            return;
        }
        let reader = std::thread::Builder::new().name("sv-stderr-read".into()).spawn(move || drain(read));
        let writer = std::thread::Builder::new().name("sv-stderr-write".into()).spawn(move || emit(original));
        if reader.is_err() || writer.is_err() || SetStdHandle(STD_ERROR_HANDLE, write) == 0 {
            // A thread that did start only waits on its pipe end or the empty queue.
            CloseHandle(write);
        } else {
            READ_END.store(read, std::sync::atomic::Ordering::Release);
            // Our named refusals end in UD2 (STATUS_ILLEGAL_INSTRUCTION) and the base's fatal
            // path terminates the process right after: drain the relay first, or the refusal
            // line is lost (r429b/r431b). First in the chain, UD2 only (the base takes access
            // violations for memory tracking), and it always continues the search.
            AddVectoredExceptionHandler(1, flush_on_ud2);
            ORIGINAL.store(original, std::sync::atomic::Ordering::Release);
            let _ = crate::startup_state_registry::DIRECT_LOG.set(write_now);
            let _ = sv_core::startup_guard_log::DIRECT_LOG.set(write_now);
        }
    }
}

static READ_END: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
const STATUS_ILLEGAL_INSTRUCTION: u32 = 0xC000_001D;
const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

/// Waits (bounded, 3 s) until the pipe and the queue are empty, so everything logged before a
/// UD2 refusal reaches the original stderr before the process is terminated.
pub(crate) fn flush_blocking() {
    let read = READ_END.load(std::sync::atomic::Ordering::Acquire);
    if read == 0 {
        return;
    }
    for _ in 0..300 {
        let mut available = 0u32;
        // SAFETY: peek only; `read` is this relay's pipe read end.
        let peeked = unsafe {
            PeekNamedPipe(read, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut available, std::ptr::null_mut())
        };
        let queued = QUEUE.lock().map(|q| q.bytes).unwrap_or(0);
        if peeked == 0 || (available == 0 && queued == 0) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // The writer pops a chunk before writing it: give the last write time to land.
    std::thread::sleep(std::time::Duration::from_millis(200));
}

unsafe extern "system" fn flush_on_ud2(info: *mut ExceptionPointers) -> i32 {
    // SAFETY: the OS passes a valid EXCEPTION_POINTERS for the duration of the handler.
    let code = unsafe { info.as_ref().and_then(|p| p.record.as_ref()).map_or(0, |r| r.code) };
    if code == STATUS_ILLEGAL_INSTRUCTION {
        flush_blocking();
    }
    EXCEPTION_CONTINUE_SEARCH
}

#[repr(C)]
struct ExceptionRecord {
    code: u32,
}

#[repr(C)]
struct ExceptionPointers {
    record: *const ExceptionRecord,
    context: *const core::ffi::c_void,
}

fn drain(read: Handle) {
    let mut buffer = vec![0u8; CHUNK];
    loop {
        let mut got = 0u32;
        // SAFETY: `buffer` is writable for CHUNK bytes; `read` is this relay's pipe end.
        let ok = unsafe { ReadFile(read, buffer.as_mut_ptr(), CHUNK as u32, &mut got, std::ptr::null_mut()) };
        if ok == 0 || got == 0 {
            return;
        }
        let mut queue = QUEUE.lock().unwrap_or_else(|poison| poison.into_inner());
        if queue.bytes + got as usize > QUEUE_CAP {
            queue.dropped += u64::from(got);
            continue;
        }
        queue.bytes += got as usize;
        queue.chunks.push_back(buffer[..got as usize].to_vec());
        READY.notify_one();
    }
}

fn emit(original: Handle) {
    loop {
        let (chunk, dropped) = {
            let mut queue = QUEUE.lock().unwrap_or_else(|poison| poison.into_inner());
            while queue.chunks.is_empty() && queue.dropped == 0 {
                queue = READY.wait(queue).unwrap_or_else(|poison| poison.into_inner());
            }
            let chunk = queue.chunks.pop_front();
            if let Some(chunk) = &chunk {
                queue.bytes -= chunk.len();
            }
            (chunk, std::mem::take(&mut queue.dropped))
        };
        if dropped != 0 {
            write_all(original, format!("\nSkylineVice stderr relay dropped {dropped} bytes (queue over {QUEUE_CAP} bytes)\n").as_bytes());
        }
        if let Some(chunk) = chunk {
            write_all(original, &chunk);
        }
    }
}

fn write_all(handle: Handle, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let mut wrote = 0u32;
        let len = bytes.len().min(u32::MAX as usize) as u32;
        // SAFETY: `bytes` is readable for `len` bytes; `handle` is the original stderr handle.
        let ok = unsafe { WriteFile(handle, bytes.as_ptr(), len, &mut wrote, std::ptr::null_mut()) };
        if ok == 0 || wrote == 0 {
            return;
        }
        bytes = &bytes[wrote as usize..];
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> Handle;
    fn SetStdHandle(which: u32, handle: Handle) -> i32;
    fn CreatePipe(read: *mut Handle, write: *mut Handle, security: *const core::ffi::c_void, size: u32) -> i32;
    fn ReadFile(handle: Handle, buffer: *mut u8, len: u32, read: *mut u32, overlapped: *mut core::ffi::c_void) -> i32;
    fn WriteFile(handle: Handle, buffer: *const u8, len: u32, wrote: *mut u32, overlapped: *mut core::ffi::c_void) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn PeekNamedPipe(
        pipe: Handle,
        buffer: *mut u8,
        size: u32,
        read: *mut u32,
        available: *mut u32,
        left: *mut u32,
    ) -> i32;
    fn AddVectoredExceptionHandler(
        first: u32,
        handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32,
    ) -> *mut core::ffi::c_void;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_round_trips_through_a_pipe() {
        // SAFETY: test-local pipes and handles.
        unsafe {
            let (mut sink_read, mut sink_write) = (0, 0);
            assert_ne!(CreatePipe(&mut sink_read, &mut sink_write, std::ptr::null(), 1 << 16), 0);
            write_all(sink_write, b"relay");
            let mut out = [0u8; 8];
            let mut got = 0u32;
            assert_ne!(ReadFile(sink_read, out.as_mut_ptr(), 8, &mut got, std::ptr::null_mut()), 0);
            assert_eq!(&out[..got as usize], b"relay");
            CloseHandle(sink_read);
            CloseHandle(sink_write);
        }
    }
}
