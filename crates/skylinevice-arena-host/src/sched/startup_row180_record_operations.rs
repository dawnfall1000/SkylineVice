//! Native frame operations for the row 180 authored record table and binning views.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::{
    startup_frame_commands::{FrameCommands, FrameGeneration},
    startup_row180_render_family::{RenderFamilyBuffer, acquire},
};

const TABLE: usize = 0x0bdb_05b0;
const CAPACITY: u32 = 1024;
const STRIDE: u32 = 24;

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
