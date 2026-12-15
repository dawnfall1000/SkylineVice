//! CPU metadata fixtures only: fake handles never reach a Vulkan function.
use super::*;
use std::{cell::UnsafeCell, ptr::NonNull};
use std::sync::atomic::AtomicUsize;
use sv_prim::bind_tables::ring::{RingLimits, RingMemory, RingPage};

struct Bytes(UnsafeCell<Box<[u128]>>);
// Fixtures serialize all mapped writes; no background reader exists.
unsafe impl Send for Bytes {}
unsafe impl Sync for Bytes {}
struct Memory(Arc<AtomicUsize>);
impl RingMemory for Memory {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let owner = Arc::new(Bytes(UnsafeCell::new(
            vec![u128::from_ne_bytes([0xa7; 16]); size.div_ceil(16) as usize].into_boxed_slice(),
        )));
        let mapped = NonNull::new(unsafe { (&mut *owner.0.get()).as_mut_ptr().cast() }).unwrap();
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
fn ring() -> (FrameRing, Arc<AtomicUsize>) {
    let allocations = Arc::new(AtomicUsize::new(0));
    (FrameRing::new(
        Box::new(Memory(allocations.clone())),
        RingLimits {
            min_storage_buffer_offset_alignment: 16,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 16,
        },
        1 << 16,
    ), allocations)
}
fn facts(slice: &RingSlice, range: u64) -> PlaneViewFacts {
    PlaneViewFacts {
        buffer: slice.buffer,
        generation: slice.generation,
        offset: slice.offset,
        range,
        view: vk::BufferView::from_raw(201),
        format: vk::Format::R32G32B32A32_SFLOAT,
        buffer_usage: vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
        view_usage: vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
        lease: Arc::new(()),
    }
}
fn texel() -> DescKind {
    DescKind::TexelBuffer { storage: false, comp: Comp::Float }
}

#[test]
fn shadow_plane_cleared_slot_has_no_bytes_and_only_readable_plane_descriptors() {
    // 0643BA40 / 0643D44B publish count << 6 bytes. At zero,
    // 00090C43 -> 0009114B clears the slot without retaining a view.
    let upload = QuadUpload::cleared();
    assert_eq!(upload.count(), 0);
    assert_eq!(upload.published_bytes(), 0);
    assert_eq!(upload.initialized_prefix(), 0);
    assert_eq!(upload.binding_bytes(), 0);
    assert!(matches!(upload.resource(&DescKind::StorageBuffer).unwrap(), Resource::NullPlaneBuffer));
    assert!(matches!(upload.resource(&texel()).unwrap(), Resource::NullPlaneTexel));
    assert!(upload.resource(&DescKind::TexelBuffer { storage: false, comp: Comp::Uint }).is_err());
    assert!(upload.resource(&DescKind::TexelBuffer { storage: true, comp: Comp::Float }).is_err());
}

#[test]
fn shadow_plane_cleared_bindings_retain_the_owner_only_at_plane_paths() {
    for (path, kind) in [
        (ResourcePath::user(2, 0x10), texel()),
        (ResourcePath::user(4, 0x30), DescKind::StorageBuffer),
    ] {
        let upload = QuadUpload::cleared();
        let weak = Arc::downgrade(&upload);
        for other in [ResourcePath::user(2, 0x30), ResourcePath::user(4, 0x10), ResourcePath::user(0, 0)] {
            assert!(upload.binding(other, 7, &kind).is_err());
        }
        let binding = upload.binding(path.clone(), 7, &kind).unwrap();
        assert_eq!(binding.source, path);
        assert_eq!(binding.binding, 7);
        drop(upload);
        assert!(weak.upgrade().is_some());
        drop(binding);
        assert!(weak.upgrade().is_none());
    }
}

#[test]
fn shadow_plane_existing_zero_count_preserves_real_contents_and_binding_range() {
    let (mut ring, allocations) = ring();
    let slice = ring.alloc(350 * 64, 16).unwrap();
    let view = facts(&slice, 64);
    let before = unsafe { slice.bytes() }.to_vec();
    let original_buffer = slice.buffer;
    let probe = slice.clone();
    // Fake facts for CPU validation only; acquisition itself issues no GPU calls.
    let upload = unsafe { QuadUpload::acquire_existing(slice, 0, 64, view) }.unwrap();
    assert_eq!(allocations.load(Ordering::SeqCst), 1);
    assert_eq!(upload.count(), 0);
    assert_eq!(upload.published_bytes(), 0);
    assert_eq!(upload.initialized_prefix(), 64);
    assert_eq!(upload.binding_bytes(), 64);
    match upload.resource(&DescKind::StorageBuffer).unwrap() {
        Resource::Buffer(info) => {
            assert_eq!(info.buffer, original_buffer);
            assert_eq!(info.range, 64);
        }
        _ => panic!("wrong descriptor"),
    }
    match upload.resource(&texel()).unwrap() {
        Resource::Texel { view, .. } => assert_eq!(view, vk::BufferView::from_raw(201)),
        _ => panic!("wrong descriptor"),
    }
    drop(upload); // Must not destroy an external VkBufferView.
    assert_eq!(unsafe { probe.bytes() }, before.as_slice());
}

#[test]
fn shadow_plane_existing_requires_initialized_whole_binding_even_for_zero_count() {
    let (mut ring, _) = ring();
    let slice = ring.alloc(350 * 64, 16).unwrap();
    assert!(validate_plane_owner(&slice, 0, 0, &facts(&slice, 64)).is_err());
    assert!(validate_plane_owner(&slice, 0, 64, &facts(&slice, 350 * 64)).is_err());
    assert!(validate_plane_owner(&slice, 0, slice.range + 1, &facts(&slice, 64)).is_err());
    assert!(validate_plane_owner(&slice, 0, 64, &facts(&slice, 0)).is_err());
    assert!(validate_plane_owner(&slice, 0, 64, &facts(&slice, vk::WHOLE_SIZE)).is_err());
    assert!(validate_plane_owner(&slice, 0, 64, &facts(&slice, 63)).is_err());
    assert!(validate_plane_owner(&slice, 0, 64, &facts(&slice, 64)).is_ok());
}

#[test]
fn shadow_plane_existing_rejects_mixed_allocation_generation_offset_format_and_view() {
    let (mut ring, _) = ring();
    let slice = ring.alloc(64, 16).unwrap();
    let good = facts(&slice, 64);
    let mut cases = vec![good.clone(); 5];
    cases[0].buffer = vk::Buffer::from_raw(102);
    cases[1].generation += 1;
    cases[2].offset += 16;
    cases[3].format = vk::Format::R32G32B32A32_UINT;
    cases[4].view = vk::BufferView::null();
    for bad in cases {
        assert!(validate_plane_owner(&slice, 0, 64, &bad).is_err());
    }
    let mut overflow = slice.clone();
    overflow.offset = u64::MAX - 15;
    assert!(validate_plane_owner(&overflow, 0, 64, &facts(&overflow, 64)).is_err());
}

#[test]
fn shadow_plane_existing_joins_count_to_initialized_footprint_and_clamp() {
    let (mut ring, _) = ring();
    let slice = ring.alloc(350 * 64, 16).unwrap();
    assert!(validate_plane_owner(&slice, 1, 64, &facts(&slice, 64)).is_ok());
    assert!(validate_plane_owner(&slice, 2, 64, &facts(&slice, 64)).is_err());
    assert!(validate_plane_owner(&slice, 350, slice.range, &facts(&slice, slice.range)).is_ok());
    assert!(validate_plane_owner(&slice, 351, slice.range, &facts(&slice, slice.range)).is_err());
}

#[test]
fn shadow_plane_existing_checks_effective_view_and_storage_buffer_usage() {
    let (mut ring, _) = ring();
    let slice = ring.alloc(64, 16).unwrap();
    let good = facts(&slice, 64);
    let mut bad = good.clone();
    bad.view_usage = vk::BufferUsageFlags::empty();
    assert!(validate_plane_owner(&slice, 0, 64, &bad).is_err());
    bad = good.clone();
    bad.buffer_usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    assert!(validate_plane_owner(&slice, 0, 64, &bad).is_err());
    bad = good.clone();
    bad.view_usage |= vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
    assert!(validate_plane_owner(&slice, 0, 64, &bad).is_err());
    let mut sampled_only = good;
    sampled_only.buffer_usage = vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
    let upload = unsafe { QuadUpload::acquire_existing(slice, 0, 64, sampled_only) }.unwrap();
    assert!(upload.resource(&texel()).is_ok());
    assert!(upload.resource(&DescKind::StorageBuffer).is_err());
    assert!(upload.resource(&DescKind::TexelBuffer { storage: true, comp: Comp::Float }).is_err());
    assert!(upload.resource(&DescKind::TexelBuffer { storage: false, comp: Comp::Uint }).is_err());
}

#[test]
fn shadow_plane_existing_binding_retains_external_view_and_ring_bytes() {
    let (mut ring, _) = ring();
    let slice = ring.alloc(64, 16).unwrap();
    let mut view = facts(&slice, 64);
    let owner: Lease = Arc::new(77u64);
    let weak_view = Arc::downgrade(&owner);
    view.lease = owner.clone();
    let weak_page = Arc::downgrade(&slice.lease);
    let upload = unsafe { QuadUpload::acquire_existing(slice, 0, 64, view) }.unwrap();
    drop(owner);
    let binding = upload.binding(ResourcePath::user(2, 0x10), 0, &texel()).unwrap();
    drop(upload);
    ring.end_frame(1);
    ring.retire(1);
    drop(ring);
    assert!(weak_view.upgrade().is_some());
    assert!(weak_page.upgrade().is_some());
    drop(binding);
    assert!(weak_view.upgrade().is_none());
    assert!(weak_page.upgrade().is_none());
}

#[test]
fn shadow_plane_fresh_upload_copies_exact_prefix_without_tail_fill_or_empty_allocation() {
    let (mut ring, allocations) = ring();
    assert!(upload_plane_prefix(&mut ring, &[]).is_err());
    assert_eq!(allocations.load(Ordering::SeqCst), 0);
    let quad = ShadowQuad { planes: [[1.25f32.to_bits(), (-2.5f32).to_bits(), 3.75f32.to_bits(), (-4.0f32).to_bits()]; 4] };
    let source = [quad];
    let uploaded = upload_plane_prefix(&mut ring, &source).unwrap();
    assert_eq!(uploaded.range, 64);
    assert_eq!(unsafe { uploaded.bytes() }, shadow_quads::bytes(&source));
    // This immediately adjacent allocation retains the allocator's nonzero poison.
    // A capacity-sized upload/zeroed tail would have consumed or modified it.
    let after = ring.alloc(64, 16).unwrap();
    assert_eq!(after.offset, uploaded.offset + 64);
    assert_eq!(unsafe { after.bytes() }, &[0xa7; 64]);
    let too_many = vec![quad; 351];
    assert!(upload_plane_prefix(&mut ring, &too_many).is_err());
}
