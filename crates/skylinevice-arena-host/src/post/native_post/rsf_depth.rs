//! PO-13 input +08 (038420D7/FD) holds the depth record from BF1A428.
//! Attachment 5 retains the texfamily image and its separate sampled view.
//! Acquisition alone does not establish a write, layout or provider-compatible format.

use super::rsf_inputs::Source;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::startup_scene_registry::{PublishedSceneAttachment, SCENE_ATTACHMENTS};

pub(super) fn acquire(token: usize, output_generation: u64) -> Result<Source> {
    let owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    let owner = owners[5].as_ref().context("MissingPublication: BF1A428 scene depth attachment 5")?;
    from_owner(owner, token, output_generation)
}

fn from_owner(owner: &PublishedSceneAttachment, token: usize, output_generation: u64) -> Result<Source> {
    ensure!(
        owner.generation == output_generation,
        "GenerationChanged: BF1A428 depth generation {}, output {output_generation}",
        owner.generation
    );
    let target = &owner.target;
    ensure!(target.is_engine_record(), "BF1A428 depth has no adopted engine record");
    let attachment = target.binding();
    let sample = target.sample_binding()?;
    ensure!(
        token != 0 && attachment.title == token && sample.title == token,
        "MissingPublication: BF1A428 record {token:#x}, attachment {:#x}, sample {:#x}",
        attachment.title, sample.title
    );
    let usage = target.image_usage();
    ensure!(
        *sample.image != vk::Image::null() && sample.image == attachment.image
            && *attachment.view != vk::ImageView::null() && *sample.view != vk::ImageView::null()
            && sample.view != attachment.view && usage.contains(vk::ImageUsageFlags::SAMPLED),
        "BF1A428 record {token:#x} has no distinct sampled view of the attachment image"
    );

    // Both bindings expose the attachment spec. For D32S8, adopt_texfamily_scene_depth
    // checked the actual sampled view's DEPTH-only aspect before publishing this record.
    let r = sample.range;
    let depth = vk::ImageAspectFlags::DEPTH;
    let aspect_ok = match sample.format {
        vk::Format::D32_SFLOAT_S8_UINT => {
            r.aspect_mask == depth || r.aspect_mask == (depth | vk::ImageAspectFlags::STENCIL)
        }
        vk::Format::D32_SFLOAT => r.aspect_mask == depth,
        vk::Format::R32_SFLOAT => r.aspect_mask == vk::ImageAspectFlags::COLOR,
        _ => false,
    };
    ensure!(
        aspect_ok && sample.samples == vk::SampleCountFlags::TYPE_1
            && sample.extent.width != 0 && sample.extent.height != 0
            && r.base_mip_level == 0 && r.level_count == 1
            && r.base_array_layer == 0 && r.layer_count == 1,
        "BF1A428 record {token:#x} unsupported depth {:?} {:?} {:?} {:?}",
        sample.format, sample.extent, sample.samples, r
    );
    Ok(Source {
        image: *sample.image,
        view: *sample.view,
        format: sample.format,
        extent: sample.extent,
        usage,
        generation: owner.generation,
        token,
        lease: target.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;
    use sv_vkcore::startup_targets::{RecordSceneAttachment, SceneAttachment};
    use sv_vkcore::vk_targets::{AttachmentSpec, StartupClear};

    fn fixture(edit: impl FnOnce(&mut RecordSceneAttachment)) -> PublishedSceneAttachment {
        let mut record = RecordSceneAttachment {
            record: 0x7123_4560,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            sample_view: vk::ImageView::from_raw(3),
            spec: AttachmentSpec {
                extent: vk::Extent2D { width: 2560, height: 1440 },
                format: vk::Format::D32_SFLOAT_S8_UINT,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                samples: vk::SampleCountFlags::TYPE_1,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
                    .level_count(1)
                    .layer_count(1),
                clear: StartupClear::Depth(0.0),
            },
            keep: Arc::new(()),
        };
        edit(&mut record);
        PublishedSceneAttachment::new(7, [0; 14], SceneAttachment::from_record(record))
    }

    #[test]
    fn preserves_combined_format_and_retains_sample_owner() {
        let owner = fixture(|_| {});
        let weak = Arc::downgrade(&owner.target);
        let source = from_owner(&owner, 0x7123_4560, 7).unwrap();
        drop(owner);
        assert_eq!(source.format, vk::Format::D32_SFLOAT_S8_UINT);
        assert_eq!(source.view.as_raw(), 3);
        assert!(weak.upgrade().is_some());
        drop(source);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn direct_formats_require_the_matching_aspect() {
        for (format, aspect) in [
            (vk::Format::D32_SFLOAT, vk::ImageAspectFlags::DEPTH),
            (vk::Format::R32_SFLOAT, vk::ImageAspectFlags::COLOR),
        ] {
            let owner = fixture(|r| {
                r.spec.format = format;
                r.spec.range.aspect_mask = aspect;
            });
            assert!(from_owner(&owner, 0x7123_4560, 7).is_ok());
            assert!(from_owner(&fixture(|r| r.spec.format = format), 0x7123_4560, 7).is_err());
        }
    }

    #[test]
    fn rejects_stale_records_invalid_views_and_unsupported_ranges() {
        let owner = fixture(|_| {});
        assert!(from_owner(&owner, 0x7123_4560, 8).is_err());
        assert!(from_owner(&owner, 0x7123_4568, 7).is_err());
        assert!(from_owner(&fixture(|r| r.record = 0), 0, 7).is_err());
        for bad in [
            fixture(|r| r.sample_view = r.view),
            fixture(|r| r.sample_view = vk::ImageView::null()),
            fixture(|r| r.spec.usage = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT),
            fixture(|r| r.spec.range.aspect_mask = vk::ImageAspectFlags::STENCIL),
            fixture(|r| r.spec.samples = vk::SampleCountFlags::TYPE_4),
            fixture(|r| r.spec.range.layer_count = 2),
            fixture(|r| r.spec.range.base_mip_level = 1),
        ] {
            assert!(from_owner(&bad, 0x7123_4560, 7).is_err());
        }
    }
}
