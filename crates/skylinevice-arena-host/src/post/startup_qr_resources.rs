//! Native QR generation buffer and color targets from ELF 03023600.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_targets::{SceneAttachment, TitleAttachmentDesc};
use sv_vkcore::vk_targets::StartupClear;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex, atomic::Ordering};

static ROOT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("QrResourcesRootRva") + 0x10000);
static TARGET_RVAS: std::sync::LazyLock<[usize; 2]> =
    std::sync::LazyLock::new(|| [sv_core::sym!("RetailQrNamedColorTargetShell") + 0x10000, sv_core::sym!("RetailQrAnonymousColorTargetShell") + 0x10000]);
static DICTIONARY_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailQrProceduralDictionary") + 0x10000);
static DICTIONARY_NAME_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailQrProceduralDictionaryKey") + 0x10000);
static TEXTURE_HASH_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("QrResourcesTextureHashRva") + 0x10000);
static SEED_TEXTURE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDefaultBlackOpaque2dSlot") + 0x10000);
const TEXTURE_HASH: u32 = 0x7edc_58cb;
const BUFFER_BYTES: usize = 980 * 4;
static REQUESTS_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("QrResourcesRequestsRva") + 0x10000);
static REQUEST_SELECTOR_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("QrResourcesRequestSelectorRva") + 0x10000);
const REQUEST_STRIDE: usize = 0xf5c;
static APPLICATION_SERIAL_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PostDepthMode7FrameGlobal46") + 0x10000);
static ROOT_SERIAL_POINTER_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailApplicationRootSerialPointer") + 0x10000);
const TARGET_DESC: [u8; 14] = [0x80, 3, 0x80, 3, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 0];

pub(crate) struct QrDataBuffer {
    device: Device,
    view: vk::BufferView,
    buffer: OwnedBuffer,
}

impl Drop for QrDataBuffer {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

struct QrDataLane {
    buffer: Arc<QrDataBuffer>,
    // Stock copies only a prefix. Preserve the previously defined suffix if
    // this write needs a new buffer because the old version is still leased.
    initialized: Vec<u8>,
}

struct QrResources {
    image: usize,
    shell: usize,
    data: Option<[QrDataLane; 2]>,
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

fn new_data_buffer() -> Result<QrDataBuffer> {
    with_startup_device(|instance, physical, device| {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let format = vk::Format::R8_UINT;
        let features = unsafe { instance.get_physical_device_format_properties(physical, format) };
        ensure!(
            features
                .buffer_features
                .contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER),
            "QR data requires byte-addressed unsigned texel reads"
        );
        let buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                BUFFER_BYTES as u64,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        }?;
        let view = unsafe {
            device.create_buffer_view(
                &vk::BufferViewCreateInfo::default()
                    .buffer(buffer.handle())
                    .format(format)
                    .range(BUFFER_BYTES as u64),
                None,
            )
        }
        .context("create QR data view")?;
        Ok(QrDataBuffer {
            device: device.clone(),
            view,
            buffer,
        })
    })
}

fn new_data_lane() -> Result<QrDataLane> {
    Ok(QrDataLane {
        buffer: Arc::new(new_data_buffer()?),
        initialized: Vec::new(),
    })
}

// The serialized map advances the low word once when the serial changes;
// the title stores the updated cursor in the original CPU shell.
fn writer_cursor(previous: u64, serial: u32) -> u64 {
    if (previous >> 32) as u32 == serial {
        previous
    } else {
        (u64::from(serial) << 32) | u64::from((previous as u32).wrapping_add(1))
    }
}

/// The returned Vulkan view is valid only for the published prefix and while
/// the draw owns the Arc, including in its submission retirement list.
pub(crate) struct QrDataRead {
    pub(crate) buffer: Arc<QrDataBuffer>,
    pub(crate) initialized_bytes: usize,
}

impl QrDataBuffer {
    pub(crate) fn view(&self) -> vk::BufferView {
        self.view
    }

    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.buffer.handle()
    }
}

/// Non-advancing consumer selection in 0647F440, for the native mode-one/two-
/// lane shell only. The caller supplies the same title serial selection as
/// the engine draw's TLS branch; the owner never treats it as a Vulkan fence.
/// # Safety
/// `image` must be the current mapped retail image.
pub(crate) unsafe fn startup_qr_data_for_draw(image: *const u8, serial: u32) -> Result<QrDataRead> {
    let resources = RESOURCES
        .lock()
        .ok()
        .context("QR resources lock poisoned")?;
    let owner = resources.as_ref().context("missing QR upload owner")?;
    ensure!(
        owner.image == image.addr(),
        "QR draw belongs to another image"
    );
    let shell = unsafe { image.add((*ROOT_RVA)).cast::<*const u8>().read_unaligned() };
    ensure!(!shell.is_null(), "missing QR draw shell");
    if shell.addr() != owner.shell {
        sv_core::startup_guard_log::observe_once("QR draw shell", shell.addr() as u64, || {
            format!("QR draw through shell {shell:p}, native lanes were created for {:#x}; drawing from the native lanes", owner.shell)
        });
    }
    ensure!(
        unsafe { shell.add(0x18).cast::<u32>().read_unaligned() } == 1,
        "unsupported QR shell rotation mode"
    );
    let packed = unsafe { shell.add(0x20).cast::<u64>().read_unaligned() };
    let lane = (packed as u32).wrapping_add(u32::from((packed >> 32) as u32 > serial));
    let lanes = owner.data.as_ref().context("QR data allocation failed")?;
    let data = &lanes[(lane & 1) as usize];
    ensure!(
        !data.initialized.is_empty(),
        "QR draw precedes its data upload"
    );
    Ok(QrDataRead {
        buffer: Arc::clone(&data.buffer),
        initialized_bytes: data.initialized.len(),
    })
}

/// 0 replays the stock writer, 1 takes the original post-copy continuation,
/// and 2 refuses an active native request that could not be published.
/// # Safety
/// The byte-checked QR late-copy arm supplies the relocated retail image,
/// the selected request address, and the original thread's TLS flags byte.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_upload_startup_qr_data(
    image: *const u8,
    request: *const u8,
    tls_flags: u32,
) -> u32 {
    use crate::startup_output::skylinevice_startup_qr_effect_native;
    if skylinevice_startup_qr_effect_native.load(Ordering::Acquire) == 0 {
        return 0;
    }
    effect_bridge_result("startup QR upload", || {
        ensure!(!image.is_null(), "missing QR upload image");
        let selector = unsafe {
            image
                .add((*REQUEST_SELECTOR_RVA))
                .cast::<u32>()
                .read_unaligned()
        };
        ensure!(selector <= 1, "invalid QR request selector {selector}");
        let offset = (*REQUESTS_RVA) + (1 - selector as usize) * REQUEST_STRIDE;
        ensure!(!request.is_null(), "missing QR upload request");
        if unsafe { image.add(offset) } != request || unsafe { request.read() } != 1 {
            sv_core::startup_guard_log::observe_once("QR upload request", u64::from(selector), || {
                format!("QR upload of request {request:p} (selected {:p}, state {}); uploading the hooked request",
                    unsafe { image.add(offset) }, unsafe { request.read() })
            });
        }
        let count = unsafe {
            request
                .add(REQUEST_STRIDE - 4)
                .cast::<i32>()
                .read_unaligned()
        };
        ensure!(
            (0..=(REQUEST_STRIDE - 4 - 8).min(BUFFER_BYTES) as i32).contains(&count),
            "invalid QR payload length {count}"
        );
        let bytes = unsafe { std::slice::from_raw_parts(request.add(8), count as usize) };
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        let owner = resources
            .as_mut()
            .context("missing native QR upload owner")?;
        let shell = unsafe { image.add((*ROOT_RVA)).cast::<*mut u8>().read_unaligned() };
        ensure!(!shell.is_null(), "missing QR upload shell");
        if shell.addr() != owner.shell {
            sv_core::startup_guard_log::observe_once("QR upload shell", shell.addr() as u64, || {
                format!("QR upload through shell {shell:p}, native lanes were created for {:#x}; uploading into the native lanes", owner.shell)
            });
        }
        ensure!(
            unsafe { shell.add(0x18).cast::<u32>().read_unaligned() } == 1,
            "unsupported QR shell rotation mode"
        );
        let serial = if tls_flags & 6 != 0 {
            unsafe {
                image
                    .add((*ROOT_SERIAL_POINTER_RVA))
                    .cast::<*const u32>()
                    .read_unaligned()
            }
        } else {
            unsafe { image.add((*APPLICATION_SERIAL_RVA)).cast::<u32>() }
        };
        ensure!(!serial.is_null(), "missing QR write serial");
        let cursor = unsafe { shell.add(0x20).cast::<u64>() };
        let packed = writer_cursor(unsafe { cursor.read_unaligned() }, unsafe {
            serial.read_unaligned()
        });
        let lanes = owner
            .data
            .as_mut()
            .context("native QR buffer allocation failed")?;
        let lane = &mut lanes[(packed as usize) & 1];
        if !bytes.is_empty() {
            if let Some(version) = Arc::get_mut(&mut lane.buffer) {
                // No recorder or submission holds this version.
                unsafe { version.buffer.write_prefix(bytes) }?;
            } else {
                let mut version = new_data_buffer()?;
                let mut initialized = lane.initialized.clone();
                initialized.resize(initialized.len().max(bytes.len()), 0);
                initialized[..bytes.len()].copy_from_slice(bytes);
                unsafe { version.buffer.write_prefix(&initialized) }?;
                lane.buffer = Arc::new(version);
            }
            lane.initialized
                .resize(lane.initialized.len().max(bytes.len()), 0);
            lane.initialized[..bytes.len()].copy_from_slice(bytes);
        }
        unsafe { cursor.write_unaligned(packed) };
        Ok(1)
    })
    .unwrap_or(2)
}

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
        let published = unsafe { image.add((*ROOT_RVA)).cast::<*mut u8>().read_unaligned() };
        if shell != published || unsafe { std::slice::from_raw_parts(shell, 0x40) } != [0; 0x40] {
            sv_core::startup_guard_log::observe_once("QR buffer shell", shell.addr() as u64, || {
                format!("QR data shell {shell:p} (published {published:p}) is not a cold shell; native lanes created")
            });
        }
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        if resources.is_some() {
            // Recorded draws keep their lane leases; the re-created shell gets new resources.
            sv_core::startup_guard_log::observe_once("QR resources republished", 0, || {
                "QR data buffers created again before retirement; native QR resources replaced".into()
            });
        }

        // Stock records mode 1 even if child allocation fails. Bit 1 is clear
        // so the allocator creates two children, rotating once per write epoch.
        unsafe { shell.add(0x18).cast::<u32>().write_unaligned(1) };
        // Stock creates two children without uploading an initial source.
        let data = (|| Ok([new_data_lane()?, new_data_lane()?]))();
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
            shell: shell.addr(),
            data,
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
        // The native target is the 896x896 engine-0x1C attachment of this descriptor.
        ensure!(
            unsafe { description.read_unaligned() } == TARGET_DESC
                && unsafe { clear.read_unaligned() } == [0; 4]
                && usage == 0x28,
            "QR target shape changed"
        );
        let stock = unsafe { image.add(TARGET_RVAS[index]).cast::<usize>().read_unaligned() };
        if previous != 0 || stock != 0 {
            sv_core::startup_guard_log::observe_once("QR target ownership", index as u64, || {
                format!("QR target {name:#x}: previous {previous:#x}, slot {stock:#x}; native target created")
            });
        }
        let mut resources = RESOURCES
            .lock()
            .ok()
            .context("QR resources lock poisoned")?;
        let owner = resources.as_mut().context("missing QR buffer attempt")?;
        if owner.target_attempts != index {
            sv_core::startup_guard_log::observe_once("QR target creation order", (owner.target_attempts as u64) << 8 | index as u64, || {
                format!("QR target {index} created after {} attempts; recorded by name", owner.target_attempts)
            });
        }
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
        owner.target_attempts = owner.target_attempts.max(index + 1);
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
        // The link needs the native anonymous target.
        ensure!(
            owner.target_attempts >= 2 && owner.targets[1].is_some(),
            "QR dictionary link without the native anonymous target"
        );
        if owner.dictionary.is_some() {
            sv_core::startup_guard_log::observe_once("QR dictionary relinked", 0, || {
                "QR dictionary linked again before retirement; native link replaced".into()
            });
        }
        let object = unsafe { image.add((*DICTIONARY_RVA)).cast::<*mut u8>().read_unaligned() };
        let name = unsafe {
            image
                .add((*DICTIONARY_NAME_RVA))
                .cast::<u64>()
                .read_unaligned()
        };
        let hash = unsafe { image.add((*TEXTURE_HASH_RVA)).cast::<u32>().read_unaligned() };
        ensure!(
            !object.is_null() && name != 0 && hash == TEXTURE_HASH,
            "QR dictionary name or texture hash changed"
        );
        let hashes = unsafe { object.add(0x20).cast::<*const u32>().read_unaligned() };
        let slots = unsafe { object.add(0x30).cast::<*mut usize>().read_unaligned() };
        let hash_count = unsafe { object.add(0x28).cast::<u16>().read_unaligned() };
        let slot_count = unsafe { object.add(0x38).cast::<u16>().read_unaligned() };
        // The native link replaces the first row, which must be the QR texture.
        ensure!(
            hash_count >= 1
                && slot_count >= 1
                && !hashes.is_null()
                && !slots.is_null()
                && unsafe { hashes.read_unaligned() } == TEXTURE_HASH,
            "QR dictionary first row is not the QR texture"
        );
        if (hash_count, slot_count) != (1, 1) {
            sv_core::startup_guard_log::observe_once("QR dictionary rows", u64::from(hash_count) << 16 | u64::from(slot_count), || {
                format!("QR dictionary has {hash_count} hashes / {slot_count} slots; only the first (QR) row is linked natively")
            });
        }
        let seed = unsafe { image.add((*SEED_TEXTURE_RVA)).cast::<usize>().read_unaligned() };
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
            !registry_slot.is_null()
                && unsafe { registry_slot.read_unaligned() } == dictionary.object
                && registered_id & 0x003f_ffff != 0x003f_ffff,
            "QR dictionary registration does not hold the linked object"
        );
        if let Some(previous) = dictionary.registered_id {
            sv_core::startup_guard_log::observe_once("QR dictionary re-registered", u64::from(registered_id), || {
                format!("QR dictionary registered again: ID {previous:#010x} -> {registered_id:#010x}")
            });
        }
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
                .add((*DICTIONARY_RVA))
                .cast::<*const u8>()
                .read_unaligned()
        };
        ensure!(
            object.addr() == dictionary.object
                && unsafe {
                    image
                        .add((*DICTIONARY_NAME_RVA))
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
