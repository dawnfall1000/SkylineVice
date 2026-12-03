#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_mode2_structured_bank::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mode2_structured_bank(
    shell: *mut u8,
    bank: *const u8,
    row: u32,
    count: u32,
    mode: u32,
    stride: u32,
    image: *const u8,
    source: usize,
) -> u32 {
    unsafe { sv_frame::startup_mode2_structured_bank::prepare_startup_mode2_structured_bank(shell, bank, row, count, mode, stride, image, source) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_map_startup_mode2_structured_row(
    shell: usize,
    map: *mut u8,
    serial: u32,
    image: usize,
) -> u32 {
    unsafe { sv_frame::startup_mode2_structured_bank::map_startup_mode2_structured_row(shell, map, serial, image) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_startup_mode2_structured_write(
    shell: usize,
    serial: u32,
    image: usize,
) -> u32 {
    unsafe { sv_frame::startup_mode2_structured_bank::finish_startup_mode2_structured_write(shell, serial, image) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_is_startup_mode2_structured_shell(
    shell: usize,
    image: usize,
) -> u32 {
    sv_frame::startup_mode2_structured_bank::is_startup_mode2_structured_shell(shell, image)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_mode2_structured_bank(
    owner: *const u8,
    image: *const u8,
) -> bool {
    unsafe { sv_frame::startup_mode2_structured_bank::retire_startup_mode2_structured_bank(owner, image) }
}
