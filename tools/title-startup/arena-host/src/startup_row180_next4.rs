//! Row 180 initialized two-lane structured bank, ELF 064D8979 -> 0394FD20.
//! Keep the stock CPU source and 0x40 shell; replace the descriptor-backed
//! children at the engine wrapper. No native handle goes into guest slots.
use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const SHELL: usize = 0x0c62_ba98;
const SOURCE: usize = 0x0c62_baa0;
const COUNT: u32 = 0x5dc0;
const STRIDE: u32 = 0x40;
const BYTES: usize = COUNT as usize * STRIDE as usize;
const FLAGS: u32 = 0x108;

pub(crate) struct Bank([OwnedBuffer; 2]);

impl Bank {
    fn create(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
        source: &[u8],
    ) -> Result<Self> {
        unsafe {
            let limits = instance.get_physical_device_properties(physical).limits;
            let memory = instance.get_physical_device_memory_properties(physical);
            ensure!(
                source.len() == BYTES && BYTES <= limits.max_storage_buffer_range as usize,
                "row 180 initialized bank range is unavailable"
            );
            // Exactly two independent lanes (mode 0); logical bytes already satisfy
            // the stock flag-8 128-byte allocation rounding. Structured ranges are
            // storage buffers, not formatted VkBufferViews.
            let lane = || -> Result<OwnedBuffer> {
                let mut buffer = OwnedBuffer::allocate(
                    device,
                    &memory,
                    BYTES as u64,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                buffer.write_full(source)?;
                Ok(buffer)
            };
            Ok(Self([lane()?, lane()?]))
        }
    }

    pub(crate) fn binding(&self, frame_tag: u32) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.0[(frame_tag & 1) as usize].handle())
            .range(BYTES as u64)
    }
}

static BANKS: Mutex<BTreeMap<usize, (usize, Arc<Bank>)>> = Mutex::new(BTreeMap::new());

/// The renderer must keep the Arc through fence completion and separately order
/// CPU writes to the selected lane. No frame consumer is wired by this module.
#[allow(dead_code)]
pub(crate) fn acquire(image: usize, shell: usize) -> Option<Arc<Bank>> {
    let banks = BANKS.lock().ok()?;
    let (owner, bank) = banks.get(&image)?;
    (*owner == shell).then(|| Arc::clone(bank))
}

pub(crate) fn retire_device() -> bool {
    let mut banks = BANKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let live = !banks.is_empty();
    banks.clear();
    live
}

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

/// Only the exact stock caller 0394FDEE can enter this bridge. 1 successful,
/// 2 rejected owner/contract (UD2), 3 backing failure (returns AL=false at
/// 0394FFB1, retaining the original TLS diagnostic/INT41 policy).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_next4_create(
    image: usize,
    shell: usize,
    count: u32,
    stride: u32,
    descriptor: usize,
    flags: u32,
) -> u32 {
    effect_bridge_result("row 180 initialized structured bank", || {
        ensure!(
            image != 0
                && shell != 0
                && descriptor != 0
                && count == COUNT
                && stride == STRIDE
                && flags == FLAGS,
            "row 180 bank engine arguments changed"
        );
        let source = unsafe { get::<usize>(image, PE_SHIFT + SOURCE) };
        ensure!(
            source != 0
                && shell == unsafe { get(image, PE_SHIFT + SHELL) }
                && source == unsafe { get(descriptor, 0) }
                && BYTES == unsafe { get(descriptor, 8) }
                && [0, 8, 0x10, 0x18]
                    .into_iter()
                    .all(|off| unsafe { get::<u64>(shell, off) == 0 }),
            "row 180 bank shell/source is not the fresh exact owner"
        );
        let source = unsafe { std::slice::from_raw_parts(source as *const u8, BYTES) };
        let allocation = with_startup_device(|instance, physical, device| {
            Bank::create(instance, physical, device, source)
        });
        match allocation {
            Ok(bank) => {
                let mut banks = BANKS
                    .lock()
                    .map_err(|_| anyhow::anyhow!("bank registry poisoned"))?;
                ensure!(
                    !banks.contains_key(&image),
                    "row 180 bank already published"
                );
                banks.insert(image, (shell, Arc::new(bank)));
                eprintln!("ENGINE_ROW180_NEXT4_BANK shell={shell:#x} lanes=2 bytes={BYTES:#x}");
                Ok(1)
            }
            Err(error) => {
                eprintln!("SkylineVice row 180 initialized bank backing failed: {error:#}");
                Ok(3)
            }
        }
    })
    .unwrap_or(2)
}

/// Used at exact RIP loads of the shell. 0 replays stock; 1 is an owned legacy
/// reader that must trap; 2 is a mixed publication or broken registry (trap).
/// Retirement drops the registry reference before replaying stock CPU cleanup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_next4_access(image: usize, retire: u32) -> u32 {
    effect_bridge_result("row 180 initialized bank access", || {
        let mut banks = BANKS
            .lock()
            .map_err(|_| anyhow::anyhow!("bank registry poisoned"))?;
        let Some((owner, _)) = banks.get(&image) else {
            return Ok(0);
        };
        ensure!(
            *owner == unsafe { get(image, PE_SHIFT + SHELL) },
            "row 180 initialized bank publication changed"
        );
        if retire == 1 {
            banks.remove(&image);
            Ok(0)
        } else {
            Ok(1)
        }
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_or_malformed_never_needs_a_device() {
        unsafe {
            assert_eq!(skylinevice_row180_next4_access(37, 0), 0);
            assert_eq!(
                skylinevice_row180_next4_create(37, 88, COUNT - 1, STRIDE, 99, FLAGS),
                2
            );
        }
    }

    #[test]
    fn rtx5080_seeded_independent_storage_ranges() -> anyhow::Result<()> {
        if std::env::var_os("SKYLINEVICE_NEXT4_GPU").is_none() {
            return Ok(());
        }
        unsafe {
            let entry = ash::Entry::load()?;
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default(), None)?;
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    instance
                        .get_physical_device_properties(p)
                        .device_name_as_c_str()
                        .is_ok_and(|s| s.to_string_lossy().contains("RTX 5080"))
                })
                .ok_or_else(|| anyhow::anyhow!("RTX 5080 not found"))?;
            eprintln!(
                "next4 device {:?}",
                instance
                    .get_physical_device_properties(physical)
                    .device_name_as_c_str()?
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_count != 0 && f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .ok_or_else(|| anyhow::anyhow!("no compute queue"))?;
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&[
                    vk::DeviceQueueCreateInfo::default()
                        .queue_family_index(family as u32)
                        .queue_priorities(&[1.0]),
                ]),
                None,
            )?;
            let mut source = vec![0u8; BYTES];
            source[0] = 0xa5;
            source[BYTES - 1] = 0x5a;
            let mut bank = Bank::create(&instance, physical, &device, &source)?;
            assert_ne!(bank.binding(0).buffer, bank.binding(1).buffer);
            assert_eq!(bank.binding(0).buffer, bank.binding(u32::MAX - 1).buffer);
            assert_eq!(bank.binding(1).range, BYTES as u64);
            for buffer in &mut bank.0 {
                let ptr = buffer.map_coherent()?;
                assert_eq!(std::slice::from_raw_parts(ptr, BYTES), source);
            }
            drop(bank);
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
