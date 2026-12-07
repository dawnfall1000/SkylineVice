//! Arena side of `sv_prim::host_services` (r72 main merge): the r57-r71
//! producers sv-prim's primitive owners call back into. Function pointers
//! only; each target keeps its own owner lock and failure path.
use anyhow::Result;
use sv_frame::FrameGeneration;
use sv_prim::host_services::{DeferredOwner, DrawStreamZero, PlacementLease, PrimHostServices, RotatingRoots};
use sv_prim::startup_prim_rawview::RootBacking;

fn placement_claim_exclusive(address: u64, span: u64, owner: u64) -> Result<PlacementLease> {
    let lease = crate::startup_postgroup_map::PLACEMENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .claim_exclusive(address, span, owner)?;
    Ok(PlacementLease { id: lease.id, generation: lease.generation })
}

fn placement_release(address: u64, lease: PlacementLease) -> bool {
    crate::startup_postgroup_map::PLACEMENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .release_lease(
            address,
            crate::startup_postgroup_map::Lease { id: lease.id, generation: lease.generation },
        )
}

fn copy_buffer_root(image: usize, object: usize) -> Option<RootBacking> {
    crate::startup_row180_c08_triple::resolve_root(image, object)
        .or_else(|| crate::startup_prim_grid_roots::resolve_g5_root(image, object))
}

fn deferred_owner() -> Option<DeferredOwner> {
    crate::startup_worker_context::WORKER_CONTEXT.with(|cell| {
        let worker = cell.try_borrow().ok()?;
        let frame = worker.first_frame.as_ref()?;
        let (bound_image, identity) = frame.deferred_identity?;
        let active = frame.commands.active()?.key();
        Some((bound_image, identity, active, frame.output_slot, frame.primary.is_some()))
    })
}

fn acquired_primary_slot() -> Option<(FrameGeneration, u32, u32)> {
    crate::startup_worker_context::WORKER_CONTEXT.with(|cell| {
        let worker = cell.try_borrow().ok()?;
        let (owner, _) = worker.binding?;
        let frame = worker.first_frame.as_ref()?;
        let key = frame.commands.active()?.key();
        let (_, primary) = frame.primary.as_ref()?;
        (frame.owner == owner
            && primary.frame == key
            && primary.lease.frame() == key
            && primary.image != ash::vk::Image::null())
        .then_some((key, frame.output_slot, frame.output_count))
    })
}

fn rotating_roots_for_draw(image: usize, ctx: usize) -> Option<RotatingRoots> {
    let roots = crate::startup_output::rotating_roots_for_draw(image, ctx)?;
    Some(Box::new(move |slot, generation| roots.read_slot(slot, generation)))
}

fn draw_stream_zero(image: usize, shell: usize) -> Result<Option<DrawStreamZero>> {
    Ok(crate::startup_row181_vertices::draw_stream_zero(image, shell)?.map(|vertex| DrawStreamZero {
        vertex_count: vertex.vertex_count,
        buffer: vertex.buffer(),
        lease: Box::new(vertex),
    }))
}

fn enter_native_emitter(ctx: usize) -> Box<dyn std::any::Any> {
    Box::new(crate::startup_state_flush::enter_native_emitter(ctx))
}

pub(crate) fn register() {
    sv_prim::host_services::register(PrimHostServices {
        textureview_late_classify: crate::startup_prim_textureview_late::classify,
        textureview_late_retire: crate::startup_prim_textureview_late::retire,
        textureview_late_retire_device: crate::startup_prim_textureview_late::retire_device,
        textureview_late_volume_binding: crate::startup_prim_textureview_late::volume_binding,
        placement_claim_exclusive,
        placement_release,
        grid_root_retire_post_shell: crate::startup_prim_grid_roots::retire_post_shell,
        grid_root_prerender_store: crate::startup_prim_grid_roots::prerender_store,
        grid_root_admit: crate::startup_prim_grid_roots::admit,
        copy_buffer_root,
        deferred_owner,
        acquired_primary_slot,
        deferred_recorder: crate::startup_output::deferred_recorder,
        rotating_roots_for_draw,
        take_txd_sample: crate::startup_sf_publish::take_txd_sample,
        draw_stream_zero,
        pass_is_native: crate::startup_config_bind::pass_is_native,
        native_pass_slots: crate::startup_native_pass_slots::native_pass_slots,
        is_terrain_pass: crate::startup_terrain_raster::is_terrain_pass,
        enter_native_emitter,
    });
}
