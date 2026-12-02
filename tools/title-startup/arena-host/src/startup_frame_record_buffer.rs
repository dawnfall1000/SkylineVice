//! Rotating structured records created by the title at ELF 02F35438.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_output::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const OWNER_RVA: usize = 0x0b54_6598;
const MODE: u32 = 2;
const ROWS: u32 = 0x68;
const STRIDE: u32 = 0x88;
const BYTES: usize = (ROWS * STRIDE) as usize;
const SLOT_COUNT: usize = 3;

struct FrameRecords {
    image: usize,
    shell: usize,
    slots: Option<[Arc<OwnedBuffer>; SLOT_COUNT]>,
    populated: [bool; SLOT_COUNT],
}

static RECORDS: Mutex<Option<FrameRecords>> = Mutex::new(None);

unsafe fn matches_owner(image: *const u8, shell: *const u8) -> bool {
    !image.is_null()
        && !shell.is_null()
        && unsafe {
            image
                .wrapping_add(OWNER_RVA)
                .cast::<*const u8>()
                .read_unaligned()
        } == shell
}

fn allocate_slots() -> Result<[Arc<OwnedBuffer>; SLOT_COUNT]> {
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            BYTES as u32 <= limits.max_storage_buffer_range,
            "frame record buffer exceeds device range"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let allocate = || unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                BYTES as u64,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
            .map(Arc::new)
        };
        Ok([allocate()?, allocate()?, allocate()?])
    })
}

/// 1 means all three buffers are allocated, 0 preserves allocation failure,
/// and 2 means the verified producer contract was violated.
///
/// # Safety
/// The byte-checked ELF 02F35438 call supplies the freshly zeroed, published
/// title shell and original arguments. The wrapper's original R9D is zero.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_frame_records(
    image: *const u8,
    shell: *mut u8,
    mode: u32,
    rows: u32,
    stride: u32,
    source: *const u8,
) -> u32 {
    effect_bridge_result("startup frame records", || {
        ensure!(unsafe { matches_owner(image, shell) }, "frame record shell is not the title owner");
        ensure!(mode == MODE && rows == ROWS && stride == STRIDE && source.is_null(),
            "unexpected frame record producer arguments");
        let mut registry = RECORDS.lock().ok().context("frame record owner lock poisoned")?;
        ensure!(registry.is_none(), "frame record owner is already published");
        ensure!((0..SLOT_COUNT).all(|slot| unsafe {
            shell.cast::<usize>().add(slot).read_unaligned() == 0
        }), "frame record shell already has stock children");

        // Stock writes the rotating mode before creating the first child.
        // A partial native creation drops every child before publication.
        unsafe { shell.add(0x18).cast::<u32>().write_unaligned(mode) };
        let slots = match allocate_slots() {
            Ok(slots) => Some(slots),
            Err(error) => {
                eprintln!("SkylineVice frame record allocation failed: {error:#}");
                None
            }
        };
        let success = slots.is_some();
        *registry = Some(FrameRecords {
            image: image.addr(),
            shell: shell.addr(),
            slots,
            populated: [false; SLOT_COUNT],
        });
        if success {
            eprintln!("SkylineVice allocated {SLOT_COUNT} frame record buffers, {ROWS} x {STRIDE} bytes each");
        }
        Ok(u32::from(success))
    }).unwrap_or(2)
}

/// Replaces the stock map and complete copy, using its selected slot.
/// 1 means written, 0 preserves a failed map, and 2 diagnoses invalid input.
///
/// # Safety
/// The stock writer at ELF 0133C53F supplies the original 0x3740-byte CPU
/// source and slot selected by ELF 0021EC00.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_write_startup_frame_records(
    image: *const u8,
    shell: *const u8,
    slot: u32,
    source: *const u8,
    bytes: usize,
) -> u32 {
    effect_bridge_result("startup frame record writer", || {
        let slot = slot as usize;
        ensure!(
            unsafe { matches_owner(image, shell) }
                && slot < SLOT_COUNT
                && !source.is_null()
                && bytes == BYTES,
            "invalid frame record write"
        );
        let mut registry = RECORDS
            .lock()
            .ok()
            .context("frame record owner lock poisoned")?;
        let owner = registry
            .as_mut()
            .filter(|owner| owner.image == image.addr() && owner.shell == shell.addr())
            .context("frame record writer has no matching owner")?;
        let Some(buffer) = owner
            .slots
            .as_mut()
            .and_then(|slots| Arc::get_mut(&mut slots[slot]))
        else {
            return Ok(0);
        };
        let source = unsafe { std::slice::from_raw_parts(source, bytes) };
        if let Err(error) = unsafe { buffer.write_full(source) } {
            owner.populated[slot] = false;
            eprintln!("SkylineVice frame record slot {slot} write failed: {error:#}");
            return Ok(0);
        }
        owner.populated[slot] = true;
        Ok(1)
    })
    .unwrap_or(2)
}

/// Acquire a populated slot for a native binding. The submitter retains the
/// returned owner through GPU completion.
pub(crate) fn startup_frame_record_buffer(
    image: usize,
    shell: usize,
    slot: usize,
) -> Option<Arc<OwnedBuffer>> {
    let registry = RECORDS.lock().ok()?;
    let owner = registry
        .as_ref()
        .filter(|owner| owner.image == image && owner.shell == shell)?;
    if !*owner.populated.get(slot)? {
        return None;
    }
    Some(Arc::clone(owner.slots.as_ref()?.get(slot)?))
}

/// Distinguish the native shell before any stock child descriptor dereference.
/// 1 is native, 0 is foreign, and 2 is an invalid owner state.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_frame_records_native(shell: usize) -> u32 {
    let Ok(registry) = RECORDS.lock() else {
        return 2;
    };
    u32::from(registry.as_ref().is_some_and(|owner| owner.shell == shell))
}

/// Retire the exact owner before stock frees the title shell. Command-owned
/// references independently retain the backing through their GPU completion.
/// Returns 1 for retirement, 0 for a foreign shell, and 2 for invalid state.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_frame_records(image: usize, shell: usize) -> u32 {
    let Ok(mut registry) = RECORDS.lock() else {
        return 2;
    };
    let Some(owner) = registry.as_ref().filter(|owner| owner.shell == shell) else {
        return 0;
    };
    if owner.image != image {
        return 2;
    }
    *registry = None;
    1
}
