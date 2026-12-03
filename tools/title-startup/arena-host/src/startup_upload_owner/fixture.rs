use super::*;
use crate::stream_upload::{UploadError, UploadLimits, UploadQueue};

#[test]
fn pr4_gpu_large_buffer_pitched_image_and_staging_reuse() {
    unsafe { gpu_test() }.unwrap();
}

unsafe fn gpu_test() -> Result<()> {
    // The test owns its device and queue. Readback is fixture-only.
    unsafe {
        let entry = ash::Entry::load()?;
        let instance = entry.create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3)),
            None,
        )?;
        let physical = instance
            .enumerate_physical_devices()?
            .into_iter()
            .find(|p| {
                let properties = instance.get_physical_device_properties(*p);
                std::ffi::CStr::from_ptr(properties.device_name.as_ptr())
                    .to_string_lossy()
                    .contains("RTX 5080")
            })
            .context("RTX 5080 not found")?;
        let family = instance
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .context("graphics family")? as u32;
        let q = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&q)
                .push_next(
                    &mut vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true),
                )
                .push_next(
                    &mut vk::PhysicalDeviceVulkan13Features::default().synchronization2(true),
                ),
            None,
        )?;
        let queue = device.get_device_queue(family, 0);
        let memory = instance.get_physical_device_memory_properties(physical);
        let allocate = |req: vk::MemoryRequirements, flags| -> Result<_> {
            let index = (0..memory.memory_type_count)
                .find(|i| {
                    (req.memory_type_bits >> i) & 1 != 0
                        && memory.memory_types[*i as usize]
                            .property_flags
                            .contains(flags)
                })
                .context("fixture memory type")?;
            Ok(device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )?)
        };
        let make_buffer = |size, usage, flags| -> Result<_> {
            let buffer = device.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(usage),
                None,
            )?;
            let mem = allocate(device.get_buffer_memory_requirements(buffer), flags)?;
            device.bind_buffer_memory(buffer, mem, 0)?;
            Ok((buffer, mem))
        };
        const BIG: usize = 2 * 1024 * 1024 + 128;
        let atom = instance
            .get_physical_device_properties(physical)
            .limits
            .non_coherent_atom_size;
        let budget = (BIG as u64).next_multiple_of(atom) + 32u64.next_multiple_of(atom);
        let uploads = UploadQueue::new(
            &instance,
            physical,
            &device,
            queue,
            family,
            UploadLimits {
                bytes: budget,
                leases: 2,
                batches: 1,
                copies_per_batch: 2,
            },
        )?;
        let arena = uploads.arena();
        let (buffer, buffer_mem) = make_buffer(
            (BIG + 64) as u64,
            vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;
        let (sink, sink_mem) = make_buffer(
            (BIG + 32) as u64,
            vk::BufferUsageFlags::TRANSFER_DST,
            vk::MemoryPropertyFlags::HOST_COHERENT | vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        let extent = vk::Extent3D {
            width: 4,
            height: 2,
            depth: 1,
        };
        let format = vk::Format::R8G8B8A8_UNORM;
        let usage = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
        let img = device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(extent)
                .array_layers(1)
                .mip_levels(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(usage),
            None,
        )?;
        let img_mem = allocate(
            device.get_image_memory_requirements(img),
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;
        device.bind_image_memory(img, img_mem, 0)?;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1)
            .level_count(1);
        let image_binding = NativeBinding::Image {
            image: img,
            view: vk::ImageView::null(),
            role: chokes::ImageRole::Sampled,
            owner: "PR4 fixture",
            format,
            extent,
            usage,
            range,
            clear: None,
            lease: Arc::new(()),
        };
        let image_dest = Destination::Image {
            binding: image_binding.clone(),
            texel_bytes: 4,
        };
        let buffer_dest = Destination::Buffer {
            binding: NativeBinding::Buffer {
                owner: "PR4 fixture",
                buffer,
                offset: 32,
                range: (BIG + 32) as u64,
                shader_offset: 0,
                format: None,
                lease: Arc::new(()),
            },
            before: AccessScope::NONE,
            after: AccessScope {
                stages: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_READ,
            },
        };
        let pool = device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?;
        let cmd = device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .command_buffer_count(1),
        )?[0];
        device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;
        let mut retained = Vec::new();
        let mut retain = |lease| {
            retained.push(lease);
            Ok(())
        };
        let mut rec = Recording {
            device: &device,
            command: cmd,
            frame: 1,
            dynamic_rendering: true,
            retain: &mut retain,
        };
        let bytes: Vec<u8> = (0..BIG).map(|i| ((i * 11) ^ (i >> 7)) as u8).collect();
        let texture_data: [u8; 40] = std::array::from_fn(|i| (i * 7) as u8);
        let mut obj = [0u64; 8];
        let user = obj.as_ptr() as usize;
        let key = Key {
            image: 1,
            object: user,
            generation: 1,
        };
        register(key, buffer_dest.clone())?;
        assert!(register(key, buffer_dest.clone()).is_err());
        assert!(!retire(Key {
            generation: 2,
            ..key
        })?);
        assert!(retire(key)?);
        let mut dst = [0u64; 8];
        dst[2] = 4;
        let src = [1u64, bytes.as_ptr() as u64, BIG as u64, 0];
        let (rows, copy, align) = decode(
            user,
            dst.as_ptr() as usize,
            src.as_ptr() as usize,
            &buffer_dest,
        )?;
        let first = Arc::new(rows.stage(&arena, align)?);
        let (_, first_start) = first.flush_for_recording(&device)?;
        record(&mut rec, 1, &buffer_dest, &copy, first)?;
        device.cmd_copy_buffer(
            cmd,
            buffer,
            sink,
            &[vk::BufferCopy::default().src_offset(36).size(BIG as u64)],
        );
        // Destination CPU record (stride/class/box) and pitched source.
        obj[1] = 4u64 << 32;
        obj[2] = 0x980;
        dst[5] = 4u64 << 32;
        dst[6] = 2 | (1u64 << 32);
        let src = [1u64, texture_data.as_ptr() as u64, 0, 24];
        let (rows, copy, align) = decode(
            user,
            dst.as_ptr() as usize,
            src.as_ptr() as usize,
            &image_dest,
        )?;
        record(
            &mut rec,
            1,
            &image_dest,
            &copy,
            Arc::new(rows.stage(&arena, align)?),
        )?;
        chokes::use_image(&mut rec, 1, &image_binding, ImageUse::TransferSrc)?;
        device.cmd_copy_image_to_buffer(
            cmd,
            img,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            sink,
            &[vk::BufferImageCopy::default()
                .buffer_offset(BIG as u64)
                .image_extent(extent)
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .layer_count(1)
                        .aspect_mask(vk::ImageAspectFlags::COLOR),
                )],
        );
        let host = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&host));
        device.end_command_buffer(cmd)?;
        let mut timeline_type =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        let timeline = device.create_semaphore(
            &vk::SemaphoreCreateInfo::default().push_next(&mut timeline_type),
            None,
        )?;
        let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
        let signals = [vk::SemaphoreSubmitInfo::default()
            .semaphore(timeline)
            .value(1)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        device.queue_submit2(
            queue,
            &[vk::SubmitInfo2::default()
                .command_buffer_infos(&commands)
                .signal_semaphore_infos(&signals)],
            vk::Fence::null(),
        )?;
        assert!(matches!(
            arena.reserve(1, 4),
            Err(UploadError::Backpressure)
        ));
        device.wait_semaphores(
            &vk::SemaphoreWaitInfo::default()
                .semaphores(&[timeline])
                .values(&[1]),
            u64::MAX,
        )?;
        // Fixture receipt substitutes a timeline for title FrameCommands' fence.
        retained.clear();
        let reused = arena.reserve(BIG, 4)?.fill(&bytes)?;
        assert_eq!(reused.flush_for_recording(&device)?.1, first_start);
        drop(reused);
        let mapped =
            device.map_memory(sink_mem, 0, (BIG + 32) as u64, vk::MemoryMapFlags::empty())?;
        let got = std::slice::from_raw_parts(mapped.cast::<u8>(), BIG + 32);
        assert!(got[..BIG] == bytes, "large upload differs");
        assert_eq!(&got[BIG..BIG + 16], &texture_data[..16]);
        assert_eq!(&got[BIG + 16..], &texture_data[24..]);
        eprintln!(
            "PR4 RTX 5080: {BIG} buffer bytes, 32 pitched-image bytes and staging offset {first_start} reuse verified (atom {atom})"
        );
        device.unmap_memory(sink_mem);
        chokes::forget_vk_image(1, img)?;
        device.destroy_semaphore(timeline, None);
        device.destroy_command_pool(pool, None);
        device.destroy_image(img, None);
        device.free_memory(img_mem, None);
        device.destroy_buffer(sink, None);
        device.free_memory(sink_mem, None);
        device.destroy_buffer(buffer, None);
        device.free_memory(buffer_mem, None);
        drop(arena);
        drop(uploads);
        device.destroy_device(None);
        instance.destroy_instance(None);
    }
    Ok(())
}
