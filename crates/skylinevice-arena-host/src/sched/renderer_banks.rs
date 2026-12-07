//! Scheduler-owned banks stored in the renderer pool.
//! Borrow the existing device and bank under the existing pool guard; retirement
//! is sequenced by the pool composition, with no second registry or device owner.
use crate::startup_output::startup_row180_hair_graph::startup_row180_compute_graph;
use anyhow::{Context, Result};
use ash::{Device, Instance, vk};
use std::sync::Arc;
use sv_vkcore::vk_device::lock_renderer_pool;

#[derive(Default)]
pub(crate) struct SchedResources {
    pub(crate) map_states: Option<Arc<crate::startup_map_states::MapStates>>,
    pub(crate) row180_descriptors: crate::startup_row180_descriptor_banks::ChildDescriptorBanks,
    pub(crate) row180_tiled_buffers: crate::startup_row180_tiled_buffers::TiledBuffers,
    pub(crate) row180_tiled_raw_buffers: crate::startup_row180_tiled_raw_buffers::TiledRawBuffers,
    pub(crate) row180_ph_g1: crate::startup_targets::startup_row180_ph_g1::PhG1Buffers,
    pub(crate) row180_hair_global_buffers:
        crate::startup_row180_hair_global_buffers::HairGlobalBuffers,
    pub(crate) row181_indices: crate::startup_row181_indices::IndexOwners,
    pub(crate) row181_vertices: crate::startup_row181_vertices::VertexOwners,
    pub(crate) row180_ph_g2: crate::startup_row180_ph_g2::G2Owners,
    pub(crate) row189_vfx_vbuffer: crate::startup_row189_vfx_vbuffer::Banks,
    pub(crate) row180_compute_graph: startup_row180_compute_graph::Resources,
    pub(crate) row180_semantic_fallback: crate::startup_row180_semantic_fallback::Resources,
    pub(crate) row180_g5_slices: crate::startup_row180_g5_slices::SlicePool,
}

/// Map initialization can run before the main thread has a renderer TLS context.
pub(crate) fn with_startup_map_states<T>(
    work: impl FnOnce(&mut Option<Arc<crate::startup_map_states::MapStates>>) -> Result<T>,
) -> Result<T> {
    let mut pool = lock_renderer_pool()?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    let (_, resources) = pool.component_mut::<SchedResources>()?;
    work(&mut resources.map_states)
}

pub(crate) fn with_startup_row180_descriptor_banks<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_descriptor_banks::ChildDescriptorBanks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_descriptors,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_tiled_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_tiled_buffers::TiledBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_tiled_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_hair_global_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_hair_global_buffers::HairGlobalBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_hair_global_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_tiled_raw_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_tiled_raw_buffers::TiledRawBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_tiled_raw_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_ph_g1<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_targets::startup_row180_ph_g1::PhG1Buffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_ph_g1,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_semantic_fallback<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_semantic_fallback::Resources,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_semantic_fallback,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_compute_graph<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut startup_row180_compute_graph::Resources,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_compute_graph,
    )
    .map(Some)
}

pub(crate) fn with_startup_row181_vertices<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        u32,
        &mut crate::startup_row181_vertices::VertexOwners,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        pool.family,
        &mut resources.row181_vertices,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_ph_g2<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        u32,
        &mut crate::startup_row180_ph_g2::G2Owners,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        pool.family,
        &mut resources.row180_ph_g2,
    )
    .map(Some)
}

pub(crate) fn with_startup_row181_indices<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row181_indices::IndexOwners,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row181_indices,
    )
    .map(Some)
}

pub(crate) fn with_startup_row189_vfx_vbuffer<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row189_vfx_vbuffer::Banks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row189_vfx_vbuffer,
    )
    .map(Some)
}

/// Borrow the persistent G5 slabs of the current logical renderer device.
pub(crate) fn with_startup_g5_slices<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_g5_slices::SlicePool,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.component_mut::<SchedResources>()?;
    work(&pool.owner.instance, pool.physical, &pool.device, &mut resources.row180_g5_slices).map(Some)
}
