//! Read access to the mounted full-effect catalog for effect consumers.
//!
//! The catalog owner (`startup_full_effects`) is still mounted under the
//! `startup_output` module tree until the effects split moves it. This is the
//! only module outside that tree that names the old path; consumers import
//! from here, so moving the owner changes one re-export, not every consumer.
pub(crate) use crate::startup_output::startup_full_effects;
pub(crate) use crate::startup_output::startup_full_effects::{
    FullEffectCatalog, effect_readiness, full_effects,
};
