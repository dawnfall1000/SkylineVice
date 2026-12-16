//! Frame-local N1 classifier remap. The source texture identity is resolved
//! before heap arithmetic by the CPU producer. No console word enters this API.
use super::super::interface::{LightResourceRemap, NumericLightN1};
use super::*;
use crate::startup_deferred_tiled_vk::SampledArrayProof;
use sv_prim::bind_tables::{FrameRing, RingSlice};

fn remap_rows<T>(
    numeric_rows: &[NumericLightN1],
    texture0: &[Option<T>],
    mut intern: impl FnMut(&T) -> Result<u32>,
) -> Result<Vec<LightResourceRemap>> {
    ensure!(
        numeric_rows.len() == texture0.len(),
        "CS124 sorted numeric and texture0 counts differ"
    );
    let mut rows = Vec::with_capacity(numeric_rows.len());
    for (numeric, source) in numeric_rows.iter().zip(texture0) {
        // CS124 1684 loads +10..1F for sorted v74. 16A4 extracts v21's
        // top two bits (+18). 1BD4..1BD8 predicates the entire texture
        // query/sample block through 23FC on type 1, before deduplication.
        let ordinal = match source {
            Some(texture) if numeric.words_00_2f[6] >> 30 == 1 => intern(texture)?,
            _ => 0,
        };
        rows.push(LightResourceRemap {
            texture0_plus_one: ordinal,
            texture1_plus_one: 0,
            resource2_plus_one: 0,
        });
    }
    Ok(rows)
}

pub(crate) struct ClassifierN1 {
    pub frame: FrameIdentity,
    pub(crate) identity: Arc<()>,
    numeric: RingSlice,
    pub remap: Option<RingSlice>,
    pub count: RingSlice,
    /// Real unique resources, in native ordinal order, with normalized ranges.
    pub textures: Vec<Access>,
    /// Same native ordinal as textures. A participating cube must never be
    /// treated as absent or packed into a 2D array, even on a shared backing.
    pub view_types: Vec<Option<vk::ImageViewType>>,
}
impl ClassifierN1 {
    /// Call only after all selected shader/resource capability admission. Each
    /// Some entry is a coherent snapshot for the same sorted-light ordinal as
    /// the numeric upload. Source-absent entries remain zero, not descriptor0.
    pub(crate) fn upload(
        ring: &mut FrameRing,
        uploads: &uploads::LightUploads,
        texture0: &[Option<(Access, Option<vk::ImageViewType>)>],
        numeric_rows: &[NumericLightN1],
    ) -> Result<Self> {
        let frame = uploads.frame;
        let numeric = uploads
            .numeric
            .as_ref()
            .context("CS124 N1 needs the retained numeric publication")?;
        ensure!(
            texture0.len() <= 384
                && if texture0.is_empty() { numeric.range >= 512 && numeric.range % 512 == 0 }
                   else { numeric.range == texture0.len() as u64 * 512 },
            "CS124 numeric/remap namespace differs"
        );
        let mut textures: Vec<Access> = Vec::new();
        let mut view_types = Vec::new();
        let mut keys = Vec::new();
        let rows = remap_rows(numeric_rows, texture0, |(source, shape)| {
            source.validate(frame)?;
            let Access::Image {
                publication,
                binding:
                    NativeBinding::Image {
                        image,
                        view,
                        range,
                        lease,
                        ..
                    },
                stage,
                access,
                layout,
                reads_old,
                ..
            } = source
            else {
                bail!("CS124 texture0 must be a leased sampled image");
            };
            ensure!(
                // Light textures are shared by PS344 and CS124 (COMPUTE|FRAGMENT);
                // CS124 needs compute coverage, as `Access::covers` checks.
                stage.contains(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    && *access == vk::AccessFlags2::SHADER_SAMPLED_READ
                    && *layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                    && *reads_old,
                "CS124 texture0 sampling contract differs"
            );
            use ash::vk::Handle;
            let key = (
                publication.generation,
                image.as_raw(),
                view.as_raw(),
                range.aspect_mask.as_raw(),
                range.base_mip_level,
                range.level_count,
                range.base_array_layer,
                range.layer_count,
            );
            let index = if let Some(i) = keys.iter().position(|k| k == &key) {
                ensure!(view_types[i] == *shape, "one native texture identity has competing view types");
                ensure!(
                    Arc::ptr_eq(textures[i].lease(), lease),
                    "one native texture identity has competing leases"
                );
                i
            } else {
                keys.push(key);
                textures.push(source.clone());
                view_types.push(*shape);
                textures.len() - 1
            };
            Ok(u32::try_from(index + 1)?)
        })?;
        let n = u32::try_from(textures.len())?;
        let bytes = stage_transform::cs124_n1::remap_bytes(&rows, n)?;
        let remap = if textures.is_empty() { None }
            else { Some(ring.write(&bytes, bytes.len() as u64)?) };
        let count = ring.write(&n.to_le_bytes(), 4)?;
        Ok(Self {
            frame,
            numeric: numeric.clone(),
            identity: Arc::new(()),
            remap,
            count,
            textures,
            view_types,
        })
    }
    /// The sorted 738C9838 numeric publication CS124 binds at `USER[2]+0xB0`.
    pub(crate) fn numeric(&self) -> &RingSlice {
        &self.numeric
    }
    pub(crate) fn array_proof(&self, binding: u32) -> SampledArrayProof {
        SampledArrayProof {
            stage: 0,
            binding,
            count: self.count.clone(),
            ordered_views: self
                .textures
                .iter()
                .map(|a| match a {
                    Access::Image {
                        binding: NativeBinding::Image { view, .. },
                        ..
                    } => *view,
                    _ => unreachable!("constructed image list"),
                })
                .collect(),
        }
    }
    pub(super) fn validate(
        &self,
        pipeline: &SelectedPipeline,
        updates: &[StageBindings<'_>],
        proofs: &[SampledArrayProof],
    ) -> Result<()> {
        let stage = updates.first().context("CS124 requires compute bindings")?;
        ensure!(updates.len() == 1, "CS124 stage count differs");
        let descriptors = pipeline.descriptors(0);
        let mut spans = vec![(sv_shader::ResourcePath::user(2, 0xb0), &self.numeric, 512)];
        if !self.textures.is_empty() {
            spans.push((stage_transform::cs124_n1::remap_path(), self.remap.as_ref().context("missing actual remap")?, 12));
        }
        for (path, slice, stride) in spans {
            let d = descriptors
                .iter()
                .find(|d| d.source == path && d.kind == sv_shader::DescKind::StorageBuffer)
                .context("CS124 transformed numeric/remap reflection missing")?;
            let b = stage
                .bindings
                .iter()
                .find(|b| b.binding == d.binding && b.source == path)
                .context("CS124 numerical/remap binding missing")?;
            ensure!(
                matches!(b.resource,Resource::Buffer(info) if info.buffer==slice.buffer && info.offset==slice.offset && info.range==slice.range)
                    && Arc::ptr_eq(&b.lease, &slice.lease),
                "CS124 numeric/remap binding is not this sorted publication"
            );
            let name = format!("buffer_stride_{}", d.binding);
            let f = pipeline
                .push_layout(0)
                .field(&name)
                .context("CS124 stride push missing")?;
            ensure!(
                f.dwords == 1 && stage.push.get(f.at as usize) == Some(&stride),
                "CS124 numerical/remap stride must be512/12"
            );
        }
        if self.textures.is_empty() {
            ensure!(
                proofs.is_empty()
                    && descriptors.iter().all(|d| !matches!(
                        d.detail,
                        sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                            | sv_shader::BindingDetail::RuntimeSampledImageCount { .. }
                    )),
                "CS124 without participating textures must use the proved no-array variant"
            );
            ensure!(
                pipeline
                    .numeric_identity
                    .iter()
                    .any(|k| k.source.family == 5
                        && k.source.ordinal == 124
                        && k.remap_transform == stage_transform::cs124_n1::TEXTURELESS_VERSION
                        && k.sampled_array_capacity == 0),
                "CS124 textureless pipeline identity missing"
            );
            return Ok(());
        }
        let d = descriptors
            .iter()
            .find(|d| {
                matches!(
                    d.detail,
                    sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                )
            })
            .context("CS124 transformed native sampled table missing")?;
        let actual: Vec<_> = stage
            .bindings
            .iter()
            .filter(|b| b.binding == d.binding && b.source == d.source)
            .collect();
        ensure!(
            actual.len() == self.textures.len(),
            "CS124 table shape differs from source remap"
        );
        for (b, a) in actual.into_iter().zip(&self.textures) {
            ensure!(
                a.covers(b, d, vk::PipelineStageFlags2::COMPUTE_SHADER),
                "CS124 native ordinal uses a different view/range/publication"
            );
        }
        ensure!(
            proofs.len() == 1
                && proofs[0].stage == 0
                && proofs[0].binding == d.binding
                && proofs[0].count.buffer == self.count.buffer
                && proofs[0].count.offset == self.count.offset
                && proofs[0].count.range == 4
                && Arc::ptr_eq(&proofs[0].count.lease, &self.count.lease),
            "CS124 count proof does not belong to this remap"
        );
        ensure!(
            pipeline
                .numeric_identity
                .iter()
                .any(|k| k.source.family == 5
                    && k.source.ordinal == 124
                    && k.remap_transform == stage_transform::cs124_n1::VERSION
                    && k.sampled_array_capacity == self.textures.len() as u32),
            "CS124 N1 pipeline identity differs from resource table"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: u32) -> NumericLightN1 {
        let mut words = [u32::MAX; 12];
        words[6] = (kind << 30) | 0x3fff_ffff;
        NumericLightN1 {
            words_00_2f: words,
            scalar_30_u8: 0,
            words_34_4b: [0; 6],
            scalar_4c_u8: 0,
            words_50_5f: [0; 4],
            scalar_60_u8: 0,
            words_64_1ff: [0; 103],
        }
    }

    #[test]
    fn only_type_one_reaches_texture_admission_including_active_cubes() -> Result<()> {
        let rows = [0, 1, 2, 3].map(row);
        let cube = vk::ImageViewType::CUBE;
        let mut visited = Vec::new();
        let remap = remap_rows(&rows, &[Some(cube); 4], |shape| {
            visited.push(*shape);
            Ok(1)
        })?;
        assert_eq!(visited, [cube]);
        assert_eq!(remap.iter().map(|r| r.texture0_plus_one).collect::<Vec<_>>(), [0, 1, 0, 0]);
        Ok(())
    }

    #[test]
    fn mixed_sorted_rows_keep_holes_and_assign_ordinals_in_active_order() -> Result<()> {
        let rows = [3, 1, 2, 1, 0, 1, 1].map(row);
        let textures = [Some(7), Some(9), Some(8), None, Some(9), Some(7), Some(9)];
        let mut unique = Vec::new();
        let remap = remap_rows(&rows, &textures, |texture| {
            if !unique.contains(texture) {
                unique.push(*texture);
            }
            Ok(unique.iter().position(|t| t == texture).unwrap() as u32 + 1)
        })?;
        assert_eq!(unique, [9, 7]);
        let bytes = stage_transform::cs124_n1::remap_bytes(&remap, 2)?;
        let expected = [0u32, 1, 0, 0, 0, 2, 1]
            .into_iter()
            .flat_map(|ordinal| [ordinal, 0, 0])
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        assert_eq!(bytes, expected);
        Ok(())
    }

    #[test]
    fn count_mismatch_fails_before_interning() {
        let rows = [row(1), row(2)];
        let textures = [Some(1), Some(2)];
        assert!(remap_rows(&rows, &textures[..1], |_| unreachable!()).is_err());
        assert!(remap_rows(&rows[..1], &textures, |_| unreachable!()).is_err());
    }
}
