//! CS2705 USER2 +60. The shader updates only selected depth pixels. Preserve
//! the rest as D32 bits, and never copy or clear stencil. Image copies between
//! depth and color go through a device-local buffer (as in RSF depth export).
use crate::startup_reader_chokes::{self as chokes, ImageRole, NativeBinding, Recording};
use anyhow::{Context, Result, ensure};
use ash::{
    Device, Instance,
    vk::{self, AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S},
};
use std::sync::Arc;
use sv_frame::resource_access::{AccessState, Want};
use sv_vkcore::{
    vk_buffers::OwnedBuffer,
    vk_targets::{AttachmentSpec, OwnedAttachment, StartupClear},
};

pub(super) struct Scratch {
    pub(super) image: OwnedAttachment,
    transfer: OwnedBuffer,
}

impl Scratch {
    /// Caller owns the device and must keep this allocation alive through
    /// completion. Each recording gets a new scratch, seeded exactly once.
    pub(super) unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
    ) -> Result<Self> {
        ensure!(
            extent.width != 0 && extent.height != 0,
            "empty material depth"
        );
        let bytes = (u64::from(extent.width) * u64::from(extent.height))
            .checked_mul(4)
            .context("material depth byte count")?;
        let spec = AttachmentSpec {
            extent,
            format: vk::Format::R32_SFLOAT,
            usage: vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.; 4]),
        };
        unsafe {
            let image = OwnedAttachment::create(instance, physical, device, spec)?;
            let transfer = OwnedBuffer::allocate(
                device,
                &instance.get_physical_device_memory_properties(physical),
                bytes,
                vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            Ok(Self { image, transfer })
        }
    }

    fn region(&self, aspect: vk::ImageAspectFlags) -> vk::BufferImageCopy {
        let e = self.image.spec.extent;
        vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(aspect)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D {
                width: e.width,
                height: e.height,
                depth: 1,
            })
    }

    fn barrier(&self, from: (L, S, A), to: (L, S, A)) -> vk::ImageMemoryBarrier2<'static> {
        vk::ImageMemoryBarrier2::default()
            .image(self.image.image)
            .subresource_range(self.image.spec.range)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .old_layout(from.0)
            .src_stage_mask(from.1)
            .src_access_mask(from.2)
            .new_layout(to.0)
            .dst_stage_mask(to.1)
            .dst_access_mask(to.2)
    }

    fn transfer_barrier(&self, src: A, dst: A) -> vk::BufferMemoryBarrier2<'static> {
        vk::BufferMemoryBarrier2::default()
            .buffer(self.transfer.handle())
            .size(self.transfer.size())
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(S::COPY)
            .src_access_mask(src)
            .dst_stage_mask(S::COPY)
            .dst_access_mask(dst)
    }

    /// depth is the matching single-level D32S8 attachment, already transitioned
    /// on the recording queue to TRANSFER_SRC_OPTIMAL by the shared tracker.
    pub(super) unsafe fn seed(&self, cmd: vk::CommandBuffer, depth: vk::Image) {
        let device = &self.image.device;
        let copy = (L::TRANSFER_DST_OPTIMAL, S::COPY, A::TRANSFER_WRITE);
        let begin = [self.barrier((L::UNDEFINED, S::NONE, A::NONE), copy)];
        let ready = [self.barrier(
            copy,
            (
                L::GENERAL,
                S::COMPUTE_SHADER,
                A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE,
            ),
        )];
        let copied = [self.transfer_barrier(A::TRANSFER_WRITE, A::TRANSFER_READ)];
        unsafe {
            device.cmd_copy_image_to_buffer(
                cmd,
                depth,
                L::TRANSFER_SRC_OPTIMAL,
                self.transfer.handle(),
                &[self.region(vk::ImageAspectFlags::DEPTH)],
            );
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&begin)
                    .buffer_memory_barriers(&copied),
            );
            device.cmd_copy_buffer_to_image(
                cmd,
                self.transfer.handle(),
                self.image.image,
                L::TRANSFER_DST_OPTIMAL,
                &[self.region(vk::ImageAspectFlags::COLOR)],
            );
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&ready),
            );
        }
    }

    /// After the compute writer, the shared tracker must transition both
    /// attachment aspects to TRANSFER_DST_OPTIMAL without discarding contents.
    pub(super) unsafe fn restore(&self, cmd: vk::CommandBuffer, depth: vk::Image) {
        let device = &self.image.device;
        // Include seed writes as well as dispatch writes for untouched pixels.
        let ready = [self.barrier(
            (
                L::GENERAL,
                S::COMPUTE_SHADER | S::COPY,
                A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE,
            ),
            (L::TRANSFER_SRC_OPTIMAL, S::COPY, A::TRANSFER_READ),
        )];
        let reused = [self.transfer_barrier(A::TRANSFER_READ, A::TRANSFER_WRITE)];
        let copied = [self.transfer_barrier(A::TRANSFER_WRITE, A::TRANSFER_READ)];
        unsafe {
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&ready)
                    .buffer_memory_barriers(&reused),
            );
            device.cmd_copy_image_to_buffer(
                cmd,
                self.image.image,
                L::TRANSFER_SRC_OPTIMAL,
                self.transfer.handle(),
                &[self.region(vk::ImageAspectFlags::COLOR)],
            );
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().buffer_memory_barriers(&copied),
            );
            device.cmd_copy_buffer_to_image(
                cmd,
                self.transfer.handle(),
                depth,
                L::TRANSFER_DST_OPTIMAL,
                &[self.region(vk::ImageAspectFlags::DEPTH)],
            );
        }
    }
}

#[cfg(test)]
#[path = "tile_depth_gpu.rs"]
mod gpu;

/// USER2 +0x60 storage view. The scratch owns its barriers and reaches
/// GENERAL during seed. A first-use discard here would erase unmodified pixels.
pub(super) fn storage(scratch: Arc<Scratch>) -> NativeBinding {
    let target = &scratch.image;
    NativeBinding::Image {
        owner: "CS2705 material depth scratch",
        role: ImageRole::Sampled,
        image: target.image,
        view: target.view,
        format: target.spec.format,
        extent: vk::Extent3D {
            width: target.spec.extent.width,
            height: target.spec.extent.height,
            depth: 1,
        },
        usage: target.spec.usage,
        range: target.spec.range,
        dimensions: (1, 1),
        clear: None,
        lease: scratch,
    }
}

/// Use a fresh scratch and the validated tile_depth::acquire attachment.
/// The callback binds storage(scratch.clone()) in GENERAL and leaves it there.
/// On failure retain the original depth and restore the caller's access state.
pub(super) fn around_dispatch(
    rec: &mut Recording<'_>,
    base: usize,
    binding: &NativeBinding,
    scratch: Arc<Scratch>,
    dispatch: impl FnOnce(&mut Recording<'_>) -> Result<()>,
) -> Result<()> {
    let NativeBinding::Image {
        image,
        format,
        extent,
        dimensions,
        lease,
        usage,
        role,
        ..
    } = binding
    else {
        anyhow::bail!("missing material depth image")
    };
    ensure!(
        rec.device.handle() == scratch.image.device.handle()
            && *role == ImageRole::Depth
            && *format == vk::Format::D32_SFLOAT_S8_UINT
            && *dimensions == (1, 1)
            && extent.width == scratch.image.spec.extent.width
            && extent.height == scratch.image.spec.extent.height
            && extent.depth == 1
            && usage
                .contains(vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST),
        "CS2705 incompatible depth {binding:?} dimensions {dimensions:?} extent {extent:?} usage {usage:?} for scratch {:?}",
        scratch.image.spec.extent
    );
    let old = chokes::tracked_whole_access(base, *image)?
        .filter(|s| s.layout != L::UNDEFINED)
        .context("CS2705 requires defined material depth before dispatch")?;
    let transition = |rec: &mut Recording<'_>, state| {
        chokes::apply_image_access(
            rec,
            base,
            *image,
            *format,
            Some(*dimensions),
            None,
            Want::State(state),
            lease,
        )
    };
    (rec.retain)(scratch.clone())?;
    transition(
        rec,
        AccessState {
            layout: L::TRANSFER_SRC_OPTIMAL,
            stage: S::COPY,
            access: A::TRANSFER_READ,
        },
    )?;
    // Both resources are retained for this command buffer. The tracker moves
    // both D32S8 aspects together, while the copies select only depth.
    unsafe { scratch.seed(rec.command, *image) };
    let result = dispatch(rec).and_then(|()| {
        transition(
            rec,
            AccessState {
                layout: L::TRANSFER_DST_OPTIMAL,
                stage: S::COPY,
                access: A::TRANSFER_WRITE,
            },
        )?;
        unsafe { scratch.restore(rec.command, *image) };
        Ok(())
    });
    match (result, transition(rec, old)) {
        (Err(error), Err(cleanup)) => Err(error.context(format!(
            "CS2705 also failed to restore depth access: {cleanup:#}"
        ))),
        (Err(error), _) | (_, Err(error)) => Err(error),
        (Ok(()), Ok(_)) => Ok(()),
    }
}
