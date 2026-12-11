//! Authored CPU-only regressions. Compile with cargo check --lib --tests; do NOT run on workers.
//! Mock handles below are never passed to Vulkan and their leases have no Vulkan destructor.
use super::compute::{BufferFacts, ImageFacts};
use super::frame_contract::{BufferRef, PostTuple, PublicationKey, TargetRef};
use super::producer_state::*;
use ash::vk::{self, Handle};
use std::sync::{Arc, atomic::AtomicBool};

fn key(generation: u64) -> PublicationKey {
    PublicationKey {
        device_epoch: 7,
        owner_instance: 17,
        generation,
    }
}
fn image(id: u64, generation: u64, extent: [u32; 2], format: vk::Format) -> HistoryImage {
    let target = |storage: bool| {
        let usage = if storage {
            vk::ImageUsageFlags::STORAGE
        } else {
            vk::ImageUsageFlags::SAMPLED
        };
        let facts = ImageFacts {
            image: vk::Image::from_raw(id),
            view: vk::ImageView::from_raw(id * 2 + u64::from(storage)),
            image_type: vk::ImageType::TYPE_2D,
            view_type: vk::ImageViewType::TYPE_2D,
            view_format: format,
            extent: vk::Extent3D {
                width: extent[0],
                height: extent[1],
                depth: 1,
            },
            mips: 1,
            layers: 1,
            samples: vk::SampleCountFlags::TYPE_1,
            tiling: vk::ImageTiling::OPTIMAL,
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            view_usage: usage,
            components: vk::ComponentMapping::default(),
            view_range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            allocation_generation: generation,
        };
        TargetRef {
            engine_view_identity: id as usize * 8 + usize::from(storage),
            backing_identity: id as usize,
            publication: key(generation),
            // CPU structural model only: no recorder accepts these mock objects in these tests.
            facts: unsafe { facts.attest() },
            lease: Arc::new(()),
        }
    };
    HistoryImage {
        sampled: target(false),
        storage: target(true),
    }
}
fn bank(generation: u64) -> Arc<TemporalBank> {
    Arc::new(TemporalBank {
        key: TemporalLifecycleKey {
            publication: key(generation),
            view_identity: 3,
            engine_owner: 0x1234,
        },
        published: AtomicBool::new(true),
        sequence_at_publication: 0,
        render_extent: [1280, 720],
        output_extent: [1920, 1080],
        scratch: image(
            1 + generation * 20,
            generation,
            [1280, 720],
            vk::Format::R8G8B8A8_UNORM,
        ),
        render_pair: [
            image(
                2 + generation * 20,
                generation,
                [1280, 720],
                vk::Format::R8_UNORM,
            ),
            image(
                3 + generation * 20,
                generation,
                [1280, 720],
                vk::Format::R8_UNORM,
            ),
        ],
        optional_pair: None,
        output_pair: [
            image(
                4 + generation * 20,
                generation,
                [1920, 1080],
                vk::Format::R16G16B16A16_SFLOAT,
            ),
            image(
                5 + generation * 20,
                generation,
                [1920, 1080],
                vk::Format::R16G16B16A16_SFLOAT,
            ),
        ],
        initialized_owner: Arc::new(()),
    })
}
fn event(serial: u64, bank: &TemporalBank, copy: u8) -> EngineBankEvent {
    EngineBankEvent {
        serial,
        exposure_before: 0xAABBCC00,
        selected_native_owner: Some(bank.key),
        active_engine_owner: bank.key.engine_owner,
        raw_b3d2140: copy,
    }
}
fn buffer(id: u64, generation: u64) -> BufferRef {
    BufferRef {
        engine_root_identity: id as usize,
        publication: key(generation),
        facts: unsafe {
            BufferFacts {
                buffer: vk::Buffer::from_raw(id),
                size: 16,
                usage: vk::BufferUsageFlags::STORAGE_BUFFER,
                allocation_generation: generation,
            }
            .attest()
        },
        offset: 0,
        length: 16,
        stride: 16,
        lease: Arc::new(()),
    }
}
fn exposure(generation: u64) -> Arc<ExposureBank> {
    Arc::new(ExposureBank {
        key: key(generation),
        pair: [
            buffer(100 + generation * 4, generation),
            buffer(101 + generation * 4, generation),
        ],
        published: AtomicBool::new(true),
        override_one: buffer(102 + generation * 4, generation),
        luminance_owner: Arc::new(()),
    })
}

#[test]
fn producer_drop_withdraws_but_escaped_history_lease_survives() {
    let b = bank(1);
    let weak = Arc::downgrade(&b);
    let mut producer = TemporalProducer::default();
    producer.rebuild(Ok(b.clone())).unwrap();
    drop(producer);
    assert!(b.require_published().is_err());
    assert!(weak.upgrade().is_some());
    drop(b);
    assert!(weak.upgrade().is_none());
}
#[test]
fn exposure_drop_withdraws_escaped_bank_without_reusing_it() {
    let b = exposure(1);
    let mut producer = ExposureProducer::default();
    producer.rebuild(false, || Ok(b.clone())).unwrap();
    drop(producer);
    assert!(b.require_published().is_err());
}
#[test]
fn producer_history_advances_only_on_exact_gated_event() {
    let bank = bank(1);
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(bank.clone())).unwrap();
    assert_eq!((p.snapshot().unwrap().1, p.snapshot().unwrap().2), (0, 1));
    let r = p.engine_event(event(1, &bank, 1)).unwrap();
    assert!(!r.rotated);
    assert_eq!((r.write_index, r.read_index), (0, 1));
    let r = p.engine_event(event(2, &bank, 0)).unwrap();
    assert!(r.rotated);
    assert_eq!((r.write_index, r.read_index), (1, 0));
    let r = p.engine_event(event(3, &bank, 0)).unwrap();
    assert_eq!((r.write_index, r.read_index), (0, 1));
}
#[test]
fn exposure_xor_is_independent_and_preserves_high_bytes_on_history_failure() {
    assert_eq!(exposure_index_event(0xAABBCC80), 0xAABBCC81);
    let bank = bank(1);
    let mut p = TemporalProducer::default();
    let before = 0xAABBCC00;
    let after = exposure_index_event(before);
    assert!(p.engine_event(event(1, &bank, 0)).is_err());
    assert_eq!(after, 0xAABBCC01);
}
#[test]
fn native_owner_absence_preserves_other_owner_dispatch_without_rotating() {
    let b = bank(1);
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(b.clone())).unwrap();
    let mut e = event(1, &b, 0);
    e.selected_native_owner = None;
    e.active_engine_owner = 0x4567;
    assert!(!p.engine_event(e).unwrap().rotated);
}
#[test]
fn duplicate_and_wrong_generation_events_cannot_rotate() {
    let b = bank(1);
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(b.clone())).unwrap();
    p.engine_event(event(1, &b, 0)).unwrap();
    assert!(p.engine_event(event(1, &b, 0)).is_err());
    let other = bank(2);
    assert!(p.engine_event(event(2, &other, 0)).is_err());
    assert_eq!((p.snapshot().unwrap().1, p.snapshot().unwrap().2), (1, 0));
}
#[test]
fn normal_tail_updates_sequence_without_rotating_and_copy_path_does_not_increment() {
    let b = bank(1);
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(b.clone())).unwrap();
    assert_eq!(p.normal_tail(b.key, 0, 3).unwrap(), (0, 1));
    assert_eq!(p.normal_tail(b.key, 1, 3).unwrap(), (1, 2));
    assert_eq!((p.snapshot().unwrap().1, p.snapshot().unwrap().2), (0, 1));
    assert!(p.normal_tail(b.key, 1, 3).is_err());
    assert!(p.normal_tail(b.key, 2, 0).is_err());
    let before = p.snapshot().unwrap().3;
    let _copied_previous = b.output_pair[1].sampled.clone();
    assert_eq!(p.snapshot().unwrap().3, before);
}
#[test]
fn resize_reload_and_failure_withdraw_publication_but_keep_escaped_bank() {
    let b = bank(1);
    let weak = Arc::downgrade(&b);
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(b.clone())).unwrap();
    let escaped = p.snapshot().unwrap().0;
    drop(b);
    p.rebuild(Ok(bank(2))).unwrap();
    assert!(weak.upgrade().is_some());
    drop(escaped);
    assert!(weak.upgrade().is_none());
    assert_eq!(p.snapshot().unwrap().3, 0);
    assert!(
        p.rebuild(Err(anyhow::anyhow!("failed native allocation")))
            .is_err()
    );
    assert!(p.snapshot().is_err());
}
#[test]
fn reusing_same_bank_generation_after_rebuild_is_refused_and_withdrawn() {
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(bank(1))).unwrap();
    assert!(p.rebuild(Ok(bank(1))).is_err());
    assert!(p.snapshot().is_err());
}
#[test]
fn missing_or_mismatched_bank_dependencies_refuse() {
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(bank(1))).unwrap();
    p.rebuild(Ok(bank(2))).unwrap();
    assert!(p.rebuild(Ok(bank(1))).is_err());
    assert!(p.snapshot().is_err());
    let mut e = ExposureProducer::default();
    e.rebuild(false, || Ok(exposure(1))).unwrap();
    e.rebuild(false, || Ok(exposure(2))).unwrap();
    assert!(e.rebuild(false, || Ok(exposure(1))).is_err());
    assert!(e.bank.is_none());
    let mut b = Arc::try_unwrap(bank(1)).ok().unwrap();
    b.render_pair[0].storage.publication = key(2);
    assert!(b.validate().is_err());
    let mut b = Arc::try_unwrap(bank(1)).ok().unwrap();
    b.output_pair[1] = b.output_pair[0].clone();
    assert!(b.validate().is_err());
    let mut b = Arc::try_unwrap(bank(1)).ok().unwrap();
    b.render_extent = [1920, 1080];
    assert!(b.validate().is_err());
}
#[test]
fn exposure_preserve_rebuild_and_shutdown_are_distinct() {
    let mut p = ExposureProducer::default();
    let b = exposure(1);
    let weak = Arc::downgrade(&b);
    p.rebuild(false, || Ok(b.clone())).unwrap();
    drop(b);
    p.rebuild(true, || {
        panic!("persistent preserve must not create another exposure bank")
    })
    .unwrap();
    let escaped = p.bank.clone().unwrap();
    p.shutdown();
    assert!(p.bank.is_none());
    assert!(weak.upgrade().is_some());
    drop(escaped);
    assert!(weak.upgrade().is_none());
}
#[test]
fn exposure_rebuild_failure_does_not_resurrect_shutdown_bank() {
    let mut p = ExposureProducer::default();
    p.rebuild(false, || Ok(exposure(1))).unwrap();
    p.shutdown();
    assert!(
        p.rebuild(false, || Err(anyhow::anyhow!(
            "new exposure generation unavailable"
        )))
        .is_err()
    );
    assert!(p.bank.is_none());
    assert!(
        p.rebuild(true, || panic!("preserve cannot recreate after shutdown"))
            .is_err()
    );
}
#[test]
fn independent_exposure_parity_never_uses_scheduler_slot_or_history_write_slot() {
    let mut j = 0u32;
    for _ in 0..5 {
        j = exposure_index_event(j);
    }
    assert_eq!(j, 1);
    let b = exposure(1);
    assert_ne!(
        b.pair[j as usize].facts.fact().buffer,
        b.pair[(j ^ 1) as usize].facts.fact().buffer
    );
}
#[test]
fn native_mode6_selects_recipe15_and_never_recipe17() {
    for value in [0.0, -1.0, f32::NAN] {
        assert_eq!(
            exposure_branch(value, 6, false),
            ExposureBranch::Automatic { recipe: 15 }
        );
    }
    assert_eq!(exposure_branch(1.0, 6, false), ExposureBranch::ExplicitLate);
    assert_eq!(
        exposure_branch(1.0, 6, true),
        ExposureBranch::ExplicitPhase36
    );
    assert_eq!(
        exposure_branch(0.0, 2, false),
        ExposureBranch::Automatic { recipe: 16 }
    );
}
#[test]
fn tuple_publication_initializes_exactly_56_bytes_and_no_eighth_zero_field() {
    let mut bytes = [0xA5; 64];
    PostTuple::default()
        .write_initialized_guest_prefix(&mut bytes)
        .unwrap();
    assert_eq!(&bytes[..56], &[0; 56]);
    assert_eq!(&bytes[56..], &[0xA5; 8]);
    assert!(
        PostTuple::default()
            .write_initialized_guest_prefix(&mut [0; 55])
            .is_err()
    );
}
#[test]
fn sharpen_swaps_transient_triplets_only_and_clears_g() {
    let h = image(2, 1, [1, 1], vk::Format::R8_UNORM);
    let other = image(3, 1, [1, 1], vk::Format::R8_UNORM);
    let mut tuple = PostTuple {
        a: Some(h.sampled.clone()),
        d: Some(other.sampled.clone()),
        g: Some(h.sampled.clone()),
        ..PostTuple::default()
    };
    tuple.swap_triplets();
    assert_eq!(tuple.a.unwrap().backing_identity, 3);
    assert_eq!(tuple.d.unwrap().backing_identity, 2);
    assert!(tuple.g.is_none());
}
fn input(bytes: [u8; 176]) -> anyhow::Result<TemporalInput176> {
    let mut fields = TemporalInput176::FIELD_RANGES.to_vec();
    fields.push((160, 4));
    let origins = fields
        .into_iter()
        .map(|(offset, length)| InputOrigin {
            offset,
            length,
            source_site: 0x03842088,
            generation: key(1),
        })
        .collect();
    TemporalInput176::capture(bytes, origins, vec![])
}
#[test]
fn input176_keeps_raw_lanes_and_requires_every_field_origin() {
    let mut bytes = [0; 176];
    bytes[0x3d] = 0x80;
    bytes[0x5c..0x60].copy_from_slice(&0x7FC01234u32.to_le_bytes());
    let record = input(bytes).unwrap();
    assert_eq!(record.bytes(), &bytes);
    assert!(TemporalInput176::capture(bytes, vec![], vec![]).is_err());
    let mut padding = bytes;
    padding[0xaf] = 1;
    assert!(input(padding).is_err());
}
#[test]
fn effective_history_reset_is_ordered_nan_safe_and_raw_byte_preserving() {
    let mut bytes = [0; 176];
    bytes[0x48..0x4c].copy_from_slice(&2.0f32.to_le_bytes());
    assert_eq!(input(bytes).unwrap().effective_history_reset(1.0, 0.5), 1);
    assert_eq!(
        input(bytes).unwrap().effective_history_reset(f32::NAN, 0.5),
        0
    );
    bytes[0x3d] = 0x80;
    assert_eq!(
        input(bytes).unwrap().effective_history_reset(1.0, 0.5),
        0x80
    );
}

#[test]
fn reset_mutation_keeps_distinct_integer_flag_and_all_unlisted_owner_bytes() {
    let mut bytes = [0; 176];
    bytes[0x48..0x4c].copy_from_slice(&2.0f32.to_le_bytes());
    let mut i = input(bytes).unwrap();
    let mut a = [0xA5; 208];
    let before = a;
    assert_eq!(i.apply_history_reset_to_a(&mut a, 1.0, 0.5), 2.0);
    assert_eq!(i.byte(0x3d), 1);
    assert_eq!(&a[0x64..0x68], &1u32.to_le_bytes());
    assert_eq!(&a[..0x64], &before[..0x64]);
    assert_eq!(&a[0x68..], &before[0x68..]);
}

struct CpuRingMemory;
impl sv_prim::bind_tables::ring::RingMemory for CpuRingMemory {
    fn allocate(&mut self, size: u64) -> anyhow::Result<sv_prim::bind_tables::ring::RingPage> {
        let mut storage = vec![0u8; size as usize].into_boxed_slice();
        let mapped = std::ptr::NonNull::new(storage.as_mut_ptr()).unwrap();
        Ok(sv_prim::bind_tables::ring::RingPage {
            buffer: vk::Buffer::from_raw(1),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: true,
            lease: Arc::new(storage),
        })
    }
}
#[test]
fn distinct_208_a_208_b_and_240_exposure_have_nonoverlapping_leased_bytes() {
    use super::frame_contract::ConstantPublication;
    use sv_prim::bind_tables::ring::{FrameRing, RingLimits};
    let mut ring = FrameRing::new(
        Box::new(CpuRingMemory),
        RingLimits {
            min_storage_buffer_offset_alignment: 16,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 16,
        },
        4096,
    );
    let a = ConstantPublication::upload([0xA1; 208], &mut ring).unwrap();
    let b = ConstantPublication::upload([0xB2; 208], &mut ring).unwrap();
    let c = ConstantPublication::upload([0xC3; 240], &mut ring).unwrap();
    assert!(a.validate().is_ok());
    let mut detached = a.clone();
    detached.bytes[0] ^= 1;
    assert!(detached.validate().is_err());
    let mut mismatched = b.clone();
    mismatched.slice = a.slice.clone();
    assert!(mismatched.validate().is_err());
    assert!(a.slice.offset + a.slice.range <= b.slice.offset);
    assert!(b.slice.offset + b.slice.range <= c.slice.offset);
    ring.end_frame(1);
    ring.retire(1);
    // CPU-only mapped pages; no Vulkan handle is dereferenced or driver invoked.
    unsafe {
        assert_eq!(a.slice.bytes(), &[0xA1; 208]);
        assert_eq!(b.slice.bytes(), &[0xB2; 208]);
        assert_eq!(c.slice.bytes(), &[0xC3; 240]);
    }
}
#[test]
fn withdrawn_bank_still_has_storage_but_cannot_be_recorded_again() {
    let mut p = ExposureProducer::default();
    let b = exposure(1);
    p.rebuild(false, || Ok(b.clone())).unwrap();
    assert!(b.require_published().is_ok());
    p.shutdown();
    assert!(b.require_published().is_err());
}
#[test]
fn a_failed_callback_serial_is_not_a_retryable_rotation() {
    let b = bank(1);
    let mut p = TemporalProducer::default();
    p.rebuild(Ok(b.clone())).unwrap();
    let mut e = event(1, &b, 0);
    e.selected_native_owner = None;
    assert!(p.engine_event(e).is_err());
    assert!(p.engine_event(event(1, &b, 0)).is_err());
    assert_eq!(p.engine_event(event(2, &b, 0)).unwrap().write_index, 1);
}
