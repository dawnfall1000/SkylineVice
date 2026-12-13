//! Device-local meshlet resources created during the post-RDP startup call.
//!
//! The first three buffers are deferred reservations in retail. The packed
//! 0x00B10028 is recorded with those reservations and their view descriptors;
//! the preceding producer supplies the actual count and four-byte stride.
//! The remaining six have a null source record. No constructor initializes
//! content. Dedicated native storage preserves independent buffer identity.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_meshlet_tessellation::skylinevice_startup_meshlet_tessellation_is_native;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

static CALLER_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ResumeRetailAfterMeshletAndInitializeVisibility") + 0x10000);
const PE_SHIFT: usize = 0x1_0000;

#[derive(Clone, Copy)]
enum BindingKind {
    Uint,
    Indirect,
}

struct Recipe {
    root: usize,
    view: usize,
    words: u32,
    kind: BindingKind,
}

impl Recipe {
    fn usage(&self) -> vk::BufferUsageFlags {
        use vk::BufferUsageFlags as Usage;
        let mut usage = Usage::STORAGE_BUFFER;
        usage |= match self.kind {
            BindingKind::Uint => Usage::UNIFORM_TEXEL_BUFFER | Usage::STORAGE_TEXEL_BUFFER,
            // 000115B0 passes this backing to the indexed parameter consumer.
            BindingKind::Indirect => Usage::INDIRECT_BUFFER,
        };
        // Only the CS673 bin table receives a vkCmdUpdateBuffer before use.
        if self.root == sv_core::sym!("RetailMeshletTessellationUint1Root") {
            usage |= Usage::TRANSFER_DST;
        }
        usage
    }
}

fn recipe(root: usize, view: usize, words: u32, kind: BindingKind) -> Recipe {
    Recipe {
        root,
        view,
        words,
        kind,
    }
}

// ELF publication slots, in constructor order. Every explicit view covers the
// full buffer (start word 0, count -1, override stride 0).
static RECIPES: std::sync::LazyLock<[Recipe; 9]> = std::sync::LazyLock::new(|| {
    [
        recipe(
            sv_core::sym!("RetailMeshletTessellationUint1Root"),
            sv_core::sym!("RetailMeshletTessellationUint1Binding"),
            0x60,
            BindingKind::Uint,
        ),
        recipe(
            sv_core::sym!("RetailMeshletTessellationUint2Root"),
            sv_core::sym!("RetailMeshletTessellationUint2Binding"),
            0x6000,
            BindingKind::Uint,
        ),
        recipe(
            sv_core::sym!("RetailMeshletTessellationUint3Root"),
            sv_core::sym!("RetailMeshletTessellationUint3Binding"),
            0x2a_0000,
            BindingKind::Uint,
        ),
        recipe(
            sv_core::sym!("RetailMeshletTessellationIndirect4Root"),
            sv_core::sym!("RetailMeshletTessellationIndirect4Binding"),
            0x8000,
            BindingKind::Indirect,
        ),
        recipe(
            sv_core::sym!("RetailMeshletCullingUint5Root"),
            sv_core::sym!("RetailMeshletCullingUint5Binding"),
            0x8_0000,
            BindingKind::Uint,
        ),
        recipe(
            sv_core::sym!("RetailMeshletCullingUint6Root"),
            sv_core::sym!("RetailMeshletCullingUint6Binding"),
            0x8_0000,
            BindingKind::Uint,
        ),
        recipe(
            sv_core::sym!("RetailMeshletCullingIndirect7Root"),
            sv_core::sym!("RetailMeshletCullingIndirect7Binding"),
            0x2000,
            BindingKind::Indirect,
        ),
        recipe(
            sv_core::sym!("RetailMeshletCullingIndirect8Root"),
            sv_core::sym!("RetailMeshletCullingIndirect8Binding"),
            0x2000,
            BindingKind::Indirect,
        ),
        recipe(
            sv_core::sym!("RetailMeshletCullingIndirect9Root"),
            sv_core::sym!("RetailMeshletCullingIndirect9Binding"),
            0x2000,
            BindingKind::Indirect,
        ),
    ]
});

struct UintView {
    device: Device,
    handle: vk::BufferView,
}

impl Drop for UintView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

pub(crate) struct StartupMeshletBuffer {
    // Drop the view before its backing buffer.
    view: Option<UintView>,
    buffer: OwnedBuffer,
    size: vk::DeviceSize,
    usage: vk::BufferUsageFlags,
}

impl StartupMeshletBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.handle())
            .range(self.size)
    }

    /// The constructor creates a full-range R32_UINT view over words.
    /// The same byte step applies to indexed atomics through the SSBO alias.
    pub(crate) fn uint_stride(&self) -> Result<u32> {
        self.uint_view().context("meshlet stride requested for an untyped allocation")?;
        Ok(std::mem::size_of::<u32>() as u32)
    }

    pub(crate) fn uint_view(&self) -> Option<vk::BufferView> {
        self.view.as_ref().map(|view| view.handle)
    }

    /// # Safety
    /// These handles belong to the same live logical Vulkan device. The device
    /// must outlive the resulting buffer and any recorded uses.
    unsafe fn create(
        device: &Device,
        limits: &vk::PhysicalDeviceLimits,
        memory: &vk::PhysicalDeviceMemoryProperties,
        format: vk::FormatProperties,
        recipe: &Recipe,
    ) -> Result<Self> {
        let size = u64::from(recipe.words) * 4;
        let usage = recipe.usage();
        let typed = matches!(recipe.kind, BindingKind::Uint);
        ensure!(
            size <= u64::from(limits.max_storage_buffer_range),
            "meshlet buffer exceeds Vulkan storage range"
        );
        if typed {
            ensure!(
                recipe.words <= limits.max_texel_buffer_elements,
                "meshlet buffer exceeds Vulkan texel range"
            );
            ensure!(
                format.buffer_features.contains(
                    vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                        | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
                ),
                "Vulkan device lacks read/write R32_UINT texel buffers"
            );
        }
        let buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                size,
                usage,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )
        }?;
        let view = if typed {
            let handle = unsafe {
                device.create_buffer_view(
                    &vk::BufferViewCreateInfo::default()
                        .buffer(buffer.handle())
                        .format(vk::Format::R32_UINT)
                        .range(size),
                    None,
                )
            }
            .context("create full-range meshlet R32_UINT view")?;
            Some(UintView {
                device: device.clone(),
                handle,
            })
        } else {
            None
        };
        Ok(Self { view, buffer, size, usage })
    }
}

struct Resources {
    image: usize,
    buffers: Vec<Arc<StartupMeshletBuffer>>,
}

static RESOURCES: Mutex<Option<Resources>> = Mutex::new(None);

/// Lease one live tessellation bank in constructor order. The culling suffix
/// has an independent publication point and is not required by CS673.
pub(crate) fn tessellation_buffers(image: usize) -> Result<[Arc<StartupMeshletBuffer>; 4]> {
    let owner = RESOURCES.lock().map_err(|_| anyhow::anyhow!("meshlet resource lock poisoned"))?;
    let owner = owner.as_ref().context("missing startup meshlet resources")?;
    ensure!(image != 0 && owner.image == image, "tessellation buffer title mismatch");
    let bank = owner.buffers.first_chunk::<4>().context("incomplete tessellation bank")?;
    for (i, buffer) in bank.iter().enumerate() {
        let recipe = &RECIPES[i];
        let handle = buffer.buffer.handle();
        ensure!(
            handle != vk::Buffer::null() && bank[..i].iter().all(|other| other.buffer.handle() != handle),
            "null or aliased tessellation buffer {i}"
        );
        ensure!(
            buffer.size == u64::from(recipe.words) * 4 && buffer.usage == recipe.usage(),
            "tessellation buffer {i} size or usage mismatch"
        );
        let valid_view = match (recipe.kind, buffer.uint_view()) {
            (BindingKind::Uint, Some(view)) => view != vk::BufferView::null(),
            (BindingKind::Indirect, None) => true,
            _ => false,
        };
        ensure!(valid_view, "tessellation buffer {i} view mismatch");
    }
    Ok(bank.clone())
}

/// Bits follow RECIPES order and become visible only after allocation and view
/// creation. The attacher uses them to distinguish native from stock roots.
#[unsafe(no_mangle)]
pub static skylinevice_startup_meshlet_resource_mask: AtomicU32 = AtomicU32::new(0);

/// 0 replays the original producer, 1 selects the native rejoin, 2 stops at the
/// failed producer. The four prefix cuts preserve the stock scalar stores
/// between pairs. The five suffix pairs have no interleaved scalar stores.
///
/// # Safety
/// The byte-checked bridge passes the pinned PE image and outer return address.
/// The mapped root and view slots must be readable through the call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_meshlet_resources(
    image: *const u8,
    caller: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("startup meshlet resources", || {
        ensure!(!image.is_null(), "missing meshlet title image");
        if image.addr().checked_add(*CALLER_RETURN) != Some(caller)
            || !skylinevice_startup_meshlet_tessellation_is_native()
        {
            return Ok(0);
        }
        let range = match site {
            s if s == sv_core::sym!("CreateRetailMeshletFirstTessellationBuffer") => 0..1,
            s if s == sv_core::sym!("CreateRetailMeshletSecondTessellationBuffer") => 1..2,
            s if s == sv_core::sym!("CreateRetailMeshletThirdTessellationBuffer") => 2..3,
            s if s == sv_core::sym!("CreateRetailMeshletTessellationIndirectBuffer") => 3..4,
            s if s == sv_core::sym!("CreateRetailMeshletCullingBufferGroup") => 4..9,
            _ => anyhow::bail!("unknown meshlet resource producer ELF {site:#x}"),
        };
        let mut owner = RESOURCES
            .lock()
            .map_err(|_| anyhow::anyhow!("meshlet resource lock poisoned"))?;
        match owner.as_ref() {
            Some(owner) => ensure!(
                owner.image == image.addr() && owner.buffers.len() == range.start,
                "unexpected meshlet resource creation order or title owner"
            ),
            None => ensure!(range.start == 0, "missing earlier meshlet resources"),
        }
        for recipe in &RECIPES[range.clone()] {
            for slot in [recipe.root, recipe.view] {
                ensure!(
                    unsafe { image.add(slot + PE_SHIFT).cast::<usize>().read_unaligned() } == 0,
                    "meshlet buffer replacement requires retiring the existing title root {slot:#x}"
                );
            }
        }
        let buffers = with_startup_device(|instance, physical, device| unsafe {
            let limits = instance.get_physical_device_properties(physical).limits;
            let memory = instance.get_physical_device_memory_properties(physical);
            let format =
                instance.get_physical_device_format_properties(physical, vk::Format::R32_UINT);
            RECIPES[range.clone()]
                .iter()
                .map(|recipe| {
                    StartupMeshletBuffer::create(device, &limits, &memory, format, recipe)
                        .map(Arc::new)
                        .with_context(|| {
                            format!(
                                "meshlet GPU buffer ELF {:#x} with {} words",
                                recipe.root, recipe.words
                            )
                        })
                })
                .collect::<Result<Vec<_>>>()
        })?;
        let owner = owner.get_or_insert_with(|| Resources {
            image: image.addr(),
            buffers: Vec::with_capacity(RECIPES.len()),
        });
        owner.buffers.extend(buffers);
        skylinevice_startup_meshlet_resource_mask.store((1 << range.end) - 1, Ordering::Release);
        if matches!(range.end, 4 | 9) {
            eprintln!(
                "SkylineVice retained {} startup meshlet GPU buffers and full-range bindings",
                range.end
            );
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// Detach the title's meshlet resource bank before the original null-safe
/// release sequence at ELF 0x06F66BEA. Outstanding consumers retain their own
/// Arc leases. Cold stock teardown has no native bank to detach.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_release_startup_meshlet_resources(image: usize) -> bool {
    effect_bridge_result("release startup meshlet resources", || {
        let retired = {
            let mut owner = RESOURCES
                .lock()
                .map_err(|_| anyhow::anyhow!("meshlet resource lock poisoned"))?;
            ensure!(
                owner.as_ref().is_none_or(|owner| owner.image == image),
                "unexpected meshlet teardown title image"
            );
            skylinevice_startup_meshlet_resource_mask.store(0, Ordering::Release);
            owner.take()
        };
        drop(retired);
        Ok(true)
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tessellation_table_is_the_only_transfer_destination() {
        use vk::BufferUsageFlags as Usage;
        assert_eq!(RECIPES[..4].iter().map(|r| r.words).collect::<Vec<_>>(),
            [0x60, 0x6000, 0x2a_0000, 0x8000]);
        for (i, recipe) in RECIPES.iter().enumerate() {
            let mut expected = Usage::STORAGE_BUFFER;
            expected |= if matches!(i, 0..=2 | 4..=5) {
                Usage::UNIFORM_TEXEL_BUFFER | Usage::STORAGE_TEXEL_BUFFER
            } else {
                Usage::INDIRECT_BUFFER
            };
            if i == 0 {
                expected |= Usage::TRANSFER_DST;
            }
            assert_eq!(recipe.usage(), expected, "meshlet buffer {i}");
        }
        let same_size = recipe(RECIPES[1].root, RECIPES[1].view, 0x60, BindingKind::Uint);
        assert!(!same_size.usage().contains(Usage::TRANSFER_DST));
    }
}
