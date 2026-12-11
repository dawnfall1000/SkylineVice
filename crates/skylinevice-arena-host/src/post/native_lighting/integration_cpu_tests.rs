use super::super::light_numeric::{NumericArgs, NumericEnvironment, TimecycleNumeric};
use super::*;
use crate::startup_deferred_tiled_vk::{Binding, Resource};
use ash::vk::Handle;
use std::{cell::UnsafeCell, ptr::NonNull};
use sv_prim::bind_tables::ring::{RingLimits, RingMemory, RingPage};
#[path = "cpu_test_inputs.rs"]
mod inputs;
struct Bytes(UnsafeCell<Box<[u8]>>);
// Test-only serial ring writes; aliases are retained but not concurrently read.
unsafe impl Send for Bytes {}
unsafe impl Sync for Bytes {}
struct Memory;
impl RingMemory for Memory {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        let owner = Arc::new(Bytes(UnsafeCell::new(
            vec![0u8; size as usize].into_boxed_slice(),
        )));
        let mapped = NonNull::new(unsafe { (&mut *owner.0.get()).as_mut_ptr() }).unwrap();
        Ok(RingPage {
            buffer: vk::Buffer::from_raw(101),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: true,
            lease: owner,
        })
    }
}
fn ring() -> FrameRing {
    FrameRing::new(
        Box::new(Memory),
        RingLimits {
            min_storage_buffer_offset_alignment: 16,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 16,
        },
        1 << 20,
    )
}
fn frame() -> FrameIdentity {
    FrameIdentity {
        view: 3,
        selected_scene_row: 19,
        publication: 41,
    }
}
fn camera() -> Camera {
    Camera {
        axis: [0., 0., 1., 0.],
        origin: [0.; 4],
    }
}
fn empty_gather() -> SortedGather<LightResource> {
    SortedGather {
        frame: frame(),
        camera: camera(),
        flags_mode_byte: 0,
        maximum: 1.,
        numeric_environment: inputs::environment(),
        lights: vec![],
    }
}
#[test]
fn integrated_cpu_empty_upload_preserves_bins_two_flags_and_pending_history() {
    let history = LightHistory::new();
    let mut ring = ring();
    let cpu = prepare_cpu(
        frame(),
        camera(),
        99,
        empty_gather(),
        &history,
        vec![],
        NumericVisibility::RecorderPrivate,
        &mut ring,
    )
    .unwrap();
    assert!(cpu.payload.uploads.numeric.is_none() && cpu.payload.classifier.is_none());
    let uploads = &cpu.payload.uploads;
    assert_eq!(
        (
            uploads.bins.range,
            uploads.flags_a.range,
            uploads.flags_b.range
        ),
        (0x1004, 0x30, 0x30)
    );
    assert_ne!(uploads.flags_a.offset, uploads.flags_b.offset);
    assert_eq!(
        &unsafe { uploads.bins.bytes() }[..0x1002],
        cpu.payload.batch.depth_bins_and_footer.as_ref()
    );
    assert_eq!(&unsafe { uploads.bins.bytes() }[0x1002..], &[0, 0]);
    assert_eq!(history.version(), 0);
    assert_eq!(cpu.history.base_version(), 0);
}
#[test]
fn integrated_cpu_frame_and_camera_mismatch_refuse_before_publication() {
    let history = LightHistory::new();
    let mut ring = ring();
    let mut foreign = frame();
    foreign.publication += 1;
    assert!(
        prepare_cpu(
            foreign,
            camera(),
            99,
            empty_gather(),
            &history,
            vec![],
            NumericVisibility::RecorderPrivate,
            &mut ring
        )
        .is_err()
    );
    let mut changed = camera();
    changed.axis[0] = -0.;
    assert!(
        prepare_cpu(
            frame(),
            changed,
            99,
            empty_gather(),
            &history,
            vec![],
            NumericVisibility::RecorderPrivate,
            &mut ring
        )
        .is_err()
    );
}
#[test]
fn integrated_cpu_binding_join_rejects_reused_handle_wrong_range_and_owner() {
    let mut ring = ring();
    let slice = ring.write(&[7; 512], 512).unwrap();
    let path = sv_shader::ResourcePath::user(2, 0x1b0);
    let mut binding = Binding {
        binding: 7,
        source: path.clone(),
        resource: Resource::Buffer(
            vk::DescriptorBufferInfo::default()
                .buffer(slice.buffer)
                .offset(slice.offset)
                .range(slice.range),
        ),
        lease: slice.lease.clone(),
    };
    assert!(require_buffer(std::slice::from_ref(&binding), &path, &slice).is_ok());
    binding.lease = Arc::new(());
    assert!(require_buffer(std::slice::from_ref(&binding), &path, &slice).is_err());
    binding.lease = slice.lease.clone();
    binding.resource = Resource::Buffer(
        vk::DescriptorBufferInfo::default()
            .buffer(slice.buffer)
            .offset(slice.offset + 16)
            .range(slice.range),
    );
    assert!(require_buffer(std::slice::from_ref(&binding), &path, &slice).is_err());
}
#[test]
fn integrated_cpu_upload_lease_keeps_bytes_live_after_owner_drop() {
    let mut ring = ring();
    let slice = ring.write(&[9; 512], 512).unwrap();
    let weak = Arc::downgrade(&slice.lease);
    let retained = slice.clone();
    drop(slice);
    drop(ring);
    assert!(weak.upgrade().is_some());
    assert_eq!(unsafe { retained.bytes() }[511], 9);
    drop(retained);
    assert!(weak.upgrade().is_none());
}
#[test]
fn integrated_nonempty_numeric_kernel_feeds_exact_immutable_upload() {
    // Authored CPU-only source data, not a purported title capture or sort oracle.
    use super::super::{
        interface::LightResources,
        light_numeric::{LightBytes, ProxyInputs},
        worklists::GatheredLight,
    };
    let mut light = LightBytes(Box::new([0; 976]));
    for (offset, word) in [
        (0x84, 1u32),
        (0x40, 1f32.to_bits()),
        (0x33c, 1f32.to_bits()),
        (0x324, 0.5f32.to_bits()),
    ] {
        light.0[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    let mut gather = empty_gather();
    gather.lights.push(GatheredLight {
        title_index: 7,
        light,
        resources: LightResources {
            texture0: None,
            texture1: None,
            resource2: None,
        },
        dimensions: [1; 2],
        resource_mode_byte: 1,
        lookup_slot: -1,
        lookup_a2: false,
        source_bit_a: false,
        separate_history_flag: false,
        override_p: false,
        aux_word: 0,
        source_flag_word: 0,
        proxy_inputs: ProxyInputs {
            radius: 1.,
            sincos: None,
            viewport_default_lane1: 1.,
        },
    });
    let history = LightHistory::new();
    let mut ring = ring();
    let cpu = prepare_cpu(
        frame(),
        camera(),
        99,
        gather,
        &history,
        vec![],
        NumericVisibility::RecorderPrivate,
        &mut ring,
    )
    .unwrap();
    assert_eq!(cpu.payload.batch.title_light_ids, vec![7]);
    assert_eq!(cpu.payload.batch.numeric[0].scalar_30_u8, 128);
    let numeric = cpu.payload.uploads.numeric.as_ref().unwrap();
    assert_eq!(numeric.range, 512);
    assert_eq!(
        &unsafe { numeric.bytes() }[0x30..0x34],
        &128u32.to_le_bytes()
    );
    assert_eq!(cpu.payload.uploads.proxies[0].as_ref().unwrap().range, 136);
    assert_eq!(history.version(), 0);
}
#[test]
fn integrated_camera_signed_zero_and_nan_are_bitwise_snapshots() {
    let a = camera();
    let mut b = a;
    b.origin[1] = -0.;
    assert!(!camera_equal(a, b));
    b.origin[1] = f32::from_bits(0x7fc00001);
    assert!(camera_equal(b, b));
    let mut c = b;
    c.origin[1] = f32::from_bits(0x7fc00002);
    assert!(!camera_equal(b, c));
}
