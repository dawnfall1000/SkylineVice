//! Six context targets from 03FD0D08 -> 03869E00 and their three stock aliases.

use sv_vkcore::vk_targets::{AttachmentBinding, StartupClear};
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_device::with_startup_device;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const FIRST_PASS: u16 = 0x94;
const ROOT_COUNT: usize = 6;
const ALIAS_COUNT: usize = 3;
static ROOTS: std::sync::LazyLock<[usize; 6]> =
    std::sync::LazyLock::new(|| [
    sv_core::sym!("RetailRow179C62DisplayRootBank"),
    sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal5"),
    sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal7"),
    sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal9"),
    sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal11"),
    sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal13"),
]);
static ALIASES: std::sync::LazyLock<[(usize, usize); 3]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal15"), 1), (sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal17"), 4), (sv_core::sym!("Row179DisplayContextRow179DisplayContextGlobal19"), 5)]);

#[derive(Clone, Copy, PartialEq, Eq)]
struct StockRoot {
    wrapper: usize,
    backing: usize,
    id: u16,
    extent: vk::Extent2D,
}

pub(crate) struct ContextTarget {
    stock: StockRoot,
    sampled: OwnedImageView,
    storage: Option<OwnedImageView>,
    attachment: OwnedAttachment,
}

impl ContextTarget {
    fn views(&self) -> TransientViews {
        TransientViews {
            sampled: Some(self.sampled.view),
            storage: self.storage.as_ref().map(|view| view.view),
            attachment: Some(self.attachment.view),
        }
    }

    #[allow(dead_code)] // Used by future lowering of the verified frame bindings.
    pub(crate) fn binding(&self) -> AttachmentBinding<'_> {
        self.attachment
            .spec
            .binding(&self.attachment.image, &self.attachment.view)
    }

    #[allow(dead_code)]
    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.sampled.view
    }
}

#[derive(Default)]
struct Bank {
    image: usize,
    roots: [Option<Arc<ContextTarget>>; ROOT_COUNT],
    aliases: [bool; ALIAS_COUNT],
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

fn last_pass(index: usize) -> u16 {
    if index == 5 { 0x9e } else { 0xa4 }
}

unsafe fn inspect_root(
    image: usize,
    index: usize,
    extent: vk::Extent2D,
) -> Result<Option<StockRoot>> {
    let slot = ROOTS[index];
    let wrapper = unsafe { read::<usize>(image, slot + PE_SHIFT) };
    if wrapper == 0 {
        return Ok(None);
    }
    let backing = unsafe { read::<usize>(wrapper, 8) };
    ensure!(
        backing != 0 && unsafe { read::<u16>(backing, 0x10) } == 0x0981,
        "context image {slot:#x} is not a deferred texture"
    );
    let id = unsafe { read::<u16>(backing, 0x12) };
    let link = unsafe { read::<usize>(backing, 0x30) };
    let node = link
        .checked_sub(0x18)
        .context("missing context image planner node")?;
    let format = if index == 5 { 0x1a } else { 0x0a };
    let options = if index == 3 { 0 } else { 0x10 };
    ensure!(
        node & 7 == 0
            && unsafe { read::<usize>(link, 0) } & 7 == 2
            && id != 0
            && unsafe { read::<usize>(node, 0x10) } == backing
            && unsafe { read::<u32>(node, 0x20) } == u32::from(FIRST_PASS)
            && unsafe { read::<u32>(node, 0x24) } == u32::from(last_pass(index)),
        "unexpected context image planner identity {slot:#x} / ID {id:#x}"
    );
    ensure!(
        unsafe {
            read::<u8>(wrapper, 0x13) == format
                && read::<u16>(backing, 0x38) as u32 == extent.width
                && read::<u16>(backing, 0x3a) as u32 == extent.height
                && read::<u16>(backing, 0x3c) == 1
                && read::<[u8; 2]>(backing, 0x3e) == [1, format]
                && read::<[u8; 5]>(backing, 0x41) == [0, 1, 0, 0, options]
        } && extent.width != 0
            && extent.height != 0,
        "unexpected context image descriptor {slot:#x} / extent {extent:?}"
    );
    Ok(Some(StockRoot {
        wrapper,
        backing,
        id,
        extent,
    }))
}

fn allocate(stock: StockRoot, index: usize) -> Result<Arc<ContextTarget>> {
    with_startup_device(|instance, physical, device| {
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let storage = vk::ImageUsageFlags::STORAGE;
        let writable = index != 3;
        let spec = AttachmentSpec {
            extent: stock.extent,
            format: if index == 5 {
                vk::Format::B10G11R11_UFLOAT_PACK32
            } else {
                vk::Format::R16G16B16A16_SFLOAT
            },
            usage: color
                | sampled
                | if writable {
                    storage
                } else {
                    vk::ImageUsageFlags::empty()
                },
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            // These are title pass clear parameters, recorded only by the
            // corresponding consumer. The factory supplies no initial pixels.
            clear: StartupClear::Color(match index {
                0 => [-15.0, 0.0, 16.0, 16.0],
                4 => [-15.0, 0.0, 0.0, 16.0],
                _ => [0.0; 4],
            }),
        };
        let attachment = unsafe {
            OwnedAttachment::create_with_view_usage(instance, physical, device, spec, color)
        }?;
        let sampled = unsafe { OwnedImageView::create(&attachment, sampled) }?;
        let storage = if writable {
            Some(unsafe { OwnedImageView::create(&attachment, storage) }?)
        } else {
            None
        };
        Ok(Arc::new(ContextTarget {
            stock,
            sampled,
            storage,
            attachment,
        }))
    })
}

/// # Safety
/// At 03FD0D0D the stock builder has published every root and alias. The
/// hook lends the verified title image and the exact 03869E00 input dimensions.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_display_context(
    image: *const u8,
    width: u32,
    height: u32,
) -> u32 {
    effect_bridge_result("publish display context targets", || {
        ensure!(!image.is_null() && width <= u16::MAX.into() && height <= u16::MAX.into(),
            "unexpected display context geometry {width}x{height}");
        let tiles = vk::Extent2D { width: width.div_ceil(16), height: height.div_ceil(16) };
        let half = vk::Extent2D { width: width / 2, height: height / 2 };
        let extents = [vk::Extent2D { width: tiles.width, height }, tiles, tiles, half, half, half];
        let mut stocks = [None; ROOT_COUNT];
        let mut ids = BTreeSet::new();
        for (index, extent) in extents.into_iter().enumerate() {
            stocks[index] = unsafe { inspect_root(image.addr(), index, extent)? };
            if let Some(stock) = stocks[index] {
                ensure!(ids.insert(stock.id), "repeated display context ID {:#x}", stock.id);
            }
        }
        let mut aliases = [false; ALIAS_COUNT];
        for (index, (slot, root)) in (*ALIASES).into_iter().enumerate() {
            let wrapper = unsafe { read::<usize>(image.addr(), slot + PE_SHIFT) };
            if wrapper != 0 {
                let stock = stocks[root].context("live context alias has no stock root")?;
                ensure!(unsafe { read::<usize>(wrapper, 8) } == stock.backing,
                    "context alias {slot:#x} changed backing");
                aliases[index] = true;
            }
        }
        let mut state = BANK.lock().ok().context("display context bank lock poisoned")?;
        let bank = state.get_or_insert_with(|| Bank { image: image.addr(), ..Bank::default() });
        ensure!(bank.image == image.addr(), "changed display context title image");
        let mut changes = Vec::new();
        for (index, stock) in stocks.into_iter().enumerate() {
            if bank.roots[index].as_ref().map(|target| target.stock) != stock {
                changes.push((index, stock.map(|stock| allocate(stock, index)).transpose()?));
            }
        }
        // Every old reader owns a lease. Retiring lookup entries allows the
        // stock planner to reuse an ID without invalidating those readers.
        for &(index, _) in &changes {
            if let Some(old) = &bank.roots[index] {
                retire_transient_texture(image, old.stock.backing)?;
                bank.roots[index] = None;
            }
        }
        for (index, new) in changes {
            if let Some(target) = new {
                unsafe { publish_transient_texture(
                    image, target.stock.backing, FIRST_PASS, last_pass(index),
                    target.attachment.image, target.views(), target.clone(),
                )? };
                bank.roots[index] = Some(target);
            }
        }
        bank.aliases = aliases;
        eprintln!("SkylineVice retained {} display context roots at {width}x{height}, aliases {aliases:?}", ids.len());
        Ok(1)
    }).unwrap_or(2)
}

/// Look up a genuine root or nonnull stock alias by its ELF global address.
/// The returned Arc must live through any command submission using it.
pub(crate) fn display_context_target(
    image: *const u8,
    slot: usize,
) -> Result<Option<Arc<ContextTarget>>> {
    let state = BANK
        .lock()
        .ok()
        .context("display context bank lock poisoned")?;
    let Some(bank) = state.as_ref().filter(|bank| bank.image == image.addr()) else {
        return Ok(None);
    };
    let index = ROOTS.iter().position(|&root| root == slot).or_else(|| {
        ALIASES
            .iter()
            .zip(bank.aliases)
            .find_map(|(&(alias, root), live)| (alias == slot && live).then_some(root))
    });
    Ok(index.and_then(|index| bank.roots[index].clone()))
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_display_context_use(image: *const u8, slot: usize) -> u32 {
    effect_bridge_result("guard display context binding", || {
        if let Some(target) = display_context_target(image, slot)? {
            anyhow::bail!(
                "context slot {slot:#x}, ID {:#x}, requires its native frame consumer",
                target.stock.id
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}

/// Stock destroys the aliases first and releases the roots individually.
/// A retired root remains alive in any frame still retaining it.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_display_context_root(
    image: *const u8,
    slot: usize,
) -> u32 {
    effect_bridge_result("retire display context root", || {
        let mut state = BANK
            .lock()
            .ok()
            .context("display context bank lock poisoned")?;
        let Some(bank) = state.as_mut().filter(|bank| bank.image == image.addr()) else {
            return Ok(0);
        };
        let index = ROOTS
            .iter()
            .position(|&root| root == slot)
            .context("wrong display context root")?;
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
