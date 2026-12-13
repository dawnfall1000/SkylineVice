//! CS2902 seeds XYZ = (0,1,1) at +20h. CS2904/6 increment X only
//! after comparing each large-job allocation with F186+E0h. CS2907
//! indexes one 20-byte job per workgroup, with no CPU count readback.
use super::{services, water_patch_texels::Endpoint};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_effect_readiness::PassStages,
    startup_output::startup_row180_passtables::selected_pass,
    startup_reader_draws::{BufferSlice, Table},
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::startup_prim_rawview as raw;
use sv_shader::{BindingDetail, Comp, DescKind, ResourcePath};

const EFFECT: &str = "water_micro_geom_renderer";

pub(super) fn record(
    m: &dyn TitleMemory,
    image: usize,
    frame: sv_frame::FrameGeneration,
    command: vk::CommandBuffer,
    block: usize,
    cap: [u32; 2],
    out: &Endpoint,
    produced: super::water_patch_record::Written,
    variation: usize,
) -> Result<()> {
    ensure!(
        matches!(variation, 4 | 5),
        "unexpected indirect variation {variation}"
    );
    let selector = usize::from(m.u8_at(m.global(0x0B3D_3961))?);
    let (db, e, p) = selected_pass(image, m.global_ptr(0x0B3D_3958)?, selector, variation)
        .context("unavailable patch writing pass")?;
    let effect = db.effect(EFFECT).context("water effect")?;
    let pass = effect
        .pass(selector, variation)
        .context("missing writing variation")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("non-compute patch writer")
    };
    ensure!(
        e == 850 && p == pass.ordinal && selector == 1 && (id.family, id.ordinal) == (5, 2907),
        "unexpected writing pass {e}/{p} {id:?}"
    );
    let link = crate::startup_native_pass_slots::link_compute_stage(
        &db,
        effect,
        EFFECT,
        id,
        &mut |class, hash| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash),
    )?;
    for (table, cell, dword) in [(Table::A, 0x0B3D_39A4, 0), (Table::C, 0x0B3D_39BA, 2)] {
        let semantic = m.u16_at(m.global(cell))?;
        ensure!(
            semantic != 0
                && link.keys().iter().any(|k| k.table == table
                    && k.slot == semantic >> 2
                    && k.dword == dword
                    && link.user[usize::from(k.stage)] == 2),
            "missing CS2907 semantic {cell:x}"
        );
    }
    let (_, enabled) = vk_device::try_shader_device().context("missing indirect device")?;
    let shader = crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
        &db,
        &pass.stages,
        id,
        enabled,
    )?;
    ensure!(shader.descriptors.len() == 2, "CS2907 descriptor count");
    let param = m.u64_at(block + 0x28)? as usize;
    let args =
        raw::acquire(image, m.u64_at(block + 0x30)? as usize)?.context("missing arguments")?;
    // 0386E730 creates the 24-dword grid via 025D58D0. It is
    // independent of the keyed job storage and misc work-word root.
    let (owner, usage) = crate::startup_prim_grid_roots::dedicated_root(image, param)
        .context("missing dedicated water argument grid")?;
    ensure!(
        param != 0
            && args.root == param
            && args.buffer == produced.arguments
            && args.buffer == owner.buffer
            && args.backing_generation == owner.generation
            && owner.base == 0
            && args.offset == 0
            && args.shader_offset == 0
            && args.range == 96
            && owner.size == 96,
        "invalid patch arguments"
    );
    let arguments = BufferSlice {
        buffer: owner.buffer,
        offset: 0,
        range: owner.size,
        lease: owner.lease,
    };
    let jobs =
        raw::acquire(image, m.u64_at(block + 0x20)? as usize)?.context("missing job view")?;
    let root = m.u64_at(block + 0x18)? as usize;
    ensure!(
        jobs.buffer == produced.jobs
            && jobs.root == root
            && jobs.shader_offset == 0
            && jobs.offset == 0
            && jobs.range == u64::from(cap[1]) * 20
            && jobs.shape.class.element_stride() == 20
            && jobs.buffer != out.range.buffer
            && jobs.buffer != args.buffer,
        "invalid CS2907 jobs {:?}",
        jobs.shape
    );
    let mut bindings = Vec::new();
    let mut push = vec![0; shader.push.dwords as usize];
    for d in &shader.descriptors {
        ensure!(
            d.detail == BindingDetail::Single,
            "unexpected CS2907 descriptor {d:?}"
        );
        let (resource, lease) = if d.source == ResourcePath::user(2, 0)
            && !d.writable
            && d.kind == DescKind::StorageBuffer
        {
            (
                Resource::Buffer(jobs.descriptor()),
                jobs.clone() as crate::startup_reader_chokes::Lease,
            )
        } else {
            ensure!(
                d.source == ResourcePath::user(2, 16)
                    && d.writable
                    && d.kind
                        == DescKind::TexelBuffer {
                            storage: true,
                            comp: Comp::Uint
                        },
                "invalid patch writer {d:?}"
            );
            let stride = shader
                .push
                .field(&format!("buffer_stride_{}", d.binding))
                .context("missing patch stride")?;
            push[stride.at as usize] = 8;
            (out.resource, out.lease.clone())
        };
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    ensure!(
        shader.push.fields.len() == 2 && shader.push.field("user").is_some(),
        "CS2907 push {:?}",
        shader.push
    );
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing patch device")?;
        let limits = unsafe {
            pool.owner
                .instance
                .get_physical_device_properties(pool.physical)
        }
        .limits;
        ensure!(
            cap[1] <= limits.max_compute_work_group_count[0],
            "job capacity exceeds indirect dispatch limit"
        );
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[shader],
            None,
        )?
    };
    let ready = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(frame) && rec.command == command,
            "indirect patch recording changed"
        );
        ready.validate_indirect(rec, &arguments, usage, 0x20)?;
        let dep = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(
                vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
            )];
        // SAFETY: the direct producer and reset recorded in this primary.
        // dispatch_indirect supplies the separate indirect-read dependency.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&dep),
            );
            ready.dispatch_indirect(rec, arguments.clone(), usage, 0x20)
        }
    })
}
