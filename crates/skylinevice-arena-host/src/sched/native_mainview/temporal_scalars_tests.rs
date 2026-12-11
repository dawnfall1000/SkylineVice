//! CPU-only regressions, authored/typechecked only by the worker. No Vulkan entry is called.
use super::super::camera::{self, CameraIds, CameraPublisher, SNAPSHOT_BYTES};
use super::*;
use ash::vk::Handle;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use sv_prim::bind_tables::ring::{RingMemory, RingPage};
use sv_prim::bind_tables::{RingLimits, Route};

struct Heap(Box<[u128]>);
struct Memory(Arc<AtomicUsize>);
impl RingMemory for Memory {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        let count = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        let mut heap = Heap(vec![0u128; size.div_ceil(16) as usize].into_boxed_slice());
        let mapped = NonNull::new(heap.0.as_mut_ptr().cast()).unwrap();
        Ok(RingPage {
            buffer: vk::Buffer::from_raw(count as u64),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: true,
            lease: Arc::new(heap),
        })
    }
}
fn ring() -> (FrameRing, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let ring = FrameRing::new(
        Box::new(Memory(count.clone())),
        RingLimits {
            min_storage_buffer_offset_alignment: 16,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 256,
        },
        1024,
    );
    (ring, count)
}
fn camera(mode: u8) -> CameraSnapshot {
    let mut c = CameraSnapshot::from_bytes(&[0; SNAPSHOT_BYTES]).unwrap();
    c.bytes[0x714] = mode;
    c.bytes[0x716] = 1;
    for (offset, value) in [
        (0x6d0, 1.0),
        (0x6d4, 5.0),
        (0x6f0, 2.0),
        (0x6f4, 3.0),
        (0x550, 2.0),
        (0x554, 10.0),
        (0x558, 18.0),
        (0x55c, 4.0),
        (0x708, 0.25),
        (0x6f8, 0.75),
        (0x70c, 0.5),
        (0x6fc, 1.5),
        (0xc0, 1.0),
        (0xc4, 2.0),
        (0xc8, 3.0),
        (0xd0, 4.0),
        (0xd4, 5.0),
        (0xd8, 6.0),
        (0xe0, 7.0),
        (0xe4, 8.0),
        (0xe8, 9.0),
    ] {
        put(&mut c, offset, value);
    }
    c
}
fn put(c: &mut CameraSnapshot, off: usize, v: f32) {
    c.bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn words(c: &CameraSnapshot) -> [u32; 13] {
    let b = row_prefix(c);
    std::array::from_fn(|i| u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap()))
}
fn mount() -> MountedScalars {
    MountedScalars {
        identity: MountIdentity {
            mount_generation: 19,
            readiness_publication: 23,
            device_epoch: 7,
            device: vk::Device::from_raw(101),
        },
        row_id: 44,
        p_id: 52,
        source: MountSource::Test(Arc::new(AtomicBool::new(true))),
    }
}
fn scope() -> RecordingScope {
    // SAFETY: FrameGeneration contains only integer fields. Zero is a valid CPU fixture key,
    // never submitted and never treated as a production FrameCommands publication.
    RecordingScope {
        context: 0x1234,
        view: 0x5678,
        recording: unsafe { std::mem::zeroed() },
        segment: 3,
    }
}
fn activation() -> Activation {
    let s = scope();
    Activation {
        image: 0x9000,
        context: s.context,
        view: s.view,
        camera: 0x2345,
        selector: RowSelector { thread: 2, lane: 1 },
        recording: Some(s.recording),
        requested: true,
        callback_present: true,
    }
}
fn activate(
    publisher: &mut CameraPublisher,
    tables: &mut BindTables,
    ring: &mut FrameRing,
    a: Activation,
    c: &CameraSnapshot,
    publish: bool,
) {
    // SAFETY: CPU fixture drives the exact production packer/publisher before its P receipt.
    let event = unsafe {
        publisher
            .temporal
            .observe_activation(a, c, tables, 52, false)
    }
    .unwrap();
    if publish && c.bytes[0x716] == 1 {
        let (t, p) = camera::transform_and_projection(c);
        let done = publisher
            .publish_tp(
                tables,
                ring,
                CameraIds {
                    t: 40,
                    p: 52,
                    k: 56,
                },
                &t,
                &p,
            )
            .unwrap();
        if done.p {
            unsafe { publisher.temporal.observe_projection(event, c, tables, 52) }.unwrap();
        }
    }
}
fn setup() -> (CameraPublisher, MountedScalars, BindTables, FrameRing) {
    let m = mount();
    let mut publisher = CameraPublisher::default();
    publisher.temporal.begin_scope(m.clone(), scope()).unwrap();
    let mut tables = BindTables::new(true);
    let (mut ring, _) = ring();
    activate(
        &mut publisher,
        &mut tables,
        &mut ring,
        activation(),
        &camera(1),
        true,
    );
    (publisher, m, tables, ring)
}
fn acquire(
    p: &mut CameraPublisher,
    m: &MountedScalars,
    tables: &BindTables,
    ring: &mut FrameRing,
) -> TemporalScalarPair {
    p.temporal
        .acquire(m, scope(), activation().selector, tables, ring)
        .unwrap()
}

#[test]
fn exact_perspective_prefix_all_thirteen_words() {
    let expected = [
        2.0f32, 3.0, -1.25, -1.25, 2.0, 12.0, 19.0, 4.0, 15.0, 26.0, 6.0, 18.0, 33.0,
    ];
    assert_eq!(words(&camera(1)), expected.map(f32::to_bits));
}
#[test]
fn exact_other_mode_prefix_all_thirteen_words() {
    let expected = [
        4.0f32, 7.0, 1.0, 4.0, 4.0, 28.0, 53.0, 8.0, 35.0, 70.0, 12.0, 42.0, 87.0,
    ];
    for mode in [0, 2, 255] {
        assert_eq!(words(&camera(mode)), expected.map(f32::to_bits));
    }
}
#[test]
fn separate_mul_hadd_x_but_fused_y_z() {
    let mut c = camera(1);
    for o in [0x6f0, 0x6f4] {
        put(&mut c, o, 1.0);
    }
    for o in [0x6f8, 0x6fc, 0xe0, 0xe4, 0xe8] {
        put(&mut c, o, 0.0);
    }
    let next = f32::from_bits(0x3f800001);
    put(&mut c, 0x708, -next);
    put(&mut c, 0x70c, next);
    for o in [0xc0, 0xc4, 0xc8, 0xd0, 0xd4, 0xd8] {
        put(&mut c, o, next);
    }
    let w = words(&c);
    assert_eq!(w[6], 0); // two rounded products cancel exactly
    assert_eq!(w[9], 0x28800000); // fused positive residual 2^-46
    assert_eq!(w[12], 0x28800000);
}
#[test]
fn perspective_negations_preserve_signed_zero() {
    let mut c = camera(1);
    put(&mut c, 0x6d0, 0.0);
    assert_eq!(words(&c)[2], (-0.0f32).to_bits());
}
#[test]
fn coherent_capture_includes_both_independent_mode_bytes() {
    assert_eq!(SNAPSHOT_BYTES, 0x718);
    assert!(CameraSnapshot::from_bytes(&[0; 0x6d0]).is_err());
    let c = camera(1);
    assert_eq!(c.bytes[0x714], 1);
    assert_eq!(c.bytes[0x716], 1);
}
#[test]
fn logical_row_sum_is_not_u8_wrapped_or_scheduler_index() {
    assert_eq!(
        RowSelector {
            thread: 255,
            lane: 255
        }
        .row(),
        510
    );
    assert_eq!(RowSelector { thread: 2, lane: 1 }.row(), 3);
}
#[test]
fn private_row_and_full_p_bounds_no_shared_tablea_binding() {
    let (mut p, m, tables, mut ring) = setup();
    let pair = acquire(&mut p, &m, &tables, &mut ring);
    assert_eq!(pair.row_initialized(), 0..52);
    assert_eq!(pair.projection_initialized(), 0..480);
    assert_eq!(pair.camera_row().bytes, 52);
    assert!(pair.camera_row().slice.ring().expect("ring-backed transient").range >= 64);
    assert_eq!(pair.projection().bytes, 480);
    assert_eq!(
        pair.projection().slice.ring().expect("ring-backed transient").offset,
        effective_projection(&tables, 52).unwrap().slice.ring().expect("ring-backed transient").offset
    );
    assert!(matches!(
        tables.gfx.get(SlotClass::C0, 44 >> 2),
        Some(Bound::Null) | None
    ));
    // SAFETY: immutable retained CPU fixture slice.
    assert!(
        unsafe { pair.camera_row().slice.ring().expect("ring-backed transient").bytes() }[52..]
            .iter()
            .all(|&b| b == 0)
    );
    assert_eq!(pair.camera_row().slice.ring().expect("ring-backed transient").offset % 256, 0);
}
#[test]
fn different_rows_and_camera_identities_remain_distinct() {
    let (mut p, m, mut tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    let mut a = activation();
    a.selector.thread = 7;
    a.camera = 0x7777;
    let mut c = camera(0);
    put(&mut c, 0x554, 12.0);
    activate(&mut p, &mut tables, &mut ring, a, &c, false);
    let new = p
        .temporal
        .acquire(&m, scope(), a.selector, &tables, &mut ring)
        .unwrap();
    assert_eq!(old.row_event().activation.camera, 0x2345);
    assert_eq!(new.row_event().activation.camera, 0x7777);
    assert!(!Arc::ptr_eq(old.camera_row(), new.camera_row()));
    assert!(Arc::ptr_eq(old.projection(), new.projection()));
}
#[test]
fn callback_absent_or_no_update_preserves_actual_row_and_independent_p_event() {
    let (mut p, m, mut tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    let mut c = camera(0);
    put(&mut c, 0x280, 9.0); // change actual P
    let mut a = activation();
    a.callback_present = false;
    a.camera = 0x8888;
    activate(&mut p, &mut tables, &mut ring, a, &c, true);
    let new = acquire(&mut p, &m, &tables, &mut ring);
    assert_eq!(old.row_event(), new.row_event());
    assert_ne!(old.projection_event(), new.projection_event());
    assert_eq!(new.row_event().activation.camera, 0x2345);
    assert_eq!(new.projection_event().activation.camera, 0x8888);
    let mut no = a;
    no.requested = false;
    activate(&mut p, &mut tables, &mut ring, no, &c, false);
    assert_eq!(
        new.row_event(),
        acquire(&mut p, &m, &tables, &mut ring).row_event()
    );
}
#[test]
fn alternate_p_mode_keeps_row_update_but_cannot_claim_unowned_effective_p() {
    let (mut p, m, mut tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    let mut c = camera(0);
    c.bytes[0x716] = 0;
    let mut a = activation();
    a.camera = 0x8888;
    activate(&mut p, &mut tables, &mut ring, a, &c, true);
    let rows = p.temporal.rows.lock().unwrap();
    let row = rows.get(&(a.image, a.selector.row())).unwrap();
    assert_ne!(old.row_event(), row.event);
    assert_eq!(row.bytes, row_prefix(&c));
    drop(rows);
    assert!(
        p.temporal
            .acquire(&m, scope(), a.selector, &tables, &mut ring)
            .is_err()
    );
    assert!(Arc::ptr_eq(
        old.projection(),
        &effective_projection(&tables, 52).unwrap()
    ));
    assert!(old.validate(&p.temporal, &m, scope(), &tables).is_err());
}
#[test]
fn missing_callback_never_initializes_zero_row() {
    let m = mount();
    let mut p = CameraPublisher::default();
    p.temporal.begin_scope(m.clone(), scope()).unwrap();
    let mut tables = BindTables::new(false);
    let (mut ring, _) = ring();
    let mut a = activation();
    a.callback_present = false;
    activate(&mut p, &mut tables, &mut ring, a, &camera(1), true);
    assert!(
        p.temporal
            .acquire(&m, scope(), a.selector, &tables, &mut ring)
            .is_err()
    );
}
#[test]
fn failed_p_publication_keeps_row_cpu_update_and_accepted_old_pair_leases() {
    let (mut p, m, tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    let before = unsafe { old.camera_row().slice.ring().expect("ring-backed transient").bytes() }.to_vec();
    let c = camera(0);
    unsafe {
        p.temporal
            .observe_activation(activation(), &c, &tables, 52, false)
    }
    .unwrap();
    // Simulate failed P allocation: invalidate future admission, never old accepted leases.
    p.temporal.projection_failed();
    assert_ne!(
        old.row_event(),
        p.temporal
            .rows
            .lock()
            .unwrap()
            .get(&(activation().image, activation().selector.row()))
            .unwrap()
            .event
    );
    assert!(
        p.temporal
            .acquire(&m, scope(), activation().selector, &tables, &mut ring)
            .is_err()
    );
    assert_eq!(unsafe { old.camera_row().slice.ring().expect("ring-backed transient").bytes() }, before);
}
#[test]
fn publication_requires_effective_bound_p_and_exact_bounds() {
    let (mut p, m, mut tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    tables
        .bind(Route::GraphicsOnly, SlotClass::C3, 52, Bound::Null)
        .unwrap();
    assert!(old.validate(&p.temporal, &m, scope(), &tables).is_err());
    assert!(
        p.temporal
            .acquire(&m, scope(), activation().selector, &tables, &mut ring)
            .is_err()
    );
    let slice = ring.write(&[0; 479], 479).unwrap();
    let c = TransientConst {
        generation: slice.generation,
        slice: sv_prim::bind_tables::table::TransientSlice::Ring(slice),
        bytes: 479,
        vec4: 29,
        view: None,
    };
    assert!(validate_constant(&c, 480, 480).is_err());
}
#[test]
fn overwritten_p_is_not_relabelled_as_an_old_camera() {
    let (mut p, m, mut tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    sv_prim::bind_tables::publish_transient(
        &mut tables,
        Route::GraphicsOnly,
        &mut ring,
        52,
        &[9; 480],
    )
    .unwrap();
    assert!(old.validate(&p.temporal, &m, scope(), &tables).is_err());
    assert!(
        p.temporal
            .acquire(&m, scope(), activation().selector, &tables, &mut ring)
            .is_err()
    );
}
#[test]
fn mount_generation_device_epoch_withdrawal_and_segment_mismatch_refuse() {
    let (mut p, m, tables, mut ring) = setup();
    let pair = acquire(&mut p, &m, &tables, &mut ring);
    for what in 0..3 {
        let mut changed = m.clone();
        match what {
            0 => changed.identity.mount_generation += 1,
            1 => changed.identity.device_epoch += 1,
            _ => changed.identity.readiness_publication += 1,
        }
        assert!(
            pair.validate(&p.temporal, &changed, scope(), &tables)
                .is_err()
        );
    }
    let mut changed = scope();
    changed.segment += 1;
    assert!(pair.validate(&p.temporal, &m, changed, &tables).is_err());
    let MountSource::Test(live) = &m.source else {
        unreachable!()
    };
    live.store(false, Ordering::Release);
    assert!(pair.validate(&p.temporal, &m, scope(), &tables).is_err());
    assert!(
        p.temporal
            .acquire(&m, scope(), activation().selector, &tables, &mut ring)
            .is_err()
    );
}
#[test]
fn owner_withdrawal_keeps_old_bytes_but_forbids_new_dispatches() {
    let (mut p, m, tables, mut ring) = setup();
    let pair = acquire(&mut p, &m, &tables, &mut ring);
    let weak = Arc::downgrade(&pair.camera_row().slice.ring().expect("ring-backed transient").lease);
    p.temporal.withdraw();
    ring.end_frame(1);
    ring.retire(1);
    assert!(weak.upgrade().is_some());
    assert!(pair.validate(&p.temporal, &m, scope(), &tables).is_err());
}
#[test]
fn frame_filter_reset_preserves_pinned_last_binder_source_events() {
    let (mut p, m, tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    p.begin_frame(93);
    let new = acquire(&mut p, &m, &tables, &mut ring);
    assert!(Arc::ptr_eq(old.camera_row(), new.camera_row()));
    assert!(Arc::ptr_eq(old.projection(), new.projection()));
}
#[test]
fn retained_page_is_not_overwritten_after_retirement_or_later_publication() {
    let (mut p, m, mut tables, mut ring) = setup();
    let pair = acquire(&mut p, &m, &tables, &mut ring);
    let old_buffer = pair.camera_row().slice.ring().expect("ring-backed transient").buffer;
    let old_bytes = unsafe { pair.camera_row().slice.ring().expect("ring-backed transient").bytes() }.to_vec();
    ring.end_frame(1);
    ring.retire(1);
    let new = ring.write(&[0xa5; 1024], 1024).unwrap();
    assert_ne!(old_buffer, new.buffer);
    p.temporal.withdraw();
    tables
        .bind(Route::GraphicsOnly, SlotClass::C3, 52, Bound::Null)
        .unwrap();
    ring.end_frame(2);
    ring.retire(2);
    assert_eq!(unsafe { pair.camera_row().slice.ring().expect("ring-backed transient").bytes() }, old_bytes);
    drop(tables); // T also pins the same original page.
    drop(pair);
    let reused = ring.write(&[0x5a; 1024], 1024).unwrap();
    assert_eq!(reused.buffer, old_buffer);
}
#[test]
fn failed_retain_keeps_already_accepted_segment_leases() {
    let (mut p, m, tables, mut ring) = setup();
    let pair = acquire(&mut p, &m, &tables, &mut ring);
    // CPU-only function table; retain never invokes a Vulkan command.
    let device = unsafe { ash::Device::load_with(|_| std::ptr::null(), m.identity.device) };
    let already: Lease = Arc::new(123u32);
    let mut accepted = vec![already.clone()];
    let mut calls = 0;
    let mut retain = |lease: Lease| -> Result<()> {
        calls += 1;
        if calls == 2 {
            anyhow::bail!("injected unaccepted suffix");
        }
        accepted.push(lease);
        Ok(())
    };
    let mut rec = Recording {
        device: &device,
        command: vk::CommandBuffer::null(),
        frame: 0,
        key: Some(scope().recording),
        dynamic_rendering: false,
        retain: &mut retain,
    };
    assert!(
        pair.retain(&p.temporal, &m, scope(), &tables, &mut rec)
            .is_err()
    );
    drop(rec);
    drop(retain);
    assert_eq!(accepted.len(), 2);
    assert!(Arc::ptr_eq(&accepted[0], &already));
    assert!(pair.validate(&p.temporal, &m, scope(), &tables).is_ok());
}

#[test]
fn configure_after_unscoped_publish_forces_real_p_republication_not_relabelling() {
    let m = mount();
    let mut p = CameraPublisher::default();
    let mut tables = BindTables::new(false);
    let (mut ring, _) = ring();
    activate(
        &mut p,
        &mut tables,
        &mut ring,
        activation(),
        &camera(1),
        true,
    );
    let unscoped = effective_projection(&tables, 52).unwrap();
    p.configure_temporal(m.clone()).unwrap();
    activate(
        &mut p,
        &mut tables,
        &mut ring,
        activation(),
        &camera(1),
        true,
    );
    let pair = acquire(&mut p, &m, &tables, &mut ring);
    assert!(!Arc::ptr_eq(&unscoped, pair.projection()));
    assert_eq!(pair.scope(), scope());
}

#[test]
fn cross_context_source_row_is_global_but_uploads_and_p_are_per_owner() {
    let (mut first, m, tables1, mut ring1) = setup();
    let old = acquire(&mut first, &m, &tables1, &mut ring1);
    let mut second = CameraPublisher::default();
    second.temporal.rows = first.temporal.rows.clone(); // production default shares this store
    second.configure_temporal(m.clone()).unwrap();
    let mut tables2 = BindTables::new(false);
    let (mut ring2, _) = ring();
    let mut a = activation();
    a.context += 1;
    a.view += 1;
    a.camera = 0x9999;
    activate(&mut second, &mut tables2, &mut ring2, a, &camera(0), true);
    // First context's actual source row changed by the other context, as original static CPU rows.
    assert!(
        old.validate(&first.temporal, &m, scope(), &tables1)
            .is_err()
    );
    let new = acquire(&mut first, &m, &tables1, &mut ring1);
    assert_eq!(new.row_event().activation.camera, a.camera);
    assert_eq!(new.projection_event(), old.projection_event());
    let scope2 = second
        .temporal
        .recording_scope(scope().recording, 8)
        .unwrap();
    assert_eq!((scope2.context, scope2.view), (a.context, a.view));
    let other = second
        .temporal
        .acquire(&m, scope2, a.selector, &tables2, &mut ring2)
        .unwrap();
    assert_eq!(other.row_event(), new.row_event());
    assert!(!Arc::ptr_eq(other.camera_row(), new.camera_row()));
    assert!(!Arc::ptr_eq(other.projection(), new.projection()));
}

#[test]
fn consumer_stamp_is_native_activation_not_parent_guessed_context() {
    let (mut p, m, mut tables, mut ring) = setup();
    let mut a = activation();
    a.context += 9;
    a.view += 5;
    a.callback_present = false;
    activate(&mut p, &mut tables, &mut ring, a, &camera(1), true);
    let selected = p.temporal.recording_scope(scope().recording, 17).unwrap();
    assert_eq!(
        (selected.context, selected.view, selected.segment),
        (a.context, a.view, 17)
    );
    assert!(
        p.temporal
            .acquire(&m, selected, a.selector, &tables, &mut ring)
            .is_ok()
    );
    assert!(
        p.temporal
            .acquire(&m, scope(), a.selector, &tables, &mut ring)
            .is_err()
    );
}

#[test]
fn fifty_one_initialized_bytes_cannot_authorize_the_fifty_two_byte_read() {
    let (mut ring, _) = ring();
    let slice = ring.write(&[0; 51], 64).unwrap();
    let c = TransientConst {
        generation: slice.generation,
        slice: sv_prim::bind_tables::table::TransientSlice::Ring(slice),
        bytes: 51,
        vec4: 4,
        view: None,
    };
    assert!(validate_constant(&c, ROW_BYTES, ROW_DESCRIPTOR_BYTES).is_err());
}

#[test]
fn same_regular_camera_after_alternate_mode_gets_new_owned_p_receipt() {
    let (mut p, m, mut tables, mut ring) = setup();
    let old = acquire(&mut p, &m, &tables, &mut ring);
    let mut alternate = camera(0);
    alternate.bytes[0x716] = 0;
    activate(
        &mut p,
        &mut tables,
        &mut ring,
        activation(),
        &alternate,
        true,
    );
    assert!(
        p.temporal
            .acquire(&m, scope(), activation().selector, &tables, &mut ring)
            .is_err()
    );
    activate(
        &mut p,
        &mut tables,
        &mut ring,
        activation(),
        &camera(1),
        true,
    );
    let restored = acquire(&mut p, &m, &tables, &mut ring);
    assert!(!Arc::ptr_eq(old.projection(), restored.projection()));
    assert_ne!(old.projection_event(), restored.projection_event());
    assert_eq!(unsafe { old.projection().slice.ring().expect("ring-backed transient").bytes() }, unsafe {
        restored.projection().slice.ring().expect("ring-backed transient").bytes()
    });
}
