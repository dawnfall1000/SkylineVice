//! Selected stage identity and N1 admission. Never reinterpret heap words.
use super::interface::{SelectedPass, StageIdentity};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use sv_shader::{BindingDetail, Comp, Lowered, Options, ResourcePath};
#[path = "stage_sha256.rs"]
mod digest;
include!("stage_pins.rs");
#[path = "cs124_n1.rs"]
pub(crate) mod cs124_n1;

pub(crate) const NUMERIC_ABI: u32 = 1;

/// Private-slice admission does not authorize publication through D6FF2F0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NumericVisibility {
    RecorderPrivate,
    SharedRoot,
}

/// An immutable pipeline's numeric ABI is separate from its unchanged stride.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NumericPipelineKey {
    pub source: StageIdentity,
    pub numeric_abi: u32,
    pub remap_transform: u32,
    pub sampled_array_capacity: u32,
    pub transformed_fingerprint: u64,
}

pub(crate) fn checked_stage(db: &EffectReadiness, id: StageId) -> Result<StageIdentity> {
    let source = db
        .stage(id)
        .context("selected stage missing from mounted FXDB")?;
    let program = source
        .program
        .as_ref()
        .context("selected stage has no supported program")?;
    let bytes = db.catalog().bytes();
    let header = bytes
        .get(program.header.clone())
        .context("selected header range")?;
    let code = bytes
        .get(program.code.clone())
        .context("selected code range")?;
    let pin = PINS
        .iter()
        .find(|p| (p.0, p.1) == (id.family, id.ordinal))
        .context("stage is outside the closed selected evidence")?;
    let identity = StageIdentity {
        family: id.family,
        ordinal: id.ordinal,
        header_sha256: digest::sha256(header),
        code_sha256: digest::sha256(code),
    };
    ensure!(
        (identity.header_sha256, identity.code_sha256) == (pin.2, pin.3),
        "selected shader/header identity differs from original evidence: {id:?}"
    );
    Ok(identity)
}

pub(crate) fn checked_pass<'a>(
    db: &'a EffectReadiness,
    selected: &SelectedPass,
) -> Result<&'a PassStages> {
    ensure!(
        selected.mounted_publication != 0,
        "missing mounted publication"
    );
    let effect = db
        .effect(&selected.effect)
        .context("selected lighting effect is not mounted")?;
    let pass = effect
        .pass(
            usize::from(selected.selector),
            usize::from(selected.variation),
        )
        .context("selected lighting ordinal/variation is absent")?;
    let ids = match &pass.stages {
        PassStages::Compute(id) => vec![*id],
        PassStages::Graphics {
            vertex,
            fragment: Some(pixel),
            ..
        } => vec![*vertex, *pixel],
        PassStages::Unlowered(why) => bail!("selected pass is unsupported: {why}"),
        _ => bail!("selected pass has no complete native stage linkage"),
    };
    ensure!(
        ids.len() == selected.stages.len(),
        "selected stage count changed"
    );
    for (id, expected) in ids.into_iter().zip(&selected.stages) {
        ensure!(
            checked_stage(db, id)? == *expected,
            "selected stage digest/link changed"
        );
        let admitted = include_str!("contracts/inventory.tsv")
            .lines()
            .skip(1)
            .any(|line| {
                let c: Vec<_> = line.split('\t').collect();
                c.len() >= 8
                    && c[0] == selected.effect
                    && c[3].parse::<u16>().ok() == Some(selected.selector)
                    && c[4].parse::<u16>().ok() == Some(selected.variation)
                    && c[6].parse::<u8>().ok() == Some(id.family)
                    && c[7].parse::<u32>().ok() == Some(id.ordinal)
            });
        ensure!(
            admitted,
            "selected effect/ordinal/stage join not in evidence"
        );
    }
    Ok(&pass.stages)
}

fn proxy_variations(counts: [usize; 4]) -> impl Iterator<Item = u16> {
    // contracts/lighting.md, in light_numeric::PROXY_TYPES order (1, 4, 32, 2).
    [1, 5, 7, 3]
        .into_iter()
        .zip(counts)
        .filter_map(|(variation, count)| (count != 0).then_some(variation))
}

pub(crate) fn proxy_readers(
    db: &EffectReadiness,
    publication: u64,
    counts: [usize; 4],
) -> Result<Vec<SelectedPass>> {
    const EFFECT: &str = "deferred_tiled";
    let mut readers = Vec::new();
    for variation in proxy_variations(counts) {
        let pass = db
            .effect(EFFECT)
            .context("deferred_tiled proxy effect is not mounted")?
            .pass(0, usize::from(variation))
            .with_context(|| format!("missing deferred_tiled proxy variation {variation}"))?;
        let PassStages::Graphics {
            vertex,
            fragment: Some(pixel),
            ..
        } = &pass.stages
        else {
            bail!("incomplete deferred_tiled proxy linkage for variation {variation}");
        };
        let reader = SelectedPass {
            effect: EFFECT.into(),
            mounted_publication: publication,
            selector: 0,
            variation,
            stages: vec![checked_stage(db, *vertex)?, checked_stage(db, *pixel)?],
        };
        checked_pass(db, &reader)?;
        readers.push(reader);
    }
    preflight_numeric_readers(NumericVisibility::RecorderPrivate, &readers)?;
    Ok(readers)
}

/// CS124 (`cascadeshadows_classify`, `cascadeshadows_tile_classify` variation 1,
/// `ShadowProgram::Classifier(BalanceCost)`) as a recorder-private reader of the
/// sorted 738C9838 upload. `selector` is the live technique index (`owner+0x86`),
/// the same one `prepare_balance` validates at row 99. The N1 preflight pins
/// selector 2; any other live selector is refused here by name.
pub(crate) fn classifier_reader(
    db: &EffectReadiness,
    publication: u64,
    selector: u16,
) -> Result<SelectedPass> {
    const EFFECT: &str = "cascadeshadows_classify";
    const TECHNIQUE: &[u8] = b"cascadeshadows_tile_classify";
    const VARIATION: u16 = 1;
    let effect = db
        .effect(EFFECT)
        .context("cascadeshadows_classify is not mounted")?;
    let technique = effect
        .techniques
        .get(usize::from(selector))
        .with_context(|| format!("CS124 technique selector {selector} missing"))?;
    let name = db
        .catalog()
        .bytes()
        .get(technique.name.clone())
        .context("CS124 technique name outside mounted metadata")?;
    ensure!(
        name.strip_suffix(&[0]).unwrap_or(name) == TECHNIQUE,
        "CS124 selector {selector} names {:?}, not cascadeshadows_tile_classify",
        String::from_utf8_lossy(name)
    );
    let pass = effect
        .pass(usize::from(selector), usize::from(VARIATION))
        .with_context(|| format!("CS124 selector {selector} variation {VARIATION} missing"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("CS124 selector {selector} pass is not compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, 124),
        "CS124 selector {selector} links CS{} instead",
        id.ordinal
    );
    let reader = SelectedPass {
        effect: EFFECT.into(),
        mounted_publication: publication,
        selector,
        variation: VARIATION,
        stages: vec![checked_stage(db, id)?],
    };
    checked_pass(db, &reader)?;
    preflight_numeric_readers(NumericVisibility::RecorderPrivate, std::slice::from_ref(&reader))
        .with_context(|| format!("CS124 live selector {selector}"))?;
    Ok(reader)
}

/// Specialize the mounted laser shader on a proven empty AB28 bitset.
/// Both variants initialize FLT_MAX before testing the bit, then jump
/// directly to the full-wave store. Retain the original index, value,
/// descriptor, wait, store and terminator. Initial EXEC is already full.
/// The complete code and header pins guard every instruction boundary.
pub(crate) fn inactive_laser(
    db: &EffectReadiness,
    extended: u8,
    flags: &[u32; 12],
) -> Result<sv_shader::Lowered> {
    let (variation, spans) = match extended {
        0 => (
            8,
            [(0x04, 0x0c), (0x14, 0x24), (0x30, 0x34), (0xe04, 0xe10)],
        ),
        1 => (
            10,
            [(0x0c, 0x14), (0x1c, 0x24), (0x46c, 0x478), (0x478, 0x484)],
        ),
        _ => bail!("unknown laser stage selector {extended}"),
    };
    let pass = db
        .effect("deferred_tiled")
        .and_then(|e| e.pass(1, variation))
        .context("missing mounted laser compute pass")?;
    let id = match &pass.stages {
        PassStages::Compute(id) => *id,
        PassStages::Unlowered(why) => bail!("laser variation {variation}: {why}"),
        _ => bail!("laser pass is not compute"),
    };
    ensure!(
        (id.family, id.ordinal) == (5, 275 + variation as u32),
        "laser pass changed"
    );
    checked_stage(db, id)?;
    ensure!(
        flags.iter().all(|&x| x == 0),
        "CS{} needs live ray queries for AB28={flags:x?}",
        id.ordinal
    );
    let mut input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let mut code = Vec::new();
    for (a, b) in spans {
        code.extend_from_slice(input.code.get(a..b).context("laser instruction span")?);
    }
    input.code = &code;
    crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &Options::default(),
        &Default::default(),
        EnabledShaderFeatures::default(),
    )
}

#[test]
fn proxy_readers_follow_nonempty_buckets_in_producer_order() {
    assert_eq!(super::light_numeric::PROXY_TYPES, [1, 4, 32, 2]);
    assert!(proxy_variations([0; 4]).next().is_none());
    assert!(proxy_variations([6, 2, 0, 46]).eq([1, 5, 3]));
    assert!(proxy_variations([1; 4]).eq([1, 5, 7, 3]));
}

#[test]
fn mounted_proxy_readers_validate_selected_stage_pairs() -> Result<()> {
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;

    let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
        return Ok(());
    };
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: member,
            opened_path: member,
            logical_len: bytes.len(),
            extended_stages: true,
        },
        bytes,
    )?;
    let db = EffectReadiness::build_for_effect(Arc::new(catalog), true, "deferred_tiled")?;
    // Mounted readiness still excludes target 15. Never substitute CS283 for CS285.
    assert!(matches!(
        db.effect("deferred_tiled")
            .unwrap()
            .pass(1, 10)
            .unwrap()
            .stages,
        PassStages::Unlowered(_)
    ));
    assert!(inactive_laser(&db, 1, &[0; 12]).is_err());
    {
        let extended = 0;
        let cs = inactive_laser(&db, extended, &[0; 12])?;
        assert_eq!(cs.workgroup, Some([32, 1, 1]));
        assert_eq!(cs.descriptors.len(), 1);
        assert!(cs.descriptors[0].writable);
        assert_eq!(cs.descriptors[0].source, ResourcePath::user(2, 0x20));
        let mut flags = [0; 12];
        flags[11] = 1 << 31;
        assert!(inactive_laser(&db, extended, &flags).is_err());
    }
    let readers = proxy_readers(&db, 23, [6, 2, 0, 46])?;
    assert_eq!(readers.len(), 3);
    let pass = checked_pass(&db, &readers[0])?;
    let ps = sv_shader::fxdb::pass_stage_input(&db, pass, StageId { family: 1, ordinal: 344 })?;
    let no_volumes = super::proxy_specialize::without_volumes(ps.code)?;
    assert_eq!(ps.code.len() - no_volumes.len(),
        8 + (0x42c - 0x210) + (0x11f4 - 0x10a8) + (0x1374 - 0x1224));
    for (reader, (variation, vertex)) in readers.iter().zip([(1, 154), (5, 158), (3, 156)]) {
        assert_eq!(reader.mounted_publication, 23);
        assert_eq!((reader.selector, reader.variation), (0, variation));
        assert!(
            reader
                .stages
                .iter()
                .map(|s| (s.family, s.ordinal))
                .eq([(0, vertex), (1, 344)])
        );
    }
    assert_eq!(
        proxy_readers(&db, 23, [0, 0, 1, 0])?[0].stages[0].ordinal,
        160
    );
    assert!(proxy_readers(&db, 0, [1; 4]).is_err());
    Ok(())
}

#[test]
fn mounted_classifier_reader_admits_only_the_cs124_technique() -> Result<()> {
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;

    let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
        return Ok(());
    };
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: member,
            opened_path: member,
            logical_len: bytes.len(),
            extended_stages: true,
        },
        bytes,
    )?;
    let db = EffectReadiness::build_for_effect(Arc::new(catalog), true, "cascadeshadows_classify")?;
    let reader = classifier_reader(&db, 23, 2)?;
    assert_eq!(reader.effect, "cascadeshadows_classify");
    assert_eq!((reader.mounted_publication, reader.selector, reader.variation), (23, 2, 1));
    assert!(reader.stages.iter().map(|s| (s.family, s.ordinal)).eq([(5, 124)]));
    // simple_clear (0) and unified_clear (1) are other techniques; 3 is outside the pin.
    for selector in [0, 1, 3] {
        assert!(classifier_reader(&db, 23, selector).is_err(), "selector {selector}");
    }
    assert!(classifier_reader(&db, 0, 2).is_err());
    Ok(())
}

fn numeric_reader_supported(stage: &StageIdentity) -> bool {
    // These are the exact load contracts in light-loads.tsv. PS343 reads only
    // bins and must not be used to approve an unknown records consumer.
    PINS.iter().any(|pin| {
        (pin.0, pin.1, pin.2, pin.3)
            == (
                stage.family,
                stage.ordinal,
                stage.header_sha256,
                stage.code_sha256,
            )
    }) && matches!(
        (stage.family, stage.ordinal),
        (1, 344) | (5, 273) | (5, 124)
    )
}

/// `actual_bound_readers` comes from the immutable, complete frame bind-table
/// snapshot, NOT just this recorder's three known programs. The parent must
/// supply every actually bound 738C9838 reader before any shared-root upload.
/// Each selected pass is independently checked against the mounted FXDB above.
pub(crate) fn preflight_numeric_readers(
    visibility: NumericVisibility,
    actual_bound_readers: &[SelectedPass],
) -> Result<()> {
    for reader in actual_bound_readers {
        let vertex = match reader.variation {
            1 => 154,
            3 => 156,
            5 => 158,
            7 => 160,
            _ => u32::MAX,
        };
        let expected =
            if reader.effect == "deferred_tiled" && reader.selector == 0 && vertex != u32::MAX {
                vec![(0, vertex), (1, 344)]
            } else if reader.effect == "deferred_lighting"
                && reader.selector == 11
                && reader.variation == 1
            {
                vec![(5, 273)]
            } else if reader.effect == "cascadeshadows_classify"
                && reader.selector == 2
                && reader.variation == 1
            {
                vec![(5, 124)]
            } else {
                bail!(
                    "no complete N1 pass contract for {} selector {} variation {}",
                    reader.effect,
                    reader.selector,
                    reader.variation
                );
            };
        ensure!(
            reader
                .stages
                .iter()
                .map(|s| (s.family, s.ordinal))
                .eq(expected),
            "N1 selected linkage changed"
        );
        ensure!(
            reader
                .stages
                .iter()
                .all(|s| PINS.iter().any(|p| (p.0, p.1, p.2, p.3)
                    == (s.family, s.ordinal, s.header_sha256, s.code_sha256))),
            "N1 stage header/code differs from checked evidence"
        );
        let mut found = false;
        for stage in &reader.stages {
            if numeric_reader_supported(stage) {
                found = true;
            }
            // Vertex inputs are checked by the selected load contract for the
            // same pass; arbitrary vertex-only declarations are not approved.
            if stage.family != 0 && !numeric_reader_supported(stage) {
                bail!(
                    "unproved N1 reader {}:{} in {} (visibility {visibility:?})",
                    stage.family,
                    stage.ordinal,
                    reader.effect
                );
            }
        }
        ensure!(
            found,
            "no checked N1 load contract for bound reader {}",
            reader.effect
        );
    }
    Ok(())
}

/// Only these complete selected passes have a closed footer-x-only load
/// contract. Other C036AAC readers cannot consume native last-texel padding.
pub(crate) fn preflight_footer_readers(readers: &[SelectedPass]) -> Result<()> {
    ensure!(
        !readers.is_empty(),
        "shared typed bins require a closed complete footer-reader manifest"
    );
    for reader in readers {
        let v = reader.variation;
        let pixel = if v % 2 == 0 { 343 } else { 344 };
        ensure!(
            reader.effect == "deferred_tiled"
                && reader.selector == 0
                && v < 8
                && reader
                    .stages
                    .iter()
                    .map(|s| (s.family, s.ordinal))
                    .eq([(0, 153 + u32::from(v)), (1, pixel)]),
            "unproved bound C036AAC reader; native footer Y padding is private to checked x-only consumers"
        );
        ensure!(
            reader
                .stages
                .iter()
                .all(|s| PINS.iter().any(|p| (p.0, p.1, p.2, p.3)
                    == (s.family, s.ordinal, s.header_sha256, s.code_sha256))),
            "footer reader code/header differs from source"
        );
    }
    Ok(())
}

/// Lower the actual mounted selection; owner hints include storage image types
/// and view numeric classes. This creates no registry and selects no first-pass
/// fallback. Unsupported source operations return the original lowerer error.
pub(crate) fn lower_selected(
    db: &EffectReadiness,
    selected: &SelectedPass,
    owner_hints: &sv_shader::reflect::ReflectOptions,
    enabled: EnabledShaderFeatures,
) -> Result<Vec<Lowered>> {
    lower_selected_variant(db, selected, owner_hints, enabled, false, false)
}
pub(crate) fn lower_selected_variant(
    db: &EffectReadiness,
    selected: &SelectedPass,
    owner_hints: &sv_shader::reflect::ReflectOptions,
    enabled: EnabledShaderFeatures,
    textureless: bool,
    without_volumes: bool,
) -> Result<Vec<Lowered>> {
    let pass = checked_pass(db, selected)?;
    selected
        .stages
        .iter()
        .map(|identity| {
            let id = StageId {
                family: identity.family,
                ordinal: identity.ordinal,
            };
            let mut input = sv_shader::fxdb::pass_stage_input(db, pass, id)?;
            let transformed = if (identity.family, identity.ordinal) == (5, 124) {
                Some(cs124_n1::transform_variant(input.code, textureless)?.code)
            } else if without_volumes && (identity.family, identity.ordinal) == (1, 344) {
                Some(super::proxy_specialize::without_volumes(input.code)?)
            } else {
                None
            };
            if let Some(native) = &transformed {
                input.code = native;
            }
            let mut hints = owner_hints.clone();
            if identity.family == 1 && matches!(identity.ordinal, 343 | 344) {
                hints
                    .comp_hints
                    .insert(ResourcePath::user(0, 0x20).key(), Comp::Uint);
            }
            if (identity.family, identity.ordinal) == (1, 344) {
                // 062FCE7C binds AB20. PS344 140C..141C masks the uint load.
                hints
                    .comp_hints
                    .insert(ResourcePath::user(2, 0x20).key(), Comp::Uint);
            }
            let decoded = sv_shader::decode::decode_program_general(input.code)?;
            let reflected = sv_shader::reflect::reflect(&decoded, &input, &hints)?;
            ensure!(
                reflected
                    .bindings
                    .iter()
                    .all(|b| b.sampler.is_none() || !(b.compare || b.unnormalized)),
                "selected source requires comparison/unnormalized sampler owner semantics"
            );
            let code = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
                &input,
                &Options::default(),
                &hints,
                enabled,
            )?;
            ensure!(
                code.descriptors.iter().all(|d| matches!(
                    d.detail,
                    BindingDetail::Single
                        | BindingDetail::AtomicImageR32Uint
                        | BindingDetail::TexelStoreChannels { .. }
                        | BindingDetail::RuntimeSampledImageArray { .. }
                        | BindingDetail::RuntimeSampledImageCount { .. }
                )),
                "selected pass requires an unsupported native descriptor representation"
            );
            Ok(code)
        })
        .collect()
}

/// Build a frame-local dense native texture table from coherent publication
/// identities. Values are ordinal+1, never derived from low24 heap words.
pub(crate) fn dense_texture_remap<K: Eq + Clone>(
    sources: &[Option<K>],
) -> Result<(Vec<K>, Vec<u32>)> {
    let mut dense = Vec::new();
    let mut remap = Vec::with_capacity(sources.len());
    for source in sources {
        let ordinal = if let Some(key) = source {
            let index = if let Some(i) = dense.iter().position(|k| k == key) {
                i
            } else {
                dense.push(key.clone());
                dense.len() - 1
            };
            u32::try_from(index)?
                .checked_add(1)
                .context("native ordinal overflow")?
        } else {
            0
        };
        ensure!(
            ordinal <= 0x00ff_ffff,
            "native ordinal exceeds selected 24-bit policy"
        );
        remap.push(ordinal);
    }
    Ok((dense, remap))
}

#[cfg(test)]
#[path = "stage_transform_tests.rs"]
mod tests;
