//! Row 180 subsurface half-resolution companion image (retail ELF).
//!
//! The child at 0386E7D0 computes the signed half extent before calling the
//! nested bank at 0386E854. Only the subsequent 0386E8AE/0386E8C9 calls are
//! replaced here. The final u16 dimensions belong to the caller, independent
//! of the conditional scale selection for the nested bank.
//!
//! The root carries an integer-zero clear recipe (not a submitted clear), a
//! sampled primary and color-attachment usage. The explicit view is a full
//! storage alias of that image. The original guest stores at 0386E8CE/D5
//! continue to execute with null shells; a failed root skips the alias call.
//! Stock consumer loads are fenced until their render operations are ported.

use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::vk_device::with_startup_device;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::ptr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

const PE_SHIFT: usize = 0x10000;
static ROOT_SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SubsurfaceHalfTargetRootSlot"));
static ALIAS_SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SubsurfaceHalfTargetAliasSlot"));
const OPTIONS: [u8; 10] = [1, 0, 1, 0x3e, 0xff, 0, 1, 0, 0, 0];
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const INVALID: u32 = 2;
const NULL_RESULT: u32 = 3;

pub(crate) struct SubsurfaceHalfRoot(OwnedAttachment);

impl SubsurfaceHalfRoot {
    pub(crate) fn binding(&self) -> crate::startup_targets::AttachmentBinding<'_> {
        self.0.spec.binding(&self.0.image, &self.0.view)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, Arc::clone(self) as Arc<dyn Send + Sync>)
    }
}

pub(crate) struct SubsurfaceHalfAlias {
    // Vulkan destroys the explicit view before releasing the backing lease.
    storage: OwnedImageView,
    root: Arc<SubsurfaceHalfRoot>,
}

impl SubsurfaceHalfAlias {
    pub(crate) fn binding(&self) -> crate::startup_targets::AttachmentBinding<'_> {
        self.root
            .0
            .spec
            .binding(&self.root.0.image, &self.storage.view)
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
    // Alias first for teardown. On root failure, the prior alias keeps its
    // original generation alive independently of the now-null root.
    alias: Option<Arc<SubsurfaceHalfAlias>>,
    root: Option<Arc<SubsurfaceHalfRoot>>,
    pending_alias: bool,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

/// Remains set after a native allocation failure, even with no live leases.
#[unsafe(no_mangle)]
pub static skylinevice_startup_row180_subsurface_half_target_native: AtomicU8 = AtomicU8::new(0);

fn owner() -> Result<MutexGuard<'static, Option<Owner>>> {
    OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("subsurface half target lock poisoned"))
}

pub(crate) fn acquire_root(image: usize) -> Result<Option<Arc<SubsurfaceHalfRoot>>> {
    let owner = owner()?;
    if let Some(owner) = owner.as_ref() {
        ensure!(
            owner.image == image && !owner.pending_alias,
            "unpublished subsurface half target"
        );
    }
    Ok(owner.as_ref().and_then(|owner| owner.root.clone()))
}

pub(crate) fn acquire_alias(image: usize) -> Result<Option<Arc<SubsurfaceHalfAlias>>> {
    let owner = owner()?;
    if let Some(owner) = owner.as_ref() {
        ensure!(
            owner.image == image && !owner.pending_alias,
            "unpublished subsurface half alias"
        );
    }
    Ok(owner.as_ref().and_then(|owner| owner.alias.clone()))
}

fn spec(desc: [u8; 14], clear: [u32; 4]) -> Result<AttachmentSpec> {
    ensure!(
        desc[4..] == OPTIONS && clear == [0; 4],
        "unsupported subsurface half target recipe"
    );
    Ok(AttachmentSpec {
        extent: vk::Extent2D {
            width: u32::from(u16::from_le_bytes([desc[0], desc[1]])),
            height: u32::from(u16::from_le_bytes([desc[2], desc[3]])),
        },
        format: vk::Format::R8_UINT,
        usage: vk::ImageUsageFlags::SAMPLED
            | vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::STORAGE,
        samples: vk::SampleCountFlags::TYPE_1,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        clear: StartupClear::UintColor(clear),
    })
}

fn token(image: usize) -> usize {
    image + PE_SHIFT + (*ROOT_SLOT)
}

unsafe fn guest_slots(image: usize) -> [usize; 2] {
    // SAFETY: bridge supplies the live pinned retail mapping and these cells.
    [(*ROOT_SLOT), (*ALIAS_SLOT)]
        .map(|slot| unsafe { ptr::read_unaligned((image + PE_SHIFT + slot) as *const usize) })
}

unsafe fn prepare_root(
    image: usize,
    prior: usize,
    desc: *const u8,
    clear: *const u32,
) -> Result<u32> {
    ensure!(
        image != 0 && !desc.is_null() && !clear.is_null(),
        "missing subsurface half target inputs"
    );
    let slots = unsafe { guest_slots(image) };
    ensure!(
        prior == slots[0],
        "subsurface half target prior root changed"
    );
    {
        let owner = owner()?;
        if let Some(owner) = owner.as_ref() {
            ensure!(
                owner.image == image && slots == [0; 2] && !owner.pending_alias,
                "subsurface half target ownership conflict"
            );
        } else if slots != [0; 2] {
            return Ok(STOCK);
        }
    }
    // SAFETY: the attacher validates pointers relative to the live guest RBP.
    let spec = spec(
        unsafe { ptr::read_unaligned(desc.cast::<[u8; 14]>()) },
        unsafe { ptr::read_unaligned(clear.cast::<[u32; 4]>()) },
    )?;
    let extent = spec.extent;
    let allocation = if extent.width == 0 || extent.height == 0 {
        Err(anyhow::anyhow!("empty subsurface half target"))
    } else {
        with_startup_device(|instance, physical, device| unsafe {
            OwnedAttachment::create_with_view_usage(
                instance,
                physical,
                device,
                spec,
                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
            )
            .map(|root| Arc::new(SubsurfaceHalfRoot(root)))
        })
    };
    let mut registry = owner()?;
    let owner = registry.get_or_insert_with(|| Owner {
        image,
        alias: None,
        root: None,
        pending_alias: false,
    });
    ensure!(
        owner.image == image && !owner.pending_alias,
        "subsurface half target owner changed"
    );
    let status = match allocation {
        Ok(root) => {
            owner.root = Some(root);
            owner.pending_alias = true;
            eprintln!(
                "SkylineVice row 180 subsurface half root {}x{} R8_UINT",
                extent.width, extent.height
            );
            NATIVE
        }
        Err(error) => {
            owner.root = None;
            eprintln!("SkylineVice row 180 subsurface half root failed: {error:#}");
            NULL_RESULT
        }
    };
    skylinevice_startup_row180_subsurface_half_target_native.store(1, Ordering::Release);
    Ok(status)
}

unsafe fn prepare_alias(image: usize, root: usize, prior: usize) -> Result<u32> {
    ensure!(
        image != 0 && root != 0,
        "missing subsurface half alias inputs"
    );
    let slots = unsafe { guest_slots(image) };
    ensure!(
        prior == slots[1],
        "subsurface half target prior alias changed"
    );
    let mut registry = owner()?;
    let Some(owner) = registry.as_mut() else {
        ensure!(
            root != token(image),
            "subsurface half root token without an owner"
        );
        return Ok(STOCK);
    };
    ensure!(
        owner.image == image && slots == [0; 2] && root == token(image) && owner.pending_alias,
        "subsurface half alias ownership conflict"
    );
    let backing = owner
        .root
        .as_ref()
        .context("missing pending subsurface half root")?;
    // This view allocation uses the device already held by the native root.
    // No renderer lock is acquired while holding the registry lock.
    let view = unsafe { OwnedImageView::create(&backing.0, vk::ImageUsageFlags::STORAGE) };
    owner.pending_alias = false;
    match view {
        Ok(storage) => {
            owner.alias = Some(Arc::new(SubsurfaceHalfAlias {
                storage,
                root: Arc::clone(backing),
            }));
            Ok(NATIVE)
        }
        Err(error) => {
            // The alias call was attempted: its original store publishes
            // null. Unlike root failure, this retires the prior alias.
            owner.alias = None;
            eprintln!("SkylineVice row 180 subsurface half alias failed: {error:#}");
            Ok(NULL_RESULT)
        }
    }
}

fn status(result: Result<u32>) -> u32 {
    result.unwrap_or_else(|error| {
        eprintln!("SkylineVice row 180 subsurface half target rejected: {error:#}");
        INVALID
    })
}

/// 0=stock, 1=use a transient root token, 3=return null, otherwise trap.
/// # Safety
/// Live pinned PE and caller-local recipes; both calls and teardown must be
/// serialized for this engine pair.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_subsurface_half_root(
    image: usize,
    prior: usize,
    desc: *const u8,
    clear: *const u32,
) -> u32 {
    status(unsafe { prepare_root(image, prior, desc, clear) })
}

/// 0=stock, 1=native alias, 3=null alias, otherwise trap. Both native results
/// clear the transient root token before the original guest stores.
/// # Safety
/// Same pinned mapping and serialization as the root export.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_subsurface_half_alias(
    image: usize,
    root: usize,
    prior: usize,
) -> u32 {
    status(unsafe { prepare_alias(image, root, prior) })
}

/// # Safety
/// Live pinned PE; called before either stock retirement and under the
/// same serialization contract as the producer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_subsurface_half_target(
    image: usize,
) -> u32 {
    status((|| {
        let mut registry = owner()?;
        let Some(owner) = registry.as_ref() else {
            return Ok(STOCK);
        };
        ensure!(
            image != 0
                && owner.image == image
                && !owner.pending_alias
                && unsafe { guest_slots(image) } == [0; 2],
            "subsurface half retirement ownership conflict"
        );
        drop(registry.take());
        skylinevice_startup_row180_subsurface_half_target_native.store(0, Ordering::Release);
        Ok(NATIVE)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_extent_and_integer_clear_are_preserved() {
        let mut recipe = [0x81, 2, 0x69, 1, 1, 0, 1, 0x3e, 0xff, 0, 1, 0, 0, 0];
        let desc = spec(recipe, [0; 4]).unwrap();
        let info = desc.image_info();
        assert_eq!((info.extent.width, info.extent.height), (641, 361));
        assert_eq!(info.format, vk::Format::R8_UINT);
        assert_eq!(
            info.usage,
            vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::STORAGE
        );
        assert_eq!((info.mip_levels, info.array_layers), (1, 1));
        assert_eq!(desc.clear, StartupClear::UintColor([0; 4]));
        assert!(spec(recipe, [0, 0, 0, 1]).is_err());
        recipe[7] = 0x39;
        assert!(spec(recipe, [0; 4]).is_err());
    }
}
