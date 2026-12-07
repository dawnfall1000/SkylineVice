//! Native half of the retail heap slab object's destructor (ELF 08486110).

use super::SLABS;
use crate::startup_resource_arena::host_backend;
use std::ffi::c_void;

const PE_HEAP_SLAB_OBJECT: usize = 0x0E0EF9E0 + 0x10000;
const PAIR_COUNT: usize = 9;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const FAILED: u32 = 2;

/// Releases the exact host-backed ranges in the original destructor order.
/// 0 replays the original destructor for other objects; 1 returns from the
/// shared destructor; 2 takes its fatal edge. Install only with the slab mapper.
///
/// # Safety
/// `image` is the mapped retail PE base. For the verified singleton receiver,
/// `receiver` must address the writable 0x98-byte object. The stock destructor
/// supplies exclusive access to its CPU records and has quiesced their users.
pub unsafe fn retire_engine_heap_slabs(image: usize, receiver: *mut usize) -> u32 {
    if image == 0 || receiver.is_null() {
        return FAILED;
    }
    if image.checked_add(PE_HEAP_SLAB_OBJECT) != Some(receiver as usize) {
        return STOCK;
    }
    let Ok(mut live) = SLABS.lock() else {
        eprintln!("SkylineVice heap slab retirement: registry lock poisoned");
        return FAILED;
    };
    // Validate the entire singleton before changing either registry or title
    // fields. Never replay a native or inconsistent singleton into console free.
    let mut pairs = [(0, 0); PAIR_COUNT];
    for i in 0..pairs.len() {
        // SAFETY: the verified object has nine (base, bytes) pairs after its vptr.
        let base = unsafe { receiver.add(1 + 2 * i).read() };
        let bytes = unsafe { receiver.add(2 + 2 * i).read() };
        if base != 0
            && (live.get(&base).is_none_or(|slab| slab.bytes != bytes)
                || pairs[..i].iter().any(|&(other, _)| other == base))
        {
            eprintln!("SkylineVice heap slab retirement: invalid slot {i}: {base:#x}+{bytes:#x}");
            return FAILED;
        }
        pairs[i] = (base, bytes);
    }
    if pairs.iter().all(|&(base, _)| base == 0) {
        return NATIVE;
    }
    let Some(host) = host_backend() else {
        eprintln!("SkylineVice heap slab retirement: checked host mapper unavailable");
        return FAILED;
    };
    for (i, (base, bytes)) in pairs.into_iter().enumerate() {
        if base == 0 {
            continue;
        }
        // SAFETY: the locked registry proves the range and its exact length.
        let status = unsafe { host(base as *mut c_void, bytes, true) };
        if status != 0 {
            eprintln!(
                "SkylineVice heap slab retirement: host release failed at slot {i}: {status}"
            );
            // Earlier successful clears remain committed. Do not clear the
            // failed pair or later pairs, and do not call the legacy release.
            return FAILED;
        }
        live.remove(&base);
        // SAFETY: indices remain within the exclusive destructor receiver.
        unsafe {
            receiver.add(1 + 2 * i).write(0);
            receiver.add(2 + 2 * i).write(0);
        }
    }
    NATIVE
}
