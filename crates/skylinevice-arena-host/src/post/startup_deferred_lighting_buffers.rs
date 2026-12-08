//! Deferred lighting structured buffers of `02522950` (cells `0B5E8ED0`/`0B5E8ED8`, views
//! `0B5E8EE0`/`0B5E8EE8`).
//!
//! Cut rework phase 2: the two `025D58D0` roots (returns `025229AF`/`02522A15`, served by the
//! row-189 post-shell owner in `startup_prim_grid_row189`) and their `0135DB40` full-range views
//! run stock, and so does the `064DCE14` teardown; the shared owners create the native buffers
//! keyed by the engine records stock publishes.
//!
//! The binding readers whose stock continuation reaches the thread render context or an AGC
//! import keep their fence (recipe class 4, phase-3 debt):
//! [`skylinevice_guard_deferred_lighting_buffer`] refuses only while a root record has a native
//! buffer in the shared root registries.

use crate::startup_prim_rawview::resolve_root;
use anyhow::Result;
use sv_core::startup_guard_log::effect_bridge_result;

const PE_SHIFT: usize = 0x10000;

fn roots() -> [usize; 2] {
    [sv_core::sym!("DeferredLightingBuffersCell_0B5E8ED0"), sv_core::sym!("DeferredLightingBuffersCell_0B5E8ED8")]
}

/// Kept only because the shared renderer composition still carries this field
/// (`abi/renderer_resources.rs`, outside this family). It never holds an entry.
pub(crate) type Banks = std::collections::BTreeMap<usize, ()>;

fn native_root(image: usize) -> Result<Option<usize>> {
    for cell in roots() {
        let record = unsafe { ((image + PE_SHIFT + cell) as *const usize).read_unaligned() };
        if record != 0 && resolve_root(image, record)?.is_some() {
            return Ok(Some(record));
        }
    }
    Ok(None)
}

/// Reader fence (ESI = ELF site, EDX = mask, ECX = dynamic bank index for mask 0). 0: stock
/// continues. 2: the reader would hand a natively owned root to the render context.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_lighting_buffer(
    image: usize,
    site: usize,
    mask: u32,
    index: u32,
) -> u32 {
    effect_bridge_result("guard deferred lighting buffer binding", || {
        if let Some(record) = native_root(image)? {
            anyhow::bail!(
                "deferred lighting structured buffer at ELF {site:#x} (mask {mask}, index {index}) requires native binding: root {record:#x} is native"
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}
