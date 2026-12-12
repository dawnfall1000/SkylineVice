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

type TcbGsOffset = unsafe extern "C" fn() -> u32;

enum ThreadHost {
    AnyPs5,
    Kyty(Option<TcbGsOffset>),
}

static THREAD_HOST: std::sync::LazyLock<ThreadHost> = std::sync::LazyLock::new(|| {
    if !kyty_host() {
        return ThreadHost::AnyPs5;
    }
    let export = kyty_export(c"skylinevice_kyty_tcb_gs_offset");
    // SAFETY: this process-lifetime Kyty bridge export returns a uint32_t.
    ThreadHost::Kyty((!export.is_null()).then(|| unsafe {
        core::mem::transmute::<*const c_void, TcbGsOffset>(export)
    }))
});

impl ThreadHost {
    fn tcb(&self, read_gs: impl FnOnce(usize) -> usize) -> Option<usize> {
        let Self::Kyty(export) = self else { return None };
        // The bridge publishes its GS offset at attach. Neither that offset
        // nor the calling thread's TCB may be cached with the process host.
        let offset = export.map_or(0, |get| unsafe { get() }) as usize;
        Some(if offset == 0 { 0 } else { read_gs(offset) })
    }
}

/// Current guest FS:[0] on Kyty. Only AnyPS5 returns None. A missing
/// export, pending attach, or unbound Kyty thread returns Some(0).
pub fn kyty_thread_tcb() -> Option<usize> {
    THREAD_HOST.tcb(|offset| {
        let tcb: usize;
        // SAFETY: the compatible host supplies a TEB-relative slot for the
        // calling thread. This is the TCB itself, without a PE TLS bias.
        unsafe {
            core::arch::asm!("mov {}, gs:[{}]", out(reg) tcb, in(reg) offset, options(nostack, readonly, preserves_flags));
        }
        tcb
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kyty_tcb_never_falls_back_to_pe_tls() {
        unsafe extern "C" fn pending() -> u32 { 0 }
        unsafe extern "C" fn attached() -> u32 { 0x14d8 }
        assert_eq!(ThreadHost::AnyPs5.tcb(|_| unreachable!()), None);
        assert_eq!(ThreadHost::Kyty(None).tcb(|_| unreachable!()), Some(0));
        assert_eq!(ThreadHost::Kyty(Some(pending)).tcb(|_| unreachable!()), Some(0));
        let host = ThreadHost::Kyty(Some(attached));
        for value in [0, 0x20004D300, 0x200050000] {
            assert_eq!(host.tcb(|offset| { assert_eq!(offset, 0x14d8); value }), Some(value));
        }
    }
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
