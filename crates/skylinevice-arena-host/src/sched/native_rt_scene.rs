//! The host supplies selected same-generation SceneInput from its list pipeline and
//! polls for completion even when the current frame has no selected RT consumers.
//! No title-global constants, renderer mirror, scene loader or title-pointer cache.
use anyhow::{Context, Result, ensure};
use ash::{Instance, Device, vk};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration, GenerationStatus};
use sv_rt::{native_rt_scene::{self as scene, RecordedScene, SceneInput, SceneLease},
    startup_rt_scene::{Bottoms, Completion, GeometryKey, Registry, SceneInstance, SceneKey}};
use sv_vkcore::{vk_device::EnabledShaderFeatures, vk_upload_ring::UploadQueue};

pub use sv_rt::native_rt_scene::collect_selected;

// Foreign loggers share stderr without Rust's lock. Format the entire line
// before writing so a guest diagnostic cannot split the individual fields.
fn write_receipt(line: String) {
    use std::io::Write;
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// Range 41 only orders build resources. It cannot bind an unfinished hit table.
pub(crate) struct BuildLease {
    pub(crate) instance_count: u32,
    pub(crate) resources: scene::Lease,
}

/// 064137D0 orders every selected scene in range 41. Keep the indexed builds
/// alive together, with each scene's trace view private to its own registry.
pub(crate) fn combine_builds(builds: Vec<(usize, BuildLease)>) -> Result<BuildLease> {
    ensure!(!builds.is_empty(), "RT range 41 has no scene builds");
    let mut seen = BTreeSet::new();
    let mut instance_count = 0u32;
    for (index, build) in &builds {
        ensure!(seen.insert(*index), "duplicate RT scene {index} in range 41");
        ensure!(build.instance_count != 0, "RT scene {index} has no instances");
        instance_count = instance_count.checked_add(build.instance_count)
            .context("RT range 41 instance count overflow")?;
    }
    Ok(BuildLease { instance_count, resources: Arc::new(builds) })
}

pub struct NativeRtScene {
    scene_index: usize,
    trace_receipts: bool,
    primary_only: bool,
    registry: Registry,
    pending: Option<(FrameGeneration, RecordedScene)>,
    submitted: VecDeque<(u64, FrameGeneration, scene::Lease)>,
    serial: u64,
    max_frames: usize,
}
impl NativeRtScene {
    /// Call only after native device creation; feature refusal precedes all producer reads.
    /// # Safety
    /// Logical device, physical device, instance and negotiated features match. Same ordered
    /// queue serves upload/build/trace. Owner drops after device-idle and before device destruction.
    pub unsafe fn new(instance: &Instance, physical: vk::PhysicalDevice, device: &Device,
        features: EnabledShaderFeatures, max_frames: usize, scene_index: usize) -> Result<Self> {
        let caps = features.require_ray_tracing()?;
        let mut registry = unsafe { Registry::new(instance, physical, device, caps, Completion::External, max_frames)? };
        registry.set_work_budget(14, 64 << 20)?;
        let trace_receipts = std::env::var_os("SKYLINEVICE_DIAG_RT_RECEIPTS").as_deref() == Some(std::ffi::OsStr::new("1"));
        Ok(Self { scene_index, trace_receipts, registry, primary_only: false, pending: None, submitted: VecDeque::new(), serial: 0, max_frames })
    }

    /// Poll every frame, including while RT is not selected. Unknown/failed receipt is an error,
    /// never synthesized retirement. FrameCommands owns every submitted resource lease.
    pub fn poll(&mut self, commands: &mut FrameCommands) -> Result<()> {
        if let Some((key, _)) = self.pending.as_ref() {
            match commands.generation_status(*key)? {
                GenerationStatus::Recording => return Ok(()),
                GenerationStatus::Aborted => { self.pending.take(); },
                GenerationStatus::Pending | GenerationStatus::Retired => {
                    let serial = self.serial.checked_add(1).context("RT serial exhausted")?;
                    let (key, pending) = self.pending.take().context("missing RT pending frame")?;
                    // The exact frame lease was already retained before submission.
                    let resources = pending.snapshot().resources;
                    let result = unsafe { pending.submitted(&mut self.registry, serial, |_| Ok(())) };
                    if let Err((error, pending)) = result {
                        self.pending = Some((key, pending));
                        return Err(error);
                    }
                    if self.trace_receipts {
                        write_receipt(format!("SkylineVice RT submitted scene={} serial={serial} frame={key:?}\n", self.scene_index));
                    }
                    self.serial = serial;
                    self.submitted.push_back((serial, key, resources));
                }
            }
        }
        while let Some((serial, key)) = self.submitted.front().map(|(serial, key, _)| (*serial, *key)) {
            match commands.generation_status(key)? {
                GenerationStatus::Retired => {
                    self.registry.set_completed(serial);
                    if self.trace_receipts {
                        write_receipt(format!("SkylineVice RT retired scene={} serial={serial} frame={key:?}\n", self.scene_index));
                    }
                    self.submitted.pop_front();
                }
                GenerationStatus::Recording | GenerationStatus::Pending => break,
                GenerationStatus::Aborted => anyhow::bail!("submitted RT receipt became aborted; completion unknown"),
            }
        }
        self.registry.collect()
    }

    /// Drop BLAS of geometries no frame referenced for `RT_IDLE_FRAMES` frames (live2z: 9k BLAS,
    /// model builds use fresh per-frame snapshot keys (rt_model_build `generation`), so nothing older
    /// than the frames in flight is reused; reusing keys across frames lost the device in live3c;
    /// 2.4 GB, never evicted; `Registry::evict_idle` had no live caller). In-flight frames keep
    /// what they reference; the BLAS is destroyed when the last holder retires.
    fn evict_idle_frames(&mut self, now: u64) {
        const RT_IDLE_FRAMES: u64 = 2;
        let dropped = self.registry.evict_idle(now, RT_IDLE_FRAMES);
        if dropped != 0 {
            sv_core::startup_guard_log::observe_once("RT idle BLAS evicted", 0, || {
                format!("{dropped} idle geometries evicted at frame {now} (idle > {RT_IDLE_FRAMES})")
            });
        }
    }

    /// Record after native list snapshot collection, before selected RT consumers. All consumers
    /// must use the returned SceneLease only with this exact native recording generation.
    /// # Safety
    /// Queue/command/upload Registry contract applies; reset/discard command on any error.
    pub unsafe fn record(&mut self, commands: &mut FrameCommands, upload: &mut UploadQueue,
        key: SceneKey, input: &SceneInput, stages: vk::PipelineStageFlags2) -> Result<SceneLease> {
        self.poll(commands)?;
        ensure!(self.pending.is_none(), "RT scene already recorded in unresolved recording");
        ensure!(self.submitted.len() < self.max_frames, "RT shared-completion frame budget occupied");
        let recording = commands.active().context("RT needs active native recording")?;
        self.evict_idle_frames(key.frame);
        let pending = unsafe { scene::record(&mut self.registry, key, recording.command_buffer(), upload, input, stages)? };
        self.primary_only = false;
        self.retain_scene(commands, recording.key(), pending)
    }

    fn retain_scene(&mut self, commands: &mut FrameCommands, key: FrameGeneration,
        pending: RecordedScene) -> Result<SceneLease> {
        let snapshot = pending.snapshot();
        // Keep ownership until poll observes the caller's abort even if retain fails.
        self.pending = Some((key, pending));
        commands.retain(key, snapshot.resources.clone())?;
        Ok(snapshot)
    }

    /// Record immutable model builds independently of the visible instance list.
    /// No TLAS or trace lease exists until the instance producer finishes.
    /// # Safety
    /// The upload queue and recording must be the same ordered renderer queue.
    pub(crate) unsafe fn record_models(&mut self, commands: &mut FrameCommands, upload: &mut UploadQueue,
        key: SceneKey, geometries: &[sv_rt::startup_rt_scene::Geometry<'_>])
        -> Result<Bottoms> {
        self.poll(commands)?;
        ensure!(self.pending.is_none(), "RT scene already recorded before model builds");
        ensure!(self.submitted.len() < self.max_frames, "RT shared-completion frame budget occupied");
        let recording = commands.active().context("RT model build outside a frame")?;
        self.evict_idle_frames(key.frame);
        unsafe { self.registry.record_required_bottoms(key, recording.command_buffer(), upload, geometries) }
    }

    /// Complete a primary model list for acquire_build(). Trace access stays closed.
    /// # Safety
    /// Use the same active recording and ordered upload queue as record_models.
    /// The recording already owns the bottom lease. Discard it on any error.
    pub(crate) unsafe fn finish_models(&mut self, commands: &mut FrameCommands, upload: &mut UploadQueue,
        bottoms: Bottoms, instances: &[SceneInstance], stages: vk::PipelineStageFlags2) -> Result<()> {
        ensure!(self.pending.is_none(), "RT scene already recorded before model completion");
        let recording = commands.active().context("RT model completion outside a frame")?;
        let pending = unsafe {
            scene::finish_models(&mut self.registry, bottoms, recording.command_buffer(), upload, instances, stages)?
        };
        self.primary_only = true;
        let snapshot = self.retain_scene(commands, recording.key(), pending)?;
        ensure!(snapshot.view.instance_count as usize == instances.len(), "RT required scene omitted instances");
        Ok(())
    }

    /// Acquire the scene and its resources together for a consumer in the same recording.
    /// A pending scene can outlive that recording until poll observes submission or abort.
    pub fn acquire(&self, commands: &FrameCommands) -> Result<SceneLease> {
        ensure!(!self.primary_only, "RT trace requires layer and hit bindings");
        self.snapshot(commands)
    }

    pub(crate) fn acquire_build(&self, commands: &FrameCommands) -> Result<BuildLease> {
        let snapshot = self.snapshot(commands)?;
        Ok(BuildLease { instance_count: snapshot.view.instance_count, resources: snapshot.resources })
    }

    fn snapshot(&self, commands: &FrameCommands) -> Result<SceneLease> {
        let recording = commands.active().context("RT scene consumer needs active native recording")?;
        let (key, pending) = self.pending.as_ref().context("no RT scene recorded for active frame")?;
        ensure!(recording.key() == *key, "RT scene belongs to a different recording generation");
        Ok(pending.snapshot())
    }

    pub fn evict(&mut self, key: GeometryKey) { self.registry.evict(key); }
    pub fn evict_idle(&mut self, now: u64, idle: u64) -> usize { self.registry.evict_idle(now, idle) }
    pub fn geometry_count(&self) -> usize { self.registry.geometry_count() }
    /// Withdraw producers at scene teardown; frame leases keep accepted GPU work alive.
    pub fn clear_scene(&mut self) { self.registry.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(index: usize, instance_count: u32) -> (usize, BuildLease) {
        (index, BuildLease { instance_count, resources: Arc::new(()) })
    }

    #[test]
    fn range41_retains_each_scene_until_the_last_consumer_releases_it() -> Result<()> {
        let a = build(3, 10);
        let b = build(0, 7);
        let first = Arc::downgrade(&a.1.resources);
        let second = Arc::downgrade(&b.1.resources);
        let combined = combine_builds(vec![a, b])?;
        assert_eq!(combined.instance_count, 17);
        let recording = combined.resources.clone();
        drop(combined);
        assert!(first.upgrade().is_some() && second.upgrade().is_some());
        drop(recording);
        assert!(first.upgrade().is_none() && second.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn range41_rejects_empty_duplicate_and_overflowing_builds() {
        assert!(combine_builds(vec![]).is_err());
        assert!(combine_builds(vec![build(0, 1), build(1, 0)]).is_err());
        assert!(combine_builds(vec![build(2, 1), build(0, 1), build(2, 1)]).is_err());
        assert!(combine_builds(vec![build(1, u32::MAX), build(2, 1)]).is_err());
        assert_eq!(combine_builds(vec![build(1, u32::MAX)]).unwrap().instance_count, u32::MAX);
    }
}
