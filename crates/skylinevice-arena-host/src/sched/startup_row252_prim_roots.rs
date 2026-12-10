//! Scheduler-owned root resolution for the primitive view producers.

use crate::sched::row252_placement::{
    PlacedHandle, TransientKey, find_placed_transient,
};
use crate::{startup_prim_rawview, startup_row180_c07c08, startup_row181_terrain_consumers};
/// Row-252 placement as a raw-view root owner: a guest backing (`root`) that
/// the placement owner placed as a native buffer. Pass-free lookup (stock
/// view construction happens outside a pass); the clone is the lease.
pub(crate) fn prim_row252_root(
    image: usize,
    root: usize,
) -> Option<startup_prim_rawview::RootBacking> {
    if unsafe { startup_row181_terrain_consumers::is_page_table_root(image, root) } {
        return None; // BA58 is validated and claimed only by the specialized terrain resolver.
    }
    if let Some(keyed) = startup_row180_c07c08::keyed_buffer_root(image, root) {
        return Some(keyed);
    }
    let t = find_placed_transient(image as *const u8, TransientKey::Guest { backing: root })
        .ok()
        .flatten()?;
    let PlacedHandle::Buffer { buffer, size } = t.handle else {
        return None;
    };
    Some(startup_prim_rawview::RootBacking {
        buffer,
        base: 0,
        size,
        generation: t.generation,
        lease: std::sync::Arc::new(t),
    })
}
