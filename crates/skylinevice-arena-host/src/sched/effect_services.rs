//! Scheduler lookups of the mounted effects. Arena retains publication and archive ownership.
use crate::startup_output::{
    startup_effect_producers_slots::Slots,
    startup_row180_intern_alt,
    startup_row180_passtables::{self, Slots as PassSlots},
};
use sv_effects::startup_effect_host::EffectHost;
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

pub(crate) struct SchedEffectHost;

impl EffectHost for SchedEffectHost {
    fn readiness(&self, name: &str) -> Result<Arc<EffectReadiness>> {
        effect_readiness(name)
    }

    fn full_readiness(&self, name: &str) -> Result<Arc<EffectReadiness>> {
        full_effects()?.prepare_effect(name)
    }

    fn register_effect(
        &self,
        image: usize,
        address: usize,
        ready: Arc<EffectReadiness>,
        name: &'static str,
    ) -> Result<()> {
        startup_row180_intern_alt::register_effect(image, address, ready, name)
    }
}

pub(crate) fn retain_effect(
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
) -> Result<usize> {
    retain_effect_slots(image, name, required, &[])
}

/// See `startup_row180_passtables::retain_effect_slots_with`.
pub(crate) fn retain_effect_slots(
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
    slots: PassSlots<'_>,
) -> Result<usize> {
    startup_row180_passtables::retain_effect_slots_with(&SchedEffectHost, image, name, required, slots)
}
