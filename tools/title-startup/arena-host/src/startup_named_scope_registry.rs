//! Engine-owned identities for named completion scopes (not the strand-mesh registry).
//!
//! A slot number is stable only for its claim; every lookup also validates the
//! registry and slot generation. Unlink blocks new users. The slot is not
//! reusable until FrameCommands releases the last recording/submission lease.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use crate::startup_frame_commands::{
    FrameCommands, FrameGeneration, RecordingFrame, SubmittedFrame,
};

pub(crate) const NAMED_SLOT_COUNT: usize = 128;
static NEXT_REGISTRY: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SlotId(u8);

impl SlotId {
    pub(crate) fn index(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ScopeHandle {
    registry: u64,
    slot: SlotId,
    generation: u64,
}

impl ScopeHandle {
    pub(crate) fn slot(self) -> SlotId {
        self.slot
    }

    pub(crate) fn generation(self) -> u64 {
        self.generation
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ScopeKey {
    pub(crate) hash: u32,
    pub(crate) kind: u8,
    pub(crate) policy: u8,
}

struct Scope {
    key: ScopeKey,
    _backing: Arc<dyn Send + Sync>,
}

#[derive(Default)]
enum SlotState {
    #[default]
    Vacant,
    Live(Arc<Scope>),
    Unlinked(Weak<Scope>),
}

#[derive(Default)]
struct Slot {
    generation: u64,
    state: SlotState,
}

pub(crate) struct NamedScopeRegistry {
    id: u64,
    slots: [Slot; NAMED_SLOT_COUNT],
}

impl NamedScopeRegistry {
    pub(crate) fn new() -> Result<Self> {
        let id = NEXT_REGISTRY
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .ok()
            .context("named scope registry IDs exhausted")?;
        Ok(Self {
            id,
            slots: std::array::from_fn(|_| Slot::default()),
        })
    }

    /// Claims the lowest reusable ID. Hashes are report metadata, not owner IDs.
    pub(crate) fn claim(
        &mut self,
        key: ScopeKey,
        backing: Arc<dyn Send + Sync>,
    ) -> Result<ScopeHandle> {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let reusable = match &slot.state {
                SlotState::Vacant => true,
                SlotState::Live(_) => false,
                SlotState::Unlinked(lease) => lease.strong_count() == 0,
            };
            if !reusable {
                continue;
            }
            // Permanently quarantine an exhausted generation rather than wrapping.
            let Some(generation) = slot.generation.checked_add(1) else {
                continue;
            };
            slot.generation = generation;
            slot.state = SlotState::Live(Arc::new(Scope {
                key,
                _backing: backing,
            }));
            return Ok(ScopeHandle {
                registry: self.id,
                slot: SlotId(index as u8),
                generation,
            });
        }
        bail!("no reusable named completion slots")
    }

    pub(crate) fn key(&self, handle: ScopeHandle) -> Result<ScopeKey> {
        Ok(self.live(handle)?.key)
    }

    /// A guest-owned CPU shell can be destroyed only when nothing retains its scope.
    /// Call under the same owner lock used to acquire recording leases.
    pub(crate) fn ensure_quiescent(&self, handle: ScopeHandle) -> Result<()> {
        ensure!(
            Arc::strong_count(self.live(handle)?) == 1,
            "named scope is still leased"
        );
        Ok(())
    }

    /// Invalidate lookups immediately, but leave the ID unavailable while leased.
    pub(crate) fn unlink(&mut self, handle: ScopeHandle) -> Result<()> {
        let lease = Arc::downgrade(self.live(handle)?);
        self.slots[usize::from(handle.slot.0)].state = SlotState::Unlinked(lease);
        Ok(())
    }

    fn live(&self, handle: ScopeHandle) -> Result<&Arc<Scope>> {
        ensure!(handle.registry == self.id, "foreign named scope handle");
        let slot = &self.slots[usize::from(handle.slot.0)];
        ensure!(
            slot.generation == handle.generation,
            "stale named scope handle"
        );
        match &slot.state {
            SlotState::Live(scope) => Ok(scope),
            SlotState::Vacant | SlotState::Unlinked(_) => bail!("named scope is not linked"),
        }
    }
}

// Independent timeline per release: no dependency on signal ordering between
// different frames/queues, and a submitted point can fan out to multiple waits.
const RELEASE_VALUE: u64 = 1;

struct Timeline {
    device: Device,
    semaphore: vk::Semaphore,
}

impl Timeline {
    unsafe fn new(device: &Device) -> Result<Self> {
        let mut ty =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        let info = vk::SemaphoreCreateInfo::default().push_next(&mut ty);
        let semaphore = unsafe { device.create_semaphore(&info, None) }
            .context("create named scope timeline")?;
        Ok(Self {
            device: device.clone(),
            semaphore,
        })
    }
}

impl Drop for Timeline {
    fn drop(&mut self) {
        // Every submitted signal and wait retained an Arc with its own fence.
        unsafe { self.device.destroy_semaphore(self.semaphore, None) };
    }
}

struct PendingRelease {
    scope: ScopeHandle,
    key: ScopeKey,
    timeline: Arc<Timeline>,
}

/// Minted only by successful queue submission, not by staging a release.
#[derive(Clone)]
pub(crate) struct ReleasePoint {
    release: SubmittedFrame,
    scope: ScopeHandle,
    key: ScopeKey,
    timeline: Arc<Timeline>,
}

struct PendingWait {
    point: ReleasePoint,
    stage: vk::PipelineStageFlags,
}

#[derive(Clone, Copy)]
pub(crate) struct SubmitWait {
    pub(crate) semaphore: vk::Semaphore,
    /// Ignored by Vulkan for binary semaphores (use zero).
    pub(crate) value: u64,
    pub(crate) stage: vk::PipelineStageFlags,
}

#[derive(Clone, Copy)]
pub(crate) struct SubmitSignal {
    pub(crate) semaphore: vk::Semaphore,
    /// Ignored by Vulkan for binary semaphores (use zero).
    pub(crate) value: u64,
}

/// Named dependencies for exactly one FrameCommands recording. This is a
/// submission-boundary primitive, not an intra-command-buffer barrier or a
/// translation of unverified title branches. Callers must choose the actual
/// producer, consumer stage, and submission cut; queue-family ownership and
/// layout transitions remain with the engine resource owner.
#[must_use = "dropping a named recording aborts it"]
pub(crate) struct NamedRecording<'a> {
    commands: &'a mut FrameCommands,
    frame: RecordingFrame,
    releases: Vec<PendingRelease>,
    waits: Vec<PendingWait>,
}

impl<'a> NamedRecording<'a> {
    /// Attach to the current recording. Dropping the wrapper without a submit
    /// discards the recording so raw submission cannot bypass the staged sync.
    ///
    /// # Safety
    /// All host use of the command buffer must be synchronized, including at
    /// drop/unwind, when this wrapper can reset it.
    pub(crate) unsafe fn attach(commands: &'a mut FrameCommands) -> Result<Self> {
        let frame = commands
            .active()
            .context("no active frame for named scopes")?;
        Ok(Self {
            commands,
            frame,
            releases: Vec::new(),
            waits: Vec::new(),
        })
    }

    pub(crate) fn recording(&self) -> RecordingFrame {
        self.frame
    }

    /// Hold a scope used by this recording even when no named semaphore is needed.
    pub(crate) fn retain_scope(
        &mut self,
        registry: &NamedScopeRegistry,
        scope: ScopeHandle,
    ) -> Result<()> {
        self.commands
            .retain(self.frame.key(), registry.live(scope)?.clone())
    }

    /// Stage a single release for this scope at the end of this submission.
    ///
    /// # Safety
    /// `device` is the frame owner's device with timeline semaphores enabled.
    /// Keep it alive through all FrameCommands leases and ReleasePoint copies.
    pub(crate) unsafe fn release(
        &mut self,
        registry: &NamedScopeRegistry,
        scope: ScopeHandle,
        device: &Device,
    ) -> Result<()> {
        ensure!(
            !self.releases.iter().any(|entry| entry.scope == scope),
            "scope already released in this recording"
        );
        let key = registry.key(scope)?;
        let timeline = Arc::new(unsafe { Timeline::new(device)? });
        self.retain_scope(registry, scope)?;
        self.commands.retain(self.frame.key(), timeline.clone())?;
        self.releases.push(PendingRelease {
            scope,
            key,
            timeline,
        });
        Ok(())
    }

    /// Stage a wait against an exact, previously submitted release. The scope
    /// must still be live; a numeric slot match after reuse is insufficient.
    pub(crate) fn wait(
        &mut self,
        registry: &NamedScopeRegistry,
        point: &ReleasePoint,
        stage: vk::PipelineStageFlags,
    ) -> Result<()> {
        ensure!(!stage.is_empty(), "named scope wait needs a consumer stage");
        self.retain_scope(registry, point.scope)?;
        if let Some(wait) = self
            .waits
            .iter_mut()
            .find(|wait| Arc::ptr_eq(&wait.point.timeline, &point.timeline))
        {
            wait.stage |= stage;
            return Ok(());
        }
        self.commands
            .retain(self.frame.key(), point.timeline.clone())?;
        self.waits.push(PendingWait {
            point: point.clone(),
            stage,
        });
        Ok(())
    }

    pub(crate) fn abort(self) -> Result<()> {
        // SAFETY: synchronization with all host recorders is required by attach.
        unsafe { self.commands.abort(self.frame.key()) }
    }

    /// Submit the recorded native waits/signals with the actual frame fence.
    /// Optional external synchronization is merged rather than replacing it.
    ///
    /// # Safety
    /// Follow FrameCommands::submit requirements. All semaphores must belong to
    /// the frame device, stages must be supported by its queue, and external
    /// semaphores must remain live with valid dependencies through completion.
    pub(crate) unsafe fn submit(
        mut self,
        extra_waits: &[SubmitWait],
        extra_signals: &[SubmitSignal],
    ) -> Result<SubmittedNamedFrame> {
        let mut waits = extra_waits.to_vec();
        waits.extend(self.waits.iter().map(|wait| SubmitWait {
            semaphore: wait.point.timeline.semaphore,
            value: RELEASE_VALUE,
            stage: wait.stage,
        }));
        let mut signals = extra_signals.to_vec();
        signals.extend(self.releases.iter().map(|release| SubmitSignal {
            semaphore: release.timeline.semaphore,
            value: RELEASE_VALUE,
        }));
        let wait_sems: Vec<_> = waits.iter().map(|wait| wait.semaphore).collect();
        let wait_stages: Vec<_> = waits.iter().map(|wait| wait.stage).collect();
        let wait_values: Vec<_> = waits.iter().map(|wait| wait.value).collect();
        let signal_sems: Vec<_> = signals.iter().map(|signal| signal.semaphore).collect();
        let signal_values: Vec<_> = signals.iter().map(|signal| signal.value).collect();
        for sems in [&wait_sems, &signal_sems] {
            for (index, semaphore) in sems.iter().enumerate() {
                ensure!(
                    *semaphore != vk::Semaphore::null() && !sems[..index].contains(semaphore),
                    "null or duplicate submit semaphore"
                );
            }
        }
        ensure!(
            wait_stages.iter().all(|stage| !stage.is_empty()),
            "empty submit wait stage"
        );
        let mut timeline = vk::TimelineSemaphoreSubmitInfo::default()
            .wait_semaphore_values(&wait_values)
            .signal_semaphore_values(&signal_values);
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&wait_sems)
            .wait_dst_stage_mask(&wait_stages)
            .signal_semaphores(&signal_sems)
            .push_next(&mut timeline);
        let receipt = unsafe { self.commands.submit(self.frame.key(), submit)? };
        let releases = self
            .releases
            .drain(..)
            .map(|pending| ReleasePoint {
                release: receipt,
                scope: pending.scope,
                key: pending.key,
                timeline: pending.timeline,
            })
            .collect();
        let waits = self
            .waits
            .drain(..)
            .map(|wait| SelectedWait {
                scope: wait.point.scope,
                key: wait.point.key,
                release_frame: wait.point.release.key(),
            })
            .collect();
        Ok(SubmittedNamedFrame {
            receipt,
            releases,
            waits,
        })
    }
}

impl Drop for NamedRecording<'_> {
    fn drop(&mut self) {
        if self.commands.active().map(RecordingFrame::key) == Some(self.frame.key()) {
            // SAFETY: attach guarantees synchronized access through drop.
            // Reset failure poisons FrameCommands and leaves its leases intact.
            let _ = unsafe { self.commands.abort(self.frame.key()) };
        }
    }
}

struct SelectedWait {
    scope: ScopeHandle,
    key: ScopeKey,
    release_frame: FrameGeneration,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UseKind {
    Release,
    Wait,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CompletionReport {
    pub(crate) scope: ScopeHandle,
    pub(crate) key: ScopeKey,
    pub(crate) selected_frame: FrameGeneration,
    pub(crate) release_frame: FrameGeneration,
    pub(crate) use_kind: UseKind,
    /// Completion of the selected frame's use, not merely of the release source.
    pub(crate) complete: bool,
}

/// A frozen per-frame selection. The metadata survives unlink or slot reuse;
/// keeping reports or release points does not pin the registry slot itself.
pub(crate) struct SubmittedNamedFrame {
    receipt: SubmittedFrame,
    releases: Vec<ReleasePoint>,
    waits: Vec<SelectedWait>,
}

impl SubmittedNamedFrame {
    pub(crate) fn receipt(&self) -> SubmittedFrame {
        self.receipt
    }

    pub(crate) fn release_point(&self, scope: ScopeHandle) -> Option<&ReleasePoint> {
        self.releases.iter().find(|point| point.scope == scope)
    }

    /// Poll the real submitted receipt. A foreign command owner returns an error.
    pub(crate) fn report(&self, commands: &mut FrameCommands) -> Result<Vec<CompletionReport>> {
        let complete = commands.is_complete(self.receipt)?;
        let selected_frame = self.receipt.key();
        Ok(self
            .releases
            .iter()
            .map(|entry| CompletionReport {
                scope: entry.scope,
                key: entry.key,
                selected_frame,
                release_frame: selected_frame,
                use_kind: UseKind::Release,
                complete,
            })
            .chain(self.waits.iter().map(|entry| CompletionReport {
                scope: entry.scope,
                key: entry.key,
                selected_frame,
                release_frame: entry.release_frame,
                use_kind: UseKind::Wait,
                complete,
            }))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::{Entry, Instance};

    struct Gpu {
        _entry: Entry,
        instance: Instance,
        device: Option<Device>,
        family: u32,
    }

    impl Gpu {
        fn new() -> Result<Self> {
            unsafe {
                let entry = Entry::load()?;
                let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
                let instance = entry.create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )?;
                let mut gpu = Self {
                    _entry: entry,
                    instance,
                    device: None,
                    family: 0,
                };
                let (physical, family) = gpu
                    .instance
                    .enumerate_physical_devices()?
                    .into_iter()
                    .find_map(|p| {
                        let mut timeline = vk::PhysicalDeviceTimelineSemaphoreFeatures::default();
                        let mut features =
                            vk::PhysicalDeviceFeatures2::default().push_next(&mut timeline);
                        gpu.instance.get_physical_device_features2(p, &mut features);
                        if timeline.timeline_semaphore == vk::FALSE
                            || gpu.instance.get_physical_device_properties(p).api_version
                                < vk::API_VERSION_1_2
                        {
                            return None;
                        }
                        let family = gpu
                            .instance
                            .get_physical_device_queue_family_properties(p)
                            .iter()
                            .position(|q| {
                                q.queue_count > 0
                                    && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                            })?;
                        Some((p, family as u32))
                    })
                    .context(
                        "named scope probe needs Vulkan 1.2 graphics and timeline semaphores",
                    )?;
                gpu.family = family;
                let queues = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&[1.0])];
                let mut timeline =
                    vk::PhysicalDeviceTimelineSemaphoreFeatures::default().timeline_semaphore(true);
                gpu.device = Some(
                    gpu.instance.create_device(
                        physical,
                        &vk::DeviceCreateInfo::default()
                            .queue_create_infos(&queues)
                            .push_next(&mut timeline),
                        None,
                    )?,
                );
                Ok(gpu)
            }
        }
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    #[test]
    fn release_receipt_does_not_retire_a_waiting_consumer() -> Result<()> {
        let gpu = Gpu::new()?;
        let device = gpu.device.as_ref().unwrap();
        let queue = unsafe { device.get_device_queue(gpu.family, 0) };
        let gate = unsafe { Timeline::new(device)? };
        let mut frames = unsafe { FrameCommands::new(device, queue, gpu.family)? };
        let mut registry = NamedScopeRegistry::new()?;
        let key = ScopeKey {
            hash: 0x825c49f7,
            kind: 1,
            policy: 2,
        };
        let backing = Arc::new(());
        let weak = Arc::downgrade(&backing);
        let scope = registry.claim(key, backing)?;
        frames.begin(0)?.context("release frame")?;
        let mut release = unsafe { NamedRecording::attach(&mut frames)? };
        unsafe { release.release(&registry, scope, device)? };
        let producer = unsafe { release.submit(&[], &[])? };
        let point = producer
            .release_point(scope)
            .context("submitted release point")?;

        frames.begin(1)?.context("wait frame")?;
        let mut wait = unsafe { NamedRecording::attach(&mut frames)? };
        wait.wait(&registry, point, vk::PipelineStageFlags::ALL_COMMANDS)?;
        wait.wait(&registry, point, vk::PipelineStageFlags::TRANSFER)?;
        let consumer = unsafe {
            wait.submit(
                &[SubmitWait {
                    semaphore: gate.semaphore,
                    value: 1,
                    stage: vk::PipelineStageFlags::ALL_COMMANDS,
                }],
                &[],
            )?
        };
        let blocked = (|| -> Result<()> {
            ensure!(registry.ensure_quiescent(scope).is_err());
            registry.unlink(scope)?;
            ensure!(frames.wait_complete(producer.receipt(), 5_000_000_000)?);
            let signaled = unsafe { device.get_semaphore_counter_value(point.timeline.semaphore)? };
            ensure!(signaled == RELEASE_VALUE);
            let reports = producer.report(&mut frames)?;
            ensure!(reports[0].key == key && reports[0].complete);
            let reports = consumer.report(&mut frames)?;
            ensure!(reports.len() == 1);
            ensure!(reports[0].release_frame == producer.receipt().key());
            ensure!(reports[0].selected_frame == consumer.receipt().key());
            ensure!(reports[0].use_kind == UseKind::Wait && !reports[0].complete);
            ensure!(weak.upgrade().is_some());
            let next = registry.claim(key, Arc::new(()))?;
            ensure!(next.slot() != scope.slot());
            Ok(())
        })();
        unsafe {
            device.signal_semaphore(
                &vk::SemaphoreSignalInfo::default()
                    .semaphore(gate.semaphore)
                    .value(1),
            )?
        };
        blocked?;
        ensure!(frames.wait_complete(consumer.receipt(), 5_000_000_000)?);
        assert!(consumer.report(&mut frames)?[0].complete);
        assert!(weak.upgrade().is_none());
        let next = registry.claim(ScopeKey { hash: 42, ..key }, Arc::new(()))?;
        assert_eq!(next.slot(), scope.slot());
        assert_eq!(producer.report(&mut frames)?[0].key, key);
        frames.begin(2)?.context("replacement frame")?;
        let mut replacement = unsafe { NamedRecording::attach(&mut frames)? };
        assert!(
            replacement
                .wait(&registry, point, vk::PipelineStageFlags::ALL_COMMANDS)
                .is_err()
        );
        replacement.abort()?;
        Ok(())
    }

    #[test]
    fn abort_unpins_an_unlinked_recording_without_a_release_receipt() -> Result<()> {
        let gpu = Gpu::new()?;
        let device = gpu.device.as_ref().unwrap();
        let queue = unsafe { device.get_device_queue(gpu.family, 0) };
        let mut frames = unsafe { FrameCommands::new(device, queue, gpu.family)? };
        let mut registry = NamedScopeRegistry::new()?;
        let key = ScopeKey {
            hash: 0xb3eeca53,
            kind: 2,
            policy: 1,
        };
        let scope = registry.claim(key, Arc::new(()))?;
        let mut other = NamedScopeRegistry::new()?;
        other.claim(key, Arc::new(()))?;
        assert!(other.key(scope).is_err());
        frames.begin(0)?.context("abort frame")?;
        let mut rec = unsafe { NamedRecording::attach(&mut frames)? };
        unsafe { rec.release(&registry, scope, device)? };
        assert!(registry.ensure_quiescent(scope).is_err());
        registry.unlink(scope)?;
        assert_ne!(registry.claim(key, Arc::new(()))?.slot(), scope.slot());
        rec.abort()?;
        assert!(frames.active().is_none());
        let replacement = registry.claim(key, Arc::new(()))?;
        assert_eq!(replacement.slot(), scope.slot());
        assert!(replacement.generation() > scope.generation());
        Ok(())
    }

    #[test]
    fn slot_ids_are_bounded_and_reuse_invalidates_the_old_handle() -> anyhow::Result<()> {
        let mut registry = NamedScopeRegistry::new()?;
        let owner = std::sync::Arc::new(());
        let mut handles = Vec::new();
        for index in 0..128 {
            let handle = registry.claim(
                ScopeKey {
                    hash: index,
                    kind: 2,
                    policy: 1,
                },
                owner.clone(),
            )?;
            assert_eq!(u32::from(handle.slot().index()), index);
            handles.push(handle);
        }
        assert!(
            registry
                .claim(
                    ScopeKey {
                        hash: 0,
                        kind: 2,
                        policy: 1
                    },
                    owner.clone()
                )
                .is_err()
        );
        let old = handles[63];
        registry.unlink(old)?;
        let new = registry.claim(
            ScopeKey {
                hash: 0,
                kind: 2,
                policy: 1,
            },
            owner,
        )?;
        assert_eq!(old.slot(), new.slot());
        assert_ne!(old, new);
        assert!(registry.unlink(old).is_err());
        assert_eq!(registry.key(new)?.hash, 0);
        Ok(())
    }
}
