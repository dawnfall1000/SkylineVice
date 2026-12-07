//! The row 180 global default structured binding.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::ptr;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailRow180StructuredDefaultBufferLegacySlot") + PE_SHIFT);
const VIRTUAL_RETURN: usize = 0x03DF_11FD + PE_SHIFT;
static ROW_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ResumeRetailAfterWeatheringModeTwoCallbackIteration") + PE_SHIFT);
const BYTES: usize = 0x240;

pub(crate) struct Row180DefaultBuffer {
    image: usize,
    backing: OwnedBuffer,
}

impl Row180DefaultBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.handle())
            .range(BYTES as u64)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

static OWNER: Mutex<Option<Arc<Row180DefaultBuffer>>> = Mutex::new(None);

pub(crate) fn acquire(image: usize) -> Result<Option<Arc<Row180DefaultBuffer>>> {
    let owner = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 buffer lock poisoned"))?;
    if let Some(buffer) = owner.as_ref() {
        ensure!(buffer.image == image, "row 180 buffer image changed");
    }
    Ok(owner.clone())
}

unsafe fn word(base: usize, offset: usize) -> usize {
    unsafe { ptr::read_unaligned((base + offset) as *const usize) }
}

unsafe fn prepare(image: usize, saved: usize, frame: usize) -> Result<u32> {
    ensure!(image != 0, "missing row 180 image");
    let mut owner = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 buffer lock poisoned"))?;
    let frame_return = unsafe { word(frame, 8) };
    let on_route = frame_return == image + VIRTUAL_RETURN
        && unsafe { word(word(frame, 0), 8) } == image + (*ROW_RETURN);
    let stock = unsafe { word(image, (*SLOT)) };
    if !on_route || stock != 0 {
        ensure!(
            owner.is_none(),
            "row 180 native buffer already owns this slot"
        );
        return Ok(0);
    }
    if let Some(previous) = owner.as_ref() {
        ensure!(previous.image == image, "row 180 buffer image changed");
    }
    let source = frame
        .checked_sub(0x260)
        .context("invalid row 180 source frame")?;
    let recipe = frame
        .checked_sub(0x288)
        .context("invalid row 180 recipe frame")?;
    let arg = |offset| unsafe { word(saved, offset) };
    ensure!(
        [
            arg(0x20),
            arg(0x28),
            arg(0x30),
            arg(0x38),
            arg(0x18),
            arg(0x10),
            arg(0xd0),
            arg(0xd8),
            arg(0xe0)
        ] == [1, BYTES, 0, recipe, 8, 0, 0x2d, 0, 0]
            && unsafe { word(recipe, 0) } == source
            && unsafe { word(recipe, 8) } == BYTES
            && unsafe { word(recipe, 0x10) | word(recipe, 0x18) | word(recipe, 0x1d) } == 0,
        "row 180 structured buffer recipe changed"
    );
    let payload = unsafe { ptr::read_unaligned(source as *const [u8; BYTES]) };
    ensure!(payload == [0; BYTES], "row 180 default payload changed");
    let allocation = with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            BYTES as u32 <= limits.max_storage_buffer_range,
            "row 180 buffer range unsupported"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let backing = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                BYTES as u64,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        };
        let mut backing = match backing {
            Ok(backing) => backing,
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
                eprintln!("SkylineVice row 180 default buffer returned null: {error:#}");
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        unsafe { backing.write_full(&payload)? };
        Ok(Some(Arc::new(Row180DefaultBuffer { image, backing })))
    })?;
    *owner = allocation;
    if owner.is_some() {
        eprintln!(
            "SkylineVice retained row 180 structured default buffer: 1 element, {BYTES} initialized bytes"
        );
        Ok(1)
    } else {
        Ok(3)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_default_buffer(
    image: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    match unsafe { prepare(image, saved, frame) } {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice row 180 default buffer: {error:#}");
            2
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_default_buffer(image: usize) -> bool {
    let Ok(mut owner) = OWNER.lock() else {
        return false;
    };
    let Some(buffer) = owner.as_ref() else {
        return true;
    };
    if buffer.image != image || unsafe { word(image, (*SLOT)) } != 0 {
        eprintln!("SkylineVice row 180 default buffer retirement lost slot ownership");
        return false;
    }
    owner.take();
    true
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_row180_default_buffer_edge(
    image: usize,
    site: u32,
) -> bool {
    if matches!(acquire(image), Ok(None)) {
        return true;
    }
    eprintln!("SkylineVice row 180 default buffer edge awaits native binding at ELF {site:08X}");
    false
}
