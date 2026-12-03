#[allow(unused_imports)] // Legacy module path; owner remains in sv-frame.
pub(crate) use sv_frame::startup_lane_tickets::*;

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_lane_ticket_enter(
    image: *mut u8,
    spill: *mut u64,
) -> u32 {
    unsafe { sv_frame::startup_lane_tickets::lane_ticket_enter(image, spill) }
}
