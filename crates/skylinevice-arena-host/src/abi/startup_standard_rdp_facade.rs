use crate::startup_output::startup_full_effect_mount::full_effects;
use std::sync::atomic::AtomicU8;

#[unsafe(no_mangle)]
pub static skylinevice_full_fxdb_standard_rdp_native: AtomicU8 = AtomicU8::new(0);

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_full_fxdb_standard_rdp(image: *mut u8) -> u32 {
    unsafe { sv_frame::startup_standard_rdp::prepare(image, full_effects, &skylinevice_full_fxdb_standard_rdp_native) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_full_fxdb_standard_rdp_semantics(
    image: *mut u8,
) -> u32 {
    unsafe { sv_frame::startup_standard_rdp::publish_semantics(image) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_full_fxdb_standard_rdp_is_native() -> bool {
    sv_frame::startup_standard_rdp::is_native()
}
