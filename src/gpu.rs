use anyhow::{Context, Result, anyhow, bail, ensure};
use ash::{Device, Entry, Instance, khr, vk};
use sdl3::video::Window;
use std::{
    ffi::{CStr, CString},
    ptr,
    sync::Arc,
};

struct Surface {
    _entry: Entry,
    instance: Instance,
    loader: khr::surface::Instance,
    handle: vk::SurfaceKHR,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            self.loader.destroy_surface(self.handle, None);
            self.instance.destroy_instance(None);
        }
    }
}

struct DeviceOwner {
    device: Device,
    _surface: Arc<Surface>,
}
impl Drop for DeviceOwner {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
        }
    }
}

pub struct GpuContext {
    owner: Arc<DeviceOwner>,
    pub instance: Instance,
    pub physical: vk::PhysicalDevice,
    pub device: Device,
    pub queue: vk::Queue,
    pub family: u32,
    pub properties: vk::PhysicalDeviceProperties,
    pub wave32: bool,
    pub require_wave32: bool,
    pub storage16: bool,
    pub ray_tracing: bool,
}

const RAY_EXTENSIONS: [&CStr; 3] = [
    khr::acceleration_structure::NAME,
    khr::ray_tracing_pipeline::NAME,
    khr::deferred_host_operations::NAME,
];

impl GpuContext {
    pub fn new(window: &Window) -> Result<Self> {
        unsafe {
            let entry = Entry::load().context("load Vulkan driver")?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"SkylineVice")
                .api_version(vk::API_VERSION_1_3);
            let names = window
                .vulkan_instance_extensions()?
                .into_iter()
                .map(CString::new)
                .collect::<Result<Vec<_>, _>>()?;
            let ptrs = names.iter().map(|n| n.as_ptr()).collect::<Vec<_>>();
            let info = vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_extension_names(&ptrs);
            let instance = entry
                .create_instance(&info, None)
                .context("create Vulkan 1.3 instance")?;
            let handle = match window.vulkan_create_surface(instance.handle()) {
                Ok(handle) => handle,
                Err(e) => {
                    instance.destroy_instance(None);
                    return Err(e.into());
                }
            };
            let loader = khr::surface::Instance::new(&entry, &instance);
            let surface = Arc::new(Surface {
                _entry: entry,
                instance,
                loader,
                handle,
            });
            let mut devices = surface.instance.enumerate_physical_devices()?;
            devices.sort_by_key(|&p| {
                surface
                    .instance
                    .get_physical_device_properties(p)
                    .device_type
                    != vk::PhysicalDeviceType::DISCRETE_GPU
            });
            let mut reasons = Vec::new();
            for physical in devices {
                match Self::open_device(surface.clone(), physical) {
                    Ok(gpu) => return Ok(gpu),
                    Err(e) => reasons.push(e.to_string()),
                }
            }
            bail!(
                "No suitable present-capable Vulkan 1.3 adapter: {}",
                reasons.join(", ")
            )
        }
    }

    fn open_device(surface: Arc<Surface>, physical: vk::PhysicalDevice) -> Result<Self> {
        unsafe {
            let instance = &surface.instance;
            let properties = instance.get_physical_device_properties(physical);
            ensure!(
                properties.api_version >= vk::API_VERSION_1_3,
                "requires Vulkan 1.3"
            );
            let mut sub = vk::PhysicalDeviceSubgroupProperties::default();
            let mut size = vk::PhysicalDeviceSubgroupSizeControlProperties::default();
            let mut props = vk::PhysicalDeviceProperties2::default()
                .push_next(&mut sub)
                .push_next(&mut size);
            instance.get_physical_device_properties2(physical, &mut props);
            let extensions = instance.enumerate_device_extension_properties(physical)?;
            let supports = |name| {
                extensions
                    .iter()
                    .any(|e| CStr::from_ptr(e.extension_name.as_ptr()) == name)
            };
            ensure!(supports(khr::swapchain::NAME), "missing swapchain");
            let needed = vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .enumerate()
                .find(|(i, f)| {
                    f.queue_flags.contains(needed)
                        && surface
                            .loader
                            .get_physical_device_surface_support(
                                physical,
                                *i as u32,
                                surface.handle,
                            )
                            .unwrap_or(false)
                })
                .map(|(i, _)| i as u32)
                .context("missing graphics/compute/present queue")?;
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default();
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
            let mut v11 = vk::PhysicalDeviceVulkan11Features::default();
            let mut accel = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
            let mut ray = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default();
            let ray_extensions = RAY_EXTENSIONS.iter().all(|n| supports(*n));
            let mut features = vk::PhysicalDeviceFeatures2::default()
                .push_next(&mut v13)
                .push_next(&mut v12)
                .push_next(&mut v11);
            if ray_extensions {
                features = features.push_next(&mut accel).push_next(&mut ray);
            }
            instance.get_physical_device_features2(physical, &mut features);
            ensure!(v13.synchronization2 != 0, "missing synchronization2");
            let require_wave32 = v13.subgroup_size_control != 0
                && size.min_subgroup_size <= 32
                && size.max_subgroup_size >= 32
                && size.max_compute_workgroup_subgroups >= 32
                && size
                    .required_subgroup_size_stages
                    .contains(vk::ShaderStageFlags::COMPUTE);
            let wave32 = (require_wave32 || sub.subgroup_size == 32)
                && sub.supported_stages.contains(vk::ShaderStageFlags::COMPUTE)
                && sub
                    .supported_operations
                    .contains(vk::SubgroupFeatureFlags::BASIC | vk::SubgroupFeatureFlags::BALLOT)
                && properties.limits.max_compute_work_group_invocations >= 1024
                && properties.limits.max_compute_work_group_size[0] >= 1024;
            let storage16 = v11.storage_buffer16_bit_access != 0;
            let ray_tracing = ray_extensions
                && v12.buffer_device_address != 0
                && accel.acceleration_structure != 0
                && ray.ray_tracing_pipeline != 0;
            let mut v11 = vk::PhysicalDeviceVulkan11Features::default()
                .storage_buffer16_bit_access(storage16);
            let mut v12 =
                vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(ray_tracing);
            let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
                .synchronization2(true)
                .subgroup_size_control(require_wave32);
            let mut accel = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
                .acceleration_structure(true);
            let mut ray = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default()
                .ray_tracing_pipeline(true);
            let mut exts = vec![khr::swapchain::NAME.as_ptr()];
            if ray_tracing {
                exts.extend(RAY_EXTENSIONS.map(|n| n.as_ptr()));
            }
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut info = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&exts)
                .push_next(&mut v11)
                .push_next(&mut v12)
                .push_next(&mut v13);
            if ray_tracing {
                info = info.push_next(&mut accel).push_next(&mut ray);
            }
            let device = instance.create_device(physical, &info, None)?;
            let queue = device.get_device_queue(family, 0);
            Ok(Self {
                instance: instance.clone(),
                owner: Arc::new(DeviceOwner {
                    device: device.clone(),
                    _surface: surface,
                }),
                physical,
                device,
                queue,
                family,
                properties,
                wave32,
                require_wave32,
                storage16,
                ray_tracing,
            })
        }
    }

    pub fn surface(&self) -> (&khr::surface::Instance, vk::SurfaceKHR) {
        let s = &self.owner._surface;
        (&s.loader, s.handle)
    }

    // One-shot submission for validation and startup work. Frame submissions have their own fences.
    pub fn submit(&self, record: impl FnOnce(vk::CommandBuffer) -> Result<()>) -> Result<()> {
        unsafe {
            let d = &self.device;
            let pool = d.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(self.family)
                    .flags(vk::CommandPoolCreateFlags::TRANSIENT),
                None,
            )?;
            let result = (|| -> Result<()> {
                let cmd = d.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )?[0];
                d.begin_command_buffer(
                    cmd,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )?;
                record(cmd)?;
                d.end_command_buffer(cmd)?;
                let fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
                let cmds = [cmd];
                let submit = vk::SubmitInfo::default().command_buffers(&cmds);
                let result = d
                    .queue_submit(self.queue, &[submit], fence)
                    .and_then(|_| d.wait_for_fences(&[fence], true, u64::MAX));
                d.destroy_fence(fence, None);
                Ok(result?)
            })();
            d.destroy_command_pool(pool, None);
            result
        }
    }

    pub fn buffer(
        &self,
        size: u64,
        usage: vk::BufferUsageFlags,
        memory: vk::MemoryPropertyFlags,
    ) -> Result<Buffer> {
        unsafe {
            ensure!(size > 0, "zero-sized buffer");
            let handle = self.device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let mut buffer = Buffer {
                owner: self.owner.clone(),
                handle,
                size,
                memory: vk::DeviceMemory::null(),
                flags: vk::MemoryPropertyFlags::empty(),
            };
            let req = self.device.get_buffer_memory_requirements(handle);
            let mem = self
                .instance
                .get_physical_device_memory_properties(self.physical);
            let (index, kind) = mem
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .filter(|(i, t)| {
                    req.memory_type_bits & (1 << i) != 0 && t.property_flags.contains(memory)
                })
                .max_by_key(|(_, t)| {
                    t.property_flags
                        .contains(vk::MemoryPropertyFlags::HOST_COHERENT)
                })
                .ok_or_else(|| anyhow!("no suitable memory for {memory:?}"))?;
            let mut flags = vk::MemoryAllocateFlagsInfo::default()
                .flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            let mut info = vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(index as u32);
            if usage.contains(vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS) {
                info = info.push_next(&mut flags);
            }
            buffer.memory = self.device.allocate_memory(&info, None)?;
            buffer.flags = kind.property_flags;
            self.device.bind_buffer_memory(handle, buffer.memory, 0)?;
            Ok(buffer)
        }
    }
}

pub struct Buffer {
    owner: Arc<DeviceOwner>,
    pub handle: vk::Buffer,
    pub size: u64,
    memory: vk::DeviceMemory,
    flags: vk::MemoryPropertyFlags,
}
impl Buffer {
    pub fn address(&self) -> u64 {
        unsafe {
            self.owner.device.get_buffer_device_address(
                &vk::BufferDeviceAddressInfo::default().buffer(self.handle),
            )
        }
    }
    fn map(&self, len: usize, write: bool, copy: impl FnOnce(*mut u8)) -> Result<()> {
        unsafe {
            ensure!(
                self.flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
                    && len as u64 <= self.size,
                "mapping outside a host-visible buffer"
            );
            let d = &self.owner.device;
            let data = d.map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?;
            let ranges = [vk::MappedMemoryRange::default()
                .memory(self.memory)
                .size(vk::WHOLE_SIZE)];
            let coherent = self.flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
            let result = (|| -> Result<()> {
                if !write && !coherent {
                    d.invalidate_mapped_memory_ranges(&ranges)?;
                }
                copy(data.cast());
                if write && !coherent {
                    d.flush_mapped_memory_ranges(&ranges)?;
                }
                Ok(())
            })();
            d.unmap_memory(self.memory);
            result
        }
    }
    pub fn write(&self, bytes: &[u8]) -> Result<()> {
        self.map(bytes.len(), true, |p| unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len())
        })
    }
    pub fn read(&self, bytes: &mut [u8]) -> Result<()> {
        self.map(bytes.len(), false, |p| unsafe {
            ptr::copy_nonoverlapping(p, bytes.as_mut_ptr(), bytes.len())
        })
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            self.owner.device.destroy_buffer(self.handle, None);
            if self.memory != vk::DeviceMemory::null() {
                self.owner.device.free_memory(self.memory, None);
            }
        }
    }
}
