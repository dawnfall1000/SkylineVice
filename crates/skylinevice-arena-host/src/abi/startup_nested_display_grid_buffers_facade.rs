#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_nested_display_grid_buffers::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_nested_display_grid_buffer(
    image: usize,
    operation: u32,
    index: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    unsafe { sv_frame::startup_nested_display_grid_buffers::prepare_nested_display_grid_buffer(image, operation, index, saved, frame) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_nested_display_grid_buffer(
    image: usize,
    index: usize,
    explicit: bool,
) -> bool {
    unsafe { sv_frame::startup_nested_display_grid_buffers::retire_nested_display_grid_buffer(image, index, explicit) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_nested_display_grid_read(
    image: usize,
    index: usize,
    explicit: bool,
    site: u32,
) -> bool {
    sv_frame::startup_nested_display_grid_buffers::check_nested_display_grid_read(image, index, explicit, site)
}
