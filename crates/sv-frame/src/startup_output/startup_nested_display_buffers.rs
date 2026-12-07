//! The two float4 buffers published by the normal row 179 display bank.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::ptr;
use std::sync::{Arc, Mutex};

static SHELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("NestedDisplayBuffersAddress0C57D720") + 0x10000);
const PARAMETERS: usize = 0x48;
const WORK: usize = 0x50;
const WORK_VIEW: usize = 0x58;
const BYTES: usize = 2 * 16;
const FORMAT: vk::Format = vk::Format::R32G32B32A32_SFLOAT;

static WORK_FACTORY: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("NestedDisplayBuffersFactoriesAnchor1") as u32);
static VIEW_FACTORY: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("NestedDisplayBuffersFactoriesAnchor2") as u32);
static PARAMETERS_FACTORY: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("NestedDisplayBuffersFactoriesAnchor3") as u32);
static RETIRE_VIEW: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("NestedDisplayBuffersRetireLoadsAnchor4") as u32);
static RETIRE_WORK: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("NestedDisplayBuffersRetireLoadsAnchor5") as u32);
static RETIRE_PARAMETERS: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("NestedDisplayBuffersRetireLoadsAnchor6") as u32);

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;
const NULL: u32 = 3;
const STOCK_NULL_TRAP: u32 = 4;

pub struct DisplayBufferView {
    device: Device,
    view: vk::BufferView,
    backing: Arc<OwnedBuffer>,
}

impl Drop for DisplayBufferView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

impl DisplayBufferView {
    pub fn texel(&self) -> vk::BufferView {
        self.view
    }

    pub fn buffer_range(&self) -> (vk::Buffer, vk::DeviceSize) {
        (self.backing.handle(), BYTES as u64)
    }

    pub fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

#[derive(Clone, Copy)]
pub enum DisplayBufferBinding {
    WorkInline,
    WorkExplicit,
    ParametersInline,
}

struct Bank {
    image: usize,
    work: Option<Arc<DisplayBufferView>>,
    explicit_view: Option<Arc<DisplayBufferView>>,
    parameters: Option<Arc<DisplayBufferView>>,
    view_pending: bool,
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

pub fn acquire(
    image: usize,
    binding: DisplayBufferBinding,
) -> Result<Option<Arc<DisplayBufferView>>> {
    let owner = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("display buffer lock poisoned"))?;
    let Some(bank) = owner.as_ref() else {
        return Ok(None);
    };
    ensure!(bank.image == image, "display buffer bank image changed");
    Ok(match binding {
        DisplayBufferBinding::WorkInline => bank.work.clone(),
        DisplayBufferBinding::WorkExplicit => bank.explicit_view.clone(),
        DisplayBufferBinding::ParametersInline => bank.parameters.clone(),
    })
}

fn nullable<T>(result: Result<T>, operation: &str) -> Result<Option<T>> {
    match result {
        Ok(resource) => Ok(Some(resource)),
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
            eprintln!("SkylineVice display buffer {operation} returned null: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn view(device: &Device, backing: Arc<OwnedBuffer>) -> Result<Arc<DisplayBufferView>> {
    let info = vk::BufferViewCreateInfo::default()
        .buffer(backing.handle())
        .format(FORMAT)
        .range(BYTES as u64);
    let view = unsafe { device.create_buffer_view(&info, None) }
        .context("create float4 display buffer view")?;
    Ok(Arc::new(DisplayBufferView {
        device: device.clone(),
        view,
        backing,
    }))
}

fn check_format(instance: &Instance, physical: vk::PhysicalDevice) -> Result<()> {
    let features = unsafe { instance.get_physical_device_format_properties(physical, FORMAT) };
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    ensure!(
        features.buffer_features.contains(
            vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
                | vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
        ) && limits.max_texel_buffer_elements >= 2,
        "device lacks the two-texel float4 display buffer binding"
    );
    Ok(())
}

fn allocate(source: Option<[u8; BYTES]>) -> Result<Option<Arc<DisplayBufferView>>> {
    with_startup_device(|instance, physical, device| {
        check_format(instance, physical)?;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let flags = if source.is_some() {
            vk::MemoryPropertyFlags::HOST_VISIBLE
        } else {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        };
        let usage =
            vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
        let allocation =
            unsafe { OwnedBuffer::allocate(device, &memory, BYTES as u64, usage, flags) };
        let Some(mut backing) = nullable(allocation, "allocation")? else {
            return Ok(None);
        };
        if let Some(bytes) = source {
            unsafe { backing.write_full(&bytes)? };
        }
        // Stock inline view setup is checked separately from backing allocation.
        view(device, Arc::new(backing)).map(Some)
    })
}

unsafe fn word(base: usize, offset: usize) -> usize {
    unsafe { ptr::read_unaligned((base + offset) as *const usize) }
}

unsafe fn stock_slots(shell: usize) -> [usize; 3] {
    [WORK, WORK_VIEW, PARAMETERS].map(|offset| unsafe { word(shell, offset) })
}

unsafe fn prepare(
    image: usize,
    site: u32,
    shell: usize,
    saved: usize,
    frame: usize,
) -> Result<u32> {
    if image == 0 || image.checked_add(*SHELL) != Some(shell) {
        return Ok(STOCK);
    }
    let mut owner = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("display buffer lock poisoned"))?;
    let slots = unsafe { stock_slots(shell) };
    if owner.is_none() && (site != *WORK_FACTORY || slots != [0; 3]) {
        return Ok(STOCK);
    }
    ensure!(
        slots == [0; 3],
        "display buffer stock pointers changed during native ownership"
    );
    let bank = owner.get_or_insert_with(|| Bank {
        image,
        work: None,
        explicit_view: None,
        parameters: None,
        view_pending: false,
    });
    ensure!(bank.image == image, "display buffer bank image changed");
    // _SAVE exposes original register arguments and pre-CALL outgoing stack arguments.
    let arg = |offset| unsafe { word(saved, offset) };
    if site == *VIEW_FACTORY {
        ensure!(
            bank.view_pending,
            "display buffer view producer is out of order"
        );
        let recipe = frame
            .checked_sub(0x24)
            .context("invalid display view frame")?;
        ensure!(
            arg(0x20) == 0
                && arg(0x28) == recipe
                && arg(0x30) == 0
                && unsafe { word(recipe, 0) } == 0xFFFF_FFFF_0000_0000
                && unsafe { ptr::read_unaligned((recipe + 8) as *const u32) } == 0,
            "display buffer full-view recipe changed"
        );
        bank.view_pending = false;
        let Some(root) = bank.work.as_ref() else {
            return Ok(STOCK_NULL_TRAP);
        };
        let backing = root.backing.clone();
        bank.explicit_view.take();
        bank.explicit_view =
            with_startup_device(|_, _, device| nullable(view(device, backing), "explicit view"))?;
        return Ok(if bank.explicit_view.is_some() {
            NATIVE
        } else {
            NULL
        });
    }

    ensure!(
        [
            arg(0x20),
            arg(0x28),
            arg(0x30),
            arg(0x18),
            arg(0x10),
            arg(0xd0),
            arg(0xd8),
            arg(0xe0)
        ] == [2, 0x10, 1, 0x88, 0, 0xff, 2, 0],
        "display buffer factory input changed at ELF {site:08X}"
    );
    match site {
        candidate if candidate == *WORK_FACTORY => {
            ensure!(
                !bank.view_pending && arg(0x38) == 0,
                "display work buffer initialization changed"
            );
            bank.work.take();
            bank.work = allocate(None)?;
            bank.view_pending = true;
            Ok(if bank.work.is_some() { NATIVE } else { NULL })
        }
        candidate if candidate == *PARAMETERS_FACTORY => {
            let record = frame.checked_sub(0x68).context("invalid parameter frame")?;
            let data = frame.checked_sub(0x40).context("invalid parameter data")?;
            ensure!(
                !bank.view_pending
                    && arg(0x38) == record
                    && unsafe { word(record, 0) } == data
                    && unsafe { word(record, 8) } == BYTES
                    && unsafe { word(record, 0x10) } == 0,
                "display parameter buffer source changed"
            );
            let payload = unsafe { ptr::read_unaligned(data as *const [u8; BYTES]) };
            bank.parameters.take();
            bank.parameters = allocate(Some(payload))?;
            Ok(if bank.parameters.is_some() {
                NATIVE
            } else {
                NULL
            })
        }
        _ => anyhow::bail!("unknown display buffer factory at ELF {site:08X}"),
    }
}

pub unsafe fn prepare_nested_display_buffer(
    image: usize,
    site: u32,
    shell: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    match unsafe { prepare(image, site, shell, saved, frame) } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice display buffer producer at ELF {site:08X}: {error:#}");
            REJECT
        }
    }
}

pub unsafe fn retire_nested_display_buffer(
    image: usize,
    site: u32,
) -> bool {
    let Ok(mut owner) = BANK.lock() else {
        return false;
    };
    let Some(bank) = owner.as_mut() else {
        return true;
    };
    if bank.image != image || unsafe { stock_slots(image + *SHELL) } != [0; 3] {
        eprintln!("SkylineVice display buffer retirement mismatch at ELF {site:08X}");
        return false;
    }
    match site {
        candidate if candidate == *RETIRE_VIEW => {
            bank.explicit_view.take();
        }
        candidate if (candidate == *RETIRE_WORK) && (bank.explicit_view.is_none()) => {
            bank.work.take();
        }
        candidate if (candidate == *RETIRE_PARAMETERS) && (bank.explicit_view.is_none() && bank.work.is_none()) => {
            owner.take();
        }
        _ => return false,
    }
    true
}

pub fn check_nested_display_buffer_read(
    image: usize,
    site: u32,
) -> bool {
    let binding = match site {
        candidate if candidate == sv_core::sym!("NestedDisplayBuffersReadsAnchor10") as u32 => DisplayBufferBinding::WorkInline,
        candidate if candidate == sv_core::sym!("NestedDisplayBuffersReadsAnchor7") as u32 || candidate == sv_core::sym!("NestedDisplayBuffersReadsAnchor8") as u32 || candidate == sv_core::sym!("NestedDisplayBuffersReadsAnchor9") as u32 => DisplayBufferBinding::WorkExplicit,
        _ => return false,
    };
    if matches!(acquire(image, binding), Ok(None)) {
        return true;
    }
    eprintln!("SkylineVice display buffer bind awaits native recording at ELF {site:08X}");
    false
}
