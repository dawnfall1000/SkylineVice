//! Source-backed storage from the BlurFilters startup owner and its job tail.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static BLUR_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("RetailBlurFiltersOwner") + 0x10000));
static BLOB_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("RetailBlurWorkerMountedBlobLegacyRoot") + 0x10000));
const FILTER_TABLE_COUNT: u32 = 0x270;
const FILTER_TABLE_STRIDE: u32 = 8;
const FILTER_WEIGHTS_COUNT: u32 = 49;
const FILTER_WEIGHTS_STRIDE: u32 = 4;

pub(crate) struct BlurStorage {
    buffer: OwnedBuffer,
    pub(crate) count: u32,
    pub(crate) stride: u32,
}

impl BlurStorage {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.handle())
            .range(u64::from(self.count) * u64::from(self.stride))
    }
}

struct BlurOwner {
    image: usize,
    title: usize,
    children: [Option<Arc<BlurStorage>>; 2],
}

struct JobBlob {
    image: usize,
    buffer: Option<Arc<BlurStorage>>,
}

static BLUR: Mutex<Option<BlurOwner>> = Mutex::new(None);
static BLOB: Mutex<Option<JobBlob>> = Mutex::new(None);

/// Represents the native producer route, including the stock nullable result.
#[unsafe(no_mangle)]
pub static skylinevice_startup_blur_buffers_native: AtomicU8 = AtomicU8::new(0);

/// Set only after the independent blob has a real buffer. A missing file or
/// a refused allocation leaves a cold root, as it does in stock.
#[unsafe(no_mangle)]
pub static skylinevice_startup_job_blob_native: AtomicU8 = AtomicU8::new(0);

fn create_buffer(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    max_range: u64,
    count: u32,
    stride: u32,
    source: &[u8],
) -> Result<Option<Arc<BlurStorage>>> {
    let size = u64::from(count) * u64::from(stride);
    ensure!(
        size == source.len() as u64 && size != 0,
        "invalid source-backed buffer range"
    );
    ensure!(
        size <= max_range,
        "source-backed buffer exceeds Vulkan storage range"
    );
    let storage = (|| -> Result<_> {
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                size,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        }?;
        unsafe { buffer.write_full(source) }?;
        Ok(Arc::new(BlurStorage {
            buffer,
            count,
            stride,
        }))
    })();
    match storage {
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
            eprintln!("SkylineVice source-backed buffer allocation refused: {err:#}");
            Ok(None)
        }
        prepared => prepared.map(Some),
    }
}

/// 1 publishes the handled native route, 0 replays the original legacy/null
/// source branch, 2 diagnoses invalid input. Individual allocation refusals
/// yield absent children, independently and in the original order.
///
/// # Safety
/// The checked ELF 039457DD caller supplies R14 and the mapped image, with
/// live CPU bytes from the original 039445E0 producer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_blur_buffers(
    image: *const u8,
    owner: *const u8,
) -> u32 {
    effect_bridge_result("startup BlurFilters storage", || {
        ensure!(
            !image.is_null() && !owner.is_null(),
            "missing BlurFilters owner"
        );
        let global = unsafe { image.add((*BLUR_OWNER)).cast::<*const u8>().read_unaligned() };
        if global != owner {
            sv_core::startup_guard_log::observe_once("BlurFilters storage owner", global as u64, || {
                format!("BlurFilters global owner {global:p}, storage requested for {owner:p}; using the live owner")
            });
        }
        let legacy = unsafe { owner.cast::<usize>().read_unaligned() };
        let table = unsafe { owner.add(0x1d0).cast::<*const u8>().read_unaligned() };
        if legacy != 0 || table.is_null() {
            return Ok(0);
        }
        let count = unsafe { owner.add(0x29c).cast::<u32>().read_unaligned() };
        let child_slots = unsafe { owner.add(0x1c0).cast::<[usize; 2]>().read_unaligned() };
        if child_slots != [0, 0] {
            // The native route leaves the guest child slots untouched (the original branch here
            // would create console buffers), so continue natively and record what was there.
            sv_core::startup_guard_log::observe_once("BlurFilters child slots", child_slots[0] as u64, || {
                format!("BlurFilters owner already holds children {child_slots:#x?}; native storage published beside them")
            });
        }
        if count != FILTER_TABLE_COUNT {
            sv_core::startup_guard_log::observe_once("BlurFilters filter table count", u64::from(count), || {
                format!("BlurFilters filter table has {count} rows (retail {FILTER_TABLE_COUNT}); native buffer sized from the live count")
            });
        }
        let table_bytes =
            unsafe { std::slice::from_raw_parts(table, (count * FILTER_TABLE_STRIDE) as usize) };
        let weights = unsafe {
            std::slice::from_raw_parts(
                owner.add(0x1d8),
                (FILTER_WEIGHTS_COUNT * FILTER_WEIGHTS_STRIDE) as usize,
            )
        };
        let mut published = BLUR
            .lock()
            .ok()
            .context("BlurFilters storage lock poisoned")?;
        if published.is_some() {
            // Recorded consumers retain their own storage references; the new title data replaces it.
            sv_core::startup_guard_log::observe_once("BlurFilters storage republished", owner.addr() as u64, || {
                format!("BlurFilters storage published again for owner {owner:p}; native buffers replaced")
            });
        }
        let children = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let max_range = u64::from(
                unsafe { instance.get_physical_device_properties(physical) }
                    .limits
                    .max_storage_buffer_range,
            );
            Ok([
                create_buffer(
                    device,
                    &memory,
                    max_range,
                    count,
                    FILTER_TABLE_STRIDE,
                    table_bytes,
                )?,
                create_buffer(
                    device,
                    &memory,
                    max_range,
                    FILTER_WEIGHTS_COUNT,
                    FILTER_WEIGHTS_STRIDE,
                    weights,
                )?,
            ])
        })?;
        eprintln!(
            "SkylineVice retained BlurFilters source buffers {:?}",
            children.each_ref().map(Option::is_some)
        );
        *published = Some(BlurOwner {
            image: image.addr(),
            title: owner.addr(),
            children,
        });
        skylinevice_startup_blur_buffers_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Replace only ELF 0400EB00. The original mount lookup, null-file branch
/// and source cleanup stay in 0400EA90. 1 returns a null guest pointer to the
/// original store (and possibly a native buffer), 2 reports invalid input.
///
/// # Safety
/// At the guarded constructor the title's 0x25-byte initializer and original
/// source bytes are live. Count is the original EDI after truncation to words.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_job_blob(
    image: *const u8,
    init: *const u8,
    count: u32,
) -> u32 {
    effect_bridge_result("startup mounted job blob", || {
        ensure!(
            !image.is_null() && !init.is_null(),
            "missing job blob producer"
        );
        let source = unsafe { init.cast::<*const u8>().read_unaligned() };
        let bytes = unsafe { init.add(8).cast::<u64>().read_unaligned() };
        // The native buffer copies exactly `count` words from `source`.
        ensure!(
            !source.is_null() && bytes == u64::from(count) * 4,
            "job blob source range does not match its word count"
        );
        let root = unsafe { image.add((*BLOB_ROOT)).cast::<usize>().read_unaligned() };
        if root != 0 {
            sv_core::startup_guard_log::observe_once("job blob prior stock root", 0, || {
                format!("job blob constructor runs over a published root {root:#x}; the original store replaces it")
            });
        }
        let mut published = BLOB.lock().ok().context("job blob lock poisoned")?;
        // 014C9990 consumes the old root before trying the new allocation.
        skylinevice_startup_job_blob_native.store(0, Ordering::Release);
        drop(published.take());
        let buffer = if count == 0 {
            None
        } else {
            with_startup_device(|instance, physical, device| {
                let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
                let max_range = u64::from(
                    unsafe { instance.get_physical_device_properties(physical) }
                        .limits
                        .max_storage_buffer_range,
                );
                ensure!(bytes <= max_range, "job blob exceeds Vulkan storage range");
                let input = unsafe { std::slice::from_raw_parts(source, bytes as usize) };
                create_buffer(device, &memory, max_range, count, 4, input)
            })?
        };
        let native = buffer.is_some();
        *published = Some(JobBlob {
            image: image.addr(),
            buffer,
        });
        skylinevice_startup_job_blob_native.store(u8::from(native), Ordering::Release);
        eprintln!("SkylineVice mounted job blob size {bytes:#x}, backing present {native}");
        Ok(1)
    })
    .unwrap_or(2)
}

/// Retain the selected child through recording and GPU completion.
pub(crate) fn startup_blur_storage(title: usize, slot: usize) -> Result<Option<Arc<BlurStorage>>> {
    let published = BLUR
        .lock()
        .ok()
        .context("BlurFilters storage lock poisoned")?;
    let owner = published.as_ref().context("no native BlurFilters owner")?;
    ensure!(owner.title == title, "BlurFilters bind owner changed");
    Ok(owner
        .children
        .get(slot)
        .context("invalid BlurFilters child")?
        .clone())
}

pub(crate) fn startup_job_blob(image: usize) -> Result<Option<Arc<BlurStorage>>> {
    let published = BLOB.lock().ok().context("job blob lock poisoned")?;
    let Some(owner) = published.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "job blob bind image changed");
    Ok(owner.buffer.clone())
}

/// Release at ELF 04499417 before the original CPU source and outer owner
/// are freed. Recorded consumers retain their own storage references.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_blur_buffers(image: usize, title: usize) -> bool {
    effect_bridge_result("retire startup BlurFilters storage", || {
        let mut published = BLUR
            .lock()
            .ok()
            .context("BlurFilters storage lock poisoned")?;
        if let Some(owner) = published.as_ref() {
            if owner.title != title {
                // Another title owner is released: the native storage belongs to the live one.
                let native = owner.title;
                sv_core::startup_guard_log::observe_once("BlurFilters release of another owner", title as u64, || {
                    format!("BlurFilters owner {title:#x} released, native storage belongs to {native:#x}; kept")
                });
                let _ = image;
                return Ok(());
            }
            skylinevice_startup_blur_buffers_native.store(0, Ordering::Release);
            drop(published.take());
        }
        Ok(())
    })
    .is_some()
}

/// Release before the original nullable root cleanup at ELF 06F66BCE.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_job_blob(image: usize) -> bool {
    effect_bridge_result("retire startup job blob", || {
        let mut published = BLOB.lock().ok().context("job blob lock poisoned")?;
        if published.is_some() {
            let _ = image;
            skylinevice_startup_job_blob_native.store(0, Ordering::Release);
            drop(published.take());
        }
        Ok(())
    })
    .is_some()
}
