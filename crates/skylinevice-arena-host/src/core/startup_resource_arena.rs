//! CPU backing for the fixed resource arena initialized at retail ELF 08AAF360.

use super::PAGE_BYTES;
use crate::{GetModuleHandleA, GetProcAddress};
use std::ffi::c_void;
use std::sync::Mutex;

const BASE: usize = 0xf000_0000_00;
const ALIGNMENT: usize = PAGE_BYTES as usize;
const TRAILING_BYTES: usize = 0x20_0000;

type FixedHostArena = unsafe extern "system" fn(*mut c_void, usize, bool) -> u32;

struct LiveArena {
    bytes: usize,
    host: FixedHostArena,
}

static ARENA: Mutex<Option<LiveArena>> = Mutex::new(None);

fn layout_valid(bytes: usize, excluded_bytes: usize) -> bool {
    // The title builds a 64 KiB page table for the main range and adds the
    // trailing 2 MiB back when computing the full unmap extent.
    bytes
        .checked_sub(TRAILING_BYTES)
        .is_some_and(|pages| excluded_bytes <= pages)
        && bytes.is_multiple_of(ALIGNMENT)
        && excluded_bytes.is_multiple_of(ALIGNMENT)
        && BASE.checked_add(bytes).is_some()
}

fn host_backend() -> Option<FixedHostArena> {
    let libc = unsafe { GetModuleHandleA(c"libc.prx".as_ptr()) };
    if libc.is_null() {
        return None;
    }
    let entry =
        unsafe { GetProcAddress(libc, c"skylinevice_fixed_host_arena_nid_no_patch".as_ptr()) };
    if entry.is_null() {
        return None;
    }
    Some(unsafe { std::mem::transmute::<*const c_void, FixedHostArena>(entry) })
}

/// Returns the committed address, or zero for the producer's fatal edge.
/// The title initializes and publishes all of its allocator tables after this
/// returns.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_resource_arena_backing(
    bytes: usize,
    excluded_bytes: usize,
) -> usize {
    let Ok(mut arena) = ARENA.lock() else {
        return 0;
    };
    if !layout_valid(bytes, excluded_bytes) || arena.is_some() {
        eprintln!(
            "SkylineVice rejected resource arena extent {bytes:#x}, excluded {excluded_bytes:#x}"
        );
        return 0;
    }
    let Some(host) = host_backend() else {
        eprintln!("SkylineVice resource arena requires the checked fixed host mapper");
        return 0;
    };
    let status = unsafe { host(BASE as *mut c_void, bytes, false) };
    if status != 0 {
        eprintln!(
            "SkylineVice resource arena host mapping failed at {BASE:#x}+{bytes:#x}: {status}"
        );
        return 0;
    }
    *arena = Some(LiveArena { bytes, host });
    eprintln!(
        "SkylineVice committed CPU resource arena at {BASE:#x}, {bytes:#x} bytes, alignment {ALIGNMENT:#x}"
    );
    BASE
}

/// Releases the exact range at the stock teardown after its consumers retire.
/// Returns one only after the loader has restored and released the reservation.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_release_startup_resource_arena_backing(
    base: usize,
    bytes: usize,
) -> u32 {
    let Ok(mut arena) = ARENA.lock() else {
        return 0;
    };
    let Some(live) = arena
        .as_ref()
        .filter(|live| base == BASE && live.bytes == bytes)
    else {
        eprintln!("SkylineVice rejected resource arena retirement {base:#x}+{bytes:#x}");
        return 0;
    };
    let status = unsafe { (live.host)(base as *mut c_void, bytes, true) };
    if status != 0 {
        eprintln!(
            "SkylineVice resource arena host retirement failed at {base:#x}+{bytes:#x}: {status}"
        );
        return 0;
    }
    *arena = None;
    1
}
