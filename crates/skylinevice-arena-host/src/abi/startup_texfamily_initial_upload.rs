//! Cold CPU image initialization for the shared texfamily backing producer, and (r225) the
//! per-frame upload of CPU-locked staging spans (`startup_prim_texfamily::flush_cpu_locked`).
use crate::startup_prim_texfamily::{NativeImage, publish_upload_layout};
use crate::stream_upload::{AccessScope, ImageTarget, UploadCopy, UploadError, with_eager_texture_upload};
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_vkcore::vk_upload_ring::UploadPoint;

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
    split_seed_bytes(&per_layer, layers, pixels)
}

fn split_seed_bytes(per_layer: &[usize], layers: usize, pixels: &[u8]) -> Result<Vec<Vec<u8>>> {
    ensure!(!per_layer.is_empty() && layers > 0, "empty initial image layout");
    let stride = per_layer.iter().try_fold(0usize, |total, &n| total.checked_add(n))
        .ok_or_else(|| anyhow::anyhow!("initial image chain size overflow"))?;
    let chain = stride.checked_mul(layers).ok_or_else(|| anyhow::anyhow!("initial image layer size overflow"))?;
    let sizes = per_layer.iter().map(|&n| n.checked_mul(layers)
        .ok_or_else(|| anyhow::anyhow!("initial image level size overflow"))).collect::<Result<Vec<_>>>()?;
    let mut levels: Vec<Vec<u8>> = sizes.iter().map(|&b| Vec::with_capacity(b)).collect();
    if pixels.len() == chain {
        for layer in 0..layers {
            let mut at = layer * stride;
            for (level, &bytes) in per_layer.iter().enumerate() {
                levels[level].extend_from_slice(&pixels[at..at + bytes]);
                at += bytes;
            }
        }
    } else {
        ensure!(pixels.len() == sizes[0] && (layers == 1 || per_layer.len() == 1),
            "initial CPU image span {} is neither the packed chain {chain} nor its mip-0 span",
            pixels.len());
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
fn submit_levels(image: usize, target: &Arc<NativeImage>, levels: &[Vec<u8>], rewrite: bool) -> Result<UploadPoint> {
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
        let point = loop {
            match unsafe { q.submit(&mut batch) } {
                Ok(point) => break point,
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => {},
                Err(e) => return Err(e.into()),
            }
        };
        publish_upload_layout(image, target.image, Some(layout))?;
        Ok(point)
    })
}

/// Legacy fixture adapter: never creates a world readiness publication.
pub(super) fn upload(image: usize, target: &Arc<NativeImage>, source: usize, len: usize) -> Result<()> {
    upload_tracked(image, target, source, len).map(|_| ())
}

/// Return the actual queued submission point without waiting or guessing readiness.
pub(super) fn upload_tracked(image: usize, target: &Arc<NativeImage>, source: usize, len: usize) -> Result<UploadPoint> {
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
    submit_levels(image, target, levels, true).map(|_| ())
}

#[cfg(test)]
mod world_seed_order_tests {
    use super::*;

    #[test]
    fn full_chain_keeps_layer_major_source_offsets() {
        let source = [10, 11, 12, 13, 14, 20, 21, 22, 23, 24];
        let levels = split_seed_bytes(&[4, 1], 2, &source).unwrap();
        assert_eq!(levels, vec![vec![10, 11, 12, 13, 20, 21, 22, 23], vec![14, 24]]);
        assert!(split_seed_bytes(&[4, 1], 2, &source[..8]).is_err());
    }

    #[test]
    fn mip0_seeds_only_single_layer_remainder_is_owned_zeroes() {
        assert_eq!(split_seed_bytes(&[4, 1], 1, &[1, 2, 3, 4]).unwrap(), vec![vec![1, 2, 3, 4], vec![0]]);
        assert!(split_seed_bytes(&[4, 1], 1, &[1, 2, 3]).is_err());
        // Capacity normalization happens at the producer. This boundary must
        // never read a tail in an accidentally unnormalized upload request.
        assert!(split_seed_bytes(&[4], 1, &[1, 2, 3, 4, 99]).is_err());
        assert!(split_seed_bytes(&[usize::MAX, 1], 1, &[]).is_err());
        assert!(split_seed_bytes(&[usize::MAX], 2, &[]).is_err());
    }
}
