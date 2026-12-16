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
    scene_component: Comp,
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
        &|h| {
            if reduced {
                reduction(h)
            } else {
                initial(h, scene_component)
            }
        },
    )?;
    verify(&shader.descriptors, reduced)?;
    Ok(shader)
}

pub(super) fn pipeline(
    shader: &sv_shader::Lowered,
    enabled: EnabledShaderFeatures,
) -> Result<std::sync::Arc<crate::startup_deferred_tiled_vk::TiledPipeline>> {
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
    )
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

fn initial(h: &mut ReflectOptions, scene_component: Comp) {
    apply(h, INITIAL);
    // CS2705 loads an integer flag and the R16G16_UINT record pair,
    // then writes a packed dword to the indirect diffuse list.
    for (user, byte) in [(0, 0x40), (0, 0xc0), (2, 0x50)] {
        h.comp_hints
            .insert(ResourcePath::user(user, byte).key(), Comp::Uint);
    }
    // 00932153..18B selects scene 26 (R8_UINT) or opaque black (float).
    h.comp_hints
        .insert(ResourcePath::user(0, 0x3a0).key(), scene_component);
    // City36 B199, R16_UINT.
    h.comp_hints
        .insert(ResourcePath::user(0, 0x4c0).key(), Comp::Uint);
}

/// Match tile_image_bind's component classification on the held view.
/// The worker may have changed the scene gate since acquisition.
pub(super) fn scene_component(inputs: &super::tile_packet::Inputs) -> Result<Comp> {
    use crate::startup_reader_chokes::NativeBinding;
    let Some(NativeBinding::Image { format, range, .. }) =
        inputs.get(&ResourcePath::user(0, 0x3a0))
    else {
        anyhow::bail!("CS2705 missing USER0+3A0 sampled image")
    };
    scene_format(*format, range.aspect_mask)
}

fn scene_format(format: ash::vk::Format, aspect: ash::vk::ImageAspectFlags) -> Result<Comp> {
    ensure!(
        aspect == ash::vk::ImageAspectFlags::COLOR,
        "CS2705 scene aspect {aspect:?}"
    );
    match crate::native_post::compute::view_comp(format, aspect) {
        Some(comp @ (Comp::Uint | Comp::Float)) => Ok(comp),
        _ => anyhow::bail!("CS2705 unsupported USER0+3A0 format {format:?}"),
    }
}

/// The inputs have already been selected using the unsigned reflection.
/// Only the scene component may change in the second lowering.
pub(super) fn verify_scene_variant(before: &[Descriptor], after: &[Descriptor]) -> Result<()> {
    let scene = ResourcePath::user(0, 0x3a0);
    ensure!(
        before.len() == after.len(),
        "CS2705 descriptor count changed"
    );
    let mut seen = false;
    for (old, new) in before.iter().zip(after) {
        if old.source == scene {
            let mut expected = old.clone();
            let DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp,
            } = &mut expected.kind
            else {
                anyhow::bail!("CS2705 unexpected scene descriptor {old:?}")
            };
            ensure!(
                !seen && !old.writable && *comp == Comp::Uint,
                "CS2705 invalid scene input {old:?}"
            );
            *comp = Comp::Float;
            ensure!(new == &expected, "CS2705 scene binding changed: {new:?}");
            seen = true;
        } else {
            ensure!(
                old == new,
                "CS2705 unrelated binding changed: {old:?} -> {new:?}"
            );
        }
    }
    ensure!(seen, "CS2705 missing USER0+3A0 reflection");
    Ok(())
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
    fn scene_view_selects_only_float_or_uint_color() -> Result<()> {
        use ash::vk::{Format as F, ImageAspectFlags as A};
        assert_eq!(scene_format(F::R8_UINT, A::COLOR)?, Comp::Uint);
        assert_eq!(scene_format(F::R8G8B8A8_UNORM, A::COLOR)?, Comp::Float);
        assert!(scene_format(F::R8_SINT, A::COLOR).is_err());
        assert!(scene_format(F::UNDEFINED, A::COLOR).is_err());
        assert!(scene_format(F::D32_SFLOAT, A::DEPTH).is_err());
        assert!(scene_component(&Default::default()).is_err());
        Ok(())
    }

    #[test]
    fn scene_variant_only_changes_the_selected_component() -> Result<()> {
        let scene = ResourcePath::user(0, 0x3a0);
        let mut active = ReflectOptions::default();
        let mut black = ReflectOptions::default();
        initial(&mut active, Comp::Uint);
        initial(&mut black, Comp::Float);
        assert_eq!(
            black.comp_hints.insert(scene.key(), Comp::Uint),
            Some(Comp::Float)
        );
        assert_eq!(active.comp_hints, black.comp_hints);
        assert_eq!(active.storage_formats, black.storage_formats);

        let sample = |binding, source, comp| Descriptor {
            set: 0,
            binding,
            source,
            writable: false,
            detail: Default::default(),
            kind: DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp,
            },
        };
        let other = sample(8, ResourcePath::user(0, 0x4c0), Comp::Uint);
        let before = [sample(7, scene.clone(), Comp::Uint), other.clone()];
        let mut after = [sample(7, scene, Comp::Float), other];
        verify_scene_variant(&before, &after)?;
        assert!(verify_scene_variant(&before, &before).is_err());
        assert!(verify_scene_variant(&before, &after[..1]).is_err());
        after[1].source.byte += 32;
        assert!(verify_scene_variant(&before, &after).is_err());
        after[1] = before[1].clone();
        after[0].binding = 9;
        assert!(verify_scene_variant(&before, &after).is_err());
        Ok(())
    }

    #[test]
    fn only_the_proven_user2_images_receive_hints() {
        let mut h = ReflectOptions::default();
        initial(&mut h, Comp::Uint);
        assert_eq!((h.comp_hints.len(), h.storage_formats.len()), (12, 6));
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

#[cfg(test)]
pub(super) mod retail {
    use super::*;
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};

    pub(in super::super) fn mounted_effect() -> Result<EffectReadiness> {
        mounted_named("tiled_lighting")
    }

    pub(in super::super) fn mounted_named(name: &'static str) -> Result<EffectReadiness> {
        let mut file = sv_core::dump::open_shaders_rpf()?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("decode mounted FXDB: {e:?}"))?;
        EffectReadiness::build_for_effect(Arc::new(db), false, name)
            .map_err(|e| anyhow::anyhow!("{name} at {:#x}: {:?}", e.offset, e.reason))
    }

    #[test]
    #[ignore = "reads the mounted PS5 FXDB"]
    fn verify_material_packets_against_retail() -> Result<()> {
        let db = mounted_effect()?;
        let effect = db
            .effect("tiled_lighting")
            .context("missing material effect")?;
        for (variation, ordinal, total) in [(2, 2705, 29), (3, 2706, 6)] {
            let pass = effect.pass(1, variation).context("missing pass")?;
            let PassStages::Compute(id) = pass.stages else {
                anyhow::bail!("not compute")
            };
            ensure!(id.ordinal == ordinal, "wrong stage {id:?}");
            let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
            ensure!(
                sv_shader::fnv1a64(input.code)
                    == if variation == 2 {
                        0x15628da88f9a9d77
                    } else {
                        0x69e4b997289c5eb0
                    },
                "changed CS{ordinal}"
            );
            let mut hints = ReflectOptions::default();
            if variation == 2 {
                initial(&mut hints, Comp::Uint)
            } else {
                reduction(&mut hints)
            }
            let lowered =
                sv_shader::lower_with_reflection(&input, &sv_shader::Options::default(), &hints)?;
            verify(&lowered.descriptors, variation == 3)?;
            if variation == 2 {
                initial(&mut hints, Comp::Float);
                let black = sv_shader::lower_with_reflection(
                    &input,
                    &sv_shader::Options::default(),
                    &hints,
                )?;
                verify(&black.descriptors, false)?;
                verify_scene_variant(&lowered.descriptors, &black.descriptors)?;
                ensure!(
                    lowered.spirv != black.spirv,
                    "CS2705 scene hint did not change SPIR-V"
                );
            }
            ensure!(
                lowered.descriptors.len() == total,
                "CS{ordinal} descriptors {:?}",
                lowered.descriptors
            );
            eprintln!("CS{ordinal} scalar layout {:?}", lowered.push.fields);
            for d in &lowered.descriptors {
                if let DescKind::Sampler { static_words } = d.kind {
                    ensure!(static_words.is_some(), "dynamic material sampler");
                }
                if let DescKind::TexelBuffer { storage, comp } = d.kind {
                    ensure!(
                        comp == Comp::Uint && storage == (d.source == ResourcePath::user(2, 0x50)),
                        "wrong material texel {d:?}"
                    );
                }
            }
            for f in &lowered.push.fields {
                if f.name == "user" {
                    continue;
                }
                let i: u32 = f
                    .name
                    .strip_prefix("buffer_stride_")
                    .context("unknown scalar")?
                    .parse()?;
                let d = lowered
                    .descriptors
                    .iter()
                    .find(|d| d.binding == i)
                    .context("stride source missing")?;
                ensure!(
                    [(0, 0x40), (2, 0x50), (0, 0xc0)]
                        .iter()
                        .any(|&(u, b)| d.source == ResourcePath::user(u, b)),
                    "unknown stride {d:?}"
                );
            }
        }
        Ok(())
    }
}
