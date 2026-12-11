//! Pure metadata fixtures: handles below are compared, NEVER passed to Vulkan.
//! They are not content/completion or real-image production evidence.
use super::*;
use ash::vk::Handle;
use std::num::NonZeroU64;

fn nz(n: u64) -> NonZeroU64 { NonZeroU64::new(n).unwrap() }

fn identity() -> Scene13SourceIdentity {
    Scene13SourceIdentity {
        owner_index: 13, output_generation: nz(4), resource_publication: nz(9),
        source_selection_publication: nz(12), primary_token: 100, storage_token: 200,
    }
}

#[test]
fn scene13_rejects_stale_owner_output_selection_and_same_address_replacement() {
    let id = identity();
    let check = |captured, expected, output, resource, publication| {
        check_scene13_identity(captured, expected, output, resource, publication)
    };
    assert!(check(id, id, 4, nz(9), [100, 200, 0]).is_ok());
    for wrong in [
        Scene13SourceIdentity { owner_index: 12, ..id },
        Scene13SourceIdentity { output_generation: nz(5), ..id },
        Scene13SourceIdentity { resource_publication: nz(10), ..id },
        Scene13SourceIdentity { source_selection_publication: nz(13), ..id },
        Scene13SourceIdentity { primary_token: 200, storage_token: 100, ..id },
    ] {
        assert!(check(id, wrong, 4, nz(9), [100, 200, 0]).is_err());
    }
    assert!(check(id, id, 5, nz(9), [100, 200, 0]).is_err());
    // Identical addresses and output cannot revive the old allocation ID.
    assert!(check(id, id, 4, nz(10), [100, 200, 0]).is_err());
    for cells in [[0, 0, 0], [100, 0, 0], [200, 100, 0], [100, 200, 300]] {
        assert!(check(id, id, 4, nz(9), cells).is_err());
    }
    // A second acquisition of the SAME image still has a distinct selection.
    let later = Scene13SourceIdentity { source_selection_publication: nz(13), ..id };
    assert!(check(later, later, 4, nz(9), [100, 200, 0]).is_ok());
    assert!(check(later, id, 4, nz(9), [100, 200, 0]).is_err());
}

fn views() -> (Scene13SourceView, Scene13SourceView) {
    let primary = Scene13SourceView {
        image: vk::Image::from_raw(1), view: vk::ImageView::from_raw(2),
        format: vk::Format::R32_SFLOAT,
        extent: vk::Extent2D { width: 137, height: 83 },
        range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1).layer_count(1),
        samples: vk::SampleCountFlags::TYPE_1,
        effective_usage: vk::ImageUsageFlags::SAMPLED,
        backing_usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
        backing_identity: nz(9),
    };
    let storage = Scene13SourceView { view: vk::ImageView::from_raw(3),
        effective_usage: vk::ImageUsageFlags::STORAGE, ..primary };
    (primary, storage)
}

#[test]
fn scene13_primary_is_sampled_not_storage_and_ranges_are_exact() {
    let (p, s) = views();
    assert!(check_scene13_views(&p, &s).is_ok());
    assert!(!p.effective_usage.contains(vk::ImageUsageFlags::STORAGE));
    assert!(!s.effective_usage.contains(vk::ImageUsageFlags::SAMPLED));
    assert!(check_scene13_views(&s, &p).is_err());
    for wrong in [
        Scene13SourceView { effective_usage: p.backing_usage, ..p },
        Scene13SourceView { effective_usage: vk::ImageUsageFlags::STORAGE, ..p },
        Scene13SourceView { format: vk::Format::D32_SFLOAT, ..p },
        Scene13SourceView { range: p.range.aspect_mask(vk::ImageAspectFlags::DEPTH), ..p },
        Scene13SourceView { range: p.range.base_mip_level(1), ..p },
        Scene13SourceView { range: p.range.level_count(2), ..p },
        Scene13SourceView { range: p.range.base_array_layer(1), ..p },
        Scene13SourceView { range: p.range.layer_count(2), ..p },
        Scene13SourceView { samples: vk::SampleCountFlags::TYPE_2, ..p },
        Scene13SourceView { image: vk::Image::from_raw(7), ..p },
        Scene13SourceView { backing_identity: nz(10), ..p },
        Scene13SourceView { view: s.view, ..p },
    ] {
        assert!(check_scene13_views(&wrong, &s).is_err());
    }
    assert!(check_scene13_views(&p, &Scene13SourceView {
        extent: vk::Extent2D { width: 138, height: 83 }, ..s
    }).is_err());
}

#[test]
fn scene13_publication_ids_are_nonzero_and_never_address_derived() {
    let a = next_scene_publication().unwrap();
    let b = next_scene_publication().unwrap();
    assert!(b > a);
}
