//! Device-local meshlet resources created during the post-RDP startup call.
//!
//! The first three buffers are deferred reservations in retail. The packed
//! 0x00B10028 is recorded with those reservations and their view descriptors;
//! the preceding producer supplies the actual count and four-byte stride.
//! The remaining six have a null source record. No constructor initializes
//! content. Dedicated native storage preserves independent buffer identity.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_meshlet_tessellation::skylinevice_startup_meshlet_tessellation_is_native;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const CALLER_RETURN: usize = 0x0655_e577;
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

const fn recipe(root: usize, view: usize, words: u32, kind: BindingKind) -> Recipe {
    Recipe {
        root,
        view,
        words,
        kind,
    }
}

// ELF publication slots, in constructor order. Every explicit view covers the
// full buffer (start word 0, count -1, override stride 0).
const RECIPES: [Recipe; 9] = [
    recipe(0x0bdb_04b0, 0x0bdb_04b8, 0x60, BindingKind::Uint),
    recipe(0x0bdb_04c8, 0x0bdb_04d0, 0x6000, BindingKind::Uint),
    recipe(0x0bdb_04e0, 0x0bdb_04e8, 0x2a_0000, BindingKind::Uint),
    recipe(0x0bdb_04f8, 0x0bdb_0500, 0x8000, BindingKind::Indirect),
    recipe(0x0bdb_0510, 0x0bdb_0520, 0x8_0000, BindingKind::Uint),
    recipe(0x0bdb_0518, 0x0bdb_0528, 0x8_0000, BindingKind::Uint),
    recipe(0x0bdb_0530, 0x0bdb_0550, 0x2000, BindingKind::Indirect),
    recipe(0x0bdb_0538, 0x0bdb_0558, 0x2000, BindingKind::Indirect),
    recipe(0x0bdb_0540, 0x0bdb_0560, 0x2000, BindingKind::Indirect),
];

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
}

impl StartupMeshletBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.handle())
            .range(self.size)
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
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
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
            usage |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
        } else {
            // 0x000115B0 passes this backing to the indexed parameter consumer
            // via sceAgcDcbSetBaseIndirectArgs (e.g. 0x0009BF73, 0x00300E68).
            usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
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
        Ok(Self { view, buffer, size })
    }
}

struct Resources {
    image: usize,
    buffers: Vec<Arc<StartupMeshletBuffer>>,
}

static RESOURCES: Mutex<Option<Resources>> = Mutex::new(None);

/// Bits follow RECIPES order and become visible only after allocation and view
/// creation. The attacher uses them to distinguish native from stock roots.
#[unsafe(no_mangle)]
pub static skylinevice_startup_meshlet_resource_mask: AtomicU32 = AtomicU32::new(0);

/// Resolve a real buffer by either logical root or full-range view ELF address.
/// A recording retains the returned lease through abort or GPU retirement.
pub(crate) fn startup_meshlet_buffer(
    image: usize,
    slot: usize,
) -> Result<Arc<StartupMeshletBuffer>> {
    let index = RECIPES
        .iter()
        .position(|recipe| recipe.root == slot || recipe.view == slot)
        .context("unknown meshlet buffer slot")?;
    let owner = RESOURCES
        .lock()
        .map_err(|_| anyhow::anyhow!("meshlet resource lock poisoned"))?;
    owner
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.buffers.get(index))
        .cloned()
        .context("missing native meshlet buffer")
}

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
        if image.addr().checked_add(CALLER_RETURN) != Some(caller)
            || !skylinevice_startup_meshlet_tessellation_is_native()
        {
            return Ok(0);
        }
        let range = match site {
            0x0299_4009 => 0..1,
            0x0299_40a3 => 1..2,
            0x0299_4126 => 2..3,
            0x0299_4196 => 3..4,
            0x0299_4262 => 4..9,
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
