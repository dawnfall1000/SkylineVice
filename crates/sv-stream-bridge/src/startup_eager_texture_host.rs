//! Renderer-side host for eager TxdStore texture uploads. stream-bridge owns the
//! upload and layout logic (`stream_upload::realize_eager_texture*`); this
//! adapter supplies the renderer queue lock and the device-local sampled image,
//! so the stream layer keeps device setup out of its upload logic; owner-crate lift (w3-post) from arena abi/.

use crate::stream_upload::with_eager_texture_upload;
use sv_vkcore::startup_default_textures::DefaultTexture;
use crate::stream_upload::{
    self, EagerImageParts, EagerTexture, EagerTextureDesc, EagerTextureHost, EagerTextureMip,
    UploadQueue,
};
use anyhow::Result;
use ash::{Device, Instance, vk};
use std::sync::Arc;

struct RendererEagerHost;

impl EagerTextureHost for RendererEagerHost {
    fn with_upload<T>(
        &self,
        work: impl FnOnce(
            &Instance,
            vk::PhysicalDevice,
            &Device,
            vk::PhysicalDeviceFeatures,
            &mut UploadQueue,
        ) -> Result<T>,
    ) -> Result<T> {
        with_eager_texture_upload(work)
    }

    unsafe fn create_sampled(
        &self,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        image_info: &vk::ImageCreateInfo<'_>,
        view_info: vk::ImageViewCreateInfo<'_>,
    ) -> Result<EagerImageParts> {
        let texture = Arc::new(unsafe {
            DefaultTexture::create_sampled(device, memory, image_info, view_info)?
        });
        Ok(EagerImageParts {
            image: texture.image(),
            view: texture.sampled_view(),
            owner: texture,
            device: device.clone(),
        })
    }
}

/// See [`stream_upload::realize_eager_texture`].
pub fn realize_eager_texture(
    description: EagerTextureDesc,
    mips: &[EagerTextureMip<'_>],
) -> Result<EagerTexture> {
    stream_upload::realize_eager_texture(&RendererEagerHost, description, mips)
}

/// See [`stream_upload::realize_eager_texture_with_usage`].
pub fn realize_eager_texture_with_usage(
    description: EagerTextureDesc,
    mips: &[EagerTextureMip<'_>],
    extra_usage: vk::ImageUsageFlags,
) -> Result<EagerTexture> {
    stream_upload::realize_eager_texture_with_usage(&RendererEagerHost, description, mips, extra_usage)
}
