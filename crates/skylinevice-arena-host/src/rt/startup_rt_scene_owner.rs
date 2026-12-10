//! The arena's native RT scene owner (docs/engine/vulkan-rt/design.md sections 4 and 6).
//!
//! One `RtSceneResources` lives in `ArenaResources` and exists only when the device negotiated
//! ray tracing (`EnabledShaderFeatures::require_ray_tracing`). It owns the `sv_rt` registry
//! (BLAS, TLAS, their lifetime), the producer-side collector and the lane table, and records
//! one scene per frame into the frame's command buffer.
//!
//! Lifetime and deferred destruction. The registry runs with `Completion::External`: the frame
//! owner's recording receipts (`FrameGeneration` status) are the clock.
//! - A recorded frame is held until the next visit learns what became of its recording:
//!   submitted -> `Registry::commit` (its new BLAS become the registered ones); discarded ->
//!   dropped without commit (the BLAS are rebuilt, nothing half-built is ever registered).
//! - Each committed frame's lease (TLAS, storage, instance/attribute/build-input buffers,
//!   scratch, every referenced BLAS) is kept here until its recording's fence has signalled.
//!   An evicted or replaced BLAS is therefore destroyed only after the last frame that used it.
//! - `retire` runs with the device idle and drops everything before the device goes away.
//!
//! Consumers (slice b). The frame's TLAS and attribute tables are published as an `RtSceneView`
//! (`sv_rt::startup_rt_scene_publish`, registered with `startup_rt_trace::set_scene`) from the
//! RT stage that recorded them until the next visit of the stage; consumers bind them in the
//! same recording, which the lease above covers. The opt-in `RT-DBG` view
//! (`startup_rt_debug_view`, `SKYLINEVICE_RT_DEBUG_TRACE=1`) is the first consumer.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, OnceLock};

use anyhow::{Context as _, Result};
use ash::vk;
use sv_frame::FrameGeneration;
use sv_rt::startup_rt_scene::{Completion, Frame, FrameStats, GeometryKey, Registry, SceneKey};
use sv_rt::startup_rt_scene_collect::{FrameLedger, OwnedGeometry, Receipt, RtInstanceRecord, RtLaneTable, SceneCollector};
use sv_rt::startup_rt_scene_publish::PublishedScene;

use crate::startup_rt_debug_view::DebugView;
use crate::startup_rt_scene_read::{ProducerGeometry, SceneRecord};
use crate::vk_device::DeviceServices;

/// Frame slots of the frame owner plus the one being recorded.
const MAX_FRAMES_IN_FLIGHT: usize = 4;
/// The upload ring takes 32 copies per batch; a frame stages two per new BLAS and three for the
/// instance and attribute buffers, so at most 14 BLAS builds fit one frame. The rest is deferred.
const MAX_BLAS_OPS_PER_FRAME: usize = 14;
const MAX_SCRATCH_BYTES: u64 = 64 << 20;
/// A geometry not referenced for this many recorded frames is evicted (until the engine's
/// drawable-release site is wired, design O3).
const IDLE_EVICT_FRAMES: u64 = 600;

/// The view consumers of the current frame read. One per process: `startup_rt_trace::set_scene`
/// holds the same object from the first owner creation on.
static PUBLISHED: OnceLock<Arc<PublishedScene>> = OnceLock::new();

fn published() -> &'static Arc<PublishedScene> {
    PUBLISHED.get_or_init(|| {
        let scene = Arc::new(PublishedScene::default());
        sv_rt::startup_rt_trace::set_scene(Some(scene.clone()));
        scene
    })
}

/// The RT stage did not record a scene for this frame: consumers see no scene. Does nothing
/// (and creates nothing) when no owner ever existed.
pub(crate) fn unpublish() {
    if let Some(scene) = PUBLISHED.get() {
        scene.clear();
    }
}

/// What one visit of the RT stage did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Recorded {
    /// BLAS work and the frame's TLAS were recorded into the frame's command buffer.
    Scene(FrameStats),
    /// This recording already holds this frame's scene (a second RT job in the same frame).
    AlreadyRecorded,
}

pub(crate) struct RtSceneResources {
    registry: Registry,
    collector: SceneCollector,
    lanes: RtLaneTable,
    ledger: FrameLedger<FrameGeneration, Frame>,
    /// Leases of committed frames by ledger serial, dropped when the serial completes.
    leases: VecDeque<(u64, Arc<dyn Send + Sync>)>,
    /// Owned copies of producer geometry by engine object, with the producer revision they hold.
    sources: HashMap<u64, (u64, Arc<OwnedGeometry>)>,
    frame: u64,
    log: bool,
    /// `RT-DBG`, only when `SKYLINEVICE_RT_DEBUG_TRACE=1`.
    debug: Option<DebugView>,
}

impl RtSceneResources {
    /// # Safety
    /// `services` is the live renderer device; the returned owner is retired before it.
    pub(crate) unsafe fn create(services: &DeviceServices) -> Result<Self> {
        let caps = services.enabled_shader_features.require_ray_tracing()?;
        let mut registry = unsafe {
            Registry::new(
                &services.owner.instance,
                services.physical,
                &services.device,
                caps,
                Completion::External,
                MAX_FRAMES_IN_FLIGHT,
            )
        }
        .context("create native RT scene registry")?;
        registry.set_work_budget(MAX_BLAS_OPS_PER_FRAME, MAX_SCRATCH_BYTES)?;
        let log = std::env::var("SKYLINEVICE_RT_LOG").is_ok_and(|value| value.trim() == "1");
        eprintln!(
            "SkylineVice RT scene: native owner created (BLAS budget {MAX_BLAS_OPS_PER_FRAME}/frame, scratch {} MiB, TLAS rebuilt per frame)",
            MAX_SCRATCH_BYTES >> 20
        );
        // The debug view is optional: a failure to create it never costs the scene owner.
        let debug = match unsafe { DebugView::create(services) } {
            Ok(debug) => debug,
            Err(error) => {
                eprintln!("SkylineVice RT debug trace disabled: {error:#}");
                None
            }
        };
        published().clear();
        Ok(Self {
            registry,
            collector: SceneCollector::default(),
            lanes: RtLaneTable::default(),
            ledger: FrameLedger::default(),
            leases: VecDeque::new(),
            sources: HashMap::new(),
            frame: 0,
            log,
            debug,
        })
    }

    /// Recordings whose status the next `record_frame` needs (queried by the caller outside the
    /// renderer pool lock and outside the frame recording borrow).
    pub(crate) fn receipt_keys(&self) -> Vec<FrameGeneration> {
        let mut keys = self.ledger.keys();
        keys.extend(self.debug.as_ref().and_then(DebugView::receipt_key));
        keys
    }

    /// The frame recorded last, until its submission is known (slice b publishes its
    /// `Frame::trace()` to the consumers of the same frame).
    #[allow(dead_code)]
    pub(crate) fn recorded(&self) -> Option<&Frame> {
        self.ledger.recorded()
    }

    /// The owned registry input for one producer geometry, rebuilt when the producer supplied
    /// the geometry again (new revision).
    fn source(&mut self, geometry: &ProducerGeometry) -> Arc<OwnedGeometry> {
        let object = geometry.object as u64;
        let key = self.collector.key_for(object);
        if let Some((revision, owned)) = self.sources.get(&object) {
            if *revision == geometry.revision && owned.key == key {
                return owned.clone();
            }
        }
        let mut owned =
            OwnedGeometry::new_static(key, geometry.input.positions.clone(), geometry.input.triangles.clone());
        owned.revision = geometry.revision;
        let owned = Arc::new(owned);
        self.sources.insert(object, (geometry.revision, owned.clone()));
        owned
    }

    /// Applies the frame owner's receipts, then records this frame's BLAS work and TLAS into
    /// `command` (the open recording `key`).
    ///
    /// # Safety
    /// Called on the renderer worker with the renderer pool lock held; `command` is the frame's
    /// primary command buffer in the recording state, outside a rendering scope; `receipt`
    /// answers for the frame owner that owns `key`.
    pub(crate) unsafe fn record_frame(
        &mut self,
        services: &mut DeviceServices,
        command: vk::CommandBuffer,
        key: FrameGeneration,
        receipt: &dyn Fn(FrameGeneration) -> Receipt,
        scene: &SceneRecord,
        geometries: &[ProducerGeometry],
    ) -> Result<Recorded> {
        if let Some(debug) = &mut self.debug {
            debug.resolve(receipt);
        }
        let resolution = self.ledger.resolve(receipt);
        if let Some((frame, serial)) = resolution.commit {
            let lease = frame.lease();
            // SAFETY: the ledger commits only a frame whose recording was submitted, with
            // strictly increasing serials.
            unsafe { self.registry.commit(frame, serial) };
            self.leases.push_back((serial, lease));
        }
        if let Some(done) = resolution.completed {
            self.registry.set_completed(done);
            while self.leases.front().is_some_and(|(serial, _)| *serial <= done) {
                self.leases.pop_front();
            }
        }
        if resolution.abandoned {
            sv_core::startup_guard_log::observe_once("rt scene frame abandoned", 0, || {
                "a frame recording holding RT builds was discarded; its BLAS are rebuilt (logged once)".into()
            });
        }
        if resolution.busy {
            // The published view is this recording's own; it stays.
            return Ok(Recorded::AlreadyRecorded);
        }
        // The frame the published view belonged to is submitted or discarded.
        published().clear();

        self.frame += 1;
        for (lane, mode) in scene.lane_modes.iter().enumerate() {
            self.lanes.observe(scene.address as u64, lane as u32, scene.lane_capacity, *mode, self.frame);
        }
        self.collector.begin();
        for geometry in geometries {
            let owned = self.source(geometry);
            self.collector.push_geometry(owned).with_context(|| format!("{} {:#x}", geometry.what, geometry.object))?;
        }
        // Instances come from the scene queues once 063F6350's per-item logic is decoded
        // (prerequisite B1); until then the TLAS is built with no engine instances. An armed
        // debug view then places the producer geometries on its own stage.
        let stage = self.debug.as_ref().and_then(|debug| {
            let owned: Vec<Arc<OwnedGeometry>> = geometries
                .iter()
                .filter_map(|geometry| self.sources.get(&(geometry.object as u64)).map(|(_, owned)| owned.clone()))
                .collect();
            debug.stage(self.collector.instance_count(), &owned)
        });
        if let Some((items, _)) = &stage {
            for item in items {
                self.collector.push_instance(
                    item.geometry,
                    item.rows,
                    0xFF,
                    vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE,
                    0,
                    RtInstanceRecord { object: item.geometry.object, ..RtInstanceRecord::default() },
                )?;
            }
        }
        let collected = self.collector.finish();
        services.ensure_upload_ring()?;
        let upload = services.upload_ring.as_mut().context("renderer upload ring is missing")?;
        let scene_key = SceneKey {
            owner: GeometryKey { object: scene.address as u64, generation: 1 },
            frame: self.frame,
        };
        // SAFETY: caller contract; `upload` submits on the same serialized queue.
        let frame = unsafe {
            self.registry.record(
                scene_key,
                command,
                upload,
                &collected.geometries,
                collected.instances,
                vk::PipelineStageFlags2::COMPUTE_SHADER,
            )
        }?;
        let stats = frame.stats();
        let deferred = frame.deferred().geometries.len();
        let geometry_count = collected.geometries.len();
        drop(collected);
        published().publish(self.frame, frame.trace(), stats.instances);
        if let (Some(debug), Some((_, camera))) = (&mut self.debug, &stage) {
            // SAFETY: `command` is the open recording `key` outside a rendering scope (caller),
            // the TLAS build was recorded just above and left it readable at the compute stage;
            // the ledger keeps the frame's lease until `key` has executed.
            unsafe { debug.record(command, key, self.frame, frame.trace(), stats.instances, camera) };
        }
        self.ledger.set_recorded(key, frame)?;
        let evicted = self.registry.evict_idle(self.frame, IDLE_EVICT_FRAMES);
        if self.log {
            eprintln!(
                "SkylineVice RT scene frame {}: geometries {geometry_count} (built {} refit {} compacted {} reused {} deferred {deferred}), instances {}, TLAS {} B, lanes {}, registered BLAS {}, evicted {evicted}, frames in flight {}",
                self.frame,
                stats.blas_built,
                stats.blas_refit,
                stats.blas_compacted,
                stats.blas_reused,
                stats.instances,
                stats.tlas_bytes,
                self.lanes.len(),
                self.registry.geometry_count(),
                self.ledger.in_flight(),
            );
        }
        Ok(Recorded::Scene(stats))
    }

    /// Scene teardown and device retirement. The caller made the device idle, so no submitted
    /// command buffer references the dropped objects.
    pub(crate) fn retire(&mut self) {
        published().clear();
        self.debug = None;
        self.ledger.clear();
        self.leases.clear();
        self.sources.clear();
        self.registry.clear();
    }
}
