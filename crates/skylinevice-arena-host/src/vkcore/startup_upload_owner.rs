//! RendererCopyRegion CPU-source lowering. Backings come from their existing
//! native owners; a console address or descriptor is never a native identity.
use crate::startup_reader_chokes::{self as chokes, ImageUse, NativeBinding, Recording};
use crate::stream_upload::{AccessScope, FilledLease, UploadArena};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Key {
    pub image: usize,
    pub object: usize,
    pub generation: u64,
}

#[derive(Clone)]
pub(crate) enum Destination {
    /// A native device-local buffer range created with TRANSFER_DST usage.
    /// The owner supplies exact preceding and following engine access scopes.
    Buffer {
        binding: NativeBinding,
        before: AccessScope,
        after: AccessScope,
    },
    /// A native device-local, single-sample, one-mip, one-layer 2D color image.
    /// Owner validated engine format, TRANSFER_DST features and byte identity:
    /// the CPU copy is packed texel bytes, not compressed or PS5-tiled input.
    Image {
        binding: NativeBinding,
        texel_bytes: u32,
    },
}

type Registry = HashMap<(usize, usize), (u64, Destination)>;
static DESTINATIONS: OnceLock<Mutex<Registry>> = OnceLock::new();
fn destinations() -> &'static Mutex<Registry> {
    DESTINATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// # Safety
/// Register only live engine objects, with the usage, native queue ownership,
/// backing identity, and resource properties in `Destination` proven. Retire
/// before the object address may be recycled or the Vulkan device destroyed.
#[allow(dead_code)] // called by destination owners upon enrollment
pub(crate) unsafe fn register(key: Key, destination: Destination) -> Result<()> {
    ensure!(
        key.image != 0 && key.object != 0 && key.generation != 0,
        "invalid upload key"
    );
    match &destination {
        Destination::Buffer {
            binding: NativeBinding::Buffer { buffer, range, .. },
            after,
            ..
        } => {
            ensure!(
                *buffer != vk::Buffer::null()
                    && *range != 0
                    && !after.stages.is_empty()
                    && !after.access.is_empty(),
                "invalid native buffer upload owner"
            );
        }
        Destination::Image {
            binding:
                NativeBinding::Image {
                    image,
                    extent,
                    usage,
                    range,
                    ..
                },
            texel_bytes,
        } => {
            ensure!(
                *image != vk::Image::null()
                    && usage.contains(vk::ImageUsageFlags::TRANSFER_DST)
                    && range.aspect_mask == vk::ImageAspectFlags::COLOR
                    && range.base_mip_level == 0
                    && range.level_count == 1
                    && range.base_array_layer == 0
                    && range.layer_count == 1
                    && extent.width != 0
                    && extent.height != 0
                    && extent.depth == 1
                    && [1, 2, 4, 8, 16].contains(texel_bytes),
                "unsupported native CPU image upload owner"
            );
        }
        _ => bail!("upload destination binding class mismatch"),
    }
    let mut entries = destinations()
        .lock()
        .map_err(|_| anyhow::anyhow!("upload registry poisoned"))?;
    ensure!(
        !entries.contains_key(&(key.image, key.object)),
        "upload object already enrolled"
    );
    entries.insert((key.image, key.object), (key.generation, destination));
    Ok(())
}

#[allow(dead_code)] // called from the backing's destroy/replacement path
pub(crate) fn retire(key: Key) -> Result<bool> {
    let removed = {
        let mut entries = destinations()
            .lock()
            .map_err(|_| anyhow::anyhow!("upload registry poisoned"))?;
        let id = (key.image, key.object);
        if entries
            .get(&id)
            .is_some_and(|(generation, _)| *generation == key.generation)
        {
            entries.remove(&id)
        } else {
            None
        }
    };
    Ok(removed.is_some())
}

struct Rows {
    address: usize,
    pitch: usize,
    row: usize,
    count: usize,
}

impl Rows {
    fn size(&self) -> Result<usize> {
        self.row
            .checked_mul(self.count)
            .context("upload byte count overflow")
    }

    /// # Safety
    /// The guest caller supplies a readable source for each active row.
    unsafe fn stage(&self, arena: &UploadArena, align: u64) -> Result<FilledLease> {
        let span = self
            .pitch
            .checked_mul(self.count.saturating_sub(1))
            .and_then(|x| x.checked_add(self.row))
            .context("CPU upload source span overflow")?;
        ensure!(
            self.address != 0
                && span <= isize::MAX as usize
                && self.address.checked_add(span).is_some(),
            "invalid CPU upload source"
        );
        let mut lease = arena.reserve(self.size()?, align)?;
        let out = lease.as_mut_ptr();
        for row in 0..self.count {
            // SAFETY: active rows are readable by contract; lease reserves disjoint mapped bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    (self.address + row * self.pitch) as *const u8,
                    out.add(row * self.row),
                    self.row,
                )
            };
        }
        // SAFETY: every byte in the lease's logical range was written above.
        Ok(unsafe { lease.assume_filled() })
    }
}

enum Copy {
    Buffer {
        offset: u64,
        size: u64,
    },
    Image {
        offset: vk::Offset3D,
        extent: vk::Extent3D,
        full: bool,
    },
}

unsafe fn read<T: CopyValue>(address: usize, offset: usize) -> T {
    // SAFETY: SysV engine caller owns both records for the duration of the call.
    unsafe { ((address + offset) as *const T).read_unaligned() }
}
trait CopyValue: std::marker::Copy {}
impl CopyValue for u16 {}
impl CopyValue for u32 {}
impl CopyValue for u64 {}
impl CopyValue for usize {}

unsafe fn decode(
    object: usize,
    dst: usize,
    src: usize,
    target: &Destination,
) -> Result<(Rows, Copy, u64)> {
    let ptr: usize = unsafe { read(src, 8) };
    let texture = unsafe { read::<u16>(object, 0x10) } & 0x1f80 == 0x980;
    match target {
        Destination::Buffer {
            binding:
                NativeBinding::Buffer {
                    offset: base,
                    range,
                    ..
                },
            ..
        } => {
            ensure!(!texture, "buffer upload selected for a texture record");
            let offset: u64 = unsafe { read(dst, 0x10) };
            let size: u64 = unsafe { read(src, 0x10) };
            ensure!(
                size <= u64::from(u32::MAX)
                    && size != 0
                    && offset.checked_add(size).is_some_and(|n| n <= *range),
                "CPU buffer upload outside backing range"
            );
            let offset = base
                .checked_add(offset)
                .context("native upload offset overflow")?;
            Ok((
                Rows {
                    address: ptr,
                    pitch: size as usize,
                    row: size as usize,
                    count: 1,
                },
                Copy::Buffer { offset, size },
                4,
            ))
        }
        Destination::Image {
            binding: NativeBinding::Image { extent, .. },
            texel_bytes,
        } => {
            ensure!(
                texture && u32::from(unsafe { read::<u16>(object, 0x0c) } & 0xfff) == *texel_bytes,
                "CPU image upload texel width mismatch"
            );
            // The CPU-source texture arm consumes X/Y bounds and row pitch,
            // not the GPU/GPU mip decomposition. Admitted objects are base-only.
            let [x0, y0, z0, x1, y1, z1]: [u32; 6] =
                std::array::from_fn(|i| unsafe { read(dst, 0x20 + 4 * i) });
            ensure!(
                x0 < x1
                    && x1 <= extent.width
                    && y0 < y1
                    && y1 <= extent.height
                    && z0 == 0
                    && z1 <= 1,
                "CPU image upload outside the base plane"
            );
            let row = ((x1 - x0) as usize)
                .checked_mul(*texel_bytes as usize)
                .context("CPU image row overflow")?;
            let pitch = unsafe { read::<u32>(src, 0x18) } as usize;
            ensure!(
                pitch >= row || y1 - y0 == 1,
                "CPU image source pitch shorter than a row"
            );
            let offset = vk::Offset3D {
                x: i32::try_from(x0)?,
                y: i32::try_from(y0)?,
                z: 0,
            };
            let size = vk::Extent3D {
                width: x1 - x0,
                height: y1 - y0,
                depth: 1,
            };
            Ok((
                Rows {
                    address: ptr,
                    pitch,
                    row,
                    count: (y1 - y0) as usize,
                },
                Copy::Image {
                    offset,
                    extent: size,
                    full: offset.x == 0 && offset.y == 0 && size == *extent,
                },
                u64::from(*texel_bytes).max(4),
            ))
        }
        _ => bail!("upload destination binding class mismatch"),
    }
}

fn record(
    rec: &mut Recording<'_>,
    image: usize,
    target: &Destination,
    copy: &Copy,
    source: Arc<FilledLease>,
) -> Result<()> {
    // As with reader_draws::copy_entry, the recorder provider is called at an
    // engine cut outside render scopes; dynamic_rendering is a capability bit.
    let (staging, start) = source.flush_for_recording(rec.device)?;
    // The active recording retains staging until its own submit receipt; the
    // independent streaming submission timeline must not recycle this lease.
    (rec.retain)(source)?;
    match (target, copy) {
        (
            Destination::Buffer {
                binding: NativeBinding::Buffer { buffer, lease, .. },
                before,
                after,
            },
            Copy::Buffer { offset, size },
        ) => {
            (rec.retain)(lease.clone())?;
            let transfer = AccessScope {
                stages: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_WRITE,
            };
            let barrier = |from: AccessScope, to: AccessScope| {
                let barriers = [vk::BufferMemoryBarrier2::default()
                    .buffer(*buffer)
                    .offset(*offset)
                    .size(*size)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .src_stage_mask(from.stages)
                    .src_access_mask(from.access)
                    .dst_stage_mask(to.stages)
                    .dst_access_mask(to.access)];
                // SAFETY: active compatible recorder, same queue and destination retained.
                unsafe {
                    rec.device.cmd_pipeline_barrier2(
                        rec.command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
                    )
                };
            };
            barrier(
                AccessScope {
                    stages: before.stages | transfer.stages,
                    access: before.access | transfer.access,
                },
                transfer,
            );
            unsafe {
                rec.device.cmd_copy_buffer(
                    rec.command,
                    staging,
                    *buffer,
                    &[vk::BufferCopy::default()
                        .src_offset(start)
                        .dst_offset(*offset)
                        .size(*size)],
                )
            };
            barrier(transfer, *after);
        }
        (
            Destination::Image {
                binding: binding @ NativeBinding::Image { image: handle, .. },
                ..
            },
            Copy::Image {
                offset,
                extent,
                full,
            },
        ) => {
            ensure!(
                *full || chokes::tracked_upload_layout(image, *handle)?.is_some(),
                "partial upload into an uninitialized image"
            );
            chokes::use_image(rec, image, binding, ImageUse::TransferDst)?;
            let layers = vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1);
            let regions = [vk::BufferImageCopy::default()
                .buffer_offset(start)
                .image_subresource(layers)
                .image_offset(*offset)
                .image_extent(*extent)];
            unsafe {
                rec.device.cmd_copy_buffer_to_image(
                    rec.command,
                    staging,
                    *handle,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &regions,
                )
            };
            // Image layout/access remain in the shared tracker. The next image
            // use supplies its actual stage/layout; don't assume a shader read.
        }
        _ => bail!("mismatched copied resource class"),
    }
    Ok(())
}

/// PR4 claims only enrolled CPU-source destinations. Other requests continue
/// through reader_draws and its existing stock/guard decision.
pub(crate) unsafe fn try_copy(image: usize, ctx: usize, dst: usize, src: usize) -> Result<bool> {
    if unsafe { read::<u32>(src, 0) } != 1 {
        return Ok(false);
    }
    let object: usize = unsafe { read(dst, 8) };
    let owners = destinations()
        .lock()
        .map_err(|_| anyhow::anyhow!("upload registry poisoned"))?;
    let Some((_, target)) = owners.get(&(image, object)) else {
        return Ok(false);
    };
    ensure!(
        unsafe { read::<u32>(ctx, 0x1e690) } == 0,
        "CPU upload with pending deferred renderer operations"
    );
    let (rows, copy, alignment) = unsafe { decode(object, dst, src, target)? };
    let staging = Arc::new(crate::stream_upload::with_eager_texture_upload(
        |_, _, _, _, queue| unsafe { rows.stage(&queue.arena(), alignment) },
    )?);
    chokes::with_recording(image, &mut |rec| {
        record(rec, image, target, &copy, Arc::clone(&staging))
    })?;
    // No guest ring allocations or credits are fabricated for native work.
    // The original ring is shared with still-stock producers and is not ours.
    Ok(true)
}

#[cfg(test)]
#[path = "startup_upload_owner/fixture.rs"]
mod fixture;
