//! Device-local grid and luminance images produced by LocalExposure.

use crate::native_post::compute::{Attested, ImageFacts};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_default_textures::DefaultTexture;
use sv_vkcore::vk_device::with_startup_device;

const GRID_READY: usize = 0x0b3d_f8a0;
const GRID_REQUEST: usize = 0x0b3d_f8b8;
const GRID_EXTENT: usize = 0x0b3d_f8c0;
const GRID_DEPTH: u32 = 32;

struct Images {
    image: usize,
    grid: Option<Arc<ExposureImage>>,
    luminance: [Option<Arc<ExposureImage>>; 2],
}

static IMAGES: Mutex<Option<Images>> = Mutex::new(None);

/// One allocation and its actual creation parameters. A new request may
/// replace either slot while older frames still hold the previous allocation.
pub(crate) struct ExposureImage {
    pub(crate) texture: Arc<DefaultTexture>,
    pub(crate) facts: Attested<ImageFacts>,
}

fn next_allocation() -> Result<u64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| anyhow::anyhow!("LocalExposure allocation generation exhausted"))
}

fn select_owner(state: &mut Option<Images>, image: usize) -> Result<&mut Images> {
    let owner = state.get_or_insert_with(|| Images {
        image,
        grid: None,
        luminance: [None, None],
    });
    ensure!(
        owner.image == image,
        "LocalExposure title image changed before retirement"
    );
    Ok(owner)
}

fn create_image(extent: vk::Extent3D, grid: bool) -> Result<ExposureImage> {
    let (image_type, view_type, format, write_usage) = if grid {
        (
            vk::ImageType::TYPE_3D,
            vk::ImageViewType::TYPE_3D,
            vk::Format::R16G16_SFLOAT,
            vk::ImageUsageFlags::STORAGE,
        )
    } else {
        (
            vk::ImageType::TYPE_2D,
            vk::ImageViewType::TYPE_2D,
            vk::Format::R16_SFLOAT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
        )
    };
    let usage = vk::ImageUsageFlags::SAMPLED | write_usage;
    with_startup_device(|instance, physical, device| {
        let limits = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                format,
                image_type,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
        }
        .context("LocalExposure image usage is unsupported")?;
        ensure!(
            extent.width <= limits.max_extent.width
                && extent.height <= limits.max_extent.height
                && extent.depth <= limits.max_extent.depth
                && limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
            "LocalExposure image extent exceeds device limits"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let info = vk::ImageCreateInfo::default()
            .image_type(image_type)
            .format(format)
            .extent(extent)
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let view = vk::ImageViewCreateInfo::default()
            .view_type(view_type)
            .format(format)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
            );
        let texture =
            Arc::new(unsafe { DefaultTexture::create_sampled(device, &memory, &info, view) }?);
        let facts = ImageFacts {
            image: texture.image(),
            view: texture.sampled_view(),
            image_type: info.image_type,
            view_type: view.view_type,
            view_format: view.format,
            extent: info.extent,
            mips: info.mip_levels,
            layers: info.array_layers,
            samples: info.samples,
            tiling: info.tiling,
            usage: info.usage,
            view_usage: info.usage,
            components: view.components,
            view_range: view.subresource_range,
            allocation_generation: next_allocation()?,
        };
        // SAFETY: Both create infos above were passed directly to create_sampled.
        // No pNext restricts the view usage. The owning texture retains both handles.
        Ok(ExposureImage {
            texture,
            facts: unsafe { facts.attest() },
        })
    })
}

fn exposure_extent(width: i32, height: i32, grid: bool) -> Option<vk::Extent3D> {
    let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    let (width, height, depth) = if grid {
        (width.div_ceil(64), height.div_ceil(64), GRID_DEPTH)
    } else {
        (width / 8, height / 8, 1)
    };
    ((1..=u16::MAX as u32).contains(&width) && (1..=u16::MAX as u32).contains(&height)).then_some(
        vk::Extent3D {
            width,
            height,
            depth,
        },
    )
}

/// 1 is allocated, 0 retains the stock failed allocation, 2 diagnoses an
/// invalid hook or owner. Stock's earlier enable/pending skip stays in place.
///
/// # Safety
/// The byte-checked ELF 038692E8 branch supplies the original 32-byte
/// request, and the loaded image contains the writable CPU configuration.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_local_exposure_grid(
    image: *mut u8,
    request: *const u8,
) -> u32 {
    effect_bridge_result("startup LocalExposure grid", || {
        ensure!(
            !image.is_null() && !request.is_null(),
            "missing LocalExposure grid request"
        );
        let (width, height, depth, placement) = unsafe {
            (
                request.cast::<i32>().read_unaligned(),
                request.add(4).cast::<i32>().read_unaligned(),
                request.add(0x10).cast::<u32>().read_unaligned(),
                request.add(0x18).cast::<u32>().read_unaligned(),
            )
        };
        ensure!(
            depth == GRID_DEPTH && placement == 0,
            "unsupported LocalExposure grid request"
        );
        let mut state = IMAGES
            .lock()
            .ok()
            .context("LocalExposure image lock poisoned")?;
        let owner = select_owner(&mut state, image.addr())?;
        if owner.grid.is_some() {
            // Render submissions retain their own Arc; the new request replaces the grid.
            sv_core::startup_guard_log::observe_once("LocalExposure grid reallocated", 0, || {
                format!("LocalExposure grid requested again ({width}x{height}) without retirement; native grid replaced")
            });
            owner.grid = None;
        }
        let config = image.wrapping_add(GRID_REQUEST);
        if !std::ptr::eq(config, request) {
            unsafe { std::ptr::copy(request, config, 0x20) };
        }
        let Some(extent) = exposure_extent(width, height, true) else {
            return Ok(0);
        };
        let grid = match create_image(extent, true) {
            Ok(grid) => grid,
            Err(error) => {
                eprintln!("SkylineVice LocalExposure grid allocation failed: {error:#}");
                return Ok(0);
            }
        };
        owner.grid = Some(Arc::new(grid));
        unsafe {
            image
                .add(GRID_EXTENT)
                .cast::<u32>()
                .write_unaligned(extent.width);
            image
                .add(GRID_EXTENT + 4)
                .cast::<u32>()
                .write_unaligned(extent.height);
            image.add(GRID_READY).write(1);
        }
        eprintln!(
            "SkylineVice allocated LocalExposure grid {}x{}x{}",
            extent.width, extent.height, extent.depth
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// Allocate each stock luminance target independently. A partial failure
/// retains the successful sibling, while the combined ready test stays false.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_startup_local_exposure_luminance(
    image: usize,
    width: i32,
    height: i32,
) -> u32 {
    effect_bridge_result("startup LocalExposure luminance", || {
        ensure!(image != 0, "missing LocalExposure image");
        let mut state = IMAGES
            .lock()
            .ok()
            .context("LocalExposure image lock poisoned")?;
        let owner = select_owner(&mut state, image)?;
        if owner.luminance.iter().any(Option::is_some) {
            // Render submissions retain their own Arcs; the new request replaces the pair.
            sv_core::startup_guard_log::observe_once("LocalExposure luminance reallocated", 0, || {
                format!("LocalExposure luminance targets requested again ({width}x{height}) without retirement; native pair replaced")
            });
            owner.luminance = [None, None];
        }
        let Some(extent) = exposure_extent(width, height, false) else {
            return Ok(0);
        };
        let mut count = 0;
        for target in &mut owner.luminance {
            match create_image(extent, false) {
                Ok(texture) => {
                    *target = Some(Arc::new(texture));
                    count += 1;
                }
                Err(error) => {
                    eprintln!("SkylineVice LocalExposure luminance allocation failed: {error:#}")
                }
            }
        }
        if count != 0 {
            eprintln!(
                "SkylineVice allocated {count} LocalExposure luminance targets {}x{}",
                extent.width, extent.height
            );
        }
        Ok(u32::from(count == 2))
    })
    .unwrap_or(2)
}

/// Return the genuine pair-ready predicate for the original two flag stores.
/// 3 selects the original pointer checks when there is no native owner.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_local_exposure_image_status(image: usize) -> u32 {
    let Ok(state) = IMAGES.lock() else { return 2 };
    match state.as_ref() {
        Some(owner) if owner.image == image => {
            u32::from(owner.luminance.iter().all(Option::is_some))
        }
        Some(_) => 2,
        None => 3,
    }
}

/// Retire the grid only (0), or all LocalExposure images (1). Resources
/// retained by render submissions outlive their removed startup owner.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_local_exposure_images(
    image: usize,
    scope: u32,
) -> u32 {
    let Ok(mut state) = IMAGES.lock() else {
        return 2;
    };
    let Some(owner) = state.as_mut() else {
        return 0;
    };
    if owner.image != image || scope > 1 {
        return 2;
    }
    if scope == 0 {
        owner.grid = None;
    } else {
        *state = None;
    }
    1
}

/// Selected render consumers acquire these images before recording. Their
/// first writes own layout transitions, and sampling follows completed writes.
pub(crate) fn startup_local_exposure_images(
    image: usize,
) -> Option<(Arc<DefaultTexture>, [Arc<DefaultTexture>; 2])> {
    let state = IMAGES.lock().ok()?;
    let owner = state.as_ref().filter(|owner| owner.image == image)?;
    Some((
        Arc::clone(&owner.grid.as_ref()?.texture),
        [
            Arc::clone(&owner.luminance[0].as_ref()?.texture),
            Arc::clone(&owner.luminance[1].as_ref()?.texture),
        ],
    ))
}

/// 03848B30 writes the bilateral grid. Acquire its specific allocation and
/// sampled/storage view together, independently of the luminance pair.
pub(crate) fn grid(image: usize) -> Result<Arc<ExposureImage>> {
    let state = IMAGES
        .lock()
        .ok()
        .context("LocalExposure image lock poisoned")?;
    let owner = state
        .as_ref()
        .filter(|owner| image != 0 && owner.image == image)
        .context("MissingPublication: LocalExposure title owner")?;
    owner
        .grid
        .clone()
        .context("MissingPublication: LocalExposure bilateral grid")
}

/// PO-18 consumes A/D independently of the separately retired bilateral grid.
/// Clone both under one lock so a replacement cannot mix allocation requests.
pub(crate) fn luminance_pair(image: usize) -> Result<[Arc<ExposureImage>; 2]> {
    let state = IMAGES
        .lock()
        .ok()
        .context("LocalExposure image lock poisoned")?;
    let owner = state
        .as_ref()
        .filter(|owner| image != 0 && owner.image == image)
        .context("MissingPublication: LocalExposure title owner")?;
    pair(&owner.luminance)
}

fn pair<T>(slots: &[Option<Arc<T>>; 2]) -> Result<[Arc<T>; 2]> {
    match slots {
        [Some(a), Some(d)] => Ok([a.clone(), d.clone()]),
        [a, d] => anyhow::bail!(
            "MissingPublication: LocalExposure 0B3CF8E8 A={} 0B3CF8F0 D={}",
            a.is_some(),
            d.is_some()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_pair_and_replacement_preserve_earlier_leases() -> Result<()> {
        let mut slots = [None, Some(Arc::new(next_allocation()?))];
        assert!(pair(&slots).is_err());
        slots[0] = Some(Arc::new(next_allocation()?));
        let older = pair(&slots)?;
        assert_ne!(older[0], older[1]);
        assert!(Arc::ptr_eq(&older[0], &pair(&slots)?[0]));
        let weak = Arc::downgrade(&older[0]);
        slots = [Some(Arc::new(next_allocation()?)), None];
        assert!(pair(&slots).is_err());
        slots[1] = Some(Arc::new(next_allocation()?));
        let newer = pair(&slots)?;
        assert_ne!(older[0], newer[0]);
        assert_ne!(older[1], newer[1]);
        assert!(weak.upgrade().is_some());
        drop(older);
        assert!(weak.upgrade().is_none());
        Ok(())
    }
}
