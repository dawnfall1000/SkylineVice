//! Cold native backing for the subsurface owner at ELF 0x0BF1FDB0.
//! Guest stores own publication. The stock CPU packer at 0133DEE0 reads the
//! dimensions and counts below. GPU consumers and the legacy destructor remain gated.

use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering},
};

#[unsafe(no_mangle)]
pub static skylinevice_row180_nested_subsurface_active: AtomicU8 = AtomicU8::new(0);

// Only the fields read at 0133DF7B..92 and 0133E0B3..CC have established
// semantics. Keep these immutable CPU records independent of Vulkan layouts.
#[repr(C)]
struct CpuImageBacking {
    _reserved: [u8; 0x38],
    width: u16,
    height: u16,
}

#[repr(C)]
struct CpuImageView {
    _reserved: u64,
    backing: usize,
}

struct CpuImage {
    view: Box<CpuImageView>,
    _backing: Box<CpuImageBacking>,
}

impl CpuImage {
    fn new(extent: vk::Extent2D) -> Self {
        // image_recipe decodes both dimensions directly from u16 fields.
        let backing = Box::new(CpuImageBacking {
            _reserved: [0; 0x38],
            width: extent.width as u16,
            height: extent.height as u16,
        });
        let view = Box::new(CpuImageView {
            _reserved: 0,
            backing: std::ptr::from_ref(backing.as_ref()).expose_provenance(),
        });
        Self { view, _backing: backing }
    }
}

#[repr(C)]
struct CpuBufferRoot {
    _reserved: u64,
    count: u32,
}

const _: () = {
    assert!(std::mem::offset_of!(CpuImageView, backing) == 8);
    assert!(std::mem::offset_of!(CpuImageBacking, width) == 0x38);
    assert!(std::mem::offset_of!(CpuImageBacking, height) == 0x3a);
    assert!(std::mem::offset_of!(CpuBufferRoot, count) == 8);
};

struct BufferRoot {
    record: Box<CpuBufferRoot>,
    buffer: OwnedBuffer,
    size: u64,
    texel: bool,
}

struct BufferAlias {
    device: Device,
    view: Option<vk::BufferView>,
}

impl Drop for BufferAlias {
    fn drop(&mut self) {
        if let Some(view) = self.view {
            unsafe { self.device.destroy_buffer_view(view, None) };
        }
    }
}

// Aliases drop before roots if this registry is ever moved into a managed owner.
// This bring-up registry is deliberately boot-lifetime: actual GPU use is gated.
struct Bank {
    owner: usize,
    image_alias: Option<Box<OwnedImageView>>,
    images: BTreeMap<u8, Box<OwnedAttachment>>,
    cpu_image_90: Option<CpuImage>,
    buffer_aliases: BTreeMap<u8, Box<BufferAlias>>,
    buffers: BTreeMap<u8, BufferRoot>,
}

static BANK: Mutex<Bank> = Mutex::new(Bank {
    owner: 0,
    image_alias: None,
    images: BTreeMap::new(),
    cpu_image_90: None,
    buffer_aliases: BTreeMap::new(),
    buffers: BTreeMap::new(),
});

impl Bank {
    fn admit(&mut self, owner: usize, previous: usize) -> Result<()> {
        ensure!(
            owner != 0 && (self.owner == 0 || self.owner == owner),
            "wrong subsurface owner"
        );
        ensure!(previous == 0, "subsurface replacement requires retirement");
        self.owner = owner;
        skylinevice_row180_nested_subsurface_active.store(1, Ordering::Release);
        Ok(())
    }
}

fn bridge(run: impl FnOnce() -> Result<usize> + std::panic::UnwindSafe) -> usize {
    match std::panic::catch_unwind(run) {
        Ok(Ok(value)) => value,
        Ok(Err(err)) => {
            eprintln!("SkylineVice row 180 nested subsurface: {err:#}");
            usize::MAX
        }
        Err(_) => usize::MAX,
    }
}

fn nullable<T>(site: usize, result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(err)
            if matches!(
                err.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            eprintln!("SkylineVice row 180 nested allocation {site:#x}: {err:#}");
            Ok(None)
        }
        Err(err) => Err(err),
    }
}

fn handle_token<T>(value: &T) -> usize {
    std::ptr::from_ref(value).addr()
}

fn image_recipe(
    site: usize,
    desc: [u8; 14],
    usage: u32,
) -> Result<(u8, vk::Extent2D, vk::Format, u32)> {
    let (slot, engine_format, format, levels) = match site {
        s if s == sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor26") => (0, 0x39, vk::Format::R16_UINT, 1),
        s if s == sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29") => (0x90, 0x0a, vk::Format::R16G16B16A16_SFLOAT, 4),
        _ => bail!("unknown subsurface image site {site:#x}"),
    };
    ensure!(
        desc[4..14] == [1, 0, 1, engine_format, 0xff, 0, levels, 0, 0, 0] && usage == 0x88,
        "subsurface image recipe changed"
    );
    Ok((
        slot,
        vk::Extent2D {
            width: u32::from(u16::from_le_bytes([desc[0], desc[1]])),
            height: u32::from(u16::from_le_bytes([desc[2], desc[3]])),
        },
        format,
        u32::from(levels),
    ))
}

/// # Safety
/// Installed only for the checked row 180 return chain and relocated owner.
/// `desc` is the live 14-byte descriptor; R16 also passes 16 readable clear bytes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_row180_nested_image(
    site: usize,
    owner: usize,
    desc: *const [u8; 14],
    usage: u32,
    clear: *const [u32; 4],
    previous: usize,
) -> usize {
    bridge(|| {
        ensure!(!desc.is_null(), "missing subsurface image recipe");
        let (slot, extent, format, levels) =
            image_recipe(site, unsafe { desc.read_unaligned() }, usage)?;
        ensure!(
            if levels == 1 {
                !clear.is_null() && unsafe { clear.read_unaligned() } == [0; 4]
            } else {
                clear.is_null()
            },
            "subsurface clear recipe changed"
        );
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("subsurface bank poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            !bank.images.contains_key(&slot),
            "subsurface image already published"
        );
        if extent.width == 0 || extent.height == 0 {
            return Ok(0);
        }
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
        let spec = AttachmentSpec {
            extent,
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(levels)
                .layer_count(1),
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
                    usage,
                    vk::ImageCreateFlags::empty(),
                )
            }
            .context("query subsurface image format")?;
            ensure!(
                levels <= properties.max_mip_levels
                    && levels <= extent.width.max(extent.height).ilog2() + 1,
                "subsurface mip count unavailable"
            );
            let view_usage = if levels == 1 {
                usage
            } else {
                vk::ImageUsageFlags::SAMPLED
            };
            unsafe {
                OwnedAttachment::allocate(
                    instance,
                    physical,
                    device,
                    spec,
                    view_usage,
                    &spec.image_info().mip_levels(levels),
                    properties,
                )
            }
        });
        let Some(image) = nullable(site, result)? else {
            return Ok(0);
        };
        let image = Box::new(image);
        let token = if slot == 0x90 {
            let cpu = CpuImage::new(extent);
            let token = std::ptr::from_ref(cpu.view.as_ref()).expose_provenance();
            bank.cpu_image_90 = Some(cpu);
            token
        } else {
            handle_token(&image.view)
        };
        bank.images.insert(slot, image);
        Ok(token)
    })
}

/// Stock reaches this bridge only on the non-null arm of the R16 factory.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_row180_nested_image_view(
    owner: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("subsurface bank poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            bank.image_alias.is_none(),
            "subsurface R16 alias already published"
        );
        let root = bank
            .images
            .get(&0)
            .context("missing subsurface R16 backing")?;
        ensure!(
            source == handle_token(&root.view),
            "wrong subsurface R16 backing"
        );
        let result = unsafe { OwnedImageView::create(root, vk::ImageUsageFlags::STORAGE) };
        let Some(alias) = nullable(sv_core::sym!("Row180NestedSubsurfaceAnchorsAnchor16"), result)? else {
            return Ok(0);
        };
        let alias = Box::new(alias);
        let token = handle_token(&alias.view);
        bank.image_alias = Some(alias);
        Ok(token)
    })
}

static PAIRS: std::sync::LazyLock<[(usize, usize, u8, u8, u32); 8]> = std::sync::LazyLock::new(|| {
    [
        (sv_core::sym!("Row181MirrorBuffersAnchor48"), sv_core::sym!("Row181MirrorBufferViewsAnchor56"), 0x10, 0x18, 8),
        (sv_core::sym!("Row181MirrorBuffersAnchor49"), sv_core::sym!("Row181MirrorBufferViewsAnchor57"), 0x20, 0x28, 4),
        (sv_core::sym!("Row181MirrorBuffersAnchor50"), sv_core::sym!("Row181MirrorBufferViewsAnchor58"), 0x30, 0x38, 8),
        (sv_core::sym!("Row181MirrorBuffersAnchor51"), sv_core::sym!("Row181MirrorBufferViewsAnchor59"), 0x40, 0x48, 4),
        (sv_core::sym!("Row181MirrorBuffersAnchor52"), sv_core::sym!("Row181MirrorBufferViewsAnchor60"), 0x50, 0x70, 4),
        (sv_core::sym!("Row181MirrorBuffersAnchor53"), sv_core::sym!("Row181MirrorBufferViewsAnchor61"), 0x58, 0x78, 4),
        (sv_core::sym!("Row181MirrorBuffersAnchor54"), sv_core::sym!("Row181MirrorBufferViewsAnchor62"), 0x60, 0x80, 4),
        (sv_core::sym!("Row181MirrorBuffersAnchor55"), sv_core::sym!("Row181MirrorBufferViewsAnchor63"), 0x68, 0x88, 4),
    ]
});

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_row180_nested_buffer(
    site: usize,
    owner: usize,
    count: u32,
    stride: u32,
    previous: usize,
) -> usize {
    bridge(|| {
        let &(_, _, root, _, expected) = PAIRS
            .iter()
            .find(|pair| pair.0 == site)
            .context("unknown subsurface buffer site")?;
        ensure!(
            stride == expected && (!matches!(root, 0x20 | 0x40) || count == 1),
            "subsurface buffer recipe changed"
        );
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("subsurface bank poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            !bank.buffers.contains_key(&root),
            "subsurface buffer already published"
        );
        let size = u64::from(count) * u64::from(stride);
        if size == 0 {
            return Ok(0);
        }
        let texel = stride == 4;
        let result = with_startup_device(|instance, physical, device| {
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            let flags = if texel {
                ensure!(
                    count <= limits.max_texel_buffer_elements,
                    "subsurface texel limit exceeded"
                );
                let format = unsafe {
                    instance.get_physical_device_format_properties(physical, vk::Format::R32_UINT)
                };
                ensure!(
                    format.buffer_features.contains(
                        vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                            | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
                    ),
                    "subsurface R32_UINT texel views unavailable"
                );
                vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
            } else {
                ensure!(
                    size <= u64::from(limits.max_storage_buffer_range),
                    "subsurface storage limit exceeded"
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
            Ok(BufferRoot {
                record: Box::new(CpuBufferRoot { _reserved: 0, count }),
                buffer,
                size,
                texel,
            })
        });
        let Some(buffer) = nullable(site, result)? else {
            return Ok(0);
        };
        let token = std::ptr::from_ref(buffer.record.as_ref()).expose_provenance();
        bank.buffers.insert(root, buffer);
        Ok(token)
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_row180_nested_buffer_view(
    site: usize,
    owner: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let &(.., root, alias_slot, _) = PAIRS
            .iter()
            .find(|pair| pair.1 == site)
            .context("unknown subsurface buffer view site")?;
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("subsurface bank poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            !bank.buffer_aliases.contains_key(&alias_slot),
            "subsurface buffer alias already published"
        );
        let backing = bank
            .buffers
            .get(&root)
            .context("missing subsurface buffer backing")?;
        ensure!(
            source == handle_token(backing.record.as_ref()),
            "wrong subsurface buffer backing"
        );
        let result = with_startup_device(|_, _, device| {
            // Structured aliases are offset-zero storage descriptor ranges; no VkBufferView.
            let view = if backing.texel {
                let info = vk::BufferViewCreateInfo::default()
                    .buffer(backing.buffer.handle())
                    .format(vk::Format::R32_UINT)
                    .offset(0)
                    .range(backing.size);
                Some(
                    unsafe { device.create_buffer_view(&info, None) }
                        .context("create subsurface R32_UINT alias")?,
                )
            } else {
                None
            };
            Ok(BufferAlias {
                device: device.clone(),
                view,
            })
        });
        let Some(alias) = nullable(site, result)? else {
            return Ok(0);
        };
        let alias = Box::new(alias);
        let token = handle_token(alias.as_ref());
        bank.buffer_aliases.insert(alias_slot, alias);
        Ok(token)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a Vulkan device and the process-global renderer pool"]
    fn row180_nested_subsurface_vulkan() -> Result<()> {
        ensure!(crate::renderer_resources::skylinevice_initialize_renderer_pool(256));
        with_startup_device(|instance, physical, _| {
            let properties = unsafe { instance.get_physical_device_properties(physical) };
            eprintln!(
                "nested bank fixture on {}",
                properties.device_name_as_c_str()?.to_string_lossy()
            );
            Ok(())
        })?;
        let owner = 0x1234;
        let valid = |token| token != 0 && token != usize::MAX;
        let uint = [32, 0, 16, 0, 1, 0, 1, 0x39, 0xff, 0, 1, 0, 0, 0];
        let float = [1, 2, 3, 1, 1, 0, 1, 0x0a, 0xff, 0, 4, 0, 0, 0];
        let root = unsafe {
            skylinevice_create_row180_nested_image(sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor26"), owner, &uint, 0x88, &[0; 4], 0)
        };
        assert!(valid(root));
        let alias = skylinevice_create_row180_nested_image_view(owner, root, 0);
        assert!(valid(alias) && alias != root);
        let float_root = unsafe {
            skylinevice_create_row180_nested_image(
                sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29"),
                owner,
                &float,
                0x88,
                std::ptr::null(),
                0,
            )
        };
        assert!(valid(float_root) && float_root != root);
        let mut tokens = std::collections::BTreeSet::from([root, alias, float_root]);
        let mut slots = [0usize; 0xa0 / 8];
        slots[0x90 / 8] = float_root;
        for (root_site, alias_site, root_slot, _, stride) in *PAIRS {
            let count = match root_slot {
                0x20 | 0x40 => 1,
                0x50 => 129,
                0x58 => 257,
                0x60 => 1025,
                0x68 => 65537,
                _ => 128,
            };
            let root = skylinevice_create_row180_nested_buffer(root_site, owner, count, stride, 0);
            assert!(valid(root) && tokens.insert(root));
            slots[usize::from(root_slot) / 8] = root;
            let alias = skylinevice_create_row180_nested_buffer_view(alias_site, owner, root, 0);
            assert!(valid(alias) && tokens.insert(alias));
        }
        assert_eq!(tokens.len(), 19);
        // Read through the published identities after every factory and alias
        // insertion. The bank retains all records for the boot lifetime.
        unsafe {
            let backing = ((slots[0x90 / 8] + 8) as *const usize).read_unaligned();
            assert_eq!(((backing + 0x38) as *const u32).read_unaligned(), 0x0103_0201);
            assert_eq!(((backing + 0x38) as *const u16).read_unaligned(), 513);
            assert_eq!(((backing + 0x3a) as *const u16).read_unaligned(), 259);
            let counts = [0x58, 0x60, 0x50, 0x68].map(|slot: usize| {
                ((slots[slot / 8] + 8) as *const u32).read_unaligned()
            });
            assert_eq!(counts, [257, 1025, 129, 65537]);
        }
        let bank = BANK.lock().map_err(|_| anyhow::anyhow!("bank poisoned"))?;
        assert_eq!(bank.images[&0x90].spec.range.level_count, 4);
        for (_, _, root, alias, stride) in *PAIRS {
            assert_eq!(bank.buffer_aliases[&alias].view.is_some(), stride == 4);
            assert_eq!(bank.buffers[&root].texel, stride == 4);
        }
        Ok(())
    }
}
