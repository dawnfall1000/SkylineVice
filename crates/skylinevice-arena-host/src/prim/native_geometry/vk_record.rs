//! Vulkan realisation of a [`GeomOp`] (S4 2.3), in two steps:
//! [`plan`] maps the op and its resolved resources to plain Vulkan calls (pure, tested),
//! [`execute`] issues them on a command buffer of the current range segment.
//!
//! Descriptor sets and push constants come from the S3 snapshot of the op's domain and
//! are bound by the caller before `execute`; dynamic state (viewport, scissor, stencil
//! reference, blend constants) likewise. Draws must be inside the rendering scope of
//! their target set; dispatches and their indirect barrier must be outside it.
//!
//! Exception: the meshlet draw (`DirectIndexAuto`, see `mesh_draw`) records its own set-0
//! bind and push constants, because its `meshlet_base` push dword changes per group range.
//! Its S1 read declarations (`mesh_draw::read_declares`) are made before `execute`.

use anyhow::{Result, bail, ensure};
use ash::vk;

use super::draw_ops::{GeomOp, IndexObject, IndirectKind, check_index_range, check_indirect, indirect_barrier};
use super::prim_table::Expansion;

/// A buffer range resolved from an engine object through its owner (typedgrid/rawview/misc).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BufferRange {
    pub buffer: vk::Buffer,
    pub offset: u64,
    pub len: u64,
}

/// Resources an op needs besides its pipeline.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OpResources {
    pub index: Option<(BufferRange, IndexObject)>,
    pub args: Option<BufferRange>,
    /// The args were written by a GPU producer in this frame (needs the indirect barrier).
    pub args_gpu_written: bool,
    pub first_instance_feature: bool,
    /// Meshlet draw inputs (`DirectIndexAuto`); `None` = no mesh pipeline for this op.
    pub mesh: Option<MeshDraw>,
}

/// Largest push block one stage carries (Vulkan guarantees 128 bytes for the whole layout).
pub(crate) const PUSH_WORDS: usize = 32;

/// One stage's push range, as `vkCmdPushConstants` takes it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PushBlock {
    pub stages: vk::ShaderStageFlags,
    pub offset: u32,
    pub len: u32,
    pub words: [u32; PUSH_WORDS],
}

impl PushBlock {
    pub(crate) fn new(stages: vk::ShaderStageFlags, offset: u32, words: &[u32]) -> Result<Self> {
        ensure!(words.len() <= PUSH_WORDS && offset % 4 == 0, "push block of {} dwords at {offset}", words.len());
        let mut out = [0u32; PUSH_WORDS];
        out[..words.len()].copy_from_slice(words);
        Ok(PushBlock { stages, offset, len: words.len() as u32, words: out })
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        self.words[..self.len as usize].iter().flat_map(|w| w.to_le_bytes()).collect()
    }
}

/// Everything a meshlet draw records besides its pipeline (`mesh_draw::draw_inputs`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MeshDraw {
    pub layout: vk::PipelineLayout,
    /// Set 0 of the binder plan (sv-shader emits set 0 only); `None` when the pass binds nothing.
    pub set: Option<vk::DescriptorSet>,
    /// Mesh then fragment push blocks (`BindPlan::push`, mesh contract applied).
    pub pushes: [Option<PushBlock>; 2],
    /// Layout byte offset of the mesh stage's `meshlet_base` dword.
    pub meshlet_base_offset: u32,
    /// `M` = meshlet count from the meshlet buffer header: the group count.
    pub meshlets: u32,
    /// `maxMeshWorkGroupCount[0]` / `maxMeshWorkGroupTotalCount` of the device.
    pub max_groups_x: u32,
    pub max_groups_total: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum VkCall {
    BindPipeline(vk::PipelineBindPoint, vk::Pipeline),
    BindIndex(vk::Buffer, u64, vk::IndexType),
    IndirectBarrier,
    Draw { vertices: u32, instances: u32, first_vertex: u32 },
    DrawIndexed { indices: u32, instances: u32, first_index: u32, vertex_offset: i32 },
    DrawIndirect { buffer: vk::Buffer, offset: u64 },
    DrawIndexedIndirect { buffer: vk::Buffer, offset: u64 },
    Dispatch([u32; 3]),
    DispatchIndirect { buffer: vk::Buffer, offset: u64 },
    /// Set 0 of a graphics pipeline layout.
    BindDescriptorSet { layout: vk::PipelineLayout, set: vk::DescriptorSet },
    PushConstants { layout: vk::PipelineLayout, block: PushBlock },
    /// `vkCmdDrawMeshTasksEXT(x, y, z)`.
    DrawMeshTasks([u32; 3]),
}

impl VkCall {
    /// Whether the call must be recorded inside a dynamic-rendering scope.
    pub(crate) fn needs_rendering_scope(&self) -> bool {
        matches!(
            self,
            VkCall::Draw { .. } | VkCall::DrawIndexed { .. } | VkCall::DrawIndirect { .. } | VkCall::DrawIndexedIndirect { .. } | VkCall::DrawMeshTasks(_)
        )
    }
}

/// The Vulkan calls of one op. Refusals are named errors (the caller logs once and skips).
pub(crate) fn plan(op: &GeomOp, pipeline: vk::Pipeline, res: &OpResources) -> Result<Vec<VkCall>> {
    let graphics = vk::PipelineBindPoint::GRAPHICS;
    let mut calls = Vec::with_capacity(4);
    match *op {
        GeomOp::Draw { vertex_count, instance_count, first_vertex, expansion } => {
            ensure!(expansion != Expansion::QuadList, "QuadList is an indexed draw");
            // RectList draws the expanded count with the `rect_expand` VS variant (pipeline key).
            calls.push(VkCall::BindPipeline(graphics, pipeline));
            calls.push(VkCall::Draw { vertices: vertex_count, instances: instance_count, first_vertex });
        }
        GeomOp::DrawIndexed { index_count, instance_count, first_index, vertex_offset, .. } => {
            let Some((range, object)) = res.index else { bail!("indexed draw without a resolved index buffer") };
            let kind = check_index_range(&object, range.offset, range.len, first_index, index_count)?;
            calls.push(VkCall::BindPipeline(graphics, pipeline));
            calls.push(VkCall::BindIndex(range.buffer, range.offset, kind));
            calls.push(VkCall::DrawIndexed { indices: index_count, instances: instance_count, first_index, vertex_offset });
        }
        GeomOp::DirectIndexAuto { count } => {
            // `count` is the title's 32-meshlet block count; the group count is M from the meshlet header.
            let Some(mesh) = res.mesh else {
                bail!("DrawRetailDirectIndexAuto({count}): meshlet draw without its mesh pipeline inputs (pass not lowered as MeshEXT or VK_EXT_mesh_shader refused)")
            };
            let header = super::mesh_draw::MeshletHeader { count: mesh.meshlets, vertex_index_dwords: 0 };
            let groups = super::mesh_draw::group_count(&header, count);
            super::mesh_draw::note_group_count(&groups);
            ensure!(groups.groups != 0, "meshlet buffer header count is 0 (title block count {count}): nothing the stage can select");
            let mesh_block = mesh.pushes.iter().flatten().find(|b| b.stages == vk::ShaderStageFlags::MESH_EXT);
            let Some(mesh_block) = mesh_block.copied() else { bail!("meshlet draw without a mesh-stage push block") };
            let base_at = mesh.meshlet_base_offset.checked_sub(mesh_block.offset).map(|b| b / 4);
            ensure!(
                base_at.is_some_and(|at| at < mesh_block.len) && mesh.meshlet_base_offset % 4 == 0,
                "meshlet_base offset {} outside the mesh push block at {} (+{} dwords)",
                mesh.meshlet_base_offset, mesh_block.offset, mesh_block.len
            );
            calls.push(VkCall::BindPipeline(graphics, pipeline));
            if let Some(set) = mesh.set {
                calls.push(VkCall::BindDescriptorSet { layout: mesh.layout, set });
            }
            for block in mesh.pushes.iter().flatten() {
                calls.push(VkCall::PushConstants { layout: mesh.layout, block: *block });
            }
            let ranges = super::mesh_draw::group_ranges(groups.groups, mesh.max_groups_x, mesh.max_groups_total)?;
            let mut pushed_base = mesh_block.words[base_at.expect("checked") as usize];
            for (base, n) in ranges {
                if base != pushed_base {
                    let block = PushBlock::new(vk::ShaderStageFlags::MESH_EXT, mesh.meshlet_base_offset, &[base])?;
                    calls.push(VkCall::PushConstants { layout: mesh.layout, block });
                    pushed_base = base;
                }
                calls.push(VkCall::DrawMeshTasks([n, 1, 1]));
            }
        }
        GeomOp::DrawIndirect { offset, .. } | GeomOp::DrawIndexedIndirect { offset, .. } | GeomOp::DispatchIndirect { offset, .. } => {
            let Some(args) = res.args else { bail!("indirect op without a resolved args buffer") };
            let kind = match op {
                GeomOp::DrawIndirect { .. } => IndirectKind::Draw,
                GeomOp::DrawIndexedIndirect { .. } => IndirectKind::DrawIndexed,
                _ => IndirectKind::Dispatch,
            };
            check_indirect(kind, offset, args.len, None, res.first_instance_feature)?;
            if res.args_gpu_written {
                calls.push(VkCall::IndirectBarrier);
            }
            let at = args.offset + offset;
            match kind {
                IndirectKind::Draw => {
                    calls.push(VkCall::BindPipeline(graphics, pipeline));
                    calls.push(VkCall::DrawIndirect { buffer: args.buffer, offset: at });
                }
                IndirectKind::DrawIndexed => {
                    let Some((range, object)) = res.index else { bail!("indexed indirect draw without a resolved index buffer") };
                    let kind = object.vk_type()?;
                    calls.push(VkCall::BindPipeline(graphics, pipeline));
                    calls.push(VkCall::BindIndex(range.buffer, range.offset, kind));
                    calls.push(VkCall::DrawIndexedIndirect { buffer: args.buffer, offset: at });
                }
                IndirectKind::Dispatch => {
                    calls.push(VkCall::BindPipeline(vk::PipelineBindPoint::COMPUTE, pipeline));
                    calls.push(VkCall::DispatchIndirect { buffer: args.buffer, offset: at });
                }
            }
        }
        GeomOp::Dispatch { groups } => {
            calls.push(VkCall::BindPipeline(vk::PipelineBindPoint::COMPUTE, pipeline));
            calls.push(VkCall::Dispatch(groups));
        }
    }
    Ok(calls)
}

/// Issues planned calls (one draw per op: no multi-draw). `mesh` is the `VK_EXT_mesh_shader` device
/// loader (`ash::ext::mesh_shader::Device`); a mesh draw without it is refused before anything is recorded.
///
/// # Safety
/// `cmd` is recording, outside/inside a rendering scope as [`VkCall::needs_rendering_scope`]
/// requires, with descriptor sets, push constants and dynamic state already bound.
pub(crate) unsafe fn execute(device: &ash::Device, mesh: Option<&ash::ext::mesh_shader::Device>, cmd: vk::CommandBuffer, calls: &[VkCall]) -> Result<()> {
    if calls.iter().any(|c| matches!(c, VkCall::DrawMeshTasks(_))) {
        ensure!(mesh.is_some(), "meshlet draw without the VK_EXT_mesh_shader device loader");
    }
    for call in calls {
        unsafe {
            match *call {
                VkCall::BindPipeline(point, pipeline) => device.cmd_bind_pipeline(cmd, point, pipeline),
                VkCall::BindIndex(buffer, offset, kind) => device.cmd_bind_index_buffer(cmd, buffer, offset, kind),
                VkCall::IndirectBarrier => {
                    let barriers = [indirect_barrier()];
                    device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&barriers));
                }
                VkCall::Draw { vertices, instances, first_vertex } => device.cmd_draw(cmd, vertices, instances, first_vertex, 0),
                VkCall::DrawIndexed { indices, instances, first_index, vertex_offset } => {
                    device.cmd_draw_indexed(cmd, indices, instances, first_index, vertex_offset, 0)
                }
                VkCall::DrawIndirect { buffer, offset } => device.cmd_draw_indirect(cmd, buffer, offset, 1, 0),
                VkCall::DrawIndexedIndirect { buffer, offset } => device.cmd_draw_indexed_indirect(cmd, buffer, offset, 1, 0),
                VkCall::Dispatch([x, y, z]) => device.cmd_dispatch(cmd, x, y, z),
                VkCall::DispatchIndirect { buffer, offset } => device.cmd_dispatch_indirect(cmd, buffer, offset),
                VkCall::BindDescriptorSet { layout, set } => {
                    device.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, layout, 0, &[set], &[])
                }
                VkCall::PushConstants { layout, block } => {
                    device.cmd_push_constants(cmd, layout, block.stages, block.offset, &block.bytes())
                }
                VkCall::DrawMeshTasks([x, y, z]) => mesh.expect("checked above").cmd_draw_mesh_tasks(cmd, x, y, z),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::draw_ops::{ArgsRef, IndexSource};
    use super::*;
    use ash::vk::Handle;

    fn buf(n: u64) -> vk::Buffer {
        vk::Buffer::from_raw(n)
    }

    #[test]
    fn indexed_draw_binds_index_type_and_first_index_in_units() {
        let p = vk::Pipeline::from_raw(7);
        let res = OpResources { index: Some((BufferRange { buffer: buf(1), offset: 64, len: 400 }, IndexObject { count: 100, stride_word: 4 })), ..Default::default() };
        let op = GeomOp::DrawIndexed { index_count: 90, instance_count: 2, first_index: 10, vertex_offset: -3, index: IndexSource::Bound };
        assert_eq!(
            plan(&op, p, &res).unwrap(),
            [
                VkCall::BindPipeline(vk::PipelineBindPoint::GRAPHICS, p),
                VkCall::BindIndex(buf(1), 64, vk::IndexType::UINT32),
                VkCall::DrawIndexed { indices: 90, instances: 2, first_index: 10, vertex_offset: -3 },
            ]
        );
        let over = GeomOp::DrawIndexed { index_count: 91, instance_count: 1, first_index: 10, vertex_offset: 0, index: IndexSource::Bound };
        assert!(plan(&over, p, &res).is_err(), "original failure path: skip + log");
    }

    #[test]
    fn indirect_draws_and_barrier() {
        let p = vk::Pipeline::from_raw(7);
        let args = BufferRange { buffer: buf(2), offset: 256, len: 32 * 4 };
        let res = OpResources { args: Some(args), args_gpu_written: true, ..Default::default() };
        let op = GeomOp::DrawIndirect { args: ArgsRef::Object(9), offset: 64 };
        let calls = plan(&op, p, &res).unwrap();
        assert_eq!(calls[0], VkCall::IndirectBarrier);
        assert_eq!(calls[2], VkCall::DrawIndirect { buffer: buf(2), offset: 256 + 64 });
        assert!(calls[2].needs_rendering_scope());
        let idx = OpResources { index: Some((BufferRange { buffer: buf(3), offset: 0, len: 64 }, IndexObject { count: 32, stride_word: 2 })), ..res };
        let calls = plan(&GeomOp::DrawIndexedIndirect { args: ArgsRef::RawVa(1), offset: 32 }, p, &idx).unwrap();
        assert!(calls.contains(&VkCall::BindIndex(buf(3), 0, vk::IndexType::UINT16)));
        assert!(plan(&GeomOp::DrawIndirect { args: ArgsRef::Object(9), offset: 32 * 4 }, p, &res).is_err(), "range");
        let d = plan(&GeomOp::DispatchIndirect { args: ArgsRef::Object(9), offset: 12 }, p, &res).unwrap();
        assert_eq!(d[1], VkCall::BindPipeline(vk::PipelineBindPoint::COMPUTE, p));
        assert!(!d[2].needs_rendering_scope());
    }

    fn mesh_inputs(meshlets: u32) -> MeshDraw {
        let user: Vec<u32> = (0..9).map(|k| 0x100 + k).collect();
        let packed = super::super::mesh_draw::pack_push(&sv_shader::PushLayout {
            dwords: 10,
            fields: vec![
                sv_shader::PushField { name: "user".into(), at: 0, dwords: 9 },
                sv_shader::PushField { name: "meshlet_base".into(), at: 9, dwords: 1 },
            ],
        }, &user, &[(8, 1 << 28)], 0).unwrap();
        MeshDraw {
            layout: vk::PipelineLayout::from_raw(5),
            set: Some(vk::DescriptorSet::from_raw(6)),
            pushes: [
                Some(PushBlock::new(vk::ShaderStageFlags::MESH_EXT, 0, &packed.words).unwrap()),
                Some(PushBlock::new(vk::ShaderStageFlags::FRAGMENT, 40, &[7, 8]).unwrap()),
            ],
            meshlet_base_offset: 36,
            meshlets,
            max_groups_x: 65535,
            max_groups_total: 1 << 22,
        }
    }

    #[test]
    fn direct_index_auto_splits_by_total_limit_and_pushes_each_range_base() {
        let mut mesh = mesh_inputs(7);
        mesh.max_groups_x = 5;
        mesh.max_groups_total = 3;
        mesh.pushes[0].as_mut().unwrap().words[9] = 3;
        let resources = OpResources { mesh: Some(mesh), ..Default::default() };
        let calls = plan(&GeomOp::DirectIndexAuto { count: 1 }, vk::Pipeline::null(), &resources).unwrap();
        let mut base = None;
        let mut actual = vec![];
        for call in calls {
            match call {
                VkCall::PushConstants { block, .. } if block.stages == vk::ShaderStageFlags::MESH_EXT => {
                    base = Some(block.words[((mesh.meshlet_base_offset - block.offset) / 4) as usize]);
                }
                VkCall::DrawMeshTasks([x, 1, 1]) => actual.push((base.unwrap(), x)),
                _ => {}
            }
        }
        assert_eq!(actual, [(0, 3), (3, 3), (6, 1)]);
    }

    #[test]
    fn direct_index_auto_draws_m_mesh_groups() {
        let p = vk::Pipeline::from_raw(7);
        let error = plan(&GeomOp::DirectIndexAuto { count: 3 }, p, &OpResources::default()).unwrap_err();
        assert!(format!("{error:#}").contains("mesh pipeline inputs"), "no mesh pass: named refusal");
        // 70 meshlets: the title passes ceil(70/32) = 3 blocks; the draw launches 70 groups.
        let res = OpResources { mesh: Some(mesh_inputs(70)), ..Default::default() };
        let calls = plan(&GeomOp::DirectIndexAuto { count: 3 }, p, &res).unwrap();
        assert_eq!(calls[0], VkCall::BindPipeline(vk::PipelineBindPoint::GRAPHICS, p));
        assert_eq!(calls[1], VkCall::BindDescriptorSet { layout: vk::PipelineLayout::from_raw(5), set: vk::DescriptorSet::from_raw(6) });
        let VkCall::PushConstants { block, .. } = calls[2] else { panic!("{:?}", calls[2]) };
        assert_eq!((block.stages, block.offset, block.len), (vk::ShaderStageFlags::MESH_EXT, 0, 10));
        assert_eq!(&block.words[..10], &[0x100, 0x101, 0x102, 0x103, 0x104, 0x105, 0x106, 0x107, 0x108, 0]);
        assert!(matches!(calls[3], VkCall::PushConstants { block, .. } if block.stages == vk::ShaderStageFlags::FRAGMENT && block.offset == 40));
        assert_eq!(calls[4], VkCall::DrawMeshTasks([70, 1, 1]));
        assert_eq!(calls.len(), 5, "one vkCmdDrawMeshTasksEXT(M, 1, 1)");
        assert!(calls[4].needs_rendering_scope());
        // above maxMeshWorkGroupCount[0]: ranges with an explicit meshlet_base push
        let calls = plan(&GeomOp::DirectIndexAuto { count: 4096 }, p, &OpResources { mesh: Some(mesh_inputs(0x1_FFFF)), ..Default::default() }).unwrap();
        let draws: Vec<_> = calls.iter().filter(|c| matches!(c, VkCall::DrawMeshTasks(_))).collect();
        assert_eq!(draws, [&VkCall::DrawMeshTasks([65535, 1, 1]), &VkCall::DrawMeshTasks([65535, 1, 1]), &VkCall::DrawMeshTasks([1, 1, 1])]);
        let bases: Vec<u32> = calls.iter().filter_map(|c| match c {
            VkCall::PushConstants { block, .. } if block.offset == 36 && block.len == 1 => Some(block.words[0]),
            _ => None,
        }).collect();
        assert_eq!(bases, [65535, 131070]);
        assert!(plan(&GeomOp::DirectIndexAuto { count: 0 }, p, &OpResources { mesh: Some(mesh_inputs(0)), ..Default::default() }).is_err());
        let mut bad = mesh_inputs(4);
        bad.meshlet_base_offset = 40;
        assert!(plan(&GeomOp::DirectIndexAuto { count: 1 }, p, &OpResources { mesh: Some(bad), ..Default::default() }).is_err());
        let d = plan(&GeomOp::Dispatch { groups: [2, 1, 1] }, vk::Pipeline::null(), &OpResources::default()).unwrap();
        assert_eq!(d[1], VkCall::Dispatch([2, 1, 1]));
    }
}
