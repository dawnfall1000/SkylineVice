//! Row 180 compute graph buffer ownership. No guest GPU descriptor is published.

use super::{GRAPH, PE_SHIFT, skylinevice_row180_hair_graph_native};
use crate::sched::renderer_banks::with_startup_row180_compute_graph;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::atomic::Ordering;

const NATIVE: u8 = 1 << GRAPH;
const DECLARATION: usize = 0x0e4e_a188;
const ROOTS: [usize; 2] = [0x0e4e_a1a8, 0x0e4e_a1c8];
const COUNTS: [u32; 2] = [0x00c0_0000, 0x0008_0000];
const FORMATS: [(vk::Format, u32); 2] = [
    (vk::Format::R16_UINT, 2),
    (vk::Format::R16G16B16A16_UINT, 8),
];

struct View {
    device: Device,
    handle: vk::BufferView,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

struct Root {
    // Field order: both aliases must be destroyed before their backing.
    aliases: Option<[View; 2]>,
    allocation: OwnedBuffer,
    bytes: u64,
}

impl Root {
    fn allocate(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        elements: u32,
    ) -> Result<Self> {
        let bytes = u64::from(elements) * 2;
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let required = vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
            | vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER;
        for (format, stride) in FORMATS {
            let properties =
                unsafe { instance.get_physical_device_format_properties(physical, format) };
            ensure!(
                properties.buffer_features.contains(required)
                    && bytes % u64::from(stride) == 0
                    && bytes / u64::from(stride) <= u64::from(limits.max_texel_buffer_elements),
                "compute graph {format:?} texel view unsupported for {bytes} bytes"
            );
        }
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        // The recovered producer has no CPU seed. The first operational writer
        // is not lowered by this group; keep the backing device-local.
        let allocation = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                    | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?
        };
        Ok(Self {
            aliases: None,
            allocation,
            bytes,
        })
    }

    fn publish_views(&mut self, device: &Device) -> Result<()> {
        ensure!(
            self.aliases.is_none(),
            "compute graph views already published"
        );
        let create = |(format, _)| -> Result<View> {
            let info = vk::BufferViewCreateInfo::default()
                .buffer(self.allocation.handle())
                .format(format)
                .offset(0)
                .range(self.bytes);
            let handle = unsafe { device.create_buffer_view(&info, None) }
                .with_context(|| format!("create compute graph {format:?} view"))?;
            Ok(View {
                device: device.clone(),
                handle,
            })
        };
        // A failed second allocation drops the first view without publishing either.
        self.aliases = Some([create(FORMATS[0])?, create(FORMATS[1])?]);
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Resources {
    image: Option<usize>,
    roots: [Option<Root>; 2],
}

impl Resources {
    pub(crate) fn clear(&mut self) {
        // No GPU recording can retain this owner yet. Follow stock pair order.
        for root in &mut self.roots {
            drop(root.take());
        }
        self.image = None;
    }
}

fn native() -> bool {
    skylinevice_row180_hair_graph_native.load(Ordering::Acquire) & NATIVE != 0
}

unsafe fn check_guest_cells(image: usize) -> Result<()> {
    // SAFETY: the attacher supplies the mapped title image, and these fields are
    // precisely the stock declaration, root, and view publications it checks.
    let read = |rva| unsafe { ((image + PE_SHIFT + rva) as *const usize).read_unaligned() };
    ensure!(
        read(DECLARATION) == 0,
        "stock compute graph declaration overlaps native ownership"
    );
    for root in ROOTS {
        let flags = unsafe { ((image + PE_SHIFT + root + 0x18) as *const u32).read_unaligned() };
        ensure!(
            read(root) == 0 && read(root + 8) == 0 && read(root + 0x10) == 0 && flags >> 30 == 0,
            "stock compute graph buffer overlaps native ownership at {root:#x}"
        );
    }
    Ok(())
}

/// The attacher verifies the original SysV live-ins and passes 0/1 for the
/// first/second root, 2/3 for their paired view builders. Return 0 for stock,
/// 1 for native, and 2 for a native failure (never fall through to stock GPU).
///
/// # Safety
/// `image` must be the live title mapping with the verified graph cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_compute_graph_resource(
    image: usize,
    operation: usize,
) -> u32 {
    if !native() {
        return 0;
    }
    effect_bridge_result("row 180 compute graph resource", || {
        ensure!(operation < 4, "invalid compute graph operation");
        let index = operation & 1;
        let declaration = full_effects()?;
        let slots = declaration
            .row180_hair_graph
            .0
            .lock()
            .ok()
            .context("graph declaration lock poisoned")?;
        ensure!(
            slots[GRAPH]
                .as_ref()
                .is_some_and(|present| present.image == image),
            "missing compute graph declaration for image"
        );
        unsafe { check_guest_cells(image)? };
        with_startup_row180_compute_graph(|instance, physical, device, resources| {
            ensure!(
                resources.image.is_none() || resources.image == Some(image),
                "compute graph resource image changed"
            );
            if operation < 2 {
                ensure!(
                    resources.roots[index].is_none(),
                    "compute graph root already published"
                );
                ensure!(
                    index == 0
                        || resources.roots[0]
                            .as_ref()
                            .is_some_and(|first| first.aliases.is_some()),
                    "compute graph second root before first views"
                );
                resources.roots[index] =
                    Some(Root::allocate(instance, physical, device, COUNTS[index])?);
                resources.image = Some(image);
            } else {
                resources.roots[index]
                    .as_mut()
                    .context("compute graph alias has no root")?
                    .publish_views(device)?;
            }
            Ok(1)
        })?
        .context("missing renderer for native compute graph")
    })
    .unwrap_or(2)
}

/// Retire the graph, independently of the adjacent hair declaration.
///
/// # Safety
/// `image` must be the live title mapping at the verified retirement store.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_compute_graph(image: usize) -> u32 {
    if !native() {
        return 0;
    }
    effect_bridge_result("row 180 compute graph retirement", || {
        let declaration = full_effects()?;
        let mut slots = declaration
            .row180_hair_graph
            .0
            .lock()
            .ok()
            .context("graph declaration lock poisoned")?;
        ensure!(
            slots[GRAPH]
                .as_ref()
                .is_some_and(|present| present.image == image),
            "compute graph retirement image changed"
        );
        unsafe { check_guest_cells(image)? };
        with_startup_row180_compute_graph(|_, _, _, resources| {
            ensure!(
                resources.image.is_none() || resources.image == Some(image),
                "compute graph retirement owner changed"
            );
            resources.clear();
            Ok(())
        })?;
        slots[GRAPH].take();
        skylinevice_row180_hair_graph_native.fetch_and(!NATIVE, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a Vulkan device and the process-global renderer pool"]
    fn row180_compute_graph_vulkan() -> Result<()> {
        ensure!(crate::renderer_resources::skylinevice_initialize_renderer_pool(256));
        with_startup_row180_compute_graph(|instance, physical, device, resources| {
            let properties = unsafe { instance.get_physical_device_properties(physical) };
            eprintln!(
                "compute graph fixture on {}",
                properties.device_name_as_c_str()?.to_string_lossy()
            );
            for (index, elements) in COUNTS.into_iter().enumerate() {
                let mut root = Root::allocate(instance, physical, device, elements)?;
                root.publish_views(device)?;
                let [scalar, wide] = root.aliases.as_ref().context("missing test views")?;
                assert_ne!(scalar.handle, vk::BufferView::null());
                assert_ne!(wide.handle, vk::BufferView::null());
                assert_ne!(scalar.handle, wide.handle);
                assert!(root.publish_views(device).is_err());
                resources.roots[index] = Some(root);
            }
            assert_ne!(
                resources.roots[0]
                    .as_ref()
                    .context("missing first root")?
                    .allocation
                    .handle(),
                resources.roots[1]
                    .as_ref()
                    .context("missing second root")?
                    .allocation
                    .handle()
            );
            resources.clear();
            assert!(resources.roots.iter().all(Option::is_none));
            Ok(())
        })?
        .context("missing renderer for compute graph fixture")
    }

    #[test]
    fn row180_compute_graph_texel_ranges() {
        assert_eq!(
            COUNTS.map(|elements| FORMATS.map(|(_, stride)| elements * 2 / stride)),
            [[(sv_core::sym!("Row180ComputeGraphRootsSite5") as _), 0x300000], [0x80000, 0x20000]]
        );
    }
}
