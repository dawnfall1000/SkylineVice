//! Device-local resources of the selected row 179 TAA initialization.
//!
//! The title still computes dimensions, selects the mode and initializes its
//! declarations and CPU configuration. The cuts admit only the original
//! history helper, scoped root/view pairs, and the two embedded uniform buffers.
//! Neither uniform's constructor supplies defined initial bytes: its source
//! points to newly reserved stack scratch without any intervening stores.

use sv_vkcore::vk_targets::StartupClear;
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x1_0000;
static TAA_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ResumeRetailRow179AfterTaa2Setup"));
const SHARED_CALLER: usize = 0x062e_93a4;
static UTILITIES_CALLER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ResumeRetailRow179AfterTaaUtilities"));
static HISTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailTaa2HistoryTargets"));
static HISTORY_UNIFORM: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("AllocateRetailTaa2ReceiverUniform"));
static UTILITIES_UNIFORM: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailTaaUtilitiesUniform"));

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    History = 1,
    Shared = 2,
    Utilities = 4,
}

struct Pair {
    site: usize,
    family: Family,
    root: usize,
    view: usize,
    format: u8,
    attachment: bool,
    option: u8,
    shape: u32,
}

const fn pair(
    site: usize,
    family: Family,
    root: usize,
    view: usize,
    format: u8,
    attachment: bool,
    option: u8,
    shape: u32,
) -> Pair {
    Pair {
        site,
        family,
        root,
        view,
        format,
        attachment,
        option,
        shape,
    }
}

static PAIRS: std::sync::LazyLock<[Pair; 11]> = std::sync::LazyLock::new(|| [
    pair(
        (sv_core::sym!("CreateRetailFirstNestedTaa2Target") as _),
        Family::Shared,
        0x0b3d_3160,
        0x0b3d_3168,
        0x39,
        true,
        0,
        0,
    ),
    pair(
        (sv_core::sym!("CreateRetailSecondNestedTaa2Target") as _),
        Family::Shared,
        0x0b3d_3170,
        0x0b3d_3178,
        0x3e,
        true,
        0,
        0,
    ),
    pair(
        (sv_core::sym!("CreateRetailFirstOptionalNestedTaa2TargetPair") as _),
        Family::Shared,
        0x0b3d_3180,
        0x0b3d_3188,
        0x1c,
        true,
        0x13,
        0x920091,
    ),
    pair(
        (sv_core::sym!("CreateRetailSecondOptionalNestedTaa2TargetPair") as _),
        Family::Shared,
        0x0b3d_3190,
        0x0b3d_3198,
        0x31,
        true,
        0x13,
        0x920091,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor34") as _),
        Family::Utilities,
        0x0b3d_1848,
        0x0b3d_1850,
        0x2a,
        true,
        3,
        0x920089,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor35") as _),
        Family::Utilities,
        0x0b3d_1858,
        0x0b3d_1860,
        0x3d,
        false,
        0,
        0x920089,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor36") as _),
        Family::Utilities,
        0x0b3d_1868,
        0x0b3d_1870,
        0x3d,
        false,
        0,
        0x920089,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor37") as _),
        Family::Utilities,
        0x0b3d_1878,
        0x0b3d_1880,
        0x3d,
        false,
        0,
        0x920089,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor38") as _),
        Family::Utilities,
        0x0b3d_1888,
        0x0b3d_1890,
        0x22,
        false,
        0,
        0x920089,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor39") as _),
        Family::Utilities,
        0x0b3d_18a0,
        0x0b3d_18b0,
        0x3e,
        false,
        0,
        0,
    ),
    pair(
        (sv_core::sym!("Row179TaaRow179TaaAnchor40") as _),
        Family::Utilities,
        0x0b3d_18a8,
        0x0b3d_18b8,
        0x3e,
        false,
        0,
        0,
    ),
]);

pub(crate) struct TaaTarget {
    sampled: Option<OwnedImageView>,
    writable: Option<OwnedImageView>,
    root: OwnedAttachment,
    default_writable: bool,
}

impl TaaTarget {
    pub(crate) fn image(&self) -> vk::Image {
        self.root.image
    }

    pub(crate) fn sampled(&self) -> Option<vk::ImageView> {
        self.sampled.as_ref().map(|view| view.view)
    }

    pub(crate) fn writable(&self) -> Option<vk::ImageView> {
        match &self.writable {
            Some(view) => Some(view.view),
            None if self.default_writable => Some(self.root.view),
            None => None,
        }
    }
}

struct Resources {
    image: usize,
    receiver: usize,
    targets: BTreeMap<(Family, usize), Option<Arc<TaaTarget>>>,
    uniform: BTreeMap<Family, Option<Arc<OwnedBuffer>>>,
}

static RESOURCES: Mutex<Option<Resources>> = Mutex::new(None);

/// History, shared TAA2, and utilities ownership bits. Legacy render binds
/// must guard translated resources at their first use.
#[unsafe(no_mangle)]
pub static skylinevice_startup_taa_resources_native: AtomicU8 = AtomicU8::new(0);

struct Spill(*const u64);

impl Spill {
    unsafe fn word(&self, byte: usize) -> u64 {
        unsafe { self.0.byte_add(byte).read_unaligned() }
    }
}

unsafe fn load<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

fn extent(width: u32, height: u32) -> Result<vk::Extent2D> {
    ensure!(
        width != 0 && height != 0 && width <= u32::from(u16::MAX) && height <= u32::from(u16::MAX),
        "invalid TAA extent {width}x{height}"
    );
    Ok(vk::Extent2D { width, height })
}

fn format(code: u8) -> Result<vk::Format> {
    Ok(match code {
        0x0a => vk::Format::R16G16B16A16_SFLOAT,
        0x1a => vk::Format::B10G11R11_UFLOAT_PACK32,
        0x1c => vk::Format::R8G8B8A8_UNORM,
        0x22 => vk::Format::R16G16_SFLOAT,
        0x2a => vk::Format::R32_UINT,
        0x31 => vk::Format::R8G8_UNORM,
        0x39 => vk::Format::R16_UINT,
        0x3d => vk::Format::R8_UNORM,
        0x3e => vk::Format::R8_UINT,
        // Retail base format 0x84 is the GFX10 shared-exponent RGB format.
        0x43 => vk::Format::E5B9G9R9_UFLOAT_PACK32,
        _ => anyhow::bail!("unsupported selected TAA format {code:#x}"),
    })
}

#[derive(Clone, Copy)]
enum Writable {
    Default,
    Separate,
}

fn allocation_null(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

fn optional<T>(result: Result<T>, label: &str) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if allocation_null(&error) => {
            eprintln!("SkylineVice TAA {label} returned null: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn target(
    ctx: (&Instance, vk::PhysicalDevice, &Device),
    extent: vk::Extent2D,
    format: vk::Format,
    attachment: bool,
    writable: Writable,
) -> Result<Option<Arc<TaaTarget>>> {
    let (instance, physical, device) = ctx;
    let sampled = vk::ImageUsageFlags::SAMPLED;
    let storage = vk::ImageUsageFlags::STORAGE;
    let mut usage = sampled | storage;
    if attachment {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    let spec = AttachmentSpec {
        extent,
        format,
        usage,
        samples: vk::SampleCountFlags::TYPE_1,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        clear: StartupClear::Color([0.0; 4]),
    };
    let Some(root) = optional(
        unsafe { OwnedAttachment::create_with_view_usage(instance, physical, device, spec, usage) },
        "image",
    )?
    else {
        return Ok(None);
    };
    let sampled_view = optional(
        unsafe { OwnedImageView::create(&root, sampled) },
        "sampled view",
    )?;
    let storage_view = if matches!(writable, Writable::Separate) {
        optional(
            unsafe { OwnedImageView::create(&root, storage) },
            "writable view",
        )?
    } else {
        None
    };
    Ok(Some(Arc::new(TaaTarget {
        sampled: sampled_view,
        writable: storage_view,
        root,
        default_writable: matches!(writable, Writable::Default),
    })))
}

unsafe fn history(image: *const u8, spill: &Spill, owner: &mut Resources) -> Result<()> {
    let receiver = unsafe { spill.word(0x20) } as *const u8;
    ensure!(!receiver.is_null(), "missing TAA2 history receiver");
    if owner.receiver != 0 && owner.receiver != receiver.addr() {
        // A new TAA2 receiver without the cleanup edge: its history family is rebuilt.
        sv_core::startup_guard_log::observe_once("TAA2 history receiver", receiver.addr() as u64, || {
            format!("TAA2 history for receiver {receiver:p}, native history belonged to {:#x}; rebuilt", owner.receiver)
        });
        owner.targets.retain(|(kind, _), _| *kind != Family::History);
        owner.uniform.remove(&Family::History);
    }
    ensure!(
        unsafe { spill.word(0x28) } as usize == receiver.addr() + 0x228,
        "unexpected TAA2 history output record"
    );
    let (input, output, mode, color, alternate, extra) = unsafe {
        let input = extent(spill.word(0x30) as u32, spill.word(0x38) as u32)?;
        let output = extent(spill.word(0x18) as u32, spill.word(0x10) as u32)?;
        let mode = load::<i32>(receiver, 0x9c);
        let alternate = load::<u32>(receiver, 0x120) != 0;
        ensure!(
            (0..=2).contains(&mode),
            "unsupported selected TAA2 history mode {mode}"
        );
        let format = if alternate {
            0x2a
        } else {
            load::<u8>(image, 0x09dc_a7b9 + SHIFT + mode as usize)
        };
        let extra = load::<u32>(receiver, 0x15c) != 0;
        (input, output, mode, format, alternate, extra)
    };
    let color_format = format(color)?;
    let writable = if alternate {
        Writable::Separate
    } else {
        Writable::Default
    };
    let requests = [
        (0x278, output, color_format, writable),
        (0x280, output, color_format, writable),
        (0x238, input, vk::Format::R8_UNORM, Writable::Default),
        (0x240, input, vk::Format::R8_UNORM, Writable::Default),
        (0x228, input, vk::Format::R8G8B8A8_UNORM, Writable::Default),
        (0x258, output, vk::Format::R8_UNORM, Writable::Default),
        (0x260, output, vk::Format::R8_UNORM, Writable::Default),
    ];
    // Stock sampled outputs +288/+290, writable +298/+2A0, and the three
    // input-sized plus optional two output-sized pairs must be cold.
    for field in [
        0x228, 0x230, 0x238, 0x240, 0x248, 0x250, 0x258, 0x260, 0x268, 0x270, 0x278, 0x280, 0x288,
        0x290, 0x298, 0x2a0,
    ] {
        let value = unsafe { load::<usize>(receiver, field) };
        if value != 0 {
            sv_core::startup_guard_log::observe_once("TAA2 history stock field", field as u64, || {
                format!("TAA2 history field +{field:#x} already holds {value:#x}; native history allocated")
            });
        }
    }
    if owner.targets.contains_key(&(Family::History, 0x278)) {
        // Recording leases keep the previous images; the new request replaces the family.
        sv_core::startup_guard_log::observe_once("TAA2 history reallocated", 0, || {
            "TAA2 history allocated again before cleanup; native history replaced".into()
        });
        owner.targets.retain(|(kind, _), _| *kind != Family::History);
    }
    owner.receiver = receiver.addr();
    with_startup_device(|instance, physical, device| {
        let context = (instance, physical, device);
        for &(slot, extent, format, writable) in &requests[..2] {
            let resource = target(context, extent, format, false, writable)?;
            owner.targets.insert((Family::History, slot), resource);
        }
        skylinevice_startup_taa_resources_native.fetch_or(Family::History as u8, Ordering::Release);
        // The stock helper allocates both color roots before first reading
        // them without a null check. Preserve any successfully created root.
        ensure!(
            [0x278, 0x280].into_iter().all(|slot| {
                owner
                    .targets
                    .get(&(Family::History, slot))
                    .is_some_and(Option::is_some)
            }),
            "TAA2 history color root null at the original writable-view dereference"
        );
        for &(slot, extent, format, writable) in &requests[2..if extra { 7 } else { 5 }] {
            let resource = target(context, extent, format, false, writable)?;
            owner.targets.insert((Family::History, slot), resource);
        }
        Ok(())
    })?;
    eprintln!(
        "SkylineVice retained TAA2 history for mode {mode}, {color_format:?}, {}x{} to {}x{}, optional pair {extra}",
        input.width, input.height, output.width, output.height
    );
    Ok(())
}

unsafe fn image_pair(
    image: *const u8,
    spill: &Spill,
    pair: &Pair,
    owner: &mut Resources,
) -> Result<()> {
    let desc = unsafe { spill.word(if pair.attachment { 0x30 } else { 0x38 }) } as *const u8;
    let clear = unsafe { spill.word(if pair.attachment { 0x38 } else { 0x18 }) } as *const u8;
    ensure!(
        !desc.is_null() && !clear.is_null(),
        "missing TAA attachment inputs"
    );
    let descriptor = unsafe { load::<[u8; 14]>(desc, 0) };
    ensure!(
        descriptor[4..] == [1, 0, 1, pair.format, 0xff, 0, 1, 0, 0, pair.option]
            && unsafe { load::<[u32; 4]>(clear, 0) } == [0; 4],
        "unsupported TAA attachment descriptor at ELF {:#x}: {descriptor:02x?}",
        pair.site
    );
    let (old_slot, flags) = if pair.attachment {
        (0x28, 0xa8)
    } else {
        (0x30, 0x88)
    };
    // The native target follows this allocation call shape (kind, flags, view request).
    ensure!(
        unsafe {
            spill.word(0x20) as u32 == pair.shape
                && spill.word(0x10) == 0
                && spill.word(0xd0) == flags
                && spill.word(0xd8) == 0
                && (!pair.attachment || (spill.word(0x18) == 1 && spill.word(0xe0) == 0))
        },
        "unsupported TAA allocation call at ELF {:#x}",
        pair.site
    );
    let occupied = unsafe {
        [spill.word(old_slot) as usize, load::<usize>(image, pair.root + SHIFT), load::<usize>(image, pair.view + SHIFT)]
    };
    if occupied != [0, 0, 0] {
        sv_core::startup_guard_log::observe_once("TAA image publication occupied", pair.site as u64, || {
            format!("TAA allocation at ELF {:#x} over prior/root/view {occupied:#x?}; native target created", pair.site)
        });
    }
    let extent = extent(
        u32::from(u16::from_le_bytes([descriptor[0], descriptor[1]])),
        u32::from(u16::from_le_bytes([descriptor[2], descriptor[3]])),
    )?;
    let format = format(pair.format)?;
    if owner.targets.contains_key(&(pair.family, pair.root)) {
        sv_core::startup_guard_log::observe_once("TAA image reallocated", pair.site as u64, || {
            format!("TAA image at ELF {:#x} allocated again before cleanup; native target replaced", pair.site)
        });
    }
    let created = with_startup_device(|instance, physical, device| {
        target(
            (instance, physical, device),
            extent,
            format,
            pair.attachment,
            Writable::Default,
        )
    })?;
    ensure!(
        !(pair.site == (sv_core::sym!("CreateRetailFirstOptionalNestedTaa2TargetPair") as usize) || pair.site == (sv_core::sym!("CreateRetailSecondOptionalNestedTaa2TargetPair") as usize)) || created.is_some(),
        "TAA2 unequal-size target null at original unconditional view call"
    );
    owner.targets.insert((pair.family, pair.root), created);
    Ok(())
}

unsafe fn uniform(
    image: *const u8,
    spill: &Spill,
    family: Family,
    owner: &mut Resources,
) -> Result<u32> {
    let receiver = if family == Family::History {
        owner.receiver + 0x1e8
    } else {
        image.addr() + SHIFT + 0x0b3d_17c8
    };
    let count = if family == Family::History { 13 } else { 2 };
    let bytes = count * 16;
    let source = unsafe { spill.word(0x18) } as *const u8;
    // The native buffer is `count` 16-byte elements described by this scratch.
    ensure!(
        !source.is_null()
            && unsafe {
                spill.word(0x28) == count
                    && spill.word(0x30) == 16
                    && spill.word(0x38) == 1
                    && spill.word(0x10) == 0x104
                    && spill.word(0xd0) == 0
                    && load::<usize>(source, 0) != 0
                    && load::<u64>(source, 8) == bytes
                    && load::<usize>(source, 16) == 0
            },
        "invalid TAA uniform scratch"
    );
    let target = unsafe { spill.word(0x20) } as usize;
    let occupied = if target != 0 {
        unsafe { (load::<u32>(target as *const u8, 8), load::<usize>(target as *const u8, 0x18)) }
    } else {
        (0, 0)
    };
    if target != receiver || occupied != (0, 0) || owner.uniform.contains_key(&family) {
        sv_core::startup_guard_log::observe_once("TAA uniform owner", family as u64, || {
            format!("TAA uniform for {target:#x} (expected {receiver:#x}), stock words {occupied:#x?}, native present {}; native buffer (re)created",
                owner.uniform.contains_key(&family))
        });
    }
    let created = with_startup_device(|instance, physical, device| {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        optional(
            unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    bytes,
                    vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            },
            "uniform",
        )
    })?;
    let status = if created.is_some() { 1 } else { 3 };
    owner.uniform.insert(family, created.map(Arc::new));
    Ok(status)
}

/// 0 replays an unrelated stock call. 1 uses the native resource continuation.
/// 3 is the Boolean uniform allocator's null path with AL=0. 2 guards an
/// unsupported request or the unchecked stock mandatory-view failure.
/// # Safety
/// Only the byte-checked sites supply a live title image and original spill.
/// The caller uses the site-specific continuation and guards legacy consumers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_taa_resource(
    image: *const u8,
    caller: usize,
    site: usize,
    spill: *const u64,
) -> u32 {
    effect_bridge_result("startup TAA resource", || {
        let pair = PAIRS.iter().find(|pair| pair.site == site);
        let family = if site == *HISTORY || site == *HISTORY_UNIFORM {
            Family::History
        } else if site == *UTILITIES_UNIFORM {
            Family::Utilities
        } else {
            pair.context("unknown TAA resource site")?.family
        };
        let expected = match family {
            Family::History => (*TAA_CALLER),
            Family::Shared => SHARED_CALLER,
            Family::Utilities => (*UTILITIES_CALLER),
        };
        if image.is_null() || image.addr().checked_add(expected + SHIFT) != Some(caller) {
            return Ok(0);
        }
        ensure!(!spill.is_null(), "missing original TAA call arguments");
        let mut state = RESOURCES
            .lock()
            .ok()
            .context("startup TAA resource lock poisoned")?;
        let owner = state.get_or_insert_with(|| Resources {
            image: image.addr(),
            receiver: 0,
            targets: BTreeMap::new(),
            uniform: BTreeMap::new(),
        });
        ensure!(owner.image == image.addr(), "startup TAA image changed");
        let spill = Spill(spill);
        let result = if site == *HISTORY {
            unsafe { history(image, &spill, owner) }?;
            1
        } else if site == *HISTORY_UNIFORM || site == *UTILITIES_UNIFORM {
            unsafe { uniform(image, &spill, family, owner) }?
        } else {
            unsafe { image_pair(image, &spill, pair.unwrap(), owner) }?;
            1
        };
        skylinevice_startup_taa_resources_native.fetch_or(family as u8, Ordering::Release);
        Ok(result)
    })
    .unwrap_or(2)
}

/// Acquired by the native frame path and kept through its GPU retirement.
/// History slots are unshifted receiver offsets and globals are ELF slots.
pub(crate) fn startup_taa_target(
    image: usize,
    receiver: usize,
    slot: usize,
) -> Result<Option<Arc<TaaTarget>>> {
    let state = RESOURCES
        .lock()
        .ok()
        .context("startup TAA resource lock poisoned")?;
    let owner = state
        .as_ref()
        .filter(|owner| owner.image == image)
        .context("missing TAA owner")?;
    let (family, root) = if receiver == 0 {
        let pair = PAIRS
            .iter()
            .find(|pair| pair.root == slot || pair.view == slot)
            .context("invalid TAA slot")?;
        (pair.family, pair.root)
    } else {
        ensure!(owner.receiver == receiver, "changed TAA history receiver");
        let root = match slot {
            0x230 => 0x228,
            0x248 => 0x238,
            0x250 => 0x240,
            0x268 => 0x258,
            0x270 => 0x260,
            0x288 | 0x298 => 0x278,
            0x290 | 0x2a0 => 0x280,
            root @ (0x228 | 0x238 | 0x240 | 0x258 | 0x260 | 0x278 | 0x280) => root,
            _ => anyhow::bail!("invalid TAA history slot"),
        };
        (Family::History, root)
    };
    Ok(owner.targets.get(&(family, root)).cloned().flatten())
}

pub(crate) fn startup_taa_uniform(
    image: usize,
    receiver: usize,
) -> Result<Option<Arc<OwnedBuffer>>> {
    let state = RESOURCES
        .lock()
        .ok()
        .context("startup TAA resource lock poisoned")?;
    let owner = state
        .as_ref()
        .filter(|owner| owner.image == image)
        .context("missing TAA owner")?;
    let family = if receiver == 0 {
        Family::Utilities
    } else {
        ensure!(owner.receiver == receiver, "changed TAA uniform receiver");
        Family::History
    };
    Ok(owner.uniform.get(&family).cloned().flatten())
}

/// Detach the exact family before stock teardown. Existing recording leases
/// keep their memory. The title must already have stopped submitting work.
/// # Safety
/// The cleanup hook passes the verified image, receiver and lifecycle site.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_taa_resources(
    image: usize,
    site: usize,
    receiver: usize,
) -> u32 {
    effect_bridge_result("retire startup TAA resources", || {
        let family = if site == sv_core::sym!("RetireRetailTaa2ReceiverResources") {
            Family::History
        } else if site == sv_core::sym!("Row179TaaRow179TaaAnchor21") {
            Family::Shared
        } else if site == sv_core::sym!("Row179TaaRow179TaaAnchor22") {
            Family::Utilities
        } else {
            anyhow::bail!("unknown TAA cleanup site")
        };
        let mut state = RESOURCES
            .lock()
            .ok()
            .context("startup TAA resource lock poisoned")?;
        if let Some(owner) = state.as_mut() {
            let _ = image;
            if family == Family::History {
                if owner.receiver != 0 && owner.receiver != receiver {
                    // Another receiver is cleaned up: the native history belongs to the live one.
                    let native = owner.receiver;
                    sv_core::startup_guard_log::observe_once("TAA cleanup of another receiver", receiver as u64, || {
                        format!("TAA cleanup for receiver {receiver:#x}, native history belongs to {native:#x}; kept")
                    });
                    return Ok(0);
                }
                owner.receiver = 0;
            }
            owner.targets.retain(|(kind, _), _| *kind != family);
            owner.uniform.remove(&family);
            skylinevice_startup_taa_resources_native.fetch_and(!(family as u8), Ordering::Release);
            if owner.targets.is_empty() && owner.uniform.is_empty() {
                *state = None;
            }
        }
        Ok(0)
    })
    .unwrap_or(2)
}
