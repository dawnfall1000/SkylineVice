//! Typed read side of the classified ambient result. No guest slot or console
//! descriptor is synthesized. The two stock compute pass families still need
//! lowering; their access frontiers are guards, not native-success detours.

use anyhow::{ensure, Result};
use ash::{vk, Device};
use std::sync::Arc;

use sv_vkcore::vk_buffers::OwnedBuffer;
use crate::startup_reader_chokes::{NativeBinding, Recording};

const A8_BYTES: u64 = 0x120;
const SKY_LAYERS: u32 = 7;

struct SampleView(Device, vk::ImageView);
impl Drop for SampleView {
    fn drop(&mut self) {
        unsafe { self.0.destroy_image_view(self.1, None) }
    }
}

/// The exact live A8 snapshot and Sky writer image recorded by one completed
/// `record_arm_into` call. Scope it to the same context and recording, and do
/// not issue it for any intervening writer or stock continuation.
pub(crate) struct ClassifiedRead {
    image_base: usize,
    ctx: usize,
    frame: u64,
    command: vk::CommandBuffer,
    uniform: Arc<OwnedBuffer>,
    output: NativeBinding,
}

impl ClassifiedRead {
    /// Call only after both Sky dispatches were emitted on `rec` and the real
    /// output is in GENERAL. `output` is the producer's bound UAV, not a second
    /// lookup through a potentially recreated title cell.
    pub(crate) unsafe fn after_writer(
        rec: &Recording<'_>,
        image_base: usize,
        ctx: usize,
        uniform: Arc<OwnedBuffer>,
        output: NativeBinding,
    ) -> Result<Self> {
        ensure!(
            image_base != 0 && ctx != 0,
            "ambient reader without a title context"
        );
        let NativeBinding::Image {
            image,
            format,
            usage,
            range,
            extent,
            ..
        } = &output
        else {
            anyhow::bail!("SkyClassified writer is not an image");
        };
        ensure!(
            *image != vk::Image::null()
                && *format == vk::Format::R16G16B16A16_SFLOAT
                && usage.contains(vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED)
                && extent.depth == 1
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.level_count >= 1
                && range.layer_count >= SKY_LAYERS,
            "SkyClassified writer does not cover the seven-layer RGBA16F reader range"
        );
        Ok(Self {
            image_base,
            ctx,
            frame: rec.frame,
            command: rec.command,
            uniform,
            output,
        })
    }

    /// Hand off the live A8 and exact seven-layer image to a **native** compute
    /// consumer. `record` must bind them and emit a compute dispatch; no stock
    /// pass is resumed with these handles. GENERAL stays intact for other mip
    /// levels and consumers tracked by the shared image owner.
    pub(crate) unsafe fn record_sampled_compute(
        &self,
        rec: &mut Recording<'_>,
        image_base: usize,
        ctx: usize,
        record: impl FnOnce(
            &Device,
            vk::CommandBuffer,
            vk::DescriptorBufferInfo,
            vk::DescriptorImageInfo,
        ) -> Result<()>,
    ) -> Result<()> {
        ensure!(
            !rec.dynamic_rendering
                && image_base == self.image_base
                && ctx == self.ctx
                && rec.frame == self.frame
                && rec.command == self.command,
            "ambient reader does not own this recording/context"
        );
        let NativeBinding::Image {
            image,
            format,
            range,
            lease,
            ..
        } = &self.output
        else {
            unreachable!("checked at publication")
        };
        let subresources = sky_range(*range);
        let view = unsafe {
            rec.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(*image)
                    .format(*format)
                    .view_type(vk::ImageViewType::TYPE_2D_ARRAY)
                    .subresource_range(subresources),
                None,
            )
        }?;
        let keep = Arc::new(SampleView(rec.device.clone(), view));
        (rec.retain)(lease.clone())?;
        (rec.retain)(self.uniform.clone())?;
        (rec.retain)(keep)?;
        let dep = sky_sample_dependency(*image, subresources);
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().image_memory_barriers(&[dep]),
            )
        };
        let result = record(
            rec.device,
            rec.command,
            vk::DescriptorBufferInfo::default()
                .buffer(self.uniform.handle())
                .range(A8_BYTES),
            vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::GENERAL),
        );
        // Close the read before later writes/layout transitions. In particular,
        // do not teach the whole-image tracker that the UAV was written again.
        let anti = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS);
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().memory_barriers(&[anti]),
            )
        };
        result
    }
}

fn sky_range(writer: vk::ImageSubresourceRange) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        level_count: 1,
        layer_count: SKY_LAYERS,
        ..writer
    }
}

fn sky_sample_dependency(
    image: vk::Image,
    range: vk::ImageSubresourceRange,
) -> vk::ImageMemoryBarrier2<'static> {
    vk::ImageMemoryBarrier2::default()
        .image(image)
        .subresource_range(range)
        .old_layout(vk::ImageLayout::GENERAL)
        .new_layout(vk::ImageLayout::GENERAL)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
}

/// Replace the early list access node (`02D75983..02D759CC`). The list has
/// no console access ID: keep its exact backing live and let the existing
/// arm's pre-write dependency order its prior readers against Classify.
/// 0 = stock; 1 = continue at the independent args access; 2 = focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ambient_list_access(image: usize, ctx: usize) -> u32 {
    use crate::{startup_prim_typedgrid as grid, startup_reader_chokes as chokes};
    let result = (|| {
        let admitted = grid::ambient_arm_admitted(image);
        let Some(binding) = grid::direct_binding(image, false)? else {
            ensure!(!admitted, "admitted ambient list has no native alias");
            return Ok(0);
        };
        ensure!(
            admitted && ctx != 0,
            "native list has no complete ambient admission or context"
        );
        let lease = binding.into_frame_lease();
        chokes::with_recording(image, &mut |rec| {
            ensure!(
                !rec.dynamic_rendering,
                "ambient list access inside rendering"
            );
            (rec.retain)(lease.clone())
        })?;
        unsafe { ((ctx + 0x12124) as *mut u8).write(1) };
        Ok::<u32, anyhow::Error>(1)
    })();
    match result {
        Ok(status) => status,
        Err(err) => {
            eprintln!("SkylineVice ambient list access stopped: {err:#}");
            2
        }
    }
}

/// 0 = replay exact console call; 2 = unlowered reader with ambient enabled.
/// The OFF path deliberately does not dereference the image or guest operands.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ambient_reader_guard(image: usize, site: u32) -> u32 {
    if ![sv_core::sym!("AmbientReadersWindowsAnchor1") as u32, sv_core::sym!("AmbientReadersWindowsAnchor2") as u32, sv_core::sym!("AmbientReadersWindowsAnchor3") as u32, sv_core::sym!("AmbientReadersWindowsAnchor4") as u32, sv_core::sym!("AmbientReadersWindowsAnchor5") as u32].contains(&site) {
        return 2;
    }
    if !crate::startup_prim_typedgrid::ambient_arm_admitted(image) {
        return 0;
    }
    if [sv_core::sym!("AmbientReadersWindowsAnchor4") as u32, sv_core::sym!("AmbientReadersWindowsAnchor5") as u32].contains(&site) {
        // Opposite CMOVNE selections use D0B5520 on these exact calls.
        let flag = unsafe { ((image + 0x10000 + sv_core::sym!("AmbientReadersAddress0D0B5604")) as *const u8).read() };
        if (flag != 0) != (site == sv_core::sym!("AmbientReadersWindowsAnchor4") as u32) {
            return 0;
        }
    }
    eprintln!("SkylineVice ambient reader ELF {site:#010x}: native binding has no consuming pass");
    2
}
