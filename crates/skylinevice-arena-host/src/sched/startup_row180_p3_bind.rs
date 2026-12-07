//! Row 180 C15: a mounted CPU effect is not a native parameter texture binding.

use super::startup_row180_passtables::skylinevice_row180_passtables_is_effect;

/// The detour qualifies both original return words and the chosen semantic
/// before passing the stock wrapper's effect. Never dereference that effect:
/// foreign identities must replay the exact stock receiver load. The ownership
/// lookup drops its lock before returning to guest code.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_p3_trailmap_bind_guard(image: usize, effect: usize) -> u32 {
    if image == 0 || effect == 0 {
        return 0;
    }
    let owned = skylinevice_row180_passtables_is_effect(image, effect);
    if owned != 0 {
        eprintln!("SkylineVice C15: native trailmapRender parameter binding at ELF 00C7E78D is not lowered");
    }
    owned
}
