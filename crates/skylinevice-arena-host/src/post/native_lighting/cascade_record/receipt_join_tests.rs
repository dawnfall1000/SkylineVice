use super::*;

fn frame() -> FrameIdentity {
    FrameIdentity {
        view: 1,
        selected_scene_row: 2,
        publication: 3,
    }
}
fn image() -> ImageInput {
    ImageInput {
        engine_backing: 41,
        publication: NonZeroU64::new(8).unwrap(),
        image: vk::Image::from_raw(42),
        view: vk::ImageView::from_raw(43),
        format: vk::Format::R32_SFLOAT,
        usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        total_mips: 2,
        total_layers: 1,
        backing_extent: [16, 16],
        lease: Arc::new(42u8),
    }
}
fn site() -> ProcessingSite {
    ProcessingSite {
        source_va: NonZeroU64::new(0x643a000).unwrap(),
        invocation: 2,
    }
}
/// Metadata-only negative fixture. No driver function is loaded or invoked.
/// The all-integer zero key is deliberately NOT a real completion capability;
/// tests never submit, invoke a frame owner or use it to claim GPU completion.
fn with_recording(f: impl FnOnce(&mut Recording<'_>)) {
    let device = unsafe { Device::load_with(|_| std::ptr::null(), vk::Device::null()) };
    let key = unsafe { std::mem::zeroed::<sv_frame::FrameGeneration>() };
    let mut retain = |_: Lease| Ok(());
    let mut rec = Recording {
        device: &device,
        command: vk::CommandBuffer::from_raw(51),
        frame: 0,
        key: Some(key),
        dynamic_rendering: false,
        retain: &mut retain,
    };
    f(&mut rec);
}
#[test]
fn shadow_clear_receipt_rejects_cross_branch_and_source_frame_before_consumption() {
    use ClassifierKernel::*;
    for ray_counts in [false, true] {
        let selection = ClassificationSelection {
            ray_counts,
            directional_visible: true,
        };
        let actual = selection.clear_kernel();
        let wrong = if ray_counts {
            UnifiedClearRaster
        } else {
            UnifiedClearRay
        };
        require_clear_selection(frame(), selection, frame(), actual).unwrap();
        assert!(require_clear_selection(frame(), selection, frame(), wrong).is_err());
        assert!(selection.preflight_clear(ClassifyTiles).is_err());
        for wrong_frame in [
            FrameIdentity { view: 2, ..frame() },
            FrameIdentity {
                selected_scene_row: 3,
                ..frame()
            },
            FrameIdentity {
                publication: 4,
                ..frame()
            },
        ] {
            assert!(require_clear_selection(frame(), selection, wrong_frame, actual).is_err());
        }
        let mut writes = ArgumentWrites::default();
        writes.emitted(actual).unwrap();
        writes.emitted(ClassifyTiles).unwrap();
        writes.emitted(BalanceCost).unwrap();
        assert!(
            writes
                .emitted(if ray_counts { ReduceRaster } else { ReduceRay })
                .is_err()
        );
        writes
            .emitted(if ray_counts { ReduceRay } else { ReduceRaster })
            .unwrap();
        writes.emitted(CopyCounts).unwrap();
        writes
            .emitted(if ray_counts {
                WriteRayList
            } else {
                WriteRasterList
            })
            .unwrap();
        writes.reveal().unwrap();
    }
}
#[test]
fn shadow_directional_rejects_off_base_trinity_frame_and_source_kind_mismatch() {
    use DirectionalSource::*;
    for path in [RayPath::BaseBvh4, RayPath::TrinityBvh8] {
        require_directional_selection(
            frame(),
            path,
            ProducedDirectional,
            frame(),
            path,
            ProducedDirectional,
        )
        .unwrap();
        for wrong in [
            RayPath::OffByTitle,
            if path == RayPath::BaseBvh4 {
                RayPath::TrinityBvh8
            } else {
                RayPath::BaseBvh4
            },
        ] {
            assert!(
                require_directional_selection(
                    frame(),
                    path,
                    ProducedDirectional,
                    frame(),
                    wrong,
                    ProducedDirectional
                )
                .is_err()
            );
        }
        assert!(
            require_directional_selection(
                frame(),
                path,
                ProducedDirectional,
                frame(),
                path,
                OptionalContextFallback
            )
            .is_err()
        );
        for wrong_frame in [
            FrameIdentity { view: 2, ..frame() },
            FrameIdentity {
                selected_scene_row: 3,
                ..frame()
            },
            FrameIdentity {
                publication: 4,
                ..frame()
            },
        ] {
            assert!(
                require_directional_selection(
                    frame(),
                    path,
                    ProducedDirectional,
                    wrong_frame,
                    path,
                    ProducedDirectional
                )
                .is_err()
            );
        }
    }
}
#[test]
fn shadow_processing_reservation_is_not_ready_and_dropped_writer_does_not_fulfill() {
    with_recording(|rec| {
        let output = image();
        let dependency = Arc::new(
            WrittenDependency::reserve_processing(
                frame(),
                site(),
                131,
                ResourcePath::user(2, 0x10),
                &output,
                rec,
                0,
            )
            .unwrap(),
        );
        let consumer = ProcessingOutput {
            image: output.clone(),
            written: dependency.clone(),
            path: ResourcePath::user(2, 0x10),
        };
        let downstream = consumer
            .input(ResourcePath::user(2, 0x30), output.clone())
            .unwrap();
        assert!(!dependency.is_produced());
        dependency.preflight_image(frame(), &output).unwrap(); // admission only
        assert!(dependency.require_image(rec, frame(), &output, 0).is_err());
        // Dropping the prepared producer/output simulates an abandoned suffix.
        // A consumer still owns its lease, but cannot turn admission into a write.
        drop(consumer);
        assert!(!dependency.is_produced());
        if let InputUse::Image {
            dependency: Some(d),
            ..
        } = downstream
        {
            assert!(Arc::ptr_eq(&d, &dependency));
            assert!(d.require_image(rec, frame(), &output, 0).is_err());
        } else {
            panic!("expected actual output dependency");
        }
        assert!(dependency.segment.get().is_none());
    });
}
#[test]
fn shadow_processing_exact_writer_site_range_owner_frame_and_segment_are_required() {
    with_recording(|rec| {
        let output = image();
        let path = ResourcePath::user(2, 0x10);
        let d = WrittenDependency::reserve_processing(
            frame(),
            site(),
            131,
            path.clone(),
            &output,
            rec,
            0,
        )
        .unwrap();
        d.preflight_processing_writer(frame(), site(), 131, &path, &output, rec, 0)
            .unwrap();
        assert!(
            d.preflight_processing_writer(
                frame(),
                ProcessingSite {
                    invocation: 3,
                    ..site()
                },
                131,
                &path,
                &output,
                rec,
                0
            )
            .is_err()
        );
        assert!(
            d.preflight_processing_writer(
                frame(),
                ProcessingSite {
                    source_va: NonZeroU64::new(1).unwrap(),
                    ..site()
                },
                131,
                &path,
                &output,
                rec,
                0
            )
            .is_err()
        );
        assert!(
            d.preflight_processing_writer(frame(), site(), 132, &path, &output, rec, 0)
                .is_err()
        );
        assert!(
            d.preflight_processing_writer(
                frame(),
                site(),
                131,
                &ResourcePath::user(2, 0x20),
                &output,
                rec,
                0
            )
            .is_err()
        );
        assert!(
            d.preflight_processing_writer(frame(), site(), 131, &path, &output, rec, 1)
                .is_err()
        );
        for n in 0..7 {
            let mut bad = output.clone();
            let mut bad_frame = frame();
            match n {
                0 => bad.range.base_mip_level = 1,
                1 => bad.publication = NonZeroU64::new(9).unwrap(),
                2 => bad.engine_backing += 1,
                3 => bad.image = vk::Image::from_raw(99),
                4 => bad.lease = Arc::new(42u8),
                5 => bad_frame.selected_scene_row += 1,
                _ => bad_frame.publication += 1,
            }
            assert!(
                d.preflight_processing_writer(bad_frame, site(), 131, &path, &bad, rec, 0)
                    .is_err()
            );
        }
        let original = rec.command;
        rec.command = vk::CommandBuffer::from_raw(52); // submit_prefix can retain key
        assert!(
            d.preflight_processing_writer(frame(), site(), 131, &path, &output, rec, 0)
                .is_err()
        );
        assert!(d.fulfill_processing(rec).is_err());
        rec.command = original;
        assert!(!d.is_produced());
    });
}
#[test]
fn shadow_processing_shared_receipt_keeps_exact_owner_without_forged_after_write() {
    with_recording(|rec| {
        let output = image();
        let weak = Arc::downgrade(&output.lease);
        let d = Arc::new(
            WrittenDependency::reserve_processing(
                frame(),
                site(),
                131,
                ResourcePath::user(2, 0x10),
                &output,
                rec,
                0,
            )
            .unwrap(),
        );
        let clone = d.clone();
        drop(output);
        assert!(weak.upgrade().is_some());
        assert!(!clone.is_produced());
        drop(d);
        assert!(weak.upgrade().is_some());
        drop(clone);
        assert!(weak.upgrade().is_none());
    });
}
#[test]
fn shadow_processing_aborted_or_pending_outputs_never_become_retired_readiness() {
    use sv_frame::startup_frame_commands::GenerationStatus::*;
    for status in [Aborted, Pending, Recording] {
        assert!(require_retirement(status).is_err());
    }
    require_retirement(Retired).unwrap();
}
#[test]
fn shadow_processing_publications_refuse_overlapping_but_not_disjoint_ranges() {
    let a = image().range;
    let b = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_mip_level(0)
        .level_count(2)
        .layer_count(1);
    assert!(processing_ranges_overlap(a, b));
    let c = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_mip_level(1)
        .level_count(1)
        .layer_count(1);
    assert!(!processing_ranges_overlap(a, c));
}
#[test]
fn shadow_processing_fulfillment_metadata_is_shared_but_not_cross_segment_completion() {
    with_recording(|rec| {
        let output = image();
        let d = Arc::new(
            WrittenDependency::reserve_processing(
                frame(),
                site(),
                131,
                ResourcePath::user(2, 0x10),
                &output,
                rec,
                0,
            )
            .unwrap(),
        );
        let reader = d.clone();
        assert!(reader.require_image(rec, frame(), &output, 0).is_err());
        // Metadata state-machine fixture only. Production reaches this private
        // operation solely below successful dispatch; this test records NO GPU
        // command and makes NO completion claim about its synthetic handles.
        d.fulfill_processing(rec).unwrap();
        reader.require_image(rec, frame(), &output, 0).unwrap();
        assert!(d.fulfill_processing(rec).is_err());
        rec.command = vk::CommandBuffer::from_raw(52);
        assert!(reader.require_image(rec, frame(), &output, 0).is_err());
        assert!(!d.retired.load(Ordering::Acquire));
    });
}
#[test]
fn shadow_processing_wrong_sampled_alias_cannot_broaden_reserved_range() {
    with_recording(|rec| {
        let output = image();
        let written = Arc::new(
            WrittenDependency::reserve_processing(
                frame(),
                site(),
                131,
                ResourcePath::user(2, 0x10),
                &output,
                rec,
                0,
            )
            .unwrap(),
        );
        let prepared = ProcessingOutput {
            image: output.clone(),
            written,
            path: ResourcePath::user(2, 0x10),
        };
        let mut broad = output.clone();
        broad.range.level_count = 2;
        assert!(prepared.input(ResourcePath::user(2, 0x30), broad).is_err());
        let mut foreign = output.clone();
        foreign.lease = Arc::new(42u8);
        assert!(
            prepared
                .input(ResourcePath::user(2, 0x30), foreign)
                .is_err()
        );
    });
}
