//! 024A2881..024A2C95, meshlet_culling pass 19. Finalize only the
//! mapped selection and argument rows after the last capacity flush.
use super::super::storage::{ReserveCaps, Storage};
use crate::startup_reader_chokes::Recording;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use sv_shader::{Comp, DescKind, Lowered, Stage};

const FORMAT: vk::Format = vk::Format::R32_UINT;
const STAGE: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const UNIFORM: vk::DescriptorType = vk::DescriptorType::UNIFORM_TEXEL_BUFFER;
const TEXEL: vk::DescriptorType = vk::DescriptorType::STORAGE_TEXEL_BUFFER;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;

fn plan(rows: &[u32], bytes: u32, arguments: u32) -> Result<Option<([u32; 6], u32)>> {
    ensure!(std::mem::size_of_val(rows) == bytes as usize, "CS671 map size mismatch");
    if bytes == 0 {
        return Ok(None);
    }
    let count = bytes >> 2;
    for (index, &packed) in rows.iter().enumerate() {
        let row = packed & 0x1fff_ffff;
        ensure!(row < arguments, "CS671 map[{index}] row {row} outside {arguments} arguments");
    }
    Ok(Some(([0, 0, count, 16, 4, 4], count.div_ceil(64))))
}

fn validate(
    shader: &Lowered,
    caps: ReserveCaps,
    limits: &vk::PhysicalDeviceLimits,
    count: u32,
    arguments: u32,
    groups: u32,
) -> Result<()> {
    let ReserveCaps { core, texel: features, subgroup_size } = caps;
    ensure!(shader.stage == Stage::Compute && shader.key.family == 5 && shader.key.ordinal == 671
        && shader.workgroup == Some([64, 1, 1]) && shader.required_subgroup_size.is_none_or(|size| size == subgroup_size),
        "unexpected CS671 compute metadata");
    let fields = [("user", 0, 4), ("buffer_stride_0", 4, 1), ("buffer_stride_1", 5, 1)];
    ensure!(shader.push.dwords == 6 && shader.push.fields.len() == fields.len()
        && fields.iter().all(|&(name, at, n)| shader.push.field(name)
            .is_some_and(|field| field.at == at && field.dwords == n)),
        "unexpected CS671 push layout {:?}", shader.push);
    ensure!(shader.descriptors.len() == 3, "unexpected CS671 descriptor count");
    for (binding, kind) in [
        DescKind::TexelBuffer { storage: false, comp: Comp::Uint },
        DescKind::TexelBuffer { storage: true, comp: Comp::Uint },
        DescKind::StorageBuffer,
    ].into_iter().enumerate() {
        ensure!(shader.descriptors.iter().any(|d| d.set == 0 && d.binding == binding as u32
            && d.writable == (binding != 0) && d.kind == kind),
            "CS671 binding {binding} mismatch {:?}", shader.descriptors);
    }
    ensure!(limits.max_texel_buffer_elements >= count.max(arguments)
        && limits.max_push_constants_size >= 24
        && u64::from(limits.max_storage_buffer_range) >= u64::from(arguments) * 16
        && limits.max_per_stage_descriptor_sampled_images >= 1 && limits.max_descriptor_set_sampled_images >= 1
        && limits.max_compute_work_group_invocations >= 64 && limits.max_compute_work_group_size[0] >= 64
        && shader.uses_lds_dwords.saturating_mul(4) <= limits.max_compute_shared_memory_size
        && groups <= limits.max_compute_work_group_count[0]
        && limits.max_per_stage_descriptor_storage_images >= 1 && limits.max_descriptor_set_storage_images >= 1
        && limits.max_per_stage_descriptor_storage_buffers >= 1 && limits.max_descriptor_set_storage_buffers >= 1
        && limits.max_per_stage_resources >= 3, "CS671 exceeds device limits rows={count} arguments={arguments} groups={groups}");
    ensure!(features.contains(vk::FormatFeatureFlags2::STORAGE_TEXEL_BUFFER | vk::FormatFeatureFlags2::UNIFORM_TEXEL_BUFFER),
        "R32_UINT lacks uniform or storage texel buffer support");
    // OpCapability follows the SPIR-V header. Only require formatless access
    // when the mounted lowering actually declares the relevant capability.
    for op in shader.spirv.get(5..).context("missing SPIR-V header")?.chunks_exact(2)
        .take_while(|op| op[0] == 0x20011)
    {
        match op[1] {
            55 => ensure!(core.shader_storage_image_read_without_format != 0
                && features.contains(vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT),
                "CS671 R32_UINT lacks formatless storage read"),
            56 => ensure!(core.shader_storage_image_write_without_format != 0
                && features.contains(vk::FormatFeatureFlags2::STORAGE_WRITE_WITHOUT_FORMAT),
                "CS671 R32_UINT lacks formatless storage write"),
            _ => {}
        }
    }
    Ok(())
}

struct Finalize {
    device: Device,
    _storage: Arc<Storage>,
    map: vk::BufferView,
    selection: vk::BufferView,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
}

impl Drop for Finalize {
    fn drop(&mut self) {
        // SAFETY: unsubmitted construction failure or final frame retirement.
        // Vulkan allows null destroy handles. The selection lease drops last.
        unsafe {
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_buffer_view(self.selection, None);
            self.device.destroy_buffer_view(self.map, None);
        }
    }
}

impl Finalize {
    fn new(device: &Device, storage: &Arc<Storage>, buffers: [vk::Buffer; 3], shader: &Lowered) -> Result<Self> {
        let [map, selection, writable] = buffers;
        let batch = &storage.prepared;
        let args = storage.writable_layout.arguments;
        ensure!(args.offset == 0 && u64::from(args.bytes) == 16 * u64::from(batch.argument_rows)
            && args.bytes <= storage.writable_layout.bytes, "invalid CS671 argument region {args:?}");
        let mut owner = Self {
            device: device.clone(), _storage: storage.clone(), map: vk::BufferView::null(),
            selection: vk::BufferView::null(), set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(), pipeline: vk::Pipeline::null(),
            pool: vk::DescriptorPool::null(), set: vk::DescriptorSet::null(),
        };
        let types = [UNIFORM, TEXEL, STORAGE];
        let bindings = [0, 1, 2].map(|i| vk::DescriptorSetLayoutBinding::default()
            .binding(i as u32).descriptor_type(types[i]).descriptor_count(1).stage_flags(STAGE));
        let ranges = [vk::PushConstantRange::default().stage_flags(STAGE).size(24)];
        let counts = types.map(|ty| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(1));
        // SAFETY: all three allocations are retained by the owner. Ranges
        // match the map, the full selection table and only the argument prefix.
        unsafe {
            owner.map = device.create_buffer_view(&vk::BufferViewCreateInfo::default()
                .buffer(map).format(FORMAT).range(u64::from(batch.map_bytes)), None)?;
            owner.selection = device.create_buffer_view(&vk::BufferViewCreateInfo::default()
                .buffer(selection).format(FORMAT).range(4 * u64::from(batch.argument_rows)), None)?;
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
                    return Err(error).context("create CS671 pipeline");
                }
            };
            owner.pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&counts), None)?;
            owner.set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(owner.pool).set_layouts(&layouts))?[0];
            let map = [owner.map];
            let selection = [owner.selection];
            let arguments = [vk::DescriptorBufferInfo::default().buffer(writable)
                .offset(0).range(u64::from(args.bytes))];
            device.update_descriptor_sets(&[
                vk::WriteDescriptorSet::default().dst_set(owner.set).dst_binding(0)
                    .descriptor_type(UNIFORM).texel_buffer_view(&map),
                vk::WriteDescriptorSet::default().dst_set(owner.set).dst_binding(1)
                    .descriptor_type(TEXEL).texel_buffer_view(&selection),
                vk::WriteDescriptorSet::default().dst_set(owner.set).dst_binding(2)
                    .descriptor_type(STORAGE).buffer_info(&arguments),
            ], &[]);
        }
        Ok(owner)
    }
}

pub(super) fn record(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    limits: &vk::PhysicalDeviceLimits,
    enabled: EnabledShaderFeatures,
    caps: ReserveCaps,
) -> Result<String> {
    let batch = &storage.prepared;
    let Some((push, groups)) = plan(&batch.rows, batch.map_bytes, batch.argument_rows)? else {
        return Ok("CS671 empty map".to_owned());
    };
    let key = rec.key.context("missing CS671 frame generation")?;
    let buffers = [
        storage.map.as_ref().context("missing CS671 map")?.handle(),
        storage.selection.as_ref().context("missing CS671 selection")?.handle(),
        storage.writable.as_ref().context("missing CS671 arguments")?.handle(),
    ];
    let shader = crate::startup_meshlet_tessellation::lower_flush(image, 671, enabled)?;
    validate(&shader, caps, limits, push[2], batch.argument_rows, groups)?;
    let owner = Arc::new(Finalize::new(rec.device, storage, buffers, &shader)?);
    (rec.retain)(owner.clone())?;
    let words = push.map(u32::to_le_bytes);
    let compute = vk::PipelineStageFlags2::COMPUTE_SHADER;
    let write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let before = [vk::MemoryBarrier2::default()
        .src_stage_mask(compute | vk::PipelineStageFlags2::ALL_TRANSFER | vk::PipelineStageFlags2::HOST)
        .src_access_mask(write | vk::AccessFlags2::TRANSFER_WRITE | vk::AccessFlags2::HOST_WRITE)
        .dst_stage_mask(compute)
        .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_SAMPLED_READ | write)];
    let after = [vk::MemoryBarrier2::default()
        .src_stage_mask(compute).src_access_mask(write)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::INDIRECT_COMMAND_READ | vk::AccessFlags2::SHADER_READ)];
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
    Ok(format!("CS671 recorded key={key:?} groups={groups} count={} arguments={} map={:?} selection={:?} writable={:?}",
        push[2], batch.argument_rows, buffers[0], buffers[1], buffers[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs671_map_low_29_bits_and_rounded_dispatch() {
        assert_eq!(plan(&[], 0, 0).unwrap(), None);
        assert!(plan(&[0], 3, 1).is_err());
        assert!(plan(&[0xe000_0001], 4, 1).is_err());
        assert!(plan(&[0x1000_0000], 4, 1).is_err());
        assert_eq!(plan(&[0xe000_0000; 64], 256, 1).unwrap(), Some(([0, 0, 64, 16, 4, 4], 1)));
        assert_eq!(plan(&[6237; 1263], 5052, 6238).unwrap(), Some(([0, 0, 1263, 16, 4, 4], 20)));
    }
}
