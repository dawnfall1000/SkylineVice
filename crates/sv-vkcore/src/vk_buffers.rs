use anyhow::{Context, Result};
use ash::{Device, vk};

pub struct OwnedBuffer {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
    persistently_mapped: bool,
    size: vk::DeviceSize,
}

impl OwnedBuffer {
    pub unsafe fn allocate(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<Self> {
        unsafe { Self::allocate_limited(device, memory, size, usage, flags, u64::MAX) }
    }

    /// Like `allocate`, but reject the driver's actual memory requirement before
    /// allocating, not just the requested VkBuffer size.
    ///
    /// # Safety
    /// `memory` must describe the physical device of `device`; the device must
    /// stay alive until the returned buffer is dropped.
    pub unsafe fn allocate_limited(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        flags: vk::MemoryPropertyFlags,
        max_allocation: vk::DeviceSize,
    ) -> Result<Self> {
        unsafe {
            let buffer = device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .context("create renderer buffer")?;
            let mut resource = Self {
                device: device.clone(),
                buffer,
                memory: vk::DeviceMemory::null(),
                coherent: false,
                persistently_mapped: false,
                size,
            };
            let requirements = device.get_buffer_memory_requirements(buffer);
            anyhow::ensure!(
                requirements.size <= max_allocation,
                "renderer buffer requires {:#x} bytes, above allocation limit {max_allocation:#x}",
                requirements.size
            );
            let (index, properties) = memory_type(memory, requirements, flags)?;
            resource.coherent = properties.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(buffer);
            resource.memory = device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(index)
                        .push_next(&mut dedicated),
                    None,
                )
                .context("allocate renderer buffer memory")?;
            device
                .bind_buffer_memory(buffer, resource.memory, 0)
                .context("bind renderer buffer memory")?;
            Ok(resource)
        }
    }

    /// # Safety
    /// The buffer must be unmapped and have no in-flight device reads or writes.
    pub unsafe fn zero(&mut self) -> Result<()> {
        let len = usize::try_from(self.size).context("renderer buffer is too large to zero")?;
        unsafe { self.initialize(|mapped| std::ptr::write_bytes(mapped, 0, len)) }
    }

    /// # Safety
    /// The buffer must be unmapped and have no in-flight device reads or writes.
    pub unsafe fn write_full(&mut self, bytes: &[u8]) -> Result<()> {
        anyhow::ensure!(
            bytes.len() as u64 == self.size,
            "incorrect renderer buffer input size"
        );
        unsafe { self.write_prefix(bytes) }
    }

    /// # Safety
    /// The buffer must be unmapped and have no in-flight device reads or writes.
    pub unsafe fn write_prefix(&mut self, bytes: &[u8]) -> Result<()> {
        anyhow::ensure!(
            bytes.len() as u64 <= self.size,
            "renderer buffer input exceeds allocation"
        );
        if bytes.is_empty() {
            return Ok(());
        }
        unsafe {
            self.initialize(|mapped| {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, bytes.len())
            })
        }
    }

    unsafe fn initialize(&mut self, write: impl FnOnce(*mut u8)) -> Result<()> {
        unsafe {
            let mapped = self
                .device
                .map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
                .context("map renderer buffer for initialization")?;
            write(mapped.cast());
            let result = if self.coherent {
                Ok(())
            } else {
                self.device
                    .flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(self.memory)
                        .size(vk::WHOLE_SIZE)])
            };
            self.device.unmap_memory(self.memory);
            result.context("flush renderer buffer initialization")
        }
    }

    pub fn handle(&self) -> vk::Buffer {
        self.buffer
    }

    /// # Safety
    /// This host-visible buffer must be unmapped and its GPU writes visible.
    #[cfg(any(test, feature = "test-support"))]
    pub unsafe fn readback_matches(&self, expected: &[u8]) -> Result<bool> {
        anyhow::ensure!(
            expected.len() as u64 == self.size,
            "incorrect readback size"
        );
        unsafe {
            let mapped = self.device.map_memory(
                self.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;
            let result = (|| {
                if !self.coherent {
                    self.device.invalidate_mapped_memory_ranges(&[
                        vk::MappedMemoryRange::default()
                            .memory(self.memory)
                            .size(vk::WHOLE_SIZE),
                    ])?;
                }
                Ok(std::slice::from_raw_parts(mapped.cast::<u8>(), expected.len()) == expected)
            })();
            self.device.unmap_memory(self.memory);
            result
        }
    }

    /// The caller must order all host and device accesses and keep the owner
    /// alive until the last use of the mapping.
    pub unsafe fn map_coherent(&mut self) -> Result<*mut u8> {
        anyhow::ensure!(self.coherent, "renderer buffer is not host coherent");
        anyhow::ensure!(
            !self.persistently_mapped,
            "renderer buffer is already mapped"
        );
        let pointer = unsafe {
            self.device
                .map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
        }
        .context("persistently map renderer buffer")?;
        self.persistently_mapped = true;
        Ok(pointer.cast())
    }
}

impl Drop for OwnedBuffer {
    fn drop(&mut self) {
        unsafe {
            if self.persistently_mapped {
                self.device.unmap_memory(self.memory);
            }
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

pub fn memory_type(
    memory: &vk::PhysicalDeviceMemoryProperties,
    requirements: vk::MemoryRequirements,
    required: vk::MemoryPropertyFlags,
) -> Result<(u32, vk::MemoryPropertyFlags)> {
    memory
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .filter(|(index, ty)| {
            let disallowed = vk::MemoryPropertyFlags::PROTECTED
                | vk::MemoryPropertyFlags::LAZILY_ALLOCATED
                | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD;
            requirements.memory_type_bits & (1 << index) != 0
                && ty.property_flags.contains(required)
                && !ty.property_flags.intersects(disallowed)
        })
        .max_by_key(|(_, ty)| {
            required.contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
                && ty
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::HOST_COHERENT)
        })
        .map(|(index, ty)| (index as u32, ty.property_flags))
        .context("no compatible Vulkan resource memory type")
}
