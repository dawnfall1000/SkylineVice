//! One linked pair per mounted MV-14 recipe and selected B780, B423, B426
//! and B425 component types.
//! Hold no descriptor contents or frame allocations across recordings.
use super::{
    tile_fixed,
    tile_graphics::{Linked, Selection},
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_cpu_recipes::DeferredRecipe,
    startup_native_pass_slots::engine_semantic_id,
    startup_output::with_lighting,
    startup_sv_pixel_binding::binder::{self, BindPlan, SvPipeline},
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result};
use ash::vk;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};
use sv_frame::FrameGeneration;

use super::{tile_graphics, tile_plan::Draw};
use crate::native_lighting::range81_raster;
use crate::startup_effect_readiness::PassStages;

#[derive(Default)]
pub(crate) struct Cache {
    entries: BTreeMap<(u32, range81_raster::TileComponents), Arc<Entry>>,
    warmed: BTreeSet<range81_raster::TileComponents>,
}

fn components(mem: &dyn TitleMemory) -> Result<range81_raster::TileComponents> {
    Ok(range81_raster::TileComponents {
        indexed_uint: super::tile_aux_sample::indexed_uint(mem)?,
        history_uint: super::tile_previous::history_uint(mem)?,
        secondary_uint: super::tile_previous::secondary_uint(mem)?,
        aux_uint: super::tile_aux_history::aux_uint(mem)?,
    })
}

/// Only immutable mounted code goes to the workers. Keep title reads,
/// semantic resolution, descriptor creation and draw order on this thread.
/// A failed warmup always falls through to the ordinary per-draw path.
pub(super) fn warm(
    image: usize,
    key: FrameGeneration,
    mem: &dyn TitleMemory,
    draws: impl Iterator<Item = Draw>,
) {
    let Some((device, enabled)) = crate::vk_device::try_shader_device() else {
        return;
    };
    let Ok(components) = components(mem) else { return };
    let Ok(Some(existing)) = with_lighting(key, |owner| {
        let cache = &owner.tiled;
        Ok((!cache.warmed.contains(&components)).then(|| {
            cache
                .entries
                .keys()
                .copied()
                .collect::<BTreeSet<_>>()
        }))
    }) else {
        return;
    };
    let start = std::time::Instant::now();
    let mut tasks = Vec::new();
    for draw in draws {
        if existing.contains(&(draw.recipe, components)) {
            continue;
        }
        let Ok(recipe) = tile_graphics::recipe(image, mem, draw) else {
            continue;
        };
        let Some((_, pass)) = recipe.pass() else {
            continue;
        };
        let PassStages::Graphics {
            fragment: Some(pixel),
            ..
        } = &pass.stages
        else {
            continue;
        };
        if pixel.family == 1 && super::tile_readers::verified(pixel.ordinal) {
            tasks.push((draw, recipe));
        }
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(6)
        .min(tasks.len());
    if workers < 2 {
        return;
    }
    let mut slots: Vec<_> = (0..tasks.len())
        .map(|_| std::sync::OnceLock::new())
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..workers {
            let worker = std::thread::Builder::new()
                .name("tile-lowering".into())
                .stack_size(8 << 20);
            if let Ok(handle) = worker.spawn_scoped(scope, || {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((draw, recipe)) = tasks.get(i) else {
                        break;
                    };
                    let Some((db, pass)) = recipe.pass() else {
                        continue;
                    };
                    let name = tile_graphics::GROUPS[draw.group as usize].1;
                    if let Ok(stages) = range81_raster::lower_pair(
                        db, name, pass.ordinal, enabled, true, components,
                    ) {
                        let _ = slots[i].set(stages);
                    }
                }
            }) {
                handles.push(handle);
            }
        }
        for handle in handles {
            if handle.join().is_err() {
                eprintln!(
                    "MV-14 worker stopped. Remaining pairs will compile during draw selection."
                );
            }
        }
    });
    let lowering = start.elapsed();
    let total = tasks.len();
    let mut ready = BTreeMap::new();
    for ((draw, recipe), slot) in tasks.into_iter().zip(slots.drain(..)) {
        let Some(stages) = slot.into_inner() else {
            continue;
        };
        let Some((db, pass)) = recipe.pass() else {
            continue;
        };
        let name = tile_graphics::GROUPS[draw.group as usize].1;
        let mut probes = Vec::new();
        let program =
            range81_raster::link_pair(db, name, pass.ordinal, true, stages, &mut |class, hash| {
                let id = engine_semantic_id(image, class, hash);
                probes.push((class, hash, id));
                id
            });
        if let Ok(link) = program.and_then(|p| tile_graphics::validated(name, pass.ordinal, p)) {
            ready.insert(
                (draw.recipe, components),
                Arc::new(Entry {
                    link,
                    image,
                    device,
                    recipe,
                    probes,
                    warm_attempted: Default::default(),
                    pipeline: Mutex::default(),
                }),
            );
        }
    }
    let count = ready.len();
    if with_lighting(key, |owner| {
        for (id, entry) in ready {
            owner.tiled.entries.entry(id).or_insert(entry);
        }
        owner.tiled.warmed.insert(components);
        Ok(())
    })
    .is_ok()
    {
        eprintln!(
            "MV-14 cold pairs ready={count}/{total} workers={workers} lowering={lowering:?} total={:?}",
            start.elapsed()
        );
    }
}

// City150 reached 64 cold creations after 14.36 s. Keeping the device
// lifetime scoped to this frame also bounds the time spent joining workers.
// Only cache misses spend this budget. A deferred draw must remain omitted.
#[derive(Default)]
pub(super) struct ColdBudget(std::sync::atomic::AtomicUsize);

impl ColdBudget {
    const LIMIT: usize = 16;

    pub(super) fn reserve(&self) -> Result<()> {
        use std::sync::atomic::Ordering::Relaxed;
        self.0.fetch_update(Relaxed, Relaxed, |n| (n < Self::LIMIT).then_some(n + 1))
            .map(|_| ())
            .map_err(|_| anyhow::anyhow!("MV-14 cold pipeline pending next frame"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cold_creation_limit_is_shared_and_resets_for_the_next_batch() {
        let budget = ColdBudget::default();
        std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..6).map(|_| scope.spawn(|| {
                (0..32).filter(|_| budget.reserve().is_ok()).count()
            })).collect();
            assert_eq!(jobs.into_iter().map(|j| j.join().unwrap()).sum::<usize>(), ColdBudget::LIMIT);
        });
        assert!(budget.reserve().is_err());
        assert!(ColdBudget::default().reserve().is_ok());
    }
}

/// The first fully resolved draw supplies the actual formats, grid and
/// bindless capacity. Snapshot the registry on this thread. Workers own
/// no command buffers, title pointers to dereference or descriptor writes.
/// A failed build stays cold and is retried by that draw in stock order.
pub(super) fn warm_graphics(
    image: usize,
    frame: FrameGeneration,
    device: &ash::Device,
    enabled: EnabledShaderFeatures,
    targets: &super::tile_targets::Targets,
    multiplier: u32,
    capacity: u32,
    budget: &ColdBudget,
) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let Ok(mem) = crate::native_geometry::title_mem::ImageMemory::live() else { return };
    let Ok(active) = components(&mem) else { return };
    let Ok(cold) = with_lighting(frame, |owner| {
        Ok(owner.tiled.entries.iter()
            .filter(|((_, c), entry)| *c == active && entry.image == image
                && entry.device == device.handle()
                && !entry.warm_attempted.load(Ordering::Relaxed)
                && entry.pipeline.lock().is_ok_and(|s| s.is_none()))
            .map(|(_, entry)| entry.clone()).collect::<Vec<_>>())
    }) else { return };
    let tasks: Vec<_> = cold.into_iter().filter_map(|entry| {
        let state = tile_fixed::snapshot(image, &entry.recipe.state, multiplier, targets).ok()?;
        Some((entry, state))
    }).take(ColdBudget::LIMIT).collect();
    if tasks.is_empty() { return; }
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(6).min(tasks.len());
    let start = std::time::Instant::now();
    let next = AtomicUsize::new(0);
    let ready = AtomicUsize::new(0);
    eprintln!("MV-14 cold graphics start count={} workers={workers} capacity={capacity}", tasks.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..workers {
            let worker = std::thread::Builder::new().name("tile-pipeline".into()).stack_size(8 << 20);
            if let Ok(handle) = worker.spawn_scoped(scope, || {
                while let Some((entry, state)) = tasks.get(next.fetch_add(1, Ordering::Relaxed)) {
                    entry.warm_attempted.store(true, Ordering::Relaxed);
                    let Ok(plan) = super::tile_descriptors::layout(&entry.link, capacity) else { continue };
                    let pipeline = tile_fixed::from_snapshot(state.clone(), enabled.independent_blend(), |key, fixed| {
                        // SAFETY: the device matches the entry. All layouts
                        // and SPIR-V are owned through the scoped build.
                        entry.pipeline(key, &plan, || {
                            budget.reserve()?;
                            unsafe { binder::build_graphics(device, &plan, &entry.link.program.stages, fixed, enabled) }
                        })
                    });
                    if pipeline.is_ok() {
                        let n = ready.fetch_add(1, Ordering::Relaxed) + 1;
                        if n % 32 == 0 {
                            eprintln!("MV-14 cold graphics built={n} elapsed={:?}", start.elapsed());
                        }
                    }
                }
            }) { handles.push(handle); }
        }
        for handle in handles {
            if handle.join().is_err() { eprintln!("MV-14 pipeline worker stopped"); }
        }
    });
    eprintln!("MV-14 cold graphics ready={}/{} elapsed={:?}", ready.load(Ordering::Relaxed), tasks.len(), start.elapsed());
}

pub(super) struct Entry {
    pub(super) link: Linked,
    image: usize,
    device: vk::Device,
    recipe: DeferredRecipe,
    probes: Vec<(u8, u32, u16)>,
    warm_attempted: std::sync::atomic::AtomicBool,
    pipeline: Mutex<Option<(tile_fixed::Key, binder::Signature, Arc<SvPipeline>)>>,
}

pub(super) fn acquire(
    selection: &Selection,
    image: usize,
    key: FrameGeneration,
    device: vk::Device,
    enabled: EnabledShaderFeatures,
) -> Result<Arc<Entry>> {
    let mem = crate::native_geometry::title_mem::ImageMemory::live()?;
    let components = components(&mem)?;
    let id = (selection.draw.recipe, components);
    let (_, pass) = selection.recipe.pass().context("missing MV-14 pass")?;
    // Drop the worker context borrow before resolving semantics or lowering.
    // The retained recipe keeps its original mounted declarations alive.
    let current = with_lighting(key, |owner| Ok(owner.tiled.entries.get(&id).cloned()))?;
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
    let link = selection.program(image, enabled, components, &mut probes)?;
    let entry = Arc::new(Entry {
        link,
        image,
        device,
        recipe: selection.recipe.clone(),
        probes,
        warm_attempted: Default::default(),
        pipeline: Mutex::default(),
    });
    let old = with_lighting(key, |owner| {
        Ok(owner.tiled.entries.insert(id, entry.clone()))
    })?;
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
