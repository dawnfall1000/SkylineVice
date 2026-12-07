//! The row-180 pair of UINT16 streaming buffers and their full views.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static ROW_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180ComputeGraphAnchorsAnchor11"));
static SHELLS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("Row180StrideTwoShells0E4B5428"),
        sv_core::sym!("Row180StrideTwoShells0E4B54B8"),
    ]
});
const COUNTS: [u32; 2] = [0x82000, 0x460];
static CALLER_REJOINS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("Row180StrideTwoCallerRejoins025D3E34"),
        sv_core::sym!("Row180StrideTwoCallerRejoins025D3E45"),
    ]
});
static CACHE: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("Row180StrideTwoCache0E4B54A8"),
        sv_core::sym!("Row180StrideTwoCache0E4B5538"),
    ]
});
const ROOT: usize = 0x68;
const VIEW: usize = 0x70;
const FORMAT: vk::Format = vk::Format::R16_UINT;

struct Backing {
    allocation: OwnedBuffer,
    elements: u32,
}

pub(crate) struct StrideTwoView {
    device: Device,
    handle: vk::BufferView,
    backing: Arc<Backing>,
}

impl Drop for StrideTwoView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

impl StrideTwoView {
    pub(crate) fn texel(&self) -> vk::BufferView {
        self.handle
    }

    pub(crate) fn elements(&self) -> u32 {
        self.backing.elements
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Bank {
    image: usize,
    inline: Option<Arc<StrideTwoView>>,
    explicit: Option<Arc<StrideTwoView>>,
    // The full-range cache entry is keyed by the explicit view identity.
    // Its flag 0xC changes guest descriptor policy, not the byte range.
    cached: Option<Arc<StrideTwoView>>,
}

static BANKS: Mutex<[Option<Bank>; 2]> = Mutex::new([None, None]);

#[derive(Clone, Copy)]
pub(crate) enum View {
    Inline,
    Explicit,
    Cached,
}

pub(crate) fn acquire(
    image: usize,
    shell_elf: usize,
    view: View,
) -> Result<Option<Arc<StrideTwoView>>> {
    let index = SHELLS
        .iter()
        .position(|&shell| shell == shell_elf)
        .context("unknown row 180 stride-two shell")?;
    let banks = BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("stride-two bank lock poisoned"))?;
    let Some(bank) = banks[index].as_ref() else {
        return Ok(None);
    };
    ensure!(bank.image == image, "stride-two bank image changed");
    Ok(match view {
        View::Inline => &bank.inline,
        View::Explicit => &bank.explicit,
        View::Cached => &bank.cached,
    }
    .clone())
}

fn create_view(device: &Device, backing: Arc<Backing>) -> Result<Arc<StrideTwoView>> {
    let info = vk::BufferViewCreateInfo::default()
        .buffer(backing.allocation.handle())
        .format(FORMAT)
        .range(u64::from(backing.elements) * 2);
    let handle = unsafe { device.create_buffer_view(&info, None) }
        .context("create row 180 R16_UINT buffer view")?;
    Ok(Arc::new(StrideTwoView {
        device: device.clone(),
        handle,
        backing,
    }))
}

fn allocate(elements: u32) -> Result<Option<Arc<StrideTwoView>>> {
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let format = unsafe { instance.get_physical_device_format_properties(physical, FORMAT) };
        let required = vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
            | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER;
        ensure!(
            format.buffer_features.contains(required)
                && elements <= limits.max_texel_buffer_elements,
            "row 180 R16_UINT buffer view is unsupported for {elements} elements"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let allocation = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                u64::from(elements) * 2,
                vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )
        };
        let allocation = match allocation {
            Ok(allocation) => allocation,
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
                eprintln!("SkylineVice row 180 stride-two root returned null: {error:#}");
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        create_view(
            device,
            Arc::new(Backing {
                allocation,
                elements,
            }),
        )
        .map(Some)
    })
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

/// 0 runs stock, 1 publishes the native root/view/cache operation, 2 diagnoses
/// an invalid input or unsupported operation, 3 is a native nullable root
/// allocation failure, and 4 replays the original null-root view diagnosis.
///
/// # Safety
/// The byte-checked bridge passes the original SysV spill area and title frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_stride_two(
    image: usize,
    site: u32,
    saved: usize,
    frame: usize,
    shell: usize,
) -> u32 {
    effect_bridge_result("row 180 stride-two producer", || {
        let return_pc = unsafe { read::<usize>(frame, 8) };
        let arg = |offset| unsafe { read::<usize>(saved, offset) };
        let (index, alias) = match site as usize {
            candidate
                if candidate == sv_core::sym!("Row180StrideTwoProducersAnchor1")
                    || candidate == sv_core::sym!("Row180StrideTwoProducersAnchor2") =>
            {
                let Some(index) = SHELLS
                    .iter()
                    .position(|&elf| image + elf + PE_SHIFT == shell)
                else {
                    return Ok(0);
                };
                ensure!(
                    return_pc == image + CALLER_REJOINS[index] + PE_SHIFT
                        && unsafe { read::<usize>(read::<usize>(frame, 0), 8) }
                            == image + *ROW_RETURN + PE_SHIFT,
                    "unexpected stride-two factory caller"
                );
                (index, false)
            }
            candidate
                if candidate == sv_core::sym!("Row180StrideTwoProducersAnchor3")
                    || candidate == sv_core::sym!("Row180StrideTwoProducersAnchor4") =>
            {
                let index =
                    usize::from(site as usize == sv_core::sym!("Row180StrideTwoProducersAnchor4"));
                ensure!(
                    return_pc == image + *ROW_RETURN + PE_SHIFT
                        && arg(0x28) == image + (*CACHE)[index] + PE_SHIFT,
                    "unexpected stride-two cache registration"
                );
                (index, true)
            }
            _ => anyhow::bail!("unknown stride-two producer {site:#x}"),
        };
        let shell = image + (*SHELLS)[index] + PE_SHIFT;
        let stock = unsafe { read::<usize>(shell, ROOT) | read::<usize>(shell, VIEW) };
        let mut banks = BANKS
            .lock()
            .map_err(|_| anyhow::anyhow!("stride-two bank lock poisoned"))?;
        let slot = &mut banks[index];
        if stock != 0 {
            ensure!(
                slot.is_none(),
                "stride-two stock and native identities overlap"
            );
            return Ok(0);
        }
        if let Some(bank) = slot.as_ref() {
            ensure!(bank.image == image, "stride-two bank image changed");
        }
        if alias {
            let Some(bank) = slot.as_mut() else {
                return Ok(0);
            };
            ensure!(
                arg(0x30) == 0 && arg(0x38) == 0 && bank.cached.is_none(),
                "stride-two cache request changed"
            );
            let explicit = bank
                .explicit
                .as_ref()
                .context("missing stride-two explicit view")?;
            bank.cached = Some(create_view(&explicit.device, explicit.backing.clone())?);
        } else if site as usize == sv_core::sym!("Row180StrideTwoProducersAnchor1") {
            let count = u32::try_from(arg(0x20))?;
            ensure!(
                slot.is_none()
                    && count == COUNTS[index]
                    && unsafe { read::<u32>(shell, 0x64) } == count
                    && [
                        arg(0x28),
                        arg(0x30),
                        arg(0x38),
                        arg(0x18),
                        arg(0x10),
                        arg(0xd0),
                        arg(0xd8),
                        arg(0xe0)
                    ] == [2, 1, 0, 0x88, 0, 0xff, 0x39, 0],
                "stride-two root recipe changed"
            );
            let inline = allocate(count)?;
            let status = if inline.is_some() { 1 } else { 3 };
            *slot = Some(Bank {
                image,
                inline,
                explicit: None,
                cached: None,
            });
            return Ok(status);
        } else {
            let Some(bank) = slot.as_mut() else {
                return Ok(0);
            };
            let recipe = arg(0x28);
            ensure!(
                arg(0x20) == 0
                    && arg(0x30) == 0
                    && recipe == frame - 0x3c
                    && unsafe { read::<[u32; 3]>(recipe, 0) } == [0, u32::MAX, 0]
                    && bank.explicit.is_none(),
                "stride-two explicit view recipe changed"
            );
            let Some(inline) = bank.inline.as_ref() else {
                return Ok(4);
            };
            bank.explicit = Some(create_view(&inline.device, inline.backing.clone())?);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_row180_stride_two(
    image: usize,
    owner: usize,
    site: u32,
) -> bool {
    let owners = if site as usize == sv_core::sym!("Row180StrideTwoRow180StrideTwoAnchor16") {
        *CACHE
    } else {
        *SHELLS
    };
    let Some(index) = owners
        .iter()
        .position(|&elf| image + elf + PE_SHIFT == owner)
    else {
        return true;
    };
    let stock = BANKS.lock().is_ok_and(|banks| banks[index].is_none());
    if !stock {
        eprintln!("SkylineVice row 180 stride-two recording awaits native range at ELF {site:08X}");
    }
    stock
}

/// The view-load cut retires both derived views, and the root-load cut
/// retires the inline view/backing. Outstanding recordings keep their Arcs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_stride_two(
    image: usize,
    index: usize,
    root: u32,
) -> bool {
    effect_bridge_result("row 180 stride-two retirement", || {
        let shell_elf = *SHELLS
            .get(index)
            .context("unknown stride-two retirement shell")?;
        let mut banks = BANKS
            .lock()
            .map_err(|_| anyhow::anyhow!("stride-two bank lock poisoned"))?;
        if let Some(bank) = banks[index].as_mut() {
            ensure!(
                bank.image == image
                    && unsafe {
                        read::<usize>(image + shell_elf + PE_SHIFT, ROOT)
                            | read::<usize>(image + shell_elf + PE_SHIFT, VIEW)
                    } == 0,
                "stride-two retirement identity changed"
            );
            if root == 0 {
                bank.cached.take();
                bank.explicit.take();
            } else {
                ensure!(
                    bank.explicit.is_none() && bank.cached.is_none(),
                    "stride-two root retired before its derived views"
                );
                banks[index].take();
            }
        }
        Ok(true)
    })
    .unwrap_or(false)
}
