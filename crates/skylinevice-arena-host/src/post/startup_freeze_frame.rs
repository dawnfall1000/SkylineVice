//! FreezeFrame's mounted CPU state and capture attachment, before draw lowering.

use sv_vkcore::vk_targets::StartupClear;
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment};
use sv_vkcore::vk_device::with_startup_device;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};
use sv_effects::startup_effect_semantics::SemanticId;
use sv_vkcore::startup_vk_map_state_keys::MapColorKey;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const ELF_TO_PE: usize = 0x10000;
const RECEIVER: usize = 0x0c31_d4a8 + ELF_TO_PE;
const FORMAT_LANE: usize = 0x0e7b_bbb4 + ELF_TO_PE;
const LEGACY_EFFECT: usize = 0x118;
const CAPTURE_SLOT: usize = 0x128;
const EFFECT: &str = "FreezeFrame";
const TECHNIQUES: [u32; 2] = [0x5829_a145, 0xd8e0_3d79];

#[derive(Clone, Copy)]
struct Recipe {
    _pass: usize,
    _color: MapColorKey,
    _raster_default: usize,
    _depth_default: usize,
    _primitive: u8,
    _format: u8,
}

struct Recipes {
    _variants: [[Recipe; 2]; 2],
    _selected_lane: usize,
}

struct FreezeFrame {
    image: usize,
    receiver: usize,
    generation: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    selectors: [u8; 2],
    semantics: [u16; 2],
    capture: Option<Arc<OwnedAttachment>>,
    recipes: Option<Recipes>,
}

static FREEZE_FRAME: Mutex<Option<FreezeFrame>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_freeze_frame_native: AtomicU8 = AtomicU8::new(0);

fn owner_matches(owner: &FreezeFrame, image: *const u8, receiver: *const u8) -> Result<()> {
    ensure!(
        owner.image == image.addr() && owner.receiver == receiver.addr(),
        "FreezeFrame owner changed"
    );
    Ok(())
}

unsafe fn verify_receiver(image: *const u8, receiver: *const u8) -> Result<()> {
    ensure!(
        !image.is_null() && !receiver.is_null(),
        "missing FreezeFrame owner"
    );
    let registered = unsafe { image.add(RECEIVER).cast::<usize>().read_unaligned() };
    if registered != receiver.addr() {
        sv_core::startup_guard_log::observe_once("FreezeFrame receiver", registered as u64, || {
            format!("FreezeFrame global holds {registered:#x}, the declaration runs on {receiver:p}; continuing on the live receiver")
        });
    }
    Ok(())
}

unsafe fn lane(image: *const u8) -> usize {
    usize::from(unsafe { image.add(FORMAT_LANE).read() } != 0)
}

fn color(overlay: bool) -> MapColorKey {
    let mut key = [0; 68];
    for slot in key[4..].chunks_exact_mut(8) {
        slot.copy_from_slice(&[0, 2, 1, 1, 2, 1, 1, 15]);
    }
    if overlay {
        // ELF 08544124..138 publishes this blend under E7691C8.
        key[4..12].copy_from_slice(&[1, 5, 6, 1, 5, 1, 6, 15]);
    }
    MapColorKey::from_engine_bytes(key)
}

impl FreezeFrame {
    fn prepare(image: usize, receiver: usize, generation: Arc<FullEffectCatalog>) -> Result<Self> {
        let readiness = generation.prepare_effect(EFFECT)?;
        let effect = readiness
            .effect(EFFECT)
            .context("missing mounted FreezeFrame effect")?;
        ensure!(
            std::ptr::eq(readiness.catalog(), generation.effect_catalogs()[1]),
            "FreezeFrame did not come from the full effect generation"
        );
        let bytes = readiness.catalog().bytes();
        let selectors = TECHNIQUES.map(|hash| {
            effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                .map_or(0xff, |row| row.ordinal as u8)
        });
        let semantics = [(0, 0xca91_60ac), (3, 0x9d51_b18c)].map(|(class, hash)| {
            generation
                .semantics()
                .lookup(class, hash)
                .map_or(0, SemanticId::value)
        });
        eprintln!(
            "SkylineVice retained FreezeFrame effect {}, selectors {selectors:02x?}, semantics {semantics:04x?}",
            effect.ordinal
        );
        Ok(Self {
            image,
            receiver,
            generation,
            readiness,
            selectors,
            semantics,
            capture: None,
            recipes: None,
        })
    }

    fn prepare_recipes(&self, selected_lane: usize) -> Result<Recipes> {
        let effect = self
            .readiness
            .effect(EFFECT)
            .context("missing retained FreezeFrame effect")?;
        let mut variants = Vec::with_capacity(2);
        for (index, formats) in [[0x57, 0x1a], [0x18, 0x1a]].into_iter().enumerate() {
            let pass = effect
                .pass(usize::from(self.selectors[index]), 0)
                .context("missing selected FreezeFrame pass")?;
            ensure!(
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ),
                "selected FreezeFrame pass is not graphics"
            );
            variants.push(formats.map(|format| Recipe {
                _pass: pass.ordinal,
                _color: color(index != 0),
                _raster_default: 1,
                _depth_default: 6,
                _primitive: 4,
                _format: format,
            }));
        }
        Ok(Recipes {
            _variants: variants
                .try_into()
                .map_err(|_| anyhow::anyhow!("invalid FreezeFrame recipe count"))?,
            _selected_lane: selected_lane,
        })
    }
}

/// 0 replays the required stock lookup, 1 resumes at ELF 02522CF6,
/// and 2 diagnoses invalid input. The stock scope decrement remains live.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_freeze_frame(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("FreezeFrame effect", || {
        unsafe { verify_receiver(image, receiver)? };
        let mut active = FREEZE_FRAME
            .lock()
            .ok()
            .context("FreezeFrame lock poisoned")?;
        if unsafe { receiver.add(LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("FreezeFrame legacy beside native", 0, || {
                    "FreezeFrame receiver has a legacy effect while a native owner exists; stock lookup runs".into()
                });
            }
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("FreezeFrame unmounted beside native", 0, || {
                    "full FXDB no longer lists FreezeFrame; stock lookup runs".into()
                });
            }
            return Ok(0);
        }
        if active.as_ref().is_some_and(|owner| {
            owner_matches(owner, image, receiver).is_err() || !Arc::ptr_eq(&owner.generation, &generation)
        }) {
            // A new receiver or catalog generation: a held capture lives on in its recordings' leases.
            sv_core::startup_guard_log::observe_once("FreezeFrame owner generation", receiver.addr() as u64, || {
                format!("FreezeFrame declared on {receiver:p} under a new owner or generation; native owner rebuilt")
            });
            *active = None;
        }
        if active.is_none() {
            *active = Some(FreezeFrame::prepare(
                image.addr(),
                receiver.addr(),
                generation,
            )?);
        }
        skylinevice_startup_freeze_frame_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Publish the stock scalar fields after its original scope decrement.
/// 0 replays the legacy load, 1 resumes at ELF 02522D91, and 2 guards.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_freeze_frame_declarations(
    image: *const u8,
    receiver: *mut u8,
) -> u32 {
    effect_bridge_result("FreezeFrame declarations", || {
        let active = FREEZE_FRAME
            .lock()
            .ok()
            .context("FreezeFrame lock poisoned")?;
        let Some(owner) = &*active else { return Ok(0) };
        owner_matches(owner, image, receiver)?;
        for (index, selector) in owner.selectors.into_iter().enumerate() {
            unsafe { receiver.add(0x120 + index).write(selector) };
        }
        for (index, semantic) in owner.semantics.into_iter().enumerate() {
            unsafe {
                receiver
                    .add(0x122 + index * 2)
                    .cast::<u16>()
                    .write_unaligned(semantic);
            }
        }
        Ok(1)
    })
    .unwrap_or(2)
}

fn attachment_token(attachment: &Arc<OwnedAttachment>) -> usize {
    Arc::as_ptr(attachment).addr()
}

/// The two checked allocation sites provide dimensions before console
/// descriptor lowering. MAX replays stock, MAX-1 guards, zero is the
/// original allocation failure, and a native token has matched ownership.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_allocate_freeze_frame(
    image: *const u8,
    receiver: *const u8,
    width: u32,
    height: u32,
) -> usize {
    effect_bridge_result("FreezeFrame attachment", || {
        let mut active = FREEZE_FRAME
            .lock()
            .ok()
            .context("FreezeFrame lock poisoned")?;
        let Some(owner) = &mut *active else {
            return Ok(usize::MAX);
        };
        owner_matches(owner, image, receiver)?;
        ensure!(
            owner.capture.is_none()
                && unsafe { receiver.add(CAPTURE_SLOT).cast::<usize>().read_unaligned() } == 0,
            "FreezeFrame replacement requires retirement"
        );
        let extent = vk::Extent2D {
            width: u32::from(width as u16),
            height: u32::from(height as u16),
        };
        if extent.width == 0 || extent.height == 0 {
            return Ok(0);
        }
        let format = if unsafe { lane(image) } == 0 {
            vk::Format::B8G8R8A8_UNORM
        } else {
            vk::Format::B10G11R11_UFLOAT_PACK32
        };
        let spec = AttachmentSpec {
            extent,
            format,
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        match with_startup_device(|instance, physical, device| unsafe {
            OwnedAttachment::create(instance, physical, device, spec)
        }) {
            Ok(attachment) => {
                let attachment = Arc::new(attachment);
                let token = attachment_token(&attachment);
                owner.capture = Some(attachment);
                Ok(token)
            }
            Err(error) => {
                eprintln!("SkylineVice FreezeFrame attachment allocation failed: {error:#}");
                Ok(0)
            }
        }
    })
    .unwrap_or(usize::MAX - 1)
}

/// Retain the two original recipe families and both format variants.
/// 0 replays legacy startup, 1 enters its canary check at ELF 02522EA1,
/// and 2 diagnoses an invalid selected pass.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_freeze_frame_recipes(
    image: *const u8,
    receiver: *mut u8,
) -> u32 {
    effect_bridge_result("FreezeFrame recipes", || {
        let mut active = FREEZE_FRAME
            .lock()
            .ok()
            .context("FreezeFrame lock poisoned")?;
        let Some(owner) = &mut *active else {
            return Ok(0);
        };
        owner_matches(owner, image, receiver)?;
        let selected = unsafe { lane(image) };
        owner.recipes = Some(owner.prepare_recipes(selected)?);
        // Only native draw consumers may resolve retained recipe identities.
        unsafe {
            receiver.add(0x130).cast::<usize>().write_unaligned(0);
            receiver.add(0x138).cast::<usize>().write_unaligned(0);
        }
        eprintln!(
            "SkylineVice retained FreezeFrame capture and overlay recipes, format lane {selected}"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// Match the actual title token, then release the capture target on its
/// original release path. 0 replays the legacy call, 1 skips that call,
/// and 2 guards. The caller still clears the title slot and captured flag.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_release_freeze_frame(
    image: *const u8,
    receiver: *const u8,
    token: usize,
) -> u32 {
    effect_bridge_result("FreezeFrame attachment release", || {
        let mut active = FREEZE_FRAME
            .lock()
            .ok()
            .context("FreezeFrame lock poisoned")?;
        let Some(owner) = &mut *active else {
            return Ok(0);
        };
        owner_matches(owner, image, receiver)?;
        let attachment = owner
            .capture
            .as_ref()
            .context("missing FreezeFrame capture allocation")?;
        ensure!(
            token == attachment_token(attachment),
            "FreezeFrame capture token changed"
        );
        let retired = owner.capture.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Run immediately before the stock receiver free, including allocation
/// failure where the attachment release was never needed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_freeze_frame_owner(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("FreezeFrame owner retirement", || {
        let mut active = FREEZE_FRAME
            .lock()
            .ok()
            .context("FreezeFrame lock poisoned")?;
        let Some(owner) = &*active else { return Ok(0) };
        owner_matches(owner, image, receiver)?;
        if owner.capture.is_some() {
            // The receiver is freed without the release edge; recordings keep their own leases.
            sv_core::startup_guard_log::observe_once("FreezeFrame retired with capture", 0, || {
                "FreezeFrame receiver freed while its native capture was not released; capture dropped".into()
            });
        }
        *active = None;
        skylinevice_startup_freeze_frame_native.store(0, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
