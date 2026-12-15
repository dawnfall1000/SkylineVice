//! Independent roots and views of the row 180 mode-two producer.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::ptr;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const PARENT: usize = 0x064D_3CC9 + PE_SHIFT;
const CELL_COUNT: usize = 19;
static CELLS: std::sync::LazyLock<[usize; CELL_COUNT]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("Row180Mode2BuffersCell0D6FF308"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAB88"),
        sv_core::sym!("Row180Mode2BuffersCell0D6FF2E8"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAB20"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAB28"),
        sv_core::sym!("Row180Mode2BuffersCell0D6FF310"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAEB8"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAEC0"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAEC8"),
        sv_core::sym!("Row180Mode2BuffersCell0BF6DFB0"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AABC8"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAD60"),
        sv_core::sym!("Row180Mode2BuffersRow180Mode2BuffersGlobal150"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAD70"),
        sv_core::sym!("Row180Mode2BuffersRow180Mode2BuffersGlobal151"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAD40"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAD50"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAD20"),
        sv_core::sym!("Row180Mode2BuffersCell0B9AAD30"),
    ]
});

// Explicit view index, owning root index, and original stack recipe offset.
const VIEWS: [(usize, usize, usize); 7] = [
    (1, 0, 0x70),
    (7, 6, 0x70),
    (10, 9, 0x70),
    (12, 11, 0xa4),
    (14, 13, 0xa4),
    (16, 15, 0xa4),
    (18, 17, 0x70),
];
const INITIALIZED_ROOT: usize = 11;
const INITIALIZED_BYTES: usize = 0x34;
const TILED_ARGUMENT_ROOT: usize = 9;
const TILED_ARGUMENT_BYTES: u64 = 120 * 16;

// CPU-only indexed recreation, distinct from the initial row 180 factory calls.
static RECREATION: std::sync::LazyLock<[(usize, u32, u32); 2]> = std::sync::LazyLock::new(|| {
    [
        (15, sv_core::sym!("Row180Mode2BuffersRecreationAnchor133") as u32, sv_core::sym!("Row180Mode2BuffersRecreationAnchor134") as u32),
        (17, sv_core::sym!("Row180Mode2BuffersRecreationAnchor135") as u32, sv_core::sym!("Row180Mode2BuffersRecreationAnchor136") as u32),
    ]
});

#[derive(Clone, Copy)]
struct Recipe {
    count: u32,
    stride: u32,
    flags: usize,
    selectors: [usize; 2],
    format: Option<vk::Format>,
    indirect: bool,
}

const fn structured(count: u32, stride: u32, flags: usize) -> Recipe {
    Recipe {
        count,
        stride,
        flags,
        selectors: [0x2d, 0],
        format: None,
        indirect: false,
    }
}

const fn typed(
    count: u32,
    stride: u32,
    flags: usize,
    selector: usize,
    format: vk::Format,
) -> Recipe {
    Recipe {
        count,
        stride,
        flags,
        selectors: [0xff, selector],
        format: Some(format),
        indirect: false,
    }
}

const RECIPES: [Option<Recipe>; CELL_COUNT] = [
    Some(structured(0x180, 8, 0x88)),
    None, // An explicit full-range structured view over member 0.
    Some(typed(0x401, 4, 0x108, 0x24, vk::Format::R16G16_UINT)),
    Some(typed(12, 4, 0x108, 0x2a, vk::Format::R32_UINT)),
    Some(typed(12, 4, 0x108, 0x2a, vk::Format::R32_UINT)),
    Some(structured(0xf8, 0x200, 0x108)),
    Some(structured(0xf8, 8, 0x88)),
    None,
    Some(typed(
        0x1f0,
        8,
        0x108,
        0x0a,
        vk::Format::R16G16B16A16_SFLOAT,
    )),
    Some(Recipe {
        count: 0x1e0,
        stride: 4,
        flags: 0x90,
        selectors: [0x27, 0],
        format: Some(vk::Format::R8_UINT),
        // BF6DFB0 at 063D4BA9 and its siblings supplies 120 non-indexed draws.
        indirect: true,
    }),
    None,
    Some(typed(13, 4, 0x98, 0x2a, vk::Format::R32_UINT)),
    None,
    Some(typed(13, 4, 0x98, 0x2a, vk::Format::R32_UINT)),
    None,
    Some(structured(0x180, 8, 0x88)),
    None,
    Some(structured(0x180, 8, 0x88)),
    None,
];

struct TexelView {
    device: Device,
    handle: vk::BufferView,
}

impl Drop for TexelView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

struct Backing {
    backing: OwnedBuffer,
    recipe: Recipe,
    bytes: u64,
}

pub(crate) struct Row180Mode2Buffer {
    texel: Option<TexelView>,
    root: Arc<Backing>,
}

impl Row180Mode2Buffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.backing.handle())
            .range(self.root.bytes)
    }

    pub(crate) fn texel(&self) -> Option<vk::BufferView> {
        self.texel.as_ref().map(|view| view.handle)
    }

    pub(crate) fn format(&self) -> Option<vk::Format> {
        self.root.recipe.format
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.root.recipe.count, self.root.recipe.stride)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Slot {
    image: usize,
    resource: Option<Arc<Row180Mode2Buffer>>,
    recreation_pending: bool,
}

static SLOTS: Mutex<[Option<Slot>; CELL_COUNT]> = Mutex::new([const { None }; CELL_COUNT]);

pub(crate) fn acquire(image: usize, slot_elf: usize) -> Result<Option<Arc<Row180Mode2Buffer>>> {
    let index = CELLS
        .iter()
        .position(|&slot| slot == slot_elf)
        .context("unknown row 180 mode-two buffer slot")?;
    let slots = SLOTS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 mode-two buffer lock poisoned"))?;
    let Some(slot) = &slots[index] else {
        return Ok(None);
    };
    ensure!(slot.image == image, "mode-two buffer image changed");
    // `None` is reserved for unowned slots. On native allocation failure the
    // guest publication is also null, but stock readers would dereference it.
    let resource = slot.resource.clone().with_context(|| {
        format!("native mode-two buffer at ELF cell {slot_elf:08X} is unavailable")
    })?;
    Ok(Some(resource))
}

/// Acquire the allocation only. The caller needs a producer write and an
/// indirect-read dependency before it can record the tiled draws.
pub(crate) fn acquire_tiled_arguments(image: usize) -> Result<Arc<Row180Mode2Buffer>> {
    let args = acquire(image, CELLS[TILED_ARGUMENT_ROOT])?
        .context("missing tiled indirect argument allocation BF6DFB0")?;
    validate_tiled_arguments(args.binding(), args.geometry())?;
    Ok(args)
}

fn validate_tiled_arguments(binding: vk::DescriptorBufferInfo, geometry: (u32, u32)) -> Result<()> {
    ensure!(
        geometry == (480, 4)
            && binding.buffer != vk::Buffer::null()
            && binding.offset % 4 == 0
            && binding.range >= TILED_ARGUMENT_BYTES
            && binding.offset.checked_add(TILED_ARGUMENT_BYTES).is_some(),
        "invalid tiled indirect arguments BF6DFB0: {geometry:?} {binding:?}"
    );
    Ok(())
}

fn texel_view(device: &Device, root: &Backing, format: vk::Format) -> Result<TexelView> {
    let info = vk::BufferViewCreateInfo::default()
        .buffer(root.backing.handle())
        .format(format)
        .range(root.bytes);
    let handle = unsafe { device.create_buffer_view(&info, None) }
        .context("construct checked mode-two view")?;
    Ok(TexelView {
        device: device.clone(),
        handle,
    })
}

fn buffer_usage(recipe: Recipe) -> vk::BufferUsageFlags {
    let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    if recipe.indirect {
        usage |= vk::BufferUsageFlags::INDIRECT_BUFFER | vk::BufferUsageFlags::TRANSFER_DST;
    }
    if recipe.format.is_some() {
        usage |= vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
            | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
    }
    usage
}

fn allocate(
    recipe: Recipe,
    source: Option<[u8; INITIALIZED_BYTES]>,
) -> Result<Option<Arc<Row180Mode2Buffer>>> {
    let bytes = u64::from(recipe.count) * u64::from(recipe.stride);
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            bytes <= u64::from(limits.max_storage_buffer_range),
            "mode-two range unsupported"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let usage = buffer_usage(recipe);
        if let Some(format) = recipe.format {
            let features =
                unsafe { instance.get_physical_device_format_properties(physical, format) };
            let elements = if format == vk::Format::R8_UINT {
                bytes
            } else {
                u64::from(recipe.count)
            };
            ensure!(
                features.buffer_features.contains(
                    vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                        | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
                ) && elements <= u64::from(limits.max_texel_buffer_elements),
                "mode-two texel range unsupported"
            );
        }
        let flags = if source.is_some() {
            vk::MemoryPropertyFlags::HOST_VISIBLE
        } else {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        };
        let result = unsafe { OwnedBuffer::allocate(device, &memory, bytes, usage, flags) };
        let mut backing = match result {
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
                eprintln!("SkylineVice row 180 mode-two backing returned null: {error:#}");
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        if let Some(data) = source {
            unsafe { backing.write_full(&data)? };
        }
        let root = Arc::new(Backing {
            backing,
            recipe,
            bytes,
        });
        let texel = recipe
            .format
            .filter(|_| recipe.flags & 8 != 0)
            .map(|format| texel_view(device, &root, format))
            .transpose()?;
        Ok(Some(Arc::new(Row180Mode2Buffer { texel, root })))
    })
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ptr::read_unaligned((base + offset) as *const T) }
}

fn recreation_call(index: usize, site: u32) -> Result<(usize, bool)> {
    RECREATION
        .iter()
        .find_map(|&(root, root_site, view_site)| match (index, site) {
            (i, s) if i == root && s == root_site => Some((root, false)),
            (i, s) if i == root + 1 && s == view_site => Some((root, true)),
            _ => None,
        })
        .context("unknown mode-two recreation call site and slot")
}

unsafe fn recreate(
    slots: &mut [Option<Slot>; CELL_COUNT],
    image: usize,
    index: usize,
    site: u32,
    saved: usize,
    allocate_root: impl FnOnce(Recipe) -> Result<Option<Arc<Row180Mode2Buffer>>>,
) -> Result<u32> {
    let (root_index, is_view) = recreation_call(index, site)?;
    ensure!(
        image != 0 && saved != 0,
        "missing mode-two recreation operands"
    );
    let view_index = root_index + 1;
    let Some(root) = &slots[root_index] else {
        ensure!(
            slots[view_index].is_none(),
            "mode-two recreation has an orphaned view"
        );
        return Ok(0);
    };
    ensure!(
        root.image == image
            && slots[view_index]
                .as_ref()
                .is_none_or(|view| view.image == image),
        "mode-two recreation owner changed"
    );
    ensure!(
        [root_index, view_index]
            .into_iter()
            .all(|i| unsafe { read::<usize>(image, PE_SHIFT + CELLS[i]) == 0 }),
        "mode-two recreation has mixed native and stock ownership"
    );

    let arg = |offset| unsafe { read::<usize>(saved, offset) };
    if is_view {
        // Stock passes the null guest publication, &record[0x60], and the old
        // guest alias. The caller's checked instructions construct the recipe.
        let recipe = arg(0x28);
        ensure!(
            root.recreation_pending
                && arg(0x20) == 0
                && arg(0x30) == 0
                && recipe != 0
                && unsafe { read::<[u32; 3]>(recipe, 0) } == [0, u32::MAX, 0],
            "mode-two recreation alias arguments changed"
        );
        let Some(resource) = &root.resource else {
            // Replay stock's null-root INT41; it runs before retiring the old alias.
            return Ok(4);
        };
        slots[view_index] = Some(Slot {
            image,
            resource: Some(resource.clone()),
            recreation_pending: false,
        });
        if let Some(root) = &mut slots[root_index] {
            root.recreation_pending = false;
        }
        eprintln!(
            "SkylineVice row 180 mode-two recreated root/alias {:08X}/{:08X}",
            CELLS[root_index], CELLS[view_index]
        );
        return Ok(1);
    }

    let recipe = RECIPES[root_index].context("missing mode-two recreation root recipe")?;
    ensure!(
        !root.recreation_pending && root_factory_args_match(recipe, 0, arg),
        "mode-two recreation root arguments changed"
    );
    let resource = allocate_root(recipe).context("mode-two native recreation allocation")?;
    // Replace the root at its original factory call. The old alias still holds
    // the old backing until its own call; recorded frames hold independent Arcs.
    let result = if resource.is_some() { 1 } else { 3 };
    slots[root_index] = Some(Slot {
        image,
        resource,
        recreation_pending: true,
    });
    Ok(result)
}

fn root_factory_args_match(recipe: Recipe, source: usize, arg: impl Fn(usize) -> usize) -> bool {
    [
        arg(0x20),
        arg(0x28),
        arg(0x30),
        arg(0x38),
        arg(0x18),
        arg(0x10),
        arg(0xd0),
        arg(0xd8),
        arg(0xe0),
    ] == [
        recipe.count as usize,
        recipe.stride as usize,
        1,
        source,
        recipe.flags,
        0,
        recipe.selectors[0],
        recipe.selectors[1],
        0,
    ]
}

unsafe fn prepare(image: usize, index: usize, saved: usize, frame: usize) -> Result<u32> {
    ensure!(
        image != 0 && index < CELL_COUNT,
        "invalid row 180 mode-two buffer cut"
    );
    let mut slots = SLOTS
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 mode-two buffer lock poisoned"))?;
    let stock = unsafe { read::<usize>(image, PE_SHIFT + CELLS[index]) };
    if unsafe { read::<usize>(frame, 8) } != image + PARENT {
        ensure!(
            slots[index].is_none(),
            "mode-two slot is already native-owned"
        );
        return Ok(0);
    }
    let pair = VIEWS
        .iter()
        .find(|&&(view, root, _)| index == view || index == root)
        .copied();
    if let Some((view, root, _)) = pair {
        let other = if index == view { root } else { view };
        let stock_pair = unsafe { read::<usize>(image, PE_SHIFT + CELLS[other]) };
        if stock != 0 || stock_pair != 0 {
            ensure!(
                slots[root].is_none() && slots[view].is_none(),
                "mode-two stock pair changed"
            );
            return Ok(0);
        }
    } else if stock != 0 {
        ensure!(slots[index].is_none(), "mode-two stock root changed");
        return Ok(0);
    }
    if let Some(slot) = &slots[index] {
        ensure!(slot.image == image, "mode-two buffer owner changed");
    }

    let arg = |offset| unsafe { read::<usize>(saved, offset) };
    let resource = if let Some(recipe) = RECIPES[index] {
        let (source_arg, source) = if index == INITIALIZED_ROOT {
            let record = frame
                .checked_sub(0x98)
                .context("invalid mode-two source record")?;
            let data = frame
                .checked_sub(0x70)
                .context("invalid mode-two initial data")?;
            ensure!(
                arg(0x38) == record
                    && unsafe { read::<usize>(record, 0) } == data
                    && unsafe { read::<usize>(record, 8) } == INITIALIZED_BYTES
                    && unsafe {
                        read::<usize>(record, 0x10)
                            | read::<usize>(record, 0x18)
                            | read::<usize>(record, 0x1d)
                    } == 0,
                "mode-two initial source record changed"
            );
            let payload = unsafe { ptr::read_unaligned(data as *const [u8; INITIALIZED_BYTES]) };
            ensure!(
                payload == [0; INITIALIZED_BYTES],
                "mode-two initial payload changed"
            );
            (record, Some(payload))
        } else {
            (0, None)
        };
        ensure!(
            root_factory_args_match(recipe, source_arg, arg),
            "mode-two buffer factory arguments changed"
        );
        allocate(recipe, source)?
    } else {
        let (_, root_index, recipe_offset) = pair.context("unknown mode-two view owner")?;
        let Some(root) = &slots[root_index] else {
            return Ok(0);
        };
        ensure!(root.image == image, "mode-two view root image changed");
        let recipe = frame
            .checked_sub(recipe_offset)
            .context("invalid mode-two view frame")?;
        ensure!(
            [arg(0x20), arg(0x28), arg(0x30)] == [0, recipe, 0]
                && unsafe { read::<u64>(recipe, 0) } == 0xffff_ffff_0000_0000
                && unsafe { read::<u32>(recipe, 8) } == 0,
            "mode-two full-view recipe changed"
        );
        let Some(root) = &root.resource else {
            return Ok(4);
        };
        if let Some(format) = root.root.recipe.format {
            let backing = root.root.clone();
            let texel = with_startup_device(|_, _, device| texel_view(device, &backing, format))?;
            Some(Arc::new(Row180Mode2Buffer {
                texel: Some(texel),
                root: backing,
            }))
        } else {
            Some(root.clone())
        }
    };
    let result = if resource.is_some() { 1 } else { 3 };
    slots[index] = Some(Slot {
        image,
        resource,
        recreation_pending: false,
    });
    if index == CELL_COUNT - 1 {
        let count = slots
            .iter()
            .enumerate()
            .filter(|(i, slot)| {
                RECIPES[*i].is_some() && slot.as_ref().is_some_and(|s| s.resource.is_some())
            })
            .count();
        let views = VIEWS
            .iter()
            .filter(|&&(view, _, _)| {
                slots[view]
                    .as_ref()
                    .is_some_and(|slot| slot.resource.is_some())
            })
            .count();
        eprintln!(
            "SkylineVice row 180 mode-two buffers: retained {count}/12 roots and {views}/7 explicit views"
        );
    }
    Ok(result)
}

/// # Safety
/// The byte-checked thunk must pass the mapped title image and captured guest
/// arguments. Initialization also requires the original frame; recreation must
/// run only for the witnessed index zero, with the original call operands.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_mode2_buffer(
    image: usize,
    index: usize,
    saved: usize,
    frame: usize,
) -> u32 {
    // The byte-checked recreation thunk packs its ELF call site in the high
    // half and admits only R13 == 0. Existing initializer thunks pass indices.
    let site = (index >> 32) as u32;
    let index = index as u32 as usize;
    let outcome = if site == 0 {
        unsafe { prepare(image, index, saved, frame) }
    } else {
        SLOTS
            .lock()
            .map_err(|_| anyhow::anyhow!("row 180 mode-two buffer lock poisoned"))
            .and_then(|mut slots| unsafe {
                recreate(&mut slots, image, index, site, saved, |recipe| {
                    allocate(recipe, None)
                })
            })
    };
    match outcome {
        Ok(result) => result,
        Err(error) => {
            eprintln!(
                "SkylineVice row 180 mode-two buffer slot {index} at ELF {site:08X}: {error:#}"
            );
            2
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_mode2_buffer(
    image: usize,
    index: usize,
) -> bool {
    let Ok(mut slots) = SLOTS.lock() else {
        return false;
    };
    let Some(slot) = slots.get(index) else {
        return false;
    };
    let Some(slot) = slot else { return true };
    if slot.image != image
        || VIEWS
            .iter()
            .any(|&(view, root, _)| root == index && slots[view].is_some())
        || unsafe { read::<usize>(image, PE_SHIFT + CELLS[index]) } != 0
    {
        return false;
    }
    slots[index].take();
    true
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_row180_mode2_buffer_read(
    image: usize,
    index: usize,
    site: u32,
) -> bool {
    let Some(&slot) = CELLS.get(index) else {
        return false;
    };
    match acquire(image, slot) {
        Ok(None) => true,
        Ok(Some(_)) => {
            eprintln!(
                "SkylineVice row 180 mode-two slot {slot:08X} requires native recording at ELF {site:08X}"
            );
            false
        }
        Err(error) => {
            eprintln!(
                "SkylineVice row 180 mode-two slot {slot:08X} refused at ELF {site:08X}: {error:#}"
            );
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tiled_argument_root_adds_indirect_usage() {
        use vk::BufferUsageFlags as Usage;
        assert_eq!(CELLS[TILED_ARGUMENT_ROOT], 0x0BF6_DFB0);
        for (index, recipe) in RECIPES.iter().enumerate() {
            let Some(recipe) = recipe else { continue };
            let usage = buffer_usage(*recipe);
            assert!(usage.contains(Usage::STORAGE_BUFFER));
            assert_eq!(usage.contains(Usage::TRANSFER_DST), index == TILED_ARGUMENT_ROOT);
            assert_eq!(usage.contains(Usage::INDIRECT_BUFFER), index == TILED_ARGUMENT_ROOT);
            assert_eq!(
                usage.contains(Usage::STORAGE_TEXEL_BUFFER | Usage::UNIFORM_TEXEL_BUFFER),
                recipe.format.is_some()
            );
        }
    }

    #[test]
    fn tiled_arguments_cover_the_last_indirect_command() -> Result<()> {
        use ash::vk::Handle;
        let recipe = RECIPES[TILED_ARGUMENT_ROOT].unwrap();
        let shape = (recipe.count, recipe.stride);
        let binding = vk::DescriptorBufferInfo::default()
            .buffer(vk::Buffer::from_raw(1))
            .range(119 * 16 + std::mem::size_of::<vk::DrawIndirectCommand>() as u64);
        validate_tiled_arguments(binding, shape)?;
        assert!(validate_tiled_arguments(binding.buffer(vk::Buffer::null()), shape).is_err());
        assert!(validate_tiled_arguments(binding.range(1919), shape).is_err());
        assert!(validate_tiled_arguments(binding.offset(2), shape).is_err());
        assert!(validate_tiled_arguments(binding.offset(u64::MAX - 3), shape).is_err());
        assert!(validate_tiled_arguments(binding, (120, 16)).is_err());
        Ok(())
    }

    #[test]
    fn recreation_distinguishes_stock_hard_failure_and_null_root() -> Result<()> {
        for (root, root_site, alias_site) in *RECREATION {
            let mut slots = [const { None }; CELL_COUNT];
            let guest = [0usize; 3];
            let image = guest.as_ptr() as usize - (PE_SHIFT + CELLS[root]);
            let mut args = [0usize; 0xe8 / 8];
            args[0x20 / 8] = 0x180;
            args[0x28 / 8] = 8;
            args[0x30 / 8] = 1;
            args[0x18 / 8] = 0x88;
            args[0xd0 / 8] = 0x2d;
            let saved = args.as_ptr() as usize;
            assert!(recreation_call(root, alias_site).is_err());
            assert_eq!(
                unsafe {
                    recreate(
                        &mut slots,
                        image,
                        root,
                        root_site,
                        saved,
                        |_| unreachable!(),
                    )?
                },
                0
            );

            slots[root] = Some(Slot {
                image,
                resource: None,
                recreation_pending: false,
            });
            assert!(
                unsafe {
                    recreate(&mut slots, image, root, root_site, saved, |_| {
                        anyhow::bail!("native error")
                    })
                }
                .is_err()
            );
            assert!(!slots[root].as_ref().unwrap().recreation_pending);
            assert_eq!(
                unsafe { recreate(&mut slots, image, root, root_site, saved, |_| Ok(None))? },
                3
            );

            let recipe = [0, u32::MAX, 0];
            args[0x20 / 8] = 0;
            args[0x28 / 8] = recipe.as_ptr() as usize;
            args[0x30 / 8] = 0;
            let saved = args.as_ptr() as usize;
            assert_eq!(
                unsafe {
                    recreate(
                        &mut slots,
                        image,
                        root + 1,
                        alias_site,
                        saved,
                        |_| unreachable!(),
                    )?
                },
                4
            );
            assert!(slots[root + 1].is_none());
        }
        Ok(())
    }
}
