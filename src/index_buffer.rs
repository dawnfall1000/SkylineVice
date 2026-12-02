use crate::gpu::GpuContext;
use anyhow::{Result, ensure};
use ash::{Device, vk};

pub const INDEX_COUNT: usize = 96;
pub const INDEX_TYPE: vk::IndexType = vk::IndexType::UINT16;
pub const BYTE_COUNT: usize = INDEX_COUNT * 2;

// Scarlett 1.0.2.1, RVAs 0x15ec05b..0x15ec191. Each quad uses four vertices.
// The +0x15ec4d9 source is still linear here. The Scarlett SDK's
// d3d12_xs.h:26134 declares the subsequent CreatePlacedResourceX1 address
// argument; d3d12_xs.h:19549 declares IASetIndexBuffer, reached at +0x328b8.
const fn generated_indices() -> [u8; BYTE_COUNT] {
    let order = [0u16, 2, 3, 0, 3, 1];
    let mut bytes = [0; BYTE_COUNT];
    let mut i = 0;
    while i < INDEX_COUNT {
        let index = 4 * (i / 6) as u16 + order[i % 6];
        let [lo, hi] = index.to_le_bytes();
        bytes[i * 2] = lo;
        bytes[i * 2 + 1] = hi;
        i += 1;
    }
    bytes
}

const INDICES: [u8; BYTE_COUNT] = generated_indices();

/// Records the 96-index producer into a renderer-owned buffer. Bind at the same
/// offset with `INDEX_TYPE`. The update can share a submission with its first draw.
///
/// # Safety
/// The graphics command buffer must be recording outside a render pass. The
/// destination needs TRANSFER_DST and INDEX_BUFFER usage and 192 writable bytes
/// at a four-byte aligned offset. Order any previous users before this update
/// and retain the destination until its final GPU reader completes.
pub unsafe fn record_upload(
    device: &Device,
    commands: vk::CommandBuffer,
    dst: vk::Buffer,
    offset: vk::DeviceSize,
) {
    unsafe {
        device.cmd_update_buffer(commands, dst, offset, &INDICES);
        let ready = vk::BufferMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::INDEX_INPUT)
            .dst_access_mask(vk::AccessFlags2::INDEX_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(dst)
            .offset(offset)
            .size(BYTE_COUNT as u64);
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().buffer_memory_barriers(std::slice::from_ref(&ready)),
        );
    }
}

pub fn verify(gpu: &GpuContext) -> Result<()> {
    let device = &gpu.device;
    let indices = gpu.buffer(
        BYTE_COUNT as u64,
        vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST
            | vk::BufferUsageFlags::INDEX_BUFFER,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
    )?;
    let readback = gpu.buffer(
        BYTE_COUNT as u64,
        vk::BufferUsageFlags::TRANSFER_DST,
        vk::MemoryPropertyFlags::HOST_VISIBLE,
    )?;
    gpu.submit(|commands| unsafe {
        record_upload(device, commands, indices.handle, 0);
        device.cmd_bind_index_buffer(commands, indices.handle, 0, INDEX_TYPE);

        let transfer = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ);
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().memory_barriers(&[transfer]),
        );
        device.cmd_copy_buffer(
            commands,
            indices.handle,
            readback.handle,
            &[vk::BufferCopy::default().size(BYTE_COUNT as u64)],
        );
        let host = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ);
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().memory_barriers(&[host]),
        );
        Ok(())
    })?;
    let mut bytes = [0; BYTE_COUNT];
    readback.read(&mut bytes)?;
    ensure!(
        bytes == INDICES,
        "GPU readback differed from the 192-byte generated index stream"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_recovered_scarlett_indices() {
        // FNV-1a of the two iterations of the original AVX2 stores.
        let hash = INDICES.iter().fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(hash, 0x045443659175cc25);
    }
}
