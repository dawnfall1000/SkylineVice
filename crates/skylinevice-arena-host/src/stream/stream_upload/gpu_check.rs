use super::*;
use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadCompletion};
use std::cell::Cell;
use std::ffi::CStr;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

struct Gpu {
    _entry: ash::Entry,
    instance: Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    family: u32,
    queue: vk::Queue,
    unreaped_read: Cell<bool>,
}

impl Gpu {
    unsafe fn open() -> Self {
        unsafe {
            let entry = ash::Entry::load().unwrap();
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )
                .unwrap();
            let (physical, family) = instance
                .enumerate_physical_devices()
                .unwrap()
                .into_iter()
                .filter_map(|physical| {
                    let properties = instance.get_physical_device_properties(physical);
                    let family = instance
                        .get_physical_device_queue_family_properties(physical)
                        .iter()
                        .position(|queue| queue.queue_flags.contains(vk::QueueFlags::GRAPHICS))?;
                    (properties.api_version >= vk::API_VERSION_1_3).then_some((
                        physical,
                        family as u32,
                        properties,
                    ))
                })
                .min_by_key(|(_, _, properties)| {
                    properties.device_type != vk::PhysicalDeviceType::DISCRETE_GPU
                })
                .map(|(physical, family, properties)| {
                    let name = CStr::from_ptr(properties.device_name.as_ptr());
                    eprintln!("Streaming upload smoke GPU: {}", name.to_string_lossy());
                    (physical, family)
                })
                .expect("Vulkan 1.3 graphics adapter");
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut v12)
                        .push_next(&mut v13),
                    None,
                )
                .unwrap();
            let queue = device.get_device_queue(family, 0);
            Self {
                _entry: entry,
                instance,
                physical,
                device,
                family,
                queue,
                unreaped_read: Cell::new(false),
            }
        }
    }

    unsafe fn allocate(
        &self,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> vk::DeviceMemory {
        unsafe {
            let memory = self
                .instance
                .get_physical_device_memory_properties(self.physical);
            let index = (0..memory.memory_type_count)
                .find(|&index| {
                    requirements.memory_type_bits & (1 << index) != 0
                        && memory.memory_types[index as usize]
                            .property_flags
                            .contains(flags)
                })
                .expect("compatible memory");
            self.device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(index),
                    None,
                )
                .unwrap()
        }
    }

    unsafe fn buffer(
        &self,
        bytes: u64,
        usage: vk::BufferUsageFlags,
        flags: vk::MemoryPropertyFlags,
    ) -> Arc<Resource> {
        unsafe {
            let buffer = self
                .device
                .create_buffer(
                    &vk::BufferCreateInfo::default().size(bytes).usage(usage),
                    None,
                )
                .unwrap();
            let memory = self.allocate(self.device.get_buffer_memory_requirements(buffer), flags);
            self.device.bind_buffer_memory(buffer, memory, 0).unwrap();
            Arc::new(Resource {
                device: self.device.clone(),
                buffer,
                image: vk::Image::null(),
                memory,
            })
        }
    }

    unsafe fn image(&self, format: vk::Format, extent: vk::Extent3D) -> Arc<Resource> {
        unsafe {
            let image = self
                .device
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(extent)
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .usage(
                            vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC,
                        ),
                    None,
                )
                .unwrap();
            let memory = self.allocate(
                self.device.get_image_memory_requirements(image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            );
            self.device.bind_image_memory(image, memory, 0).unwrap();
            Arc::new(Resource {
                device: self.device.clone(),
                buffer: vk::Buffer::null(),
                image,
                memory,
            })
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        if self.unreaped_read.get() {
            // A failed smoke test can leave IOCP holding a lease. Its mapping
            // still needs the Vulkan device and loader after this test exits.
            std::mem::forget(self._entry.clone());
            return;
        }
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

struct TempArchive(PathBuf);

impl TempArchive {
    fn new(parts: &[&[u8]]) -> Self {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "skylinevice-iocp-upload-{}-{stamp}.dat",
            std::process::id()
        ));
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        let archive = Self(path);
        for part in parts {
            file.write_all(part).unwrap();
        }
        archive
    }
}

impl Drop for TempArchive {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn read_into_lease(
    gpu: &Gpu,
    reader: &mut IocpReader<ReadLease>,
    archive: &Archive,
    offset: u64,
    lease: WriteLease,
) -> ReadCompletion<ReadLease> {
    let id = reader
        .read_into(archive, offset, lease.len(), ReadLease(lease))
        .unwrap();
    gpu.unreaped_read.set(true);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(done) = reader.poll().unwrap() {
            gpu.unreaped_read.set(false);
            assert_eq!(done.id, id);
            assert_eq!(done.offset, offset);
            return done;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for archive IOCP"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

struct Resource {
    device: Device,
    buffer: vk::Buffer,
    image: vk::Image,
    memory: vk::DeviceMemory,
}

impl Drop for Resource {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

#[test]
#[ignore = "requires a Vulkan 1.3 graphics adapter"]
fn streaming_upload_gpu() {
    unsafe {
        let gpu = Gpu::open();
        let device = &gpu.device;
        let mut uploads = UploadQueue::new(
            &gpu.instance,
            gpu.physical,
            device,
            gpu.queue,
            gpu.family,
            UploadLimits {
                bytes: 4096,
                leases: 2,
                batches: 1,
                copies_per_batch: 2,
            },
        )
        .unwrap();
        let arena = uploads.arena();
        let bytes = [0x19, 0x87, 0x41, 0x34, 0x65, 0x66, 0x72, 0x98];
        let pixels: [u8; 24] = std::array::from_fn(|index| 0x36 ^ index as u8);
        let target = gpu.buffer(
            bytes.len() as u64,
            vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::TRANSFER_SRC,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        );
        let format = vk::Format::R8G8B8A8_UNORM;
        let extent = vk::Extent3D {
            width: 3,
            height: 2,
            depth: 1,
        };
        let texture = gpu.image(format, extent);
        let read_scope = AccessScope {
            stages: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::TRANSFER_READ,
        };
        let image = ImageTarget {
            image: texture.image,
            format,
            base_extent: extent,
            mip_levels: 1,
            mip: 0,
            array_layers: 1,
            first_layer: 0,
            layer_count: 1,
            old_layout: vk::ImageLayout::UNDEFINED,
            new_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            before: AccessScope::NONE,
            after: read_scope,
            owner: texture.clone(),
        };
        let (image_bytes, image_alignment) = image.staging_layout().unwrap();
        assert_eq!(image_bytes, pixels.len());
        let prefix = b"fixture header";
        let file = TempArchive::new(&[prefix, &bytes, &pixels]);
        let mut reader = IocpReader::new(Limits {
            max_requests: 1,
            max_bytes: 4096,
        })
        .unwrap();
        let archive = reader.open(&file.0).unwrap();

        let short = read_into_lease(
            &gpu,
            &mut reader,
            &archive,
            (prefix.len() + bytes.len() + pixels.len() - 1) as u64,
            arena.reserve(2, 4).unwrap(),
        );
        assert!(matches!(short.outcome, ReadOutcome::ShortRead));
        assert_eq!(short.transferred, 1);
        assert!(
            short
                .destination
                .seal_read(short.requested, short.transferred, &short.outcome)
                .is_err()
        );

        let source = read_into_lease(
            &gpu,
            &mut reader,
            &archive,
            prefix.len() as u64,
            arena.reserve(bytes.len(), 4).unwrap(),
        );
        let image_source = read_into_lease(
            &gpu,
            &mut reader,
            &archive,
            (prefix.len() + bytes.len()) as u64,
            arena.reserve(image_bytes, image_alignment).unwrap(),
        );
        assert!(matches!(
            arena.reserve(1, 1),
            Err(UploadError::Backpressure)
        ));
        let source = source
            .destination
            .seal_read(source.requested, source.transferred, &source.outcome)
            .unwrap();
        let image_source = image_source
            .destination
            .seal_read(
                image_source.requested,
                image_source.transferred,
                &image_source.outcome,
            )
            .unwrap();
        let mut batch = vec![
            UploadCopy::Buffer(
                source,
                BufferTarget {
                    buffer: target.buffer,
                    capacity: bytes.len() as u64 - 1,
                    offset: 0,
                    before: AccessScope::NONE,
                    after: read_scope,
                    owner: target.clone(),
                },
            ),
            UploadCopy::Image(image_source, image),
        ];
        assert!(matches!(
            uploads.submit(&mut batch),
            Err(UploadError::Invalid(_))
        ));
        if let UploadCopy::Buffer(_, buffer) = &mut batch[0] {
            buffer.capacity += 1;
        }
        let uploaded = uploads.submit(&mut batch).unwrap();
        assert!(batch.is_empty());
        assert!(!uploads.is_complete(uploaded));
        assert!(matches!(
            arena.reserve(1, 1),
            Err(UploadError::Backpressure)
        ));

        // Prove the staging budget becomes free before any consumer is
        // submitted. The local owners still retain the destinations.
        device
            .wait_semaphores(
                &vk::SemaphoreWaitInfo::default()
                    .semaphores(&[uploads.timeline()])
                    .values(&[uploaded.value()]),
                u64::MAX,
            )
            .unwrap();
        uploads.collect().unwrap();
        assert!(uploads.is_complete(uploaded));
        assert_eq!(Arc::strong_count(&target), 1);
        assert_eq!(Arc::strong_count(&texture), 1);
        assert!(arena.reserve(32, 16).is_ok());

        let total = (bytes.len() + pixels.len()) as u64;
        let sink = gpu.buffer(
            total,
            vk::BufferUsageFlags::TRANSFER_DST,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        );
        let pool = device
            .create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family),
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
        let fence = device
            .create_fence(&vk::FenceCreateInfo::default(), None)
            .unwrap();
        device
            .begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())
            .unwrap();
        device.cmd_copy_buffer(
            command,
            target.buffer,
            sink.buffer,
            &[vk::BufferCopy::default().size(bytes.len() as u64)],
        );
        device.cmd_copy_image_to_buffer(
            command,
            texture.image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            sink.buffer,
            &[vk::BufferImageCopy::default()
                .buffer_offset(bytes.len() as u64)
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(extent)],
        );
        let host = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ);
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().memory_barriers(&[host]),
        );
        device.end_command_buffer(command).unwrap();
        let commands = [command];
        device
            .queue_submit(
                gpu.queue,
                &[vk::SubmitInfo::default().command_buffers(&commands)],
                fence,
            )
            .unwrap();
        device.wait_for_fences(&[fence], true, u64::MAX).unwrap();

        let data = device
            .map_memory(sink.memory, 0, total, vk::MemoryMapFlags::empty())
            .unwrap();
        let read = std::slice::from_raw_parts(data.cast::<u8>(), total as usize);
        assert_eq!(&read[..bytes.len()], bytes);
        assert_eq!(&read[bytes.len()..], pixels);
        device.unmap_memory(sink.memory);
        device.destroy_fence(fence, None);
        device.destroy_command_pool(pool, None);
    }
}
