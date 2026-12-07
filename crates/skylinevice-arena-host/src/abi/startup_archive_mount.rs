//! Arena publication sidecar for the startup archive stream.
use crate::startup_archive_stream::{ArchiveSlot, ArchiveStream};
use crate::startup_bink::{BinkEffect, BinkPassViews};
use crate::startup_default_tail::DefaultTail;
use crate::startup_default_textures::DefaultTexture;
use crate::startup_effect_db::EffectCatalog;
use sv_effects::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_post_default_roots::PostDefaultRoots;
use crate::startup_targets::{AuxiliaryTargets, TitleAttachmentDesc};
use crate::startup_output::{
    default_readers, startup_alpha_resolve, startup_bink_script_effect::BinkScriptEffect,
};
use std::sync::{Arc, Mutex};
pub(crate) use sv_frame::startup_archive_facts::{DefaultViewId, StartupEffects};
pub(crate) use crate::startup_im_archive::{
    IM_POST_PRESENT_SEMANTICS, IM_POST_PRESENT_TECHNIQUES, ImPostPresentBindings, StartupIm,
};

pub(crate) type ArchiveStartup = ArchiveStream<ArchiveComposition>;
pub(crate) static ARCHIVE_STARTUP: ArchiveSlot<ArchiveComposition> = Mutex::new(None);

/// Post's narrow view of the archive composition (see `startup_post_services`).
pub(crate) fn post_with_archive(
    work: &mut crate::startup_post_services::ArchiveWork<'_>,
) -> anyhow::Result<()> {
    use crate::startup_post_services::{PostArchive, PostComposition, PostDefaultTail};
    let mut archive = ARCHIVE_STARTUP
        .lock()
        .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
    let Some(archive) = archive.as_mut() else {
        return work(None);
    };
    let c = &mut archive.composition;
    let full_effects = c.full_effects.clone().map(|full| {
        full as Arc<crate::startup_post_services::FullEffectCatalog>
    });
    work(Some(PostArchive {
        composition: PostComposition {
            effects: c.effects.as_ref(),
            full_effects,
            im: c.im.as_mut(),
            default_tail: c.default_tail.as_ref().map(|tail| PostDefaultTail {
                prepared: &tail.prepared,
                vertex_slots: &tail.vertex_slots,
                color_slot: tail.color_slot,
                early_im_published: tail.early_im_published,
            }),
            footage: &mut c.footage,
            alpha_resolve: &mut c.alpha_resolve,
        },
    }))
}

#[derive(Default)]
pub(crate) struct ArchiveComposition {
    pub(crate) catalog: Option<(Arc<EffectCatalog>, bool)>,
    pub(crate) effects: Option<StartupEffects>,
    pub(crate) full_effects: Option<Arc<crate::startup_output::startup_full_effect_mount::FullEffectCatalog>>,
    pub(crate) alpha_resolve: Option<Arc<startup_alpha_resolve::AlphaResolveOwner>>,
    pub(crate) anim_img_filter: Option<AnimImgFilterBindings>,
    pub(crate) bink_effect: Option<BinkEffect>,
    pub(crate) bink_views: Option<BinkPassViews>,
    pub(crate) bink_draws: Option<crate::startup_bink_draw::DrawPasses>,
    pub(crate) bink_script: Option<BinkScriptEffect>,
    pub(crate) footage: Option<crate::startup_footage::FootageOwner>,
    pub(crate) im: Option<StartupIm>,
    pub(crate) auxiliary: Option<AuxiliaryStartup>,
    pub(crate) default_textures: Vec<Arc<DefaultTexture>>,
    pub(crate) default_tail: Option<StartupDefaultTail>,
    pub(crate) post_default_roots: Option<Arc<PostDefaultRoots>>,
}


pub(crate) struct StartupDefaultTail {
    pub(crate) reader_state: default_readers::DefaultReaderState,
    pub(crate) prepared: DefaultTail<DefaultViewId>,
    pub(crate) vertex_slots: [(u32, usize); 5],
    pub(crate) color_slot: usize,
    pub(crate) early_im_published: bool,
}


pub(crate) struct AuxiliaryStartup {
    pub(crate) semantics: [SemanticId; 4],
    pub(crate) sample_mode: Option<u8>,
    pub(crate) color: Option<TitleAttachmentDesc>,
    pub(crate) targets: Option<AuxiliaryTargets>,
}


pub(crate) struct AnimImgFilterBindings {
    pub(crate) output_generation: u64,
    pub(crate) effect_ordinal: usize,
    pub(crate) technique: Option<u8>,
    pub(crate) semantics: [Option<SemanticId>; 7],
}

use anyhow::{Context, Result, ensure};
use crate::startup_default_tail::RecipeRegistration;

pub(crate) fn registered_vertex(destination: u32, words: &[u32]) -> Result<usize> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive lock poisoned")?;
    let archive = archive.as_ref().context("missing archive owner")?;
    let tail = archive
        .composition.default_tail
        .as_ref()
        .context("missing default vertex owner")?;
    let im = archive.composition.im.as_ref().context("missing im vertex owner")?;
    let slot = tail
        .vertex_slots
        .iter()
        .find_map(|&(address, slot)| (address == destination).then_some(slot))
        .context("missing map rectangle vertex declaration")?;
    ensure!(
        im.recipes.get(slot).copied() == Some(words)
            && tail.prepared.registrations().iter().any(|entry| matches!(
                entry,
                RecipeRegistration::Vertex { destination: address, key }
                    if *address == destination && key.words == words
            )),
        "map rectangle declaration changed"
    );
    Ok(slot)
}
pub(crate) fn diagnostic_im() -> Result<(Arc<EffectReadiness>, (usize, usize))> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive lock poisoned")?;
    let archive = archive.as_ref().context("missing archive owner")?;
    let effects = archive.composition.effects.as_ref().context("missing FXDB owner")?;
    let im = archive.composition.im.as_ref().context("missing im owner")?;
    let tail = archive
        .composition.default_tail
        .as_ref()
        .context("missing default tail")?;
    ensure!(tail.early_im_published, "early im is not published");
    let link = &tail.prepared.early_im.techniques[0];
    ensure!(
        tail.prepared.early_im.effect_ordinal == im.ordinal
            && (link.technique, link.pass) == im.techniques[0],
        "early im default technique identity changed"
    );
    Ok((Arc::clone(&effects.readiness), im.techniques[0]))
}

pub(crate) fn fog_vertex(words: &[u32]) -> Result<usize> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive lock poisoned")?;
    let im = archive
        .as_ref()
        .and_then(|owner| owner.composition.im.as_ref())
        .context("missing im vertex owner")?;
    im.recipes
        .iter()
        .position(|&candidate| candidate == words)
        .context("missing fog vertex declaration")
}

pub(crate) fn verify_early_im(readiness: &Arc<EffectReadiness>, ordinal: usize) -> Result<()> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    let archive = archive.as_ref().context("missing archive owner")?;
    let im = archive.composition.im.as_ref().context("missing initial im owner")?;
    let effects = archive
        .composition.effects
        .as_ref()
        .context("missing mounted init owner")?;
    let tail = archive
        .composition.default_tail
        .as_ref()
        .context("missing default-tail owner")?;
    ensure!(
        tail.early_im_published
            && Arc::ptr_eq(readiness, &effects.readiness)
            && im.ordinal == ordinal
            && tail.prepared.early_im.effect_ordinal == ordinal,
        "late im does not match the mounted early owner"
    );
    Ok(())
}
