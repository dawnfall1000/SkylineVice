use anyhow::{Context, Result};
use ash::{Device, vk};

use crate::vk_memory::{self, MemoryAllocation};

fn check_write_range(size: u64, offset: u64, len: usize) -> Result<()> {
    let end = offset
        .checked_add(u64::try_from(len)?)
        .context("renderer buffer write overflow")?;
    anyhow::ensure!(end <= size, "renderer buffer input exceeds allocation");
    anyhow::ensure!(end <= isize::MAX as u64, "renderer buffer write exceeds host address range");
    Ok(())
}

/// Creation usage and creating owner of every live `OwnedBuffer`, keyed by raw
/// `VkBuffer` handle, so descriptor writers can check the usage the driver
/// validates (`VUID-VkWriteDescriptorSet-descriptorType-00325/00326/00331`).
static CREATED: std::sync::Mutex<Option<std::collections::HashMap<u64, (u32, &'static std::panic::Location<'static>, u64)>>> =
    std::sync::Mutex::new(None);

fn register_created(buffer: vk::Buffer, usage: vk::BufferUsageFlags, at: &'static std::panic::Location<'static>, size: u64) {
    use ash::vk::Handle;
    if let Ok(mut map) = CREATED.lock() {
        map.get_or_insert_with(Default::default).insert(buffer.as_raw(), (usage.as_raw(), at, size));
    }
}

fn unregister_created(buffer: vk::Buffer) {
    use ash::vk::Handle;
    if let Ok(mut map) = CREATED.lock() {
        if let Some(map) = map.as_mut() {
            map.remove(&buffer.as_raw());
        }
    }
}

/// Creation usage and `file:line` of the creating call for a live `OwnedBuffer`
/// handle; `None` for buffers created by other owners.
/// Live `OwnedBuffer` bytes grouped by creating call site, largest first (memory-growth report).
pub fn live_buffer_report(top: usize) -> String {
    let Ok(map) = CREATED.lock() else { return "buffer registry poisoned".into() };
    let mut by: std::collections::HashMap<(&'static str, u32), (u64, u64)> = Default::default();
    for (_, at, size) in map.iter().flat_map(|m| m.values()) {
        let e = by.entry((at.file(), at.line())).or_default();
        e.0 += 1;
        e.1 += size;
    }
    let mut rows: Vec<_> = by.into_iter().collect();
    rows.sort_by(|a, b| b.1.1.cmp(&a.1.1));
    let total: u64 = rows.iter().map(|r| r.1.1).sum();
    let mut out = format!("live OwnedBuffers {} MiB in {} sites:", total >> 20, rows.len());
    for ((file, line), (count, bytes)) in rows.into_iter().take(top) {
        out.push_str(&format!(" [{file}:{line} x{count} {} MiB]", bytes >> 20));
    }
    out
}

pub fn created_usage(buffer: vk::Buffer) -> Option<(vk::BufferUsageFlags, String)> {
    use ash::vk::Handle;
    let map = CREATED.lock().ok()?;
    let (raw, at, _) = map.as_ref()?.get(&buffer.as_raw())?;
    Some((vk::BufferUsageFlags::from_raw(*raw), format!("{}:{}", at.file(), at.line())))
}

/// Usage bit a buffer descriptor of type `ty` requires, if `ty` is a buffer type.
pub fn required_buffer_usage(ty: vk::DescriptorType) -> Option<vk::BufferUsageFlags> {
    match ty {
        vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC => {
            Some(vk::BufferUsageFlags::UNIFORM_BUFFER)
        }
        vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::STORAGE_BUFFER_DYNAMIC => {
            Some(vk::BufferUsageFlags::STORAGE_BUFFER)
        }
        _ => None,
    }
}

/// Refusal text when the buffer's creation usage lacks what `ty` needs, naming
/// the creating owner. `Ok` for unknown (foreign) buffers and non-buffer types.
pub fn check_descriptor_usage(buffer: vk::Buffer, ty: vk::DescriptorType) -> std::result::Result<(), String> {
    let Some(need) = required_buffer_usage(ty) else { return Ok(()) };
    let Some((usage, owner)) = created_usage(buffer) else { return Ok(()) };
    if usage.contains(need) {
        Ok(())
    } else {
        Err(format!("buffer {buffer:?} created by {owner} with usage {usage:?} lacks {need:?} for {ty:?}"))
    }
}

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
    #[track_caller]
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
    #[track_caller]
    pub unsafe fn allocate_limited(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        flags: vk::MemoryPropertyFlags,
        max_allocation: vk::DeviceSize,
    ) -> Result<Self> {
        let created_at = std::panic::Location::caller();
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
            register_created(buffer, usage, created_at, size);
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
        unsafe { self.initialize(0, len, |mapped| std::ptr::write_bytes(mapped, 0, len)) }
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
        unsafe { self.write_range(0, bytes) }
    }

    /// Write only the supplied bytes at a buffer-relative offset. Gaps between
    /// writes retain their previous contents and may remain uninitialized.
    ///
    /// # Safety
    /// The buffer must have no in-flight device reads or writes. The source
    /// must not overlap the destination. Exclude concurrent host accesses to
    /// the affected range, including any non-coherent atoms being flushed.
    pub unsafe fn write_range(&mut self, offset: u64, bytes: &[u8]) -> Result<()> {
        unsafe {
            self.initialize(offset, bytes.len(), |mapped| {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, bytes.len())
            })
        }
    }

    unsafe fn initialize(&mut self, offset: u64, len: usize, write: impl FnOnce(*mut u8)) -> Result<()> {
        check_write_range(self.size, offset, len)?;
        if len == 0 {
            return Ok(());
        }
        let mapped = self.mapped().context("map renderer buffer for initialization")?;
        write(unsafe { mapped.add(offset as usize) });
        unsafe { self.allocation().flush(&self.device, offset, len as u64) }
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
        unregister_created(self.buffer);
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
            // Equally coherent host buffers can use system RAM, leaving the
            // device-local heap available for images and GPU-only buffers.
            let host = required.contains(vk::MemoryPropertyFlags::HOST_VISIBLE);
            (
                host && ty.property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT),
                host && !ty.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL),
            )
        })
        .map(|(index, ty)| (index as u32, ty.property_flags))
        .context("no compatible Vulkan resource memory type")
}

#[cfg(test)]
mod tests {
    use ash::vk::{MemoryPropertyFlags as Flags, MemoryRequirements, PhysicalDeviceMemoryProperties};

    fn discrete_memory() -> PhysicalDeviceMemoryProperties {
        let mut memory = PhysicalDeviceMemoryProperties::default();
        memory.memory_heap_count = 2;
        memory.memory_type_count = 5;
        let coherent = Flags::HOST_VISIBLE | Flags::HOST_COHERENT;
        memory.memory_types[1].property_flags = Flags::DEVICE_LOCAL;
        memory.memory_types[2].property_flags = coherent;
        memory.memory_types[2].heap_index = 1;
        memory.memory_types[3].property_flags = coherent | Flags::HOST_CACHED;
        memory.memory_types[3].heap_index = 1;
        memory.memory_types[4].property_flags = coherent | Flags::DEVICE_LOCAL;
        memory
    }

    #[test]
    fn memory_type_prefers_system_ram_for_equally_coherent_host_buffers() {
        let mut memory = discrete_memory();
        let req = MemoryRequirements::default().memory_type_bits(0b11110);
        assert_eq!(super::memory_type(&memory, req, Flags::HOST_VISIBLE).unwrap().0, 3);
        memory.memory_types[2].property_flags = Flags::HOST_VISIBLE;
        memory.memory_types[3].property_flags = Flags::HOST_VISIBLE | Flags::HOST_CACHED;
        assert_eq!(super::memory_type(&memory, req, Flags::HOST_VISIBLE).unwrap().0, 4);
    }

    #[test]
    fn memory_type_honors_allowed_types_and_explicit_device_local() {
        let memory = discrete_memory();
        let req = MemoryRequirements::default().memory_type_bits(0b10110);
        let local_host = Flags::HOST_VISIBLE | Flags::DEVICE_LOCAL;
        assert_eq!(super::memory_type(&memory, req, Flags::HOST_VISIBLE).unwrap().0, 2);
        assert_eq!(super::memory_type(&memory, req, local_host).unwrap().0, 4);
        assert!(super::memory_type(&memory, req.memory_type_bits(0b00110), local_host).is_err());
    }

    #[test]
    fn memory_type_preserves_last_compatible_choice_without_host_request() {
        let memory = discrete_memory();
        let req = MemoryRequirements::default().memory_type_bits(0b11110);
        assert_eq!(super::memory_type(&memory, req, Flags::DEVICE_LOCAL).unwrap().0, 4);
        assert_eq!(super::memory_type(&memory, req, Flags::empty()).unwrap().0, 4);
    }

    #[test]
    fn descriptor_usage_names_creator_and_refuses_missing_bit() {
        use ash::vk::{self, Handle};
        let buffer = vk::Buffer::from_raw(0xAA4_0001);
        let at = std::panic::Location::caller();
        super::register_created(buffer, vk::BufferUsageFlags::UNIFORM_BUFFER, at, 256);
        let why = super::check_descriptor_usage(buffer, vk::DescriptorType::STORAGE_BUFFER).unwrap_err();
        assert!(why.contains("vk_buffers.rs"), "{why}");
        assert!(why.contains("UNIFORM_BUFFER"), "{why}");
        assert!(super::check_descriptor_usage(buffer, vk::DescriptorType::UNIFORM_BUFFER).is_ok());
        assert!(super::check_descriptor_usage(buffer, vk::DescriptorType::SAMPLED_IMAGE).is_ok());
        assert!(super::check_descriptor_usage(vk::Buffer::from_raw(0xAA4_0002), vk::DescriptorType::STORAGE_BUFFER).is_ok());
        super::unregister_created(buffer);
        assert!(super::check_descriptor_usage(buffer, vk::DescriptorType::STORAGE_BUFFER).is_ok());
    }

    use super::check_write_range;

    #[test]
    fn sparse_write_accepts_exact_end_and_empty_tail() {
        assert!(check_write_range(64, 0, 64).is_ok());
        assert!(check_write_range(64, 48, 16).is_ok());
        assert!(check_write_range(64, 64, 0).is_ok());
        assert!(check_write_range(64, 65, 0).is_err());
        assert!(check_write_range(64, 48, 17).is_err());
    }

    #[test]
    fn sparse_write_rejects_wrapping_or_unaddressable_ranges() {
        assert!(check_write_range(u64::MAX, u64::MAX - 1, 2).is_err());
        assert!(check_write_range(u64::MAX, isize::MAX as u64, 1).is_err());
    }
}
