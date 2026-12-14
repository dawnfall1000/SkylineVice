//! Job 65 direct mesh draws. The packet and descriptor owner retain the
//! resources referenced by these calls. The rendering scope owns the viewport.
use super::depth_techniques::Packet;
use crate::native_geometry::{
    draw_ops::GeomOp,
    mesh_draw,
    vk_record::{self, OpResources, VkCall},
    world_scissor::ScissorRect,
};
use crate::vk_device::MeshShaderCaps;
use anyhow::{Context, Result, ensure};
use ash::vk;

pub(super) struct Commands {
    pub(super) calls: Vec<VkCall>,
    pub(super) scissor: vk::Rect2D,
    pub(super) groups: u64,
}

// 0012A400..0012A47F uses offset and size. Clip endpoints independently
// after widening so a large positive size cannot wrap the right or bottom edge.
fn clip(rect: ScissorRect, extent: vk::Extent2D) -> Result<vk::Rect2D> {
    fn axis(origin: i32, size: i32, limit: u32) -> Result<(i32, u32)> {
        ensure!(size >= 0, "negative depth scissor size {size}");
        let limit = i64::from(limit);
        let start = i64::from(origin).clamp(0, limit);
        let end = (i64::from(origin) + i64::from(size)).clamp(start, limit);
        // Vulkan requires offset + extent to fit in signed 32 bits.
        ensure!(end <= i64::from(i32::MAX), "depth scissor endpoint {end} overflows");
        Ok((start as i32, (end - start) as u32))
    }
    let (x, width) = axis(rect.x, rect.width, extent.width)?;
    let (y, height) = axis(rect.y, rect.height, extent.height)?;
    Ok(vk::Rect2D {
        offset: vk::Offset2D { x, y },
        extent: vk::Extent2D { width, height },
    })
}

pub(super) fn plan(
    packet: &Packet,
    set: vk::DescriptorSet,
    caps: &MeshShaderCaps,
    extent: vk::Extent2D,
) -> Result<Commands> {
    plan_instances(packet, set, caps, extent, 1)
}

fn instance_groups(meshlets: u32, instances: u32) -> Result<u32> {
    ensure!(meshlets != 0 && instances != 0, "empty instanced mesh dispatch");
    meshlets.checked_mul(instances).context("instanced mesh group count overflow")
}

pub(super) fn plan_instances(
    packet: &Packet,
    set: vk::DescriptorSet,
    caps: &MeshShaderCaps,
    extent: vk::Extent2D,
    instances: u32,
) -> Result<Commands> {
    let scissor = clip(packet.scissor.context("missing depth scissor")?, extent)?;
    let pipeline = packet.pipeline.as_ref().context("missing depth pipeline")?;
    let storage = packet.storage.as_ref().context("missing depth storage")?;
    let program = packet.program.as_ref().context("missing depth program")?;
    let mesh = packet.mesh.as_ref().context("missing depth mesh")?;
    ensure!(set != vk::DescriptorSet::null(), "missing depth descriptor set");
    let mut inputs = mesh_draw::draw_inputs(
        &storage.plan,
        pipeline,
        Some(set),
        &storage.push,
        &program.pass,
        &mesh.header,
        caps,
    )?;
    // VS112 PC60..70 reads M from the unchanged header. PCD4..144
    // divides the flattened workgroup ID by M for instance and meshlet.
    inputs.meshlets = instance_groups(inputs.meshlets, instances)?;
    let count = if instances == 1 {
        mesh.blocks
    } else {
        ensure!(
            packet.plan.name == "standard_inst_dynamictint"
                && packet.plan.pass_ordinal == 19
                && mesh.vertex_stage.family == 0 && mesh.vertex_stage.ordinal == 112
                && mesh.fragment_stage.is_some_and(|s| s.family == 1 && s.ordinal == 203),
            "unverified instanced shader pair {:?} {:?}", mesh.vertex_stage, mesh.fragment_stage
        );
        inputs.meshlets.div_ceil(32)
    };
    let calls = vk_record::plan(
        &GeomOp::DirectIndexAuto { count },
        pipeline.pipeline,
        &OpResources { mesh: Some(inputs), ..Default::default() },
    )?;
    let groups = calls.iter().filter_map(|call| match call {
        VkCall::DrawMeshTasks([x, y, z]) => Some(u64::from(*x) * u64::from(*y) * u64::from(*z)),
        _ => None,
    }).sum();
    Ok(Commands { calls, scissor, groups })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_commands_flatten_instances_before_group_splitting() -> Result<()> {
        assert_eq!(instance_groups(33, 1)?, 33);
        assert_eq!(instance_groups(1, 6)?, 6);
        assert_eq!(instance_groups(33, 6)?, 198);
        assert!(instance_groups(0, 6).is_err());
        assert!(instance_groups(33, 0).is_err());
        assert!(instance_groups(u32::MAX, 2).is_err());
        Ok(())
    }

    #[test]
    fn depth_scissor_clips_wide_endpoints_and_preserves_empty_intersections() -> Result<()> {
        let extent = vk::Extent2D { width: 1280, height: 720 };
        let rect = ScissorRect { x: -7, y: 8, width: 50, height: i32::MAX };
        let area = clip(rect, extent)?;
        assert_eq!(area.offset, vk::Offset2D { x: 0, y: 8 });
        assert_eq!(area.extent, vk::Extent2D { width: 43, height: 712 });

        let outside = ScissorRect { x: i32::MAX, y: -30, width: 100, height: 20 };
        let empty = clip(outside, extent)?;
        assert_eq!(empty.offset, vk::Offset2D { x: 1280, y: 0 });
        assert_eq!(empty.extent, vk::Extent2D::default());
        assert_eq!(clip(ScissorRect { height: 0, ..rect }, extent)?.extent.height, 0);
        assert!(clip(ScissorRect { width: -1, ..rect }, extent).is_err());
        assert!(clip(outside, vk::Extent2D { width: u32::MAX, ..extent }).is_err());
        Ok(())
    }
}
