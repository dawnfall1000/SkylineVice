//! Device-backed structured buffers produced by the deferred lighting warmup.

use crate::startup_post_services::with_startup_deferred_lighting_buffers;
use crate::startup_deferred_declarations::deferred_declarations;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::Arc;

const ELF_TO_PE: usize = 0x10000;
fn caller_return() -> usize {
    sv_core::sym!("DeferredCpuRecipesDeferredCpuRecipesAnchor30") + ELF_TO_PE
}
const COUNT: u32 = 0x180;
const STRIDE: u32 = 0x10;
const SIZE: vk::DeviceSize = (COUNT as u64) * (STRIDE as u64);
fn roots() -> [usize; 2] {
    [sv_core::sym!("DeferredLightingBuffersCell_0B5E8ED0"), sv_core::sym!("DeferredLightingBuffersCell_0B5E8ED8")]
}
fn views() -> [usize; 2] {
    [sv_core::sym!("DeferredLightingBuffersCell_0B5E8EE0"), sv_core::sym!("DeferredLightingBuffersCell_0B5E8EE8")]
}

pub(crate) struct DeferredLightingBuffer {
    backing: OwnedBuffer,
}

impl DeferredLightingBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.handle())
            .range(SIZE)
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (COUNT, STRIDE)
    }
}

pub(crate) type Banks = BTreeMap<usize, [Arc<DeferredLightingBuffer>; 2]>;

/// The inline view and separately published view both cover the same root.
/// Hold the returned Arc through the consumer's frame submission.
pub(crate) fn deferred_lighting_buffer(
    image: usize,
    slot: usize,
) -> Result<Option<Arc<DeferredLightingBuffer>>> {
    let index = roots()
        .into_iter()
        .zip(views())
        .position(|(root, view)| slot == root || slot == view)
        .context("unknown deferred lighting buffer slot")?;
    Ok(with_startup_deferred_lighting_buffers(|_, _, _, banks| {
        Ok(banks.get(&image).map(|bank| bank[index].clone()))
    })?.flatten())
}

/// 02522979 enters the two authored 25D58D0 and 135DB40 pairs. The
/// engine format code 0x2D is structured storage and the source record is null.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_lighting_buffers(
    image: usize,
    caller: usize,
) -> u32 {
    effect_bridge_result("prepare deferred lighting structured buffers", || {
        if caller.checked_sub(image) != Some(caller_return())
            || deferred_declarations(image)?.is_none()
        {
            return Ok(0);
        }
        let occupied = roots().into_iter().chain(views()).any(|slot| unsafe {
            ((image + ELF_TO_PE + slot) as *const usize).read_unaligned() != 0
        });
        Ok(with_startup_deferred_lighting_buffers(|instance, physical, device, banks| {
            if occupied {
                if banks.contains_key(&image) {
                    sv_core::startup_guard_log::observe_once("deferred lighting buffers stock beside native", 0, || {
                        "deferred lighting roots already published while native buffers exist; original path runs".into()
                    });
                }
                return Ok(0);
            }
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(
                SIZE <= u64::from(limits.max_storage_buffer_range),
                "deferred lighting buffer exceeds Vulkan storage range"
            );
            let allocate = || {
                let backing = unsafe {
                    OwnedBuffer::allocate(
                        device,
                        &memory,
                        SIZE,
                        vk::BufferUsageFlags::STORAGE_BUFFER,
                        vk::MemoryPropertyFlags::DEVICE_LOCAL,
                    )
                }.context("deferred lighting root allocation failed before its required explicit view")?;
                Ok::<_, anyhow::Error>(Arc::new(DeferredLightingBuffer { backing }))
            };
            // A null root would take the stock explicit-view diagnosis, not
            // the successful rejoin. Leave both ranges undefined and publish
            // neither if either allocation fails.
            let next = [allocate()?, allocate()?];
            banks.insert(image, next);
            eprintln!("SkylineVice retained two deferred lighting structured roots and full-range aliases ({SIZE:#x} bytes each)");
            Ok(1)
        })?.unwrap_or(0))
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_lighting_buffer(
    image: usize,
    site: usize,
    mask: u32,
    index: u32,
) -> u32 {
    effect_bridge_result("guard deferred lighting buffer binding", || {
        Ok(with_startup_deferred_lighting_buffers(|_, _, _, banks| {
            if banks.contains_key(&image) {
                anyhow::bail!("deferred lighting structured buffer at ELF {site:#x} (mask {mask}, index {index}) requires native binding");
            }
            Ok(0)
        })?.unwrap_or(0))
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_deferred_lighting_buffers(image: usize) -> u32 {
    effect_bridge_result("retire deferred lighting structured buffers", || {
        Ok(with_startup_deferred_lighting_buffers(|_, _, _, banks| {
            Ok(u32::from(banks.remove(&image).is_some()))
        })?.unwrap_or(0))
    })
    .unwrap_or(2)
}
