use super::*;

fn feedback_packet() -> BindingPacket {
    let path = ResourcePath::user(2, 0x10);
    let view = vk::BufferView::from_raw(88);
    let buffer = crate::startup_reader_draws::BufferSlice {
        buffer: vk::Buffer::from_raw(77),
        offset: 256,
        range: 4,
        lease: Arc::new(1u8),
    };
    BindingPacket {
        bindings: vec![Binding {
            source: path.clone(),
            binding: 0,
            resource: Resource::Texel {
                view,
                format: vk::Format::R32_SFLOAT,
                comp: Comp::Float,
                components: 1,
                storage: true,
            },
            lease: buffer.lease.clone(),
        }],
        uses: vec![InputUse::Feedback {
            path, buffer, view,
            target: FeedbackTarget { shell: 1, lane: 0, root: 2, generation: 1 },
        }],
        push: vec![],
    }
}

#[test]
fn feedback_is_mandatory_and_exclusive_to_cs130() {
    let program = ShadowProgram::Classifier(ClassifierKernel::SetDirectionalVisible);
    let mut packet = feedback_packet();
    validate_feedback(program, &packet).unwrap();
    validate_packet(&packet, &StorageWrites::default()).unwrap();
    for other in [
        ShadowProgram::Classifier(ClassifierKernel::ClassifyTiles),
        ShadowProgram::Classifier(ClassifierKernel::BalanceCost),
        ShadowProgram::Reveal(RevealSlot::new(0).unwrap()),
    ] {
        assert!(!scene_input_admitted(other, &packet.uses[0]));
        assert!(validate_feedback(other, &packet).is_err());
    }
    packet.uses.extend(feedback_packet().uses);
    assert!(validate_feedback(program, &packet).is_err());
    packet.uses.clear();
    assert!(validate_feedback(program, &packet).is_err());
    packet.uses = feedback_packet().uses;
    packet.bindings.extend(feedback_packet().bindings);
    assert!(validate_feedback(program, &packet).is_err());
}

#[test]
fn feedback_requires_the_selected_four_byte_descriptor_and_lease() {
    let program = ShadowProgram::Classifier(ClassifierKernel::SetDirectionalVisible);
    let mut packet = feedback_packet();
    let writes = StorageWrites::default();
    let binding = &packet.bindings[0];
    let InputUse::Feedback { path, buffer, view, .. } = &mut packet.uses[0] else { unreachable!() };
    assert!(validate_feedback_slice(path, buffer, vk::BufferView::null()).is_err());
    *path = ResourcePath::user(2, 0x20);
    assert!(validate_feedback_slice(path, buffer, *view).is_err());
    *path = binding.source.clone();
    buffer.range = 8;
    assert!(validate_feedback_slice(path, buffer, *view).is_err());
    buffer.range = 4;
    buffer.buffer = vk::Buffer::null();
    assert!(validate_feedback_slice(path, buffer, *view).is_err());
    buffer.buffer = vk::Buffer::from_raw(77);
    buffer.offset = u64::MAX - 2;
    assert!(validate_feedback_slice(path, buffer, *view).is_err());
    buffer.offset = 256;
    validate_feedback(program, &packet).unwrap();
    let float = vk::Format::R32_SFLOAT;
    for (handle, format, comp, components, storage) in [
        (0, float, Comp::Float, 1, true),
        (89, float, Comp::Float, 1, true),
        (88, vk::Format::R32_UINT, Comp::Float, 1, true),
        (88, float, Comp::Uint, 1, true),
        (88, float, Comp::Float, 2, true),
        (88, float, Comp::Float, 1, false),
    ] {
        packet.bindings[0].resource = Resource::Texel {
            view: vk::BufferView::from_raw(handle), format, comp, components, storage,
        };
        assert!(validate_packet(&packet, &writes).is_err());
    }
    packet.bindings[0].resource = Resource::Buffer(
        vk::DescriptorBufferInfo::default()
            .buffer(vk::Buffer::from_raw(77)).offset(256).range(4),
    );
    assert!(validate_packet(&packet, &writes).is_err());
    // Same view handle and format with an unrelated owner lease.
    packet.bindings = feedback_packet().bindings;
    assert!(validate_packet(&packet, &writes).is_err());
}

#[test]
fn feedback_host_visibility_covers_only_the_cs130_write() {
    let packet = feedback_packet();
    let InputUse::Feedback { buffer, .. } = &packet.uses[0] else { unreachable!() };
    let barrier = feedback_host_barrier(buffer);
    assert_eq!(barrier.src_stage_mask, vk::PipelineStageFlags2::COMPUTE_SHADER);
    assert_eq!(barrier.src_access_mask, vk::AccessFlags2::SHADER_WRITE);
    assert_eq!(barrier.dst_stage_mask, vk::PipelineStageFlags2::HOST);
    assert_eq!(barrier.dst_access_mask, vk::AccessFlags2::HOST_READ);
    assert_eq!(barrier.src_queue_family_index, vk::QUEUE_FAMILY_IGNORED);
    assert_eq!(barrier.dst_queue_family_index, vk::QUEUE_FAMILY_IGNORED);
    assert_eq!(barrier.buffer, buffer.buffer);
    assert_eq!((barrier.offset, barrier.size), (256, 4));
}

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
fn cs123_light_array_hint_is_local_and_preserves_owned_storage() {
    use ClassifierKernel::*;
    let light = ResourcePath::user(2, 0x30).key();
    let neighbour = ResourcePath::user(2, 0x40).key();
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    hints.comp_hints.insert(neighbour.clone(), Comp::Float);
    classifier_hints(ClassifyTiles, &mut hints);
    assert_eq!(hints.comp_hints.get(&light), Some(&Comp::Uint));
    assert_eq!(hints.comp_hints.get(&neighbour), Some(&Comp::Float));
    let storage = ResourcePath::user(0, 0x620);
    assert_eq!(hints.comp_hints.get(&storage.key()), Some(&Comp::Uint));
    assert_eq!(classifier_bindings(ClassifyTiles), vec![(storage, 0x28)]);
    for kernel in [
        UnifiedClearRaster, UnifiedClearRay, BalanceCost, ReduceRaster, ReduceRay,
        CopyCounts, WriteRasterList, WriteRayList, SetDirectionalVisible,
    ] {
        let mut other = sv_shader::reflect::ReflectOptions::default();
        classifier_hints(kernel, &mut other);
        assert!(!other.comp_hints.contains_key(&light), "{kernel:?}");
    }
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
    assert!(validate_packet(&packet, &StorageWrites::default()).is_err());
    let mut good = packet;
    if let InputUse::Buffer { lease: actual, .. } = &mut good.uses[0] {
        *actual = lease;
    }
    validate_packet(&good, &StorageWrites::default()).unwrap();
    if let InputUse::Buffer { span, .. } = &mut good.uses[0] {
        span.bytes = 65;
    }
    assert!(validate_packet(&good, &StorageWrites::default()).is_err());
}

#[test]
fn shadow_balance_selection_rejects_foreign_mount_selector_and_variation() {
    use super::super::interface::{SelectedPass, StageIdentity};
    let mut selection = SelectedPass {
        effect: "cascadeshadows_classify".into(),
        mounted_publication: 7,
        selector: 2,
        variation: ShadowProgram::Classifier(ClassifierKernel::BalanceCost)
            .spec()
            .unwrap()
            .variation,
        stages: vec![StageIdentity {
            family: 5,
            ordinal: 124,
            header_sha256: [0; 32],
            code_sha256: [0; 32],
        }],
    };
    // Digests are checked against the real mounted stage by SelectedPipeline
    // before this narrower source-selector join; this test is CPU-only.
    let mount = NonZeroU64::new(7).unwrap();
    validate_balance_selection(&selection, mount, 2).unwrap();
    assert!(validate_balance_selection(&selection, mount, 1).is_err());
    assert!(validate_balance_selection(&selection, NonZeroU64::new(8).unwrap(), 2).is_err());
    selection.variation += 1;
    assert!(validate_balance_selection(&selection, mount, 2).is_err());
    selection.variation -= 1;
    selection.stages[0].ordinal = 123;
    assert!(validate_balance_selection(&selection, mount, 2).is_err());
    selection.stages[0].ordinal = 124;
    selection.effect = "deferred_tiled".into();
    assert!(validate_balance_selection(&selection, mount, 2).is_err());
    selection.effect = "cascadeshadows_classify".into();
    selection.stages.clear();
    assert!(validate_balance_selection(&selection, mount, 2).is_err());
}

#[test]
fn shadow_duplicate_resource_paths_require_each_actual_binding_range_and_lease() {
    let path = ResourcePath::user(2, 0x80);
    let mut packet = BindingPacket {
        bindings: vec![],
        push: vec![],
        uses: vec![],
    };
    // Finite sampled arrays use repeated ResourcePaths. Use ordinary buffers
    // here to exercise exact per-element coverage without creating a GPU/device
    // or forging a producer-completion receipt for a synthetic image.
    for id in [21, 22] {
        let lease: Lease = Arc::new(id);
        let buffer = vk::Buffer::from_raw(id);
        let span = BufferSpan {
            allocation: id,
            publication: 9,
            offset: 0,
            bytes: 64,
            capacity: 64,
            storage: true,
            indirect: false,
        };
        packet.bindings.push(Binding {
            source: path.clone(),
            binding: 3,
            resource: Resource::Buffer(
                vk::DescriptorBufferInfo::default()
                    .buffer(buffer)
                    .offset(0)
                    .range(64),
            ),
            lease: lease.clone(),
        });
        packet.uses.push(InputUse::Buffer {
            path: path.clone(),
            span,
            buffer,
            texel_view: None,
            lease,
            dependency: None,
            write: false,
        });
    }
    validate_packet(&packet, &StorageWrites::default()).unwrap();
    let second = packet.uses.pop().unwrap();
    assert!(validate_packet(&packet, &StorageWrites::default()).is_err());
    packet.uses.push(second);
    validate_packet(&packet, &StorageWrites::default()).unwrap();
    packet.bindings.pop();
    assert!(validate_packet(&packet, &StorageWrites::default()).is_err());
}

#[test]
fn shadow_stock_descriptor_arrays_need_index_provenance_not_just_finite_counts() {
    use sv_shader::{BindingDetail, Descriptor, ImageDim};
    let mut d = Descriptor {
        set: 0,
        binding: 0,
        source: ResourcePath::user(0, 0),
        writable: false,
        kind: DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            comp: Comp::Float,
        },
        detail: BindingDetail::Single,
    };
    require_original_descriptors_without_arrays(&[d.clone()]).unwrap();
    d.source.dynamic = true;
    assert!(require_original_descriptors_without_arrays(&[d.clone()]).is_err());
    d.source.dynamic = false;
    d.detail = BindingDetail::RuntimeSampledImageArray {
        entry_bytes: 32,
        dim: ImageDim::D2,
    };
    assert!(require_original_descriptors_without_arrays(&[d]).is_err());
}

#[test]
fn shadow_tracked_contents_need_every_selected_mip_and_layer_not_a_write_label() {
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_mip_level(1)
        .level_count(2)
        .base_array_layer(0)
        .layer_count(2);
    assert!(require_tracked_image_range(range, &[]).is_err());
    assert!(require_tracked_image_range(range, &[(1, 2, 0, 2, None)]).is_err());
    assert!(
        require_tracked_image_range(range, &[(1, 2, 0, 2, Some(vk::ImageLayout::UNDEFINED))])
            .is_err()
    );
    assert!(
        require_tracked_image_range(range, &[(1, 1, 0, 2, Some(vk::ImageLayout::GENERAL))])
            .is_err()
    );
    require_tracked_image_range(
        range,
        &[
            (1, 1, 0, 2, Some(vk::ImageLayout::GENERAL)),
            (2, 1, 0, 2, Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)),
        ],
    )
    .unwrap();
}

fn light_sample_source() -> (super::super::interface::FrameIdentity, super::super::record::Access) {
    use super::super::{
        interface::FrameIdentity,
        record::{Access, Publication},
    };
    use startup_reader_chokes::{ImageRole, NativeBinding};
    let frame = FrameIdentity {
        view: 1,
        selected_scene_row: 2,
        publication: 3,
    };
    let source = Access::Image {
        publication: Publication {
            frame,
            generation: 4,
        },
        binding: NativeBinding::Image {
            owner: crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER,
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R8_UNORM,
            extent: vk::Extent3D {
                width: 16,
                height: 16,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(1)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(1u8),
        },
        dimensions: [3, 1],
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        reads_old: true,
    };
    (frame, source)
}

#[test]
fn cs124_streamed_join_keeps_the_selected_mip_suffix_and_lease() -> Result<()> {
    use super::super::record::{Access, StreamedLightSample};
    use startup_reader_chokes::NativeBinding;
    let (frame, mut source) = light_sample_source();
    let Access::Image { binding: NativeBinding::Image {
        owner, range, dimensions, usage, lease, ..
    }, .. } = &mut source else { unreachable!() };
    *owner = sv_prim::startup_prim_texfamily::STREAMED_OWNER;
    *dimensions = (3, 1);
    range.level_count = 2;
    *usage |= vk::ImageUsageFlags::TRANSFER_DST;
    let lease = lease.clone();
    let path = ResourcePath::user(4, 0x10);
    let input = InputUse::StreamedSample {
        path: path.clone(),
        sample: StreamedLightSample::new(frame, &source, 7)?,
    };
    assert!(scene_input_admitted(ShadowProgram::Classifier(ClassifierKernel::BalanceCost), &input));
    assert!(!scene_input_admitted(ShadowProgram::Classifier(ClassifierKernel::ClassifyTiles), &input));
    assert!(classifier_texture_matches(&input, &source));
    let mut b = Binding {
        source: path, binding: 2, lease,
        resource: Resource::Image {
            info: vk::DescriptorImageInfo::default()
                .image_view(vk::ImageView::from_raw(2))
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            format: vk::Format::R8_UNORM, comp: Comp::Float, dim: sv_shader::ImageDim::D2,
            storage: false, arrayed: false, multisampled: false, mip_count: 2,
        },
    };
    validate_one(&b, &input, &StorageWrites::default())?;
    if let Resource::Image { mip_count, .. } = &mut b.resource {
        *mip_count = 3;
    }
    assert!(validate_one(&b, &input, &StorageWrites::default()).is_err());
    if let Access::Image { publication, binding: NativeBinding::Image { lease, .. }, .. } = &mut source {
        publication.generation += 1;
        assert!(Arc::strong_count(lease) >= 3);
    }
    assert!(!classifier_texture_matches(&input, &source));
    if let Access::Image { publication, binding: NativeBinding::Image { lease, .. }, .. } = &mut source {
        publication.generation -= 1;
        *lease = Arc::new(1u8);
    }
    assert!(!classifier_texture_matches(&input, &source));
    Ok(())
}

#[test]
fn shadow_mounted_texture_join_keeps_generation_ranges_leases_and_readonly_role() {
    use super::super::record::Access;
    use startup_reader_chokes::NativeBinding;
    let (frame, source) = light_sample_source();
    source.validate(frame).unwrap();
    validate_mounted_access(&source).unwrap();
    // Production packing must work without locking a renderer or a live GPU.
    assert!(MountedSample::from_classifier_access(frame, &source, vk::QUEUE_FAMILY_IGNORED).is_err());
    let sample = MountedSample::from_classifier_access(frame, &source, 7).unwrap();
    assert_eq!(sample.queue_family, 7);
    let mut usage = InputUse::MountedSample {
        path: ResourcePath::user(0, 0),
        sample,
    };
    assert!(classifier_texture_matches(&usage, &source));
    if let InputUse::MountedSample { sample, .. } = &mut usage {
        if let Access::Image { publication, .. } = &mut sample.access {
            publication.generation += 1;
        }
    }
    assert!(!classifier_texture_matches(&usage, &source));
    if let InputUse::MountedSample { sample, .. } = &mut usage {
        sample.access = source.clone();
        if let Access::Image { dimensions, .. } = &mut sample.access {
            dimensions[0] += 1;
        }
    }
    assert!(!classifier_texture_matches(&usage, &source));
    if let InputUse::MountedSample { sample, .. } = &mut usage {
        sample.access = source.clone();
        if let Access::Image {
            binding: NativeBinding::Image { lease, .. },
            ..
        } = &mut sample.access
        {
            *lease = Arc::new(1u8);
        }
    }
    assert!(!classifier_texture_matches(&usage, &source));
    let mut bad = source.clone();
    if let Access::Image { access, .. } = &mut bad {
        *access = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    }
    assert!(validate_mounted_access(&bad).is_err());
}

fn spirv(body: &[&[u32]]) -> Vec<u32> {
    let mut words = vec![0x0723_0203, 0x0001_0600, 0, 100, 0];
    for i in body {
        words.push(((i.len() as u32) << 16) | i[0]);
        words.extend_from_slice(&i[1..]);
    }
    words
}

// Ids: 7 = storage image variable (set 0, binding 4), 8/9 = loaded values.
fn storage_module(extra: &[&[u32]]) -> Vec<u32> {
    let mut body: Vec<&[u32]> = vec![
        &[71, 7, 34, 0],
        &[71, 7, 33, 4],
        &[59, 6, 7, 0],
        &[61, 5, 8, 7],
    ];
    body.extend_from_slice(extra);
    spirv(&body)
}

#[test]
fn shadow_write_only_storage_is_decided_from_lowered_spirv_uses() {
    // OpImageWrite image coord texel, plus a size query of the same load.
    let written = storage_module(&[&[99, 8, 10, 11], &[104, 12, 13, 8]]);
    assert!(spirv_binding_write_only(&written, 0, 4));
    // A different binding number or set is not this descriptor.
    assert!(!spirv_binding_write_only(&written, 0, 3));
    assert!(!spirv_binding_write_only(&written, 1, 4));
    // OpImageRead of the loaded value: read-write, needs a producer.
    let read = storage_module(&[&[99, 8, 10, 11], &[98, 12, 13, 8, 10]]);
    assert!(!spirv_binding_write_only(&read, 0, 4));
    // Texel pointer (atomics) and access chains count as reads.
    let atomic = storage_module(&[&[99, 8, 10, 11], &[60, 12, 13, 7, 10, 14]]);
    assert!(!spirv_binding_write_only(&atomic, 0, 4));
    // A second load whose value is copied counts as a read.
    let copied = storage_module(&[&[99, 8, 10, 11], &[61, 5, 9, 7], &[83, 5, 15, 9]]);
    assert!(!spirv_binding_write_only(&copied, 0, 4));
    // Never written: not an overwrite either.
    let unused = storage_module(&[&[104, 12, 13, 8]]);
    assert!(!spirv_binding_write_only(&unused, 0, 4));
    // Truncated instruction stream is refused.
    let mut broken = written.clone();
    broken.push(0x0005_0000 | 99);
    assert!(!spirv_binding_write_only(&broken, 0, 4));
}

fn write_only(paths: &[ResourcePath]) -> StorageWrites {
    StorageWrites {
        write_only: paths.to_vec(),
        preserving: Vec::new(),
    }
}

fn preserving(paths: &[ResourcePath]) -> StorageWrites {
    StorageWrites {
        write_only: Vec::new(),
        preserving: paths.to_vec(),
    }
}

fn storage_output(lease: &Lease) -> ImageInput {
    ImageInput {
        engine_backing: 0x40,
        publication: NonZeroU64::new(3).unwrap(),
        image: vk::Image::from_raw(31),
        view: vk::ImageView::from_raw(32),
        format: vk::Format::R16_UNORM,
        usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        total_mips: 3,
        total_layers: 1,
        backing_extent: [512, 2048],
        lease: lease.clone(),
    }
}

fn storage_packet(write: bool) -> BindingPacket {
    let lease: Lease = Arc::new(5u8);
    let path = ResourcePath::user(2, 0x60);
    BindingPacket {
        bindings: vec![Binding {
            source: path.clone(),
            binding: 0,
            resource: Resource::Image {
                info: vk::DescriptorImageInfo::default()
                    .image_view(vk::ImageView::from_raw(32))
                    .image_layout(vk::ImageLayout::GENERAL),
                format: vk::Format::R16_UNORM,
                comp: Comp::Float,
                dim: sv_shader::ImageDim::D2,
                arrayed: false,
                multisampled: false,
                storage: true,
                mip_count: 1,
            },
            lease: lease.clone(),
        }],
        push: vec![],
        uses: vec![InputUse::Image {
            path,
            image: storage_output(&lease),
            dependency: None,
            storage: true,
            write,
        }],
    }
}

#[test]
fn shadow_write_only_output_needs_no_producer_but_read_storage_does() {
    let path = ResourcePath::user(2, 0x60);
    // Without reflection proof every image still needs a producer.
    assert!(validate_packet(&storage_packet(true), &write_only(&[])).is_err());
    validate_packet(&storage_packet(true), &write_only(std::slice::from_ref(&path))).unwrap();
    // A use not marked as a write is never admitted without a producer.
    assert!(
        validate_packet(&storage_packet(false), &write_only(std::slice::from_ref(&path))).is_err()
    );
    // Another reflected path's proof does not cover this one.
    assert!(
        validate_packet(&storage_packet(true), &write_only(&[ResourcePath::user(2, 0x40)])).is_err()
    );
    assert!(overwrites_without_producer(&path, true, true, std::slice::from_ref(&path)));
    assert!(!overwrites_without_producer(&path, false, true, std::slice::from_ref(&path)));
    assert!(!overwrites_without_producer(&path, true, false, std::slice::from_ref(&path)));
}

#[test]
fn shadow_overwrite_discards_only_untracked_ranges() {
    let mip0 = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1);
    let mip1 = mip0.base_mip_level(1);
    assert!(range_untracked(mip0, &[]));
    assert!(range_untracked(mip0, &[(0, 3, 0, 1, None)]));
    assert!(range_untracked(
        mip0,
        &[(0, 1, 0, 1, Some(vk::ImageLayout::UNDEFINED))]
    ));
    let general = [(1, 2, 0, 1, Some(vk::ImageLayout::GENERAL))];
    assert!(range_untracked(mip0, &general));
    assert!(!range_untracked(mip1, &general));
    assert!(!range_untracked(
        mip0,
        &[(0, 3, 0, 1, Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL))]
    ));
}

// CS131 binding 0 shape (R16G16 image, dmask=1 stores): OpImageRead at the
// store coordinate, OpCompositeExtract of the kept channels, OpCompositeConstruct
// with the new R value, OpImageWrite at the same coordinate id.
// Ids: 8 = loaded image, 10 = coordinate, 13 = read texel, 16 = new R value.
const RMW_READ: &[u32] = &[98, 20, 13, 8, 10];
const RMW_KEEP_G: &[u32] = &[81, 21, 14, 13, 1];
const RMW_KEEP_B: &[u32] = &[81, 21, 18, 13, 2];
const RMW_TEXEL: &[u32] = &[80, 20, 15, 16, 14, 18, 18];

#[test]
fn shadow_storage_access_separates_write_only_channel_preserving_and_reads() {
    use StorageAccess::*;
    let written = storage_module(&[&[99, 8, 10, 11], &[104, 12, 13, 8]]);
    assert_eq!(spirv_storage_access(&written, 0, 4), WriteOnly);
    let rmw = storage_module(&[
        &[104, 12, 30, 8],
        RMW_READ,
        RMW_KEEP_G,
        RMW_KEEP_B,
        RMW_TEXEL,
        &[99, 8, 10, 15],
    ]);
    assert_eq!(spirv_storage_access(&rmw, 0, 4), ChannelPreserving);
    assert!(!spirv_binding_write_only(&rmw, 0, 4));
    // A second load of the same variable is the same image.
    let reloaded = storage_module(&[
        RMW_READ,
        RMW_KEEP_G,
        RMW_TEXEL,
        &[61, 5, 9, 7],
        &[99, 9, 10, 15],
    ]);
    assert_eq!(spirv_storage_access(&reloaded, 0, 4), ChannelPreserving);
    // Written back at another coordinate id: a real read of another texel.
    let moved = storage_module(&[RMW_READ, RMW_KEEP_G, RMW_TEXEL, &[99, 8, 17, 15]]);
    assert_eq!(spirv_storage_access(&moved, 0, 4), ReadsContents);
    // A kept channel also feeds arithmetic (OpFAdd): the contents are read.
    let computed = storage_module(&[
        RMW_READ,
        RMW_KEEP_G,
        &[129, 21, 19, 14, 14],
        RMW_TEXEL,
        &[99, 8, 10, 15],
    ]);
    assert_eq!(spirv_storage_access(&computed, 0, 4), ReadsContents);
    // The read value reaches another image's write.
    let other = storage_module(&[RMW_READ, RMW_KEEP_G, RMW_TEXEL, &[99, 40, 10, 15]]);
    assert_eq!(spirv_storage_access(&other, 0, 4), ReadsContents);
    // A read never written back (dead or consumed elsewhere) is a read.
    let dead = storage_module(&[&[99, 8, 10, 11], &[98, 12, 13, 8, 10]]);
    assert_eq!(spirv_storage_access(&dead, 0, 4), ReadsContents);
    // Image operands on the read (e.g. Sample) are not the plain dmask form.
    let operands = storage_module(&[
        &[98, 20, 13, 8, 10, 0x40, 22],
        RMW_KEEP_G,
        RMW_TEXEL,
        &[99, 8, 10, 15],
    ]);
    assert_eq!(spirv_storage_access(&operands, 0, 4), ReadsContents);
    // Channels of two different reads mixed into one texel.
    let mixed = storage_module(&[
        RMW_READ,
        &[98, 20, 23, 8, 24],
        RMW_KEEP_G,
        &[81, 21, 25, 23, 2],
        &[80, 20, 15, 16, 14, 25, 25],
        &[99, 8, 10, 15],
    ]);
    assert_eq!(spirv_storage_access(&mixed, 0, 4), ReadsContents);
    // The read value used as the coordinate of the write.
    let indexed = storage_module(&[RMW_READ, RMW_KEEP_G, &[99, 8, 14, 11]]);
    assert_eq!(spirv_storage_access(&indexed, 0, 4), ReadsContents);
    // Read-modify-write without any OpImageWrite cannot exist; unwritten.
    let unwritten = storage_module(&[RMW_READ, RMW_KEEP_G, RMW_TEXEL]);
    assert_eq!(spirv_storage_access(&unwritten, 0, 4), ReadsContents);
    // Another binding is not classified by this one's uses.
    assert_eq!(spirv_storage_access(&rmw, 0, 3), ReadsContents);
}

#[test]
fn shadow_channel_preserving_output_is_admitted_without_producer_but_true_read_is_not() {
    let path = ResourcePath::user(2, 0x60);
    // MV-08 CS131 USER[2]+0x60: preserved channels need previous contents only.
    validate_packet(&storage_packet(true), &preserving(std::slice::from_ref(&path))).unwrap();
    assert!(preserves_previous_contents(
        &path,
        true,
        true,
        &preserving(std::slice::from_ref(&path))
    ));
    // Not a storage write: never admitted without a producer.
    assert!(
        validate_packet(&storage_packet(false), &preserving(std::slice::from_ref(&path))).is_err()
    );
    assert!(!preserves_previous_contents(
        &path,
        false,
        true,
        &preserving(std::slice::from_ref(&path))
    ));
    // A true read (classified ReadsContents, so in neither list) still needs
    // its producer; another path's proof does not cover it.
    assert!(validate_packet(&storage_packet(true), &StorageWrites::default()).is_err());
    assert!(
        validate_packet(&storage_packet(true), &preserving(&[ResourcePath::user(2, 0x40)])).is_err()
    );
    // Preserving is not write-only: the discard path is not taken for it.
    assert!(!overwrites_without_producer(
        &path,
        true,
        true,
        &preserving(std::slice::from_ref(&path)).write_only
    ));
}

#[test]
fn shadow_channel_preserving_contents_come_from_tracker_or_first_use_clear() {
    let mip0 = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1);
    // Tracked contents from any earlier frame or pass: keep their layout edge.
    for layout in [
        vk::ImageLayout::GENERAL,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
    ] {
        assert_eq!(
            preserved_contents_plan(mip0, &[(0, 3, 0, 1, Some(layout))]).unwrap(),
            PreservedPlan::Tracked
        );
    }
    // Never had contents (absent, untracked or UNDEFINED): first-use clear.
    assert_eq!(
        preserved_contents_plan(mip0, &[]).unwrap(),
        PreservedPlan::FirstUseClear
    );
    assert_eq!(
        preserved_contents_plan(mip0, &[(0, 3, 0, 1, None)]).unwrap(),
        PreservedPlan::FirstUseClear
    );
    assert_eq!(
        preserved_contents_plan(mip0, &[(0, 1, 0, 1, Some(vk::ImageLayout::UNDEFINED))]).unwrap(),
        PreservedPlan::FirstUseClear
    );
    // Other mips tracked do not cover mip0.
    assert_eq!(
        preserved_contents_plan(mip0, &[(1, 2, 0, 1, Some(vk::ImageLayout::GENERAL))]).unwrap(),
        PreservedPlan::FirstUseClear
    );
    // Partly tracked: neither clear nor discard keeps the tracked cell.
    let two = mip0.level_count(2);
    assert!(preserved_contents_plan(two, &[(1, 1, 0, 1, Some(vk::ImageLayout::GENERAL))]).is_err());
    assert_eq!(
        preserved_contents_plan(two, &[(0, 2, 0, 1, Some(vk::ImageLayout::GENERAL))]).unwrap(),
        PreservedPlan::Tracked
    );
    // vkCmdClearColorImage needs TRANSFER_DST usage on a color range.
    let lease: Lease = Arc::new(6u8);
    let mut image = storage_output(&lease);
    assert!(ensure_first_use_clearable(&image).is_err());
    image.usage |= vk::ImageUsageFlags::TRANSFER_DST;
    ensure_first_use_clearable(&image).unwrap();
    image.range.aspect_mask = vk::ImageAspectFlags::DEPTH;
    assert!(ensure_first_use_clearable(&image).is_err());
}

#[test]
fn scene_input_admission_widened_to_classifier_and_reveal_read_only() {
    use ClassifierKernel::*;
    let image = ImageInput {
        engine_backing: 1,
        publication: NonZeroU64::new(1).unwrap(),
        image: vk::Image::from_raw(1),
        view: vk::ImageView::from_raw(2),
        format: vk::Format::R8G8B8A8_UNORM,
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        total_mips: 1,
        total_layers: 1,
        backing_extent: [16, 16],
        lease: Arc::new(1u8),
    };
    let scene = |storage: bool, write: bool| InputUse::SceneImage {
        path: ResourcePath::user(2, 0x260),
        image: image.clone(),
        hash: 0xFE00_AECB,
        storage,
        write,
    };
    let buffer = InputUse::SceneBuffer {
        path: ResourcePath::user(2, 0xa0),
        buffer: crate::startup_reader_draws::BufferSlice {
            buffer: vk::Buffer::from_raw(3),
            offset: 0,
            range: 0x800,
            lease: Arc::new(2u8),
        },
        hash: 0x6E87_25E4,
    };
    // CS121/CS122 keep read-write scene views.
    for k in [UnifiedClearRaster, UnifiedClearRay] {
        let p = ShadowProgram::Classifier(k);
        assert!(scene_input_admitted(p, &scene(true, true)));
        assert!(scene_input_admitted(p, &scene(false, false)));
        assert!(scene_input_admitted(p, &buffer));
    }
    // CS123..CS130 and CS137..CS154: read-only scene inputs only.
    let mut widened: Vec<ShadowProgram> = [
        ClassifyTiles,
        BalanceCost,
        ReduceRaster,
        ReduceRay,
        CopyCounts,
        WriteRasterList,
        WriteRayList,
        SetDirectionalVisible,
    ]
    .into_iter()
    .map(ShadowProgram::Classifier)
    .collect();
    for i in 0..18 {
        widened.push(ShadowProgram::Reveal(RevealSlot::new(i).unwrap()));
    }
    for p in widened {
        assert!(scene_input_admitted(p, &scene(false, false)), "{p:?}");
        assert!(scene_input_admitted(p, &scene(true, false)), "{p:?}");
        assert!(scene_input_admitted(p, &buffer), "{p:?}");
        assert!(!scene_input_admitted(p, &scene(true, true)), "{p:?}");
    }
    // Other programs never admit scene inputs.
    let other = ShadowProgram::Directional {
        copy: false,
        bvh8: false,
    };
    assert!(!scene_input_admitted(other, &scene(false, false)));
    assert!(!scene_input_admitted(other, &buffer));
}
