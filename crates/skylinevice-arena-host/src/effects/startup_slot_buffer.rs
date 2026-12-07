//! Byte-buffer owner for the engine slot table initialized at ELF 0x05C5B460.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::Mutex;

const ROW_COUNT: u32 = 600;
const ROW_BYTES: u32 = 0x200;
const BUFFER_BYTES: u32 = ROW_COUNT * ROW_BYTES;
const BACKING_COUNT: usize = 3;
static COUNT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailStartupSlotTableCount") + 0x10000);
static SOURCE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailStartupSlotTableCanonicalCpuSource") + 0x10000);
static LEGACY_ROOT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailStartupSlotTableLegacyRotatingShell") + 0x10000);

static SLOT_BUFFER: Mutex<Option<SlotBuffer>> = Mutex::new(None);

struct SlotBuffer {
    backings: [OwnedBuffer; BACKING_COUNT],
}

impl SlotBuffer {
    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        source: &[u8],
    ) -> Result<Self> {
        ensure!(
            source.len() == BUFFER_BYTES as usize,
            "slot buffer byte length changed"
        );
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            limits.max_storage_buffer_range >= BUFFER_BYTES,
            "title slot buffer exceeds the renderer storage buffer range"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let create = || -> Result<OwnedBuffer> {
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    u64::from(BUFFER_BYTES),
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            unsafe { buffer.write_full(source) }?;
            Ok(buffer)
        };
        Ok(Self {
            backings: [create()?, create()?, create()?],
        })
    }

    fn handles(&self) -> [vk::Buffer; BACKING_COUNT] {
        self.backings.each_ref().map(OwnedBuffer::handle)
    }
}

/// # Safety
/// Called from the matched 0x05C5B544 site while the stock slot-table lock
/// protects its source. The image RVAs must be readable and a matched source
/// must name the whole initialized span. Keep the process renderer device
/// alive while the native owner exists. Later refresh/bind/retirement sites
/// must be guarded until they can use the native owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_slot_buffer(
    image: *const u8,
    source: *const u8,
    bytes: u32,
    length: usize,
) -> u32 {
    let prepare = || -> Result<u32> {
        ensure!(!image.is_null(), "missing slot buffer title image");
        let matches = |rva, bytes: &[u8]| unsafe {
            std::slice::from_raw_parts(image.add(rva), bytes.len()) == bytes
        };
        ensure!(
            matches((sv_core::sym!("CreateRetailStartupSlotTableRotatingChildren") + 0x10000), &[0xe8, 0xb4, 0x45, 0x2e, 0xfd])
                && matches((sv_core::sym!("UnlockRetailStartupSlotTableAfterFactory") + 0x10000), &[0x48, 0x8d, 0x3d, 0x0b, 0x15, 0x4b, 0x05]),
            "unexpected slot buffer producer bytes"
        );
        let count = unsafe { image.add(*COUNT_RVA).cast::<u32>().read_unaligned() };
        let original_source = unsafe { image.add(*SOURCE_RVA).cast::<*const u8>().read_unaligned() };
        let legacy_root = unsafe { image.add(*LEGACY_ROOT_RVA).cast::<usize>().read_unaligned() };
        ensure!(
            legacy_root == 0,
            "title slot buffer already has a legacy root"
        );
        ensure!(
            count == ROW_COUNT && bytes == BUFFER_BYTES && length == bytes as usize,
            "unsupported title slot buffer shape: {count} rows, {bytes} bytes, {length} source bytes"
        );
        ensure!(
            !source.is_null() && source == original_source,
            "title slot buffer CPU source disagrees with the producer"
        );
        let source = unsafe { std::slice::from_raw_parts(source, length) };
        ensure!(
            source.iter().all(|&byte| byte == 0),
            "title slot buffer source is not cold"
        );

        with_startup_device(|instance, physical, device| {
            let mut owner = SLOT_BUFFER
                .lock()
                .ok()
                .context("title slot buffer lock poisoned")?;
            ensure!(
                owner.is_none(),
                "title slot buffer already has a native owner"
            );
            let candidate = match unsafe { SlotBuffer::create(instance, physical, device, source) }
            {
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
                    eprintln!("SkylineVice title slot buffer allocation refused: {error:#}");
                    return Ok(0);
                }
                other => other?,
            };
            eprintln!(
                "SkylineVice published {} initialized title slot buffer backings of {bytes:#x} bytes: {:?}",
                BACKING_COUNT,
                candidate.handles(),
            );
            *owner = Some(candidate);
            Ok(1)
        })
    };
    prepare().unwrap_or_else(|error| {
        eprintln!("SkylineVice title slot buffer stopped: {error:#}");
        2
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_slot_buffer_is_native() -> bool {
    SLOT_BUFFER.lock().map_or(true, |owner| owner.is_some())
}
