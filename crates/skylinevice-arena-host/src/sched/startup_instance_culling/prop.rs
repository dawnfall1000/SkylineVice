//! Prepare the mounted InstanceCulling bindings at the job callback.
//! Main and shadow phases record the ready prefix in scheduler order.
//! Capacity flushes consume the selection before the dispatch count resets.

#[path = "billboard_views.rs"]
mod billboard_views;
pub(crate) use billboard_views::grass_lod_frame;
#[path = "geometry_views.rs"]
mod geometry_views;
pub(crate) use geometry_views::{
    caster_row, model_extra, model_geometry_row, proxy_geometry_row, reveal_geometry_row,
    tile_geometry_row,
};
#[path = "meshlet_finalize.rs"]
mod meshlet_finalize;
#[path = "meshlet_inputs.rs"]
mod meshlet_inputs;
#[path = "meshlet_indirect.rs"]
mod meshlet_indirect;
#[path = "meshlet_reserve.rs"]
mod meshlet_reserve;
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
    Cs625,
    Cs629,
    Cs634,
    Cs639,
}

impl Pass {
    fn lod(self) -> bool {
        matches!(self, Self::Cs629 | Self::Cs634 | Self::Cs639)
    }

    fn phase_only(self) -> bool {
        !matches!(self, Self::Cs619 | Self::Cs621)
    }

    fn strides(self) -> &'static [u32] {
        match self {
            Self::Cs619 | Self::Cs621 => &[4, 16],
            Self::Cs624 | Self::Cs625 => &[4, 16, 8],
            Self::Cs629 | Self::Cs639 => &[],
            Self::Cs634 => &[64, 8],
        }
    }

    fn ordinal(self) -> u32 {
        match self {
            Self::Cs619 => 619,
            Self::Cs621 => 621,
            Self::Cs624 => 624,
            Self::Cs625 => 625,
            Self::Cs629 => 629,
            Self::Cs634 => 634,
            Self::Cs639 => 639,
        }
    }

    fn variant(self) -> Variant {
        match self {
            Self::Cs619 => Variant::Prop,
            Self::Cs621 => Variant::Cs621,
            Self::Cs624 => Variant::Cs624,
            Self::Cs625 => Variant::Cs625,
            Self::Cs629 => Variant::Cs629,
            Self::Cs634 => Variant::Slod,
            Self::Cs639 => Variant::Cs639,
        }
    }

    fn hash(self) -> u64 {
        match self {
            Self::Cs619 => 0x81ce_f02d_99e1_1681,
            Self::Cs621 => 0x0a17_04d6_bc4a_1989,
            Self::Cs624 => 0xd1e3_6b98_85a2_2bad,
            Self::Cs625 => 0xc1cb_9815_439f_90d2,
            Self::Cs629 => 0x943b_d14a_ea9f_e87d,
            Self::Cs634 => 0xb75a_4e71_cd0b_7ff2,
            Self::Cs639 => 0xef97_2f39_7e36_f482,
        }
    }

    fn site(self) -> &'static str {
        match self {
            Self::Cs619 => "instance culling CS619 descriptors",
            Self::Cs621 => "instance culling CS621 descriptors",
            Self::Cs624 => "instance culling CS624 descriptors",
            Self::Cs625 => "instance culling CS625 descriptors",
            Self::Cs629 => "instance culling CS629 descriptors",
            Self::Cs634 => "instance culling CS634 descriptors",
            Self::Cs639 => "instance culling CS639 descriptors",
        }
    }
}

// CS619, CS621, CS624 and CS625 bypass every work-record store on the ID-zero path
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
    let mut words = vec![0, 0, 0, 0, 0, 0, dispatch.first_lane];
    words.extend_from_slice(pass.strides());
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
        Pass::Cs624 | Pass::Cs625 | Pass::Cs629 | Pass::Cs634 | Pass::Cs639 => {
            prop_pipeline::phase_pipeline(pass.ordinal(), device, limits, count, image_count, mode, lower)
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

// LOD and billboard buffers and the job 65 receipt belong to this batch.
// Keep failures too, so another stage cannot repeat a partial acquisition.
#[derive(Default)]
struct Shared {
    images: std::cell::OnceCell<Result<()>>,
    billboard: std::cell::OnceCell<Result<[vk::Buffer; 4]>>,
    row7: LodBuffer,
    row16: LodBuffer,
    frame: LodBuffer,
    table: LodBuffer,
    lod_billboard: LodBuffer,
}

type LodBuffer = std::cell::OnceCell<Result<vk::Buffer>>;

fn acquire(cell: &LodBuffer, name: &str, load: impl FnOnce() -> Result<vk::Buffer>) -> Result<vk::Buffer> {
    cell.get_or_init(load).as_ref().copied().map_err(|e| anyhow::anyhow!("{name}: {e:#}"))
}

impl Shared {
    fn images(&self, image: usize, rec: &mut Recording<'_>, storage: &Storage) -> Result<()> {
        self.images.get_or_init(|| {
            let layout = storage.read_layout.as_ref().context("missing sampled read layout")?;
            prop_images::prepare(image, rec, storage.prepared.phase, storage.prepared.work, &layout.views)
        }).as_ref().copied().map_err(|e| anyhow::anyhow!("job 65 pyramid receipt and sampled views: {e:#}"))
    }

    fn buffers(
        &self,
        image: usize,
        rec: &mut Recording<'_>,
        memory: &vk::PhysicalDeviceMemoryProperties,
        limits: &vk::PhysicalDeviceLimits,
    ) -> Result<[vk::Buffer; 4]> {
        self.billboard.get_or_init(|| {
            let [a, b] = geometry_views::buffers(image, rec, memory, limits)?;
            let [input, output] = billboard_views::buffers(image, rec)?;
            Ok([a, b, input, output])
        }).as_ref().copied().map_err(|e| anyhow::anyhow!("billboard buffers: {e:#}"))
    }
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
    indices: &[usize],
    shared: &Shared,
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
    let mode = if pass.lod() {
        // These layouts have no work-record binding. All declared slots are mandatory.
        WorkRecords::Bound
    } else {
        work_mode(
            storage.work_records.is_some(),
            storage.prepared.capacity,
            enabled.descriptor_indexing().partially_bound,
            triples,
        )?
    };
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
    let counters = || -> Result<(vk::Buffer, vk::Buffer)> {
        let dispatch = storage.dispatch.as_ref().context("missing culling dispatch counter")?.handle();
        let selection = storage.selection.as_ref().context("missing culling selection buffer")?.handle();
        Ok((dispatch, selection))
    };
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
    for &schedule_index in indices {
        let scheduled = &schedule.segments[schedule_index];
        let d = scheduled.segment.dispatch.context("missing culling dispatch")?;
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
            if pass.lod() {
                let [extra, _, billboard, output] = shared.buffers(image, rec, memory, limits)?;
                let row7 = acquire(&shared.row7, "LOD row 7", || {
                    geometry_views::lod_row(image, rec, memory, limits, 7)
                })?;
                let frame = acquire(&shared.frame, "LOD frame", || billboard_views::lod_frame(image, rec))?;
                if pass == Pass::Cs634 {
                    let lod = acquire(&shared.lod_billboard, "LOD billboard", || {
                        billboard_views::lod_billboard(image, rec)
                    })?;
                    let buffers = [
                        work.handle(), read, writable, vk::Buffer::null(), lod, extra, row7,
                        frame, *projection, vk::Buffer::null(), *depth, billboard, output,
                        stride_buffer.handle(), count.handle(),
                    ];
                    prop_pipeline::bind_set(rec.device, pipeline, buffers, &sources, &images)?
                } else {
                    let row16 = acquire(&shared.row16, "LOD row 16", || {
                        geometry_views::lod_row(image, rec, memory, limits, 16)
                    })?;
                    let table = acquire(&shared.table, "LOD table", || {
                        geometry_views::lod_table(image, rec, memory, limits)
                    })?;
                    let buffers = [
                        work.handle(), read, vk::Buffer::null(), extra, row7, frame, row16, table,
                        *projection, vk::Buffer::null(), *depth, writable, stride_buffer.handle(), count.handle(),
                    ];
                    prop_pipeline::bind_set(rec.device, pipeline, buffers, &sources, &images)?
                }
            } else if matches!(pass, Pass::Cs624 | Pass::Cs625) {
                let (dispatch, selection) = counters()?;
                let [geometry_a, geometry_b, billboard, output] =
                    shared.buffers(image, rec, memory, limits)?;
                let buffers = [
                    work.handle(), read, vk::Buffer::null(), geometry_a, geometry_b,
                    *projection, vk::Buffer::null(), *depth, billboard, writable,
                    dispatch, selection, work_records, output, stride_buffer.handle(), count.handle(),
                ];
                prop_pipeline::bind_set(rec.device, pipeline, buffers, &sources, &images)?
            } else {
                let (dispatch, selection) = counters()?;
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
            let (dispatch, selection) = counters()?;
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
    if pass.phase_only() {
        shared.images(image, rec, storage)?;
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

enum Operation {
    Cull(Pass),
    Flush,
}

// Never skip an unready dispatch. A segment may consume items without
// dispatching and still require a flush before the next group.
fn record_prefix(
    phase: u32,
    schedule: &Schedule,
    mut record: impl FnMut(usize, Operation) -> Result<()>,
) -> Result<(usize, usize)> {
    let (mut dispatches, mut flushes) = (0, 0);
    if !matches!(phase,22|35) {
        return Ok((0, 0));
    }
    for (index, current) in schedule.segments.iter().enumerate() {
        if current.segment.dispatch.is_some() {
            let pass = match current.stage_ordinal {
                619 => Pass::Cs619,
                624 => Pass::Cs624,
                625 => Pass::Cs625,
                621 => Pass::Cs621,
                629 => Pass::Cs629,
                634 => Pass::Cs634,
                639 => Pass::Cs639,
                cs => bail!("segment={index} unsupported CS{cs}"),
            };
            record(index, Operation::Cull(pass)).with_context(|| format!("segment={index} CS{}", pass.ordinal()))?;
            dispatches += 1;
        }
        if current.flush_after && current.segment.state.charged != 0 {
            record(index, Operation::Flush).with_context(|| format!("segment={index} capacity flush"))?;
            flushes += 1;
        }
    }
    Ok((dispatches, flushes))
}

// Each split retains its own list and push words, including the resumed lane.
fn segment_indices(phase: u32, schedule: &Schedule, pass: Pass) -> Vec<usize> {
    let mut indices = Vec::new();
    if pass.phase_only() && !matches!(phase,22|35) {
        return indices;
    }
    for (i, segment) in schedule.segments.iter().enumerate() {
        if segment.stage_ordinal == pass.ordinal() && segment.segment.dispatch.is_some() {
            indices.push(i);
        }
    }
    indices
}

fn record_segment(
    image: usize,
    rec: &mut Recording<'_>,
    limits: &vk::PhysicalDeviceLimits,
    schedule: &Schedule,
    index: usize,
    pass: Pass,
    mode: WorkRecords,
    prepared: &PreparedBindings,
    shared: &Shared,
) -> Result<()> {
    let key = rec.key.context("missing recording generation")?;
    // work_mode validated the full mesh list before the pipeline was created.
    // These four mounted code hashes bypass every work store for zero IDs.
    if mode == WorkRecords::Unused {
        ensure!(!pass.lod() && prepared.storage.prepared.capacity == 0
            && prepared.storage.work_records.is_none(), "unexpected optional work layout");
    }
    let segment = prepared.segments.iter().find(|s| s.schedule_index == index)
        .context("missing prepared segment")?;
    let current = &schedule.segments[index];
    let dispatch = current.segment.dispatch.context("missing scheduled dispatch")?;
    ensure!(
        segment.groups == dispatch.groups && current.segment.variant == pass.variant()
            && segment.push.len() == 7 + pass.strides().len()
            && &segment.push[7..] == pass.strides()
            && segment.push[6] == dispatch.first_lane,
        "prepared dispatch differs from schedule"
    );
    ensure!(
        segment.groups.into_iter().zip(limits.max_compute_work_group_count)
            .all(|(n, limit)| n > 0 && n <= limit),
        "groups {:?} outside limits {:?}", segment.groups, limits.max_compute_work_group_count
    );
    let storage = &prepared.storage;
    let batch = &storage.prepared;
    if pass != Pass::Cs621 {
        shared.images(image, rec, storage)?;
    }

    let bound = &segment.bound;
    let compute = vk::PipelineBindPoint::COMPUTE;
    let mut words = [[0u8; 4]; 10];
    let words = &mut words[..segment.push.len()];
    for (word, &value) in words.iter_mut().zip(&segment.push) {
        *word = value.to_le_bytes();
    }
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
    let site = match pass {
        Pass::Cs619 => "instance culling CS619 dispatch recorded",
        Pass::Cs624 => "instance culling CS624 dispatch recorded",
        Pass::Cs625 => "instance culling CS625 dispatch recorded",
        Pass::Cs621 => "instance culling CS621 dispatch recorded",
        Pass::Cs629 => "instance culling CS629 dispatch recorded",
        Pass::Cs634 => "instance culling CS634 dispatch recorded",
        Pass::Cs639 => "instance culling CS639 dispatch recorded",
    };
    sv_core::startup_guard_log::observe_once(site, index as u64, || {
        let next = if current.flush_after {
            "flush".to_owned()
        } else {
            schedule.segments[index + 1..].iter()
                .find(|s| s.segment.dispatch.is_some() || s.flush_after)
                .map_or_else(|| "none".to_owned(), |s| {
                    if s.segment.dispatch.is_some() { format!("CS{}", s.stage_ordinal) } else { "flush".to_owned() }
                })
        };
        format!(
            "phase={} table={:#x} work={:#x} key={key:?} segment={index} group_index={} group_count={} groups={:?} first_lane={} flush_after={} next_pending_stage={next}",
            batch.phase, batch.table, batch.work, current.group_index, batch.groups.len(), segment.groups, segment.push[6], current.flush_after
        )
    });
    Ok(())
}

// 0634EFEB -> 063EE7A0 repeats pass 10 only after the indirect consumer.
// The counter and selection words are still live across the split.
fn reset_dispatch(rec: &Recording<'_>, buffer: vk::Buffer) {
    let compute = vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::DRAW_INDIRECT;
    let access = vk::AccessFlags2::SHADER_STORAGE_READ
        | vk::AccessFlags2::SHADER_STORAGE_WRITE | vk::AccessFlags2::INDIRECT_COMMAND_READ;
    let transfer = vk::PipelineStageFlags2::ALL_TRANSFER;
    let write = vk::AccessFlags2::TRANSFER_WRITE;
    let before = [vk::MemoryBarrier2::default()
        .src_stage_mask(compute).src_access_mask(access)
        .dst_stage_mask(transfer).dst_access_mask(write)];
    let after = [vk::MemoryBarrier2::default()
        .src_stage_mask(transfer | compute)
        .src_access_mask(write | vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(compute).dst_access_mask(access | vk::AccessFlags2::SHADER_SAMPLED_READ)];
    let prefix = [0u32, 1, 1].map(u32::to_le_bytes);
    // SAFETY: retained 32-byte TRANSFER_DST dispatch buffer. Only the original
    // three dwords are updated. The next group reuses work and selection storage.
    unsafe {
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&before));
        rec.device.cmd_update_buffer(rec.command, buffer, 0, prefix.as_flattened());
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&after));
    }
}

pub(super) fn prepare(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
    enabled: EnabledShaderFeatures,
    caps: super::storage::ReserveCaps,
) {
    let batch = &storage.prepared;
    let Some(schedule) = batch.schedule.as_ref() else {
        return;
    };
    let shared = Shared::default();
    let mut ready = Vec::new();
    for pass in [Pass::Cs619, Pass::Cs624, Pass::Cs625, Pass::Cs629, Pass::Cs634, Pass::Cs639, Pass::Cs621] {
        let indices = segment_indices(batch.phase, schedule, pass);
        if indices.is_empty() {
            continue;
        }
        let groups: u64 = indices.iter()
            .filter_map(|&i| schedule.segments[i].segment.dispatch)
            .map(|d| u64::from(d.groups[0]))
            .sum();
        let segments = indices.len();
        // Readiness and frame leases are independent. In particular a missing
        // pyramid cannot suppress preparation of the image-free CS621.
        let result = prepare_segments(image, rec, storage, memory, limits, enabled, schedule, pass, &indices, &shared);
        sv_core::startup_guard_log::observe_once(pass.site(), u64::from(batch.phase), || {
            use std::fmt::Write;
            let outcome = match &result {
                Ok((mode, triples, prepared)) => format!("retained bound={} work_records={mode:?} triples={triples}", prepared.segments.len()),
                Err(error) => format!("bound=0 preparation failed: {error:#}"),
            };
            let mut message = format!(
                "phase={} table={:#x} groups={groups} segments={segments} {outcome} before dispatch",
                batch.phase, batch.table
            );
            if pass.phase_only() {
                let _ = write!(message, " CS{} key={:?} indices={indices:?}", pass.ordinal(), rec.key);
                for &index in &indices {
                    let s = &schedule.segments[index];
                    if let Some(d) = s.segment.dispatch {
                        let _ = write!(message, " [segment={index} group_index={} groups={:?} first_lane={} flush_after={}]", s.group_index, d.groups, d.first_lane, s.flush_after);
                    }
                }
            }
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
        if let Ok((mode, _, prepared)) = result {
            ready.push((pass, mode, prepared));
        }
    }
    let mut current_segment = 0;
    let mut queue = None;
    let result = record_prefix(batch.phase, schedule, |index, operation| {
        current_segment = index;
        let Operation::Cull(pass) = operation else {
            let state = schedule.segments[index].segment.state;
            let dispatch = storage.dispatch.as_ref().context("missing dispatch reset buffer")?.handle();
            let pipeline = super::proxy_rows::pipeline(batch.table);
            let reserve = meshlet_reserve::record(image, rec, storage, state, limits, enabled, caps)
                .context("CS664 reservation")?;
            sv_core::startup_guard_log::observe_once("instance culling CS664 reservation", index as u64, || {
                format!(
                    "phase={} table={:#x} key={:?} segment={index} charged={} range={}..{} {reserve}",
                    batch.phase, batch.table, rec.key, state.charged, state.min_start, state.max_end
                )
            });
            let indirect = meshlet_indirect::record(
                image, rec, storage, limits, memory, enabled, caps,
            ).context("CS665 indirect")?;
            reset_dispatch(rec, dispatch);
            // Capture the queue independently of cull execution. An unavailable
            // handoff cannot suppress later groups or the original finalizer.
            queue = Some(super::proxy_rows::capture(image, rec, batch, pipeline, queue.take()));
            sv_core::startup_guard_log::observe_once("instance culling CS665 indirect", index as u64, || {
                format!(
                    "phase={} table={:#x} key={:?} segment={index} {indirect} pass10 reset={dispatch:?} [0,1,1]",
                    batch.phase, batch.table, rec.key
                )
            });
            return Ok(());
        };
        let (_, mode, prepared) = ready.iter().find(|(p, _, _)| *p == pass)
            .context("descriptor preparation unavailable")?;
        record_segment(image, rec, limits, schedule, index, pass, *mode, prepared, &shared)
    });
    match result {
        Err(error) => sv_core::startup_guard_log::observe_once("instance culling prefix stopped", ((batch.phase as u64) << 32) | current_segment as u64, || {
            format!("phase={} table={:#x} key={:?} {error:#}", batch.phase, batch.table, rec.key)
        }),
        Ok((0, 0)) => {}
        Ok((dispatches, flushes)) => {
            // 024A287C..024A2C95: once after the complete schedule, never
            // between the two halves of a capacity split.
            let (site, detail) = match meshlet_finalize::record(image, rec, storage, limits, enabled, caps) {
                Ok(detail) => {
                    let handoff = super::proxy_rows::publish(
                        image, rec, storage, memory, limits, enabled, queue,
                    );
                    sv_core::startup_guard_log::observe_once("instance culling proxy rows", batch.phase as u64, || {
                        let outcome = match handoff {
                            Ok(buffer) => format!("indirect={buffer:?} stride=12 recorded"),
                            Err(error) => format!("unavailable: {error:#}"),
                        };
                        format!("key={:?} table={:#x} rows={} {outcome}", rec.key, batch.table, batch.argument_rows)
                    });
                    ("instance culling schedule fully recorded", detail)
                }
                Err(error) => ("instance culling CS671 finalization failed", format!("{error:#}")),
            };
            sv_core::startup_guard_log::observe_once(site, batch.phase as u64, || {
                format!("phase={} table={:#x} key={:?} segments={} dispatches={dispatches} flushes={flushes} {detail}",
                    batch.phase, batch.table, rec.key, schedule.segments.len())
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_35_records_only_the_ready_prefix_in_schedule_order() {
        use super::super::{Accumulators, Segment, schedule::ScheduledSegment};
        let entry = |stage_ordinal, live: bool, flush_after| ScheduledSegment {
            group_index: 0,
            stage_ordinal,
            index_offset: 0,
            segment: Segment {
                variant: match stage_ordinal {
                    619 => Variant::Prop,
                    621 => Variant::Cs621,
                    625 => Variant::Cs625,
                    629 => Variant::Cs629,
                    634 => Variant::Slod,
                    639 => Variant::Cs639,
                    _ => Variant::Cs624,
                },
                consumed: 1,
                state: Accumulators { charged: 1, min_start: 0, max_end: 1 },
                dispatch: live.then_some(Dispatch {
                    groups: [1, 1, 1],
                    first_lane: 0,
                    next_lane: 64,
                }),
            },
            flush_after,
        };
        let mut full = Schedule {
            indices: vec![],
            segments: [619, 625, 624, 629, 634, 639, 621, 621].into_iter()
                .map(|cs| entry(cs, true, false)).collect(),
        };
        full.segments[6].flush_after = true;
        full.segments[6].segment.dispatch = Some(Dispatch { groups: [2, 1, 1], first_lane: 0, next_lane: 128 });
        full.segments[7].flush_after = true;
        full.segments[7].segment.dispatch = Some(Dispatch { groups: [389, 1, 1], first_lane: 128, next_lane: 25024 });
        let run = |phase, schedule: &Schedule, missing: Option<(usize, u32)>| {
            let mut visits = vec![];
            let result = record_prefix(phase, schedule, |index, op| {
                let code = match op {
                    Operation::Cull(pass) => pass.ordinal(),
                    Operation::Flush => 0,
                };
                ensure!(Some((index, code)) != missing, "missing");
                visits.push((index, code));
                Ok(())
            });
            (visits, result.ok())
        };
        let expected = vec![(0, 619), (1, 625), (2, 624), (3, 629), (4, 634), (5, 639),
                            (6, 621), (6, 0), (7, 621), (7, 0)];
        assert_eq!(run(35, &full, None), (expected.clone(), Some((8, 2))));
        assert_eq!(segment_indices(35, &full, Pass::Cs621), [6, 7]);
        assert_eq!(push(full.segments[7].segment.dispatch.unwrap(), Pass::Cs621)[6], 128);
        assert_eq!(run(35, &full, Some((6, 621))), (expected[..6].to_vec(), None));
        assert_eq!(run(35, &full, Some((6, 0))), (expected[..7].to_vec(), None));
        assert_eq!(run(35, &full, Some((7, 0))), (expected[..9].to_vec(), None));
        assert_eq!(run(22, &full, None), (expected.clone(), Some((8, 2))));
        assert_eq!(run(22, &full, Some((6, 0))), (expected[..7].to_vec(), None));
        assert_eq!(segment_indices(22, &full, Pass::Cs624), [2]);
        assert_eq!(run(21, &full, None), (vec![], Some((0, 0))));
        full.segments.clear();
        assert_eq!(run(35, &full, None), (vec![], Some((0, 0))));
        full.segments = vec![entry(624, true, false), entry(625, false, true), entry(619, true, true)];
        assert_eq!(run(35, &full, None), (vec![(0, 624), (1, 0), (2, 619), (2, 0)], Some((2, 2))));
        assert_eq!(run(35, &full, Some((1, 0))), (vec![(0, 624)], None));
        full.segments[1].segment.state.charged = 0;
        assert_eq!(run(35, &full, None), (vec![(0, 624), (2, 619), (2, 0)], Some((2, 1))));
        full.segments[1] = entry(640, true, false);
        assert_eq!(run(35, &full, None), (vec![(0, 624)], None));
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
        assert_eq!(push(d, Pass::Cs629), [0, 0, 0, 0, 0, 0, 192]);
        assert_eq!(push(d, Pass::Cs639), push(d, Pass::Cs629));
        assert_eq!(push(d, Pass::Cs634), [0, 0, 0, 0, 0, 0, 192, 64, 8]);
        assert_eq!(push(d, Pass::Cs621), push(d, Pass::Cs619));
        assert_eq!(push(d, Pass::Cs625), push(d, Pass::Cs624));
        assert_eq!(push(d, Pass::Cs624), [0, 0, 0, 0, 0, 0, 192, 4, 16, 8]);
        assert_eq!(push(d, Pass::Cs619), [0, 0, 0, 0, 0, 0, 192, 4, 16]);
        assert!(work_list(&[1], 1, 1, 2).is_err());
        assert!(work_list(&[2], 0, 1, 2).is_err());
        assert!(work_list(&[u32::MAX - 1], 0, 1, u32::MAX).is_err());
        Ok(())
    }
}
