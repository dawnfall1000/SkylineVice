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

/// Maps the effect-layer `ColorRecipe` onto the vkcore color state constructor
/// (pure; lives with post because only post, sched and the arena compose both crates).
pub(crate) fn startup_color_state_from_recipe(
    recipe: sv_effects::startup_default_tail::ColorRecipe,
) -> sv_vkcore::startup_fixed_state_presets::StartupColorState {
    use sv_effects::startup_default_tail::ColorBlend;
    sv_vkcore::startup_fixed_state_presets::StartupColorState::from_destination_alpha_add(
        recipe.target_blend.map(|blend| blend == ColorBlend::DestinationAlphaAdd),
        recipe.target_write_mask,
    )
}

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
    /// Regular-frame half of the transient handoff (touches the worker frame
    /// owner, which is composition state): ring traversal check + cursor adopt.
    pub(crate) complete_transient_handoff: unsafe fn(*const u8) -> Result<()>,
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

/// # Safety
/// `image` is the base of the pinned PE image.
pub(crate) unsafe fn complete_regular_transient_handoff(image: *const u8) -> Result<()> {
    unsafe { (services()?.complete_transient_handoff)(image) }
}

pub(crate) fn mounted_full_effects() -> Result<Option<Arc<FullEffectCatalog>>> {
    (services()?.mounted_full_effects)()
}

