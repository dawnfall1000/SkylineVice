//! Offscreen owner-contract regression, explicitly run by integration only.
//! Every content point is returned by a real image upload; no test-only point mint.
use super::*;
use sv_vkcore::vk_upload_ring::{AccessScope, ImageTarget, UploadCopy, UploadLimits, UploadQueue};

#[test]
#[ignore = "real queued upload and offscreen Vulkan allocations; integration owner runs explicitly"]
fn world_sampled_read_receipt_coherence_and_generation_reuse() -> Result<()> {
    let _serial = crate::test_device::serial();
    let fixture = crate::test_device::dev();
    ensure!(fixture.validation, "world read regression requires Khronos validation");
    let before = crate::test_device::MESSAGES.load(Ordering::SeqCst);
    let priorities = [1.0];
    let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&priorities)];
    let mut features12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
    let mut features13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
    // SAFETY: independent device, real queue family from the existing fixture.
    let device = unsafe { fixture.instance.create_device(fixture.physical,
        &vk::DeviceCreateInfo::default().queue_create_infos(&queues)
            .push_next(&mut features12).push_next(&mut features13), None) }?;
    let properties = unsafe { fixture.instance.get_physical_device_properties(fixture.physical) };
    sv_vkcore::vk_memory::register_device(&device, &properties.limits, vk::API_VERSION_1_3);
    let result = (|| -> Result<()> {
        let queue = unsafe { device.get_device_queue(0, 0) };
        let mut uploads = unsafe { UploadQueue::new(&fixture.instance, fixture.physical, &device, queue, 0,
            UploadLimits { bytes: 4096, leases: 8, batches: 4, copies_per_batch: 4 }) }?;
        let desc = Desc { w: 128, h: 1, cnt: 1, kind: 0, fmt: 0x36,
            tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
        let make = |generation| -> Result<Arc<NativeBacking>> {
            let image = make_image_on_device(&fixture.instance, fixture.physical, &device, &desc,
                false, None)?.context("native curve image")?;
            Ok(Arc::new(NativeBacking { image: Arc::new(image), desc, generation, clear: [0.0; 4] }))
        };
        let range = ViewRange { view_type: vk::ImageViewType::TYPE_1D,
            first_mip: 0, mips: 1, first_layer: 0, layers: 1 };
        let (root, record) = (0x1000, 0x1060);
        let describe = |backing: &Arc<NativeBacking>| -> Result<Record> {
            let (view, range) = make_view(&backing.image, range, Role::Sampled, None)?.context("sampled curve view")?;
            Ok(Record::new(Role::Sampled, root, view, backing.image.format, backing.image.clone(), range,
                (0, heap::SlotOwner { record, index: 0, id: backing.generation,
                    generation: backing.generation, body: false })))
        };
        let upload = |q: &mut UploadQueue, backing: &Arc<NativeBacking>| -> Result<_> {
            let bytes = vec![0u8; 256];
            let staging = q.arena().reserve(bytes.len(), 4)?.fill(&bytes)?;
            let mut copies = vec![UploadCopy::Image(staging, ImageTarget {
                image: backing.image.image, format: backing.image.format, base_extent: backing.image.extent,
                mip_levels: 1, array_layers: 1, mip: 0, first_layer: 0, layer_count: 1,
                old_layout: vk::ImageLayout::UNDEFINED, new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                before: AccessScope::NONE,
                after: AccessScope { stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                    access: vk::AccessFlags2::SHADER_SAMPLED_READ }, owner: backing.image.clone(),
            })];
            // SAFETY: fresh target and initialized tight bytes; the real queue retains
            // both image and staging through its actual upload completion.
            Ok(unsafe { q.submit(&mut copies) }?)
        };
        let mut bank = Bank::default();
        let old = make(701)?;
        let old_weak = Arc::downgrade(&old.image);
        bank.records.insert(record, describe(&old)?);
        bank.backings.insert(root, old.clone());
        {
            // GPU-produced views can be leased before an initial upload exists.
            let sampled = bank.acquire_sampled_view(record, None)?;
            assert_eq!(sampled.backing_key(), root);
            assert_eq!(sampled.backing_generation(), 701);
            assert!(Arc::ptr_eq(sampled.image(), &old.image));
            assert_eq!(sampled.view(), bank.records[&record].view);
            assert_eq!(sampled.view_generation(), bank.records[&record].read_generation);
            assert_eq!(sampled.view_type(), vk::ImageViewType::TYPE_1D);
            assert_eq!(sampled.format(), vk::Format::R16_SFLOAT);
            assert_eq!(sampled.range().level_count, 1);
            assert_eq!(sampled.range().layer_count, 1);
            assert_eq!(bank.acquire_sampled_view(record, Some(root))?.view(), sampled.view());
            assert!(bank.acquire_sampled_view(record, Some(root + 1)).is_err());
        }
        assert!(bank.acquire_sampled_read(record, root).is_err(), "no receipt is not ready");
        let point = upload(&mut uploads, &old)?;
        assert!(!uploads.is_complete(point), "submit did not sample completion");
        bank.initial_content.insert(root, InitialContent { backing_generation: 700, point });
        assert!(bank.acquire_sampled_read(record, root).is_err(), "stale content receipt");
        bank.initial_content.insert(root, InitialContent { backing_generation: 701, point });
        assert!(bank.acquire_sampled_read(record, root + 1).is_err(), "expected root mismatch");
        let captured = bank.acquire_sampled_read(record, root)?;
        assert_eq!(captured.content().upload_dependency(), point);
        assert!(Arc::ptr_eq(captured.image(), &old.image));
        assert_eq!(captured.view_type(), vk::ImageViewType::TYPE_1D);
        assert_eq!(captured.format(), vk::Format::R16_SFLOAT);
        // A view re-publication over the same backing has its own identity.
        bank.records.insert(record, describe(&old)?);
        let redescribed = bank.acquire_sampled_read(record, root)?;
        assert_ne!(redescribed.view_generation(), captured.view_generation());
        drop(redescribed);
        // Logical retirement, then same-address native generation replacement.
        bank.records.remove(&record);
        bank.backings.remove(&root);
        bank.initial_content.remove(&root);
        assert!(bank.acquire_sampled_read(record, root).is_err());
        let fresh = make(702)?;
        bank.backings.insert(root, fresh.clone());
        bank.records.insert(record, describe(&fresh)?);
        bank.initial_content.insert(root, captured.content());
        assert!(bank.acquire_sampled_read(record, root).is_err(), "old receipt cannot authorize new allocation");
        let fresh_point = upload(&mut uploads, &fresh)?;
        bank.initial_content.insert(root, InitialContent { backing_generation: 702, point: fresh_point });
        let now = bank.acquire_sampled_read(record, root)?;
        assert_ne!(now.backing_generation(), captured.backing_generation());
        assert!(!Arc::ptr_eq(now.image(), captured.image()));
        // Reap actual upload leases before checking that only the captured lease
        // keeps the unpublished old allocation alive.
        unsafe { device.queue_wait_idle(queue) }?;
        uploads.collect()?;
        drop(old);
        assert!(old_weak.upgrade().is_some());
        drop(captured);
        assert!(old_weak.upgrade().is_none());
        drop(now);
        drop(bank);
        drop(fresh);
        drop(uploads);
        Ok(())
    })();
    // All image, staging, view and queue leases were scoped above this teardown.
    let live_allocations = sv_vkcore::vk_memory::retire_device(&device);
    unsafe { device.destroy_device(None) };
    assert_eq!(live_allocations, 0, "native memory allocations survived teardown");
    assert_eq!(crate::test_device::MESSAGES.load(Ordering::SeqCst), before, "validation messages");
    result
}
