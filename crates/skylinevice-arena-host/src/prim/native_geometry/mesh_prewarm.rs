//! Pre-lower the first-world working set while its mounted effects are published.
//! The seed is a scheduling hint only. The draw still selects its own pass,
//! descriptor plan, interner state, targets and live resource generations.
use super::{CACHE, Cache, EffectReadiness, MeshPass, ProgramKey, mesh_draw, vk_device};
use mesh_draw::Selection::{self, Cleared, Direct, Model, Proxy};
use std::sync::Arc;

// world68a-t: schedule actual selection variants, including the first
// interior request. A cleared draw label alone does not select Cleared.
const FIRST_WORLD: &[(&str, usize, Selection)] = &[
    ("prop_batch", 26, Cleared),
    ("prop_batch_lod", 24, Cleared),
    ("prop_batch_slod_regiontint_cpv", 24, Cleared),
    ("standard", 20, Model),
    ("standard", 26, Direct),
    ("standard_2lyr_pxm", 4, Model),
    ("standard_2lyr_ground", 4, Model),
    ("standard_2lyr_pxm_interior", 4, Model),
    ("standard_2lyr_interior", 4, Model),
    ("standard_2lyr_interior", 4, Selection::ModelBaseCube),
    ("standard_anisotropy", 20, Model),
    ("standard_anisotropy_dirt", 20, Model),
    ("standard_dirt", 20, Model),
    ("standard_doublesided", 20, Model),
    ("standard_emissive_layer", 20, Model),
    ("standard_emissive_layer_dirt", 20, Model),
    ("standard_ground", 20, Model),
    ("standard_ground", 26, Direct),
    ("structure_lod_wetness", 1, Model),
    ("terrain_lod_grass_wetness", 2, Model),
    ("terrain_lod_2lyr_grass_wetness", 2, Model),
    ("prop_2lyr_batch", 4, Proxy),
    ("prop_batch", 20, Proxy),
    ("prop_batch_dirt", 20, Proxy),
    ("prop_batch_lod", 18, Proxy),
    ("prop_batch_retroreflection", 20, Proxy),
    ("prop_batch_slod", 18, Proxy),
    ("prop_batch_slod_regiontint", 18, Proxy),
    ("prop_batch_slod_regiontint_cpv", 18, Proxy),
    ("standard_retroreflection_batch", 20, Proxy),
];

pub(crate) fn prepare(image: usize, ready: &Arc<EffectReadiness>, name: &str) {
    if !FIRST_WORLD.iter().any(|e| e.0 == name)
        || std::env::var_os("SKYLINEVICE_MESH_PREWARM").is_some_and(|v| v == "0")
    {
        return;
    }
    let Some(entry) = ready.effect(name) else {
        return;
    };
    let Some((device, enabled)) = vk_device::try_shader_device() else {
        return;
    };
    if enabled.mesh_shader().is_err() {
        return;
    }
    for &(_, ordinal, selection) in FIRST_WORLD.iter().filter(|e| e.0 == name) {
        let Some(pass) = entry.passes.get(ordinal) else {
            continue;
        };
        let Some(technique) = entry
            .techniques
            .iter()
            .position(|t| t.passes.contains(&ordinal))
        else {
            continue;
        };
        let variation = ordinal - entry.techniques[technique].passes.start;
        if entry
            .pass(technique, variation)
            .is_none_or(|p| !std::ptr::eq(p, pass))
        {
            continue;
        }
        let key = ProgramKey {
            image,
            device,
            readiness: Arc::as_ptr(ready) as usize,
            effect: entry.ordinal,
            technique,
            variation,
            selection,
            comps: Default::default(),
        };
        let Ok(cache) = CACHE.try_lock() else {
            continue;
        };
        if cache.programs.contains_key(&key) || cache.prepared.contains_key(&key) {
            continue;
        }
        drop(cache);
        let start = std::time::Instant::now();
        // No flush or proxy registries are consulted before their publications.
        // Never memoize speculative failure. Normal lowering remains available.
        match mesh_draw::lower_mesh_variant(ready, &pass.stages, enabled, selection) {
            Ok(lowered) => {
                let Ok(mut cache) = CACHE.lock() else { return };
                if !cache.programs.contains_key(&key) && cache.prepared.len() < FIRST_WORLD.len() {
                    cache.prepared.insert(key, (ready.clone(), lowered));
                    eprintln!(
                        "SkylineVice mesh prewarm ready {name}/{ordinal} {selection:?} us={}",
                        start.elapsed().as_micros()
                    );
                }
            }
            Err(err) => eprintln!(
                "SkylineVice mesh prewarm deferred {name}/{ordinal} {selection:?} {err:#}"
            ),
        }
    }
}

pub(super) fn take(
    cache: &mut Cache,
    key: &ProgramKey,
    ready: &Arc<EffectReadiness>,
) -> Option<MeshPass> {
    let (owner, pass) = cache.prepared.remove(key)?;
    if !Arc::ptr_eq(&owner, ready) {
        return None;
    }
    eprintln!(
        "SkylineVice mesh prewarm consumed effect={} technique={} variation={} {:?}",
        key.effect, key.technique, key.variation, key.selection
    );
    Some(pass)
}

#[test]
fn first_world_preserves_both_selection_paths() {
    let distinct = FIRST_WORLD.iter().collect::<std::collections::HashSet<_>>();
    assert_eq!(distinct.len(), FIRST_WORLD.len());
    assert!(FIRST_WORLD.contains(&("prop_batch_lod", 18, Proxy)));
    assert!(FIRST_WORLD.contains(&("prop_batch_lod", 24, Cleared)));
    assert!(FIRST_WORLD.contains(&("standard_2lyr_interior", 4, Model)));
    assert!(FIRST_WORLD.contains(&("standard", 26, Direct)));
    assert!(FIRST_WORLD.contains(&("standard_dirt", 20, Model)));
    assert!(!FIRST_WORLD.contains(&("prop_batch_lod", 18, Cleared)));
}
