//! Native RT scene recorder. No guest descriptors or PS5 node addresses cross
//! this interface. The renderer must use a single externally serialized queue
//! for staging, builds and tracing, and a single renderer last-use clock
//! ([`Completion`]): a timeline semaphore, or the frame owner's own receipts.
//!
//! Update model (docs/engine/vulkan-rt/design.md section 4): the TLAS is rebuilt
//! every frame on pooled storage; static BLAS are built once and compacted when
//! that pays; deformed BLAS are refitted, with a full rebuild every
//! [`REFIT_REBUILD_INTERVAL`] refits; work over the per-frame budget is deferred.
#![allow(dead_code)]

use sv_vkcore::vk_device::RayTracingCaps;
use sv_vkcore::vk_memory::{self, AddressMode, MemoryAllocation};
use sv_vkcore::vk_upload_ring::{AccessScope, BufferTarget, UploadCopy, UploadQueue};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, khr, vk};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct GeometryKey {
    pub object: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutability {
    Static,
    Deformed,
}

/// Canonical engine positions, with triangle indices already remapped to this
/// range. Adapter must decode the source format/stride and resolve deformation
/// before passing a CPU mesh. This is not a retail record layout.
pub struct Geometry<'a> {
    pub key: GeometryKey,
    pub revision: u64,
    pub positions: &'a [[f32; 3]],
    pub triangles: &'a [[u32; 3]],
    pub mutability: Mutability,
    /// Default for runtime geometry. Baked geometry uses its per-triangle flags.
    pub opaque: bool,
    pub material: u32,
    pub baked: Option<BakedTriangleAttributes<'a>>,
}

/// One converted blob is one BLAS. The converter supplies triangle order and
/// provenance directly; Vulkan may group it by opacity but never reads nodes.
#[derive(Clone, Copy)]
pub struct BakedTriangleAttributes<'a> {
    pub opaque: &'a [bool],
    pub source_primitives: &'a [u32],
    pub source_geometries: &'a [u32],
}

pub struct SceneInstance {
    pub geometry: GeometryKey,
    pub rows: [[f32; 4]; 3],
    /// Value returned by the shader's InstanceCustomIndex builtin.
    pub id: u32,
    pub mask: u8,
    pub flags: vk::GeometryInstanceFlagsKHR,
    pub material: u32,
}

#[derive(Clone, Copy)]
pub struct TraceScene<'a> {
    pub tlas: vk::AccelerationStructureKHR,
    /// uvec4 per Vulkan InstanceId: custom id, material, geometry table ordinal, flags.
    pub instances: vk::DescriptorBufferInfo,
    /// uvec4 per BLAS ordinal: material, primitive count, vertex count, segment base.
    /// A segment (`segment base + GeometryIndex`) is [remap base, count, opaque, 0].
    /// `remap base == u32::MAX` means source geometry 0 and identity primitive ID.
    /// Otherwise read `geometries[remap base + PrimitiveId/2]` at lanes
    /// `(PrimitiveId%2)*2 .. +2` for [source geometry, source primitive].
    pub geometries: vk::DescriptorBufferInfo,
    _scope: std::marker::PhantomData<&'a Frame>,
}

struct Buffer {
    device: Device,
    handle: vk::Buffer,
    /// Range of a device-address block (`vk_memory`), returned after the buffer is destroyed.
    _memory: MemoryAllocation,
    bytes: u64,
    address: u64,
}
impl Drop for Buffer {
    fn drop(&mut self) {
        // The handle goes first; `_memory` drops after this body.
        unsafe { self.device.destroy_buffer(self.handle, None) };
    }
}
struct Accel {
    api: khr::acceleration_structure::Device,
    handle: vk::AccelerationStructureKHR,
    address: u64,
    storage: Arc<Buffer>,
    query: vk::QueryPool,
}
impl Drop for Accel {
    fn drop(&mut self) {
        unsafe {
            self.api.destroy_acceleration_structure(self.handle, None);
            self.storage.device.destroy_query_pool(self.query, None);
        }
    }
}
struct Mesh {
    accel: Arc<Accel>,
    revision: u64,
    /// Consecutive `UPDATE` builds since the last full build.
    refits: u32,
    /// `SceneKey::frame` of the last frame that referenced this geometry.
    last_used: u64,
    /// The compacted-size answer was read and compaction was done or declined.
    compaction_settled: bool,
    vertices: u32,
    indices: Box<[[u32; 3]]>,
    ready: u64,
    build_scratch: u64,
    update_scratch: u64,
    mutable: Mutability,
    opaque: bool,
    material: u32,
    baked: Option<(Box<[bool]>, Box<[u32]>, Box<[u32]>)>,
    bad_vertices: Box<[bool]>,
    attributes: Vec<[u32; 4]>,
    source_leases: Vec<Arc<dyn Send + Sync>>,
}

/// Keep this token alive from recording through the last trace consuming its
/// descriptor handles. On abort, reset/discard the command buffer first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SceneKey {
    pub owner: GeometryKey,
    pub frame: u64,
}

/// A recorded BLAS batch awaiting the engine's visible instances. This is
/// neither a traceable scene nor a cache publication.
#[must_use = "retain through GPU completion or discard the recording"]
pub struct Bottoms {
    key: SceneKey,
    command: vk::CommandBuffer,
    publication: Arc<()>,
    last: u64,
    selected: HashMap<GeometryKey, (u32, u64)>,
    deferred_keys: HashSet<GeometryKey>,
    geometry_attrs: Vec<[u32; 4]>,
    replacements: Vec<(GeometryKey, Mesh)>,
    settled: Vec<GeometryKey>,
    deferred: Deferred,
    stats: FrameStats,
    scratch: Option<Arc<Buffer>>,
    inputs: Vec<Arc<Buffer>>,
    references: Vec<Arc<Accel>>,
    source_leases: Vec<Arc<dyn Send + Sync>>,
}

impl Bottoms {
    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    pub fn deferred(&self) -> &Deferred {
        &self.deferred
    }

    /// Retain the BLAS recording even if visibility or the later TLAS build fails.
    pub fn lease(&self) -> Arc<dyn Send + Sync> {
        Arc::new((
            self.scratch.clone(),
            self.inputs.clone(),
            self.references.clone(),
            self.source_leases.clone(),
        ))
    }
}

// Temporary Vulkan descriptions live only until recording. The public
// token keeps device objects and owned metadata, never borrowed build lists.
struct BottomBuild {
    geometries: Vec<vk::AccelerationStructureGeometryKHR<'static>>,
    ranges: Vec<vk::AccelerationStructureBuildRangeInfoKHR>,
    flags: vk::BuildAccelerationStructureFlagsKHR,
    dst: vk::AccelerationStructureKHR,
    src: Option<vk::AccelerationStructureKHR>,
    query: vk::QueryPool,
}

struct BottomCommands {
    builds: Vec<BottomBuild>,
    compact_copies: Vec<(vk::AccelerationStructureKHR, vk::AccelerationStructureKHR)>,
    scratch_size: u64,
}

pub struct Frame {
    key: SceneKey,
    publication: Arc<()>,
    resources: Arc<FrameResources>,
    replacements: Vec<(GeometryKey, Mesh)>,
    settled: Vec<GeometryKey>,
    deferred: Deferred,
    stats: FrameStats,
}

/// Every Vulkan object the frame's recorded commands and its trace consumers use: the TLAS and
/// its pooled storage, attribute and build-input buffers, scratch, and each referenced BLAS
/// (including update and compaction sources). Nothing in it is destroyed while a holder exists.
struct FrameResources {
    key: SceneKey,
    _scratch: Arc<Buffer>,
    tlas: Arc<Accel>,
    instance_attributes: Arc<Buffer>,
    geometry_attributes: Arc<Buffer>,
    _inputs: Vec<Arc<Buffer>>,
    _blases: Vec<Arc<Accel>>,
    _source_leases: Vec<Arc<dyn Send + Sync>>,
}

/// Work left out of a frame because the per-frame BLAS budget was used up. The geometries build
/// in a following frame, in arrival order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deferred {
    /// Geometries not (re)built this frame. One that already had a BLAS keeps tracing its
    /// previous state for this frame; a new one is absent.
    pub geometries: Vec<GeometryKey>,
    /// Instances left out of this frame's TLAS because their geometry has no BLAS yet.
    pub instances: u32,
}

/// Per-frame counts (`SKYLINEVICE_RT_LOG`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub blas_built: u32,
    pub blas_refit: u32,
    pub blas_compacted: u32,
    pub blas_reused: u32,
    pub instances: u32,
    pub tlas_bytes: u64,
}

impl Frame {
    pub fn trace(&self) -> TraceScene<'_> {
        let descriptor = |buffer: &Buffer| {
            vk::DescriptorBufferInfo::default()
                .buffer(buffer.handle)
                .range(buffer.bytes)
        };
        TraceScene {
            tlas: self.resources.tlas.handle,
            instances: descriptor(&self.resources.instance_attributes),
            geometries: descriptor(&self.resources.geometry_attributes),
            _scope: std::marker::PhantomData,
        }
    }

    pub fn key(&self) -> SceneKey {
        self.key
    }

    pub fn deferred(&self) -> &Deferred {
        &self.deferred
    }

    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    /// Keeps the frame's Vulkan objects alive for as long as the returned lease is held. With
    /// [`Completion::External`] the frame owner retains it until the submission that recorded
    /// this frame (and its last trace consumer) has completed, or until that recording is
    /// discarded.
    pub fn lease(&self) -> Arc<dyn Send + Sync> {
        self.resources.clone()
    }
}

/// Where the registry learns that submitted work has executed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    /// A timeline semaphore signalled only by the ordered scene/trace queue. The registry keeps
    /// committed frames until the semaphore reaches their `last_use` value.
    Timeline(vk::Semaphore),
    /// The frame owner keeps each frame's [`Frame::lease`] with its own submission receipt and
    /// reports executed work through [`Registry::set_completed`]. `last_use` values passed to
    /// [`Registry::commit`] are the owner's own strictly increasing serials.
    External,
}

pub struct Registry {
    device: Device,
    api: khr::acceleration_structure::Device,
    memory: vk::PhysicalDeviceMemoryProperties,
    caps: RayTracingCaps,
    max_storage_range: u64,
    max_buffer_size: u64,
    meshes: HashMap<GeometryKey, Mesh>,
    publication: Arc<()>,
    completion: Completion,
    /// Highest value reported through `set_completed` (`Completion::External`).
    completed: u64,
    last: u64,
    in_flight: VecDeque<(u64, Arc<FrameResources>)>,
    max_frames: usize,
    max_blas_ops: usize,
    max_scratch_bytes: u64,
    scratch_pool: Vec<Arc<Buffer>>,
    /// TLAS storage buffers, reused once no frame holds the acceleration structure on them.
    tlas_pool: Vec<Arc<Buffer>>,
}

/// Static BLAS below this storage size are never compacted: the copy and the second allocation
/// cost more than they return (unit geometry, billboards).
pub const COMPACT_MIN_BYTES: u64 = 64 << 10;
/// Compaction must return at least 1/`COMPACT_MIN_SAVING_DIVISOR` of the storage.
pub const COMPACT_MIN_SAVING_DIVISOR: u64 = 8;
/// A deformed BLAS is rebuilt in full after this many consecutive refits.
pub const REFIT_REBUILD_INTERVAL: u32 = 32;

/// Whether a ready compacted size is worth a compaction copy.
pub fn compaction_pays(storage: u64, compacted: u64) -> bool {
    compacted > 0 && storage >= COMPACT_MIN_BYTES && compacted <= storage - storage / COMPACT_MIN_SAVING_DIVISOR
}

/// TLAS storage capacity for a requested size: the next power of two, so a growing instance
/// count reallocates logarithmically.
pub fn tlas_capacity(size: u64) -> Option<u64> {
    size.max(1).checked_next_power_of_two()
}

/// A cached attribute block starts with its geometry header, then segments and remaps.
fn relative_attributes(table: &[[u32; 4]], ordinal: usize, base: usize) -> Vec<[u32; 4]> {
    let mut out = vec![table[ordinal]];
    out.extend_from_slice(&table[base..]);
    out[0][3] = 1;
    let segments = if out[1][0] == u32::MAX { 1 } else { out[1][0] as usize - base };
    for segment in &mut out[1..=segments] {
        if segment[0] != u32::MAX { segment[0] = segment[0] - base as u32 + 1; }
    }
    out
}

fn append_attributes(table: &mut Vec<[u32; 4]>, ordinal: usize, saved: &[[u32; 4]]) -> Result<()> {
    ensure!(saved.len() >= 2, "missing cached RT attributes");
    let base = u32::try_from(table.len())?;
    let segments = if saved[1][0] == u32::MAX { 1 } else { saved[1][0] as usize - 1 };
    table[ordinal] = saved[0];
    table[ordinal][3] = base;
    table.extend_from_slice(&saved[1..]);
    for segment in &mut table[base as usize..base as usize + segments] {
        if segment[0] != u32::MAX { segment[0] = segment[0] - 1 + base; }
    }
    Ok(())
}

const BUILD: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR;
const AS_WRITE: vk::AccessFlags2 = vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR;
const AS_READ: vk::AccessFlags2 = vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR;
const INPUT: vk::BufferUsageFlags =
    vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
const STORAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::STORAGE_BUFFER;

fn policy(m: Mutability) -> vk::BuildAccelerationStructureFlagsKHR {
    use vk::BuildAccelerationStructureFlagsKHR as F;
    match m {
        Mutability::Static => F::PREFER_FAST_TRACE | F::ALLOW_COMPACTION,
        Mutability::Deformed => F::PREFER_FAST_BUILD | F::ALLOW_UPDATE,
    }
}
fn aligned(address: u64, alignment: u64) -> Result<u64> {
    address
        .checked_next_multiple_of(alignment)
        .context("RT address overflow")
}
fn bytes<T: Copy>(values: &[T]) -> &[u8] {
    // Callers only use packed arrays of number primitives without padding.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}
fn instance_bytes(i: &SceneInstance, address: u64) -> Result<[u32; 16]> {
    let [[a, b, c, _], [d, e, f, _], [g, h, j, _]] = i.rows.map(|r| r.map(f64::from));
    let determinant = a * (e * j - f * h) - b * (d * j - f * g) + c * (d * h - e * g);
    ensure!(
        i.rows.iter().flatten().all(|v| v.is_finite()) && determinant != 0.0,
        "invalid RT instance transform"
    );
    ensure!(
        i.id < (1 << 24) && i.flags.as_raw() & !0xf == 0 && i.flags.as_raw() & 0xc != 0xc,
        "invalid RT instance ID/flags"
    );
    let mut result = [0; 16];
    for (out, v) in result.iter_mut().zip(i.rows.iter().flatten()) {
        *out = v.to_bits();
    }
    result[12] = i.id | (u32::from(i.mask) << 24);
    result[13] = i.flags.as_raw() << 24;
    result[14] = address as u32;
    result[15] = (address >> 32) as u32;
    Ok(result)
}

impl Registry {
    /// `caps` is the device layer's negotiated answer (`EnabledShaderFeatures::require_ray_tracing`,
    /// which also covers the `R32G32B32_SFLOAT` build-input format check); the registry does not
    /// re-query acceleration-structure properties.
    ///
    /// # Safety
    /// Device has enabled KHR acceleration structures, BDA, timeline and
    /// synchronization2. A `Completion::Timeline` semaphore is live and signaled
    /// only by the ordered scene/trace queue. Keep the device (and semaphore)
    /// until registry drop. With `Completion::External` the owner makes the device
    /// idle, or drops every [`Frame::lease`], before dropping the registry's device.
    pub unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        caps: RayTracingCaps,
        completion: Completion,
        max_frames: usize,
    ) -> Result<Self> {
        let mut maintenance = vk::PhysicalDeviceMaintenance4Properties::default();
        let mut physical_properties =
            vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance);
        unsafe {
            instance.get_physical_device_properties2(physical, &mut physical_properties);
        }
        let max_storage_range = u64::from(
            physical_properties
                .properties
                .limits
                .max_storage_buffer_range,
        );
        ensure!(
            max_frames != 0
                && caps.max_geometry_count != 0
                && caps.max_instance_count != 0
                && caps.max_primitive_count != 0
                && caps.min_scratch_offset_alignment.is_power_of_two(),
            "invalid RT limits"
        );
        let last = match completion {
            Completion::Timeline(timeline) => unsafe { device.get_semaphore_counter_value(timeline)? },
            Completion::External => 0,
        };
        Ok(Self {
            device: device.clone(),
            api: khr::acceleration_structure::Device::new(instance, device),
            memory: unsafe { instance.get_physical_device_memory_properties(physical) },
            caps,
            max_storage_range,
            max_buffer_size: maintenance.max_buffer_size,
            meshes: HashMap::new(),
            publication: Arc::new(()),
            completion,
            completed: last,
            last,
            in_flight: VecDeque::new(),
            max_frames,
            max_blas_ops: 64,
            max_scratch_bytes: 64 << 20,
            scratch_pool: Vec::new(),
            tlas_pool: Vec::new(),
        })
    }

    /// `Completion::External`: every frame committed with a serial at or below `value` has
    /// executed on the device (its submission's receipt signalled). Values only move forward.
    pub fn set_completed(&mut self, value: u64) {
        self.completed = self.completed.max(value);
    }

    /// Number of geometries with a BLAS.
    pub fn geometry_count(&self) -> usize {
        self.meshes.len()
    }

    /// Drops every geometry not referenced since frame `now - idle` (`SceneKey::frame` units).
    /// Their BLAS are destroyed when the last frame holding them retires. Returns the count.
    pub fn evict_idle(&mut self, now: u64, idle: u64) -> usize {
        let before = self.meshes.len();
        self.meshes.retain(|_, mesh| now.saturating_sub(mesh.last_used) <= idle);
        if before != self.meshes.len() { self.publication = Arc::new(()); }
        before - self.meshes.len()
    }

    /// Drops every geometry and pooled buffer. In-flight frames keep what they reference.
    pub fn clear(&mut self) {
        self.publication = Arc::new(());
        self.meshes.clear();
        self.scratch_pool.clear();
        self.tlas_pool.clear();
    }

    pub fn set_work_budget(
        &mut self,
        max_blas_ops: usize,
        max_scratch_bytes: u64,
    ) -> Result<()> {
        ensure!(
            max_blas_ops != 0 && max_scratch_bytes != 0,
            "invalid RT work budget"
        );
        ensure!(
            self.in_flight.is_empty(),
            "cannot reset RT work budget while submitted"
        );
        self.scratch_pool.clear();
        self.max_blas_ops = max_blas_ops;
        self.max_scratch_bytes = max_scratch_bytes;
        Ok(())
    }

    fn scratch(&mut self, size: u64) -> Result<Arc<Buffer>> {
        ensure!(
            size <= self.max_scratch_bytes,
            "RT scratch budget occupied or request too large"
        );
        if let Some(buffer) = self
            .scratch_pool
            .iter()
            .filter(|b| Arc::strong_count(b) == 1 && b.bytes >= size)
            .min_by_key(|b| b.bytes)
        {
            return Ok(buffer.clone());
        }
        if let Some(slot) = self
            .scratch_pool
            .iter()
            .position(|b| Arc::strong_count(b) == 1)
        {
            let new = self.buffer(size, STORAGE)?;
            self.scratch_pool[slot] = new.clone();
            return Ok(new);
        }
        ensure!(
            self.scratch_pool.len() < self.max_frames,
            "RT scratch leases occupied"
        );
        let new = self.buffer(size, STORAGE)?;
        self.scratch_pool.push(new.clone());
        Ok(new)
    }

    fn buffer(&self, size: u64, usage: vk::BufferUsageFlags) -> Result<Arc<Buffer>> {
        ensure!(
            size > 0 && size <= self.max_buffer_size,
            "invalid RT allocation size"
        );
        unsafe {
            let handle = self.device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS),
                None,
            )?;
            // Sub-allocated from the device-address block family and bound there: one
            // VkDeviceMemory per buffer would run into maxMemoryAllocationCount with scene geometry.
            let memory = &self.memory;
            let allocation = vk_memory::allocate_buffer_addressed(
                &self.device,
                memory,
                handle,
                AddressMode::Device,
                |r| {
                    (0..memory.memory_type_count)
                        .find(|&i| {
                            r.memory_type_bits & (1 << i) != 0
                                && memory.memory_types[i as usize]
                                    .property_flags
                                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                        })
                        .context("no device-local RT memory type")
                },
            );
            let allocation = match allocation {
                Ok(m) => m,
                Err(e) => {
                    self.device.destroy_buffer(handle, None);
                    return Err(e);
                }
            };
            let mut buffer = Buffer {
                device: self.device.clone(),
                handle,
                _memory: allocation,
                bytes: size,
                address: 0,
            };
            buffer.address = self
                .device
                .get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(handle));
            ensure!(buffer.address != 0, "RT buffer has no device address");
            Ok(Arc::new(buffer))
        }
    }

    fn accel(
        &self,
        ty: vk::AccelerationStructureTypeKHR,
        size: u64,
        query_compacted: bool,
    ) -> Result<Arc<Accel>> {
        let storage = self.buffer(
            size,
            vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR,
        )?;
        self.accel_on(storage, ty, size, query_compacted)
    }

    /// Creates an acceleration structure of `size` bytes at offset 0 of `storage`.
    fn accel_on(
        &self,
        storage: Arc<Buffer>,
        ty: vk::AccelerationStructureTypeKHR,
        size: u64,
        query_compacted: bool,
    ) -> Result<Arc<Accel>> {
        ensure!(size <= storage.bytes, "acceleration structure exceeds its storage buffer");
        let handle = unsafe {
            self.api.create_acceleration_structure(
                &vk::AccelerationStructureCreateInfoKHR::default()
                    .buffer(storage.handle)
                    .size(size)
                    .ty(ty),
                None,
            )?
        };
        let mut accel = Accel {
            api: self.api.clone(),
            handle,
            address: 0,
            storage,
            query: vk::QueryPool::null(),
        };
        if ty == vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL {
            accel.address = unsafe {
                self.api.get_acceleration_structure_device_address(
                    &vk::AccelerationStructureDeviceAddressInfoKHR::default()
                        .acceleration_structure(handle),
                )
            };
            ensure!(accel.address != 0, "BLAS has no device address");
        }
        if query_compacted {
            accel.query = unsafe {
                self.device.create_query_pool(
                    &vk::QueryPoolCreateInfo::default()
                        .query_type(vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR)
                        .query_count(1),
                    None,
                )?
            };
        }
        Ok(Arc::new(accel))
    }

    fn stage(
        &self,
        upload: &mut UploadQueue,
        copies: &mut Vec<UploadCopy>,
        stream: bool,
        input: &[u8],
        usage: vk::BufferUsageFlags,
        alignment: u64,
        after: AccessScope,
    ) -> Result<(Arc<Buffer>, u64)> {
        let buffer = self.buffer(
            input.len() as u64 + alignment - 1,
            usage | vk::BufferUsageFlags::TRANSFER_DST,
        )?;
        let address = aligned(buffer.address, alignment)?;
        let offset = address - buffer.address;
        ensure!(offset % 4 == 0, "unaligned RT copy ");
        let staging = if stream {
            // Each destination is a fresh allocation. UploadQueue retains
            // earlier chunks even if a later allocation or validation fails.
            unsafe { upload.reserve_batch(copies, input.len(), 4)? }
        } else {
            upload.arena().reserve(input.len(), 4)?
        };
        copies.push(UploadCopy::Buffer(
            staging.fill(input)?,
            BufferTarget {
                buffer: buffer.handle,
                capacity: buffer.bytes,
                offset,
                before: AccessScope::NONE,
                after,
                owner: buffer.clone(),
            },
        ));
        Ok((buffer, address))
    }

    fn sizes(
        &self,
        ty: vk::AccelerationStructureTypeKHR,
        flags: vk::BuildAccelerationStructureFlagsKHR,
        g: &[vk::AccelerationStructureGeometryKHR<'_>],
        n: &[u32],
    ) -> vk::AccelerationStructureBuildSizesInfoKHR<'static> {
        let mut size = vk::AccelerationStructureBuildSizesInfoKHR::default();
        unsafe {
            self.api.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &vk::AccelerationStructureBuildGeometryInfoKHR::default()
                    .ty(ty)
                    .flags(flags)
                    .geometries(g),
                n,
                &mut size,
            );
        }
        size
    }

    /// A TLAS storage buffer no frame references, of at least `size` bytes.
    fn tlas_storage(&mut self, size: u64) -> Result<Arc<Buffer>> {
        if let Some(buffer) = self
            .tlas_pool
            .iter()
            .filter(|b| Arc::strong_count(b) == 1 && b.bytes >= size)
            .min_by_key(|b| b.bytes)
        {
            return Ok(buffer.clone());
        }
        let capacity = tlas_capacity(size)
            .filter(|&capacity| capacity <= self.max_buffer_size)
            .unwrap_or(size);
        let new = self.buffer(capacity, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR)?;
        // An idle buffer that is too small is replaced; otherwise the pool grows to the number
        // of frames that can be in flight plus the one being recorded.
        if let Some(slot) = self.tlas_pool.iter().position(|b| Arc::strong_count(b) == 1) {
            self.tlas_pool[slot] = new.clone();
        } else if self.tlas_pool.len() <= self.max_frames {
            self.tlas_pool.push(new.clone());
        }
        Ok(new)
    }

    /// Record through the same Registry with same-generation producer leases. The caller
    /// owns serialization and the queue contract of `record`; keys must exactly match inputs.
    /// # Safety
    /// Same as `record`. Every lease pins its geometry/material publication, not just memory.
    pub unsafe fn record_leased(
        &mut self, key: SceneKey, command: vk::CommandBuffer, upload: &mut UploadQueue,
        geometries: &[Geometry<'_>], instances: &[SceneInstance],
        trace_stages: vk::PipelineStageFlags2,
        leases: &HashMap<GeometryKey, Arc<dyn Send + Sync>>,
    ) -> Result<Frame> {
        ensure!(geometries.iter().all(|g| leases.contains_key(&g.key)), "RT producer lease missing");
        let mut frame = unsafe { self.record(key, command, upload, geometries, instances, trace_stages)? };
        let resources = Arc::get_mut(&mut frame.resources).context("RT frame prematurely leased")?;
        resources._source_leases.extend(leases.values().cloned());
        for (key, mesh) in &mut frame.replacements {
            if let Some(lease) = leases.get(key) { mesh.source_leases.push(lease.clone()); }
        }
        Ok(frame)
    }

    pub fn collect(&mut self) -> Result<()> {
        self.collect_completed().map(|_| ())
    }

    fn collect_completed(&mut self) -> Result<u64> {
        let done = match self.completion {
            Completion::Timeline(timeline) => unsafe { self.device.get_semaphore_counter_value(timeline)? },
            Completion::External => self.completed,
        };
        while self.in_flight.front().is_some_and(|(v, _)| *v <= done) {
            self.in_flight.pop_front();
        }
        Ok(done)
    }

    /// Native storage and build requirements, not emulated RDNA header fields.
    pub fn geometry_size(&self, key: GeometryKey) -> Option<(u64, u64, u64)> {
        self.meshes
            .get(&key)
            .map(|m| (m.accel.storage.bytes, m.build_scratch, m.update_scratch))
    }

    pub fn evict(&mut self, key: GeometryKey) {
        self.publication = Arc::new(()); // invalidate pending cache publication, not accepted GPU leases
        self.meshes.remove(&key);
    }

    /// # Safety
    /// Caller serializes the graphics/compute-capable queue and command buffer,
    /// uses the SAME queue/device as `upload`, and records no further frame from
    /// this registry until this frame is submitted+committed or discarded.
    /// Consumer stages must be enabled ray-query or trace shader stages.
    pub unsafe fn record(
        &mut self,
        key: SceneKey,
        command: vk::CommandBuffer,
        upload: &mut UploadQueue,
        geometries: &[Geometry<'_>],
        instances: &[SceneInstance],
        trace_stages: vk::PipelineStageFlags2,
    ) -> Result<Frame> {
        self.validate_top(instances, trace_stages)?;
        // Keep the one-shot API atomic. All validation and allocation still
        // precede the single upload submission and the first recorded build.
        let mut copies = Vec::new();
        let (bottoms, commands) = self.prepare_bottoms(key, command, upload, geometries, &mut copies, false)?;
        self.finish_scene(bottoms, Some(commands), upload, copies, instances, trace_stages)
    }

    /// Record only the selected BLAS work. No TLAS is allocated or published.
    ///
    /// # Safety
    /// Same queue and serialization contract as [`Self::record`]. Retain the
    /// token or its lease until completion, or discard the command buffer.
    /// On any failure discard the recording. The token can only be finished
    /// on this same open recording before any other registry submission.
    pub unsafe fn record_bottoms(
        &mut self,
        key: SceneKey,
        command: vk::CommandBuffer,
        upload: &mut UploadQueue,
        geometries: &[Geometry<'_>],
    ) -> Result<Bottoms> {
        self.build_bottoms(key,command,upload,geometries,false)
    }

    /// Build every required geometry in one recording. Stream disjoint
    /// vertex/index uploads within the shared ring's actual capacity.
    /// # Safety
    /// Same queue and lifetime contract as record_bottoms. On failure,
    /// discard the recording. Only independent uploads may be in flight.
    pub unsafe fn record_required_bottoms(
        &mut self, key:SceneKey, command:vk::CommandBuffer, upload:&mut UploadQueue,
        geometries:&[Geometry<'_>],
    )->Result<Bottoms> {
        self.build_bottoms(key,command,upload,geometries,true)
    }

    fn build_bottoms(
        &mut self, key:SceneKey, command:vk::CommandBuffer, upload:&mut UploadQueue,
        geometries:&[Geometry<'_>], required:bool,
    )->Result<Bottoms> {
        let mut copies = Vec::new();
        let (mut bottoms, commands) = self.prepare_bottoms(key, command, upload, geometries, &mut copies, required)?;
        let mut scratch_va = 0;
        if !commands.builds.is_empty() {
            let alignment = u64::from(self.caps.min_scratch_offset_alignment);
            let scratch = self.scratch(commands.scratch_size.max(1).checked_add(alignment - 1)
                .context("RT scratch size overflow")?)?;
            scratch_va = aligned(scratch.address, alignment)?;
            bottoms.scratch = Some(scratch);
        }
        if !copies.is_empty() {
            unsafe { upload.submit_bounded(&mut copies)?; }
        }
        self.emit_bottoms(command, scratch_va, commands);
        Ok(bottoms)
    }

    /// # Safety
    /// Same as [`Self::record_bottoms`]. Each lease pins the matching source
    /// and material generation, as in [`Self::record_leased`].
    pub unsafe fn record_bottoms_leased(
        &mut self, key: SceneKey, command: vk::CommandBuffer, upload: &mut UploadQueue,
        geometries: &[Geometry<'_>], leases: &HashMap<GeometryKey, Arc<dyn Send + Sync>>,
    ) -> Result<Bottoms> {
        ensure!(geometries.iter().all(|g| leases.contains_key(&g.key)), "RT producer lease missing");
        let mut bottoms = unsafe { self.record_bottoms(key, command, upload, geometries)? };
        bottoms.source_leases.extend(leases.values().cloned());
        for (key, mesh) in &mut bottoms.replacements {
            if let Some(lease) = leases.get(key) { mesh.source_leases.push(lease.clone()); }
        }
        Ok(bottoms)
    }

    /// Finish the BLAS recording using the actual selected instances.
    ///
    /// # Safety
    /// Same as [`Self::record`]. Use the original command recording and ordered
    /// upload queue. Retain [`Bottoms::lease`] across this call. On error
    /// discard the command buffer before releasing that lease.
    pub unsafe fn finish_bottoms(
        &mut self, bottoms: Bottoms, command: vk::CommandBuffer, upload: &mut UploadQueue,
        instances: &[SceneInstance], trace_stages: vk::PipelineStageFlags2,
    ) -> Result<Frame> {
        ensure!(command == bottoms.command, "RT bottom recording changed");
        ensure!(Arc::ptr_eq(&self.publication, &bottoms.publication) && self.last == bottoms.last,
            "RT bottom registry or publication changed");
        self.validate_top(instances, trace_stages)?;
        upload.collect()?;
        self.finish_scene(bottoms, None, upload, Vec::new(), instances, trace_stages)
    }

    fn validate_top(&self, instances: &[SceneInstance], trace_stages: vk::PipelineStageFlags2) -> Result<()> {
        ensure!(
            !trace_stages.is_empty()
                && (instances.len() as u64) <= self.caps.max_instance_count
                && u32::try_from(instances.len()).is_ok(),
            "invalid RT frame limits"
        );
        ensure!(
            (instances.len().max(1) as u64) * 16 <= self.max_storage_range,
            "RT attributes exceed storage range"
        );
        Ok(())
    }

    fn prepare_bottoms(
        &mut self, key: SceneKey, command: vk::CommandBuffer, upload: &mut UploadQueue,
        geometries: &[Geometry<'_>], copies: &mut Vec<UploadCopy>, required: bool,
    ) -> Result<(Bottoms, BottomCommands)> {
        let done = self.collect_completed()?;
        upload.collect()?;
        ensure!(
            !self.in_flight.iter().any(|(_, frame)| frame.key == key),
            "scene generation already in flight"
        );
        ensure!(
            self.in_flight.len() < self.max_frames,
            "RT frame budget occupied"
        );
        ensure!(
            geometries.len() as u64 <= u64::from(u32::MAX)
                && (geometries.len().max(1) as u64) * 16 <= self.max_storage_range,
            "RT attributes exceed storage range"
        );
        let bottom = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;
        let build_input = AccessScope {
            stages: BUILD,
            access: vk::AccessFlags2::SHADER_READ,
        };
        let mut replacements = Vec::new();
        let mut inputs = Vec::new();
        let mut references = Vec::new();
        let mut builds = Vec::new();
        let mut compact_copies = Vec::new();
        let mut scratch_size = 0;
        let mut selected = HashMap::new();
        let mut settled = Vec::new();
        let mut compaction_candidates = Vec::new();
        let mut deferred = Deferred::default();
        let mut deferred_keys = HashSet::new();
        let mut stats = FrameStats::default();
        let mut seen = HashSet::new();
        ensure!(geometries.iter().all(|g| seen.insert(g.key)), "duplicate geometry key");
        let mut geometry_attrs = vec![[0; 4]; geometries.len()];
        for (ordinal, g) in geometries.iter().enumerate() {
            let vertices = u32::try_from(g.positions.len())?;
            let count = u32::try_from(g.triangles.len())?;
            ensure!(
                vertices != 0
                    && count != 0
                    && u64::from(count) <= self.caps.max_primitive_count,
                "invalid RT triangle range"
            );
            let segment_base = u32::try_from(geometry_attrs.len())?;
            let (segments, reordered) = if let Some(baked) = g.baked {
                ensure!(
                    g.mutability == Mutability::Static
                        && baked.opaque.len() == g.triangles.len()
                        && baked.source_primitives.len() == g.triangles.len()
                        && baked.source_geometries.len() == g.triangles.len(),
                    "invalid converted baked geometry metadata"
                );
                let mut groups = [Vec::new(), Vec::new()];
                for (i, &opaque) in baked.opaque.iter().enumerate() {
                    groups[usize::from(opaque)].push(i);
                }
                let mut reordered = Vec::with_capacity(g.triangles.len());
                let mut segments = Vec::new();
                let present = groups.iter().filter(|v| !v.is_empty()).count();
                ensure!(
                    (present as u64) <= self.caps.max_geometry_count,
                    "baked opacity groups exceed device limit"
                );
                geometry_attrs.resize(geometry_attrs.len() + present, [0; 4]);
                for (opaque, group) in groups
                    .into_iter()
                    .enumerate()
                    .filter(|(_, group)| !group.is_empty())
                {
                    let remap_base = u32::try_from(geometry_attrs.len())?;
                    geometry_attrs[segment_base as usize + segments.len()] =
                        [remap_base, group.len() as u32, opaque as u32, 0];
                    segments.push((group.len() as u32, reordered.len() as u64 * 12, opaque != 0));
                    for chunk in group.chunks(2) {
                        let mut record = [0; 4];
                        for (dst, &src) in record.chunks_exact_mut(2).zip(chunk) {
                            dst.copy_from_slice(&[
                                baked.source_geometries[src],
                                baked.source_primitives[src],
                            ]);
                            reordered.push(g.triangles[src]);
                        }
                        geometry_attrs.push(record);
                    }
                }
                (segments, Some(reordered))
            } else {
                geometry_attrs.push([u32::MAX, count, u32::from(g.opaque), 0]);
                (vec![(count, 0, g.opaque)], None)
            };
            geometry_attrs[ordinal] = [g.material, count, vertices, segment_base];
            ensure!(
                geometry_attrs.len() as u64 * 16 <= self.max_storage_range,
                "primitive remap exceeds storage range"
            );
            let old = self.meshes.get(&g.key);
            let reusable = old.is_some_and(|m| m.revision == g.revision);
            let accel = if reusable {
                let m = old.context("missing geometry revision")?;
                ensure!(
                    m.vertices == vertices
                        && m.indices.as_ref() == g.triangles
                        && m.mutable == g.mutability
                        && m.opaque == g.opaque
                        && m.material == g.material
                        && m.baked.as_ref().map(|(flags, ids, geometry)| (
                            flags.as_ref(),
                            ids.as_ref(),
                            geometry.as_ref()
                        )) == g.baked.map(|b| (
                            b.opaque,
                            b.source_primitives,
                            b.source_geometries
                        )),
                    "geometry revision reused with different metadata"
                );
                let mut compacted = [0u64];
                let size_ready = if m.compaction_settled
                    || m.accel.query == vk::QueryPool::null()
                    || m.ready > done
                {
                    false
                } else {
                    match unsafe {
                        self.device.get_query_pool_results(
                            m.accel.query,
                            0,
                            &mut compacted,
                            vk::QueryResultFlags::TYPE_64,
                        )
                    } {
                        Ok(()) => true,
                        Err(vk::Result::NOT_READY) => false,
                        Err(e) => return Err(e.into()),
                    }
                };
                stats.blas_reused += 1;
                if size_ready {
                    if compaction_pays(m.accel.storage.bytes, compacted[0]) {
                        // Granted after the loop from what the builds leave of the budget.
                        compaction_candidates.push((g.key, compacted[0]));
                    } else {
                        // Answer read, copy declined: stop polling this geometry's query.
                        settled.push(g.key);
                    }
                }
                m.accel.clone()
            } else {
                ensure!(
                    old.is_none_or(|m| m.revision < g.revision),
                    "stale geometry revision"
                );
                if !required && builds.len() >= self.max_blas_ops {
                    // Over the per-frame budget: this build waits for a following frame. A
                    // geometry that already has a BLAS keeps tracing it (one frame stale).
                    deferred.geometries.push(g.key);
                    match old {
                        Some(m) => {
                            geometry_attrs.truncate(segment_base as usize);
                            append_attributes(&mut geometry_attrs, ordinal, &m.attributes)?;
                            ensure!(
                                selected.insert(g.key, (ordinal as u32, m.accel.address)).is_none(),
                                "duplicate geometry key"
                            );
                            references.push(m.accel.clone());
                        }
                        None => {
                            ensure!(deferred_keys.insert(g.key), "duplicate geometry key");
                        }
                    }
                    continue;
                }
                // Keep counts and source IDs stable. An invalid position or index
                // disables only its triangles (degenerate, finite, in-range).
                let bad_vertices: Box<[bool]> = g
                    .positions
                    .iter()
                    .map(|p| p.iter().any(|c| !c.is_finite()))
                    .collect();
                let positions: std::borrow::Cow<'_, [[f32; 3]]> = if bad_vertices.iter().any(|&v| v)
                {
                    g.positions
                        .iter()
                        .zip(bad_vertices.iter())
                        .map(|(&p, &bad)| if bad { [0.; 3] } else { p })
                        .collect::<Vec<_>>()
                        .into()
                } else {
                    g.positions.into()
                };
                let indices = reordered.as_deref().unwrap_or(g.triangles);
                let bad_index = |tri: &[u32; 3]| {
                    tri.iter()
                        .any(|&i| i >= vertices || bad_vertices[i as usize])
                };
                let safe_indices: std::borrow::Cow<'_, [[u32; 3]]> =
                    if indices.iter().any(bad_index) {
                        indices
                            .iter()
                            .map(|t| if bad_index(t) { [0; 3] } else { *t })
                            .collect::<Vec<_>>()
                            .into()
                    } else {
                        indices.into()
                    };
                let (v, va) = self.stage(
                    upload,
                    copies,
                    required,
                    bytes(&positions),
                    INPUT,
                    4,
                    build_input,
                )?;
                let (i, ia) = self.stage(
                    upload,
                    copies,
                    required,
                    bytes(&safe_indices),
                    INPUT,
                    4,
                    build_input,
                )?;
                inputs.extend([v, i]);
                let geo: Vec<_> = segments
                    .iter()
                    .map(|&(_, offset, opaque)| {
                        let index_address = ia
                            .checked_add(offset)
                            .context("RT index address overflow")?;
                        Ok(vk::AccelerationStructureGeometryKHR::default()
                            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
                            .flags(if opaque {
                                vk::GeometryFlagsKHR::OPAQUE
                            } else {
                                vk::GeometryFlagsKHR::empty()
                            })
                            .geometry(vk::AccelerationStructureGeometryDataKHR {
                                triangles:
                                    vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                                        .vertex_format(vk::Format::R32G32B32_SFLOAT)
                                        .vertex_stride(12)
                                        .max_vertex(vertices - 1)
                                        .vertex_data(vk::DeviceOrHostAddressConstKHR {
                                            device_address: va,
                                        })
                                        .index_type(vk::IndexType::UINT32)
                                        .index_data(vk::DeviceOrHostAddressConstKHR {
                                            device_address: index_address,
                                        }),
                            }))
                    })
                    .collect::<Result<_>>()?;
                let counts: Vec<_> = segments.iter().map(|&(n, _, _)| n).collect();
                let ranges: Vec<_> = counts
                    .iter()
                    .map(|&n| {
                        vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(n)
                    })
                    .collect();
                let flags = policy(g.mutability);
                let size = self.sizes(bottom, flags, &geo, &counts);
                // Refit only while the topology is unchanged, and rebuild in full every
                // REFIT_REBUILD_INTERVAL refits so repeated updates do not degrade the BLAS.
                let update = old.filter(|m| {
                    m.mutable == Mutability::Deformed
                        && g.mutability == Mutability::Deformed
                        && m.opaque == g.opaque
                        && m.vertices == vertices
                        && m.indices.as_ref() == g.triangles
                        && m.bad_vertices == bad_vertices
                        && m.refits < REFIT_REBUILD_INTERVAL
                });
                let refits = update.map_or(0, |m| m.refits + 1);
                if update.is_some() {
                    stats.blas_refit += 1;
                } else {
                    stats.blas_built += 1;
                }
                // The compacted-size query exists only where compaction can pay.
                let accel = self.accel(
                    bottom,
                    size.acceleration_structure_size,
                    g.mutability == Mutability::Static
                        && size.acceleration_structure_size >= COMPACT_MIN_BYTES,
                )?;
                let source = update.map(|m| {
                    references.push(m.accel.clone());
                    m.accel.handle
                });
                scratch_size = scratch_size.max(if source.is_some() {
                    size.update_scratch_size
                } else {
                    size.build_scratch_size
                });
                builds.push(BottomBuild {
                    geometries: geo, ranges, flags, dst: accel.handle, src: source, query: accel.query,
                });
                replacements.push((
                    g.key,
                    Mesh {
                        accel: accel.clone(),
                        revision: g.revision,
                        refits,
                        last_used: key.frame,
                        compaction_settled: false,
                        vertices,
                        indices: g.triangles.into(),
                        ready: 0,
                        build_scratch: size.build_scratch_size,
                        update_scratch: size.update_scratch_size,
                        mutable: g.mutability,
                        opaque: g.opaque,
                        material: g.material,
                        baked: g.baked.map(|b| {
                            (
                                b.opaque.into(),
                                b.source_primitives.into(),
                                b.source_geometries.into(),
                            )
                        }),
                        bad_vertices,
                        attributes: relative_attributes(&geometry_attrs, ordinal, segment_base as usize),
                        source_leases: Vec::new(),
                    },
                ));
                accel
            };
            ensure!(
                selected
                    .insert(g.key, (ordinal as u32, accel.address))
                    .is_none(),
                "duplicate geometry key"
            );
            references.push(accel);
        }
        // Compaction copies count against the BLAS budget and builds come first: a copy that
        // does not fit waits for a later frame and its geometry traces uncompacted meanwhile.
        for (compact_key, compacted_size) in compaction_candidates {
            if builds.len() + compact_copies.len() >= self.max_blas_ops {
                break;
            }
            let m = self.meshes.get(&compact_key).context("compaction source left the registry")?;
            let accel = self.accel(bottom, compacted_size, false)?;
            compact_copies.push((m.accel.handle, accel.handle));
            stats.blas_compacted += 1;
            replacements.push((
                compact_key,
                Mesh {
                    accel: accel.clone(),
                    revision: m.revision,
                    refits: m.refits,
                    last_used: key.frame,
                    compaction_settled: true,
                    vertices: m.vertices,
                    indices: m.indices.clone(),
                    ready: 0,
                    build_scratch: m.build_scratch,
                    update_scratch: m.update_scratch,
                    mutable: m.mutable,
                    opaque: m.opaque,
                    material: m.material,
                    baked: m.baked.clone(),
                    bad_vertices: m.bad_vertices.clone(),
                    attributes: m.attributes.clone(),
                    source_leases: m.source_leases.clone(),
                },
            ));
            // The copy is recorded ahead of the TLAS build, so this frame's instances already
            // reference the compacted BLAS; the source stays referenced by the frame.
            selected.get_mut(&compact_key).context("compacted geometry missing from frame")?.1 = accel.address;
            references.push(accel);
        }
        ensure!(geometry_attrs.len() as u64 * 16 <= self.max_storage_range, "selected RT metadata exceeds storage range");
        let source_leases = geometries.iter().filter_map(|g| self.meshes.get(&g.key))
            .flat_map(|m| m.source_leases.iter().cloned()).collect();
        Ok((
            Bottoms {
                key, command, publication: self.publication.clone(), last: self.last,
                selected, deferred_keys, geometry_attrs, replacements, settled,
                deferred, stats, scratch: None, inputs, references, source_leases,
            },
            BottomCommands { builds, compact_copies, scratch_size },
        ))
    }

    fn record_build(
        &self, command: vk::CommandBuffer, scratch_va: u64,
        ty: vk::AccelerationStructureTypeKHR, infos: &[vk::AccelerationStructureGeometryKHR<'_>],
        ranges: &[vk::AccelerationStructureBuildRangeInfoKHR],
        flags: vk::BuildAccelerationStructureFlagsKHR, dst: vk::AccelerationStructureKHR,
        src: Option<vk::AccelerationStructureKHR>,
    ) {
        unsafe {
            let info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
                .ty(ty)
                .flags(flags)
                .mode(if src.is_some() {
                    vk::BuildAccelerationStructureModeKHR::UPDATE
                } else {
                    vk::BuildAccelerationStructureModeKHR::BUILD
                })
                .src_acceleration_structure(src.unwrap_or_default())
                .dst_acceleration_structure(dst)
                .scratch_data(vk::DeviceOrHostAddressKHR {
                    device_address: scratch_va,
                })
                .geometries(infos);
            self.api
                .cmd_build_acceleration_structures(command, &[info], &[ranges]);
        }
    }

    fn emit_bottoms(&self, command: vk::CommandBuffer, scratch_va: u64, commands: BottomCommands) {
        let BottomCommands { builds, compact_copies, .. } = commands;
        let bottom = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;
        let barrier = |src: vk::PipelineStageFlags2, read: vk::AccessFlags2, dst, access| unsafe {
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(src)
                    .src_access_mask(read)
                    .dst_stage_mask(dst)
                    .dst_access_mask(access)]),
            );
        };
        // Previous queue submissions may have written BLAS now selected as update sources.
        barrier(BUILD, AS_WRITE, BUILD, AS_READ | AS_WRITE);
        // With KHR acceleration structure alone, copies use the AS build stage.
        if !compact_copies.is_empty() {
            barrier(BUILD, AS_WRITE, BUILD, AS_READ | AS_WRITE);
            for (src, dst) in compact_copies {
                unsafe {
                    self.api.cmd_copy_acceleration_structure(
                        command,
                        &vk::CopyAccelerationStructureInfoKHR::default()
                            .src(src)
                            .dst(dst)
                            .mode(vk::CopyAccelerationStructureModeKHR::COMPACT),
                    );
                }
            }
            barrier(BUILD, AS_WRITE, BUILD, AS_READ);
        }
        for BottomBuild { geometries, ranges, flags, dst, src, query } in builds {
            self.record_build(command, scratch_va, bottom, &geometries, &ranges, flags, dst, src);
            // Scratch reuse, and BLAS writes before the TLAS and property query.
            barrier(BUILD, AS_WRITE, BUILD, AS_READ | AS_WRITE);
            if query != vk::QueryPool::null() {
                unsafe {
                    self.device.cmd_reset_query_pool(command, query, 0, 1);
                    self.api.cmd_write_acceleration_structures_properties(
                        command,
                        &[dst],
                        vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR,
                        query,
                        0,
                    );
                }
            }
        }
    }

    fn finish_scene(
        &mut self, bottoms: Bottoms, pending: Option<BottomCommands>,
        upload: &mut UploadQueue, mut copies: Vec<UploadCopy>,
        instances: &[SceneInstance], trace_stages: vk::PipelineStageFlags2,
    ) -> Result<Frame> {
        let Bottoms {
            key, command, selected, deferred_keys, mut geometry_attrs, replacements, settled,
            mut deferred, mut stats, scratch: previous, mut inputs, references, source_leases, ..
        } = bottoms;
        let top = vk::AccelerationStructureTypeKHR::TOP_LEVEL;
        let build_input = AccessScope {
            stages: BUILD,
            access: vk::AccessFlags2::SHADER_READ,
        };
        let attrs = AccessScope {
            stages: trace_stages,
            access: vk::AccessFlags2::SHADER_STORAGE_READ,
        };
        let mut packed = Vec::with_capacity(instances.len().max(1));
        let mut instance_attrs = Vec::with_capacity(instances.len().max(1));
        let mut ids = HashSet::new();
        for i in instances {
            let Some(&(ordinal, address)) = selected.get(&i.geometry) else {
                // Its geometry's first build was deferred: left out of this frame's TLAS.
                ensure!(deferred_keys.contains(&i.geometry), "instance geometry missing from frame");
                deferred.instances += 1;
                continue;
            };
            ensure!(ids.insert(i.id), "duplicate custom instance id");
            packed.push(instance_bytes(i, address)?);
            instance_attrs.push([i.id, i.material, ordinal, i.flags.as_raw()]);
        }
        let n = packed.len() as u32;
        if packed.is_empty() {
            packed.push([0; 16]);
            instance_attrs.push([0; 4]);
        }
        if geometry_attrs.is_empty() {
            geometry_attrs.push([0; 4]);
        }
        let (instances_buffer, instance_va) =
            self.stage(upload, &mut copies, pending.is_none(), bytes(&packed), INPUT, 16, build_input)?;
        inputs.push(instances_buffer);
        let (instance_attributes, _) = self.stage(
            upload,
            &mut copies,
            pending.is_none(),
            bytes(&instance_attrs),
            STORAGE,
            1,
            attrs,
        )?;
        let (geometry_attributes, _) = self.stage(
            upload,
            &mut copies,
            pending.is_none(),
            bytes(&geometry_attrs),
            STORAGE,
            1,
            attrs,
        )?;
        let geo = vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR {
                instances: vk::AccelerationStructureGeometryInstancesDataKHR::default().data(
                    vk::DeviceOrHostAddressConstKHR {
                        device_address: instance_va,
                    },
                ),
            });
        // Rebuilt every frame (the instance set changes every frame), so build time wins.
        let flags = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_BUILD;
        let size = self.sizes(top, flags, &[geo], &[n]);
        let tlas_storage = self.tlas_storage(size.acceleration_structure_size)?;
        let tlas = self.accel_on(tlas_storage, top, size.acceleration_structure_size, false)?;
        stats.instances = n;
        stats.tlas_bytes = size.acceleration_structure_size;
        let alignment = u64::from(self.caps.min_scratch_offset_alignment);
        let required = pending.as_ref().map_or(0, |batch| batch.scratch_size)
            .max(size.build_scratch_size).max(1)
            .checked_add(alignment - 1).context("RT scratch size overflow")?;
        let scratch = match previous {
            None => self.scratch(required)?,
            Some(old) if old.bytes >= required => old,
            Some(old) => {
                // Both allocations stay leased until the recording retires.
                // Grow this frame's pool slot rather than taking a second slot.
                ensure!(required <= self.max_scratch_bytes, "RT scratch request too large");
                let grown = self.buffer(required, STORAGE)?;
                if let Some(slot) = self.scratch_pool.iter_mut().find(|b| Arc::ptr_eq(b, &old)) {
                    *slot = grown.clone();
                }
                inputs.push(old);
                grown
            }
        };
        let scratch_va = aligned(scratch.address, alignment)?;
        if !copies.is_empty() {
            unsafe { upload.submit_bounded(&mut copies)?; }
        }
        let barrier = |src: vk::PipelineStageFlags2, read: vk::AccessFlags2, dst, access| unsafe {
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(src)
                    .src_access_mask(read)
                    .dst_stage_mask(dst)
                    .dst_access_mask(access)]),
            );
        };
        if let Some(commands) = pending {
            self.emit_bottoms(command, scratch_va, commands);
        } else {
            // Complete visibility of prior BLAS writes and scratch reuse.
            barrier(BUILD, AS_WRITE, BUILD, AS_READ | AS_WRITE);
        }
        self.record_build(
            command, scratch_va,
            top,
            &[geo],
            &[vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(n)],
            flags,
            tlas.handle,
            None,
        );
        barrier(BUILD, AS_WRITE, trace_stages, AS_READ);
        // Idle eviction clock: every geometry this frame referenced.
        for used in selected.keys() {
            if let Some(mesh) = self.meshes.get_mut(used) {
                mesh.last_used = key.frame;
            }
        }
        Ok(Frame {
            key,
            publication: self.publication.clone(),
            resources: Arc::new(FrameResources {
                key,
                _scratch: scratch,
                tlas,
                instance_attributes,
                geometry_attributes,
                _inputs: inputs,
                _blases: references,
                _source_leases: source_leases,
            }),
            replacements,
            settled,
            deferred,
            stats,
        })
    }

    /// # Safety
    /// The caller has successfully submitted the frame and associated trace
    /// consumers on the same queue and signals `last_use` after their last use.
    /// Signal values are strictly increasing. This must not be used for a failed
    /// submission; discard that command buffer and frame rather than publishing.
    ///
    /// With `Completion::External`, `last_use` is the owner's serial for that submission and
    /// the owner already holds the frame's [`Frame::lease`]; the registry keeps nothing.
    pub unsafe fn commit(&mut self, mut frame: Frame, last_use: u64) {
        assert!(last_use > self.last, "nonmonotonic RT timeline submission");
        self.last = last_use;
        if !Arc::ptr_eq(&self.publication, &frame.publication) {
            // Withdrawal since record: no stale cache entry may reappear. GPU resources
            // still live in frame resources until their native completion lease retires.
            frame.settled.clear();
            frame.replacements.clear();
        }
        for key in frame.settled.drain(..) {
            if let Some(mesh) = self.meshes.get_mut(&key) {
                mesh.compaction_settled = true;
            }
        }
        self.meshes
            .extend(frame.replacements.drain(..).map(|(key, mut mesh)| {
                mesh.ready = last_use;
                (key, mesh)
            }));
        if matches!(self.completion, Completion::Timeline(_)) {
            self.in_flight.push_back((last_use, frame.resources));
        }
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        if let (false, Completion::Timeline(timeline)) = (self.in_flight.is_empty(), self.completion) {
            let semaphores = [timeline];
            let values = [self.last];
            // Device loss also ends device execution; all handles are still destroyable.
            let _ = unsafe {
                self.device.wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&semaphores)
                        .values(&values),
                    u64::MAX,
                )
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_metadata_rebases_old_source_pairs_and_counts() {
        let original = vec![[11, 3, 5, 1], [3, 2, 0, 0], [4, 1, 1, 0],
            [7, 42, 9, 88], [6, 13, 0, 0]];
        let mut destination = vec![[77, 2, 9, 0], [0; 4], [0; 4]];
        append_attributes(&mut destination, 0, &original).unwrap();
        assert_eq!(destination[0], [11, 3, 5, 3]);
        assert_eq!(destination[3], [5, 2, 0, 0]);
        assert_eq!(destination[4], [6, 1, 1, 0]);
        assert_eq!(destination[5..], original[3..]);
        assert_eq!(relative_attributes(&destination, 0, 3), original);
    }

    #[test]
    fn compaction_needs_size_and_saving() {
        // Below 64 KiB: never (unit geometry, billboards).
        assert!(!compaction_pays(COMPACT_MIN_BYTES - 1, 1));
        // At least 1/8 of the storage must come back.
        let storage = 1 << 20;
        assert!(compaction_pays(storage, storage - storage / 8));
        assert!(!compaction_pays(storage, storage - storage / 8 + 1));
        assert!(!compaction_pays(storage, storage));
        // A zero answer is not a size.
        assert!(!compaction_pays(storage, 0));
    }

    #[test]
    fn tlas_storage_grows_by_powers_of_two() {
        assert_eq!(tlas_capacity(0), Some(1));
        assert_eq!(tlas_capacity(4096), Some(4096));
        assert_eq!(tlas_capacity(4097), Some(8192));
        assert_eq!(tlas_capacity(u64::MAX), None);
    }

    #[test]
    fn build_flags_follow_the_update_model() {
        use vk::BuildAccelerationStructureFlagsKHR as F;
        assert_eq!(policy(Mutability::Static), F::PREFER_FAST_TRACE | F::ALLOW_COMPACTION);
        assert_eq!(policy(Mutability::Deformed), F::PREFER_FAST_BUILD | F::ALLOW_UPDATE);
    }

    fn instance(rows: [[f32; 4]; 3], id: u32, flags: vk::GeometryInstanceFlagsKHR) -> SceneInstance {
        SceneInstance { geometry: GeometryKey { object: 1, generation: 1 }, rows, id, mask: 0x5A, flags, material: 0 }
    }

    #[test]
    fn instance_record_packs_as_vk_acceleration_structure_instance() {
        use vk::GeometryInstanceFlagsKHR as F;
        let rows = [[1., 0., 0., 10.], [0., 2., 0., 20.], [0., 0., 3., 30.]];
        let words = instance_bytes(&instance(rows, 0x00AB_CDEF, F::TRIANGLE_FACING_CULL_DISABLE), 0x1122_3344_5566_7788).unwrap();
        // 64 bytes: 3x4 row-major transform, custom index (24) | mask (8), SBT offset (24, zero
        // with ray query) | flags (8), BLAS device address.
        assert_eq!(std::mem::size_of_val(&words), std::mem::size_of::<vk::AccelerationStructureInstanceKHR>());
        assert_eq!(f32::from_bits(words[3]), 10.);
        assert_eq!(f32::from_bits(words[5]), 2.);
        assert_eq!(f32::from_bits(words[11]), 30.);
        assert_eq!(words[12], 0x5AAB_CDEF);
        assert_eq!(words[13], F::TRIANGLE_FACING_CULL_DISABLE.as_raw() << 24);
        assert_eq!((words[14], words[15]), (0x5566_7788, 0x1122_3344));
    }

    #[test]
    fn invalid_instances_are_refused() {
        use vk::GeometryInstanceFlagsKHR as F;
        let identity = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
        assert!(instance_bytes(&instance(identity, 0, F::empty()), 8).is_ok());
        assert!(instance_bytes(&instance(identity, 1 << 24, F::empty()), 8).is_err(), "25-bit id");
        assert!(instance_bytes(&instance(identity, 0, F::FORCE_OPAQUE | F::FORCE_NO_OPAQUE), 8).is_err());
        let singular = [[1., 0., 0., 0.], [2., 0., 0., 0.], [0., 0., 1., 0.]];
        assert!(instance_bytes(&instance(singular, 0, F::empty()), 8).is_err(), "zero determinant");
        let nan = [[f32::NAN, 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
        assert!(instance_bytes(&instance(nan, 0, F::empty()), 8).is_err());
    }
}
