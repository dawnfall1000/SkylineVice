//! Compose the scheduler's native unlit publication with the current worker's draw state.
use super::skylinevice_bind_startup_unlit_draw;
use super::startup_row180_tail::unlit::{Fixed, prepare_unlit};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_worker_context::WORKER_CONTEXT;
use anyhow::{Context, Result, ensure};

/// # Safety
/// Only the inline replacement at ELF 02F36BFC passes the title mapping and return.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_unlit_publish(image: usize, ret: usize) -> bool {
    effect_bridge_result("row180 unlit publication", || {
        let pending = unsafe { prepare_unlit(image, ret)? };
        let selector = pending.selector();
        ensure!(
            skylinevice_bind_startup_unlit_draw(),
            "original native unlit owner refused"
        );
        let fixed = WORKER_CONTEXT.with_borrow(|ctx| -> Result<_> {
            let states = ctx
                .sampler_and_blend
                .as_ref()
                .context("missing unlit state owner")?;
            let draw = states
                .unlit_draw
                .as_ref()
                .context("unlit state was not bound")?;
            ensure!(
                draw.technique == Some(usize::from(selector)),
                "unlit FXDB selector mismatch"
            );
            Ok(Fixed {
                color: *states
                    .default_colors
                    .get(draw.color)
                    .context("missing unlit color state")?,
                depth: draw.depth,
                raster: draw.raster,
            })
        })?;
        unsafe { pending.publish(fixed) };
        Ok(())
    })
    .is_some()
}
