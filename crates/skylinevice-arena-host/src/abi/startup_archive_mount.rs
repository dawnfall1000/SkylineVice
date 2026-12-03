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
pub(crate) use crate::startup_im_archive::{
    IM_POST_PRESENT_SEMANTICS, IM_POST_PRESENT_TECHNIQUES, ImPostPresentBindings, StartupIm,
};

pub(crate) type ArchiveStartup = ArchiveStream<ArchiveComposition>;
pub(crate) static ARCHIVE_STARTUP: ArchiveSlot<ArchiveComposition> = Mutex::new(None);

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DefaultViewId {
    pub(crate) renderer: WorkerContextKey,
    pub(crate) slot: usize,
}

pub(crate) struct StartupDefaultTail {
    pub(crate) reader_state: default_readers::DefaultReaderState,
    pub(crate) prepared: DefaultTail<DefaultViewId>,
    pub(crate) vertex_slots: [(u32, usize); 5],
    pub(crate) color_slot: usize,
    pub(crate) early_im_published: bool,
}

pub(crate) struct StartupEffects {
    pub(crate) renderer: WorkerContextKey,
    pub(crate) semantics: EffectSemantics,
    pub(crate) readiness: Arc<EffectReadiness>,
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
