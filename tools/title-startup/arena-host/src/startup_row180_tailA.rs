//! Row 180 billboard fallback stream: ELF 0382848B, owner cell 0D6FF2C8.
//! Keep the stock CPU seed generator and the stock NULL publication. The
//! generated 256 x 80-byte records have native backing, not an AGC descriptor.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{renderer_memory::with_startup_device, startup_font_atlas::OwnedBuffer};
use anyhow::{Result, ensure};
use ash::{Device, Instance, vk};

const SHIFT: usize = 0x10000;
const OWNER: usize = 0x0d6f_f2c8;
const SIZE: usize = 0x5000;
const STOCK: u32 = 0;
const LIVE: u32 = 1;
const ERROR: u32 = 2;
const NULL_FAILURE: u32 = 3;

pub(crate) struct BillboardSeed(OwnedBuffer);

impl BillboardSeed {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.0.handle())
            .offset(0)
            .range(SIZE as u64)
    }
}

// A cloned Arc is the generation lease. When the descriptor consumer is
// lowered it must retain the lease through Vulkan submission completion.
static STREAMS: Mutex<BTreeMap<usize, Arc<BillboardSeed>>> = Mutex::new(BTreeMap::new());

pub(crate) fn acquire(image: usize) -> Option<Arc<BillboardSeed>> {
    STREAMS.lock().ok()?.get(&image).cloned()
}

/// Call during renderer shutdown before the Vulkan device is destroyed.
pub(crate) fn retire_device() -> bool {
    let mut streams = STREAMS.lock().unwrap_or_else(|e| e.into_inner());
    // RendererPool drains GPU work before calling the primitive owners. The
    // only consumer is still guarded; no live leases escape this path today.
    let live = !streams.is_empty();
    streams.clear();
    live
}

unsafe fn upload(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    source: &[u8],
) -> Result<BillboardSeed> {
    ensure!(
        source.len() == SIZE,
        "incorrect billboard fallback seed length"
    );
    unsafe {
        let properties = instance.get_physical_device_properties(physical);
        ensure!(
            properties.limits.max_storage_buffer_range >= SIZE as u32,
            "billboard range exceeds maxStorageBufferRange"
        );
        let mut buffer = OwnedBuffer::allocate(
            device,
            &instance.get_physical_device_memory_properties(physical),
            SIZE as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(source)?;
        Ok(BillboardSeed(buffer))
    }
}

#[inline]
unsafe fn word(p: usize, off: usize) -> usize {
    unsafe { ((p + off) as *const usize).read_unaligned() }
}

/// `spill` is the GPR spill of attach_ps5_txd_views._SAVE, not its aligned
/// SIMD save area. This detour replaces a CALL, so outgoing arg0 is +0xd0.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_tail_a_seed(
    image: usize,
    spill: usize,
    rbp: usize,
) -> u32 {
    unsafe {
        if image == 0 || spill == 0 || rbp == 0 {
            return ERROR;
        }
        // 03828380 <- 03507B50 <- 064D2A90. Do not select unrelated callers
        // of the same constructor; do not inspect their argument pointers.
        if word(rbp, 8) != image + SHIFT + 0x0350_9c34 {
            return STOCK;
        }
        let parent = word(rbp, 0);
        if parent == 0 || word(parent, 8) != image + SHIFT + 0x064d_899c {
            return STOCK;
        }
        if word(image, SHIFT + OWNER) != 0 {
            return ERROR;
        }
        let desc = rbp.wrapping_sub(0x5058);
        let source = rbp.wrapping_sub(0x5030);
        if word(spill, 0x20) as u32 != 256
            || word(spill, 0x28) as u32 != 80
            || word(spill, 0x30) as u32 != 0
            || word(spill, 0x38) != desc
            || word(spill, 0x18) as u32 != 8
            || word(spill, 0x10) as u32 != 0
            || word(spill, 0xd0) != 0x2d
            || word(spill, 0xd8) != 0
            || word(spill, 0xe0) != 0
            || word(desc, 0) != source
            || word(desc, 8) != SIZE
            || word(desc, 16) != 0
            || word(desc, 24) != 0
            || word(desc, 29) != 0
        {
            return ERROR;
        }
        let bytes = std::slice::from_raw_parts(source as *const u8, SIZE);
        let Ok(result) = with_startup_device(|instance, physical, device| {
            let Ok(mut streams) = STREAMS.lock() else {
                return Ok(ERROR);
            };
            if streams.contains_key(&image) {
                return Ok(ERROR);
            }
            match upload(instance, physical, device, bytes) {
                Ok(seed) => {
                    streams.insert(image, Arc::new(seed));
                    Ok(LIVE)
                }
                Err(error) => {
                    eprintln!("billboard fallback upload: {error:#}");
                    Ok(NULL_FAILURE)
                }
            }
        }) else {
            return NULL_FAILURE;
        };
        result
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_tail_a_seed_state(image: usize, retire: u32) -> u32 {
    let Ok(mut streams) = STREAMS.lock() else {
        return ERROR;
    };
    let live = if retire == 1 {
        streams.remove(&image).is_some()
    } else {
        streams.contains_key(&image)
    };
    u32::from(live)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_seeded_range_on_rtx_5080() -> Result<()> {
        unsafe {
            let entry = ash::Entry::load()?;
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default(), None)?;
            let result = (|| -> Result<()> {
                let physical = instance
                    .enumerate_physical_devices()?
                    .into_iter()
                    .find(|&p| {
                        let properties = instance.get_physical_device_properties(p);
                        properties
                            .device_name_as_c_str()
                            .is_ok_and(|name| name.to_string_lossy().contains("RTX 5080"))
                    })
                    .ok_or_else(|| anyhow::anyhow!("RTX 5080 not found"))?;
                let family = instance
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .position(|q| {
                        q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::TRANSFER)
                    })
                    .ok_or_else(|| anyhow::anyhow!("no transfer queue"))?
                    as u32;
                let queue_info = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&[1.0])];
                let device = instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info),
                    None,
                )?;
                let result = (|| -> Result<()> {
                    let source: Vec<u8> = (0..SIZE).map(|i| (i ^ (i >> 8)) as u8).collect();
                    assert!(upload(&instance, physical, &device, &source[..SIZE - 1]).is_err());
                    let range = upload(&instance, physical, &device, &source)?.binding();
                    assert_ne!(range.buffer, vk::Buffer::null());
                    assert_eq!((range.offset, range.range), (0, 0x5000));
                    Ok(())
                })();
                device.destroy_device(None);
                result
            })();
            instance.destroy_instance(None);
            result
        }
    }
}
