//! Deferred frame targets built by `0386AD90` (cut rework phase 2).
//!
//! The bank runs stock: its eight `0386A690` calls (returns `0386AE21..0386B171`) reach the
//! keyed-target owner, which creates each native image after the stock record and publishes it
//! in the shared transient registry under the stock backing; the `01BC9700`/`01BC9780` view
//! records go to the texfamily owner. The teardown reads run stock.
//!
//! The readers whose stock continuation reaches the thread render context or an AGC import keep
//! their fence (recipe class 4, phase-3 debt): [`skylinevice_guard_deferred_frame_target`]
//! refuses only while the record it reads has a native image.

use crate::startup_output::startup_transient_transition::TEXTURES;
use anyhow::{Context, Result};
use sv_core::startup_guard_log::effect_bridge_result;

const SHIFT: usize = 0x10000;

/// The eight root cells stock stores (`0386AE3E..0386B193`).
fn roots() -> [usize; 8] {
    [
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal29"),
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal5"),
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal7"),
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal9"),
        sv_core::sym!("TemporalReconstructionInputReference28"),
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal13"),
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal15"),
        sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal17"),
    ]
}

/// The backing of the wrapper stored at ELF global `slot` (root or view wrapper, backing at
/// `+8`) when the shared transient registry holds a native image for it.
fn native_backing(image: usize, slot: usize) -> Result<Option<usize>> {
    let wrapper = unsafe { ((image + SHIFT + slot) as *const usize).read_unaligned() };
    if wrapper == 0 {
        return Ok(None);
    }
    let backing = unsafe { ((wrapper + 8) as *const usize).read_unaligned() };
    if backing == 0 {
        return Ok(None);
    }
    let textures = TEXTURES.lock().ok().context("transient texture owner lock poisoned")?;
    Ok(textures.contains_key(&(image, backing)).then_some(backing))
}

/// Reader fence (ESI = ELF slot, 0 for the readers of the whole group). 0: stock continues.
/// 2: the reader would hand a natively owned target to the render context.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_frame_target(image: usize, slot: usize) -> u32 {
    effect_bridge_result("guard deferred frame binding", || {
        let slots: Vec<usize> = if slot == 0 { roots().to_vec() } else { vec![slot] };
        for slot in slots {
            if let Some(backing) = native_backing(image, slot)? {
                anyhow::bail!(
                    "deferred frame target {slot:#x} (backing {backing:#x}) needs its native pass binding"
                );
            }
        }
        Ok(0)
    })
    .unwrap_or(2)
}
