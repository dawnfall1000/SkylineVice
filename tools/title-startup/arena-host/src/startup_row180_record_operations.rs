//! Native frame operations for the row 180 authored record table and binning views.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

use crate::{
    startup_frame_commands::{FrameCommands, FrameGeneration},
    startup_row180_render_family::{RenderFamilyBuffer, acquire},
};

const TABLE: usize = 0x0bdb_05b0;
const UINT_FALLBACK: usize = 0x0bdb_05e8;
const BINNING_RELATIVE_U32: usize = 0x0bdb_7e88;
const BINNING_RELATIVE_VEC4: usize = 0x0bdb_7e90;
const CAPACITY: u32 = 1024;
const STRIDE: u32 = 24;
pub(crate) const TABLE_SEMANTIC: (u8, u32) = (0, 0x1193_4694);
pub(crate) const UINT_SEMANTIC: (u8, u32) = (0, 0x0c0c_53c3);
pub(crate) const BINNING_CONSTANT_SEMANTIC: (u8, u32) = (3, 0x3806_a41f);

fn root(image: usize, slot: usize, stride: u32, count: u32) -> Result<Arc<RenderFamilyBuffer>> {
    let owner = acquire(image, slot)?.with_context(|| format!("missing row 180 root {slot:#x}"))?;
    let binding = owner.binding();
    ensure!(
        owner.geometry() == (count, stride)
            && binding.buffer != vk::Buffer::null()
            && binding.range == u64::from(count) * u64::from(stride),
        "unexpected row 180 root recipe at {slot:#x}",
    );
    Ok(owner)
}

fn update_range(count: u32, bytes: &[u8]) -> Result<u64> {
    ensure!(
        (1..=CAPACITY).contains(&count) && bytes.len() == (count * STRIDE) as usize,
        "row 180 update must contain exactly the selected nonempty 24-byte record prefix",
    );
    Ok(bytes.len() as u64)
}

/// Retained authored table for the semantic read at ELF 00925736/009258BC.
/// Scope its descriptor to this frame's actual selected lowered program.
pub(crate) fn table_binding(
    image: usize,
    frames: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<vk::DescriptorBufferInfo> {
    let table = root(image, TABLE, STRIDE, CAPACITY)?;
    table.retain_for_recording(frames, frame)?;
    Ok(table.binding())
}

/// Record ELF 03235B67's zero-offset upload. The producer's stock null and
/// zero-count branches do not call this operation. Vulkan copies the bytes into
/// the recorded command stream, so stock may reuse its CPU array after return.
///
/// # Safety
/// Caller must observe the old and new access scopes of this buffer prefix,
/// including any previous write to it, and any queue ownership transitions.
/// These scopes must be valid on this renderer device and primary graphics
/// queue. This operation must be outside a rendering instance. The caller must
/// validate the source pointer/length and the current stock destination against
/// this root before passing the borrowed authored data.
pub(crate) unsafe fn record_table_update(
    image: usize,
    device: &Device,
    frames: &mut FrameCommands,
    frame: FrameGeneration,
    count: u32,
    bytes: &[u8],
    previous: (vk::PipelineStageFlags2, vk::AccessFlags2),
    next: (vk::PipelineStageFlags2, vk::AccessFlags2),
) -> Result<()> {
    let size = update_range(count, bytes)?;
    ensure!(
        !next.0.is_empty()
            && !next.1.is_empty()
            && (!previous.0.is_empty() || previous.1.is_empty()),
        "invalid dependency scopes for row 180 record upload"
    );
    let table = root(image, TABLE, STRIDE, CAPACITY)?;
    let recording = frames.active().context("missing row 180 frame recording")?;
    ensure!(recording.key() == frame, "stale row 180 frame generation");
    let binding = table.binding();
    ensure!(binding.offset % 4 == 0, "row 180 table offset is unaligned");
    table.retain_for_recording(frames, frame)?;

    let region = vk::BufferMemoryBarrier2::default()
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(binding.buffer)
        .offset(binding.offset)
        .size(size);
    let transfer_stage = vk::PipelineStageFlags2::TRANSFER;
    let transfer_write = vk::AccessFlags2::TRANSFER_WRITE;
    let before = region
        .src_stage_mask(previous.0)
        .src_access_mask(previous.1)
        .dst_stage_mask(transfer_stage)
        .dst_access_mask(transfer_write);
    let after = region
        .src_stage_mask(transfer_stage)
        .src_access_mask(transfer_write)
        .dst_stage_mask(next.0)
        .dst_access_mask(next.1);
    let command = recording.command_buffer();
    unsafe {
        if !previous.0.is_empty() {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default()
                    .buffer_memory_barriers(std::slice::from_ref(&before)),
            );
        }
        device.cmd_update_buffer(command, binding.buffer, binding.offset, bytes);
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().buffer_memory_barriers(std::slice::from_ref(&after)),
        );
    }
    Ok(())
}

/// Resolve the R32_UINT fallback at ELF 06414376. Only call this for the
/// original null operand branch and a selected shader which uses the semantic.
pub(crate) fn uint_fallback(
    image: usize,
    frames: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<vk::BufferView> {
    let owner = root(image, UINT_FALLBACK, 4, 1)?;
    ensure!(
        owner.format() == Some(vk::Format::R32_UINT),
        "row 180 fallback format changed"
    );
    let texel = owner.texel().context("missing row 180 R32_UINT view")?;
    owner.retain_for_recording(frames, frame)?;
    Ok(texel)
}

/// Resolve the pair at ELF 06414507/45. The caller's selected lowered program
/// and frame descriptor writer must agree on the array and reserve both
/// elements atomically. The callback gives the two indices written into this
/// generation's descriptor set. Its descriptor set must also survive the frame.
pub(crate) fn binning_constants(
    image: usize,
    frames: &mut FrameCommands,
    frame: FrameGeneration,
    mut constants: [u8; 0x50],
    scale_bits: u32,
    bind_pair: impl FnOnce([vk::DescriptorBufferInfo; 2]) -> Result<[u32; 2]>,
) -> Result<[u8; 0x50]> {
    let scalar = root(image, BINNING_RELATIVE_U32, 4, 1)?;
    let vector = root(image, BINNING_RELATIVE_VEC4, 16, 1)?;
    ensure!(
        scalar.format().is_none() && vector.format().is_none(),
        "row 180 binning roots must be structured"
    );
    scalar.retain_for_recording(frames, frame)?;
    vector.retain_for_recording(frames, frame)?;
    let [scalar_index, vector_index] = bind_pair([scalar.binding(), vector.binding()])?;
    ensure!(
        scalar_index != vector_index,
        "row 180 binning roots share a descriptor element"
    );
    constants[0x38..0x3c].copy_from_slice(&scalar_index.to_le_bytes());
    constants[0x3c..0x40].copy_from_slice(&vector_index.to_le_bytes());
    constants[0x40..0x44].copy_from_slice(&scale_bits.to_le_bytes());
    Ok(constants)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accept_exact_nonempty_record_prefix() {
        assert_eq!(update_range(1, &[1; 24]).unwrap(), 24);
        assert_eq!(update_range(1024, &[1; 24576]).unwrap(), 24576);
        assert!(update_range(0, &[]).is_err());
        assert!(update_range(2, &[1; 24]).is_err());
        assert!(update_range(1025, &[1; 24600]).is_err());
    }
}
