//! Forward model cull (0131ACFC). CS656 atomically appends queue entries at
//! PC1078/1088. Both the draw count and the list stay on the GPU.
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex, Weak};
use sv_shader::Lowered;

const STAGE: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const TEXEL: vk::DescriptorType = vk::DescriptorType::STORAGE_TEXEL_BUFFER;
const IMAGE: vk::DescriptorType = vk::DescriptorType::SAMPLED_IMAGE;
const SAMPLER: vk::DescriptorType = vk::DescriptorType::SAMPLER;
const TYPES: [vk::DescriptorType; 8] = [
    STORAGE, STORAGE, STORAGE, IMAGE, STORAGE, TEXEL, SAMPLER, STORAGE,
];
const STATIC_SAMPLER: [u32; 4] = [438, 16773120, 173015040, 0];
// s4 is the argument row stride in bytes. s5 selects the private group
// records at array element zero. The final field is the b5 texel stride.
const PUSH: [u32; 7] = [0, 0, 0, 0, 32, 0, 4];

struct Pipeline {
    device: Device,
    spirv: Box<[u32]>,
    sampler: vk::Sampler,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    handle: vk::Pipeline,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // SAFETY: unsubmitted construction failure or final frame retirement.
        unsafe {
            self.device.destroy_pipeline(self.handle, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_sampler(self.sampler, None);
        }
    }
}

impl Pipeline {
    fn acquire(device: &Device, shader: &Lowered) -> Result<Arc<Self>> {
        // Only active frame leases own Vulkan handles. A static cache must
        // never outlive a renderer and later resurrect its device objects.
        static CACHE: Mutex<Vec<Weak<Pipeline>>> = Mutex::new(Vec::new());
        let mut cache = CACHE.lock().ok().context("CS656 pipeline cache poisoned")?;
        cache.retain(|p| p.strong_count() != 0);
        if let Some(p) = cache.iter().filter_map(Weak::upgrade).find(|p| {
            p.device.handle() == device.handle() && p.spirv.as_ref() == shader.spirv.as_slice()
        }) {
            return Ok(p);
        }
        let mut pipeline = Self {
            device: device.clone(),
            spirv: shader.spirv.as_slice().into(),
            sampler: crate::startup_sv_pixel_binding::binder::static_sampler(
                device,
                STATIC_SAMPLER,
            )?,
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            handle: vk::Pipeline::null(),
        };
        let bindings = std::array::from_fn::<_, 8, _>(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_type(TYPES[i])
                .descriptor_count(if i == 1 { 2 } else { 1 })
                .stage_flags(STAGE)
        });
        let ranges = [vk::PushConstantRange::default()
            .stage_flags(STAGE)
            .size(std::mem::size_of_val(&PUSH) as u32)];
        // SAFETY: the caller checked the reflected CS656 contract. Each
        // handle belongs to this device and Drop covers partial construction.
        unsafe {
            pipeline.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            pipeline.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[pipeline.set_layout])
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
                .layout(pipeline.layout)
                .stage(stage);
            let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None);
            device.destroy_shader_module(module, None);
            pipeline.handle = match result {
                Ok(pipelines) => pipelines[0],
                Err((partial, error)) => {
                    for handle in partial {
                        device.destroy_pipeline(handle, None);
                    }
                    return Err(error).context("create CS656 pipeline");
                }
            };
        }
        let pipeline = Arc::new(pipeline);
        cache.push(Arc::downgrade(&pipeline));
        Ok(pipeline)
    }
}

struct Dispatch {
    pipeline: Arc<Pipeline>,
    pool: vk::DescriptorPool,
    view: vk::BufferView,
}

impl Drop for Dispatch {
    fn drop(&mut self) {
        // SAFETY: this set and view belong exclusively to this dispatch.
        unsafe {
            let device = &self.pipeline.device;
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_buffer_view(self.view, None);
        }
    }
}

fn dependencies() -> [vk::MemoryBarrier2<'static>; 2] {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    [
        vk::MemoryBarrier2::default()
            .src_stage_mask(S::ALL_TRANSFER | S::COMPUTE_SHADER | S::HOST)
            .src_access_mask(A::TRANSFER_WRITE | A::SHADER_STORAGE_WRITE | A::HOST_WRITE)
            .dst_stage_mask(S::COMPUTE_SHADER)
            .dst_access_mask(
                A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE | A::SHADER_SAMPLED_READ,
            ),
        vk::MemoryBarrier2::default()
            .src_stage_mask(S::COMPUTE_SHADER)
            .src_access_mask(A::SHADER_STORAGE_WRITE)
            .dst_stage_mask(S::DRAW_INDIRECT | S::MESH_SHADER_EXT)
            .dst_access_mask(A::INDIRECT_COMMAND_READ | A::SHADER_SAMPLED_READ),
    ]
}

/// Caller retains the buffer and depth leases, validates all ranges and
/// prepares sampled depth before entering this non-rendering command scope.
pub(super) fn record(
    rec: &mut Recording<'_>,
    shader: &Lowered,
    buffers: [vk::DescriptorBufferInfo; 6],
    output: vk::Buffer,
    output_bytes: u64,
    depth: vk::ImageView,
    groups: u32,
) -> Result<()> {
    let device = rec.device;
    let cmd = rec.command;
    ensure!(
        rec.key.is_some() && cmd != vk::CommandBuffer::null(),
        "missing CS656 recording"
    );
    ensure!(
        output != vk::Buffer::null()
            && output_bytes != 0
            && output_bytes % 4 == 0
            && depth != vk::ImageView::null(),
        "invalid CS656 queue or depth"
    );
    let pipeline = Pipeline::acquire(device, shader)?;
    let mut dispatch = Dispatch {
        pipeline: pipeline.clone(),
        pool: vk::DescriptorPool::null(),
        view: vk::BufferView::null(),
    };
    let sizes = [(STORAGE, 6), (IMAGE, 1), (TEXEL, 1), (SAMPLER, 1)].map(|(ty, count)| {
        vk::DescriptorPoolSize::default()
            .ty(ty)
            .descriptor_count(count)
    });
    // SAFETY: fresh descriptor set for this draw. The frame retains the
    // resources, descriptor pool, queue view and pipeline before command use.
    unsafe {
        dispatch.view = device.create_buffer_view(
            &vk::BufferViewCreateInfo::default()
                .buffer(output)
                .range(output_bytes)
                .format(vk::Format::R32_UINT),
            None,
        )?;
        dispatch.pool = device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )?;
        let set = device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(dispatch.pool)
                .set_layouts(&[pipeline.set_layout]),
        )?[0];
        let sampled = [vk::DescriptorImageInfo::default()
            .image_view(depth)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let samplers = [vk::DescriptorImageInfo::default().sampler(pipeline.sampler)];
        let write = |i: usize| {
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i as u32)
                .descriptor_type(TYPES[i])
        };
        device.update_descriptor_sets(
            &[
                write(0).buffer_info(&buffers[0..1]),
                write(1).buffer_info(&buffers[1..3]),
                write(2).buffer_info(&buffers[3..4]),
                write(3).image_info(&sampled),
                write(4).buffer_info(&buffers[4..5]),
                write(5).texel_buffer_view(&[dispatch.view]),
                write(6).image_info(&samplers),
                write(7).buffer_info(&buffers[5..6]),
            ],
            &[],
        );
        (rec.retain)(Arc::new(dispatch))?;
        let [before, after] = dependencies();
        let point = vk::PipelineBindPoint::COMPUTE;
        device.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().memory_barriers(&[before]),
        );
        device.cmd_bind_pipeline(cmd, point, pipeline.handle);
        device.cmd_bind_descriptor_sets(cmd, point, pipeline.layout, 0, &[set], &[]);
        let words = PUSH.map(u32::to_le_bytes);
        device.cmd_push_constants(cmd, pipeline.layout, STAGE, 0, words.as_flattened());
        device.cmd_dispatch(cmd, groups, 1, 1);
        device.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().memory_barriers(&[after]),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs656_private_group_array_and_word_stride() {
        let bytes = PUSH.map(u32::to_le_bytes);
        assert_eq!(bytes.as_flattened().len(), 28);
        assert_eq!(PUSH[..4], [0; 4]);
        assert_eq!(PUSH[4..], [32, 0, 4]);
    }

    #[test]
    fn cs656_orders_inputs_and_both_graphics_consumers() {
        use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
        let [before, after] = dependencies();
        assert!(
            before
                .src_stage_mask
                .contains(S::ALL_TRANSFER | S::HOST | S::COMPUTE_SHADER)
        );
        assert!(
            before
                .src_access_mask
                .contains(A::TRANSFER_WRITE | A::HOST_WRITE | A::SHADER_STORAGE_WRITE)
        );
        assert_eq!(before.dst_stage_mask, S::COMPUTE_SHADER);
        assert!(
            before
                .dst_access_mask
                .contains(A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE)
        );
        assert_eq!(after.src_stage_mask, S::COMPUTE_SHADER);
        assert_eq!(after.src_access_mask, A::SHADER_STORAGE_WRITE);
        assert!(
            after
                .dst_stage_mask
                .contains(S::DRAW_INDIRECT | S::MESH_SHADER_EXT)
        );
        assert!(
            after
                .dst_access_mask
                .contains(A::INDIRECT_COMMAND_READ | A::SHADER_SAMPLED_READ)
        );
    }
}
