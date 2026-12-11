//! Source-ID remap consumer of the trace kernel's raw hits (`rt_source_remap.comp`).
//!
//! The kernel ([`crate::startup_rt_bvh8`]) reports `ids = [InstanceId, CustomIndex,
//! GeometryIndex, PrimitiveId]`. The scene owner publishes the tables that turn them into
//! engine identities ([`TraceScene::instances`] / [`TraceScene::geometries`], layout in
//! `startup_rt_scene.rs`). This module is the production consumer of those tables: one
//! compute dispatch, one thread per hit, no title pointers.
//!
//! Spec rules relied on: storage-buffer descriptors of one set may alias nothing written
//! here except the output (the hit, instance and geometry bindings are `readonly`); a
//! pipeline barrier makes the trace kernel's writes visible to this stage and this stage's
//! writes visible to the host (synchronization2, `VK_ACCESS_2_SHADER_STORAGE_*`).

use crate::startup_rt_scene::TraceScene;
use crate::startup_rt_bind::TraceSets;
use anyhow::{Result, ensure};
use ash::{Device, vk};
use std::collections::HashSet;

const SPIRV: &[u8] = include_bytes!("../shaders/rt/rt_source_remap.spv");

/// Workgroup size of `rt_source_remap.comp`.
pub const LOCAL_SIZE: u32 = 64;
/// Storage-buffer descriptors of one remap set (hits, instances, geometries, output).
pub const STORAGE_BUFFERS: u32 = 4;
/// Bytes of the push-constant block (`count`).
const PUSH_BYTES: u32 = 4;

/// One remapped hit (`std430`, 32 bytes).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceHit {
    /// Instance row `custom`, the `InstanceCustomIndex` the engine assigned.
    pub custom: u32,
    /// Instance row `material`.
    pub material: u32,
    /// Source geometry; `0` for a geometry without a remap table.
    pub source_geometry: u32,
    /// Source primitive within `source_geometry`.
    pub source_primitive: u32,
    /// Opacity of the hit's segment (`1` opaque).
    pub opaque: u32,
    /// [`SourceHit::NOT_SURFACE`], [`SourceHit::REMAPPED`] or [`SourceHit::UNRESOLVED`].
    pub validity: u32,
    /// The raw hit's status (`Hit::MISS`, `BACK_FACE`, ...).
    pub status: u32,
    pub reserved: u32,
}

impl SourceHit {
    pub const NOT_SURFACE: u32 = 0;
    pub const REMAPPED: u32 = 1;
    pub const UNRESOLVED: u32 = 2;
    pub const NONE: u32 = u32::MAX;

    pub fn is_remapped(&self) -> bool {
        self.validity == Self::REMAPPED
    }
}

const _: () = {
    assert!(std::mem::size_of::<SourceHit>() == 32);
    assert!(std::mem::offset_of!(SourceHit, opaque) == 16);
};

/// CPU reference of the shader over the same tables. Used by unit tests and by owners that
/// hold a host copy of the tables; the GPU result is the production one.
pub fn resolve(
    status: u32,
    ids: [u32; 4],
    instances: &[[u32; 4]],
    geometries: &[[u32; 4]],
) -> SourceHit {
    let mut out = SourceHit {
        custom: SourceHit::NONE,
        material: SourceHit::NONE,
        source_geometry: SourceHit::NONE,
        source_primitive: SourceHit::NONE,
        opaque: 0,
        validity: SourceHit::NOT_SURFACE,
        status,
        reserved: 0,
    };
    if status != 1 && status != 2 {
        return out;
    }
    out.validity = SourceHit::UNRESOLVED;
    let Some(row) = instances.get(ids[0] as usize) else {
        return out;
    };
    let Some(geometry) = geometries.get(row[2] as usize) else {
        return out;
    };
    if row[0] != ids[1] {
        return out;
    }
    // The BLAS's segment domain: `[base, base + count)`; an identity geometry has one segment,
    // otherwise the first segment's remap base (where the records start) ends the run.
    let base = geometry[3] as usize;
    let Some(first) = geometries.get(base) else {
        return out;
    };
    let count = if first[0] == u32::MAX {
        1
    } else if first[0] as usize > base {
        first[0] as usize - base
    } else {
        return out;
    };
    if count > geometries.len() - base || ids[2] as usize >= count {
        return out;
    }
    let segment = &geometries[base + ids[2] as usize];
    let primitive = ids[3];
    if primitive >= segment[1] {
        return out;
    }
    let (source_geometry, source_primitive) = if segment[0] == u32::MAX {
        (0, primitive)
    } else {
        let Some(record) = (segment[0] as usize)
            .checked_add((primitive >> 1) as usize)
            .and_then(|at| geometries.get(at))
        else {
            return out;
        };
        let lane = ((primitive & 1) * 2) as usize;
        (record[lane], record[lane + 1])
    };
    out.custom = row[0];
    out.material = row[1];
    out.source_geometry = source_geometry;
    out.source_primitive = source_primitive;
    out.opaque = segment[2];
    out.validity = SourceHit::REMAPPED;
    out
}

/// The compute pipeline and its set layout. Descriptor sets come from the caller's pool
/// (`TraceSets`), sized with [`STORAGE_BUFFERS`] storage buffers per recording.
pub struct SourceRemap {
    device: Device,
    limits: vk::PhysicalDeviceLimits,
    /// Sets handed out by [`SourceRemap::allocate_set`] and not yet recorded. A set is recorded
    /// once per pool reset; [`SourceRemap::reset_sets`] follows the pool reset.
    fresh: HashSet<vk::DescriptorSet>,
    set_layout: vk::DescriptorSetLayout,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl SourceRemap {
    /// # Safety
    /// `device` is a live logical device whose physical device reported `limits`, and outlives
    /// the returned owner, which is dropped with no pending command buffer using it.
    pub unsafe fn new(device: &Device, limits: vk::PhysicalDeviceLimits) -> Result<Self> {
        ensure!(
            LOCAL_SIZE <= limits.max_compute_work_group_size[0]
                && LOCAL_SIZE <= limits.max_compute_work_group_invocations
                && PUSH_BYTES <= limits.max_push_constants_size
                && limits.max_compute_work_group_count[0] != 0
                && limits.min_storage_buffer_offset_alignment.is_power_of_two(),
            "device limits cannot run the source remap kernel"
        );
        let mut remap = Self {
            device: device.clone(),
            limits,
            fresh: HashSet::new(),
            set_layout: vk::DescriptorSetLayout::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        let bindings: [_; STORAGE_BUFFERS as usize] = std::array::from_fn(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(PUSH_BYTES)];
        let spirv = ash::util::read_spv(&mut std::io::Cursor::new(SPIRV))?;
        unsafe {
            remap.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            remap.pipeline_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[remap.set_layout])
                    .push_constant_ranges(&push),
                None,
            )?;
            let module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spirv), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main");
            let created = device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(remap.pipeline_layout)],
                None,
            );
            device.destroy_shader_module(module, None);
            remap.pipeline = match created {
                Ok(handles) => handles[0],
                Err((partial, error)) => {
                    for handle in partial
                        .into_iter()
                        .filter(|handle| *handle != vk::Pipeline::null())
                    {
                        device.destroy_pipeline(handle, None);
                    }
                    return Err(anyhow::Error::from(error).context("create the source remap pipeline"));
                }
            };
        }
        Ok(remap)
    }

    /// A descriptor set of this consumer's layout from `sets`, valid for one
    /// [`SourceRemap::record`] until the pool is reset.
    pub fn allocate_set(&mut self, sets: &mut TraceSets) -> Result<vk::DescriptorSet> {
        let set = sets.allocate(self.set_layout)?;
        self.fresh.insert(set);
        Ok(set)
    }

    /// Forgets the outstanding sets. Call right after [`TraceSets::reset`] returned the pool's
    /// sets (their handles may be handed out again).
    pub fn reset_sets(&mut self) {
        self.fresh.clear();
    }

    /// Writes `set` (from [`SourceRemap::allocate_set`], not recorded since) and records the
    /// dispatch over `count` hits. No barriers: the caller orders the trace kernel's hit writes
    /// before and the host read after.
    ///
    /// # Safety
    /// `command` is recording outside a rendering scope; `hits` holds `count` 32-byte `bvh8::Hit` records and `sources` `count`
    /// [`SourceHit`] records; `scene`'s buffers are readable at the compute stage; all of them
    /// stay alive until the recording has executed.
    pub unsafe fn record(
        &mut self,
        command: vk::CommandBuffer,
        set: vk::DescriptorSet,
        hits: vk::DescriptorBufferInfo,
        scene: TraceScene<'_>,
        sources: vk::DescriptorBufferInfo,
        count: u32,
    ) -> Result<()> {
        ensure!(
            command != vk::CommandBuffer::null() && set != vk::DescriptorSet::null(),
            "source remap without a command buffer or a set"
        );
        ensure!(
            self.fresh.remove(&set),
            "source remap set was not allocated by this consumer since the last pool reset"
        );
        ensure!(
            count != 0 && count.div_ceil(LOCAL_SIZE) <= self.limits.max_compute_work_group_count[0],
            "source remap dispatch of {count} hits exceeds the device group count"
        );
        let bytes = u64::from(count) * 32;
        let limits = &self.limits;
        let check = |name: &str, info: &vk::DescriptorBufferInfo, stride: u64| -> Result<()> {
            ensure!(info.buffer != vk::Buffer::null(), "source remap {name} buffer is null");
            ensure!(
                info.range != vk::WHOLE_SIZE && info.range != 0 && info.range % stride == 0,
                "source remap {name} range {} is not an explicit multiple of {stride}",
                info.range
            );
            ensure!(
                info.offset % u64::from(limits.min_storage_buffer_offset_alignment) == 0,
                "source remap {name} offset {} breaks the storage alignment {}",
                info.offset,
                limits.min_storage_buffer_offset_alignment
            );
            ensure!(
                info.range <= u64::from(limits.max_storage_buffer_range),
                "source remap {name} range {} exceeds maxStorageBufferRange {}",
                info.range,
                limits.max_storage_buffer_range
            );
            ensure!(info.offset.checked_add(info.range).is_some(), "source remap {name} range wraps");
            Ok(())
        };
        check("hits", &hits, 32)?;
        check("sources", &sources, 32)?;
        check("instances", &scene.instances, 16)?;
        check("geometries", &scene.geometries, 16)?;
        ensure!(
            hits.range >= bytes && sources.range >= bytes,
            "source remap buffers are smaller than {count} records"
        );
        for (name, input) in [("hits", &hits), ("instances", &scene.instances), ("geometries", &scene.geometries)] {
            ensure!(
                input.buffer != sources.buffer
                    || input.offset + input.range <= sources.offset
                    || sources.offset + sources.range <= input.offset,
                "source remap output overlaps the {name} input"
            );
        }
        let infos = [[hits], [scene.instances], [scene.geometries], [sources]];
        let writes: [_; STORAGE_BUFFERS as usize] = std::array::from_fn(|i| {
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(&infos[i])
        });
        unsafe {
            self.device.update_descriptor_sets(&writes, &[]);
            self.device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            self.device.cmd_bind_descriptor_sets(
                command,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline_layout,
                0,
                &[set],
                &[],
            );
            self.device.cmd_push_constants(
                command,
                self.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                &count.to_ne_bytes(),
            );
            self.device
                .cmd_dispatch(command, count.div_ceil(LOCAL_SIZE), 1, 1);
        }
        Ok(())
    }
}

impl Drop for SourceRemap {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None);
            }
            if self.pipeline_layout != vk::PipelineLayout::null() {
                self.device
                    .destroy_pipeline_layout(self.pipeline_layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device
                    .destroy_descriptor_set_layout(self.set_layout, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ordinal 0: unconverted (segment 1 identity); ordinal 1: baked, two segments.
    fn tables() -> (Vec<[u32; 4]>, Vec<[u32; 4]>) {
        let instances = vec![[23, 7, 0, 0], [9, 3, 1, 0]];
        let geometries = vec![
            [7, 2, 4, 2],                   // 0: geometry, segment base 2
            [3, 2, 6, 3],                   // 1: baked, segment base 3
            [u32::MAX, 2, 0, 0],            // 2: identity segment (opaque 0)
            [5, 2, 0, 0],                   // 3: segment, remap base 5, 2 primitives
            [0, 0, 0, 0],                   // 4
            [0, 0, 0, 0],                   // 5: remap record (rewritten by the parity test)
        ];
        (instances, geometries)
    }

    #[test]
    fn identity_segment_keeps_the_primitive() {
        let (i, g) = tables();
        let hit = resolve(2, [0, 23, 0, 1], &i, &g);
        assert!(hit.is_remapped());
        assert_eq!((hit.custom, hit.material, hit.source_geometry, hit.source_primitive), (23, 7, 0, 1));
        assert_eq!(resolve(2, [0, 23, 0, 2], &i, &g).validity, SourceHit::UNRESOLVED);
    }

    #[test]
    fn remap_record_lane_follows_primitive_parity() {
        let (i, mut g) = tables();
        g[3] = [5, 2, 0, 0];
        g[5] = [6, 2, 4, 9]; // prim 0 -> (6,2); prim 1 -> (4,9)
        let even = resolve(1, [1, 9, 0, 0], &i, &g);
        assert_eq!((even.source_geometry, even.source_primitive, even.opaque), (6, 2, 0));
        let odd = resolve(1, [1, 9, 0, 1], &i, &g);
        assert_eq!((odd.source_geometry, odd.source_primitive), (4, 9));
    }

    #[test]
    fn geometry_index_stays_inside_its_blas_segments() {
        let (i, g) = tables();
        // BLAS 0 has one (identity) segment: index 1 would be BLAS 1's segment 3, in the buffer.
        assert!(g[3][1] != 0);
        assert_eq!(resolve(2, [0, 23, 1, 0], &i, &g).validity, SourceHit::UNRESOLVED);
        // BLAS 1 has two segments (3, 4); index 2 is its remap record 5.
        assert_eq!(resolve(1, [1, 9, 0, 0], &i, &g).validity, SourceHit::REMAPPED);
        assert_eq!(resolve(1, [1, 9, 2, 0], &i, &g).validity, SourceHit::UNRESOLVED);
        // A first segment whose remap base does not follow the base gives no positive count.
        let mut broken = g.clone();
        broken[3][0] = 3;
        assert_eq!(resolve(1, [1, 9, 0, 0], &i, &broken).validity, SourceHit::UNRESOLVED);
        broken[3][0] = 100;
        assert_eq!(resolve(1, [1, 9, 0, 0], &i, &broken).validity, SourceHit::UNRESOLVED);
    }

    #[test]
    fn misses_and_bad_ids_are_not_remapped() {
        let (i, g) = tables();
        let miss = resolve(0, [u32::MAX; 4], &i, &g);
        assert_eq!(miss.validity, SourceHit::NOT_SURFACE);
        assert_eq!(miss.source_primitive, SourceHit::NONE);
        assert_eq!(resolve(2, [5, 23, 0, 0], &i, &g).validity, SourceHit::UNRESOLVED);
        assert_eq!(resolve(2, [0, 22, 0, 0], &i, &g).validity, SourceHit::UNRESOLVED);
        assert_eq!(resolve(2, [0, 23, u32::MAX, 0], &i, &g).validity, SourceHit::UNRESOLVED);
    }
}
