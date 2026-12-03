use ash::{Entry, util, vk};
use std::{error::Error, fs::File, slice};

const GROUPS: u32 = 2;
const ROUNDS: usize = 2;
const WAVES: usize = GROUPS as usize * ROUNDS * 16;
const LANES: usize = 64;
const INPUT_WORDS: usize = 4 * WAVES;
const LANE_WORDS: usize = 11;
const COMPACT_BASE: usize = INPUT_WORDS + WAVES * LANES * LANE_WORDS;
const WORDS: usize = COMPACT_BASE + WAVES * LANES;
const EMPTY: u32 = 0xfeed_face;

const VECTORS: [(u64, u64); 16] = [
    (u64::MAX, 0),                     // Empty predicate.
    (0, u64::MAX),                     // Empty incoming EXEC.
    (u64::MAX, u64::MAX),              // Rank 0..63, count 64.
    (u64::MAX, 0x0000_0001_8000_0000), // Lanes 31/32 only.
    (u64::MAX, 0x8100_0001_0000_0000), // Upper only, including 63.
    (u64::MAX, 0x0000_0000_8000_0001), // Lower only, including 0.
    (0x0000_001f_ffff_ffff, u64::MAX), // Partial wave, 37 lanes.
    (0x8000_0001_8000_0001, 0xffff_ffff_ffff_fffe),
    (0x5555_5555_5555_5555, 0xaaaa_aaaa_aaaa_aaaa),
    (0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210),
    (0x1234_5678_89ab_cdef, 0xfedc_be98_7654_321a),
    (0xffff_ffff_0000_0000, 0xaaa0_aaaa_aaaa_aaaa),
    (0x0000_0000_ffff_ffff, 0x5555_5555_5555_5555),
    (u64::MAX, 0x8000_0000_0000_0000),
    (u64::MAX, 0x0000_0000_0000_0001),
    (0xa5a5_5a5a_f0f0_0f0f, 0xff00_ff00_ff00_ff00),
];

fn vector(wave: usize) -> (u64, u64) {
    // Both groups and successive calls put different patterns in each slot.
    VECTORS[(wave % 16 + 5 * (wave / 16)) % VECTORS.len()]
}

fn halves(mask: u64) -> [u32; 2] {
    [mask as u32, (mask >> 32) as u32]
}

fn fixture() -> Vec<u32> {
    let mut words = vec![EMPTY; WORDS];
    let (inputs, _) = words[..INPUT_WORDS].as_chunks_mut::<4>();
    for (wave, input) in inputs.iter_mut().enumerate() {
        let (exec, compare) = vector(wave);
        input[..2].copy_from_slice(&halves(exec));
        input[2..].copy_from_slice(&halves(compare));
    }
    words
}

fn check(words: &[u32]) -> Result<(), Box<dyn Error>> {
    for wave in 0..WAVES {
        let (exec, compare) = vector(wave);
        let live = exec & compare;
        // Enumerate the active logical lanes without repeating the shader's
        // half-mask or prefix implementation.
        let kept: Vec<_> = (0..LANES as u32)
            .filter(|&lane| live & (1u64 << lane) != 0)
            .collect();
        let [ballot_lo, ballot_hi] = halves(compare);
        let [saved_lo, saved_hi] = halves(exec);
        let [live_lo, live_hi] = halves(live);
        for lane in 0..LANES as u32 {
            let low_prefix = kept.iter().filter(|&&id| id < lane && id < 32).count() as u32;
            let high_prefix = kept.iter().filter(|&&id| id < lane && id >= 32).count() as u32;
            let expected = [
                ballot_lo,
                ballot_hi,
                saved_lo,
                saved_hi,
                live_lo,
                live_hi,
                kept.len() as u32,
                0xffff_fffdu32.wrapping_add(low_prefix),
                0xffff_fffbu32.wrapping_add(high_prefix),
                32,
                u32::from(!kept.is_empty()),
            ];
            let start = INPUT_WORDS + (wave * LANES + lane as usize) * LANE_WORDS;
            let actual = &words[start..start + LANE_WORDS];
            if actual != expected {
                return Err(
                    format!("wave {wave}, lane {lane}: {actual:x?} != {expected:x?}").into(),
                );
            }
        }
        let start = COMPACT_BASE + wave * LANES;
        let mut ordered = [EMPTY; LANES];
        ordered[..kept.len()].copy_from_slice(&kept);
        let actual = &words[start..start + LANES];
        if actual != ordered {
            return Err(format!("wave {wave}: compacted lanes {actual:x?} != {ordered:x?}").into());
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: ps5-wave-lowering-probe <probe.spv>")?;
    let code = util::read_spv(&mut File::open(path)?)?;
    unsafe { run(&code) }
}

unsafe fn run(code: &[u32]) -> Result<(), Box<dyn Error>> {
    // All handles and the mapped slice stay local to this one-shot probe.
    unsafe {
        let entry = Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = entry.create_instance(
            &vk::InstanceCreateInfo::default().application_info(&app),
            None,
        )?;
        let (physical, family, name) = instance
            .enumerate_physical_devices()?
            .into_iter()
            .find_map(|physical| {
                let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
                let mut sizes = vk::PhysicalDeviceSubgroupSizeControlProperties::default();
                let mut properties = vk::PhysicalDeviceProperties2::default()
                    .push_next(&mut subgroup)
                    .push_next(&mut sizes);
                instance.get_physical_device_properties2(physical, &mut properties);
                let properties = properties.properties;
                let mut full = vk::PhysicalDeviceSubgroupSizeControlFeatures::default();
                instance.get_physical_device_features2(
                    physical,
                    &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut full),
                );
                let required_ops =
                    vk::SubgroupFeatureFlags::BASIC | vk::SubgroupFeatureFlags::BALLOT;
                if properties.api_version < vk::API_VERSION_1_3
                    || properties.limits.max_compute_work_group_size[0] < 1024
                    || properties.limits.max_compute_work_group_invocations < 1024
                    || !subgroup
                        .supported_stages
                        .contains(vk::ShaderStageFlags::COMPUTE)
                    || !subgroup.supported_operations.contains(required_ops)
                    || !sizes
                        .required_subgroup_size_stages
                        .contains(vk::ShaderStageFlags::COMPUTE)
                    || sizes.min_subgroup_size > 32
                    || sizes.max_subgroup_size < 32
                    || sizes.max_compute_workgroup_subgroups < 32
                    || full.subgroup_size_control != vk::TRUE
                    || full.compute_full_subgroups != vk::TRUE
                {
                    return None;
                }
                let family = instance
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .position(|queue| queue.queue_flags.contains(vk::QueueFlags::COMPUTE))?;
                let name = properties
                    .device_name_as_c_str()
                    .ok()?
                    .to_string_lossy()
                    .into_owned();
                Some((physical, family as u32, name))
            })
            .ok_or("no Vulkan 1.3 compute device with full Wave32 and a 1024-thread group")?;

        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let mut full = vk::PhysicalDeviceSubgroupSizeControlFeatures::default()
            .subgroup_size_control(true)
            .compute_full_subgroups(true);
        let device = instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .push_next(&mut full),
            None,
        )?;
        let queue = device.get_device_queue(family, 0);

        let size = (WORDS * size_of::<u32>()) as u64;
        let buffer = device.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(size)
                .usage(vk::BufferUsageFlags::STORAGE_BUFFER),
            None,
        )?;
        let requirements = device.get_buffer_memory_requirements(buffer);
        let memory_properties = instance.get_physical_device_memory_properties(physical);
        let flags = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let memory_type = (0..memory_properties.memory_type_count)
            .find(|&index| {
                requirements.memory_type_bits & (1 << index) != 0
                    && memory_properties.memory_types[index as usize]
                        .property_flags
                        .contains(flags)
            })
            .ok_or("probe needs coherent host-visible storage")?;
        let memory = device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(memory_type),
            None,
        )?;
        device.bind_buffer_memory(buffer, memory, 0)?;
        let ptr = device
            .map_memory(memory, 0, size, vk::MemoryMapFlags::empty())?
            .cast::<u32>();
        let input = fixture();
        ptr.copy_from_nonoverlapping(input.as_ptr(), WORDS);

        let bindings = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_count(1)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)];
        let set_layout = device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
            None,
        )?;
        let set_layouts = [set_layout];
        let sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)];
        let pool = device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )?;
        let set = device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&set_layouts),
        )?[0];
        let buffer_info = [vk::DescriptorBufferInfo::default()
            .buffer(buffer)
            .range(size)];
        let update = vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&buffer_info);
        device.update_descriptor_sets(&[update], &[]);

        let layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts),
            None,
        )?;
        let module =
            device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)?;
        let mut width = vk::PipelineShaderStageRequiredSubgroupSizeCreateInfo::default()
            .required_subgroup_size(32);
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .flags(vk::PipelineShaderStageCreateFlags::REQUIRE_FULL_SUBGROUPS)
            .module(module)
            .name(c"main")
            .push_next(&mut width);
        let pipeline = device
            .create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .layout(layout)
                    .stage(stage)],
                None,
            )
            .map_err(|(_, error)| error)?[0];

        let commands = device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?;
        let command = device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(commands)
                .command_buffer_count(1),
        )?[0];
        device.begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())?;
        device.cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, pipeline);
        device.cmd_bind_descriptor_sets(
            command,
            vk::PipelineBindPoint::COMPUTE,
            layout,
            0,
            &[set],
            &[],
        );
        device.cmd_dispatch(command, GROUPS, 1, 1);
        let readback = vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(vk::AccessFlags::HOST_READ);
        device.cmd_pipeline_barrier(
            command,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::HOST,
            vk::DependencyFlags::empty(),
            &[readback],
            &[],
            &[],
        );
        device.end_command_buffer(command)?;
        let fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
        device.queue_submit(
            queue,
            &[vk::SubmitInfo::default().command_buffers(&[command])],
            fence,
        )?;
        device.wait_for_fences(&[fence], true, u64::MAX)?;

        let result = check(slice::from_raw_parts(ptr, WORDS));
        device.destroy_fence(fence, None);
        device.destroy_command_pool(commands, None);
        device.destroy_pipeline(pipeline, None);
        device.destroy_shader_module(module, None);
        device.destroy_pipeline_layout(layout, None);
        device.destroy_descriptor_pool(pool, None);
        device.destroy_descriptor_set_layout(set_layout, None);
        device.unmap_memory(memory);
        device.destroy_buffer(buffer, None);
        device.free_memory(memory, None);
        device.destroy_device(None);
        instance.destroy_instance(None);
        result?;
        println!(
            "{name}: checked {} lane records and {} ordered compactions across {GROUPS} groups and {ROUNDS} rounds",
            WAVES * LANES,
            WAVES
        );
        Ok(())
    }
}
