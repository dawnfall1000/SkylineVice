//! Particle prerender begin, 08210E40..08210EA1. The producer resolves the
//! seven native views before entering this compute-only recording.
use crate::{
    native_mainview::services,
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_reader_chokes::Lease,
    vk_device,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_shader::{Lowered, Stage};

const GROUPS: [u32; 3] = [24, 1, 1];
const INPUTS: usize = 7;
type Endpoint = (Resource, Lease, vk::DescriptorBufferInfo, u32);

fn barrier(info: vk::DescriptorBufferInfo) -> vk::BufferMemoryBarrier2<'static> {
    vk::BufferMemoryBarrier2::default()
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(info.buffer)
        .offset(info.offset)
        .size(info.range)
}

pub(super) fn record(code: Lowered, mut resources: BTreeMap<String, Endpoint>) -> Result<()> {
    ensure!(
        code.stage == Stage::Compute
            && code.descriptors.len() == INPUTS
            && resources.len() == INPUTS,
        "CS1124 expected seven compute bindings, shader={:?} supplied={:?}",
        code.descriptors,
        resources.keys()
    );
    let key = crate::startup_output::active_frame_generation()?;
    let mut bindings = Vec::with_capacity(INPUTS);
    let mut strides = BTreeMap::new();
    let mut before = Vec::with_capacity(INPUTS);
    let mut after = Vec::new();
    let memory = vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE;
    for d in &code.descriptors {
        let name = d.source.key();
        let (resource, lease, info, stride) = resources
            .remove(&name)
            .with_context(|| format!("CS1124 missing or repeated resource {name}"))?;
        ensure!(
            strides.insert(d.binding, stride).is_none(),
            "CS1124 duplicate binding {}",
            d.binding
        );
        ensure!(
            info.buffer != vk::Buffer::null()
                && info.range != 0
                && info.range != vk::WHOLE_SIZE
                && info.offset.checked_add(info.range).is_some(),
            "CS1124 invalid range for {name}: {info:?}"
        );
        ensure!(
            match resource {
                Resource::Buffer(b) =>
                    b.buffer == info.buffer && b.offset == info.offset && b.range == info.range,
                Resource::Texel { view, .. } => view != vk::BufferView::null(),
                _ => false,
            },
            "CS1124 invalid buffer binding or barrier range for {name}"
        );
        let mut access = vk::AccessFlags2::SHADER_READ;
        if d.writable {
            access |= vk::AccessFlags2::SHADER_WRITE;
            after.push(
                barrier(info)
                    .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .dst_access_mask(memory),
            );
        }
        before.push(
            barrier(info)
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .src_access_mask(memory)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .dst_access_mask(access),
        );
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    ensure!(!after.is_empty(), "CS1124 missing writable outputs");
    let mut push = vec![0; code.push.dwords as usize];
    for field in &code.push.fields {
        // The lowering reserves space for the original user pointer words.
        if field.name == "user" {
            continue;
        }
        let stride = field
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|i| strides.get(&i))
            .filter(|&&v| v != 0 && field.dwords == 1)
            .with_context(|| format!("CS1124 unresolved scalar {field:?}"))?;
        *push
            .get_mut(field.at as usize)
            .context("CS1124 push offset out of range")? = *stride;
    }
    let (_, enabled) = vk_device::try_shader_device().context("missing CS1124 device")?;
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing CS1124 renderer pool")?;
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[code],
            None,
        )?
    };
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "CS1124 recording changed");
        prepared.validate_dispatch(rec, GROUPS)?;
        // Protect the barrier ranges even if dispatch's own retention fails.
        (rec.retain)(prepared.clone())?;
        // SAFETY: this compute job owns the active primary outside rendering.
        // The prepared set retains every participating view through the fence.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&before),
            );
            prepared.dispatch(rec, GROUPS)?;
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&after),
            );
        }
        Ok(())
    })
}
