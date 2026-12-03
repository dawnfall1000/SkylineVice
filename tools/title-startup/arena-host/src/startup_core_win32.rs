//! Window-independent Win32 loader declarations.

use core::ffi::{c_char, c_void};

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    pub(crate) fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *const c_void;
}
