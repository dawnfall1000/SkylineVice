//! One linked pair per mounted MV-14 recipe on the current lighting owner.
//! Hold no descriptor contents or frame allocations across recordings.
use super::{
    tile_fixed,
    tile_graphics::{Linked, Selection},
};
use crate::{
    startup_deferred_cpu_recipes::DeferredRecipe,
    startup_native_pass_slots::engine_semantic_id,
    startup_output::with_lighting,
    startup_sv_pixel_binding::binder::{self, BindPlan, SvPipeline},
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result};
use ash::vk;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use sv_frame::FrameGeneration;

#[derive(Default)]
pub(crate) struct Cache(BTreeMap<u32, Arc<Entry>>);

pub(super) struct Entry {
    pub(super) link: Linked,
    image: usize,
    device: vk::Device,
    recipe: DeferredRecipe,
    probes: Vec<(u8, u32, u16)>,
    pipeline: Mutex<Option<(tile_fixed::Key, binder::Signature, Arc<SvPipeline>)>>,
}

pub(super) fn acquire(
    selection: &Selection,
    image: usize,
    key: FrameGeneration,
    device: vk::Device,
    enabled: EnabledShaderFeatures,
) -> Result<Arc<Entry>> {
    let id = selection.draw.recipe;
    let (_, pass) = selection.recipe.pass().context("missing MV-14 pass")?;
    // Drop the worker context borrow before resolving semantics or lowering.
    // The retained recipe keeps its original mounted declarations alive.
    let current = with_lighting(key, |owner| Ok(owner.tiled.0.get(&id).cloned()))?;
    if let Some(entry) = current
        && entry.image == image
        && entry.device == device
        && entry
            .recipe
            .pass()
            .is_some_and(|(_, p)| std::ptr::eq(p, pass))
        && entry
            .probes
            .iter()
            .all(|&(class, hash, value)| engine_semantic_id(image, class, hash) == value)
    {
        return Ok(entry);
    }
    let mut probes = Vec::new();
    let link = selection.program(image, enabled, &mut probes)?;
    let entry = Arc::new(Entry {
        link,
        image,
        device,
        recipe: selection.recipe.clone(),
        probes,
        pipeline: Mutex::default(),
    });
    let old = with_lighting(key, |owner| Ok(owner.tiled.0.insert(id, entry.clone())))?;
    drop(old);
    Ok(entry)
}

impl Entry {
    /// Keep only the newest layout and fixed state per recipe. In-flight
    /// packets retain their own pipeline through retirement on replacement.
    pub(super) fn pipeline(
        &self,
        key: tile_fixed::Key,
        plan: &BindPlan,
        build: impl FnOnce() -> Result<SvPipeline>,
    ) -> Result<Arc<SvPipeline>> {
        let signature = binder::signature(plan);
        let mut slot = self
            .pipeline
            .lock()
            .ok()
            .context("MV-14 pipeline cache poisoned")?;
        if let Some((state, layout, pipeline)) = slot.as_ref()
            && *state == key
            && *layout == signature
        {
            return Ok(pipeline.clone());
        }
        let pipeline = Arc::new(build()?);
        *slot = Some((key, signature, pipeline.clone()));
        Ok(pipeline)
    }
}
