//! Autofocus resources and the distinct main postfx registration in row 179.

#[path = "startup_main_postfx_warmup.rs"]
pub(crate) mod warmup;

use crate::vk_device::with_startup_device;
use sv_vkcore::startup_default_textures::DefaultTexture;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_output::startup_row180_passtables::{EffectMount, publish_retained};
use crate::startup_effect_semantics::SemanticId;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::ffi::CStr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const AUTOFOCUS_ROOT: usize = 0x0c32_f240;
const AUTOFOCUS_FIELDS: usize = 0xc0;
const AUTOFOCUS_EFFECT: &str = "Autofocus";
const AUTOFOCUS_WORDS: [(u8, u32); 7] = [
    (0, 0xe69c0a08),
    (0, 0x11483f04),
    (1, 0xa64759a2),
    (1, 0xb0dca86a),
    (1, 0x0717a23b),
    (1, 0x63471062),
    (3, 0xa9103215),
];
const MAIN_ROOT: usize = 0x0bf1_e708;
const MAIN_SELECTOR: usize = 0x0a92_ccda;
const MAIN_PHASE: usize = 0x0bf1_e700;
const MAIN_EFFECT: &str = "postfx";
const MAIN_WORDS: [(u8, u32); 33] = [
    (0, 0x8af09953),
    (3, 0x4ee7c63f),
    (3, 0x67716450),
    (3, 0x319c667f),
    (0, 0x264ae937),
    (0, 0xf1c91ae3),
    (1, 0xe9ad7a01),
    (0, 0x4453e49c),
    (0, 0xbf940e94),
    (0, 0xe2184fed),
    (0, 0xa7b35b24),
    (0, 0x16880484),
    (0, 0xd5b8a0fd),
    (0, 0x3800876f),
    (0, 0x7d7406a6),
    (0, 0x87e044c1),
    (0, 0xe84c85a0),
    (0, 0x18f666f3),
    (0, 0x8457cde9),
    (0, 0xc90a574d),
    (0, 0x77b734a8),
    (1, 0x512c4be0),
    (0, 0x8c7dcc95),
    (0, 0x76d7e92b),
    (0, 0x723a07e6),
    (0, 0x336e3612),
    (0, 0xe34dd70e),
    (0, 0xadfa3735),
    (0, 0xeaaca5df),
    (0, 0xe8676fc2),
    (0, 0x0c2e06eb),
    (0, 0xd06be418),
    (1, 0xc22275c3),
];

pub(crate) struct AutofocusImage {
    storage: Option<AutofocusStorageView>,
    texture: DefaultTexture,
}

struct AutofocusStorageView {
    device: Device,
    handle: vk::ImageView,
}

impl Drop for AutofocusStorageView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.handle, None) };
    }
}

impl AutofocusImage {
    pub(crate) fn image(&self) -> vk::Image {
        self.texture.image()
    }

    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.texture.sampled_view()
    }

    pub(crate) fn storage_view(&self) -> Option<vk::ImageView> {
        self.storage.as_ref().map(|alias| alias.handle)
    }
}

pub(crate) struct Autofocus {
    image: usize,
    receiver: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) textures: [Option<AutofocusImage>; 2],
    pub(crate) buffers: [Option<OwnedBuffer>; 5],
}

pub(crate) struct MainPostfx {
    image: usize,
    mount: EffectMount,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) semantics: [Option<SemanticId>; MAIN_WORDS.len()],
    pub(crate) warmup: Mutex<Option<Arc<warmup::MainPostfxWarmup>>>,
}

static AUTOFOCUS: Mutex<Option<Arc<Autofocus>>> = Mutex::new(None);
static MAIN_POSTFX: Mutex<Option<Arc<MainPostfx>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_autofocus_native: AtomicU8 = AtomicU8::new(0);
#[unsafe(no_mangle)]
pub static skylinevice_startup_main_postfx_native: AtomicU8 = AtomicU8::new(0);

fn nullable<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(resource) => Ok(Some(resource)),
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
            eprintln!("SkylineVice Autofocus allocation refused: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn autofocus_image(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    width: u32,
    height: u32,
) -> Result<Option<AutofocusImage>> {
    if width == 0 || height == 0 {
        return Ok(None);
    }
    let format = vk::Format::R16G16B16A16_SFLOAT;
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
    .context("Autofocus RGBA16F storage and sampling are unsupported")?;
    ensure!(
        width <= properties.max_extent.width && height <= properties.max_extent.height,
        "Autofocus dimensions exceed device limits"
    );
    let image = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format)
        .extent(vk::Extent3D {
            width,
            height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(usage);
    let view = vk::ImageViewCreateInfo::default()
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
        );
    let Some(texture) =
        nullable(unsafe { DefaultTexture::create_sampled(device, memory, &image, view) })?
    else {
        return Ok(None);
    };
    let storage = nullable(
        unsafe { device.create_image_view(&view.image(texture.image()), None) }
            .context("create Autofocus writable alias"),
    )?
    .map(|handle| AutofocusStorageView {
        device: device.clone(),
        handle,
    });
    Ok(Some(AutofocusImage { storage, texture }))
}

/// 0 replays the lookup, 1 or 3 rejoins the original caller with native
/// true or false in AL, 2 diagnoses an unsupported producer, and 4 takes the
/// original null-root full-view diagnostic rather than returning false.
///
/// # Safety
/// At 04025313 only. The mapped image, RDI receiver and RSI input record
/// are the original stock allocations for the current constructor.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_autofocus(
    image: *const u8,
    receiver: *mut u8,
    inputs: *const u8,
) -> u32 {
    effect_bridge_result("startup Autofocus", || {
        ensure!(
            !image.is_null() && !receiver.is_null() && !inputs.is_null(),
            "missing Autofocus producer"
        );
        let parent = unsafe { image.add(AUTOFOCUS_ROOT).cast::<usize>().read_unaligned() };
        ensure!(
            parent.checked_add(AUTOFOCUS_FIELDS) == Some(receiver.addr()),
            "foreign Autofocus receiver"
        );
        for offset in [0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58] {
            ensure!(
                unsafe { receiver.add(offset).cast::<usize>().read_unaligned() } == 0,
                "Autofocus has an existing resource at +{offset:#x}"
            );
        }
        let full = full_effects()?;
        if !full.contains_effect(AUTOFOCUS_EFFECT) {
            return Ok(0);
        }
        let readiness = full.prepare_effect(AUTOFOCUS_EFFECT)?;
        let effect = readiness
            .effect(AUTOFOCUS_EFFECT)
            .context("missing mounted Autofocus")?;
        ensure!(
            effect.ordinal == 3 && effect.techniques.len() == 2 && effect.passes.len() == 4,
            "unexpected Autofocus declaration"
        );
        let bytes = readiness.catalog().bytes();
        let selectors = [0x3f4a9829, 0xc63a7e54].map(|hash| {
            effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                .map_or(0xff, |row| row.ordinal as u8)
        });
        let mut active = AUTOFOCUS.lock().ok().context("Autofocus lock poisoned")?;
        ensure!(active.is_none(), "Autofocus published before retirement");
        let mut publish = |textures, buffers, outcome| {
            *active = Some(Arc::new(Autofocus {
                image: image.addr(),
                receiver: receiver.addr(),
                readiness: Arc::clone(&readiness),
                textures,
                buffers,
            }));
            skylinevice_startup_autofocus_native.store(1, Ordering::Release);
            Ok(outcome)
        };
        let mut fail_lookup = || publish([None, None], std::array::from_fn(|_| None), 3);
        unsafe { receiver.cast::<[u8; 2]>().write(selectors) };
        if selectors.contains(&0xff) {
            return fail_lookup();
        }
        let words = AUTOFOCUS_WORDS.map(|(class, hash)| full.semantics().lookup(class, hash));
        for (index, word) in words.into_iter().enumerate() {
            unsafe {
                receiver
                    .add(2 + 2 * index)
                    .cast::<u16>()
                    .write_unaligned(word.map_or(0, SemanticId::value))
            };
            if word.is_none() && index != 5 {
                return fail_lookup();
            }
        }
        let input_word = |offset| unsafe { inputs.add(offset).cast::<u32>().read_unaligned() };
        let [tiles_x, tiles_y, block, width, height] =
            [0xd0, 0xd4, 0xd8, 0xe0, 0xe4].map(input_word);
        ensure!(
            block == 16 && tiles_x == width.div_ceil(16) && tiles_y == height.div_ceil(16),
            "Autofocus engine tiling changed"
        );
        let [regions_x, regions_y] = [tiles_x, tiles_y].map(|n| n.div_ceil(16));
        ensure!(
            u16::try_from(regions_x).is_ok() && u16::try_from(regions_y).is_ok(),
            "Autofocus image dimensions overflow the stock fields"
        );
        unsafe {
            receiver
                .add(0xc4)
                .cast::<[u32; 5]>()
                .write_unaligned([regions_x, regions_y, tiles_x, tiles_y, block]);
            receiver.add(0x60).cast::<u32>().write_unaligned(1);
        }

        let (textures, buffers, outcome) = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let textures = [
                autofocus_image(instance, physical, device, &memory, regions_x, regions_y)?,
                autofocus_image(instance, physical, device, &memory, 1, 1)?,
            ];
            let mut buffers = std::array::from_fn(|_| None);
            if textures
                .iter()
                .any(|slot| slot.as_ref().is_none_or(|image| image.storage.is_none()))
            {
                return Ok((textures, buffers, 3));
            }
            // Stock writes these prefixes and leaves the trailing padding in
            // the stack records unspecified. The native backing does likewise.
            let seed = [90.0f32, 0.0].map(f32::to_le_bytes);
            let mut parameters = [0u8; 0x28];
            parameters[4..8].copy_from_slice(&35.0f32.to_le_bytes());
            parameters[8..12].copy_from_slice(&0x400c0000u32.to_le_bytes());
            parameters[0x20..0x24].copy_from_slice(&0x3d2aaaabu32.to_le_bytes());
            parameters[0x24..0x28].copy_from_slice(&16.0f32.to_le_bytes());
            for (index, slot) in buffers.iter_mut().enumerate() {
                let (size, data): (u64, &[u8]) = if index == 0 {
                    (16, seed.as_flattened())
                } else {
                    (48, &parameters)
                };
                *slot = nullable(unsafe {
                    OwnedBuffer::allocate(
                        device,
                        &memory,
                        size,
                        vk::BufferUsageFlags::STORAGE_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
                })?;
                if let Some(buffer) = slot {
                    unsafe { buffer.write_prefix(data) }?;
                } else if index < 2 {
                    // The first two view calls take the original null-root
                    // error. The rotating bank explicitly checks its roots.
                    return Ok((textures, buffers, 4));
                }
            }
            // 025D3BE3 returns the first two buffer/view outcomes. The
            // rotating bank is still constructed, independent of that result.
            Ok((textures, buffers, 1))
        })?;
        publish(textures, buffers, outcome)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_autofocus(
    image: *const u8,
    parent: *const u8,
) -> u32 {
    effect_bridge_result("retire startup Autofocus", || {
        let mut active = AUTOFOCUS.lock().ok().context("Autofocus lock poisoned")?;
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr()
                    && parent.addr().checked_add(AUTOFOCUS_FIELDS) == Some(owner.receiver),
                "Autofocus teardown owner changed"
            );
        }
        skylinevice_startup_autofocus_native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(0)
    })
    .unwrap_or(2)
}

/// 0 replays the mandatory lookup. 1 rejoins at 02995D0B.
///
/// # Safety
/// At 02995A2F only. The image's stock globals are writable and the name
/// is the original readable RDI string.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_main_postfx(
    image: *mut u8,
    name: *const i8,
) -> u32 {
    effect_bridge_result("startup main postfx", || {
        ensure!(
            !image.is_null() && !name.is_null(),
            "missing main postfx lookup"
        );
        ensure!(
            unsafe { CStr::from_ptr(name) }.to_bytes() == MAIN_EFFECT.as_bytes(),
            "foreign postfx lookup"
        );
        ensure!(
            unsafe { image.add(MAIN_ROOT).cast::<usize>().read_unaligned() } == 0,
            "legacy postfx identity is active"
        );
        let catalog = full_effects()?;
        if !catalog.contains_effect(MAIN_EFFECT) {
            return Ok(0);
        }
        let readiness = catalog.prepare_effect(MAIN_EFFECT)?;
        let effect = readiness
            .effect(MAIN_EFFECT)
            .context("missing mounted main postfx")?;
        ensure!(
            effect.ordinal == 222 && effect.techniques.len() == 1 && effect.passes.len() == 33,
            "unexpected mounted main postfx declaration"
        );
        let bytes = readiness.catalog().bytes();
        let selector = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == 0x6e413d11)
            .map_or(0xff, |row| row.ordinal as u8);
        let mut active = MAIN_POSTFX
            .lock()
            .ok()
            .context("main postfx lock poisoned")?;
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr()
                    && std::ptr::eq(owner.readiness.catalog(), readiness.catalog()),
                "main postfx generation changed"
            );
        }
        let phase = if selector == 0xff { 3 } else { 2 };
        let semantics = MAIN_WORDS.map(|(class, hash)| {
            if phase == 2 {
                catalog.semantics().lookup(class, hash)
            } else {
                None
            }
        });
        // 02995A2F owns effect 222 independently of the row-180 pass tables.
        // Obtain the publication before committing either title field.
        let mount = publish_retained(image.addr(), Arc::clone(&readiness))?;
        unsafe {
            image.add(MAIN_SELECTOR).write(selector);
            image.add(MAIN_PHASE).cast::<u32>().write_unaligned(phase);
        }
        *active = Some(Arc::new(MainPostfx {
            image: image.addr(),
            mount,
            readiness,
            semantics,
            warmup: Mutex::new(None),
        }));
        skylinevice_startup_main_postfx_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Snapshot the same readiness used by warmup only while its registration is live.
pub(crate) fn effect_mount(image: usize) -> Option<EffectMount> {
    MAIN_POSTFX.lock().ok()?.as_ref()?.mount.snapshot_for(image)
}

pub(crate) fn main_postfx(image: usize) -> Option<Arc<MainPostfx>> {
    let active = MAIN_POSTFX.lock().ok()?;
    active
        .as_ref()
        .filter(|owner| owner.image == image)
        .cloned()
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_main_postfx(image: *const u8) -> u32 {
    effect_bridge_result("retire startup main postfx", || {
        let mut active = MAIN_POSTFX
            .lock()
            .ok()
            .context("main postfx lock poisoned")?;
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr(),
                "main postfx teardown image changed"
            );
        }
        skylinevice_startup_main_postfx_native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(0)
    })
    .unwrap_or(2)
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
#[test]
fn main_postfx_mount_retires_while_recorded_snapshots_keep_their_readiness() -> Result<()> {
    use crate::native_post::live_env::live_mount;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};

    // Minimal decoder fixture to exercise publication lifetime without a device.
    let mut bytes = b"SGD5".to_vec();
    bytes.extend([0; 16 + 6 * 4]);
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(b"\x07postfx\0");
    bytes.extend([0; 4 + 6 * 4 + 0x50 + 4 * 4]);
    bytes.extend(1u32.to_le_bytes());
    bytes.extend((1u32 << 24).to_le_bytes());
    bytes.extend(1u32.to_le_bytes());
    bytes.extend([0; 24 + 5 * 4]);
    bytes.extend(9u32.to_le_bytes());
    bytes.extend(b"selected\0");
    let path = "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb";
    let db = decode_mode_one(MountedMember {
        expected_path: path, opened_path: path, logical_len: bytes.len(), extended_stages: false,
    }, bytes)?;
    let readiness = Arc::new(EffectReadiness::build(Arc::new(db), false)?);
    let image = 0x7777_0179usize;
    {
        let mut active = MAIN_POSTFX.lock().unwrap();
        assert!(active.is_none());
        *active = Some(Arc::new(MainPostfx {
            image,
            mount: publish_retained(image, Arc::clone(&readiness))?,
            readiness: Arc::clone(&readiness),
            semantics: MAIN_WORDS.map(|_| None),
            warmup: Mutex::new(None),
        }));
    }
    let snapshot = live_mount(image, MAIN_EFFECT);
    let wrong_image = live_mount(image + 1, MAIN_EFFECT);
    let warmup_owner = main_postfx(image);
    skylinevice_retire_startup_main_postfx(image as *const u8);
    let snapshot = snapshot?;
    assert!(wrong_image.is_err());
    assert!(live_mount(image, MAIN_EFFECT).is_err());
    assert!(crate::startup_output::startup_row180_passtables::effect_mount(image, MAIN_EFFECT).is_none());
    assert!(Arc::ptr_eq(&snapshot.readiness, &warmup_owner.unwrap().readiness));
    snapshot.mount.validate(&readiness)
}
