//! r167: upload of a detiled streamed-texture chain into its texfamily native image.
//!
//! Same context-free path the TXD eager textures and the texfamily initial upload use: the
//! renderer's upload ring (`with_eager_texture_upload`) under the renderer queue lock. The ring
//! copies every level from owned staging (the bytes are copied in before this returns), records
//! the UNDEFINED -> TRANSFER_DST -> SHADER_READ_ONLY_OPTIMAL transitions per level and is
//! submitted on the renderer queue ahead of later frame work, so no legacy context is needed.
//! r172: only the newly resident levels `first..first + chain.len()` are written. They were never
//! written or reachable before (the sampled view starts at the first uploaded level), so each is
//! transitioned from UNDEFINED with no prior scope. Levels never uploaded (the dropped top levels)
//! stay UNDEFINED: image layout is per subresource and a descriptor's layout only covers the
//! subresources its view can access (spec resources "Image Layouts", descriptorsets
//! `VkDescriptorImageInfo::imageLayout`). The whole-image layout is published to the reader
//! chokes only when every level holds texels; otherwise the upload is published as partial.
use crate::startup_prim_texfamily::{NativeImage, publish_upload_layout};
use crate::stream_upload::{AccessScope, ImageTarget, UploadCopy, UploadError, with_eager_texture_upload};
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::Arc;

pub(super) fn upload(image: usize, target: &Arc<NativeImage>, first: u32, chain: &[Vec<u8>], whole: bool) -> Result<()> {
    ensure!(
        !target.depth && target.usage.contains(vk::ImageUsageFlags::TRANSFER_DST)
            && !chain.is_empty() && first as usize + chain.len() <= target.mips as usize,
        "streamed texture levels {first}..{} exceed the native image's {} levels (usage {:?})",
        first as usize + chain.len(), target.mips, target.usage
    );
    for (index, bytes) in chain.iter().enumerate() {
        let level = first as usize + index;
        let extent = crate::stream_upload::image_mip_extent(target.extent, level as u32);
        let (packed, _) = crate::stream_upload::packed_image_layout(target.format, extent, target.layers)
            .map_err(|e| anyhow::anyhow!("streamed texture level {level} layout: {e}"))?;
        ensure!(packed == bytes.len(), "streamed texture level {level}: {} bytes, packed {:?} size {packed}", bytes.len(), target.format);
    }
    with_eager_texture_upload(|_, _, _, features, q| {
        let (block_width, _, alignment) = crate::stream_upload::texel_block(target.format)
            .ok_or(UploadError::Invalid("unsupported streamed texture format"))?;
        ensure!(block_width == 1 || features.texture_compression_bc == vk::TRUE, "BC compression was not enabled on the renderer device");
        q.collect()?;
        let arena = q.arena();
        let staging = loop {
            let result = chain
                .iter()
                .map(|bytes| arena.reserve(bytes.len(), alignment.max(4))?.fill(bytes))
                .collect::<std::result::Result<Vec<_>, _>>();
            match result {
                Ok(staging) => break staging,
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => {}
                Err(e) => return Err(e.into()),
            }
        };
        let before = AccessScope::NONE;
        let layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let mut batch: Vec<_> = staging
            .into_iter()
            .enumerate()
            .map(|(index, lease)| {
                let level = first + index as u32;
                UploadCopy::Image(lease, ImageTarget {
                    image: target.image,
                    format: target.format,
                    base_extent: target.extent,
                    mip_levels: target.mips,
                    array_layers: target.layers,
                    mip: level,
                    first_layer: 0,
                    layer_count: target.layers,
                    old_layout: vk::ImageLayout::UNDEFINED,
                    new_layout: layout,
                    before,
                    after: AccessScope { stages: vk::PipelineStageFlags2::ALL_COMMANDS, access: vk::AccessFlags2::SHADER_SAMPLED_READ },
                    owner: target.clone(),
                })
            })
            .collect();
        loop {
            match unsafe { q.submit(&mut batch) } {
                Ok(_) => break,
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => {}
                Err(e) => return Err(e.into()),
            }
        }
        publish_upload_layout(image, target.image, whole.then_some(layout))
    })
}
