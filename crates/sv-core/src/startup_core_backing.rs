//! Fixed CPU backing for the startup arena at retail ELF 0655AFE0.

use std::ffi::c_void;
use std::sync::OnceLock;

const BASE: usize = 0xFA00000000;
const BYTES: usize = 20 * 1024 * 1024;

fn commit_engine_backing() -> usize {
    // Use the same checked loader transaction as the other CPU arenas. The
    // bridge contains C++ exceptions and restores the placeholder on failure
    // where possible. Do not separately mark the range used from Rust.
    let Some(host) = crate::startup_resource_arena::host_backend() else {
        eprintln!("SkylineVice startup arena requires the checked fixed host mapper");
        return 0;
    };
    let status = unsafe { host(BASE as *mut c_void, BYTES, false) };
    if status != 0 {
        eprintln!(
            "SkylineVice startup arena host mapping failed at {BASE:#x}+{BYTES:#x}: {status}"
        );
        return 0;
    }
    BASE
}

/// The title initializes and publishes its own allocator after this call.
pub fn engine_backing() -> *mut c_void {
    static BACKING: OnceLock<usize> = OnceLock::new();
    *BACKING.get_or_init(commit_engine_backing) as *mut c_void
}
