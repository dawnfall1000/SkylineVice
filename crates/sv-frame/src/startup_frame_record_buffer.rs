//! Rotating structured records created by the title at ELF 02F35438.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Weak};

const MODE: u32 = 2;
const ROWS: u32 = 0x68;
pub const STRIDE: u32 = 0x88;
pub const BYTES: usize = (ROWS * STRIDE) as usize;
const SLOT_COUNT: usize = 3;

struct FrameRecords<T = OwnedBuffer> {
    image: usize,
    shell: usize,
    generation: Arc<()>,
    slots: Option<[Arc<T>; SLOT_COUNT]>,
    populated: [bool; SLOT_COUNT],
}

static RECORDS: Mutex<Option<FrameRecords>> = Mutex::new(None);

unsafe fn matches_owner(image: *const u8, shell: *const u8) -> bool {
    !image.is_null()
        && !shell.is_null()
        && unsafe {
            image
                .wrapping_add(sv_core::sym!("RetailFrameRecordShellOwnerCell") + 0x10000)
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
pub unsafe fn prepare_startup_frame_records(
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
            generation: Arc::new(()),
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
pub unsafe fn write_startup_frame_records(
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

/// A persistent binding at 00927180 selects a shell generation and rotation
/// slot. Even a weak reference to the buffer would prevent the CPU writer
/// from obtaining exclusive access via Arc::get_mut, so track a separate tag.
#[derive(Clone, Debug)]
pub struct FrameRecordTicket {
    image: usize,
    shell: usize,
    slot: usize,
    generation: Weak<()>,
}

fn selected_ticket<T>(
    owner: Option<&FrameRecords<T>>, image: usize, shell: usize, slot: usize,
) -> Result<Option<FrameRecordTicket>> {
    let Some(owner) = owner.filter(|owner| owner.shell == shell) else {
        return Ok(None);
    };
    ensure!(owner.image == image, "frame record ticket crossed title images");
    ensure!(owner.slots.is_some(), "frame record ticket after failed allocation");
    ensure!(slot < SLOT_COUNT, "invalid frame record ticket slot {slot}");
    Ok(Some(FrameRecordTicket {
        image, shell, slot, generation: Arc::downgrade(&owner.generation),
    }))
}

/// Return None only for a foreign shell. A native slot can be published
/// before its first write, but the draw must acquire a populated buffer.
pub fn frame_record_ticket(image: usize, shell: usize, slot: usize) -> Result<Option<FrameRecordTicket>> {
    let registry = RECORDS.lock().ok().context("frame record owner lock poisoned")?;
    selected_ticket(registry.as_ref(), image, shell, slot)
}

impl FrameRecordTicket {
    fn acquire_from<T>(&self, owner: Option<&FrameRecords<T>>) -> Result<Arc<T>> {
        let owner = owner.context("frame record owner retired")?;
        ensure!(owner.image == self.image && owner.shell == self.shell
            && self.generation.ptr_eq(&Arc::downgrade(&owner.generation)),
            "frame record owner generation changed");
        let slots = owner.slots.as_ref().context("frame record buffers unavailable")?;
        let buffer = slots.get(self.slot).context("invalid frame record slot")?;
        ensure!(owner.populated[self.slot], "frame record slot {} has no current data", self.slot);
        Ok(Arc::clone(buffer))
    }

    /// Lease the selected slot at consumption. The caller retains the
    /// returned buffer through GPU completion.
    pub fn acquire(&self) -> Result<Arc<OwnedBuffer>> {
        let registry = RECORDS.lock().ok().context("frame record owner lock poisoned")?;
        self.acquire_from(registry.as_ref())
    }
}

/// An order-only declaration may accept an allocated slot before its first write.
/// Actual bindings still require a populated slot at consumption.
pub enum FrameRecordOrder<T = OwnedBuffer> {
    Foreign,
    Unpopulated,
    Populated(Arc<T>),
}

fn selected_order<T>(owner: Option<&FrameRecords<T>>, image: usize, shell: usize, slot: usize) -> Result<FrameRecordOrder<T>> {
    let Some(owner) = owner.filter(|owner| owner.shell == shell) else {
        return Ok(FrameRecordOrder::Foreign);
    };
    ensure!(owner.image == image, "frame record declaration crossed title images");
    let slots = owner.slots.as_ref().context("frame record declaration after failed allocation")?;
    let buffer = slots.get(slot).context("invalid frame record declaration slot")?;
    Ok(if owner.populated[slot] {
        FrameRecordOrder::Populated(Arc::clone(buffer))
    } else {
        FrameRecordOrder::Unpopulated
    })
}

/// Resolve the exact shell and slot selected by 0021EC00 at 06F69FE6 in one
/// registry lookup. A populated slot is leased before releasing the lock.
pub fn startup_frame_record_order(image: usize, shell: usize, slot: usize) -> Result<FrameRecordOrder> {
    let registry = RECORDS.lock().ok().context("frame record owner lock poisoned")?;
    selected_order(registry.as_ref(), image, shell, slot)
}

/// Acquire a populated slot for a native binding. The submitter retains the
/// returned owner through GPU completion.
pub fn startup_frame_record_buffer(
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
pub fn startup_frame_records_native(shell: usize) -> u32 {
    let Ok(registry) = RECORDS.lock() else {
        return 2;
    };
    u32::from(registry.as_ref().is_some_and(|owner| owner.shell == shell))
}

/// Retire the exact owner before stock frees the title shell. Command-owned
/// references independently retain the backing through their GPU completion.
/// Returns 1 for retirement, 0 for a foreign shell, and 2 for invalid state.
pub fn retire_startup_frame_records(image: usize, shell: usize) -> u32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_record_order_distinguishes_foreign_unwritten_and_invalid_slots() {
        let mut owner = FrameRecords { image: 1, shell: 2, generation: Arc::new(()), slots: None, populated: [false; SLOT_COUNT] };
        assert!(matches!(selected_order(Some(&owner), 1, 3, 0).unwrap(), FrameRecordOrder::Foreign));
        assert!(selected_order(Some(&owner), 1, 2, 0).is_err());
        owner.slots = Some(std::array::from_fn(Arc::new));
        assert!(selected_order(Some(&owner), 3, 2, 0).is_err());
        assert!(selected_order(Some(&owner), 1, 2, SLOT_COUNT).is_err());
        assert!(matches!(selected_order(Some(&owner), 1, 2, 0).unwrap(), FrameRecordOrder::Unpopulated));
        assert_eq!(Arc::strong_count(&owner.slots.as_ref().unwrap()[0]), 1);
    }

    #[test]
    fn frame_record_ticket_only_leases_at_consumption() -> Result<()> {
        let mut owner = FrameRecords {
            image: 1, shell: 2, generation: Arc::new(()),
            slots: Some(std::array::from_fn(Arc::new)),
            populated: [true, false, true],
        };
        assert!(selected_ticket(Some(&owner), 1, 3, 0)?.is_none());
        assert!(selected_ticket(Some(&owner), 3, 2, 0).is_err());
        assert!(selected_ticket(Some(&owner), 1, 2, SLOT_COUNT).is_err());
        let ticket = selected_ticket(Some(&owner), 1, 2, 1)?.unwrap();
        assert!(ticket.acquire_from(Some(&owner)).is_err());
        let slot = &mut owner.slots.as_mut().unwrap()[1];
        *Arc::get_mut(slot).unwrap() = 42;
        owner.populated[1] = true;
        let lease = ticket.acquire_from(Some(&owner))?;
        assert_eq!(*lease, 42);
        let slots = owner.slots.as_mut().unwrap();
        assert!(Arc::get_mut(&mut slots[1]).is_none());
        assert!(Arc::get_mut(&mut slots[0]).is_some());
        drop(lease);
        *Arc::get_mut(&mut slots[1]).unwrap() = 77;
        assert_eq!(*ticket.acquire_from(Some(&owner))?, 77);
        owner.populated[1] = false;
        assert!(ticket.acquire_from(Some(&owner)).is_err());
        owner.slots = None;
        assert!(selected_ticket(Some(&owner), 1, 2, 1).is_err());
        Ok(())
    }

    #[test]
    fn frame_record_ticket_rejects_retirement_and_shell_address_reuse() -> Result<()> {
        let make = || FrameRecords {
            image: 1, shell: 2, generation: Arc::new(()),
            slots: Some(std::array::from_fn(Arc::new)),
            populated: [true; SLOT_COUNT],
        };
        let owner = make();
        let ticket = selected_ticket(Some(&owner), 1, 2, 2)?.unwrap();
        let lease = ticket.acquire_from(Some(&owner))?;
        drop(owner);
        assert!(ticket.acquire_from::<usize>(None).is_err());
        let replacement = make();
        assert!(ticket.acquire_from(Some(&replacement)).is_err());
        let fresh = selected_ticket(Some(&replacement), 1, 2, 2)?.unwrap();
        assert!(!Arc::ptr_eq(&lease, &fresh.acquire_from(Some(&replacement))?));
        assert_eq!(*lease, 2);
        Ok(())
    }

    #[test]
    fn frame_record_order_leases_only_the_populated_selected_slot_until_completion() {
        let owner = FrameRecords {
            image: 1,
            shell: 2,
            generation: Arc::new(()),
            slots: Some(std::array::from_fn(Arc::new)),
            populated: [true, false, true],
        };
        let slots = owner.slots.as_ref().unwrap();
        let weak = Arc::downgrade(&slots[2]);
        let FrameRecordOrder::Populated(lease) = selected_order(Some(&owner), 1, 2, 2).unwrap() else { panic!() };
        assert!(Arc::ptr_eq(&slots[2], &lease));
        assert_eq!(Arc::strong_count(&slots[0]), 1);
        drop(owner);
        assert!(weak.upgrade().is_some());
        drop(lease);
        assert!(weak.upgrade().is_none());
    }
}
