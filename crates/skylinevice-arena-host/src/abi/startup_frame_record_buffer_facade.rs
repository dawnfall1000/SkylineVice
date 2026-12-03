#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_frame_record_buffer::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_frame_records(
    image: *const u8,
    shell: *mut u8,
    mode: u32,
    rows: u32,
    stride: u32,
    source: *const u8,
) -> u32 {
    unsafe { sv_frame::startup_frame_record_buffer::prepare_startup_frame_records(image, shell, mode, rows, stride, source) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_write_startup_frame_records(
    image: *const u8,
    shell: *const u8,
    slot: u32,
    source: *const u8,
    bytes: usize,
) -> u32 {
    unsafe { sv_frame::startup_frame_record_buffer::write_startup_frame_records(image, shell, slot, source, bytes) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_frame_records_native(shell: usize) -> u32 {
    sv_frame::startup_frame_record_buffer::startup_frame_records_native(shell)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_frame_records(image: usize, shell: usize) -> u32 {
    sv_frame::startup_frame_record_buffer::retire_startup_frame_records(image, shell)
}
