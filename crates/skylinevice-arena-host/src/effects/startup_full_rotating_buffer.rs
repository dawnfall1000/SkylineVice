use crate::{vk_device::with_startup_device, vk_buffers::OwnedBuffer};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

static TITLE_SHELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailFullReadyRotatingBufferShell") + 0x10000);
const ELEMENT_BYTES: u32 = 0x7FC;
const BUFFER_BYTES: u64 = 0x800;

struct RotatingBuffer {
    shell: usize,
    backings: [OwnedBuffer; 2],
}

static OWNER: Mutex<Option<RotatingBuffer>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_full_rotating_buffer_shell: AtomicUsize = AtomicUsize::new(0);

/// # Safety
/// The byte-checked full FXDB producer supplies its original zeroed shell.
/// The title owns the shell, while the retained process renderer owns the
/// native allocations. Legacy binds and shell teardown are gated separately.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_full_rotating_buffer(
    shell: *const u8,
    flags: u32,
    elements: u32,
    stride: u32,
    source: usize,
    mode: u32,
    image: *const u8,
) -> u32 {
    let prepare = || -> Result<u32> {
        ensure!(
            !image.is_null() && !shell.is_null(),
            "missing rotating buffer producer"
        );
        ensure!(
            flags == 0 && elements == 1 && stride == ELEMENT_BYTES && source == 0 && mode == 0,
            "unexpected rotating buffer shape: {flags:#x}/{elements}/{stride:#x}/{source:#x}/{mode}"
        );
        ensure!(
            unsafe { image.add((*TITLE_SHELL)).cast::<*const u8>().read_unaligned() } == shell
                && unsafe { std::slice::from_raw_parts(shell, 0x40) }
                    .iter()
                    .all(|&byte| byte == 0),
            "rotating buffer shell is not the cold title owner"
        );
        with_startup_device(|instance, physical, device| {
            let mut owner = OWNER
                .lock()
                .ok()
                .context("rotating buffer owner poisoned")?;
            ensure!(owner.is_none(), "rotating buffer already published");
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let create = || unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BUFFER_BYTES,
                    vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            };
            let candidate = (|| {
                Ok::<_, anyhow::Error>(RotatingBuffer {
                    shell: shell.addr(),
                    backings: [create()?, create()?],
                })
            })();
            let candidate = match candidate {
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
                    eprintln!(
                        "SkylineVice full FXDB rotating buffer allocation refused: {error:#}"
                    );
                    return Ok(0);
                }
                other => other?,
            };
            eprintln!(
                "SkylineVice published full FXDB rotating constant buffer shell={:#x} bytes={ELEMENT_BYTES:#x} children={:?}",
                candidate.shell,
                candidate.backings.each_ref().map(OwnedBuffer::handle),
            );
            *owner = Some(candidate);
            skylinevice_full_rotating_buffer_shell.store(shell.addr(), Ordering::Release);
            Ok(1)
        })
    };
    prepare().unwrap_or_else(|error| {
        eprintln!("SkylineVice full FXDB rotating buffer stopped: {error:#}");
        2
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_full_rotating_buffer(shell: usize) -> bool {
    let Ok(mut owner) = OWNER.lock() else {
        return false;
    };
    if let Some(binding) = owner.as_ref() {
        if binding.shell != shell {
            return false;
        }
        // All active consumers still stop before using these buffers.
        *owner = None;
        skylinevice_full_rotating_buffer_shell.store(0, Ordering::Release);
    }
    true
}
