//! The host supplies selected same-generation SceneInput from its list pipeline and
//! polls for completion even when the current frame has no selected RT consumers.
//! No title-global constants, renderer mirror, scene loader or title-pointer cache.
use anyhow::{Context, Result, ensure};
use ash::{Instance, Device, vk};
use std::collections::VecDeque;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration, GenerationStatus};
use sv_rt::{native_rt_scene::{self as scene, RecordedScene, SceneInput, SceneLease},
    startup_rt_scene::{Completion, GeometryKey, Registry, SceneKey}};
use sv_vkcore::{vk_device::EnabledShaderFeatures, vk_upload_ring::UploadQueue};

pub use sv_rt::native_rt_scene::collect_selected;

pub struct NativeRtScene {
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
        features: EnabledShaderFeatures, max_frames: usize) -> Result<Self> {
        let caps = features.require_ray_tracing()?;
        let mut registry = unsafe { Registry::new(instance, physical, device, caps, Completion::External, max_frames)? };
        registry.set_work_budget(14, 64 << 20)?;
        Ok(Self { registry, pending: None, submitted: VecDeque::new(), serial: 0, max_frames })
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
                    // The exact frame lease was already retained BEFORE submission in record().
                    let resources = pending.snapshot().resources;
                    let result = unsafe { pending.submitted(&mut self.registry, serial, |_| Ok(())) };
                    if let Err((error, pending)) = result {
                        self.pending = Some((key, pending));
                        return Err(error);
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
                    self.submitted.pop_front();
                }
                GenerationStatus::Recording | GenerationStatus::Pending => break,
                GenerationStatus::Aborted => anyhow::bail!("submitted RT receipt became aborted; completion unknown"),
            }
        }
        self.registry.collect()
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
        let pending = unsafe { scene::record(&mut self.registry, key, recording.command_buffer(), upload, input, stages)? };
        let snapshot = pending.snapshot();
        // Attach while the recording is active, not after queue submission.
        if let Err(error) = commands.retain(recording.key(), snapshot.resources.clone()) {
            // Preserve resources until caller aborts/resolves this recording even on retain failure.
            self.pending = Some((recording.key(), pending));
            return Err(error);
        }
        self.pending = Some((recording.key(), pending));
        Ok(snapshot)
    }

    /// Record immutable model builds independently of the visible instance list.
    /// No TLAS or trace lease exists until the instance producer finishes.
    /// # Safety
    /// The upload queue and recording must be the same ordered renderer queue.
    pub(crate) unsafe fn record_models(&mut self, commands: &mut FrameCommands, upload: &mut UploadQueue,
        key: SceneKey, geometries: &[sv_rt::startup_rt_scene::Geometry<'_>])
        -> Result<sv_rt::startup_rt_scene::Bottoms> {
        self.poll(commands)?;
        ensure!(self.pending.is_none(), "RT scene already recorded before model builds");
        ensure!(self.submitted.len() < self.max_frames, "RT shared-completion frame budget occupied");
        let recording = commands.active().context("RT model build outside a frame")?;
        unsafe { self.registry.record_required_bottoms(key, recording.command_buffer(), upload, geometries) }
    }

    /// Acquire the scene and its resources together for a consumer in the same recording.
    /// A pending scene can outlive that recording until poll observes submission or abort.
    pub fn acquire(&self, commands: &FrameCommands) -> Result<SceneLease> {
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
