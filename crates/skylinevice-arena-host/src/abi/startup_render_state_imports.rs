//! AGC imports on the native thread render state (design `docs/design/renderer-thread-state.md`).
//!
//! Installer: `tools/title-startup/installers/frame/attach_ps5_render_state_imports.py`. Every
//! libSceAgc / libSceAgcDriver PLT entry of the title without an earlier native owner is redirected
//! into a generated `.svtext` thunk that compares `rdi` with the block bounds
//! ([`skylinevice_render_state_bounds`] -> `sv_frame::thread_render_state::BLOCK_BOUNDS`). Outside
//! a block the thunk jumps through the entry's GOT slot, so the executing base's import runs exactly
//! as before.
//!
//! # `sceAgcCbSetShRegisterRangeDirect` (PLT `08F68F60`)
//!
//! Title code on the block calls it right after storing the same value into the user-data mirror
//! `+0x1E6A8` (example `002E9C23 mov [rbx],esi` with `rbx = ctx+4*slot+0x1E6A8`, then
//! `002E9C78 call 08F68F60` with `rdi = ctx+0x12610`, `esi` = register, `rdx = rbx`, `ecx = 1`).
//! The mirror is what the native renderer reads, so the console packet is not needed:
//! [`skylinevice_set_sh_register_range_on_render_state`] counts the call, logs once per call site
//! and returns. KytyPS5 (`src/libs/agc.cpp:1871-1891`, `AgcCbSetShRegisterRangeDirect(buf, offset,
//! values, num_values)`) returns the address of the packet it wrote (`nullptr` when the buffer is
//! full). There is no packet on the block, so the native owner returns 0. The mirror sites
//! (`002E9C7D`: `rax` is not read) ignore it; the call sites that pass `rax` on to
//! `sceAgcGetDataPacketPayloadAddress` (08F68E50) are in the console draw emitters (`0001396E`,
//! `000A9AA3`, ... `00307917`, `00B77AA7`, `02E357AA`), which are console frontier and must not run
//! on the block.
//!
//! # Every other AGC import (generic guard)
//!
//! Inside a block the thunk calls [`skylinevice_console_import_on_render_state`], which logs
//! `console import NAME reached on the native render state from SITE` once per (import, site) and
//! stops the title (named refusal, AGENTS.md kind (b): the stock continuation would encode a console
//! packet through the block's null command cursor inside the executing base).

use std::collections::HashSet;
use std::ffi::{CStr, c_char};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use sv_frame::thread_render_state::{self, BLOCK_BOUNDS};

const PE_BIAS: usize = 0x10000;

/// Read by the PLT thunks (`mov r11,[rip+iat]; mov r11,[r11]`): the address of the `[lo, hi)`
/// block bounds.
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
pub static skylinevice_render_state_bounds: &[AtomicUsize; 2] = &BLOCK_BOUNDS;

static SET_SH_CALLS: AtomicU64 = AtomicU64::new(0);
static SET_SH_SITES: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
static REFUSED: Mutex<Option<HashSet<(u32, usize)>>> = Mutex::new(None);

/// ELF VA of the call in front of `return_address` (`return address - 5`), or the raw return
/// address when it is not inside the title image.
fn call_site(return_address: usize, image: usize) -> usize {
    match return_address.checked_sub(image + PE_BIAS + 5) {
        Some(site) if image != 0 && site < 0x1_0000_0000 => site,
        _ => return_address,
    }
}

fn first_sighting<K: std::hash::Hash + Eq>(set: &Mutex<Option<HashSet<K>>>, key: K) -> bool {
    let mut guard = set.lock().unwrap_or_else(|p| p.into_inner());
    guard.get_or_insert_with(HashSet::new).insert(key)
}

/// `sceAgcCbSetShRegisterRangeDirect(dcb rdi, offset esi, values rdx, count ecx)` with `dcb` inside
/// a render state block. Thunk adds `r8` = return address, `r9` = image. Returns 0 (no packet).
///
/// # Safety
/// Only the PLT thunk calls this, with the title's arguments; `values` is null or readable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_set_sh_register_range_on_render_state(
    dcb: usize,
    offset: u32,
    values: *const u32,
    count: u32,
    return_address: usize,
    image: usize,
) -> usize {
    let calls = SET_SH_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
    let site = call_site(return_address, image);
    if first_sighting(&SET_SH_SITES, site) {
        let block = thread_render_state::block_containing(dcb).unwrap_or(0);
        // SAFETY: title argument; the mirror sites pass `ctx + 0x1E6A8 + 4*slot`.
        let first = if values.is_null() || count == 0 { None } else { Some(unsafe { values.read_unaligned() }) };
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice render state: sceAgcCbSetShRegisterRangeDirect from {site:08X} on block {block:#x} \
             (dcb +{:#x}, register {offset:#x}, {count} value(s), first {first:#x?}); no console packet, the \
             value stays in the user-data mirror (call {calls})",
            dcb.wrapping_sub(block)
        ));
    }
    0
}

/// The log line of a console import reached on the block.
fn refusal_line(name: &str, site: usize) -> String {
    format!("console import {name} reached on the native render state from {site:08X}")
}

/// Generic guard: an AGC import entered with `rdi` inside a render state block.
/// `import_index` = row of the installer table, `name` = NUL-terminated import name in `.svtext`,
/// `rdi_value` = the import's first argument. Logs once per (import, site) and stops the title.
///
/// # Safety
/// Only the PLT thunks call this; `name` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_console_import_on_render_state(
    import_index: u32,
    return_address: usize,
    image: usize,
    name: *const c_char,
    rdi_value: usize,
) -> ! {
    let site = call_site(return_address, image);
    let name = if name.is_null() {
        format!("#{import_index}")
    } else {
        // SAFETY: caller contract.
        unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned()
    };
    if first_sighting(&REFUSED, (import_index, site)) {
        let block = thread_render_state::block_containing(rdi_value).unwrap_or(0);
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice render state: {} (argument block {block:#x} +{:#x}); stopping: the stock import would \
             encode a console packet through the block's null command cursor",
            refusal_line(&name, site),
            rdi_value.wrapping_sub(block)
        ));
    }
    std::process::abort()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_site_is_the_elf_va_of_the_call() {
        let image = 0x7FF6_0000_0000usize;
        assert_eq!(call_site(image + PE_BIAS + 0x002E_9C7D, image), 0x002E_9C78);
        assert_eq!(call_site(0x1234, image), 0x1234);
        assert_eq!(call_site(0x1234, 0), 0x1234);
    }

    #[test]
    fn refusal_line_names_import_and_site() {
        assert_eq!(
            refusal_line("sceAgcDcbDrawIndex", 0x0008_DF80),
            "console import sceAgcDcbDrawIndex reached on the native render state from 0008DF80"
        );
    }

    #[test]
    fn set_sh_on_the_block_counts_and_returns_null() {
        let mirror = [0x1234u32];
        let before = SET_SH_CALLS.load(Ordering::Relaxed);
        let result = unsafe {
            skylinevice_set_sh_register_range_on_render_state(0, 0x2C0C, mirror.as_ptr(), 1, 0x1_0000, 0)
        };
        assert_eq!(result, 0);
        assert!(SET_SH_CALLS.load(Ordering::Relaxed) > before);
    }

    #[test]
    fn bounds_export_points_at_the_block_bounds() {
        assert!(std::ptr::eq(skylinevice_render_state_bounds, &BLOCK_BOUNDS));
    }
}
