//! Mode-two preset uniforms produced from the stock keyed preset table.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static PRESETS_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ModeTwoUniformsPresetsRva") + 0x10000);
static PRESET_COUNT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ModeTwoUniformsPresetCountRva") + 0x10000);
static UNIFORM_COUNT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189VfxVbufferWordCell") + 0x10000);
static SHELL_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CameraConstantResourceRecordVtable") + 0x10000);
const BYTES: usize = 5 * 16;

struct Uniform {
    shell: usize,
    hash: u32,
    backing: Option<Arc<OwnedBuffer>>,
}

struct Uniforms {
    image: usize,
    entries: Vec<Uniform>,
}

static UNIFORMS: Mutex<Option<Uniforms>> = Mutex::new(None);

/// Indicates that the stock array contains shells owned by the native path.


/// 1 initializes a native uniform. 0 returns the original allocation false
/// and preserves the caller's shell publication. 2 diagnoses invalid input.
///
/// # Safety
/// Only ELF 02C20AA7 may pass the mapped image, real RDI shell, R8 source
/// record and R15 table index after verifying the fixed constructor operands.
pub unsafe fn prepare_startup_mode_two_uniform(
    image: *const u8,
    shell: *const u8,
    source: *const u8,
    index: usize,
    native: &AtomicU8,
) -> u32 {
    effect_bridge_result("startup mode-two preset uniform", || {
        ensure!(
            !image.is_null() && !shell.is_null() && !source.is_null(),
            "missing mode-two preset uniform inputs"
        );
        let preset_count = unsafe { image.add((*PRESET_COUNT_RVA)).cast::<u16>().read_unaligned() };
        let stock_count = unsafe { image.add((*UNIFORM_COUNT_RVA)).cast::<u16>().read_unaligned() };
        let table = unsafe { image.add((*PRESETS_RVA)).cast::<*const u8>().read_unaligned() };
        ensure!(
            index < usize::from(preset_count) && !table.is_null(),
            "mode-two uniform table index is out of range"
        );
        let row = unsafe { table.add(index * 16) };
        let hash = unsafe { row.cast::<u32>().read_unaligned() };
        let preset = unsafe { row.add(8).cast::<*const u8>().read_unaligned() };
        ensure!(!preset.is_null(), "missing mode-two preset table entry");

        let vtable = unsafe { shell.cast::<usize>().read_unaligned() };
        let shell_fields = unsafe { std::slice::from_raw_parts(shell.add(8), 0x38) };
        ensure!(
            vtable == image.addr() + (*SHELL_VTABLE_RVA) && shell_fields.iter().all(|&b| b == 0),
            "unexpected mode-two uniform shell"
        );
        let (bytes, len, alternate) = unsafe {
            (
                source.cast::<*const u8>().read_unaligned(),
                source.add(8).cast::<usize>().read_unaligned(),
                source.add(16).cast::<usize>().read_unaligned(),
            )
        };
        ensure!(
            !bytes.is_null() && len == BYTES && alternate == 0,
            "unexpected mode-two uniform initializer record"
        );
        let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
        // The byte at source offset 0x4c is zero-extended into the last
        // dword of the temporary source. The other 76 bytes are copied.
        let preset = unsafe { std::slice::from_raw_parts(preset, BYTES - 3) };
        ensure!(
            bytes[..BYTES - 3] == *preset && bytes[BYTES - 3..] == [0; 3],
            "mode-two uniform initializer differs from the original preset"
        );

        let mut active = UNIFORMS
            .lock()
            .ok()
            .context("mode-two uniform lock poisoned")?;
        let owner = active.get_or_insert_with(|| Uniforms {
            image: image.addr(),
            entries: Vec::new(),
        });
        ensure!(
            owner.image == image.addr()
                && owner.entries.len() == usize::from(stock_count)
                && index == owner.entries.len(),
            "unexpected mode-two uniform publication order"
        );
        owner
            .entries
            .try_reserve(1)
            .context("retain mode-two uniform")?;
        let backing = with_startup_device(|instance, physical, device| {
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(
                BYTES as u32 <= limits.max_uniform_buffer_range,
                "mode-two uniform exceeds the device range"
            );
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let result = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BYTES as u64,
                    vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            };
            let mut buffer = match result {
                Ok(buffer) => buffer,
                Err(error)
                    if error.chain().any(|cause| {
                        matches!(
                            cause.downcast_ref::<vk::Result>(),
                            Some(
                                &vk::Result::ERROR_OUT_OF_HOST_MEMORY
                                    | &vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            )
                        )
                    }) =>
                {
                    eprintln!(
                        "SkylineVice mode-two preset {hash:08x} allocation refused: {error:#}"
                    );
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            unsafe { buffer.write_full(bytes) }?;
            Ok(Some(Arc::new(buffer)))
        })?;
        let ready = backing.is_some();
        owner.entries.push(Uniform {
            shell: shell.addr(),
            hash,
            backing,
        });
        native.store(1, Ordering::Release);
        Ok(u32::from(ready))
    })
    .unwrap_or(2)
}

/// Uses the actual table identity selected at the bind site. The returned
/// buffer must remain retained while recorded GPU work may use it.
pub fn mode_two_uniform(image: usize, shell: usize, hash: u32) -> Option<Arc<OwnedBuffer>> {
    let active = UNIFORMS.lock().ok()?;
    let owner = active.as_ref().filter(|owner| owner.image == image)?;
    owner
        .entries
        .iter()
        .find(|uniform| uniform.shell == shell && uniform.hash == hash)?
        .backing
        .clone()
}

/// At 081D86FD before the original shell retirement loop. 0 is stock, 1
/// retires the native backing, and 2 diagnoses an owner mismatch.
pub fn retire_startup_mode_two_uniforms(image: *const u8, native: &AtomicU8) -> u32 {
    effect_bridge_result("startup mode-two uniform retirement", || {
        let mut active = UNIFORMS
            .lock()
            .ok()
            .context("mode-two uniform lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr(),
            "mode-two uniform retirement image changed"
        );
        native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
