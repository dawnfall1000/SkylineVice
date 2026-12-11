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
    lower_selected_variant(db, selected, owner_hints, enabled, false)
}
pub(crate) fn lower_selected_variant(
    db: &EffectReadiness,
    selected: &SelectedPass,
    owner_hints: &sv_shader::reflect::ReflectOptions,
    enabled: EnabledShaderFeatures,
    textureless: bool,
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
                Some(cs124_n1::transform_variant(input.code, textureless)?)
            } else {
                None
            };
            if let Some(native) = &transformed {
                input.code = &native.code;
            }
            let mut hints = owner_hints.clone();
            if identity.family == 1 && matches!(identity.ordinal, 343 | 344) {
                hints
                    .comp_hints
                    .insert(ResourcePath::user(0, 0x20).key(), Comp::Uint);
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
