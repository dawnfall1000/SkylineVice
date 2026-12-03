//! Services post consumes from the composition root.
//!
//! Post must not import the arena, so the few arena-owned lookups it needs are
//! registered once by the arena (`register_prim_root_resolvers`, before any
//! post producer can run) and called here with no post or frame lock held by
//! this module. The arena side keeps the original lock order and error
//! behaviour; each service is a thin forwarder of the previous direct call.

use crate::startup_output::startup_deferred_gbuffer_fill::DeclarationSlot;
use crate::startup_im_archive::StartupIm;
use crate::startup_output::startup_alpha_resolve::AlphaResolveOwner;
use anyhow::{Context, Result};
use ash::{Device, Instance, vk};
use sv_effects::startup_default_tail::DefaultTail;
use sv_frame::startup_archive_facts::{DefaultViewId, StartupEffects};
use crate::startup_footage::FootageOwner;
use std::any::{Any, TypeId};
use std::sync::{Arc, OnceLock};
use sv_effects::startup_effect_params::SemanticSource;
use sv_effects::startup_effect_readiness::EffectReadiness;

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
    /// The concrete producer slot bag, for upper owners (sched) that name it.
    fn as_any(&self) -> &dyn Any;
}

/// The mounted full FXDB catalog as post sees it (slots behind `PostSlots`).
pub(crate) type FullEffectCatalog =
    sv_effects::startup_full_effects::FullEffectCatalog<dyn PostSlots>;

/// Renderer-pool access closures: the pool lock is held by the arena for the
/// call, exactly as the previous direct `with_startup_deferred_lighting*` did.
pub(crate) type DeferredLightingWork<'a> = dyn FnMut(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_deferred_lighting_targets::ChildTargets,
    ) -> Result<()>
    + 'a;
pub(crate) type DeferredLightingBuffersWork<'a> = dyn FnMut(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_deferred_lighting_buffers::Banks,
    ) -> Result<()>
    + 'a;

/// Default-tail facts post reads (the prim-side reader state stays arena-owned).
pub(crate) struct PostDefaultTail<'a> {
    pub(crate) prepared: &'a DefaultTail<DefaultViewId>,
    pub(crate) vertex_slots: &'a [(u32, usize); 5],
    pub(crate) color_slot: usize,
    pub(crate) early_im_published: bool,
}

/// Disjoint borrows of the archive composition fields post reads or owns,
/// valid while the arena holds the archive owner lock. Field names mirror
/// `ArchiveComposition` so the post sites read as before.
pub(crate) struct PostComposition<'a> {
    pub(crate) effects: Option<&'a StartupEffects>,
    pub(crate) full_effects: Option<Arc<FullEffectCatalog>>,
    pub(crate) im: Option<&'a mut StartupIm>,
    pub(crate) default_tail: Option<PostDefaultTail<'a>>,
    pub(crate) footage: &'a mut Option<FootageOwner>,
    pub(crate) alpha_resolve: &'a mut Option<Arc<AlphaResolveOwner>>,
}

pub(crate) struct PostArchive<'a> {
    pub(crate) composition: PostComposition<'a>,
}

/// Runs `work` with the archive owner locked (as the sites did before);
/// `None` = no archive bank. Only a poisoned lock is an error here.
pub(crate) type ArchiveWork<'a> = dyn FnMut(Option<PostArchive<'_>>) -> Result<()> + 'a;

pub(crate) struct PostServices {
    pub(crate) with_archive: fn(&mut ArchiveWork<'_>) -> Result<()>,
    pub(crate) with_deferred_lighting: fn(&mut DeferredLightingWork<'_>) -> Result<Option<()>>,
    pub(crate) with_deferred_lighting_buffers:
        fn(&mut DeferredLightingBuffersWork<'_>) -> Result<Option<()>>,
    /// Mounted full catalog; errors if the archive owner or catalog is missing.
    pub(crate) full_effects: fn() -> Result<Arc<FullEffectCatalog>>,
    /// Same lookup, but a missing archive bank or unpublished catalog is `None`
    /// (only a poisoned archive lock is an error).
    pub(crate) mounted_full_effects: fn() -> Result<Option<Arc<FullEffectCatalog>>>,
    /// Readiness that may be served from the init FXDB before the full catalog
    /// is mounted (`startup_full_effect_mount::effect_readiness`).
    pub(crate) effect_readiness: fn(&str) -> Result<Arc<EffectReadiness>>,
    /// Semantic registry for parameter layouts: the full catalog when mounted,
    /// else the init FXDB semantics (one archive-lock snapshot).
    pub(crate) semantics: fn() -> Result<SemanticSource<FullEffectCatalog>>,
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

/// `Ok(None)` when the renderer pool is not open (work not run).
pub(crate) fn with_startup_deferred_lighting<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_deferred_lighting_targets::ChildTargets,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut work = Some(work);
    let mut out = None;
    let ran = (services()?.with_deferred_lighting)(&mut |instance, physical, device, targets| {
        let work = work.take().context("deferred-lighting work re-entered")?;
        out = Some(work(instance, physical, device, targets)?);
        Ok(())
    })?;
    Ok(ran.and_then(|()| out))
}

/// `Ok(None)` when the renderer pool is not open (work not run).
pub(crate) fn with_startup_deferred_lighting_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_deferred_lighting_buffers::Banks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut work = Some(work);
    let mut out = None;
    let ran = (services()?.with_deferred_lighting_buffers)(&mut |instance, physical, device, banks| {
        let work = work.take().context("deferred-lighting buffer work re-entered")?;
        out = Some(work(instance, physical, device, banks)?);
        Ok(())
    })?;
    Ok(ran.and_then(|()| out))
}

/// Locks the startup archive owner and lends post its view. Holding the lock
/// for the closure matches the previous inline `ARCHIVE_STARTUP.lock()` sites.
pub(crate) fn with_archive<R>(
    work: impl FnOnce(Option<PostArchive<'_>>) -> Result<R>,
) -> Result<R> {
    let mut work = Some(work);
    let mut out = None;
    (services()?.with_archive)(&mut |archive| {
        let work = work.take().context("archive work re-entered")?;
        out = Some(work(archive)?);
        Ok(())
    })?;
    out.context("archive work did not run")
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

pub(crate) fn effect_readiness(name: &str) -> Result<Arc<EffectReadiness>> {
    (services()?.effect_readiness)(name)
}

pub(crate) fn semantic_source() -> Result<SemanticSource<FullEffectCatalog>> {
    (services()?.semantics)()
}

/// Recovers the producer's concrete view of the same published catalog `Arc`
/// (identity and refcount unchanged) for an owner that names the slot bag.
/// Errors if the published slot bag is not `S`.
pub(crate) fn downcast_full_effects<S: Any + Send + Sync>(
    full: Arc<FullEffectCatalog>,
) -> Result<Arc<sv_effects::startup_full_effects::FullEffectCatalog<S>>> {
    anyhow::ensure!(
        (**full).as_any().type_id() == TypeId::of::<S>(),
        "mounted full FXDB slot bag has an unexpected type"
    );
    // SAFETY: the catalog was published as `Arc<FullEffectCatalog<S'>>` and
    // unsized to `dyn PostSlots`; the check above proves `S' == S`, so the data
    // pointer has `FullEffectCatalog<S>`'s layout (as `Arc<dyn Any>::downcast`).
    let raw = Arc::into_raw(full) as *const sv_effects::startup_full_effects::FullEffectCatalog<S>;
    Ok(unsafe { Arc::from_raw(raw) })
}

