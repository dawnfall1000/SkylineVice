//! Streamed texture registry: coherent snapshot lookup, bounded suffix-view reuse and content
//! invalidation. The CPU tests need no device; the GPU tests follow `placeholder_tests`
//! (feature `fixture-support`, `test_device`).
use super::*;

/// Distinct title-image keys so tests never share a registry bank.
fn key(n: usize) -> usize {
    0x5700_0000 + n * 0x1000
}

fn state(valid: bool, dropped: u32, uploaded_from: u32) -> StreamedState {
    StreamedState { valid, dropped_levels: dropped, uploaded_from, uploads: 1, view: vk::ImageView::null() }
}

#[test]
fn invalidate_ignores_backings_without_streamed_state() {
    let (image, backing) = (key(1), 0x1000);
    assert!(!invalidate_streamed_content(image, backing));
    assert!(streamed_state(image, backing).is_none());
}

#[test]
fn invalidate_withdraws_state_but_keeps_the_fallback_registration() {
    let (image, backing, record) = (key(2), 0x2000, 0x2060);
    let desc = PlaceholderShape::D2.desc();
    streamed_register_view(image, backing, record, &desc, None);
    streamed_insert_state(image, backing, state(true, 0, 0));
    assert!(streamed_state(image, backing).is_some());

    assert!(invalidate_streamed_content(image, backing));
    assert!(streamed_state(image, backing).is_none(), "state withdrawn");
    assert!(resolve_backing(image, backing).is_none());
    assert!(!invalidate_streamed_content(image, backing), "second call finds nothing");
    // The record -> backing mapping survives: the lookup still knows the view record (it
    // reaches the placeholder branch, which has no placeholder image here => None, not a panic).
    assert!(with_bank(image, |b| b.streamed_views.contains_key(&record) && b.streamed_view_of.get(&backing) == Some(&record)));
    assert!(streamed_binding_quiet(image, record).unwrap().is_none());
}

#[test]
fn sampled_view_of_an_invalid_or_absent_state_is_none() {
    let (image, backing) = (key(3), 0x3000);
    assert!(streamed_sampled_view(image, backing).unwrap().is_none());
    streamed_insert_state(image, backing, state(false, 0, 0));
    assert!(streamed_sampled_view(image, backing).unwrap().is_none(), "no native backing");
}

#[cfg(feature = "fixture-support")]
mod gpu {
    use super::*;
    use crate::test_device;
    use std::sync::atomic::Ordering as O;

    const MIPS: u8 = 7;

    fn desc() -> Desc {
        Desc { w: 64, h: 64, cnt: 1, kind: 1, fmt: 0x1c, tile: 0, samples: 0, mips: MIPS, f11: 0, f13: 0 }
    }

    fn make_backing(gpu: &test_device::Dev, generation: u64) -> Arc<NativeBacking> {
        let d = desc();
        let img = make_sampled_image_on_device(&gpu.instance, gpu.physical, &gpu.device, &d, vk::Format::R8G8B8A8_UNORM, vk::ComponentMapping::default())
            .unwrap()
            .expect("sampled image");
        Arc::new(NativeBacking { image: Arc::new(img), desc: d, generation, clear: [0.0; 4] })
    }

    fn cached(native: &NativeBacking) -> usize {
        native.image.streamed_sampled_views.lock().unwrap().len()
    }

    #[test]
    fn suffix_views_stay_bounded_across_1000_oscillations() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let before = test_device::MESSAGES.load(O::SeqCst);
        let (image, backing, record) = (key(10), 0xA000, 0xA060);
        let native = make_backing(gpu, 1);
        streamed_register_view(image, backing, record, &desc(), None);
        streamed_publish(image, backing, native.clone(), state(true, 0, 0));
        let mut first = None;
        for i in 0..1000u32 {
            let d = i % 3; // D oscillates 0,1,2: the resident range keeps changing
            assert!(streamed_update(image, backing, |s| {
                s.dropped_levels = d;
                s.view = vk::ImageView::null(); // residency change resets the state's cached view
            }));
            let (view, format, range) = streamed_sampled_view(image, backing).unwrap().expect("view");
            assert_eq!((range.base_mip_level, range.level_count, range.layer_count), (d, u32::from(MIPS) - d, 1));
            assert_eq!(format, vk::Format::R8G8B8A8_UNORM);
            if d == 0 {
                assert_eq!(*first.get_or_insert(view), view, "same suffix reuses the same handle");
            }
        }
        assert!(cached(&native) <= usize::from(MIPS), "cache bounded by mips");
        assert_eq!(cached(&native), 3);
        assert_eq!(native.image.views.lock().unwrap().len(), 3, "views owns exactly the cached handles");
        // A real binding returns the same-generation image / view / range.
        let binding = streamed_binding_quiet(image, record).unwrap().expect("binding");
        assert!(!binding.placeholder && Arc::ptr_eq(&binding.image, &native.image));
        assert_eq!(binding.range.base_mip_level, 0); // last iteration i=999 -> d = 999 % 3 = 0
        assert_eq!(Some(binding.view), first);
        drop(binding);
        drop(native);
        invalidate_streamed_content(image, backing);
        if gpu.validation {
            assert_eq!(test_device::MESSAGES.load(O::SeqCst), before, "validation messages");
        }
    }

    #[test]
    fn concurrent_same_suffix_creates_one_view() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let (image, backing) = (key(11), 0xB000);
        let native = make_backing(gpu, 2);
        streamed_publish(image, backing, native.clone(), state(true, 2, 0));
        let handles: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(move || streamed_sampled_view(image, backing).unwrap().expect("view").0))
            .collect();
        let views: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert!(views.windows(2).all(|w| w[0] == w[1]));
        assert_eq!(cached(&native), 1);
        assert_eq!(native.image.views.lock().unwrap().len(), 1);
        invalidate_streamed_content(image, backing);
    }

    #[test]
    fn old_snapshot_lease_survives_invalidate_and_republish_of_the_same_identity() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let (image, backing, record) = (key(12), 0xC000, 0xC060);
        streamed_register_view(image, backing, record, &desc(), None);
        let old = make_backing(gpu, 3);
        streamed_publish(image, backing, old.clone(), state(true, 0, 0));
        let held = streamed_binding_quiet(image, record).unwrap().expect("old binding");
        assert!(Arc::ptr_eq(&held.image, &old.image));
        let old_view = held.view;

        // Retire, then re-publish the same (image, backing) identity with a fresh native image.
        assert!(invalidate_streamed_content(image, backing));
        let fresh = make_backing(gpu, 4);
        assert!(!Arc::ptr_eq(&fresh.image, &old.image));
        streamed_publish(image, backing, fresh.clone(), state(true, 0, 0));

        // The held lease still names the old generation's image/view and keeps it alive.
        assert!(Arc::ptr_eq(&held.image, &old.image));
        assert_eq!(held.view, old_view);
        assert!(old.image.views.lock().unwrap().contains(&old_view));
        // Fresh lookups see only the new generation: view, range and lease agree.
        let now = streamed_binding_quiet(image, record).unwrap().expect("new binding");
        assert!(Arc::ptr_eq(&now.image, &fresh.image));
        assert!(fresh.image.views.lock().unwrap().contains(&now.view));
        assert!(!old.image.views.lock().unwrap().contains(&now.view));
        invalidate_streamed_content(image, backing);
    }

    #[test]
    fn invalidate_withdraws_ordinary_record_aliases_and_keeps_held_leases() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let (image, backing, record, alias, other) = (key(15), 0xF000, 0xF060, 0xF200, 0xF300);
        let native = make_backing(gpu, 8);
        streamed_register_view(image, backing, record, &desc(), None);
        streamed_publish(image, backing, native.clone(), state(true, 0, 0));
        let range = ViewRange { view_type: vk::ImageViewType::TYPE_2D, first_mip: 0, mips: 1, first_layer: 0, layers: 1 };
        // Synthetic ordinary records (not bindless, no slot registry entry: detach never reads
        // title memory). `other` aliases a different backing and must survive.
        with_bank(image, |b| {
            for (rec, owner) in [(alias, backing), (other, backing + 0x100)] {
                b.records.insert(rec, Record {
                    role: Role::Sampled, backing: owner, view: vk::ImageView::null(), format: native.image.format,
                    image: native.image.clone(), range, slot: 0, index: 0, generation: 0, read_generation: 0, bindless: false,
                });
            }
        });
        assert!(resolve_view_with_format(image, alias).is_some());
        let lease = native.image.clone();
        let weak = Arc::downgrade(&native.image);

        assert!(invalidate_streamed_content(image, backing));
        assert!(resolve_view_with_format(image, alias).is_none(), "ordinary alias withdrawn");
        assert!(resolve_view_with_format(image, other).is_some(), "other backing's alias untouched");
        assert!(resolve_backing(image, backing).is_none());
        // The streamed fallback registration is preserved.
        assert!(with_bank(image, |b| b.streamed_views.contains_key(&record) && b.streamed_view_of.get(&backing) == Some(&record)));
        // Held leases stay alive and valid.
        assert!(Arc::ptr_eq(&lease, &native.image));
        drop(native);
        assert!(weak.upgrade().is_some(), "held lease keeps the image alive");
        with_bank(image, |b| {
            b.records.remove(&other);
        });
        drop(lease);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn snapshot_finalized_after_republish_keeps_the_old_generation_alone() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let before = test_device::MESSAGES.load(O::SeqCst);
        let (image, backing, record) = (key(16), 0x10000, 0x10060);
        streamed_register_view(image, backing, record, &desc(), None);
        let old = make_backing(gpu, 9);
        let old_weak = Arc::downgrade(&old.image);
        streamed_publish(image, backing, old.clone(), state(true, 0, 0));

        // (a) Atomic snapshot of the old generation.
        let (entry, snapshot) = streamed_binding_snapshot(image, record).expect("snapshot");
        assert!(snapshot.as_ref().is_some_and(|(n, _)| Arc::ptr_eq(n, &old)));

        // Invalidate and republish the SAME record with a fresh backing and a different range.
        assert!(invalidate_streamed_content(image, backing));
        let fresh = make_backing(gpu, 10);
        assert!(!Arc::ptr_eq(&fresh.image, &old.image));
        streamed_publish(image, backing, fresh.clone(), state(true, 2, 0));

        // Drop every explicit old reference: only the snapshot keeps the old image alive.
        drop(old);
        assert!(old_weak.upgrade().is_some(), "snapshot alone holds the old backing");

        // (b) Finalize the stale snapshot: the binding is the old generation, self-consistent.
        let held = streamed_binding_finish(image, entry, snapshot, false).unwrap().expect("old binding");
        assert!(!held.placeholder);
        assert_eq!((held.range.base_mip_level, held.range.level_count), (0, u32::from(MIPS)));
        assert!(old_weak.upgrade().is_some_and(|i| Arc::ptr_eq(&i, &held.image)), "binding alone keeps the old image");
        assert!(held.image.views.lock().unwrap().contains(&held.view));
        assert!(!Arc::ptr_eq(&held.image, &fresh.image));

        // A fresh public lookup sees only the new generation.
        let now = streamed_binding_quiet(image, record).unwrap().expect("new binding");
        assert!(Arc::ptr_eq(&now.image, &fresh.image));
        assert_eq!((now.range.base_mip_level, now.range.level_count), (2, u32::from(MIPS) - 2));
        assert_ne!(now.view, held.view);
        drop(now);

        // The old image/view/range expire with the returned binding.
        drop(held);
        assert!(old_weak.upgrade().is_none(), "old image expires on binding drop");
        invalidate_streamed_content(image, backing);
        if gpu.validation {
            assert_eq!(test_device::MESSAGES.load(O::SeqCst), before, "validation messages");
        }
    }

    #[test]
    fn invalid_state_is_not_reused_but_retired_and_recreated() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let (image, backing) = (key(13), 0xD000);
        let native = make_backing(gpu, 5);
        streamed_publish(image, backing, native.clone(), state(false, 0, 0));
        let d = desc();
        let (got, fresh) = streamed_backing_for(image, backing, &d, vk::Format::R8G8B8A8_UNORM, vk::ComponentMapping::default())
            .unwrap()
            .expect("backing");
        assert!(fresh && !Arc::ptr_eq(&got.image, &native.image), "invalid state forces a new image");
        // A valid state with the same description is reused.
        streamed_publish(image, backing, got.clone(), state(true, 0, 0));
        let (again, fresh) = streamed_backing_for(image, backing, &d, vk::Format::R8G8B8A8_UNORM, vk::ComponentMapping::default())
            .unwrap()
            .expect("backing");
        assert!(!fresh && Arc::ptr_eq(&again.image, &got.image));
        invalidate_streamed_content(image, backing);
    }

    #[test]
    fn views_are_destroyed_with_the_last_image_arc() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let before = test_device::MESSAGES.load(O::SeqCst);
        let (image, backing) = (key(14), 0xE000);
        let native = make_backing(gpu, 6);
        streamed_publish(image, backing, native.clone(), state(true, 0, 0));
        for d in [0, 1, 2] {
            streamed_update(image, backing, |s| s.dropped_levels = d);
            let _ = streamed_sampled_view(image, backing).unwrap().expect("view");
        }
        assert_eq!(native.image.views.lock().unwrap().len(), 3);
        invalidate_streamed_content(image, backing); // registry reference dropped here
        assert_eq!(Arc::strong_count(&native.image), 1, "only the test holds the image now");
        drop(native); // Drop for NativeImage destroys every view, then the image
        if gpu.validation {
            assert_eq!(test_device::MESSAGES.load(O::SeqCst), before, "validation messages");
        }
    }

    #[test]
    fn repeated_publication_and_retirement_release_native_allocations() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let before = sv_vkcore::vk_memory::stats(&gpu.device);
        let (image, backing, record) = (key(18), 0x12000, 0x12060);
        let mut previous = None;
        let mut warm_allocations = None;
        for generation in 1..=64 {
            let native = make_backing(gpu, generation);
            let weak = Arc::downgrade(&native.image);
            streamed_register_view(image, backing, record, &desc(), None);
            streamed_publish(image, backing, native.clone(), state(true, 0, 0));
            drop(native);
            let held = streamed_binding_quiet(image, record).unwrap().unwrap();
            let active = streamed_registry_stats(image);
            assert_eq!((active.native_images, active.cached_suffix_views), (1, 1));
            assert!(active.native_bytes > 0);
            assert!(retire_backing(image, backing));
            assert!(streamed_binding_quiet(image, record).unwrap().is_none());
            assert_eq!(streamed_registry_stats(image), StreamedRegistryStats::default());
            assert!(weak.upgrade().is_some(), "held consumer lease survives unpublication");
            if let Some(old) = previous.take() {
                // The old consumer finished; dropping it releases that generation.
                drop(old);
            }
            previous = Some(held);
            let allocation_count = sv_vkcore::vk_memory::stats(&gpu.device).vk_allocations;
            if let Some(warm) = warm_allocations {
                assert!(allocation_count <= warm, "pool allocations must not grow with scene iterations");
            } else {
                warm_allocations = Some(allocation_count);
            }
        }
        drop(previous);
        let after = sv_vkcore::vk_memory::stats(&gpu.device);
        assert_eq!(after.live_suballocations, before.live_suballocations);
        assert_eq!(after.suballocated_bytes, before.suballocated_bytes);
        assert_eq!(after.dedicated, before.dedicated);
        assert_eq!(after.dedicated_bytes, before.dedicated_bytes);
    }

    #[test]
    fn regular_views_keep_accumulating_in_views_only() {
        let _serial = test_device::serial();
        test_device::register();
        let gpu = test_device::dev();
        let native = make_backing(gpu, 7);
        let r = ViewRange { view_type: vk::ImageViewType::TYPE_2D, first_mip: 0, mips: 1, first_layer: 0, layers: 1 };
        let (a, _) = make_view(&native.image, r, Role::Sampled, None).unwrap().expect("view");
        let (b, _) = make_view(&native.image, r, Role::Sampled, None).unwrap().expect("view");
        assert_ne!(a, b, "make_view is not deduplicated");
        assert_eq!(native.image.views.lock().unwrap().len(), 2);
        assert_eq!(cached(&native), 0, "regular views never enter the streamed cache");
    }
}
