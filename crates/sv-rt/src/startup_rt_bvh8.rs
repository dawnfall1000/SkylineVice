//! Unarmed native traversal backend for the Trinity BVH8 pass producers.
//! Query whole engine scene subsets, never an RDNA node or shader address.
//! See docs/engine/ps5-bvh8-rayquery.md for the required producer/consumer proofs.

use crate::startup_rt_scene::TraceScene;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

const SPIRV: &[u8] = include_bytes!("../shaders/rt/bvh8_rayquery.spv");
pub const ARCHIVE_MEMBER: u32 = 0x40000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stage {
    pub ordinal: u32,
    pub key: u64,
    pub code_len: usize,
    pub code_fnv: u64,
    pub local: [u32; 3],
}

// These are catalog identities, not an admission list for title dispatch.
include!("startup_rt_bvh8_catalog.inc");

/// Caller supplies the archive member, mounted stage ID and the *actual* stage
/// key/target/local-size/bytes, not a match on effect names or pass ordinals.
pub fn identify_stage(
    member: u32,
    ordinal: u32,
    key: u64,
    target: u32,
    authored_local: [u32; 3],
    code: &[u8],
) -> Option<Stage> {
    let indexed = CATALOG.binary_search_by_key(&ordinal, |s| s.ordinal).ok()?;
    let stage = CATALOG[indexed];
    (member == ARCHIVE_MEMBER
        && target == 15
        && key == stage.key
        && authored_local == stage.local
        && code.len() == stage.code_len
        && sv_shader::harness::sga::fnv64(code) == stage.code_fnv)
        .then_some(stage)
}

/// std430 stride 48. Ray vectors are supplied in the TLAS's world-space frame;
/// keep the engine's direction scale, endpoint units, origin bias and mask.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin_tmin: [f32; 4],
    pub direction_tmax: [f32; 4],
    control: [u32; 4],
}

impl Ray {
    pub const INACTIVE: Self = Self {
        origin_tmin: [0.; 4],
        direction_tmax: [0.; 4],
        control: [0; 4],
    };

    pub const fn active(
        origin: [f32; 3],
        direction: [f32; 3],
        tmin: f32,
        tmax: f32,
        mask: u8,
    ) -> Self {
        Self {
            origin_tmin: [origin[0], origin[1], origin[2], tmin],
            direction_tmax: [direction[0], direction[1], direction[2], tmax],
            control: [0x100 | mask as u32, 0, 0, 0],
        }
    }
}

/// std430 stride 32. For surface hits only, `ids` are instance ordinal,
/// custom index, BLAS geometry index, and its local primitive index, in that
/// order. Consumers use the matching TraceScene tables to remap the hit.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,
    pub barycentric: [f32; 2],
    pub status: u32,
    pub ids: [u32; 4],
}

impl Hit {
    pub const MISS: u32 = 0;
    pub const BACK_FACE: u32 = 1;
    pub const FRONT_FACE: u32 = 2;
    pub const INVALID: u32 = 3;
    pub const INACTIVE: u32 = 4;
    pub const OCCLUDED: u32 = 5;
}

const _: () = {
    assert!(std::mem::size_of::<Ray>() == 48);
    assert!(std::mem::offset_of!(Ray, control) == 32);
    assert!(std::mem::size_of::<Hit>() == 32);
    assert!(std::mem::offset_of!(Hit, ids) == 16);
};

#[derive(Clone, Copy)]
pub enum SurfacePolicy {
    /// Original pass intentionally tests geometric coverage, not material alpha.
    Geometry,
    /// Original pass intentionally excludes all nonopaque triangles.
    OpaqueOnly,
    /// Requires a candidate material/texture/LOD evaluation, not this pipeline.
    AlphaTested,
}

#[derive(Clone, Copy)]
pub enum Faces {
    Both,
    Front,
    Back,
}

#[derive(Clone, Copy)]
pub enum Output {
    ClosestSurface,
    VisibilityOnly,
}

#[derive(Clone, Copy)]
pub struct Policy {
    pub surface: SurfacePolicy,
    pub faces: Faces,
    pub output: Output,
}

impl Policy {
    fn flags(self) -> Result<u32> {
        // SPIR-V Ray Flags: CullNoOpaque=0x80, CullBackFacingTriangles=0x10,
        // CullFrontFacingTriangles=0x20, TerminateOnFirstHit=0x4.
        let surface = match self.surface {
            SurfacePolicy::Geometry => 0,
            SurfacePolicy::OpaqueOnly => 0x80,
            SurfacePolicy::AlphaTested => {
                anyhow::bail!("BVH8 query requires proven candidate alpha evaluation")
            }
        };
        let face = match self.faces {
            Faces::Both => 0,
            Faces::Front => 0x10,
            Faces::Back => 0x20,
        };
        let termination = match self.output {
            Output::ClosestSurface => 0,
            Output::VisibilityOnly => 4,
        };
        Ok(surface | face | termination)
    }
}

/// Owned per authored local-size tuple; cache outside the frame path. The
/// command owner allocates descriptor sets from its own frame pool.
pub struct Pipeline {
    device: Device,
    pub set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    handle: vk::Pipeline,
    local: [u32; 3],
    limits: vk::PhysicalDeviceLimits,
}

impl Pipeline {
    /// # Safety
    /// Device and limits must be from the same Vulkan 1.2 physical/logical
    /// device pair, with accelerationStructure, rayQuery and bufferDeviceAddress
    /// enabled. Retain the device and pipeline through the last GPU use.
    pub unsafe fn new(
        device: &Device,
        limits: vk::PhysicalDeviceLimits,
        local: [u32; 3],
    ) -> Result<Self> {
        ensure!(
            local
                .iter()
                .zip(limits.max_compute_work_group_size)
                .all(|(&x, max)| x != 0 && x <= max),
            "BVH8 unsupported local workgroup axes {local:?}"
        );
        let invocations = local
            .into_iter()
            .try_fold(1u32, u32::checked_mul)
            .context("BVH8 local-size overflow")?;
        ensure!(
            invocations <= limits.max_compute_work_group_invocations,
            "BVH8 oversized workgroup"
        );
        // Initialize handles to null so the same Drop covers partial failure.
        let mut p = Self {
            device: device.clone(),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            handle: vk::Pipeline::null(),
            local,
            limits,
        };
        let bindings = [
            vk::DescriptorType::ACCELERATION_STRUCTURE_KHR,
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::STORAGE_BUFFER,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, ty)| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_type(ty)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        })
        .collect::<Vec<_>>();
        let push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(16)];
        let spv = ash::util::read_spv(&mut std::io::Cursor::new(SPIRV))?;
        unsafe {
            p.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            p.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[p.set_layout])
                    .push_constant_ranges(&push),
                None,
            )?;
            let sm = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spv), None)?;
            let entries = [0, 1, 2].map(|id| vk::SpecializationMapEntry {
                constant_id: id,
                offset: id * 4,
                size: 4,
            });
            let data = local.map(u32::to_ne_bytes).concat();
            let spec = vk::SpecializationInfo::default()
                .map_entries(&entries)
                .data(&data);
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(sm)
                .name(c"main")
                .specialization_info(&spec);
            let res = device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(p.layout)],
                None,
            );
            device.destroy_shader_module(sm, None);
            p.handle = match res {
                Ok(handles) => handles[0],
                Err((partial, err)) => {
                    for h in partial.into_iter().filter(|h| *h != vk::Pipeline::null()) {
                        device.destroy_pipeline(h, None);
                    }
                    return Err(err).context("create BVH8 ray-query pipeline");
                }
            };
        }
        Ok(p)
    }

    /// Records one already-recovered engine query against one triangle-only
    /// scene subset. The input/output cover *all* padded grid invocations in
    /// row-major global-invocation order; the producer marks unused slots inactive.
    /// No console address, node pointer, stack or descriptor reaches this path.
    ///
    /// # Safety
    /// `set` is a fresh compatible set, not in use by any recorded command.
    /// `cb` is recording outside rendering on a compute-capable queue. Caller
    /// orders the producer and AS builds before this read, then orders hit readers
    /// after the write. Keep this pipeline, set, buffers, scene/BLAS and hit
    /// remap tables alive until the timeline point for their last queued use.
    /// Buffers must not alias through separate VkBuffer handles.
    pub unsafe fn record(
        &self,
        cb: vk::CommandBuffer,
        set: vk::DescriptorSet,
        dispatch: Dispatch<'_>,
    ) -> Result<()> {
        let Dispatch {
            authored_local,
            groups,
            scene,
            rays,
            hits,
            policy,
        } = dispatch;
        ensure!(
            authored_local == self.local,
            "BVH8 local size does not match the title stage"
        );
        if groups.contains(&0) {
            return Ok(());
        }
        ensure!(
            cb != vk::CommandBuffer::null()
                && set != vk::DescriptorSet::null()
                && scene.tlas != vk::AccelerationStructureKHR::null(),
            "BVH8 missing command/set/TLAS"
        );
        let ray_flags = policy.flags()?;
        let mut global = [0; 3];
        for i in 0..3 {
            ensure!(
                groups[i] <= self.limits.max_compute_work_group_count[i],
                "BVH8 dispatch group limit"
            );
            global[i] = groups[i]
                .checked_mul(self.local[i])
                .context("BVH8 invocation axis overflow")?;
        }
        let slots = global
            .into_iter()
            .try_fold(1u32, u32::checked_mul)
            .context("BVH8 invocation count overflow")?;
        let r = self.checked_range(rays, slots, std::mem::size_of::<Ray>())?;
        let h = self.checked_range(hits, slots, std::mem::size_of::<Hit>())?;
        ensure!(
            r.buffer != h.buffer
                || r.offset + r.range <= h.offset
                || h.offset + h.range <= r.offset,
            "BVH8 ray and hit ranges overlap"
        );
        let structures = [scene.tlas];
        let mut as_info = vk::WriteDescriptorSetAccelerationStructureKHR::default()
            .acceleration_structures(&structures);
        let mut as_write = vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
            .push_next(&mut as_info);
        as_write.descriptor_count = 1;
        let ranges = [[r], [h]];
        let bind_buffer = |i: usize| {
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i as u32 + 1)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(&ranges[i])
        };
        let push = [
            global[0],
            global[1],
            ray_flags,
            u32::from(matches!(policy.output, Output::VisibilityOnly)),
        ];
        let push = push.map(u32::to_ne_bytes).concat();
        unsafe {
            self.device
                .update_descriptor_sets(&[as_write, bind_buffer(0), bind_buffer(1)], &[]);
            self.device
                .cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, self.handle);
            self.device.cmd_bind_descriptor_sets(
                cb,
                vk::PipelineBindPoint::COMPUTE,
                self.layout,
                0,
                &[set],
                &[],
            );
            self.device.cmd_push_constants(
                cb,
                self.layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                &push,
            );
            self.device
                .cmd_dispatch(cb, groups[0], groups[1], groups[2]);
        }
        Ok(())
    }

    fn checked_range(
        &self,
        lease: vk::DescriptorBufferInfo,
        slots: u32,
        stride: usize,
    ) -> Result<vk::DescriptorBufferInfo> {
        let range = u64::from(slots) * stride as u64;
        ensure!(
            lease.buffer != vk::Buffer::null()
                && lease.range >= range
                && range <= u64::from(self.limits.max_storage_buffer_range)
                && lease.offset.checked_add(range).is_some()
                && lease.offset % self.limits.min_storage_buffer_offset_alignment.max(1) == 0,
            "BVH8 invalid ray/hit range, alignment or device limit"
        );
        Ok(vk::DescriptorBufferInfo { range, ..lease })
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            if self.handle != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.handle, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device
                    .destroy_descriptor_set_layout(self.set_layout, None);
            }
        }
    }
}

pub struct Dispatch<'frame> {
    pub authored_local: [u32; 3],
    pub groups: [u32; 3],
    pub scene: TraceScene<'frame>,
    pub rays: vk::DescriptorBufferInfo,
    pub hits: vk::DescriptorBufferInfo,
    pub policy: Policy,
}
