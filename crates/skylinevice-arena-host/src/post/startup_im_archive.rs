//! Immediate-effect (`im`) state that the startup archive composition retains for
//! the post producers. Relocated from the arena archive mount: these are post
//! types; the arena composition only stores them.
use sv_effects::startup_effect_semantics::SemanticId;
use crate::startup_im_resources::ImStartupResources;
use crate::startup_output::{startup_full_im_views, startup_txd_im_recipes, startup_type1_im};
use std::sync::Arc;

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
