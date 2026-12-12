//! Native backings for the mode-two 066FEEB0 producer called by row 180.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_BIAS: usize = 0x10000;
static PARENT_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG2AnchorsAnchor129"));
const CELL_COUNT: usize = 5;
static CELLS: std::sync::LazyLock<[usize; CELL_COUNT]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("Row180SynthesizedBuffersCells10C08BAF0"),
        sv_core::sym!("Row180SynthesizedBuffersCells20C08BAF8"),
        sv_core::sym!("Row180SynthesizedBuffersCells30C08BB00"),
        sv_core::sym!("Row180SynthesizedBuffersCells40C08BB08"),
        sv_core::sym!("Row180SynthesizedBuffersCells50C16B418"),
    ]
});
const HALF: usize = 4;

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
    texel: Option<TexelView>,
    buffer: OwnedBuffer,
    count: usize,
    stride: usize,
}

pub(crate) struct SynthesizedBinding {
    backing: Arc<Backing>,
    first: usize,
    count: usize,
}

impl SynthesizedBinding {
    pub(crate) fn storage(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.buffer.handle())
            .offset((self.first * self.backing.stride) as u64)
            .range((self.count * self.backing.stride) as u64)
    }

    pub(crate) fn texel(&self) -> Option<vk::BufferView> {
        self.backing.texel.as_ref().map(|view| view.handle)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Slot<T> {
    image: usize,
    binding: Option<Arc<T>>,
    record: Option<usize>,
}

// C0 stores a CPU identity. Keep its address reserved even after retirement:
// a late reader must never see a newer allocation through an old slot word.
#[repr(C, align(64))]
struct ViewRecord([u8; 64]);

struct Registry<T = SynthesizedBinding> {
    slots: [Option<Slot<T>>; CELL_COUNT],
    // Tombstones retain only the zero record and its cell index, never a GPU lease.
    records: BTreeMap<usize, (usize, Box<ViewRecord>)>,
}

impl<T> Registry<T> {
    const fn new() -> Self {
        Self { slots: [const { None }; CELL_COUNT], records: BTreeMap::new() }
    }

    fn publish(&mut self, index: usize, image: usize, binding: Option<Arc<T>>) {
        let record = (matches!(index, 1 | 3) && binding.is_some()).then(|| {
            let storage = Box::new(ViewRecord([0; 64]));
            let address = std::ptr::from_ref(storage.as_ref()) as usize;
            self.records.insert(address, (index, storage));
            address
        });
        self.slots[index] = Some(Slot { image, binding, record });
    }

    fn view_record(&self, image: usize, index: usize) -> Result<usize> {
        ensure!(matches!(index, 1 | 3), "synthesized member {index} is not a structured alias");
        let slot = self.slots[index].as_ref().context("missing synthesized alias")?;
        ensure!(image == slot.image, "foreign synthesized alias image");
        slot.record.context("unallocated synthesized alias")
    }

    fn resolve(&self, image: usize, record: usize) -> Result<Option<Arc<T>>> {
        let Some(&(index, _)) = self.records.get(&record) else { return Ok(None) };
        let slot = self.slots[index].as_ref().context("retired synthesized view record")?;
        ensure!(slot.image == image, "foreign synthesized view record {record:#x}");
        ensure!(slot.record == Some(record), "stale synthesized view generation {record:#x}");
        Ok(Some(Arc::clone(slot.binding.as_ref().context("missing synthesized view backing")?)))
    }
}

static SLOTS: Mutex<Registry> = Mutex::new(Registry::new());

/// Only the C0 member-1 and member-3 native arms request a record. The
/// installed thunk rejects a zero result before it can enter the stock bind.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_synthesized_view_record(image: usize, index: u32) -> usize {
    sv_core::startup_guard_log::effect_bridge_result("row 180 synthesized view record", || {
        SLOTS.lock().ok().context("synthesized buffer lock poisoned")?.view_record(image, index as usize)
    }).unwrap_or(0)
}

pub(crate) fn resolve_view_record(image: usize, record: usize) -> Result<Option<crate::startup_reader_chokes::NativeBinding>> {
    let binding = SLOTS.lock().ok().context("synthesized buffer lock poisoned")?.resolve(image, record)?;
    let Some(binding) = binding else { return Ok(None) };
    let storage = binding.storage();
    Ok(Some(crate::startup_reader_chokes::NativeBinding::Buffer {
        owner: "row180-synthesized",
        buffer: storage.buffer,
        offset: storage.offset,
        range: storage.range,
        element_stride: Some(4),
        shader_offset: 0,
        format: None,
        lease: binding,
    }))
}

#[unsafe(no_mangle)]
pub static skylinevice_row180_synthesized_native_mask: AtomicU8 = AtomicU8::new(0);

fn publish_slot(slots: &mut Registry, index: usize, image: usize, binding: Option<Arc<SynthesizedBinding>>) {
    let active = binding.is_some();
    slots.publish(index, image, binding);
    if active {
        skylinevice_row180_synthesized_native_mask.fetch_or(1 << index, Ordering::Release);
    } else {
        skylinevice_row180_synthesized_native_mask.fetch_and(!(1 << index), Ordering::Release);
    }
}

/// Acquire a root or a separately published alias using its verified ELF cell.
pub(crate) fn acquire(image: usize, cell: usize) -> Result<Option<Arc<SynthesizedBinding>>> {
    let index = CELLS
        .iter()
        .position(|&entry| entry == cell)
        .context("unknown synthesized buffer cell")?;
    let registry = SLOTS
        .lock()
        .ok()
        .context("synthesized buffer lock poisoned")?;
    let Some(slot) = &registry.slots[index] else {
        return Ok(None);
    };
    ensure!(slot.image == image, "synthesized buffer image changed");
    Ok(slot.binding.clone())
}

unsafe fn word(base: usize, offset: usize) -> usize {
    unsafe { ((base + offset) as *const usize).read_unaligned() }
}

unsafe fn stock_cell(image: usize, index: usize) -> usize {
    unsafe { word(image, PE_BIAS + CELLS[index]) }
}

fn allocator_refusal(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

fn allocate(
    bytes: &[u8],
    count: usize,
    stride: usize,
    half: bool,
) -> Result<Option<Arc<SynthesizedBinding>>> {
    let format = vk::Format::R16G16B16A16_SFLOAT;
    let result = with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            bytes.len() as u64 <= u64::from(limits.max_storage_buffer_range),
            "synthesized buffer range unsupported"
        );
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        if half {
            let props = unsafe { instance.get_physical_device_format_properties(physical, format) };
            ensure!(
                props
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER)
                    && count as u64 <= u64::from(limits.max_texel_buffer_elements),
                "half-float fallback texel view unsupported"
            );
            usage |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
        }
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes.len() as u64,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        }?;
        unsafe { buffer.write_full(bytes) }?;
        let texel = if half {
            let info = vk::BufferViewCreateInfo::default()
                .buffer(buffer.handle())
                .format(format)
                .range(bytes.len() as u64);
            let handle = unsafe { device.create_buffer_view(&info, None) }
                .context("create synthesized half-float view")?;
            Some(TexelView {
                device: device.clone(),
                handle,
            })
        } else {
            None
        };
        Ok(Arc::new(SynthesizedBinding {
            backing: Arc::new(Backing {
                texel,
                buffer,
                count,
                stride,
            }),
            first: 0,
            count,
        }))
    });
    match result {
        Err(error) if allocator_refusal(&error) => {
            eprintln!("SkylineVice row 180 synthesized buffer returned null: {error:#}");
            Ok(None)
        }
        result => result.map(Some),
    }
}

unsafe fn prepare(image: usize, saved: usize, frame: usize, index: usize) -> Result<u32> {
    ensure!(
        image != 0 && saved != 0 && frame != 0 && index < CELL_COUNT,
        "invalid synthesized buffer route"
    );
    if unsafe { word(frame, 8) } != image + PE_BIAS + *PARENT_RETURN {
        return Ok(0);
    }
    let mut registry = SLOTS
        .lock()
        .ok()
        .context("synthesized buffer lock poisoned")?;
    if let Some(slot) = &registry.slots[index] {
        ensure!(slot.image == image, "synthesized buffer image changed");
    }
    if unsafe { stock_cell(image, index) } != 0 {
        ensure!(
            registry.slots[index].is_none(),
            "stock and native synthesized owners conflict"
        );
        return Ok(0);
    }
    let arg = |offset| unsafe { word(saved, offset) };
    if matches!(index, 1 | 3) {
        let Some(root) = registry.slots[index - 1].as_ref() else {
            return Ok(0);
        };
        ensure!(
            root.image == image && arg(0x20) == 0 && arg(0x30) == 0 && arg(0x28) == frame - 0x8858,
            "unexpected synthesized full-view input"
        );
        let view = arg(0x28);
        ensure!(
            unsafe { word(view, 0) } == 0xffff_ffff_0000_0000
                && unsafe { (view as *const u8).add(8).cast::<u32>().read_unaligned() } == 0,
            "synthesized view is no longer full-range structured"
        );
        // A Vulkan structured view is a distinct descriptor binding
        // referring to the same storage. It must keep that backing alive.
        let binding = root.binding.as_ref().map(|root| {
            Arc::new(SynthesizedBinding {
                backing: Arc::clone(&root.backing),
                first: 0,
                count: root.backing.count,
            })
        });
        publish_slot(&mut registry, index, image, binding);
        return Ok(1);
    }

    if index < HALF && unsafe { stock_cell(image, index + 1) } != 0 {
        ensure!(
            registry.slots[index].is_none() && registry.slots[index + 1].is_none(),
            "mixed synthesized root and stock view"
        );
        return Ok(0);
    }
    if index == HALF
        && registry.slots[index]
            .as_ref()
            .is_some_and(|slot| slot.binding.is_some())
    {
        return Ok(1);
    }
    let (count, stride, tag, format, source, recipe) = match index {
        0 => (8192, 4, 0x2d, 0, frame - 0x8830, frame - 0x830),
        2 => (256, 4, 0x2d, 0, frame - 0x8830, frame - 0x830),
        HALF => (256, 8, 0xff, 0x0a, frame - 0x830, frame - 0x8858),
        _ => unreachable!(),
    };
    let length = count * stride;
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
        ] == [count, stride, 0, recipe, 8, 0, tag, format, 0]
            && unsafe { word(recipe, 0) } == source
            && unsafe { word(recipe, 8) } == length
            && unsafe { word(recipe, 0x10) | word(recipe, 0x18) | word(recipe, 0x1d) } == 0,
        "synthesized buffer constructor inputs changed"
    );
    let bytes = unsafe { std::slice::from_raw_parts(source as *const u8, length) };
    let matches_source = if index == 0 {
        bytes
            .chunks_exact(4)
            .enumerate()
            .all(|(index, bytes)| bytes == (0xffff_0000 | index as u32).to_le_bytes())
    } else {
        bytes.iter().all(|&byte| byte == 0)
    };
    ensure!(matches_source, "synthesized source bytes changed");
    let binding = allocate(bytes, count, stride, index == HALF)?;
    eprintln!(
        "SkylineVice row 180 synthesized slot {:08x}, {count}x{stride}, present={}",
        CELLS[index],
        binding.is_some()
    );
    publish_slot(&mut registry, index, image, binding);
    Ok(1)
}

/// 0 replays stock, 1 stores a null guest pointer and retains the native
/// result, 2 diagnoses invalid inputs. Allocation refusal remains nullable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_synthesized_buffer(
    image: usize,
    saved: usize,
    frame: usize,
    index: u32,
) -> u32 {
    match unsafe { prepare(image, saved, frame, index as usize) } {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice row 180 synthesized buffer: {error:#}");
            2
        }
    }
}

/// A successful native half-float root satisfies the original presence gate.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_synthesized_half_present(
    image: usize,
    frame: usize,
) -> u32 {
    if image == 0 || frame == 0 {
        return 2;
    }
    if unsafe { word(frame, 8) } != image + PE_BIAS + *PARENT_RETURN {
        return 0;
    }
    match acquire(image, CELLS[HALF]) {
        Ok(Some(_)) if unsafe { stock_cell(image, HALF) } != 0 => 2,
        Ok(Some(_)) => 1,
        Ok(None) => 0,
        Err(_) => 2,
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row180_synthesized_buffer(
    image: usize,
    index: u32,
) -> bool {
    let index = index as usize;
    let Ok(mut registry) = SLOTS.lock() else {
        return false;
    };
    let Some(slot) = registry.slots.get_mut(index) else {
        return false;
    };
    if slot
        .as_ref()
        .is_some_and(|owner| owner.image != image || unsafe { stock_cell(image, index) } != 0)
    {
        return false;
    }
    skylinevice_row180_synthesized_native_mask.fetch_and(!(1 << index), Ordering::Release);
    slot.take();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_alias_identity_is_unique_aligned_and_generation_scoped() {
        let mut registry = Registry::new();
        registry.publish(1, 7, Some(Arc::new(11)));
        registry.publish(3, 7, Some(Arc::new(13)));
        let first = registry.view_record(7, 1).unwrap();
        let other = registry.view_record(7, 3).unwrap();
        assert_ne!(first, 0);
        assert_ne!(first, other);
        assert_eq!(first % 64, 0);
        assert_eq!(registry.records[&first].1.0, [0; 64]);
        assert_eq!(registry.view_record(7, 1).unwrap(), first);
        assert!(registry.view_record(8, 1).is_err());
        assert!(registry.resolve(8, first).is_err());
        assert!(registry.resolve(7, first + 8).unwrap().is_none());
        let lease = registry.resolve(7, first).unwrap().unwrap();
        let weak = Arc::downgrade(&lease);
        registry.publish(1, 7, Some(Arc::new(21)));
        assert_ne!(registry.view_record(7, 1).unwrap(), first);
        assert!(registry.resolve(7, first).is_err());
        assert_eq!(*registry.resolve(7, other).unwrap().unwrap(), 13);
        assert_eq!(*lease, 11);
        drop(lease);
        assert!(weak.upgrade().is_none());
        registry.slots[3].take();
        assert!(registry.resolve(7, other).is_err());
        assert!(registry.view_record(7, 3).is_err());
    }

    #[test]
    fn synthesized_roots_and_allocation_failures_have_no_c0_record() {
        let mut registry = Registry::new();
        for index in [0, 2, HALF] {
            registry.publish(index, 7, Some(Arc::new(())));
            assert!(registry.view_record(7, index).is_err());
        }
        registry.publish(1, 7, None);
        assert!(registry.view_record(7, 1).is_err());
        assert!(registry.view_record(7, CELL_COUNT).is_err());
        assert!(registry.records.is_empty());
    }
}
