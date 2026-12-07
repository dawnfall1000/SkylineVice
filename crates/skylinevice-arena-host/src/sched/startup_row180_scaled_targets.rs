//! Row 180 scaled scene-color image producers, at ELF 0x041FFD6B / 0x041FFF5B.
//!
//! The caller gets the configuration at `[rbx+0x18]`: scale selector at +0x140,
//! width and height at +0x1F8/+0x1FC. It applies the stock ratio tables at
//! 0x09EA2818/0x09EA2854 and optional 0x0B3D2150 adjustment before shifting
//! each dimension by one or two. Consume the final u16 dimensions; deriving
//! them from the swapchain or reapplying a scale would change this path.
//!
//! Both calls request 2D, format 0x1A (AGC 0x24/routing 0x3AC, RGB 11/11/10
//! unsigned float), one sample/mip/layer, usage 0x88, zero clear metadata.
//! 0x01BC7FE8 constructs the default sampled member at backing +0x28. The
//! 0x041FFDDB / 0x041FFFCB calls create same-backing storage aliases (recipe
//! 2, base mip/layer 0, stock full-range selectors); no color attachment is
//! requested. 0x0325F3B0/0x0325F485 and 0x0629EFE2 lead to writable binds;
//! 0x063384EB/0x06338545 lead to sampled binds. They are not lowered here.
//! The stock recreation tears down preceding backing storage at 0x01BC7EBC;
//! 0x063D1D1B and 0x063D1D82 retire aliases before roots at teardown.

use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::vk_device::with_startup_device;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::ptr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
fn calls() -> [u32; 2] {
    [sv_core::sym!("Row180ScaledTargetsPairsAnchor1") as u32, sv_core::sym!("Row180ScaledTargetsPairsAnchor2") as u32]
}
fn roots() -> [u32; 2] {
    [sv_core::sym!("Row180ScaledTargetsTeardownGlobal4") as u32, sv_core::sym!("Row180ScaledTargetsTeardownGlobal6") as u32]
}
fn aliases() -> [u32; 2] {
    [sv_core::sym!("Row180ScaledTargetsCell_0B9AB660") as u32, sv_core::sym!("Row180ScaledTargetsCell_0B9AB670") as u32]
}
const OPTIONS: [u8; 10] = [1, 0, 1, 0x1a, 0xff, 0, 1, 0, 0, 0];
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const INVALID: u32 = 2;
const NULL_RESULT: u32 = 3;

pub(crate) struct ScaledTarget {
    // Alias first: Vulkan views must be destroyed before their image.
    storage: OwnedImageView,
    sampled: OwnedAttachment,
}

impl ScaledTarget {
    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        spec: AttachmentSpec,
    ) -> Result<Arc<Self>> {
        // SAFETY: the renderer provided its associated live Vulkan handles.
        let sampled = unsafe {
            OwnedAttachment::create_with_view_usage(
                instance,
                physical,
                device,
                spec,
                vk::ImageUsageFlags::SAMPLED,
            )
        }?;
        // SAFETY: this is a full-subresource identity view of the same image;
        // STORAGE is a subset of the image's usage.
        let storage = unsafe { OwnedImageView::create(&sampled, vk::ImageUsageFlags::STORAGE) }
            .context("create row 180 scaled target storage view")?;
        Ok(Arc::new(Self { storage, sampled }))
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.sampled.image
    }

    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.sampled.spec.extent
    }

    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.sampled.view
    }

    pub(crate) fn storage_view(&self) -> vk::ImageView {
        self.storage.view
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, Arc::clone(self) as Arc<dyn Send + Sync>)
    }
}

struct Owner {
    image: usize,
    // Keep distinct publications. A root allocation failure skips the stock
    // alias factory, so the prior alias remains owned until retry or teardown.
    alias: Option<Arc<ScaledTarget>>,
    root: Option<Arc<ScaledTarget>>,
}

static OWNERS: Mutex<[Option<Owner>; 2]> = Mutex::new([None, None]);

/// Bit 0 = half, bit 1 = quarter. Set for native ownership even when allocation
/// failed and the guest slots are null. Consumers must trap until lowered.
#[unsafe(no_mangle)]
pub static skylinevice_startup_row180_scaled_targets_native: AtomicU8 = AtomicU8::new(0);

pub(crate) fn acquire(image: usize, slot_elf: u32) -> Result<Option<Arc<ScaledTarget>>> {
    let (index, alias) = roots()
        .iter()
        .position(|&slot| slot == slot_elf)
        .map(|i| (i, false))
        .or_else(|| {
            aliases()
                .iter()
                .position(|&slot| slot == slot_elf)
                .map(|i| (i, true))
        })
        .context("unknown row 180 scaled target slot")?;
    let owners = OWNERS
        .lock()
        .map_err(|_| anyhow::anyhow!("scaled target lock poisoned"))?;
    let Some(owner) = &owners[index] else {
        return Ok(None);
    };
    ensure!(owner.image == image, "scaled target image changed");
    Ok(if alias { &owner.alias } else { &owner.root }.clone())
}

fn extent(desc: [u8; 14], clear: [u32; 4], usage: u32) -> Result<vk::Extent2D> {
    ensure!(
        desc[4..] == OPTIONS && clear == [0; 4] && usage == 0x88,
        "row 180 scaled target recipe changed: {desc:02x?}, {clear:08x?}, usage {usage:#x}"
    );
    Ok(vk::Extent2D {
        width: u32::from(u16::from_le_bytes([desc[0], desc[1]])),
        height: u32::from(u16::from_le_bytes([desc[2], desc[3]])),
    })
}

fn spec(extent: vk::Extent2D) -> AttachmentSpec {
    AttachmentSpec {
        extent,
        format: vk::Format::B10G11R11_UFLOAT_PACK32,
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
        samples: vk::SampleCountFlags::TYPE_1,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        clear: StartupClear::Color([0.0; 4]),
    }
}

unsafe fn guest_slots(image: usize, index: usize) -> [usize; 2] {
    [roots()[index], aliases()[index]].map(|slot| {
        // SAFETY: the bridge supplies a live matching PE mapping containing both cells.
        unsafe { ptr::read_unaligned((image + PE_SHIFT + slot as usize) as *const usize) }
    })
}

unsafe fn prepare(
    image: usize,
    site: u32,
    desc: *const u8,
    clear: *const u32,
    prior: usize,
    usage: u32,
) -> Result<u32> {
    let index = calls()
        .iter()
        .position(|&call| call == site)
        .context("unknown row 180 scaled target producer")?;
    ensure!(
        image != 0 && !desc.is_null() && !clear.is_null(),
        "missing scaled target inputs"
    );

    // Lock order: finish Vulkan work outside the registry lock; no nested
    // renderer/registry locks. Same-slot recreation calls are serialized by the engine.
    let [guest_root, guest_alias] = unsafe { guest_slots(image, index) };
    ensure!(prior == guest_root, "scaled target prior root changed");
    {
        let owners = OWNERS
            .lock()
            .map_err(|_| anyhow::anyhow!("scaled target lock poisoned"))?;
        if let Some(owner) = &owners[index] {
            ensure!(
                owner.image == image && guest_root == 0 && guest_alias == 0,
                "scaled target has mixed native and stock ownership"
            );
        } else if guest_root != 0 || guest_alias != 0 {
            return Ok(STOCK);
        }
    }

    // SAFETY: these are the caller's live 14-byte spec and four clear dwords.
    let dimensions = extent(
        unsafe { ptr::read_unaligned(desc.cast::<[u8; 14]>()) },
        unsafe { ptr::read_unaligned(clear.cast::<[u32; 4]>()) },
        usage,
    )?;
    let allocation = if dimensions.width == 0 || dimensions.height == 0 {
        Err(anyhow::anyhow!("empty scaled target"))
    } else {
        with_startup_device(|instance, physical, device| unsafe {
            ScaledTarget::create(instance, physical, device, spec(dimensions))
        })
    };
    let mut owners = OWNERS
        .lock()
        .map_err(|_| anyhow::anyhow!("scaled target lock poisoned"))?;
    let owner = owners[index].get_or_insert_with(|| Owner {
        image,
        alias: None,
        root: None,
    });
    ensure!(
        owner.image == image,
        "scaled target owner changed during allocation"
    );
    let status = match allocation {
        Ok(target) => {
            owner.alias = Some(Arc::clone(&target));
            owner.root = Some(target);
            eprintln!(
                "SkylineVice row 180 scaled target {:08X}/{:08X} {}x{} B10G11R11_UFLOAT_PACK32",
                roots()[index], aliases()[index], dimensions.width, dimensions.height
            );
            NATIVE
        }
        Err(error) => {
            owner.root = None;
            eprintln!(
                "SkylineVice row 180 scaled target {:08X} allocation failed: {error:#}",
                roots()[index]
            );
            NULL_RESULT
        }
    };
    skylinevice_startup_row180_scaled_targets_native.fetch_or(1 << index, Ordering::Release);
    Ok(status)
}

/// Replace the two checked root calls, not the shared console image factory.
/// 0 = resume stock, 1 = resume at original return with null RAX (native root
/// and alias already published), 2 = unexpected contract/identity, 3 = native
/// allocation failed (assert, then original null-result path if resumed).
///
/// # Safety
/// `image` must denote the live retail PE mapping; `desc` and `clear` must be
/// readable for 14 and 16 bytes, respectively. Calls and teardown must be
/// serialized for each slot as in the original engine. The cut also checks
/// zero guest RDI/RSI/R9 and zero second stack argument.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_scaled_target(
    image: usize,
    site: u32,
    desc: *const u8,
    clear: *const u32,
    prior: usize,
    usage: u32,
) -> u32 {
    match unsafe { prepare(image, site, desc, clear, prior, usage) } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice row 180 scaled target {site:08X}: {error:#}");
            INVALID
        }
    }
}

/// Release the registry publications; recording/submission references keep
/// their generations alive independently. Never drop guest-owned resources.
///
/// # Safety
/// `image` must be the live retail PE mapping. Teardown must be serialized
/// with both native and original producers for this pair.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_scaled_target(
    image: usize,
    root_slot_elf: u32,
) -> u32 {
    let Some(index) = roots().iter().position(|&slot| slot == root_slot_elf) else {
        return INVALID;
    };
    if image == 0 {
        return INVALID;
    }
    let Ok(mut owners) = OWNERS.lock() else {
        return INVALID;
    };
    let Some(owner) = &owners[index] else {
        return STOCK;
    };
    if owner.image != image || unsafe { guest_slots(image, index) } != [0; 2] {
        return INVALID;
    }
    // Owner field order releases the alias before the root. Drop under the
    // lock so a new publication cannot race the cleared guard bit.
    drop(owners[index].take());
    skylinevice_startup_row180_scaled_targets_native.fetch_and(!(1 << index), Ordering::Release);
    NATIVE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_extent_is_not_rescaled_and_recipe_changes_are_rejected() {
        let mut recipe = [0x81, 2, 0x69, 1, 1, 0, 1, 0x1a, 0xff, 0, 1, 0, 0, 0];
        let dims = extent(recipe, [0; 4], 0x88).unwrap();
        assert_eq!((dims.width, dims.height), (641, 361));
        let info = spec(dims).image_info();
        assert_eq!(info.format, vk::Format::B10G11R11_UFLOAT_PACK32);
        assert_eq!(
            info.usage,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE
        );
        assert_eq!((info.array_layers, info.mip_levels), (1, 1));
        assert!(extent(recipe, [0; 4], 0xa8).is_err());
        assert!(extent(recipe, [0, 0, 0, 1], 0x88).is_err());
        recipe[10] = 2;
        assert!(extent(recipe, [0; 4], 0x88).is_err());
    }
}
