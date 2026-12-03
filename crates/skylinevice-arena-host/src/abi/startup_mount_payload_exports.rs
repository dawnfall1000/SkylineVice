//! Unmangled exports for the UI-owned mount payload reservations; the arena supplies its archive slot.
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_output::startup_ui_registration as registration;

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_begin_startup_mount_payloads(
    credits: u32,
    estimate: u64,
    flush: u32,
    wait: u32,
) -> bool {
    registration::begin_startup_mount_payloads(&ARCHIVE_STARTUP, credits, estimate, flush, wait)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_mount_payload_device() -> usize {
    registration::startup_mount_payload_device()
}

/// # Safety
/// The checked RPF9 constructor passes its physical archive descriptor and
/// original mount destination, which stays writable through finish.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_append_startup_mount_payload(
    image: *const u8,
    file: *const u8,
    offset: u64,
    destination: *mut u8,
    destination_offset: u64,
    bytes: u64,
) -> i32 {
    unsafe {
        registration::append_startup_mount_payload(
            image,
            file,
            offset,
            destination,
            destination_offset,
            bytes,
        )
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_mount_payloads(wait: u32) -> i32 {
    registration::finish_startup_mount_payloads(&ARCHIVE_STARTUP, wait)
}
