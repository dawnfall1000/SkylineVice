//! Native mip-generation owner (r27-t3).
//!
//! One owner for every engine "generate the mip chain of this texture" call. The
//! engine decision is `(texture wrapper, first source mip)`; the console half is
//! the compute arm at ELF `01987BE0` (per-mip views, gfx-context vtable
//! `+0x288/+0x2c0/+0xb8/+0xd8/+0x98/+0x68/+0x168`, dispatch) and the library arm at
//! ELF `08540930` (per-mip colour targets). Both take `rdi = wrapper`,
//! `esi = first source mip` and are reached from:
//!
//! * `01987B40` (GenerateMips entry; callers `01985A41/01986435` deferred-lighting
//!   child, `02D745F2/0647668A/064778FF` C26 LUT preparation) which sends
//!   eligible textures (`im` present, backing usage `& 0x80`, both extents >= 16,
//!   type 1 or 2) to `01987BE0` via `01987B6D` and everything else to `08540930`
//!   via `01987BA4`;
//! * `02BB7418` (a five-slot loop) which calls `01987BE0` at `02BB747C` or
//!   `08540930` at `02BB76B5` with the same predicate.
//!
//! Hooking both entries covers every route. The native effect is: levels
//! `first+1 ..= levels-1` are written from the level above by a linear blit over
//! all layers/slices (stock: `lzcnt`-bounded last level, `[backing+0x42]-1`).
//!
//! Evidence (static, ELF): backing fields read by `01987BE0` are `+0x0E` usage,
//! `+0x38/+0x3A` width/height, `+0x3C` depth-or-layers, `+0x3E` type (1 = 2D,
//! 2 = cube/array, 3 = volume), `+0x42` mip count; the native image is resolved
//! by the same backing identity as the COPY owner (`owners::copy_image`). Limits:
//! the compute kernel's filter is not recovered, so the blit is a box-equivalent
//! linear 2:1 reduction (exact for power-of-two extents) and depth aspects, formats
//! without linear blit support and untracked base levels are refused loudly.
use super::{CTX_DEFERRED, CTX_WORK, NATIVE, STOCK, owners, rd};
use crate::startup_reader_chokes::{self as chokes, ImageUse, NativeBinding};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

/// Stock backing offsets (see module docs).
const B_USAGE: usize = 0x0E;
const B_WIDTH: usize = 0x38;
const B_HEIGHT: usize = 0x3A;
const B_DEPTH: usize = 0x3C;
const B_TYPE: usize = 0x3E;
const B_MIPS: usize = 0x42;

/// Pure level plan: the `(src, dst)` level pairs and their extents.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Step {
    pub src: u32,
    pub dst: u32,
    pub src_extent: vk::Extent3D,
    pub dst_extent: vk::Extent3D,
}

fn level(extent: vk::Extent3D, mip: u32) -> vk::Extent3D {
    vk::Extent3D {
        width: (extent.width >> mip).max(1),
        height: (extent.height >> mip).max(1),
        depth: (extent.depth >> mip).max(1),
    }
}

pub(super) fn plan(extent: vk::Extent3D, mips: u32, first: u32) -> Vec<Step> {
    (first.saturating_add(1)..mips)
        .map(|dst| Step {
            src: dst - 1,
            dst,
            src_extent: level(extent, dst - 1),
            dst_extent: level(extent, dst),
        })
        .collect()
}

fn offset(e: vk::Extent3D) -> [vk::Offset3D; 2] {
    [
        vk::Offset3D { x: 0, y: 0, z: 0 },
        vk::Offset3D { x: e.width as i32, y: e.height as i32, z: e.depth as i32 },
    ]
}

fn level_barrier(
    rec: &chokes::Recording<'_>,
    image: vk::Image,
    layers: u32,
    first: u32,
    count: u32,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
) {
    let (src_access, dst_access) = if from == vk::ImageLayout::TRANSFER_DST_OPTIMAL {
        (vk::AccessFlags2::TRANSFER_WRITE, vk::AccessFlags2::TRANSFER_READ)
    } else {
        // Read -> write restore: execution dependency only (no hazard on reads).
        (vk::AccessFlags2::empty(), vk::AccessFlags2::TRANSFER_WRITE)
    };
    let barrier = vk::ImageMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
        .src_access_mask(src_access)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
        .dst_access_mask(dst_access)
        .old_layout(from)
        .new_layout(to)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: first,
            level_count: count,
            base_array_layer: 0,
            layer_count: layers,
        });
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().image_memory_barriers(std::slice::from_ref(&barrier)),
        );
    }
}

/// Returns `STOCK` (unclaimed: stock texture), `NATIVE`, or an error (focused stop).
pub(crate) unsafe fn mipgen_entry(image: usize, wrapper: usize, first: u32) -> Result<u32> {
    ensure!(wrapper != 0, "null mip-generation texture");
    let backing = unsafe { rd::<usize>(wrapper + 8) };
    ensure!(backing != 0, "mip-generation wrapper {wrapper:#x} has no backing");
    // Unclaimed callers replay stock: no native image behind this backing.
    let Some(target) = (unsafe { owners::copy_image(image, backing)? }) else {
        return Ok(STOCK);
    };
    let NativeBinding::Image { extent, .. } = &target.binding else {
        bail!("mip-generation texture {backing:#x} resolved to a native buffer");
    };
    // Engine fields must describe the same chain the native image carries.
    let (w, h, depth, kind, levels) = unsafe {
        (
            rd::<u16>(backing + B_WIDTH) as u32,
            rd::<u16>(backing + B_HEIGHT) as u32,
            rd::<u16>(backing + B_DEPTH) as u32,
            rd::<u8>(backing + B_TYPE),
            rd::<u16>(backing + B_MIPS) as u32,
        )
    };
    let volume = kind == 3;
    ensure!(
        matches!(kind, 1..=3) && target.volume == volume,
        "mip generation type {kind} differs from the native image (volume={})",
        target.volume
    );
    ensure!(
        extent.width == w
            && extent.height == h
            && (!volume || extent.depth == depth)
            && (volume || (extent.depth == 1 && target.layers == depth.max(1)))
            && target.mips == levels,
        "mip generation engine shape {w}x{h}x{depth} mips {levels} differs from native {extent:?} layers {} mips {}",
        target.layers,
        target.mips
    );
    let (mips, layers) = (target.mips, target.layers);
    let binding = target.binding.clone();
    unsafe { mipgen_native(image, &binding, mips, layers, first, Some((backing, usage_word_of(backing)))) }
}

unsafe fn usage_word_of(backing: usize) -> u16 {
    unsafe { rd::<u16>(backing + B_USAGE) }
}

/// Native-image half shared by every caller whose engine texture is a native image: the
/// stock-wrapper route (`mipgen_entry`), the deferred-lighting child fields and the armed C26
/// bank cells (the last two have a null wrapper: the native owner holds the image).
/// `stock` is `(backing, usage word)` for diagnostics only.
pub(crate) unsafe fn mipgen_native(
    image: usize,
    binding: &NativeBinding,
    mips: u32,
    layers: u32,
    first: u32,
    stock: Option<(usize, u16)>,
) -> Result<u32> {
    let NativeBinding::Image { image: handle, extent, usage, range, format, .. } = binding else {
        bail!("mip generation target is a native buffer");
    };
    let (handle, format, usage) = (*handle, *format, *usage);
    ensure!(
        range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0
            && range.base_array_layer == 0,
        "mip generation of a non-colour or partial-range image (depth/stencil downsample semantics not recovered)"
    );
    let usage_word = stock.map_or(0, |(_, w)| w);
    let steps = plan(*extent, mips, first);
    if steps.is_empty() {
        return Ok(NATIVE); // stock: `je 01988459` (nothing past the first source level)
    }
    ensure!(
        first < mips,
        "first source mip {first} outside the chain ({mips} levels)"
    );
    ensure!(
        usage.contains(vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST),
        "native image lacks transfer usage for mip generation ({usage:?}, usage word {usage_word:#x})"
    );
    let need = vk::FormatFeatureFlags::BLIT_SRC
        | vk::FormatFeatureFlags::BLIT_DST
        | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR;
    let have = crate::vk_device::with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_format_properties(physical, format) }.optimal_tiling_features)
    })?;
    ensure!(
        have.contains(need),
        "format {format:?} cannot be linearly blitted for mip generation ({have:?})"
    );
    ensure!(
        chokes::tracked_upload_layout(image, handle)?.is_some(),
        "mip generation over a never-written native image {handle:?} (producer must adopt its layout)"
    );
    let (_tls, live_ctx) = unsafe { chokes::startup_reader_deferred::guest_thread_context(image) };
    ensure!(
        live_ctx == 0 || unsafe { rd::<u32>(live_ctx + CTX_DEFERRED) } == 0,
        "mip generation with pending deferred renderer operations"
    );
    let binding = binding.clone();
    chokes::with_recording(image, &mut |rec| {
        chokes::use_image(rec, image, &binding, ImageUse::TransferDst)?;
        let regions = |s: &Step| {
            vk::ImageBlit::default()
                .src_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: s.src,
                    base_array_layer: 0,
                    layer_count: layers,
                })
                .src_offsets(offset(s.src_extent))
                .dst_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: s.dst,
                    base_array_layer: 0,
                    layer_count: layers,
                })
                .dst_offsets(offset(s.dst_extent))
        };
        for step in &steps {
            level_barrier(
                rec,
                handle,
                layers,
                step.src,
                1,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            );
            let region = regions(step);
            unsafe {
                rec.device.cmd_blit_image(
                    rec.command,
                    handle,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    handle,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    std::slice::from_ref(&region),
                    vk::Filter::LINEAR,
                );
            }
        }
        // Restore the whole image to the tracked TRANSFER_DST layout.
        let last = steps.last().map_or(first, |s| s.dst);
        level_barrier(
            rec,
            handle,
            layers,
            first,
            last - first,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        );
        // vkCmdBlitImage executes in the BLIT stage, which `use_image`'s COPY stage
        // does not cover: publish ALL_TRANSFER as the last write for the next user.
        chokes::adopt_layout(
            image,
            handle,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::PipelineStageFlags2::ALL_TRANSFER,
            vk::AccessFlags2::TRANSFER_WRITE,
        )?;
        Ok(())
    })
    .context("native mip generation recording")?;
    if live_ctx != 0 {
        unsafe { (live_ctx as *mut u8).add(CTX_WORK).write(1) };
    }
    Ok(NATIVE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(w: u32, h: u32, d: u32) -> vk::Extent3D {
        vk::Extent3D { width: w, height: h, depth: d }
    }

    #[test]
    fn lut_chain_from_level_zero() {
        // C26 LUT 0D6FF3F8: 128x128, 7 mips.
        let p = plan(e(128, 128, 1), 7, 0);
        assert_eq!(p.len(), 6);
        assert_eq!((p[0].src, p[0].dst, p[0].dst_extent), (0, 1, e(64, 64, 1)));
        assert_eq!(p[5].dst_extent, e(2, 2, 1));
    }

    #[test]
    fn extents_clamp_to_one_and_volumes_shrink_depth() {
        let p = plan(e(8, 2, 4), 4, 1);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].src_extent, e(4, 1, 2));
        assert_eq!(p[1].dst_extent, e(1, 1, 1));
    }

    #[test]
    fn nothing_to_do_past_the_last_level() {
        assert!(plan(e(64, 64, 1), 3, 2).is_empty());
        assert!(plan(e(64, 64, 1), 1, 0).is_empty());
        assert!(plan(e(64, 64, 1), 3, u32::MAX).is_empty());
    }
}
