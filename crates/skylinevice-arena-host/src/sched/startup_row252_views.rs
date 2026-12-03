//! Row-252 placement policy and adapters for the primitive view registries.

use crate::renderer_memory::with_startup_device;
use crate::startup_output::startup_transient_transition::row252_placement::{
    NativeTransientDesc, PlacedHandle, STATUS_ALLOCATION, STATUS_NATIVE, TransientKey,
    enroll_native_transient, find_placed_transient, place_native_only_slots,
    retire_transient_placements,
};
use crate::startup_prim_formats::engine_format_to_vk;
use crate::startup_prim_viewlists::{
    ResidentView, ViewBinding, ViewError, bridge, finish, invalidate,
};
use ash::vk;
use std::sync::Arc;

/// Normalized fresh 2D color root for the 040D4180 producer. The caller
/// must validate stock flags, sample count and null reused-backing branch.
#[derive(Clone, Copy)]
pub(crate) struct FreshTexture2D {
    pub engine_format: u8,
    pub extent: vk::Extent2D,
    pub layers: u32,
    pub mip_levels: u32,
    pub first_pass: u32,
    pub last_pass: u32,
}

pub(crate) fn enroll_fresh_texture(
    image: usize,
    cell: usize,
    ordinal: u16,
    shape: FreshTexture2D,
) -> Result<(), ViewError> {
    let mapped = engine_format_to_vk(shape.engine_format, 0).ok_or(ViewError::Invalid)?;
    if mapped.aspect != vk::ImageAspectFlags::COLOR
        || image == 0
        || cell == 0
        || shape.extent.width == 0
        || shape.extent.height == 0
        || shape.layers == 0
        || shape.mip_levels == 0
        || shape.first_pass > shape.last_pass
    {
        return Err(ViewError::Invalid);
    }
    with_startup_device(|instance, physical, _| {
        let features =
            unsafe { instance.get_physical_device_format_properties(physical, mapped.format) };
        anyhow::ensure!(
            features
                .optimal_tiling_features
                .contains(mapped.required_features),
            "unsupported optimal-tiling format for fresh transient root"
        );
        Ok(())
    })
    .map_err(|_| ViewError::RebuildFailed)?;
    enroll_native_transient(
        image as *const u8,
        0,
        cell,
        ordinal,
        NativeTransientDesc::Image {
            format: mapped.format,
            extent: shape.extent,
            layers: shape.layers,
            mip_levels: shape.mip_levels,
        },
        shape.first_pass,
        shape.last_pass,
    )
    .map_err(|_| ViewError::Registry)
}

/// Canonical large raw/structured alias from an exact placed backing, usable
/// as a `Deferred` recipe or with `publish_placed` after a late registration.
pub(crate) fn placed_storage_range(
    image: usize,
    key: TransientKey,
    offset: u64,
    size: u64,
) -> Result<ResidentView, ViewError> {
    let root = find_placed_transient(image as *const u8, key)
        .map_err(|_| ViewError::Registry)?
        .ok_or(ViewError::NotReady)?;
    let PlacedHandle::Buffer {
        buffer,
        size: capacity,
    } = root.handle
    else {
        return Err(ViewError::Invalid);
    };
    if size == 0 || offset.checked_add(size).is_none_or(|end| end > capacity) {
        return Err(ViewError::Invalid);
    }
    with_startup_device(|instance, physical, _| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        anyhow::ensure!(
            size <= u64::from(limits.max_storage_buffer_range)
                && offset.is_multiple_of(limits.min_storage_buffer_offset_alignment),
            "invalid native storage-buffer descriptor range"
        );
        Ok(())
    })
    .map_err(|_| ViewError::RebuildFailed)?;
    Ok(ResidentView {
        binding: ViewBinding::StorageRange {
            buffer,
            offset,
            size,
        },
        lease: Arc::new(root),
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_viewlists(image: usize) -> u32 {
    bridge(
        "finish",
        finish(image, |image| match place_native_only_slots(image) {
            STATUS_NATIVE => Ok(()),
            STATUS_ALLOCATION => Err(ViewError::RebuildFailed),
            _ => Err(ViewError::Registry),
        }),
    )
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_invalidate_viewlists(image: usize) -> u32 {
    bridge(
        "reset",
        invalidate(image, |image| {
            retire_transient_placements(image as *const u8)
                .map(|_| ())
                .map_err(|_| ViewError::Registry)
        }),
    )
}
