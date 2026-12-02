//! Independent backing and view leases for the early 063EF5E0 factories.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const CELLS: [usize; 12] = [
    0x0bdb05b0, 0x0bdb05e8, 0x0bdca9a8, 0x0bdca9a0, 0x0bdca9b8, 0x0bdca9b0, 0x0bdb7e88, 0x0bdb7e90,
    0x0bdb05b8, 0x0bdb05c0, 0x0bdb05c8, 0x0bdb05d0,
];
const PAIRS: [(usize, usize); 4] = [(2, 3), (4, 5), (8, 9), (10, 11)];
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct View {
    device: Device,
    handle: vk::BufferView,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

struct Backing {
    buffer: OwnedBuffer,
    count: u32,
    stride: u32,
    length: u64,
    id: u64,
    format: Option<vk::Format>,
    native_texel: bool,
}

pub(crate) struct RenderFamilyBuffer {
    view: Option<View>,
    root: Arc<Backing>,
}

impl RenderFamilyBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.buffer.handle())
            .range(self.root.length)
    }

    pub(crate) fn texel(&self) -> Option<vk::BufferView> {
        self.view.as_ref().map(|view| view.handle)
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.root.count, self.root.stride)
    }

    pub(crate) fn root_id(&self) -> u64 {
        self.root.id
    }

    /// A format with no texel view requires a storage-buffer shader binding
    /// with the corresponding format conversion.
    pub(crate) fn format(&self) -> Option<vk::Format> {
        self.root.format
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Cell {
    image: usize,
    buffer: Option<Arc<RenderFamilyBuffer>>,
}

static CELLS_NATIVE: Mutex<[Option<Cell>; CELLS.len()]> = Mutex::new([const { None }; CELLS.len()]);
static WRITERS: Mutex<()> = Mutex::new(());

pub(crate) fn acquire(image: usize, slot_elf: usize) -> Result<Option<Arc<RenderFamilyBuffer>>> {
    let index = CELLS
        .iter()
        .position(|&slot| slot == slot_elf)
        .context("unknown row 180 renderer-family slot")?;
    let cells = CELLS_NATIVE
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 renderer-family lock poisoned"))?;
    let Some(cell) = &cells[index] else {
        return Ok(None);
    };
    ensure!(cell.image == image, "renderer-family image changed");
    if let Some(&(root, _)) = PAIRS.iter().find(|&&(_, view)| view == index) {
        let current = cells[root].as_ref().and_then(|cell| cell.buffer.as_ref());
        ensure!(
            current.is_some_and(|root| cell
                .buffer
                .as_ref()
                .is_some_and(|view| { Arc::ptr_eq(&root.root, &view.root) })),
            "renderer-family view has not followed root replacement"
        );
    }
    Ok(cell.buffer.clone())
}

#[derive(Clone, Copy)]
struct Recipe {
    count: u32,
    stride: u32,
    flags: usize,
    selectors: [usize; 2],
    format: Option<vk::Format>,
    tag: usize,
    initialized: bool,
}

fn recipe(index: usize, limits: [u32; 3]) -> Option<Recipe> {
    let [large, records, indices] = limits;
    let (count, stride, flags, selectors, format, tag, initialized) = match index {
        0 => (0x400, 0x18, 0x108, [0x2d, 0], None, 0, false),
        1 => (1, 4, 8, [0xff, 0x2a], Some(vk::Format::R32_UINT), 0, true),
        2 => (large, 12, 0x88, [0x2d, 0], None, 0x450029, false),
        4 => (
            large * 2,
            4,
            0x88,
            [0xff, 0x2a],
            Some(vk::Format::R32_UINT),
            0x6f0029,
            false,
        ),
        6 => (1, 4, 8, [0x2d, 0], None, 0, true),
        7 => (1, 16, 8, [0x2d, 0], None, 0, true),
        8 => (records, 12, 0x88, [0x2d, 0], None, 0x450029, false),
        10 => (
            indices,
            2,
            0x88,
            [0xff, 0x39],
            Some(vk::Format::R16_USCALED),
            0x6f0029,
            false,
        ),
        _ => return None,
    };
    Some(Recipe {
        count,
        stride,
        flags,
        selectors,
        format,
        tag,
        initialized,
    })
}

fn make_view(device: &Device, root: &Backing) -> Result<Option<View>> {
    if !root.native_texel {
        return Ok(None);
    }
    let info = vk::BufferViewCreateInfo::default()
        .buffer(root.buffer.handle())
        .format(root.format.context("missing texel format")?)
        .range(root.length);
    Ok(Some(View {
        device: device.clone(),
        handle: unsafe { device.create_buffer_view(&info, None) }?,
    }))
}

fn exhausted(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

fn allocate(recipe: Recipe, source: Option<&[u8]>) -> Result<Option<Arc<RenderFamilyBuffer>>> {
    let length = u64::from(recipe.count) * u64::from(recipe.stride);
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            length <= u64::from(limits.max_storage_buffer_range),
            "renderer-family buffer range unsupported"
        );
        let texel_flags = vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
            | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER;
        let native_texel = recipe.format.is_some_and(|format| {
            let properties =
                unsafe { instance.get_physical_device_format_properties(physical, format) };
            properties.buffer_features.contains(texel_flags)
                && recipe.count <= limits.max_texel_buffer_elements
        });
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_DST
            | vk::BufferUsageFlags::TRANSFER_SRC;
        if native_texel {
            usage |= vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
        }
        let flags = if source.is_some() {
            vk::MemoryPropertyFlags::HOST_VISIBLE
        } else {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        };
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut buffer =
            match unsafe { OwnedBuffer::allocate(device, &memory, length, usage, flags) } {
                Ok(buffer) => buffer,
                Err(error) if exhausted(&error) => {
                    eprintln!("SkylineVice renderer-family backing returned null: {error:#}");
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
        if let Some(payload) = source {
            unsafe { buffer.write_full(payload)? };
        }
        let id = NEXT_ID
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| anyhow::anyhow!("renderer-family root identity exhausted"))?;
        let root = Arc::new(Backing {
            buffer,
            count: recipe.count,
            stride: recipe.stride,
            length,
            id,
            format: recipe.format,
            native_texel,
        });
        let view = make_view(device, &root)?;
        Ok(Some(Arc::new(RenderFamilyBuffer { view, root })))
    })
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ptr::read_unaligned((base + offset) as *const T) }
}

unsafe fn stock(image: usize, index: usize) -> usize {
    unsafe { read(image, PE_SHIFT + CELLS[index]) }
}

// 0 original route, 1 native publication, 2 unsupported, 3 nullable root
// failure, 4 original null-root diagnostic, 5 view construction failure.
unsafe fn prepare(image: usize, index: usize, saved: usize, frame: usize) -> Result<u32> {
    ensure!(
        image != 0 && index < CELLS.len(),
        "invalid renderer-family factory call"
    );
    let _writer = WRITERS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 renderer-family writer lock poisoned"))?;
    let pair = PAIRS
        .iter()
        .copied()
        .find(|&(root, view)| root == index || view == index);
    let other = pair.map(|(root, view)| if root == index { view } else { root });
    let cells = CELLS_NATIVE
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 renderer-family lock poisoned"))?;
    for member in [Some(index), other].into_iter().flatten() {
        if let Some(cell) = &cells[member] {
            ensure!(cell.image == image, "renderer-family slot image changed");
        }
    }
    let prior = unsafe { stock(image, index) };
    let prior_other = other.map_or(0, |member| unsafe { stock(image, member) });
    if prior != 0 || prior_other != 0 {
        ensure!(
            cells[index].is_none() && other.is_none_or(|member| cells[member].is_none()),
            "mixed title and Vulkan renderer-family slots"
        );
        return Ok(0);
    }
    let view_source = pair
        .filter(|&(_, view)| view == index)
        .and_then(|(root, _)| cells[root].as_ref().map(|cell| cell.buffer.clone()));
    drop(cells);

    let arg = |offset| unsafe { read::<usize>(saved, offset) };
    let counts = unsafe {
        [
            read(image, PE_SHIFT + 0x0bdca9c4),
            read(image, PE_SHIFT + 0x0bdca9d0),
            read(image, PE_SHIFT + 0x0bdca9d4),
        ]
    };
    ensure!(
        matches!(
            counts,
            [0x100000, 0x90000, 0xc0000]
                | [0x600000, 0x100000, 0x100000]
                | [0x300000, 0xc0000, 0x100000]
        ),
        "unrecognized renderer-family size tuple"
    );
    let buffer = if let Some(recipe) = recipe(index, counts) {
        let record = frame
            .checked_sub(0x58)
            .context("invalid renderer-family recipe frame")?;
        let data = frame
            .checked_sub(0x70)
            .context("invalid renderer-family payload frame")?;
        let mut payload = [0; 16];
        let source = if recipe.initialized {
            let size = recipe.stride as usize;
            ensure!(
                arg(0x38) == record
                    && unsafe { read::<usize>(record, 0) } == data
                    && unsafe { read::<usize>(record, 8) } == size
                    && unsafe {
                        read::<u64>(record, 0x10)
                            | read::<u64>(record, 0x18)
                            | read::<u64>(record, 0x1d)
                    } == 0,
                "renderer-family initial source recipe changed"
            );
            for (offset, byte) in payload[..size].iter_mut().enumerate() {
                *byte = unsafe { read(data, offset) };
            }
            ensure!(payload == [0; 16], "renderer-family initial bytes changed");
            Some(&payload[..size])
        } else {
            None
        };
        if recipe.tag == 0 {
            let source_record = if recipe.initialized { record } else { 0 };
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
                ] == [
                    recipe.count as usize,
                    recipe.stride as usize,
                    1,
                    source_record,
                    recipe.flags,
                    0,
                    recipe.selectors[0],
                    recipe.selectors[1],
                    0
                ],
                "renderer-family inline factory arguments changed"
            );
        } else {
            let alternate = if recipe.selectors[0] == 0xff {
                recipe.selectors[1]
            } else {
                0
            };
            ensure!(
                [
                    arg(0x20),
                    arg(0x28),
                    arg(0x30),
                    arg(0x38),
                    arg(0x18),
                    arg(0x10),
                    arg(0xd0)
                ] == [
                    recipe.tag,
                    recipe.count as usize,
                    recipe.stride as usize,
                    alternate,
                    recipe.flags,
                    recipe.selectors[0],
                    0
                ],
                "renderer-family dynamic factory arguments changed"
            );
        }
        match allocate(recipe, source) {
            Ok(buffer) => buffer,
            Err(error) if exhausted(&error) => {
                eprintln!("SkylineVice renderer-family inline view failed: {error:#}");
                return Ok(5);
            }
            Err(error) => return Err(error),
        }
    } else {
        pair.context("unknown renderer-family view")?;
        let recipe = frame
            .checked_sub(0x58)
            .context("invalid renderer-family view frame")?;
        ensure!(
            [arg(0x20), arg(0x28), arg(0x30)] == [0, recipe, 0]
                && unsafe { read::<u64>(recipe, 0) } == 0xffff_ffff_0000_0000
                && unsafe { read::<u32>(recipe, 8) } == 0,
            "renderer-family full-range view changed"
        );
        let Some(root) = view_source else {
            return Ok(0);
        };
        let Some(root) = root else { return Ok(4) };
        let view = match with_startup_device(|_, _, device| make_view(device, &root.root)) {
            Ok(view) => view,
            Err(error) if exhausted(&error) => {
                eprintln!("SkylineVice renderer-family explicit view failed: {error:#}");
                return Ok(5);
            }
            Err(error) => return Err(error),
        };
        Some(Arc::new(RenderFamilyBuffer {
            view,
            root: root.root.clone(),
        }))
    };
    let status = if buffer.is_some() { 1 } else { 3 };
    let mut cells = CELLS_NATIVE
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 renderer-family lock poisoned"))?;
    cells[index] = Some(Cell { image, buffer });
    if status == 3 || index == CELLS.len() - 1 {
        eprintln!(
            "SkylineVice renderer-family slot {:08x}: factory status {status}, sizes {counts:x?}",
            CELLS[index]
        );
    }
    Ok(status)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_render_family(
    image: usize,
    index: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    match unsafe { prepare(image, index, saved, frame) } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice renderer-family factory {index}: {error:#}");
            2
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_render_family(
    image: usize,
    index: usize,
) -> bool {
    let Ok(_writer) = WRITERS.lock() else {
        return false;
    };
    let Ok(mut cells) = CELLS_NATIVE.lock() else {
        return false;
    };
    let Some(cell) = cells.get(index) else {
        return false;
    };
    let Some(cell) = cell else { return true };
    if cell.image != image
        || unsafe { stock(image, index) } != 0
        || PAIRS
            .iter()
            .any(|&(root, view)| root == index && cells[view].is_some())
    {
        return false;
    }
    cells[index].take();
    true
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_row180_render_family(
    image: usize,
    index: usize,
    site: u32,
) -> bool {
    let Some(&slot) = CELLS.get(index) else {
        return false;
    };
    if matches!(acquire(image, slot), Ok(None)) {
        return true;
    }
    eprintln!(
        "SkylineVice renderer-family slot {slot:08x} requires native binding at ELF {site:08x}"
    );
    false
}
