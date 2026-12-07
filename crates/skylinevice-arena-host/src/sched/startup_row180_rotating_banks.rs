//! Native lanes for the early renderer's eight rotating buffer banks.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const SLOTS_LEN: usize = 8;
static SLOTS: std::sync::LazyLock<[usize; SLOTS_LEN]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("Row180RotatingBanksGlobal0BDB05A8"), sv_core::sym!("Row180RotatingBanksGlobal0BDB05A0"), sv_core::sym!("Row180RotatingBanksGlobal0BDB0628"), sv_core::sym!("Row180RotatingBanksGlobal0BDB0638"), sv_core::sym!("Row180RotatingBanksGlobal0BDB0640"), sv_core::sym!("Row180RotatingBanksGlobal0BDB7EA8"), sv_core::sym!("Row180RotatingBanksGlobal0BDB0630"), sv_core::sym!("Row180RotatingBanksGlobal0BDB7EB0"),
]);
const LANE_COUNT: usize = 2;
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

struct Bank {
    image: usize,
    shell: usize,
    generation: u64,
    count: u32,
    stride: u32,
    selector: u8,
    lanes: [OwnedBuffer; LANE_COUNT],
}

pub(crate) struct RotatingBankLane {
    bank: Arc<Bank>,
    index: usize,
}

impl RotatingBankLane {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.bank.lanes[self.index].handle())
            .range(u64::from(self.bank.count) * u64::from(self.bank.stride))
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.bank.count, self.bank.stride)
    }

    pub(crate) fn selector(&self) -> u8 {
        self.bank.selector
    }

    pub(crate) fn identity(&self) -> (u64, usize) {
        (self.bank.generation, self.index)
    }

    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.bank.clone())
    }
}

static BANKS: Mutex<[Option<Arc<Bank>>; SLOTS_LEN]> = Mutex::new([const { None }; SLOTS_LEN]);
static WRITERS: Mutex<()> = Mutex::new(());

/// Pass the lane selected by the original owner. The native bank carries
/// no separate frame counter or slot rotation.
pub(crate) fn acquire(
    image: usize,
    slot_elf: usize,
    lane: usize,
) -> Result<Option<RotatingBankLane>> {
    let index = SLOTS
        .iter()
        .position(|&slot| slot == slot_elf)
        .context("unknown row 180 rotating bank")?;
    ensure!(lane < LANE_COUNT, "invalid row 180 rotating bank lane");
    let banks = BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 rotating bank lock poisoned"))?;
    let Some(bank) = &banks[index] else {
        return Ok(None);
    };
    ensure!(bank.image == image, "row 180 rotating bank image changed");
    Ok(Some(RotatingBankLane {
        bank: bank.clone(),
        index: lane,
    }))
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ptr::read_unaligned((base + offset) as *const T) }
}

fn nullable(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

// 0 original route, 1 native success, 2 guard, 3 native allocation failure.
unsafe fn prepare(image: usize, index: usize, saved: usize) -> Result<u32> {
    let slot = *SLOTS.get(index).context("invalid row 180 rotating bank")?;
    ensure!(image != 0 && saved != 0, "missing rotating bank producer");
    let arg = |offset| unsafe { read::<usize>(saved, offset) };
    let shell = arg(0x20);
    ensure!(
        shell != 0 && shell == unsafe { read::<usize>(image, PE_SHIFT + slot) },
        "rotating bank CPU owner changed"
    );
    let _writer = WRITERS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 rotating bank writer lock poisoned"))?;
    let mut banks = BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 rotating bank lock poisoned"))?;
    let title_children =
        unsafe { read::<usize>(shell, 0) | read::<usize>(shell, 8) | read::<usize>(shell, 0x10) };
    if title_children != 0 {
        ensure!(
            banks[index].is_none(),
            "rotating bank mixes title and native children"
        );
        return Ok(0);
    }
    if let Some(bank) = &banks[index] {
        ensure!(
            bank.image == image && bank.shell == shell,
            "rotating bank replaced its CPU owner without retirement"
        );
    }
    let large = unsafe { read::<u8>(image, PE_SHIFT + sv_core::sym!("WitnessR36C2WitnessG58")) };
    ensure!(large <= 1, "invalid rotating bank mode flag");
    let (count, stride) = match index {
        0 => (if large == 0 { 0x1800 } else { 0x4000 }, 0xb0),
        1 => (0x4000, 0x74),
        2 => (0x2000, 0x44),
        3 => (0x1f, 4),
        4 => {
            let config = unsafe { read::<usize>(image, PE_SHIFT + sv_core::sym!("Row180RotatingBanksGlobal0E6C70D8")) };
            ensure!(
                config != 0,
                "missing renderer rotating-bank capacity configuration"
            );
            (unsafe { read::<u32>(config, 0xc) }, 0x14)
        }
        5 => (0x1800, 8),
        6 => (if large == 0 { 0x6000 } else { 0x10000 }, 0x30),
        7 => (0x4000, 4),
        _ => unreachable!(),
    };
    let selector = if index == 7 { 0x27 } else { 0x2d };
    ensure!(
        [
            arg(0x28),
            arg(0x30),
            arg(0x38),
            arg(0x18),
            arg(0x10),
            arg(0xd0),
            arg(0xd8),
            arg(0xe0)
        ] == [
            0,
            count as usize,
            stride as usize,
            1,
            0,
            8,
            usize::from(selector),
            0
        ],
        "rotating bank count, source, selector or allocation flags changed"
    );

    // The title destroys old children before trying to create the new pair.
    // Recordings retain the old generation even after the slot is cleared.
    let old = banks[index].take();
    drop(banks);
    drop(old);
    unsafe { ptr::write_unaligned((shell + 0x18) as *mut u32, 0) };
    if count == 0 {
        return Ok(3);
    }
    let size = u64::from(count) * u64::from(stride);
    let allocation = with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            size <= u64::from(limits.max_storage_buffer_range),
            "rotating bank range unsupported"
        );
        let properties = unsafe { instance.get_physical_device_memory_properties(physical) };
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_DST
            | vk::BufferUsageFlags::TRANSFER_SRC;
        let allocate = || unsafe {
            OwnedBuffer::allocate(
                device,
                &properties,
                size,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        };
        Ok([allocate()?, allocate()?])
    });
    let lanes = match allocation {
        Ok(lanes) => lanes,
        Err(error) if nullable(&error) => {
            eprintln!("SkylineVice rotating bank {slot:08x} returned false: {error:#}");
            return Ok(3);
        }
        Err(error) => return Err(error),
    };
    let generation = NEXT_GENERATION
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| anyhow::anyhow!("row 180 rotating bank generation exhausted"))?;
    BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 rotating bank lock poisoned"))?[index] =
        Some(Arc::new(Bank {
            image,
            shell,
            generation,
            count,
            stride,
            selector,
            lanes,
        }));
    eprintln!(
        "SkylineVice row 180 rotating bank {slot:08x}: two {count:#x} x {stride:#x} buffers, generation {generation}"
    );
    Ok(1)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_rotating_bank(
    image: usize,
    index: usize,
    saved: usize,
) -> u32 {
    match unsafe { prepare(image, index, saved) } {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice rotating bank factory {index}: {error:#}");
            2
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_rotating_bank(
    image: usize,
    index: usize,
) -> bool {
    let Some(&slot) = SLOTS.get(index) else {
        return false;
    };
    let Ok(_writer) = WRITERS.lock() else {
        return false;
    };
    let Ok(mut banks) = BANKS.lock() else {
        return false;
    };
    let Some(bank) = &banks[index] else {
        return true;
    };
    if bank.image != image
        || bank.shell != unsafe { read::<usize>(image, PE_SHIFT + slot) }
        || unsafe {
            read::<usize>(bank.shell, 0)
                | read::<usize>(bank.shell, 8)
                | read::<usize>(bank.shell, 0x10)
        } != 0
    {
        return false;
    }
    let old = banks[index].take();
    drop(banks);
    drop(old);
    true
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_row180_rotating_bank(
    image: usize,
    index: usize,
    site: u32,
) -> bool {
    let Some(&slot) = SLOTS.get(index) else {
        return false;
    };
    if matches!(acquire(image, slot, 0), Ok(None)) {
        return true;
    }
    eprintln!("SkylineVice rotating bank {slot:08x} requires native access at ELF {site:08x}");
    false
}
