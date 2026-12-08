//! Mirror nested bank (the cold 0xA0 owner at ELF 0BF6DD98, driven by the row-180 nested
//! geometry/subsurface cuts). Phase 2 (family 'world'): the row-181 mirror attachments and
//! views of ELF 064ADF50 run stock through the keyed-target and texture-family owners; only
//! this nested bank, whose producer cuts belong to row 180, remains here.

use super::{AttachmentSpec, OwnedAttachment, OwnedImageView, StartupClear};
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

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
