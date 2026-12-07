//! Native startup owners for the mode-two DepthOfField receiver at ELF 040253B6.
//! The stock descriptor, file parser, declaration, readiness AND and shell
//! teardown run in their original order. Render consumers retain an Arc.

use crate::vk_device::with_startup_device;
use sv_vkcore::startup_default_textures::DefaultTexture;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

#[path = "startup_row179_lens/recipes.rs"]
mod recipes;

const PE_SHIFT: usize = 0x10000;
static RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179LensReceiver"));
static INDIRECT_TEMPLATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179LensIndirectTemplate"));
const TECHNIQUES: [u32; 20] = [
    0xc7452a9f, 0x3ffc6f68, 0x8d6711bd, 0xfb6b2f09, 0xa14546c2, 0xc4cdbdc4, 0x0eb93c24, 0x97d0ed9a,
    0xc2f5a810, 0x66f01c2e, 0xdb2f983c, 0x4c3dfa98, 0xd8d76728, 0x9a392097, 0xe8224959, 0x8ca71c03,
    0x4e9de2f2, 0x37b58307, 0x56644186, 0x9b9e45ae,
];
const CONSTANTS: [u32; 12] = [
    0x5db26bd0, 0x4be62ca1, 0x93c8f379, 0x9e4562cb, 0xe44a67bc, 0xd4603b13, 0x4bf604e8, 0x47246c95,
    0x9b2afc72, 0x7834958f, 0x07f0dbaa, 0x1b6865ef,
];
const TEXTURES: [u32; 6] = [
    0xa7054841, 0x0fb9ad14, 0x1b53649f, 0xa53ea3fc, 0xd2ab672a, 0x2640281c,
];
const BLOCKS: [u32; 3] = [0x360e82a2, 0x8e8458a3, 0x5c3f7e7a];

struct ImageSpec {
    offset: usize,
    format: vk::Format,
    width: u32,
    height: u32,
    attachment: bool,
    storage: bool,
}

pub(crate) struct LensImage {
    pub(crate) allocation: DefaultTexture,
    pub(crate) extent: vk::Extent2D,
}

pub(crate) struct LensImageView(Device, pub(crate) vk::ImageView);

impl Drop for LensImageView {
    fn drop(&mut self) {
        unsafe { self.0.destroy_image_view(self.1, None) };
    }
}

pub(crate) struct LensBuffer {
    pub(crate) allocation: OwnedBuffer,
    pub(crate) bytes: u64,
}

impl LensBuffer {
    pub(crate) fn full_view(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.allocation.handle())
            .range(self.bytes)
    }
}

pub(crate) struct LensResources {
    image: usize,
    receiver: usize,
    pub(crate) readiness: Option<Arc<EffectReadiness>>,
    // Alias fields drop before their images. Buffer aliases are full ranges.
    pub(crate) storage_images: [Option<LensImageView>; 7],
    // Original subobject offsets 20, 28, 18, 00, 08, 30, 38, 48, 40.
    pub(crate) images: [Option<LensImage>; 9],
    // Original subobject offsets A0, A8, F0.
    pub(crate) buffers: [Option<LensBuffer>; 3],
    pub(crate) quad: [Option<LensBuffer>; 2],
    pub(crate) recipes: Mutex<Option<Arc<recipes::DepthOfFieldRecipes>>>,
    phase: u8,
}

static LENS: Mutex<Option<Arc<LensResources>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_depth_of_field_native: AtomicU8 = AtomicU8::new(0);

unsafe fn load<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

unsafe fn store<T: Copy>(base: *mut u8, offset: usize, value: T) {
    unsafe { base.add(offset).cast::<T>().write_unaligned(value) };
}

unsafe fn receiver(image: *const u8) -> usize {
    unsafe { load::<usize>(image, (*RECEIVER) + PE_SHIFT) }
}

fn nullable<T>(result: Result<T>) -> Result<Option<T>> {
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
            eprintln!("SkylineVice DepthOfField allocation returned null: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// 0 replays the stock lookup and reflection, 1 means hit and reflection true,
/// 3 hit and reflection false, 4 real catalog miss, and 2 diagnoses mismatch.
/// The gateway supplies the original platform-policy predicate and keeps the
/// stock effect pointer zero on the native route.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_depth_of_field(
    image: *const u8,
    sub: *mut u8,
    policy: u32,
) -> u32 {
    effect_bridge_result("startup DepthOfField reflection", || {
        ensure!(
            !image.is_null() && !sub.is_null() && policy <= 1,
            "invalid constructor arguments"
        );
        let root = unsafe { receiver(image) };
        if root == 0 || root.checked_add(8) != Some(sub.addr()) {
            return Ok(0);
        }
        let root_ptr = sub.wrapping_sub(8);
        ensure!(
            unsafe { load::<u32>(root_ptr, 0x128) == 2 },
            "unsupported DepthOfField mode"
        );
        let catalog = full_effects()?;
        let readiness = catalog
            .contains_effect("DepthOfField")
            .then(|| catalog.prepare_effect("DepthOfField"))
            .transpose()?;
        let mut active = LENS
            .lock()
            .map_err(|_| anyhow::anyhow!("DepthOfField lock poisoned"))?;
        ensure!(active.is_none(), "DepthOfField receiver already active");
        let mut status = 4;
        if let Some(readiness) = &readiness {
            let effect = readiness
                .effect("DepthOfField")
                .context("missing mounted DepthOfField")?;
            let bytes = readiness.catalog().bytes();
            ensure!(
                effect.ordinal == 47
                    && effect.techniques.len() == 20
                    && effect.passes.len() == 30
                    && name_hash(&bytes[effect.name.clone()]) == 0xd812aebc,
                "unexpected mounted DepthOfField shape"
            );
            let mut selectors = [u8::MAX; 20];
            for (slot, key) in selectors.iter_mut().zip(TECHNIQUES) {
                if let Some(t) = effect
                    .techniques
                    .iter()
                    .find(|t| name_hash(&bytes[t.name.clone()]) == key)
                {
                    *slot = u8::try_from(t.ordinal).context("DepthOfField selector overflow")?;
                }
            }
            unsafe { store(sub, 0xb0, selectors) };
            status = 3;
            if !selectors.contains(&u8::MAX) {
                let mut complete = true;
                for (offset, class, hashes) in [
                    (0xc4, 0, CONSTANTS.as_slice()),
                    (0xe2, 1, TEXTURES.as_slice()),
                    (0xdc, 3, BLOCKS.as_slice()),
                ] {
                    for (i, &hash) in hashes.iter().enumerate() {
                        let value = catalog
                            .semantics()
                            .lookup(class, hash)
                            .map_or(0, |id| id.value());
                        unsafe { store(sub, offset + i * 2, value) };
                        complete &= value != 0;
                    }
                    if !complete {
                        break;
                    }
                }
                let count =
                    |slot: usize| effect.techniques[usize::from(selectors[slot])].word >> 24;
                if complete
                    && catalog.semantics().rich_size(3, BLOCKS[1]) == Some(64)
                    && count(15) == 1
                    && count(3) == 1 + 2 * (1 - policy)
                {
                    status = 1;
                }
            }
        }
        unsafe { store(sub, 0xf8, 0usize) };
        *active = Some(Arc::new(LensResources {
            image: image.addr(),
            receiver: root,
            readiness,
            storage_images: Default::default(),
            images: Default::default(),
            buffers: Default::default(),
            quad: Default::default(),
            recipes: Mutex::new(None),
            phase: 0,
        }));
        skylinevice_startup_depth_of_field_native.store(1, Ordering::Release);
        eprintln!("SkylineVice DepthOfField mounted lookup/reflection status={status}");
        Ok(status)
    })
    .unwrap_or(2)
}

fn create_image(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    spec: &ImageSpec,
) -> Result<Option<LensImage>> {
    if spec.width == 0 || spec.height == 0 {
        return Ok(None);
    }
    let mut usage = vk::ImageUsageFlags::SAMPLED;
    if spec.storage {
        usage |= vk::ImageUsageFlags::STORAGE;
    }
    if spec.attachment {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    let properties = unsafe {
        instance.get_physical_device_image_format_properties(
            physical,
            spec.format,
            vk::ImageType::TYPE_2D,
            vk::ImageTiling::OPTIMAL,
            usage,
            vk::ImageCreateFlags::empty(),
        )
    }
    .with_context(|| format!("unsupported DepthOfField image +{:#x}", spec.offset))?;
    ensure!(
        spec.width <= properties.max_extent.width && spec.height <= properties.max_extent.height,
        "DepthOfField extent exceeds device limits"
    );
    let info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(spec.format)
        .extent(vk::Extent3D {
            width: spec.width,
            height: spec.height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(usage);
    let extent = vk::Extent2D {
        width: spec.width,
        height: spec.height,
    };
    Ok(nullable(unsafe {
        DefaultTexture::create_sampled(device, memory, &info, view_info(spec.format))
    })?
    .map(|allocation| LensImage { allocation, extent }))
}

fn view_info(format: vk::Format) -> vk::ImageViewCreateInfo<'static> {
    vk::ImageViewCreateInfo::default()
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
        )
}

fn create_buffer(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    bytes: u64,
    usage: vk::BufferUsageFlags,
    source: Option<&[u8]>,
) -> Result<Option<LensBuffer>> {
    let properties = if source.is_some() {
        vk::MemoryPropertyFlags::HOST_VISIBLE
    } else {
        vk::MemoryPropertyFlags::DEVICE_LOCAL
    };
    nullable((|| -> Result<LensBuffer> {
        let mut allocation =
            unsafe { OwnedBuffer::allocate(device, memory, bytes, usage, properties) }?;
        if let Some(source) = source {
            unsafe { allocation.write_full(source) }?;
        }
        Ok(LensBuffer { allocation, bytes })
    })())
}

/// 0 replays stock, 1/3 return AL=true/false, 2 diagnoses mismatch,
/// 4 diagnoses a null image before full-view dereference, and 5 takes the original null buffer-view assertion.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_allocate_startup_depth_of_field(
    image: *const u8,
    sub: *const u8,
    site: usize,
    width: u32,
    height: u32,
) -> u32 {
    effect_bridge_result("startup DepthOfField resource group", || {
        ensure!(
            !image.is_null() && !sub.is_null(),
            "missing image or receiver"
        );
        let mut active = LENS
            .lock()
            .map_err(|_| anyhow::anyhow!("DepthOfField lock poisoned"))?;
        let Some(owner) = active.as_mut().filter(|owner| {
            owner.image == image.addr() && owner.receiver.checked_add(8) == Some(sub.addr())
        }) else {
            return Ok(0);
        };
        let owner = Arc::get_mut(owner).context("DepthOfField constructor already has readers")?;
        // Stock 025CFE70 stores the tile size between the extent and the tile counts.
        let [w, h, tile_size, cols, rows, dwords_per_entry, entries] =
            unsafe { load::<[u32; 7]>(sub, 0x100) };
        let variant = unsafe { load::<u8>(sub, 0x11c) };
        ensure!(
            w <= u32::from(u16::MAX)
                && h <= u32::from(u16::MAX)
                && tile_size == 24
                && cols == w.div_ceil(tile_size)
                && rows == h.div_ceil(tile_size)
                && dwords_per_entry == 4
                && entries as u64 == 9 * u64::from(cols) * u64::from(rows)
                && variant == 0,
            "invalid DepthOfField extent or tile layout at {site:#x}: {w}x{h}, tile={tile_size}, grid={cols}x{rows}, dwords={dwords_per_entry}, entries={entries}, variant={variant}"
        );
        with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            match site {
                _ if site == sv_core::sym!("CreateRetailDepthOfFieldImageRoots") => {
                    ensure!(
                        owner.phase == 0 && width == w && height == h,
                        "unexpected DepthOfField root input"
                    );
                    let rgb = vk::Format::B10G11R11_UFLOAT_PACK32;
                    let specs = [
                        (0x20, rgb, w, h, true, true),
                        (0x28, rgb, w, h, true, true),
                        (0x18, vk::Format::R16_SFLOAT, w, h, true, true),
                        (0x00, vk::Format::R32_SFLOAT, w, h, true, false),
                        (0x08, vk::Format::R16G16B16A16_SFLOAT, w, h, true, false),
                        (0x30, rgb, cols, h, true, true),
                        (0x38, rgb, w.div_ceil(8), h.div_ceil(8), false, true),
                        (0x48, rgb, cols, rows, false, true),
                        (0x40, rgb, cols, rows, false, true),
                    ];
                    for (out, (offset, format, width, height, attachment, storage)) in
                        owner.images.iter_mut().zip(specs)
                    {
                        ensure!(
                            unsafe { load::<usize>(sub, offset) == 0 },
                            "stock DepthOfField image already bound"
                        );
                        *out = create_image(
                            instance,
                            physical,
                            device,
                            &memory,
                            &ImageSpec {
                                offset,
                                format,
                                width,
                                height,
                                attachment,
                                storage,
                            },
                        )?;
                    }
                    owner.phase = 1;
                    eprintln!("SkylineVice DepthOfField roots {w}x{h} tiles={cols}x{rows} allocated={}/9", owner.images.iter().flatten().count());
                    Ok(
                        if owner
                            .images
                            .iter()
                            .enumerate()
                            .all(|(slot, image)| slot == 3 || image.is_some())
                        {
                            1
                        } else {
                            3
                        },
                    )
                }
                _ if site == sv_core::sym!("CreateRetailDepthOfFieldIndirectAndTileBuffers") => {
                    ensure!(owner.phase == 1, "DepthOfField buffer order");
                    owner.phase = 2;
                    if entries == 0 {
                        return Ok(3);
                    }
                    let source = unsafe {
                        std::slice::from_raw_parts(image.add(PE_SHIFT + (*INDIRECT_TEMPLATE)), 80)
                    };
                    let sizes = [128_u64, 80, u64::from(entries) * 16];
                    let max = unsafe { instance.get_physical_device_properties(physical) }
                        .limits
                        .max_storage_buffer_range;
                    for (i, bytes) in sizes.into_iter().enumerate() {
                        ensure!(
                            bytes <= u64::from(max),
                            "DepthOfField full buffer range exceeds device limit"
                        );
                        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
                        if i < 2 {
                            usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
                        }
                        owner.buffers[i] = create_buffer(
                            device,
                            &memory,
                            bytes,
                            usage,
                            (i == 1).then_some(source),
                        )?;
                    }
                    Ok(if owner.buffers.iter().all(Option::is_some) {
                        1
                    } else {
                        3
                    })
                }
                _ if site == sv_core::sym!("CreateRetailDepthOfFieldWritableViews") => {
                    ensure!(owner.phase == 2, "DepthOfField view order");
                    let rgb = vk::Format::B10G11R11_UFLOAT_PACK32;
                    for (slot, (root, format)) in [
                        (0, rgb),
                        (1, rgb),
                        (5, rgb),
                        (6, rgb),
                        (8, rgb),
                        (7, rgb),
                        (2, vk::Format::R16_SFLOAT),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let Some(root) = &owner.images[root] else {
                            return Ok(4);
                        };
                        owner.storage_images[slot] = nullable(
                            unsafe {
                                device.create_image_view(
                                    &view_info(format).image(root.allocation.image()),
                                    None,
                                )
                            }
                            .context("create DepthOfField writable view"),
                        )?
                        .map(|handle| LensImageView(device.clone(), handle));
                    }
                    if owner.buffers.iter().any(Option::is_none) {
                        return Ok(5);
                    }
                    owner.phase = 3;
                    eprintln!("SkylineVice DepthOfField writable views allocated={}/7; three full buffer ranges", owner.storage_images.iter().flatten().count());
                    Ok(if owner.storage_images.iter().all(Option::is_some) {
                        1
                    } else {
                        3
                    })
                }
                _ => anyhow::bail!("unknown DepthOfField resource site {site:#x}"),
            }
        })
    })
    .unwrap_or(2)
}

/// The original 0x40 shells and declaration stay stock. The gateway passes
/// RBX (stock quad), RDI (shell), R8 (source descriptor), and the call site.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_depth_of_field_quad(
    image: *const u8,
    quad: *const u8,
    shell: *const u8,
    desc: *const u8,
    site: usize,
) -> u32 {
    effect_bridge_result("startup DepthOfField quad", || {
        let mut active = LENS
            .lock()
            .map_err(|_| anyhow::anyhow!("DepthOfField lock poisoned"))?;
        let Some(owner) = active.as_mut().filter(|o| {
            o.image == image.addr() && o.receiver.checked_add(0x180) == Some(quad.addr())
        }) else {
            return Ok(0);
        };
        let owner = Arc::get_mut(owner).context("DepthOfField quad already has readers")?;
        let (i, bytes, usage) = match site {
            _ if site == sv_core::sym!("UploadRetailDepthOfFieldQuadVertexSpan") => (0, 80_u64, vk::BufferUsageFlags::VERTEX_BUFFER),
            _ if site == sv_core::sym!("UploadRetailDepthOfFieldQuadIndexSpan") => (1, 8, vk::BufferUsageFlags::INDEX_BUFFER),
            _ => anyhow::bail!("unexpected DepthOfField quad site"),
        };
        ensure!(
            owner.phase == 3 + i as u8
                && !shell.is_null()
                && !desc.is_null()
                && unsafe {
                    load::<usize>(quad, 8 + 8 * i) == shell.addr()
                        && load::<u64>(desc, 8) == bytes
                        && load::<u32>(shell, 8) == 0
                },
            "invalid DepthOfField quad constructor inputs"
        );
        let source = unsafe { load::<*const u8>(desc, 0) };
        ensure!(!source.is_null(), "DepthOfField quad source missing");
        let source = unsafe { std::slice::from_raw_parts(source, bytes as usize) };
        owner.quad[i] = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            create_buffer(device, &memory, bytes, usage, Some(source))
        })?;
        owner.phase += 1;
        eprintln!(
            "SkylineVice DepthOfField quad site={site:#x} bytes={bytes} allocated={}",
            owner.quad[i].is_some()
        );
        Ok(if owner.quad[i].is_some() { 1 } else { 3 })
    })
    .unwrap_or(2)
}

pub(crate) fn depth_of_field_resources(image: usize) -> Option<Arc<LensResources>> {
    LENS.lock()
        .ok()?
        .as_ref()
        .filter(|o| o.image == image && o.phase == 5)
        .cloned()
}

/// Drop publication before stock frees the containing receiver. Frame-held
/// Arcs continue to own their views, images and buffers until submission retires.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_depth_of_field(image: *const u8) -> u32 {
    effect_bridge_result("retire startup DepthOfField", || {
        ensure!(!image.is_null(), "null image for DepthOfField retirement");
        let mut active = LENS
            .lock()
            .map_err(|_| anyhow::anyhow!("DepthOfField lock poisoned"))?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr() && owner.receiver == unsafe { receiver(image) },
            "DepthOfField retirement receiver mismatch"
        );
        let retired = active.take();
        skylinevice_startup_depth_of_field_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(0)
    })
    .unwrap_or(2)
}
