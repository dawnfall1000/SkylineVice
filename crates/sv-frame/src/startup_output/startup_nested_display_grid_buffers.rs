//! Typed and structured display buffers constructed by the 03868C7D sequencer arm.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::ptr;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static PARENT: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("ResumeRetailAfterNestedDisplayGridConstruction")
});
const STRUCTURED_COUNT: usize = 7;
const ROOTS: [usize; 16] = [
    0x6B8, 0x6C0, 0x698, 0x6A0, 0x6C8, 0x6D0, 0x6D8, 0x680, 0x678, 0x688, 0x690, 0x6B0, 0x6A8,
    0x6E0, 0x6E8, 0x6F0,
];
const VIEWS: [usize; 16] = [
    0x738, 0x740, 0x718, 0x720, 0x748, 0x750, 0x758, 0x700, 0x6F8, 0x708, 0x710, 0x730, 0x728,
    0x760, 0x768, 0x770,
];
static GLOBALS: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("NestedDisplayGridBuffersGlobals0B3CF000")
});

struct Backing {
    backing: OwnedBuffer,
    count: u32,
    stride: u32,
}

struct TexelView {
    device: Device,
    handle: vk::BufferView,
}

impl Drop for TexelView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

pub struct DisplayGridBuffer {
    texel: Option<TexelView>,
    root: Arc<Backing>,
}

impl DisplayGridBuffer {
    pub fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.backing.handle())
            .range(u64::from(self.root.count) * u64::from(self.root.stride))
    }

    pub fn geometry(&self) -> (u32, u32) {
        (self.root.count, self.root.stride)
    }

    pub fn texel(&self) -> Option<vk::BufferView> {
        self.texel.as_ref().map(|view| view.handle)
    }

    pub fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Member {
    image: usize,
    root: Option<Arc<DisplayGridBuffer>>,
    // The full view independently retains the root generation.
    explicit: Option<Arc<DisplayGridBuffer>>,
}

static MEMBERS: Mutex<[Option<Member>; ROOTS.len()]> = Mutex::new([const { None }; ROOTS.len()]);

pub fn acquire(
    image: usize,
    root_elf: usize,
    explicit: bool,
) -> Result<Option<Arc<DisplayGridBuffer>>> {
    let index = ROOTS
        .iter()
        .position(|slot| *GLOBALS + slot == root_elf)
        .context("unknown nested display grid root")?;
    let members = MEMBERS
        .lock()
        .map_err(|_| anyhow::anyhow!("display grid lock poisoned"))?;
    let Some(member) = &members[index] else {
        return Ok(None);
    };
    ensure!(member.image == image, "display grid image changed");
    Ok(if explicit {
        &member.explicit
    } else {
        &member.root
    }
    .clone())
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ptr::read_unaligned((base + offset) as *const T) }
}

fn nullable<T>(result: Result<T>, operation: &str) -> Result<Option<T>> {
    match result {
        Ok(resource) => Ok(Some(resource)),
        Err(error)
            if matches!(
                error.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            eprintln!("SkylineVice display grid {operation} returned null: {error:#}");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn allocate(count: u32, stride: u32, typed: bool) -> Result<Option<Arc<DisplayGridBuffer>>> {
    if count == 0 {
        return Ok(None);
    }
    let bytes = u64::from(
        count
            .checked_mul(stride)
            .context("display grid size overflow")?,
    );
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            bytes <= u64::from(limits.max_storage_buffer_range),
            "display grid exceeds storage binding range"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        if typed {
            usage |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
        }
        let backing = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes,
                usage,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )
        };
        Ok(nullable(backing, "backing")?.map(|backing| {
            Arc::new(DisplayGridBuffer {
                texel: None,
                root: Arc::new(Backing {
                    backing,
                    count,
                    stride,
                }),
            })
        }))
    })
}

fn full_view(root: &Arc<DisplayGridBuffer>, typed: bool) -> Result<Option<Arc<DisplayGridBuffer>>> {
    if !typed {
        return Ok(Some(root.clone()));
    }
    with_startup_device(|instance, physical, device| {
        let format = vk::Format::R32_UINT;
        let features = unsafe { instance.get_physical_device_format_properties(physical, format) };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            features.buffer_features.contains(
                vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                    | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
            ) && root.root.count <= limits.max_texel_buffer_elements,
            "display grid uint view is unsupported"
        );
        let info = vk::BufferViewCreateInfo::default()
            .buffer(root.root.backing.handle())
            .format(format)
            .range(root.binding().range);
        let view = unsafe { device.create_buffer_view(&info, None) }
            .context("create display grid uint texel view");
        Ok(nullable(view, "uint texel view")?.map(|handle| {
            Arc::new(DisplayGridBuffer {
                texel: Some(TexelView {
                    device: device.clone(),
                    handle,
                }),
                root: root.root.clone(),
            })
        }))
    })
}

fn report_bank(members: &[Option<Member>], typed: bool) {
    let roots = members
        .iter()
        .flatten()
        .filter(|member| member.root.is_some())
        .count();
    let views = members
        .iter()
        .flatten()
        .filter(|member| member.explicit.is_some())
        .count();
    let bank = if typed { "FF/2A" } else { "2D" };
    eprintln!(
        "SkylineVice display grid {bank}: retained {roots}/{} roots and {views}/{} views",
        members.len(),
        members.len()
    );
}

// 0 replays the stock call; 1 publishes a native result; 2 guards the cut;
// 3 is a real nullable allocation failure; 4 replays the stock null-root diagnosis.
unsafe fn prepare(
    image: usize,
    operation: u32,
    index: usize,
    saved: usize,
    frame: usize,
) -> Result<u32> {
    ensure!(
        image != 0 && index < ROOTS.len(),
        "invalid display grid hook"
    );
    if unsafe { read::<usize>(frame, 8) } != image + PE_SHIFT + *PARENT {
        return Ok(0);
    }
    let globals = image + PE_SHIFT + *GLOBALS;
    let root_slot = unsafe { read::<usize>(globals, ROOTS[index]) };
    let view_slot = unsafe { read::<usize>(globals, VIEWS[index]) };
    let mut members = MEMBERS
        .lock()
        .map_err(|_| anyhow::anyhow!("display grid lock poisoned"))?;
    let cell = &mut members[index];
    if cell.is_none() && (operation != 0 || root_slot != 0 || view_slot != 0) {
        return Ok(0);
    }
    ensure!(
        root_slot == 0 && view_slot == 0,
        "display grid stock pointer changed"
    );
    let member = cell.get_or_insert_with(|| Member {
        image,
        root: None,
        explicit: None,
    });
    ensure!(member.image == image, "display grid ownership changed");
    let typed = index >= STRUCTURED_COUNT;
    let arg = |offset| unsafe { read::<usize>(saved, offset) };
    if operation == 1 {
        let recipe = frame
            .checked_sub(0x3c)
            .context("invalid display grid view frame")?;
        ensure!(
            arg(0x20) == 0
                && arg(0x28) == recipe
                && arg(0x30) == 0
                && unsafe { read::<u64>(recipe, 0) } == 0xffff_ffff_0000_0000
                && unsafe { read::<u32>(recipe, 8) } == 0,
            "display grid full-view recipe changed"
        );
        let Some(root) = &member.root else {
            return Ok(4);
        };
        member.explicit = full_view(root, typed)?;
        let result = if member.explicit.is_some() { 1 } else { 3 };
        match index {
            6 => report_bank(&members[..STRUCTURED_COUNT], false),
            13 => report_bank(&members[STRUCTURED_COUNT..], true),
            _ => {}
        }
        return Ok(result);
    }

    let (count, stride, flags, format, fallback) = if typed {
        (if index < 12 { 8 } else { 5 }, 4, 0x90, 0xff, 0x2a)
    } else {
        let (dimensions, multiplier, stride) = if index < 2 {
            (0x664, 64, 4)
        } else {
            (0x658, 341, 0x30)
        };
        let width: u32 = unsafe { read(globals, dimensions) };
        let height: u32 = unsafe { read(globals, dimensions + 4) };
        let count = width
            .checked_mul(height)
            .and_then(|tiles| tiles.checked_mul(multiplier))
            .context("display grid element count overflow")?;
        (count, stride, 0x88, 0x2d, 0)
    };
    ensure!(
        operation == 0
            && [
                arg(0x20),
                arg(0x28),
                arg(0x30),
                arg(0x38),
                arg(0x18),
                arg(0x10),
                arg(0xd0),
                arg(0xd8),
                arg(0xe0)
            ] == [
                count as usize,
                stride as usize,
                1,
                0,
                flags,
                0,
                format,
                fallback,
                0
            ],
        "display grid factory arguments changed for member {index}"
    );
    member.root.take();
    member.root = allocate(count, stride, typed)?;
    Ok(if member.root.is_some() { 1 } else { 3 })
}

pub unsafe fn prepare_nested_display_grid_buffer(
    image: usize,
    operation: u32,
    index: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    match unsafe { prepare(image, operation, index, saved, frame) } {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice display grid member {index} operation {operation}: {error:#}");
            2
        }
    }
}

pub unsafe fn retire_nested_display_grid_buffer(
    image: usize,
    index: usize,
    explicit: bool,
) -> bool {
    let Ok(mut members) = MEMBERS.lock() else {
        return false;
    };
    let Some(cell) = members.get_mut(index) else {
        return false;
    };
    let Some(member) = cell.as_mut() else {
        return true;
    };
    let globals = image + PE_SHIFT + *GLOBALS;
    if member.image != image
        || unsafe {
            read::<usize>(globals, ROOTS[index]) != 0 || read::<usize>(globals, VIEWS[index]) != 0
        }
    {
        return false;
    }
    if explicit {
        member.explicit.take();
    } else {
        if member.explicit.is_some() {
            return false;
        }
        cell.take();
    }
    true
}

pub fn check_nested_display_grid_read(
    image: usize,
    index: usize,
    explicit: bool,
    site: u32,
) -> bool {
    let Some(root) = ROOTS.get(index) else {
        return false;
    };
    if matches!(acquire(image, *GLOBALS + root, explicit), Ok(None)) {
        return true;
    }
    eprintln!("SkylineVice display grid binding awaits native recording at ELF {site:08X}");
    false
}
