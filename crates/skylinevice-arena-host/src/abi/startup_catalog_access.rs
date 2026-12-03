//! Read access to the mounted full-effect catalog for effect consumers.
//!
//! The catalog owner is `startup_full_effect_mount` (archive composition of the
//! CPU `startup_full_effects` catalog), still mounted under the `startup_output`
//! module tree. Consumers outside that tree import from here, so moving the
//! mount to the crate root changes one re-export, not every consumer.
pub(crate) use crate::startup_output::startup_full_effect_mount::{
    FullEffectCatalog, effect_readiness, full_effects,
};
