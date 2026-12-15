//! GPU round trip for the CS2705 depth alias. A small rectangular transfer
//! stands in for conditional writes, without requiring the title shader.
use super::Scratch;
use anyhow::{Context, Result, ensure};
use ash::vk::{
    AccessFlags2 as Access, ImageAspectFlags as Aspect, ImageLayout as Layout,
    PipelineStageFlags2 as Stage,
};
use ash::{Device, Instance, vk};
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, StartupClear};
use sv_vkcore::{vk_buffers::OwnedBuffer, vk_memory};

struct Fixture {
    device: Device,
    pool: vk::CommandPool,
    fence: vk::Fence,
    depth: Option<OwnedAttachment>,
    scratch: Option<Scratch>,
    upload: Option<OwnedBuffer>,
    readback: Option<OwnedBuffer>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // A failed fence wait can leave commands in flight.
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
            drop(self.readback.take());
            drop(self.upload.take());
            drop(self.scratch.take());
            drop(self.depth.take());
            vk_memory::retire_device(&self.device);
            self.device.destroy_device(None);
        }
    }
}

#[test]
fn tile_depth_gpu_partial_update_preserves_depth_and_stencil() -> Result<()> {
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
        .context("tile depth needs a Vulkan 1.3 GPU with synchronization2")?;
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
        depth: None,
        scratch: None,
        upload: None,
        readback: None,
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
    // Odd dimensions exercise tightly packed rows for both aspects.
    const WIDTH: usize = 37;
    const HEIGHT: usize = 19;
    const PIXELS: usize = WIDTH * HEIGHT;
    const STENCIL: u8 = 0xa7;
    const BASE: f32 = 0.375;
    const PATCH_X: usize = 11;
    const PATCH_Y: usize = 7;
    const PATCH_W: usize = 5;
    const PATCH_H: usize = 3;

    let extent = vk::Extent2D {
        width: WIDTH as u32,
        height: HEIGHT as u32,
    };
    let size = vk::Extent3D {
        width: extent.width,
        height: extent.height,
        depth: 1,
    };
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(Aspect::DEPTH | Aspect::STENCIL)
        .level_count(1)
        .layer_count(1);
    let spec = AttachmentSpec {
        extent,
        format: vk::Format::D32_SFLOAT_S8_UINT,
        usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            | vk::ImageUsageFlags::TRANSFER_SRC
            | vk::ImageUsageFlags::TRANSFER_DST,
        samples: vk::SampleCountFlags::TYPE_1,
        range,
        clear: StartupClear::Depth(BASE),
    };
    let depth = fixture
        .depth
        .insert(unsafe { OwnedAttachment::create(instance, physical, device, spec)? })
        .image;
    let scratch = fixture
        .scratch
        .insert(unsafe { Scratch::new(instance, physical, device, extent)? });
    let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
    let upload = fixture.upload.insert(unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            (PATCH_W * PATCH_H * 4) as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
            host,
        )?
    });
    let readback = fixture.readback.insert(unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            (PIXELS * 5) as u64,
            vk::BufferUsageFlags::TRANSFER_DST,
            host,
        )?
    });
    let mut patch = Vec::new();
    let mut expected = BASE.to_ne_bytes().repeat(PIXELS);
    for y in 0..PATCH_H {
        for x in 0..PATCH_W {
            let code = (y * PATCH_W + x + 1) as f32 * 1234.0;
            let bytes = (code * f32::from_bits(0x37800080)).to_ne_bytes();
            patch.extend_from_slice(&bytes);
            let start = 4 * ((PATCH_Y + y) * WIDTH + PATCH_X + x);
            expected[start..start + 4].copy_from_slice(&bytes);
        }
    }
    expected.resize(PIXELS * 5, STENCIL);
    unsafe {
        upload.write_full(&patch)?;
        readback.zero()?;
    }

    let transfer = |aspect, offset| {
        vk::BufferImageCopy::default()
            .buffer_offset(offset)
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(aspect)
                    .layer_count(1),
            )
            .image_extent(size)
    };
    let patch_region = transfer(Aspect::COLOR, 0)
        .image_offset(vk::Offset3D {
            x: PATCH_X as i32,
            y: PATCH_Y as i32,
            z: 0,
        })
        .image_extent(vk::Extent3D {
            width: PATCH_W as u32,
            height: PATCH_H as u32,
            depth: 1,
        });

    // Include previous transfer accesses for unchanged pixels. Both depth
    // and stencil always transition together, even for depth-only copies.
    let barrier = |image, sub, old, new, src, dst| {
        let stages = Stage::ALL_TRANSFER | Stage::COMPUTE_SHADER;
        let barriers = [vk::ImageMemoryBarrier2::default()
            .image(image)
            .subresource_range(sub)
            .old_layout(old)
            .new_layout(new)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(stages)
            .dst_stage_mask(stages)
            .src_access_mask(src)
            .dst_access_mask(dst)];
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&barriers),
            )
        };
    };
    let src = Layout::TRANSFER_SRC_OPTIMAL;
    let dst = Layout::TRANSFER_DST_OPTIMAL;
    let read = Access::TRANSFER_READ;
    let write = Access::TRANSFER_WRITE;
    let general = Layout::GENERAL;
    let scratch_range = range.aspect_mask(Aspect::COLOR);
    let storage = Access::SHADER_STORAGE_READ | Access::SHADER_STORAGE_WRITE;
    // SAFETY: all resources belong to this fixture, retained until the
    // submission fence signals or device idle on the error path.
    unsafe {
        device.begin_command_buffer(
            command,
            &vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
        barrier(depth, range, Layout::UNDEFINED, dst, Access::empty(), write);
        device.cmd_clear_depth_stencil_image(
            command,
            depth,
            dst,
            &vk::ClearDepthStencilValue {
                depth: BASE,
                stencil: STENCIL.into(),
            },
            &[range],
        );
        barrier(depth, range, dst, src, write, read);
        scratch.seed(command, depth);
        barrier(
            scratch.image.image,
            scratch_range,
            general,
            general,
            write | storage,
            write,
        );
        device.cmd_copy_buffer_to_image(
            command,
            upload.handle(),
            scratch.image.image,
            general,
            &[patch_region],
        );
        barrier(
            scratch.image.image,
            scratch_range,
            general,
            general,
            write,
            storage | read,
        );
        barrier(depth, range, src, dst, read, write);
        scratch.restore(command, depth);
        barrier(depth, range, dst, src, write, read);
        device.cmd_copy_image_to_buffer(
            command,
            depth,
            src,
            readback.handle(),
            &[
                transfer(Aspect::DEPTH, 0),
                transfer(Aspect::STENCIL, (PIXELS * 4) as u64),
            ],
        );
        let host_read = [vk::MemoryBarrier2::default()
            .src_stage_mask(Stage::ALL_TRANSFER)
            .src_access_mask(write)
            .dst_stage_mask(Stage::HOST)
            .dst_access_mask(Access::HOST_READ)];
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().memory_barriers(&host_read),
        );
        device.end_command_buffer(command)?;
        device.queue_submit(
            queue,
            &[vk::SubmitInfo::default().command_buffers(&commands)],
            fixture.fence,
        )?;
        device.wait_for_fences(&[fixture.fence], true, 30_000_000_000)?;
        let bytes = std::slice::from_raw_parts(readback.map_coherent()?, expected.len());
        for pixel in 0..PIXELS {
            let start = 4 * pixel;
            let x = pixel % WIDTH;
            let y = pixel / WIDTH;
            ensure!(
                bytes[start..start + 4] == expected[start..start + 4],
                "depth ({x},{y}) expected {:02x?}, got {:02x?}",
                &expected[start..start + 4],
                &bytes[start..start + 4]
            );
            ensure!(
                bytes[PIXELS * 4 + pixel] == STENCIL,
                "stencil ({x},{y}) expected {STENCIL:#x}, got {:#x}",
                bytes[PIXELS * 4 + pixel]
            );
        }
    }
    Ok(())
}
