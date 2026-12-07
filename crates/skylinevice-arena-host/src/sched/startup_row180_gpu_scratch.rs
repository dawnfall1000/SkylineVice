//! Native owner for the renderer GPU scratch reservation in `063EF5E0`
//! (ELF VA; PE RVA = VA + 0x10000).
//!
//! Stock contract (original ELF, private IDA copy, static):
//! * `063F02D2  cmp [0BDCA9E0],0; jnz 063F0317` makes the block one-shot per
//!   cell lifetime. `063F02DC..063F02F3` allocates 0x4000000 bytes aligned to
//!   0x100 from `RendererCommandStorageAllocator` (`[0E7911C0]`, vtable +0).
//!   A null result takes `063F02FA cmp byte [alloc+18h],1` -> diagnostic
//!   `063F09CA` (vtable +0x30 with the same size/alignment) -> INT 41
//!   `063F0304`. The result is published to `0BDCA9E0` (`063F030B`) and
//!   passed to `02E854F0` (`063F0312`).
//! * `02E854F0(base)`: CLFLUSHes the first 0x2800000 bytes, encodes one
//!   16-byte buffer descriptor through `0135FE50` from
//!   `{base, records 0x2800000, descriptor format 0x16, dst_sel 0x204,
//!   stride 0, alignment 0x100, +0x20 = 1, flags 1}` (flags bit 0 sets
//!   swizzle-enable in word 1 and index-stride 64 + add-tid in word 3) and
//!   stores the same 16 bytes at `[0E3BF128]+0x10` and `[0E3BF128]+0`.
//!   It then sets `0E384140 = 1` and replaces the two CPU blocks
//!   `0E384120`/`0E384128` (0x1EA000 bytes, alignment 0x10, from
//!   `[0E7911B0]` through `02E97080`, freeing a prior block through vtable
//!   +0x10) and clears `0E384130`, `0E384138`, `0E384144`.
//! * `0E3BF128` is a 0x40-byte table allocated only by
//!   `InitializeAgcDeviceState` (`0851A1C5`), which the PC runtime does not
//!   run: entry +0x20 is the TF ring (`0851A27C sceAgcDriverSetTFRing`,
//!   0x3FFF8 bytes), +0x30 a 16 MiB ring. Static inference: the table is the
//!   AGC global resource table and entries +0/+0x10 are the graphics and
//!   compute shader scratch rings (per-lane swizzled descriptor). The null
//!   table is the normal-boot AV at `02E85572`.
//! * Readers of `0BDCA9E0`: `063F5859`/`063F589E` in `063F4480` pass it with
//!   size 0x4000000 to renderer-context vtable +0x2E8 (static inference:
//!   acceleration-structure build scratch; the second call consumes the
//!   0x78-byte instance records bump-allocated from `0E384120/128` by
//!   `064060F0`); `04179B08` in the family teardown `04179A00` frees it via
//!   `01375C10` and clears the cell.
//!
//! Native cut: the engine reservation block `063F02D2..063F0317`. Its inputs
//! (size, alignment, ring range, one-shot cell) still carry engine meaning;
//! the console work begins with the command-storage allocation and the
//! global-table descriptor. The native owner creates one device-local
//! Vulkan buffer of the engine size keyed by the image, leaves `0BDCA9E0`
//! and the global table null, and replays the stock CPU tail of `02E854F0`
//! from `02E8557F` (instance-record blocks, flags, original allocator
//! failure). Vulkan shaders get driver-managed private memory, so the
//! scratch-ring entries have no Vulkan descriptor; the ring range is kept as
//! a storage-buffer range for a lowered reader that needs it. The buffer has
//! SHADER_DEVICE_ADDRESS when the device exposes bufferDeviceAddress, which
//! a native acceleration-structure build scratch requires
//! (spec: resources.md buffer usage; memory.md VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT).

use crate::vk_device::with_startup_device;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Result, ensure};
use ash::{Device, Instance, vk};
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
/// Engine one-shot cell published at `063F030B`.
pub(crate) static SCRATCH_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180GpuScratchRow180GpuScratchGlobal16"));
/// Console global resource table, allocated only by `0851A1C5`.
pub(crate) static GLOBAL_TABLE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180GpuScratchGlobalTableCell"));
/// `063F02E3 mov esi, 4000000h`.
pub(crate) const SCRATCH_BYTES: u64 = 0x0400_0000;
/// `063F02E8 mov edx, 100h`.
pub(crate) const SCRATCH_ALIGNMENT: u64 = 0x100;
/// Record count of the `02E854F0` descriptor (`9AB2DF0` +0, stride 0).
pub(crate) const RING_BYTES: u64 = 0x0280_0000;
/// Descriptor format code of the `02E854F0` ring descriptor (4-byte element).
pub(crate) const RING_DESCRIPTOR_FORMAT: u8 = 0x16;

pub(crate) const STOCK: u32 = 0;
pub(crate) const CREATED: u32 = 1;
pub(crate) const FAILED: u32 = 2;
pub(crate) const EXHAUSTED: u32 = 3;
pub(crate) const PRESENT: u32 = 4;

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

pub(crate) struct GpuScratch {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    generation: u64,
    device_address: bool,
}

impl Drop for GpuScratch {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

impl GpuScratch {
    /// Whole engine reservation as one storage-buffer range.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer)
            .range(SCRATCH_BYTES)
    }

    /// The range the console global table exposed as the scratch ring.
    pub(crate) fn ring_binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer)
            .range(RING_BYTES)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// True when the buffer can back acceleration-structure build scratch.
    pub(crate) fn device_address(&self) -> bool {
        self.device_address
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Cell {
    image: usize,
    scratch: Arc<GpuScratch>,
}

static CELL: Mutex<Option<Cell>> = Mutex::new(None);

/// Native scratch for `image`, if the reservation was claimed natively.
pub(crate) fn acquire(image: usize) -> Result<Option<Arc<GpuScratch>>> {
    let cell = CELL
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 GPU scratch lock poisoned"))?;
    match cell.as_ref() {
        None => Ok(None),
        Some(cell) => {
            ensure!(cell.image == image, "row 180 GPU scratch image changed");
            Ok(Some(cell.scratch.clone()))
        }
    }
}

fn exhausted(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

fn device_local_type(memory: &vk::PhysicalDeviceMemoryProperties, bits: u32) -> Option<u32> {
    let types = &memory.memory_types[..memory.memory_type_count as usize];
    let eligible = |(index, ty): &(usize, &vk::MemoryType)| {
        bits & (1 << index) != 0
            && ty
                .property_flags
                .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
    };
    // Prefer device-local memory that is not host visible: GPU-only data.
    types
        .iter()
        .enumerate()
        .filter(eligible)
        .min_by_key(|(_, ty)| {
            ty.property_flags
                .contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
        })
        .map(|(index, _)| index as u32)
}

/// # Safety
/// `device` must belong to `physical` on `instance`; `vk_device` enables
/// bufferDeviceAddress exactly when the physical device supports it.
pub(crate) unsafe fn create_scratch(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
) -> Result<GpuScratch> {
    unsafe {
        let limits = instance.get_physical_device_properties(physical).limits;
        ensure!(
            SCRATCH_BYTES <= u64::from(limits.max_storage_buffer_range),
            "GPU scratch exceeds maxStorageBufferRange"
        );
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut v12);
        instance.get_physical_device_features2(physical, &mut features);
        let device_address = v12.buffer_device_address != 0;
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST;
        if device_address {
            usage |= vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        }
        let buffer = device
            .create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(SCRATCH_BYTES)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )
            .map_err(anyhow::Error::from)?;
        let requirements = device.get_buffer_memory_requirements(buffer);
        let memory = instance.get_physical_device_memory_properties(physical);
        let Some(index) = device_local_type(&memory, requirements.memory_type_bits) else {
            device.destroy_buffer(buffer, None);
            anyhow::bail!("no device-local memory type for the GPU scratch");
        };
        if requirements.alignment % SCRATCH_ALIGNMENT != 0
            && SCRATCH_ALIGNMENT % requirements.alignment != 0
        {
            device.destroy_buffer(buffer, None);
            anyhow::bail!(
                "incompatible GPU scratch alignment {}",
                requirements.alignment
            );
        }
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(buffer);
        let mut flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let mut info = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(index)
            .push_next(&mut dedicated);
        if device_address {
            info = info.push_next(&mut flags);
        }
        let memory = match device.allocate_memory(&info, None) {
            Ok(memory) => memory,
            Err(error) => {
                device.destroy_buffer(buffer, None);
                return Err(error.into());
            }
        };
        if let Err(error) = device.bind_buffer_memory(buffer, memory, 0) {
            device.destroy_buffer(buffer, None);
            device.free_memory(memory, None);
            return Err(error.into());
        }
        let generation = NEXT_GENERATION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| anyhow::anyhow!("GPU scratch generation exhausted"))?;
        Ok(GpuScratch {
            device: device.clone(),
            buffer,
            memory,
            generation,
            device_address,
        })
    }
}

unsafe fn guest(image: usize, cell: usize) -> usize {
    unsafe { ptr::read_unaligned((image + PE_SHIFT + cell) as *const usize) }
}

unsafe fn prepare(image: usize) -> Result<u32> {
    ensure!(image != 0, "invalid GPU scratch image");
    let mut cell = CELL
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 GPU scratch lock poisoned"))?;
    if let Some(owned) = cell.as_ref() {
        ensure!(owned.image == image, "GPU scratch image changed");
    }
    let stock = unsafe { guest(image, *SCRATCH_CELL) };
    if stock != 0 {
        // A console reservation already exists: the stock jnz skips the block.
        ensure!(cell.is_none(), "mixed title and Vulkan GPU scratch");
        return Ok(STOCK);
    }
    if cell.is_some() {
        return Ok(PRESENT);
    }
    if unsafe { guest(image, *GLOBAL_TABLE_CELL) } != 0 {
        // The console global table exists; the stock path is complete.
        return Ok(STOCK);
    }
    let scratch = match with_startup_device(|instance, physical, device| unsafe {
        create_scratch(instance, physical, device)
    }) {
        Ok(scratch) => scratch,
        Err(error) if exhausted(&error) => {
            eprintln!("SkylineVice row 180 GPU scratch allocation failed: {error:#}");
            return Ok(EXHAUSTED);
        }
        Err(error) => return Err(error),
    };
    eprintln!(
        "SkylineVice row 180 GPU scratch: {SCRATCH_BYTES:#x} bytes, ring {RING_BYTES:#x}, device address {}, generation {}",
        scratch.device_address, scratch.generation
    );
    *cell = Some(Cell {
        image,
        scratch: Arc::new(scratch),
    });
    Ok(CREATED)
}

/// `063F02D2`: 0 stock, 1 created (run the stock CPU tail), 2 failure,
/// 3 allocation exhausted (original allocator failure), 4 already native.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_gpu_scratch(image: usize) -> u32 {
    match unsafe { prepare(image) } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice row 180 GPU scratch: {error:#}");
            FAILED
        }
    }
}

/// `04179B08`: retire the native reservation before the stock cell read.
/// Recorded frames keep their own reference until GPU last use.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_gpu_scratch(image: usize) -> bool {
    let Ok(mut cell) = CELL.lock() else {
        return false;
    };
    let Some(owned) = cell.as_ref() else {
        return true;
    };
    if owned.image != image || unsafe { guest(image, *SCRATCH_CELL) } != 0 {
        return false;
    }
    cell.take();
    true
}

/// Unlowered readers of `0BDCA9E0`: admit only while the reservation is
/// not native.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_row180_gpu_scratch(image: usize, site: u32) -> bool {
    match acquire(image) {
        Ok(None) => true,
        Ok(Some(_)) => {
            eprintln!("SkylineVice row 180 GPU scratch requires a native reader at ELF {site:08x}");
            false
        }
        Err(error) => {
            eprintln!("SkylineVice row 180 GPU scratch guard at ELF {site:08x}: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Backing for the two guest cells only (calloc-backed, untouched pages
    /// stay unmapped); `base` is the synthetic image address.
    fn image() -> (Vec<u8>, usize) {
        let bytes = vec![0; *GLOBAL_TABLE_CELL - *SCRATCH_CELL + 8];
        let base = bytes.as_ptr() as usize - PE_SHIFT - *SCRATCH_CELL;
        (bytes, base)
    }

    fn set(image: &mut [u8], cell: usize, value: usize) {
        let at = cell - *SCRATCH_CELL;
        image[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    // The registry is process-global; keep stateful cases in one test.
    #[test]
    fn stock_and_guard_routes() {
        let (mut bytes, base) = image();
        set(&mut bytes, *SCRATCH_CELL, 0x1000);
        assert_eq!(
            unsafe { skylinevice_prepare_row180_gpu_scratch(base) },
            STOCK
        );
        assert!(skylinevice_guard_row180_gpu_scratch(
            base,
            sv_core::sym!("Row180GpuScratchWindowsAnchor11") as u32
        ));
        assert!(unsafe { skylinevice_retire_row180_gpu_scratch(base) });
        set(&mut bytes, *SCRATCH_CELL, 0);
        set(&mut bytes, *GLOBAL_TABLE_CELL, 0x2000);
        assert_eq!(
            unsafe { skylinevice_prepare_row180_gpu_scratch(base) },
            STOCK
        );
        assert!(acquire(base).unwrap().is_none());
        assert_eq!(unsafe { skylinevice_prepare_row180_gpu_scratch(0) }, FAILED);
    }

    #[test]
    #[ignore = "needs a Vulkan device"]
    fn device_creates_scratch() -> Result<()> {
        use ash::{Entry, khr};
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .max_by_key(|&p| {
                    (instance.get_physical_device_properties(p).device_type
                        == vk::PhysicalDeviceType::DISCRETE_GPU) as u8
                })
                .ok_or_else(|| anyhow::anyhow!("no Vulkan device"))?;
            let properties = instance.get_physical_device_properties(physical);
            let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
            let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut v12);
            instance.get_physical_device_features2(physical, &mut features);
            let address = v12.buffer_device_address != 0;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or_else(|| anyhow::anyhow!("no graphics queue"))?
                as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut enabled12 =
                vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(address);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut enabled12),
                None,
            )?;
            let scratch = create_scratch(&instance, physical, &device)?;
            eprintln!(
                "GPU scratch on {:?}: device address {}",
                properties.device_name_as_c_str()?,
                scratch.device_address()
            );
            assert_eq!(scratch.binding().range, SCRATCH_BYTES);
            assert_eq!(scratch.ring_binding().range, RING_BYTES);
            assert_eq!(scratch.ring_binding().buffer, scratch.binding().buffer);
            assert_eq!(scratch.device_address(), address);
            if address {
                let at = device.get_buffer_device_address(
                    &vk::BufferDeviceAddressInfo::default().buffer(scratch.buffer),
                );
                assert!(at != 0 && at % SCRATCH_ALIGNMENT == 0, "{at:#x}");
                let ray = instance
                    .enumerate_device_extension_properties(physical)?
                    .iter()
                    .any(|e| e.extension_name_as_c_str() == Ok(khr::acceleration_structure::NAME));
                if ray {
                    let mut acceleration =
                        vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
                    let mut properties2 =
                        vk::PhysicalDeviceProperties2::default().push_next(&mut acceleration);
                    instance.get_physical_device_properties2(physical, &mut properties2);
                    let alignment =
                        u64::from(acceleration.min_acceleration_structure_scratch_offset_alignment);
                    assert!(
                        alignment != 0 && at % alignment == 0,
                        "{at:#x} / {alignment}"
                    );
                }
            }
            drop(scratch);
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
