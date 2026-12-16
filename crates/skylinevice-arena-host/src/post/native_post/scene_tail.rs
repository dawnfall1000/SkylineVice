//! PO-25 row 171 uses the primary colour views of the two scene tail targets.
//! The caller supplies the token saved at the engine read, including the earlier
//! [rsp+50] save for A. These native view tokens are opaque to post processing.

use super::compute::ImageFacts;
use super::frame_contract::{PostFrame, PublicationKey, TargetRef};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::startup_scene_registry::SCENE_TARGETS;
use sv_vkcore::vk_targets::AttachmentBinding;

pub(super) fn acquire(frame: &PostFrame, index: usize, token: usize) -> Result<TargetRef> {
    let owner_instance = match index {
        17 => sv_core::sym!("CreateRetailSceneTailPrimaryColorTarget") as u64,
        18 => sv_core::sym!("CreateRetailSceneTailSecondColorTarget") as u64,
        _ => bail!("scene {index} is not a scene tail colour target"),
    };
    let owners = SCENE_TARGETS.lock().ok().context("scene target registry poisoned")?;
    let owner = owners[index].as_ref()
        .with_context(|| format!("MissingPublication: scene {index} colour target"))?;
    let [target] = owner.target.targets() else {
        bail!("MissingPublication: expected a single scene {index} colour target");
    };
    let primary = target.primary();
    let generation = owner.resource_publication().get();
    check_publication(
        frame.state.selected_primary.publication.generation,
        owner.output_generation,
        token,
        owner.publication[0],
        primary.title,
    )?;
    let facts = primary_facts(&primary, &owner.inputs.0, owner.inputs.1, generation)
        .with_context(|| format!("scene {index} primary colour view {token:#x}"))?;
    let binding = TargetRef {
        engine_view_identity: token,
        backing_identity: std::ptr::from_ref(primary.image).addr(),
        publication: PublicationKey {
            device_epoch: frame.frame.device_epoch,
            owner_instance,
            generation,
        },
        // SAFETY: SceneTarget::describe and ::create for both tail formats
        // restrict the primary view to colour and sampling. The same locked
        // publication supplies the creation fields, handles and strong lease.
        facts: unsafe { facts.attest() },
        lease: owner.target.clone(),
    };
    binding.validate(frame.frame.device_epoch)?;
    Ok(binding)
}

/// 0384C364 resize B is the storage view of the same scene colour as A.
pub(super) fn companion(frame: &PostFrame, token: usize, saved: &TargetRef) -> Result<TargetRef> {
    let owners = SCENE_TARGETS.lock().ok().context("scene target registry poisoned")?;
    let owner = owners[17].as_ref().context("MissingPublication: scene 17")?;
    let [target] = owner.target.targets() else {
        bail!("MissingPublication: expected a single scene 17 colour target");
    };
    let view = target.companion();
    check_publication(
        frame.state.selected_primary.publication.generation,
        owner.output_generation,
        token,
        owner.publication[1],
        view.title,
    )?;
    let mut facts = *saved.facts.fact();
    ensure!(
        saved.publication.generation == owner.resource_publication().get()
            && facts.image == *view.image && saved.engine_view_identity == owner.publication[0],
        "GenerationChanged: staging A/B scene 17"
    );
    facts.view = *view.view;
    facts.view_usage = vk::ImageUsageFlags::STORAGE;
    facts.view_range = view.range;
    let binding = TargetRef {
        engine_view_identity: token,
        // SAFETY: the locked scene owner created this storage-only companion on A.
        facts: unsafe { facts.attest() },
        ..saved.clone()
    };
    binding.validate(frame.frame.device_epoch)?;
    Ok(binding)
}

fn check_publication(output: u64, published: u64, token: usize, cell: usize, title: usize) -> Result<()> {
    ensure!(
        output == published,
        "GenerationChanged: scene colour output {published}, selected output {output}"
    );
    ensure!(
        token != 0 && token == cell && token == title,
        "MissingPublication: scene colour token {token:#x}, published {cell:#x}, primary {title:#x}"
    );
    Ok(())
}

fn primary_facts(
    primary: &AttachmentBinding<'_>,
    fields: &[u8; 14],
    usage: u32,
    generation: u64,
) -> Result<ImageFacts> {
    let format = match fields[7] {
        0x18 => vk::Format::A2B10G10R10_UNORM_PACK32,
        0x1a => vk::Format::B10G11R11_UFLOAT_PACK32,
        other => bail!("unsupported scene tail colour format {other:#x}"),
    };
    let width = u32::from(u16::from_le_bytes([fields[0], fields[1]]));
    let height = u32::from(u16::from_le_bytes([fields[2], fields[3]]));
    let range = primary.range;
    ensure!(
        primary.format == format && usage == 0xa8
            && width > 0 && height > 0
            && primary.extent.width == width && primary.extent.height == height
            && primary.samples == vk::SampleCountFlags::TYPE_1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0 && range.level_count == 1
            && range.base_array_layer == 0 && range.layer_count == 1,
        "scene colour primary view disagrees with the tail allocation"
    );
    let view_usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
    Ok(ImageFacts {
        image: *primary.image,
        view: *primary.view,
        image_type: vk::ImageType::TYPE_2D,
        view_type: vk::ImageViewType::TYPE_2D,
        view_format: primary.format,
        extent: vk::Extent3D { width, height, depth: 1 },
        mips: 1,
        layers: 1,
        samples: primary.samples,
        tiling: vk::ImageTiling::OPTIMAL,
        usage: view_usage | vk::ImageUsageFlags::STORAGE,
        view_usage,
        components: vk::ComponentMapping::default(),
        view_range: range,
        allocation_generation: generation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_vkcore::vk_targets::StartupClear;

    #[test]
    fn saved_token_must_match_both_primary_identities_and_the_current_output() {
        assert!(check_publication(7, 7, 10, 10, 10).is_ok());
        assert!(check_publication(8, 7, 10, 10, 10).is_err());
        assert!(check_publication(7, 7, 0, 0, 0).is_err());
        assert!(check_publication(7, 7, 10, 11, 10).is_err());
        assert!(check_publication(7, 7, 10, 10, 11).is_err());
    }

    #[test]
    fn tail_formats_preserve_the_restricted_primary_view() {
        let mut fields = [0, 10, 160, 5, 1, 0, 1, 0x18, 0xff, 0, 1, 0, 0, 0x10];
        let mut primary = AttachmentBinding {
            image: &vk::Image::from_raw(1),
            view: &vk::ImageView::from_raw(2),
            title: 10,
            extent: vk::Extent2D { width: 2560, height: 1440 },
            format: vk::Format::A2B10G10R10_UNORM_PACK32,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        let facts = primary_facts(&primary, &fields, 0xa8, 37).unwrap();
        assert_eq!(facts.allocation_generation, 37);
        assert_eq!(facts.image, *primary.image);
        assert_eq!(facts.view, *primary.view);
        assert_eq!(facts.view_usage, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED);
        assert_eq!(facts.usage, facts.view_usage | vk::ImageUsageFlags::STORAGE);
        assert!(primary_facts(&primary, &fields, 0x88, 37).is_err());
        fields[7] = 0x1a;
        assert!(primary_facts(&primary, &fields, 0xa8, 37).is_err());
        primary.format = vk::Format::B10G11R11_UFLOAT_PACK32;
        assert!(primary_facts(&primary, &fields, 0xa8, 37).is_ok());
        primary.range.base_mip_level = 1;
        assert!(primary_facts(&primary, &fields, 0xa8, 37).is_err());
        primary.range.base_mip_level = 0;
        primary.extent.height = 1441;
        assert!(primary_facts(&primary, &fields, 0xa8, 37).is_err());
    }
}
