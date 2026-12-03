use super::ExtRegion;
use anyhow::{Context, Result, ensure};
use ash::vk;

const TILES_PER_DISPATCH: usize = 5;
const WORDS_PER_TILE: usize = 6;
const PUSH_BYTES: u32 = (TILES_PER_DISPATCH * WORDS_PER_TILE * size_of::<u32>()) as u32;
const WORKGROUP_LANES: u32 = 32;
const WORKGROUP_SHARED_BYTES: u32 = 2_048;
const WORD_BYTES: u64 = size_of::<u32>() as u64;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ComputeFeatures;

impl ComputeFeatures {
    pub(crate) fn apply(
        self,
        core: &mut vk::PhysicalDeviceFeatures,
        vulkan12: &mut vk::PhysicalDeviceVulkan12Features<'_>,
    ) {
        core.shader_int64 = vk::TRUE;
        vulkan12.storage_buffer8_bit_access = vk::TRUE;
    }

    pub(super) fn supported(
        core: vk::PhysicalDeviceFeatures,
        vulkan12: &vk::PhysicalDeviceVulkan12Features<'_>,
        limits: vk::PhysicalDeviceLimits,
        queue: vk::QueueFlags,
    ) -> bool {
        queue.contains(vk::QueueFlags::COMPUTE)
            && core.shader_int64 != 0
            && vulkan12.storage_buffer8_bit_access != 0
            && limits.max_push_constants_size >= PUSH_BYTES
            && limits.max_compute_work_group_invocations >= WORKGROUP_LANES
            && limits.max_compute_work_group_size[0] >= WORKGROUP_LANES
            && limits.max_compute_work_group_count[0] >= TILES_PER_DISPATCH as u32
            && limits.max_compute_shared_memory_size >= WORKGROUP_SHARED_BYTES
    }
}

pub(super) struct ComputeDecoder {
    device: ash::Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
}

impl ComputeDecoder {
    pub(super) unsafe fn new(device: &ash::Device) -> Result<Self> {
        let code = ash::util::read_spv(&mut std::io::Cursor::new(include_bytes!(
            "shader/gdeflate.spv"
        )))
        .context("load GDeflate compute SPIR-V")?;
        let range = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(PUSH_BYTES)];
        let layout = unsafe {
            device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&range),
                None,
            )
        }
        .context("create GDeflate pipeline layout")?;
        match unsafe { Self::create_pipeline(device, layout, &code) } {
            Ok(pipeline) => Ok(Self {
                device: device.clone(),
                pipeline,
                layout,
            }),
            Err(error) => {
                unsafe { device.destroy_pipeline_layout(layout, None) };
                Err(error)
            }
        }
    }

    unsafe fn create_pipeline(
        device: &ash::Device,
        layout: vk::PipelineLayout,
        code: &[u32],
    ) -> Result<vk::Pipeline> {
        let shader = unsafe {
            device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)
        }
        .context("create GDeflate shader module")?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(shader)
            .name(c"main");
        let result = unsafe {
            device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(layout)],
                None,
            )
        };
        unsafe { device.destroy_shader_module(shader, None) };
        match result {
            Ok(pipelines) => Ok(pipelines[0]),
            Err((pipelines, error)) => {
                for pipeline in pipelines {
                    if pipeline != vk::Pipeline::null() {
                        unsafe { device.destroy_pipeline(pipeline, None) };
                    }
                }
                Err(error).context("create GDeflate compute pipeline")
            }
        }
    }

    pub(super) fn validate(regions: &[ExtRegion]) -> Result<()> {
        for region in regions {
            ensure!(
                region.compressed_size >= u64::from(WORKGROUP_LANES) * WORD_BYTES
                    && region.compressed_size.is_multiple_of(WORD_BYTES)
                    && u32::try_from(region.compressed_size).is_ok(),
                "compute GDeflate requires a 32-bit-length stream of whole words with one initial word per lane"
            );
        }
        Ok(())
    }

    /// Validate every region before recording any commands. The draw/dispatch
    /// owner restores compute pipeline bindings before its next compute use.
    pub(super) unsafe fn record(&self, command: vk::CommandBuffer, regions: &[ExtRegion]) {
        unsafe {
            self.device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, self.pipeline);
        }
        for chunk in regions.chunks(TILES_PER_DISPATCH) {
            let mut push = [0; PUSH_BYTES as usize];
            for (record, region) in push
                .chunks_exact_mut(WORDS_PER_TILE * size_of::<u32>())
                .zip(chunk)
            {
                record[..8].copy_from_slice(&region.src_address.to_le_bytes());
                record[8..16].copy_from_slice(&region.dst_address.to_le_bytes());
                record[16..20].copy_from_slice(&(region.compressed_size as u32).to_le_bytes());
                record[20..24].copy_from_slice(&(region.decompressed_size as u32).to_le_bytes());
            }
            unsafe {
                self.device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    &push,
                );
                self.device.cmd_dispatch(command, chunk.len() as u32, 1, 1);
            }
        }
    }
}

impl Drop for ComputeDecoder {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}
