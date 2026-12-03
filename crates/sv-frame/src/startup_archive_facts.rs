//! Plain facts the startup archive composition retains for several owners.
//! They name only frame and effect types, so every upper owner can read them
//! without importing the arena's archive mount.
use crate::renderer_context::WorkerContextKey;
use std::sync::Arc;
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};

/// A native default view published for `renderer`, identified by title slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefaultViewId {
    pub renderer: WorkerContextKey,
    pub slot: usize,
}

/// The init FXDB the title mounted for `renderer`.
pub struct StartupEffects {
    pub renderer: WorkerContextKey,
    pub semantics: EffectSemantics,
    pub readiness: Arc<EffectReadiness>,
}
