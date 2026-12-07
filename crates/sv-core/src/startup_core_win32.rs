//! Window-independent Win32 loader declarations and the title host lookups.
//!
//! The arena DLL runs under one of two title hosts:
//!
//! * AnyPS5: the title is the converted `retail.exe` (the process image) and
//!   the console services are Windows-format `*.prx` provider DLLs.
//! * KytyPS5: `kyty_emulator.exe` maps the original ELF and serves the console
//!   services from its HLE symbol database. The SkylineVice bridge compiled
//!   into Kyty (`tools/kyty/bridge`) exports `skylinevice_kyty_*` from the
//!   emulator executable; see `tools/kyty/README.md`.
//!
//! Use [`provider_export`] and [`title_image`] instead of probing
//! `GetModuleHandle*` directly so both hosts resolve the same services.

use core::ffi::{CStr, c_char, c_void};

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    pub fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    pub fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *const c_void;
}

/// ABI of the `skylinevice_kyty_*` host exports this crate understands.
pub const KYTY_HOST_ABI: u32 = 1;

fn kyty_export(name: &CStr) -> *const c_void {
    // SAFETY: GetModuleHandleW(null) is the process executable; GetProcAddress
    // tolerates an executable without an export table.
    unsafe {
        let host = GetModuleHandleW(core::ptr::null());
        if host.is_null() {
            return core::ptr::null();
        }
        GetProcAddress(host, name.as_ptr())
    }
}

/// True when the process is the SkylineVice KytyPS5 host with a compatible bridge.
pub fn kyty_host() -> bool {
    type Abi = unsafe extern "C" fn() -> u32;
    let abi = kyty_export(c"skylinevice_kyty_host_abi");
    // SAFETY: the bridge exports this symbol with the declared signature.
    !abi.is_null() && unsafe { core::mem::transmute::<*const c_void, Abi>(abi)() } == KYTY_HOST_ABI
}

/// Address of a console-service provider export.
///
/// AnyPS5: `GetProcAddress(GetModuleHandleA(module), name)`. KytyPS5: the
/// bridge maps the same `(module, name)` pair onto Kyty's HLE export for a
/// title-facing NID or onto its own implementation of a SkylineVice host
/// bridge (`*_nid_no_patch`); pairs without a Kyty counterpart are null.
/// The calling convention is the provider's (sysv64 for NID exports).
pub fn provider_export(module: &CStr, name: &CStr) -> *const c_void {
    // SAFETY: plain Win32 lookups with NUL-terminated names.
    unsafe {
        let handle = GetModuleHandleA(module.as_ptr());
        if !handle.is_null() {
            return GetProcAddress(handle, name.as_ptr());
        }
    }
    type Resolve = unsafe extern "C" fn(*const c_char, *const c_char) -> *const c_void;
    if !kyty_host() {
        return core::ptr::null();
    }
    let resolve = kyty_export(c"skylinevice_kyty_provider_export");
    if resolve.is_null() {
        return core::ptr::null();
    }
    // SAFETY: the bridge exports this symbol with the declared signature.
    unsafe { core::mem::transmute::<*const c_void, Resolve>(resolve)(module.as_ptr(), name.as_ptr()) }
}

/// `(pe_base, image_end)` of the title in PE RVA space (PE RVA = ELF VA + 0x10000).
///
/// AnyPS5: the process image and its `SizeOfImage`. KytyPS5: the base the
/// bridge chose (`kyty base_vaddr - 0x10000`) and the end of Kyty's program
/// mapping, which also covers the attached `.svboot`/`.svtext`. There is no
/// PE header at `pe_base` under Kyty. `None` before the title is attached.
pub fn title_image() -> Option<(usize, usize)> {
    if kyty_host() {
        type Value = unsafe extern "C" fn() -> u64;
        let base = kyty_export(c"skylinevice_kyty_pe_base");
        let end = kyty_export(c"skylinevice_kyty_image_end");
        if base.is_null() || end.is_null() {
            return None;
        }
        // SAFETY: the bridge exports these symbols with the declared signature.
        let (base, end) = unsafe {
            (
                core::mem::transmute::<*const c_void, Value>(base)() as usize,
                core::mem::transmute::<*const c_void, Value>(end)() as usize,
            )
        };
        return (base != 0 && end > base).then_some((base, end));
    }
    // SAFETY: GetModuleHandleW(null) is the mapped title PE under AnyPS5.
    unsafe {
        let image = GetModuleHandleW(core::ptr::null()) as usize;
        if image == 0 {
            return None;
        }
        let pe = image + (image as *const u8).add(0x3c).cast::<u32>().read_unaligned() as usize;
        let size = (pe as *const u8).add(0x18 + 0x38).cast::<u32>().read_unaligned() as usize;
        Some((image, image + size))
    }
}
