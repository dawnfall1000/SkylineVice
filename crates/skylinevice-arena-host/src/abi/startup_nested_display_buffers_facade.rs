#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_nested_display_buffers::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_nested_display_buffer(
    image: usize,
    site: u32,
    shell: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    unsafe { sv_frame::startup_nested_display_buffers::prepare_nested_display_buffer(image, site, shell, saved, frame) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_nested_display_buffer(
    image: usize,
    site: u32,
) -> bool {
    unsafe { sv_frame::startup_nested_display_buffers::retire_nested_display_buffer(image, site) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_nested_display_buffer_read(
    image: usize,
    site: u32,
) -> bool {
    sv_frame::startup_nested_display_buffers::check_nested_display_buffer_read(image, site)
}
