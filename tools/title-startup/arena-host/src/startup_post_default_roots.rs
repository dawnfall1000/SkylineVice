//! Cold renderer-owned backing for the three post-default buffer roots.

use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PostDefaultRoot {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PostDefaultRootLayout {
    pub count: u32,
    pub stride: u32,
}

impl PostDefaultRootLayout {
    pub fn byte_len(self) -> usize {
        (self.count * self.stride) as usize
    }
}

impl PostDefaultRoot {
    pub fn layout(self) -> PostDefaultRootLayout {
        let (count, stride) = match self {
            Self::First => (1, 0x800),
            Self::Second => (1, 0x140),
            Self::Third => (3, 0xb4),
        };
        PostDefaultRootLayout { count, stride }
    }
}

/// Retain in the native renderer and in every recording/submission that
/// references a backing until cancellation or GPU completion.
pub(crate) struct PostDefaultRoots {
    first: [Backing; 2],
    second: [Backing; 2],
    third: [Backing; 2],
}

/// A selected, CPU-initialized byte range. The translated shader consumer owns
/// the descriptor type, binding and synchronization.
pub(crate) struct PostDefaultRootBinding<'a> {
    pub info: vk::DescriptorBufferInfo,
    pub layout: PostDefaultRootLayout,
    pub slot: usize,
    _owner: &'a PostDefaultRoots,
}

impl PostDefaultRoots {
    /// Construct all six backings using the active renderer device. The cold
    /// second root's two backings start with the verified 0x140-byte zero input.
    ///
    /// # Safety
    /// The physical device must belong to the instance and be the one used to
    /// create the device. Keep the device alive until the last owner drop.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<Arc<Self>> {
        let usage = vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER;
        unsafe { Self::create_with_usage(instance, physical, device, usage) }
    }

    unsafe fn create_with_usage(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        usage: vk::BufferUsageFlags,
    ) -> Result<Arc<Self>> {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let max_bytes = PostDefaultRoot::First.layout().byte_len() as u32;
        ensure!(
            limits.max_uniform_buffer_range >= max_bytes
                && limits.max_storage_buffer_range >= max_bytes,
            "renderer buffer range limits are too small for the cold default roots"
        );

        let allocate_pair = |root: PostDefaultRoot| -> Result<[Backing; 2]> {
            let size = root.layout().byte_len() as u64;
            let allocate = || unsafe { Backing::allocate(device, &memory, size, usage) };
            Ok([allocate()?, allocate()?])
        };
        let owner = Self {
            first: allocate_pair(PostDefaultRoot::First).context("allocate first default root")?,
            second: allocate_pair(PostDefaultRoot::Second)
                .context("allocate second default root")?,
            third: allocate_pair(PostDefaultRoot::Third).context("allocate third default root")?,
        };
        for backing in &owner.second {
            unsafe { backing.write(&[0; 0x140]) }.context("initialize second default root")?;
        }
        Ok(Arc::new(owner))
    }

    fn backing(&self, root: PostDefaultRoot, slot: usize) -> &Backing {
        let pair = match root {
            PostDefaultRoot::First => &self.first,
            PostDefaultRoot::Second => &self.second,
            PostDefaultRoot::Third => &self.third,
        };
        &pair[slot]
    }

    /// The serial belongs to the engine caller. A freshly allocated first or
    /// third backing remains unavailable until its CPU producer writes it.
    pub(crate) fn binding(
        &self,
        root: PostDefaultRoot,
        engine_serial: u32,
    ) -> Option<PostDefaultRootBinding<'_>> {
        let slot = (engine_serial % 2) as usize;
        let backing = self.backing(root, slot);
        backing.initialized.load(Ordering::Acquire).then(|| {
            let layout = root.layout();
            PostDefaultRootBinding {
                info: vk::DescriptorBufferInfo::default()
                    .buffer(backing.handle)
                    .offset(0)
                    .range(layout.byte_len() as u64),
                layout,
                slot,
                _owner: self,
            }
        })
    }

    /// Publish an entire CPU-produced range for the selected backing.
    ///
    /// # Safety
    /// The caller must exclusively own the backing for this update. Wait for
    /// all previous users of the slot to retire and order the host write before
    /// the next GPU consumer. Serial parity alone cannot establish retirement.
    pub(crate) unsafe fn write_full(
        &self,
        root: PostDefaultRoot,
        engine_serial: u32,
        bytes: &[u8],
    ) -> Result<()> {
        ensure!(
            bytes.len() == root.layout().byte_len(),
            "default root update has the wrong byte length"
        );
        unsafe {
            self.backing(root, (engine_serial % 2) as usize)
                .write(bytes)
        }
    }
}

struct Backing {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
    initialized: AtomicBool,
}

impl Backing {
    unsafe fn allocate(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self> {
        let handle = unsafe {
            device.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(usage),
                None,
            )
        }
        .context("create default root buffer")?;
        let mut backing = Self {
            device: device.clone(),
            handle,
            memory: vk::DeviceMemory::null(),
            coherent: false,
            initialized: AtomicBool::new(false),
        };
        let requirements = unsafe { device.get_buffer_memory_requirements(handle) };
        let (index, memory_type) = memory.memory_types[..memory.memory_type_count as usize]
            .iter()
            .enumerate()
            .filter(|(index, memory_type)| {
                requirements.memory_type_bits & (1 << index) != 0
                    && memory_type
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
            })
            .max_by_key(|(_, memory_type)| {
                memory_type
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::HOST_COHERENT)
            })
            .context("no host-visible memory for default root buffer")?;
        backing.coherent = memory_type
            .property_flags
            .contains(vk::MemoryPropertyFlags::HOST_COHERENT);
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(handle);
        backing.memory = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index as u32)
                    .push_next(&mut dedicated),
                None,
            )
        }
        .context("allocate default root memory")?;
        unsafe { device.bind_buffer_memory(handle, backing.memory, 0) }
            .context("bind default root memory")?;
        Ok(backing)
    }

    unsafe fn write(&self, bytes: &[u8]) -> Result<()> {
        self.initialized.store(false, Ordering::Release);
        let pointer = unsafe {
            self.device
                .map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
        }
        .context("map default root memory")?;
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast(), bytes.len()) };
        let result = if self.coherent {
            Ok(())
        } else {
            unsafe {
                self.device
                    .flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(self.memory)
                        .size(vk::WHOLE_SIZE)])
            }
        };
        unsafe { self.device.unmap_memory(self.memory) };
        result.context("flush default root memory")?;
        self.initialized.store(true, Ordering::Release);
        Ok(())
    }
}

impl Drop for Backing {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}
