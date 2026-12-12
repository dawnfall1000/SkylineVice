//! 0634ED76..0634EF6D, meshlet_culling pass 13. The count written by
//! culling stays in the dispatch buffer, including the zero-work case.
use super::super::{
    meshlet_queue,
    storage::{ReserveCaps, Storage},
};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_reader_chokes::Recording;
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, Stage};

const STAGE: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const SAMPLER: [u32; 4] = [438, 16773120, 173015040, 0];
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const UNIFORM_TEXEL: vk::DescriptorType = vk::DescriptorType::UNIFORM_TEXEL_BUFFER;
const STORAGE_TEXEL: vk::DescriptorType = vk::DescriptorType::STORAGE_TEXEL_BUFFER;
const TYPES: [vk::DescriptorType; 10] = [
    STORAGE,
    UNIFORM_TEXEL,
    STORAGE,
    STORAGE,
    STORAGE,
    vk::DescriptorType::SAMPLED_IMAGE,
    STORAGE,
    STORAGE_TEXEL,
    vk::DescriptorType::SAMPLER,
    STORAGE,
];

fn push(mode: u8) -> [u32; 8] {
    [0, 0, 0, 0, 0, 0x10 | ((u32::from(mode) ^ 1) << 26), 4, 4]
}

fn contract(shader: &Lowered, subgroup_size: u32) -> Result<()> {
    use BindingDetail::*;
    use DescKind::*;
    ensure!(
        shader.stage == Stage::Compute
            && shader.key.family == 5
            && shader.key.ordinal == 665
            && shader.workgroup == Some([64, 1, 1])
            && shader
                .required_subgroup_size
                .is_none_or(|size| size == subgroup_size),
        "unexpected CS665 compute metadata or required subgroup {:?}",
        shader.required_subgroup_size
    );
    let fields = [
        ("user", 0, 6),
        ("buffer_stride_1", 6, 1),
        ("buffer_stride_7", 7, 1),
    ];
    ensure!(
        shader.push.dwords == 8
            && shader.push.fields.len() == fields.len()
            && fields.iter().all(|&(name, at, n)| shader
                .push
                .field(name)
                .is_some_and(|field| field.at == at && field.dwords == n)),
        "unexpected CS665 push layout {:?}",
        shader.push
    );
    let array = "USER[0]{0x20}+0x0[]";
    let expected = [
        (StorageBuffer, Single, "USER[2]+0x20"),
        (
            TexelBuffer {
                storage: false,
                comp: Comp::Uint,
            },
            Single,
            "USER[2]+0x0",
        ),
        (StorageBuffer, RuntimeBufferArray { entry_bytes: 16 }, array),
        (StorageBuffer, Single, "USER[2][0x70]+0x0"),
        (StorageBuffer, Single, "USER[2]+0x10"),
        (
            SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Float,
            },
            Single,
            "USER[2]+0x30",
        ),
        (StorageBuffer, Single, "USER[2]+0x60"),
        (
            TexelBuffer {
                storage: true,
                comp: Comp::Uint,
            },
            TexelStoreChannels { channels: 1 },
            "USER[2]+0x50",
        ),
        (
            Sampler {
                static_words: Some(SAMPLER),
            },
            Single,
            "USER[65535][0xffffffff]+0x0",
        ),
        (
            StorageBuffer,
            RuntimeBufferStrides { array_binding: 2 },
            array,
        ),
    ];
    ensure!(
        shader.descriptors.len() == expected.len(),
        "unexpected CS665 descriptor count"
    );
    for (i, (kind, detail, key)) in expected.into_iter().enumerate() {
        ensure!(
            shader.descriptors.iter().any(|d| d.set == 0
                && d.binding == i as u32
                && d.kind == kind
                && d.detail == detail
                && d.writable == matches!(i, 6 | 7)
                && d.source.key() == key),
            "CS665 binding {i} mismatch, expected {key}"
        );
    }
    Ok(())
}

fn counts(n: u32, capacity: u32, l: &vk::PhysicalDeviceLimits) -> Result<u32> {
    let buffers = n
        .checked_add(5)
        .context("CS665 storage binding count overflow")?;
    ensure!(
        n != 0
            && buffers <= l.max_per_stage_descriptor_storage_buffers
            && buffers <= l.max_descriptor_set_storage_buffers
            && l.max_per_stage_descriptor_storage_images >= 1
            && l.max_descriptor_set_storage_images >= 1
            && l.max_per_stage_descriptor_sampled_images >= 2
            && l.max_descriptor_set_sampled_images >= 2
            && l.max_per_stage_descriptor_samplers >= 1
            && l.max_descriptor_set_samplers >= 1
            && buffers
                .checked_add(4)
                .is_some_and(|total| total <= l.max_per_stage_resources),
        "CS665 descriptor limits sources={n}"
    );
    ensure!(
        capacity != 0
            && capacity <= l.max_compute_work_group_count[0]
            && l.max_compute_work_group_count[1..].iter().all(|v| *v >= 1)
            && l.max_push_constants_size >= 32
            && l.max_compute_work_group_invocations >= 64
            && l.max_compute_work_group_size[0] >= 64,
        "CS665 dispatch limits capacity={capacity}"
    );
    Ok(buffers)
}

fn formats(
    shader: &Lowered,
    core: vk::PhysicalDeviceFeatures,
    features: vk::FormatFeatureFlags2,
) -> Result<()> {
    use vk::FormatFeatureFlags2 as F;
    ensure!(
        features.contains(F::UNIFORM_TEXEL_BUFFER | F::STORAGE_TEXEL_BUFFER),
        "CS665 needs R32_UINT uniform and storage texel buffers"
    );
    for op in shader
        .spirv
        .get(5..)
        .context("missing CS665 SPIR-V header")?
        .chunks_exact(2)
        .take_while(|op| op[0] == 0x20011)
    {
        match op[1] {
            55 => ensure!(
                core.shader_storage_image_read_without_format != 0
                    && features.contains(F::STORAGE_READ_WITHOUT_FORMAT),
                "CS665 R32_UINT formatless read unavailable"
            ),
            56 => ensure!(
                core.shader_storage_image_write_without_format != 0
                    && features.contains(F::STORAGE_WRITE_WITHOUT_FORMAT),
                "CS665 R32_UINT formatless write unavailable"
            ),
            _ => {}
        }
    }
    Ok(())
}

fn check_range(info: vk::DescriptorBufferInfo, alignment: u64, limit: u64) -> Result<()> {
    ensure!(
        info.buffer != vk::Buffer::null()
            && info.offset % alignment.max(1) == 0
            && info.range != 0
            && info.range <= limit
            && info.offset.checked_add(info.range).is_some(),
        "CS665 invalid range {info:?} alignment={alignment} limit={limit}"
    );
    Ok(())
}

struct Owner {
    device: Device,
    _storage: Arc<Storage>,
    camera: OwnedBuffer,
    strides: OwnedBuffer,
    views: [vk::BufferView; 2],
    sampler: vk::Sampler,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: unsubmitted construction failure or final frame retirement.
        unsafe {
            let device = &self.device;
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_pipeline(self.pipeline, None);
            device.destroy_pipeline_layout(self.layout, None);
            device.destroy_descriptor_set_layout(self.set_layout, None);
            device.destroy_sampler(self.sampler, None);
            for view in self.views {
                device.destroy_buffer_view(view, None);
            }
        }
    }
}

impl Owner {
    fn build(
        &mut self,
        shader: &Lowered,
        sources: &[vk::DescriptorBufferInfo],
        buffer_count: u32,
        singles: [vk::DescriptorBufferInfo; 5],
        texels: [vk::DescriptorBufferInfo; 2],
        depth: vk::ImageView,
    ) -> Result<()> {
        let device = &self.device;
        let bindings = std::array::from_fn::<_, 10, _>(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_type(TYPES[i])
                .descriptor_count(if i == 2 { sources.len() as u32 } else { 1 })
                .stage_flags(STAGE)
        });
        let ranges = [vk::PushConstantRange::default().stage_flags(STAGE).size(32)];
        let sizes = [
            (STORAGE, buffer_count),
            (UNIFORM_TEXEL, 1),
            (STORAGE_TEXEL, 1),
            (vk::DescriptorType::SAMPLED_IMAGE, 1),
            (vk::DescriptorType::SAMPLER, 1),
        ]
        .map(|(ty, n)| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(n));
        self.sampler = crate::startup_sv_pixel_binding::binder::static_sampler(device, SAMPLER)?;
        // SAFETY: every source and view is held by this owner or the frame.
        // Destroy any partial pipeline on error and let Drop unwind other objects.
        unsafe {
            for (dst, info) in self.views.iter_mut().zip(texels) {
                *dst = device.create_buffer_view(
                    &vk::BufferViewCreateInfo::default()
                        .buffer(info.buffer)
                        .offset(info.offset)
                        .range(info.range)
                        .format(vk::Format::R32_UINT),
                    None,
                )?;
            }
            self.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let layouts = [self.set_layout];
            self.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&shader.spirv),
                None,
            )?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(STAGE)
                .module(module)
                .name(c"main");
            let info = vk::ComputePipelineCreateInfo::default()
                .layout(self.layout)
                .stage(stage);
            let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None);
            device.destroy_shader_module(module, None);
            self.pipeline = match result {
                Ok(pipelines) => pipelines[0],
                Err((partial, error)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(error).context("create CS665 pipeline");
                }
            };
            self.pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            self.set = device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(self.pool)
                    .set_layouts(&layouts),
            )?[0];
            let sampled = [vk::DescriptorImageInfo::default()
                .image_view(depth)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let samplers = [vk::DescriptorImageInfo::default().sampler(self.sampler)];
            let write = |i: usize| {
                vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(i as u32)
                    .descriptor_type(TYPES[i])
            };
            device.update_descriptor_sets(
                &[
                    write(0).buffer_info(&singles[0..1]),
                    write(1).texel_buffer_view(&self.views[..1]),
                    write(2).buffer_info(sources),
                    write(3).buffer_info(&singles[1..2]),
                    write(4).buffer_info(&singles[2..3]),
                    write(5).image_info(&sampled),
                    write(6).buffer_info(&singles[3..4]),
                    write(7).texel_buffer_view(&self.views[1..]),
                    write(8).image_info(&samplers),
                    write(9).buffer_info(&singles[4..]),
                ],
                &[],
            );
        }
        Ok(())
    }
}

fn info(buffer: &OwnedBuffer, range: u64) -> vk::DescriptorBufferInfo {
    vk::DescriptorBufferInfo::default()
        .buffer(buffer.handle())
        .range(range)
}

fn dependencies() -> [vk::MemoryBarrier2<'static>; 2] {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let stages = S::COMPUTE_SHADER | S::DRAW_INDIRECT;
    let reads = A::SHADER_STORAGE_READ | A::SHADER_SAMPLED_READ | A::INDIRECT_COMMAND_READ;
    let writes = A::SHADER_STORAGE_WRITE;
    [
        vk::MemoryBarrier2::default()
            .src_stage_mask(S::COMPUTE_SHADER | S::ALL_TRANSFER)
            .src_access_mask(writes | A::TRANSFER_WRITE)
            .dst_stage_mask(stages)
            .dst_access_mask(reads | writes),
        vk::MemoryBarrier2::default()
            .src_stage_mask(stages)
            .src_access_mask(reads | writes)
            .dst_stage_mask(stages | S::ALL_TRANSFER)
            .dst_access_mask(reads | writes | A::TRANSFER_WRITE | A::TRANSFER_READ),
    ]
}

pub(super) fn record(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    limits: &vk::PhysicalDeviceLimits,
    memory: &vk::PhysicalDeviceMemoryProperties,
    enabled: EnabledShaderFeatures,
    caps: ReserveCaps,
) -> Result<String> {
    let frame = rec.key.context("missing CS665 recording generation")?;
    ensure!(
        rec.command != vk::CommandBuffer::null(),
        "CS665 missing command buffer"
    );
    ensure!(
        enabled.runtime_descriptor_array() && enabled.storage_buffer_array_non_uniform_indexing(),
        "CS665 runtime storage buffer indexing unavailable"
    );
    let batch = &storage.prepared;
    let mem = ImageMemory::live()?;
    let index = mem.u32_at(batch.table.checked_add(4).context("CS665 table overflow")?)? as usize;
    let queue = meshlet_queue::acquire(image, rec, batch.work, index)
        .with_context(|| format!("CS665 pipeline index {index}"))?;
    let dispatch = storage
        .dispatch
        .as_ref()
        .context("missing CS665 indirect dispatch")?
        .handle();
    ensure!(dispatch != vk::Buffer::null(), "null CS665 indirect buffer");
    let selection = storage
        .selection
        .as_ref()
        .context("missing CS665 selection")?;
    let texels = [
        info(selection, 4 * u64::from(batch.argument_rows)),
        queue.output,
    ];
    for texel in texels {
        check_range(
            texel,
            limits.min_texel_buffer_offset_alignment,
            4 * u64::from(limits.max_texel_buffer_elements),
        )?;
        ensure!(texel.range % 4 == 0, "CS665 invalid R32_UINT range");
    }
    let inputs = super::meshlet_inputs::capture(image, rec, storage, limits)?;
    let count = u32::try_from(inputs.sources.len())?;
    let buffer_count = counts(count, batch.capacity, limits)?;
    ensure!(
        inputs.depth != vk::ImageView::null(),
        "CS665 missing sampled depth"
    );
    ensure!(
        inputs.strides.len() == inputs.sources.len() + 1 && inputs.strides[0] == count,
        "CS665 invalid runtime stride table"
    );
    let max_range = u64::from(limits.max_storage_buffer_range);
    let align = limits.min_storage_buffer_offset_alignment;
    let prefix = storage
        .read_layout
        .as_ref()
        .context("CS665 missing source layout")?;
    ensure!(
        prefix.descriptors <= count && u64::from(prefix.bytes) <= max_range,
        "CS665 invalid source prefix"
    );
    for (i, &source) in inputs.sources.iter().enumerate() {
        // The culling source prefix uses whole, dedicated SSBOs as in prop.
        // The appended mesh aliases must always carry explicit checked ranges.
        if source.range == vk::WHOLE_SIZE {
            ensure!(
                i < prefix.descriptors as usize
                    && source.offset == 0
                    && source.buffer != vk::Buffer::null(),
                "invalid CS665 whole source {i}"
            );
        } else {
            check_range(source, align, max_range).with_context(|| format!("CS665 source {i}"))?;
        }
    }
    let shader = crate::startup_meshlet_tessellation::lower_flush(image, 665, enabled)?;
    contract(&shader, caps.subgroup_size)?;
    crate::startup_sv_pixel_binding::check_enabled_features(&shader, enabled)?;
    formats(&shader, caps.core, caps.texel)?;
    ensure!(
        shader.uses_lds_dwords.saturating_mul(4) <= limits.max_compute_shared_memory_size,
        "CS665 LDS exceeds limit"
    );

    let camera: [u32; 72] = std::array::from_fn(|i| {
        u32::from_le_bytes(inputs.camera[4 * i..4 * i + 4].try_into().unwrap())
    });
    let mut owner = Owner {
        device: rec.device.clone(),
        _storage: storage.clone(),
        camera: super::upload(rec.device, memory, &camera)?,
        strides: super::upload(rec.device, memory, &inputs.strides)?,
        views: [vk::BufferView::null(); 2],
        sampler: vk::Sampler::null(),
        set_layout: vk::DescriptorSetLayout::null(),
        layout: vk::PipelineLayout::null(),
        pipeline: vk::Pipeline::null(),
        pool: vk::DescriptorPool::null(),
        set: vk::DescriptorSet::null(),
    };
    let singles = [
        info(
            storage
                .work_records
                .as_ref()
                .context("CS665 missing work records")?,
            16 * u64::from(batch.capacity),
        ),
        info(
            storage
                .projection
                .as_ref()
                .context("CS665 missing projection")?,
            0x1e0,
        ),
        info(&owner.camera, 288),
        info(
            storage
                .writable
                .as_ref()
                .context("CS665 missing writable region")?,
            u64::from(storage.writable_layout.bytes),
        ),
        info(&owner.strides, 4 * (u64::from(count) + 1)),
    ];
    for single in singles {
        check_range(single, align, max_range)?;
    }
    owner.build(
        &shader,
        &inputs.sources,
        buffer_count,
        singles,
        texels,
        inputs.depth,
    )?;
    let owner = Arc::new(owner);
    (rec.retain)(owner.clone())?;
    let words = push(inputs.mode).map(u32::to_le_bytes);
    let [before, after] = dependencies();
    // SAFETY: the culling flush runs outside rendering on the active primary.
    // The setup pass initialized y,z to one. The work capacity bounds x.
    // Retention above also covers the indirect buffer until frame retirement.
    unsafe {
        let dev = rec.device;
        let cmd = rec.command;
        dev.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().memory_barriers(&[before]),
        );
        dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, owner.pipeline);
        dev.cmd_bind_descriptor_sets(
            cmd,
            vk::PipelineBindPoint::COMPUTE,
            owner.layout,
            0,
            &[owner.set],
            &[],
        );
        dev.cmd_push_constants(cmd, owner.layout, STAGE, 0, words.as_flattened());
        dev.cmd_dispatch_indirect(cmd, dispatch, 0);
        dev.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().memory_barriers(&[after]),
        );
    }
    Ok(format!(
        "recorded CS665 frame={frame:?} pipeline_index={index} dispatch={dispatch:?}+0 capacity={} sources={count} mode={} depth={:?}",
        batch.capacity, inputs.mode, inputs.depth
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cs665_camera_mode_inverts_the_low_flag_and_uses_word_strides() {
        assert_eq!(push(0), [0, 0, 0, 0, 0, 0x04000010, 4, 4]);
        assert_eq!(push(1), [0, 0, 0, 0, 0, 0x10, 4, 4]);
    }

    #[test]
    fn cs665_array_and_indirect_capacity_fit_together() {
        let mut l = vk::PhysicalDeviceLimits {
            max_per_stage_descriptor_storage_buffers: 9,
            max_descriptor_set_storage_buffers: 9,
            max_per_stage_descriptor_storage_images: 1,
            max_descriptor_set_storage_images: 1,
            max_per_stage_descriptor_sampled_images: 2,
            max_descriptor_set_sampled_images: 2,
            max_per_stage_descriptor_samplers: 1,
            max_descriptor_set_samplers: 1,
            max_per_stage_resources: 13,
            max_compute_work_group_count: [100, 1, 1],
            max_compute_work_group_size: [64, 1, 1],
            max_compute_work_group_invocations: 64,
            max_push_constants_size: 32,
            ..Default::default()
        };
        assert_eq!(counts(4, 100, &l).unwrap(), 9);
        assert!(counts(5, 100, &l).is_err());
        assert!(counts(4, 101, &l).is_err());
        assert!(counts(0, 100, &l).is_err());
        assert!(counts(u32::MAX, 1, &l).is_err());
        l.max_descriptor_set_sampled_images = 1;
        assert!(counts(4, 100, &l).is_err());
    }

    #[test]
    fn cs665_dependencies_order_dispatch_and_reset() {
        use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
        let [before, after] = dependencies();
        assert!(before.src_access_mask.contains(A::SHADER_STORAGE_WRITE));
        assert!(
            before
                .dst_stage_mask
                .contains(S::DRAW_INDIRECT | S::COMPUTE_SHADER)
        );
        assert!(
            before
                .dst_access_mask
                .contains(A::INDIRECT_COMMAND_READ | A::SHADER_SAMPLED_READ)
        );
        assert!(
            after
                .src_access_mask
                .contains(A::INDIRECT_COMMAND_READ | A::SHADER_STORAGE_WRITE)
        );
        assert!(
            after
                .dst_stage_mask
                .contains(S::DRAW_INDIRECT | S::COMPUTE_SHADER | S::ALL_TRANSFER)
        );
        assert!(
            after
                .dst_access_mask
                .contains(A::TRANSFER_WRITE | A::INDIRECT_COMMAND_READ | A::SHADER_STORAGE_READ)
        );
    }
}
