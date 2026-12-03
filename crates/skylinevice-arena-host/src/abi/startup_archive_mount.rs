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

pub(crate) struct StartupIm {
    pub(crate) ordinal: usize,
    pub(crate) semantic: SemanticId,
    pub(crate) techniques: [(usize, usize); 2],
    pub(crate) resources: Arc<ImStartupResources>,
    pub(crate) recipes: Vec<&'static [u32]>,
    pub(crate) recipe_slots: [usize; 10],
    pub(crate) post_present: Option<ImPostPresentBindings>,
    pub(crate) full_views: Option<startup_full_im_views::FullImViews>,
    pub(crate) txd_recipes: Option<startup_txd_im_recipes::TxdImRecipes>,
    pub(crate) type1_recipes: Option<Arc<startup_type1_im::Type1Im>>,
}

// ELF 03946310 scans the effect's ordered technique name hashes, then
// publishes byte selectors at 0BF1B110..12E. Keep that identity in Rust.
pub(crate) const IM_POST_PRESENT_TECHNIQUES: [u32; 31] = [
    0xfbbeda07, 0x99c468a3, 0x81a2022e, 0xbe4a2038, 0xaace9d6e, 0x5720674b, 0x42bd5cfb,
    0x14559749, 0xe73f249b, 0x56ce23e7, 0x183abf78, 0xb0a4cb75, 0x94702196, 0x830e4c5e,
    0x4e9de684, 0x93f6a464, 0x839d56b2, 0xa9cc7147, 0x5388e1b6, 0xd453525e, 0x288fdf75,
    0x64d954d5, 0x45cda7bc, 0xd763bac4, 0xcb6f45ef, 0x6248a26d, 0x9bafb8d6, 0x46823a0e,
    0x773a4ce7, 0x2dd3509e, 0x14152601,
];

// Lookup order at 03946366..03946404. The first two results land in
// 0BF1B132 and 0BF1B130 respectively, then the remaining stores ascend.
pub(crate) const IM_POST_PRESENT_SEMANTICS: [(u8, u32); 9] = [
    (0, 0x2124_69a4),
    (3, 0x7e6f_e9b6),
    (0, 0x3595_a682),
    (0, 0xd3d4_689c),
    (0, 0xa564_2ca8),
    (0, 0x0af0_e111),
    (1, 0x64ba_47de),
    (0, 0xe58b_21e9),
    (0, 0x22fa_a236),
];

pub(crate) struct ImPostPresentBindings {
    pub(crate) techniques: [Option<usize>; IM_POST_PRESENT_TECHNIQUES.len()],
    pub(crate) semantics: [Option<SemanticId>; IM_POST_PRESENT_SEMANTICS.len()],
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
