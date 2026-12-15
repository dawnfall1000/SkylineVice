//! MV-08 material tile images. City33 matched the engine publications to
//! USER2. The depth alias at +60 uses the R32 float scratch from City34.
use crate::{
    startup_effect_readiness::{EffectReadiness, PassStages, StageId},
    vk_device::{self, EnabledShaderFeatures},
};
use anyhow::{Context, Result, ensure};

pub(super) fn lower(
    db: &EffectReadiness,
    stages: &PassStages,
    id: StageId,
    enabled: EnabledShaderFeatures,
) -> Result<sv_shader::Lowered> {
    let (reduced, hash) = match (id.family, id.ordinal) {
        (5, 2705) => (false, 0x15628da88f9a9d77),
        (5, 2706) => (true, 0x69e4b997289c5eb0),
        _ => anyhow::bail!("unexpected material shader {id:?}"),
    };
    let code = sv_shader::fxdb::pass_stage_input(db, stages, id)?.code;
    ensure!(
        sv_shader::fnv1a64(code) == hash,
        "CS{} material code changed",
        id.ordinal
    );
    let shader = crate::startup_sv_pixel_binding::lower_pass_stage_adjusted(
        db,
        stages,
        id,
        enabled,
        &|h| if reduced { reduction(h) } else { initial(h) },
    )?;
    verify(&shader.descriptors, reduced)?;
    Ok(shader)
}

pub(super) fn check_pipeline(
    shader: &sv_shader::Lowered,
    enabled: EnabledShaderFeatures,
) -> Result<&'static str> {
    let guard = vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("missing material tile pool")?;
    crate::startup_deferred_tiled_vk::TiledPipeline::build_with_features(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        enabled,
        std::slice::from_ref(shader),
        None,
    )?;
    Ok("built")
}
use sv_shader::{
    Comp, DescKind, Descriptor, ImageDim, ResourcePath,
    reflect::{ReflectOptions, StorageImageFormat as Format},
};

// None denotes a sampled integer texture. Only storage views have a
// concrete SPIR-V image format. Offsets are bytes within USER2.
type Row = (u32, Option<Format>);
const INITIAL: &[Row] = &[
    (0x20, None),
    (0x60, Some(Format::R32Float)),
    (0x80, Some(Format::R32Uint)),
    (0xa0, Some(Format::R32Uint)),
    (0xc0, Some(Format::R16Uint)),
    (0xe0, Some(Format::R16Uint)),
    (0x100, Some(Format::R8Uint)),
];
const REDUCTION: &[Row] = &[
    (0, None),
    (0x20, None),
    (0x50, Some(Format::R32Uint)),
    (0x70, Some(Format::R8Uint)),
];

fn apply(h: &mut ReflectOptions, rows: &[Row]) {
    for &(offset, format) in rows {
        let key = ResourcePath::user(2, offset).key();
        h.comp_hints
            .insert(key.clone(), format.map_or(Comp::Uint, Format::comp));
        if let Some(format) = format {
            h.storage_formats.insert(key, format);
        }
    }
}

pub(super) fn initial(h: &mut ReflectOptions) {
    apply(h, INITIAL);
    // City38 scene 26, R8_UINT. The shader reads unsigned components.
    h.comp_hints
        .insert(ResourcePath::user(0, 0x3a0).key(), Comp::Uint);
    // City36 B199, R16_UINT.
    h.comp_hints
        .insert(ResourcePath::user(0, 0x4c0).key(), Comp::Uint);
}

pub(super) fn reduction(h: &mut ReflectOptions) {
    apply(h, REDUCTION);
}

pub(super) fn verify(descriptors: &[Descriptor], reduced: bool) -> Result<()> {
    let (stage, rows) = if reduced {
        (2706, REDUCTION)
    } else {
        (2705, INITIAL)
    };
    let mut failures = Vec::new();
    for &(offset, format) in rows {
        let path = ResourcePath::user(2, offset);
        let expected = match format {
            Some(f) => DescKind::StorageImage {
                dim: ImageDim::D2,
                arrayed: false,
                comp: f.comp(),
            },
            None => DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: Comp::Uint,
            },
        };
        let mut matches = descriptors.iter().filter(|d| d.source == path);
        match (matches.next(), matches.next()) {
            (None, _) => failures.push(format!("{} missing", path.key())),
            (_, Some(_)) => failures.push(format!("{} duplicate", path.key())),
            (Some(d), None) if d.kind != expected || d.writable != format.is_some() => {
                failures.push(format!(
                    "{} expected {expected:?}, got {:?} writable={}",
                    path.key(),
                    d.kind,
                    d.writable
                ));
            }
            _ => {}
        }
    }
    ensure!(failures.is_empty(), "CS{stage} tile images {failures:?}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_proven_user2_images_receive_hints() {
        let mut h = ReflectOptions::default();
        initial(&mut h);
        assert_eq!((h.comp_hints.len(), h.storage_formats.len()), (9, 6));
        assert_eq!(
            h.comp_hints[&ResourcePath::user(0, 0x3a0).key()],
            Comp::Uint
        );
        assert_eq!(
            h.comp_hints[&ResourcePath::user(0, 0x4c0).key()],
            Comp::Uint
        );
        assert_eq!(h.comp_hints["USER[2]+0x20"], Comp::Uint);
        assert_eq!(h.comp_hints["USER[2]+0x60"], Comp::Float);
        for (byte, format) in [
            (0x60, Format::R32Float),
            (0x80, Format::R32Uint),
            (0xa0, Format::R32Uint),
            (0xc0, Format::R16Uint),
            (0xe0, Format::R16Uint),
            (0x100, Format::R8Uint),
        ] {
            let key = ResourcePath::user(2, byte).key();
            assert_eq!(h.storage_formats[&key], format);
            assert_eq!(h.comp_hints[&key], format.comp());
        }
        let mut h = ReflectOptions::default();
        reduction(&mut h);
        assert_eq!((h.comp_hints.len(), h.storage_formats.len()), (4, 2));
        for byte in [0, 0x20, 0x50, 0x70] {
            assert_eq!(h.comp_hints[&ResourcePath::user(2, byte).key()], Comp::Uint);
        }
        assert_eq!(h.storage_formats["USER[2]+0x50"], Format::R32Uint);
        assert_eq!(h.storage_formats["USER[2]+0x70"], Format::R8Uint);
    }

    #[test]
    fn verify_checks_paths_access_and_shape_independently_of_order() -> Result<()> {
        let mut d: Vec<_> = [0x70, 0x20, 0x50, 0]
            .into_iter()
            .enumerate()
            .map(|(i, offset)| Descriptor {
                set: 0,
                binding: i as u32,
                detail: Default::default(),
                source: ResourcePath::user(2, offset),
                writable: offset >= 0x50,
                kind: if offset >= 0x50 {
                    DescKind::StorageImage {
                        dim: ImageDim::D2,
                        arrayed: false,
                        comp: Comp::Uint,
                    }
                } else {
                    DescKind::SampledImage {
                        dim: ImageDim::D2,
                        arrayed: false,
                        ms: false,
                        comp: Comp::Uint,
                    }
                },
            })
            .collect();
        verify(&d, true)?;
        assert!(verify(&d, false).is_err());
        d[0].writable = false;
        d[1].source.dynamic = true;
        d[2].kind = DescKind::StorageImage {
            dim: ImageDim::D3,
            arrayed: false,
            comp: Comp::Float,
        };
        d.push(d[3].clone());
        let error = verify(&d, true).unwrap_err().to_string();
        for label in [
            "0x70 expected",
            "0x20 missing",
            "0x50 expected",
            "0x0 duplicate",
        ] {
            assert!(error.contains(label), "{error}");
        }
        Ok(())
    }
}
