pub(crate) use sv_frame::startup_frame_completion::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_frame_completion_query(
    image: *const u8,
    stamp: u64,
    out: *mut u64,
) -> u32 {
    unsafe { sv_frame::startup_frame_completion::frame_completion_query(image, stamp, out) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_frame_completion_wait(
    image: *const u8,
    stamp: u64,
    out: *mut u64,
) -> u32 {
    unsafe { sv_frame::startup_frame_completion::frame_completion_wait(image, stamp, out) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_frame_completion_empty(
    image: *const u8,
    lane: u64,
    counter: u64,
    dwords: u32,
) -> u32 {
    unsafe { sv_frame::startup_frame_completion::frame_completion_empty(image, lane, counter, dwords) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_frame_display_reset(image: *const u8) -> u32 {
    unsafe { sv_frame::startup_frame_completion::frame_display_reset(image) }
}
