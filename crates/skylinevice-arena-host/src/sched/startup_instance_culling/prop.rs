//! Prepare the mounted InstanceCulling CS619, CS621 and CS624 bindings at the job callback.
//! Only phase 35's leading CS619 dispatch is recorded. Later dispatches and
//! capacity flushes remain pending.

#[path = "billboard_views.rs"]
mod billboard_views;
#[path = "geometry_views.rs"]
mod geometry_views;
#[path = "prop_images.rs"]
mod prop_images;

use super::prop_pipeline::WorkRecords;
use super::{
    Dispatch, Variant, declared_readiness, prop_pipeline, schedule::Schedule, storage::Storage,
};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_effect_readiness::PassStages;
use crate::startup_reader_chokes::Recording;
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Cs619,
    Cs621,
    Cs624,
}

impl Pass {
    fn ordinal(self) -> u32 {
        match self {
            Self::Cs619 => 619,
            Self::Cs621 => 621,
            Self::Cs624 => 624,
        }
    }

    fn variant(self) -> Variant {
        match self {
            Self::Cs619 => Variant::Prop,
            Self::Cs621 => Variant::Cs621,
            Self::Cs624 => Variant::Cs624,
        }
    }

    fn hash(self) -> u64 {
        match self {
            Self::Cs619 => 0x81ce_f02d_99e1_1681,
            Self::Cs621 => 0x0a17_04d6_bc4a_1989,
            Self::Cs624 => 0xd1e3_6b98_85a2_2bad,
        }
    }

    fn site(self) -> &'static str {
        match self {
            Self::Cs619 => "instance culling CS619 descriptors",
            Self::Cs621 => "instance culling CS621 descriptors",
            Self::Cs624 => "instance culling CS624 descriptors",
        }
    }
}

// Both verified shaders bypass every work-record store on the ID-zero path
// (CS621 PCs 614/620/624 -> 6D0). Only simple triples prove that path.
fn work_mode(
    present: bool,
    capacity: u32,
    partially_bound: bool,
    triples: Option<&[u32]>,
) -> Result<WorkRecords> {
    if present {
        return Ok(WorkRecords::Bound);
    }
    ensure!(
        capacity == 0,
        "missing culling work records for capacity {capacity}"
    );
    ensure!(
        partially_bound,
        "culling unused work records require partially bound descriptors"
    );
    let triples = triples.context("missing culling mesh lists for unused work records")?;
    for (index, triple) in triples.chunks(3).enumerate() {
        ensure!(
            triple.len() == 3 && triple[0] == 0 && triple[2] == 0,
            "culling work records unavailable for triple {index}: {triple:?}"
        );
    }
    Ok(WorkRecords::Unused)
}

fn strides(words: &[u32], leases: usize) -> Result<Vec<u32>> {
    ensure!(words.len() % 8 == 0, "incomplete culling source record");
    let count = u32::try_from(leases)?
        .checked_add(1)
        .context("culling descriptor count overflow")?;
    let mut result = Vec::new();
    let len = (count as usize)
        .checked_add(1)
        .context("culling stride count overflow")?;
    result.try_reserve_exact(len)?;
    result.extend_from_slice(&[count, 4]); // Descriptor zero is the entire read-only blob.
    result.resize(len, 0);
    for row in words.chunks_exact(8).filter(|row| row[2] == 2) {
        let index = row[3] as usize;
        let slot = result[2..]
            .get_mut(index)
            .context("culling structured source index out of bounds")?;
        ensure!(
            matches!(row[4], 16 | 64),
            "culling invalid source stride {}",
            row[4]
        );
        ensure!(
            *slot == 0 || *slot == row[4],
            "culling conflicting stride for lease {index}"
        );
        *slot = row[4];
    }
    ensure!(
        !result[2..].contains(&0),
        "culling structured source missing stride"
    );
    Ok(result)
}

fn work_list(indices: &[u32], offset: usize, groups: u32, records: u32) -> Result<Vec<u32>> {
    let end = offset
        .checked_add(groups as usize)
        .context("culling work span overflow")?;
    let slice = indices
        .get(offset..end)
        .context("culling work span outside schedule")?;
    let mut words = Vec::new();
    words.try_reserve_exact(slice.len())?;
    for &record in slice {
        ensure!(
            record < records,
            "culling record {record} outside {records} items"
        );
        words.push(
            record
                .checked_mul(92)
                .context("culling item offset overflow")?,
        );
    }
    Ok(words)
}

fn push(dispatch: Dispatch, pass: Pass) -> Vec<u32> {
    let mut words = vec![0, 0, 0, 0, 0, 0, dispatch.first_lane, 4, 16];
    if pass == Pass::Cs624 {
        words.push(8); // b13 billboard output stride
    }
    words
}

fn upload(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    words: &[u32],
) -> Result<OwnedBuffer> {
    ensure!(!words.is_empty(), "culling empty storage upload");
    let size = std::mem::size_of_val(words);
    // SAFETY: memory was queried from this device. The fresh allocation has
    // no in-flight users and u32 words have no padding.
    unsafe {
        let mut buffer = OwnedBuffer::allocate(
            device,
            memory,
            size as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(std::slice::from_raw_parts(words.as_ptr().cast(), size))?;
        Ok(buffer)
    }
}

fn mounted_pipeline(
    image: usize,
    device: &Device,
    limits: &vk::PhysicalDeviceLimits,
    technique: u8,
    variation: u32,
    count: u32,
    mode: WorkRecords,
    pass: Pass,
    image_count: u32,
) -> Result<Arc<prop_pipeline::Pipeline>> {
    let mem = ImageMemory::live()?;
    let handle = mem.u64_at(mem.global(0x0BF6_EC48))? as usize;
    let ready = declared_readiness(image, "InstanceCulling", handle)
        .with_context(|| format!("unowned InstanceCulling effect {handle:#x}"))?;
    let effect = ready
        .effect("InstanceCulling")
        .context("missing InstanceCulling")?;
    let index = effect
        .techniques
        .get(usize::from(technique))
        .context("missing culling technique")?
        .passes
        .clone()
        .nth(variation as usize)
        .context("missing culling variation")?;
    let row = effect
        .passes
        .get(index)
        .context("missing culling linked pass")?;
    let PassStages::Compute(id) = &row.stages else {
        bail!("culling linked pass is not compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, pass.ordinal()),
        "unexpected culling stage {id:?}"
    );
    let key = ready.stage(*id).context("missing culling stage")?.key;
    ensure!(
        Variant::from_stage(technique, variation, key) == Some(pass.variant()),
        "culling mounted key changed to {key:#x}"
    );
    let input = sv_shader::fxdb::pass_stage_input(&ready, &row.stages, *id)?;
    let hash = sv_shader::fnv1a64(input.code);
    ensure!(
        hash == pass.hash(),
        "unexpected culling code hash {hash:#018x}"
    );
    // Verify the live pass even on cache hits. Only the miss lowers code.
    let lower = || sv_shader::lower(&input, &sv_shader::Options::default());
    match pass {
        Pass::Cs619 => prop_pipeline::pipeline619(device, limits, count, image_count, mode, lower),
        Pass::Cs621 => prop_pipeline::pipeline(device, limits, count, mode, lower),
        Pass::Cs624 => {
            ensure!(mode == WorkRecords::Bound, "CS624 requires bound work records");
            prop_pipeline::pipeline624(device, limits, count, image_count, lower)
        }
    }
}

struct PreparedSegment {
    schedule_index: usize,
    bound: prop_pipeline::Bound,
    _work: OwnedBuffer,
    groups: [u32; 3],
    push: Vec<u32>,
}

struct PreparedBindings {
    segments: Vec<PreparedSegment>,
    _strides: OwnedBuffer,
    _image_count: Option<OwnedBuffer>,
    storage: Arc<Storage>,
}

fn prepare_segments(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
    enabled: EnabledShaderFeatures,
    schedule: &Schedule,
    pass: Pass,
    only: Option<usize>,
) -> Result<(WorkRecords, usize, Arc<PreparedBindings>)> {
    ensure!(
        enabled.runtime_descriptor_array() && enabled.storage_buffer_array_non_uniform_indexing(),
        "culling requires runtime descriptor arrays and nonuniform storage buffer indexing"
    );
    let triples = storage
        .prepared
        .mesh_lists
        .as_ref()
        .map(|m| m.triples.as_slice());
    let mode = work_mode(
        storage.work_records.is_some(),
        storage.prepared.capacity,
        enabled.descriptor_indexing().partially_bound,
        triples,
    )?;
    let work_records = storage
        .work_records
        .as_ref()
        .map_or(vk::Buffer::null(), OwnedBuffer::handle);
    let read = storage
        .read_only
        .as_ref()
        .context("missing culling read-only blob")?
        .handle();
    let writable = storage
        .writable
        .as_ref()
        .context("missing culling writable buffer")?
        .handle();
    let dispatch = storage
        .dispatch
        .as_ref()
        .context("missing culling dispatch counter")?
        .handle();
    let selection = storage
        .selection
        .as_ref()
        .context("missing culling selection buffer")?
        .handle();
    let layout = storage
        .read_layout
        .as_ref()
        .context("missing culling read layout")?;
    let inputs = storage
        .prepared
        .inputs
        .as_ref()
        .context("missing culling instance inputs")?;
    let mut images = Vec::new();
    let image_bindings = if pass != Pass::Cs621 {
        ensure!(
            enabled.sampled_image_array_non_uniform_indexing(),
            "culling requires nonuniform sampled image indexing"
        );
        ensure!(!layout.views.is_empty(), "missing culling sampled views");
        super::phase_images::validate_cs619(
            storage.prepared.phase_inputs.as_ref().context("missing culling phase inputs")?,
        )?;
        images.try_reserve_exact(layout.views.len())?;
        for (index, view) in layout.views.iter().enumerate() {
            ensure!(
                view.view_type() == vk::ImageViewType::TYPE_2D
                    && view.range().layer_count == 1
                    && matches!(view.format(), vk::Format::R32_SFLOAT | vk::Format::R8G8B8A8_UNORM)
                    && view.image().usage.contains(vk::ImageUsageFlags::SAMPLED),
                "culling sampled view {index} type={:?} layers={} format={:?} usage={:?}",
                view.view_type(),
                view.range().layer_count,
                view.format(),
                view.image().usage
            );
            images.push(view.view());
        }
        let projection = storage
            .projection
            .as_ref()
            .context("missing culling projection")?
            .handle();
        let depth = storage
            .depth_params
            .as_ref()
            .context("missing culling depth parameters")?
            .handle();
        let count = upload(rec.device, memory, &[u32::try_from(images.len())?])?;
        Some((projection, depth, count))
    } else {
        None
    };
    let words = strides(&inputs.words, inputs.leases.len())?;
    ensure!(
        layout.descriptors == words[0],
        "culling source count differs from read layout"
    );
    let mut sources = Vec::new();
    sources.try_reserve_exact(layout.descriptors as usize)?;
    sources.push(read);
    for (index, lease) in inputs.leases.iter().enumerate() {
        sources.push(
            lease
                .as_ref()
                .with_context(|| format!("missing culling source {index}"))?
                .handle(),
        );
    }
    let stride_buffer = upload(rec.device, memory, &words)?;
    let mut segments = Vec::new();
    for (schedule_index, scheduled) in schedule.segments.iter().enumerate() {
        if only.is_some_and(|index| index != schedule_index) || scheduled.stage_ordinal != pass.ordinal() {
            continue;
        }
        let Some(d) = scheduled.segment.dispatch else {
            continue;
        };
        let group = storage
            .prepared
            .groups
            .get(scheduled.group_index)
            .context("culling group outside batch")?;
        let pipeline = mounted_pipeline(
            image,
            rec.device,
            limits,
            group.technique,
            group.pass,
            layout.descriptors,
            mode,
            pass,
            u32::try_from(images.len())?,
        )?;
        // A separate list starts each descriptor at offset zero, even when
        // index_offset * 4 is below minStorageBufferOffsetAlignment.
        let list = work_list(
            &schedule.indices,
            scheduled.index_offset,
            d.groups[0],
            layout.records,
        )?;
        let work = upload(rec.device, memory, &list)?;
        let bound = if let Some((projection, depth, count)) = &image_bindings {
            if pass == Pass::Cs624 {
                let [geometry_a, geometry_b] = geometry_views::buffers(image, rec, memory, limits)?;
                let [billboard, output] = billboard_views::buffers(image, rec)?;
                let buffers = [
                    work.handle(), read, vk::Buffer::null(), geometry_a, geometry_b,
                    *projection, vk::Buffer::null(), *depth, billboard, writable,
                    dispatch, selection, work_records, output, stride_buffer.handle(), count.handle(),
                ];
                prop_pipeline::bind624(rec.device, pipeline, buffers, &sources, &images)?
            } else {
                // CS619 bindings 2 and 4 are supplied by the two runtime arrays.
                let buffers = [
                    work.handle(),
                    read,
                    vk::Buffer::null(),
                    *projection,
                    vk::Buffer::null(),
                    *depth,
                    writable,
                    dispatch,
                    selection,
                    work_records,
                    stride_buffer.handle(),
                    count.handle(),
                ];
                prop_pipeline::bind619(rec.device, pipeline, buffers, &sources, &images)?
            }
        } else {
            let buffers = [
                work.handle(),
                read,
                read,
                writable,
                dispatch,
                selection,
                work_records,
                stride_buffer.handle(),
            ];
            prop_pipeline::bind(rec.device, pipeline, buffers, &sources)?
        };
        segments.push(PreparedSegment {
            schedule_index,
            bound,
            _work: work,
            groups: d.groups,
            push: push(d, pass),
        });
    }
    if pass == Pass::Cs624 {
        ensure!(segments.len() == 1, "CS624 requires one scheduled segment");
        prop_images::prepare(image, rec, storage.prepared.work, &layout.views)
            .context("CS624 job 65 pyramid receipt and sampled views")?;
    }
    let prepared = Arc::new(PreparedBindings {
        segments,
        _strides: stride_buffer,
        _image_count: image_bindings.map(|(_, _, count)| count),
        storage: storage.clone(),
    });
    (rec.retain)(prepared.clone())?;
    Ok((mode, triples.map_or(0, |words| words.len() / 3), prepared))
}

// Scan the unfiltered schedule. Even a segment without a dispatch may require
// a capacity flush before the next group can use the work-record array.
fn leading(phase: u32, schedule: &Schedule) -> Option<usize> {
    if phase != 35 {
        return None;
    }
    let index = schedule.segments.iter().position(|s| {
        s.segment.dispatch.is_some() || s.flush_after
    })?;
    let first = &schedule.segments[index];
    (first.stage_ordinal == Pass::Cs619.ordinal() && first.segment.dispatch.is_some())
        .then_some(index)
}

// A capacity flush is an operation in its own right, even if the group
// consumed items without dispatching. Only inspect the next live segment.
fn next_cs624(schedule: &Schedule, recorded: usize) -> Option<(usize, Dispatch)> {
    let current = schedule.segments.get(recorded)?;
    if current.flush_after || current.stage_ordinal != 619 || current.segment.dispatch.is_none() {
        return None;
    }
    let (index, next) = schedule.segments.iter().enumerate().skip(recorded + 1)
        .find(|(_, s)| s.segment.dispatch.is_some() || s.flush_after)?;
    (next.stage_ordinal == Pass::Cs624.ordinal()).then_some((index, next.segment.dispatch?))
}

fn eligible_cs624(phase: u32, schedule: &Schedule, recorded: Option<usize>) -> Option<usize> {
    if phase != 35 {
        return None;
    }
    if let Some(index) = recorded {
        if leading(phase, schedule) != Some(index) {
            return None;
        }
        return next_cs624(schedule, index).map(|(i, _)| i);
    }
    let index = schedule.segments.iter().position(|s| s.segment.dispatch.is_some() || s.flush_after)?;
    let first = &schedule.segments[index];
    (first.stage_ordinal == Pass::Cs624.ordinal() && first.segment.dispatch.is_some()).then_some(index)
}

fn record_first(
    image: usize,
    rec: &mut Recording<'_>,
    limits: &vk::PhysicalDeviceLimits,
    schedule: &Schedule,
    index: usize,
    mode: WorkRecords,
    prepared: &PreparedBindings,
) -> Result<()> {
    let key = rec.key.context("CS619 missing recording generation")?;
    ensure!(mode == WorkRecords::Bound, "CS619 requires bound work records");
    let segment = prepared.segments.first().context("missing prepared CS619 dispatch")?;
    ensure!(segment.schedule_index == index, "CS619 prepared out of schedule order");
    ensure!(
        segment.groups.into_iter().zip(limits.max_compute_work_group_count)
            .all(|(n, limit)| n > 0 && n <= limit),
        "CS619 groups {:?} outside limits {:?}", segment.groups, limits.max_compute_work_group_count
    );
    let storage = &prepared.storage;
    let batch = &storage.prepared;
    let layout = storage.read_layout.as_ref().context("missing CS619 read layout")?;
    prop_images::prepare(image, rec, batch.work, &layout.views)?;

    let bound = &segment.bound;
    let compute = vk::PipelineBindPoint::COMPUTE;
    let push: [u32; 9] = segment.push.as_slice().try_into().context("CS619 push word count")?;
    let words = push.map(u32::to_le_bytes);
    let [x, y, z] = segment.groups;
    let barrier = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::DRAW_INDIRECT)
        .dst_access_mask(
            vk::AccessFlags2::SHADER_STORAGE_READ
                | vk::AccessFlags2::SHADER_STORAGE_WRITE
                | vk::AccessFlags2::INDIRECT_COMMAND_READ,
        );
    // SAFETY: the active frame retained the complete pipeline, descriptor pool,
    // uploaded lists, images and storage before the first command. Outside rendering.
    unsafe {
        let dev = rec.device;
        let cmd = rec.command;
        dev.cmd_bind_pipeline(cmd, compute, bound.pipeline.handle);
        dev.cmd_bind_descriptor_sets(cmd, compute, bound.pipeline.layout, 0, &[bound.set], &[]);
        dev.cmd_push_constants(cmd, bound.pipeline.layout, vk::ShaderStageFlags::COMPUTE, 0, words.as_flattened());
        dev.cmd_dispatch(cmd, x, y, z);
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&[barrier]));
    }
    let current = &schedule.segments[index];
    sv_core::startup_guard_log::observe_once("instance culling CS619 dispatch recorded", batch.phase as u64, || {
        let next = schedule.segments[index + 1..].iter()
            .find(|s| s.segment.dispatch.is_some())
            .map_or_else(|| "none".to_owned(), |s| format!("CS{}", s.stage_ordinal));
        format!(
            "phase={} table={:#x} work={:#x} key={key:?} segment={index} group_index={} group_count={} groups={:?} first_lane={} flush_after={} next_pending_stage={next}",
            batch.phase, batch.table, batch.work, current.group_index, batch.groups.len(), segment.groups, segment.push[6], current.flush_after
        )
    });
    Ok(())
}

pub(super) fn prepare(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
    enabled: EnabledShaderFeatures,
) {
    let batch = &storage.prepared;
    let Some(schedule) = batch.schedule.as_ref() else {
        return;
    };
    let mut recorded = None;
    for pass in [Pass::Cs619, Pass::Cs624, Pass::Cs621] {
        if pass == Pass::Cs624 {
            let Some(index) = eligible_cs624(batch.phase, schedule, recorded) else { continue };
            let segment = &schedule.segments[index];
            let Some(d) = segment.segment.dispatch else { continue };
            let result = prepare_segments(image, rec, storage, memory, limits, enabled, schedule, pass, Some(index));
            sv_core::startup_guard_log::observe_once(pass.site(), u64::from(batch.phase), || {
                let outcome = match result {
                    Ok((_, _, prepared)) => format!("bound={} retained job65 receipt verified", prepared.segments.len()),
                    Err(error) => format!("bound=0 preparation failed: {error:#}"),
                };
                format!(
                    "phase={} table={:#x} key={:?} segment={index} group_index={} groups={:?} first_lane={} flush_after={} {outcome} CS624 dispatch pending",
                    batch.phase, batch.table, rec.key, segment.group_index, d.groups, d.first_lane, segment.flush_after
                )
            });
            continue;
        }
        let mut groups = 0u64;
        let mut segments = 0usize;
        for s in &schedule.segments {
            if s.stage_ordinal == pass.ordinal() {
                if let Some(dispatch) = s.segment.dispatch {
                    groups += u64::from(dispatch.groups[0]);
                    segments += 1;
                }
            }
        }
        if segments == 0 {
            continue;
        }
        // Readiness and frame leases are independent. In particular a missing
        // pyramid cannot suppress preparation of the image-free CS621.
        let result = prepare_segments(image, rec, storage, memory, limits, enabled, schedule, pass, None);
        sv_core::startup_guard_log::observe_once(pass.site(), u64::from(batch.phase), || {
            use std::fmt::Write;
            let outcome = match &result {
                Ok((mode, triples, _)) => format!("retained work_records={mode:?} triples={triples}"),
                Err(error) => format!("preparation failed: {error:#}"),
            };
            let mut message = format!(
                "phase={} table={:#x} groups={groups} segments={segments} {outcome} before dispatch",
                batch.phase, batch.table
            );
            if pass == Pass::Cs619 {
                if let Some(layout) = &storage.read_layout {
                    for (i, view) in layout.views.iter().enumerate() {
                        let runs =
                            crate::startup_reader_chokes::tracked_runs(image, view.image().image);
                        let whole = crate::startup_reader_chokes::tracked_whole_access(
                            image,
                            view.image().image,
                        );
                        let _ = write!(
                            message,
                            " [view={i} backing={:#x} image={:?} tracked_runs={runs:?} whole_access={whole:?}]",
                            view.backing_key(),
                            view.image().image
                        );
                    }
                }
            }
            message
        });
        if pass == Pass::Cs619 {
            if let (Ok((mode, _, prepared)), Some(index)) = (result, leading(batch.phase, schedule)) {
                if let Err(error) = record_first(image, rec, limits, schedule, index, mode, &prepared) {
                    sv_core::startup_guard_log::observe_once("instance culling CS619 recording failed", batch.phase as u64, || {
                        format!("phase={} table={:#x} key={:?} segment={index}: {error:#}", batch.phase, batch.table, rec.key)
                    });
                } else {
                    recorded = Some(index);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs619_only_records_the_first_live_operation_of_phase_35() {
        use super::super::{Accumulators, Segment, schedule::ScheduledSegment};
        let entry = |stage_ordinal, live: bool, flush_after| ScheduledSegment {
            group_index: 0,
            stage_ordinal,
            index_offset: 0,
            segment: Segment {
                variant: if stage_ordinal == 619 { Variant::Prop } else { Variant::Cs624 },
                consumed: 1,
                state: Accumulators { charged: 0, min_start: 0, max_end: 0 },
                dispatch: live.then_some(Dispatch {
                    groups: [1, 1, 1],
                    first_lane: 0,
                    next_lane: 64,
                }),
            },
            flush_after,
        };
        let mut schedule = Schedule { indices: vec![], segments: vec![] };
        assert_eq!(leading(35, &schedule), None);
        schedule.segments.push(entry(619, true, false));
        schedule.segments.push(entry(624, true, false));
        schedule.segments.push(entry(619, true, false));
        assert_eq!(leading(35, &schedule), Some(0));
        assert_eq!(next_cs624(&schedule, 0), Some((1, schedule.segments[1].segment.dispatch.unwrap())));
        assert_eq!(next_cs624(&schedule, 2), None);
        assert_eq!(eligible_cs624(35, &schedule, None), None);
        assert_eq!(eligible_cs624(35, &schedule, Some(0)), Some(1));
        assert_eq!(eligible_cs624(22, &schedule, Some(0)), None);
        schedule.segments.insert(1, entry(619, true, false));
        assert_eq!(next_cs624(&schedule, 0), None);
        schedule.segments[1] = entry(619, false, true);
        assert_eq!(eligible_cs624(35, &schedule, Some(0)), None);
        assert_eq!(next_cs624(&schedule, 0), None);
        schedule.segments[1] = entry(619, false, false);
        assert_eq!(next_cs624(&schedule, 0).unwrap().0, 2);
        schedule.segments.remove(1);
        assert_eq!(leading(22, &schedule), None);
        schedule.segments[0].flush_after = true;
        assert_eq!(eligible_cs624(35, &schedule, Some(0)), None);
        assert_eq!(next_cs624(&schedule, 0), None);
        assert_eq!(leading(35, &schedule), Some(0));
        schedule.segments.swap(0, 1);
        assert_eq!(leading(35, &schedule), None);
        assert_eq!(eligible_cs624(35, &schedule, None), Some(0));
        assert_eq!(eligible_cs624(22, &schedule, None), None);
        assert_eq!(eligible_cs624(35, &schedule, Some(1)), None);
        schedule.segments[0] = entry(624, false, true);
        assert_eq!(eligible_cs624(35, &schedule, None), None);
        assert_eq!(leading(35, &schedule), None);
        schedule.segments[0] = entry(624, false, false);
        assert_eq!(leading(35, &schedule), Some(1));
        schedule.segments[1] = entry(619, false, true);
        assert_eq!(leading(35, &schedule), None);
    }

    #[test]
    fn work_records_can_be_unused_only_for_complete_simple_triples() -> Result<()> {
        assert!(matches!(
            work_mode(true, 7, false, None)?,
            WorkRecords::Bound
        ));
        let simple = [0, 65, 0, 0, 0, 0];
        assert!(matches!(
            work_mode(false, 0, true, Some(&simple))?,
            WorkRecords::Unused
        ));
        assert!(matches!(
            work_mode(false, 0, true, Some(&[]))?,
            WorkRecords::Unused
        ));
        assert!(work_mode(false, 1, true, Some(&simple)).is_err());
        assert!(work_mode(false, 0, false, Some(&simple)).is_err());
        assert!(work_mode(false, 0, true, None).is_err());
        for bad in [&[1, 2, 0][..], &[0, 2, 1], &[0, 2], &[0]] {
            let words = [&simple[..3], bad].concat();
            let error = work_mode(false, 0, true, Some(&words)).err().unwrap();
            assert!(error.to_string().contains(&format!("triple 1: {bad:?}")));
        }
        Ok(())
    }

    #[test]
    fn strides_reserve_zero_and_order_by_lease_index() -> Result<()> {
        let rows = [
            0, 5, 2, 1, 16, 0, 0, 0, 0, 1, 1, 48, 64, 0, 0, 0, 0, 8, 2, 0, 64, 0, 0, 0,
        ];
        assert_eq!(strides(&rows, 2)?, [3, 4, 64, 16]);
        assert_eq!(strides(&rows[8..16], 0)?, [1, 4]);
        assert!(strides(&rows, 1).is_err());
        assert!(strides(&rows, 3).is_err());
        assert!(strides(&rows[1..], 2).is_err());
        Ok(())
    }

    #[test]
    fn segment_byte_offsets_and_first_lane_are_independent() -> Result<()> {
        let d = Dispatch {
            groups: [3, 1, 1],
            first_lane: 192,
            next_lane: 384,
        };
        assert_eq!(
            work_list(&[0, 4, 4, 2, 3], 1, d.groups[0], 5)?,
            [368, 368, 184]
        );
        assert_eq!(push(d, Pass::Cs624), [0, 0, 0, 0, 0, 0, 192, 4, 16, 8]);
        assert_eq!(push(d, Pass::Cs619), [0, 0, 0, 0, 0, 0, 192, 4, 16]);
        assert!(work_list(&[1], 1, 1, 2).is_err());
        assert!(work_list(&[2], 0, 1, 2).is_err());
        assert!(work_list(&[u32::MAX - 1], 0, 1, u32::MAX).is_err());
        Ok(())
    }
}
