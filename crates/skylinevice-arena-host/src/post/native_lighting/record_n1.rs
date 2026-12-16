//! Frame-local N1 classifier remap. The source texture identity is resolved
//! before heap arithmetic by the CPU producer. No console word enters this API.
use super::super::interface::LightResourceRemap;
use super::*;
use crate::startup_deferred_tiled_vk::SampledArrayProof;
use sv_prim::bind_tables::{FrameRing, RingSlice};

pub(crate) struct ClassifierN1 {
    pub frame: FrameIdentity,
    pub(crate) identity: Arc<()>,
    numeric: RingSlice,
    pub remap: Option<RingSlice>,
    pub count: RingSlice,
    /// Real unique resources, in native ordinal order, with normalized ranges.
    pub textures: Vec<Access>,
    /// Same native ordinal as textures. A cube must never be treated as
    /// absent or packed into a 2D array, even when it shares the backing.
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
        let mut rows = Vec::with_capacity(texture0.len());
        for source in texture0 {
            let ordinal = if let Some((source, shape)) = source {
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
                u32::try_from(index + 1)?
            } else {
                0
            };
            // Only texture0 is read by this selected stage. Other resource
            // namespaces remain owned by the CPU batch, not reinterpreted here.
            rows.push(LightResourceRemap {
                texture0_plus_one: ordinal,
                texture1_plus_one: 0,
                resource2_plus_one: 0,
            });
        }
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
                "all-source-absent CS124 must use the proved no-array variant"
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
