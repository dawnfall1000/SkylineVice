//! Native images selected by the stock dimension setup at ELF 03868DC0.

use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use sv_core::startup_guard_log::effect_bridge;
use sv_frame::startup_scene_registry::scene_extent;
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::startup_scene_mips::SceneMipChain;
use sv_vkcore::startup_targets::SceneAttachment;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

static CHAIN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailRow179PackedDisplayTarget"));
static LENS_TARGET: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailPackedLensDisplayTarget"));
static UINT_TARGET: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailUintDisplayDimensionTarget"));
static UINT_SAMPLED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailUintDisplaySampledAlias"));
static UINT_WRITABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailUintDisplayWritableAlias"));

static DIMENSIONS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayDimensionsDimensions") + 0x10000);
static TRANSIENT_MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererMode") + 0x10000);
static UINT_SAMPLED_SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayDimensionsUintSampledSlot") + 0x10000);
static UINT_WRITABLE_SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayDimensionsUintWritableSlot") + 0x10000);

struct Recipe {
    slot: usize,
    passes: (u16, u16),
    tail: [u8; 10],
}

fn recipe(site: u32) -> Result<Recipe> {
    let (slot, passes, format, levels, options) = match site {
        _ if site == (*CHAIN as u32) => (sv_core::sym!("NestedDisplayDimensionsChainSlot") + 0x10000, (0x94, 0x95), 0x1a, 8, 0x10),
        _ if site == (*LENS_TARGET as u32) => (sv_core::sym!("NestedDisplayDimensionsLensTargetSlot") + 0x10000, (0x94, 0xa4), 0x1a, 1, 3),
        _ if site == (*UINT_TARGET as u32) => (sv_core::sym!("NestedDisplayDimensionsUintTargetSlot") + 0x10000, (0x94, 0x95), 0x2a, 1, 0x13),
        _ => anyhow::bail!("unknown dimension factory ELF {site:08x}"),
    };
    Ok(Recipe {
        slot,
        passes,
        tail: [1, 0, 1, format, 0xff, 0, levels, 0, 0, options],
    })
}

pub(crate) enum DimensionImage {
    Mips(SceneMipChain),
    Attachment(SceneAttachment),
}

struct Root {
    wrapper: usize,
    backing: usize,
    image: Arc<DimensionImage>,
    sampled: usize,
    writable: usize,
}

static ROOTS: Mutex<BTreeMap<(usize, u32), Root>> = Mutex::new(BTreeMap::new());

unsafe fn read<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

/// # Safety
/// The hook runs at the stock CALL with the original RSI prior wrapper.
/// Accepted replacement paths must already have followed original retirement.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_nested_dimensions_create(
    image: *const u8,
    site: u32,
    prior: usize,
) -> bool {
    effect_bridge("nested display dimensions create", || {
        let recipe = recipe(site)?;
        ensure!(!image.is_null(), "missing dimension title image");
        // Record the shape; the root publication after the stock store replaces any previous root.
        let slot = unsafe { read::<usize>(image, recipe.slot) };
        let mode = unsafe { read::<u8>(image, (*TRANSIENT_MODE)) };
        let aliases = if site == (*UINT_TARGET as u32) {
            unsafe { [read::<usize>(image, (*UINT_SAMPLED_SLOT)), read::<usize>(image, (*UINT_WRITABLE_SLOT))] }
        } else {
            [0, 0]
        };
        let published = ROOTS.lock().ok().context("dimension roots poisoned")?.contains_key(&(image.addr(), site));
        if prior != 0 || slot != 0 || mode != 0 || aliases != [0, 0] || published {
            sv_core::startup_guard_log::observe_once("nested dimensions create", u64::from(site) << 8 | u64::from(mode), || {
                format!("dimension target ELF {site:08x}: prior {prior:#x}, slot {slot:#x}, mode {mode}, uint aliases {aliases:#x?}, native root {published}; admitted")
            });
        }
        Ok(())
    })
}

/// # Safety
/// Call after the original store, with the original RDX descriptor and RCX
/// clear pointers valid. All title pointers are used as CPU identity only.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_nested_dimensions_root(
    image: *const u8,
    site: u32,
    wrapper: *const u8,
    description: *const [u8; 14],
    clear: *const [u32; 4],
) -> bool {
    effect_bridge("nested display dimensions root", || {
        let recipe = recipe(site)?;
        ensure!(!image.is_null(), "missing dimension title image");
        let stored = unsafe { read::<usize>(image, recipe.slot) };
        if stored != wrapper.addr() {
            sv_core::startup_guard_log::observe_once("nested dimensions store", u64::from(site), || {
                format!("dimension ELF {site:08x}: slot holds {stored:#x}, hook wrapper {wrapper:p}; publishing the hook wrapper")
            });
        }
        if wrapper.is_null() {
            return Ok(());
        }
        ensure!(
            !description.is_null() && !clear.is_null(),
            "missing dimension inputs"
        );
        let fields = unsafe { description.read_unaligned() };
        let extent = scene_extent(&fields);
        let [width, height] = unsafe { read::<[u32; 2]>(image, (*DIMENSIONS)) };
        ensure!(
            fields[4..] == recipe.tail
                && unsafe { clear.read_unaligned() } == [0; 4]
                && extent.width == width
                && extent.height == height
                && width != 0
                && height != 0,
            "unverified dimension recipe at ELF {site:08x}: {fields:02x?} ({width}x{height})"
        );
        let backing = unsafe { read::<usize>(wrapper, 8) };
        ensure!(backing != 0, "dimension wrapper has no stock backing");
        let backing_ptr = backing as *const u8;
        let link = unsafe { read::<usize>(backing_ptr, 0x30) };
        let node = link
            .checked_sub(0x18)
            .filter(|_| link & 7 == 0)
            .context("missing dimension planner node")? as *const u8;
        let [kind, id] = unsafe { read::<[u16; 2]>(backing_ptr, 0x10) };
        let physical = unsafe { read::<usize>(backing_ptr, 0x18) };
        if physical != 0 {
            sv_core::startup_guard_log::observe_once("nested dimensions physical backing", u64::from(site), || {
                format!("dimension ELF {site:08x} backing already has storage {physical:#x}; native root published")
            });
        }
        ensure!(
            kind == 0x0981
                && id != 0
                && unsafe { read::<usize>(node, 0x10) } == backing
                && unsafe { read::<u32>(node, 0x20) } == u32::from(recipe.passes.0)
                && unsafe { read::<u32>(node, 0x24) } == u32::from(recipe.passes.1),
            "stock dimension backing does not match the mode-zero planner interval"
        );
        ensure!(
            unsafe { read::<[u8; 8]>(backing_ptr, 0x38) } == fields[..8]
                && unsafe { read::<[u8; 5]>(backing_ptr, 0x41) } == fields[9..],
            "stock dimension backing geometry, format, or view options changed"
        );
        let native = with_startup_device(|instance, physical, device| unsafe {
            Ok(match site {
                _ if site == (*CHAIN as u32) => DimensionImage::Mips(SceneMipChain::create_display_chain(
                    instance, physical, device, extent,
                )?),
                _ if site == (*LENS_TARGET as u32) => {
                    DimensionImage::Attachment(SceneAttachment::create_nested_display_color(
                        instance,
                        physical,
                        device,
                        extent,
                        vk::Format::B10G11R11_UFLOAT_PACK32,
                    )?)
                }
                _ if site == (*UINT_TARGET as u32) => {
                    DimensionImage::Attachment(SceneAttachment::create_nested_display_uint(
                        instance, physical, device, extent,
                    )?)
                }
                _ => unreachable!(),
            })
        })?;
        let root = Root {
            wrapper: wrapper.addr(),
            backing,
            image: Arc::new(native),
            sampled: 0,
            writable: 0,
        };
        let key = (image.addr(), site);
        let mut roots = ROOTS.lock().ok().context("dimension roots poisoned")?;
        if let Some(previous) = roots.remove(&key) {
            // A replacement: drop the previous planner lookup; frame leases keep its GPU image.
            sv_core::startup_guard_log::observe_once("nested dimensions replacement", u64::from(site), || {
                format!("dimension ELF {site:08x} replaced wrapper {:#x} by {wrapper:p}; previous native root retired", previous.wrapper)
            });
            if site != (*UINT_TARGET as u32) || previous.writable != 0 {
                retire_transient_texture(image, previous.backing)?;
            }
        }
        if site != (*UINT_TARGET as u32) {
            unsafe { publish(image, site, &root)? };
        }
        roots.insert(key, root);
        eprintln!(
            "SkylineVice retained nested display ELF {site:08x}, ID {id:02x}, {width}x{height}, {} mip levels",
            fields[10]
        );
        Ok(())
    })
}

unsafe fn publish(image: *const u8, site: u32, root: &Root) -> Result<()> {
    let recipe = recipe(site)?;
    let (handle, views) = match root.image.as_ref() {
        DimensionImage::Mips(chain) => (
            chain.image(),
            TransientViews {
                sampled: Some(*chain.sampled_chain()),
                storage: Some(chain.storage_mips()[0]),
                attachment: Some(chain.display_attachments()[0]),
            },
        ),
        DimensionImage::Attachment(attachment) => {
            let binding = attachment.binding();
            let view = *binding.view;
            (
                *binding.image,
                TransientViews {
                    sampled: (site == (*LENS_TARGET as u32) || root.sampled != 0).then_some(view),
                    storage: (root.writable != 0).then_some(view),
                    attachment: Some(view),
                },
            )
        }
    };
    unsafe {
        publish_transient_texture(
            image,
            root.backing,
            recipe.passes.0,
            recipe.passes.1,
            handle,
            views,
            root.image.clone(),
        )
    }
}

/// # Safety
/// Call after the original alias store with the actual alias from RAX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_nested_dimensions_alias(
    image: *const u8,
    site: u32,
    alias: *const u8,
) -> bool {
    effect_bridge("nested display dimensions alias", || {
        let slot = match site {
            _ if site == (*UINT_SAMPLED as u32) => (*UINT_SAMPLED_SLOT),
            _ if site == (*UINT_WRITABLE as u32) => (*UINT_WRITABLE_SLOT),
            _ => anyhow::bail!("unknown dimension alias ELF {site:08x}"),
        };
        ensure!(!image.is_null(), "missing dimension title image");
        let stored = unsafe { read::<usize>(image, slot) };
        if stored != alias.addr() {
            sv_core::startup_guard_log::observe_once("nested dimensions alias store", u64::from(site), || {
                format!("dimension alias ELF {site:08x}: slot holds {stored:#x}, hook alias {alias:p}; using the hook alias")
            });
        }
        let mut roots = ROOTS.lock().ok().context("dimension roots poisoned")?;
        let Some(root) = roots.get_mut(&(image.addr(), (*UINT_TARGET as u32))) else {
            if !alias.is_null() {
                // An alias of a stock-owned root: nothing native to publish.
                sv_core::startup_guard_log::observe_once("nested dimensions alias without native root", u64::from(site), || {
                    format!("dimension alias ELF {site:08x} {alias:p} has no native root; left to stock")
                });
            }
            return Ok(());
        };
        if !alias.is_null() {
            ensure!(
                unsafe { read::<usize>(alias, 8) } == root.backing,
                "dimension alias changed backing"
            );
        }
        if site == (*UINT_SAMPLED as u32) {
            if root.sampled != 0 {
                sv_core::startup_guard_log::observe_once("nested dimensions sampled alias replaced", 0, || {
                    format!("dimension sampled alias {:#x} replaced by {alias:p} before release", root.sampled)
                });
            }
            root.sampled = alias.addr();
        } else {
            if root.writable != 0 {
                // Re-publish the planner entry for the new writable alias.
                sv_core::startup_guard_log::observe_once("nested dimensions writable alias replaced", 0, || {
                    format!("dimension writable alias {:#x} replaced by {alias:p} before release", root.writable)
                });
                retire_transient_texture(image, root.backing)?;
            }
            root.writable = alias.addr();
            unsafe { publish(image, (*UINT_TARGET as u32), root)? };
        }
        Ok(())
    })
}

/// # Safety
/// Called before a checked stock destructor with its original RDI identity.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_nested_dimensions(
    image: *const u8,
    site: u32,
    wrapper: usize,
) -> bool {
    effect_bridge("nested display dimensions retire", || {
        let (owner, slot) = match site {
            _ if site == (*UINT_SAMPLED as u32) => ((*UINT_TARGET as u32), (*UINT_SAMPLED_SLOT)),
            _ if site == (*UINT_WRITABLE as u32) => ((*UINT_TARGET as u32), (*UINT_WRITABLE_SLOT)),
            _ => (site, recipe(site)?.slot),
        };
        ensure!(!image.is_null(), "missing dimension title image");
        let _ = slot;
        let key = (image.addr(), owner);
        let mut roots = ROOTS.lock().ok().context("dimension roots poisoned")?;
        let Some(root) = roots.get_mut(&key) else {
            return Ok(());
        };
        match site {
            _ if site == (*UINT_SAMPLED as u32) || site == (*UINT_WRITABLE as u32) => {
                let current = if site == (*UINT_SAMPLED as u32) { root.sampled } else { root.writable };
                if current != wrapper {
                    // Another alias is released: the native publication follows the live one.
                    sv_core::startup_guard_log::observe_once("nested dimensions release of another alias", u64::from(site), || {
                        format!("dimension alias ELF {site:08x} releases {wrapper:#x}, native alias is {current:#x}; kept")
                    });
                    return Ok(());
                }
                retire_transient_texture(image, root.backing)?;
                if site == (*UINT_SAMPLED as u32) {
                    root.sampled = 0;
                } else {
                    root.writable = 0;
                }
            }
            _ => {
                if root.wrapper != wrapper {
                    let native = root.wrapper;
                    sv_core::startup_guard_log::observe_once("nested dimensions release of another root", u64::from(site), || {
                        format!("dimension ELF {site:08x} releases {wrapper:#x}, native root belongs to {native:#x}; kept")
                    });
                    return Ok(());
                }
                if root.sampled != 0 || root.writable != 0 {
                    sv_core::startup_guard_log::observe_once("nested dimensions root released before aliases", u64::from(site), || {
                        "dimension backing released before its aliases; native root retired with them".into()
                    });
                }
                retire_transient_texture(image, root.backing)?;
                let retired = roots.remove(&key);
                drop(roots);
                drop(retired);
            }
        }
        Ok(())
    })
}

/// Use alongside the transient pass lookup. Keep the owner through the frame
/// fence and record barriers for the actual individual mips or whole chain.
pub(crate) fn acquire_display_mips(
    image: *const u8,
    wrapper: usize,
) -> Result<Arc<DimensionImage>> {
    let roots = ROOTS.lock().ok().context("dimension roots poisoned")?;
    let root = roots
        .get(&(image.addr(), (*CHAIN as u32)))
        .context("missing dimension mip root")?;
    ensure!(
        wrapper == root.wrapper,
        "dimension mip lookup changed owner"
    );
    Ok(Arc::clone(&root.image))
}
