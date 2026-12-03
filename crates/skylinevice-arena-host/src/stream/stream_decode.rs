//! Batch independent GDeflate 1.0 tiles already identified by the producer.
//! The caller owns staging, GPU destinations, submission and retirement.
//! Tile boundaries come from verified engine metadata or synthetic fixtures.
//! See the Vulkan Memory Decompression chapter and VKD3D-Proton's
//! `libs/vkd3d/meta_commands.c` for the native batch and dependency model.

use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{ffi::CStr, ops::Range};

#[path = "stream_decode/compute.rs"]
mod compute;
#[path = "stream_decode/cpu.rs"]
mod cpu;
use compute::ComputeDecoder;
pub(crate) use compute::ComputeFeatures;
pub(crate) use cpu::CpuDecoder;

const TILE_BYTES: u64 = 65_536;
const GDEFLATE: vk::MemoryDecompressionMethodFlagsNV =
    vk::MemoryDecompressionMethodFlagsNV::GDEFLATE_1_0;

// ash 0.38 headers predate VK_EXT_memory_decompression. The feature and
// property structures are ABI aliases of the NV types. The EXT direct
// command, stage, access types and buffer usage have distinct registry entries.
const EXT_NAME: &CStr = c"VK_EXT_memory_decompression";
const EXT_INFO_TYPE: vk::StructureType = vk::StructureType::from_raw(1_000_550_002);
const EXT_USAGE: vk::BufferUsageFlags2KHR = vk::BufferUsageFlags2KHR::from_raw(1 << 32);
const EXT_STAGE: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::from_raw(1 << 45);
const EXT_READ: vk::AccessFlags2 = vk::AccessFlags2::from_raw(1 << 55);
const EXT_WRITE: vk::AccessFlags2 = vk::AccessFlags2::from_raw(1 << 56);

#[repr(C)]
struct ExtRegion {
    src_address: vk::DeviceAddress,
    dst_address: vk::DeviceAddress,
    compressed_size: vk::DeviceSize,
    decompressed_size: vk::DeviceSize,
}

#[repr(C)]
struct ExtInfo {
    s_type: vk::StructureType,
    p_next: *const std::ffi::c_void,
    decompression_method: vk::MemoryDecompressionMethodFlagsNV,
    region_count: u32,
    regions: *const ExtRegion,
}

type ExtCommand = unsafe extern "system" fn(vk::CommandBuffer, *const ExtInfo);
type NvCommand = vk::PFN_vkCmdDecompressMemoryNV;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Backend {
    Ext,
    Nv,
    Compute,
    Cpu,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DevicePlan {
    backend: Backend,
    needs_maintenance5_extension: bool,
}

impl DevicePlan {
    /// The arena host uses Vulkan 1.3 core synchronization2 and buffer device
    /// addresses. A GPU plan requires the caller to enable both features.
    pub(crate) fn probe(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        instance_api_version: u32,
        queue_family: u32,
    ) -> Result<Self> {
        Self::probe_with_extensions(instance, physical, instance_api_version, queue_family, true)
    }

    fn probe_with_extensions(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        instance_api_version: u32,
        queue_family: u32,
        allow_extensions: bool,
    ) -> Result<Self> {
        let fallback = Self {
            backend: Backend::Cpu,
            needs_maintenance5_extension: false,
        };
        let physical_properties = unsafe { instance.get_physical_device_properties(physical) };
        let api_version = instance_api_version.min(physical_properties.api_version);
        if api_version < vk::API_VERSION_1_3 {
            return Ok(fallback);
        }
        let queues = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let queue = queues
            .get(queue_family as usize)
            .context("invalid decode queue family")?;
        if queue.queue_count == 0
            || !queue
                .queue_flags
                .intersects(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
        {
            return Ok(fallback);
        }
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) }?;
        let has = |name| {
            extensions
                .iter()
                .any(|e| e.extension_name_as_c_str() == Ok(name))
        };
        let maintenance5_core = api_version >= vk::make_api_version(0, 1, 4, 0);
        let ext = allow_extensions
            && has(EXT_NAME)
            && (maintenance5_core || has(ash::khr::maintenance5::NAME));
        let nv = allow_extensions && has(ash::nv::memory_decompression::NAME);

        let mut vulkan12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut sync2 = vk::PhysicalDeviceSynchronization2Features::default();
        let mut decompression = vk::PhysicalDeviceMemoryDecompressionFeaturesNV::default();
        let mut maintenance5 = vk::PhysicalDeviceMaintenance5FeaturesKHR::default();
        let mut features = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut vulkan12)
            .push_next(&mut sync2);
        if ext || nv {
            features = features.push_next(&mut decompression);
        }
        if ext {
            features = features.push_next(&mut maintenance5);
        }
        unsafe { instance.get_physical_device_features2(physical, &mut features) };
        let core = features.features;
        if vulkan12.buffer_device_address == 0 || sync2.synchronization2 == 0 {
            return Ok(fallback);
        }
        if decompression.memory_decompression != 0 {
            let mut properties = vk::PhysicalDeviceMemoryDecompressionPropertiesNV::default();
            unsafe {
                instance.get_physical_device_properties2(
                    physical,
                    &mut vk::PhysicalDeviceProperties2::default().push_next(&mut properties),
                );
            }
            if properties.decompression_methods.contains(GDEFLATE) {
                if ext && maintenance5.maintenance5 != 0 {
                    return Ok(Self {
                        backend: Backend::Ext,
                        needs_maintenance5_extension: !maintenance5_core,
                    });
                }
                if nv {
                    return Ok(Self {
                        backend: Backend::Nv,
                        ..fallback
                    });
                }
            }
        }

        if ComputeFeatures::supported(
            core,
            &vulkan12,
            physical_properties.limits,
            queue.queue_flags,
        ) {
            return Ok(Self {
                backend: Backend::Compute,
                ..fallback
            });
        }
        Ok(fallback)
    }

    pub(crate) fn backend(self) -> Backend {
        self.backend
    }

    pub(crate) fn extension_names(self) -> &'static [&'static CStr] {
        match self.backend {
            Backend::Ext if self.needs_maintenance5_extension => {
                &[EXT_NAME, ash::khr::maintenance5::NAME]
            }
            Backend::Ext => &[EXT_NAME],
            Backend::Nv => &[ash::nv::memory_decompression::NAME],
            Backend::Compute | Backend::Cpu => &[],
        }
    }

    pub(crate) fn decompression_features(
        self,
    ) -> Option<vk::PhysicalDeviceMemoryDecompressionFeaturesNV<'static>> {
        matches!(self.backend, Backend::Ext | Backend::Nv).then(|| {
            vk::PhysicalDeviceMemoryDecompressionFeaturesNV::default().memory_decompression(true)
        })
    }

    /// Apply these additions to the device's existing core and Vulkan 1.2
    /// feature structures. Use a single feature structure for each feature.
    pub(crate) fn compute_features(self) -> Option<ComputeFeatures> {
        (self.backend == Backend::Compute).then_some(ComputeFeatures)
    }

    pub(crate) fn maintenance5_features(
        self,
    ) -> Option<vk::PhysicalDeviceMaintenance5FeaturesKHR<'static>> {
        (self.backend == Backend::Ext)
            .then(|| vk::PhysicalDeviceMaintenance5FeaturesKHR::default().maintenance5(true))
    }

    /// GPU decode buffers require SHADER_DEVICE_ADDRESS in the supplied usage
    /// and DEVICE_ADDRESS on their allocation. Compute also requires
    /// STORAGE_BUFFER. EXT adds its 64-bit usage flag.
    pub(crate) fn buffer_usage2(
        self,
        usage: vk::BufferUsageFlags,
    ) -> Option<vk::BufferUsageFlags2CreateInfoKHR<'static>> {
        (self.backend == Backend::Ext).then(|| {
            vk::BufferUsageFlags2CreateInfoKHR::default()
                .usage(vk::BufferUsageFlags2KHR::from_raw(u64::from(usage.as_raw())) | EXT_USAGE)
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DecodeBuffer {
    pub(crate) address: vk::DeviceAddress,
    pub(crate) size: vk::DeviceSize,
}

/// One raw independent GDeflate 1.0 tile, with exact encoded and decoded
/// lengths supplied by the format owner. Offsets are relative to the buffers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GDeflateTile {
    pub(crate) source_offset: u64,
    pub(crate) destination_offset: u64,
    pub(crate) compressed_size: u64,
    pub(crate) decompressed_size: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AccessScope {
    pub(crate) stages: vk::PipelineStageFlags2,
    pub(crate) access: vk::AccessFlags2,
}

enum Command {
    Ext(ExtCommand),
    Nv(NvCommand),
    Compute(ComputeDecoder),
}

pub(crate) struct Decoder {
    command: Command,
}

impl Decoder {
    /// Returns None for CPU routing. The device must enable the supplied plan
    /// for the physical device from which it was obtained. Drop the decoder
    /// after all its recorded work has completed and before destroying the device.
    pub(crate) unsafe fn new(
        plan: DevicePlan,
        instance: &ash::Instance,
        device: &ash::Device,
    ) -> Result<Option<Self>> {
        let name = match plan.backend {
            Backend::Ext => c"vkCmdDecompressMemoryEXT",
            Backend::Nv => c"vkCmdDecompressMemoryNV",
            Backend::Compute => {
                let decoder = unsafe { ComputeDecoder::new(device) }?;
                return Ok(Some(Self {
                    command: Command::Compute(decoder),
                }));
            }
            Backend::Cpu => return Ok(None),
        };
        let entry = unsafe { instance.get_device_proc_addr(device.handle(), name.as_ptr()) }
            .with_context(|| format!("enabled decode command {name:?} is missing"))?;
        let command = match plan.backend {
            Backend::Ext => Command::Ext(unsafe { std::mem::transmute::<_, ExtCommand>(entry) }),
            Backend::Nv => Command::Nv(unsafe { std::mem::transmute::<_, NvCommand>(entry) }),
            Backend::Compute | Backend::Cpu => unreachable!(),
        };
        Ok(Some(Self { command }))
    }

    /// Records one batch and its producer/consumer memory dependencies.
    ///
    /// Safety: use the same live device as new(), with a recording graphics
    /// or compute command buffer outside rendering/video scopes. Compute
    /// requires a compute-capable queue and changes compute pipeline and push
    /// constant state. Buffers must
    /// be bound, resident, device-addressable and have the plan's usage.
    /// The caller guarantees valid raw GDeflate payloads and exact sizes,
    /// no physical memory alias via distinct addresses, queue ownership and
    /// external queue synchronization, and keeps both buffers live through
    /// completion. Scopes must be valid on the recording queue and cover the
    /// actual prior and subsequent uses. A fresh destination uses NONE/NONE.
    pub(crate) unsafe fn record(
        &self,
        device: &ash::Device,
        command_buffer: vk::CommandBuffer,
        source: DecodeBuffer,
        destination: DecodeBuffer,
        tiles: &[GDeflateTile],
        source_ready: AccessScope,
        destination_ready: AccessScope,
        consumer: AccessScope,
    ) -> Result<()> {
        let region_count = u32::try_from(tiles.len()).context("too many decode regions")?;
        if region_count == 0 {
            return Ok(());
        }
        ensure!(
            command_buffer != vk::CommandBuffer::null(),
            "null decode command buffer"
        );
        for scope in [source_ready, destination_ready, consumer] {
            ensure!(
                !scope.stages.is_empty() || scope.access.is_empty(),
                "decode scope has access without stages"
            );
        }
        ensure!(
            !consumer.access.is_empty(),
            "decode destination consumer requires a memory access"
        );

        let regions = validate_regions(source, destination, tiles)?;
        let (stage, read, write) = match &self.command {
            Command::Ext(_) => (EXT_STAGE, EXT_READ, EXT_WRITE),
            // NV exposes no dedicated stage/access bits. Use generic scopes
            // for its device-address reads and writes.
            Command::Nv(_) => (
                vk::PipelineStageFlags2::ALL_COMMANDS,
                vk::AccessFlags2::MEMORY_READ,
                vk::AccessFlags2::MEMORY_WRITE,
            ),
            Command::Compute(_) => {
                ComputeDecoder::validate(&regions)?;
                (
                    vk::PipelineStageFlags2::COMPUTE_SHADER,
                    vk::AccessFlags2::SHADER_STORAGE_READ,
                    vk::AccessFlags2::SHADER_STORAGE_WRITE,
                )
            }
        };
        let before = [
            barrier(
                source_ready,
                AccessScope {
                    stages: stage,
                    access: read,
                },
            ),
            barrier(
                destination_ready,
                AccessScope {
                    stages: stage,
                    access: write,
                },
            ),
        ];
        let after = [barrier(
            AccessScope {
                stages: stage,
                access: write,
            },
            consumer,
        )];
        unsafe {
            device.cmd_pipeline_barrier2(
                command_buffer,
                &vk::DependencyInfo::default().memory_barriers(&before),
            );
            match &self.command {
                Command::Ext(command) => command(
                    command_buffer,
                    &ExtInfo {
                        s_type: EXT_INFO_TYPE,
                        p_next: std::ptr::null(),
                        decompression_method: GDEFLATE,
                        region_count,
                        regions: regions.as_ptr(),
                    },
                ),
                Command::Nv(command) => {
                    let regions: Vec<_> = regions
                        .iter()
                        .map(|region| vk::DecompressMemoryRegionNV {
                            src_address: region.src_address,
                            dst_address: region.dst_address,
                            compressed_size: region.compressed_size,
                            decompressed_size: region.decompressed_size,
                            decompression_method: GDEFLATE,
                        })
                        .collect();
                    command(command_buffer, region_count, regions.as_ptr());
                }
                Command::Compute(decoder) => decoder.record(command_buffer, &regions),
            }
            device.cmd_pipeline_barrier2(
                command_buffer,
                &vk::DependencyInfo::default().memory_barriers(&after),
            );
        }
        Ok(())
    }
}

fn barrier(from: AccessScope, to: AccessScope) -> vk::MemoryBarrier2<'static> {
    vk::MemoryBarrier2::default()
        .src_stage_mask(from.stages)
        .src_access_mask(from.access)
        .dst_stage_mask(to.stages)
        .dst_access_mask(to.access)
}

fn validate_lengths(compressed: u64, decompressed: u64) -> Result<()> {
    ensure!(compressed != 0, "empty compressed GDeflate tile");
    ensure!(
        (1..=TILE_BYTES).contains(&decompressed),
        "invalid GDeflate decoded tile size"
    );
    Ok(())
}

fn tile_range(buffer: DecodeBuffer, offset: u64, length: u64) -> Result<Range<u64>> {
    ensure!(buffer.address != 0, "null decode buffer address");
    let end = offset
        .checked_add(length)
        .context("decode buffer offset overflow")?;
    ensure!(end <= buffer.size, "decode tile exceeds its buffer range");
    let start = buffer
        .address
        .checked_add(offset)
        .context("decode start address overflow")?;
    ensure!(
        start.is_multiple_of(4),
        "decode tile address must be four-byte aligned"
    );
    let end = buffer
        .address
        .checked_add(end)
        .context("decode end address overflow")?;
    Ok(start..end)
}

fn validate_regions(
    source: DecodeBuffer,
    destination: DecodeBuffer,
    tiles: &[GDeflateTile],
) -> Result<Vec<ExtRegion>> {
    let mut regions = Vec::with_capacity(tiles.len());
    let mut sources = Vec::with_capacity(tiles.len());
    let mut destinations = Vec::with_capacity(tiles.len());
    for tile in tiles {
        validate_lengths(tile.compressed_size, tile.decompressed_size)?;
        let src = tile_range(source, tile.source_offset, tile.compressed_size)?;
        let dst = tile_range(destination, tile.destination_offset, tile.decompressed_size)?;
        regions.push(ExtRegion {
            src_address: src.start,
            dst_address: dst.start,
            compressed_size: tile.compressed_size,
            decompressed_size: tile.decompressed_size,
        });
        sources.push(src);
        destinations.push(dst);
    }

    sources.sort_unstable_by_key(|range| range.start);
    destinations.sort_unstable_by_key(|range| range.start);
    ensure!(
        destinations
            .windows(2)
            .all(|pair| pair[0].end <= pair[1].start),
        "decode destination tiles overlap"
    );
    let mut sources = sources.iter().peekable();
    for dst in destinations {
        while sources.peek().is_some_and(|src| src.end <= dst.start) {
            sources.next();
        }
        ensure!(
            sources.peek().is_none_or(|src| dst.end <= src.start),
            "decode source and destination overlap"
        );
    }
    Ok(regions)
}

#[cfg(test)]
#[path = "stream_decode/tests.rs"]
mod tests;
