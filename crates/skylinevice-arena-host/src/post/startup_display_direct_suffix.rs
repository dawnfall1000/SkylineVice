//! Native leases for the five remaining direct display roots of 03FCFED0.
use sv_vkcore::vk_targets::StartupClear;
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_device::with_startup_device;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static MAIN_COLOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal16")
    });
static DEPTH: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal10")
});
static DEPTH_SAMPLED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal8")
    });
static DEPTH_ATTACHMENT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal12")
    });
static MAIN_SAMPLED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal4")
    });
static REDUCED_COLOR_0: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal18")
    });
static REDUCED_COLOR_1: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal28")
    });
static REDUCED_MASK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectSuffixRow179DisplayDirectSuffixGlobal24")
    });
// Retire in the stock root release order after its first view retirement edge.
static RETIRE_ORDER: std::sync::LazyLock<[usize; 5]> = std::sync::LazyLock::new(|| {
    [
        *DEPTH,
        *MAIN_COLOR,
        *REDUCED_COLOR_0,
        *REDUCED_COLOR_1,
        *REDUCED_MASK,
    ]
});

#[derive(Clone, Copy, PartialEq, Eq)]
struct Root {
    wrapper: usize,
    backing: usize,
    id: u16,
    extent: vk::Extent2D,
    format: u8,
    options: u8,
    last_pass: u16,
}

struct NativeRoot {
    sampled: OwnedImageView,
    storage: Option<OwnedImageView>,
    image: OwnedAttachment,
}

pub(crate) struct DisplaySuffixRoot {
    stock: Root,
    native: Arc<NativeRoot>,
    sampled_alias: bool,
    depth_alias: bool,
}

impl DisplaySuffixRoot {
    pub(crate) fn stock_identity(&self) -> (usize, usize, u16, u16) {
        (self.stock.wrapper, self.stock.backing, self.stock.id, self.stock.last_pass)
    }

    pub(crate) fn attachment_spec(&self) -> AttachmentSpec {
        self.native.image.spec
    }

    pub(crate) fn native_lease(&self) -> Arc<dyn Send + Sync> {
        self.native.clone()
    }

    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.stock.extent
    }

    pub(crate) fn format(&self) -> vk::Format {
        self.native.image.spec.format
    }

    pub(crate) fn clear(&self) -> StartupClear {
        self.native.image.spec.clear
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.native.image.image
    }

    pub(crate) fn views(&self) -> TransientViews {
        TransientViews {
            sampled: Some(self.native.sampled.view),
            storage: self.native.storage.as_ref().map(|view| view.view),
            attachment: Some(self.native.image.view),
        }
    }

    pub(crate) fn sampled_alias(&self) -> Option<vk::ImageView> {
        self.sampled_alias.then_some(self.native.sampled.view)
    }

    pub(crate) fn depth_alias(&self) -> Option<vk::ImageView> {
        self.depth_alias.then_some(self.native.image.view)
    }
}

type Key = (usize, usize);
static ROOTS: Mutex<BTreeMap<Key, Arc<DisplaySuffixRoot>>> = Mutex::new(BTreeMap::new());

fn roots() -> Result<std::sync::MutexGuard<'static, BTreeMap<Key, Arc<DisplaySuffixRoot>>>> {
    ROOTS
        .lock()
        .map_err(|_| anyhow::anyhow!("display suffix owner lock poisoned"))
}

/// The frame recorder retains the returned Arc through submission completion.
pub(crate) fn display_suffix_root(
    image: *const u8,
    slot: usize,
) -> Result<Option<Arc<DisplaySuffixRoot>>> {
    Ok(roots()?.get(&(image.addr(), slot)).cloned())
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

unsafe fn global<T: Copy>(base: usize, elf: usize) -> T {
    unsafe { read(base, elf + PE_SHIFT) }
}

unsafe fn view_matches(base: usize, slot: usize, backing: usize) -> Result<bool> {
    let view = unsafe { global::<usize>(base, slot) };
    ensure!(
        view == 0 || (backing != 0 && unsafe { read::<usize>(view, 8) } == backing),
        "display suffix view {slot:#x} belongs to a different backing"
    );
    Ok(view != 0)
}

#[derive(Clone, Copy)]
struct Recipe {
    slot: usize,
    extent: vk::Extent2D,
    format: u8,
    options: u8,
    last_pass: u16,
}

const FIRST_PASS: u16 = 0xa5;

unsafe fn inspect(base: usize, recipe: Recipe) -> Result<Option<Root>> {
    let wrapper = unsafe { global::<usize>(base, recipe.slot) };
    if wrapper == 0 {
        // Preserve the stock factory's nullable outcome, including a zero extent.
        return Ok(None);
    }
    let backing = unsafe { read::<usize>(wrapper, 8) };
    ensure!(
        backing != 0 && unsafe { read::<u16>(backing, 0x10) } == 0x0981,
        "display suffix slot {:#x} is not a deferred texture",
        recipe.slot
    );
    let id = unsafe { read::<u16>(backing, 0x12) };
    let node = unsafe { read::<usize>(backing, 0x30) }
        .checked_sub(0x18)
        .context("missing display suffix planner node")?;
    ensure!(
        node & 7 == 0
            && id != 0
            && unsafe { read::<usize>(node, 0x10) } == backing
            && unsafe { read::<u32>(node, 0x20) } == u32::from(FIRST_PASS)
            && unsafe { read::<u32>(node, 0x24) } == u32::from(recipe.last_pass),
        "display suffix slot {:#x} has unexpected ID or passes ({id:#x})",
        recipe.slot
    );
    let mut expected = [0; 14];
    let width = u16::try_from(recipe.extent.width)?;
    let height = u16::try_from(recipe.extent.height)?;
    expected[..2].copy_from_slice(&width.to_le_bytes());
    expected[2..4].copy_from_slice(&height.to_le_bytes());
    expected[4..].copy_from_slice(&[1, 0, 1, recipe.format, 0xff, 0, 1, 0, 0, recipe.options]);
    let descriptor = unsafe { read::<[u8; 14]>(backing, 0x38) };
    ensure!(
        width != 0
            && height != 0
            && descriptor[..8] == expected[..8]
            && descriptor[9..] == expected[9..]
            && unsafe { read::<u8>(wrapper, 0x13) } == recipe.format,
        "display suffix slot {:#x} descriptor {descriptor:02x?} expected {expected:02x?}",
        recipe.slot
    );
    Ok(Some(Root {
        wrapper,
        backing,
        id,
        extent: recipe.extent,
        format: recipe.format,
        options: recipe.options,
        last_pass: recipe.last_pass,
    }))
}

fn allocate(stock: Root) -> Result<Arc<NativeRoot>> {
    with_startup_device(|instance, physical, device| {
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let depth = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let storage = vk::ImageUsageFlags::STORAGE;
        let (format, aspect, attachment, writable, clear) = match stock.format {
            0x18 => (
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ImageAspectFlags::COLOR,
                color,
                stock.options == 0x10,
                StartupClear::Color([0.0; 4]),
            ),
            0x1a => (
                vk::Format::B10G11R11_UFLOAT_PACK32,
                vk::ImageAspectFlags::COLOR,
                color,
                stock.options == 0x10,
                StartupClear::Color([0.0; 4]),
            ),
            // This engine depth target also exposes a whole-depth sampled alias
            // when the two stock extents differ.
            0x28 => (
                vk::Format::D32_SFLOAT,
                vk::ImageAspectFlags::DEPTH,
                depth,
                false,
                StartupClear::Depth(0.0),
            ),
            0x3d => (
                vk::Format::R8_UNORM,
                vk::ImageAspectFlags::COLOR,
                color,
                false,
                StartupClear::Color([0.0; 4]),
            ),
            _ => anyhow::bail!("unsupported display suffix format {:#x}", stock.format),
        };
        let spec = AttachmentSpec {
            extent: stock.extent,
            format,
            usage: attachment
                | sampled
                | if writable {
                    storage
                } else {
                    vk::ImageUsageFlags::empty()
                },
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .level_count(1)
                .layer_count(1),
            clear,
        };
        // The stock factories carry a clear value and a null upload source. The
        // actual writer consumes the clear metadata if its load operation does.
        let image = unsafe {
            OwnedAttachment::create_with_view_usage(instance, physical, device, spec, attachment)
        }?;
        let sampled = unsafe { OwnedImageView::create(&image, sampled) }?;
        let storage = if writable {
            Some(unsafe { OwnedImageView::create(&image, storage) }?)
        } else {
            None
        };
        Ok(Arc::new(NativeRoot {
            sampled,
            storage,
            image,
        }))
    })
}

#[repr(C)]
pub struct SuffixExtents {
    reduced_width: u32,
    reduced_height: u32,
    // Intervening factory-frame fields are unrelated to the suffix.
    _between: [u8; 24],
    height: u64,
    width: u64,
}

/// The opcode-checked cut runs after the final suffix store with the stock
/// CPU registrations live. The later output factory still runs in stock order.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_display_direct_suffix(
    image: *const u8,
    caller: usize,
    extents: *const SuffixExtents,
) -> u32 {
    effect_bridge_result("publish direct display suffix", || {
        let base = image.addr();
        ensure!(base != 0 && !extents.is_null(), "missing direct display suffix inputs");
        if !caller.checked_sub(base).is_some_and(|rva| [
            (sv_core::sym!("DisplayDirectSuffixDisplayDirectSuffixCallerReturn03FCFE9B") + 0x10000),
            (sv_core::sym!("DisplayDirectSuffixDisplayDirectSuffixCallerReturn064B0B6D") + 0x10000),
        ]
        .contains(&rva))
        {
            let rva = caller.wrapping_sub(base);
            sv_core::startup_guard_log::observe_once("direct display suffix caller", rva as u64, || {
                format!("direct display suffix reached from caller RVA {rva:#x}; admitted")
            });
        }
        let extents = unsafe { extents.read_unaligned() };
        let full = vk::Extent2D {
            width: extents.width as u16 as u32,
            height: extents.height as u16 as u32,
        };
        let reduced = vk::Extent2D {
            width: extents.reduced_width as u16 as u32,
            height: extents.reduced_height as u16 as u32,
        };
        let mode = unsafe { global::<u8>(base, sv_core::sym!("BlurRecipesFormatLane0E7BBBB4")) };
        if mode > 1 {
            // The packed format follows the stock 0x18 | mode << 1; inspect() still checks each backing.
            sv_core::startup_guard_log::observe_once("display suffix color mode", u64::from(mode), || {
                format!("display suffix color mode {mode:#x}; admitted")
            });
        }
        let packed = 0x18 | (mode << 1);
        let equal = unsafe {
            global::<[u32; 2]>(
                base,
                sv_core::sym!(
                    "TransientTransitionSkylinevicePublishSceneTransientHalfPairImageOperand1"
                ),
            ) == global::<[u32; 2]>(
                base,
                sv_core::sym!("DisplayDirectSuffixDisplayDimensions0D6FF360"),
            )
        };
        let recipes = [
            Recipe {
                slot: *MAIN_COLOR,
                extent: full,
                format: packed,
                options: 0x10,
                last_pass: 0xaf,
            },
            Recipe {
                slot: *DEPTH,
                extent: full,
                format: 0x28,
                options: if equal { 0 } else { 0x10 },
                last_pass: 0xae,
            },
            Recipe {
                slot: *REDUCED_COLOR_0,
                extent: reduced,
                format: packed,
                options: 0,
                last_pass: 0xa6,
            },
            Recipe {
                slot: *REDUCED_COLOR_1,
                extent: reduced,
                format: packed,
                options: 0,
                last_pass: 0xa6,
            },
            Recipe {
                slot: *REDUCED_MASK,
                extent: reduced,
                format: 0x3d,
                options: 0,
                last_pass: 0xa6,
            },
        ];
        let mut roots = roots()?;
        let mut staged = Vec::with_capacity(recipes.len());
        let mut ids = BTreeSet::new();
        for recipe in recipes {
            let stock = unsafe { inspect(base, recipe) }?;
            let backing = stock.map_or(0, |root| root.backing);
            let (sampled_alias, depth_alias) = match recipe.slot {
                value if value == *MAIN_COLOR => (
                    unsafe { view_matches(base, *MAIN_SAMPLED, backing) }?,
                    false,
                ),
                value if value == *DEPTH => (
                    unsafe { view_matches(base, *DEPTH_SAMPLED, backing) }?,
                    unsafe { view_matches(base, *DEPTH_ATTACHMENT, backing) }?,
                ),
                _ => (false, false),
            };
            if recipe.slot == *DEPTH && equal && sampled_alias {
                sv_core::startup_guard_log::observe_once("display suffix depth sampled alias", 0, || {
                    "equal display extents with a published depth sampled alias; native alias kept".into()
                });
            }
            let previous = roots.get(&(base, recipe.slot));
            let next = if let Some(stock) = stock {
                ensure!(
                    ids.insert(stock.id),
                    "display suffix repeated planner ID {:#x}",
                    stock.id
                );
                if let Some(old) = previous.filter(|old| old.stock == stock) {
                    if old.sampled_alias == sampled_alias && old.depth_alias == depth_alias {
                        continue;
                    }
                    Some(Arc::new(DisplaySuffixRoot {
                        stock,
                        native: old.native.clone(),
                        sampled_alias,
                        depth_alias,
                    }))
                } else {
                    let native = allocate(stock)
                        .with_context(|| format!("realize suffix root {:#x}", recipe.slot))?;
                    Some(Arc::new(DisplaySuffixRoot {
                        stock,
                        native,
                        sampled_alias,
                        depth_alias,
                    }))
                }
            } else {
                None
            };
            staged.push((recipe.slot, next));
        }

        for (slot, next) in &staged {
            let key = (base, *slot);
            if let Some(old) = roots.get(&key) {
                if next
                    .as_ref()
                    .is_some_and(|new| Arc::ptr_eq(&old.native, &new.native))
                {
                    continue;
                }
                retire_transient_texture(image, old.stock.backing)?;
                roots.remove(&key);
            }
        }
        for (slot, next) in staged {
            if let Some(next) = next {
                let key = (base, slot);
                if !roots.contains_key(&key) {
                    unsafe {
                        publish_transient_texture(
                            image,
                            next.stock.backing,
                            FIRST_PASS,
                            next.stock.last_pass,
                            next.image(),
                            next.views(),
                            next.native.clone(),
                        )?;
                    }
                }
                roots.insert(key, next);
            }
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_display_direct_suffix(image: *const u8) -> u32 {
    effect_bridge_result("retire direct display suffix", || {
        let mut roots = roots()?;
        for slot in RETIRE_ORDER.iter().copied() {
            let key = (image.addr(), slot);
            if let Some(root) = roots.get(&key) {
                retire_transient_texture(image, root.stock.backing)?;
                roots.remove(&key);
            }
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_display_direct_suffix(
    image: *const u8,
    slot: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("guard direct display suffix consumer", || {
        let root_slot = match slot {
            value if value == *MAIN_SAMPLED => *MAIN_COLOR,
            value if [*DEPTH_SAMPLED, *DEPTH_ATTACHMENT].contains(&value) => *DEPTH,
            _ => slot,
        };
        if let Some(root) = display_suffix_root(image, root_slot)?.filter(|root| match slot {
            value if [*MAIN_SAMPLED, *DEPTH_SAMPLED].contains(&value) => root.sampled_alias,
            value if value == *DEPTH_ATTACHMENT => root.depth_alias,
            _ => true,
        }) {
            anyhow::bail!(
                "display suffix ID {:#x} (slot {slot:#x}) needs native binding at ELF {site:#x}",
                root.stock.id
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}
