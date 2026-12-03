//! Services post consumes from the composition root.
//!
//! Post must not import the arena, so the few arena-owned lookups it needs are
//! registered once by the arena (`register_prim_root_resolvers`, before any
//! post producer can run) and called here with no post or frame lock held by
//! this module. The arena side keeps the original lock order and error
//! behaviour; each service is a thin forwarder of the previous direct call.

use crate::startup_output::startup_deferred_gbuffer_fill::DeclarationSlot;
use anyhow::{Context, Result};
use std::sync::{Arc, OnceLock};

/// Producer-owned declaration storage that post reads off the published full
/// effect catalog. The arena's slot bag implements it; post never names it.
pub(crate) trait PostSlots: Send + Sync {
    fn deferred_gbuffer_fill(&self) -> &DeclarationSlot;
}

/// The mounted full FXDB catalog as post sees it (slots behind `PostSlots`).
pub(crate) type FullEffectCatalog =
    sv_effects::startup_full_effects::FullEffectCatalog<dyn PostSlots>;

pub(crate) struct PostServices {
    /// Mounted full catalog; errors if the archive owner or catalog is missing.
    pub(crate) full_effects: fn() -> Result<Arc<FullEffectCatalog>>,
    /// Same lookup, but a missing archive bank or unpublished catalog is `None`
    /// (only a poisoned archive lock is an error).
    pub(crate) mounted_full_effects: fn() -> Result<Option<Arc<FullEffectCatalog>>>,
    /// Row-wide scene read-only depth alias format for a publication address.
    pub(crate) scene_read_only_depth_format: fn(usize) -> Result<Option<u8>>,
}

static SERVICES: OnceLock<PostServices> = OnceLock::new();

pub(crate) fn register(services: PostServices) {
    SERVICES.get_or_init(|| services);
}

fn services() -> Result<&'static PostServices> {
    SERVICES.get().context("missing post services registration")
}

pub(crate) fn full_effects() -> Result<Arc<FullEffectCatalog>> {
    (services()?.full_effects)()
}

pub(crate) fn mounted_full_effects() -> Result<Option<Arc<FullEffectCatalog>>> {
    (services()?.mounted_full_effects)()
}

pub(crate) fn scene_read_only_depth_format(publication: usize) -> Result<Option<u8>> {
    (services()?.scene_read_only_depth_format)(publication)
}
