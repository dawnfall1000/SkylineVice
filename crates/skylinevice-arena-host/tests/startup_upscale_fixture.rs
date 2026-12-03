#![cfg(all(windows, target_arch = "x86_64"))]
#[path = "../src/post/startup_upscale.rs"]
mod startup_upscale;

use anyhow::{Context, Result};
use ash::{Device, Entry, Instance, vk};
use startup_upscale::{Image, Mode, Settings, Spatial, range};
use vk::{
    AccessFlags2 as A, Format, ImageLayout as L, ImageUsageFlags as IU, PipelineStageFlags2 as S,
};

struct Gpu {
    instance: Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    mem: vk::PhysicalDeviceMemoryProperties,
}
struct Buffer<'a> {
    gpu: &'a Gpu,
    handle: vk::Buffer,
    mem: vk::DeviceMemory,
}
struct Texture<'a> {
    gpu: &'a Gpu,
    image: Image,
    mem: vk::DeviceMemory,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_buffer(self.handle, None);
            self.gpu.device.free_memory(self.mem, None);
        }
    }
}
impl Drop for Texture<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gpu.device.destroy_image_view(self.image.view, None);
            self.gpu.device.destroy_image(self.image.image, None);
            self.gpu.device.free_memory(self.mem, None);
        }
    }
}
impl Gpu {
    unsafe fn new(entry: &Entry) -> Result<Self> {
        unsafe {
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(
                    &vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3),
                ),
                None,
            )?;
            let (physical, name) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .map(|p| {
                    let props = instance.get_physical_device_properties(p);
                    let name = std::ffi::CStr::from_ptr(props.device_name.as_ptr())
                        .to_string_lossy()
                        .into_owned();
                    (p, name)
                })
                .find(|(_, n)| n.contains("RTX 5080"))
                .context("RTX 5080 not found")?;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .context("missing compute queue")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut f = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut f),
                None,
            )?;
            let queue = device.get_device_queue(family, 0);
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            let cmd = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(1),
            )?[0];
            let mem = instance.get_physical_device_memory_properties(physical);
            println!("Vulkan fixture: {name}");
            Ok(Self {
                instance,
                physical,
                device,
                queue,
                pool,
                cmd,
                mem,
            })
        }
    }
    unsafe fn allocate(
        &self,
        req: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        let idx = (0..self.mem.memory_type_count)
            .find(|&i| {
                (req.memory_type_bits & (1 << i)) != 0
                    && self.mem.memory_types[i as usize]
                        .property_flags
                        .contains(flags)
            })
            .context("fixture memory type")?;
        Ok(unsafe {
            self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(idx),
                None,
            )?
        })
    }
    unsafe fn buffer(&self, size: u64, usage: vk::BufferUsageFlags) -> Result<Buffer<'_>> {
        unsafe {
            let mut b = Buffer {
                gpu: self,
                handle: self.device.create_buffer(
                    &vk::BufferCreateInfo::default().size(size).usage(usage),
                    None,
                )?,
                mem: vk::DeviceMemory::null(),
            };
            b.mem = self.allocate(
                self.device.get_buffer_memory_requirements(b.handle),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            self.device.bind_buffer_memory(b.handle, b.mem, 0)?;
            Ok(b)
        }
    }
    unsafe fn texture(
        &self,
        extent: vk::Extent2D,
        format: Format,
        usage: IU,
    ) -> Result<Texture<'_>> {
        unsafe {
            let image = self.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: extent.width,
                        height: extent.height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(usage),
                None,
            )?;
            let mut t = Texture {
                gpu: self,
                image: Image {
                    image,
                    view: vk::ImageView::null(),
                    extent,
                },
                mem: vk::DeviceMemory::null(),
            };
            t.mem = self.allocate(
                self.device.get_image_memory_requirements(image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            self.device.bind_image_memory(image, t.mem, 0)?;
            t.image.view = self.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(range()),
                None,
            )?;
            Ok(t)
        }
    }
    unsafe fn barrier(&self, img: Image, from: (L, S, A), to: (L, S, A)) {
        unsafe {
            let b = vk::ImageMemoryBarrier2::default()
                .image(img.image)
                .subresource_range(range())
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .old_layout(from.0)
                .src_stage_mask(from.1)
                .src_access_mask(from.2)
                .new_layout(to.0)
                .dst_stage_mask(to.1)
                .dst_access_mask(to.2);
            self.device.cmd_pipeline_barrier2(
                self.cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[b]),
            );
        }
    }
    unsafe fn run(
        &self,
        pipe: &std::sync::Arc<Spatial>,
        format: Format,
        i: vk::Extent2D,
        o: vk::Extent2D,
        pattern: &[[f32; 4]],
        sharpness: f32,
    ) -> Result<Vec<[f32; 4]>> {
        unsafe {
            let is_byte = format == Format::R8G8B8A8_UNORM;
            let mut upload = Vec::new();
            for p in pattern {
                for &c in p {
                    if is_byte {
                        upload.push((c * 255.0).round() as u8);
                    } else {
                        upload.extend(c.to_ne_bytes());
                    }
                }
            }
            let in_bytes = upload.len() as u64;
            let out_bytes = u64::from(o.width) * u64::from(o.height) * if is_byte { 4 } else { 16 };
            let up = self.buffer(in_bytes, vk::BufferUsageFlags::TRANSFER_SRC)?;
            let down = self.buffer(out_bytes, vk::BufferUsageFlags::TRANSFER_DST)?;
            let source = self.texture(i, format, IU::TRANSFER_DST | IU::SAMPLED)?;
            let dest = self.texture(o, format, IU::TRANSFER_SRC | IU::STORAGE)?;
            let p = self
                .device
                .map_memory(up.mem, 0, in_bytes, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(upload.as_ptr(), p.cast(), upload.len());
            self.device.unmap_memory(up.mem);
            for mode in [Mode::Off, Mode::TemporalRequested] {
                assert!(
                    pipe.prepare(
                        source.image,
                        dest.image,
                        Settings {
                            mode,
                            ..Settings::default()
                        }
                    )?
                    .is_none()
                );
            }
            let job = pipe
                .prepare(
                    source.image,
                    dest.image,
                    Settings {
                        mode: Mode::SpatialFsr,
                        sharpness,
                        render_scale: 1.0,
                    },
                )?
                .unwrap();
            let region = |e: vk::Extent2D| {
                vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: e.width,
                        height: e.height,
                        depth: 1,
                    })
            };
            self.device.begin_command_buffer(
                self.cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let undefined = (L::UNDEFINED, S::NONE, A::NONE);
            self.barrier(
                source.image,
                undefined,
                (L::TRANSFER_DST_OPTIMAL, S::COPY, A::TRANSFER_WRITE),
            );
            self.device.cmd_copy_buffer_to_image(
                self.cmd,
                up.handle,
                source.image.image,
                L::TRANSFER_DST_OPTIMAL,
                &[region(i)],
            );
            self.barrier(
                source.image,
                (L::TRANSFER_DST_OPTIMAL, S::COPY, A::TRANSFER_WRITE),
                (
                    L::SHADER_READ_ONLY_OPTIMAL,
                    S::COMPUTE_SHADER,
                    A::SHADER_SAMPLED_READ,
                ),
            );
            self.barrier(
                dest.image,
                undefined,
                (L::GENERAL, S::COMPUTE_SHADER, A::SHADER_STORAGE_WRITE),
            );
            job.record(self.cmd);
            self.barrier(
                dest.image,
                (L::GENERAL, S::COMPUTE_SHADER, A::SHADER_STORAGE_WRITE),
                (L::TRANSFER_SRC_OPTIMAL, S::COPY, A::TRANSFER_READ),
            );
            self.device.cmd_copy_image_to_buffer(
                self.cmd,
                dest.image.image,
                L::TRANSFER_SRC_OPTIMAL,
                down.handle,
                &[region(o)],
            );
            let host = vk::MemoryBarrier2::default()
                .src_stage_mask(S::COPY)
                .src_access_mask(A::TRANSFER_WRITE)
                .dst_stage_mask(S::HOST)
                .dst_access_mask(A::HOST_READ);
            self.device.cmd_pipeline_barrier2(
                self.cmd,
                &vk::DependencyInfo::default().memory_barriers(&[host]),
            );
            self.device.end_command_buffer(self.cmd)?;
            self.device.queue_submit(
                self.queue,
                &[vk::SubmitInfo::default().command_buffers(&[self.cmd])],
                vk::Fence::null(),
            )?;
            self.device.queue_wait_idle(self.queue)?;
            self.device
                .reset_command_buffer(self.cmd, vk::CommandBufferResetFlags::empty())?;
            let ptr =
                self.device
                    .map_memory(down.mem, 0, out_bytes, vk::MemoryMapFlags::empty())?;
            let pixels = if is_byte {
                std::slice::from_raw_parts(ptr.cast::<[u8; 4]>(), (out_bytes / 4) as usize)
                    .iter()
                    .map(|p| p.map(|c| f32::from(c) / 255.0))
                    .collect()
            } else {
                std::slice::from_raw_parts(ptr.cast::<[f32; 4]>(), (out_bytes / 16) as usize)
                    .to_vec()
            };
            self.device.unmap_memory(down.mem);
            Ok(pixels)
        }
    }
}

#[test]
fn rtx5080_upscaler_readback() -> Result<()> {
    unsafe {
        let entry = Entry::load()?;
        let gpu = Gpu::new(&entry)?;
        let e = |width, height| vk::Extent2D { width, height };
        for (format, cases) in [
            (
                Format::R32G32B32A32_SFLOAT,
                vec![
                    (e(960, 540), e(1920, 1080)),
                    (e(960, 540), e(2560, 1440)),
                    (e(1920, 1080), e(2560, 1440)),
                    (e(1920, 1080), e(1920, 1080)),
                ],
            ),
            (
                Format::R8G8B8A8_UNORM,
                vec![
                    (e(1920, 1080), e(2560, 1440)),
                    (e(1920, 1080), e(1920, 1080)),
                ],
            ),
        ] {
            let pipe = Spatial::new(&gpu.instance, gpu.physical, &gpu.device, format)?;
            assert_eq!(pipe.subgroup_size, 32);
            for (i, o) in cases {
                let data: Vec<_> = (0..i.height)
                    .flat_map(|y| {
                        (0..i.width).map(move |x| {
                            let edge = if x + y / 3 > i.width / 2 { 0.72 } else { 0.22 };
                            [
                                0.1 + 0.8 * x as f32 / i.width as f32,
                                edge,
                                0.12 + 0.7 * y as f32 / i.height as f32,
                                0.37,
                            ]
                        })
                    })
                    .collect();
                let smooth = gpu.run(&pipe, format, i, o, &data, 0.0)?;
                let sharp = gpu.run(&pipe, format, i, o, &data, 1.0)?;
                for pixels in [&smooth, &sharp] {
                    assert_eq!(pixels.len(), (o.width * o.height) as usize);
                    assert!(
                        pixels
                            .iter()
                            .flatten()
                            .all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.0)
                    );
                    assert!(pixels.iter().all(|v| (v[3] - 0.37).abs() < 0.003));
                    assert!(pixels[0][0] < 0.12 && pixels.last().unwrap()[0] > 0.88);
                }
                let diff = smooth
                    .iter()
                    .zip(&sharp)
                    .filter(|(a, b)| (a[1] - b[1]).abs() > 0.002)
                    .count();
                if i == o {
                    assert_eq!(smooth, sharp);
                    if format == Format::R32G32B32A32_SFLOAT {
                        assert_eq!(smooth, data);
                    } else {
                        assert!(
                            smooth
                                .iter()
                                .zip(data)
                                .all(|(p, q)| *p == q.map(|v| (v * 255.0).round() / 255.0))
                        );
                    }
                } else {
                    assert!(diff > usize::try_from(o.height / 2)?);
                }
                println!(
                    "{format:?} {}x{} -> {}x{} subgroup={} sharp_delta_pixels={diff}",
                    i.width, i.height, o.width, o.height, pipe.subgroup_size
                );
            }
        }
        Ok(())
    }
}

#[test]
fn mode6_packet_admission_and_failure_receipt() {
    use ash::vk::Handle;
    use startup_upscale::reconstruction::*;
    use std::{
        ffi::c_void,
        mem::size_of,
        sync::atomic::{AtomicI32, AtomicU32, Ordering},
    };
    static CALLS: AtomicU32 = AtomicU32::new(0);
    static RESULT: AtomicI32 = AtomicI32::new(0);
    unsafe extern "C" fn evaluate(_: *mut c_void, _: *mut c_void, packet: *const Packet) -> i32 {
        // Header comes from the actual ABI pointer, not a stand-in record size.
        let prefix = unsafe { std::slice::from_raw_parts(packet.cast::<u32>(), 2) };
        assert_eq!(prefix, [424, 2]);
        CALLS.fetch_add(1, Ordering::Relaxed);
        RESULT.load(Ordering::Relaxed)
    }
    let mut record: Record = unsafe { std::mem::zeroed() };
    record.size = size_of::<Record>() as u32;
    record.abi = 2;
    record.session = 1;
    record.frame = 1;
    record.time_ms = 16.0;
    record.render = [960, 540];
    record.output = [1920, 1080];
    record.camera.size = size_of::<Camera>() as u32;
    record.camera.abi = 1;
    record.camera.render = record.render;
    record.camera.output = record.output;
    record.camera.time_seconds = 0.016;
    record.camera.near = 0.1;
    record.camera.far = 1000.0;
    record.camera.fov = 1.0;
    let surf = |id, format, layout, extent: [u32; 2]| {
        Surface::new(
            vk::Device::from_raw(1),
            Image {
                image: vk::Image::from_raw(id),
                view: vk::ImageView::null(),
                extent: vk::Extent2D {
                    width: extent[0],
                    height: extent[1],
                },
            },
            format,
            layout,
            false,
        )
    };
    let input = |bad_velocity| VerifiedInputs {
        record: &record,
        color: surf(
            2,
            Format::R16G16B16A16_SFLOAT,
            L::SHADER_READ_ONLY_OPTIMAL,
            record.render,
        ),
        depth: surf(
            3,
            Format::D32_SFLOAT,
            L::SHADER_READ_ONLY_OPTIMAL,
            record.render,
        ),
        motion: surf(
            4,
            Format::R16G16_SFLOAT,
            L::SHADER_READ_ONLY_OPTIMAL,
            if bad_velocity {
                record.output
            } else {
                record.render
            },
        ),
        output: surf(
            5,
            Format::R16G16B16A16_SFLOAT,
            L::TRANSFER_DST_OPTIMAL,
            record.output,
        ),
        exposure: None,
        reactive: None,
        composition: None,
        motion_scale: [1.0, 1.0],
        pre_exposure: 1.0,
    };
    let core = CoreSession {
        context: 1usize as *mut c_void,
        evaluate,
        sharpening: unsafe { std::mem::zeroed() },
    };
    let cmd = vk::CommandBuffer::from_raw(1);
    let temporal = Settings {
        mode: Mode::TemporalRequested,
        ..Settings::default()
    };
    unsafe {
        assert_eq!(
            evaluate_mode6(Settings::default(), Some(&core), cmd, Some(input(false))),
            Evaluation::KeepEngineResolve
        );
        assert_eq!(
            evaluate_mode6(temporal, None, cmd, Some(input(false))),
            Evaluation::KeepEngineResolve
        );
        assert_eq!(
            evaluate_mode6(temporal, Some(&core), cmd, Some(input(true))),
            Evaluation::KeepEngineResolve
        );
        assert_eq!(CALLS.load(Ordering::Relaxed), 0);
        assert_eq!(
            evaluate_mode6(temporal, Some(&core), cmd, Some(input(false))),
            Evaluation::OutputRecorded
        );
        RESULT.store(-9, Ordering::Relaxed);
        assert_eq!(
            evaluate_mode6(temporal, Some(&core), cmd, Some(input(false))),
            Evaluation::ProviderRefusedAfterCall(-9)
        );
        assert_eq!(CALLS.load(Ordering::Relaxed), 2);
    }
}
