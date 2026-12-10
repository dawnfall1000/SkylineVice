//! `RT-DBG`: the opt-in diagnostic trace over the frame's real TLAS
//! (docs/engine/vulkan-rt/design.md section 5, step b2). A validation tool, not an engine pass.
//!
//! One primary ray per pixel of a 480x272 grid:
//! 1. `rt_debug_rays.comp` writes the rays (48-byte `Ray` layout) from a [`Camera`];
//! 2. the ray-query kernel of the engine consumers, [`bvh8::Pipeline`] with local size `8x8x1`,
//!    traces them against the TLAS bound through `startup_rt_bind` (closest surface, both
//!    faces, non-opaque candidates confirmed, cull mask `0xFF`);
//! 3. [`SourceRemap`] (`rt_source_remap.comp`) maps every raw hit through the scene's instance and
//!    geometry tables to `[custom, material, source geometry, source primitive, opacity]`;
//! 4. the hit records land in a host-visible buffer. After the recording has executed the owner
//!    reads them ([`DebugTrace::read_hits`], and the remapped [`DebugTrace::read_source_hits`])
//!    and [`shade`] turns them into a picture on the CPU: one colour per
//!    `InstanceCustomIndex`, darker with distance, miss as a dark background.
//!
//! It reads only what a real consumer reads (the TLAS and the kernel), so a picture with hits
//! proves binding, synchronization and lifetime end to end.
//!
//! [`debug_stage`]: until the engine's instance walk is decoded (design prerequisite B1) the
//! TLAS has no engine instances. With the debug trace armed the owner then places one instance
//! of every producer geometry on a row (each scaled to unit size) and looks at the row. The
//! triangles are the producers'; the placement is synthetic and labelled as such in the log.
//!
//! One capture is in flight at a time: the ray and hit buffers and both descriptor sets are
//! reused only after the owner has resolved the previous capture's recording.

use crate::startup_rt_bind::{TraceSetBudget, TraceSets};
use crate::startup_rt_bvh8 as bvh8;
use crate::startup_rt_source_remap::{self as remap, SourceHit, SourceRemap};
use crate::startup_rt_scene::{GeometryKey, TraceScene};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_vkcore::vk_device::RayTracingCaps;

const RAYGEN_SPIRV: &[u8] = include_bytes!("../shaders/rt/rt_debug_rays.spv");

pub const WIDTH: u32 = 480;
pub const HEIGHT: u32 = 272;
/// Workgroup of the trace kernel and of the ray generation stage.
pub const LOCAL: [u32; 3] = [8, 8, 1];
pub const GROUPS: [u32; 3] = [WIDTH / LOCAL[0], HEIGHT / LOCAL[1], 1];
pub const SLOTS: usize = (WIDTH * HEIGHT) as usize;
const PUSH_BYTES: usize = 96;

const _: () = {
    assert!(WIDTH % LOCAL[0] == 0 && HEIGHT % LOCAL[1] == 0);
};

/// A pinhole camera in the TLAS's world frame. `right` and `up` are the half extents of the
/// image plane at distance 1 along `forward`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub origin: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub tmin: f32,
    pub tmax: f32,
    pub mask: u8,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn normalize(a: [f32; 3]) -> Option<[f32; 3]> {
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    (length.is_finite() && length > 1e-12).then(|| scale(a, 1.0 / length))
}

impl Camera {
    /// Looks from `eye` at `target` with +Z up (the engine's world up) and a vertical field of
    /// view of `2 * atan(tan_half_fov)` on the debug grid's aspect.
    pub fn look_at(eye: [f32; 3], target: [f32; 3], tan_half_fov: f32, tmax: f32) -> Result<Self> {
        let forward = normalize(sub(target, eye)).context("debug camera eye and target coincide")?;
        let right = normalize(cross(forward, [0.0, 0.0, 1.0])).context("debug camera looks along the up axis")?;
        let up = cross(right, forward);
        ensure!(tan_half_fov.is_finite() && tan_half_fov > 0.0 && tmax.is_finite() && tmax > 0.0, "invalid debug camera lens");
        let aspect = WIDTH as f32 / HEIGHT as f32;
        Ok(Self {
            origin: eye,
            forward,
            right: scale(right, tan_half_fov * aspect),
            up: scale(up, tan_half_fov),
            tmin: 0.0,
            tmax,
            mask: 0xFF,
        })
    }

    /// The push-constant block of `rt_debug_rays.comp`.
    pub fn push_bytes(&self) -> [u8; PUSH_BYTES] {
        let floats = [
            [self.origin[0], self.origin[1], self.origin[2], self.tmin],
            [self.forward[0], self.forward[1], self.forward[2], self.tmax],
            [self.right[0], self.right[1], self.right[2], 0.0],
            [self.up[0], self.up[1], self.up[2], 0.0],
        ];
        let words = [[WIDTH, HEIGHT, WIDTH, HEIGHT], [u32::from(self.mask), 0, 0, 0]];
        let mut bytes = [0u8; PUSH_BYTES];
        let mut at = 0;
        for value in floats.iter().flatten() {
            bytes[at..at + 4].copy_from_slice(&value.to_ne_bytes());
            at += 4;
        }
        for value in words.iter().flatten() {
            bytes[at..at + 4].copy_from_slice(&value.to_ne_bytes());
            at += 4;
        }
        bytes
    }
}

/// Bounding box of the finite positions, `None` when there is none.
pub fn bounds(positions: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
    let mut finite = positions.iter().filter(|p| p.iter().all(|v| v.is_finite()));
    let first = *finite.next()?;
    Some(finite.fold((first, first), |(mut low, mut high), p| {
        for axis in 0..3 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
        (low, high)
    }))
}

/// One synthetic placement of the debug stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageItem {
    pub geometry: GeometryKey,
    /// Object-to-world rows (`VkTransformMatrixKHR`).
    pub rows: [[f32; 4]; 3],
}

const STAGE_SPACING: f32 = 1.5;
/// `tan(20 deg)`: a 40 degree vertical field of view.
const STAGE_TAN_HALF_FOV: f32 = 0.363_970_23;

/// The debug stage: every geometry scaled to unit size and centred on a row along +X, and a
/// camera that sees the whole row from an oblique direction (so a flat geometry in any axis
/// plane is visible). A geometry without a finite, non-degenerate box is left out.
pub fn debug_stage(geometries: &[(GeometryKey, [f32; 3], [f32; 3])]) -> Result<(Vec<StageItem>, Camera)> {
    let usable: Vec<_> = geometries
        .iter()
        .filter_map(|(key, low, high)| {
            let extent = sub(*high, *low);
            let size = extent[0].max(extent[1]).max(extent[2]);
            (size.is_finite() && size > 1e-9).then(|| (*key, scale([low[0] + high[0], low[1] + high[1], low[2] + high[2]], 0.5), 1.0 / size))
        })
        .collect();
    let count = usable.len();
    let half_row = (count.saturating_sub(1)) as f32 * STAGE_SPACING * 0.5;
    let items = usable
        .iter()
        .enumerate()
        .map(|(slot, (key, centre, s))| {
            let x = slot as f32 * STAGE_SPACING - half_row;
            StageItem {
                geometry: *key,
                rows: [
                    [*s, 0.0, 0.0, x - s * centre[0]],
                    [0.0, *s, 0.0, -s * centre[1]],
                    [0.0, 0.0, *s, -s * centre[2]],
                ],
            }
        })
        .collect();
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let distance = ((half_row + 1.1) / (STAGE_TAN_HALF_FOV * aspect)).max(1.6 / STAGE_TAN_HALF_FOV) + 1.0;
    let direction = normalize([0.45, 1.0, -0.55]).context("debug stage view direction")?;
    let eye = scale(direction, -distance);
    let camera = Camera::look_at(eye, [0.0; 3], STAGE_TAN_HALF_FOV, distance * 4.0)?;
    Ok((items, camera))
}

/// Counts of one captured picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HitStats {
    pub rays: u32,
    pub hits: u32,
    pub misses: u32,
    /// Slots the kernel reported as invalid or inactive (none is expected).
    pub other: u32,
    /// Pixels per `InstanceCustomIndex`.
    pub instances: BTreeMap<u32, u32>,
    pub t_min: f32,
    pub t_max: f32,
}

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Tightly packed 8-bit RGB, row major, top row first.
    pub rgb: Vec<u8>,
    pub stats: HitStats,
}

fn instance_colour(id: u32) -> [f32; 3] {
    // A fixed, well separated palette for the first instances, a hash beyond it.
    const PALETTE: [[f32; 3]; 8] = [
        [0.90, 0.30, 0.25],
        [0.25, 0.75, 0.35],
        [0.30, 0.50, 0.95],
        [0.95, 0.80, 0.25],
        [0.80, 0.35, 0.85],
        [0.25, 0.80, 0.85],
        [0.95, 0.55, 0.20],
        [0.65, 0.65, 0.70],
    ];
    if (id as usize) < PALETTE.len() {
        return PALETTE[id as usize];
    }
    let hash = id.wrapping_mul(0x9E37_79B9) ^ (id >> 15);
    let channel = |shift: u32| 0.35 + 0.6 * ((hash >> shift) & 0xFF) as f32 / 255.0;
    [channel(0), channel(8), channel(16)]
}

/// Hit records (row major over the padded grid, here the grid itself) to a picture: instance
/// colour, darker with distance and on back faces, a small step per triangle; miss is the
/// background; an invalid or inactive slot is magenta.
pub fn shade(hits: &[bvh8::Hit]) -> Result<Picture> {
    ensure!(hits.len() == SLOTS, "debug trace hit count {} is not the grid ({SLOTS})", hits.len());
    let surface = |hit: &bvh8::Hit| matches!(hit.status, bvh8::Hit::FRONT_FACE | bvh8::Hit::BACK_FACE) && hit.t.is_finite();
    let mut stats = HitStats { rays: SLOTS as u32, t_min: f32::INFINITY, t_max: f32::NEG_INFINITY, ..HitStats::default() };
    for hit in hits {
        if surface(hit) {
            stats.hits += 1;
            *stats.instances.entry(hit.ids[1]).or_default() += 1;
            stats.t_min = stats.t_min.min(hit.t);
            stats.t_max = stats.t_max.max(hit.t);
        } else if hit.status == bvh8::Hit::MISS {
            stats.misses += 1;
        } else {
            stats.other += 1;
        }
    }
    if stats.hits == 0 {
        stats.t_min = 0.0;
        stats.t_max = 0.0;
    }
    let span = (stats.t_max - stats.t_min).max(1e-6);
    let mut rgb = Vec::with_capacity(SLOTS * 3);
    for (slot, hit) in hits.iter().enumerate() {
        let colour = if surface(hit) {
            let near = 1.0 - (hit.t - stats.t_min) / span;
            let mut light = 0.35 + 0.65 * near;
            if hit.status == bvh8::Hit::BACK_FACE {
                light *= 0.6;
            }
            if hit.ids[3] & 1 == 1 {
                light *= 0.88;
            }
            instance_colour(hit.ids[1]).map(|c| c * light)
        } else if hit.status == bvh8::Hit::MISS {
            let row = (slot as u32 / WIDTH) as f32 / HEIGHT as f32;
            [0.05 + 0.03 * row, 0.06 + 0.03 * row, 0.10 + 0.04 * row]
        } else {
            [1.0, 0.0, 1.0]
        };
        rgb.extend(colour.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
    }
    Ok(Picture { width: WIDTH, height: HEIGHT, rgb, stats })
}

/// The GPU side of `RT-DBG`.
pub struct DebugTrace {
    device: Device,
    sets: TraceSets,
    kernel: bvh8::Pipeline,
    remap: SourceRemap,
    ray_layout: vk::DescriptorSetLayout,
    ray_pipeline_layout: vk::PipelineLayout,
    ray_pipeline: vk::Pipeline,
    rays: OwnedBuffer,
    hits: OwnedBuffer,
    sources: OwnedBuffer,
}

impl DebugTrace {
    /// # Safety
    /// `device` is the logical device of `physical` (an `instance` device) with ray tracing
    /// negotiated as `caps`. The returned owner is dropped before the device, with no pending
    /// command buffer using it.
    pub unsafe fn new(instance: &Instance, physical: vk::PhysicalDevice, device: &Device, caps: RayTracingCaps) -> Result<Self> {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        ensure!(PUSH_BYTES as u32 <= limits.max_push_constants_size, "debug trace push constants exceed the device limit");
        let kernel = unsafe { bvh8::Pipeline::new(device, caps, limits, LOCAL) }.context("create the debug trace kernel")?;
        let sets = unsafe {
            TraceSets::new(device, caps, TraceSetBudget { sets: 3, acceleration_structures: 1, storage_buffers: 3 + remap::STORAGE_BUFFERS })
        }?;
        let remap = unsafe { SourceRemap::new(device, limits) }.context("create the source remap consumer")?;
        let buffer = |bytes: usize, flags| unsafe {
            OwnedBuffer::allocate(device, &memory, bytes as u64, vk::BufferUsageFlags::STORAGE_BUFFER, flags)
        };
        let rays = buffer(SLOTS * std::mem::size_of::<bvh8::Ray>(), vk::MemoryPropertyFlags::DEVICE_LOCAL)
            .context("allocate debug trace rays")?;
        let hits = buffer(
            SLOTS * std::mem::size_of::<bvh8::Hit>(),
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )
        .context("allocate debug trace hits")?;
        let sources = buffer(
            SLOTS * std::mem::size_of::<SourceHit>(),
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )
        .context("allocate debug trace source hits")?;
        // Null handles first, so `Drop` covers a partial failure.
        let mut trace = Self {
            device: device.clone(),
            sets,
            kernel,
            remap,
            ray_layout: vk::DescriptorSetLayout::null(),
            ray_pipeline_layout: vk::PipelineLayout::null(),
            ray_pipeline: vk::Pipeline::null(),
            rays,
            hits,
            sources,
        };
        let bindings = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)];
        let push = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).size(PUSH_BYTES as u32)];
        let spirv = ash::util::read_spv(&mut std::io::Cursor::new(RAYGEN_SPIRV))?;
        unsafe {
            trace.ray_layout = device
                .create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)?;
            trace.ray_pipeline_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&[trace.ray_layout]).push_constant_ranges(&push),
                None,
            )?;
            let module = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spirv), None)?;
            let stage =
                vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
            let created = device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default().stage(stage).layout(trace.ray_pipeline_layout)],
                None,
            );
            device.destroy_shader_module(module, None);
            trace.ray_pipeline = match created {
                Ok(handles) => handles[0],
                Err((partial, error)) => {
                    for handle in partial.into_iter().filter(|handle| *handle != vk::Pipeline::null()) {
                        device.destroy_pipeline(handle, None);
                    }
                    return Err(error).context("create the debug ray generation pipeline");
                }
            };
        }
        Ok(trace)
    }

    /// Records ray generation, the trace against `scene`, the source-ID remap of its hits and the
    /// hand-over of both buffers to the host.
    ///
    /// # Safety
    /// `command` is recording outside a rendering scope on the queue that serializes this
    /// device's compute work, after the commands that built `scene`'s TLAS (which left it
    /// readable at the compute stage). The previous capture's recording has executed or was
    /// discarded. The caller keeps `scene`'s frame lease and this owner alive until the
    /// recording has executed, and calls [`DebugTrace::read_hits`] / [`DebugTrace::read_source_hits`] only after that.
    /// The remap reads `scene`'s instance and geometry tables, so the frame lease covers them too.
    pub unsafe fn record(&mut self, command: vk::CommandBuffer, scene: TraceScene<'_>, camera: &Camera) -> Result<()> {
        ensure!(command != vk::CommandBuffer::null(), "debug trace without a command buffer");
        unsafe { self.sets.reset() }?;
        self.remap.reset_sets();
        let ray_set = self.sets.allocate(self.ray_layout)?;
        let trace_set = self.sets.allocate(self.kernel.set_layout)?;
        let remap_set = self.remap.allocate_set(&mut self.sets)?;
        let ray_bytes = (SLOTS * std::mem::size_of::<bvh8::Ray>()) as u64;
        let hit_bytes = (SLOTS * std::mem::size_of::<bvh8::Hit>()) as u64;
        let rays = vk::DescriptorBufferInfo::default().buffer(self.rays.handle()).range(ray_bytes);
        let hits = vk::DescriptorBufferInfo::default().buffer(self.hits.handle()).range(hit_bytes);
        let sources = vk::DescriptorBufferInfo::default()
            .buffer(self.sources.handle())
            .range((SLOTS * std::mem::size_of::<SourceHit>()) as u64);
        let ray_infos = [rays];
        let push = camera.push_bytes();
        let barrier = |src_access, dst_stage, dst_access| unsafe {
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .src_access_mask(src_access)
                    .dst_stage_mask(dst_stage)
                    .dst_access_mask(dst_access)]),
            );
        };
        unsafe {
            self.device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(ray_set)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&ray_infos)],
                &[],
            );
            self.device.cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, self.ray_pipeline);
            self.device.cmd_bind_descriptor_sets(
                command,
                vk::PipelineBindPoint::COMPUTE,
                self.ray_pipeline_layout,
                0,
                &[ray_set],
                &[],
            );
            self.device.cmd_push_constants(command, self.ray_pipeline_layout, vk::ShaderStageFlags::COMPUTE, 0, &push);
            self.device.cmd_dispatch(command, GROUPS[0], GROUPS[1], GROUPS[2]);
        }
        // Rays written by the generation stage, read by the kernel.
        barrier(
            vk::AccessFlags2::SHADER_WRITE,
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_READ,
        );
        unsafe {
            self.kernel.record(
                command,
                trace_set,
                bvh8::Dispatch {
                    authored_local: LOCAL,
                    groups: GROUPS,
                    scene,
                    rays,
                    hits,
                    policy: bvh8::Policy {
                        surface: bvh8::SurfacePolicy::Geometry,
                        faces: bvh8::Faces::Both,
                        output: bvh8::Output::ClosestSurface,
                    },
                },
            )
        }?;
        // Hits written by the kernel, read by the remap (compute) and by the host.
        let trace_to_readers = [
            vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ),
            vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ),
        ];
        unsafe {
            self.device.cmd_pipeline_barrier2(command, &vk::DependencyInfo::default().memory_barriers(&trace_to_readers));
            self.remap.record(command, remap_set, hits, scene, sources, SLOTS as u32)?;
        }
        // Source hits written by the remap, read on the host after the recording has executed.
        barrier(vk::AccessFlags2::SHADER_WRITE, vk::PipelineStageFlags2::HOST, vk::AccessFlags2::HOST_READ);
        Ok(())
    }

    /// Copies the hit records of the last recorded capture.
    ///
    /// # Safety
    /// The recording that holds the capture has executed (its receipt is retired) and no later
    /// capture was recorded.
    pub unsafe fn read_hits(&mut self) -> Result<Vec<bvh8::Hit>> {
        let mapped = unsafe { self.hits.map_coherent() }.context("map debug trace hits")? as *const u8;
        let mut hits = Vec::<bvh8::Hit>::with_capacity(SLOTS);
        // SAFETY: the buffer holds `SLOTS` records of plain words and floats, no device access
        // is pending (caller); the byte copy does not depend on the mapping's alignment.
        unsafe {
            std::ptr::copy_nonoverlapping(mapped, hits.as_mut_ptr().cast::<u8>(), SLOTS * std::mem::size_of::<bvh8::Hit>());
            hits.set_len(SLOTS);
        }
        Ok(hits)
    }
}

impl DebugTrace {
    /// Copies the remapped source hits of the last recorded capture, one per hit record.
    ///
    /// # Safety
    /// Same contract as [`DebugTrace::read_hits`].
    pub unsafe fn read_source_hits(&mut self) -> Result<Vec<SourceHit>> {
        let mapped = unsafe { self.sources.map_coherent() }.context("map debug trace source hits")? as *const u8;
        let mut sources = Vec::<SourceHit>::with_capacity(SLOTS);
        // SAFETY: the buffer holds `SLOTS` records of plain words, no device access is pending
        // (caller); the byte copy does not depend on the mapping's alignment.
        unsafe {
            std::ptr::copy_nonoverlapping(mapped, sources.as_mut_ptr().cast::<u8>(), SLOTS * std::mem::size_of::<SourceHit>());
            sources.set_len(SLOTS);
        }
        Ok(sources)
    }
}

impl Drop for DebugTrace {
    fn drop(&mut self) {
        unsafe {
            if self.ray_pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.ray_pipeline, None);
            }
            if self.ray_pipeline_layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.ray_pipeline_layout, None);
            }
            if self.ray_layout != vk::DescriptorSetLayout::null() {
                self.device.destroy_descriptor_set_layout(self.ray_layout, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(object: u64) -> GeometryKey {
        GeometryKey { object, generation: 1 }
    }

    fn apply(rows: &[[f32; 4]; 3], p: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|r| rows[r][0] * p[0] + rows[r][1] * p[1] + rows[r][2] * p[2] + rows[r][3])
    }

    #[test]
    fn stage_normalizes_each_geometry_onto_the_row() {
        let boxes = [
            (key(1), [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0]),
            // A flat quad far from the origin, 40 units wide.
            (key(2), [100.0, 200.0, 5.0], [140.0, 220.0, 5.0]),
            // Degenerate: a point.
            (key(3), [7.0, 7.0, 7.0], [7.0, 7.0, 7.0]),
        ];
        let (items, camera) = debug_stage(&boxes).unwrap();
        assert_eq!(items.len(), 2, "the degenerate geometry is left out");
        assert_eq!(items[0].geometry, key(1));
        // The box centre goes to x = -0.75, the quad centre to x = +0.75, both at unit size.
        assert_eq!(apply(&items[0].rows, [0.0; 3]), [-0.75, 0.0, 0.0]);
        let centre = apply(&items[1].rows, [120.0, 210.0, 5.0]);
        assert!((centre[0] - 0.75).abs() < 1e-4 && centre[1].abs() < 1e-4 && centre[2].abs() < 1e-4);
        let corner = apply(&items[1].rows, [140.0, 220.0, 5.0]);
        assert!((corner[0] - 1.25).abs() < 1e-4 && (corner[1] - 0.25).abs() < 1e-4);
        // The camera looks at the row centre and every stage corner is in front of it.
        let to_centre = sub([0.0; 3], camera.origin);
        let depth = to_centre[0] * camera.forward[0] + to_centre[1] * camera.forward[1] + to_centre[2] * camera.forward[2];
        assert!(depth > 2.0 && depth < camera.tmax);
        for item in &items {
            let m = item.rows;
            let det = m[0][0] * m[1][1] * m[2][2];
            assert!(det.is_finite() && det > 0.0);
        }
    }

    #[test]
    fn stage_corners_project_inside_the_picture() {
        let boxes: Vec<_> = (0..3).map(|i| (key(i), [0.0; 3], [1.0, 1.0, 1.0])).collect();
        let (items, camera) = debug_stage(&boxes).unwrap();
        let tan_x = (camera.right[0].powi(2) + camera.right[1].powi(2) + camera.right[2].powi(2)).sqrt();
        let tan_y = (camera.up[0].powi(2) + camera.up[1].powi(2) + camera.up[2].powi(2)).sqrt();
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for item in &items {
            for corner in 0..8 {
                let p = [(corner & 1) as f32, ((corner >> 1) & 1) as f32, ((corner >> 2) & 1) as f32];
                let v = sub(apply(&item.rows, p), camera.origin);
                let depth = dot(v, camera.forward);
                assert!(depth > 0.0);
                let x = dot(v, camera.right) / (tan_x * tan_x * depth);
                let y = dot(v, camera.up) / (tan_y * tan_y * depth);
                assert!(x.abs() < 1.0 && y.abs() < 1.0, "corner {p:?} projects to ({x}, {y})");
            }
        }
    }

    #[test]
    fn camera_push_block_matches_the_shader_layout() {
        let camera = Camera::look_at([0.0, -4.0, 0.0], [0.0; 3], 0.5, 100.0).unwrap();
        let bytes = camera.push_bytes();
        let float = |i: usize| f32::from_ne_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        let word = |i: usize| u32::from_ne_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([float(0), float(1), float(2), float(3)], [0.0, -4.0, 0.0, 0.0]);
        assert_eq!([float(4), float(5), float(6), float(7)], [0.0, 1.0, 0.0, 100.0]);
        // +X is to the right and +Z is up when looking along +Y.
        assert!(float(8) > 0.0 && float(9).abs() < 1e-6 && float(10).abs() < 1e-6);
        assert!((float(14) - 0.5).abs() < 1e-6);
        assert_eq!([word(16), word(17), word(18), word(19)], [WIDTH, HEIGHT, WIDTH, HEIGHT]);
        assert_eq!(word(20), 0xFF);
    }

    #[test]
    fn shade_counts_and_colours_hits() {
        let miss = bvh8::Hit { t: 50.0, barycentric: [0.0; 2], status: bvh8::Hit::MISS, ids: [u32::MAX; 4] };
        let mut hits = vec![miss; SLOTS];
        hits[0] = bvh8::Hit { t: 2.0, barycentric: [0.2, 0.3], status: bvh8::Hit::FRONT_FACE, ids: [0, 0, 0, 0] };
        hits[1] = bvh8::Hit { t: 4.0, barycentric: [0.2, 0.3], status: bvh8::Hit::BACK_FACE, ids: [1, 1, 0, 3] };
        hits[2] = bvh8::Hit { t: 0.0, barycentric: [0.0; 2], status: bvh8::Hit::INVALID, ids: [u32::MAX; 4] };
        let picture = shade(&hits).unwrap();
        assert_eq!(picture.rgb.len(), SLOTS * 3);
        assert_eq!((picture.stats.hits, picture.stats.other, picture.stats.misses), (2, 1, SLOTS as u32 - 3));
        assert_eq!(picture.stats.instances, BTreeMap::from([(0, 1), (1, 1)]));
        assert_eq!((picture.stats.t_min, picture.stats.t_max), (2.0, 4.0));
        // Nearest hit at full light in the first palette colour; the far back face is darker.
        for (channel, expected) in picture.rgb[0..3].iter().zip([230i32, 77, 64]) {
            assert!((i32::from(*channel) - expected).abs() <= 1, "nearest hit colour {:?}", &picture.rgb[0..3]);
        }
        assert!(picture.rgb[3..6].iter().all(|c| *c < 80));
        assert_eq!(&picture.rgb[6..9], &[255, 0, 255]);
        assert!(picture.rgb[9] < 30, "miss is the dark background");
        assert!(shade(&hits[1..]).is_err());
    }

    #[test]
    fn bounds_ignore_non_finite_positions() {
        assert_eq!(bounds(&[]), None);
        assert_eq!(bounds(&[[f32::NAN, 0.0, 0.0]]), None);
        let (low, high) = bounds(&[[1.0, 2.0, 3.0], [f32::INFINITY, 0.0, 0.0], [-1.0, 5.0, 0.0]]).unwrap();
        assert_eq!((low, high), ([-1.0, 2.0, 0.0], [1.0, 5.0, 3.0]));
    }
}
