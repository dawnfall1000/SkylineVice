//! Cold CPU image initialization for the shared texfamily backing producer.
use crate::startup_prim_texfamily::{NativeImage, publish_upload_layout};
use crate::stream_upload::{AccessScope, ImageTarget, UploadCopy, UploadError, with_eager_texture_upload};
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::Arc;

pub(super) fn upload(image: usize, target: &Arc<NativeImage>, source: usize, len: usize) -> Result<()> {
    ensure!(!target.depth && target.mips == 1 && target.layers >= 1
        && target.usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
        "initial CPU image needs one transferable color mip");
    // The producer admits one tightly packed mip 0 over every layer (layer-major, the stock
    // source order of 02253D90). For a volume, extent.depth is the whole Z range and there is
    // one layer; zero BufferImageCopy row/image pitches use tightly packed texel rows and
    // consecutive layers. A mismatch must not reach the staging lease.
    let layers = target.layers;
    let (packed, _) = crate::stream_upload::packed_image_layout(target.format, target.extent, layers)
        .map_err(|e| anyhow::anyhow!("initial CPU image layout: {e}"))?;
    ensure!(packed == len, "initial CPU image span {len} differs from the packed {:?} size {packed}", target.format);
    // Take ownership of the bytes before returning to the producer, which frees
    // its source. Use the actual padded span, not manufactured padding texels.
    let mut pixels = vec![0; len];
    sv_core::startup_title_memory::read_title_memory(source as *const u8, &mut pixels)?;
    with_eager_texture_upload(|_, _, _, _, q| {
        q.collect()?;
        let arena = q.arena();
        let alignment = crate::stream_upload::texel_block(target.format)
            .ok_or(UploadError::Invalid("unsupported CPU image format"))?.2.max(4);
        let lease = loop {
            match arena.reserve(len, alignment) {
                Ok(lease) => break lease.fill(&pixels)?,
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => {},
                Err(e) => return Err(e.into()),
            }
        };
        let layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let mut batch = vec![UploadCopy::Image(lease, ImageTarget {
            image: target.image,
            format: target.format,
            base_extent: target.extent,
            mip_levels: 1,
            array_layers: layers,
            mip: 0,
            first_layer: 0,
            layer_count: layers,
            old_layout: vk::ImageLayout::UNDEFINED,
            new_layout: layout,
            before: AccessScope::NONE,
            after: AccessScope {
                stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                access: vk::AccessFlags2::SHADER_SAMPLED_READ,
            },
            owner: target.clone(),
        })];
        loop {
            match unsafe { q.submit(&mut batch) } {
                Ok(_) => break,
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => {},
                Err(e) => return Err(e.into()),
            }
        }
        publish_upload_layout(image, target.image, Some(layout))
    })
}
