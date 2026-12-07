//! Native resources for the engine attachment recipes in ELF 0x064ADF50.

use super::{AttachmentSpec, OwnedAttachment, OwnedImageView, StartupClear};
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Default)]
struct MirrorTargets {
    views: BTreeMap<usize, Box<OwnedImageView>>,
    attachments: BTreeMap<usize, Box<OwnedAttachment>>,
}

// This producer has one cold CPU parent per boot. Key its children by that
// actual 0xA0 owner and its stock field offset, independently of global slots.
#[derive(Default)]
struct MirrorChildren {
    owner: usize,
    views: BTreeMap<usize, Box<OwnedImageView>>,
    images: BTreeMap<usize, Box<OwnedAttachment>>,
    buffer_views: BTreeMap<usize, Box<MirrorBufferView>>,
    buffers: BTreeMap<usize, Box<MirrorBuffer>>,
}

static CHILDREN: Mutex<MirrorChildren> = Mutex::new(MirrorChildren {
    owner: 0,
    views: BTreeMap::new(),
    images: BTreeMap::new(),
    buffer_views: BTreeMap::new(),
    buffers: BTreeMap::new(),
});

/// Nonzero once any native token keyed by the mirror `0xA0` owner (ELF cell
/// `0BF6DD98`) may be published. The stage's owner-load guards at
/// `036A126E`, `036BA715/29`, `036BBB49/5A/72` and the retirement guards at
/// `0699E602`/`064AF26E` test it; it is stored before any token leaves Rust.
#[unsafe(no_mangle)]
pub static skylinevice_mirror_nested_bank_active: AtomicU8 = AtomicU8::new(0);

/// Admission for the cold `+0x98` child at ELF `0386EE38`: the nested bank
/// must already be keyed by this exact owner (`0386E98C` always runs first).
pub(crate) fn mirror_nested_owner_published(owner: usize) -> Result<()> {
    let children = CHILDREN
        .lock()
        .ok()
        .context("mirror auxiliary lock poisoned")?;
    ensure!(
        owner != 0 && children.owner == owner,
        "mirror cold child owner is not the published nested owner"
    );
    Ok(())
}

struct MirrorBuffer {
    buffer: OwnedBuffer,
    size: u64,
    texel: bool,
}

struct MirrorBufferView {
    device: Device,
    view: Option<vk::BufferView>,
}

impl Drop for MirrorBufferView {
    fn drop(&mut self) {
        if let Some(view) = self.view {
            unsafe { self.device.destroy_buffer_view(view, None) };
        }
    }
}

static TARGETS: Mutex<MirrorTargets> = Mutex::new(MirrorTargets {
    attachments: BTreeMap::new(),
    views: BTreeMap::new(),
});

struct Recipe {
    slot: usize,
    format: u8,
    options: u16,
    option: u8,
    usage: u32,
    clear: [u32; 4],
}

fn recipe(site: usize) -> Result<Recipe> {
    let zero = [0; 4];
    let one = 1.0_f32.to_bits();
    let (slot, format, options, option, usage, clear) = match site {
        _ if site == sv_core::sym!("CreateRetailDeferredMirrorPrimaryColorAttachment") => (sv_core::sym!("MirrorTargetsGlobal0BF0C268"), 0x1a, 1, 0, 0x28, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor7") => (sv_core::sym!("MirrorTargetsGlobal0BF6DD80"), 0x1a, 1, 0, 0x28, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor8") => (sv_core::sym!("MirrorTargetsGlobal0BF6DD88"), 0x1a, 1, 0, 0x28, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor9") => (sv_core::sym!("MirrorTargetsGlobal0BF6DDB8"), 0x2a, 0, 3, 0x28, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor10") => (sv_core::sym!("MirrorTargetsGlobal0BF0C220"), 0x1d, 0, 0x13, 0x1a8, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor11") => (sv_core::sym!("MirrorTargetsGlobal0BF0C228"), 0x1c, 0, 0x13, 0x1a8, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor12") => (sv_core::sym!("MirrorTargetsGlobal0BF0C238"), 0x1c, 0, 0x13, 0x1a8, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor13") => (sv_core::sym!("MirrorTargetsGlobal0BF0C230"), 0x1c, 0, 0x13, 0x1a8, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor14") => (sv_core::sym!("MirrorTargetsGlobal0BF0C248"), 0x1c, 0, 0x13, 0xa8, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor15") => (sv_core::sym!("MirrorTargetsGlobal0BF0C240"), 0x22, 0, 0x13, 0x1a8, [0xc61c_4000; 4]),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor16") => (
            sv_core::sym!("MirrorTargetsGlobal0BF0C250"),
            0x1c,
            0,
            0x13,
            0xa8,
            [0x3f00_0000, 0x3f00_0000, 0x3f00_0000, one],
        ),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor17") => (sv_core::sym!("MirrorTargetsGlobal0BF0C258"), 0x1c, 0, 0x13, 0xa8, [0, 0, 0, one]),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor18") => (sv_core::sym!("Row181MirrorBuildGlobal106"), 0x37, 1, 0, 0x48, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor19") => (sv_core::sym!("MirrorTargetsGlobal0BF6DDA0"), 0x2a, 0, 0, 0x88, zero),
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor20") => (sv_core::sym!("MirrorTargetsGlobal0BF0C260"), 0x14, 1, 0x12, 0xc8, [one, 7, 0, 0]),
        // BF0C2D0 remains the original CPU owner. This entry names its
        // first attachment child, which stock publishes at owner +0.
        _ if site == sv_core::sym!("Row181MirrorAttachmentsAnchor21") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2D0"), 0x11, 0, 3, 0x28, zero),
        _ => bail!("unsupported mirror attachment site {site:#x}"),
    };
    Ok(Recipe {
        slot,
        format,
        options,
        option,
        usage,
        clear,
    })
}

impl Recipe {
    fn spec(&self, desc: [u8; 14], usage: u32, clear: [u32; 4]) -> Result<AttachmentSpec> {
        let word = |offset| u16::from_le_bytes([desc[offset], desc[offset + 1]]);
        ensure!(
            desc[4..11] == [1, 0, 1, self.format, 0xff, 0, 1]
                && word(11) == self.options
                && desc[13] == self.option
                && usage == self.usage
                && clear == self.clear,
            "mirror attachment recipe changed at slot {:#x}",
            self.slot
        );
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let storage = vk::ImageUsageFlags::STORAGE;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let floats = StartupClear::Color(clear.map(f32::from_bits));
        let (format, usage, aspect, clear) = match self.format {
            0x37 => (
                vk::Format::D16_UNORM,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | sampled,
                vk::ImageAspectFlags::DEPTH,
                StartupClear::Depth(f32::from_bits(clear[0])),
            ),
            // 064AEB8B supplies selector 2 to 8516CB0 -> 8F25B80, which
            // builds the S8 texture and requires the backing stencil plane.
            0x14 => (
                vk::Format::D32_SFLOAT_S8_UINT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | sampled,
                vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
                StartupClear::Depth(f32::from_bits(clear[0])),
            ),
            0x2a if self.usage == 0x88 => (
                vk::Format::R32_UINT,
                sampled | storage,
                vk::ImageAspectFlags::COLOR,
                StartupClear::UintColor(clear),
            ),
            0x2a => (
                vk::Format::R32_UINT,
                color | sampled,
                vk::ImageAspectFlags::COLOR,
                StartupClear::UintColor(clear),
            ),
            0x11 => (
                vk::Format::R32G32_UINT,
                color | sampled,
                vk::ImageAspectFlags::COLOR,
                StartupClear::UintColor(clear),
            ),
            0x1a => (
                vk::Format::B10G11R11_UFLOAT_PACK32,
                color | sampled,
                vk::ImageAspectFlags::COLOR,
                floats,
            ),
            0x1c => (
                vk::Format::R8G8B8A8_UNORM,
                color | sampled | storage,
                vk::ImageAspectFlags::COLOR,
                floats,
            ),
            0x1d => (
                vk::Format::R8G8B8A8_SRGB,
                color | sampled | storage,
                vk::ImageAspectFlags::COLOR,
                floats,
            ),
            0x22 => (
                vk::Format::R16G16_SFLOAT,
                color | sampled | storage,
                vk::ImageAspectFlags::COLOR,
                floats,
            ),
            _ => bail!("unsupported mirror attachment format"),
        };
        Ok(AttachmentSpec {
            extent: vk::Extent2D {
                width: u32::from(word(0)),
                height: u32::from(word(2)),
            },
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .level_count(1)
                .layer_count(1),
            clear,
        })
    }
}

unsafe fn create_attachment(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    spec: AttachmentSpec,
) -> Result<OwnedAttachment> {
    if spec.format != vk::Format::R8G8B8A8_SRGB {
        if spec.format == vk::Format::D32_SFLOAT_S8_UINT {
            return unsafe {
                OwnedAttachment::create_with_view_usage(
                    instance,
                    physical,
                    device,
                    spec,
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                )
            };
        }
        return unsafe { OwnedAttachment::create(instance, physical, device, spec) };
    }
    // The primary is sRGB and its 0x064AE32E writable alias explicitly
    // requests title format 0x1C. Both views keep the same backing bits.
    let formats = [spec.format, vk::Format::R8G8B8A8_UNORM];
    let flags = vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE;
    let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
    let query = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(spec.format)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(spec.usage)
        .flags(flags)
        .push_next(&mut list);
    let mut properties = vk::ImageFormatProperties2::default();
    unsafe {
        instance.get_physical_device_image_format_properties2(physical, &query, &mut properties)
    }
    .context("query mirror sRGB backing with linear alias")?;
    let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
    let info = spec.image_info().flags(flags).push_next(&mut list);
    let primary_usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
    unsafe {
        OwnedAttachment::allocate(
            instance,
            physical,
            device,
            spec,
            primary_usage,
            &info,
            properties.image_format_properties,
        )
    }
}

fn token(view: &vk::ImageView) -> usize {
    std::ptr::from_ref(view).addr()
}

fn bridge(run: impl FnOnce() -> Result<usize> + std::panic::UnwindSafe) -> usize {
    match std::panic::catch_unwind(run) {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => {
            eprintln!("SkylineVice mirror target refused: {error:#}");
            usize::MAX
        }
        Err(_) => usize::MAX,
    }
}

/// # Safety
/// Both pointers name initialized recipes at the byte-checked engine site.
/// The hook preserves the title's store and null branch and keeps all opaque
/// tokens out of untranslated view readers and retirement.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_mirror_attachment(
    site: usize,
    desc: *const [u8; 14],
    usage: u32,
    clear: *const [u32; 4],
    previous: usize,
) -> usize {
    bridge(|| {
        let recipe = recipe(site)?;
        // The half-size depth call initializes only depth and stencil words.
        let clear = if site == sv_core::sym!("Row181MirrorAttachmentsAnchor20") {
            let [depth, stencil] = unsafe { clear.cast::<[u32; 2]>().read_unaligned() };
            [depth, stencil, 0, 0]
        } else {
            unsafe { clear.read_unaligned() }
        };
        let spec = recipe.spec(unsafe { desc.read_unaligned() }, usage, clear)?;
        let mut targets = TARGETS.lock().ok().context("mirror target lock poisoned")?;
        ensure!(
            previous == 0 && !targets.attachments.contains_key(&recipe.slot),
            "mirror attachment replacement requires retirement"
        );
        if spec.extent.width == 0 || spec.extent.height == 0 {
            ensure!(site == sv_core::sym!("Row181MirrorAttachmentsAnchor19"), "invalid full-size mirror extent");
            return Ok(0);
        }
        let attachment = with_startup_device(|instance, physical, device| unsafe {
            create_attachment(instance, physical, device, spec)
        });
        match attachment {
            Ok(attachment) => Ok(token(
                &targets
                    .attachments
                    .entry(recipe.slot)
                    .or_insert(Box::new(attachment))
                    .view,
            )),
            Err(error) => {
                eprintln!("SkylineVice mirror allocation {site:#x} failed: {error:#}");
                Ok(0)
            }
        }
    })
}

/// # Safety
/// The hook supplies the selected owner token before its stock +8 dereference
/// and preserves the existing success/null control flow and publication.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_mirror_view(
    site: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let (slot, owner) = match site {
            _ if site == sv_core::sym!("Row181MirrorViewsSite23") => (sv_core::sym!("MirrorTargetsGlobal0BF0C270"), sv_core::sym!("MirrorTargetsGlobal0BF0C220")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite25") => (sv_core::sym!("MirrorTargetsGlobal0BF0C278"), sv_core::sym!("MirrorTargetsGlobal0BF0C228")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite27") => (sv_core::sym!("MirrorTargetsGlobal0BF0C288"), sv_core::sym!("MirrorTargetsGlobal0BF0C238")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite29") => (sv_core::sym!("MirrorTargetsGlobal0BF0C280"), sv_core::sym!("MirrorTargetsGlobal0BF0C230")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite31") => (sv_core::sym!("MirrorTargetsGlobal0BF0C298"), sv_core::sym!("MirrorTargetsGlobal0BF0C248")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite33") => (sv_core::sym!("MirrorTargetsGlobal0BF0C290"), sv_core::sym!("MirrorTargetsGlobal0BF0C240")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite35") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2A0"), sv_core::sym!("MirrorTargetsGlobal0BF0C250")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite37") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2A8"), sv_core::sym!("MirrorTargetsGlobal0BF0C258")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite39") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2C0"), sv_core::sym!("Row181MirrorBuildGlobal106")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite41") => (sv_core::sym!("MirrorTargetsGlobal0BF6DDB0"), sv_core::sym!("MirrorTargetsGlobal0BF6DDA0")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite43") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2C8"), sv_core::sym!("MirrorTargetsGlobal0BF0C260")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite45") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2B0"), sv_core::sym!("MirrorTargetsGlobal0BF0C260")),
            _ if site == sv_core::sym!("Row181MirrorViewsSite47") => (sv_core::sym!("MirrorTargetsGlobal0BF0C2B8"), sv_core::sym!("MirrorTargetsGlobal0BF0C260")),
            _ => bail!("unsupported mirror view site {site:#x}"),
        };
        let mut targets = TARGETS.lock().ok().context("mirror view lock poisoned")?;
        ensure!(
            previous == 0 && !targets.views.contains_key(&slot),
            "mirror view replacement requires retirement"
        );
        let owner = targets
            .attachments
            .get(&owner)
            .context("missing mirror view backing")?;
        ensure!(source == token(&owner.view), "mirror view source changed");
        let view = if site == sv_core::sym!("Row181MirrorViewsSite45") || site == sv_core::sym!("Row181MirrorViewsSite47") {
            let aspect = if site == sv_core::sym!("Row181MirrorViewsSite45") {
                vk::ImageAspectFlags::DEPTH
            } else {
                vk::ImageAspectFlags::STENCIL
            };
            let mut view_usage =
                vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
            let info = vk::ImageViewCreateInfo::default()
                .image(owner.image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(owner.spec.format)
                .subresource_range(owner.spec.range.aspect_mask(aspect))
                .push_next(&mut view_usage);
            unsafe { owner.device.create_image_view(&info, None) }
        } else if site == sv_core::sym!("Row181MirrorViewsSite23") {
            unsafe {
                owner.create_view_with_format(
                    vk::Format::R8G8B8A8_UNORM,
                    vk::ImageUsageFlags::STORAGE,
                )
            }
        } else {
            let usage = if site == sv_core::sym!("Row181MirrorViewsSite39") {
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED
            } else if site == sv_core::sym!("Row181MirrorViewsSite43") {
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            } else {
                vk::ImageUsageFlags::STORAGE
            };
            unsafe { owner.create_view(usage) }
        };
        match view {
            Ok(view) => {
                let view = OwnedImageView {
                    device: owner.device.clone(),
                    view,
                };
                Ok(token(
                    &targets.views.entry(slot).or_insert(Box::new(view)).view,
                ))
            }
            Err(error) => {
                eprintln!("SkylineVice mirror view {site:#x} allocation failed: {error:#}");
                Ok(0)
            }
        }
    })
}

/// Original view header +0x13 comes from its override recipe, independent of
/// the image's backing format. Only call this for the factory wrappers.
pub(crate) fn mirror_view_header_format(slot: usize, title_view: usize) -> Result<u8> {
    ensure!(
        slot != sv_core::sym!("MirrorTargetsGlobal0BF6DDA0"),
        "mirror raw texture is not a factory attachment"
    );
    let targets = TARGETS.lock().ok().context("mirror target lock poisoned")?;
    let backing = targets
        .attachments
        .get(&slot)
        .context("missing mirror attachment")?;
    ensure!(
        title_view == token(&backing.view),
        "mirror attachment token changed"
    );
    Ok(0)
}

impl MirrorChildren {
    fn select_owner(&mut self, owner: usize, previous: usize) -> Result<()> {
        ensure!(
            owner != 0 && (self.owner == 0 || self.owner == owner) && previous == 0,
            "mirror auxiliary owner changed or requires retirement"
        );
        self.owner = owner;
        // Fence legacy owner readers and teardown before a token is returned.
        skylinevice_mirror_nested_bank_active.store(1, Ordering::Release);
        Ok(())
    }
}

fn nullable_allocation<T>(site: usize, result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error)
            if matches!(
                error.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            eprintln!("SkylineVice mirror auxiliary allocation {site:#x} failed: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// # Safety
/// The byte-checked hook supplies the live descriptor, clear where present,
/// and the original CPU parent's identity. Stock code publishes the result.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_mirror_nested_image(
    site: usize,
    owner: usize,
    desc: *const [u8; 14],
    usage: u32,
    clear: *const [u32; 4],
    previous: usize,
) -> usize {
    bridge(|| {
        let (slot, engine_format, format, levels) = match site {
            _ if site == sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor26") => (0, 0x39, vk::Format::R16_UINT, 1),
            _ if site == sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29") => (0x90, 0x0a, vk::Format::R16G16B16A16_SFLOAT, 4),
            _ => bail!("unknown mirror auxiliary image site {site:#x}"),
        };
        let desc = unsafe { desc.read_unaligned() };
        ensure!(
            desc[4..14] == [1, 0, 1, engine_format, 0xff, 0, levels, 0, 0, 0] && usage == 0x88,
            "mirror auxiliary image recipe changed"
        );
        if levels == 1 {
            ensure!(
                !clear.is_null() && unsafe { clear.read_unaligned() } == [0; 4],
                "mirror auxiliary uint clear changed"
            );
        }
        let extent = vk::Extent2D {
            width: u32::from(u16::from_le_bytes([desc[0], desc[1]])),
            height: u32::from(u16::from_le_bytes([desc[2], desc[3]])),
        };
        let mut children = CHILDREN
            .lock()
            .ok()
            .context("mirror auxiliary lock poisoned")?;
        children.select_owner(owner, previous)?;
        ensure!(
            !children.images.contains_key(&slot),
            "mirror auxiliary image already published"
        );
        if extent.width == 0 || extent.height == 0 {
            return Ok(0);
        }
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(u32::from(levels))
            .layer_count(1);
        let spec = AttachmentSpec {
            extent,
            format,
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            samples: vk::SampleCountFlags::TYPE_1,
            range,
            clear: if levels == 1 {
                StartupClear::UintColor([0; 4])
            } else {
                StartupClear::Color([0.0; 4])
            },
        };
        let result = with_startup_device(|instance, physical, device| {
            let properties = unsafe {
                instance.get_physical_device_image_format_properties(
                    physical,
                    format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    spec.usage,
                    vk::ImageCreateFlags::empty(),
                )
            }
            .context("query mirror auxiliary image format")?;
            ensure!(
                properties.max_mip_levels >= u32::from(levels)
                    && extent.width.max(extent.height).ilog2() + 1 >= u32::from(levels),
                "mirror auxiliary image mip count unavailable"
            );
            let info = spec.image_info().mip_levels(u32::from(levels));
            let view_usage = if levels == 1 {
                spec.usage
            } else {
                vk::ImageUsageFlags::SAMPLED
            };
            unsafe {
                OwnedAttachment::allocate(
                    instance, physical, device, spec, view_usage, &info, properties,
                )
            }
        });
        let Some(image) = nullable_allocation(site, result)? else {
            return Ok(0);
        };
        Ok(token(
            &children.images.entry(slot).or_insert(Box::new(image)).view,
        ))
    })
}

/// # Safety
/// Execute only on the stock success arm for the R16 image at 0386E98C.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_mirror_nested_image_view(
    owner: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let mut children = CHILDREN
            .lock()
            .ok()
            .context("mirror auxiliary lock poisoned")?;
        children.select_owner(owner, previous)?;
        ensure!(
            !children.views.contains_key(&8),
            "mirror auxiliary image view already published"
        );
        let image = children
            .images
            .get(&0)
            .context("missing mirror auxiliary R16 backing")?;
        ensure!(
            source == token(&image.view),
            "mirror auxiliary R16 source changed"
        );
        let result = unsafe { OwnedImageView::create(image, vk::ImageUsageFlags::STORAGE) };
        let Some(view) = nullable_allocation(sv_core::sym!("Row180NestedSubsurfaceAnchorsAnchor16"), result)? else {
            return Ok(0);
        };
        Ok(token(
            &children.views.entry(8).or_insert(Box::new(view)).view,
        ))
    })
}

fn nested_buffer(site: usize) -> Result<(usize, usize, bool)> {
    Ok(match site {
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor48") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor56") => (0x10, 0x18, false),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor49") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor57") => (0x20, 0x28, true),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor50") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor58") => (0x30, 0x38, false),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor51") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor59") => (0x40, 0x48, true),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor52") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor60") => (0x50, 0x70, true),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor53") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor61") => (0x58, 0x78, true),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor54") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor62") => (0x60, 0x80, true),
        _ if site == sv_core::sym!("Row181MirrorBuffersAnchor55") || site == sv_core::sym!("Row181MirrorBufferViewsAnchor63") => (0x68, 0x88, true),
        _ => bail!("unknown mirror auxiliary buffer site {site:#x}"),
    })
}

/// # Safety
/// Pass stock count and stride for the selected allocation call. The byte-
/// checked constant arguments and the original stores remain in title code.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_mirror_nested_buffer(
    site: usize,
    owner: usize,
    count: u32,
    stride: u32,
    previous: usize,
) -> usize {
    bridge(|| {
        let (slot, _, texel) = nested_buffer(site)?;
        ensure!(
            stride == if texel { 4 } else { 8 },
            "mirror auxiliary buffer stride changed"
        );
        let mut children = CHILDREN
            .lock()
            .ok()
            .context("mirror auxiliary lock poisoned")?;
        children.select_owner(owner, previous)?;
        ensure!(
            !children.buffers.contains_key(&slot),
            "mirror auxiliary buffer already published"
        );
        let size = u64::from(count) * u64::from(stride);
        if size == 0 {
            return Ok(0);
        }
        let result = with_startup_device(|instance, physical, device| {
            let properties = unsafe { instance.get_physical_device_properties(physical) };
            let flags = if texel {
                ensure!(
                    count <= properties.limits.max_texel_buffer_elements,
                    "mirror tile buffer exceeds texel limit"
                );
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                    | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
            } else {
                ensure!(
                    size <= u64::from(properties.limits.max_storage_buffer_range),
                    "mirror structured buffer exceeds storage range"
                );
                vk::BufferUsageFlags::STORAGE_BUFFER
            };
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    size,
                    flags,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }?;
            Ok(MirrorBuffer {
                buffer,
                size,
                texel,
            })
        });
        let Some(buffer) = nullable_allocation(site, result)? else {
            return Ok(0);
        };
        Ok(std::ptr::from_ref(
            children
                .buffers
                .entry(slot)
                .or_insert(Box::new(buffer))
                .as_ref(),
        )
        .addr())
    })
}

/// # Safety
/// Pass the actual source token at the original full-range, zero-offset
/// view call. The title still publishes each nullable view independently.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_mirror_nested_buffer_view(
    site: usize,
    owner: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let (slot, view_slot, _) = nested_buffer(site)?;
        let mut children = CHILDREN
            .lock()
            .ok()
            .context("mirror auxiliary lock poisoned")?;
        children.select_owner(owner, previous)?;
        ensure!(
            !children.buffer_views.contains_key(&view_slot),
            "mirror auxiliary buffer view already published"
        );
        // 0135E038 asserts on a null source before accessing the wrapper.
        ensure!(
            source != 0,
            "mirror auxiliary buffer view has no allocated backing"
        );
        let backing = children
            .buffers
            .get(&slot)
            .context("missing mirror auxiliary buffer")?;
        ensure!(
            source == std::ptr::from_ref(backing.as_ref()).addr(),
            "mirror auxiliary buffer source changed"
        );
        let result = with_startup_device(|_, _, device| {
            let view = if backing.texel {
                let info = vk::BufferViewCreateInfo::default()
                    .buffer(backing.buffer.handle())
                    .format(vk::Format::R32_UINT)
                    .range(backing.size);
                Some(
                    unsafe { device.create_buffer_view(&info, None) }
                        .context("create mirror R32_UINT view")?,
                )
            } else {
                None
            };
            Ok(MirrorBufferView {
                device: device.clone(),
                view,
            })
        });
        let Some(view) = nullable_allocation(site, result)? else {
            return Ok(0);
        };
        Ok(std::ptr::from_ref(
            children
                .buffer_views
                .entry(view_slot)
                .or_insert(Box::new(view))
                .as_ref(),
        )
        .addr())
    })
}
