//! Engine-owned resource bank initialized by the SIL=0 luminance callback.
use crate::startup_luminance_pyramid::{AliasSource, publish_alias_source};
use sv_vkcore::vk_targets::StartupClear;
use sv_vkcore::vk_targets::{AttachmentSpec, OwnedAttachment};
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_stream_bridge::stream_upload::{
    EagerTexture, EagerTextureDesc, EagerTextureKind, EagerTextureMip
};
use sv_stream_bridge::startup_eager_texture_host::realize_eager_texture_with_usage;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static BANK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179SweepRow179SweepGlobal23") + 0x10000);
const RGBA: vk::Format = vk::Format::R32G32B32A32_SFLOAT;

enum ImageBacking {
    Uninitialized(OwnedAttachment),
    Uploaded(EagerTexture),
}

pub(crate) struct LuminanceImage {
    storage: Option<View>,
    backing: ImageBacking,
    pub(crate) extent: vk::Extent2D,
    pub(crate) format: vk::Format,
}

struct View {
    device: Device,
    handle: vk::ImageView,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.handle, None) }
    }
}

impl LuminanceImage {
    pub(crate) fn image(&self) -> vk::Image {
        match &self.backing {
            ImageBacking::Uninitialized(image) => image.image,
            ImageBacking::Uploaded(image) => image.image(),
        }
    }

    pub(crate) fn sampled(&self) -> vk::ImageView {
        match &self.backing {
            ImageBacking::Uninitialized(image) => image.view,
            ImageBacking::Uploaded(image) => image.view(),
        }
    }

    pub(crate) fn storage(&self) -> Option<vk::ImageView> {
        self.storage.as_ref().map(|view| view.handle)
    }

    pub(crate) fn initial_layout(&self) -> vk::ImageLayout {
        match &self.backing {
            ImageBacking::Uninitialized(_) => vk::ImageLayout::UNDEFINED,
            ImageBacking::Uploaded(_) => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        }
    }
}

struct BufferView {
    device: Device,
    handle: vk::BufferView,
}

impl Drop for BufferView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) }
    }
}

pub(crate) struct LuminanceBuffer {
    view: Option<BufferView>,
    buffer: OwnedBuffer,
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) format: vk::Format,
}

impl LuminanceBuffer {
    pub(crate) fn range(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.handle())
            .range(u64::from(self.count) * u64::from(self.stride))
    }

    pub(crate) fn texel_view(&self) -> Option<vk::BufferView> {
        self.view.as_ref().map(|view| view.handle)
    }
}

#[derive(Default)]
struct Bank {
    image: usize,
    images: BTreeMap<usize, Arc<LuminanceImage>>,
    buffers: BTreeMap<usize, Option<Arc<LuminanceBuffer>>>,
}

static OWNER: Mutex<Option<Bank>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_luminance_resources_native: AtomicU8 = AtomicU8::new(0);

fn owner() -> Result<std::sync::MutexGuard<'static, Option<Bank>>> {
    OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("luminance resource owner lock poisoned"))
}

pub(crate) fn luminance_image(image: usize, offset: usize) -> Result<Option<Arc<LuminanceImage>>> {
    Ok(owner()?
        .as_ref()
        .filter(|bank| bank.image == image)
        .and_then(|bank| bank.images.get(&offset))
        .cloned())
}

pub(crate) fn luminance_buffer(
    image: usize,
    offset: usize,
) -> Result<Option<Arc<LuminanceBuffer>>> {
    Ok(owner()?
        .as_ref()
        .filter(|bank| bank.image == image)
        .and_then(|bank| bank.buffers.get(&offset))
        .and_then(Clone::clone))
}

fn allocation_failed(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

fn nullable<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if allocation_failed(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

fn allocate_image(
    extent: vk::Extent2D,
    format: vk::Format,
    seed: Option<&[u8]>,
) -> Result<LuminanceImage> {
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1);
    let extra = vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_SRC;
    let backing = if let Some(bytes) = seed {
        let extent = vk::Extent3D {
            width: extent.width,
            height: extent.height,
            depth: 1,
        };
        ImageBacking::Uploaded(realize_eager_texture_with_usage(
            EagerTextureDesc {
                format,
                components: vk::ComponentMapping::default(),
                kind: EagerTextureKind::D2,
                extent,
                array_layers: 1,
                mip_levels: 1,
            },
            &[EagerTextureMip { extent, bytes }],
            extra,
        )?)
    } else {
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let spec = AttachmentSpec {
            extent,
            format,
            usage: sampled | extra,
            samples: vk::SampleCountFlags::TYPE_1,
            range,
            clear: StartupClear::Color([0.0; 4]),
        };
        ImageBacking::Uninitialized(with_startup_device(|instance, physical, device| unsafe {
            OwnedAttachment::create_with_view_usage(instance, physical, device, spec, sampled)
        })?)
    };
    let mut image = LuminanceImage {
        storage: None,
        backing,
        extent,
        format,
    };
    image.storage = nullable(with_startup_device(|_, _, device| {
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
        let info = vk::ImageViewCreateInfo::default()
            .image(image.image())
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(range)
            .push_next(&mut usage);
        let handle = unsafe { device.create_image_view(&info, None) }
            .context("create luminance writable view")?;
        Ok(View {
            handle,
            device: device.clone(),
        })
    }))?;
    Ok(image)
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    unsafe {
        (pointer as *const u8)
            .add(offset)
            .cast::<T>()
            .read_unaligned()
    }
}

// Only the first producer chooses whether to retain an existing stock-owned bank.
fn select_bank(
    slot: &mut Option<Bank>,
    image: usize,
    receiver: usize,
    first: bool,
) -> Result<bool> {
    if let Some(bank) = slot {
        ensure!(bank.image == image, "luminance resource image changed");
        return Ok(true);
    }
    if !first {
        return Ok(false);
    }
    const STOCK_SLOTS: [usize; 23] = [
        8, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78,
        0x80, 0x88, 0x350, 0x358, 0x360, 0x368, 0x370, 0x378,
    ];
    if STOCK_SLOTS
        .into_iter()
        .any(|offset| unsafe { read::<usize>(receiver, offset) } != 0)
    {
        return Ok(false);
    }
    *slot = Some(Bank {
        image,
        ..Bank::default()
    });
    skylinevice_startup_luminance_resources_native.store(1, Ordering::Release);
    Ok(true)
}

/// Called at the exact image factories with their authored descriptor and optional inline data.
/// Returns 0 to replay stock, 1 for the native successor, 2 to guard unsupported data.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_luminance_resource_image(
    image: usize,
    receiver: usize,
    mode: u32,
    offset: usize,
    descriptor: usize,
    source: usize,
) -> u32 {
    effect_bridge_result("create luminance resource image", || {
        if receiver.checked_sub(image) != Some(*BANK) || mode != 0 {
            return Ok(0);
        }
        let (width, height, format_byte, format, source_size) = match offset {
            0x28 => (5, 1, 2, RGBA, 0),
            8 | 0x10 => (2, 2, 2, RGBA, 64),
            0x80 => (1, 1, 2, RGBA, 16),
            0x350 => (5, 1, 0x29, vk::Format::R32_SFLOAT, 0),
            0x360 => (1, 1, 2, RGBA, 0),
            _ => anyhow::bail!("unexpected luminance resource slot {offset:#x}"),
        };
        let mut slot = owner()?;
        if !select_bank(&mut slot, image, receiver, offset == 0x28)? {
            return Ok(0);
        }
        let bank = slot
            .as_mut()
            .context("missing native luminance resource bank")?;
        let guest_shape = unsafe { read::<[u8; 14]>(descriptor, 0) };
        let expected = [
            width,
            0,
            height,
            0,
            1,
            0,
            1,
            format_byte,
            0xff,
            0,
            1,
            0,
            0,
            0x10,
        ];
        ensure!(
            guest_shape == expected,
            "luminance image {offset:#x} shape {guest_shape:02x?}"
        );
        ensure!(
            (source != 0) == (source_size != 0),
            "unexpected luminance image initialization"
        );
        let bytes = if source != 0 {
            let data = unsafe { read::<usize>(source, 0) };
            ensure!(
                data != 0 && unsafe { read::<usize>(source, 8) } == source_size,
                "invalid luminance image source"
            );
            Some(unsafe { std::slice::from_raw_parts(data as *const u8, source_size) })
        } else {
            None
        };
        if bank.images.contains_key(&offset) {
            // Consumers retain their own Arc; the re-run factory replaces the image.
            sv_core::startup_guard_log::observe_once("luminance image republished", offset as u64, || {
                format!("luminance image +{offset:#x} created again before retirement; native image replaced")
            });
        }
        let extent = vk::Extent2D {
            width: width.into(),
            height: height.into(),
        };
        let Some(resource) = nullable(
            allocate_image(extent, format, bytes)
                .with_context(|| format!("realize luminance image {offset:#x}")),
        )?
        else {
            if matches!(offset, 0x28 | 0x80) {
                publish_alias_source(image, offset, None)?;
            }
            eprintln!("SkylineVice luminance root {offset:#x} returned null");
            return Ok(3);
        };
        let resource = Arc::new(resource);
        if matches!(offset, 0x28 | 0x80) {
            // 01BC8240 publishes 0x41 for this 2-D single-layer descriptor.
            publish_alias_source(
                image,
                offset,
                Some(AliasSource {
                    extent,
                    format,
                    image: resource.image(),
                    sampled: resource.sampled(),
                    companion_required: true,
                    lease: resource.clone(),
                }),
            )?;
        }
        bank.images.insert(offset, resource);
        Ok(1)
    })
    .unwrap_or(2)
}

fn allocate_buffer(
    count: u32,
    stride: u32,
    format: vk::Format,
    seed: &[u8],
) -> Result<Arc<LuminanceBuffer>> {
    with_startup_device(|instance, physical, device| {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        if format != vk::Format::UNDEFINED {
            usage |= vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
        }
        let size = u64::from(count) * u64::from(stride);
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                size,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?
        };
        unsafe { buffer.write_full(seed)? };
        let view = if format == vk::Format::UNDEFINED {
            None
        } else {
            nullable(
                unsafe {
                    device.create_buffer_view(
                        &vk::BufferViewCreateInfo::default()
                            .buffer(buffer.handle())
                            .format(format)
                            .range(size),
                        None,
                    )
                }
                .map(|handle| BufferView {
                    handle,
                    device: device.clone(),
                })
                .context("create full luminance texel buffer view"),
            )?
        };
        Ok(Arc::new(LuminanceBuffer {
            view,
            buffer,
            count,
            stride,
            format,
        }))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_luminance_resource_buffers(
    image: usize,
    receiver: usize,
    mode: u32,
    region: u32,
) -> u32 {
    effect_bridge_result("create luminance resource buffers", || {
        if receiver.checked_sub(image) != Some(*BANK) || mode != 0 {
            return Ok(0);
        }
        let mut slot = owner()?;
        let Some(bank) = slot.as_mut() else {
            return Ok(0);
        };
        ensure!(bank.image == image, "luminance resource image changed");
        let zero = [0; 1024];
        let ones = unsafe { read::<[u8; 4]>(image, sv_core::sym!("RegularUiSkylinevicePrepareRegularUiOutputImageOperand2") + 0x10000) }.repeat(4);
        let buffers: &[(usize, u32, u32, vk::Format, &[u8])] = match region {
            0 => &[
                (0x38, 1, 16, vk::Format::UNDEFINED, &zero[..16]),
                (0x40, 1, 16, vk::Format::UNDEFINED, &zero[..16]),
                (0x58, 1, 16, vk::Format::UNDEFINED, &ones),
                (0x60, 256, 4, vk::Format::R32_UINT, &zero),
                (0x70, 256, 4, vk::Format::R32_UINT, &zero),
            ],
            1 => &[(0x370, 1, 16, RGBA, &zero[..16])],
            _ => anyhow::bail!("unexpected luminance buffer region"),
        };
        for &(offset, count, stride, format, bytes) in buffers {
            if matches!(offset, 0x60 | 0x70)
                && bank.buffers.get(&offset).is_some_and(Option::is_some)
            {
                continue;
            }
            let resource = nullable(allocate_buffer(count, stride, format, bytes))?;
            bank.buffers.insert(offset, resource);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_luminance_resources(image: usize) -> u32 {
    effect_bridge_result("retire luminance resources", || {
        let mut slot = owner()?;
        if slot.is_some() {
            let _ = image;
            *slot = None;
            skylinevice_startup_luminance_resources_native.store(0, Ordering::Release);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

// ---- w2-15: census pin ----
// `029936B0` (`01BC5CB0` tail jump from `03868C30`) builds this bank. The windows installed by
// `attach_ps5_row179_luminance_resources` (region 0: `0299389F..02993AD9`, region 1:
// `02993B8E..02993BD2`) replace every typed root, raw alias and structured child below and rejoin
// past them when `skylinevice_create_luminance_resource_buffers` claims the bank. The only other
// path into 029936B0 (`038651DA`, stack receiver, SIL 1) needs scePthreadSelf() == -1 at
// `03864DDE`, which the AnyPS5 provider never returns.
#[cfg(test)]
mod w2_15_census {
    /// (call site, return, region, receiver cell the stock path publishes; the owner leaves it null).
    const ROWS: &[(u32, u32, u32, usize)] = &[
        (0x0299_38F3, 0x0299_38F8, 0, 0x38), (0x0299_3922, 0x0299_3927, 0, 0x48),
        (0x0299_395D, 0x0299_3962, 0, 0x40), (0x0299_397B, 0x0299_3980, 0, 0x50),
        (0x0299_39D7, 0x0299_39DC, 0, 0x58), (0x0299_3A4A, 0x0299_3A4F, 0, 0x60),
        (0x0299_3A6F, 0x0299_3A74, 0, 0x68), (0x0299_3AAB, 0x0299_3AB0, 0, 0x70),
        (0x0299_3AD0, 0x0299_3AD5, 0, 0x78), (0x0299_3BB9, 0x0299_3BBE, 1, 0x378),
    ];

    #[test]
    fn w2_15_rows_lie_inside_the_luminance_windows() {
        let windows: [(u32, u32); 2] = [(sv_core::sym!("Row179LuminanceResourcesRow179LuminanceResourcesAnchor39") as u32, sv_core::sym!("Row179LuminanceResourcesRow179LuminanceResourcesSite40") as u32), (sv_core::sym!("Row179LuminanceResourcesRow179LuminanceResourcesAnchor41") as u32, sv_core::sym!("Row179LuminanceResourcesRow179LuminanceResourcesSite42") as u32)];
        for &(site, ret, region, offset) in ROWS {
            let (start, rejoin) = windows[region as usize];
            assert!(start <= site && ret <= rejoin && ret == site + 5, "{site:08X}");
            assert_eq!(offset % 8, 0);
        }
        assert_eq!(*super::BANK, sv_core::sym!("Row179SweepRow179SweepGlobal23") + 0x10000, "PE RVA of ELF 0BF03728");
    }
}
