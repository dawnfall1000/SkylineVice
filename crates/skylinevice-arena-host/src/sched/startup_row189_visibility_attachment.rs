//! Row 189 keyed visibility image, retail ELF 0386D4B3. The stock wrapper
//! computes the extent (including any provider override) before our cut.
//! The guest cells stay null. Row 252 owns the backing and viewlists owns
//! the deferred views; no eager duplicate backing is allocated.

use crate::vk_device::with_startup_device;
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::row252_placement::PlacedHandle;
use crate::sched::row252_placement::PlacedTransient;
use crate::sched::row252_placement::TransientKey;
use crate::sched::row252_placement::find_placed_transient;
use crate::sched::row252_placement::withdraw_native_transient;
use crate::vk_formats::engine_format_to_vk;
use crate::startup_row252_views::{FreshTexture2D, enroll_fresh_texture};
use crate::startup_prim_viewlists::{
    self as views, OwnerKey, ResidentView, ViewBinding, ViewError, ViewInput,
    ViewKey, ViewLane, ViewRecord,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

const SHIFT: usize = 0x10000;
static CALLER_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189VisibilityAttachmentAddress025235F4") + SHIFT);
static CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189VisibilityAttachmentCell"));
static CELL_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| *CELL + SHIFT);
const PASS: u32 = 0x2e;
const ORDINAL: u16 = 0;
static REGISTRATIONS: std::sync::LazyLock<[u32; 5]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor11") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor15") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor17") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor19") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor21") as u32,
]);
static GENERATION: AtomicU64 = AtomicU64::new(1);
const OPTIONS: [u8; 10] = [1, 0, 1, 3, 0xff, 0, 1, 0, 0, 0x13];
static GUARDS: std::sync::LazyLock<[u32; 13]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor7") as u32,
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor8") as u32,
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor9") as u32,
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor10") as u32,
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor11") as u32,
    sv_core::sym!("VisibilityCellReaderSkipsPassRegistration") as u32,
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor13") as u32,
    sv_core::sym!("Row189VisibilityAttachmentReadersAnchor14") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor15") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor17") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor19") as u32,
    sv_core::sym!("Row189VisibilityAttachmentRegistrationsAnchor21") as u32,
    sv_core::sym!("VisibilityRecipeCopyCall_025234E0") as u32,
]);
/// The recipe reader (`mov rsi,[D069C00]; test; jz 025311EF`) and its later copy through
/// 025234E0. With a native owner the guest cell stays null, so stock would skip the
/// visibility pass registrations at 0253118F/025311DE. The installer instead selects
/// the registration arm (RSI=1) and emulates 025234E0 for a null-equivalent view
/// (+0x13 is zero, recipe +0xC at 085170EC), which never dereferences RSI.
static RECIPE_EMULATED: std::sync::LazyLock<[u32; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("VisibilityCellReaderSkipsPassRegistration") as u32, sv_core::sym!("VisibilityRecipeCopyCall_025234E0") as u32]);
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;
const EMPTY: u32 = 3;
const ALLOCATION_FAILURE: u32 = 4;

struct Owner {
    image: usize,
    key: Option<OwnerKey>, // None = stock zero extent, no enrollment.
}
static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

struct PlacedViewLease {
    device: ash::Device,
    view: vk::ImageView,
    _root: PlacedTransient,
}
impl Drop for PlacedViewLease {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

fn materialize(
    image: usize,
    usage: vk::ImageUsageFlags,
    layout: vk::ImageLayout,
) -> Result<ResidentView, ViewError> {
    let root = find_placed_transient(
        image as *const u8,
        TransientKey::Native {
            cell: *CELL,
            ordinal: ORDINAL,
        },
    )
    .map_err(|_| ViewError::Registry)?
    .ok_or(ViewError::NotReady)?;
    let PlacedHandle::Image {
        image,
        format,
        usage: flags,
        ..
    } = root.handle
    else {
        return Err(ViewError::Invalid);
    };
    if !flags.contains(usage) {
        return Err(ViewError::Invalid);
    }
    let lease = with_startup_device(|_, _, device| {
        let mut restriction = vk::ImageViewUsageCreateInfo::default().usage(usage);
        let info = vk::ImageViewCreateInfo::default()
            .image(image)
            .format(format)
            .view_type(vk::ImageViewType::TYPE_2D)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
            )
            .push_next(&mut restriction);
        let view = unsafe { device.create_image_view(&info, None) }?;
        Ok(Arc::new(PlacedViewLease {
            device: device.clone(),
            view,
            _root: root,
        }))
    })
    .map_err(|_| ViewError::RebuildFailed)?;
    // These are binding layouts, not a transition receipt. The draw owns the barrier.
    Ok(ResidentView {
        binding: ViewBinding::Image {
            view: lease.view,
            layout,
        },
        lease,
    })
}

pub(crate) fn resolve_view(image: usize, lane: ViewLane) -> Result<Option<Arc<ResidentView>>> {
    let state = OWNER
        .lock()
        .ok()
        .context("visibility owner lock poisoned")?;
    let Some(key) = state
        .as_ref()
        .filter(|o| o.image == image)
        .and_then(|o| o.key)
    else {
        return Ok(None);
    };
    Ok(Some(views::resolve(
        lane,
        ViewKey {
            owner: key,
            slot: 0,
        },
    )?))
}

/// Device teardown runs after viewlists drains and the device is idle.
pub(crate) fn retire_device() -> bool {
    let mut state = OWNER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(owner) = state.take() else {
        return false;
    };
    if owner.key.is_none() {
        return false;
    }
    if let Err(error) = withdraw_native_transient(owner.image as *const u8, *CELL, ORDINAL) {
        eprintln!("SkylineVice visibility device teardown: {error:#}");
    }
    true
}

fn enroll(image: usize, extent: vk::Extent2D) -> Result<OwnerKey> {
    let key = OwnerKey {
        image,
        cell: *CELL as u64,
        generation: GENERATION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
            .ok()
            .context("visibility generation exhausted")?,
    };
    let mapped = engine_format_to_vk(3, 0).context("visibility engine format 03")?;
    let required = vk::FormatFeatureFlags::COLOR_ATTACHMENT
        | vk::FormatFeatureFlags::SAMPLED_IMAGE
        | vk::FormatFeatureFlags::STORAGE_IMAGE;
    let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
        | vk::ImageUsageFlags::SAMPLED
        | vk::ImageUsageFlags::STORAGE
        | vk::ImageUsageFlags::TRANSFER_SRC
        | vk::ImageUsageFlags::TRANSFER_DST;
    with_startup_device(|instance, physical, _| {
        let features =
            unsafe { instance.get_physical_device_format_properties(physical, mapped.format) };
        ensure!(
            features.optimal_tiling_features.contains(required),
            "visibility format features unavailable"
        );
        let props = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                mapped.format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
        }?;
        ensure!(
            extent.width <= props.max_extent.width && extent.height <= props.max_extent.height,
            "visibility extent exceeds Vulkan limits"
        );
        Ok(())
    })?;
    // 040D4467 enqueues to physical slot zero. 002e002e gives inclusive pass limits.
    enroll_fresh_texture(
        image,
        *CELL,
        ORDINAL,
        FreshTexture2D {
            engine_format: 3,
            extent,
            layers: 1,
            mip_levels: 1,
            first_pass: PASS,
            last_pass: PASS,
        },
    )?;
    let records = [
        (
            ViewLane::List08,
            vk::ImageUsageFlags::SAMPLED,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        ),
        (
            ViewLane::List10,
            vk::ImageUsageFlags::STORAGE,
            vk::ImageLayout::GENERAL,
        ),
        (
            ViewLane::List18,
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        ),
    ]
    .map(|(lane, usage, layout)| ViewRecord {
        lane,
        key: ViewKey {
            owner: key,
            slot: 0,
        },
        input: ViewInput::Deferred(Arc::new(move || materialize(image, usage, layout))),
    });
    if let Err(error) = views::publish_batch(records.into()) {
        withdraw_native_transient(image as *const u8, *CELL, ORDINAL)?;
        return Err(error.into());
    }
    Ok(key)
}

unsafe fn guest_cell(image: usize) -> Result<usize> {
    ensure!(image != 0, "missing visibility PE mapping");
    let cell = image
        .checked_add(*CELL_RVA)
        .context("visibility slot overflow")?;
    // SAFETY: the byte-checked hook supplies the pinned PE mapping.
    Ok(unsafe { (cell as *const usize).read_unaligned() })
}

/// The return under the wrapper's RBP must be 025235F4 and both the live
/// publication and previous view must be cold. All other stock callers replay.
/// 0=stock, 1=native, 2=contract error, 3=original empty result, 4=nonzero
/// allocation failure (original INT 41 diagnostic class, never publishes).
///
/// # Safety
/// An admitted call lends a mapped PE, its exact caller return, and readable
/// 14-byte spec / 16-byte clear records validated against the wrapper frame.
/// The engine serializes producers, users and release of the single guest slot.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_row189_visibility_attachment(
    image: usize,
    caller: usize,
    prior: usize,
    desc: *const u8,
    clear: *const u8,
    recipe_ok: u32,
) -> u32 {
    effect_bridge_result("prepare row 189 visibility attachment", || {
        if caller.checked_sub(image) != Some(*CALLER_RVA) {
            return Ok(STOCK);
        }
        let guest = unsafe { guest_cell(image)? };
        let mut state = OWNER
            .lock()
            .ok()
            .context("visibility owner lock poisoned")?;
        ensure!(state.is_none(), "duplicate or mixed visibility ownership");
        if guest != 0 || prior != 0 {
            return Ok(STOCK);
        }
        ensure!(
            recipe_ok == 1 && !desc.is_null() && !clear.is_null(),
            "unexpected visibility live-ins"
        );
        let desc = unsafe { desc.cast::<[u8; 14]>().read_unaligned() };
        let clear = unsafe { clear.cast::<[u8; 16]>().read_unaligned() };
        ensure!(
            desc[4..] == OPTIONS && clear == [0; 16],
            "unexpected visibility recipe {desc:02x?}"
        );
        let extent = vk::Extent2D {
            width: u16::from_le_bytes([desc[0], desc[1]]).into(),
            height: u16::from_le_bytes([desc[2], desc[3]]).into(),
        };
        let (key, status) = if extent.width == 0 || extent.height == 0 {
            (None, EMPTY)
        } else {
            match enroll(image, extent) {
                Ok(key) => (Some(key), NATIVE),
                Err(error) => {
                    eprintln!(
                        "SkylineVice row 189 visibility attachment allocation failed: {error:#}"
                    );
                    return Ok(ALLOCATION_FAILURE);
                }
            }
        };
        *state = Some(Owner { image, key });
        eprintln!(
            "SkylineVice row 189 visibility attachment {}x{}, status {status}, placement pending",
            extent.width, extent.height
        );
        Ok(status)
    })
    .unwrap_or(REJECT)
}

/// Stop unlowered recipe and binding operations only for this native owner.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_startup_row189_visibility_attachment(
    image: usize,
    site: u32,
) -> u32 {
    effect_bridge_result("guard row 189 visibility attachment", || {
        ensure!(
            GUARDS.contains(&site),
            "unknown visibility attachment consumer {site:#x}"
        );
        let state = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("visibility owner lock poisoned"))?;
        if let Some(owner) = state.as_ref().filter(|owner| owner.image == image) {
            if RECIPE_EMULATED.contains(&site) {
                ensure!(
                    unsafe { guest_cell(image)? } == 0,
                    "mixed visibility ownership at recipe registration"
                );
                // A zero-extent (empty) owner leaves the stock null cell: stock replay
                // already skips this block exactly as the original does.
                return Ok(if owner.key.is_some() { NATIVE } else { STOCK });
            }
            // Full-range view +0x13 is zero (recipe +0xC at 085170EC).
            // 025234E0 yields the same zero for a null first view and still
            // reads the stock companion. Preserve 025238A0 verbatim, not a
            // fake registration result. The later pointer-presence test
            // at 025310F1 is NOT equivalent and keeps its guard.
            ensure!(
                REGISTRATIONS.contains(&site),
                "visibility consumer {site:#x} requires native lowering"
            );
            ensure!(
                unsafe { guest_cell(image)? } == 0,
                "mixed visibility ownership at registration"
            );
        }
        Ok(STOCK)
    })
    .unwrap_or(REJECT)
}

/// Remove only the native registry lease. The caller still clears the original
/// guest cell at 081D87B5. Stock receives its exact view and original call.
///
/// # Safety
/// `image` must denote the live matching PE mapping for any admitted owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_row189_visibility_attachment(
    image: usize,
    prior: usize,
) -> u32 {
    effect_bridge_result("retire row 189 visibility attachment", || {
        let mut state = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("visibility owner lock poisoned"))?;
        if !state.as_ref().is_some_and(|owner| owner.image == image) {
            return Ok(STOCK);
        }
        ensure!(
            prior == 0 && unsafe { guest_cell(image)? } == 0,
            "mixed visibility ownership at release"
        );
        if let Some(key) = state.as_ref().and_then(|o| o.key) {
            views::retire(key)?;
            withdraw_native_transient(image as *const u8, *CELL, ORDINAL)?;
        }
        *state = None;
        Ok(NATIVE)
    })
    .unwrap_or(REJECT)
}
