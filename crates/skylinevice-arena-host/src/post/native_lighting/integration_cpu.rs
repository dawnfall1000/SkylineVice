//! The CPU producer and the selected GPU owners share this one immutable payload.
//! No address relookup, console descriptor or second resource registry is involved.
use super::interface::{FrameIdentity, PreparedLightBatch, SelectedPass};
use super::light_numeric::Camera;
use super::light_resources::{ResourceDomain, ResourceLease};
use super::record::{self, Access, Publication};
use super::stage_transform::NumericVisibility;
use super::worklists::{self, LightHistory, PreparedWorklist, SortedGather};
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::bind_tables::{FrameRing, RingSlice};

/// The AS service keeps its own typed representation. It is never cast to an image.
#[derive(Clone)]
pub(crate) struct AccelerationInput {
    pub publication: Publication,
    pub path: super::interface::RayPath,
    pub completion: sv_frame::FrameGeneration,
    pub lease: Lease,
}
#[derive(Clone)]
pub(crate) enum LightResource {
    Sampled(Access),
    Acceleration(AccelerationInput),
}

pub(crate) struct CpuPayload {
    pub batch: PreparedLightBatch<ResourceLease<LightResource>, ()>,
    pub camera: Camera,
    pub scene_resource_identity: u64,
    pub uploads: record::uploads::LightUploads,
    pub classifier: Option<record::n1::ClassifierN1>,
}
/// Noncloneable history is kept OUTSIDE the retained GPU payload.
pub(crate) struct CpuFrame {
    pub payload: Arc<CpuPayload>,
    pub history: PreparedWorklist,
}

fn sampled(resource: &ResourceLease<LightResource>, frame: FrameIdentity) -> Result<Access> {
    ensure!(
        resource.domain == ResourceDomain::SampledView,
        "texture0/1 is not a sampled view"
    );
    let LightResource::Sampled(access) = &resource.native else {
        anyhow::bail!("sampled source carries an acceleration owner")
    };
    access.validate(frame)?;
    ensure!(
        matches!(access, Access::Image { publication, .. } if publication.generation == resource.publication),
        "CPU source resource and sampled acquisition have different content publications"
    );
    Ok(access.clone())
}

fn validate_resources(
    batch: &PreparedLightBatch<ResourceLease<LightResource>, PreparedWorklist>,
    scene_resource_identity: u64,
) -> Result<()> {
    for r in &batch.resources {
        for texture in [&r.texture0, &r.texture1].into_iter().flatten() {
            sampled(texture, batch.frame)?;
        }
        if let Some(resource) = &r.resource2 {
            let provenance = resource
                .resource2
                .context("resource2 lacks scene provenance")?;
            ensure!(
                provenance.scene_identity == scene_resource_identity
                    && scene_resource_identity != 0
                    && provenance.scene_publication != 0,
                "resource2 is from another scene row/publication"
            );
            match (&resource.native, resource.domain) {
                (LightResource::Acceleration(a), ResourceDomain::AccelerationPointer16) => {
                    ensure!(
                        a.publication.frame == batch.frame
                            && a.publication.generation == resource.publication
                            && a.path != super::interface::RayPath::OffByTitle,
                        "resource2 acceleration publication/path differs"
                    );
                }
                (LightResource::Sampled(a), ResourceDomain::SampledT32) => {
                    a.validate(batch.frame)?;
                    ensure!(
                        matches!(a, Access::Image { publication, .. } if publication.generation == resource.publication),
                        "proved T32 resource has another publication"
                    );
                }
                _ => anyhow::bail!("resource2 native owner disagrees with proved source domain"),
            }
        }
    }
    Ok(())
}

pub(crate) fn camera_equal(a: Camera, b: Camera) -> bool {
    a.axis.map(f32::to_bits) == b.axis.map(f32::to_bits)
        && a.origin.map(f32::to_bits) == b.origin.map(f32::to_bits)
}

/// Ordinary nonempty/private path; an empty classifier must instead supply its
/// real retained source owner through prepare_cpu_with_existing.
pub(crate) fn prepare_cpu(
    frame: FrameIdentity, camera: Camera, scene_resource_identity: u64,
    gather: SortedGather<LightResource>, history: &LightHistory,
    actual_readers: Vec<SelectedPass>, visibility: NumericVisibility, ring: &mut FrameRing,
) -> Result<CpuFrame> {
    prepare_cpu_with_existing(frame, camera, scene_resource_identity, gather, history,
        actual_readers, visibility, ring, None)
}

/// `gather` comes from gather_and_sort under ProducerBorrow's real exclusion.
/// The complete actual selected reader set is frozen before uploading N1.
/// This does not publish shared bindings or mutate history.
pub(crate) fn prepare_cpu_with_existing(
    frame: FrameIdentity,
    camera: Camera,
    scene_resource_identity: u64,
    gather: SortedGather<LightResource>,
    history: &LightHistory,
    actual_readers: Vec<SelectedPass>,
    visibility: NumericVisibility,
    ring: &mut FrameRing,
    existing: Option<record::uploads::ExistingNumeric>,
) -> Result<CpuFrame> {
    ensure!(
        frame == gather.frame && camera_equal(camera, gather.camera),
        "CPU gather does not belong to selected world camera/scene/frame"
    );
    let batch = worklists::prepare_batch(gather, history, actual_readers)
        .map_err(|e| anyhow::anyhow!("lighting CPU producer: {e:?}"))?;
    validate_resources(&batch, scene_resource_identity)?;
    let mut uploads = record::uploads::upload(ring, &batch, &batch.consumer_manifest, visibility)?;
    if let Some(existing) = existing {
        uploads.retain_empty_numeric(batch.numeric.len(), existing)?;
    }
    let classifier = if batch
        .consumer_manifest
        .iter()
        .any(|p| p.stages.iter().any(|s| (s.family, s.ordinal) == (5, 124)))
    {
        let textures = batch
            .resources
            .iter()
            .map(|r| r.texture0.as_ref().map(|r| sampled(r, frame).map(|a| (a, None))).transpose())
            .collect::<Result<Vec<_>>>()?;
        Some(record::n1::ClassifierN1::upload(ring, &uploads, &textures, &batch.numeric)?)
    } else {
        None
    };
    let PreparedLightBatch {
        frame,
        title_light_ids,
        numeric,
        resources,
        depth_bins_and_footer,
        flags_a,
        flags_b,
        proxies,
        max_depth_bits,
        consumer_manifest,
        history,
    } = batch;
    Ok(CpuFrame {
        history,
        payload: Arc::new(CpuPayload {
            camera,
            scene_resource_identity,
            batch: PreparedLightBatch {
                frame,
                title_light_ids,
                numeric,
                resources,
                depth_bins_and_footer,
                flags_a,
                flags_b,
                proxies,
                max_depth_bits,
                consumer_manifest,
                history: (),
            },
            uploads,
            classifier,
        }),
    })
}

/// Exact range AND ownership, not handle/stride equality alone.
pub(crate) fn buffer_is_slice(
    binding: &crate::startup_deferred_tiled_vk::Binding,
    slice: &RingSlice,
) -> bool {
    matches!(binding.resource, crate::startup_deferred_tiled_vk::Resource::Buffer(info)
        if info.buffer == slice.buffer && info.offset == slice.offset && info.range == slice.range)
        && Arc::ptr_eq(&binding.lease, &slice.lease)
}

pub(crate) fn require_buffer(
    bindings: &[crate::startup_deferred_tiled_vk::Binding],
    path: &sv_shader::ResourcePath,
    slice: &RingSlice,
) -> Result<()> {
    let matching: Vec<_> = bindings.iter().filter(|b| &b.source == path).collect();
    ensure!(
        matching.len() == 1 && buffer_is_slice(matching[0], slice),
        "selected reader {} does not consume this CPU upload/range/lease",
        path.key()
    );
    Ok(())
}

/// A texel view is opaque. Its buffer/range/view facts come from the same unsafe
/// prepared-owner acquisition already required by Access, never from a handle lookup.
pub(crate) fn require_texel(
    bindings: &[crate::startup_deferred_tiled_vk::Binding],
    accesses: &[Access],
    path: &sv_shader::ResourcePath,
    slice: &RingSlice,
) -> Result<()> {
    let matching: Vec<_> = bindings.iter().filter(|b| &b.source == path).collect();
    ensure!(matching.len() == 1, "missing/duplicate selected bins view");
    let b = matching[0];
    let crate::startup_deferred_tiled_vk::Resource::Texel { view, format, .. } = b.resource else {
        anyhow::bail!("selected bins reader requires its native UINT texel view")
    };
    ensure!(format == vk::Format::R16G16_UINT && accesses.iter().any(|a| matches!(a,
        Access::Buffer { info, texel_view: Some(v), lease, .. }
        if *v == view && info.buffer == slice.buffer && info.offset == slice.offset && info.range == slice.range
            && Arc::ptr_eq(lease, &b.lease))), "bins view is not the actual0x1004 native upload");
    Ok(())
}

#[cfg(test)]
#[path = "integration_cpu_tests.rs"]
mod tests;
