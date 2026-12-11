//! Real-device lookup fixtures, included under texfamily for existing private registry support.
//! No title, window, shader, draw or I/O. Uploaded-content state is synthetic, never sampled.
use super::*;
use crate::entity_assets::{DIAGNOSTIC_LIMIT, Diagnostic, DiagnosticStats, EntityAssetResolver};
use std::sync::atomic::{AtomicUsize, Ordering as O};

static UPLOAD_CALLS: AtomicUsize = AtomicUsize::new(0);
fn unexpected_upload(_: usize, _: &Arc<NativeImage>, _: u32, _: &[Vec<u8>], _: bool) -> Result<()> {
    UPLOAD_CALLS.fetch_add(1, O::SeqCst);
    anyhow::bail!("lookup unexpectedly requested an upload")
}

// Own only this fixture's bank. Unwind-safe cleanup does not clear unrelated fixture registries.
struct FixtureBank(usize);
impl Drop for FixtureBank {
    fn drop(&mut self) {
        let removed = BANKS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
            .and_then(|b| b.remove(&self.0));
        drop(removed);
    }
}
fn native(desc: &Desc) -> Arc<NativeImage> {
    let gpu = crate::test_device::dev();
    Arc::new(
        make_sampled_image_on_device(
            &gpu.instance,
            gpu.physical,
            &gpu.device,
            desc,
            vk::Format::R8G8B8A8_UNORM,
            vk::ComponentMapping::default(),
        )
        .unwrap()
        .expect("fixture sampled image"),
    )
}
fn same(a: &StreamedBinding, b: &StreamedBinding) {
    assert!(Arc::ptr_eq(&a.image, &b.image));
    assert_eq!(a.view, b.view);
    assert_eq!(a.format, b.format);
    assert_eq!(a.placeholder, b.placeholder);
    assert_eq!(a.placeholder_reason, b.placeholder_reason);
    assert_eq!(a.range.aspect_mask, b.range.aspect_mask);
    assert_eq!(a.range.base_mip_level, b.range.base_mip_level);
    assert_eq!(a.range.level_count, b.range.level_count);
    assert_eq!(a.range.base_array_layer, b.range.base_array_layer);
    assert_eq!(a.range.layer_count, b.range.layer_count);
}
fn quiet(_: Diagnostic<'_>) {
    panic!("real/optional binding emitted diagnostic");
}

#[test]
fn entity_assets_texture_shared_owners_residency_pressure_and_cleanup() {
    // The uploader registry is a OnceLock: isolate its witness from every other
    // test, including future unfiltered fixture runs. The child runs only this test.
    const CHILD: &str = "SV_ENTITY_ASSET_FIXTURE_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "startup_prim_texfamily::entity_assets_texture_tests::entity_assets_texture_shared_owners_residency_pressure_and_cleanup",
                "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .expect("isolated entity asset fixture process");
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        print!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(
            output.status.success(),
            "isolated fixture failed: {}",
            output.status
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("test result: ok. 1 passed;"),
            "exact child filter must execute one test, not silently select zero"
        );
        return;
    }
    let _serial = crate::test_device::serial();
    let gpu = crate::test_device::dev();
    let before_messages = crate::test_device::MESSAGES.load(O::SeqCst);
    register_streamed_upload(unexpected_upload);
    assert!(
        std::ptr::fn_addr_eq(
            streamed_upload().unwrap(),
            unexpected_upload as StreamedUpload
        ),
        "upload witness must actually be installed"
    );
    const IMAGE: usize = 0x5de1_296e;
    let bank = FixtureBank(IMAGE);
    let mut resolver = EntityAssetResolver::new();
    let mut placeholder_owners = Vec::new();

    // Four supported shapes: upstream creates these before consumer lookup, not at bind time.
    for (i, shape) in [
        PlaceholderShape::D2,
        PlaceholderShape::D2Array,
        PlaceholderShape::Cube,
        PlaceholderShape::D3,
    ]
    .into_iter()
    .enumerate()
    {
        let desc = shape.desc();
        let image = native(&desc);
        let range = ViewRange {
            view_type: shape.view_type(),
            first_mip: 0,
            mips: 1,
            first_layer: 0,
            layers: image.layers,
        };
        let view = make_view(&image, range, Role::Sampled, None)
            .unwrap()
            .unwrap()
            .0;
        with_bank(IMAGE, |b| {
            b.placeholders.insert(
                shape,
                Placeholder {
                    image: image.clone(),
                    view,
                },
            );
        });
        let backing = 0x10000 + i * 0x100;
        let record = backing + 0x60; // documented embedded sampled record
        // The array placeholder is a ONE-layer array view, but the missing source is multi-layer.
        let source_desc = if shape == PlaceholderShape::D2Array {
            Desc { cnt: 5, ..desc }
        } else {
            desc
        };
        assert_eq!(PlaceholderShape::of(&source_desc), Some(shape));
        streamed_register_view(
            IMAGE,
            backing,
            record,
            &source_desc,
            Some(format!("fixture unsupported {shape:?} layout")),
        );
        let mut events = Vec::new();
        let mut emit = |event: Diagnostic<'_>| match event {
            Diagnostic::Failure {
                asset,
                reason,
                placeholder,
            } => events.push((asset.record, reason.to_owned(), placeholder)),
            Diagnostic::SuppressionStarted => panic!("four shapes cannot saturate"),
        };
        let first = resolver
            .resolve_texture(IMAGE, record, &mut emit)
            .unwrap()
            .unwrap();
        assert!(Arc::ptr_eq(&first.image, &image));
        assert_eq!(first.view, view);
        for _ in 0..1000 {
            let next = resolver
                .resolve_texture(IMAGE, record, &mut emit)
                .unwrap()
                .unwrap();
            same(&first, &next);
        }
        assert_eq!(
            events,
            vec![(
                record,
                format!("fixture unsupported {shape:?} layout"),
                true
            )]
        );
        assert_eq!(
            image.views.lock().unwrap().len(),
            1,
            "no per-resolution view rebuild"
        );
        // Legacy API must return exactly the same resource and reason (its log set is separate).
        same(&first, &streamed_binding(IMAGE, record).unwrap().unwrap());
        resolver.reset();
        resolver.cleanup();
        assert_eq!(resolver.diagnostic_stats(), DiagnosticStats::default());
        let after = resolver
            .resolve_texture(IMAGE, record, &mut |_| {})
            .unwrap()
            .unwrap();
        same(&first, &after);
        assert_eq!(image.views.lock().unwrap().len(), 1);
        placeholder_owners.push((shape, image, view));
    }
    let legacy_before = with_bank(IMAGE, |b| b.placeholder_logged.len());

    // Real resident image: first lookup creates one upstream cached view, then reuses it.
    let desc = Desc {
        w: 16,
        h: 16,
        cnt: 1,
        kind: 1,
        fmt: 0x1c,
        tile: 5,
        samples: 0,
        mips: 3,
        f11: 0,
        f13: 0,
    };
    let image = native(&desc);
    let owner = Arc::new(NativeBacking {
        image: image.clone(),
        desc,
        generation: 7,
        clear: [0.0; 4],
    });
    let backing = 0x20000;
    let record = backing + 0x60;
    let state = StreamedState {
        valid: true,
        dropped_levels: 1,
        uploaded_from: 1,
        uploads: 7,
        view: vk::ImageView::null(),
    };
    streamed_publish(IMAGE, backing, owner.clone(), state);
    streamed_register_view(IMAGE, backing, record, &desc, None);
    let first = resolver
        .resolve_texture(IMAGE, record, &mut quiet)
        .unwrap()
        .unwrap();
    assert!(!first.placeholder);
    assert_eq!(
        (first.range.base_mip_level, first.range.level_count),
        (1, 2)
    );
    assert!(Arc::ptr_eq(&first.image, &image));
    for _ in 0..1000 {
        same(
            &first,
            &resolver
                .resolve_texture(IMAGE, record, &mut quiet)
                .unwrap()
                .unwrap(),
        );
    }
    assert_eq!(image.views.lock().unwrap().len(), 1);
    assert_eq!(streamed_state(IMAGE, backing).unwrap().uploads, 7);
    assert_eq!(resolve_backing(IMAGE, backing).unwrap().generation, 7);

    // Released pages -> existing placeholder, then resident -> real again. No negative cache.
    streamed_update(IMAGE, backing, |s| s.valid = false);
    let mut reasons = Vec::new();
    let mut emit = |event: Diagnostic<'_>| match event {
        Diagnostic::Failure {
            reason,
            placeholder,
            ..
        } => {
            assert!(placeholder);
            reasons.push(reason.to_owned());
        }
        _ => panic!("single failure saturated"),
    };
    assert!(
        resolver
            .resolve_texture(IMAGE, record, &mut emit)
            .unwrap()
            .unwrap()
            .placeholder
    );
    streamed_update(IMAGE, backing, |s| s.valid = true);
    same(
        &first,
        &resolver
            .resolve_texture(IMAGE, record, &mut quiet)
            .unwrap()
            .unwrap(),
    );
    streamed_update(IMAGE, backing, |s| s.valid = false);
    resolver.resolve_texture(IMAGE, record, &mut emit).unwrap();
    assert_eq!(reasons, vec!["no resident uploaded level"]);
    streamed_update(IMAGE, backing, |s| {
        s.valid = true;
        s.dropped_levels = 2;
        s.uploaded_from = 2;
        s.view = vk::ImageView::null();
    });
    let tail = resolver
        .resolve_texture(IMAGE, record, &mut quiet)
        .unwrap()
        .unwrap();
    assert_eq!((tail.range.base_mip_level, tail.range.level_count), (2, 1));
    assert_ne!(tail.view, first.view);
    assert_eq!(image.views.lock().unwrap().len(), 2);
    assert_eq!(streamed_state(IMAGE, backing).unwrap().uploads, 7);

    // Ordinary sampled registry path, and distinct role-mismatch failure, with the same lease.
    let regular = 0x30000;
    let range = ViewRange {
        view_type: vk::ImageViewType::TYPE_2D,
        first_mip: 2,
        mips: 1,
        first_layer: 0,
        layers: 1,
    };
    with_bank(IMAGE, |b| {
        b.records.insert(
            regular,
            Record {
                role: Role::Sampled,
                backing,
                view: tail.view,
                format: image.format,
                image: image.clone(),
                range,
                slot: 0,
                index: 0,
                generation: 7,
                read_generation: 7,
                bindless: false,
            },
        );
    });
    same(
        &tail,
        &resolver
            .resolve_texture(IMAGE, regular, &mut quiet)
            .unwrap()
            .unwrap(),
    );
    with_bank(IMAGE, |b| {
        b.records.get_mut(&regular).unwrap().role = Role::ColorAttachment
    });
    let mut roles = Vec::new();
    for _ in 0..100 {
        assert!(
            resolver
                .resolve_texture(IMAGE, regular, &mut |event| match event {
                    Diagnostic::Failure {
                        reason,
                        placeholder,
                        ..
                    } => {
                        assert!(!placeholder);
                        roles.push(reason.to_owned());
                    }
                    _ => panic!("role failure saturated"),
                })
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(roles, vec!["record is a non-sampled texfamily view"]);

    // Registered but unsupported shapes stay unavailable; the helper invents no resources.
    for (id, desc) in [
        Desc {
            kind: 0,
            ..PlaceholderShape::D2.desc()
        },
        Desc {
            samples: 2,
            ..PlaceholderShape::D2.desc()
        },
        Desc {
            cnt: 12,
            ..PlaceholderShape::Cube.desc()
        },
    ]
    .into_iter()
    .enumerate()
    {
        let backing = 0x35000 + id * 0x100;
        streamed_register_view(
            IMAGE,
            backing,
            backing + 0x60,
            &desc,
            Some("unsupported shape".into()),
        );
        assert!(
            resolver
                .resolve_texture(IMAGE, backing + 0x60, &mut |_| {})
                .unwrap()
                .is_none()
        );
    }

    // Saturation is exercised through PUBLIC resolution, not only direct ledger calls.
    resolver.reset();
    let desc = PlaceholderShape::D2.desc();
    for id in 0..DIAGNOSTIC_LIMIT * 4 {
        let backing = 0x40000 + id * 0x100;
        streamed_register_view(
            IMAGE,
            backing,
            backing + 0x60,
            &desc,
            Some("missing fixture texture".into()),
        );
    }
    let mut failures = 0;
    let mut notices = 0;
    for _frame in 0..20 {
        for id in 0..DIAGNOSTIC_LIMIT * 4 {
            let result = resolver
                .resolve_texture(IMAGE, 0x40060 + id * 0x100, &mut |event| match event {
                    Diagnostic::Failure { placeholder, .. } => {
                        assert!(placeholder);
                        failures += 1;
                    }
                    Diagnostic::SuppressionStarted => notices += 1,
                })
                .unwrap()
                .unwrap();
            assert!(result.placeholder);
        }
    }
    assert_eq!((failures, notices), (DIAGNOSTIC_LIMIT, 1));
    assert_eq!(resolver.diagnostic_stats().remembered, DIAGNOSTIC_LIMIT);
    assert!(resolver.diagnostic_stats().saturated);
    assert_eq!(
        with_bank(IMAGE, |b| b.placeholder_logged.len()),
        legacy_before
    );
    assert_eq!(with_bank(IMAGE, |b| b.placeholders.len()), 4);
    assert_eq!(with_bank(IMAGE, |b| b.backings.len()), 1);
    for (shape, native, view) in &placeholder_owners {
        with_bank(IMAGE, |b| {
            let current = &b.placeholders[shape];
            assert!(Arc::ptr_eq(&current.image, native));
            assert_eq!(current.view, *view);
        });
        assert_eq!(native.views.lock().unwrap().len(), 1);
    }
    assert_eq!(image.views.lock().unwrap().len(), 2);
    assert_eq!(UPLOAD_CALLS.load(O::SeqCst), 0);

    // Reset/cleanup/drop cannot retire registrations or caller leases.
    let weak = Arc::downgrade(&image);
    resolver.cleanup();
    assert_eq!(resolver.diagnostic_stats(), DiagnosticStats::default());
    same(
        &tail,
        &resolver
            .resolve_texture(IMAGE, record, &mut quiet)
            .unwrap()
            .unwrap(),
    );
    drop(resolver);
    assert!(resolve_backing(IMAGE, backing).is_some());
    assert!(weak.upgrade().is_some());
    assert!(
        EntityAssetResolver::new()
            .resolve_texture(IMAGE, 0xdead_beef, &mut |_| {})
            .unwrap()
            .is_none()
    );
    // Simulate the OWNER retiring its bank; caller leases still keep all returned views alive.
    drop(bank);
    assert!(weak.upgrade().is_some());
    drop(owner);
    drop(image);
    drop(first);
    assert!(weak.upgrade().is_some()); // tail owns the final image lease
    drop(tail);
    assert!(
        weak.upgrade().is_none(),
        "helper did not retain a hidden image lease"
    );
    eprintln!(
        "entity asset fixture: validation active={}, new warnings/errors={}",
        gpu.validation,
        crate::test_device::MESSAGES.load(O::SeqCst) - before_messages
    );
    if gpu.validation {
        assert_eq!(
            crate::test_device::MESSAGES.load(O::SeqCst),
            before_messages
        );
    }
}
