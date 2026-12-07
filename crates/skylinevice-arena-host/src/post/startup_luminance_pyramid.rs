//! Native resources at the stock row-179 luminance pyramid and alias cuts.

use sv_vkcore::vk_targets::StartupClear;
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_device::with_startup_device;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static BANK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("LuminancePyramidBank"));
static ALIASES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("LuminancePyramidAliases"));
static STOCK_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("LuminancePyramidStockReturn"));
const RASTER_FORMAT: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const GUARD: u32 = 2;

pub(crate) struct PyramidImage {
    storage: Option<OwnedImageView>,
    root: OwnedAttachment,
}

impl PyramidImage {
    pub(crate) fn sampled(&self) -> vk::ImageView {
        self.root.view
    }

    pub(crate) fn storage(&self) -> Option<vk::ImageView> {
        self.storage.as_ref().map(|view| view.view)
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.root.image
    }

    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.root.spec.extent
    }
}

type SourceLease = Arc<dyn Send + Sync>;

#[derive(Clone)]
pub(crate) struct AliasSource {
    pub(crate) extent: vk::Extent2D,
    pub(crate) format: vk::Format,
    pub(crate) image: vk::Image,
    pub(crate) sampled: vk::ImageView,
    pub(crate) companion_required: bool,
    pub(crate) lease: SourceLease,
}

pub(crate) struct PyramidAlias {
    pub(crate) source: AliasSource,
    pub(crate) companion: Option<Arc<PyramidImage>>,
}

#[derive(Default)]
struct Bank {
    image: usize,
    levels: BTreeMap<usize, Option<Arc<PyramidImage>>>,
    sources: BTreeMap<usize, Option<AliasSource>>,
    aliases: [Option<Arc<PyramidAlias>>; 4],
}

static OWNER: Mutex<Option<Bank>> = Mutex::new(None);

/// Legacy readers must stop before dereferencing CPU slots owned by this bank.
#[unsafe(no_mangle)]
pub static skylinevice_startup_luminance_pyramid_native: AtomicU8 = AtomicU8::new(0);

fn owner(slot: &mut Option<Bank>, image: usize) -> Result<&mut Bank> {
    let owner = slot.get_or_insert_with(|| Bank {
        image,
        ..Bank::default()
    });
    ensure!(owner.image == image, "luminance pyramid image changed");
    Ok(owner)
}

fn nullable<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error)
            if matches!(
                error.downcast_ref::<vk::Result>().copied(),
                Some(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY | vk::Result::ERROR_OUT_OF_HOST_MEMORY)
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn allocate(
    extent: vk::Extent2D,
    format: vk::Format,
    additional_usage: vk::ImageUsageFlags,
) -> Result<Option<Arc<PyramidImage>>> {
    with_startup_device(|instance, physical, device| {
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let storage_usage = vk::ImageUsageFlags::STORAGE;
        let spec = AttachmentSpec {
            extent,
            format,
            usage: sampled | additional_usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        let Some(root) = nullable(unsafe {
            OwnedAttachment::create_with_view_usage(instance, physical, device, spec, sampled)
        })?
        else {
            return Ok(None);
        };
        let storage = if additional_usage.contains(storage_usage) {
            nullable(unsafe { OwnedImageView::create(&root, storage_usage) })?
        } else {
            None
        };
        Ok(Some(Arc::new(PyramidImage { storage, root })))
    })
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    unsafe {
        (pointer as *const u8)
            .add(offset)
            .cast::<T>()
            .read_unaligned()
    }
}

/// Called by the adjoining native average-luminance root owner in stock order.
/// The outer alias records retain a typed producer lease through GPU use.
#[allow(dead_code)]
pub(crate) fn publish_alias_source(
    image: usize,
    offset: usize,
    source: Option<AliasSource>,
) -> Result<()> {
    ensure!(
        matches!(offset, 0x28 | 0x80),
        "unexpected luminance alias source"
    );
    if let Some(source) = source.as_ref() {
        let expected_width = if offset == 0x28 { 5 } else { 1 };
        ensure!(
            source.image != vk::Image::null()
                && source.sampled != vk::ImageView::null()
                && source.format == RASTER_FORMAT
                && source.extent.width == expected_width
                && source.extent.height == 1,
            "average-luminance alias source descriptor changed"
        );
    }
    let mut slot = OWNER
        .lock()
        .ok()
        .context("luminance pyramid lock poisoned")?;
    let owner = owner(&mut slot, image)?;
    ensure!(
        owner.aliases.iter().all(Option::is_none) && !owner.sources.contains_key(&offset),
        "luminance alias source already published"
    );
    owner.sources.insert(offset, source);
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn level(image: usize, group: usize, level: usize) -> Result<Option<Arc<PyramidImage>>> {
    ensure!(group < 4 && level < 5, "invalid luminance pyramid index");
    let slot = OWNER
        .lock()
        .ok()
        .context("luminance pyramid lock poisoned")?;
    Ok(slot
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.levels.get(&(group * 5 + level)))
        .and_then(Clone::clone))
}

#[allow(dead_code)]
pub(crate) fn alias(image: usize, offset: usize) -> Result<Option<Arc<PyramidAlias>>> {
    let index = [0xc8, 0x108, 0xe8, 0x128]
        .iter()
        .position(|candidate| *candidate == offset)
        .context("invalid luminance alias destination")?;
    let slot = OWNER
        .lock()
        .ok()
        .context("luminance pyramid lock poisoned")?;
    Ok(slot
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.aliases[index].clone()))
}

/// Runs at the original 01BC5E6A factory, after the stock floating extent
/// calculation and before it clears/stores either legacy wrapper.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_luminance_pyramid_level(
    image: usize,
    receiver: usize,
    root_slot: usize,
    desc: usize,
    clear: usize,
    caller: usize,
) -> u32 {
    effect_bridge_result("create luminance pyramid level", || {
        if caller.checked_sub(image) != Some(*STOCK_RETURN) {
            return Ok(STOCK);
        }
        ensure!(
            receiver.checked_sub(image) == Some(*BANK),
            "unverified temporary pyramid"
        );
        let offset = root_slot
            .checked_sub(receiver)
            .context("invalid pyramid root slot")?;
        ensure!(
            (0xd0..0x170).contains(&offset) && offset % 8 == 0,
            "invalid pyramid level slot"
        );
        ensure!(
            desc != 0 && clear != 0,
            "missing luminance pyramid descriptor"
        );
        let raw = unsafe { read::<[u8; 14]>(desc, 0) };
        ensure!(
            raw[4..] == [1, 0, 1, 2, 0xff, 0, 1, 0, 0, 0x10]
                && unsafe { read::<[u32; 4]>(clear, 0) } == [0; 4]
                && unsafe { read::<usize>(root_slot, 0) } == 0
                && unsafe { read::<usize>(root_slot, 0xa0) } == 0,
            "unsupported or occupied luminance pyramid level"
        );
        let extent = vk::Extent2D {
            width: u32::from(u16::from_le_bytes([raw[0], raw[1]])),
            height: u32::from(u16::from_le_bytes([raw[2], raw[3]])),
        };
        let mut slot = OWNER
            .lock()
            .ok()
            .context("luminance pyramid lock poisoned")?;
        let owner = owner(&mut slot, image)?;
        let index = (offset - 0xd0) / 8;
        ensure!(
            !owner.levels.contains_key(&index),
            "luminance pyramid level already published"
        );
        let root = if extent.width == 0 || extent.height == 0 {
            None
        } else {
            allocate(extent, RASTER_FORMAT, vk::ImageUsageFlags::STORAGE)?
        };
        owner.levels.insert(index, root);
        skylinevice_startup_luminance_pyramid_native.fetch_or(1, Ordering::Release);
        Ok(NATIVE)
    })
    .unwrap_or(GUARD)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_luminance_pyramid_aliases(
    image: usize,
    receiver: usize,
    original_first: usize,
    original_second: usize,
) -> u32 {
    effect_bridge_result("prepare luminance pyramid aliases", || {
        ensure!(
            receiver.checked_sub(image) == Some(*ALIASES),
            "unexpected alias bank receiver"
        );
        let mut slot = OWNER
            .lock()
            .ok()
            .context("luminance pyramid lock poisoned")?;
        let owner = owner(&mut slot, image)?;
        if owner.sources.is_empty() && original_first != 0 && original_second != 0 {
            return Ok(STOCK);
        }
        ensure!(
            original_first == 0 && original_second == 0,
            "mixed alias root ownership"
        );
        ensure!(
            owner.aliases.iter().all(Option::is_none),
            "luminance alias bank already published"
        );
        for (index, (root_offset, destination)) in
            [(0x28, 0xc8), (0x80, 0x108), (0x28, 0xe8), (0x80, 0x128)]
                .into_iter()
                .enumerate()
        {
            let source = owner
                .sources
                .get(&root_offset)
                .context("source missing from the native average-luminance producer")?
                .clone()
                .context("null source at the original unconditional backing read")?;
            ensure!(
                unsafe { read::<[usize; 2]>(receiver, destination) } == [0, 0],
                "occupied stock luminance alias pair"
            );
            let companion = if source.companion_required {
                allocate(
                    source.extent,
                    source.format,
                    vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC,
                )?
            } else {
                None
            };
            owner.aliases[index] = Some(Arc::new(PyramidAlias { source, companion }));
            skylinevice_startup_luminance_pyramid_native.fetch_or(2, Ordering::Release);
        }
        Ok(NATIVE)
    })
    .unwrap_or(GUARD)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_luminance_pyramid(image: usize) -> bool {
    effect_bridge_result("retire luminance pyramid", || {
        let mut slot = OWNER
            .lock()
            .ok()
            .context("luminance pyramid lock poisoned")?;
        if let Some(owner) = slot.as_ref() {
            ensure!(
                owner.image == image,
                "unexpected luminance pyramid retirement image"
            );
        }
        *slot = None;
        skylinevice_startup_luminance_pyramid_native.store(0, Ordering::Release);
        Ok(())
    })
    .is_some()
}
