use super::*;
#[test]
fn shadow_output_publications_are_minted_monotonic_and_resources_are_not_interchangeable() {
    let a = next_output_publication(NonZeroU64::new(97).unwrap()).unwrap();
    let b = next_output_publication(NonZeroU64::new(1).unwrap()).unwrap();
    assert!(a.value().get() > 97);
    assert!(b.value() > a.value());
    assert_ne!(
        WrittenResource::Image {
            backing: 1,
            image: 2
        },
        WrittenResource::Image {
            backing: 3,
            image: 2
        }
    );
    assert_ne!(
        WrittenResource::Image {
            backing: 1,
            image: 2
        },
        WrittenResource::Buffer(2)
    );
}

#[test]
fn shadow_classifier_requires_both123124_paired_counts_and_optional130() {
    use ClassifierKernel::*;
    assert_eq!(
        classification_sequence(ClassificationSelection {
            ray_counts: false,
            directional_visible: false
        }),
        vec![
            ClassifyTiles,
            BalanceCost,
            ReduceRaster,
            CopyCounts,
            WriteRasterList
        ]
    );
    assert_eq!(
        classification_sequence(ClassificationSelection {
            ray_counts: true,
            directional_visible: true
        }),
        vec![
            ClassifyTiles,
            BalanceCost,
            ReduceRay,
            CopyCounts,
            WriteRayList,
            SetDirectionalVisible
        ]
    );
    let mut w = ArgumentWrites::default();
    for k in [
        UnifiedClearRaster,
        ClassifyTiles,
        BalanceCost,
        ReduceRaster,
        CopyCounts,
    ] {
        w.emitted(k).unwrap();
    }
    assert!(w.emitted(WriteRayList).is_err());
    assert!(w.emitted(SetDirectionalVisible).is_err());
    w.emitted(WriteRasterList).unwrap();
    w.emitted(SetDirectionalVisible).unwrap();
    w.reveal().unwrap();
    assert!(w.emitted(SetDirectionalVisible).is_err());
}
#[test]
fn shadow_native_owner_recording_is_one_shot_not_reusable_by_old_receipt() {
    let a = RecordingAdmission::default();
    a.claim(0, 1).unwrap();
    assert!(a.claim(0, 1).is_err());
    a.publish(2);
    a.claim(2, 3).unwrap();
    assert!(a.claim(2, 3).is_err());
    a.publish(4);
    a.claim(4, 5).unwrap();
    assert!(a.claim(4, 5).is_err());
    assert!(a.claim(0, 1).is_err());
}

#[test]
fn shadow_program_table_pins_every_reveal_and_checkerboard_variant() {
    for i in 0..18 {
        let slot = RevealSlot::new(i).unwrap();
        let p = ShadowProgram::Reveal(slot);
        assert_eq!(p.effect(), "cascadeshadows_rendering");
        assert_eq!(p.ordinal().unwrap(), 137 + i);
        assert_eq!(p.spec().unwrap().technique, "ShadowRenderTiled");
        assert_eq!(p.spec().unwrap().variation, i as u16);
        assert_eq!(p.local().unwrap(), reveal_behavior(slot).local);
        assert_eq!(reveal_behavior(slot).cpu_planes, i >= 9);
        assert_eq!(
            reveal_behavior(slot).list_write,
            [0, 2, 4, 5, 8, 9, 11, 13, 14, 17].contains(&i)
        );
    }
}
#[test]
fn shadow_finalizer_selects_slot0_separately_from_selected_slot() {
    for bvh8 in [false, true] {
        for mode in [0, 4, 5, 9] {
            for first in [false, true] {
                for selected in [false, true] {
                    let (p, source) = directional_selection(first, mode, selected, bvh8);
                    assert_eq!(
                        p.ordinal().unwrap(),
                        if first && mode >= 5 { 1144 } else { 1143 }
                    );
                    assert_eq!(
                        source,
                        if selected {
                            DirectionalSource::ProducedDirectional
                        } else {
                            DirectionalSource::OptionalContextFallback
                        }
                    );
                    assert_eq!(p.local().unwrap(), [8, 4, 1]);
                    assert_eq!(
                        p.effect(),
                        if bvh8 {
                            "rtdirectionalshadows_bvh8"
                        } else {
                            "rtdirectionalshadows"
                        }
                    );
                }
            }
        }
    }
    assert_eq!(directional_groups([1931, 1081], 1).unwrap(), [121, 135, 1]);
    assert_eq!(directional_groups([1, 1], 7).unwrap(), [1, 1, 1]);
    assert!(directional_groups([0, 2], 0).is_err());
    assert!(directional_groups([2, 2], 32).is_err());
}
#[test]
fn shadow_source_grids_and_counter_aliases_not_32_lanes() {
    let l = StorageLayout::for_extent([1920, 1080]).unwrap();
    assert_eq!(
        classifier_groups(l, ClassifierKernel::UnifiedClearRaster),
        [120, 68, 1]
    );
    assert_eq!(
        classifier_groups(l, ClassifierKernel::ClassifyTiles),
        [15, 12, 1]
    );
    assert_eq!(
        classifier_groups(l, ClassifierKernel::ReduceRaster),
        [8, 1, 1]
    );
    assert_eq!(
        classifier_groups(l, ClassifierKernel::CopyCounts),
        [1, 1, 1]
    );
    assert_eq!(
        ShadowProgram::Classifier(ClassifierKernel::CopyCounts)
            .local()
            .unwrap(),
        [25, 1, 1]
    );
    let copy = classifier_bindings(ClassifierKernel::CopyCounts);
    assert!(copy.contains(&(ResourcePath::user(2, 0), 0x40)));
    assert!(copy.contains(&(ResourcePath::user(2, 0x10), 0x58)));
    assert!(
        classifier_bindings(ClassifierKernel::UnifiedClearRaster)
            .contains(&(ResourcePath::user(2, 0x10), 0x40))
    );
}
#[test]
fn shadow_image_normalized_ranges_reject_creator_sentinels() {
    let mut image = ImageInput {
        engine_backing: 1,
        publication: NonZeroU64::new(1).unwrap(),
        image: vk::Image::from_raw(1),
        view: vk::ImageView::from_raw(2),
        format: vk::Format::R8_UNORM,
        usage: vk::ImageUsageFlags::STORAGE,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        total_mips: 2,
        total_layers: 1,
        backing_extent: [128, 64],
        lease: Arc::new(1u8),
    };
    image.validate().unwrap();
    image.range.level_count = 15;
    image.range.layer_count = 4095;
    assert!(image.validate().is_err());
    image.range.level_count = 1;
    image.range.layer_count = 1;
    image.range.base_mip_level = u32::MAX;
    assert!(image.validate().is_err());
}
#[test]
fn shadow_binding_range_and_lease_join_catches_reused_native_address() {
    let lease: Lease = Arc::new(1u8);
    let span = BufferSpan {
        allocation: 1,
        publication: 8,
        offset: 16,
        bytes: 64,
        capacity: 80,
        storage: true,
        indirect: false,
    };
    let packet = BindingPacket {
        bindings: vec![Binding {
            source: ResourcePath::user(0, 0x10),
            binding: 0,
            resource: Resource::Buffer(
                vk::DescriptorBufferInfo::default()
                    .buffer(vk::Buffer::from_raw(1))
                    .offset(16)
                    .range(64),
            ),
            lease: lease.clone(),
        }],
        push: vec![],
        uses: vec![InputUse::Buffer {
            path: ResourcePath::user(0, 0x10),
            span,
            buffer: vk::Buffer::from_raw(1),
            texel_view: None,
            lease: Arc::new(1u8),
            dependency: None,
            write: true,
        }],
    };
    assert!(validate_packet(&packet).is_err());
    let mut good = packet;
    if let InputUse::Buffer { lease: actual, .. } = &mut good.uses[0] {
        *actual = lease;
    }
    validate_packet(&good).unwrap();
    if let InputUse::Buffer { span, .. } = &mut good.uses[0] {
        span.bytes = 65;
    }
    assert!(validate_packet(&good).is_err());
}
