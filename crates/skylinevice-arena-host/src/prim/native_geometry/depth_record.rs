//! Job 65 ordinary mesh depth draws only. The 0-5136 material path still
//! needs its own descriptors. This receipt never establishes depth completion.
use super::{depth_batch::Batch, depth_reads, depth_target::Target, depth_techniques::Packet};
use crate::native_geometry::vk_record::{self, VkCall};
use crate::startup_effect_readiness::StageId;
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

pub(super) struct Recorded {
    pub(super) roots: usize,
    pub(super) draws: usize,
    pub(super) groups: u64,
    pub(super) omitted: usize,
}

fn omitted(stage: Option<StageId>, has_pipeline: bool) -> Result<&'static str> {
    if !has_pipeline {
        return Ok("missing pipeline");
    }
    ensure!(
        matches!(
            stage,
            Some(StageId {
                family: 0,
                ordinal: 5136
            })
        ),
        "ready depth pipeline lost its descriptor set {stage:?}"
    );
    Ok("missing 0-5136 material descriptors")
}

fn preflight(packets: &[Packet], batch: &Batch) -> Result<usize> {
    ensure!(
        batch.failed == 0,
        "depth command planning failed: {}",
        batch.describe()
    );
    let mut skipped = 0;
    let mut next = batch.plans.iter();
    let mut draws = 0;
    for (index, packet) in packets.iter().enumerate() {
        let Some(set) = batch.sets.set(index) else {
            let stage = packet.mesh.as_ref().map(|mesh| mesh.vertex_stage);
            let reason = omitted(stage, packet.pipeline.is_some()).with_context(|| {
                format!(
                    "packet {index} {} pass {}",
                    packet.plan.name, packet.plan.pass_ordinal
                )
            })?;
            let key = (stage, &packet.plan.name, packet.plan.pass_ordinal, reason);
            super::draw_break::skipped("job65 depth skipped", key, || {
                format!(
                    "packet={index} stage={stage:?} name={} pass={} reason={reason}",
                    packet.plan.name, packet.plan.pass_ordinal
                )
            });
            skipped += 1;
            continue;
        };
        let plan = next.next().context("missing indexed depth plan")?;
        ensure!(
            plan.index == index,
            "depth plan order changed at packet {index}"
        );
        let pipeline = packet
            .pipeline
            .as_ref()
            .context("missing planned pipeline")?;
        let layout = pipeline.layouts.pipeline_layout;
        // Only the direct mesh stream may run inside this rendering scope.
        for call in &plan.commands.calls {
            match call {
                VkCall::BindPipeline(vk::PipelineBindPoint::GRAPHICS, handle)
                    if *handle == pipeline.pipeline => {}
                VkCall::BindDescriptorSet { layout: l, set: s } if *l == layout && *s == set => {}
                VkCall::PushConstants { layout: l, .. } if *l == layout => {}
                VkCall::DrawMeshTasks(_) => draws += 1,
                _ => bail!("packet {index} contains an unsupported depth command {call:?}"),
            }
        }
    }
    ensure!(
        next.next().is_none() && skipped == batch.missing,
        "unmatched depth plans"
    );
    ensure!(draws != 0, "no ordinary mesh draws, omitted={skipped}");
    Ok(draws)
}

struct Rendering<'a>(&'a ash::Device, vk::CommandBuffer);

impl Drop for Rendering<'_> {
    fn drop(&mut self) {
        // SAFETY: constructed immediately after begin on the same live primary.
        unsafe { self.0.cmd_end_rendering(self.1) };
    }
}

pub(super) fn record(
    image: usize,
    rec: &mut Recording<'_>,
    instance: &ash::Instance,
    target: &Target,
    packets: &[Packet],
    batch: &Arc<Batch>,
) -> Result<Recorded> {
    ensure!(
        rec.dynamic_rendering,
        "depth primary lacks dynamic rendering"
    );
    ensure!(
        rec.command != vk::CommandBuffer::null(),
        "missing active depth primary"
    );
    let draws = preflight(packets, batch)?;
    let loader = ash::ext::mesh_shader::Device::new(instance, rec.device);
    // Keep descriptor pool, layouts, pipelines and buffer leases through
    // retirement, even if a later resource declaration fails.
    (rec.retain)(batch.clone())?;
    let roots = depth_reads::prepare(image, rec, packets, batch.plans.iter().map(|p| p.index))?;
    let binding = target.target.binding();
    sv_prim::startup_reader_chokes::prepare_tracked_depth_stencil(
        rec,
        image,
        *binding.image,
        binding.format,
        Arc::new(target.target.clone()),
    )?;
    let attachment = vk::RenderingAttachmentInfo::default()
        .image_view(*binding.view)
        .image_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::STORE);
    let info = vk::RenderingInfo::default()
        .render_area(vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: binding.extent,
        })
        .layer_count(1)
        .depth_attachment(&attachment)
        .stencil_attachment(&attachment);
    // SAFETY: the matching active primary is outside rendering at this job
    // boundary. The combined view and all resources are retained above.
    unsafe { rec.device.cmd_begin_rendering(rec.command, &info) };
    let scope = Rendering(rec.device, rec.command);
    for plan in &batch.plans {
        // SAFETY: direct mesh plans reference their own retained pipeline and
        // set, and the clipped rectangles were checked against this attachment.
        unsafe {
            rec.device
                .cmd_set_viewport(rec.command, 0, &[plan.viewport]);
            rec.device
                .cmd_set_scissor(rec.command, 0, &[plan.commands.scissor]);
            vk_record::execute(rec.device, Some(&loader), rec.command, &plan.commands.calls)?;
        }
    }
    drop(scope);
    if let Some(plan) = batch.plans.last() {
        crate::native_post::rsf_evidence::attachment(
            rec.key, rec.command, *binding.image, *binding.view,
            plan.commands.scissor, "job 65 mesh depth",
        );
    }
    Ok(Recorded {
        roots,
        draws,
        groups: batch.plans.iter().map(|p| p.commands.groups).sum(),
        omitted: batch.missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_pipeline_can_be_skipped_even_before_stage_resolution() {
        assert!(omitted(None, false).is_ok());
        let stage = StageId {
            family: 1,
            ordinal: 5136,
        };
        assert!(omitted(Some(stage), false).is_ok());
    }

    #[test]
    fn ready_pipeline_requires_a_set_except_for_verified_stage_0_5136() {
        assert!(
            omitted(
                Some(StageId {
                    family: 0,
                    ordinal: 5136
                }),
                true
            )
            .is_ok()
        );
        assert!(omitted(None, true).is_err());
        assert!(
            omitted(
                Some(StageId {
                    family: 1,
                    ordinal: 5136
                }),
                true
            )
            .is_err()
        );
        assert!(
            omitted(
                Some(StageId {
                    family: 0,
                    ordinal: 5135
                }),
                true
            )
            .is_err()
        );
    }
}
