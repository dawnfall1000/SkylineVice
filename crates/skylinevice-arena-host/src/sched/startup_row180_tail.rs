//! Row 180 tail: owner-qualified unlit publication and CPU warmup.
//!
//! Mount as a child of `startup_output`; reuse its unlit effect owner. No
//! additional effect object, Vulkan resource or GPU completion is published.
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::StartupColorState;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_fixed_state_presets::RasterPreset;
use super::{
    skylinevice_bind_startup_unlit_draw, startup_full_effect_mount, startup_row180_effect_hooks,
    startup_row180_passtables,
};

#[cfg(test)]
use crate::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
#[cfg(test)]
use crate::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;

#[path = "startup_row180_unlit_warmup.rs"]
mod unlit;

/// The stock call supplies R9=0. The emitted bridge supplies zero for `worker_ret`
/// if the original R9 was nonzero. The retained owner checks the return only
/// after testing ownership: unowned calls still replay with their original R9.
///
/// # Safety
/// Only callable from the checked 064D8A69 window, with the original effect and
/// authored layout pointer loaded by stock code, and the mapped image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_tail_warm(
    image: usize,
    effect: usize,
    selector: u32,
    topology: u32,
    layout: usize,
    worker_ret: usize,
) -> u32 {
    unsafe {
        unlit::skylinevice_row180_unlit_warm(image, effect, selector, topology, layout, worker_ret)
    }
}
