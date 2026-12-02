//! Row 189 keyed visibility image, retail ELF 0386D4B3. The stock wrapper
//! computes the extent (including any provider override) before our cut.
//! Keep the same null guest cells + native leases as the scaled target owner.
//! Unlike the mirrored deferred targets, there is no stock backing/node to
//! enroll with the existing placement guard. Keep that frontier explicit.

use super::{AttachmentBinding, AttachmentSpec, OwnedAttachment, OwnedImageView, StartupClear};
use crate::renderer_memory::with_startup_device;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_output::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
const CALLER_RVA: usize = 0x0252_35f4 + SHIFT;
const CELL_RVA: usize = 0x0d06_9c00 + SHIFT;
const OPTIONS: [u8; 10] = [1, 0, 1, 3, 0xff, 0, 1, 0, 0, 0x13];
const GUARDS: [u32; 13] = [
    0x011d_8be6,
    0x011d_c21f,
    0x011d_c7e3,
    0x011e_c4b9,
    0x0252_3727,
    0x0253_10f1,
    0x02f9_21e7,
    0x02f9_2362,
    0x0252_3735,
    0x0252_37a5,
    0x0252_37ee,
    0x0252_387c,
    0x0253_1119,
];
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;
const EMPTY: u32 = 3;
const ALLOCATION_FAILURE: u32 = 4;

pub(crate) struct VisibilityAttachment {
    // The full-range views must be dropped before the image and its memory.
    sampled: OwnedImageView,
    storage: OwnedImageView,
    root: OwnedAttachment,
}

impl VisibilityAttachment {
    /// Both ordinals are 0x2e (packed key 0x002e002e). Not a placement receipt.
    pub(crate) const PASS_SPAN: (u16, u16) = (0x2e, 0x2e);

    fn create(extent: vk::Extent2D) -> Result<Arc<Self>> {
        with_startup_device(|instance, physical, device| {
            let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
            let sampled = vk::ImageUsageFlags::SAMPLED;
            let storage = vk::ImageUsageFlags::STORAGE;
            // Engine 03 -> AGC 4B, RGBA routing, layout 14 / UINT class 4.
            let format = vk::Format::R32G32B32A32_UINT;
            let required = vk::FormatFeatureFlags::COLOR_ATTACHMENT
                | vk::FormatFeatureFlags::SAMPLED_IMAGE
                | vk::FormatFeatureFlags::STORAGE_IMAGE;
            // SAFETY: the pool lends the associated live physical device.
            let supported =
                unsafe { instance.get_physical_device_format_properties(physical, format) }
                    .optimal_tiling_features;
            ensure!(
                supported.contains(required),
                "visibility {format:?} optimal-tiling features missing {:?}",
                required & !supported
            );
            let spec = AttachmentSpec {
                extent,
                format,
                usage: color | sampled | storage,
                samples: vk::SampleCountFlags::TYPE_1,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
                // Metadata only; first writer decides load/clear and transitions.
                clear: StartupClear::UintColor([0; 4]),
            };
            // SAFETY: the renderer lends the live Vulkan device under its lock.
            let root = unsafe {
                OwnedAttachment::create_with_view_usage(instance, physical, device, spec, color)
            }?;
            let sampled = unsafe { OwnedImageView::create(&root, sampled) }?;
            let storage = unsafe { OwnedImageView::create(&root, storage) }?;
            Ok(Arc::new(Self {
                sampled,
                storage,
                root,
            }))
        })
    }

    pub(crate) fn attachment(&self) -> AttachmentBinding<'_> {
        self.root.spec.binding(&self.root.image, &self.root.view)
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
    // None is an admitted zero-extent result, not a successfully created image.
    target: Option<Arc<VisibilityAttachment>>,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

pub(crate) fn acquire(image: usize) -> Result<Option<Arc<VisibilityAttachment>>> {
    let state = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("visibility owner lock poisoned"))?;
    Ok(state
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.target.clone()))
}

unsafe fn guest_cell(image: usize) -> Result<usize> {
    ensure!(image != 0, "missing visibility PE mapping");
    let cell = image
        .checked_add(CELL_RVA)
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
        if caller.checked_sub(image) != Some(CALLER_RVA) {
            return Ok(STOCK);
        }
        let guest = unsafe { guest_cell(image)? };
        {
            let state = OWNER
                .lock()
                .map_err(|_| anyhow::anyhow!("visibility owner lock poisoned"))?;
            ensure!(state.is_none(), "duplicate or mixed visibility ownership");
        }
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
        let (target, status) = if extent.width == 0 || extent.height == 0 {
            (None, EMPTY)
        } else {
            match VisibilityAttachment::create(extent) {
                Ok(target) => (Some(target), NATIVE),
                Err(error) => {
                    eprintln!(
                        "SkylineVice row 189 visibility attachment allocation failed: {error:#}"
                    );
                    return Ok(ALLOCATION_FAILURE);
                }
            }
        };
        let mut state = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("visibility owner lock poisoned"))?;
        ensure!(
            state.is_none() && unsafe { guest_cell(image)? } == 0,
            "visibility ownership changed during prepare"
        );
        *state = Some(Owner { image, target });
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
        ensure!(
            !state.as_ref().is_some_and(|owner| owner.image == image),
            "visibility consumer {site:#x} requires native lowering"
        );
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
        drop(state.take());
        Ok(NATIVE)
    })
    .unwrap_or(REJECT)
}
