//! Transfer arms of RendererCopyRegion (ELF 0026A900), before console-address/DMA preparation.
use super::{
    chokes, deferred_pending, owners, rd, record_without_context, upload, ActiveRecorder, CopyImage,
    NativeBinding, Region, OBJECT_KIND,
};
use crate::startup_prim_misc;
use crate::startup_prim_rawview::RootBacking;
use crate::startup_prim_texfamily;
use crate::startup_toolkit_ops::{self as toolkit, BufferRange};
use anyhow::{ensure, Context, Result};
use ash::vk;

/// A context copy records on that context's deferred frame owner; a null-context copy
/// (native render job) on the thread's active native recording, refused by name without one.
fn record_on_owner(
    image: usize,
    ctx: usize,
    active: ActiveRecorder,
    work: &mut dyn FnMut(&mut chokes::Recording<'_>) -> Result<()>,
) -> Result<()> {
    if ctx == 0 {
        return record_without_context(image, active, work);
    }
    ensure!(
        crate::host_services::deferred_recorder(image, ctx, work)?,
        "copy has no frame recording for this context"
    );
    Ok(())
}

fn bounds(offset: u64, size: u64, capacity: u64) -> Result<()> {
    ensure!(
        offset.checked_add(size).is_some_and(|end| end <= capacity),
        "copy range outside engine backing"
    );
    Ok(())
}

pub fn buffer_root(image: usize, object: usize) -> Result<Option<RootBacking>> {
    if let Some(root) = crate::host_services::copy_buffer_root(image, object) {
        return Ok(Some(root));
    }
    // Every native root registry (grid roots of any caller, rawview pool, ...)
    // through the single root front: a RendererCopyRegion between two native
    // grid roots (type 64 06F70870, r447b: Row189 template rotation) has no
    // G5/C08 identity and otherwise fell to the texture path.
    if let Some(root) = crate::startup_prim_rawview::resolve_root(image, object)? {
        return Ok(Some(root));
    }
    Ok(
        startup_prim_misc::copy_root(image, object)?.map(|(lease, size)| RootBacking {
            buffer: lease.handle(),
            base: 0,
            size,
            generation: 0,
            lease,
        }),
    )
}

fn copy_window(root: &RootBacking, offset: u64, size: u64) -> Result<BufferRange> {
    bounds(offset, size, root.size)?;
    let absolute = root
        .base
        .checked_add(offset)
        .context("copy base plus offset overflows")?;
    absolute
        .checked_add(size)
        .context("copy absolute end overflows")?;
    Ok(BufferRange {
        buffer: root.buffer,
        offset: absolute,
        size: root.size - offset,
    })
}

/// The Toolkit's post-copy dependency handles the next same-lane operation.
/// The pre-copy dependency orders earlier reads/writes before any overwrite
/// and earlier writes before the raw-copy read. No queue ownership changes.
fn before_copy(rec: &chokes::Recording<'_>) {
    let barrier = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COPY)
        .dst_access_mask(vk::AccessFlags2::TRANSFER_READ | vk::AccessFlags2::TRANSFER_WRITE);
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(std::slice::from_ref(&barrier)),
        );
    }
}

/// Copy engine CPU bytes to an already-resolved root on the caller's recording.
/// Does not inspect guest context, choose a recorder, or retain guest memory.
pub fn record_cpu_buffer_copy(
    image: usize,
    root: &RootBacking,
    offset: u64,
    bytes: &[u8],
    rec: &mut chokes::Recording<'_>,
) -> Result<()> {
    record_cpu_buffer_copy_with(root, offset, bytes, rec, |bytes| {
        upload(image, bytes, vk::BufferUsageFlags::TRANSFER_SRC)
    })?;
    crate::startup_rawview_pool::note_recorded_copy(image, None, root.buffer)
}

fn record_cpu_buffer_copy_with(
    root: &RootBacking,
    offset: u64,
    bytes: &[u8],
    rec: &mut chokes::Recording<'_>,
    stage: impl FnOnce(&[u8]) -> Result<super::BufferSlice>,
) -> Result<()> {
    let staging = stage_cpu(root, offset, bytes, stage)?;
    let source = BufferRange {
        buffer: staging.buffer,
        offset: staging.offset,
        size: staging.range,
    };
    let size = bytes.len() as u64;
    let target = validate_buffer_copy(root, offset, &source, size)?;
    record_buffer_copy(rec, &source, &target, size, &staging.lease, &root.lease)
}

fn stage_cpu(
    root: &RootBacking,
    offset: u64,
    bytes: &[u8],
    stage: impl FnOnce(&[u8]) -> Result<super::BufferSlice>,
) -> Result<super::BufferSlice> {
    let size = bytes.len() as u64;
    ensure!(
        (1..=u64::from(u32::MAX)).contains(&size),
        "unsupported DMA size"
    );
    bounds(offset, size, root.size)?;
    stage(bytes)
}

fn validate_buffer_copy(
    to: &RootBacking,
    offset: u64,
    source: &BufferRange,
    size: u64,
) -> Result<BufferRange> {
    bounds(offset, size, to.size)?;
    ensure!(
        size <= source.size && source.offset.checked_add(size).is_some(),
        "invalid transfer source range"
    );
    let target = copy_window(to, offset, size)?;
    ensure!(
        source.buffer != target.buffer
            || source.offset + size <= target.offset
            || target.offset + size <= source.offset,
        "raw copy has overlapping buffer ranges"
    );
    Ok(target)
}

fn record_buffer_copy(
    rec: &mut chokes::Recording<'_>,
    source: &BufferRange,
    target: &BufferRange,
    size: u64,
    source_lease: &chokes::Lease,
    target_lease: &chokes::Lease,
) -> Result<()> {
    // Vulkan Copies: vkCmdCopyBuffer-{size-00115,size-00116,pRegions-00117}
    // requires in-bounds, non-overlapping regions. The pre-copy barrier orders
    // prior uses; Toolkit's range barrier makes transfer writes visible to
    // the next use (Vulkan Synchronization: memory dependencies).
    (rec.retain)(source_lease.clone())?;
    (rec.retain)(target_lease.clone())?;
    before_copy(rec);
    toolkit::copy_buffer(rec, source, target, size)?;
    Ok(())
}

fn texture_box(region: &Region, extent: vk::Extent3D) -> Result<(vk::Offset3D, vk::Extent3D)> {
    let [x, y, z, end_x, end_y, end_z] = region.bounds;
    ensure!(
        z == 0
            && end_z <= 1
            && x < end_x
            && y < end_y
            && end_x <= extent.width
            && end_y <= extent.height,
        "CPU source upload outside its base-mip 2D box"
    );
    Ok((
        vk::Offset3D {
            x: i32::try_from(x)?,
            y: i32::try_from(y)?,
            z: 0,
        },
        vk::Extent3D {
            width: end_x - x,
            height: end_y - y,
            depth: 1,
        },
    ))
}

unsafe fn image_upload(
    image: usize,
    ctx: usize,
    active: ActiveRecorder,
    src: usize,
    d: &Region,
    target: CopyImage,
    bpp: u32,
) -> Result<()> {
    let NativeBinding::Image {
        image: handle,
        extent,
        usage,
        range,
        ..
    } = &target.binding
    else {
        unreachable!()
    };
    ensure!(
        !target.volume
            && target.mips == 1
            && target.layers == 1
            && extent.depth == 1
            && range.base_mip_level == 0
            && range.base_array_layer == 0
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
        "CPU texture copy requires a single native base plane with transfer usage"
    );
    ensure!(
        matches!(d.subresource, 0 | u32::MAX)
            && unsafe { rd::<u16>(d.object + 0xc) } & 0xfff == bpp as u16,
        "CPU texture copy element-width mismatch"
    );
    let (offset, copied) = texture_box(d, *extent)?;
    let full = offset.x == 0 && offset.y == 0 && copied == *extent;
    let row = (copied.width as usize)
        .checked_mul(bpp as usize)
        .context("CPU upload row overflow")?;
    let rows = copied.height as usize;
    let pitch = unsafe { rd::<u32>(src + 0x18) } as usize;
    ensure!(
        rows == 1 || pitch >= row,
        "CPU upload pitch below row width"
    );
    let ptr = unsafe { rd::<usize>(src + 8) };
    let span = (rows - 1)
        .checked_mul(pitch)
        .and_then(|n| n.checked_add(row))
        .context("CPU upload span overflow")?;
    ensure!(
        ptr != 0 && span <= isize::MAX as usize && ptr.checked_add(span).is_some(),
        "invalid CPU upload source"
    );
    let mut packed = Vec::new();
    packed.try_reserve_exact(row.checked_mul(rows).context("CPU upload size overflow")?)?;
    for i in 0..rows {
        packed.extend_from_slice(unsafe {
            std::slice::from_raw_parts((ptr + i * pitch) as *const u8, row)
        });
    }
    let staging = upload(image, &packed, vk::BufferUsageFlags::TRANSFER_SRC)?;
    ensure!(
        staging.offset % u64::from(bpp.max(4)) == 0 && staging.range >= packed.len() as u64,
        "invalid staging slice"
    );
    record_on_owner(image, ctx, active, &mut |rec| {
        ensure!(
            full || chokes::tracked_upload_layout(image, *handle)?.is_some(),
            "partial upload into an uninitialized image"
        );
        (rec.retain)(staging.lease.clone())?;
        chokes::use_image(rec, image, &target.binding, chokes::ImageUse::TransferDst)?;
        let layers = vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1);
        let region = vk::BufferImageCopy::default()
            .buffer_offset(staging.offset)
            .image_subresource(layers)
            .image_offset(offset)
            .image_extent(copied);
        unsafe {
            rec.device.cmd_copy_buffer_to_image(
                rec.command,
                staging.buffer,
                *handle,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                std::slice::from_ref(&region),
            );
        }
        Ok(())
    })
}

pub(super) unsafe fn try_copy(
    image: usize,
    ctx: usize,
    dst: usize,
    src: usize,
    d: &Region,
    s: &Region,
    active: ActiveRecorder,
    caller: usize,
) -> Result<bool> {
    let cpu = s.kind == 1;
    let d_root = buffer_root(image, d.object)?;
    let s_root = if cpu {
        None
    } else {
        buffer_root(image, s.object)?
    };
    if d_root.is_none() && s_root.is_none() {
        if cpu {
            if let Some(backing) = startup_prim_texfamily::resolve_backing(image, d.object) {
                ensure!(
                    backing.desc.kind == 1 && backing.desc.samples == 0,
                    "CPU texture copy shape not lowered"
                );
                // The original CPU arm reads engine linear rows, then uses a
                // raw storage alias to write their bytes. Exclude compressed,
                // remapped and multi-plane formats from the byte-identity arm.
                let format = sv_vkcore::vk_formats::engine_format_to_vk(backing.desc.fmt, 0)
                    .context("unknown CPU texture upload format")?;
                ensure!(
                    format.format == backing.image.format
                        && format.block_extent
                            == vk::Extent3D {
                                width: 1,
                                height: 1,
                                depth: 1
                            }
                        && [1, 2, 4, 8, 16].contains(&format.bytes_per_block),
                    "CPU texture upload format has no byte identity"
                );
                ensure!(
                    !unsafe { deferred_pending(ctx) },
                    "CPU texture upload with pending deferred operations"
                );
                let target = unsafe { owners::copy_image(image, d.object)? }
                    .context("texture backing retired during copy")?;
                unsafe { image_upload(image, ctx, active, src, d, target, format.bytes_per_block)? };
                return Ok(true);
            }
        }
        return Ok(false);
    }

    ensure!(
        d.object != 0 && unsafe { rd::<u16>(d.object + OBJECT_KIND) } & 0x1f80 != 0x980,
        "misc buffer copy selected a texture destination"
    );
    ensure!(
        !unsafe { deferred_pending(ctx) },
        "buffer copy with pending deferred operations"
    );
    let to = d_root.context("native buffer copy has a stock destination")?;
    let size_dst = to.size;
    let dst_offset = unsafe { rd::<u64>(dst + 0x10) };
    let mut patch_words = None;
    let (source, size, source_lease): (_, _, chokes::Lease) = if cpu {
        let size = unsafe { rd::<u64>(src + 0x10) };
        ensure!(
            (1..=u64::from(u32::MAX)).contains(&size),
            "unsupported DMA size"
        );
        bounds(dst_offset, size, size_dst)?;
        let ptr = unsafe { rd::<usize>(src + 8) };
        ensure!(
            ptr != 0 && ptr.checked_add(size as usize).is_some(),
            "invalid DMA source"
        );
        let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, size as usize) };
        // 013451AD..0134520E transfers count*4 bytes out of the
        // engine job's temporary work list. The destination's +18h
        // backing is not updated by this transfer. Retain the same
        // input for descriptor indexing, never the temporary pointer.
        if caller.checked_sub(image) == Some(super::PE_SHIFT + 0x0134_520E) && dst_offset == 0 {
            patch_words = Some(std::sync::Arc::<[u8]>::from(bytes));
        }
        // Keep legacy staging and validation before the deferred recorder.
        let staging = stage_cpu(&to, dst_offset, bytes, |bytes| {
            upload(image, bytes, vk::BufferUsageFlags::TRANSFER_SRC)
        })?;
        (
            BufferRange {
                buffer: staging.buffer,
                offset: staging.offset,
                size: staging.range,
            },
            size,
            staging.lease,
        )
    } else {
        let from = s_root.context("native buffer copy has a stock source")?;
        let size_src = from.size;
        ensure!(
            unsafe { rd::<u16>(s.object + OBJECT_KIND) } & 0x1f80 != 0x980,
            "raw buffer copy selected a texture source"
        );
        let requested = unsafe { rd::<u64>(src + 0x18) };
        let size = if requested == u64::MAX {
            size_src.min(size_dst)
        } else {
            requested
        };
        let offset = unsafe { rd::<u64>(src + 0x10) };
        // 26B06F masks byte count to 24 bits and the descriptors use 16-byte
        // blocks. Until the shader's tail handling is established, copy only
        // ranges with an exact stock encoding (no rounding or truncation).
        ensure!(
            size != 0 && size <= 0xfffff0 && (size | offset | dst_offset) % 16 == 0,
            "raw copy is not an exact 16-byte block range"
        );
        (copy_window(&from, offset, size)?, size, from.lease)
    };
    let target = validate_buffer_copy(&to, dst_offset, &source, size)?;
    record_on_owner(image, ctx, active, &mut |rec| {
        record_buffer_copy(rec, &source, &target, size, &source_lease, &to.lease)?;
        // Release the raw-view pool lock before taking the misc owner lock.
        crate::startup_rawview_pool::note_recorded_copy(image, Some(d.object), to.buffer)?;
        startup_prim_misc::note_recorded_copy(image, d.object, to.buffer, rec.key, patch_words.clone())
    })?;
    Ok(true)
}

#[cfg(all(test, feature = "fixture-support"))]
#[path = "startup_copy_transfer_fixture.rs"]
mod fixture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_refuses_overflow_and_crossing_the_root() {
        assert!(bounds(16, 8, 24).is_ok());
        assert!(bounds(16, 9, 24).is_err());
        assert!(bounds(u64::MAX, 1, u64::MAX).is_err());
    }

    #[test]
    fn copy_window_applies_the_slice_base_after_logical_bounds() {
        let root = RootBacking {
            buffer: vk::Buffer::null(),
            base: 0x400,
            size: 0x80,
            generation: 1,
            lease: std::sync::Arc::new(()),
        };
        let range = copy_window(&root, 0x10, 0x70).unwrap();
        assert_eq!((range.offset, range.size), (0x410, 0x70));
        assert!(copy_window(&root, 0x10, 0x71).is_err());
    }

    #[test]
    fn cpu_box_is_narrowed_without_unsigned_underflow() {
        let mut d = Region {
            kind: 0,
            object: 1,
            bounds: [2, 1, 0, 6, 3, 1],
            subresource: 0,
        };
        let image = vk::Extent3D {
            width: 6,
            height: 4,
            depth: 1,
        };
        let (offset, extent) = texture_box(&d, image).unwrap();
        assert_eq!(
            (offset.x, offset.y, extent.width, extent.height),
            (2, 1, 4, 2)
        );
        d.bounds[3] = 1;
        assert!(texture_box(&d, image).is_err());
    }
}
