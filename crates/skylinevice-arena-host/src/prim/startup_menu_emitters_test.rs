use super::*;
use ash::{Device, vk::Handle};
use std::ffi::c_void;

thread_local! {
    static CALLS: RefCell<Vec<[u32; 3]>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn bind(_: vk::CommandBuffer, _: vk::PipelineBindPoint, _: vk::Pipeline) {
    CALLS.with_borrow_mut(|calls| calls.push([11, 0, 0]));
}

unsafe extern "system" fn sets(
    _: vk::CommandBuffer,
    _: vk::PipelineBindPoint,
    _: vk::PipelineLayout,
    first: u32,
    count: u32,
    _: *const vk::DescriptorSet,
    dynamic: u32,
    _: *const u32,
) {
    CALLS.with_borrow_mut(|calls| calls.push([first, count, dynamic]));
}

unsafe extern "system" fn push(
    _: vk::CommandBuffer, _: vk::PipelineLayout, stages: vk::ShaderStageFlags,
    offset: u32, size: u32, values: *const c_void,
) {
    assert_eq!((stages, offset, size), (vk::ShaderStageFlags::COMPUTE, 0, 8));
    let words = values.cast::<u32>();
    CALLS.with_borrow_mut(|calls| calls.push([12, unsafe { words.read_unaligned() }, unsafe { words.add(1).read_unaligned() }]));
}

unsafe extern "system" fn issue(_: vk::CommandBuffer, x: u32, y: u32, z: u32) {
    CALLS.with_borrow_mut(|calls| calls.push([x, y, z]));
}

#[test]
fn recording_binds_and_dispatches_only_after_validation_and_retention() {
    let device = unsafe {
        Device::load_with(
            |name| -> *const c_void {
                match name.to_bytes() {
                    b"vkCmdBindPipeline" => bind as *const c_void,
                    b"vkCmdBindDescriptorSets" => sets as *const c_void,
                    b"vkCmdPushConstants" => push as *const c_void,
                    b"vkCmdDispatch" => issue as *const c_void,
                    _ => std::ptr::null(),
                }
            },
            vk::Device::from_raw(1),
        )
    };
    let mut retained = Vec::new();
    let mut retain = |lease| {
        CALLS.with_borrow_mut(|calls| calls.push([7, 0, 0]));
        retained.push(lease);
        Ok(())
    };
    let mut rec = Recording {
        device: &device,
        command: vk::CommandBuffer::from_raw(2),
        frame: 11,
        key: None,
        dynamic_rendering: false,
        retain: &mut retain,
    };
    let mut pass = PreparedCompute {
        pipeline: vk::Pipeline::from_raw(3),
        layout: vk::PipelineLayout::from_raw(4),
        descriptor_sets: vec![vk::DescriptorSet::from_raw(5)],
        max_groups: [256, 64, 16],
        push_constants: Some([9, 0, 0, 0, 7, 0, 0, 0]),
        generation: 10,
        lease: Arc::new(()),
    };
    assert!(record_compute(&mut rec, &pass, [9, 8, 7]).is_err());
    pass.generation = 11;
    assert!(record_compute(&mut rec, &pass, [9, 8, 17]).is_err());
    CALLS.with_borrow(|calls| assert!(calls.is_empty()));
    record_compute(&mut rec, &pass, [9, 8, 7]).unwrap();
    CALLS.with_borrow(|calls| {
        assert_eq!(&calls[..], &[[7, 0, 0], [11, 0, 0], [0, 1, 0], [12, 9, 7], [9, 8, 7]])
    });
    assert_eq!(retained.len(), 1);
    assert!(Arc::ptr_eq(&retained[0], &pass.lease));
}

#[test]
fn shared_direct_encoder_validates_each_axis_and_push_alignment() {
    let command = vk::CommandBuffer::from_raw(1);
    let set = vk::DescriptorSet::from_raw(4);
    let mut op = DirectCompute {
        pipeline: vk::Pipeline::from_raw(2),
        layout: vk::PipelineLayout::from_raw(3),
        sets: std::slice::from_ref(&set),
        push: &[0; 12],
        limits: [32, 16, 8],
    };
    for (groups, ok) in [([32, 16, 8], true), ([0, 1, 1], true),
        ([33, 1, 1], false), ([1, 17, 1], false), ([1, 1, 9], false)] {
        assert_eq!(op.validate(command, groups).is_ok(), ok);
    }
    assert!(op.validate(vk::CommandBuffer::null(), [1; 3]).is_err());
    op.push = &[0; 6];
    assert!(op.validate(command, [1; 3]).is_err());
    op.push = &[];
    let null_sets = [vk::DescriptorSet::null()];
    op.sets = &null_sets;
    assert!(op.validate(command, [1; 3]).is_err());
}

#[test]
fn unclaimed_dispatch_never_reads_guest_memory_and_scope_unwinds() {
    // Since the generic compute owner (t_74ef6494) an unclaimed dispatch reads the stage at
    // ctx+0x10 (stock 00920B80 semantics); a zeroed context stands in for the live one, and a
    // null stage is not a native stage, so the stock emitter continues.
    let ctx_a = vec![0u64; 0x40];
    let ctx_b = vec![0u64; 0x40];
    let (a, b) = (ctx_a.as_ptr() as usize, ctx_b.as_ptr() as usize);
    let status = |image, ctx| unsafe { skylinevice_menu_emit(image, DISPATCH, ctx, 9, 8, 7, 0) };
    assert_eq!(status(1, a), STOCK);
    let pass = Arc::new(PreparedCompute {
        pipeline: vk::Pipeline::null(),
        layout: vk::PipelineLayout::null(),
        descriptor_sets: Vec::new(),
        max_groups: [1; 3],
        push_constants: None,
        generation: 1,
        lease: Arc::new(()),
    });
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let _: Result<()> = with_compute_pass(1, 2, pass.clone(), || {
            assert_eq!(status(1, b), STOCK);
            assert!(with_compute_pass(1, 2, pass.clone(), || ()).is_err());
            panic!("scope test");
        });
    }));
    assert!(unwound.is_err());
    assert_eq!(Arc::strong_count(&pass), 1);
    assert_eq!(status(1, a), STOCK);
}
