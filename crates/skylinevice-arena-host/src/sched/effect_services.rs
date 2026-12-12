//! Scheduler lookups of the mounted effects. Arena retains publication and archive ownership.
use crate::startup_output::{
    startup_effect_producers_slots::Slots,
    startup_row180_intern_alt,
    startup_row180_passtables::{self, Slots as PassSlots},
};
use crate::startup_post_services as services;
use anyhow::Result;
use std::sync::Arc;
use sv_effects::startup_effect_host::EffectHost;
pub(crate) use sv_effects::startup_effect_params::{
    ParameterLayout, SharedTable, layout, pass_block,
};
use sv_effects::startup_effect_params::{SemanticSource, build};
use sv_effects::{
    startup_effect_readiness::EffectReadiness, startup_full_effects::FullEffectCatalog as Catalog,
};

pub(crate) type FullEffectCatalog = Catalog<Slots>;

// One registry for the mounted catalog: the composition services in
// `startup_post_services` (registered once at arena load). Sched reads the same
// published `Arc` and recovers its concrete producer-slot view.

pub(crate) fn full_effects() -> Result<Arc<FullEffectCatalog>> {
    services::downcast_full_effects::<Slots>(services::full_effects()?)
}

pub(crate) fn effect_readiness(name: &str) -> Result<Arc<EffectReadiness>> {
    services::effect_readiness(name)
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
        startup_row180_intern_alt::register_effect(image, address, ready.clone(), name)?;
        crate::native_geometry::mesh_route::mesh_prewarm::prepare(image, &ready, name);
        Ok(())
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
    startup_row180_passtables::retain_effect_slots_with(
        &SchedEffectHost,
        image,
        name,
        required,
        slots,
    )
}

fn semantic_source() -> Result<SemanticSource<services::FullEffectCatalog>> {
    services::semantic_source()
}

/// Build the layout for a retained effect. A refusal leaves `effect+0` null (the previous
/// behaviour) and is reported; it never blocks the effect from being served.
pub(crate) fn publish(
    name: &str,
    decl: &[u8],
    passes: &[u8],
    pass_count: u16,
    side_flag: u8,
    after_lists: u32,
) -> Option<ParameterLayout> {
    let source = match semantic_source() {
        Ok(source) => source,
        Err(error) => {
            eprintln!("SkylineVice effect params '{name}': no semantic registry: {error:#}");
            return None;
        }
    };
    match build(
        decl,
        passes,
        pass_count,
        side_flag,
        after_lists,
        &|class, hash| source.id(class, hash),
    ) {
        Ok(layout) => Some(layout),
        Err(error) => {
            eprintln!(
                "SkylineVice effect params '{name}': layout refused, effect+0 stays null: {error:#}"
            );
            None
        }
    }
}
