// Included in the x64 fixture crate by test_ps5_bindblock.py.
use startup_bindblock::{BindBlock, BindKey, BufferBind, ComputeLayout};

struct BindFixtureRoot {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    shader: vk::ShaderModule,
    set: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl Drop for BindFixtureRoot {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set, None);
            self.device.destroy_shader_module(self.shader, None);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_bindblock_run(value: *mut u32) -> u32 {
    let run = || -> Result<()> {
        let guard = GPU.lock().unwrap();
        let gpu = guard.as_ref().context("missing device")?;
        let device = &gpu.device;
        let bits = std::fs::read(
            std::env::var_os("SKYLINEVICE_BIND_FIXTURE_SPV").context("SPIR-V path")?,
        )?;
        let words = ash::util::read_spv(&mut std::io::Cursor::new(bits))?;
        let mut root = BindFixtureRoot {
            device: device.clone(),
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            shader: vk::ShaderModule::null(),
            set: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        let limits = unsafe { gpu.instance.get_physical_device_properties(gpu.physical) }.limits;
        let alignment = limits.min_storage_buffer_offset_alignment.max(4);
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let ty = vk::DescriptorType::STORAGE_BUFFER;
        let size = alignment + 4;
        unsafe {
            root.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let req = device.get_buffer_memory_requirements(root.buffer);
            let cpu =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let mem_type = memory_type(gpu, req.memory_type_bits, cpu)?;
            root.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(mem_type),
                None,
            )?;
            device.bind_buffer_memory(root.buffer, root.memory, 0)?;
            let ptr = device.map_memory(root.memory, 0, size, vk::MemoryMapFlags::empty())?;
            std::ptr::write_bytes(ptr.cast::<u8>(), 0, size as usize);
            device.unmap_memory(root.memory);
            let binding = [vk::DescriptorSetLayoutBinding::default()
                .binding(3)
                .descriptor_type(ty)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)];
            root.set = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding),
                None,
            )?;
            let push = [vk::PushConstantRange::default()
                .size(4)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)];
            root.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[root.set])
                    .push_constant_ranges(&push),
                None,
            )?;
            root.shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .name(c"main")
                .module(root.shader);
            root.pipeline = device
                .create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default()
                        .stage(stage)
                        .layout(root.layout)],
                    None,
                )
                .map_err(|(ps, e)| {
                    for p in ps {
                        device.destroy_pipeline(p, None);
                    }
                    e
                })?[0];
        }
        let root = Arc::new(root);
        let family = unsafe {
            gpu.instance
                .get_physical_device_queue_family_properties(gpu.physical)
        }
        .iter()
        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
        .context("graphics queue")?;
        let mut frames = unsafe { FrameCommands::new(device, gpu.queue, family as u32)? };
        let active = frames.begin(0)?.context("fixture begin")?;
        let key = BindKey {
            image: 0x1234,
            context: 0x3456,
            pass: 0x7890,
            generation: active.key(),
        };
        let desc = || ComputeLayout {
            pipeline: root.pipeline,
            layout: root.layout,
            set_zero: root.set,
            bindings: &[(3, vk::DescriptorType::STORAGE_BUFFER)],
            push_size: 4,
            lease: root.clone(),
        };
        let bind = BufferBind {
            binding: 3,
            ty,
            usage,
            buffer: root.buffer,
            allocation: size,
            offset: alignment,
            size: 4,
            lease: root.clone(),
        };
        let push = 0x7654cafeu32.to_le_bytes();
        let bad = BufferBind {
            offset: size,
            ..bind.clone()
        };
        unsafe {
            assert!(BindBlock::build(device, &limits, key, desc(), &[bad], &push).is_err());
            assert!(
                BindBlock::build(device, &limits, key, desc(), &[bind.clone()], &push[..3])
                    .is_err()
            );
            let block = BindBlock::build(device, &limits, key, desc(), &[bind], &push)?;
            assert!(
                block
                    .dispatch(device, &mut frames, BindKey { pass: 5, ..key }, [1, 1, 1])
                    .is_err()
            );
            assert!(
                block
                    .dispatch(device, &mut frames, key, [u32::MAX, 1, 1])
                    .is_err()
            );
            block.dispatch(device, &mut frames, key, [1, 1, 1])?;
            // No BindBlock reference gets to keep its descriptor pool alive
            // past this point; only the primary slot owns the GPU use.
            drop(block);
            let barrier = vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ);
            device.cmd_pipeline_barrier2(
                active.command_buffer(),
                &vk::DependencyInfo::default().memory_barriers(&[barrier]),
            );
            let submitted = frames.submit(active.key(), vk::SubmitInfo::default())?;
            anyhow::ensure!(frames.wait_complete(submitted, u64::MAX)?, "fence");
            let ptr = device
                .map_memory(root.memory, 0, size, vk::MemoryMapFlags::empty())?
                .cast::<u8>();
            assert_eq!(ptr.cast::<u32>().read(), 0);
            value.write(ptr.add(alignment as usize).cast::<u32>().read());
            device.unmap_memory(root.memory);
        }
        Ok(())
    };
    run().map_or_else(
        |e| {
            eprintln!("bind-block fixture: {e:#}");
            1
        },
        |_| 0,
    )
}
