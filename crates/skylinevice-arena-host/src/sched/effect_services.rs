//! Scheduler lookups of the mounted effects. Arena retains publication and archive ownership.
use crate::startup_output::startup_effect_producers_slots::Slots;
use anyhow::{Context, Result};
use std::sync::{Arc, OnceLock};
use sv_effects::{startup_effect_readiness::EffectReadiness, startup_full_effects::FullEffectCatalog as Catalog};

pub(crate) type FullEffectCatalog = Catalog<Slots>;

pub(crate) struct EffectServices {
    pub(crate) full: fn() -> Result<Arc<FullEffectCatalog>>,
    pub(crate) readiness: fn(&str) -> Result<Arc<EffectReadiness>>,
}

static SERVICES: OnceLock<EffectServices> = OnceLock::new();

/// Install fixed composition callbacks before the archive bank can be published.
/// Archive reinitialization uses the same callbacks and never stores a catalog here.
pub(crate) fn register(services: EffectServices) {
    SERVICES.get_or_init(|| services);
}

pub(crate) fn full_effects() -> Result<Arc<FullEffectCatalog>> {
    let read = SERVICES.get().context("missing native archive bank")?.full;
    read()
}

pub(crate) fn effect_readiness(name: &str) -> Result<Arc<EffectReadiness>> {
    let read = SERVICES.get().context("missing native archive bank")?.readiness;
    read(name)
}
