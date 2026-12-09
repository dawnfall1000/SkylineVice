//! Cold CPU image initialization for the shared texfamily backing producer, and (r225) the
//! per-frame upload of CPU-locked staging spans (`startup_prim_texfamily::flush_cpu_locked`).
use crate::startup_prim_texfamily::{NativeImage, publish_upload_layout};
use crate::stream_upload::{AccessScope, ImageTarget, UploadCopy, UploadError, with_eager_texture_upload};
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::Arc;

/// Tight bytes of one level for `layers` layers (packed rows, consecutive layers).
fn level_bytes(target: &NativeImage, level: u32, layers: u32) -> Result<usize> {
    let extent = crate::stream_upload::image_mip_extent(target.extent, level);
    let (packed, _) = crate::stream_upload::packed_image_layout(target.format, extent, layers)
        .map_err(|e| anyhow::anyhow!("CPU image level {level} layout: {e}"))?;
    Ok(packed)
}

/// Split a tight seed in the stock source order of `02253D90` (per layer, levels 0..n in
/// order) into per-level spans of all layers. A seed of the mip-0 span seeds level 0 only (one
/// layer or a volume, as the seed rule admits); the other levels start zeroed.
fn split_seed(target: &NativeImage, pixels: &[u8]) -> Result<Vec<Vec<u8>>> {
    let layers = target.layers as usize;
    let per_layer: Vec<usize> = (0..target.mips).map(|m| level_bytes(target, m, 1)).collect::<Result<_>>()?;
    let stride: usize = per_layer.iter().sum();
    let chain = stride * layers;
    let mut levels: Vec<Vec<u8>> = per_layer.iter().map(|&b| Vec::with_capacity(b * layers)).collect();
    if pixels.len() == chain {
        for layer in 0..layers {
            let mut at = layer * stride;
            for (level, &bytes) in per_layer.iter().enumerate() {
                levels[level].extend_from_slice(&pixels[at..at + bytes]);
                at += bytes;
            }
        }
    } else {
        ensure!(pixels.len() == per_layer[0] * layers && (layers == 1 || target.mips == 1),
            "initial CPU image span {} is neither the packed {:?} chain {chain} nor its mip-0 span",
            pixels.len(), target.format);
        levels[0].extend_from_slice(pixels);
        for (level, &bytes) in per_layer.iter().enumerate().skip(1) {
            levels[level].resize(bytes * layers, 0);
        }
    }
    Ok(levels)
}

/// Submit tight levels `0..levels.len()` (all layers each) and publish the whole-image layout.
/// `rewrite`: the image may hold earlier content that queued work samples; the whole image is
/// replaced, so its old layout is discarded (UNDEFINED) after every prior use on this queue.
fn submit_levels(image: usize, target: &Arc<NativeImage>, levels: &[Vec<u8>], rewrite: bool) -> Result<()> {
    ensure!(!target.depth && target.usage.contains(vk::ImageUsageFlags::TRANSFER_DST)
        && levels.len() == target.mips as usize && target.layers >= 1,
        "CPU image upload needs every level of a transferable colour image ({} of {} levels, usage {:?})",
        levels.len(), target.mips, target.usage);
    for (level, bytes) in levels.iter().enumerate() {
        let packed = level_bytes(target, level as u32, target.layers)?;
        ensure!(packed == bytes.len(), "CPU image level {level}: {} bytes, packed {:?} size {packed}", bytes.len(), target.format);
    }
    with_eager_texture_upload(|_, _, _, _, q| {
        q.collect()?;
        let arena = q.arena();
        let alignment = crate::stream_upload::texel_block(target.format)
            .ok_or(UploadError::Invalid("unsupported CPU image format"))?.2.max(4);
        let staging = loop {
            let result = levels
                .iter()
                .map(|bytes| arena.reserve(bytes.len(), alignment)?.fill(bytes))
                .collect::<std::result::Result<Vec<_>, _>>();
            match result {
                Ok(staging) => break staging,
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => {},
                Err(e) => return Err(e.into()),
            }
        };
        let layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        // A rewrite orders the copy after every earlier use of the image on this queue
        // (sampling of the previous content by frames already submitted).
        let before = if rewrite {
            AccessScope { stages: vk::PipelineStageFlags2::ALL_COMMANDS, access: vk::AccessFlags2::MEMORY_WRITE }
        } else {
            AccessScope::NONE
        };
        let mut batch: Vec<_> = staging
            .into_iter()
            .enumerate()
            .map(|(level, lease)| UploadCopy::Image(lease, ImageTarget {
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
                after: AccessScope {
                    stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                },
                owner: target.clone(),
            }))
            .collect();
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

pub(super) fn upload(image: usize, target: &Arc<NativeImage>, source: usize, len: usize) -> Result<()> {
    ensure!(!target.depth && target.mips >= 1 && target.layers >= 1
        && target.usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
        "initial CPU image needs a transferable color image");
    // The producer admits the tight chain (or mip 0) over every layer (layer-major, the stock
    // source order of 02253D90). For a volume, extent.depth is the whole Z range and there is
    // one layer; zero BufferImageCopy row/image pitches use tightly packed texel rows and
    // consecutive layers. A mismatch must not reach the staging lease.
    // Take ownership of the bytes before returning to the producer, which frees its source.
    let mut pixels = vec![0; len];
    sv_core::startup_title_memory::read_title_memory(source as *const u8, &mut pixels)?;
    let levels = split_seed(target, &pixels)?;
    submit_levels(image, target, &levels, false)
}

/// r225: upload a CPU-locked staging span (already detiled into tight levels) over the whole
/// image. Registered as the texfamily `CpuLockUpload`.
pub(super) fn upload_cpu_locked(image: usize, target: &Arc<NativeImage>, levels: &[Vec<u8>]) -> Result<()> {
    submit_levels(image, target, levels, true)
}
