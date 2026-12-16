//! Comparison representation of the engine-selected White2d constant.
//! The real 00470036 depth wrapper always keeps its own allocation.
use super::*;
use crate::{
    startup_reader_chokes as chokes,
    startup_targets::StartupClear,
    vk_targets::{AttachmentSpec, OwnedAttachment},
};
use sv_frame::resource_access::{AccessState, AspectClass, SubRange};
use sv_prim::startup_default_cells::DefaultKind;

const DEPTH: u32 = 0x36d8_d85f;

fn spec(extent: [u32; 2]) -> AttachmentSpec {
    AttachmentSpec {
        extent: vk::Extent2D {
            width: extent[0],
            height: extent[1],
        },
        format: vk::Format::D32_SFLOAT,
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
        samples: vk::SampleCountFlags::TYPE_1,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::DEPTH)
            .layer_count(1)
            .level_count(1),
        clear: StartupClear::Depth(1.0),
    }
}

fn selected(links: &[StageLinks]) -> bool {
    links
        .iter()
        .any(|stage| matches!(stage.get("USER[2]+0x460"), Some((Table::B, _, Some(DEPTH)))))
}

pub(super) fn prepare(
    t: &dyn TitleRead,
    image: usize,
    key: FrameGeneration,
    links: &[StageLinks],
    sources: &mut BTreeMap<u32, Source>,
) -> Result<()> {
    if !selected(links) || t.u64(Addr::Global(CASCADE_DEPTH_WRAPPER))? != 0 {
        return Ok(());
    }
    let Some(Source::Scene(input)) = sources.get_mut(&DEPTH) else {
        bail!("missing reveal white depth input")
    };
    ensure!(
        DefaultKind::White2d.cell() == OPTIONAL_CONTEXT_IMAGE as usize
            && input.engine_backing == t.u64(Addr::Global(OPTIONAL_CONTEXT_IMAGE))?
            && input.range.aspect_mask == vk::ImageAspectFlags::COLOR
            && input.range.level_count == 1
            && input.range.layer_count == 1
            && input.range.base_mip_level == 0,
        "reveal white default changed backing or range"
    );
    let spec = spec(input.backing_extent);
    let target = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("white depth renderer")?;
        // SAFETY: the live pool owns this instance/device pair. The access
        // tracker and all sampled descriptors retain the attachment.
        Arc::new(unsafe {
            OwnedAttachment::create_with_view_usage(
                &pool.owner.instance,
                pool.physical,
                &pool.device,
                spec,
                vk::ImageUsageFlags::SAMPLED,
            )
        }?)
    };
    let lease: chokes::Lease = target.clone();
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key) && rec.command != vk::CommandBuffer::null(),
            "reveal white depth frame changed"
        );
        chokes::apply_image_discard(
            rec,
            image,
            target.image,
            spec.format,
            Some((1, 1)),
            SubRange {
                mip0: 0,
                mips: 1,
                layer0: 0,
                layers: 1,
                aspect: AspectClass::DepthStencil,
            },
            AccessState {
                layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                stage: vk::PipelineStageFlags2::CLEAR,
                access: vk::AccessFlags2::TRANSFER_WRITE,
            },
            &lease,
        )?;
        // SAFETY: the transfer destination owns this full depth subresource.
        unsafe {
            rec.device.cmd_clear_depth_stencil_image(
                rec.command,
                target.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
                &[spec.range],
            )
        };
        Ok(())
    })?;
    super::super::log_once("reveal-white-depth", || {
        format!(
            "MV-09 36D8D85F White2d {:#x} {:?} -> D32 comparison clear {:?} {key:?}",
            input.engine_backing, input.format, target.image
        )
    });
    *input = ImageInput {
        engine_backing: input.engine_backing,
        publication: input.publication,
        image: target.image,
        view: target.view,
        format: spec.format,
        usage: spec.usage,
        range: spec.range,
        total_mips: 1,
        total_layers: 1,
        backing_extent: input.backing_extent,
        lease,
    };
    input.validate()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_auxiliary_depth_at_the_reveal_path_uses_white_comparison() {
        let mut stage = StageLinks::new();
        for (table, hash, expected) in [
            (Table::B, DEPTH, true),
            (Table::A, DEPTH, false),
            (Table::B, 0x814466d0, false),
        ] {
            stage.insert("USER[2]+0x460".into(), (table, 486, Some(hash)));
            assert_eq!(selected(std::slice::from_ref(&stage)), expected);
        }
        let s = spec([4, 4]);
        assert_eq!(s.range.aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!(s.clear, StartupClear::Depth(1.0));
        assert_eq!(s.extent.width, 4);
    }
}
