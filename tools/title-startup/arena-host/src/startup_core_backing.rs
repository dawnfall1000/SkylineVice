//! Fixed CPU backing and loader range-tracker contract.

use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    pub(crate) fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *const c_void;
}

const BASE: usize = 0xFA00000000;
const BYTES: usize = 20 * 1024 * 1024;
const GRANULE: usize = 16 * 1024;
const PAGE_READWRITE: u32 = 0x04;

type Contains = unsafe extern "C" fn(*const c_void, usize) -> bool;
type Claim = unsafe extern "C-unwind" fn(*const c_void, usize);
type Commit = unsafe extern "C-unwind" fn(*mut c_void, usize, u32, usize);

fn commit_engine_backing() -> usize {
    // The matched Windows loader has already reserved this address space. Use
    // its host range tracker for the claim and Windows placeholder transition.
    unsafe {
        let host = GetModuleHandleA(c"libc.prx".as_ptr());
        if host.is_null() {
            return 0;
        }
        let contains = GetProcAddress(host, c"yW6EkY1-BUI".as_ptr());
        let claim = GetProcAddress(host, c"mg0dlzkFZtU".as_ptr());
        let commit = GetProcAddress(host, c"zzm++CV28Xs".as_ptr());
        if contains.is_null() || claim.is_null() || commit.is_null() {
            return 0;
        }
        let contains = std::mem::transmute::<*const c_void, Contains>(contains);
        let claim = std::mem::transmute::<*const c_void, Claim>(claim);
        let commit = std::mem::transmute::<*const c_void, Commit>(commit);
        let base = BASE as *mut c_void;
        if !contains(base, BYTES) {
            return 0;
        }
        claim(base, BYTES);
        commit(base, BYTES, PAGE_READWRITE, GRANULE);
    }
    BASE
}

/// The title initializes and publishes its own allocator after this call.
pub(crate) fn engine_backing() -> *mut c_void {
    static BACKING: OnceLock<usize> = OnceLock::new();
    *BACKING.get_or_init(commit_engine_backing) as *mut c_void
}
