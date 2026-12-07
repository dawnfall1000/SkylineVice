//! Native backing for frame-recording labels (retail `0E3BEE18`).
//!
//! This implements GPU-written epoch labels at native frame begin. Host
//! observation is after that frame's own fence, not mid-frame progress and
//! not a replacement for GPU waits. No address is written into the title.

use anyhow::{Context, Result};
use ash::{Device, vk};
use std::ptr::NonNull;

pub(crate) const BANKS: usize = 3;
const LANES: usize = 18;
const BANK_WORDS: usize = LANES * 4;
const BANK_BYTES: u64 = (BANK_WORDS * size_of::<u64>()) as u64;

pub(crate) struct RecordingLabels {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: Option<NonNull<u64>>,
}

// The mapped address never escapes. FrameCommands serializes reads and
// recording, and only the GPU writes the memory, in fence-owned bank slots.
unsafe impl Send for RecordingLabels {}
unsafe impl Sync for RecordingLabels {}

impl RecordingLabels {
    pub(crate) unsafe fn new(
        device: &Device,
        properties: &vk::PhysicalDeviceMemoryProperties,
    ) -> Result<Self> {
        let mut labels = Self {
            device: device.clone(),
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            mapped: None,
        };
        unsafe {
            labels.buffer = device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(BANK_BYTES * BANKS as u64)
                        .usage(vk::BufferUsageFlags::TRANSFER_DST),
                    None,
                )
                .context("create frame-recording label banks")?;
            let req = device.get_buffer_memory_requirements(labels.buffer);
            let wanted =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let index = (0..properties.memory_type_count)
                .find(|&index| {
                    req.memory_type_bits & (1 << index) != 0
                        && properties.memory_types[index as usize]
                            .property_flags
                            .contains(wanted)
                })
                .context("no coherent host memory for frame-recording label banks")?;
            labels.memory = device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )
                .context("allocate frame-recording label banks")?;
            device
                .bind_buffer_memory(labels.buffer, labels.memory, 0)
                .context("bind frame-recording label banks")?;
            let mapped = device
                .map_memory(
                    labels.memory,
                    0,
                    vk::WHOLE_SIZE,
                    vk::MemoryMapFlags::empty(),
                )
                .context("map frame-recording label banks")?;
            labels.mapped =
                Some(NonNull::new(mapped.cast()).expect("successful Vulkan memory mapping"));
        }
        Ok(labels)
    }

    /// Records a fresh bank, with the epoch release in lane zero. Called only
    /// at the start of the active command buffer, outside rendering scopes.
    pub(crate) unsafe fn record_epoch(&self, command: vk::CommandBuffer, slot: usize, epoch: u32) {
        let mut words = [0u64; BANK_WORDS];
        words[0] = u64::from(epoch);
        let bytes =
            unsafe { std::slice::from_raw_parts(words.as_ptr().cast::<u8>(), size_of_val(&words)) };
        let offset = slot as u64 * BANK_BYTES;
        unsafe {
            self.device
                .cmd_update_buffer(command, self.buffer, offset, bytes);
            self.device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[],
                &[vk::BufferMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(self.buffer)
                    .offset(offset)
                    .size(BANK_BYTES)],
                &[],
            );
        }
    }

    /// The caller proved the slot is still this generation and its own fence
    /// completed after the transfer-to-host barrier. No host poll while live.
    pub(crate) unsafe fn read_epoch(&self, slot: usize) -> u64 {
        unsafe {
            self.mapped
                .expect("label banks are mapped")
                .as_ptr()
                .add(slot * BANK_WORDS)
                .read_volatile()
        }
    }
}

impl Drop for RecordingLabels {
    fn drop(&mut self) {
        unsafe {
            if self.mapped.is_some() {
                self.device.unmap_memory(self.memory);
            }
            if self.buffer != vk::Buffer::null() {
                self.device.destroy_buffer(self.buffer, None);
            }
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }
    }
}
