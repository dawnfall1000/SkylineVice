//! FetchWaterTintData, 082110A7. The private constants are coherent and
//! initialized before submission. The sampled views and banks have producers.
use super::{depth_processing_access, services};
use crate::{
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_reader_chokes::{Lease, NativeBinding},
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_shader::{DescKind, Lowered, Stage};

const GROUPS: [u32; 3] = [8, 1, 1];
type Input = (Resource, Lease, u32);

// Match each tracked endpoint to one bound view. Two texture slots may
// legitimately sample the same view. Match their multiplicity as well.
fn validate_endpoints(
    mut sampled: Vec<(vk::ImageView, vk::Format)>,
    mut reads: Vec<vk::DescriptorBufferInfo>,
    output: vk::DescriptorBufferInfo,
    endpoints: &[(NativeBinding, bool)],
) -> Result<()> {
    ensure!(
        sampled.len() == 4 && reads.len() == 3 && endpoints.len() == 6,
        "CS1123 expected four textures, two constants and two banks"
    );
    ensure!(
        reads.iter().all(|b| b.buffer != output.buffer
            || b.offset
                .checked_add(b.range)
                .is_some_and(|end| end <= output.offset)
            || output
                .offset
                .checked_add(output.range)
                .is_some_and(|end| end <= b.offset)),
        "CS1123 input buffers alias tint output"
    );
    let mut matched_output = false;
    for (endpoint, writable) in endpoints {
        match endpoint {
            NativeBinding::Image { view, format, .. } if !*writable => {
                let i = sampled
                    .iter()
                    .position(|v| *v == (*view, *format))
                    .with_context(|| format!("CS1123 unbound sampled view {view:?}"))?;
                sampled.swap_remove(i);
            }
            NativeBinding::Buffer {
                buffer,
                offset,
                range,
                shader_offset: 0,
                ..
            } => {
                let same = |b: &vk::DescriptorBufferInfo| {
                    b.buffer == *buffer && b.offset == *offset && b.range == *range
                };
                if *writable {
                    ensure!(
                        !matched_output && *range == 6144 && same(&output),
                        "CS1123 mismatched tint output {endpoint:?}"
                    );
                    matched_output = true;
                } else {
                    ensure!(*range == 8192, "CS1123 invalid input span {range}");
                    let i = reads
                        .iter()
                        .position(same)
                        .context("CS1123 unbound input bank")?;
                    let _ = reads.swap_remove(i);
                }
            }
            _ => bail!("CS1123 unexpected endpoint {endpoint:?}"),
        }
    }
    ensure!(
        sampled.is_empty() && reads.len() == 2 && matched_output,
        "CS1123 incomplete bank or sampled view access"
    );
    Ok(())
}

pub(super) fn record(
    image: usize,
    code: Lowered,
    mut resources: BTreeMap<String, Input>,
    endpoints: &[(NativeBinding, bool)],
) -> Result<()> {
    ensure!(
        code.stage == Stage::Compute && code.descriptors.len() == 9 && resources.len() == 8,
        "CS1123 expected eight inputs and a static sampler, shader={:?} supplied={:?}",
        code.descriptors,
        resources.keys()
    );
    let key = crate::startup_output::active_frame_generation()?;
    let mut bindings = Vec::with_capacity(8);
    let mut strides = BTreeMap::new();
    let mut sampled = Vec::new();
    let mut reads = Vec::new();
    let mut write = None;
    for d in &code.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let name = d.source.key();
        let (resource, lease, stride) = resources
            .remove(&name)
            .with_context(|| format!("CS1123 missing or repeated binding {name}"))?;
        ensure!(
            strides.insert(d.binding, stride).is_none(),
            "CS1123 duplicate binding {}",
            d.binding
        );
        match (&d.kind, resource, d.writable) {
            (
                DescKind::SampledImage { .. },
                Resource::Image {
                    info,
                    format,
                    storage: false,
                    ..
                },
                false,
            ) => {
                ensure!(
                    info.image_layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    "CS1123 incorrect sampled layout at {name}"
                );
                sampled.push((info.image_view, format));
            }
            (DescKind::StorageBuffer, Resource::Buffer(info), false) => reads.push(info),
            (DescKind::StorageBuffer, Resource::Buffer(info), true) => {
                ensure!(
                    write.replace(info).is_none(),
                    "CS1123 multiple tint outputs"
                );
            }
            _ => bail!("CS1123 unexpected descriptor {d:?}"),
        }
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    ensure!(
        resources.is_empty(),
        "CS1123 unused resources {:?}",
        resources.keys()
    );
    let output = write.context("CS1123 missing output")?;
    validate_endpoints(sampled, reads, output, endpoints)?;

    let mut push = vec![0; code.push.dwords as usize];
    for field in &code.push.fields {
        if field.name == "user" {
            continue;
        }
        let value = field
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|s| s.parse::<u32>().ok())
            .and_then(|i| strides.get(&i))
            .filter(|&&s| s != 0 && field.dwords == 1)
            .with_context(|| format!("CS1123 unresolved scalar {field:?}"))?;
        *push
            .get_mut(field.at as usize)
            .context("CS1123 push offset out of range")? = *value;
    }
    let (_, enabled) = vk_device::try_shader_device().context("missing CS1123 device")?;
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing CS1123 renderer pool")?;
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
    let barrier = [vk::BufferMemoryBarrier2::default()
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(output.buffer)
        .offset(output.offset)
        .size(output.range)
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .dst_access_mask(vk::AccessFlags2::SHADER_READ | vk::AccessFlags2::SHADER_WRITE)];
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "CS1123 recording changed");
        prepared.validate_dispatch(rec, GROUPS)?;
        (rec.retain)(prepared.clone())?;
        depth_processing_access::prepare(rec, image, endpoints)
            .context("CS1123 input and output access")?;
        // SAFETY: this compute job owns the primary outside rendering. All
        // views are retained and access has transitioned on this same queue.
        unsafe {
            prepared.dispatch(rec, GROUPS)?;
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
            );
        }
        Ok(())
    })
}
