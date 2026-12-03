//! Arena publication sidecar for the startup archive stream.
use crate::renderer_context::WorkerContextKey;
use crate::startup_archive_stream::{ArchiveSlot, ArchiveStream};
use crate::startup_bink::{BinkEffect, BinkPassViews};
use crate::startup_default_tail::DefaultTail;
use crate::startup_default_textures::DefaultTexture;
use crate::startup_effect_db::EffectCatalog;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::{EffectSemantics, SemanticId};
use crate::startup_im_resources::ImStartupResources;
use crate::startup_post_default_roots::PostDefaultRoots;
use crate::startup_targets::{AuxiliaryTargets, TitleAttachmentDesc};
use crate::startup_output::{
    default_readers, startup_alpha_resolve, startup_bink_script_effect::BinkScriptEffect,
    startup_full_im_views, startup_txd_im_recipes, startup_type1_im,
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
