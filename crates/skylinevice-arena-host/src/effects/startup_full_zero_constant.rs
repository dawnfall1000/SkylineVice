//! Semantic id of the full-ready zero constant (CPU-only declaration).
//!
//! p2-arena: the 0x80-byte zero constant buffer itself (cell 0E383EA8) is created by the
//! stock 014C9990 call at 03EB6D72 through the shared structured-buffer owner; its
//! readers and the 06F67034 release run stock. Only the FXDB semantic lookup at
//! 03EB6D01 stays native.
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_full_zero_constant_semantic() -> u32 {
    effect_bridge_result("full FXDB zero constant semantic", || {
        Ok(full_effects()?
            .semantics()
            .lookup(0, 0xb66f_6950)
            .map_or(0, |id| u32::from(id.value())))
    })
    .unwrap_or(u32::MAX)
}
