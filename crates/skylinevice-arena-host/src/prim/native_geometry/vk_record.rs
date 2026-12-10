//! Vulkan realisation of a [`GeomOp`] (S4 2.3), in two steps:
//! [`plan`] maps the op and its resolved resources to plain Vulkan calls (pure, tested),
//! [`execute`] issues them on a command buffer of the current range segment.
//!
//! Descriptor sets and push constants come from the S3 snapshot of the op's domain and
//! are bound by the caller before `execute`; dynamic state (viewport, scissor, stencil
//! reference, blend constants) likewise. Draws must be inside the rendering scope of
//! their target set; dispatches and their indirect barrier must be outside it.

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
}

impl VkCall {
    /// Whether the call must be recorded inside a dynamic-rendering scope.
    pub(crate) fn needs_rendering_scope(&self) -> bool {
        matches!(self, VkCall::Draw { .. } | VkCall::DrawIndexed { .. } | VkCall::DrawIndirect { .. } | VkCall::DrawIndexedIndirect { .. })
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
            bail!("DrawRetailDirectIndexAuto({count}) is a meshlet group count (S4 Q4 open): no Vulkan mapping yet")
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

/// Issues planned calls (one draw per op: no multi-draw).
///
/// # Safety
/// `cmd` is recording, outside/inside a rendering scope as [`VkCall::needs_rendering_scope`]
/// requires, with descriptor sets, push constants and dynamic state already bound.
pub(crate) unsafe fn execute(device: &ash::Device, cmd: vk::CommandBuffer, calls: &[VkCall]) {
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
            }
        }
    }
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

    #[test]
    fn direct_index_auto_is_refused_until_q4() {
        let error = plan(&GeomOp::DirectIndexAuto { count: 3 }, vk::Pipeline::null(), &OpResources::default()).unwrap_err();
        assert!(format!("{error:#}").contains("Q4"));
        let d = plan(&GeomOp::Dispatch { groups: [2, 1, 1] }, vk::Pipeline::null(), &OpResources::default()).unwrap();
        assert_eq!(d[1], VkCall::Dispatch([2, 1, 1]));
    }
}
