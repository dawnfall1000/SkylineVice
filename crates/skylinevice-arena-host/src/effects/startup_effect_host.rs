//! Effects-side seams. The CPU effect catalog depends on these traits only; the
//! arena composition supplies the archive reader and the row-180 registries.
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::Result;
use std::sync::Arc;

/// Reads one mounted FXDB member. The arena adapts the title archive reader
/// to this trait; effects never import stream/archive modules.
pub(crate) trait MemberSource {
    /// Return exactly `logical_len` member bytes or the reader's error.
    fn read_member(&self, logical_len: i32) -> Result<Vec<u8>>;
}

/// Services the CPU pass-table and recipe owners need from the composition
/// (mounted readiness lookup, the row-180 effect registry, indirect-lighting
/// selector admission). Implemented once in `startup_row180_effect_hooks`.
pub(crate) trait EffectHost {
    /// CPU readiness for a mounted effect name.
    fn readiness(&self, name: &str) -> Result<Arc<EffectReadiness>>;
    /// CPU readiness through the mounted full FXDB owner only (no init fallback).
    fn full_readiness(&self, name: &str) -> Result<Arc<EffectReadiness>>;
    /// Publish a retained CPU effect object to the row-180 registry.
    fn register_effect(
        &self,
        image: usize,
        address: usize,
        ready: Arc<EffectReadiness>,
        name: &'static str,
    ) -> Result<()>;
}
