//! MainView 036A699A (MV-08 row 93). CS2703 writes 120 identical
//! DrawIndirect commands. CS2706 can subsequently set instanceCount to one.
//! This reset alone never authorizes a draw.
use super::{services, tile_link, tile_planes};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_effect_readiness::PassStages,
    startup_native_pass_slots as slots,
    startup_row180_mode2_buffers::acquire_tiled_arguments,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::OnceLock;

fn records([x, y]: [u32; 2], triangle: bool) -> Result<[u8; 1920]> {
    ensure!(x > 0 && y > 0, "empty tile extent");
    let count = x
        .checked_mul(y)
        .and_then(|n| n.checked_mul(if triangle { 3 } else { 6 }))
        .context("tile vertex count overflow")?;
    let mut bytes = [0; 1920];
    for cmd in bytes.chunks_exact_mut(16) {
        cmd[..4].copy_from_slice(&count.to_le_bytes());
    }
    Ok(bytes)
}

fn initial_link(
    m: &dyn TitleMemory,
    image: usize,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Result<String> {
    let selector = usize::from(m.u8_at(m.global(0xb9aaaf2))?);
    let db = crate::startup_post_services::effect_readiness("tiled_lighting")?;
    let e = db
        .effect("tiled_lighting")
        .context("missing tiled effect")?;
    let pass = e.pass(selector, 2).context("missing initial tile pass")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("missing initial tile compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, 2705),
        "unexpected initial stage {id:?}"
    );
    let mut hashes = std::collections::BTreeMap::new();
    let link = slots::link_compute_stage(&db, e, "tiled_lighting", id, &mut |class, hash| {
        let id = slots::engine_semantic_id(image, class, hash);
        if id != 0 {
            hashes.insert((class, id >> 2), hash);
        }
        id
    })?;
    let paths = tile_link::initial(m, &link);
    let tables = &ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<services::ArenaBindTables>())
        .context("missing material tables")?
        .tables;
    let (_, enabled) = crate::vk_device::try_shader_device().context("missing tile device")?;
    let shader = super::tile_formats::lower(&db, &pass.stages, id, enabled)?;
    let pipeline = super::tile_formats::check_pipeline(&shader, enabled);
    let inherited =
        super::tile_inherited::acquire(m, image, &link, tables, &hashes, &shader.descriptors)
            .map(|set| set.len());
    Ok(format!(
        "paths={paths:?} pipeline={pipeline:?} inherited={inherited:?} misses={:?}",
        link.misses
    ))
}

fn inspect(m: &dyn TitleMemory, image: usize) -> Result<String> {
    let planes = tile_planes::acquire(m, image);
    let links = (|| -> Result<_> {
        let selector = usize::from(m.u8_at(m.global(0xb9aaaf2))?);
        let db = crate::startup_post_services::effect_readiness("tiled_lighting")?;
        let e = db
            .effect("tiled_lighting")
            .context("missing tiled effect")?;
        let pass = e.pass(selector, 3).context("missing material tile pass")?;
        let PassStages::Compute(id) = pass.stages else {
            bail!("missing material compute")
        };
        ensure!(
            (id.family, id.ordinal) == (5, 2706),
            "unexpected material stage {id:?}"
        );
        let link = slots::link_compute_stage(&db, e, "tiled_lighting", id, &mut |class, hash| {
            slots::engine_semantic_id(image, class, hash)
        })?;
        let paths = tile_link::paths(m, &link);
        let key = tile_link::constant_key(&link);
        let (_, enabled) = crate::vk_device::try_shader_device().context("missing tile device")?;
        let pipeline = super::tile_formats::lower(&db, &pass.stages, id, enabled)
            .and_then(|s| super::tile_formats::check_pipeline(&s, enabled));
        Ok(format!(
            "paths={paths:?} constant={key:?} pipeline={pipeline:?}"
        ))
    })();
    Ok(format!("planes={planes:?} link={links:?}"))
}

pub(super) fn record(
    image: usize,
    frame: sv_frame::FrameGeneration,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Result<()> {
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "wrong title image");
    static DIAG: OnceLock<bool> = OnceLock::new();
    if *DIAG.get_or_init(|| std::env::var("SKYLINEVICE_DIAG_RSF_INPUTS").as_deref() == Ok("1")) {
        static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
        if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
            // Observe the current tables without draining deferred publications.
            let outputs = super::tile_outputs::acquire(&m, image);
            let diffuse = super::tile_diffuse::acquire(image);
            let sample = super::tile_sample::acquire(&m, image);
            let depth = super::tile_depth::acquire(&m, image);
            let link = initial_link(&m, image, ctx);
            eprintln!(
                "SkylineVice frame graph mainview: CS2705 outputs={outputs:?} diffuse={diffuse:?} sample={sample:?} depth={depth:?} link={link:?}"
            );
            if let Ok(binding) = depth {
                super::tile_depth_stage::observe_seed(image, frame, &binding)?;
            }
        }
        super::job::log_once("material-mask-inputs", || {
            format!("CS2706 input audit {:?}", inspect(&m, image))
        });
    }
    // 036A5322..538B stores 3 or 6 at constant +8. +10 and +14
    // are the dimensions of B9AABB8 clamped to at least one per axis.
    let (_, _, extent) = tile_planes::dispatch(&m)?;
    let bytes = records(extent, m.u8_at(m.global(0xb9aaea1))? != 0)?;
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
        unsafe { update(rec.device, rec.command, b, &bytes) };
        Ok(())
    })?;
    super::job::log_once("material-reset", || {
        format!(
            "MV-08 CS2703 reset recorded {frame:?} extent={extent:?} vertices={} commands=120",
            u32::from_le_bytes(bytes[..4].try_into().unwrap())
        )
    });
    Ok(())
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
        for (tri, n) in [(true, 720u32), (false, 1440)] {
            let bytes = records([20, 12], tri).unwrap();
            assert_eq!(bytes.len(), 120 * 16);
            for c in bytes.chunks_exact(16) {
                assert_eq!(c[..4], n.to_le_bytes());
                assert_eq!(c[4..], [0; 12]);
            }
        }
        assert!(records([u32::MAX, 1], true).is_err());
        assert!(records([0, 2], false).is_err());
    }
}
