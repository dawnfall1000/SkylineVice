//! Native image ownership for four global roots selected by ELF 03868C30.

use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use sv_core::startup_guard_log::effect_bridge;
use sv_frame::startup_scene_registry::scene_extent;
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::startup_targets::SceneAttachment;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

static FULL_SIZE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor1"));
static SMALL_BGRA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor2"));
static SMALL_RGBA_FIRST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailHeatHazeStandaloneSecondPmtTarget"));
static SMALL_RGBA_SECOND: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayAttachmentsNestedDisplayAttachmentsAnchor4"));
// PE RVAs (ELF VA + 0x10000).
static FULL_SIZE_SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayFullSizeSlot") + 0x10000);
static SMALL_RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplaySmallReceiver") + 0x10000);
static COLOR_MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayColorMode") + 0x10000);
static TRANSIENT_MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererMode") + 0x10000);

struct Factory {
    receiver: usize,
    slot: usize,
    passes: Option<(u16, u16)>,
}

fn factory(site: u32) -> Result<Factory> {
    let site = site as usize;
    let (receiver, slot, passes) = if site == *FULL_SIZE {
        (*FULL_SIZE_SLOT, *FULL_SIZE_SLOT, Some((0xa3, 0xb9)))
    } else if site == *SMALL_BGRA {
        (*SMALL_RECEIVER, *SMALL_RECEIVER + 0x348, Some((0x89, 0x99)))
    } else if site == *SMALL_RGBA_FIRST {
        (*SMALL_RECEIVER, *SMALL_RECEIVER + 0x350, None)
    } else if site == *SMALL_RGBA_SECOND {
        (*SMALL_RECEIVER, *SMALL_RECEIVER + 0x358, None)
    } else {
        anyhow::bail!("unknown nested display factory ELF {site:08x}")
    };
    Ok(Factory {
        receiver,
        slot,
        passes,
    })
}

struct Publication {
    wrapper: usize,
    backing: Option<usize>,
    engine_format: u8,
    attachment: Arc<SceneAttachment>,
}

static ROOTS: Mutex<BTreeMap<(usize, usize), Publication>> = Mutex::new(BTreeMap::new());

unsafe fn read<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

/// # Safety
/// The byte-checked hook supplies the image base, factory ELF address, RBX
/// receiver and RSI prior wrapper immediately before the original CALL.
/// Temporary banks and content-preserving replacements remain guarded.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_nested_display_create(
    image: *const u8,
    site: u32,
    receiver: usize,
    prior: usize,
) -> bool {
    effect_bridge("nested display create", || {
        let factory = factory(site)?;
        ensure!(
            !image.is_null() && receiver == image.addr() + factory.receiver,
            "unverified temporary bank receiver at ELF {site:08x}"
        );
        ensure!(
            factory.passes.is_some() && unsafe { read::<u8>(image, *TRANSIENT_MODE) } == 0,
            "nested display interval requires mode-zero stock metadata"
        );
        let roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
        ensure!(
            unsafe { read::<usize>(image, factory.slot) } == prior
                && prior == 0
                && !roots.contains_key(&(image.addr(), factory.slot)),
            "replacement at ELF {site:08x} requires a contents-preservation contract"
        );
        Ok(())
    })
}

/// # Safety
/// Runs after the matched stock store, with the original 14-byte descriptor
/// and 16-byte clear still readable. The stock wrapper is an identity only.
/// A null stock result remains null and creates no native resource.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_nested_display_attachment(
    image: *const u8,
    site: u32,
    receiver: usize,
    wrapper: *const u8,
    description: *const [u8; 14],
    clear: *const [u32; 4],
) -> bool {
    effect_bridge("nested display attachment", || {
        let factory = factory(site)?;
        let (first, last) = factory
            .passes
            .context("expected a registered nested display root")?;
        ensure!(
            !image.is_null()
                && receiver == image.addr() + factory.receiver
                && unsafe { read::<usize>(image, factory.slot) } == wrapper.addr(),
            "stock nested display store differs at ELF {site:08x}"
        );
        if wrapper.is_null() {
            return Ok(());
        }
        ensure!(
            !description.is_null() && !clear.is_null(),
            "missing factory inputs"
        );
        let fields = unsafe { description.read_unaligned() };
        let engine_format = match site {
            site if site == *FULL_SIZE as u32 => match unsafe { read::<u8>(image, *COLOR_MODE) } {
                0 => 0x18,
                1 => 0x1a,
                mode => anyhow::bail!("unsupported nested display color selector {mode}"),
            },
            site if site == *SMALL_BGRA as u32 => 0x57,
            _ => unreachable!(),
        };
        ensure!(
            fields[4..] == [1, 0, 1, engine_format, 0xff, 0, 1, 0, 0, 0]
                && unsafe { clear.read_unaligned() } == [0; 4],
            "unexpected nested display shape or clear at ELF {site:08x}"
        );
        let extent = scene_extent(&fields);
        ensure!(
            extent.width != 0 && extent.height != 0,
            "empty nested display attachment"
        );
        let format = match engine_format {
            0x18 => vk::Format::A2B10G10R10_UNORM_PACK32,
            0x1a => vk::Format::B10G11R11_UFLOAT_PACK32,
            0x57 => vk::Format::B8G8R8A8_UNORM,
            _ => unreachable!(),
        };
        let key = (image.addr(), factory.slot);
        let attachment = with_startup_device(|instance, physical, device| unsafe {
            SceneAttachment::create_nested_display_color(instance, physical, device, extent, format)
        })
        .map(Arc::new)?;
        let mut roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
        ensure!(
            !roots.contains_key(&key),
            "nested display attachment already published"
        );
        let backing = unsafe { read::<*const u8>(wrapper, 8) };
        ensure!(
            !backing.is_null() && unsafe { read::<usize>(backing, 0x18) } == 0,
            "nested display stock backing already has physical storage"
        );
        let link = unsafe { read::<usize>(backing, 0x30) };
        let node = link
            .checked_sub(0x18)
            .filter(|_| link & 7 == 0)
            .context("missing nested display planner node")? as *const u8;
        ensure!(
            unsafe { read::<usize>(node, 0x10) } == backing.addr()
                && unsafe { read::<u32>(node, 0x20) } == u32::from(first)
                && unsafe { read::<u32>(node, 0x24) } == u32::from(last),
            "nested display planner interval changed"
        );
        let binding = attachment.binding();
        let views = TransientViews {
            sampled: Some(*binding.view),
            storage: None,
            attachment: Some(*binding.view),
        };
        unsafe {
            publish_transient_texture(
                image,
                backing.addr(),
                first,
                last,
                *binding.image,
                views,
                attachment.clone(),
            )
        }?;
        roots.insert(
            key,
            Publication {
                wrapper: wrapper.addr(),
                backing: Some(backing.addr()),
                engine_format: fields[7],
                attachment,
            },
        );
        Ok(())
    })
}

/// # Safety
/// The byte-checked hook supplies the logical inputs of the two zero-interval
/// factories. The original slot store receives null for this native sidecar.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_nested_display_standalone(
    image: *const u8,
    site: u32,
    receiver: usize,
    prior: usize,
    description: *const [u8; 14],
    clear: *const [u32; 4],
) -> bool {
    effect_bridge("nested display standalone create", || {
        let factory = factory(site)?;
        ensure!(
            factory.passes.is_none()
                && !image.is_null()
                && receiver == image.addr() + factory.receiver
                && prior == 0
                && unsafe { read::<usize>(image, factory.slot) } == prior
                && unsafe { read::<u8>(image, *TRANSIENT_MODE) } == 0,
            "unexpected standalone display bank or prior wrapper"
        );
        ensure!(
            !description.is_null() && !clear.is_null(),
            "missing standalone inputs"
        );
        let fields = unsafe { description.read_unaligned() };
        ensure!(
            fields[4..] == [1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 0]
                && unsafe { clear.read_unaligned() } == [0; 4],
            "unexpected standalone nested display shape or clear"
        );
        let extent = scene_extent(&fields);
        let key = (image.addr(), factory.slot);
        if extent.width == 0 || extent.height == 0 {
            let roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
            ensure!(
                !roots.contains_key(&key),
                "standalone display root requires retirement"
            );
            return Ok(());
        }
        let attachment = with_startup_device(|instance, physical, device| unsafe {
            SceneAttachment::create_nested_display_color(
                instance,
                physical,
                device,
                extent,
                vk::Format::R8G8B8A8_UNORM,
            )
        });
        let mut roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
        ensure!(
            !roots.contains_key(&key),
            "standalone display root requires retirement"
        );
        match attachment {
            Ok(attachment) => {
                roots.insert(
                    key,
                    Publication {
                        wrapper: 0,
                        backing: None,
                        engine_format: fields[7],
                        attachment: Arc::new(attachment),
                    },
                );
            }
            Err(error) => eprintln!(
                "SkylineVice standalone display ELF {site:08x} retained null allocation: {error:#}"
            ),
        }
        Ok(())
    })
}

/// # Safety
/// Calls immediately before the stock release with the live RDI wrapper.
/// Planner removal drops its lookup only. Frame leases retain GPU ownership.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_nested_display_attachment(
    image: *const u8,
    site: u32,
    wrapper: usize,
) -> bool {
    effect_bridge("nested display retire", || {
        let factory = factory(site)?;
        ensure!(
            !image.is_null() && unsafe { read::<usize>(image, factory.slot) } == wrapper,
            "nested display retirement does not match stock slot"
        );
        let key = (image.addr(), factory.slot);
        let mut roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
        if let Some(publication) = roots.get(&key) {
            ensure!(
                publication.wrapper == wrapper,
                "nested display retirement changed owner"
            );
            if let Some(backing) = publication.backing {
                retire_transient_texture(image, backing)?;
            }
            let retired = roots.remove(&key);
            drop(roots);
            drop(retired);
        }
        Ok(())
    })
}

/// Read the retained descriptor format for a native root whose stock slot is null.
pub(crate) fn standalone_engine_format(image: *const u8, slot: usize) -> Result<Option<u8>> {
    let roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
    Ok(roots
        .get(&(image.addr(), slot))
        .filter(|root| root.wrapper == 0)
        .map(|root| root.engine_format))
}

/// Resolve the two non-planner roots at a lowered consumer. Keep the returned
/// lease through its frame fence and record actual access synchronization.
pub(crate) fn acquire_nontransient(
    image: *const u8,
    site: u32,
    wrapper: usize,
) -> Result<Arc<SceneAttachment>> {
    let factory = factory(site)?;
    ensure!(
        factory.passes.is_none(),
        "use planner lookup for interval resources"
    );
    let roots = ROOTS.lock().ok().context("nested display owner poisoned")?;
    let publication = roots
        .get(&(image.addr(), factory.slot))
        .context("missing nested display root")?;
    ensure!(
        publication.wrapper == wrapper,
        "nested display lookup changed owner"
    );
    Ok(Arc::clone(&publication.attachment))
}
