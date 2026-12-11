use super::*;
use crate::startup_compute_item as item;
use ash::vk::{self, Handle};
use std::sync::Arc;
use sv_frame::recording_scope::{self as scope, BindOwner, Producer, ScopeRequest};
use sv_prim::bind_tables::{self, Bound, ContextKey};

const IMAGE: usize = 0x4000_0000;
const GRAPHICS: u32 = 0x000F_2397;
const COMPUTE: u32 = 0x000F_35F3;
const MIXED: u32 = 0x002E_C631;
const ID: u16 = (5 << 2) | 2;
const KEY: SlotKey = SlotKey { stage: 0, table: Table::F, slot: 5, dword: 0 };

fn scoped<R>(domain: Domain, work: impl FnOnce() -> R) -> R {
    scope::with_native_recording(ScopeRequest {
        image: IMAGE, frame: None, domain, bind_owner: BindOwner::ActiveFrame,
        producer: Producer::Job { fn_va: 0x000F_22A0, serial: 1 },
    }, work)
}

fn publish(va: u32, bytes: &[u8], offset: u64) -> Result<Option<ContextKey>> {
    unsafe { publish_null(IMAGE, ID, bytes.as_ptr().addr(), bytes.len() as u64, va, |_, data| {
        assert_eq!(data, bytes);
        Ok(BufferSlice { buffer: vk::Buffer::from_raw(1), offset,
            range: (data.len() as u64).div_ceil(16) * 16, lease: Arc::new(data.to_vec()) })
    }) }?;
    let receipt = release::pending_receipts().into_iter().find(|r| r.publisher_return == Some(va)).unwrap();
    assert_eq!(release::continue_after_publication(va, SlotClass::C3, 5, 0), release::CONTINUE);
    Ok(match receipt.owner {
        ReceiptOwner::NoBinding => None,
        ReceiptOwner::Registry { key, .. } => Some(key),
        _ => panic!("unexpected bind owner"),
    })
}

fn descriptor(key: ContextKey) -> BufferSlice {
    use draws::{DescriptorResource, SlotTarget};
    let target = SlotTarget::Descriptor { set: 0, binding: 2, ty: vk::DescriptorType::UNIFORM_BUFFER,
        sampler: vk::Sampler::null(), shader_offset_ok: false };
    // 00920B80 uses this same slot-to-descriptor join for registry-backed items.
    let binds = draws::compute_descriptors_native(IMAGE, key, &[KEY], &[(KEY, target)]).unwrap();
    let DescriptorResource::Buffer(slice) = &binds.writes[0].resource else { panic!("C3 is not a buffer") };
    slice.clone()
}

#[test]
fn live_context_c3_reads_inline_title_cell_without_copying() {
    let data = [42u8; 48];
    let mut storage = vec![0u8; RECORD_BASE + 6 * RECORD_STRIDE];
    let at = RECORD_BASE + usize::from(KEY.slot) * RECORD_STRIDE;
    storage[at + 8..at + 12].copy_from_slice(&3u32.to_le_bytes());
    storage[at + 0x18..at + 0x20].copy_from_slice(&data.as_ptr().addr().to_le_bytes());
    let before = storage.clone();
    let ctx = storage.as_ptr().addr();
    assert!(matches!(resolve_slot(IMAGE, ctx, KEY, ctx + at), Some(SlotView::Cpu { ptr, len: 48 }) if ptr == data.as_ptr().addr()));
    assert!(resolve_slot(IMAGE, ctx, KEY, ctx + at + RECORD_STRIDE).is_none());
    assert!(resolve_slot(IMAGE, 0, KEY, ctx + at).is_none());
    assert_eq!(storage, before);
}

#[test]
fn c3_alternate_draw_and_compute_branches_same_semantic_one_job() {
    item::set_test_active_frame(Some(FrameGeneration::synthetic(1, 1)));
    assert_eq!(site(GRAPHICS), Some(Site::Graphics));
    assert_eq!(site(COMPUTE), Some(Site::Compute));
    assert_eq!(site(MIXED), Some(Site::Mixed));
    scoped(Domain::Unspecified, || {
        let key = scope::with_child(Domain::Compute, Producer::Region(COMPUTE), || publish(COMPUTE, &[2; 16], 0))
            .unwrap().unwrap().unwrap();
        let skipped = ROUTES.iter().find(|(_, kind)| *kind == Site::Skipped).unwrap().0;
        scope::with_child(Domain::Graphics, Producer::Region(GRAPHICS), || {
            for va in [GRAPHICS, COMPUTE, skipped, MIXED] {
                assert_eq!(publish(va, &[1; 16], 64).unwrap(), None, "explicit graphics wins: {va:08X}");
            }
        }).unwrap();
        assert_eq!(descriptor(key).offset, 0, "draw branch did not touch compute bank");
        scope::with_child(Domain::Compute, Producer::Region(COMPUTE), || {
            assert_eq!(publish(GRAPHICS, &[3; 16], 128).unwrap(), Some(key), "explicit compute wins");
            assert_eq!(publish(skipped, &[4; 16], 256).unwrap(), Some(key));
        }).unwrap();
        assert_eq!(descriptor(key).offset, 256);
        assert!(bind_tables::context::with_existing(key, |t| t.gfx.entry(KEY).unwrap().bound.is_null()).unwrap());
    });
}

#[test]
fn c3_mixed_feeds_00920b80_and_earlier_draw_snapshot_keeps_its_slice() {
    item::set_test_active_frame(Some(FrameGeneration::synthetic(1, 10)));
    scoped(Domain::Unspecified, || {
        let key = publish(COMPUTE, &[1; 32], 0).unwrap().unwrap();
        // A draw/dispatch snapshot copies the leased slot, not the mutable table entry.
        let previous = bind_tables::context::with_existing(key, |t| t.compute.as_ref().unwrap().snapshot(&[KEY])).unwrap();
        let first = Arc::downgrade(&descriptor(key).lease);
        assert_eq!(publish(MIXED, &[7; 20], 256).unwrap(), Some(key));
        let second = descriptor(key);
        assert_eq!((second.offset, second.range), (256, 32));
        assert!(!Arc::ptr_eq(&first.upgrade().unwrap(), &second.lease));
        assert_eq!(publish(MIXED, &[], 512).unwrap(), Some(key));
        bind_tables::context::with_existing(key, |t| {
            let d = t.compute.as_ref().unwrap();
            assert!(d.get(SlotClass::C3, 5).unwrap().is_null());
            assert_eq!(d.pending_len(SlotClass::C3, 5), Some(0));
            let r = d.record(5).unwrap();
            assert_eq!((r.vec4, r.flags, r.generation), (1, 0x10, 0));
        }).unwrap();
        let Bound::Transient(old) = &previous.entries[0].1.as_ref().unwrap().bound else { panic!("old snapshot lost C3") };
        assert_eq!(old.slice.buffer_slice().offset, 0);
        assert!(Arc::ptr_eq(&old.slice.buffer_slice().lease, &first.upgrade().unwrap()));
        drop(previous);
        assert!(first.upgrade().is_none());
    });
}

#[test]
fn c3_distinct_recording_generations_with_same_present_epoch_do_not_alias() {
    let a = FrameGeneration::synthetic(1, 10);
    let b = FrameGeneration::synthetic(1, 11);
    assert_eq!(a.epoch(), b.epoch());
    item::set_test_active_frame(Some(a));
    scoped(Domain::Unspecified, || {
        let key = publish(MIXED, &[1; 16], 0).unwrap().unwrap();
        let first = descriptor(key);
        item::set_test_active_frame(Some(b));
        assert!(publish(MIXED, &[2; 16], 128).is_err(), "cannot reuse A's scope on B");
        assert!(Arc::ptr_eq(&first.lease, &descriptor(key).lease), "A's binding was not touched");
        scoped(Domain::Unspecified, || {
            let new_key = publish(MIXED, &[2; 16], 128).unwrap().unwrap();
            assert_ne!(new_key, key);
            assert!(!Arc::ptr_eq(&first.lease, &descriptor(new_key).lease));
        });
    });
}

#[test]
fn c3_refuses_bad_pc_missing_scope_or_site_and_rolls_back_lazy_frame_on_bad_range() {
    let call = |pc| unsafe { skylinevice_publish_transient_constant(IMAGE, 0, ID.into(), 0, 0, pc) };
    let pc = |va| IMAGE + PE_SHIFT + va as usize;
    assert_eq!(call(pc(COMPUTE)), STOP);
    item::set_test_active_frame(Some(FrameGeneration::synthetic(1, 1)));
    scoped(Domain::Unspecified, || {
        assert_eq!(call(IMAGE), STOP);
        assert_eq!(call(pc(RETAIL_TEXT_END)), STOP);
        assert!(site(1).is_none());
        assert_eq!(call(pc(1)), STOP);
        let err = unsafe { publish_null(IMAGE, ID, [23u8; 16].as_ptr().addr(), 16, MIXED, |_, _| {
            Ok(BufferSlice { buffer: vk::Buffer::from_raw(1), offset: 0, range: 8, lease: Arc::new(0) })
        }) }.unwrap_err();
        assert!(err.to_string().contains("invalid recording C3 slice"));
        assert_eq!(current_native_recording().unwrap().frame, None);
        assert!(release::pending_receipts().is_empty());
    });
    scoped(Domain::Graphics, || {
        assert_eq!(call(pc(1)), NATIVE, "in-text unknown site can follow an explicit scope");
        assert_eq!(release::continue_after_publication(1, SlotClass::C3, 5, 0), release::CONTINUE);
    });
    assert_eq!(unsafe { skylinevice_publish_transient_constant(IMAGE, 1, ID.into(), 0, 16, pc(GRAPHICS)) }, STOCK);
}
