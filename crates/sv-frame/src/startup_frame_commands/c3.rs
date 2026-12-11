//! Recording-bank C3 uploads. No renderer allocator or pool is consulted on this path.
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

const BLOCK_BYTES: u64 = 256 * 1024;

pub struct C3Slice {
    pub buffer: vk::Buffer,
    pub offset: u64,
    pub range: u64,
    pub lease: Arc<dyn Send + Sync>,
}

pub(super) struct C3Config {
    pub memory: vk::PhysicalDeviceMemoryProperties,
    pub alignment: u64,
    pub max_range: u64,
}

#[derive(Default)]
pub(super) struct C3Bank {
    blocks: Vec<Arc<Block>>,
    current: usize,
    end: u64,
}

impl C3Bank {
    pub fn retire(&mut self) {
        // A table/descriptor snapshot may still hold a slice after the fence. Such a block
        // must never be overwritten; detach it and let the last lease destroy it instead.
        self.blocks.retain_mut(|block| Arc::get_mut(block).is_some());
        self.current = 0;
        self.end = 0;
    }

    pub fn upload(&mut self, device: &Device, cfg: &C3Config, bytes: &[u8]) -> Result<C3Slice> {
        let requested = bytes.len() as u64;
        let range = requested.checked_add(15).context("C3 slice size overflow")? & !15;
        ensure!(range != 0 && range <= cfg.max_range,
            "C3 slice range {range:#x} exceeds supported range 1..={:#x}", cfg.max_range);
        loop {
            if self.current == self.blocks.len() {
                self.blocks.push(Arc::new(Block::new(device, &cfg.memory, BLOCK_BYTES.max(range))?));
            }
            let block = &self.blocks[self.current];
            if let Some((offset, end)) = reserve(self.end, cfg.alignment, range, block.size) {
                // Only this bank writes. These bytes were either never used in this recording,
                // or retired by its fence with no surviving leases. Coherent host writes are
                // made visible by queue submission; do not overwrite on prefix resume.
                unsafe {
                    let dst = block.mapped.cast::<u8>().add(offset as usize);
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                    std::ptr::write_bytes(dst.add(bytes.len()), 0, (range - requested) as usize);
                }
                self.end = end;
                return Ok(C3Slice { buffer: block.buffer, offset, range, lease: block.clone() });
            }
            self.current += 1;
            self.end = 0;
        }
    }
}

fn reserve(cursor: u64, align: u64, range: u64, capacity: u64) -> Option<(u64, u64)> {
    let offset = cursor.checked_add(align - 1)? & !(align - 1);
    let end = offset.checked_add(range)?;
    (end <= capacity).then_some((offset, end))
}

struct Block {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: *mut std::ffi::c_void,
    size: u64,
}

// Mapping access is private to the bank, serialized by &mut C3Bank. Shared leases
// provide no pointer access and can only defer destruction.
unsafe impl Send for Block {}
unsafe impl Sync for Block {}

impl Block {
    fn new(device: &Device, properties: &vk::PhysicalDeviceMemoryProperties, size: u64) -> Result<Self> {
        unsafe {
            let buffer = device.create_buffer(&vk::BufferCreateInfo::default().size(size)
                .usage(vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER), None)
                .context("create recording C3 buffer")?;
            let mut block = Self { device: device.clone(), buffer, memory: vk::DeviceMemory::null(),
                mapped: std::ptr::null_mut(), size };
            let req = device.get_buffer_memory_requirements(buffer);
            let flags = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let excluded = vk::MemoryPropertyFlags::PROTECTED | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD;
            let ty = properties.memory_types_as_slice().iter().enumerate()
                .position(|(i, ty)| req.memory_type_bits & (1 << i) != 0
                    && ty.property_flags.contains(flags) && !ty.property_flags.intersects(excluded))
                .context("no coherent host-visible memory for recording C3 buffer")?;
            block.memory = device.allocate_memory(&vk::MemoryAllocateInfo::default()
                .allocation_size(req.size).memory_type_index(ty as u32), None)
                .context("allocate recording C3 buffer memory")?;
            device.bind_buffer_memory(buffer, block.memory, 0).context("bind recording C3 buffer memory")?;
            block.mapped = device.map_memory(block.memory, 0, size, vk::MemoryMapFlags::empty())
                .context("map recording C3 buffer memory")?;
            Ok(block)
        }
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            if !self.mapped.is_null() {
                self.device.unmap_memory(self.memory);
            }
            self.device.destroy_buffer(self.buffer, None);
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn c3_reserve_rounds_up_and_refuses_overlaps_or_overflow() {
        use super::reserve;
        assert_eq!(reserve(0, 256, 16, 512), Some((0, 16)));
        assert_eq!(reserve(16, 256, 48, 512), Some((256, 304)));
        assert_eq!(reserve(304, 256, 1, 512), None);
        assert_eq!(reserve(u64::MAX, 256, 16, u64::MAX), None);
    }
}
