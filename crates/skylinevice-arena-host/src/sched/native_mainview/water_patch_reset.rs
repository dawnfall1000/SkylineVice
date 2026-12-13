//! 0386E5A0 constructs four blocks through 0386E620. 062CE2A4 resets
//! +58 and 062CF3B0 resets +A8 for culling. The reset has no camera,
//! sampled inputs or work-list dependency. Do not elide it for count=0.
use super::{services, water_patch_program};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_output::startup_row180_passtables::selected_pass, startup_reader_chokes::Lease,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::{
    bind_tables::{BindTables, Bound, Route, SlotClass},
    startup_prim_rawview as raw,
};

struct Output {
    info: vk::DescriptorBufferInfo,
    lease: Lease,
    root: usize,
    view: usize,
    id: u16,
    range: Option<u64>,
    generation: u64,
}

fn output(
    m: &dyn TitleMemory,
    image: usize,
    block: usize,
    off: usize,
    bytes: u64,
    semantic: u32,
) -> Result<Output> {
    let root = m.u64_at(block + off)? as usize;
    let view = m.u64_at(block + off + 8)? as usize;
    let id = m.u16_at(m.global(semantic))?;
    let identity = || format!("+{off:x} root={root:#x} view={view:#x} id={id}");
    ensure!(
        root != 0 && view != 0 && id != 0,
        "missing patch output {}",
        identity()
    );
    let v =
        raw::acquire(image, view)?.with_context(|| format!("no live raw alias {}", identity()))?;
    let backing = raw::resolve_root(image, root)?
        .with_context(|| format!("no patch backing {}", identity()))?;
    ensure!(
        v.root == root
            && v.backing_generation == backing.generation
            && v.buffer == backing.buffer
            && v.shader_offset == 0
            && v.offset == backing.base
            && v.range == bytes
            && backing.size == bytes,
        "patch view mismatch {} offset={} bias={} range={} backing={}+{}",
        identity(),
        v.offset,
        v.shader_offset,
        v.range,
        backing.base,
        backing.size
    );
    let range = if m.u16_at(root + 0x12)?.wrapping_sub(1) < m.u16_at(m.global(0x0E7B_BC50))? {
        Some(u64::from(m.u32_at(view + 0x12)?) | u64::from(m.u16_at(view + 0x16)?) << 32)
    } else {
        None
    };
    Ok(Output {
        info: v.descriptor(),
        lease: v,
        root,
        view,
        id,
        range,
        generation: backing.generation,
    })
}

fn separate(a: vk::DescriptorBufferInfo, b: vk::DescriptorBufferInfo) -> Result<()> {
    let end_a = a.offset.checked_add(a.range).context("patch A overflow")?;
    let end_b = b.offset.checked_add(b.range).context("patch B overflow")?;
    ensure!(
        a.buffer != b.buffer || end_a <= b.offset || end_b <= a.offset,
        "overlapping patch outputs"
    );
    Ok(())
}

pub(super) fn reset(
    m: &dyn TitleMemory,
    image: usize,
    receiver: usize,
    segment: vk::CommandBuffer,
    frame: sv_frame::FrameGeneration,
    t: &mut BindTables,
    emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<String> {
    reset_block(m, image, receiver, 0x58, segment, frame, t, emit)
}

pub(super) fn reset_cull(
    m: &dyn TitleMemory,
    image: usize,
    receiver: usize,
    segment: vk::CommandBuffer,
    frame: sv_frame::FrameGeneration,
    t: &mut BindTables,
    emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<String> {
    reset_block(m, image, receiver, 0xA8, segment, frame, t, emit)
}

fn reset_block(
    m: &dyn TitleMemory,
    image: usize,
    receiver: usize,
    offset: usize,
    segment: vk::CommandBuffer,
    frame: sv_frame::FrameGeneration,
    t: &mut BindTables,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<String> {
    receiver
        .checked_add(0xf0)
        .context("water patch receiver overflow")?;
    let block = receiver + offset;
    let cull = offset == 0xA8;
    let site = if cull { "062CF3B0" } else { "062CE2A4" };
    let count = m.u32_at(receiver + 0x4c)?;
    let flags = [m.u8_at(receiver + 0xA0)?, m.u8_at(receiver + 0xf0)?];
    let direct = [
        m.u64_at(receiver + 0x50)?,
        m.u64_at(block + 8)?,
        m.u64_at(block + 16)?,
        m.u64_at(block + 24)?,
        m.u64_at(block + 32)?,
    ];
    let effect = m.global_ptr(0x0B3D_3958)?;
    let selector = m.u8_at(m.global(0x0B3D_3960))?;
    let selected = selected_pass(image, effect, selector.into(), 0).map(|(_, e, p)| (e, p));
    let a = output(m, image, block, 0x28, 96, 0x0B3D_39B2);
    let b = output(m, image, block, 0x38, 64, 0x0B3D_39B4);
    let describe = |o: &Result<Output>| match o {
        Ok(v) => format!(
            "{:#x}/{:#x} gen={} id={} {:?}",
            v.root, v.view, v.generation, v.id, v.info
        ),
        Err(e) => format!("{e:#}"),
    };
    let details = format!(
        "patches={count} flags={flags:?} direct={direct:x?} effect={effect:#x}/{selector} pass={selected:?} reset=[{}, {}]",
        describe(&a),
        describe(&b)
    );
    ensure!(
        a.is_ok() && b.is_ok() && selected == Some((850, 0)),
        "{site} needs patch inputs {details}"
    );
    let outputs = [a?, b?];
    separate(outputs[0].info, outputs[1].info)?;
    ensure!(
        outputs[0].id >> 2 != outputs[1].id >> 2,
        "colliding patch storage slots {details}"
    );
    for v in &outputs {
        if let Some(range) = v.range {
            emit(v.root as u64, range, 0x85)?;
        }
    }
    for v in &outputs {
        t.bind(
            Route::GraphicsOnly,
            SlotClass::C12,
            v.id,
            Bound::record(v.view),
        )?;
    }
    services::with_job_recording(&mut |rec| {
        // reader_recorder sets dynamic_rendering for device support.
        // The depth owner ends its scope before the target publications.
        ensure!(
            rec.key == Some(frame) && rec.command == segment,
            "water patch segment changed"
        );
        let barriers = outputs.each_ref().map(|v| {
            vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .src_access_mask(vk::AccessFlags2::MEMORY_WRITE | vk::AccessFlags2::MEMORY_READ)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(v.info.buffer)
                .offset(v.info.offset)
                .size(v.info.range)
        });
        // SAFETY: job primary outside rendering. Dependencies cover both
        // live allocations and dispatch keeps the two raw view leases.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
            );
            water_patch_program::record(rec, outputs.each_ref().map(|v| (v.info, v.lease.clone())))
        }
    })
    .with_context(|| details.clone())?;
    let (key, message) = if cull {
        ("water-cull-reset", "water cull CS2902 recorded")
    } else {
        ("water-patch-reset", "water patch CS2902 recorded")
    };
    super::job::log_once(key, || {
        format!("{message} {frame:?} command={segment:?} groups=1x1x1 {details}")
    });
    Ok(details)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_ranges_may_share_a_slab_but_never_overlap() -> Result<()> {
        let a = vk::DescriptorBufferInfo::default().offset(64).range(96);
        let b = vk::DescriptorBufferInfo::default().offset(160).range(64);
        separate(a, b)?;
        separate(b, a)?;
        assert!(separate(a, b.offset(159)).is_err());
        assert!(separate(a, b.offset(u64::MAX)).is_err());
        Ok(())
    }
}
