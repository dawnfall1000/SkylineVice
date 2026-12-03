//! Declaration storage owned by the row-180/post/BVH producers, hung off the
//! published full-effect catalog (`FullEffectCatalog<Slots>` derefs to this).
//! Real system: producers, not the CPU effect catalog.
use super::{
    startup_bvh_skinning, startup_deferred_gbuffer_fill, startup_row180_binning,
    startup_row180_bvh_callbacks, startup_row180_effects, startup_row180_hair_graph,
    startup_row180_hair_recipes, startup_row180_late_effects, startup_row180_rope,
    startup_row180_vehicle_effects,
};

#[derive(Default)]
pub(crate) struct Slots {
    pub(crate) row180_binning: startup_row180_binning::Declarations,
    pub(crate) row180_rope: startup_row180_rope::Declarations,
    pub(crate) row180_effects: startup_row180_effects::Declarations,
    pub(crate) deferred_gbuffer_fill: startup_deferred_gbuffer_fill::DeclarationSlot,
    pub(crate) row180_late_effects: startup_row180_late_effects::Declarations,
    pub(crate) row180_vehicle_effects: startup_row180_vehicle_effects::Declarations,
    pub(crate) row180_hair_graph: startup_row180_hair_graph::Declarations,
    pub(crate) row180_hair_recipes: startup_row180_hair_recipes::Banks,
    pub(crate) bvh_skinning: startup_bvh_skinning::Declarations,
    pub(crate) row180_bvh_callbacks: startup_row180_bvh_callbacks::Registration,
}
