//! Recorder-private PS6175 projection from the sorted N1 batch. No heap
//! addresses, scene relookup, or writes to the shared numeric upload.
use crate::native_lighting::{
    interface::{LIGHT_CAPACITY, LightResources, NumericLightN1},
    record::{Access, uploads::numeric_bytes},
};
use anyhow::{Context, Result, ensure};
use ash::vk;

// 031140A6 creates the single 16-byte root. 031140D7 creates a full
// writable alias. 036B612F..6179 reads the root's inline record. Reuse
// the CS273/clear descriptor after its compute-to-reader barrier.
pub(crate) fn infinite_output(
    key: sv_frame::FrameGeneration,
    memory: &dyn crate::native_geometry::title_mem::TitleMemory,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    crate::startup_output::with_lighting(key, |owner| {
        let pending = owner.pending.as_ref().context("missing MV-08 light batch")?;
        ensure!(pending.key == key, "stale infiniteRR frame");
        let output = pending.infinite_output.as_ref().context("no infiniteRR dispatch this frame")?;
        ensure!(
            output.root == memory.global_ptr(0x0cc5_6960)?
                && output.alias == memory.global_ptr(0x0cc5_6948)?,
            "infiniteRR root or writable alias changed"
        );
        Ok(output.slice.clone())
    })
}

pub(crate) struct Inputs {
    pub(crate) records: Vec<u8>,
    // Zero denotes absence. Ordinal i+1 identifies textures[i] before
    // dimension-specific descriptor allocation. Never infer shape from
    // the field offset: +4C feeds both 2D and cube sample instructions.
    pub(crate) textures: Vec<(Access, vk::ImageViewType)>,
}

pub(crate) fn acquire(key: sv_frame::FrameGeneration) -> Result<Inputs> {
    crate::startup_output::with_lighting(key, |owner| {
        let pending = owner
            .pending
            .as_ref()
            .context("missing MV-08 light batch")?;
        let b = &pending.batch;
        ensure!(
            pending.key == key
                && pending._uploads.frame == b.frame
                && b.title_light_ids.len() == b.numeric.len(),
            "PS6175 stale or mismatched sorted light publication"
        );
        ensure!(
            !b.numeric.is_empty(),
            "PS6175 empty batch requires a retained numeric publication"
        );
        let (records, textures) = project(&b.numeric, &b.resources, |resource| {
            let super::CpuSource::Sampled(source, shape) = &resource.native else {
                anyhow::bail!("unexpected acceleration input")
            };
            source.validate(b.frame)?;
            let shape = shape.context("unknown sampled view type")?;
            ensure!(
                matches!(shape, vk::ImageViewType::TYPE_2D | vk::ImageViewType::CUBE),
                "unexpected PS6175 texture shape {shape:?}"
            );
            ensure!(
                matches!(source,Access::Image {publication,stage,access,layout,reads_old:true,..}
                if publication.generation==resource.publication
                && stage.contains(vk::PipelineStageFlags2::FRAGMENT_SHADER)
                && *access==vk::AccessFlags2::SHADER_SAMPLED_READ
                && *layout==vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                "PS6175 requires a current fragment-readable texture"
            );
            Ok((source.clone(), shape))
        })?;
        Ok(Inputs { records, textures })
    })
}

fn project<R, T>(
    numeric: &[NumericLightN1],
    resources: &[LightResources<R>],
    mut resolve: impl FnMut(&R) -> Result<T>,
) -> Result<(Vec<u8>, Vec<T>)> {
    ensure!(
        numeric.len() == resources.len() && numeric.len() <= LIGHT_CAPACITY,
        "PS6175 inconsistent light counts {}/{}",
        numeric.len(),
        resources.len()
    );
    let mut records = numeric_bytes(numeric);
    let mut textures = Vec::new();
    let mut failures = Vec::new();
    // USER2+1B0 at 1FF0. 21A8 shifts the sorted ordinal by nine.
    // 21B0 and 21F4 load s11 (+4C), s16 (+60) and s36 (+30).
    for (row, (record, r)) in records.chunks_exact_mut(512).zip(resources).enumerate() {
        // Only the top byte of +60 is consumed (2844, 2880). The
        // acceleration resource in the CPU batch stays with its own owner.
        for (off, source) in [
            (0x30, r.texture0.as_ref()),
            (0x4c, r.texture1.as_ref()),
            (0x60, None),
        ] {
            let dst = &mut record[off..off + 4];
            let scalar = u32::from_le_bytes(dst[..].try_into()?);
            if scalar > 255 {
                failures.push(format!("row {row} +{off:X} invalid scalar {scalar}"));
            }
            // 2914 and 291C test the low 24 bits. The largest possible
            // ordinal is 2*384. Never expose a partial table on error.
            let index = match source {
                None => 0,
                Some(src) => match resolve(src).with_context(|| format!("row {row} +{off:X}")) {
                    Ok(view) => {
                        textures.push(view);
                        textures.len() as u32
                    }
                    Err(e) => {
                        failures.push(format!("{e:#}"));
                        continue;
                    }
                },
            };
            dst.copy_from_slice(&((scalar << 24) | index).to_le_bytes());
        }
    }
    ensure!(
        failures.is_empty(),
        "PS6175 resolved {} textures, failures {failures:?}",
        textures.len()
    );
    Ok((records, textures))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row() -> NumericLightN1 {
        NumericLightN1 {
            words_00_2f: [7; 12],
            scalar_30_u8: 255,
            words_34_4b: [31; 6],
            scalar_4c_u8: 17,
            words_50_5f: [5; 4],
            scalar_60_u8: 128,
            words_64_1ff: [19; 103],
        }
    }
    #[test]
    fn sorted_light_projection_preserves_scalars_and_absence() -> Result<()> {
        let lights = [row(), row()];
        let resources = [
            LightResources {
                texture0: None,
                texture1: Some(21),
                resource2: Some(666),
            },
            LightResources {
                texture0: Some(9),
                texture1: Some(77),
                resource2: None,
            },
        ];
        let (bytes, views) = project(&lights, &resources, |id| Ok(*id))?;
        assert_eq!(views, [21, 9, 77]);
        let mut expected = numeric_bytes(&lights);
        for (i, pair) in [[0, 1], [2, 3]].into_iter().enumerate() {
            for (off, word) in [
                (0x30, 0xff00_0000u32 | pair[0]),
                (0x4c, 0x1100_0000 | pair[1]),
                (0x60, 0x8000_0000),
            ] {
                let at = 512 * i + off;
                expected[at..at + 4].copy_from_slice(&word.to_le_bytes());
            }
        }
        assert_eq!(bytes, expected);
        assert_eq!(lights[0].scalar_30_u8, 255);
        Ok(())
    }
    #[test]
    fn rejects_partial_batch_and_reports_all_missing_sources() {
        let r = [LightResources {
            texture0: Some(9),
            texture1: Some(8),
            resource2: None,
        }];
        assert!(project(&[], &r, |x| Ok(*x)).is_err());
        let mut n = row();
        n.scalar_60_u8 = 256;
        let err = project::<_, ()>(&[n], &r, |x| anyhow::bail!("missing {x}"))
            .unwrap_err()
            .to_string();
        for part in ["missing 9", "missing 8", "invalid scalar 256"] {
            assert!(err.contains(part), "{err}");
        }
    }
}
