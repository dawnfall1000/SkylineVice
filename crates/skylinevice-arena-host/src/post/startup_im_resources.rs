//! Native ownership for the cold im position stream. Recording and submission
//! remain with the engine draw producer that consumes the stream.

use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::Arc;

pub(crate) const IM_POSITION_COUNT: u32 = 7;
pub(crate) const IM_POSITION_STRIDE: u32 = 8;
pub(crate) const IM_POSITION_FORMAT: vk::Format = vk::Format::R32G32_SFLOAT;
const IM_POSITION_BYTES: usize = (IM_POSITION_COUNT * IM_POSITION_STRIDE) as usize;

// The seven calls at ELF 025223F1..025224EF supply these float32 values
// to the format-0x10 path.
const IM_POSITIONS: [[f32; 2]; IM_POSITION_COUNT as usize] = [
    [1.0, 1.0],
    [1.0, 0.0],
    [0.0, 1.0],
    [0.0, 0.0],
    [0.0, 2.0],
    [2.0, 0.0],
    [-1.0, -1.0],
];

/// The exact engine interning key for the observed EDX=ECX=0 calls.
/// Equal keys deliberately compare by contents, including word count.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ImVertexRecipe(&'static [u32]);

impl ImVertexRecipe {
    pub fn words(self) -> &'static [u32] {
        self.0
    }
}

pub(crate) const IM_POSITION_RECIPE: ImVertexRecipe = ImVertexRecipe(&[0x0000_0800]);
pub(crate) const IM_PRECEDING_RECIPES: [ImVertexRecipe; 9] = [
    ImVertexRecipe(&[0x0000_0300, 0x6001_8e06, 0x7002_0807]),
    ImVertexRecipe(&[0x0000_0300]),
    ImVertexRecipe(&[0x0000_0300, 0x1001_8301]),
    ImVertexRecipe(&[0x0000_0300, 0x6001_8e06]),
    ImVertexRecipe(&[0x0000_0300, 0x1001_8301, 0x6003_0e06]),
    ImVertexRecipe(&[0x0000_0300, 0x7001_8807]),
    ImVertexRecipe(&[0x0000_0300, 0x1001_8301, 0x7003_0807]),
    ImVertexRecipe(&[0x0000_0300, 0x6001_8e06, 0x7002_0807]),
    ImVertexRecipe(&[0x0000_0300, 0x1001_8301, 0x6003_0e06, 0x7003_8807]),
];

/// Retain this owner on the renderer and in every recording/submission that
/// references its buffer until that recording is canceled or the GPU completes.
pub(crate) struct ImStartupResources {
    storage: Buffer,
}

/// Borrowed logical view of the CPU-authored GPU read range.
pub(crate) struct ImPositionStream<'a> {
    pub buffer: vk::Buffer,
    pub offset: vk::DeviceSize,
    pub size: vk::DeviceSize,
    pub count: u32,
    pub stride: u32,
    pub format: vk::Format,
    pub recipe: ImVertexRecipe,
    _owner: &'a ImStartupResources,
}

impl ImStartupResources {
    /// Create and initialize immutable vertex input using the active renderer
    /// device. This completes the host write before returning and issues no
    /// GPU work.
    ///
    /// # Safety
    /// The physical device must belong to `instance` and be the one used to
    /// create `device`. The renderer must keep the Vulkan device live through
    /// the last owner drop. Recording and submission must retain the owner and
    /// follow the verified pass's barriers and vertex/descriptor semantics.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<Arc<Self>> {
        let usage = vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER;
        unsafe { Self::create_with_usage(instance, physical, device, usage) }
    }

    unsafe fn create_with_usage(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        usage: vk::BufferUsageFlags,
    ) -> Result<Arc<Self>> {
        let format =
            unsafe { instance.get_physical_device_format_properties(physical, IM_POSITION_FORMAT) };
        ensure!(
            format
                .buffer_features
                .contains(vk::FormatFeatureFlags::VERTEX_BUFFER),
            "renderer does not support R32G32_SFLOAT vertex input"
        );
        let properties = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut bytes = [0; IM_POSITION_BYTES];
        let (rows, _) = bytes.as_chunks_mut::<{ IM_POSITION_STRIDE as usize }>();
        for (pair, row) in IM_POSITIONS.iter().zip(rows) {
            row[..4].copy_from_slice(&pair[0].to_le_bytes());
            row[4..].copy_from_slice(&pair[1].to_le_bytes());
        }
        let storage = unsafe { Buffer::allocate(device, &properties, bytes.len() as u64, usage)? };
        unsafe { storage.write(&bytes)? };
        Ok(Arc::new(Self { storage }))
    }

    pub(crate) fn position_stream(&self) -> ImPositionStream<'_> {
        ImPositionStream {
            buffer: self.storage.handle,
            offset: 0,
            size: IM_POSITION_BYTES as u64,
            count: IM_POSITION_COUNT,
            stride: IM_POSITION_STRIDE,
            format: IM_POSITION_FORMAT,
            recipe: IM_POSITION_RECIPE,
            _owner: self,
        }
    }
}

struct Buffer {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
}

impl Buffer {
    unsafe fn allocate(
        device: &Device,
        properties: &vk::PhysicalDeviceMemoryProperties,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self> {
        let handle = unsafe {
            device.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(usage),
                None,
            )
        }
        .context("create im position buffer")?;
        let mut buffer = Self {
            device: device.clone(),
            handle,
            memory: vk::DeviceMemory::null(),
            coherent: false,
        };
        let requirements = unsafe { device.get_buffer_memory_requirements(handle) };
        let (index, memory_type) = properties.memory_types[..properties.memory_type_count as usize]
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
            .context("no host-visible memory for im positions")?;
        buffer.coherent = memory_type
            .property_flags
            .contains(vk::MemoryPropertyFlags::HOST_COHERENT);
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(handle);
        buffer.memory = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index as u32)
                    .push_next(&mut dedicated),
                None,
            )
        }
        .context("allocate im position memory")?;
        unsafe { device.bind_buffer_memory(handle, buffer.memory, 0) }
            .context("bind im position memory")?;
        Ok(buffer)
    }

    unsafe fn write(&self, bytes: &[u8]) -> Result<()> {
        let pointer = unsafe {
            self.device
                .map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
        }
        .context("map im position memory")?;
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
        result.context("flush im position memory")
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::Entry;
    use std::collections::HashSet;

    #[test]
    fn recipe_identity_includes_word_count() {
        assert_eq!(IM_POSITION_RECIPE.words(), [0x800]);
        assert_eq!(IM_PRECEDING_RECIPES[0], IM_PRECEDING_RECIPES[7]);
        assert_eq!(
            IM_PRECEDING_RECIPES
                .into_iter()
                .collect::<HashSet<_>>()
                .len(),
            8
        );
        assert!(!IM_PRECEDING_RECIPES.contains(&IM_POSITION_RECIPE));
    }

    #[test]
    fn actual_vulkan_buffer_round_trips_every_record() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let (physical, family) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|physical| {
                    instance
                        .get_physical_device_queue_family_properties(physical)
                        .iter()
                        .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                        .map(|index| (physical, index as u32))
                })
                .context("no Vulkan graphics device")?;
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info),
                None,
            )?;
            let queue = device.get_device_queue(family, 0);
            let stock = ImStartupResources::create(&instance, physical, &device)?;
            let stream = stock.position_stream();
            assert_ne!(stream.buffer, vk::Buffer::null());
            assert_eq!(
                (stream.offset, stream.size, stream.count, stream.stride),
                (0, 56, 7, 8)
            );
            assert_eq!(stream.format, vk::Format::R32G32_SFLOAT);
            assert_eq!(stream.recipe, IM_POSITION_RECIPE);

            let source = ImStartupResources::create_with_usage(
                &instance,
                physical,
                &device,
                vk::BufferUsageFlags::VERTEX_BUFFER
                    | vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_SRC,
            )?;
            let memory = instance.get_physical_device_memory_properties(physical);
            let readback =
                Buffer::allocate(&device, &memory, 56, vk::BufferUsageFlags::TRANSFER_DST)?;
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                None,
            )?;
            let commands = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?;
            let command = commands[0];
            device.begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())?; #[allow(unused_unsafe)] unsafe { sv_vkcore::vk_diag::mark_begin(command) };
            device.cmd_copy_buffer(
                command,
                source.position_stream().buffer,
                readback.handle,
                &[vk::BufferCopy::default().size(56)],
            );
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)],
                &[],
                &[],
            );
            device.end_command_buffer(command)?;
            let fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
            device.queue_submit(
                queue,
                &[vk::SubmitInfo::default().command_buffers(&commands)],
                fence,
            )?;
            device.wait_for_fences(&[fence], true, u64::MAX)?;

            let mapped = device.map_memory(
                readback.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;
            if !readback.coherent {
                device.invalidate_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                    .memory(readback.memory)
                    .size(vk::WHOLE_SIZE)])?;
            }
            let words = [
                0x3f800000u32,
                0x3f800000,
                0x3f800000,
                0,
                0,
                0x3f800000,
                0,
                0,
                0,
                0x40000000,
                0x40000000,
                0,
                0xbf800000,
                0xbf800000,
            ];
            let expected: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            assert_eq!(
                std::slice::from_raw_parts(mapped.cast::<u8>(), 56),
                expected
            );
            device.unmap_memory(readback.memory);
            let properties = instance.get_physical_device_properties(physical);
            eprintln!(
                "im position stream GPU readback passed on {}",
                std::ffi::CStr::from_ptr(properties.device_name.as_ptr()).to_string_lossy()
            );
            device.destroy_fence(fence, None);
            device.destroy_command_pool(pool, None);
            drop(readback);
            drop(source);
            drop(stock);
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
