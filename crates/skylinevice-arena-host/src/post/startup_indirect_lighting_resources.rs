//! Indirect-lighting startup buffers (cut rework phase 2).
//!
//! The four producers run stock: `02C1F370` initialises the embedded count/stride objects at
//! `0B3F2D08`, `0B3F0440` and `0B3F4668`, and `014C9990` creates the probe-view object whose
//! pointer stock stores at `0B3F2D50`. The shared `startup_prim_misc` owner creates the native
//! buffers keyed by those engine objects; their retirements (`0330C590`, `00C95770`) run stock.
//!
//! The root reads whose stock continuation reaches the thread render context or an AGC import
//! keep their fence (recipe class 4, phase-3 debt): [`skylinevice_guard_indirect_lighting_resource`]
//! refuses only while the engine object has a native buffer in the shared root registries.

use crate::startup_prim_rawview::resolve_root;
use anyhow::{Context, Result};
use sv_core::startup_guard_log::effect_bridge_result;

const PE_SHIFT: usize = 0x10000;

/// (root global, the global holds a pointer to the object rather than the object itself).
fn root(index: usize) -> Option<(usize, bool)> {
    Some(match index {
        0 => (sv_core::sym!("IndirectLightingRootReadsGlobal23"), false),
        1 => (sv_core::sym!("IndirectLightingRootReadsGlobal24"), false),
        2 => (sv_core::sym!("IndirectLightingRootReadsGlobal25"), false),
        3 => (sv_core::sym!("IndirectLightingRootReadsGlobal26"), true),
        _ => return None,
    })
}

fn native_object(image: usize, index: usize) -> Result<Option<usize>> {
    let (global, pointer) = root(index).context("unknown indirect lighting root")?;
    let cell = image + PE_SHIFT + global;
    let object = if pointer {
        unsafe { (cell as *const usize).read_unaligned() }
    } else {
        cell
    };
    if object == 0 {
        return Ok(None);
    }
    Ok(resolve_root(image, object)?.map(|_| object))
}

/// Reader fence at a stock root read (ESI = root index). 0: stock continues. 2: the reader
/// would hand a natively owned object to the render context (named refusal).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_indirect_lighting_resource(image: usize, index: usize) -> u32 {
    effect_bridge_result("indirect lighting resource consumer", || {
        if let Some(object) = native_object(image, index)? {
            anyhow::bail!(
                "indirect lighting GPU consumer of root {index} (object {object:#x}) needs a native binding"
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn roots_are_the_four_stock_globals() {
        assert!((0..4).all(|index| super::root(index).is_some()));
        assert!(super::root(4).is_none());
        assert_eq!(super::root(3).map(|(_, pointer)| pointer), Some(true));
    }
}
