//! r167: upload of a detiled streamed-texture chain into its texfamily native image.
//!
//! Same context-free path the TXD eager textures and the texfamily initial upload use: the
//! renderer's upload ring (`with_eager_texture_upload`) under the renderer queue lock. The ring
//! copies every level from owned staging (the bytes are copied in before this returns), records
//! the UNDEFINED -> TRANSFER_DST -> SHADER_READ_ONLY_OPTIMAL transitions per level and is
//! submitted on the renderer queue ahead of later frame work, so no legacy context is needed.
//! A re-upload (same backing, new texels) discards the old content (old layout UNDEFINED, spec:
//! resources "Image Layouts") after an execution dependency on earlier reads
//! (write-after-read needs only an execution dependency: synchronization, "Execution and
//! Memory Dependencies").
use crate::startup_prim_texfamily::{NativeImage, publish_upload_layout};
use crate::stream_upload::{AccessScope, ImageTarget, UploadCopy, UploadError, with_eager_texture_upload};
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::Arc;

pub(super) fn upload(image: usize, target: &Arc<NativeImage>, chain: &[Vec<u8>], reupload: bool) -> Result<()> {
    ensure!(
        !target.depth && target.usage.contains(vk::ImageUsageFlags::TRANSFER_DST) && chain.len() == target.mips as usize,
        "streamed texture chain ({} levels) does not fit native image ({} levels, usage {:?})",
        chain.len(), target.mips, target.usage
    );
    for (level, bytes) in chain.iter().enumerate() {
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
        let before = if reupload {
            AccessScope { stages: vk::PipelineStageFlags2::ALL_COMMANDS, access: vk::AccessFlags2::NONE }
        } else {
            AccessScope::NONE
        };
        let layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let mut batch: Vec<_> = staging
            .into_iter()
            .enumerate()
            .map(|(level, lease)| {
                UploadCopy::Image(lease, ImageTarget {
                    image: target.image,
                    format: target.format,
                    base_extent: target.extent,
                    mip_levels: target.mips,
                    array_layers: target.layers,
                    mip: level as u32,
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
        publish_upload_layout(image, target.image, Some(layout))
    })
}
