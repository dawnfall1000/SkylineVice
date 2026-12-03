//! Bridge reaped reads and eager textures to the Vulkan upload ring.
use crate::vk_device::lock_renderer_pool;
use anyhow::Context;
use ash::{Device, Instance, vk};
use skylinevice_native_streaming::{ReadDestination, ReadOutcome};

#[allow(unused_imports)] // Keep the existing module path for unmigrated consumers.
pub(crate) use crate::vk_upload_ring::{
    AccessScope, BufferTarget, DestinationOwner, FilledLease, ImageTarget, UploadArena, UploadCopy,
    UploadError, UploadLimits, UploadPoint, UploadQueue, WriteLease,
};
pub(super) use crate::vk_upload_ring::{
    Result, image_mip_extent, packed_image_layout, texel_block,
};

/// Run eager texture allocation and upload under the renderer queue lock.
pub(crate) fn with_eager_texture_upload<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        vk::PhysicalDeviceFeatures,
        &mut UploadQueue,
    ) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut pool = lock_renderer_pool()?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    let services = pool.services_mut();
    services.ensure_upload_ring()?;
    work(
        &services.owner.instance,
        services.physical,
        &services.device,
        services.core_features,
        services.upload_ring.as_mut().unwrap(),
    )
}

/// Transfers a staging write lease to the file subsystem until IOCP reaps it.
#[derive(Debug)]
pub(crate) struct ReadLease(pub(crate) WriteLease);

// The lease keeps the mapping alive and reserves its entire range, including
// noncoherent padding. It cannot reach the GPU while IOCP owns it. Moving the
// lease leaves the address unchanged, and the reader holds the lease through
// the terminal completion, even when cancellation is requested.
unsafe impl ReadDestination for ReadLease {
    fn writable_len(&self) -> usize {
        self.0.len()
    }

    fn writable_ptr(&mut self) -> *mut u8 {
        self.0.as_mut_ptr()
    }
}

impl ReadLease {
    /// Seal an exact, reaped IOCP read. A short read, failed or cancelled
    /// operation, or successful read of only a prefix returns the write lease.
    ///
    /// # Safety
    /// The status and both counts must come from the actual IOCP completion
    /// that returned this lease. The receipt fields are publicly constructible
    /// and therefore cannot independently prove initialization. The producer
    /// applies any logical cancellation and generation checks before sealing.
    pub(crate) unsafe fn seal_read(
        self,
        requested: u32,
        transferred: u32,
        outcome: &ReadOutcome,
    ) -> std::result::Result<FilledLease, Self> {
        if matches!(outcome, ReadOutcome::Complete)
            && requested == transferred
            && requested as usize == self.0.len()
        {
            // The reaped full read initialized the entire slice in place.
            Ok(unsafe { self.0.assume_filled() })
        } else {
            Err(self)
        }
    }
}

#[cfg(test)]
#[path = "stream_upload/gpu_check.rs"]
mod gpu_check;

#[path = "stream_upload/eager_texture.rs"]
mod eager_texture;
pub(crate) use eager_texture::{
    EagerImageParts, EagerTexture, EagerTextureDesc, EagerTextureHost, EagerTextureKind,
    EagerTextureMip, realize_eager_texture, realize_eager_texture_with_usage,
};
