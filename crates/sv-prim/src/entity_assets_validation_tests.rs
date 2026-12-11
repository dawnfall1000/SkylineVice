//! Validator-owned CPU checks; numeric references are registry keys, not live guest objects.
use super::*;

#[test]
fn entity_assets_geometry_item_roots_reuse_both_buffers_and_follow_owner_replacement() {
    use ash::vk;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    static QUERIES: AtomicUsize = AtomicUsize::new(0);
    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    static OWNER: Mutex<Option<(Arc<usize>, Arc<usize>, u64)>> = Mutex::new(None);
    const IMAGE: usize = 0x5de1_2970;
    const VERTEX: usize = 0x1000;
    const INDEX: usize = 0x2000;
    fn lookup(image: usize, root: usize) -> Option<RootBacking> {
        if image != IMAGE || ![VERTEX, INDEX].contains(&root) {
            return None;
        }
        QUERIES.fetch_add(1, Ordering::SeqCst);
        let owner = OWNER.lock().unwrap();
        let (vertex, index, generation) = owner.as_ref()?;
        let (lease, base, size) = if root == VERTEX {
            (vertex.clone(), 64, 4096)
        } else {
            (index.clone(), 8192, 128)
        };
        Some(RootBacking {
            buffer: vk::Buffer::null(),
            base,
            size,
            generation: *generation,
            lease,
        })
    }
    fn publish(generation: u64) {
        BUILDS.fetch_add(2, Ordering::SeqCst);
        *OWNER.lock().unwrap() = Some((Arc::new(1), Arc::new(2), generation));
    }
    startup_prim_rawview::register_root_resolver(lookup).unwrap();
    let mut resolver = EntityAssetResolver::new();
    assert!(
        resolver
            .resolve_mesh_root(IMAGE, VERTEX, &mut |_| {})
            .unwrap()
            .is_none()
    );
    publish(1); // only the upstream owner builds either static backing
    // Same +8 / +0x10 roots used by two entity items, never entity-instance identities.
    let mut geometry_item = [0usize; 3];
    geometry_item[1] = VERTEX;
    geometry_item[2] = INDEX;
    let vertex = resolver
        .resolve_mesh_root(IMAGE, geometry_item[1], &mut |_| {})
        .unwrap()
        .unwrap();
    let index = resolver
        .resolve_mesh_root(IMAGE, geometry_item[2], &mut |_| {})
        .unwrap()
        .unwrap();
    for _frame in 0..1000 {
        let v = resolver
            .resolve_mesh_root(IMAGE, geometry_item[1], &mut |_| {})
            .unwrap()
            .unwrap();
        let i = resolver
            .resolve_mesh_root(IMAGE, geometry_item[2], &mut |_| {})
            .unwrap()
            .unwrap();
        assert!(Arc::ptr_eq(&vertex.lease, &v.lease));
        assert!(Arc::ptr_eq(&index.lease, &i.lease));
        assert_eq!((v.base, v.size, v.generation), (64, 4096, 1));
        assert_eq!((i.base, i.size, i.generation), (8192, 128, 1));
    }
    assert_eq!(QUERIES.load(Ordering::SeqCst), 2003);
    assert_eq!(BUILDS.load(Ordering::SeqCst), 2);
    let old = Arc::downgrade(&vertex.lease);
    resolver.reset();
    resolver.cleanup();
    let still_owned = resolver
        .resolve_mesh_root(IMAGE, VERTEX, &mut |_| {})
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&vertex.lease, &still_owned.lease));
    publish(2);
    let replaced = resolver
        .resolve_mesh_root(IMAGE, VERTEX, &mut |_| {})
        .unwrap()
        .unwrap();
    assert_eq!(replaced.generation, 2);
    assert!(!Arc::ptr_eq(&vertex.lease, &replaced.lease));
    assert!(
        old.upgrade().is_some(),
        "returned lease survives owner replacement"
    );
    drop(still_owned);
    drop(vertex);
    assert!(
        old.upgrade().is_none(),
        "helper has no hidden root cache/lease"
    );
    let replacement_weak = Arc::downgrade(&replaced.lease);
    *OWNER.lock().unwrap() = None;
    assert!(
        resolver
            .resolve_mesh_root(IMAGE, VERTEX, &mut |_| {})
            .unwrap()
            .is_none()
    );
    assert!(
        replacement_weak.upgrade().is_some(),
        "caller lease survives owner retirement"
    );
    drop(replaced);
    assert!(replacement_weak.upgrade().is_none());
    assert_eq!(BUILDS.load(Ordering::SeqCst), 4);
}

#[test]
fn entity_assets_public_missing_paths_deduplicate_and_reset() {
    let mut resolver = EntityAssetResolver::new();
    let mut events = Vec::new();
    let mut emit = |event: Diagnostic<'_>| match event {
        Diagnostic::Failure {
            asset,
            reason,
            placeholder,
        } => events.push((asset, reason.to_owned(), placeholder)),
        Diagnostic::SuppressionStarted => panic!("two missing assets cannot saturate"),
    };
    for _ in 0..1000 {
        assert!(
            resolver
                .resolve_mesh_root(0x5de1_296d, 0x1234, &mut emit)
                .unwrap()
                .is_none()
        );
        assert!(
            resolver
                .resolve_texture(0x5de1_296d, 0x1234, &mut emit)
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0.kind, AssetKind::MeshRoot);
    assert_eq!(events[1].0.kind, AssetKind::TextureView);
    assert!(events.iter().all(|(_, _, placeholder)| !placeholder));
    assert_eq!(resolver.diagnostic_stats().suppressed, 1998);
    resolver.reset();
    assert_eq!(resolver.diagnostic_stats(), DiagnosticStats::default());
    let mut count = 0;
    resolver
        .resolve_texture(0x5de1_296d, 0x1234, &mut |_| count += 1)
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn entity_assets_identity_uses_image_kind_and_exact_utf8_bytes() {
    let mut resolver = EntityAssetResolver::new();
    let a = AssetIdentity {
        image: 1,
        record: 2,
        kind: AssetKind::MeshRoot,
    };
    let mut count = 0;
    let mut emit = |_: Diagnostic<'_>| count += 1;
    // Byte limit, not character count; identical prefixes with distinct tails remain distinct.
    let prefix = "é".repeat(REASON_BYTE_LIMIT / 2 - 1);
    for reason in [format!("{prefix}aa"), format!("{prefix}ab")] {
        resolver.report(a, &reason, false, &mut emit);
        resolver.report(a, &reason, true, &mut emit); // placeholder flag is not an identity field
    }
    resolver.report(AssetIdentity { image: 3, ..a }, "missing", false, &mut emit);
    resolver.report(
        AssetIdentity {
            kind: AssetKind::TextureView,
            ..a
        },
        "missing",
        false,
        &mut emit,
    );
    assert_eq!(count, 4);
    assert_eq!(resolver.diagnostic_stats().remembered, 4);
    assert!(!resolver.diagnostic_stats().saturated);
}

#[test]
fn entity_assets_cleanup_reuse_stays_bounded_and_suppressed_counter_saturates() {
    let mut resolver = EntityAssetResolver::new();
    resolver.cleanup();
    let a = AssetIdentity {
        image: 1,
        record: 1,
        kind: AssetKind::TextureView,
    };
    let mut failures = 0;
    let mut notices = 0;
    for record in 0..DIAGNOSTIC_LIMIT + 10 {
        resolver.report(
            AssetIdentity { record, ..a },
            "missing",
            false,
            &mut |event| match event {
                Diagnostic::Failure { .. } => failures += 1,
                Diagnostic::SuppressionStarted => notices += 1,
            },
        );
    }
    assert_eq!((failures, notices), (DIAGNOSTIC_LIMIT, 1));
    assert!(resolver.seen.capacity() <= DIAGNOSTIC_LIMIT);
    resolver.stats.suppressed = u64::MAX;
    resolver.report(a, "another reason", false, &mut |_| {
        panic!("saturation re-emitted")
    });
    assert_eq!(resolver.diagnostic_stats().suppressed, u64::MAX);
    resolver.cleanup();
    assert_eq!(resolver.seen.capacity(), 0);
    assert_eq!(resolver.diagnostic_stats(), DiagnosticStats::default());
}
