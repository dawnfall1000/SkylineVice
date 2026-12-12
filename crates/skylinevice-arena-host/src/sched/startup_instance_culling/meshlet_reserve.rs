//! 0634E710, pass 12. Reserve meshlet queue ranges in the GPU-produced
//! selection words. The counter and queue belong to the separate queue owner.
use super::super::{Accumulators, meshlet_queue, storage::{ReserveCaps, Storage}};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_reader_chokes::Recording;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use sv_shader::{BindingDetail, Comp, DescKind, Lowered, Stage};

const FORMAT: vk::Format = vk::Format::R32_UINT;
const STAGE: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const TEXEL: vk::DescriptorType = vk::DescriptorType::STORAGE_TEXEL_BUFFER;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;

fn plan(state: Accumulators, rows: u32, capacity: u32) -> Result<([u32; 8], u32)> {
    ensure!(state.charged != 0, "empty meshlet charge");
    let count = state.max_end.checked_sub(state.min_start).context("inverted selection range")?;
    ensure!(count > 0 && state.max_end <= rows,
        "selection range {}..{} outside {rows} rows", state.min_start, state.max_end);
    Ok(([0, 0, 0, state.min_start, count, capacity, 4, 4], count.div_ceil(64)))
}

fn validate(
    shader: &Lowered,
    caps: ReserveCaps,
    limits: &vk::PhysicalDeviceLimits,
    end: u32,
    groups: u32,
) -> Result<()> {
    let ReserveCaps { core, texel: features, subgroup_size } = caps;
    ensure!(shader.stage == Stage::Compute && shader.key.family == 5 && shader.key.ordinal == 664
        && shader.workgroup == Some([64, 1, 1]) && shader.required_subgroup_size.is_none_or(|size| size == subgroup_size),
        "unexpected CS664 compute metadata");
    let fields = [("user", 0, 6), ("buffer_stride_0", 6, 1), ("buffer_stride_1", 7, 1)];
    ensure!(shader.push.dwords == 8 && shader.push.fields.len() == fields.len()
        && fields.iter().all(|&(name, at, n)| shader.push.field(name)
            .is_some_and(|field| field.at == at && field.dwords == n)),
        "unexpected CS664 push layout {:?}", shader.push);
    ensure!(shader.descriptors.len() == 2, "unexpected CS664 descriptor count");
    for (binding, kind, detail) in [
        (0, DescKind::TexelBuffer { storage: true, comp: Comp::Uint },
            BindingDetail::TexelStoreChannels { channels: 1 }),
        (1, DescKind::StorageBuffer, BindingDetail::Single),
    ] {
        ensure!(shader.descriptors.iter().any(|d| d.set == 0 && d.binding == binding &&
            d.writable && d.kind == kind && d.detail == detail),
            "CS664 binding {binding} mismatch {:?}", shader.descriptors);
    }
    ensure!(limits.max_texel_buffer_elements >= end && limits.max_push_constants_size >= 32
        && limits.max_compute_work_group_invocations >= 64 && limits.max_compute_work_group_size[0] >= 64
        && shader.uses_lds_dwords.saturating_mul(4) <= limits.max_compute_shared_memory_size
        && groups <= limits.max_compute_work_group_count[0]
        && limits.max_per_stage_descriptor_storage_images >= 1 && limits.max_descriptor_set_storage_images >= 1
        && limits.max_per_stage_descriptor_storage_buffers >= 1 && limits.max_descriptor_set_storage_buffers >= 1
        && limits.max_per_stage_resources >= 2, "CS664 exceeds device limits end={end} groups={groups}");
    ensure!(features.contains(vk::FormatFeatureFlags2::STORAGE_TEXEL_BUFFER),
        "R32_UINT lacks storage texel buffer support");
    // OpCapability follows the SPIR-V header. Only require formatless access
    // when the mounted lowering actually declares the relevant capability.
    for op in shader.spirv.get(5..).context("missing SPIR-V header")?.chunks_exact(2)
        .take_while(|op| op[0] == 0x20011)
    {
        match op[1] {
            55 => ensure!(core.shader_storage_image_read_without_format != 0
                && features.contains(vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT),
                "CS664 R32_UINT lacks formatless storage read"),
            56 => ensure!(core.shader_storage_image_write_without_format != 0
                && features.contains(vk::FormatFeatureFlags2::STORAGE_WRITE_WITHOUT_FORMAT),
                "CS664 R32_UINT lacks formatless storage write"),
            _ => {}
        }
    }
    Ok(())
}

struct Reservation {
    device: Device,
    _storage: Arc<Storage>,
    view: vk::BufferView,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        // SAFETY: unsubmitted construction failure or final frame retirement.
        // Vulkan allows null destroy handles. The selection lease drops last.
        unsafe {
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_buffer_view(self.view, None);
        }
    }
}

impl Reservation {
    fn new(device: &Device, storage: &Arc<Storage>, end: u32,
        counter: vk::DescriptorBufferInfo, shader: &Lowered) -> Result<Self> {
        let selection = storage.selection.as_ref().context("missing selection buffer")?.handle();
        let mut owner = Self {
            device: device.clone(), _storage: storage.clone(), view: vk::BufferView::null(),
            set_layout: vk::DescriptorSetLayout::null(), layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(), pool: vk::DescriptorPool::null(), set: vk::DescriptorSet::null(),
        };
        let bindings = [TEXEL, STORAGE].map(|ty| vk::DescriptorSetLayoutBinding::default()
            .binding(u32::from(ty == STORAGE)).descriptor_type(ty).descriptor_count(1).stage_flags(STAGE));
        let ranges = [vk::PushConstantRange::default().stage_flags(STAGE).size(32)];
        let counts = [TEXEL, STORAGE].map(|ty| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(1));
        // SAFETY: validated metadata, format and limits. Queue acquisition
        // retains the counter. This view starts at zero as USER[3] holds min.
        unsafe {
            owner.view = device.create_buffer_view(&vk::BufferViewCreateInfo::default()
                .buffer(selection).format(FORMAT).range(4 * u64::from(end)), None)?;
            owner.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)?;
            let layouts = [owner.set_layout];
            owner.layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default()
                .set_layouts(&layouts).push_constant_ranges(&ranges), None)?;
            let module = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&shader.spirv), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default().stage(STAGE).module(module).name(c"main");
            let info = vk::ComputePipelineCreateInfo::default().layout(owner.layout).stage(stage);
            let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None);
            device.destroy_shader_module(module, None);
            owner.pipeline = match result {
                Ok(pipelines) => pipelines[0],
                Err((partial, error)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(error).context("create CS664 pipeline");
                }
            };
            owner.pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&counts), None)?;
            owner.set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(owner.pool).set_layouts(&layouts))?[0];
            let views = [owner.view];
            let counters = [counter];
            device.update_descriptor_sets(&[
                vk::WriteDescriptorSet::default().dst_set(owner.set).dst_binding(0)
                    .descriptor_type(TEXEL).texel_buffer_view(&views),
                vk::WriteDescriptorSet::default().dst_set(owner.set).dst_binding(1)
                    .descriptor_type(STORAGE).buffer_info(&counters),
            ], &[]);
        }
        Ok(owner)
    }
}

pub(super) fn record(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    state: Accumulators,
    limits: &vk::PhysicalDeviceLimits,
    enabled: EnabledShaderFeatures,
    caps: ReserveCaps,
) -> Result<String> {
    let batch = &storage.prepared;
    rec.key.context("missing CS664 frame generation")?;
    ensure!(state.charged != 0, "zero charge, no reservation");
    let mem = ImageMemory::live()?;
    let index = mem.u32_at(batch.table + 4)? as usize;
    let queue = meshlet_queue::acquire(image, rec, batch.work, index)
        .with_context(|| format!("meshlet pipeline index {index}"))?;
    let (push, groups) = plan(state, batch.argument_rows, queue.capacity)?;
    let counter = queue.counter;
    let detail = format!("pipeline_index={index} groups={groups} capacity={} counter={counter:?} output={:?}",
        queue.capacity, queue.output);
    ensure!(counter.buffer != vk::Buffer::null() && counter.range >= 4
        && counter.range <= u64::from(limits.max_storage_buffer_range)
        && counter.offset % limits.min_storage_buffer_offset_alignment.max(1) == 0,
        "invalid CS664 counter {detail}");
    let shader = crate::startup_meshlet_tessellation::lower_flush(image, 664, enabled)
        .with_context(|| format!("lower CS664 {detail}"))?;
    validate(&shader, caps, limits, state.max_end, groups).with_context(|| detail.clone())?;
    let owner = Arc::new(Reservation::new(rec.device, storage, state.max_end, counter, &shader)
        .with_context(|| detail.clone())?);
    (rec.retain)(owner.clone())?;
    let words = push.map(u32::to_le_bytes);
    let access = vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let barrier = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER);
    let before = [barrier.dst_access_mask(access)];
    let after = [barrier.dst_access_mask(access | vk::AccessFlags2::SHADER_SAMPLED_READ)];
    // SAFETY: all descriptor owners are retained by this recording. The range
    // covers the absolute indices used by the bounded 64-lane invocation.
    unsafe {
        let dev = rec.device;
        let cmd = rec.command;
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&before));
        dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, owner.pipeline);
        dev.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::COMPUTE, owner.layout, 0, &[owner.set], &[]);
        dev.cmd_push_constants(cmd, owner.layout, STAGE, 0, words.as_flattened());
        dev.cmd_dispatch(cmd, groups, 1, 1);
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&after));
    }
    Ok(format!("recorded {detail}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs664_uses_absolute_selection_indices_and_queue_capacity() {
        let mut state = Accumulators { charged: 3, min_start: 17, max_end: 82 };
        assert_eq!(plan(state, 82, 4096).unwrap(), ([0, 0, 0, 17, 65, 4096, 4, 4], 2));
        assert!(plan(state, 81, 4096).is_err());
        state.max_end = 81;
        assert_eq!(plan(state, 82, 4096).unwrap().1, 1);
        state.max_end = 16;
        assert!(plan(state, 82, 4096).is_err());
        state.max_end = 17;
        assert!(plan(state, 82, 4096).is_err());
        state.max_end = 18;
        state.charged = 0;
        assert!(plan(state, 82, 4096).is_err());
    }
}
