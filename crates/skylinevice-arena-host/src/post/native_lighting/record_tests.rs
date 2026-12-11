use super::*;
use ash::vk::Handle;
#[test]
fn infinite_shade_and_transition_clear_are_exclusive_source_branches() {
    assert_eq!(infinite_kernel(0, 0), None);
    assert_eq!(infinite_kernel(1, 0), Some(Kernel::InfiniteShade));
    assert_eq!(infinite_kernel(7, 3), Some(Kernel::InfiniteShade));
    assert_eq!(infinite_kernel(0, 3), Some(Kernel::InfiniteClear));
}
fn frame() -> FrameIdentity {
    FrameIdentity {
        view: 3,
        selected_scene_row: 19,
        publication: 41,
    }
}
#[test]
fn cross_kind_sequence_keeps_compute_after_proxy_and_refuses_omissions() {
    assert!(
        validate_sequence(
            &[
                Operation::Compute(0),
                Operation::Raster(0),
                Operation::Compute(1)
            ],
            2,
            1
        )
        .is_ok()
    );
    assert!(validate_sequence(&[Operation::Compute(0), Operation::Raster(0)], 2, 1).is_err());
    assert!(
        validate_sequence(
            &[
                Operation::Compute(1),
                Operation::Raster(0),
                Operation::Compute(0)
            ],
            2,
            1
        )
        .is_err()
    );
}

#[test]
fn upload_ranges_are_distinct_and_empty_bins_still_publish() {
    assert!(validate_upload_contract(0, 0, 0x1002, 0x30, 0x30).is_ok());
    assert!(validate_upload_contract(384, 384 * 512, 0x1002, 0x30, 0x30).is_ok());
    assert!(validate_upload_contract(1, 512, 512, 0x30, 0x30).is_err());
    assert!(validate_upload_contract(385, 385 * 512, 0x1002, 0x30, 0x30).is_err());
    assert!(validate_upload_contract(3, 3 * 512, 0x1002, 0x60, 0).is_err());
}
#[test]
fn reset_count_domains_and_padding_are_not_conflated() {
    assert_eq!(reset_grid(0, 128, 64).unwrap(), None);
    assert_eq!(reset_grid(33, 128, 32).unwrap(), Some([2, 1, 1]));
    assert_eq!(reset_grid(65, 128, 64).unwrap(), Some([2, 1, 1]));
    assert!(reset_grid(65, 127, 64).is_err());
    assert!(reset_grid(u32::MAX, u32::MAX, 64).is_err());
}
#[test]
fn resource_span_overflow_foreign_generation_and_usage_refuse() {
    let make = |offset, range, usage| Access::Buffer {
        publication: Publication {
            frame: frame(),
            generation: 2,
        },
        info: vk::DescriptorBufferInfo::default()
            .buffer(vk::Buffer::from_raw(1))
            .offset(offset)
            .range(range),
        usage,
        texel_view: None,
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
        lease: Arc::new(()),
    };
    assert!(
        make(0, 48, vk::BufferUsageFlags::STORAGE_BUFFER)
            .validate(frame())
            .is_ok()
    );
    assert!(
        make(u64::MAX - 4, 8, vk::BufferUsageFlags::STORAGE_BUFFER)
            .validate(frame())
            .is_err()
    );
    assert!(
        make(0, 48, vk::BufferUsageFlags::UNIFORM_BUFFER)
            .validate(frame())
            .is_err()
    );
    let mut changed = frame();
    changed.publication += 1;
    assert!(
        make(0, 48, vk::BufferUsageFlags::STORAGE_BUFFER)
            .validate(changed)
            .is_err()
    );
}
#[test]
fn proxy_bucket_selection_keeps_original_order_and_index_roots() {
    assert_eq!(
        (0..4)
            .map(|i| ProxyKind::Bucket(i).variation().unwrap())
            .collect::<Vec<_>>(),
        [1, 5, 7, 3]
    );
    assert_eq!(
        (0..4)
            .map(|i| ProxyKind::Bucket(i).indices())
            .collect::<Vec<_>>(),
        [36, 36, 36, 42]
    );
    assert_eq!(ProxyKind::Portal.variation().unwrap(), 8);
    assert!(ProxyKind::Bucket(4).variation().is_err());
}
#[test]
fn selected_incomplete_plan_is_not_successful_skip() {
    let requirements = FrameRequirements {
        frame: frame(),
        legacy_selected: true,
        tiled_selected: true,
        ray_path: RayPath::OffByTitle,
        gi_selected: false,
        rt_laser_selected: false,
        selected_kernels: vec![Kernel::DepthPrefix(0), Kernel::TileMaskReset],
        sequence: vec![Operation::Compute(0), Operation::Compute(1)],
        light_count: 0,
        previous_infinite_count: 0,
        bounds_count: 0,
        proxy_counts: [0; 4],
        portal_instances: 0,
        service_reads: vec![],
    };
    // Both gates may be true; nevertheless no fake compute placeholders can
    // satisfy the selected kernel list. No Vulkan handles are instantiated.
    assert!(
        PreparedLighting::prepare(
            requirements,
            vec![],
            vec![],
            vec![],
            &[],
            NumericVisibility::RecorderPrivate
        )
        .is_err()
    );
}
