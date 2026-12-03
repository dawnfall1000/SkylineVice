//! Native RT scene recorder. No guest descriptors or PS5 node addresses cross
//! this interface. The renderer must use a single externally serialized queue
//! for staging, builds and tracing, and a single renderer last-use timeline.
#![allow(dead_code)] // Not wired to retail until the engine producer ABI is proven.

use crate::stream_upload::{AccessScope, BufferTarget, UploadCopy, UploadQueue};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, khr, vk};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct GeometryKey {
    pub(crate) object: u64,
    pub(crate) generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mutability {
    Static,
    Deformed,
}

/// Canonical engine positions, with triangle indices already remapped to this
/// range. Adapter must decode the source format/stride and resolve deformation
/// before passing a CPU mesh. This is not a retail record layout.
pub(crate) struct Geometry<'a> {
    pub(crate) key: GeometryKey,
    pub(crate) revision: u64,
    pub(crate) positions: &'a [[f32; 3]],
    pub(crate) triangles: &'a [[u32; 3]],
    pub(crate) mutability: Mutability,
    /// Default for runtime geometry. Baked geometry uses its per-triangle flags.
    pub(crate) opaque: bool,
    pub(crate) material: u32,
    pub(crate) baked: Option<BakedTriangleAttributes<'a>>,
}

/// One converted blob is one BLAS. The converter supplies triangle order and
/// provenance directly; Vulkan may group it by opacity but never reads nodes.
#[derive(Clone, Copy)]
pub(crate) struct BakedTriangleAttributes<'a> {
    pub(crate) opaque: &'a [bool],
    pub(crate) source_primitives: &'a [u32],
    pub(crate) source_geometries: &'a [u32],
}

pub(crate) struct SceneInstance {
    pub(crate) geometry: GeometryKey,
    pub(crate) rows: [[f32; 4]; 3],
    /// Value returned by the shader's InstanceCustomIndex builtin.
    pub(crate) id: u32,
    pub(crate) mask: u8,
    pub(crate) flags: vk::GeometryInstanceFlagsKHR,
    pub(crate) material: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct TraceScene<'a> {
    pub(crate) tlas: vk::AccelerationStructureKHR,
    /// uvec4 per Vulkan InstanceId: custom id, material, geometry table ordinal, flags.
    pub(crate) instances: vk::DescriptorBufferInfo,
    /// uvec4 per BLAS ordinal: material, primitive count, vertex count, segment base.
    /// A segment (`segment base + GeometryIndex`) is [remap base, count, opaque, 0].
    /// `remap base == u32::MAX` means source geometry 0 and identity primitive ID.
    /// Otherwise read `geometries[remap base + PrimitiveId/2]` at lanes
    /// `(PrimitiveId%2)*2 .. +2` for [source geometry, source primitive].
    pub(crate) geometries: vk::DescriptorBufferInfo,
    _scope: std::marker::PhantomData<&'a Frame>,
}

struct Buffer {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    bytes: u64,
    address: u64,
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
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
}

/// Keep this token alive from recording through the last trace consuming its
/// descriptor handles. On abort, reset/discard the command buffer first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SceneKey {
    pub(crate) owner: GeometryKey,
    pub(crate) frame: u64,
}

pub(crate) struct Frame {
    key: SceneKey,
    _scratch: Arc<Buffer>,
    tlas: Arc<Accel>,
    instance_attributes: Arc<Buffer>,
    geometry_attributes: Arc<Buffer>,
    _inputs: Vec<Arc<Buffer>>,
    _blases: Vec<Arc<Accel>>,
    replacements: Vec<(GeometryKey, Mesh)>,
}
impl Frame {
    pub(crate) fn trace(&self) -> TraceScene<'_> {
        let descriptor = |buffer: &Buffer| {
            vk::DescriptorBufferInfo::default()
                .buffer(buffer.handle)
                .range(buffer.bytes)
        };
        TraceScene {
            tlas: self.tlas.handle,
            instances: descriptor(&self.instance_attributes),
            geometries: descriptor(&self.geometry_attributes),
            _scope: std::marker::PhantomData,
        }
    }
}

pub(crate) struct Registry {
    device: Device,
    api: khr::acceleration_structure::Device,
    memory: vk::PhysicalDeviceMemoryProperties,
    properties: vk::PhysicalDeviceAccelerationStructurePropertiesKHR<'static>,
    max_storage_range: u64,
    max_buffer_size: u64,
    meshes: HashMap<GeometryKey, Mesh>,
    timeline: vk::Semaphore,
    last: u64,
    in_flight: VecDeque<(u64, Frame)>,
    max_frames: usize,
    max_blas_ops: usize,
    max_scratch_bytes: u64,
    scratch_pool: Vec<Arc<Buffer>>,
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
    /// # Safety
    /// Device has enabled KHR acceleration structures, BDA, timeline and
    /// synchronization2. `timeline` is live and signaled only by the ordered
    /// scene/trace queue. Keep the device and semaphore until registry drop.
    pub(crate) unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        timeline: vk::Semaphore,
        max_frames: usize,
    ) -> Result<Self> {
        let mut properties = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut maintenance = vk::PhysicalDeviceMaintenance4Properties::default();
        let mut physical_properties = vk::PhysicalDeviceProperties2::default()
            .push_next(&mut properties)
            .push_next(&mut maintenance);
        unsafe {
            instance.get_physical_device_properties2(physical, &mut physical_properties);
        }
        let max_storage_range = u64::from(
            physical_properties
                .properties
                .limits
                .max_storage_buffer_range,
        );
        let format = unsafe {
            instance.get_physical_device_format_properties(physical, vk::Format::R32G32B32_SFLOAT)
        };
        ensure!(
            format
                .buffer_features
                .contains(vk::FormatFeatureFlags::ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR),
            "RT float3 build input format unsupported"
        );
        ensure!(
            max_frames != 0
                && properties.max_geometry_count != 0
                && properties.max_instance_count != 0
                && properties
                    .min_acceleration_structure_scratch_offset_alignment
                    .is_power_of_two(),
            "invalid RT limits"
        );
        properties.p_next = std::ptr::null_mut();
        let last = unsafe { device.get_semaphore_counter_value(timeline)? };
        Ok(Self {
            device: device.clone(),
            api: khr::acceleration_structure::Device::new(instance, device),
            memory: unsafe { instance.get_physical_device_memory_properties(physical) },
            properties,
            max_storage_range,
            max_buffer_size: maintenance.max_buffer_size,
            meshes: HashMap::new(),
            timeline,
            last,
            in_flight: VecDeque::new(),
            max_frames,
            max_blas_ops: 64,
            max_scratch_bytes: 64 << 20,
            scratch_pool: Vec::new(),
        })
    }

    pub(crate) fn set_work_budget(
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
            let r = self.device.get_buffer_memory_requirements(handle);
            let allocation = (|| {
                let ty = (0..self.memory.memory_type_count)
                    .find(|&i| {
                        r.memory_type_bits & (1 << i) != 0
                            && self.memory.memory_types[i as usize]
                                .property_flags
                                .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                    })
                    .context("no device-local RT memory type")?;
                let mut flags = vk::MemoryAllocateFlagsInfo::default()
                    .flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
                Ok::<_, anyhow::Error>(
                    self.device.allocate_memory(
                        &vk::MemoryAllocateInfo::default()
                            .allocation_size(r.size)
                            .memory_type_index(ty)
                            .push_next(&mut flags),
                        None,
                    )?,
                )
            })();
            let memory = match allocation {
                Ok(m) => m,
                Err(e) => {
                    self.device.destroy_buffer(handle, None);
                    return Err(e);
                }
            };
            let mut buffer = Buffer {
                device: self.device.clone(),
                handle,
                memory,
                bytes: size,
                address: 0,
            };
            self.device.bind_buffer_memory(handle, memory, 0)?;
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
        upload: &UploadQueue,
        copies: &mut Vec<UploadCopy>,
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
        copies.push(UploadCopy::Buffer(
            upload.arena().reserve(input.len(), 4)?.fill(input)?,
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

    pub(crate) fn collect(&mut self) -> Result<()> {
        self.collect_completed().map(|_| ())
    }

    fn collect_completed(&mut self) -> Result<u64> {
        let done = unsafe { self.device.get_semaphore_counter_value(self.timeline)? };
        while self.in_flight.front().is_some_and(|(v, _)| *v <= done) {
            self.in_flight.pop_front();
        }
        Ok(done)
    }

    /// Native storage and build requirements, not emulated RDNA header fields.
    pub(crate) fn geometry_size(&self, key: GeometryKey) -> Option<(u64, u64, u64)> {
        self.meshes
            .get(&key)
            .map(|m| (m.accel.storage.bytes, m.build_scratch, m.update_scratch))
    }

    pub(crate) fn evict(&mut self, key: GeometryKey) {
        self.meshes.remove(&key);
    }

    /// # Safety
    /// Caller serializes the graphics/compute-capable queue and command buffer,
    /// uses the SAME queue/device as `upload`, and records no further frame from
    /// this registry until this frame is submitted+committed or discarded.
    /// Consumer stages must be enabled ray-query or trace shader stages.
    pub(crate) unsafe fn record(
        &mut self,
        key: SceneKey,
        command: vk::CommandBuffer,
        upload: &mut UploadQueue,
        geometries: &[Geometry<'_>],
        instances: &[SceneInstance],
        trace_stages: vk::PipelineStageFlags2,
    ) -> Result<Frame> {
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
            !trace_stages.is_empty()
                && (instances.len() as u64) <= self.properties.max_instance_count
                && u32::try_from(instances.len()).is_ok(),
            "invalid RT frame limits"
        );
        ensure!(
            geometries.len() as u64 <= u64::from(u32::MAX)
                && (geometries.len().max(1) as u64) * 16 <= self.max_storage_range
                && (instances.len().max(1) as u64) * 16 <= self.max_storage_range,
            "RT attributes exceed storage range"
        );
        let bottom = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;
        let top = vk::AccelerationStructureTypeKHR::TOP_LEVEL;
        let build_input = AccessScope {
            stages: BUILD,
            access: vk::AccessFlags2::SHADER_READ,
        };
        let attrs = AccessScope {
            stages: trace_stages,
            access: vk::AccessFlags2::SHADER_STORAGE_READ,
        };
        let mut copies = Vec::new();
        let mut replacements = Vec::new();
        let mut inputs = Vec::new();
        let mut references = Vec::new();
        let mut builds = Vec::new();
        let mut compact_copies = Vec::new();
        let mut scratch_size = 0;
        let mut selected = HashMap::new();
        let mut geometry_attrs = vec![[0; 4]; geometries.len()];
        for (ordinal, g) in geometries.iter().enumerate() {
            let vertices = u32::try_from(g.positions.len())?;
            let count = u32::try_from(g.triangles.len())?;
            ensure!(
                vertices != 0
                    && count != 0
                    && u64::from(count) <= self.properties.max_primitive_count,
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
                    (present as u64) <= self.properties.max_geometry_count,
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
                let size_ready = if m.accel.query == vk::QueryPool::null() || m.ready > done {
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
                if size_ready && compacted[0] > 0 && compacted[0] < m.accel.storage.bytes {
                    ensure!(
                        builds.len() + compact_copies.len() < self.max_blas_ops,
                        "RT BLAS work budget occupied"
                    );
                    let accel = self.accel(bottom, compacted[0], false)?;
                    compact_copies.push((m.accel.handle, accel.handle));
                    references.push(m.accel.clone());
                    replacements.push((
                        g.key,
                        Mesh {
                            accel: accel.clone(),
                            revision: m.revision,
                            vertices,
                            indices: m.indices.clone(),
                            ready: 0,
                            build_scratch: m.build_scratch,
                            update_scratch: m.update_scratch,
                            mutable: m.mutable,
                            opaque: m.opaque,
                            material: m.material,
                            baked: m.baked.clone(),
                            bad_vertices: m.bad_vertices.clone(),
                        },
                    ));
                    accel
                } else {
                    m.accel.clone()
                }
            } else {
                ensure!(
                    old.is_none_or(|m| m.revision < g.revision),
                    "stale geometry revision"
                );
                ensure!(
                    builds.len() + compact_copies.len() < self.max_blas_ops,
                    "RT BLAS work budget occupied"
                );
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
                    &mut copies,
                    bytes(&positions),
                    INPUT,
                    4,
                    build_input,
                )?;
                let (i, ia) = self.stage(
                    upload,
                    &mut copies,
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
                let update = old.filter(|m| {
                    m.mutable == Mutability::Deformed
                        && g.mutability == Mutability::Deformed
                        && m.opaque == g.opaque
                        && m.vertices == vertices
                        && m.indices.as_ref() == g.triangles
                        && m.bad_vertices == bad_vertices
                });
                let accel = self.accel(
                    bottom,
                    size.acceleration_structure_size,
                    g.mutability == Mutability::Static,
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
                builds.push((geo, ranges, flags, accel.handle, source, accel.query));
                replacements.push((
                    g.key,
                    Mesh {
                        accel: accel.clone(),
                        revision: g.revision,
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
        let mut packed = Vec::with_capacity(instances.len().max(1));
        let mut instance_attrs = Vec::with_capacity(instances.len().max(1));
        let mut ids = HashSet::new();
        for i in instances {
            let &(ordinal, address) = selected
                .get(&i.geometry)
                .context("instance geometry missing from frame")?;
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
            self.stage(upload, &mut copies, bytes(&packed), INPUT, 16, build_input)?;
        inputs.push(instances_buffer);
        let (instance_attributes, _) = self.stage(
            upload,
            &mut copies,
            bytes(&instance_attrs),
            STORAGE,
            1,
            attrs,
        )?;
        let (geometry_attributes, _) = self.stage(
            upload,
            &mut copies,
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
        let flags = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;
        let size = self.sizes(top, flags, &[geo], &[n]);
        let tlas = self.accel(top, size.acceleration_structure_size, false)?;
        let alignment = u64::from(
            self.properties
                .min_acceleration_structure_scratch_offset_alignment,
        );
        let scratch = self.scratch(
            scratch_size
                .max(size.build_scratch_size)
                .max(1)
                .checked_add(alignment - 1)
                .context("RT scratch size overflow")?,
        )?;
        let scratch_va = aligned(scratch.address, alignment)?;
        // All fallible allocation/validation precedes submission and recording.
        unsafe {
            upload.submit(&mut copies)?;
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
        // Previous queue submissions may have written BLAS now selected as update sources.
        barrier(BUILD, AS_WRITE, BUILD, AS_READ | AS_WRITE);
        let record_one = |ty,
                          infos: &[vk::AccelerationStructureGeometryKHR<'_>],
                          ranges: &[vk::AccelerationStructureBuildRangeInfoKHR],
                          flags,
                          dst,
                          src: Option<_>| unsafe {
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
        };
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
        for (g, n, f, d, s, q) in builds {
            record_one(bottom, &g, &n, f, d, s);
            // Scratch reuse, and BLAS writes before the TLAS and property query.
            barrier(BUILD, AS_WRITE, BUILD, AS_READ | AS_WRITE);
            if q != vk::QueryPool::null() {
                unsafe {
                    self.device.cmd_reset_query_pool(command, q, 0, 1);
                    self.api.cmd_write_acceleration_structures_properties(
                        command,
                        &[d],
                        vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR,
                        q,
                        0,
                    );
                }
            }
        }
        record_one(
            top,
            &[geo],
            &[vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(n)],
            flags,
            tlas.handle,
            None,
        );
        barrier(BUILD, AS_WRITE, trace_stages, AS_READ);
        Ok(Frame {
            key,
            _scratch: scratch,
            tlas,
            instance_attributes,
            geometry_attributes,
            _inputs: inputs,
            _blases: references,
            replacements,
        })
    }

    /// # Safety
    /// The caller has successfully submitted the frame and associated trace
    /// consumers on the same queue and signals `last_use` after their last use.
    /// Signal values are strictly increasing. This must not be used for a failed
    /// submission; discard that command buffer and frame rather than publishing.
    pub(crate) unsafe fn commit(&mut self, mut frame: Frame, last_use: u64) {
        assert!(last_use > self.last, "nonmonotonic RT timeline submission");
        self.last = last_use;
        self.meshes
            .extend(frame.replacements.drain(..).map(|(key, mut mesh)| {
                mesh.ready = last_use;
                (key, mesh)
            }));
        self.in_flight.push_back((last_use, frame));
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        if !self.in_flight.is_empty() {
            let semaphores = [self.timeline];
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
