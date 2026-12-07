//! Native storage for the LOD-light geometry and initial distant-object stream.
//!
//! The title generates each sphere on the stack before its two buffer calls.
//! The two additional index buffers also carry real CPU bytes. The rotating
//! structured stream has no initial source. Render command owners must retain
//! the returned leases through completion.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
fn sphere_vertex() -> u32 {
    sv_core::sym!("ArenaAttachAnchor966") as u32
}
fn sphere_index() -> u32 {
    sv_core::sym!("ArenaAttachAnchor968") as u32
}
fn rect_index() -> u32 {
    sv_core::sym!("ArenaAttachAnchor970") as u32
}
fn volume_index() -> u32 {
    sv_core::sym!("ArenaAttachAnchor973") as u32
}
fn structured_buffer() -> u32 {
    sv_core::sym!("ArenaAttachAnchor976") as u32
}
fn structured_owner() -> usize {
    sv_core::sym!("LodResourcesStructuredOwner_0B9A45D8")
}
const ROTATING_SLOTS: usize = 3;
const GEOMETRY_COUNT: usize = 14;
const STRUCTURED_BIT: u32 = 1 << GEOMETRY_COUNT;

// ELF owner, sphere subdivision, variant, in original constructor order.
static SHAPES: std::sync::LazyLock<[(usize, u32, bool); 6]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("LodResourcesCell_0B99C540"), 4, false),
    (sv_core::sym!("LodResourcesCell_0B99C5A0"), 4, true),
    (sv_core::sym!("LodResourcesCell_0B99C560"), 3, false),
    (sv_core::sym!("LodResourcesCell_0B99C5C0"), 3, true),
    (sv_core::sym!("LodResourcesCell_0B99C580"), 2, false),
    (sv_core::sym!("LodResourcesCell_0B99C5E0"), 2, true),
]);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LodBufferKind {
    Vertex,
    Index,
    Structured,
}

pub(crate) struct LodBuffer {
    buffer: OwnedBuffer,
    pub(crate) kind: LodBufferKind,
    pub(crate) count: u32,
    pub(crate) stride: u32,
}

impl LodBuffer {
    pub(crate) fn handle(&self) -> vk::Buffer {
        self.buffer.handle()
    }

    pub(crate) fn byte_len(&self) -> u64 {
        u64::from(self.count) * u64::from(self.stride)
    }

    pub(crate) fn index_type(&self) -> Option<vk::IndexType> {
        (self.kind == LodBufferKind::Index).then_some(vk::IndexType::UINT16)
    }

    fn create(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        kind: LodBufferKind,
        count: u32,
        stride: u32,
        source: Option<&[u8]>,
    ) -> Result<Self> {
        let size = u64::from(count) * u64::from(stride);
        let usage = match kind {
            LodBufferKind::Vertex => vk::BufferUsageFlags::VERTEX_BUFFER,
            LodBufferKind::Index => vk::BufferUsageFlags::INDEX_BUFFER,
            LodBufferKind::Structured => vk::BufferUsageFlags::STORAGE_BUFFER,
        };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                size,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        }?;
        if let Some(bytes) = source {
            unsafe { buffer.write_full(bytes) }?;
        }
        Ok(Self {
            buffer,
            kind,
            count,
            stride,
        })
    }
}

struct Resources {
    image: usize,
    geometry: [Option<Arc<LodBuffer>>; GEOMETRY_COUNT],
    structured: Option<[Arc<LodBuffer>; ROTATING_SLOTS]>,
}

static RESOURCES: Mutex<Option<Resources>> = Mutex::new(None);

/// One bit per native constructor *admission*, including admitted stock nulls.
/// The first twelve bits are SHAPES in order (vertex then index), bits 12/13
/// are the two additional index buffers, and bit 14 is the structured bank.
#[unsafe(no_mangle)]
pub static skylinevice_startup_lod_buffer_mask: AtomicU32 = AtomicU32::new(0);

fn geometry_receipt(site: u32, owner: usize) -> Option<(usize, LodBufferKind, u32, u32)> {
    match (site, owner) {
        (site, owner) if site == rect_index() && owner == sv_core::sym!("ArenaAttachGlobal972") => Some((12, LodBufferKind::Index, 6, 2)),
        (site, owner) if site == volume_index() && owner == sv_core::sym!("ArenaAttachGlobal975") => Some((13, LodBufferKind::Index, 30, 2)),
        (site, _) if site == sphere_vertex() || site == sphere_index() => {
            let (shape, &(_, n, variant)) = SHAPES
                .iter()
                .enumerate()
                .find(|&(_, &(address, _, _))| address == owner)?;
            let (vertices, indices) = if variant {
                (2 * n * (n + 1) + 2, 12 * n * (n + 1))
            } else {
                (4 * n * n + 2, 24 * n * n)
            };
            if site == sphere_vertex() {
                Some((2 * shape, LodBufferKind::Vertex, vertices, 8))
            } else {
                Some((2 * shape + 1, LodBufferKind::Index, indices, 2))
            }
        }
        _ => None,
    }
}

fn allocate_stock_buffer(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    kind: LodBufferKind,
    count: u32,
    stride: u32,
    source: Option<&[u8]>,
) -> Option<Arc<LodBuffer>> {
    match LodBuffer::create(device, memory, kind, count, stride, source) {
        Ok(buffer) => Some(Arc::new(buffer)),
        Err(error) => {
            eprintln!("SkylineVice LOD buffer {count}x{stride} allocation failed: {error:#}");
            None
        }
    }
}

fn create_structured_bank(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    count: u32,
    stride: u32,
) -> Option<[Arc<LodBuffer>; ROTATING_SLOTS]> {
    let create = || {
        allocate_stock_buffer(
            device,
            memory,
            LodBufferKind::Structured,
            count,
            stride,
            None,
        )
    };
    Some([create()?, create()?, create()?])
}

/// 1 publishes native backing, 0 preserves allocation failure, 2 diagnoses a
/// mismatched producer, and 3 replays the shared factory for a foreign owner.
///
/// # Safety
/// The attacher must prove the original instruction, arguments, and source
/// record at the listed ELF CALL. The record and exact source span must be
/// readable through the call. The structured call requires original flags
/// (mode 2, selector FF, R9D 8) and a null source.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lod_buffer(
    image: *const u8,
    call_elf: u32,
    owner: *const u8,
    source: *const u8,
    count: u32,
    stride: u32,
) -> u32 {
    effect_bridge_result("startup LOD resource", || {
        ensure!(
            !image.is_null() && !owner.is_null(),
            "missing image or LOD owner"
        );
        let owner_elf = owner
            .addr()
            .checked_sub(image.addr())
            .and_then(|rva| rva.checked_sub(PE_SHIFT));
        let geometry = owner_elf.and_then(|owner| geometry_receipt(call_elf, owner));
        if geometry.is_none() && [sphere_vertex(), sphere_index()].contains(&call_elf) {
            return Ok(3);
        }

        let mut registry = RESOURCES
            .lock()
            .ok()
            .context("LOD resource lock poisoned")?;
        if let Some(existing) = registry.as_ref() {
            ensure!(existing.image == image.addr(), "LOD resource image changed");
        }
        let (mask, success) = if let Some((index, kind, expected_count, expected_stride)) = geometry
        {
            ensure!(
                count == expected_count && stride == expected_stride && !source.is_null(),
                "unexpected LOD geometry dimensions or missing source record"
            );
            let (bytes, len, alternate) = unsafe {
                (
                    source.cast::<*const u8>().read_unaligned(),
                    source.add(8).cast::<usize>().read_unaligned(),
                    source.add(16).cast::<usize>().read_unaligned(),
                )
            };
            ensure!(
                !bytes.is_null() && len == count as usize * stride as usize && alternate == 0,
                "LOD geometry source is not the producer's tight CPU span"
            );
            let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
            let lease = with_startup_device(|instance, physical, device| {
                let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
                Ok(allocate_stock_buffer(
                    device,
                    &memory,
                    kind,
                    count,
                    stride,
                    Some(bytes),
                ))
            })?;
            let success = lease.is_some();
            registry
                .get_or_insert_with(|| empty_resources(image.addr()))
                .geometry[index] = lease;
            (1 << index, success)
        } else {
            ensure!(
                call_elf == structured_buffer()
                    && owner_elf == Some(structured_owner())
                    && source.is_null()
                    && count == 2
                    && stride == 28,
                "unexpected distant-object structured buffer arguments"
            );
            // Stock mode 2 replaces the whole bank and clears all children on
            // the first allocation failure.
            let lease = with_startup_device(|instance, physical, device| {
                let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
                ensure!(
                    count * stride <= limits.max_storage_buffer_range,
                    "distant-object stream exceeds the storage buffer range"
                );
                let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
                Ok(create_structured_bank(device, &memory, count, stride))
            })?;
            let success = lease.is_some();
            registry
                .get_or_insert_with(|| empty_resources(image.addr()))
                .structured = lease;
            (STRUCTURED_BIT, success)
        };
        skylinevice_startup_lod_buffer_mask.fetch_or(mask, Ordering::Release);
        Ok(u32::from(success))
    })
    .unwrap_or(2)
}

fn empty_resources(image: usize) -> Resources {
    Resources {
        image,
        geometry: std::array::from_fn(|_| None),
        structured: None,
    }
}

/// Resolve the same logical owner/stream used by the original geometry CALL.
pub(crate) fn lod_geometry(
    image: usize,
    call_elf: u32,
    owner_elf: usize,
) -> Option<Arc<LodBuffer>> {
    let (index, _, _, _) = geometry_receipt(call_elf, owner_elf)?;
    let registry = RESOURCES.lock().ok()?;
    let owner = registry.as_ref().filter(|owner| owner.image == image)?;
    owner.geometry[index].clone()
}

/// The engine producer still owns epoch selection and the eventual resize.
/// This getter accepts only a resolved slot of the initial bank.
pub(crate) fn lod_structured_slot(image: usize, slot: usize) -> Option<Arc<LodBuffer>> {
    let registry = RESOURCES.lock().ok()?;
    let owner = registry.as_ref().filter(|owner| owner.image == image)?;
    owner.structured.as_ref()?.get(slot).cloned()
}

/// At ELF 063C6366. Return 0 for an empty native owner, 1 for retirement,
/// or 2 for a mismatched image. Recorded operations can retain old leases.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_lod_buffers(image: *const u8) -> u32 {
    effect_bridge_result("startup LOD resource retirement", || {
        let mut registry = RESOURCES
            .lock()
            .ok()
            .context("LOD resource lock poisoned")?;
        let Some(existing) = registry.as_ref() else {
            return Ok(0);
        };
        ensure!(
            existing.image == image.addr(),
            "LOD retirement image changed"
        );
        skylinevice_startup_lod_buffer_mask.store(0, Ordering::Release);
        let retired = registry.take();
        drop(registry);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}

fn marker_pair_rva() -> usize {
    sv_core::sym!("ArenaAttachGlobal496") + PE_SHIFT
}
const MARKER_RECIPES: [(u32, u32, u32); 2] = [(0x3569_acdc, 1, 2), (0x33af_480b, 2, 1)];

/// The immutable engine input to a later recording operation. The original
/// startup registration only clears the completion word. A Vulkan recording
/// owner must create and retire real completion state at first use.
pub(crate) struct LodMarkerRecipe {
    pub(crate) name_hash: u32,
    pub(crate) kind: u8,
    pub(crate) policy: u8,
}

struct LodMarkers {
    image: usize,
    pair: usize,
    recipes: [Option<Arc<LodMarkerRecipe>>; MARKER_RECIPES.len()],
}

static MARKERS: Mutex<Option<LodMarkers>> = Mutex::new(None);

/// Bit 0/1 corresponds to the first/second slot of the allocator-owned pair.
/// A published native recipe must enter a native recorder or first-use guard.
#[unsafe(no_mangle)]
pub static skylinevice_startup_lod_marker_mask: AtomicU32 = AtomicU32::new(0);

/// 1 registers the observed marker recipe. 2 diagnoses invalid input.
///
/// # Safety
/// Only the opcode-checked callers at 02533686 and 025336A1 may invoke this
/// with the mapped title image and the address of their actual pair cell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lod_marker(
    image: *const u8,
    slot: *const *const u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    effect_bridge_result("startup LOD completion marker", || {
        ensure!(
            !image.is_null() && !slot.is_null(),
            "missing image or LOD marker cell"
        );
        let pair = unsafe {
            image
                .add(marker_pair_rva())
                .cast::<*const *const u8>()
                .read_unaligned()
        };
        ensure!(
            !pair.is_null(),
            "stock LOD marker pair allocation is missing"
        );
        let second = unsafe { pair.add(1) };
        let index = if slot == pair {
            0
        } else {
            ensure!(slot == second, "slot is outside the LOD marker pair");
            1
        };
        ensure!(
            (hash, kind, policy) == MARKER_RECIPES[index],
            "unexpected LOD completion marker recipe"
        );
        ensure!(
            unsafe { pair.read_unaligned().is_null() && second.read_unaligned().is_null() },
            "LOD marker pair contains live legacy children"
        );

        let mut registry = MARKERS.lock().ok().context("LOD marker lock poisoned")?;
        let markers = registry.get_or_insert_with(|| LodMarkers {
            image: image.addr(),
            pair: pair.addr(),
            recipes: [None, None],
        });
        ensure!(
            markers.image == image.addr() && markers.pair == pair.addr(),
            "LOD marker pair ownership changed before teardown"
        );
        ensure!(
            markers.recipes[index].is_none() && (index == 0 || markers.recipes[0].is_some()),
            "LOD marker registration repeated or out of order"
        );
        markers.recipes[index] = Some(Arc::new(LodMarkerRecipe {
            name_hash: hash,
            kind: kind as u8,
            policy: policy as u8,
        }));
        skylinevice_startup_lod_marker_mask.fetch_or(1 << index, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Clone the registration when its actual recorder is entered. The recording
/// owner retains this identity through completion or abandonment.
pub(crate) fn lod_marker_recipe(image: usize, slot: usize) -> Option<Arc<LodMarkerRecipe>> {
    let registry = MARKERS.lock().ok()?;
    let markers = registry.as_ref().filter(|owner| owner.image == image)?;
    markers.recipes.get(slot)?.clone()
}

/// At 063C629C, before the original shell cleanup. Return 0 for a stock owner,
/// 1 for native retirement, or 2 for a mismatched native owner.
///
/// # Safety
/// A registered image still maps the original pair global.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_lod_markers(image: *const u8) -> u32 {
    effect_bridge_result("startup LOD completion marker retirement", || {
        let mut registry = MARKERS.lock().ok().context("LOD marker lock poisoned")?;
        let Some(markers) = registry.as_ref() else {
            return Ok(0);
        };
        ensure!(
            markers.image == image.addr(),
            "LOD marker retirement image changed"
        );
        let pair = unsafe { image.add(marker_pair_rva()).cast::<usize>().read_unaligned() };
        ensure!(markers.pair == pair, "LOD marker retirement pair changed");
        skylinevice_startup_lod_marker_mask.store(0, Ordering::Release);
        let retired = registry.take();
        drop(registry);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
