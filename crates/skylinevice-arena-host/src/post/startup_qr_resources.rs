//! Native QR generation buffer and color targets from ELF 03023600.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_targets::{SceneAttachment, TitleAttachmentDesc};
use sv_vkcore::vk_targets::StartupClear;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

const ROOT_RVA: usize = 0x0bf1_2f58;
const TARGET_RVAS: [usize; 2] = [0x0bf1_2f60, 0x0bf1_2f68];
const DICTIONARY_RVA: usize = 0x0bf1_2f70;
const DICTIONARY_NAME_RVA: usize = 0x0bf1_1038;
const TEXTURE_HASH_RVA: usize = 0x0bf1_1030;
const SEED_TEXTURE_RVA: usize = 0x0e77_9ef0;
const TEXTURE_HASH: u32 = 0x7edc_58cb;
const BUFFER_BYTES: u64 = 980 * 4;
const TARGET_DESC: [u8; 14] = [0x80, 3, 0x80, 3, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 0];

struct DataBuffer {
    device: Device,
    view: vk::BufferView,
    _buffer: OwnedBuffer,
}

impl Drop for DataBuffer {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

struct QrResources {
    image: usize,
    _data: Option<[DataBuffer; 2]>,
    targets: [Option<Arc<SceneAttachment>>; 2],
    target_attempts: usize,
    dictionary: Option<QrDictionary>,
}

struct QrDictionary {
    name: u64,
    object: usize,
    texture_slot: usize,
    target: usize,
    registered_id: Option<u32>,
}

static RESOURCES: Mutex<Option<QrResources>> = Mutex::new(None);

fn allocation_refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// 1 succeeds, 0 takes the stock allocation-failure branch, and 2 diagnoses
/// invalid native input.
///
/// # Safety
/// Only the byte-checked ELF 030237FC call may supply its cold, title-allocated
/// shell and mapped image. Stock readers of the child pointers need guards.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_qr_data(
    shell: *mut u8,
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup QR data buffers", || {
        ensure!(
            !shell.is_null() && !image.is_null(),
            "missing QR title owner"
        );
        let published = unsafe { image.add(ROOT_RVA).cast::<*mut u8>().read_unaligned() };
        ensure!(
            shell == published && unsafe { std::slice::from_raw_parts(shell, 0x40) } == [0; 0x40],
            "QR buffer shell changed or has legacy children"
        );
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        ensure!(resources.is_none(), "QR resources already published");

        // Stock records mode 1 even if child allocation fails. Bit 1 is clear
        // so the allocator creates two children, rotating once per write epoch.
        unsafe { shell.add(0x18).cast::<u32>().write_unaligned(1) };
        let data = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let format = vk::Format::R8_UINT;
            let features =
                unsafe { instance.get_physical_device_format_properties(physical, format) };
            ensure!(
                features
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER),
                "QR data requires byte-addressed unsigned texel reads"
            );
            let create = || -> Result<DataBuffer> {
                let buffer = unsafe {
                    OwnedBuffer::allocate(
                        device,
                        &memory,
                        BUFFER_BYTES,
                        vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
                }?;
                let view = unsafe {
                    device.create_buffer_view(
                        &vk::BufferViewCreateInfo::default()
                            .buffer(buffer.handle())
                            .format(format)
                            .range(BUFFER_BYTES),
                        None,
                    )
                }
                .context("create QR data view")?;
                Ok(DataBuffer {
                    device: device.clone(),
                    view,
                    _buffer: buffer,
                })
            };
            // The producer has no initial source. The title's later writer
            // supplies the used prefix before the shader reads this view.
            Ok([create()?, create()?])
        });
        let data = match data {
            Err(error) if allocation_refused(&error) => None,
            other => Some(other?),
        };
        let success = data.is_some();
        if success {
            eprintln!("SkylineVice allocated two QR data buffers of {BUFFER_BYTES:#x} bytes");
        }
        *resources = Some(QrResources {
            image: image.addr(),
            _data: data,
            targets: [None, None],
            target_attempts: 0,
            dictionary: None,
        });
        Ok(u32::from(success))
    })
    .unwrap_or(2)
}

/// 1 publishes the native target, 0 is an allocation refusal, and 2 diagnoses
/// invalid input. Native targets are retained here and have no guest pointers.
///
/// # Safety
/// Only ELF 0302389A or 030238D9 may supply the mapped image and readable
/// original descriptor and clear tuple. The link at 03023A25 consumes the
/// native image through the procedural dictionary instead of a guest wrapper.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_qr_target(
    image: *const u8,
    name: u32,
    previous: usize,
    description: *const [u8; 14],
    clear: *const [u32; 4],
    usage: u32,
) -> u32 {
    effect_bridge_result("startup QR color target", || {
        ensure!(
            !image.is_null() && !description.is_null() && !clear.is_null(),
            "missing QR target arguments"
        );
        let index = match name {
            0x00bc_00b2 => 0,
            0 => 1,
            _ => anyhow::bail!("unexpected QR target name {name:#x}"),
        };
        ensure!(
            unsafe { description.read_unaligned() } == TARGET_DESC
                && unsafe { clear.read_unaligned() } == [0; 4]
                && usage == 0x28
                && previous == 0
                && unsafe {
                    image
                        .add(TARGET_RVAS[index])
                        .cast::<usize>()
                        .read_unaligned()
                } == 0,
            "QR target shape or ownership changed"
        );
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        let owner = resources.as_mut().context("missing QR buffer attempt")?;
        ensure!(
            owner.image == image.addr() && owner.target_attempts == index,
            "QR target creation order changed"
        );
        let desc = TitleAttachmentDesc {
            extent: vk::Extent2D {
                width: 896,
                height: 896,
            },
            layers: 1,
            kind: 1,
            format: 0x1c,
            layout_request: 0xff,
            sample_mode: 0,
            mip_levels: 1,
            options: 0,
            option_byte: 0,
            usage_flags: usage,
            clear: StartupClear::Color([0.0; 4]),
        };
        let target = with_startup_device(|instance, physical, device| unsafe {
            SceneAttachment::create(instance, physical, device, desc)
        });
        let target = match target {
            Err(error) if allocation_refused(&error) => None,
            other => Some(other?),
        };
        let success = target.is_some();
        if let Some(target) = target.as_ref() {
            eprintln!(
                "SkylineVice allocated QR color target {name:#010x}: {:?}",
                target.binding().image
            );
        }
        owner.targets[index] = target.map(Arc::new);
        owner.target_attempts += 1;
        Ok(u32::from(success))
    })
    .unwrap_or(2)
}

/// Resolve the exact procedural dictionary/name pair carried by the menu.
/// Keep the returned lease with the recorded work, through GPU completion.
/// The pass that samples the image orders it after QR target rendering.
pub(crate) fn startup_qr_dictionary_view(
    name: u64,
    texture_hash: u32,
) -> Result<Option<Arc<SceneAttachment>>> {
    if texture_hash != TEXTURE_HASH {
        return Ok(None);
    }
    let resources = RESOURCES
        .lock()
        .ok()
        .context("QR resources lock poisoned")?;
    let Some(owner) = resources.as_ref() else {
        return Ok(None);
    };
    let Some(dictionary) = owner
        .dictionary
        .as_ref()
        .filter(|owner| owner.name == name && owner.registered_id.is_some())
    else {
        return Ok(None);
    };
    Ok(Some(Arc::clone(
        owner.targets[dictionary.target]
            .as_ref()
            .context("missing linked QR target")?,
    )))
}

/// 0 runs the legacy link, 1 resumes at ELF 03023A45 after replaying the
/// dictionary/registry register loads, and 2 diagnoses invalid input.
///
/// # Safety
/// Only ELF 03023A25 may supply the mapped retail image. The original
/// dictionary insertion at 03023A20 must have completed on this thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_link_startup_qr_dictionary(image: *const u8) -> u32 {
    effect_bridge_result("startup QR dictionary link", || {
        ensure!(!image.is_null(), "missing QR dictionary image");
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        let Some(owner) = resources.as_mut() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr()
                && owner.dictionary.is_none()
                && owner.target_attempts == 2
                && owner.targets[1].is_some(),
            "QR dictionary owner or anonymous target changed"
        );
        let object = unsafe { image.add(DICTIONARY_RVA).cast::<*mut u8>().read_unaligned() };
        let name = unsafe {
            image
                .add(DICTIONARY_NAME_RVA)
                .cast::<u64>()
                .read_unaligned()
        };
        let hash = unsafe { image.add(TEXTURE_HASH_RVA).cast::<u32>().read_unaligned() };
        ensure!(
            !object.is_null() && name != 0 && hash == TEXTURE_HASH,
            "QR dictionary name or texture hash changed"
        );
        let hashes = unsafe { object.add(0x20).cast::<*const u32>().read_unaligned() };
        let slots = unsafe { object.add(0x30).cast::<*mut usize>().read_unaligned() };
        let hash_count = unsafe { object.add(0x28).cast::<u16>().read_unaligned() };
        let slot_count = unsafe { object.add(0x38).cast::<u16>().read_unaligned() };
        ensure!(
            hash_count == 1
                && slot_count == 1
                && !hashes.is_null()
                && !slots.is_null()
                && unsafe { hashes.read_unaligned() } == TEXTURE_HASH,
            "QR dictionary has unexpected texture rows"
        );
        let seed = unsafe { image.add(SEED_TEXTURE_RVA).cast::<usize>().read_unaligned() };
        ensure!(
            unsafe { slots.read_unaligned() } == seed,
            "QR dictionary slot contains a foreign texture"
        );
        // The CPU dictionary remains visible to the original registration.
        // Its procedural row resolves on the renderer by name and hash.
        unsafe { slots.write_unaligned(0) };
        owner.dictionary = Some(QrDictionary {
            name,
            object: object.addr(),
            texture_slot: slots.addr(),
            target: 1,
            registered_id: None,
        });
        eprintln!(
            "SkylineVice linked QR dictionary {name:#018x}/{TEXTURE_HASH:08x} to anonymous target"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 leaves stock ownership in place, 1 publishes the registered native
/// dictionary, and 2 diagnoses invalid input.
///
/// # Safety
/// Only ELF 03023A97 may pass the mapped retail image, the original registry
/// slot after it stores the dictionary, and the original full assigned ID.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_qr_dictionary(
    image: *const u8,
    registry_slot: *const usize,
    registered_id: u32,
) -> u32 {
    effect_bridge_result("startup QR dictionary registration", || {
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        let Some(owner) = resources.as_mut() else {
            return Ok(0);
        };
        unsafe { owner.check_dictionary(image) }?;
        let dictionary = owner
            .dictionary
            .as_mut()
            .context("QR dictionary is not linked")?;
        ensure!(
            dictionary.registered_id.is_none()
                && !registry_slot.is_null()
                && unsafe { registry_slot.read_unaligned() } == dictionary.object
                && registered_id & 0x003f_ffff != 0x003f_ffff,
            "QR dictionary registration changed"
        );
        dictionary.registered_id = Some(registered_id);
        eprintln!("SkylineVice published procedural QR dictionary ID {registered_id:#010x}");
        Ok(1)
    })
    .unwrap_or(2)
}

impl QrResources {
    /// Validate the row on the original title writer paths.
    unsafe fn check_dictionary(&self, image: *const u8) -> Result<()> {
        ensure!(self.image == image.addr(), "QR dictionary image changed");
        let dictionary = self
            .dictionary
            .as_ref()
            .context("QR dictionary is not linked")?;
        let object = unsafe {
            image
                .add(DICTIONARY_RVA)
                .cast::<*const u8>()
                .read_unaligned()
        };
        ensure!(
            object.addr() == dictionary.object
                && unsafe {
                    image
                        .add(DICTIONARY_NAME_RVA)
                        .cast::<u64>()
                        .read_unaligned()
                } == dictionary.name,
            "QR dictionary identity changed"
        );
        let slot = unsafe { object.add(0x30).cast::<*const usize>().read_unaligned() };
        ensure!(
            slot.addr() == dictionary.texture_slot && unsafe { slot.read_unaligned() } == 0,
            "QR dictionary texture slot changed"
        );
        Ok(())
    }
}

/// 0 runs legacy promotion, 1 returns to the stock caller, and 2 diagnoses
/// invalid input. The anonymous target is retired after the named target
/// becomes visible, with outstanding leases keeping the old image alive.
///
/// # Safety
/// Only ELF 039CEDA0 may pass the current retail image on the original path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_promote_startup_qr_dictionary(image: *const u8) -> u32 {
    effect_bridge_result("startup QR dictionary promotion", || {
        let retired = {
            let mut resources = RESOURCES
                .lock()
                .ok()
                .context("QR resources lock poisoned")?;
            let Some(owner) = resources.as_mut() else {
                return Ok(0);
            };
            unsafe { owner.check_dictionary(image) }?;
            ensure!(owner.targets[0].is_some(), "missing named QR target");
            let dictionary = owner
                .dictionary
                .as_mut()
                .context("QR dictionary is not linked")?;
            ensure!(
                dictionary.registered_id.is_some(),
                "QR dictionary is unregistered"
            );
            dictionary.target = 0;
            owner.targets[1].take()
        };
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 has no native owner, 1 retires it, and 2 diagnoses invalid input.
/// All three normal title hash-table and reference-count operations stay
/// with the stock teardown following the native call.
///
/// # Safety
/// Only the byte-checked dictionary teardown at ELF 064DE670 may supply the
/// mapped retail image before stock clears and frees its dictionary.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_qr_dictionary(image: *const u8) -> u32 {
    effect_bridge_result("startup QR dictionary retirement", || {
        let retired = {
            let mut resources = RESOURCES
                .lock()
                .ok()
                .context("QR resources lock poisoned")?;
            let Some(owner) = resources.as_ref() else {
                return Ok(0);
            };
            unsafe { owner.check_dictionary(image) }?;
            resources.take()
        };
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
