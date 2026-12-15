//! Offscreen CS2703 and CS518 replacement readback. Exercise the production
//! transfers and their offsets independently of the downstream consumers.
use super::{records, update};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use sv_vkcore::{vk_buffers::OwnedBuffer, vk_memory};

struct Fixture {
    device: Device,
    pool: vk::CommandPool,
    fence: vk::Fence,
    buffer: Option<OwnedBuffer>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // A failed fence wait can leave commands in flight.
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
            drop(self.buffer.take());
            vk_memory::retire_device(&self.device);
            self.device.destroy_device(None);
        }
    }
}

#[test]
fn tile_reset_gpu_replaces_stale_indirect_records() -> Result<()> {
    let entry = unsafe { ash::Entry::load()? };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let instance = unsafe {
        entry.create_instance(
            &vk::InstanceCreateInfo::default().application_info(&app),
            None,
        )?
    };
    let result = run(&instance);
    unsafe { instance.destroy_instance(None) };
    result
}

fn run(instance: &Instance) -> Result<()> {
    let (physical, family) = unsafe { instance.enumerate_physical_devices()? }
        .into_iter()
        .find_map(|p| unsafe {
            let props = instance.get_physical_device_properties(p);
            if props.api_version < vk::API_VERSION_1_3
                || !matches!(
                    props.device_type,
                    vk::PhysicalDeviceType::DISCRETE_GPU | vk::PhysicalDeviceType::INTEGRATED_GPU
                )
            {
                return None;
            }
            let mut features = vk::PhysicalDeviceVulkan13Features::default();
            instance.get_physical_device_features2(
                p,
                &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut features),
            );
            if features.synchronization2 != vk::TRUE {
                return None;
            }
            instance
                .get_physical_device_queue_family_properties(p)
                .iter()
                .position(|f| {
                    f.queue_count != 0
                        && f.queue_flags
                            .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                })
                .map(|i| (p, i as u32))
        })
        .context("tile reset needs a Vulkan 1.3 GPU with synchronization2")?;
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(family)
        .queue_priorities(&[1.0])];
    let mut features = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
    let create = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .push_next(&mut features);
    let mut fixture = Fixture {
        device: unsafe { instance.create_device(physical, &create, None)? },
        pool: vk::CommandPool::null(),
        fence: vk::Fence::null(),
        buffer: None,
    };
    let device = &fixture.device;
    let props = unsafe { instance.get_physical_device_properties(physical) };
    vk_memory::register_device(device, &props.limits, vk::API_VERSION_1_3);
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let queue = unsafe { device.get_device_queue(family, 0) };
    fixture.pool = unsafe {
        device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?
    };
    fixture.fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None)? };
    let commands = unsafe {
        device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(fixture.pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1),
        )?
    };
    let command = commands[0];
    const SIZE: usize = 1920 + 512;
    let buffer = fixture.buffer.insert(unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            SIZE as u64,
            vk::BufferUsageFlags::TRANSFER_DST
                | vk::BufferUsageFlags::INDIRECT_BUFFER
                | vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?
    });
    let handle = buffer.handle();
    let submit = |record: &dyn Fn()| -> Result<()> {
        // Cover the guards as well, so stray transfer writes are visible.
        let readback = [vk::BufferMemoryBarrier2::default()
            .buffer(handle)
            .size(SIZE as u64)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        // SAFETY: queue, pool, buffer and fence are private to this test.
        // Each command completes before the next host write or pool reset.
        unsafe {
            device.reset_command_pool(fixture.pool, vk::CommandPoolResetFlags::empty())?;
            device.reset_fences(&[fixture.fence])?;
            device.begin_command_buffer(
                command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            record();
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&readback),
            );
            device.end_command_buffer(command)?;
            device.queue_submit(
                queue,
                &[vk::SubmitInfo::default().command_buffers(&commands)],
                fixture.fence,
            )?;
            device.wait_for_fences(&[fixture.fence], true, 30_000_000_000)?;
        }
        Ok(())
    };
    // Both sides of the descriptor window must survive. Change the offset
    // and poison all four words before each submission on the same allocation.
    // VS6348 consumes six vertices per native tile in both source modes.
    let vertices = 1440u32;
    for (triangle, offset, poison) in [(true, 256usize, 0xa5), (false, 128, 0x5a)] {
        let binding = vk::DescriptorBufferInfo::default()
            .buffer(buffer.handle())
            .offset(offset as u64)
            .range(1920);
        let bytes = records([20, 12], triangle)?;
        let mut expected = [poison; SIZE];
        unsafe { buffer.write_full(&expected)? };
        for record in expected[offset..offset + 1920].chunks_exact_mut(16) {
            record[..4].copy_from_slice(&vertices.to_le_bytes());
            record[4..].fill(0);
        }
        submit(&|| unsafe { update(device, command, binding, &bytes) })?;
        ensure!(
            unsafe { buffer.readback_matches(&expected)? },
            "tile reset contents or sentinels differ at offset {offset} for {vertices} vertices (source triangle={triangle})"
        );
    }

    // CS518 at 0630506E writes only three words in each 32-byte record.
    const OFFSET: usize = 256;
    let binding = vk::DescriptorBufferInfo::default()
        .buffer(buffer.handle())
        .offset(OFFSET as u64)
        .range(64);
    let mut expected = [0xcd; SIZE];
    unsafe { buffer.write_full(&expected)? };
    for start in [OFFSET, OFFSET + 32] {
        for (i, word) in [0u32, 1, 1].into_iter().enumerate() {
            let at = start + i * 4;
            expected[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
    submit(&|| unsafe { super::super::tile_diffuse::update(device, command, binding) })?;
    ensure!(
        unsafe { buffer.readback_matches(&expected)? },
        "CS518 diffuse reset changed the wrong words or overwrote the guards"
    );
    Ok(())
}
