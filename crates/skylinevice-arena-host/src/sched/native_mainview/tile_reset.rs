//! MainView 036A699A (MV-08 row 93). CS2703 writes 120 identical
//! DrawIndirect commands. CS2706 can subsequently set instanceCount to one.
//! This reset alone never authorizes a draw.
use super::{
    services,
    tile_mask_receipt::{self, Grid},
    tile_planes,
};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_effect_readiness::PassStages,
    startup_reader_chokes::NativeBinding,
    startup_row180_mode2_buffers::acquire_tiled_arguments,
};
use anyhow::{Context, Result, ensure};
use ash::vk;

fn reset(extent: [u32; 2], triangle: bool) -> Result<(Grid, [u8; 1920])> {
    let grid = Grid {
        extent,
        multiplier: if triangle { 3 } else { 6 },
    };
    let [x, y] = extent;
    ensure!(x > 0 && y > 0, "empty tile extent");
    // VS6348 +0220..0274 expands each rectangle to two triangles when
    // its private constant +8 is six. Keep the engine mode in the receipt.
    let vertices_per_tile = grid.native_multiplier()?;
    let count = x
        .checked_mul(y)
        .and_then(|n| n.checked_mul(vertices_per_tile))
        .context("tile vertex count overflow")?;
    let mut bytes = [0; 1920];
    for cmd in bytes.chunks_exact_mut(16) {
        cmd[..4].copy_from_slice(&count.to_le_bytes());
    }
    Ok((grid, bytes))
}

#[cfg(test)]
fn records(extent: [u32; 2], triangle: bool) -> Result<[u8; 1920]> {
    Ok(reset(extent, triangle)?.1)
}

pub(super) fn record(
    image: usize,
    frame: sv_frame::FrameGeneration,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Result<Option<(usize, NativeBinding)>> {
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "wrong title image");
    // 036A5322..538B stores 3 or 6 at constant +8. +10 and +14
    // are the dimensions of B9AABB8 clamped to at least one per axis.
    let (_, _, extent) = tile_planes::dispatch(&m)?;
    let (grid, bytes) = reset(extent, m.u8_at(m.global(0xb9aaea1))? != 0)?;
    let owner = acquire_tiled_arguments(image)?;
    let b = owner.binding();
    let selector = usize::from(m.u8_at(m.global(0xb9aaaf2))?);
    let db = crate::startup_post_services::effect_readiness("tiled_lighting")?;
    let pass = db
        .effect("tiled_lighting")
        .and_then(|e| e.pass(selector, 0))
        .context("missing reset pass")?;
    ensure!(
        matches!(pass.stages,PassStages::Compute(id) if (id.family,id.ordinal)==(5,2703)),
        "unsupported reset selector {selector}"
    );
    services::with_job_recording(&mut |rec| {
        ensure!(
            // reader_recorder sets dynamic_rendering for device support.
            // This tail runs after the scoped MV-08 passes have returned.
            rec.key == Some(frame),
            "material reset frame changed: {:?} expected {frame:?}",
            rec.key
        );
        (rec.retain)(owner.clone())?;
        tile_mask_receipt::invalidate(frame)?;
        unsafe { update(rec.device, rec.command, b, &bytes) };
        Ok(())
    })?;
    super::job::log_once("material-reset", || {
        format!(
            "MV-08 CS2703 reset recorded {frame:?} extent={extent:?} vertices={} commands=120 source_multiplier={}",
            u32::from_le_bytes(bytes[..4].try_into().unwrap()),
            grid.multiplier
        )
    });
    super::tile_dispatch::record(&m, image, frame, ctx, &db, selector, &owner, grid)
}

/// The caller retains the validated buffer for the active primary and
/// guarantees that the command is outside rendering.
pub(super) unsafe fn update(
    device: &ash::Device,
    command: vk::CommandBuffer,
    b: vk::DescriptorBufferInfo,
    bytes: &[u8],
) {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let barrier = |from, src, to, dst| {
        let barriers = [vk::BufferMemoryBarrier2::default()
            .buffer(b.buffer)
            .offset(b.offset)
            .size(bytes.len() as u64)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(from)
            .src_access_mask(src)
            .dst_stage_mask(to)
            .dst_access_mask(dst)];
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
            )
        };
    };
    barrier(
        S::ALL_COMMANDS,
        A::MEMORY_WRITE | A::MEMORY_READ,
        S::ALL_TRANSFER,
        A::TRANSFER_WRITE,
    );
    unsafe { device.cmd_update_buffer(command, b.buffer, b.offset, bytes) };
    barrier(
        S::ALL_TRANSFER,
        A::TRANSFER_WRITE,
        S::COMPUTE_SHADER | S::DRAW_INDIRECT,
        A::SHADER_STORAGE_WRITE | A::SHADER_STORAGE_READ | A::INDIRECT_COMMAND_READ,
    );
}

#[cfg(test)]
#[path = "tile_reset_gpu.rs"]
mod gpu;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_topologies_reset_all_commands() {
        for tri in [true, false] {
            let (grid, bytes) = reset([20, 12], tri).unwrap();
            assert_eq!(grid.extent, [20, 12]);
            assert_eq!(grid.multiplier, if tri { 3 } else { 6 });
            assert_eq!(bytes.len(), 120 * 16);
            for c in bytes.chunks_exact(16) {
                assert_eq!(c[..4], 1440u32.to_le_bytes());
                assert_eq!(c[4..], [0; 12]);
            }
        }
        assert!(records([u32::MAX, 1], true).is_err());
        assert!(records([0, 2], false).is_err());
    }

    #[test]
    fn equal_command_bytes_keep_distinct_reset_inputs() -> Result<()> {
        let (grid, commands) = reset([20, 12], true)?;
        for (extent, triangle) in [([12, 20], true), ([20, 12], false)] {
            let (other, bytes) = reset(extent, triangle)?;
            assert_eq!(commands, bytes);
            assert_ne!(grid, other);
        }
        Ok(())
    }

    #[test]
    fn expansion_checks_native_count_even_when_three_vertices_fit() -> Result<()> {
        let limit = u32::MAX / 6;
        let (_, bytes) = reset([limit, 1], true)?;
        assert_eq!(bytes[..4], (limit * 6).to_le_bytes());
        assert!((limit + 1).checked_mul(3).is_some());
        assert!(reset([limit + 1, 1], true).is_err());
        assert!(reset([u32::MAX, 2], false).is_err());
        Ok(())
    }
}
