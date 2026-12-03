pub(crate) use sv_frame::startup_cmd_recorders::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_cmd_recorder_guard(
    image: *const u8,
    kind: u32,
    value: u32,
) -> u32 {
    unsafe { sv_frame::startup_cmd_recorders::cmd_recorder_guard(image, kind, value) }
}
