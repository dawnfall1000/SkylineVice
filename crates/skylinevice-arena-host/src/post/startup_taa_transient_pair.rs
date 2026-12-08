//! Deferred base TAA2 targets from ELF 0386B639 and 0386B682.
//!
//! The 062E806F caller supplies the receiver. Its factory loads the live
//! output dimensions at 0386B5A4..0386B5B3 and the full views are made at
//! 0386B64A and 0386B693. The zero clear tuple is factory metadata.
//! The first traced frame bindings use tracking calls 062EC465 / 062EC7E8,
//! bind slots 062EC486 / 062EC809, then dispatch at 062EC649 / 062ECA4E.
//! The copy out at 062ECB84..062ECB8A can escape that function. The planner
//! records 91..A4, while a submitted frame must retain the backing through
//! its fence. The first content writer and the escaped GPU use are unresolved.

use sv_vkcore::vk_targets::StartupClear;
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_device::with_startup_device;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

fn caller_rva() -> usize {
    sv_core::sym!("TaaTransientPairCallerRva") + 0x10000
}
const FIRST_PASS: u16 = 0x91;
const LAST_PASS: u16 = 0xa4;
const SLOTS: [(usize, usize); 2] = [(0x58, 0x60), (0x70, 0x78)];

struct NativeTarget {
    // Views drop before the attachment (image).
    storage: OwnedImageView,
    sampled: OwnedImageView,
    attachment: OwnedAttachment,
}

#[derive(Clone, Copy)]
struct StockTarget {
    root: usize,
    sampled: usize,
    backing: usize,
    id: u16,
}

struct Pair {
    image: usize,
    receiver: usize,
    targets: [Option<StockTarget>; 2],
}

static PAIR: Mutex<Option<Pair>> = Mutex::new(None);

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

unsafe fn stock_target(
    receiver: usize,
    (root_slot, sampled_slot): (usize, usize),
) -> Result<Option<StockTarget>> {
    let root = unsafe { read::<usize>(receiver, root_slot) };
    let sampled = unsafe { read::<usize>(receiver, sampled_slot) };
    if root == 0 || sampled == 0 {
        return Ok(None);
    }
    let backing = unsafe { read::<usize>(root, 8) };
    if backing == 0 || unsafe { read::<u16>(backing, 0x10) } != 0x0981 {
        return Ok(None);
    }
    ensure!(
        unsafe { read::<usize>(sampled, 8) } == backing,
        "TAA2 base sampled view changed backing"
    );
    Ok(Some(StockTarget {
        root,
        sampled,
        backing,
        id: unsafe { read(backing, 0x12) },
    }))
}

/// Realize the actual deferred roots and full sampled views after stock CPU
/// publication. Zero preserves the absent pair, nondeferred route or a stock
/// null. Two guards an unsupported native allocation.
///
/// # Safety
/// Only the matched hook supplies the image, original return address, live
/// receiver and initialized 14-byte factory description.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_taa_transient_pair(
    image: *const u8,
    receiver: usize,
    caller: usize,
    registration: usize,
    description: *const [u8; 14],
) -> u32 {
    effect_bridge_result("publish TAA2 transient base targets", || {
        if image.is_null() || caller.checked_sub(image.addr()) != Some(caller_rva())
            || registration == usize::MAX
        {
            return Ok(0);
        }
        ensure!(receiver != 0 && !description.is_null(), "missing TAA2 factory inputs");
        let Some(first) = (unsafe { stock_target(receiver, SLOTS[0])? }) else {
            return Ok(0);
        };
        let Some(second) = (unsafe { stock_target(receiver, SLOTS[1])? }) else {
            return Ok(0);
        };
        // The factory identifies the pair by receiver slots and the shared
        // backing of each root/view. The planner IDs come from stock registration
        // order; the shared registry publishes the actual IDs, not fixed ordinals.
        ensure!(first.backing != second.backing && first.id != second.id,
            "aliased TAA2 base transient backings or IDs {:#x}/{:#x}", first.id, second.id);
        let [w0, w1, h0, h1, fields @ ..] = unsafe { description.read() };
        let width = u32::from(u16::from_le_bytes([w0, w1]));
        let height = u32::from(u16::from_le_bytes([h0, h1]));
        ensure!(fields == [1, 0, 1, 0x0a, 0xff, 0, 1, 0, 0, 0x10]
            && width != 0 && height != 0
            && unsafe { (read::<u32>(receiver, 0x4c), read::<u32>(receiver, 0x50)) } == (width, height),
            "unsupported TAA2 descriptor or truncated output dimensions");

        let format = crate::vk_formats::engine_format_to_vk(fields[3], 0)
            .context("unsupported TAA2 descriptor format")?
            .format;
        let spec = AttachmentSpec {
            extent: vk::Extent2D { width, height },
            format,
            // STORAGE: the TAA2 pass binds these targets and dispatches compute at 062EC649 /
            // 062ECA4E; the planner queues their F10 (writable) views (row 252 Storage views
            // of fmt 0x0a refused "prebound image lacks STORAGE" with this owner's roots).
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        let mut state = PAIR.lock().ok().context("TAA2 base target lock poisoned")?;
        if let Some(previous) = state.take() {
            // A new factory run before cleanup: drop the previous planner entries; recordings keep their leases.
            sv_core::startup_guard_log::observe_once("TAA2 base targets republished", receiver as u64, || {
                format!("TAA2 base targets published again for receiver {receiver:#x} (previous {:#x}); native pair replaced", previous.receiver)
            });
            for stock in previous.targets.into_iter().flatten() {
                retire_transient_texture(image, stock.backing)?;
            }
        }
        let (first_native, second_native) = with_startup_device(|instance, physical, device| {
            let allocate = || unsafe {
                let attachment = OwnedAttachment::create_with_view_usage(
                    instance, physical, device, spec, vk::ImageUsageFlags::COLOR_ATTACHMENT,
                )?;
                let sampled = OwnedImageView::create(&attachment, vk::ImageUsageFlags::SAMPLED)?;
                let storage = OwnedImageView::create(&attachment, vk::ImageUsageFlags::STORAGE)?;
                Ok::<_, anyhow::Error>(Arc::new(NativeTarget { storage, sampled, attachment }))
            };
            Ok((allocate()?, allocate()?))
        })?;
        let publish = |stock: StockTarget, native: Arc<NativeTarget>| unsafe {
            publish_transient_texture(
                image, stock.backing, FIRST_PASS, LAST_PASS, native.attachment.image,
                TransientViews {
                    sampled: Some(native.sampled.view), storage: Some(native.storage.view),
                    attachment: Some(native.attachment.view),
                },
                native,
            )
        };
        publish(first, first_native)?;
        if let Err(error) = publish(second, second_native) {
            retire_transient_texture(image, first.backing)?;
            return Err(error);
        }
        *state = Some(Pair { image: image.addr(), receiver, targets: [Some(first), Some(second)] });
        eprintln!("SkylineVice retained TAA2 transient base IDs {:#x}/{:#x}, {width}x{height}, {FIRST_PASS:#x}..={LAST_PASS:#x}", first.id, second.id);
        Ok(1)
    }).unwrap_or(2)
}

/// Retire the root in the slot about to be destroyed. Stock rotates these
/// root/view pairs at ELF 062ECAAE. Recordings retain the planner's Arc.
///
/// # Safety
/// The quiescent title cleanup passes the original receiver and root slot.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_taa_transient_root(
    image: *const u8,
    receiver: usize,
    slot: usize,
) -> u32 {
    effect_bridge_result("retire TAA2 transient base target", || {
        let mut state = PAIR.lock().ok().context("TAA2 base target lock poisoned")?;
        let Some(pair) = state
            .as_mut()
            .filter(|pair| pair.image == image.addr() && pair.receiver == receiver)
        else {
            return Ok(0);
        };
        ensure!(
            SLOTS.iter().any(|&(root, _)| root == slot),
            "wrong TAA2 retirement slot"
        );
        let root = unsafe { read::<usize>(receiver, slot) };
        let Some((target, backing)) = pair
            .targets
            .iter_mut()
            .find_map(|entry| {
                let stock = entry.as_ref()?;
                (stock.root == root)
                    .then_some(stock.backing)
                    .map(|backing| (entry, backing))
            })
            else {
                // The slot holds another root: it is not one of the native pair.
                sv_core::startup_guard_log::observe_once("TAA2 base retirement of another root", slot as u64, || {
                    format!("TAA2 base slot +{slot:x} retires root {root:#x}, not a native target; stock cleanup runs")
                });
                return Ok(0);
            };
        retire_transient_texture(image, backing)?;
        *target = None;
        if pair.targets.iter().all(Option::is_none) {
            *state = None;
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// Keep stock binding and publication from consuming the Vulkan-owned pair.
///
/// # Safety
/// The matched frame cut supplies its stock receiver and exact slot.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_guard_taa_transient_use(
    image: *const u8,
    receiver: usize,
    slot: usize,
    site: u32,
) -> u32 {
    let result = effect_bridge_result("guard TAA2 transient base use", || {
        let state = PAIR.lock().ok().context("TAA2 base target lock poisoned")?;
        let Some(pair) = state
            .as_ref()
            .filter(|pair| pair.image == image.addr() && pair.receiver == receiver)
        else {
            return Ok(0);
        };
        ensure!(
            SLOTS
                .iter()
                .any(|&(root, sampled)| root == slot || sampled == slot),
            "wrong TAA2 consumer slot"
        );
        let wrapper = unsafe { read::<usize>(receiver, slot) };
        if let Some(target) = pair
            .targets
            .iter()
            .flatten()
            .find(|target| target.root == wrapper || target.sampled == wrapper)
        {
            anyhow::bail!(
                "native TAA2 base consumer needed for transient {:#x} at receiver +{slot:x}",
                target.id
            );
        }
        // The slot holds a wrapper that is not part of the native pair: the stock path owns it.
        sv_core::startup_guard_log::observe_once("TAA2 base use of another wrapper", u64::from(site), || {
            format!("TAA2 base use at ELF {site:#x} slot +{slot:x} sees wrapper {wrapper:#x}, not a native target; stock continues")
        });
        Ok(0)
    })
    .unwrap_or(2);
    if crate::startup_witness_trace::enabled()
        && crate::startup_witness_trace::first("taa2_transient_use", (u64::from(site) << 32) | u64::from(result))
    {
        let slot_valid = SLOTS.iter().any(|&(root, sampled)| root == slot || sampled == slot);
        let wrapper = if receiver != 0 && slot_valid { unsafe { read::<usize>(receiver, slot) } } else { 0 };
        let other_root = if receiver != 0 && site == sv_core::sym!("ReadRetailTaa2TransientBaseBeforeEscapedCopy") as u32 { unsafe { read::<usize>(receiver, 0x70) } } else { 0 };
        crate::startup_witness_trace::emit("g8", site, "taa2_transient_consumer", format_args!(
            "slot={slot:#x} receiver={receiver:#x} wrapper={wrapper:#x} other_root={other_root:#x} mode={} status={result}",
            if image.is_null() { 0xff } else { unsafe { read::<u8>(image.addr(), sv_core::sym!("RetailTransientRendererMode") + 0x10000) } }));
    }
    result
}
