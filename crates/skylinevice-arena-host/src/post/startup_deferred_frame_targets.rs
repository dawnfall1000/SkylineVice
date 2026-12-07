//! Deferred frame targets built by 0386AD90, independent of effect declarations.

use sv_vkcore::vk_targets::{AttachmentBinding, StartupClear};
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_device::with_startup_device;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::vk_formats::engine_format_to_vk;
use crate::startup_output::startup_transient_transition::{
    TransientStorageAlias, TransientViews, publish_transient_texture_views,
};
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
const MUTABLE_ROOT_FORMAT: u8 = 0x1d;
// 0386AE52 writes this explicit reinterpretation for the 0386AE66 companion.
const MUTABLE_VIEW_FORMAT: u8 = 0x1c;

struct Factory {
    root: usize,
    view: usize,
    format: u8,
    passes: (u16, u16),
    clear: [f32; 4],
}

const FACTORY_COUNT: usize = 8;
static FACTORIES: std::sync::LazyLock<[Factory; FACTORY_COUNT]> = std::sync::LazyLock::new(|| [
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal29"),
        view: sv_core::sym!("DeferredFrameTargetsCell_0BF03180"),
        format: 0x1d,
        passes: (0x28, 0xaa),
        clear: [0.; 4],
    },
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal5"),
        view: sv_core::sym!("DeferredFrameTargetsCell_0BF03188"),
        format: 0x1c,
        passes: (0x28, 0xa6),
        clear: [0.; 4],
    },
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal7"),
        view: sv_core::sym!("DeferredFrameTargetsCell_0BF03190"),
        format: 0x1c,
        passes: (0x28, 0x97),
        clear: [0.; 4],
    },
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal9"),
        view: sv_core::sym!("DeferredFrameTargetsCell_0BF03198"),
        format: 0x1c,
        passes: (0x28, 0xbb),
        clear: [0.; 4],
    },
    Factory {
        root: sv_core::sym!("TemporalReconstructionInputReference28"),
        view: sv_core::sym!("MotionFieldCompanionView"),
        format: 0x22,
        passes: (0x03, 0xa4),
        clear: [-10000.; 4],
    },
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal13"),
        view: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal36"),
        format: 0x1c,
        passes: (0x28, 0x56),
        clear: [0.; 4],
    },
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal15"),
        view: sv_core::sym!("DeferredFrameTargetsCell_0CD4E160"),
        format: 0x1c,
        passes: (0x28, 0x55),
        clear: [0.5, 0.5, 0.5, 1.],
    },
    Factory {
        root: sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal17"),
        view: sv_core::sym!("DeferredFrameTargetsCell_0CD4E168"),
        format: 0x1c,
        passes: (0x28, 0x45),
        clear: [0., 0., 0., 1.],
    },
]);

#[derive(Clone, Copy, PartialEq, Eq)]
struct StockRoot {
    wrapper: usize,
    backing: usize,
    id: u16,
    extent: vk::Extent2D,
    format: u8,
    storage_record: usize,
}

pub(crate) struct DeferredFrameTarget {
    stock: StockRoot,
    sampled_alias: OwnedImageView,
    sampled_root: Option<OwnedImageView>,
    storage: OwnedImageView,
    storage_alias: Option<TransientStorageAlias>,
    attachment: OwnedAttachment,
}

impl DeferredFrameTarget {
    /// Validated attachment wrapper format, before Vulkan format lowering.
    pub(crate) fn engine_format(&self) -> u8 {
        self.stock.format
    }

    #[allow(dead_code)]
    pub(crate) fn attachment(&self) -> AttachmentBinding<'_> {
        self.attachment
            .spec
            .binding(&self.attachment.image, &self.attachment.view)
    }

    #[allow(dead_code)]
    pub(crate) fn sampled_view(&self, alias: bool) -> vk::ImageView {
        if alias {
            self.sampled_alias.view
        } else {
            self.sampled_root
                .as_ref()
                .unwrap_or(&self.sampled_alias)
                .view
        }
    }

    fn views(&self) -> TransientViews {
        TransientViews {
            sampled: Some(self.sampled_view(false)),
            storage: Some(self.storage.view),
            attachment: Some(self.attachment.view),
        }
    }
}

#[derive(Default)]
struct Bank {
    image: usize,
    roots: [Option<Arc<DeferredFrameTarget>>; FACTORY_COUNT],
    aliases: [bool; FACTORY_COUNT],
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

unsafe fn inspect(
    base: usize,
    factory: &Factory,
    extent: vk::Extent2D,
) -> Result<Option<(StockRoot, bool)>> {
    let wrapper = unsafe { read::<usize>(base, factory.root + SHIFT) };
    if wrapper == 0 {
        // Stock may keep the prior alias on a failed root result.
        return Ok(None);
    }
    let backing = unsafe { read::<usize>(wrapper, 8) };
    ensure!(
        backing != 0 && unsafe { read::<u16>(backing, 0x10) } == 0x0981,
        "deferred root {:#x} has no deferred backing",
        factory.root
    );
    let id = unsafe { read::<u16>(backing, 0x12) };
    let link = unsafe { read::<usize>(backing, 0x30) };
    let node = link
        .checked_sub(0x18)
        .context("missing deferred frame planner node")?;
    ensure!(
        node & 7 == 0
            && id != 0
            && unsafe { read::<usize>(link, 0) } & 7 == 2
            && unsafe { read::<usize>(node, 0x10) } == backing
            && unsafe { (read::<u32>(node, 0x20), read::<u32>(node, 0x24)) }
                == (u32::from(factory.passes.0), u32::from(factory.passes.1)),
        "deferred target {:#x} has unexpected planner interval, ID {id:#x}",
        factory.root
    );
    ensure!(
        extent.width > 0
            && extent.height > 0
            && unsafe {
                read::<u16>(backing, 0x38) as u32 == extent.width
                    && read::<u16>(backing, 0x3a) as u32 == extent.height
                    && read::<u16>(backing, 0x3c) == 1
                    && read::<[u8; 2]>(backing, 0x3e) == [1, factory.format]
                    && read::<[u8; 5]>(backing, 0x41) == [0, 1, 0, 0, 0x13]
                    && read::<u8>(wrapper, 0x13) == factory.format
            },
        "deferred target {:#x} has unexpected geometry/format",
        factory.root
    );
    let view = unsafe { read::<usize>(base, factory.view + SHIFT) };
    if view != 0 {
        // The small view wrapper keeps the backing at +8. The engine's
        // format override lives in its input description, not this shell.
        ensure!(
            unsafe { read::<usize>(view, 8) } == backing,
            "deferred sampled view {:#x} changed backing",
            factory.view
        );
    }
    Ok(Some((
        StockRoot {
            wrapper,
            backing,
            id,
            extent,
            format: factory.format,
            // The producer kept the 0386AE66 CPU view and stock List10 linkage.
            // Only a deferred (descriptor-free) companion can name the native alias.
            storage_record: if factory.format == MUTABLE_ROOT_FORMAT && view != 0
                && unsafe { read::<u16>(view, 0x10) == 0x0341 && read::<usize>(view, 0x18) == 0 }
            { view } else { 0 },
        },
        view != 0,
    )))
}

fn allocate(stock: StockRoot, factory: &Factory) -> Result<Arc<DeferredFrameTarget>> {
    with_startup_device(|instance, physical, device| {
        let mutable = factory.format == MUTABLE_ROOT_FORMAT;
        let format = engine_format_to_vk(factory.format, 0)
            .context("unsupported deferred frame format")?.format;
        let unorm = engine_format_to_vk(MUTABLE_VIEW_FORMAT, 0)
            .context("unsupported deferred frame companion format")?.format;
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let writable = vk::ImageUsageFlags::STORAGE;
        let spec = AttachmentSpec {
            extent: stock.extent,
            format,
            usage: color | sampled | writable,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color(factory.clear),
        };
        let attachment = if mutable {
            let formats = [format, unorm];
            let flags = vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE;
            let mut query_formats = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
            let query = vk::PhysicalDeviceImageFormatInfo2::default()
                .format(format)
                .ty(vk::ImageType::TYPE_2D)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(spec.usage)
                .flags(flags)
                .push_next(&mut query_formats);
            let mut properties = vk::ImageFormatProperties2::default();
            unsafe {
                instance.get_physical_device_image_format_properties2(
                    physical,
                    &query,
                    &mut properties,
                )
            }
            .context("deferred sRGB root with its UNORM view")?;
            let mut image_formats = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
            let info = spec.image_info().flags(flags).push_next(&mut image_formats);
            unsafe {
                OwnedAttachment::allocate(
                    instance,
                    physical,
                    device,
                    spec,
                    color,
                    &info,
                    properties.image_format_properties,
                )
            }?
        } else {
            unsafe {
                OwnedAttachment::create_with_view_usage(instance, physical, device, spec, color)
            }?
        };
        let view_format = if mutable { unorm } else { format };
        let create = |usage| -> Result<_> {
            Ok(OwnedImageView {
                device: device.clone(),
                view: unsafe { attachment.create_view_with_format(view_format, usage) }?,
            })
        };
        let sampled_alias = create(sampled)?;
        let storage = create(writable)?;
        let sampled_root = if mutable {
            Some(unsafe { OwnedImageView::create(&attachment, sampled) }?)
        } else {
            None
        };
        Ok(Arc::new(DeferredFrameTarget {
            stock,
            sampled_alias,
            sampled_root,
            storage,
            storage_alias: (stock.storage_record != 0).then_some(TransientStorageAlias {
                record: stock.storage_record,
                engine_format: MUTABLE_VIEW_FORMAT,
                format: view_format,
            }),
            attachment,
        }))
    })
}

/// # Safety
/// The byte-checked hook lends the dimension words from the original builder
/// frame after all its conditional stock stores.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_deferred_frame_targets(
    image: *const u8,
    dimensions: *const [u16; 2],
) -> u32 {
    effect_bridge_result("publish deferred frame targets", || {
        ensure!(!image.is_null() && !dimensions.is_null(), "missing deferred context dimensions");
        let [width, height] = unsafe { dimensions.read_unaligned() };
        let extent = vk::Extent2D { width: width.into(), height: height.into() };
        let base = image.addr();
        let mut ids = BTreeSet::new();
        let mut stocks = [None; FACTORY_COUNT];
        let mut aliases = [false; FACTORY_COUNT];
        for (index, factory) in FACTORIES.iter().enumerate() {
            if let Some((stock, alias)) = unsafe { inspect(base, factory, extent)? } {
                ensure!(ids.insert(stock.id), "repeated deferred backing ID {:#x}", stock.id);
                stocks[index] = Some(stock);
                aliases[index] = alias;
            }
        }
        let mut state = BANK.lock().ok().context("deferred frame target lock poisoned")?;
        let bank = state.get_or_insert_with(|| Bank { image: base, ..Bank::default() });
        ensure!(bank.image == base, "changed deferred frame title image");
        let mut changes = Vec::new();
        for (index, stock) in stocks.into_iter().enumerate() {
            if bank.roots[index].as_ref().map(|root| root.stock) != stock {
                changes.push((index, stock.map(|stock| allocate(stock, &FACTORIES[index])).transpose()?));
            }
        }
        for &(index, _) in &changes {
            if let Some(old) = &bank.roots[index] {
                retire_transient_texture(image, old.stock.backing)?;
                bank.roots[index] = None;
            }
        }
        for (index, target) in changes {
            if let Some(target) = target {
                let (first, last) = FACTORIES[index].passes;
                unsafe { publish_transient_texture_views(image, target.stock.backing, first, last,
                    target.attachment.image, target.views(), target.clone(), None, target.storage_alias)? };
                bank.roots[index] = Some(target);
            }
        }
        bank.aliases = aliases;
        eprintln!("SkylineVice retained {} deferred frame targets at {width}x{height}, aliases {aliases:?}", ids.len());
        Ok(1)
    }).unwrap_or(2)
}

/// Original globals (including the four copied slots) resolve to the same
/// native lease. A frame retains the lease until its Vulkan fence signals.
pub(crate) fn deferred_frame_target(
    image: *const u8,
    slot: usize,
) -> Result<Option<(Arc<DeferredFrameTarget>, bool)>> {
    let state = BANK
        .lock()
        .ok()
        .context("deferred frame target lock poisoned")?;
    let Some(bank) = state.as_ref().filter(|bank| bank.image == image.addr()) else {
        return Ok(None);
    };
    for (index, factory) in FACTORIES.iter().enumerate() {
        let mirror_root = index < 4 && slot == sv_core::sym!("DeferredFrameTargetsCell_0D6FFDC0") + index * 8;
        let mirror_alias = index < 4 && slot == sv_core::sym!("DeferredFrameTargetsCell_0CD4E140") + index * 8;
        if slot == factory.root || mirror_root {
            return Ok(bank.roots[index].clone().map(|root| (root, false)));
        }
        if slot == factory.view || mirror_alias {
            return Ok(bank.roots[index]
                .clone()
                .filter(|_| bank.aliases[index])
                .map(|root| (root, true)));
        }
    }
    Ok(None)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_frame_target(
    image: *const u8,
    slot: usize,
) -> u32 {
    effect_bridge_result("guard deferred frame binding", || {
        if slot == 0 {
            let state = BANK
                .lock()
                .ok()
                .context("deferred frame target lock poisoned")?;
            if let Some(bank) = state.as_ref().filter(|bank| bank.image == image.addr()) {
                ensure!(
                    bank.roots.iter().all(Option::is_none),
                    "deferred frame target group needs its native pass binding"
                );
            }
            return Ok(0);
        }
        if let Some((root, _)) = deferred_frame_target(image, slot)? {
            anyhow::bail!(
                "deferred frame target {slot:#x}, ID {:#x}, needs its native pass binding",
                root.stock.id
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_deferred_frame_target(
    image: *const u8,
    slot: usize,
) -> u32 {
    effect_bridge_result("retire deferred frame target", || {
        let mut state = BANK
            .lock()
            .ok()
            .context("deferred frame target lock poisoned")?;
        let Some(bank) = state.as_mut().filter(|bank| bank.image == image.addr()) else {
            return Ok(0);
        };
        let index = FACTORIES
            .iter()
            .position(|factory| factory.root == slot)
            .context("unknown deferred frame root")?;
        if let Some(target) = &bank.roots[index] {
            retire_transient_texture(image, target.stock.backing)?;
            bank.roots[index] = None;
        }
        if bank.roots.iter().all(Option::is_none) {
            *state = None;
        }
        Ok(1)
    })
    .unwrap_or(2)
}
