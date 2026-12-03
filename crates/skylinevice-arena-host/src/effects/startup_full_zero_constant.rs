use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

const BYTES: usize = 0x80;
static OWNER: Mutex<Option<OwnedBuffer>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_full_zero_constant_native: AtomicU8 = AtomicU8::new(0);

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_full_zero_constant_semantic() -> u32 {
    effect_bridge_result("full FXDB zero constant semantic", || {
        Ok(full_effects()?
            .semantics()
            .lookup(0, 0xb66f_6950)
            .map_or(0, |id| u32::from(id.value())))
    })
    .unwrap_or(u32::MAX)
}

/// # Safety
/// The byte-checked factory cut lends its initialized 0x25-byte CPU source
/// description. The description's pointer must cover the original 0x80 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_full_zero_constant(
    description: *const u8,
) -> u32 {
    effect_bridge_result("full FXDB zero constant", || {
        let descriptor = unsafe { std::slice::from_raw_parts(description, 0x25) };
        let source = unsafe { description.cast::<*const u8>().read_unaligned() };
        ensure!(
            !source.is_null()
                && u64::from_le_bytes(descriptor[8..16].try_into()?) == BYTES as u64
                && descriptor[16..].iter().all(|&byte| byte == 0),
            "unexpected zero constant source description"
        );
        let source = unsafe { std::slice::from_raw_parts(source, BYTES) };
        ensure!(
            source.iter().all(|&byte| byte == 0),
            "constant source is not zeroed"
        );

        with_startup_device(|instance, physical, device| {
            let mut owner = OWNER
                .lock()
                .ok()
                .context("constant buffer owner poisoned")?;
            ensure!(owner.is_none(), "full zero constant already published");
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let candidate = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BYTES as u64,
                    vk::BufferUsageFlags::UNIFORM_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            };
            let mut candidate = match candidate {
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
                    eprintln!("SkylineVice full FXDB zero constant allocation refused: {error:#}");
                    return Ok(0);
                }
                other => other?,
            };
            unsafe { candidate.write_full(source) }?;
            eprintln!(
                "SkylineVice published full FXDB {BYTES:#x}-byte zero constant buffer {:?}",
                candidate.handle()
            );
            *owner = Some(candidate);
            skylinevice_full_zero_constant_native.store(1, Ordering::Release);
            Ok(1)
        })
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_full_zero_constant() -> bool {
    effect_bridge_result("retire full FXDB zero constant", || -> Result<()> {
        let mut owner = OWNER
            .lock()
            .ok()
            .context("constant buffer owner poisoned")?;
        // All of this owner's GPU readers are still guarded.
        *owner = None;
        skylinevice_full_zero_constant_native.store(0, Ordering::Release);
        Ok(())
    })
    .is_some()
}
