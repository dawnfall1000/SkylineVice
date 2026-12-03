#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_mode_two_uniforms::*;

use std::sync::atomic::AtomicU8;

#[unsafe(no_mangle)]
pub static skylinevice_startup_mode_two_uniforms_native: AtomicU8 = AtomicU8::new(0);

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mode_two_uniform(
    image: *const u8,
    shell: *const u8,
    source: *const u8,
    index: usize,
) -> u32 {
    unsafe { sv_frame::startup_mode_two_uniforms::prepare_startup_mode_two_uniform(image, shell, source, index, &skylinevice_startup_mode_two_uniforms_native) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_mode_two_uniforms(image: *const u8) -> u32 {
    sv_frame::startup_mode_two_uniforms::retire_startup_mode_two_uniforms(image, &skylinevice_startup_mode_two_uniforms_native)
}
