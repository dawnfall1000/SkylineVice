//! Device-backed resources from the decoration_blend startup owner.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::startup_default_textures::DefaultTexture;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_targets::{SceneAttachment, TitleAttachmentDesc};
use sv_vkcore::vk_targets::StartupClear;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CONSTANT_BYTES: usize = 9 * 16;
const CONSTANT_ROOT: usize = 0x678;
static TITLE_ROOT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDecorationBlendManager") + 0x10000);
const COLOR_COUNT: usize = 10;
const COLOR_MIPS: u32 = 12;

pub(crate) struct DecorationColor {
    texture: DefaultTexture,
    pub(crate) format: vk::Format,
    pub(crate) storage_format: vk::Format,
    pub(crate) clear: [f32; 4],
}

impl DecorationColor {
    pub(crate) fn image(&self) -> vk::Image {
        self.texture.image()
    }

    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.texture.sampled_view()
    }
}

struct DecorationConstants {
    image: usize,
    title: usize,
    shell: usize,
    buffer: Option<Arc<OwnedBuffer>>,
    colors: Option<[Option<Arc<DecorationColor>>; COLOR_COUNT]>,
    pending_colors: Option<[Option<Arc<DecorationColor>>; COLOR_COUNT]>,
    depths: Option<Arc<Vec<DecorationDepth>>>,
}

// The replacement owner can exist before the old title owner is retired.
static CONSTANTS: Mutex<Vec<DecorationConstants>> = Mutex::new(Vec::new());

/// Guard the draw before it reads the empty stock image slots of this owner.
#[unsafe(no_mangle)]
pub static skylinevice_decoration_resources_owner: AtomicUsize = AtomicUsize::new(0);

fn allocation_refused(err: &anyhow::Error) -> bool {
    matches!(
        err.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// 0 preserves a refused stock allocation, 1 retains the native backing, and
/// 2 reports a mismatched producer. The caller still publishes the original
/// heap shell at +0x678, and the stock destructor owns that shell.
///
/// # Safety
/// Only the checked call at ELF 0394DAD3 supplies these live arguments. The
/// shell's native buffer fields must be cold, and the source initializer at
/// R8 must contain the stock data pointer and exactly 0x90 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_decoration_constants(
    image: *const u8,
    owner: *const u8,
    shell: *const u8,
    init: *const u8,
) -> u32 {
    effect_bridge_result("startup decoration constants", || {
        ensure!(
            !image.is_null() && !owner.is_null() && !shell.is_null() && !init.is_null(),
            "missing decoration constant producer input"
        );
        let source = unsafe { init.cast::<*const u8>().read_unaligned() };
        // The native uniform copies exactly CONSTANT_BYTES from the source.
        ensure!(
            !source.is_null()
                && unsafe { init.add(8).cast::<usize>().read_unaligned() } == CONSTANT_BYTES,
            "decoration constant source is not 0x90 bytes"
        );
        if !unsafe { std::slice::from_raw_parts(shell.add(8), 0x38) }.iter().all(|&byte| byte == 0) {
            sv_core::startup_guard_log::observe_once("decoration constant shell", shell.addr() as u64, || {
                format!("decoration constant shell {shell:p} already has buffer fields; native constants published beside them")
            });
        }
        let mut published = CONSTANTS
            .lock()
            .ok()
            .context("decoration constants lock poisoned")?;
        if let Some(slot) = published
            .iter()
            .position(|entry| entry.title == owner.addr() || entry.shell == shell.addr())
        {
            // Recorded GPU uses retain their own leases; the new owner generation replaces the entry.
            sv_core::startup_guard_log::observe_once("decoration constants republished", owner.addr() as u64, || {
                format!("decoration constants published again for owner {owner:p} / shell {shell:p}; previous native entry replaced")
            });
            drop(published.swap_remove(slot));
        }
        published
            .try_reserve(1)
            .context("retain decoration owner")?;
        let source = unsafe { std::slice::from_raw_parts(source, CONSTANT_BYTES) };
        let buffer = with_startup_device(|instance, physical, device| {
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(
                limits.max_uniform_buffer_range as usize >= CONSTANT_BYTES,
                "decoration uniform exceeds device range"
            );
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    CONSTANT_BYTES as u64,
                    vk::BufferUsageFlags::UNIFORM_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            unsafe { buffer.write_full(source) }?;
            Ok(Arc::new(buffer))
        });
        let buffer = match buffer {
            Err(err) if allocation_refused(&err) => {
                eprintln!("SkylineVice decoration constant allocation refused: {err:#}");
                None
            }
            result => Some(result?),
        };
        let ready = buffer.is_some();
        published.push(DecorationConstants {
            image: image.addr(),
            title: owner.addr(),
            shell: shell.addr(),
            buffer,
            colors: None,
            pending_colors: None,
            depths: None,
        });
        eprintln!("SkylineVice decoration 0x90-byte constants backing present {ready}");
        Ok(u32::from(ready))
    })
    .unwrap_or(2)
}

/// 0 replays the legacy loop, 1 resumes at ELF 0649AD32 with all ten
/// constructor attempts retained, and 2 diagnoses invalid input.
///
/// # Safety
/// Called at ELF 0649ABB3 with the live published decoration owner in RBX,
/// after the original sizing scalars and before the original image loop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_decoration_colors(
    image: *const u8,
    title: *const u8,
) -> u32 {
    effect_bridge_result("startup decoration color mip chains", || {
        ensure!(!image.is_null() && !title.is_null(), "missing decoration color owner");
        let root = unsafe { image.add((*TITLE_ROOT_RVA)).cast::<*const u8>().read_unaligned() };
        if root != title {
            sv_core::startup_guard_log::observe_once("decoration colors title root", root as u64, || {
                format!("decoration colors for {title:p}, published root is {root:p}; the native registry is keyed by the live owner")
            });
        }
        let mut published = CONSTANTS
            .lock()
            .ok()
            .context("decoration resources lock poisoned")?;
        let Some(owner) = published
            .iter_mut()
            .find(|entry| entry.title == title.addr())
        else {
            return Ok(0);
        };
        // The native chains below are created as R8G8B8A8 SRGB/UNORM: engine formats 1D/1C.
        ensure!(
            unsafe { title.add(0xd0).cast::<[u8; 5]>().read_unaligned() } == [0x1d, 0x1c, 0x1c, 0x1c, 0x1c],
            "decoration color formats differ from the native RGBA8 chains"
        );
        let stock_colors = unsafe { title.add(0xe8).cast::<[usize; COLOR_COUNT]>().read_unaligned() };
        if stock_colors != [0; COLOR_COUNT] {
            sv_core::startup_guard_log::observe_once("decoration color slots occupied", stock_colors[0] as u64, || {
                format!("decoration color slots already hold {stock_colors:#x?}; native chains published")
            });
        }
        let colors = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut colors = std::array::from_fn(|_| None);
            for (slot, target) in colors.iter_mut().enumerate() {
                let part = slot % 5;
                let linear = vk::Format::R8G8B8A8_UNORM;
                let format = if part == 0 {
                    vk::Format::R8G8B8A8_SRGB
                } else {
                    linear
                };
                let clear = if part == 1 {
                    [0.5, 0.5, 1.0, 1.0]
                } else {
                    [0.0; 4]
                };
                let sampled_usage =
                    vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT;
                let usage = sampled_usage | vk::ImageUsageFlags::STORAGE;
                let formats = [format, linear];
                let flags = if format != linear {
                    vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE
                } else {
                    vk::ImageCreateFlags::empty()
                };
                let mut format_list =
                    vk::ImageFormatListCreateInfo::default().view_formats(&formats);
                let mut query = vk::PhysicalDeviceImageFormatInfo2::default()
                    .format(format)
                    .ty(vk::ImageType::TYPE_2D)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .flags(flags);
                if format != linear {
                    query = query.push_next(&mut format_list);
                }
                let mut properties = vk::ImageFormatProperties2::default();
                unsafe {
                    instance.get_physical_device_image_format_properties2(
                        physical,
                        &query,
                        &mut properties,
                    )
                }
                .context("query decoration color mip image support")?;
                let limits = properties.image_format_properties;
                ensure!(
                    limits.max_extent.width >= 2048
                        && limits.max_extent.height >= 2048
                        && limits.max_mip_levels >= COLOR_MIPS
                        && limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
                    "decoration color image exceeds device limits"
                );
                let mut image_formats =
                    vk::ImageFormatListCreateInfo::default().view_formats(&formats);
                let mut info = vk::ImageCreateInfo::default()
                    .flags(flags)
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: 2048,
                        height: 2048,
                        depth: 1,
                    })
                    .mip_levels(COLOR_MIPS)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED);
                if format != linear {
                    info = info.push_next(&mut image_formats);
                }
                let mut view_usage =
                    vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
                let view = vk::ImageViewCreateInfo::default()
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(COLOR_MIPS)
                            .layer_count(1),
                    )
                    .push_next(&mut view_usage);
                match unsafe { DefaultTexture::create_sampled(device, &memory, &info, view) } {
                    Ok(texture) => {
                        *target = Some(Arc::new(DecorationColor {
                            texture,
                            format,
                            storage_format: linear,
                            clear,
                        }))
                    }
                    Err(err) if allocation_refused(&err) => {
                        eprintln!("SkylineVice decoration color slot {slot} refused: {err:#}");
                    }
                    Err(err) => return Err(err),
                }
            }
            Ok(colors)
        })?;
        eprintln!(
            "SkylineVice decoration color mip chain results {:?}",
            colors.each_ref().map(Option::is_some)
        );
        owner.pending_colors = Some(colors);
        Ok(1)
    })
    .unwrap_or(2)
}

pub(crate) fn decoration_color(
    image: usize,
    title: usize,
    slot: usize,
) -> Result<Option<Arc<DecorationColor>>> {
    let published = CONSTANTS
        .lock()
        .ok()
        .context("decoration resources lock poisoned")?;
    let owner = published
        .iter()
        .find(|entry| entry.title == title)
        .context("missing decoration resources owner")?;
    ensure!(
        owner.image == image,
        "decoration color bind generation changed"
    );
    let colors = owner
        .colors
        .as_ref()
        .context("decoration colors have not been prepared")?;
    Ok(colors
        .get(slot)
        .context("invalid decoration color slot")?
        .clone())
}

/// The consuming recording must keep the returned lease until GPU retirement.
pub(crate) fn decoration_constants(image: usize, title: usize) -> Result<Option<Arc<OwnedBuffer>>> {
    let published = CONSTANTS
        .lock()
        .ok()
        .context("decoration constants lock poisoned")?;
    let owner = published
        .iter()
        .find(|entry| entry.title == title)
        .context("missing decoration constants owner")?;
    ensure!(
        owner.image == image,
        "decoration constants bind generation changed"
    );
    Ok(owner.buffer.clone())
}

/// Release at ELF 0649A3A6. The original code still runs its matching shell
/// destructor and frees the owner. Previously recorded GPU uses retain a lease.
///
/// # Safety
/// The title owner has quiesced CPU readers and its original shell still
/// occupies +0x678 at this checked destructor site.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_decoration_resources(
    image: *const u8,
    owner: *const u8,
) -> bool {
    effect_bridge_result("retire decoration resources", || {
        ensure!(
            !image.is_null() && !owner.is_null(),
            "missing decoration teardown owner"
        );
        let mut published = CONSTANTS
            .lock()
            .ok()
            .context("decoration constants lock poisoned")?;
        let Some(slot) = published
            .iter()
            .position(|entry| entry.title == owner.addr())
        else {
            return Ok(());
        };
        let entry = &published[slot];
        let shell = unsafe { owner.add(CONSTANT_ROOT).cast::<usize>().read_unaligned() };
        if entry.shell != shell {
            sv_core::startup_guard_log::observe_once("decoration constants retire shell", shell as u64, || {
                format!("decoration owner {owner:p} retires with shell {shell:#x}, native entry recorded {:#x}; retired by owner", entry.shell)
            });
        }
        drop(published.swap_remove(slot));
        let _ = skylinevice_decoration_resources_owner.compare_exchange(
            owner.addr(),
            0,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
        Ok(())
    })
    .is_some()
}

struct MipView {
    device: Device,
    view: vk::ImageView,
    backing: usize,
    mip: u32,
}

impl Drop for MipView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

pub(crate) struct HiZFamily {
    // All per-level aliases drop before any backing image.
    levels: Vec<MipView>,
    backings: [DefaultTexture; 3],
    pub(crate) format: vk::Format,
}

impl HiZFamily {
    pub(crate) fn level(&self, logical_level: usize) -> Option<(vk::Image, vk::ImageView, u32)> {
        let level = self.levels.get(logical_level)?;
        Some((self.backings[level.backing].image(), level.view, level.mip))
    }

    fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        edge: u32,
        logical_mips: u32,
        format: vk::Format,
    ) -> Result<Self> {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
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
        .context("query decoration HiZ image support")?;
        let base_mips = (edge / 4).trailing_zeros() + 1;
        ensure!(
            base_mips + 2 == logical_mips
                && properties.max_extent.width >= edge / 4
                && properties.max_extent.height >= edge / 4
                && properties.max_mip_levels >= base_mips,
            "decoration HiZ extent or mip chain exceeds device limits"
        );
        let range = |mip: u32, count: u32| {
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(mip)
                .level_count(count)
                .layer_count(1)
        };
        let create = |edge, mips| unsafe {
            DefaultTexture::create_sampled(
                device,
                &memory,
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: edge,
                        height: edge,
                        depth: 1,
                    })
                    .mip_levels(mips)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                vk::ImageViewCreateInfo::default()
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(range(0, mips)),
            )
        };
        // 08D4E530 creates the quarter-size mip chain. The logical 2×2
        // and 1×1 levels use independent packed 1×1 backing textures.
        let backings = [create(edge / 4, base_mips)?, create(1, 1)?, create(1, 1)?];
        let mut levels = Vec::new();
        levels
            .try_reserve_exact(logical_mips as usize)
            .context("allocate decoration HiZ view list")?;
        for logical in 0..logical_mips {
            let (backing, mip) = if logical < base_mips {
                (0, logical)
            } else {
                (1 + (logical - base_mips) as usize, 0)
            };
            let view = unsafe {
                device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(backings[backing].image())
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(format)
                        .subresource_range(range(mip, 1)),
                    None,
                )
            }
            .context("create decoration HiZ level view")?;
            levels.push(MipView {
                device: device.clone(),
                view,
                backing,
                mip,
            });
        }
        Ok(Self {
            levels,
            backings,
            format,
        })
    }
}

pub(crate) struct DecorationDepth {
    pub(crate) attachment: SceneAttachment,
    pub(crate) hiz: [HiZFamily; 2],
}

/// 0 replays the legacy loop. 1 resumes at ELF 0649AEE8 after the five depth
/// groups. 2 diagnoses invalid input. 3 reports the original allocator
/// assertion path for missing required depth/HiZ backing.
///
/// # Safety
/// Called at ELF 0649AD32 with the live, checked title owner in RBX. The
/// color prefix must have completed on this generation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_decoration_depth(
    image: *const u8,
    title: *const u8,
) -> u32 {
    effect_bridge_result("startup decoration depth and HiZ", || {
        ensure!(!image.is_null() && !title.is_null(), "missing decoration depth owner");
        let root = unsafe { image.add((*TITLE_ROOT_RVA)).cast::<*const u8>().read_unaligned() };
        if root != title {
            sv_core::startup_guard_log::observe_once("decoration depth title root", root as u64, || {
                format!("decoration depth for {title:p}, published root is {root:p}; the native registry is keyed by the live owner")
            });
        }
        let mut published = CONSTANTS
            .lock()
            .ok()
            .context("decoration resources lock poisoned")?;
        let Some(owner) = published
            .iter_mut()
            .find(|entry| entry.title == title.addr())
        else {
            return Ok(0);
        };
        // The depth groups complete the native color set and are created as engine format 0x14.
        ensure!(
            owner.pending_colors.is_some() && unsafe { title.add(0xe1).read() } == 0x14,
            "decoration depth needs the native color prefix and engine depth format 0x14"
        );
        let stock_depths = unsafe { title.add(0x138).cast::<[usize; 10]>().read_unaligned() };
        if stock_depths != [0; 10] {
            sv_core::startup_guard_log::observe_once("decoration depth slots occupied", stock_depths[0] as u64, || {
                format!("decoration depth slots already hold {stock_depths:#x?}; native depth groups published")
            });
        }
        let depths = with_startup_device(|instance, physical, device| {
            let mut depths = Vec::new();
            depths
                .try_reserve_exact(5)
                .context("allocate decoration depth groups")?;
            for index in 0..5 {
                let edge = 2048 >> index;
                let logical_mips = 12 - index;
                let attachment = unsafe {
                    SceneAttachment::create(
                        instance,
                        physical,
                        device,
                        TitleAttachmentDesc {
                            extent: vk::Extent2D {
                                width: edge,
                                height: edge,
                            },
                            layers: 1,
                            kind: 1,
                            format: 0x14,
                            layout_request: 0xff,
                            sample_mode: 0,
                            mip_levels: 1,
                            options: 0x0101,
                            option_byte: 2,
                            usage_flags: 0x148,
                            clear: StartupClear::Depth(0.0),
                        },
                    )
                }?;
                // Requests 08D4E480 with kind 0 and kind 1 in that order.
                // Engine format 0x11 -> hardware 0x3E, 0x03 -> 0x4B.
                let hiz = [
                    HiZFamily::create(
                        instance,
                        physical,
                        device,
                        edge,
                        logical_mips,
                        vk::Format::R32G32_UINT,
                    )?,
                    HiZFamily::create(
                        instance,
                        physical,
                        device,
                        edge,
                        logical_mips,
                        vk::Format::R32G32B32A32_UINT,
                    )?,
                ];
                depths.push(DecorationDepth { attachment, hiz });
            }
            Ok(depths)
        });
        let depths = match depths {
            Err(err) if allocation_refused(&err) => {
                eprintln!("SkylineVice decoration depth backing allocation refused: {err:#}");
                return Ok(3);
            }
            result => result?,
        };
        owner.depths = Some(Arc::new(depths));
        owner.colors = owner.pending_colors.take();
        skylinevice_decoration_resources_owner.store(title.addr(), Ordering::Release);
        eprintln!("SkylineVice initialized five decoration depth groups and ten HiZ families");
        Ok(1)
    })
    .unwrap_or(2)
}

pub(crate) fn decoration_depths(image: usize, title: usize) -> Result<Arc<Vec<DecorationDepth>>> {
    let published = CONSTANTS
        .lock()
        .ok()
        .context("decoration resources lock poisoned")?;
    let owner = published
        .iter()
        .find(|entry| entry.title == title)
        .context("missing decoration resources owner")?;
    ensure!(
        owner.image == image,
        "decoration depth bind generation changed"
    );
    owner
        .depths
        .as_ref()
        .cloned()
        .context("decoration depths are not prepared")
}
