//! Cold renderer-owned backing for the three post-default buffer roots.

use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::{Arc, Mutex};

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

// Only the title's selected serial chooses a lane. The native command bank
// and the swapchain have independent rotations.
fn root_lane(engine_serial: u32) -> usize {
    (engine_serial & 1) as usize
}

/// The slot lock serializes read issuance against writes. GPU users retain the
/// exact backing via the recording's native fence lease, not the whole ring.
struct RootSlot<T> {
    backing: Arc<T>,
    ready: bool,
}

impl<T> RootSlot<T> {
    fn new(backing: T) -> Self {
        Self { backing: Arc::new(backing), ready: false }
    }

    fn read(&self) -> Option<Arc<T>> {
        self.ready.then(|| Arc::clone(&self.backing))
    }

    fn write(&mut self, update: impl FnOnce(&mut T) -> Result<()>) -> Result<()> {
        let backing = Arc::get_mut(&mut self.backing)
            .context("frame root lane still has a recording/submission reader")?;
        self.ready = false;
        update(backing)?;
        self.ready = true;
        Ok(())
    }
}

type BackingPair = [Mutex<RootSlot<Backing>>; 2];

/// Keep the ring owner in the renderer; recordings retain individual reads.
pub(crate) struct PostDefaultRoots {
    first: BackingPair,
    second: BackingPair,
    third: BackingPair,
}

/// A selected CPU-initialized range and its precise lifetime token.
pub(crate) struct PostDefaultRootBinding {
    pub(crate) info: vk::DescriptorBufferInfo,
    lease: Arc<Backing>,
}

impl PostDefaultRootBinding {
    pub(crate) fn into_buffer_slice(self) -> crate::startup_reader_draws::BufferSlice {
        crate::startup_reader_draws::BufferSlice {
            buffer: self.info.buffer,
            offset: self.info.offset,
            range: self.info.range,
            lease: self.lease,
        }
    }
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

        let allocate_pair = |root: PostDefaultRoot| -> Result<BackingPair> {
            let size = root.layout().byte_len() as u64;
            let allocate = || unsafe { Backing::allocate(device, &memory, size, usage) }
                .map(|backing| Mutex::new(RootSlot::new(backing)));
            Ok([allocate()?, allocate()?])
        };
        let owner = Self {
            first: allocate_pair(PostDefaultRoot::First).context("allocate first default root")?,
            second: allocate_pair(PostDefaultRoot::Second)
                .context("allocate second default root")?,
            third: allocate_pair(PostDefaultRoot::Third).context("allocate third default root")?,
        };
        for serial in 0..2 {
            owner.write_full(PostDefaultRoot::Second, serial, &[0; 0x140])
                .context("initialize second default root")?;
        }
        Ok(Arc::new(owner))
    }

    fn backing(&self, root: PostDefaultRoot, slot: usize) -> &Mutex<RootSlot<Backing>> {
        let pair = match root {
            PostDefaultRoot::First => &self.first,
            PostDefaultRoot::Second => &self.second,
            PostDefaultRoot::Third => &self.third,
        };
        &pair[slot]
    }

    /// A selected backing remains absent until the actual CPU producer has
    /// finished that lane. Do not recover pending bytes from the other lane.
    pub(crate) fn binding(
        &self,
        root: PostDefaultRoot,
        engine_serial: u32,
    ) -> Result<Option<PostDefaultRootBinding>> {
        let slot = self.backing(root, root_lane(engine_serial)).lock()
            .ok().context("frame root lane lock poisoned")?;
        Ok(slot.read().map(|lease| PostDefaultRootBinding {
            info: vk::DescriptorBufferInfo::default()
                .buffer(lease.handle)
                .offset(0)
                .range(root.layout().byte_len() as u64),
            lease,
        }))
    }

    /// Publish an entire engine-produced payload. A rejected update never
    /// changes readiness, and a failed map/flush never exposes partial bytes.
    /// Call only after the actual root writer is quiescent and its range is
    /// proven; serial alone is not a GPU retirement receipt.
    pub(crate) fn write_full(
        &self,
        root: PostDefaultRoot,
        engine_serial: u32,
        bytes: &[u8],
    ) -> Result<()> {
        ensure!(bytes.len() == root.layout().byte_len(), "default root update has the wrong byte length");
        self.backing(root, root_lane(engine_serial)).lock()
            .ok().context("frame root lane lock poisoned")?
            .write(|backing| unsafe { backing.write(bytes) })
    }
}

struct Backing {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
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

    unsafe fn write(&mut self, bytes: &[u8]) -> Result<()> {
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
        result.context("flush default root memory")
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

#[cfg(test)]
mod rotating_root_lifetime {
    use super::*;

    #[test]
    fn rotating_root_lifetime_writes_selected_lane_only() {
        let mut ring = [RootSlot::new([0_u8; 4]), RootSlot::new([0_u8; 4])];
        let odd = root_lane(u32::MAX);
        assert_eq!(odd, 1);
        assert_eq!(root_lane(0), 0);
        assert!(ring[0].read().is_none());
        assert!(ring[1].read().is_none());
        ring[odd]
            .write(|dst| {
                *dst = [7; 4];
                Ok(())
            })
            .unwrap();
        assert_eq!(*ring[1].read().unwrap(), [7; 4]);
        assert!(ring[0].read().is_none());
        ring[0]
            .write(|dst| {
                *dst = [3; 4];
                Ok(())
            })
            .unwrap();
        assert_eq!(*ring[0].read().unwrap(), [3; 4]);
        assert_eq!(*ring[1].read().unwrap(), [7; 4]);
    }

    #[test]
    fn rotating_root_lifetime_retains_exact_backing_past_recording_drop() {
        let mut slot = RootSlot::new([0_u8; 4]);
        slot.write(|dst| {
            *dst = [4; 4];
            Ok(())
        })
        .unwrap();
        let recorded = slot.read().unwrap();
        let pending_fence = Arc::clone(&recorded);
        drop(recorded);
        assert!(
            slot.write(|_| panic!("a leased slot cannot enter its CPU writer"))
                .is_err()
        );
        assert_eq!(*pending_fence, [4; 4]);
        drop(pending_fence);
        slot.write(|dst| {
            *dst = [9; 4];
            Ok(())
        })
        .unwrap();
        assert_eq!(*slot.read().unwrap(), [9; 4]);
    }

    #[test]
    fn rotating_root_lifetime_failed_write_never_publishes_partial_data() {
        let mut slot = RootSlot::new([0_u8; 4]);
        slot.write(|dst| {
            *dst = [4; 4];
            Ok(())
        })
        .unwrap();
        assert!(
            slot.write(|dst| {
                dst[0] = 9;
                anyhow::bail!("flush failed")
            })
            .is_err()
        );
        assert!(slot.read().is_none());
        slot.write(|dst| {
            *dst = [7; 4];
            Ok(())
        })
        .unwrap();
        assert_eq!(*slot.read().unwrap(), [7; 4]);
    }
}
