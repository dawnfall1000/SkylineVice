//! Prove which sampled descriptors require depth views before set remapping.
//! Follow the direct load pairs emitted by sv_shader::mem::spirv::sampled.
use super::instruction_offsets;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor};

fn dref(op: u32) -> bool {
    matches!(op, 89 | 90 | 93 | 94 | 97)
}

pub(super) fn comparison_images(
    words: &[u32],
    descriptors: &[Descriptor],
) -> Result<BTreeSet<u32>> {
    let offsets = instruction_offsets(words)?;
    let comparison = descriptors
        .iter()
        .filter(|d| d.detail == BindingDetail::ComparisonSampler);
    if !offsets.iter().any(|&i| dref(words[i] & 0xffff)) {
        ensure!(
            comparison.count() == 0,
            "comparison sampler without tiled Dref"
        );
        return Ok(BTreeSet::new());
    }
    ensure!(words[0] == 0x0723_0203, "invalid tiled Dref module");
    let mut reflected = BTreeMap::new();
    for desc in descriptors {
        ensure!(
            desc.set == 0 && reflected.insert(desc.binding, desc).is_none(),
            "ambiguous tiled Dref descriptor {}:{}",
            desc.set,
            desc.binding
        );
    }
    let mut defs = BTreeMap::new();
    let mut decorations = BTreeMap::new();
    let mut samples = Vec::new();
    for i in offsets {
        let op = words[i] & 0xffff;
        let inst = &words[i..i + (words[i] >> 16) as usize];
        let result = match op {
            // Float, image, sampler, sampled image and pointer types.
            22 | 25 | 26 | 27 | 32 => 1,
            // Variable, load and sampled image.
            59 | 61 | 86 => 2,
            71 => {
                ensure!(inst.len() >= 3, "short tiled OpDecorate");
                if matches!(inst[2], 33 | 34) {
                    ensure!(
                        inst.len() == 4
                            && decorations.insert((inst[1], inst[2]), inst[3]).is_none(),
                        "ambiguous tiled descriptor decoration on %{}",
                        inst[1]
                    );
                }
                continue;
            }
            87..=94 | 96 | 97 => {
                let min = match op {
                    90 | 94 => 8, // explicit Dref requires a Lod or Grad operand
                    89 | 93 | 96 | 97 => 6,
                    _ => 5,
                };
                ensure!(inst.len() >= min, "short tiled sample opcode {op}");
                samples.push((op, inst[3]));
                2
            }
            _ => continue,
        };
        let id = *inst.get(result).context("missing tiled Dref result ID")?;
        ensure!(
            id != 0 && id < words[3] && defs.insert(id, inst).is_none(),
            "invalid or duplicate tiled Dref ID %{id}"
        );
    }
    let mut decorated = BTreeSet::new();
    for (&(id, decoration), &value) in &decorations {
        if decoration == 33 {
            ensure!(
                decorations.get(&(id, 34)) == Some(&0) && decorated.insert(value),
                "ambiguous tiled Dref binding {value} on %{id}"
            );
        }
    }
    let def = |id: u32, op: u32, len: usize| -> Result<&[u32]> {
        defs.get(&id)
            .copied()
            .filter(|inst| inst.len() == len && inst[0] & 0xffff == op)
            .with_context(|| format!("tiled Dref expected opcode {op} at %{id}"))
    };
    let load = |id| -> Result<(u32, &Descriptor)> {
        let value = def(id, 61, 4)?;
        let var = def(value[3], 59, 4)?;
        let ptr = def(var[1], 32, 4)?;
        ensure!(
            var[3] == 0 && ptr[2] == 0 && ptr[3] == value[1],
            "tiled Dref %{id} is not a direct UniformConstant load"
        );
        ensure!(
            decorations.get(&(var[2], 34)) == Some(&0),
            "missing tiled set zero on %{}",
            var[2]
        );
        let binding = decorations
            .get(&(var[2], 33))
            .context("missing tiled Dref binding")?;
        let desc = reflected
            .get(binding)
            .copied()
            .context("unreflected tiled Dref binding")?;
        Ok((value[1], desc))
    };
    let mut images = BTreeSet::new();
    let mut samplers = BTreeSet::new();
    for (op, id) in samples {
        let pair = def(id, 86, 5)?;
        let (ty, sampler) = load(pair[4])?;
        def(ty, 26, 2)?;
        ensure!(
            (sampler.detail == BindingDetail::ComparisonSampler) == dref(op),
            "tiled sampler {} comparison role conflicts with opcode {op}",
            sampler.binding
        );
        if !dref(op) {
            continue;
        }
        ensure!(
            matches!(
                sampler.kind,
                DescKind::Sampler {
                    static_words: Some(_)
                }
            ) && !sampler.writable
                && !sampler.source.dynamic,
            "tiled Dref sampler {} is not static",
            sampler.binding
        );
        let (ty, image) = load(pair[3])?;
        let img = def(ty, 25, 9)?;
        ensure!(
            def(pair[1], 27, 3)?[2] == ty
                && def(img[2], 22, 3)?[2] == 32
                && img[4] == 1
                && img[6] == 0
                && img[7] == 1
                && matches!(
                    image.kind,
                    DescKind::SampledImage {
                        comp: Comp::Float,
                        ms: false,
                        ..
                    }
                )
                && image.detail == BindingDetail::Single
                && !image.writable,
            "tiled Dref image {} is not a sampled float depth image",
            image.binding
        );
        samplers.insert(sampler.binding);
        images.insert(image.binding);
    }
    for desc in comparison {
        ensure!(
            samplers.contains(&desc.binding),
            "untraced tiled comparison sampler {}",
            desc.binding
        );
    }
    Ok(images)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_shader::{ImageDim, ResourcePath};

    #[rustfmt::skip]
    fn fixture(op: u32) -> (Vec<u32>, Vec<Descriptor>) {
        let mut words = vec![
            0x0723_0203, 0x10000, 0, 64, 0,
            4 << 16 | 71, 7, 33, 12,
            4 << 16 | 71, 8, 34, 0,
            4 << 16 | 71, 7, 34, 0,
            4 << 16 | 71, 8, 33, 3,
            3 << 16 | 22, 1, 32,
            9 << 16 | 25, 2, 1, 1, 1, 0, 0, 1, 0,
            2 << 16 | 26, 3,
            3 << 16 | 27, 4, 2,
            4 << 16 | 32, 5, 0, 2,
            4 << 16 | 32, 6, 0, 3,
            4 << 16 | 59, 5, 7, 0,
            4 << 16 | 59, 6, 8, 0,
            4 << 16 | 61, 2, 9, 7,
            4 << 16 | 61, 3, 10, 8,
            5 << 16 | 86, 4, 11, 9, 10,
        ];
        if matches!(op, 90 | 94) {
            words.extend([8 << 16 | op, 1, 13, 11, 14, 15, 2, 16]);
        } else {
            words.extend([6 << 16 | op, 1, 13, 11, 14, 15]);
        }
        let image = Descriptor {
            set: 0,
            binding: 12,
            kind: DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float },
            detail: BindingDetail::Single,
            writable: false,
            source: ResourcePath::user(0, 0x40),
        };
        let sampler = Descriptor {
            set: 0,
            binding: 3,
            kind: DescKind::Sampler { static_words: Some([0; 4]) },
            detail: BindingDetail::ComparisonSampler,
            writable: false,
            source: ResourcePath::user(0, 0x80),
        };
        (words, vec![sampler, image])
    }

    #[test]
    fn all_dref_forms_follow_loads_to_image_binding() -> Result<()> {
        for op in [89, 90, 93, 94, 97] {
            let (words, ds) = fixture(op);
            assert_eq!(comparison_images(&words, &ds)?, BTreeSet::from([12]));
        }
        Ok(())
    }

    #[test]
    fn comparison_sampler_cannot_be_ordinary_or_unreferenced() -> Result<()> {
        let (mut words, mut ds) = fixture(89);
        words.extend([
            4 << 16 | 61,
            3,
            17,
            8,
            5 << 16 | 86,
            4,
            18,
            9,
            17,
            5 << 16 | 87,
            19,
            20,
            18,
            14,
        ]);
        assert!(comparison_images(&words, &ds).is_err());
        let (ordinary, _) = fixture(96);
        assert!(comparison_images(&ordinary, &ds).is_err());
        ds[0].detail = BindingDetail::Single;
        assert!(comparison_images(&words, &ds).is_err());
        assert!(comparison_images(&ordinary, &ds)?.is_empty());
        Ok(())
    }

    #[test]
    fn refuses_ambiguous_malformed_or_wrongly_typed_pairs() {
        let (words, ds) = fixture(97);
        for extra in [
            vec![4 << 16 | 71, 7, 33, 12],
            vec![4 << 16 | 61, 2, 9, 7],
            vec![3 << 16 | 89, 1, 17],
            vec![6 << 16 | 89, 1, 17, 9, 14, 15],
        ] {
            let mut bad = words.clone();
            bad.extend(extra);
            assert!(comparison_images(&bad, &ds).is_err());
        }
        let mut bad = words.clone();
        bad[12] = 1; // sampler DescriptorSet
        assert!(comparison_images(&bad, &ds).is_err());
        let mut bad = ds.clone();
        bad.push(ds[0].clone());
        assert!(comparison_images(&words, &bad).is_err());
        let mut bad = ds.clone();
        bad[0].kind = DescKind::Sampler { static_words: None };
        assert!(comparison_images(&words, &bad).is_err());
        let mut bad = ds;
        if let DescKind::SampledImage { comp, .. } = &mut bad[1].kind {
            *comp = Comp::Uint;
        }
        assert!(comparison_images(&words, &bad).is_err());
    }
}
