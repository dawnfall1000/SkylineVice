//! Arena adapter: evaluate the existing worker TLS gate at the ABI entrypoint.

use super::WORKER_CONTEXT;
pub(crate) use crate::startup_prim_agcdirect::RegularPacing;

/// True replays stock; false traps before any unported cleanup/callback.
/// Do not require regular admission here: losing admission must not allow
/// legacy cleanup while the renderer still owns an active Vulkan recording.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_agcdirect_wrapper(_image: *const u8) -> bool {
    WORKER_CONTEXT.with(|context| {
        context.try_borrow().is_ok_and(|context| {
            !context
                .first_frame
                .as_ref()
                .is_some_and(|frame| frame.commands.active().is_some())
        })
    })
}
