use super::*;
use gdeflate_sys as ffi;

struct TestBuffer<'a> {
    device: &'a ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    range: DecodeBuffer,
}

impl Drop for TestBuffer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn test_buffer<'a>(
    device: &'a ash::Device,
    memory_types: &[vk::MemoryType],
    size: u64,
    usage: vk::BufferUsageFlags,
    required: vk::MemoryPropertyFlags,
    plan: Option<DevicePlan>,
) -> TestBuffer<'a> {
    unsafe {
        let mut info = vk::BufferCreateInfo::default().size(size).usage(usage);
        let mut usage2 = plan.and_then(|plan| plan.buffer_usage2(usage));
        if let Some(usage2) = &mut usage2 {
            info = info.push_next(usage2);
        }
        let buffer = device.create_buffer(&info, None).unwrap();
        let requirements = device.get_buffer_memory_requirements(buffer);
        let index = memory_types
            .iter()
            .enumerate()
            .position(|(index, ty)| {
                requirements.memory_type_bits & (1 << index) != 0
                    && ty.property_flags.contains(required)
            })
            .expect("required GPU test memory type");
        let mut flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let mut allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(index as u32);
        if plan.is_some() {
            allocation = allocation.push_next(&mut flags);
        }
        let memory = device.allocate_memory(&allocation, None).unwrap();
        device.bind_buffer_memory(buffer, memory, 0).unwrap();
        let address = if plan.is_some() {
            device.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(buffer))
        } else {
            0
        };
        TestBuffer {
            device,
            buffer,
            memory,
            range: DecodeBuffer { address, size },
        }
    }
}

fn generated_batch() -> (Vec<u8>, Vec<u8>, Vec<GDeflateTile>) {
    let expected: Vec<u8> = (0..TILE_BYTES as usize + 12_113)
        .map(|index| (index ^ (index >> 5) ^ (index / 65_521)) as u8)
        .collect();
    let mut compressed = Vec::new();
    let mut tiles = Vec::new();
    let mut cpu = CpuDecoder::new().unwrap();
    unsafe {
        let compressor = ffi::libdeflate_alloc_gdeflate_compressor(6);
        assert!(!compressor.is_null());
        for (index, input) in expected.chunks(TILE_BYTES as usize).enumerate() {
            let mut page_count = 0;
            let capacity =
                ffi::libdeflate_gdeflate_compress_bound(compressor, input.len(), &mut page_count);
            assert_eq!(page_count, 1);
            let start = compressed.len().next_multiple_of(4);
            compressed.resize(start + capacity, 0);
            let mut page = ffi::libdeflate_gdeflate_out_page {
                data: compressed[start..].as_mut_ptr().cast(),
                nbytes: capacity,
            };
            let written = ffi::libdeflate_gdeflate_compress(
                compressor,
                input.as_ptr().cast(),
                input.len(),
                &mut page,
                1,
            );
            assert!(written > 0);
            assert_eq!(written, page.nbytes);
            compressed.truncate(start + written);
            let mut cpu_output = vec![0; input.len()];
            cpu.decode_tile(&compressed[start..], &mut cpu_output)
                .unwrap();
            assert_eq!(cpu_output, input);
            tiles.push(GDeflateTile {
                source_offset: start as u64,
                destination_offset: index as u64 * TILE_BYTES,
                compressed_size: written as u64,
                decompressed_size: input.len() as u64,
            });
        }
        ffi::libdeflate_free_gdeflate_compressor(compressor);
    }
    (expected, compressed, tiles)
}

#[test]
#[ignore = "requires a Vulkan device exposing EXT or NV GDeflate 1.0"]
fn gpu_gdeflate_batch_matches_cpu() {
    compare_gpu_batch(true);
}

#[test]
#[ignore = "requires a Vulkan device with the GDeflate compute features"]
fn gpu_compute_gdeflate_batch_matches_cpu() {
    compare_gpu_batch(false);
}

fn compare_gpu_batch(allow_extensions: bool) {
    let (expected, compressed, tiles) = generated_batch();
    unsafe {
        let entry = ash::Entry::load().unwrap();
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = entry
            .create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
            .unwrap();
        let (physical, family, plan) = instance
            .enumerate_physical_devices()
            .unwrap()
            .into_iter()
            .find_map(|physical| {
                instance
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .enumerate()
                    .find_map(|(family, _)| {
                        let plan = DevicePlan::probe_with_extensions(
                            &instance,
                            physical,
                            app.api_version,
                            family as u32,
                            allow_extensions,
                        )
                        .unwrap();
                        (plan.backend() != Backend::Cpu).then_some((physical, family as u32, plan))
                    })
            })
            .expect("no GPU GDeflate device");
        if !allow_extensions {
            assert_eq!(plan.backend(), Backend::Compute);
            assert!(plan.extension_names().is_empty());
        }
        let name = instance
            .get_physical_device_properties(physical)
            .device_name;
        println!(
            "{} {:?}: {} tiles, {} stored bytes, {} decoded bytes",
            CStr::from_ptr(name.as_ptr()).to_string_lossy(),
            plan.backend(),
            tiles.len(),
            compressed.len(),
            expected.len()
        );

        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let extensions: Vec<_> = plan
            .extension_names()
            .iter()
            .map(|name| name.as_ptr())
            .collect();
        let mut core = vk::PhysicalDeviceFeatures::default();
        let mut vulkan12 =
            vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(true);
        if let Some(features) = plan.compute_features() {
            features.apply(&mut core, &mut vulkan12);
        }
        let mut sync2 =
            vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true);
        let mut decode = plan.decompression_features();
        let mut maintenance5 = plan.maintenance5_features();
        let mut info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&extensions)
            .enabled_features(&core)
            .push_next(&mut vulkan12)
            .push_next(&mut sync2);
        if let Some(decode) = &mut decode {
            info = info.push_next(decode);
        }
        if let Some(maintenance5) = &mut maintenance5 {
            info = info.push_next(maintenance5);
        }
        let device = instance.create_device(physical, &info, None).unwrap();
        let decoder = Decoder::new(plan, &instance, &device).unwrap().unwrap();
        let arena = instance.get_physical_device_memory_properties(physical);
        let memory_types = &arena.memory_types[..arena.memory_type_count as usize];
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let address =
            vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS | vk::BufferUsageFlags::STORAGE_BUFFER;
        let source = test_buffer(
            &device,
            memory_types,
            compressed.len() as u64,
            address,
            host,
            Some(plan),
        );
        let destination = test_buffer(
            &device,
            memory_types,
            expected.len() as u64,
            address | vk::BufferUsageFlags::TRANSFER_SRC,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
            Some(plan),
        );
        let result = test_buffer(
            &device,
            memory_types,
            expected.len() as u64,
            vk::BufferUsageFlags::TRANSFER_DST,
            host,
            None,
        );

        let input = device
            .map_memory(
                source.memory,
                0,
                source.range.size,
                vk::MemoryMapFlags::empty(),
            )
            .unwrap();
        std::ptr::copy_nonoverlapping(compressed.as_ptr(), input.cast(), compressed.len());
        device.unmap_memory(source.memory);

        let pool = device
            .create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                None,
            )
            .unwrap();
        let command = device
            .allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(1),
            )
            .unwrap()[0];
        device
            .begin_command_buffer(
                command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .unwrap();
        decoder
            .record(
                &device,
                command,
                source.range,
                destination.range,
                &tiles,
                AccessScope {
                    stages: vk::PipelineStageFlags2::HOST,
                    access: vk::AccessFlags2::HOST_WRITE,
                },
                AccessScope::default(),
                AccessScope {
                    stages: vk::PipelineStageFlags2::COPY,
                    access: vk::AccessFlags2::TRANSFER_READ,
                },
            )
            .unwrap();
        device.cmd_copy_buffer(
            command,
            destination.buffer,
            result.buffer,
            &[vk::BufferCopy::default().size(result.range.size)],
        );
        let readback = [barrier(
            AccessScope {
                stages: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_WRITE,
            },
            AccessScope {
                stages: vk::PipelineStageFlags2::HOST,
                access: vk::AccessFlags2::HOST_READ,
            },
        )];
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().memory_barriers(&readback),
        );
        device.end_command_buffer(command).unwrap();

        let fence = device
            .create_fence(&vk::FenceCreateInfo::default(), None)
            .unwrap();
        let queue = device.get_device_queue(family, 0);
        device
            .queue_submit(
                queue,
                &[vk::SubmitInfo::default().command_buffers(&[command])],
                fence,
            )
            .unwrap();
        device.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        let output = device
            .map_memory(
                result.memory,
                0,
                result.range.size,
                vk::MemoryMapFlags::empty(),
            )
            .unwrap();
        let output = std::slice::from_raw_parts(output.cast::<u8>(), expected.len());
        let mismatch = output
            .iter()
            .zip(&expected)
            .position(|(actual, expected)| actual != expected);
        device.unmap_memory(result.memory);
        device.destroy_fence(fence, None);
        device.destroy_command_pool(pool, None);
        drop(result);
        drop(destination);
        drop(source);
        drop(decoder);
        device.destroy_device(None);
        instance.destroy_instance(None);
        assert_eq!(mismatch, None, "GPU and CPU bytes differ");
    }
}
