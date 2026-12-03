//! Scheduler-owned root resolution for the primitive view producers.

use crate::startup_output::startup_transient_transition::row252_placement::{
    PlacedHandle, TransientKey, find_placed_transient,
};
use crate::startup_prim_textureview::{Backing, PlacedBacking, RouteBacking, Shape};
use crate::{startup_prim_rawview, startup_row180_c07c08, startup_row181_terrain_consumers};
use std::sync::Arc;

/// Bind to the exact row-252 owner key and slot; never use the legacy VA.
pub(crate) fn deferred_for_placement(
    image: usize,
    slot: u8,
    key: TransientKey,
    shape: Shape,
) -> RouteBacking {
    use anyhow::ensure;

    RouteBacking::Deferred(Arc::new(move || {
        let Some(placed) = find_placed_transient(image as *const u8, key)? else {
            return Ok(None);
        };
        let PlacedHandle::Image {
            image,
            format,
            usage,
            layers,
            mip_levels,
            ..
        } = placed.handle
        else {
            anyhow::bail!("List10 texture recipe matched a buffer backing");
        };
        ensure!(
            placed.slot == usize::from(slot)
                && layers == u32::from(shape.layers)
                && mip_levels == u32::from(shape.mips),
            "List10 placed root slot/shape mismatch"
        );
        Ok(Some(PlacedBacking {
            placement_generation: placed.generation,
            backing: Backing {
                image,
                format,
                usage,
                shape,
                lease: Arc::new(placed),
            },
        }))
    }))
}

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
