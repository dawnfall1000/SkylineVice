use anyhow::{Context, Result};
use ash::{Device, vk};

use crate::vk_memory::{self, MemoryAllocation};

/// A buffer bound to a range of the device's shared sub-allocator
/// (`vk_memory`). Host-visible buffers use the block's persistent mapping.
pub struct OwnedBuffer {
    device: Device,
    buffer: vk::Buffer,
    // Dropped after `buffer` is destroyed (see `Drop`): returns the range.
    allocation: Option<MemoryAllocation>,
    size: vk::DeviceSize,
    usage: vk::BufferUsageFlags,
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
                allocation: None,
                size,
                usage,
            };
            resource.allocation = Some(
                vk_memory::allocate_buffer(device, memory, buffer, |requirements| {
                    anyhow::ensure!(
                        requirements.size <= max_allocation,
                        "renderer buffer requires {:#x} bytes, above allocation limit {max_allocation:#x}",
                        requirements.size
                    );
                    memory_type(memory, *requirements, flags).map(|(index, _)| index)
                })
                .context("allocate renderer buffer memory")?,
            );
            Ok(resource)
        }
    }

    fn allocation(&self) -> &MemoryAllocation {
        self.allocation
            .as_ref()
            .expect("renderer buffer memory is bound at creation")
    }

    fn mapped(&self) -> Result<*mut u8> {
        self.allocation()
            .mapped()
            .context("renderer buffer is not host visible")
    }

    /// # Safety
    /// The buffer must have no in-flight device reads or writes.
    pub unsafe fn zero(&mut self) -> Result<()> {
        let len = usize::try_from(self.size).context("renderer buffer is too large to zero")?;
        unsafe { self.initialize(len, |mapped| std::ptr::write_bytes(mapped, 0, len)) }
    }

    /// # Safety
    /// The buffer must have no in-flight device reads or writes.
    pub unsafe fn write_full(&mut self, bytes: &[u8]) -> Result<()> {
        anyhow::ensure!(
            bytes.len() as u64 == self.size,
            "incorrect renderer buffer input size"
        );
        unsafe { self.write_prefix(bytes) }
    }

    /// # Safety
    /// The buffer must have no in-flight device reads or writes.
    pub unsafe fn write_prefix(&mut self, bytes: &[u8]) -> Result<()> {
        anyhow::ensure!(
            bytes.len() as u64 <= self.size,
            "renderer buffer input exceeds allocation"
        );
        if bytes.is_empty() {
            return Ok(());
        }
        unsafe {
            self.initialize(bytes.len(), |mapped| {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, bytes.len())
            })
        }
    }

    unsafe fn initialize(&mut self, len: usize, write: impl FnOnce(*mut u8)) -> Result<()> {
        let mapped = self.mapped().context("map renderer buffer for initialization")?;
        write(mapped);
        unsafe { self.allocation().flush(&self.device, 0, len as u64) }
            .context("flush renderer buffer initialization")
    }

    pub fn handle(&self) -> vk::Buffer {
        self.buffer
    }

    /// Logical VkBuffer size, excluding any allocator padding.
    pub fn size(&self) -> vk::DeviceSize {
        self.size
    }

    pub fn usage(&self) -> vk::BufferUsageFlags {
        self.usage
    }

    /// Snapshot a host-authored upload range without reading guest staging memory.
    /// # Safety
    /// The range must be initialized by the host. No host or GPU writer may
    /// access it during this call. This is not a GPU readback path.
    pub unsafe fn copy_upload(&self, offset: u64, length: u64) -> Result<Vec<u8>> {
        let end = offset.checked_add(length).context("upload snapshot overflow")?;
        anyhow::ensure!(length > 0 && end <= self.size && end <= isize::MAX as u64,
            "upload snapshot outside buffer");
        let mapped = self.mapped()?;
        Ok(unsafe { std::slice::from_raw_parts(mapped.add(offset as usize), length as usize) }.to_vec())
    }

    /// # Safety
    /// This host-visible buffer's GPU writes must be visible.
    #[cfg(any(test, feature = "test-support"))]
    pub unsafe fn readback_matches(&self, expected: &[u8]) -> Result<bool> {
        anyhow::ensure!(
            expected.len() as u64 == self.size,
            "incorrect readback size"
        );
        let mapped = self.mapped()?;
        unsafe {
            self.allocation()
                .invalidate(&self.device, 0, expected.len() as u64)?;
            Ok(std::slice::from_raw_parts(mapped, expected.len()) == expected)
        }
    }

    /// The caller must order all host and device accesses and keep the owner
    /// alive until the last use of the mapping. The pointer is the persistent
    /// block mapping at this buffer's offset.
    pub unsafe fn map_coherent(&mut self) -> Result<*mut u8> {
        anyhow::ensure!(
            self.allocation().is_coherent(),
            "renderer buffer is not host coherent"
        );
        self.mapped().context("persistently map renderer buffer")
    }
}

impl Drop for OwnedBuffer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
        }
        // The range returns to its block once the buffer is gone.
        drop(self.allocation.take());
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
