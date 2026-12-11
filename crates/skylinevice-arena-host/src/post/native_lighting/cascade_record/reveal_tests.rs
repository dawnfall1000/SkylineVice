use super::*;
#[test]
fn reveal_pins_cover_all18_and_every_edit_is_equal_width_disjoint() {
    assert_eq!(pins::PINS.len(), 18);
    let mut edits = 0;
    for (i, p) in pins::PINS.iter().enumerate() {
        assert_eq!(p.ordinal, 137 + i as u32);
        assert_ne!(p.code_sha, p.transformed_sha);
        let mut end = 0;
        for e in p.edits {
            assert!(e.pc >= end && e.pc % 4 == 0);
            assert_eq!(e.before.len(), e.after.len());
            end = e.pc + 4 * e.before.len();
            assert!(end <= p.code_len);
            edits += 1;
        }
    }
    assert_eq!(edits, 162);
    assert_ne!(sampled_path(), ResourcePath::user(2, 0x10000));
}
#[test]
fn reveal_adapter_rejects_unknown_truncated_modified_or_already_transformed_source() {
    assert!(transform(136, &[0; 304], &[]).is_err());
    for p in pins::PINS {
        assert!(transform(p.ordinal, &[0; 304], &vec![0; p.code_len]).is_err());
    }
    let e = Edit {
        pc: 0,
        before: &[1, 2],
        after: &[3, 4],
    };
    let mut bytes = [1u32, 2]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    apply_edits(&mut bytes, std::slice::from_ref(&e)).unwrap();
    assert!(apply_edits(&mut bytes, std::slice::from_ref(&e)).is_err());
}
#[test]
fn reveal_edit_ranges_reject_overlap_alignment_width_and_overflow() {
    for e in [
        Edit {
            pc: 1,
            before: &[0],
            after: &[0],
        },
        Edit {
            pc: 0,
            before: &[0],
            after: &[],
        },
        Edit {
            pc: usize::MAX - 3,
            before: &[0, 0],
            after: &[0, 0],
        },
        Edit {
            pc: 8,
            before: &[0],
            after: &[0],
        },
    ] {
        assert!(apply_edits(&mut [0; 8], &[e]).is_err());
    }
    assert!(
        apply_edits(
            &mut [0; 8],
            &[
                Edit {
                    pc: 0,
                    before: &[0, 0],
                    after: &[0, 0]
                },
                Edit {
                    pc: 4,
                    before: &[0],
                    after: &[0]
                }
            ]
        )
        .is_err()
    );
}
#[test]
fn reveal_direct_reflection_requires_single_float2d_not_runtime_or_storage() {
    let d = sv_shader::Descriptor {
        set: 0,
        binding: 37,
        source: sampled_path(),
        writable: false,
        kind: DescKind::SampledImage {
            dim: sv_shader::ImageDim::D2,
            arrayed: false,
            ms: false,
            comp: Comp::Float,
        },
        detail: sv_shader::BindingDetail::Single,
    };
    assert_eq!(sampled_descriptor_list(&[d.clone()]).unwrap().binding, 37);
    assert!(sampled_descriptor_list(&[]).is_err());
    assert!(sampled_descriptor_list(&[d.clone(), d.clone()]).is_err());
    for bad in [
        sv_shader::Descriptor {
            writable: true,
            ..d.clone()
        },
        sv_shader::Descriptor {
            kind: DescKind::SampledImage {
                dim: sv_shader::ImageDim::D2,
                arrayed: false,
                ms: true,
                comp: Comp::Float,
            },
            ..d.clone()
        },
        sv_shader::Descriptor {
            detail: sv_shader::BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: sv_shader::ImageDim::D2,
            },
            ..d.clone()
        },
    ] {
        assert!(sampled_descriptor_list(&[bad]).is_err());
    }
}
#[test]
fn reveal_scene13_views_require_primary_color_range_and_same_storage_backing() {
    use sv_frame::startup_scene_registry::Scene13SourceView;
    let p = Scene13SourceView {
        image: vk::Image::from_raw(101),
        view: vk::ImageView::from_raw(102),
        format: vk::Format::R32_SFLOAT,
        extent: vk::Extent2D {
            width: 1931,
            height: 1081,
        },
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        samples: vk::SampleCountFlags::TYPE_1,
        effective_usage: vk::ImageUsageFlags::SAMPLED,
        backing_usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
        backing_identity: NonZeroU64::new(73).unwrap(),
    };
    let s = Scene13SourceView {
        view: vk::ImageView::from_raw(103),
        effective_usage: vk::ImageUsageFlags::STORAGE,
        ..p
    };
    let image = ImageInput {
        engine_backing: 73,
        publication: NonZeroU64::new(99).unwrap(),
        image: p.image,
        view: p.view,
        format: p.format,
        usage: p.effective_usage,
        range: p.range,
        total_mips: 1,
        total_layers: 1,
        backing_extent: [1931, 1081],
        lease: Arc::new(1u8),
    };
    validate_source_views(&image, &p, &s).unwrap();
    for mut bad in [
        image.clone(),
        image.clone(),
        image.clone(),
        image.clone(),
        image.clone(),
    ]
    .into_iter()
    .enumerate()
    {
        match bad.0 {
            0 => bad.1.view = s.view,
            1 => bad.1.usage = vk::ImageUsageFlags::STORAGE,
            2 => bad.1.range.aspect_mask = vk::ImageAspectFlags::DEPTH,
            3 => bad.1.range.level_count = 2,
            _ => bad.1.engine_backing += 1,
        };
        assert!(validate_source_views(&bad.1, &p, &s).is_err());
    }
    assert!(
        validate_source_views(
            &image,
            &p,
            &Scene13SourceView {
                backing_identity: NonZeroU64::new(74).unwrap(),
                ..s
            }
        )
        .is_err()
    );
}

#[test]
fn reveal_frame_scene_and_publication_must_match_classifier_receipt() {
    use super::super::super::interface::FrameIdentity;
    let frame = FrameIdentity {
        view: 1,
        selected_scene_row: 2,
        publication: 3,
    };
    require_frame(frame, frame).unwrap();
    for wrong in [
        FrameIdentity { view: 2, ..frame },
        FrameIdentity {
            selected_scene_row: 3,
            ..frame
        },
        FrameIdentity {
            publication: 4,
            ..frame
        },
        FrameIdentity {
            publication: 0,
            ..frame
        },
    ] {
        assert!(require_frame(frame, wrong).is_err());
    }
}
#[test]
fn reveal_native_only_path_refuses_slot_resolution_and_binding_collisions() {
    let mut packet = BindingPacket {
        bindings: vec![],
        push: vec![],
        uses: vec![],
    };
    require_intercepted_path(&packet, 37).unwrap();
    packet.bindings.push(Binding {
        source: sampled_path(),
        binding: 36,
        resource: Resource::Sampler(vk::Sampler::null()),
        lease: Arc::new(1u8),
    });
    assert!(require_intercepted_path(&packet, 37).is_err());
    packet.bindings[0].source = ResourcePath::user(2, 0x10);
    require_intercepted_path(&packet, 37).unwrap();
    packet.bindings[0].binding = 37;
    assert!(require_intercepted_path(&packet, 37).is_err());
}
#[test]
fn reveal_content_identity_is_separate_and_retained_lease_outlives_snapshot() {
    let lease: Lease = Arc::new(1u8);
    let weak = Arc::downgrade(&lease);
    let image = ImageInput {
        engine_backing: 71,
        publication: NonZeroU64::new(99).unwrap(),
        image: vk::Image::from_raw(101),
        view: vk::ImageView::from_raw(102),
        format: vk::Format::R32_SFLOAT,
        usage: vk::ImageUsageFlags::SAMPLED,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
        total_mips: 1,
        total_layers: 1,
        backing_extent: [1931, 1081],
        lease: lease.clone(),
    };
    require_content(&image, image.written_resource(), image.publication).unwrap();
    for resource in [
        WrittenResource::Buffer(101),
        WrittenResource::Image {
            backing: 72,
            image: 101,
        },
        WrittenResource::Image {
            backing: 71,
            image: 102,
        },
    ] {
        assert!(require_content(&image, resource, image.publication).is_err());
    }
    assert!(
        require_content(
            &image,
            image.written_resource(),
            NonZeroU64::new(71).unwrap()
        )
        .is_err()
    );
    // Exercise the same Arc-erased lease retained by prepared image bindings.
    let retained = image.lease.clone();
    drop(lease);
    drop(image);
    assert!(weak.upgrade().is_some());
    drop(retained);
    assert!(weak.upgrade().is_none());
}

/// Parent-only actual-original static transformation/lowering fixture, no GPU.
#[test]
#[ignore = "parent-only original shader archive static fixture; no GPU"]
fn reveal_all18_original_selected_transforms_preserve_control_samples_and_numeric_reads() {
    use std::io::{Read, Seek, SeekFrom};
    use sv_shader::decode::Enc;
    let path = std::env::var("SKYLINEVICE_LIGHTING_SOURCE_ARCHIVE")
        .expect("original shaders.rpf required");
    let mut archive = std::fs::File::open(path).unwrap();
    // Offsets are reproduction locators, not shipped shader data.
    for p in pins::PINS {
        archive.seek(SeekFrom::Start(p.archive_offset)).unwrap();
        let mut sga = vec![0; 16 + 304 + p.code_len];
        archive.read_exact(&mut sga).unwrap();
        assert_eq!(&sga[..8], b"sgaProg\0");
        let header = &sga[16..320];
        let original = &sga[320..];
        let (native, key) = transform(p.ordinal, header, original).unwrap();
        assert_eq!(key.version, VERSION);
        assert!(transform(p.ordinal, header, &native).is_err());
        let before = sv_shader::decode::decode_program_general(original).unwrap();
        let after = sv_shader::decode::decode_program_general(&native).unwrap();
        for i in &before.ins {
            if p.edits.iter().any(|e| e.pc == i.pc as usize) {
                continue;
            }
            let kept = after.ins.iter().find(|k| k.pc == i.pc).unwrap();
            assert_eq!(&i.w[..usize::from(i.nw)], &kept.w[..usize::from(kept.nw)]);
        }
        assert_eq!(
            before.ins.iter().filter(|i| i.enc == Enc::MIMG).count(),
            after.ins.iter().filter(|i| i.enc == Enc::MIMG).count()
        );
        let input = sv_shader::fxdb::extracted_stage_input(
            sv_shader::StageKey {
                family: 5,
                ordinal: p.ordinal,
            },
            header,
            &native,
            None,
        )
        .unwrap();
        let mut hints = sv_shader::reflect::ReflectOptions::default();
        hints
            .comp_hints
            .insert(ResourcePath::user(2, 0x620).key(), Comp::Uint);
        let lowered =
            sv_shader::lower_with_reflection(&input, &Options::default(), &hints).unwrap();
        sampled_descriptor(&lowered).unwrap();
        assert_eq!(
            lowered.workgroup,
            Some(
                ShadowProgram::Reveal(RevealSlot::new(p.ordinal - 137).unwrap())
                    .local()
                    .unwrap()
            )
        );
        assert!(sv_shader::harness::spvcheck::check_module(&lowered.spirv).ok());
    }
}
