//! Context-free scene seam. The producer is injected; this module never reads title memory.
//! No second geometry registry: Prepared/Row/Raster feed the existing Registry directly.
use crate::startup_rt_baked::Prepared;
use crate::startup_rt_scene::{Bottoms, Deferred, Frame, GeometryKey, Registry, SceneInstance, SceneKey};
use crate::startup_rt_trace::RtSceneView;
use anyhow::{Result, ensure};
use ash::vk;
use std::{collections::HashMap, sync::Arc};
use sv_vkcore::{vk_device::{EnabledShaderFeatures, RayTracingCaps}, vk_upload_ring::UploadQueue};

pub type Lease = Arc<dyn Send + Sync>;

/// Capability gate MUST precede producer invocation, including symbol resolution and reads.
/// `selected` is recovered from the native pass/scene selector, never an RT-off override.
pub fn collect_selected<T>(features: EnabledShaderFeatures, selected: bool,
    producer: impl FnOnce(RayTracingCaps) -> Result<T>) -> Result<Option<T>> {
    if !selected { return Ok(None); }
    let caps = features.require_ray_tracing()?;
    producer(caps).map(Some)
}

/// The selected engine material contract. Nonopaque reference bits are not an alpha-test shader.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface { Opaque, NonOpaqueSolid, AlphaTested }

/// Owns the existing prepared output and pins its same-generation source/material publication.
/// A lease must cover CPU snapshot validity through prepare, and native resources through tracing.
pub struct SceneGeometry {
    pub prepared: Prepared,
    pub source: Lease,
    pub surface: Surface,
}

/// Collected only after `collect_selected`. Generation is allocation identity; revision is
/// content/material/mapping identity. The parent supplies actual transforms and source instance IDs.
pub struct SceneInput {
    pub geometries: Vec<SceneGeometry>,
    pub instances: Vec<SceneInstance>,
}
impl SceneInput {
    pub fn validate(&self) -> Result<()> {
        let mut keys = std::collections::HashSet::new();
        for item in &self.geometries {
            let geometry = item.prepared.geometry();
            ensure!(geometry.key.generation != 0 && geometry.revision != 0, "RT publication lacks generation/revision");
            ensure!(keys.insert(geometry.key), "duplicate RT producer geometry");
            ensure!(geometry.mutability == crate::startup_rt_scene::Mutability::Static,
                "RT deformed scene requires a shared same-generation skinning/material contract");
            ensure!(item.surface != Surface::AlphaTested,
                "RT AlphaTested material requires actual UV/texture/candidate evaluation; not implemented");
        }
        ensure!(self.instances.iter().all(|i| keys.contains(&i.geometry)), "RT instance without same-generation geometry");
        Ok(())
    }
}

/// Coherent snapshot: descriptors and their resource/producer leases are acquired together.
/// Retain a clone through every GPU consumer's shared native completion receipt.
#[derive(Clone)]
pub struct SceneLease {
    pub view: RtSceneView,
    pub resources: Lease,
}

/// A recorded scene cannot publish a BLAS into Registry until actual submit is confirmed.
/// Caller must reset/discard an aborted command buffer before dropping this token.
pub struct RecordedScene {
    frame: Frame,
    snapshot: SceneLease,
}
impl RecordedScene {
    fn from_frame(frame: Frame) -> Self {
        let trace = frame.trace();
        let mut view = RtSceneView::from_parts(frame.key().frame, trace.tlas, trace.instances, trace.geometries);
        view.instance_count = frame.stats().instances;
        let snapshot = SceneLease { view, resources: frame.lease() };
        Self { frame, snapshot }
    }

    /// Consumer copies this whole value into its recording's completion leases, not only view.
    pub fn snapshot(&self) -> SceneLease { self.snapshot.clone() }
    pub fn deferred(&self) -> &Deferred { self.frame.deferred() }
    pub fn stats(&self) -> crate::startup_rt_scene::FrameStats { self.frame.stats() }

    /// # Safety
    /// Actual submit succeeded on Registry's ordered queue. `serial` is its strictly increasing
    /// last-use receipt covering build AND final trace consumer. `retain` attaches resources to
    /// that receipt (including on an error); never interpret unknown status as abort/retired.
    /// On retention error this token is returned so resources cannot be accidentally released.
    pub unsafe fn submitted(self, registry: &mut Registry, serial: u64,
        retain: impl FnOnce(Lease) -> Result<()>) -> Result<(), (anyhow::Error, Self)> {
        if let Err(error) = retain(self.snapshot.resources.clone()) { return Err((error, self)); }
        unsafe { registry.commit(self.frame, serial) };
        Ok(())
    }
}

/// # Safety
/// Registry::record queue/command/upload contract applies. Scene input is a coherent snapshot
/// from the selected producer; discard the command buffer on any record error.
pub unsafe fn record(registry: &mut Registry, key: SceneKey, command: vk::CommandBuffer,
    upload: &mut UploadQueue, input: &SceneInput, stages: vk::PipelineStageFlags2) -> Result<RecordedScene> {
    input.validate()?;
    let geometries: Vec<_> = input.geometries.iter().map(|g| g.prepared.geometry()).collect();
    let leases: HashMap<GeometryKey, Lease> = input.geometries.iter()
        .map(|g| (g.prepared.geometry().key, g.source.clone())).collect();
    let frame = unsafe { registry.record_leased(key, command, upload, &geometries, &input.instances, stages, &leases)? };
    Ok(RecordedScene::from_frame(frame))
}

fn require_complete_models(deferred: &Deferred) -> Result<()> {
    ensure!(deferred.geometries.is_empty() && deferred.instances == 0,
        "RT required scene deferred {} geometries and {} instances", deferred.geometries.len(), deferred.instances);
    Ok(())
}

/// Finish a required model batch. Refuse deferred BLAS before recording the TLAS,
/// including replacements that would otherwise keep tracing an older revision.
/// # Safety
/// The caller retains the bottom lease on the original recording, uses that same
/// command and upload queue, and discards the recording on error.
pub unsafe fn finish_models(registry: &mut Registry, bottoms: Bottoms, command: vk::CommandBuffer,
    upload: &mut UploadQueue, instances: &[SceneInstance], stages: vk::PipelineStageFlags2) -> Result<RecordedScene> {
    require_complete_models(bottoms.deferred())?;
    let frame = unsafe { registry.finish_bottoms(bottoms, command, upload, instances, stages)? };
    Ok(RecordedScene::from_frame(frame))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn required_models_reject_deferred_replacements_and_omissions() {
        let mut deferred = Deferred::default();
        require_complete_models(&deferred).unwrap();
        deferred.geometries.push(GeometryKey { object: 1, generation: 1 });
        assert!(require_complete_models(&deferred).is_err());
        deferred.geometries.clear();
        deferred.instances = 1;
        assert!(require_complete_models(&deferred).is_err());
    }

    #[test]
    fn unselected_does_not_invoke_or_read_producer() {
        assert!(collect_selected(EnabledShaderFeatures::default(), false, |_| -> Result<()> {
            panic!("unselected producer read title scene")
        }).unwrap().is_none());
    }
    #[test]
    fn unsupported_selected_refuses_before_producer_read() {
        let result = collect_selected(EnabledShaderFeatures::default(), true, |_| -> Result<()> {
            panic!("unsupported device read title scene")
        });
        assert!(format!("{:#}", result.unwrap_err()).contains("ray tracing is unavailable"));
    }
    #[test]
    fn alpha_tested_is_a_named_refusal() {
        use crate::startup_rt_baked::tests as data;
        let (vertices, indices) = data::quad_bytes();
        let rasters = [data::raster(&vertices, &indices)];
        let packed = data::packed_quad();
        let maps = [crate::startup_rt_baked::PrimitiveMap { raster_geometry: 0, index_triples: &data::MAP }];
        let prepared = crate::startup_rt_baked::prepare_bvh4(&data::row(&rasters, &packed), &maps).unwrap();
        let input = SceneInput { geometries: vec![SceneGeometry { prepared, source: Arc::new(()), surface: Surface::AlphaTested }], instances: vec![] };
        assert!(input.validate().unwrap_err().to_string().contains("AlphaTested"));
    }
}
