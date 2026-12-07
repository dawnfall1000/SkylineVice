//! Persistent G5 buffer slices. The renderer owns the slabs; the last slice
//! lease (root, alias, or retained GPU recording) returns its reserved range.
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Class {
    DeviceStorage,
    HostStorage,
    HostRecord,
}

impl Class {
    fn flags(self) -> vk::MemoryPropertyFlags {
        match self {
            Self::DeviceStorage => vk::MemoryPropertyFlags::DEVICE_LOCAL,
            _ => vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        }
    }

    fn usage(self) -> vk::BufferUsageFlags {
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST;
        if self == Self::HostRecord {
            usage
                | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
        } else {
            usage
        }
    }

    fn slab_bytes(self) -> u64 {
        match self {
            Self::HostStorage => 8 << 20,
            Self::DeviceStorage => 32 << 20,
            Self::HostRecord => 2 << 20,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    pub(super) max_storage_buffer_range: u64,
    pub(super) max_memory_allocation_size: u64,
    pub(super) max_buffer_size: Option<u64>,
    pub(super) storage_alignment: u64,
    pub(super) texel_alignment: u64,
}

impl Limits {
    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        let mut maintenance3 = vk::PhysicalDeviceMaintenance3Properties::default();
        let mut maintenance4 = vk::PhysicalDeviceMaintenance4Properties::default();
        // SAFETY: the physical device belongs to this Vulkan instance.
        let api = unsafe { instance.get_physical_device_properties(physical) }.api_version;
        let has4 = vk::api_version_major(api) > 1 || vk::api_version_minor(api) >= 3;
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance3);
        if has4 {
            properties = properties.push_next(&mut maintenance4);
        }
        unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
        let limits = properties.properties.limits;
        Self {
            max_storage_buffer_range: u64::from(limits.max_storage_buffer_range),
            max_memory_allocation_size: maintenance3.max_memory_allocation_size,
            max_buffer_size: has4.then_some(maintenance4.max_buffer_size),
            storage_alignment: limits.min_storage_buffer_offset_alignment,
            texel_alignment: limits.min_texel_buffer_offset_alignment,
        }
    }

    pub(super) fn check(self, range: u64) -> Result<()> {
        ensure!(range != 0, "zero-sized G5 buffer");
        ensure!(
            range <= self.max_storage_buffer_range,
            "G5 descriptor range {range:#x} exceeds maxStorageBufferRange {:#x}",
            self.max_storage_buffer_range
        );
        Ok(())
    }

    fn layout(self, class: Class, range: u64) -> Result<(u64, u64)> {
        self.check(range)?;
        // Stock bit 8 rounds backing size and alignment to 0x80. This also
        // covers the dword alignment of the transfer operations. Vulkan offset
        // limits are powers of two, so max preserves all those alignments.
        let mut align = self.storage_alignment.max(0x80);
        if class == Class::HostRecord {
            align = align.max(self.texel_alignment);
        }
        let reserved = range
            .checked_next_multiple_of(align)
            .context("G5 slice size overflow")?;
        let max_capacity = self
            .max_memory_allocation_size
            .min(self.max_buffer_size.unwrap_or(u64::MAX))
            .min(isize::MAX as u64);
        let max_capacity = max_capacity / align * align;
        ensure!(
            reserved <= max_capacity,
            "G5 slice {reserved:#x} exceeds slab limit {max_capacity:#x}"
        );
        let target = class
            .slab_bytes()
            .checked_next_multiple_of(align)
            .context("G5 slab size overflow")?;
        Ok((reserved, target.min(max_capacity).max(reserved)))
    }
}

struct Slab {
    class: Class,
    // Renderer retirement can explicitly take and drop Vulkan storage after
    // queue idle, even if a stray CPU Arc only drops later. That Arc can never
    // call into the destroyed device. Users are quiescent during retirement.
    buffer: Mutex<Option<OwnedBuffer>>,
    live: AtomicBool,
    handle: vk::Buffer,
    mapped: usize,
    free: Mutex<BTreeMap<u64, u64>>,
    texel_capability: Mutex<Option<Arc<()>>>,
}

impl Slab {
    fn reserve(self: &Arc<Self>, reserved: u64, range: u64) -> Option<BufferSlice> {
        let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        let (&offset, &bytes) = free.iter().find(|&(_, &bytes)| bytes >= reserved)?;
        free.remove(&offset);
        if bytes > reserved {
            free.insert(offset + reserved, bytes - reserved);
        }
        Some(BufferSlice {
            slab: self.clone(),
            offset,
            reserved,
            range,
        })
    }

    fn release(&self, mut offset: u64, mut size: u64) {
        let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((&before, &bytes)) = free.range(..offset).next_back() {
            if before + bytes == offset {
                free.remove(&before);
                offset = before;
                size += bytes;
            }
        }
        let end = offset + size;
        if let Some(bytes) = free.remove(&end) {
            size += bytes;
        }
        free.insert(offset, size);
    }

    fn retire(&self) {
        self.live.store(false, Ordering::Release);
        self.texel_capability
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        self.buffer.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}

pub(crate) struct BufferSlice {
    slab: Arc<Slab>,
    offset: u64,
    reserved: u64,
    range: u64,
}

impl BufferSlice {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        let handle = if self.slab.live.load(Ordering::Acquire) {
            self.slab.handle
        } else {
            vk::Buffer::null()
        };
        vk::DescriptorBufferInfo::default()
            .buffer(handle)
            .offset(self.offset)
            .range(self.range)
    }

    pub(crate) fn host_ptr(&self) -> usize {
        if self.slab.mapped == 0 || !self.slab.live.load(Ordering::Acquire) {
            0
        } else {
            self.slab.mapped + self.offset as usize
        }
    }

    /// Persistent host mapping of `buffer[offset]` while the slab is live, and whether its
    /// memory type is HOST_COHERENT. Slabs are only ever mapped through
    /// `OwnedBuffer::map_coherent`, which refuses non-coherent memory, so a mapped slice
    /// is coherent by construction; the flag is still taken from the slab class so a
    /// future non-coherent host class cannot silently claim it. `None`: device-local
    /// class or a slab already taken by renderer retirement.
    pub(crate) fn host_mapping(&self) -> Option<(usize, bool)> {
        let host = self.host_ptr();
        (host != 0).then(|| {
            (
                host,
                self.slab
                    .class
                    .flags()
                    .contains(vk::MemoryPropertyFlags::HOST_COHERENT),
            )
        })
    }

    fn initialize(&mut self, seed: &[u8], zero: bool) {
        let dst = self.host_ptr() as *mut u8;
        // SAFETY: allocation reserved a disjoint, coherent range, not yet
        // published to CPU or GPU users. reserve validates the seed length.
        unsafe {
            if zero {
                dst.write_bytes(0, self.range as usize);
            }
            if !seed.is_empty() {
                std::ptr::copy_nonoverlapping(seed.as_ptr(), dst, seed.len());
            }
        }
    }
}

impl Drop for BufferSlice {
    fn drop(&mut self) {
        self.slab.release(self.offset, self.reserved);
    }
}

#[derive(Default)]
pub(crate) struct SlicePool {
    slabs: Vec<Arc<Slab>>,
    properties: Option<(Limits, vk::PhysicalDeviceMemoryProperties)>,
}

impl SlicePool {
    /// Call with the renderer locked (or an isolated fixture device). This
    /// pool is never moved between logical devices; retire before destruction.
    pub(crate) fn allocate(
        &mut self,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        class: Class,
        range: u64,
        seed: &[u8],
    ) -> Result<BufferSlice> {
        ensure!(seed.len() as u64 <= range, "G5 seed exceeds logical range");
        ensure!(
            class != Class::DeviceStorage || seed.is_empty(),
            "cannot seed a device-local slice"
        );
        let (limits, memory) = self.properties.get_or_insert_with(|| {
            (Limits::query(instance, physical), unsafe {
                instance.get_physical_device_memory_properties(physical)
            })
        });
        let (reserved, capacity) = limits.layout(class, range)?;
        let mut slice = if let Some(slice) = self
            .slabs
            .iter()
            .filter(|slab| slab.class == class)
            .find_map(|slab| slab.reserve(reserved, range))
        {
            slice
        } else {
            let mut buffer = unsafe {
                OwnedBuffer::allocate_limited(
                    device,
                    memory,
                    capacity,
                    class.usage(),
                    class.flags(),
                    limits.max_memory_allocation_size,
                )
            }
            .context("allocate G5 slab")?;
            let mapped = if class != Class::DeviceStorage {
                let mapped = unsafe { buffer.map_coherent() }.context("map G5 slab")?;
                ensure!(!mapped.is_null(), "Vulkan mapped G5 slab to null");
                mapped as usize
            } else {
                0
            };
            let handle = buffer.handle();
            let marker = if class == Class::HostRecord {
                let token = Arc::new(());
                let owner: Arc<dyn Send + Sync> = token.clone();
                crate::startup_texel_views::mark_texel_capable(handle, Arc::downgrade(&owner));
                Some(token)
            } else {
                None
            };
            let slab = Arc::new(Slab {
                class,
                buffer: Mutex::new(Some(buffer)),
                live: AtomicBool::new(true),
                handle,
                mapped,
                free: Mutex::new(BTreeMap::from([(0, capacity)])),
                texel_capability: Mutex::new(marker),
            });
            let slice = slab
                .reserve(reserved, range)
                .context("fresh G5 slab cannot fit request")?;
            let prior = self.slabs.iter().filter(|slab| slab.class == class).count();
            self.slabs.push(slab);
            if prior < 2 {
                eprintln!(
                    "SkylineVice G5 {class:?} slab {}: {capacity:#x} bytes",
                    prior + 1
                );
            }
            slice
        };
        // Normal roots preserve the stock prefix-only write, including the
        // uninitialized logical tail. Native record roots retain their prior
        // explicit zero-before-seed behavior, even when reusing old memory.
        slice.initialize(seed, class == Class::HostRecord);
        Ok(slice)
    }

    /// After frame/alias retirement and device idle, before vkDestroyDevice.
    pub(crate) fn retire(&mut self) {
        for slab in self.slabs.drain(..) {
            slab.retire();
        }
        self.properties = None;
    }
}
