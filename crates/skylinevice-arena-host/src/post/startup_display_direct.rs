//! Direct display images, projector bank and final output of 03FCFED0.
//! The CPU wrappers and planner nodes are genuine stock registrations. The
//! Vulkan images use the existing renderer's allocator and are keyed by the
//! backing identity; they do not alias other display banks or stock pages.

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
static COLOR_MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DisplayDirectColorMode"));
const PROJECTOR_COUNT: u32 = 5;

#[derive(Clone, Copy)]
struct Factory {
    slot: usize,
    view_slot: Option<usize>,
    first_pass: u16,
    last_pass: u16,
    format: u8,
    input_divisor: Option<u32>,
}

impl Factory {
    const fn new(slot: usize, first_pass: u16, last_pass: u16, format: u8) -> Self {
        Self {
            slot,
            view_slot: None,
            first_pass,
            last_pass,
            format,
            input_divisor: None,
        }
    }

    const fn div(mut self, divisor: u32) -> Self {
        self.input_divisor = Some(divisor);
        self
    }

    const fn view(mut self) -> Self {
        self.view_slot = Some(self.slot + 0x40);
        self
    }

    fn indexed(mut self, index: u32, views: usize) -> Self {
        let offset = index as usize * size_of::<usize>();
        self.slot += offset;
        self.view_slot = Some(views + offset);
        self
    }
}

static FACTORIES: std::sync::LazyLock<[Factory; 15]> = std::sync::LazyLock::new(|| {
    [
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell63"),
            0x93,
            0x96,
            0x1a,
        )
        .div(4),
        Factory::new(
            sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal16"),
            0x93,
            0x96,
            0x1a,
        )
        .div(8),
        Factory::new(
            sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal12"),
            0x70,
            0xaf,
            0x36,
        )
        .div(4),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell66"),
            0x93,
            0x96,
            0x36,
        )
        .div(8),
        Factory::new(
            sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal14"),
            0x94,
            0xa4,
            0x1a,
        )
        .div(2)
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell68"),
            0x94,
            0x95,
            0x1a,
        )
        .div(4)
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell69"),
            0x94,
            0xa4,
            0x1a,
        )
        .div(8)
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell70"),
            0x94,
            0x95,
            0x1a,
        )
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell71"),
            0x94,
            0x95,
            0x1a,
        )
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell72"),
            0x94,
            0x95,
            0x1a,
        )
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell73"),
            0x94,
            0x95,
            0x1a,
        )
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell74"),
            0x94,
            0x95,
            0x1a,
        )
        .view(),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell75"),
            0xa3,
            0xae,
            0x1a,
        )
        .div(1),
        Factory::new(
            sv_core::sym!("DisplayDirectFactoryCell76"),
            0x9c,
            0xa4,
            0x1a,
        )
        .div(1),
        Factory::new(
            sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal8"),
            0xb8,
            0xb9,
            0x1a,
        ),
    ]
});
static FINAL_OUTPUT: std::sync::LazyLock<[Factory; 2]> = std::sync::LazyLock::new(|| {
    [
        Factory {
            view_slot: Some(sv_core::sym!("DisplayDirectViewCell81")),
            ..Factory::new(
                sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal10"),
                0x8f,
                0xa4,
                0x0a,
            )
        },
        Factory {
            view_slot: Some(sv_core::sym!("DisplayDirectViewCell85")),
            ..Factory::new(
                sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal22"),
                0xad,
                0xb9,
                0x18,
            )
            .div(1)
        },
    ]
});

fn projector_factories(format: u8) -> Vec<(Factory, bool)> {
    let mut factories = Vec::with_capacity((4 * PROJECTOR_COUNT + 5) as usize);
    // R14 starts at zero and walks the five qword slots. The doubling
    // sequence at 03FD0D4D and TZCNT doubles the divisor on each iteration.
    // 03FD0F23 is the one family sized from the display context's extent.
    for level in 0..PROJECTOR_COUNT {
        let divisor = 2 << level;
        for (factory, view, context_extent) in [
            (
                Factory::new(
                    sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal54"),
                    0xab,
                    0xac,
                    format,
                ),
                sv_core::sym!("DisplayDirectFactoryCell100"),
                false,
            ),
            (
                Factory::new(
                    sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal33"),
                    0xad,
                    0xad,
                    format,
                ),
                sv_core::sym!("DisplayDirectFactoryCell105"),
                false,
            ),
            (
                Factory::new(
                    sv_core::sym!("DisplayDirectFactoryCell109"),
                    0xb8,
                    0xb8,
                    format,
                ),
                sv_core::sym!("DisplayDirectFactoryCell110"),
                true,
            ),
            (
                Factory::new(
                    sv_core::sym!("DisplayDirectFactoryCell114"),
                    0xab,
                    0xac,
                    0x36,
                ),
                sv_core::sym!("DisplayDirectFactoryCell115"),
                false,
            ),
        ] {
            factories.push((factory.div(divisor).indexed(level, view), context_extent));
        }
    }
    factories.extend([
        (
            Factory::new(
                sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal29"),
                0xab,
                0xae,
                format,
            )
            .div(2),
            false,
        ),
        (
            Factory::new(
                sv_core::sym!("DisplayDirectFactoryCell124"),
                0xab,
                0xae,
                format,
            )
            .div(2),
            false,
        ),
        (
            Factory::new(
                sv_core::sym!("DisplayDirectFactoryCell125"),
                0xab,
                0xac,
                format,
            )
            .div(4),
            false,
        ),
        (
            Factory::new(
                sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal27"),
                0x98,
                0xa4,
                0x23,
            )
            .div(1),
            false,
        ),
        (
            Factory::new(
                sv_core::sym!("DisplayDirectFactoryCell127"),
                0x98,
                0xa4,
                0x23,
            )
            .div(1),
            false,
        ),
    ]);
    factories
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct StockRoot {
    wrapper: usize,
    backing: usize,
    id: u16,
    extent: vk::Extent2D,
    format: u8,
    writable: bool,
    separate_view: usize,
}

impl StockRoot {
    fn same_image(self, other: Self) -> bool {
        Self {
            separate_view: other.separate_view,
            ..self
        } == other
    }
}

pub(crate) struct DisplayRoot {
    stock: StockRoot,
    native: Arc<NativeRoot>,
}

struct NativeRoot {
    sampled: OwnedImageView,
    storage: Option<OwnedImageView>,
    attachment: OwnedAttachment,
}

impl DisplayRoot {
    pub(crate) fn engine_format(&self) -> u8 {
        self.stock.format
    }
    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.stock.extent
    }
    pub(crate) fn format(&self) -> vk::Format {
        self.native.attachment.spec.format
    }
    pub(crate) fn image(&self) -> vk::Image {
        self.native.attachment.image
    }
    pub(crate) fn stock_backing(&self) -> usize {
        self.stock.backing
    }
    #[allow(dead_code)]
    pub(crate) fn full_view(&self) -> Option<vk::ImageView> {
        (self.stock.separate_view != 0).then_some(self.native.sampled.view)
    }
    pub(crate) fn views(&self) -> TransientViews {
        TransientViews {
            sampled: Some(self.native.sampled.view),
            storage: self.native.storage.as_ref().map(|view| view.view),
            attachment: Some(self.native.attachment.view),
        }
    }
}

type Key = (usize, usize);
static ROOTS: Mutex<BTreeMap<Key, Arc<DisplayRoot>>> = Mutex::new(BTreeMap::new());

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

unsafe fn inspect(
    image: usize,
    factory: &Factory,
    input: vk::Extent2D,
) -> Result<Option<StockRoot>> {
    let wrapper = unsafe { read::<usize>(image, factory.slot + PE_SHIFT) };
    if wrapper == 0 {
        return Ok(None);
    }
    let backing = unsafe { read::<usize>(wrapper, 8) };
    ensure!(
        backing != 0 && unsafe { read::<u16>(backing, 0x10) } == 0x0981,
        "display root {:#x} is not a deferred texture",
        factory.slot
    );
    let id = unsafe { read::<u16>(backing, 0x12) };
    let node = unsafe { read::<usize>(backing, 0x30) }
        .checked_sub(0x18)
        .context("missing display planner node")?;
    ensure!(
        node & 7 == 0
            && id != 0
            && unsafe { read::<usize>(node, 0x10) } == backing
            && unsafe { read::<u32>(node, 0x20) } == u32::from(factory.first_pass)
            && unsafe { read::<u32>(node, 0x24) } == u32::from(factory.last_pass),
        "unexpected display backing {id:#x} at slot {:#x}",
        factory.slot
    );
    let format = unsafe { read::<u8>(wrapper, 0x13) };
    let options = unsafe { read::<u8>(backing, 0x45) };
    let extent = vk::Extent2D {
        width: u32::from(unsafe { read::<u16>(backing, 0x38) }),
        height: u32::from(unsafe { read::<u16>(backing, 0x3a) }),
    };
    ensure!(
        (format == factory.format
            || (factory.slot == sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal22")
                && format == 0x1a))
            && unsafe { read::<u8>(backing, 0x3f) } == format
            && unsafe { read::<u16>(backing, 0x3c) } == 1
            && unsafe { read::<u8>(backing, 0x3e) } == 1
            && unsafe { read::<u8>(backing, 0x41) } == 0
            && unsafe { read::<u8>(backing, 0x42) } == 1
            && unsafe { read::<u16>(backing, 0x43) } == 0
            && options & !0x10 == 0
            && (options == 0 || factory.view_slot.is_some())
            && extent.width != 0
            && extent.height != 0,
        "unsupported logical display root {:#x}",
        factory.slot
    );
    if let Some(divisor) = factory.input_divisor {
        ensure!(
            extent.width == input.width / divisor && extent.height == input.height / divisor,
            "unexpected display geometry at {:#x}",
            factory.slot
        );
    }
    let separate_view = if let Some(slot) = factory.view_slot {
        let view = unsafe { read::<usize>(image, slot + PE_SHIFT) };
        // Stock leaves the derived full-range wrapper null on the unsupported
        // parity/size path and on the original view allocation failure.
        ensure!(
            view == 0 || unsafe { read::<usize>(view, 8) } == backing,
            "foreign display view at {slot:#x}"
        );
        view
    } else {
        0
    };
    Ok(Some(StockRoot {
        wrapper,
        backing,
        id,
        extent,
        format,
        writable: options != 0,
        separate_view,
    }))
}

fn allocate(stock: StockRoot) -> Result<Arc<DisplayRoot>> {
    with_startup_device(|instance, physical, device| {
        let format = match stock.format {
            0x0a => vk::Format::R16G16B16A16_SFLOAT,
            0x18 => vk::Format::A2B10G10R10_UNORM_PACK32,
            0x1a => vk::Format::B10G11R11_UFLOAT_PACK32,
            0x23 => vk::Format::R16G16_UNORM,
            0x36 => vk::Format::R16_SFLOAT,
            _ => anyhow::bail!("unsupported display format {:#x}", stock.format),
        };
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let storage = vk::ImageUsageFlags::STORAGE;
        let spec = AttachmentSpec {
            extent: stock.extent,
            format,
            usage: color
                | sampled
                | if stock.writable {
                    storage
                } else {
                    vk::ImageUsageFlags::empty()
                },
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        // The zero clear parameter is factory metadata. No initial copy or
        // clear is recorded before the verified writer takes this lease.
        let attachment = unsafe {
            OwnedAttachment::create_with_view_usage(instance, physical, device, spec, color)
        }?;
        let sampled = unsafe { OwnedImageView::create(&attachment, sampled) }?;
        let storage = if stock.writable {
            Some(unsafe { OwnedImageView::create(&attachment, storage) }?)
        } else {
            None
        };
        let native = Arc::new(NativeRoot {
            sampled,
            storage,
            attachment,
        });
        Ok(Arc::new(DisplayRoot { stock, native }))
    })
}

/// Borrow the exact published root using its logical ELF global offset.
/// A GPU recorder must retain its returned Arc until submission completes.
#[allow(dead_code)] // Called by the display callback lane.
pub(crate) fn display_root(image: *const u8, slot: usize) -> Result<Option<Arc<DisplayRoot>>> {
    let roots = ROOTS.lock().ok().context("display bank lock poisoned")?;
    Ok(roots.get(&(image.addr(), slot)).cloned())
}

fn publish_roots(
    image: *const u8,
    factories: impl IntoIterator<Item = (Factory, vk::Extent2D)>,
) -> Result<usize> {
    let base = image.addr();
    let mut roots = ROOTS.lock().ok().context("display bank lock poisoned")?;
    let mut changes = Vec::new();
    let mut view_updates = Vec::new();
    let mut unique = BTreeSet::new();
    for (factory, extent) in factories {
        let key = (base, factory.slot);
        let stock = unsafe { inspect(base, &factory, extent)? };
        if let Some(stock) = stock {
            ensure!(
                unique.insert(stock.id),
                "display ID {:#x} repeated",
                stock.id
            );
        }
        let current = roots.get(&key);
        if current.map(|root| root.stock) == stock {
            continue;
        }
        if let (Some(current), Some(stock)) = (current, stock) {
            if current.stock.same_image(stock) {
                view_updates.push((
                    key,
                    Arc::new(DisplayRoot {
                        stock,
                        native: Arc::clone(&current.native),
                    }),
                ));
                continue;
            }
        }
        changes.push((factory, stock.map(allocate).transpose()?));
    }
    // Allocate first. Remove old planner entries before publishing any
    // resized generation because stock can recycle the same ID.
    for (factory, _) in &changes {
        let key = (base, factory.slot);
        if let Some(old) = roots.get(&key) {
            retire_transient_texture(image, old.stock_backing())?;
            roots.remove(&key);
        }
    }
    for (factory, new) in changes {
        if let Some(new) = new {
            unsafe {
                publish_transient_texture(
                    image,
                    new.stock_backing(),
                    factory.first_pass,
                    factory.last_pass,
                    new.image(),
                    new.views(),
                    new.clone(),
                )?
            };
            roots.insert((base, factory.slot), new);
        }
    }
    roots.extend(view_updates);
    Ok(unique.len())
}

/// Record the immediate 03FCFED0 caller. Any caller runs the same factory stores, so a
/// new one is logged once and admitted.
fn observe_display_caller(image: *const u8, caller: usize) {
    let known = matches!(
        caller.checked_sub(image.addr()),
        Some(site) if site == sv_core::sym!("DisplayDirectSite03FCFE9B") + 0x10000 || site == sv_core::sym!("DisplayDirectSite064B0B6D") + 0x10000
    );
    if !known {
        let rva = caller.wrapping_sub(image.addr());
        sv_core::startup_guard_log::observe_once("direct display factory caller", rva as u64, || {
            format!("direct display factory reached from caller RVA {rva:#x}; admitted")
        });
    }
}

/// # Safety
/// The byte-checked hook lends the real title image and immediate 03FCFED0
/// caller after the stock global registrations. Title serializes rebuilds.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_display_direct_bank(
    image: *const u8,
    caller: usize,
    width: u32,
    height: u32,
    stage: u32,
) -> u32 {
    effect_bridge_result("publish direct display bank", || {
        ensure!(!image.is_null(), "missing direct display title image");
        observe_display_caller(image, caller);
        ensure!(
            width <= u32::from(u16::MAX) && height <= u32::from(u16::MAX),
            "unrepresentable input display dimensions"
        );
        let input = vk::Extent2D { width, height };
        let factories: &[Factory] = match stage {
            0 => &*FACTORIES,
            1 => &*FINAL_OUTPUT,
            _ => anyhow::bail!("unexpected direct display factory stage"),
        };
        let count = publish_roots(
            image,
            factories.iter().copied().map(|factory| (factory, input)),
        )?;
        eprintln!("SkylineVice published {count} direct display roots for {width}x{height}");
        Ok(1)
    })
    .unwrap_or(2)
}

#[repr(C)]
pub struct ProjectorInputs {
    context_width: u32,
    context_height: u32,
    height: u64,
    width: u64,
}

/// # Safety
/// The checked 03FD1271 hook supplies the original 03FCFED0 caller and a live
/// factory-frame span at RBP-0xA8. All five stock iterations and their child
/// factories reached their original stores before this call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_display_projectors(
    image: *const u8,
    caller: usize,
    inputs: *const ProjectorInputs,
) -> u32 {
    effect_bridge_result("publish display projector bank", || {
        ensure!(!image.is_null() && !inputs.is_null(), "missing display projector inputs");
        observe_display_caller(image, caller);
        let inputs = unsafe { inputs.read_unaligned() };
        let input = vk::Extent2D {
            width: u32::try_from(inputs.width)?,
            height: u32::try_from(inputs.height)?,
        };
        let context = vk::Extent2D {
            width: inputs.context_width,
            height: inputs.context_height,
        };
        let mode = unsafe { read::<u8>(image.addr(), *COLOR_MODE + PE_SHIFT) };
        if mode > 1 {
            // The packed format follows the stock 0x18 | mode << 1; inspect() still checks each backing.
            sv_core::startup_guard_log::observe_once("display projector mode", u64::from(mode), || {
                format!("projector at 03FD1271 has display mode {mode:#x}, input {input:?}, context {context:?}; admitted")
            });
        }
        let count = publish_roots(image, projector_factories(0x18 | (mode << 1))
            .into_iter().map(|(factory, from_context)| (factory, if from_context { context } else { input })))?;
        eprintln!("SkylineVice published {count} indexed display roots and children, mode {mode}, input {input:?}, context {context:?}");
        Ok(1)
    }).unwrap_or(2)
}

/// # Safety
/// Called by stock display teardown before it frees the original wrappers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_display_direct_bank(image: *const u8) -> u32 {
    effect_bridge_result("retire direct display bank", || {
        let mut roots = ROOTS.lock().ok().context("display bank lock poisoned")?;
        let base = image.addr();
        let keys: Vec<_> = roots
            .range((base, 0)..=(base, usize::MAX))
            .map(|(&key, _)| key)
            .collect();
        for key in keys {
            retire_transient_texture(image, roots[&key].stock_backing())?;
            roots.remove(&key);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// Pin unresolved GPU binding paths after the title's mode and weight tests.
/// CPU format/geometry readers still run with their original wrappers.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_display_direct_use(
    image: *const u8,
    slot: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("guard direct display frame binding", || {
        if let Some(root) = display_root(image, slot)? {
            anyhow::bail!(
                "display transient ID {:#x} at {slot:#x} needs a native frame binding at ELF {site:#x}",
                root.stock.id
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}
