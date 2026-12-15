//! CS289 writes the scene-26 companion. CS2705 later samples the primary.
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{ImageRole, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::startup_scene_registry::{SCENE_TARGETS, scene_extent};
use sv_prim::startup_prim_keyedtarget as keyed;
use sv_vkcore::vk_targets::AttachmentBinding;

fn validate_output(
    tokens: [usize; 2],
    publication: [usize; 3],
    fields: &[u8; 14],
    usage: u32,
    primary: &AttachmentBinding<'_>,
    storage: &AttachmentBinding<'_>,
) -> Result<()> {
    // SceneTarget::describe creates the R8_UINT primary as sampled and
    // restricts its companion to STORAGE for this recipe.
    ensure!(
        fields[7] == 0x3e && usage == 0x88,
        "CS289 scene 26 needs the R8_UINT storage companion"
    );
    ensure!(
        !tokens.contains(&0)
            && tokens[0] != tokens[1]
            && tokens == publication[..2]
            && tokens == [primary.title, storage.title],
        "CS289 stale scene 26 tokens {tokens:x?} publication {publication:x?}"
    );
    ensure!(
        *primary.image != vk::Image::null()
            && primary.image == storage.image
            && *primary.view != vk::ImageView::null()
            && *storage.view != vk::ImageView::null()
            && primary.view != storage.view,
        "CS289 scene 26 shared backing or view mismatch"
    );
    let extent = scene_extent(fields);
    for v in [primary, storage] {
        let r = v.range;
        ensure!(
            extent.width != 0
                && extent.height != 0
                && v.extent == extent
                && v.format == vk::Format::R8_UINT
                && v.samples == vk::SampleCountFlags::TYPE_1
                && r.aspect_mask == vk::ImageAspectFlags::COLOR
                && r.base_mip_level == 0
                && r.level_count == 1
                && r.base_array_layer == 0
                && r.layer_count == 1,
            "CS289 scene 26 unexpected view {:?} {:?} {r:?}",
            v.format,
            v.extent
        );
    }
    Ok(())
}

pub(super) fn output(m: &dyn TitleMemory) -> Result<NativeBinding> {
    let owners = SCENE_TARGETS
        .lock()
        .ok()
        .context("scene registry poisoned")?;
    let owner = owners[26].as_ref().context("CS289 scene 26 unpublished")?;
    // These are opaque view tokens. Read both and lease the batch while
    // holding the publication lock so replacement cannot split the pair.
    let tokens = [m.global_ptr(0x0BF1_A4E0)?, m.global_ptr(0x0BF1_A4E8)?];
    let [target] = owner.target.targets() else {
        bail!("CS289 expected one scene 26 image")
    };
    let storage = target.companion();
    validate_output(
        tokens,
        owner.publication,
        &owner.inputs.0,
        owner.inputs.1,
        &target.primary(),
        &storage,
    )
    .with_context(|| format!("CS289 scene 26 generation {}", owner.output_generation))?;
    Ok(NativeBinding::Image {
        owner: "scene 26 optical mask",
        // As in depth_processing_outputs, Sampled carries a non-attachment
        // image. Only the storage descriptor may consume this view.
        role: ImageRole::Sampled,
        image: *storage.image,
        view: *storage.view,
        format: storage.format,
        extent: vk::Extent3D {
            width: storage.extent.width,
            height: storage.extent.height,
            depth: 1,
        },
        usage: vk::ImageUsageFlags::STORAGE,
        range: storage.range,
        dimensions: (1, 1),
        clear: None,
        lease: owner.target.clone(),
    })
}

fn depth_pair(attachment: &NativeBinding, sampled: &NativeBinding) -> Result<()> {
    let (
        NativeBinding::Image {
            role: ImageRole::Depth,
            image: target,
            view: target_view,
            lease: owner,
            ..
        },
        NativeBinding::Image {
            role: ImageRole::Sampled,
            image,
            view,
            format,
            usage,
            lease,
            range,
            ..
        },
    ) = (attachment, sampled)
    else {
        bail!("CS289 expected keyed depth attachment and sampled view")
    };
    // Both lookups check the keyed recipe, extent, layer and mip count.
    // Keep the first lease live across the second lookup to detect reuse.
    ensure!(
        Arc::ptr_eq(owner, lease)
            && image == target
            && view != target_view
            && *format == vk::Format::D32_SFLOAT
            && range.aspect_mask == vk::ImageAspectFlags::DEPTH
            && usage.contains(vk::ImageUsageFlags::SAMPLED),
        "CS289 depth sample {sampled:?} differs from attachment {attachment:?}"
    );
    Ok(())
}

/// 00932913..942 binds [BF63D98]+8 then +28 on the active water path.
/// The class-zero word comes from 0650DE21..3B. The keyed factory at
/// 0386DACA uses format 39 and key 00670040 for this single-channel image.
pub(super) fn water_index(m: &dyn TitleMemory, image: usize, slot: u16) -> Result<NativeBinding> {
    let id = m.u16_at(m.global(0x0BF6_95F4))?;
    ensure!(
        id != 0 && id >> 2 == slot,
        "CS289 water index semantic {id:#x}"
    );
    let wrapper = m.global_ptr(0x0BF6_3D98)?;
    ensure!(wrapper != 0, "missing water index wrapper");
    let root = m.u64_at(
        wrapper
            .checked_add(8)
            .context("water index wrapper overflow")?,
    )? as usize;
    ensure!(root != 0, "missing water index backing");
    let record = m.u64_at(
        root.checked_add(0x28)
            .context("water index root overflow")?,
    )? as usize;
    let view = keyed::sampled_wrapper(image, root, wrapper, record)?
        .context("missing keyed water index sample")?;
    ensure!(
        matches!(
            &view,
            NativeBinding::Image {
                format: vk::Format::R16_UINT,
                role: ImageRole::Sampled,
                ..
            }
        ),
        "invalid water index {view:?}"
    );
    Ok(view)
}

pub(super) fn depth(m: &dyn TitleMemory, image: usize) -> Result<NativeBinding> {
    let wrapper = m.global_ptr(0x0BF6_3DB8)?;
    ensure!(wrapper != 0, "CS289 missing depth wrapper BF63DB8");
    let root = m.u64_at(
        wrapper
            .checked_add(8)
            .context("CS289 depth wrapper overflow")?,
    )? as usize;
    let (attachment, _) = keyed::water_scene_depth_attachment(image, root, wrapper)?
        .context("CS289 missing keyed D32 attachment")?;
    let record = m.u64_at(
        root.checked_add(0x28)
            .context("CS289 depth root overflow")?,
    )? as usize;
    let sampled = keyed::sampled_wrapper(image, root, wrapper, record)?
        .context("CS289 missing keyed D32 sampled record")?;
    depth_pair(&attachment, &sampled)?;
    Ok(sampled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_vkcore::vk_targets::StartupClear;

    #[test]
    fn requires_both_published_views_of_one_mask() {
        let fields = [64, 0, 32, 0, 1, 0, 1, 0x3e, 0xff, 0, 1, 0, 0, 0x10];
        let image = vk::Image::from_raw(1);
        let other = vk::Image::from_raw(2);
        let views = [vk::ImageView::from_raw(3), vk::ImageView::from_raw(4)];
        let view = |i: usize| AttachmentBinding {
            title: i + 1,
            image: &image,
            view: &views[i],
            extent: scene_extent(&fields),
            format: vk::Format::R8_UINT,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::UintColor([0; 4]),
        };
        let check = |tokens, usage, s: &AttachmentBinding<'_>| {
            validate_output(tokens, [1, 2, 0], &fields, usage, &view(0), s)
        };
        assert!(check([1, 2], 0x88, &view(1)).is_ok());
        assert!(check([1, 3], 0x88, &view(1)).is_err());
        assert!(check([2, 1], 0x88, &view(1)).is_err());
        assert!(check([1, 2], 0x48, &view(1)).is_err());
        let mut s = view(1);
        s.image = &other;
        assert!(check([1, 2], 0x88, &s).is_err());
        s = view(1);
        s.range.layer_count = 2;
        assert!(check([1, 2], 0x88, &s).is_err());
        s = view(1);
        s.format = vk::Format::R8_UNORM;
        assert!(check([1, 2], 0x88, &s).is_err());
    }

    #[test]
    fn rejects_recycled_depth_identity_and_attachment_view() {
        let owner: crate::startup_reader_chokes::Lease = Arc::new(());
        let view = |role, handle, lease| NativeBinding::Image {
            owner: "CS289 fixture",
            role,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(handle),
            format: vk::Format::D32_SFLOAT,
            extent: vk::Extent3D {
                width: 64,
                height: 32,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::DEPTH)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease,
        };
        let attachment = view(ImageRole::Depth, 2, owner.clone());
        assert!(depth_pair(&attachment, &view(ImageRole::Sampled, 3, owner.clone())).is_ok());
        assert!(depth_pair(&attachment, &view(ImageRole::Sampled, 3, Arc::new(()))).is_err());
        assert!(depth_pair(&attachment, &view(ImageRole::Sampled, 2, owner)).is_err());
    }
}
