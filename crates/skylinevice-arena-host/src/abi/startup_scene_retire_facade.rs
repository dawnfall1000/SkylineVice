#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_scene_retire::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_scene_group(
    image: *mut u8,
    site: u32,
) -> u32 {
    unsafe { sv_frame::startup_scene_retire::retire_startup_scene_group(image, site) }
}
