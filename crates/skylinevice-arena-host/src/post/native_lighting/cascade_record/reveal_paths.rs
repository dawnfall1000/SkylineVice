//! MV-09 descriptor demand before resolving the scene13 source or acquiring GPU
//! resources. Reflection identifies paths only. The recorder still validates
//! the bound views, producer receipts, and actual dispatches.

use super::*;
use std::collections::BTreeSet;
use std::sync::{Mutex, Weak};

struct Cached {
    db: Weak<EffectReadiness>,
    selector: u16,
    // startup_sv_pixel_binding::lower_stage reads only this feature, and
    // only on pixel fallback. Compute always uses the first lowering.
    fragment_quad_control: bool,
    paths: Arc<Vec<BTreeSet<String>>>,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

/// One set per RevealSlot, including the intercepted scene13 sampled path.
/// A failed selection never replaces the last complete result.
pub(in crate::native_lighting) fn selected(
    db: &Arc<EffectReadiness>,
    selector: u16,
    features: EnabledShaderFeatures,
) -> Result<Arc<Vec<BTreeSet<String>>>> {
    let identity = Arc::downgrade(db);
    let fragment_quad_control = features.fragment_quad_control();
    {
        let cache = CACHE.lock().map_err(|_| anyhow::anyhow!("reveal path cache poisoned"))?;
        if let Some(hit) = cache.as_ref()
            && hit.db.ptr_eq(&identity)
            && hit.selector == selector
            && hit.fragment_quad_control == fragment_quad_control
        {
            return Ok(hit.paths.clone());
        }
    }

    let mut paths = Vec::new();
    for i in 0..super::super::shadow_arguments::REVEAL_SLOTS {
        let slot = RevealSlot::new(i)?;
        paths.push(
            stage_paths(db, selector, features, slot)
                .with_context(|| format!("CS{} reveal selector {selector}", 137 + i))?,
        );
    }
    let paths = Arc::new(paths);
    *CACHE.lock().map_err(|_| anyhow::anyhow!("reveal path cache poisoned"))? = Some(Cached {
        db: identity,
        selector,
        fragment_quad_control,
        paths: paths.clone(),
    });
    Ok(paths)
}

/// Mirror PreparedCompute::prepare_inner through its first reflection, before
/// packet construction and the component overrides from resolved native views.
fn stage_paths(
    db: &EffectReadiness,
    selector: u16,
    features: EnabledShaderFeatures,
    slot: RevealSlot,
) -> Result<BTreeSet<String>> {
    let program = ShadowProgram::Reveal(slot);
    let spec = program.spec()?;
    let effect = db.effect(program.effect()).context("reveal effect not mounted")?;
    let technique = effect.techniques.get(usize::from(selector)).context("missing technique")?;
    let name = db.catalog().bytes().get(technique.name.clone()).context("technique name range")?;
    ensure!(
        name.strip_suffix(&[0]).unwrap_or(name) == spec.technique.as_bytes(),
        "selected technique is not {}",
        spec.technique
    );
    let pass = effect
        .pass(usize::from(selector), usize::from(spec.variation))
        .context("missing reveal variation")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("selected reveal pass is not compute")
    };
    ensure!(id.family == 5 && id.ordinal == spec.ordinal, "reveal stage identity changed");
    let stage = db.stage(id).and_then(|s| s.program.as_ref()).context("missing reveal program")?;
    let header = db.catalog().bytes().get(stage.header.clone()).context("reveal header range")?;
    ensure!(fnv(header) == spec.header_fnv, "reveal header digest changed");
    let mut input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    ensure!(fnv(input.code) == spec.code_fnv, "reveal code digest changed");
    let (code, _) = reveal_adapter::transform(spec.ordinal, header, input.code)?;
    input.code = &code;
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    hints.comp_hints.insert(ResourcePath::user(2, 0x620).key(), Comp::Uint);
    let lowered = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &Options::default(),
        &hints,
        features,
    )?;
    ensure!(lowered.workgroup == Some(spec.local), "reveal local size changed");
    require_original_stage_without_arrays(&lowered)?;
    reveal_adapter::sampled_descriptor(&lowered)?;
    Ok(lowered
        .descriptors
        .iter()
        .filter(|d| !matches!(d.kind, DescKind::Sampler { static_words: Some(_) }))
        .map(|d| d.source.key())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    #[ignore = "requires local mounted PS5 shaders.rpf"]
    fn mounted_reveal_paths_for_all_variations() -> Result<()> {
        let mut file = sv_core::dump::open_shaders_rpf_for_test().context("missing shaders.rpf")?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?;
        let program = ShadowProgram::Reveal(RevealSlot::new(0)?);
        let db = Arc::new(EffectReadiness::build_for_effect(Arc::new(catalog), false, program.effect())?);
        let selector = 11; // City95 owner+0x85, ShadowRenderTiled
        let features = EnabledShaderFeatures::default();
        let paths = selected(&db, selector, features)?;
        assert_eq!(paths.len(), 18);
        for (i, stage) in paths.iter().enumerate() {
            eprintln!("CS{} selector={selector} reflected paths={}", 137 + i, stage.len());
            assert!(stage.contains(&reveal_adapter::sampled_path().key()), "CS{} scene13", 137 + i);
            assert!(stage.contains(&ResourcePath::user(2, 0x660).key()), "CS{} D21DC24E", 137 + i);
        }
        assert_ne!(paths[0], paths[1]);
        assert!(selected(&db, u16::MAX, features).is_err());
        assert!(Arc::ptr_eq(&paths, &selected(&db, selector, features)?));
        Ok(())
    }
}
