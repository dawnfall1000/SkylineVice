//! Initial A and B of the scene tuple at 038389B7. These views share a
//! backing. Acquiring them establishes neither contents nor later tuple swaps.

use super::compute::ImageFacts;
use super::frame_contract::{PostFrame, PublicationKey, TargetRef};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::startup_scene_registry::SCENE_COLOR;
use sv_vkcore::vk_targets::AttachmentBinding;

pub(super) fn acquire(frame: &PostFrame, a: usize, b: usize) -> Result<(TargetRef, TargetRef)> {
    let scene = SCENE_COLOR
        .lock()
        .ok()
        .context("scene colour lock poisoned")?;
    let owner = scene
        .as_ref()
        .context("MissingPublication: scene colour pair")?;
    let primary = owner.color();
    let companion = owner.companion();
    check_publication(
        frame.state.selected_primary.publication.generation,
        owner.output_generation,
        [a, b],
        [primary.title, companion.title],
    )?;
    let publication = PublicationKey {
        device_epoch: frame.frame.device_epoch,
        owner_instance: 0x0423_6DAA,
        generation: owner.resource_publication().get(),
    };
    let [colour, storage] = pair_facts(
        &primary,
        &companion,
        owner.image_usage(),
        publication.generation,
    )?;
    let target = |token, facts: ImageFacts| TargetRef {
        engine_view_identity: token,
        backing_identity: std::ptr::from_ref(primary.image).addr(),
        publication,
        // SAFETY: SceneColorTarget creates a single optimal 2D image and two
        // identity-swizzled views. Only the companion restricts view usage.
        // The locked owner supplies both bindings, generation and strong lease.
        facts: unsafe { facts.attest() },
        lease: owner.lease(),
    };
    let pair = (target(a, colour), target(b, storage));
    pair.0.validate(frame.frame.device_epoch)?;
    pair.1.validate(frame.frame.device_epoch)?;
    Ok(pair)
}

fn check_publication(
    output: u64,
    published: u64,
    tokens: [usize; 2],
    titles: [usize; 2],
) -> Result<()> {
    ensure!(
        output != 0 && output == published,
        "GenerationChanged: scene colour output {published}, selected output {output}"
    );
    ensure!(
        !tokens.contains(&0) && tokens[0] != tokens[1] && tokens == titles,
        "MissingPublication: BF1A3A0/BF1A3A8 {tokens:#x?}, published {titles:#x?}"
    );
    Ok(())
}

fn pair_facts(
    primary: &AttachmentBinding<'_>,
    companion: &AttachmentBinding<'_>,
    usage: vk::ImageUsageFlags,
    generation: u64,
) -> Result<[ImageFacts; 2]> {
    ensure!(
        primary.image == companion.image
            && primary.view != companion.view
            && primary.extent == companion.extent
            && primary.extent.width != 0
            && primary.extent.height != 0
            && usage.contains(
                vk::ImageUsageFlags::COLOR_ATTACHMENT
                    | vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::STORAGE
            ),
        "scene colour and writable companion require distinct views of one sampled/storage attachment"
    );
    for view in [primary, companion] {
        let range = view.range;
        ensure!(
            view.format == vk::Format::R16G16B16A16_SFLOAT
                && view.samples == vk::SampleCountFlags::TYPE_1
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_mip_level == 0
                && range.level_count == 1
                && range.base_array_layer == 0
                && range.layer_count == 1,
            "unexpected scene colour view {:#x} format or range",
            view.title
        );
    }
    let colour = ImageFacts {
        image: *primary.image,
        view: *primary.view,
        image_type: vk::ImageType::TYPE_2D,
        view_type: vk::ImageViewType::TYPE_2D,
        view_format: primary.format,
        extent: vk::Extent3D {
            width: primary.extent.width,
            height: primary.extent.height,
            depth: 1,
        },
        mips: 1,
        layers: 1,
        samples: primary.samples,
        tiling: vk::ImageTiling::OPTIMAL,
        usage,
        view_usage: usage,
        components: vk::ComponentMapping::default(),
        view_range: primary.range,
        allocation_generation: generation,
    };
    Ok([
        colour,
        ImageFacts {
            view: *companion.view,
            view_range: companion.range,
            view_usage: vk::ImageUsageFlags::STORAGE,
            ..colour
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_vkcore::vk_targets::StartupClear;

    #[test]
    fn both_tokens_must_match_the_same_current_publication_in_order() {
        let current = [10, 11];
        assert!(check_publication(7, 7, current, current).is_ok());
        assert!(check_publication(8, 7, current, current).is_err());
        for tokens in [[11, 10], [10, 12], [12, 11]] {
            assert!(check_publication(7, 7, tokens, current).is_err());
        }
        for tokens in [[0, 11], [10, 0], [10, 10]] {
            assert!(check_publication(7, 7, tokens, tokens).is_err());
        }
    }

    #[test]
    fn companion_shares_the_allocation_but_only_allows_storage() {
        let primary = AttachmentBinding {
            image: &vk::Image::from_raw(1),
            view: &vk::ImageView::from_raw(2),
            title: 10,
            extent: vk::Extent2D {
                width: 2560,
                height: 1440,
            },
            format: vk::Format::R16G16B16A16_SFLOAT,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        let mut companion = AttachmentBinding {
            title: 11,
            view: &vk::ImageView::from_raw(3),
            ..primary
        };
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::SAMPLED
            | vk::ImageUsageFlags::TRANSFER_SRC
            | vk::ImageUsageFlags::STORAGE;
        let [a, b] = pair_facts(&primary, &companion, usage, 37).unwrap();
        assert_eq!(a.allocation_generation, 37);
        assert_eq!(b.allocation_generation, 37);
        assert_eq!(a.image, b.image);
        assert_eq!(a.view_usage, usage);
        assert_eq!(b.usage, usage);
        assert_eq!(b.view_usage, vk::ImageUsageFlags::STORAGE);
        let other = vk::Image::from_raw(4);
        companion.image = &other;
        assert!(pair_facts(&primary, &companion, usage, 37).is_err());
        companion.image = primary.image;
        companion.range.base_mip_level = 1;
        assert!(pair_facts(&primary, &companion, usage, 37).is_err());
        companion.range = primary.range;
        companion.view = primary.view;
        assert!(pair_facts(&primary, &companion, usage, 37).is_err());
    }
}
