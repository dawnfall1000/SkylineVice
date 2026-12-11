//! Asset-only preparation over the retail entity interface (renderer-world-interface.md).
//!
//! Inputs are the geometry item's +8/+16 engine roots and sampled material view
//! records, NOT filenames or invented mesh IDs. The upstream registries ARE the
//! resource cache: re-query them on every preparation so retirement, root generation
//! replacement and mip residency changes become visible. No asset is loaded, buffer
//! rebuilt, negatively cached or retained by this helper. Upstream may lazily create
//! its cached sampled view, owned by its native image, on a residency change.

use crate::startup_prim_rawview::{self, RootBacking};
use crate::startup_prim_texfamily::{self, Role, StreamedBinding};
use anyhow::Result;

pub const DIAGNOSTIC_LIMIT: usize = 256;
pub const REASON_BYTE_LIMIT: usize = 192;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssetKind {
    MeshRoot,
    TextureView,
}

/// Stable engine identity within the caller's title lifetime. Reset on a new title
/// or device lifetime; never use an entity-instance ID as the asset key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AssetIdentity {
    pub image: usize,
    pub record: usize,
    pub kind: AssetKind,
}

/// Emit these events through the integration's logger. No event means no log.
/// Reasons borrow the current loader result and are not retained by the helper.
#[derive(Debug)]
pub enum Diagnostic<'a> {
    Failure {
        asset: AssetIdentity,
        reason: &'a str,
        placeholder: bool,
    },
    /// One final notice: all subsequent diagnostics are counted, not emitted,
    /// until explicit reset. Also follows the first oversized-reason Failure.
    SuppressionStarted,
}

/// Default event sink. Pass `&mut log_diagnostic` (or an equivalent logger) to
/// resolution. The helper gates calls; never log every returned placeholder again.
pub fn log_diagnostic(event: Diagnostic<'_>) {
    match event {
        Diagnostic::Failure {
            asset,
            reason,
            placeholder,
        } => {
            let label = if placeholder {
                "PLACEHOLDER"
            } else {
                "ASSET UNAVAILABLE"
            };
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice {label}: {:?} image {:#x} record {:#x}: {reason}",
                asset.kind, asset.image, asset.record
            ));
        }
        Diagnostic::SuppressionStarted => sv_core::startup_guard_log::log_now(
            "SkylineVice ASSET: further diagnostics suppressed until explicit resolver reset",
        ),
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DiagnosticStats {
    pub remembered: usize,
    pub emitted: u64,
    pub suppressed: u64,
    pub saturated: bool,
}

#[derive(Eq, PartialEq)]
struct DiagnosticKey {
    asset: AssetIdentity,
    reason: [u8; REASON_BYTE_LIMIT],
    len: usize,
}

/// One owner per title/render preparation lifetime, not one per entity or frame.
/// Resolution requires exclusive mutable access; the owner decides threading.
/// Owns only a bounded diagnostic ledger. Returned leases belong to the caller.
pub struct EntityAssetResolver {
    seen: Vec<DiagnosticKey>,
    stats: DiagnosticStats,
}

impl Default for EntityAssetResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityAssetResolver {
    pub fn new() -> Self {
        Self {
            seen: Vec::with_capacity(DIAGNOSTIC_LIMIT),
            stats: DiagnosticStats::default(),
        }
    }

    pub fn diagnostic_stats(&self) -> DiagnosticStats {
        self.stats
    }

    /// Clear helper-owned state only. Explicitly starts a new diagnostic epoch;
    /// do not call each frame. Loader registries and all outstanding leases survive.
    pub fn reset(&mut self) {
        self.seen.clear();
        self.stats = DiagnosticStats::default();
    }

    /// Same semantics as reset, additionally releasing the helper's ledger storage.
    /// Safe to use again afterwards. Never retires loader images/buffers/views.
    pub fn cleanup(&mut self) {
        self.reset();
        self.seen.shrink_to_fit();
    }

    /// Geometry item +8/+16 root lookup. None preserves the upstream 'no native
    /// owner' result; there is no upstream placeholder mesh. Errors propagate.
    /// Retain the returned lease through GPU completion just as for resolve_root.
    pub fn resolve_mesh_root(
        &mut self,
        image: usize,
        root: usize,
        emit: &mut impl FnMut(Diagnostic<'_>),
    ) -> Result<Option<RootBacking>> {
        // Zero is the title's absent/optional reference (e.g. unindexed geometry).
        if root == 0 {
            return Ok(None);
        }
        let resolved = startup_prim_rawview::resolve_root(image, root)?;
        if resolved.is_none() {
            self.report(
                AssetIdentity {
                    image,
                    record: root,
                    kind: AssetKind::MeshRoot,
                },
                "mesh root has no native owner (no placeholder mesh)",
                false,
                emit,
            );
        }
        Ok(resolved)
    }

    /// Material sampled view lookup. Uses the SAME cached resident image or
    /// shape-correct checkerboard as streamed_binding. Also accepts regular
    /// texfamily sampled views. None is unsupported/unregistered, NOT a request
    /// to synthesize a texture. No asset upload/static-buffer build occurs here;
    /// the loader may lazily create a cached view after residency changes.
    /// Keep binding.image alive through GPU completion (FrameCommands::retain).
    /// Null records are optional/unbound slots and produce no diagnostic.
    pub fn resolve_texture(
        &mut self,
        image: usize,
        record: usize,
        emit: &mut impl FnMut(Diagnostic<'_>),
    ) -> Result<Option<StreamedBinding>> {
        if record == 0 {
            return Ok(None);
        }
        let mut resolved = startup_prim_texfamily::streamed_binding_quiet(image, record)?;
        let mut unavailable = "sampled view unavailable (no upstream placeholder)";
        if resolved.is_none() {
            if let Some((role, view, format, native, range)) =
                startup_prim_texfamily::resolve_view_with_format(image, record)
            {
                if role != Role::Sampled {
                    unavailable = "record is a non-sampled texfamily view";
                } else {
                    resolved = Some(StreamedBinding {
                        view,
                        format,
                        image: native,
                        range,
                        placeholder: false,
                        placeholder_reason: None,
                    });
                }
            }
        }
        let asset = AssetIdentity {
            image,
            record,
            kind: AssetKind::TextureView,
        };
        match &resolved {
            Some(binding) if binding.placeholder => self.report(
                asset,
                binding
                    .placeholder_reason
                    .as_deref()
                    .unwrap_or("loader placeholder"),
                true,
                emit,
            ),
            None => self.report(asset, unavailable, false, emit),
            Some(_) => {}
        }
        Ok(resolved)
    }

    fn report(
        &mut self,
        asset: AssetIdentity,
        reason: &str,
        placeholder: bool,
        emit: &mut impl FnMut(Diagnostic<'_>),
    ) {
        if self.stats.saturated {
            self.stats.suppressed = self.stats.suppressed.saturating_add(1);
            return;
        }
        // Never truncate, hash or retain unbounded reason strings. An oversized
        // reason ends this diagnostic epoch just like exhausting the ledger.
        if reason.len() <= REASON_BYTE_LIMIT {
            let mut key = DiagnosticKey {
                asset,
                reason: [0; REASON_BYTE_LIMIT],
                len: reason.len(),
            };
            key.reason[..reason.len()].copy_from_slice(reason.as_bytes());
            if self.seen.contains(&key) {
                self.stats.suppressed = self.stats.suppressed.saturating_add(1);
                return;
            }
            if self.seen.len() < DIAGNOSTIC_LIMIT {
                self.seen.push(key);
                self.stats.remembered = self.seen.len();
                self.stats.emitted += 1;
                emit(Diagnostic::Failure {
                    asset,
                    reason,
                    placeholder,
                });
                return;
            }
        }
        // Preserve the first oversized asset's full borrowed explanation, but
        // do not retain/truncate/hash it. Permanently suppress after that event.
        if reason.len() > REASON_BYTE_LIMIT && self.stats.emitted < DIAGNOSTIC_LIMIT as u64 {
            self.stats.emitted += 1;
            emit(Diagnostic::Failure {
                asset,
                reason,
                placeholder,
            });
        } else {
            self.stats.suppressed = self.stats.suppressed.saturating_add(1);
        }
        self.stats.saturated = true;
        emit(Diagnostic::SuppressionStarted);
    }
}

#[cfg(test)]
#[path = "entity_assets_validation_tests.rs"]
mod validation_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(record: usize) -> AssetIdentity {
        AssetIdentity {
            image: 17,
            record,
            kind: AssetKind::TextureView,
        }
    }

    #[test]
    fn entity_assets_optional_null_references_do_not_consume_diagnostics() {
        let mut resolver = EntityAssetResolver::new();
        let mut emit = |_: Diagnostic<'_>| panic!("optional reference logged");
        assert!(
            resolver
                .resolve_mesh_root(17, 0, &mut emit)
                .unwrap()
                .is_none()
        );
        assert!(
            resolver
                .resolve_texture(17, 0, &mut emit)
                .unwrap()
                .is_none()
        );
        assert_eq!(resolver.diagnostic_stats(), DiagnosticStats::default());
    }

    #[test]
    fn entity_assets_deduplicate_by_asset_and_exact_reason() {
        let mut resolver = EntityAssetResolver::new();
        let mut events = 0;
        let mut emit = |_: Diagnostic<'_>| events += 1;
        for _ in 0..1000 {
            resolver.report(identity(1), "layout missing", true, &mut emit);
        }
        resolver.report(identity(1), "pages released", true, &mut emit);
        resolver.report(identity(2), "layout missing", true, &mut emit);
        assert_eq!(events, 3);
        assert_eq!(resolver.diagnostic_stats().remembered, 3);
        assert_eq!(resolver.diagnostic_stats().suppressed, 999);
    }

    #[test]
    fn entity_assets_pressure_never_relogs_evicted_or_untracked_failures() {
        let mut resolver = EntityAssetResolver::new();
        let mut failures = 0;
        let mut notices = 0;
        let mut emit = |event: Diagnostic<'_>| match event {
            Diagnostic::Failure { .. } => failures += 1,
            Diagnostic::SuppressionStarted => notices += 1,
        };
        for _frame in 0..20 {
            for id in 0..DIAGNOSTIC_LIMIT * 4 {
                resolver.report(identity(id), "missing", true, &mut emit);
            }
        }
        assert_eq!(failures, DIAGNOSTIC_LIMIT);
        assert_eq!(notices, 1);
        assert_eq!(resolver.seen.len(), DIAGNOSTIC_LIMIT);
        assert!(resolver.diagnostic_stats().saturated);
        resolver.cleanup();
        assert_eq!(resolver.diagnostic_stats(), DiagnosticStats::default());
        assert_eq!(resolver.seen.capacity(), 0);
        resolver.report(identity(1), "missing", true, &mut |_| {});
        assert_eq!(resolver.diagnostic_stats().remembered, 1);
    }

    #[test]
    fn entity_assets_reuse_owner_lease_and_follow_generation() {
        use ash::vk;
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::sync::{Arc, OnceLock};
        static OWNER: OnceLock<Arc<dyn Send + Sync>> = OnceLock::new();
        static GENERATION: AtomicU64 = AtomicU64::new(1);
        const IMAGE: usize = 0x258a_1bad;
        const ROOT: usize = 0x258a_1234;
        fn owner(image: usize, root: usize) -> Option<RootBacking> {
            if (image, root) != (IMAGE, ROOT) {
                return None;
            }
            Some(RootBacking {
                buffer: vk::Buffer::null(),
                base: 64,
                size: 1024,
                generation: GENERATION.load(Ordering::Relaxed),
                lease: OWNER.get_or_init(|| Arc::new(())).clone(),
            })
        }
        startup_prim_rawview::register_root_resolver(owner).unwrap();
        let mut resolver = EntityAssetResolver::new();
        let first = resolver
            .resolve_mesh_root(IMAGE, ROOT, &mut |_| panic!("real root diagnostic"))
            .unwrap()
            .unwrap();
        for _ in 0..100 {
            let next = resolver
                .resolve_mesh_root(IMAGE, ROOT, &mut |_| panic!("real root diagnostic"))
                .unwrap()
                .unwrap();
            assert!(Arc::ptr_eq(&first.lease, &next.lease));
            assert_eq!((next.base, next.size, next.generation), (64, 1024, 1));
        }
        resolver.cleanup();
        assert!(Arc::ptr_eq(&first.lease, OWNER.get().unwrap()));
        GENERATION.store(2, Ordering::Relaxed);
        let replaced = resolver
            .resolve_mesh_root(IMAGE, ROOT, &mut |_| {})
            .unwrap()
            .unwrap();
        assert_eq!(replaced.generation, 2);
        assert!(Arc::ptr_eq(&first.lease, &replaced.lease));
    }

    #[test]
    fn entity_assets_oversized_reason_suppresses_without_retaining_it() {
        let mut resolver = EntityAssetResolver::new();
        let reason = "x".repeat(REASON_BYTE_LIMIT + 1);
        let mut events = 0;
        for _ in 0..100 {
            resolver.report(identity(1), &reason, true, &mut |_| events += 1);
        }
        assert_eq!(events, 2); // full borrowed reason, then final suppression notice
        assert!(resolver.seen.is_empty());
        resolver.reset();
        assert!(!resolver.diagnostic_stats().saturated);
    }
}
