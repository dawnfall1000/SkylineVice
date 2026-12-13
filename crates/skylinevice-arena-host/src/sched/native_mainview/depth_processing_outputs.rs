//! CS280 receives the published storage token (including 0x0BF1A430).
//! Resolve it under the publication lock without dereferencing a guest record.
use crate::startup_reader_chokes::{ImageRole, NativeBinding};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::startup_scene_registry::{SCENE_TARGETS, scene_extent};
use sv_vkcore::{vk_formats::engine_format_to_vk, vk_targets::AttachmentBinding};

fn validate(
    fields: &[u8; 14],
    usage: u32,
    primary: &AttachmentBinding<'_>,
    storage: &AttachmentBinding<'_>,
) -> Result<()> {
    // AttachmentBinding has no effective usage field. SceneTarget::describe
    // creates STORAGE-only companions for color recipes 0x88 and 0xA8.
    // The depth recipes instead publish a sampled companion.
    ensure!(
        matches!(usage, 0x88 | 0xa8),
        "scene companion is not storage: usage {usage:#x}"
    );
    let expected = engine_format_to_vk(fields[7], 0).context("unknown scene output format")?;
    let extent = scene_extent(fields);
    ensure!(
        extent.width > 0
            && extent.height > 0
            && fields[4..7] == [1, 0, 1]
            && fields[9] == 0
            && fields[10] == 1,
        "invalid scene output dimensions"
    );
    ensure!(
        *primary.image != vk::Image::null()
            && primary.image == storage.image
            && *primary.view != vk::ImageView::null()
            && *storage.view != vk::ImageView::null()
            && primary.view != storage.view,
        "scene companion backing or view mismatch"
    );
    for v in [primary, storage] {
        let r = v.range;
        ensure!(
            v.format == expected.format
                && v.extent == extent
                && v.samples == vk::SampleCountFlags::TYPE_1
                && r.aspect_mask == vk::ImageAspectFlags::COLOR
                && r.base_mip_level == 0
                && r.level_count == 1
                && r.base_array_layer == 0
                && r.layer_count == 1,
            "scene output expected {:?} {extent:?}, got {:?} {:?} {r:?}",
            expected.format,
            v.format,
            v.extent
        );
    }
    Ok(())
}

pub(super) fn acquire(token: usize) -> Result<Option<NativeBinding>> {
    if token == 0 {
        return Ok(None);
    }
    let owners = SCENE_TARGETS
        .lock()
        .ok()
        .context("scene registry poisoned")?;
    let mut matches = owners
        .iter()
        .flatten()
        .filter(|o| o.publication[1] == token);
    let Some(owner) = matches.next() else {
        return Ok(None);
    };
    ensure!(
        matches.next().is_none()
            && !owners
                .iter()
                .flatten()
                .any(|o| o.publication[0] == token || o.publication[2] == token),
        "ambiguous scene storage token {token:#x}"
    );
    let [target] = owner.target.targets() else {
        anyhow::bail!("scene companion {token:#x} requires one published target");
    };
    let primary = target.primary();
    let storage = target.companion();
    ensure!(
        primary.title != 0 && primary.title == owner.publication[0] && storage.title == token,
        "stale scene storage publication {token:#x}"
    );
    validate(&owner.inputs.0, owner.inputs.1, &primary, &storage)
        .with_context(|| format!("scene storage token {token:#x}"))?;
    Ok(Some(NativeBinding::Image {
        owner: "depth processing scene output",
        // Non-attachment carrier. The descriptor and access are storage only.
        role: ImageRole::Sampled,
        image: *storage.image,
        view: *storage.view,
        format: storage.format,
        range: storage.range,
        extent: vk::Extent3D {
            width: storage.extent.width,
            height: storage.extent.height,
            depth: 1,
        },
        usage: vk::ImageUsageFlags::STORAGE,
        dimensions: (1, 1),
        clear: None,
        lease: owner.target.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_vkcore::vk_targets::StartupClear;

    #[test]
    fn storage_requires_the_published_color_plane() {
        let fields = [64, 0, 32, 0, 1, 0, 1, 0x29, 0xff, 0, 1, 0, 0, 0x10];
        let image = vk::Image::from_raw(1);
        let other = vk::Image::from_raw(2);
        let views = [vk::ImageView::from_raw(3), vk::ImageView::from_raw(4)];
        let view = |i: usize| AttachmentBinding {
            title: i + 1,
            image: &image,
            view: &views[i],
            extent: scene_extent(&fields),
            format: vk::Format::R32_SFLOAT,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        let p = view(0);
        let mut s = view(1);
        assert!(validate(&fields, 0x88, &p, &s).is_ok());
        assert!(validate(&fields, 0x48, &p, &s).is_err());
        assert!(validate(&fields, 0x88, &p, &p).is_err());
        s.image = &other;
        assert!(validate(&fields, 0x88, &p, &s).is_err());
        s = view(1);
        s.format = vk::Format::R32_UINT;
        assert!(validate(&fields, 0x88, &p, &s).is_err());
        s = view(1);
        s.range.base_mip_level = 1;
        assert!(validate(&fields, 0x88, &p, &s).is_err());
        s = view(1);
        s.range.layer_count = 2;
        assert!(validate(&fields, 0x88, &p, &s).is_err());
    }
}
