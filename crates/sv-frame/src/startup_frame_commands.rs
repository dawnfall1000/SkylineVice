use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

use crate::startup_frame_completion::{CompletionLedger, FRAME_COMPLETION_LANE, GpuStamp, with_ledger};
use crate::startup_recording_labels::{BANKS as SLOT_COUNT, RecordingLabels};

mod c3;
pub use c3::C3Slice;
mod heartbeat;
pub use heartbeat::heartbeat_snapshot;
use heartbeat::Milestone;

static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FrameGeneration {
    owner: u64,
    epoch: u32,
    slot: usize,
    generation: u64,
}

impl FrameGeneration {
    /// A recording identity no frame owner minted, for host-only unit tests of consumers that
    /// compare keys (compute-item recording checks). Never handed to a recorder.
    #[doc(hidden)]
    pub const fn synthetic(owner: u64, generation: u64) -> Self {
        Self { owner, epoch: 0, slot: 0, generation }
    }

    pub fn epoch(self) -> u32 {
        self.epoch
    }

    pub fn slot(self) -> usize {
        self.slot
    }

    pub fn generation(self) -> u64 {
        self.generation
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RecordingFrame {
    key: FrameGeneration,
    command: vk::CommandBuffer,
}

impl RecordingFrame {
    pub fn key(self) -> FrameGeneration {
        self.key
    }

    /// Valid for recording until the owner submits or aborts this generation.
    pub fn command_buffer(self) -> vk::CommandBuffer {
        self.command
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SubmittedFrame(FrameGeneration);

impl SubmittedFrame {
    pub fn key(self) -> FrameGeneration {
        self.0
    }
}

/// Outcome of one recording generation, as asked by a consumer that only kept
/// the `FrameGeneration` of the recording that encoded its producer (for
/// example a CPU readback of GPU-written bytes).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenerationStatus {
    /// Still open on the host, or only an accepted prefix has been queued.
    Recording,
    /// Final submission queued, fence not yet signalled.
    Pending,
    /// The final submission's fence signalled: every command executed.
    Retired,
    /// Discarded by `abort`: its commands never ran as a frame (an accepted
    /// prefix may have executed, its suffix did not). Never a completion.
    Aborted,
}

/// Z2: where the GPU use of one recording generation stands, for waiters on
/// any thread that only kept its `FrameGeneration` (lease holder identity).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmissionState {
    /// Open on its recording thread, or only an accepted prefix is queued:
    /// its owners are still in the slot and no final stamp exists.
    Recording,
    /// Final submission queued. `Some(stamp)`: its owners were handed to the
    /// completion ledger and release when this stamp completes. `None`: no
    /// completion stamp (owner without `enable_completion_stamps`, or the
    /// hand-off of an engine-lane submission is still in progress).
    Submitted(Option<u64>),
    /// Fence observed, aborted, slot reused, or owner dropped: holds nothing.
    Released,
}

/// Latest generation per (owner, slot). Older generations of a slot are
/// released by construction: `begin` reuses a slot only after its pending
/// fence signalled or its recording was aborted.
static SUBMISSIONS: Mutex<BTreeMap<(u64, usize), (u64, SubmissionState)>> =
    Mutex::new(BTreeMap::new());

thread_local! {
    /// Recordings open on this thread, most recent last.
    static OPEN_RECORDINGS: RefCell<Vec<FrameGeneration>> = const { RefCell::new(Vec::new()) };
}

fn record_state(frame: FrameGeneration, state: SubmissionState) {
    let mut map = SUBMISSIONS.lock().unwrap_or_else(|e| e.into_inner());
    let entry = map.entry((frame.owner, frame.slot)).or_insert((frame.generation, state));
    if entry.0 <= frame.generation {
        *entry = (frame.generation, state);
    }
}

fn forget_owner(owner: u64) {
    SUBMISSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|(known, _), _| *known != owner);
}

/// Breadcrumb command buffers of the open recordings (only populated when breadcrumbs are active).
static BREADCRUMB_COMMANDS: Mutex<Vec<(FrameGeneration, vk::CommandBuffer)>> = Mutex::new(Vec::new());

/// The primary command buffer recording `frame`, when breadcrumbs are active.
pub fn breadcrumb_command(frame: FrameGeneration) -> Option<vk::CommandBuffer> {
    if !sv_vkcore::vk_diag::active() {
        return None;
    }
    BREADCRUMB_COMMANDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(known, _)| *known == frame)
        .map(|(_, command)| *command)
}

fn open_breadcrumb(frame: FrameGeneration, command: vk::CommandBuffer) {
    if sv_vkcore::vk_diag::active() {
        let mut open = BREADCRUMB_COMMANDS.lock().unwrap_or_else(|e| e.into_inner());
        open.retain(|(known, _)| *known != frame);
        open.push((frame, command));
    }
}

fn open_recording(frame: FrameGeneration) {
    OPEN_RECORDINGS.with_borrow_mut(|open| {
        open.retain(|known| *known != frame);
        open.push(frame);
    });
}

fn close_recording(frame: FrameGeneration) {
    if sv_vkcore::vk_diag::active() {
        BREADCRUMB_COMMANDS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(known, _)| *known != frame);
    }
    OPEN_RECORDINGS.with_borrow_mut(|open| open.retain(|known| *known != frame));
}

/// The recording most recently begun or resumed on this thread and not yet
/// submitted or aborted. A lease handed out while it records names it as holder.
pub fn current_recording() -> Option<FrameGeneration> {
    OPEN_RECORDINGS.with_borrow(|open| open.last().copied())
}

/// AG2: a recording-lifetime hook (abort or queue acceptance of `frame`).
pub type RecordingHook = fn(FrameGeneration);
static RECORDING_HOOKS: Mutex<Vec<(RecordingHook, RecordingHook)>> = Mutex::new(Vec::new());

/// AG2: register `on_abort` (run after [`FrameCommands::abort`] discarded a recording, once its
/// retained owners were released) and `on_accepted` (run after the graphics queue accepted a
/// final or segment submission of the recording). Owners with recording-order state (the reader
/// image tracker's per-recording journal) restore or drop it here. Idempotent per pair.
pub fn register_recording_hooks(on_abort: RecordingHook, on_accepted: RecordingHook) {
    let mut hooks = RECORDING_HOOKS.lock().unwrap_or_else(|e| e.into_inner());
    if !hooks
        .iter()
        .any(|(abort, accepted)| std::ptr::fn_addr_eq(*abort, on_abort) && std::ptr::fn_addr_eq(*accepted, on_accepted))
    {
        hooks.push((on_abort, on_accepted));
    }
}

fn run_recording_hooks(frame: FrameGeneration, aborted: bool) {
    let hooks: Vec<(RecordingHook, RecordingHook)> =
        RECORDING_HOOKS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (on_abort, on_accepted) in hooks {
        if aborted { on_abort(frame) } else { on_accepted(frame) }
    }
}

/// Holder state of `frame`, from any thread.
pub fn submission_state(frame: FrameGeneration) -> SubmissionState {
    let map = SUBMISSIONS.lock().unwrap_or_else(|e| e.into_inner());
    match map.get(&(frame.owner, frame.slot)) {
        Some(&(generation, state)) if generation == frame.generation => state,
        _ => SubmissionState::Released,
    }
}

/// Aborted generations kept per slot. Older aborts move `abort_floor` up, and
/// every generation at or below the floor that is not known retired-by-submit
/// becomes an unknown, which refuses instead of guessing.
const ABORT_HISTORY: usize = 8;

#[derive(Default)]
struct Slot {
    command: vk::CommandBuffer,
    fence: vk::Fence,
    issued: u64,
    completed: u64,
    pending: Option<u64>,
    segment_pending: bool,
    prefix_accepted: bool,
    fence_used: bool,
    /// Completion stamp of the final submission of `issued` (Z2 hand-off).
    stamp: Option<u64>,
    retained: Vec<Arc<dyn Send + Sync>>,
    retained_ids: HashSet<usize>,
    c3: c3::C3Bank,
    /// Recent aborted generations (0 = empty).
    aborted: [u64; ABORT_HISTORY],
    /// Highest aborted generation evicted from `aborted`.
    abort_floor: u64,
}

impl Slot {
    fn retain(&mut self, lease: Arc<dyn Send + Sync>) {
        // Arc identity, not resource handle equality. The Vec pins each address until cleared.
        if self.retained_ids.insert(Arc::as_ptr(&lease).cast::<()>().addr()) {
            self.retained.push(lease);
        }
    }

    fn clear_retained(&mut self) {
        self.retained_ids.clear();
        self.retained.clear();
    }

    fn note_aborted(&mut self, generation: u64) {
        if let Some(free) = self.aborted.iter_mut().find(|g| **g == 0) {
            *free = generation;
            return;
        }
        let (index, oldest) = self
            .aborted
            .iter()
            .copied()
            .enumerate()
            .min_by_key(|&(_, g)| g)
            .expect("nonempty abort history");
        self.abort_floor = self.abort_floor.max(oldest);
        self.aborted[index] = generation;
    }
}

/// One active recording and three reusable primary graphics command buffers.
pub struct FrameCommands {
    device: Device,
    graphics_queue: vk::Queue,
    owner: u64,
    pool: vk::CommandPool,
    slots: [Slot; SLOT_COUNT],
    recording_labels: Option<Arc<RecordingLabels>>,
    c3: Option<c3::C3Config>,
    active: Option<RecordingFrame>,
    declaration_coverage: Option<crate::resource_access::CoverageScope>,
    /// Z2: final submissions signal a completion-ledger stamp and hand their
    /// retained owners to it (`enable_completion_stamps`).
    completion_stamps: bool,
    poisoned: bool,
}

impl FrameCommands {
    /// Uses the renderer's existing logical device and graphics queue.
    ///
    /// # Safety
    /// The queue must belong to this live device and the given graphics queue
    /// family. Keep the device alive through destruction of this owner and
    /// fulfill all queue dependencies before dropping it.
    pub unsafe fn new(
        device: &Device,
        graphics_queue: vk::Queue,
        graphics_family: u32,
    ) -> Result<Self> {
        ensure!(
            graphics_queue != vk::Queue::null(),
            "missing frame graphics queue"
        );
        heartbeat::configure();
        let owner = NEXT_OWNER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| anyhow::anyhow!("frame command owner IDs exhausted"))?;
        let mut frames = Self {
            device: device.clone(),
            graphics_queue,
            owner,
            pool: vk::CommandPool::null(),
            slots: std::array::from_fn(|_| Slot::default()),
            recording_labels: None,
            c3: None,
            active: None,
            declaration_coverage: None,
            completion_stamps: false,
            poisoned: false,
        };
        unsafe {
            frames.pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(graphics_family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .context("create frame command pool")?;
            let commands = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(frames.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(SLOT_COUNT as u32),
                )
                .context("allocate frame command buffers")?;
            for (slot, command) in frames.slots.iter_mut().zip(commands) {
                slot.command = command;
                slot.fence = device
                    .create_fence(&vk::FenceCreateInfo::default(), None)
                    .context("create frame completion fence")?;
            }
        }
        Ok(frames)
    }

    /// Enables native GPU-written epoch labels before the first frame begins.
    /// `properties` must describe this owner's physical device.
    ///
    /// # Safety
    /// The logical device must still be live and match `properties`.
    pub unsafe fn enable_recording_labels(
        &mut self,
        properties: &vk::PhysicalDeviceMemoryProperties,
    ) -> Result<()> {
        ensure!(self.recording_labels.is_none() && self.slots.iter().all(|slot| slot.issued == 0),
            "recording labels must be enabled once, before frame begin");
        self.recording_labels = Some(Arc::new(unsafe { RecordingLabels::new(&self.device, properties)? }));
        Ok(())
    }

    /// Z2: every final `submit` also signals a stamp on FRAME_COMPLETION_LANE
    /// (engine-lane submissions use their lane stamp), and the recording's
    /// retained owners move to the completion ledger at submit, so any thread
    /// that refreshes the ledger releases them when the GPU work completes.
    /// The slot fence stays for this owner's own slot reuse and C3 recycling.
    /// Requires the process ledger timelines on this owner's device.
    pub fn enable_completion_stamps(&mut self) -> Result<()> {
        let device = with_ledger(|ledger| Ok(ledger.timeline_device()))?;
        ensure!(
            device == Some(self.device.handle()),
            "completion timelines are not installed on this frame owner's device"
        );
        self.completion_stamps = true;
        Ok(())
    }

    /// Completion stamp the final submission of `frame` handed its owners to.
    pub fn completion_stamp(&self, frame: FrameGeneration) -> Option<u64> {
        let slot = self.slots.get(frame.slot)?;
        (frame.owner == self.owner && slot.issued == frame.generation)
            .then_some(slot.stamp)
            .flatten()
    }

    /// Poll the exact bank generation without waiting. After bank reuse the
    /// old value is no longer available. A pending/aborted frame is not proof
    /// that its epoch was published, even if a prefix may have executed.
    pub fn completed_recording_epoch(&mut self, frame: FrameGeneration) -> Result<Option<u32>> {
        ensure!(frame.owner == self.owner, "foreign frame generation");
        if self.slots.get(frame.slot).is_none_or(|slot| slot.issued != frame.generation) {
            return Ok(None);
        }
        if self.recording_labels.is_none() || self.generation_status(frame)? != GenerationStatus::Retired {
            return Ok(None);
        }
        let labels = self.recording_labels.as_ref().context("missing frame-recording label banks")?;
        let epoch = unsafe { labels.read_epoch(frame.slot) };
        ensure!(epoch == u64::from(frame.epoch), "GPU frame-recording epoch mismatch");
        Ok(Some(frame.epoch))
    }

    /// No recording or unfinished prefix may be bypassed by a title-only drain.
    pub fn require_idle_recording(&self) -> Result<()> {
        ensure!(!self.poisoned, "frame command owner has failed");
        ensure!(self.active.is_none(), "a frame is already recording");
        ensure!(self.slots.iter().all(|slot| !slot.segment_pending),
            "an accepted frame prefix is still pending");
        Ok(())
    }

    /// Begins epoch % 3. Returns None if that slot's real submission is pending.
    /// A busy slot leaves the active recording empty and consumes no generation.
    pub fn begin(&mut self, epoch: u32) -> Result<Option<RecordingFrame>> {
        self.require_idle_recording()?;
        let index = (epoch % SLOT_COUNT as u32) as usize;
        if self.slots[index].pending.is_some() && !self.retire(index, None)? {
            return Ok(None);
        }
        let slot = &mut self.slots[index];
        let generation = slot
            .issued
            .checked_add(1)
            .context("frame slot generations exhausted")?;
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        if let Err(error) = unsafe { self.device.begin_command_buffer(slot.command, &begin) } {
            self.poisoned = true;
            return Err(error).context("begin frame command buffer");
        }
        slot.issued = generation;
        slot.prefix_accepted = false;
        slot.stamp = None;
        let frame = RecordingFrame {
            key: FrameGeneration {
                owner: self.owner,
                epoch,
                slot: index,
                generation,
            },
            command: slot.command,
        };
        if let Some(labels) = &self.recording_labels {
            unsafe { labels.record_epoch(frame.command, index, epoch) };
            let lease: Arc<dyn Send + Sync> = labels.clone();
            slot.retain(lease);
        }
        self.declaration_coverage = Some(crate::resource_access::CoverageScope::begin(frame.key()));
        self.active = Some(frame);
        record_state(frame.key, SubmissionState::Recording);
        open_breadcrumb(frame.key, frame.command);
        open_recording(frame.key);
        if self.completion_stamps && crate::startup_frame_completion::ledger_lock_free() {
            // Release handed-off owners whose stamps completed since the last frame.
            if let Err(error) = crate::startup_frame_completion::refresh_completion() {
                sv_core::startup_guard_log::observe_once("frame begin completion refresh", 0, || {
                    format!("SkylineVice frame begin: completion ledger refresh failed: {error:#}")
                });
            }
        }
        Ok(Some(frame))
    }

    pub fn active(&self) -> Option<RecordingFrame> {
        self.active
    }

    /// Keep a producer's backing until the matching recording is aborted or
    /// its submission completes (its completion stamp with
    /// `enable_completion_stamps`, otherwise its own slot fence).
    pub fn retain(
        &mut self,
        frame: FrameGeneration,
        owner: Arc<dyn Send + Sync>,
    ) -> Result<()> {
        if self.active.is_none_or(|active| active.key != frame)
            && frame.owner == self.owner
            && let Some(slot) = self.slots.get(frame.slot)
            && slot.issued == frame.generation
            && (slot.pending == Some(frame.generation) || slot.completed >= frame.generation)
        {
            bail!(
                "frame owner retained after submission of {frame:?} (completion stamp {:?}): \
                 owners must be retained while the frame records",
                slot.stamp
            );
        }
        self.require_active(frame)?;
        self.slots[frame.slot].retain(owner);
        Ok(())
    }

    /// Configure recording-local C3 blocks from this owner's physical device.
    /// # Safety
    /// Both properties must come from this live device's physical device.
    pub unsafe fn enable_c3_uploads(
        &mut self, memory: vk::PhysicalDeviceMemoryProperties, limits: vk::PhysicalDeviceLimits,
    ) -> Result<()> {
        ensure!(self.c3.is_none() && self.slots.iter().all(|slot| slot.issued == 0),
            "C3 uploads must be configured before recording");
        let alignment = limits.min_uniform_buffer_offset_alignment.max(limits.min_storage_buffer_offset_alignment);
        ensure!(alignment.is_power_of_two(), "invalid C3 descriptor alignment {alignment}");
        self.c3 = Some(c3::C3Config {
            memory, alignment, max_range: u64::from(limits.max_uniform_buffer_range.min(limits.max_storage_buffer_range)),
        });
        Ok(())
    }

    pub fn upload_c3(&mut self, frame: FrameGeneration, bytes: &[u8]) -> Result<C3Slice> {
        self.require_active(frame)?;
        let cfg = self.c3.as_ref().context("missing recording C3 upload configuration")?;
        let slot = &mut self.slots[frame.slot];
        let slice = slot.c3.upload(&self.device, cfg, bytes)?;
        slot.retain(slice.lease.clone());
        Ok(slice)
    }

    /// Discards an unsubmitted recording. Its token cannot be submitted later.
    ///
    /// # Safety
    /// All host use of the command buffer, including any external recorders,
    /// must be finished and synchronized with this call.
    pub unsafe fn abort(&mut self, frame: FrameGeneration) -> Result<()> {
        let recording = self.require_active(frame)?;
        self.active = None;
        self.declaration_coverage = None;
        if let Err(error) = unsafe {
            self.device
                .reset_command_buffer(recording.command, vk::CommandBufferResetFlags::empty())
        } {
            self.poisoned = true;
            close_recording(frame);
            self.slots[frame.slot].note_aborted(frame.generation);
            // The recording never reaches the queue either way: its tracked state is restored.
            run_recording_hooks(frame, true);
            return Err(error).context("abort frame command buffer");
        }
        close_recording(frame);
        record_state(frame, SubmissionState::Released);
        let slot = &mut self.slots[frame.slot];
        slot.clear_retained();
        // Discard rather than recycle an aborted generation. An accepted prefix has already
        // been waited before an active recording can abort; external snapshots may still pin it.
        slot.c3 = c3::C3Bank::default();
        slot.note_aborted(frame.generation);
        // AG2: after the leases dropped, so an image they retired is skipped by the restore.
        run_recording_hooks(frame, true);
        Ok(())
    }

    /// Submit a prefix of this frame without issuing a final frame receipt.
    /// Keep the frame key and all retained owners live across the boundary.
    ///
    /// # Safety
    /// Same queue, command-buffer and semaphore contract as `submit`. Call
    /// `resume_segment` before allowing any producer to reuse this recorder.
    pub(crate) unsafe fn submit_segment(
        &mut self, frame: FrameGeneration, sync: vk::SubmitInfo<'_>,
    ) -> Result<()> {
        unsafe { self.queue_recording(frame, sync, true, None) }
    }

    /// Wait on the accepted prefix (bounded by the caller's watchdog), then
    /// reopen the *same* command buffer. The CPU wait also protects frame-local
    /// mapped state which the next producer may overwrite in this generation.
    /// This is deliberately separate from queue submission and its queue lock.
    pub fn resume_segment(&mut self, frame: FrameGeneration, timeout_ns: u64) -> Result<()> {
        ensure!(!self.poisoned && self.active.is_none() && frame.owner == self.owner,
            "cannot resume a foreign or active frame segment");
        let slot = &mut self.slots[frame.slot];
        ensure!(slot.issued == frame.generation && slot.segment_pending,
            "unknown frame segment");
        heartbeat::note(Milestone::ResumeWait, frame);
        unsafe {
            self.device.wait_for_fences(&[slot.fence], true, timeout_ns)
                .context("wait for accepted graphics command prefix")?;
        }
        heartbeat::note(Milestone::ResumeFence, frame);
        slot.segment_pending = false;
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        if let Err(error) = unsafe { self.device.begin_command_buffer(slot.command, &begin) } {
            self.poisoned = true;
            self.declaration_coverage = None;
            return Err(error).context("reopen primary command buffer after prefix");
        }
        // Execution completion protects host reuse. The new GPU command buffer
        // still needs a memory dependency on same-queue writes in the prefix.
        let barriers = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
        unsafe {
            self.device.cmd_pipeline_barrier2(slot.command,
                &vk::DependencyInfo::default().memory_barriers(&barriers));
        }
        self.active = Some(RecordingFrame { key: frame, command: slot.command });
        open_breadcrumb(frame, slot.command);
        open_recording(frame);
        heartbeat::note(Milestone::Resumed, frame);
        Ok(())
    }

    pub fn segment_pending(&self, frame: FrameGeneration) -> bool {
        frame.owner == self.owner && self.slots[frame.slot].issued == frame.generation
            && self.slots[frame.slot].segment_pending
    }

    /// An accepted prefix may have side effects even if its suffix is aborted.
    pub fn has_accepted_prefix(&self, frame: FrameGeneration) -> bool {
        frame.owner == self.owner && self.slots[frame.slot].issued == frame.generation
            && self.slots[frame.slot].prefix_accepted
    }

    /// Ends and submits exactly the active primary command buffer. The caller
    /// supplies the wait semaphores, stage masks, signals and optional pNext.
    ///
    /// # Safety
    /// Serialize every host access to the graphics queue and command buffer.
    /// Finish all rendering scopes and satisfy Vulkan submission, semaphore,
    /// pNext and resource lifetime rules. Retain external submitted resources
    /// through GPU completion, or register them with `retain`.
    ///
    /// With `enable_completion_stamps` the same `vkQueueSubmit` carries a
    /// second, command-free batch that signals the FRAME_COMPLETION_LANE
    /// timeline value: a semaphore signal of `vkQueueSubmit` covers every
    /// command earlier in submission order, so the stamp completes with this
    /// recording. The recording's owners then move to that stamp. Must not be
    /// called with the completion ledger held (`submit_engine_lane` uses
    /// `submit_unstamped` + `hand_off`).
    pub unsafe fn submit(
        &mut self,
        frame: FrameGeneration,
        sync: vk::SubmitInfo<'_>,
    ) -> Result<SubmittedFrame> {
        if !self.completion_stamps {
            unsafe { self.queue_recording(frame, sync, false, None) }?;
            return Ok(SubmittedFrame(frame));
        }
        // The ledger mutex is not reentrant: a caller already inside it must
        // use submit_unstamped + hand_off with its own stamp.
        ensure!(
            crate::startup_frame_completion::ledger_lock_free(),
            "stamped frame submit of {frame:?} inside the completion ledger lock"
        );
        with_ledger(|ledger| {
            let (stamp, ()) = ledger.submit_gpu_next(FRAME_COMPLETION_LANE, |stamp| unsafe {
                self.queue_recording(frame, sync, false, Some(stamp))
            })?;
            self.hand_off(ledger, frame, stamp.stamp);
            Ok(SubmittedFrame(frame))
        })
    }

    /// Final submission whose completion stamp the caller signals in `sync`
    /// (an engine lane). Follow with `hand_off` under the same ledger lock.
    ///
    /// # Safety
    /// As `submit`.
    pub(crate) unsafe fn submit_unstamped(
        &mut self,
        frame: FrameGeneration,
        sync: vk::SubmitInfo<'_>,
    ) -> Result<SubmittedFrame> {
        unsafe { self.queue_recording(frame, sync, false, None) }?;
        Ok(SubmittedFrame(frame))
    }

    /// Z2 step 2: move the final submission's retained owners to `stamp`. The
    /// slot keeps no second strong reference; `refresh_completion` on any
    /// thread drops them once the stamp completes. Only if the ledger cannot
    /// take them (unknown stamp, failed timeline read) do they stay on the
    /// slot fence, logged once; the submission itself already succeeded.
    pub(crate) fn hand_off(&mut self, ledger: &mut CompletionLedger, frame: FrameGeneration, stamp: u64) {
        let slot = &mut self.slots[frame.slot];
        if frame.owner != self.owner
            || slot.issued != frame.generation
            || slot.pending != Some(frame.generation)
        {
            sv_core::startup_guard_log::observe_once("frame owner hand-off", frame.generation, || {
                format!("SkylineVice frame hand-off of {frame:?} to stamp {stamp:#x} has no matching final submission")
            });
            return;
        }
        slot.stamp = Some(stamp);
        slot.retained_ids.clear();
        let owners = std::mem::take(&mut slot.retained);
        match ledger.retain_all(stamp, owners) {
            Ok(()) => record_state(frame, SubmissionState::Submitted(Some(stamp))),
            Err((owners, error)) => {
                sv_core::startup_guard_log::observe_once("frame owner hand-off refused", stamp, || {
                    format!("SkylineVice frame {frame:?}: completion ledger refused stamp {stamp:#x} ({error:#}); its {} owner(s) stay on the slot fence", owners.len())
                });
                for owner in owners {
                    slot.retain(owner);
                }
            }
        }
    }

    unsafe fn queue_recording(
        &mut self, frame: FrameGeneration, mut sync: vk::SubmitInfo<'_>, segment: bool,
        completion: Option<GpuStamp>,
    ) -> Result<()> {
        heartbeat::note(if segment { Milestone::SegmentEnter } else { Milestone::FinalEnter }, frame);
        let recording = self.require_active(frame)?;
        ensure!(sync.command_buffer_count == 0, "frame submit accepts synchronization only");
        // Opt-in GPU timestamps: report the earlier frames that have completed.
        sv_vkcore::vk_diag::report_timestamps();
        let slot = &mut self.slots[frame.slot];
        let submitted = unsafe {
            (|| -> Result<()> {
                sv_vkcore::vk_diag::mark(
                    recording.command,
                    sv_vkcore::vk_diag::Crumb {
                        label: if segment { "frame segment submit" } else { "frame submit" },
                        va: 0,
                        invocation: 0,
                        frame_generation: frame.generation,
                        phase: sv_vkcore::vk_diag::Phase::Submit,
                    },
                );
                self.device
                    .end_command_buffer(recording.command)
                    .context("end frame command buffer")?;
                if slot.fence_used {
                    self.device
                        .reset_fences(&[slot.fence])
                        .context("reset frame completion fence")?;
                    slot.fence_used = false;
                }
                // Point into this stack frame only for the duration of queue_submit.
                sync.command_buffer_count = 1;
                sync.p_command_buffers = &recording.command;
                match completion {
                    None => self.device.queue_submit(self.graphics_queue, &[sync], slot.fence),
                    Some(stamp) => {
                        // Command-free trailing batch: its timeline signal waits for
                        // all earlier work in submission order, the recording included.
                        let semaphores = [stamp.semaphore];
                        let values = [stamp.value];
                        let mut timeline =
                            vk::TimelineSemaphoreSubmitInfo::default().signal_semaphore_values(&values);
                        let signal = vk::SubmitInfo::default()
                            .signal_semaphores(&semaphores)
                            .push_next(&mut timeline);
                        self.device.queue_submit(self.graphics_queue, &[sync, signal], slot.fence)
                    }
                }
                .inspect(|_| heartbeat::note(if segment { Milestone::SegmentAccepted } else { Milestone::FinalAccepted }, frame))
                .inspect_err(|e| sv_vkcore::vk_diag::note_result(*e))
                .context("submit frame command buffer")
            })()
        };
        self.active = None;
        close_recording(frame);
        if !segment || submitted.is_err() {
            self.declaration_coverage = None;
        }
        if submitted.is_err() {
            self.poisoned = true;
            // AG2: the queue refused the recording (since its last accepted prefix): none of its
            // tracked state took effect.
            run_recording_hooks(frame, true);
        }
        submitted?;
        slot.fence_used = true;
        if segment {
            slot.segment_pending = true;
            slot.prefix_accepted = true;
        } else {
            slot.pending = Some(frame.generation);
            record_state(frame, SubmissionState::Submitted(None));
        }
        // AG2: accepted work cannot be rolled back; its recording-order state is final.
        run_recording_hooks(frame, false);
        Ok(())
    }

    /// Polls only the fence that protects this slot, or uses a known retirement.
    pub fn is_complete(&mut self, frame: SubmittedFrame) -> Result<bool> {
        self.completed(frame, None)
    }

    /// Optional caller-driven wait. A timeout leaves the submission pending.
    pub fn wait_complete(&mut self, frame: SubmittedFrame, timeout_ns: u64) -> Result<bool> {
        self.completed(frame, Some(timeout_ns))
    }

    /// Completion by recording key, for consumers that never held the
    /// `SubmittedFrame` (the key was captured while recording). Polls the
    /// slot's fence without waiting. A generation is `Retired` only if its
    /// final submission was queued and that fence signalled; an aborted
    /// generation stays `Aborted` even after later generations of the same
    /// slot retire. A foreign owner, a generation that was never begun, or one
    /// older than the retained abort history is an error, never a guess.
    pub fn generation_status(&mut self, frame: FrameGeneration) -> Result<GenerationStatus> {
        ensure!(frame.owner == self.owner, "foreign frame generation");
        ensure!(frame.slot < SLOT_COUNT && frame.generation != 0, "invalid frame generation");
        let slot = &self.slots[frame.slot];
        ensure!(frame.generation <= slot.issued, "frame generation was never begun");
        if slot.aborted.contains(&frame.generation) {
            return Ok(GenerationStatus::Aborted);
        }
        ensure!(
            frame.generation > slot.abort_floor,
            "frame generation {} predates the retained abort history",
            frame.generation
        );
        if self.active.is_some_and(|active| active.key == frame)
            || (slot.issued == frame.generation && slot.segment_pending)
        {
            return Ok(GenerationStatus::Recording);
        }
        if slot.pending == Some(frame.generation) {
            return Ok(if self.retire(frame.slot, None)? {
                GenerationStatus::Retired
            } else {
                GenerationStatus::Pending
            });
        }
        if frame.generation <= slot.completed {
            return Ok(GenerationStatus::Retired);
        }
        // Begun, not active, not pending, not aborted, not retired: only a
        // failed queue submission (owner poisoned) leaves this state.
        anyhow::bail!("frame generation {} has no submission", frame.generation)
    }

    fn require_active(&self, key: FrameGeneration) -> Result<RecordingFrame> {
        self.active
            .filter(|frame| frame.key == key)
            .context("stale or foreign frame recording")
    }

    fn completed(&mut self, frame: SubmittedFrame, timeout: Option<u64>) -> Result<bool> {
        let key = frame.0;
        ensure!(key.owner == self.owner, "foreign frame submission");
        if self.slots[key.slot].completed >= key.generation {
            return Ok(true);
        }
        ensure!(
            self.slots[key.slot].pending == Some(key.generation),
            "unknown frame submission"
        );
        self.retire(key.slot, timeout)
    }

    fn retire(&mut self, index: usize, timeout: Option<u64>) -> Result<bool> {
        let slot = &mut self.slots[index];
        let Some(generation) = slot.pending else {
            return Ok(true);
        };
        let frame = FrameGeneration { owner: self.owner, epoch: 0, slot: index, generation };
        if timeout.is_some() {
            heartbeat::note(Milestone::RetireWait, frame);
        }
        let complete = match timeout {
            Some(ns) => match unsafe { self.device.wait_for_fences(&[slot.fence], true, ns) } {
                Ok(()) => true,
                Err(vk::Result::TIMEOUT) => false,
                Err(error) => {
                    sv_vkcore::vk_diag::note_result(error);
                    return Err(error).context("wait for frame completion");
                }
            },
            None => unsafe { self.device.get_fence_status(slot.fence) }
                .inspect_err(|e| sv_vkcore::vk_diag::note_result(*e))
                .context("poll frame completion")?,
        };
        if complete {
            heartbeat::note(Milestone::RetireFence, frame);
            slot.completed = generation;
            slot.pending = None;
            slot.clear_retained();
            slot.c3.retire();
            record_state(frame, SubmissionState::Released);
            heartbeat::note(Milestone::Released, frame);
        }
        Ok(complete)
    }
}

impl Drop for FrameCommands {
    fn drop(&mut self) {
        let owner = self.owner;
        OPEN_RECORDINGS.with_borrow_mut(|open| open.retain(|known| known.owner != owner));
        forget_owner(owner);
        // Stack storage keeps teardown allocation-free, including partial initialization.
        let mut fences = [vk::Fence::null(); SLOT_COUNT];
        let mut count = 0;
        for slot in &self.slots {
            if slot.pending.is_some() || slot.segment_pending {
                fences[count] = slot.fence;
                count += 1;
            }
        }
        unsafe {
            if count > 0 {
                match self
                    .device
                    .wait_for_fences(&fences[..count], true, u64::MAX)
                {
                    Ok(()) => {}
                    Err(vk::Result::ERROR_DEVICE_LOST) => sv_vkcore::vk_diag::report_device_lost(),
                    // Pending work could still execute. Leave the Vulkan
                    // objects allocated on this exceptional path.
                    Err(_) => {
                        for slot in &mut self.slots {
                            if slot.pending.is_some() || slot.segment_pending {
                                std::mem::forget(std::mem::take(&mut slot.retained));
                            }
                        }
                        return;
                    }
                }
            }
            for slot in &self.slots {
                if slot.fence != vk::Fence::null() {
                    self.device.destroy_fence(slot.fence, None);
                }
            }
            if self.pool != vk::CommandPool::null() {
                self.device.destroy_command_pool(self.pool, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_coverage_same_slot_reuse_and_closed_scope() {
        use crate::resource_access::{CoverageScope, Range, project_declaration, stamp_declaration};
        let first = FrameGeneration { owner: u64::MAX, epoch: 1, slot: 1, generation: 1 };
        let second = FrameGeneration { generation: 2, ..first };
        let resource = (1, 2, 3);
        let lease: Arc<dyn Send + Sync> = Arc::new(42);
        let scope = CoverageScope::begin(first);
        stamp_declaration(first, resource, &lease, Range::Whole);
        assert_eq!(project_declaration(first, resource, &lease, Range::Whole, None), vec![Range::Whole]);
        drop(scope);
        let _new_scope = CoverageScope::begin(second);
        stamp_declaration(first, resource, &lease, Range::Whole);
        assert!(project_declaration(first, resource, &lease, Range::Whole, None).is_empty());
        assert!(project_declaration(second, resource, &lease, Range::Whole, None).is_empty());
    }
    #[test]
    fn submission_registry_names_only_the_current_generation() {
        // Owner ids no real FrameCommands mints (NEXT_OWNER counts from 1).
        let owner = u64::MAX - 7;
        let first = FrameGeneration { owner, epoch: 3, slot: 1, generation: 4 };
        let later = FrameGeneration { generation: 5, epoch: 6, ..first };
        assert_eq!(submission_state(first), SubmissionState::Released, "unknown owner holds nothing");
        record_state(first, SubmissionState::Recording);
        open_recording(first);
        assert_eq!(current_recording(), Some(first));
        assert_eq!(submission_state(first), SubmissionState::Recording);
        close_recording(first);
        assert_eq!(current_recording(), None);
        record_state(first, SubmissionState::Submitted(Some(0x0d00_0000_0000_0009)));
        assert_eq!(submission_state(first), SubmissionState::Submitted(Some(0x0d00_0000_0000_0009)));
        // The slot was reused: the older generation's fence had signalled.
        record_state(later, SubmissionState::Recording);
        assert_eq!(submission_state(first), SubmissionState::Released);
        assert_eq!(submission_state(later), SubmissionState::Recording);
        // A late update for an older generation never overrides the newer one.
        record_state(first, SubmissionState::Released);
        assert_eq!(submission_state(later), SubmissionState::Recording);
        forget_owner(owner);
        assert_eq!(submission_state(later), SubmissionState::Released);
    }
    use ash::Entry;
    use crate::worker_recording::{NextFrame, NextFrameRefusal};
    use std::num::NonZeroU32;

    #[test]
    fn regular_sequence_waits_for_exact_receipt_across_empty_transient_drain() -> Result<()> {
        let last = SubmittedFrame(FrameGeneration { owner: 1, epoch: 387, slot: 0, generation: 130 });
        let next = NextFrame::after_present(last, 0);
        assert_eq!(next.cursor(), (388, 0));
        let error = next.poll_predecessor(last, (387, 0), |_| panic!("a cursor that went backwards must not poll"))
            .unwrap_err();
        assert!(matches!(error.downcast_ref::<NextFrameRefusal>(), Some(NextFrameRefusal::Cursor { .. })));
        // A cursor that moved forward without a native frame is adopted (observed once).
        assert_eq!(next.poll_predecessor(last, (390, 0), |_| Ok(false))?, Some(last.key()));
        let next = next.after_empty_drain(last, (390, 0), NonZeroU32::new(2).unwrap(), true)?;
        let poll = |receipt: SubmittedFrame| { assert_eq!(receipt.key(), last.key()); Ok(false) };
        assert_eq!(next.poll_predecessor(last, (390, 0), poll)?, Some(last.key()));
        let poll = |receipt: SubmittedFrame| { assert_eq!(receipt.key(), last.key()); Ok(true) };
        assert_eq!(next.poll_predecessor(last, (390, 0), poll)?, None);

        let presented = SubmittedFrame(FrameGeneration { epoch: 390, generation: 131, ..last.key() });
        let next = NextFrame::after_present(presented, 1);
        assert_eq!(next.cursor(), (391, 1));
        assert_eq!(next.poll_predecessor(presented, (391, 1), |r| {
            assert_eq!(r.key(), presented.key());
            Ok(false)
        })?, Some(presented.key()));
        Ok(())
    }

    #[test]
    fn regular_sequence_refuses_nonempty_wrong_and_repeated_drains() -> Result<()> {
        let last = SubmittedFrame(FrameGeneration { owner: 1, epoch: u32::MAX - 1, slot: 2, generation: 3 });
        let next = NextFrame::after_present(last, 1);
        let count = NonZeroU32::new(2).unwrap();
        assert_eq!(next.after_empty_drain(last, (1, 1), count, false), Err(NextFrameRefusal::StockWork));
        for cursor in [(0, 1), (2, 1), (1, 0)] {
            assert_eq!(next.after_empty_drain(last, cursor, count, true), Err(NextFrameRefusal::Cursor {
                expected: (1, 1), observed: cursor,
            }));
        }
        let next = next.after_empty_drain(last, (1, 1), count, true)?;
        assert_eq!(next.after_empty_drain(last, (3, 1), count, true), Err(NextFrameRefusal::RepeatedDrain));
        for key in [FrameGeneration { owner: 2, ..last.key() }, FrameGeneration { generation: 4, ..last.key() }] {
            let error = next.poll_predecessor(SubmittedFrame(key), (1, 1), |_| panic!("foreign receipt must not poll"))
                .unwrap_err();
            assert!(matches!(error.downcast_ref::<NextFrameRefusal>(), Some(NextFrameRefusal::Receipt { .. })));
        }
        Ok(())
    }

    struct TestDevice {
        _entry: Entry,
        instance: ash::Instance,
        device: Option<Device>,
        buffer: vk::Buffer,
        memory: vk::DeviceMemory,
        timeline: vk::Semaphore,
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    if self.timeline != vk::Semaphore::null() {
                        device.destroy_semaphore(self.timeline, None);
                    }
                    if self.buffer != vk::Buffer::null() {
                        device.destroy_buffer(self.buffer, None);
                    }
                    if self.memory != vk::DeviceMemory::null() {
                        device.free_memory(self.memory, None);
                    }
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    #[test]
    fn graphics_submissions_retire_on_slot_rotation_and_abort_discards_commands() -> Result<()> {
        unsafe {
            let entry = Entry::load().context("load Vulkan for the GPU test")?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let mut gpu = TestDevice {
                _entry: entry,
                instance,
                device: None,
                buffer: vk::Buffer::null(),
                memory: vk::DeviceMemory::null(),
                timeline: vk::Semaphore::null(),
            };
            let (physical, family) = gpu
                .instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|physical| {
                    let mut timeline = vk::PhysicalDeviceTimelineSemaphoreFeatures::default();
                    let mut features =
                        vk::PhysicalDeviceFeatures2::default().push_next(&mut timeline);
                    gpu.instance
                        .get_physical_device_features2(physical, &mut features);
                    let properties = gpu.instance.get_physical_device_properties(physical);
                    if properties.api_version < vk::API_VERSION_1_2
                        || timeline.timeline_semaphore == vk::FALSE
                    {
                        return None;
                    }
                    let queues = gpu
                        .instance
                        .get_physical_device_queue_family_properties(physical);
                    let family = queues.iter().position(|queue| {
                        queue.queue_count != 0
                            && queue.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                    })?;
                    Some((physical, family as u32))
                })
                .context("GPU test requires Vulkan 1.2 graphics and timeline semaphores")?;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let mut feature =
                vk::PhysicalDeviceTimelineSemaphoreFeatures::default().timeline_semaphore(true);
            gpu.device = Some(
                gpu.instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut feature),
                    None,
                )?,
            );
            let device = gpu.device.as_ref().unwrap();
            let queue = device.get_device_queue(family, 0);
            let properties = gpu.instance.get_physical_device_properties(physical);
            eprintln!(
                "frame command probe on {}",
                properties.device_name_as_c_str()?.to_string_lossy()
            );

            const BYTE_COUNT: u64 = 24;
            gpu.buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(BYTE_COUNT)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            let requirements = device.get_buffer_memory_requirements(gpu.buffer);
            let memory = gpu.instance.get_physical_device_memory_properties(physical);
            let flags =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let memory_type = (0..memory.memory_type_count)
                .find(|&index| {
                    requirements.memory_type_bits & (1 << index) != 0
                        && memory.memory_types[index as usize]
                            .property_flags
                            .contains(flags)
                })
                .context("find coherent test readback memory")?;
            gpu.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(memory_type),
                None,
            )?;
            device.bind_buffer_memory(gpu.buffer, gpu.memory, 0)?;
            let ptr = device.map_memory(gpu.memory, 0, BYTE_COUNT, vk::MemoryMapFlags::empty())?;
            std::ptr::write_bytes(ptr.cast::<u8>(), 0, BYTE_COUNT as usize);
            device.unmap_memory(gpu.memory);
            let mut timeline_type =
                vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
            gpu.timeline = device.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(&mut timeline_type),
                None,
            )?;
            let mut frames = FrameCommands::new(device, queue, family)?;
            frames.enable_recording_labels(&memory)?;
            let fill = |frame: RecordingFrame, word: u64, value: u32| {
                let command = frame.command_buffer();
                device.cmd_fill_buffer(command, gpu.buffer, word * 4, 4, value);
                let barrier = vk::BufferMemoryBarrier::default()
                    .buffer(gpu.buffer)
                    .offset(word * 4)
                    .size(4)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ);
                device.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[barrier],
                    &[],
                );
            };

            let first = frames.begin(0)?.context("cold slot 0")?;
            fill(first, 0, 0x1122_3300);
            let semaphores = [gpu.timeline];
            let wait_stages = [vk::PipelineStageFlags::ALL_COMMANDS];
            let mut timeline = vk::TimelineSemaphoreSubmitInfo::default()
                .wait_semaphore_values(&[1])
                .signal_semaphore_values(&[2]);
            let first_done = frames.submit(
                first.key(),
                vk::SubmitInfo::default()
                    .wait_semaphores(&semaphores)
                    .wait_dst_stage_mask(&wait_stages)
                    .signal_semaphores(&semaphores)
                    .push_next(&mut timeline),
            )?;
            // Release the queue gate before propagating test failures or dropping the owner.
            let blocked = (|| -> Result<_> {
                let drained = NextFrame::after_present(first_done, 1).after_empty_drain(
                    first_done, (3, 1), NonZeroU32::new(2).unwrap(), true,
                )?;
                ensure!(drained.poll_predecessor(first_done, (3, 1), |r| frames.is_complete(r))?
                    == Some(first.key()));
                let two = frames.begin(1)?.context("cold slot 1")?;
                ensure!(frames.require_idle_recording().is_err());
                let two_key = two.key();
                ensure!(two_key.slot() == 1 && two_key.epoch() == 1 && two_key.generation() == 1);
                ensure!(frames.active().map(RecordingFrame::key) == Some(two_key));
                fill(two, 1, 0x1122_3301);
                let two_done = frames.submit(two_key, vk::SubmitInfo::default())?;
                let three = frames.begin(2)?.context("cold slot 2")?;
                ensure!(three.key().slot() == 2 && three.key().generation() == 1);
                fill(three, 2, 0x1122_3302);
                let three_done = frames.submit(three.key(), vk::SubmitInfo::default())?;
                ensure!(!frames.is_complete(first_done)? && !frames.wait_complete(first_done, 0)?);
                ensure!(frames.completed_recording_epoch(first.key())?.is_none());
                ensure!(frames.begin(3)?.is_none() && frames.active().is_none());
                Ok((drained, [two_done, three_done]))
            })();
            device.signal_semaphore(
                &vk::SemaphoreSignalInfo::default()
                    .semaphore(gpu.timeline)
                    .value(1),
            )?;
            let (drained, [two_done, three_done]) = blocked?;
            ensure!(frames.wait_complete(first_done, 5_000_000_000)?);
            ensure!(drained.poll_predecessor(first_done, (3, 1), |r| frames.is_complete(r))?.is_none());
            ensure!(device.get_semaphore_counter_value(gpu.timeline)? == 2);
            ensure!(frames.completed_recording_epoch(first.key())? == Some(0));

            let four = frames.begin(3)?.context("retired slot 0")?;
            ensure!(frames.completed_recording_epoch(first.key())?.is_none());
            ensure!(four.key().slot() == 0 && four.key().generation() == 2);
            ensure!(four.command_buffer() == first.command_buffer());
            fill(four, 3, 0x1122_3303);
            let four_done = frames.submit(four.key(), vk::SubmitInfo::default())?;
            ensure!(frames.wait_complete(four_done, 5_000_000_000)?);
            ensure!(frames.completed_recording_epoch(four.key())? == Some(3));
            ensure!(frames.is_complete(first_done)? && frames.is_complete(three_done)?);

            let abandoned = frames.begin(4)?.context("retired slot 1")?;
            ensure!(frames.is_complete(two_done)?);
            fill(abandoned, 4, 0xdead_beef);
            frames.abort(abandoned.key())?;
            ensure!(frames.completed_recording_epoch(abandoned.key())?.is_none());
            ensure!(frames.active().is_none());
            let replacement = frames.begin(4)?.context("aborted slot 1 reusable")?;
            ensure!(replacement.key().generation() == 3 && replacement.key().slot() == 1);
            ensure!(
                frames
                    .submit(abandoned.key(), vk::SubmitInfo::default())
                    .is_err()
            );
            ensure!(frames.abort(abandoned.key()).is_err());
            fill(replacement, 5, 0x1122_3305);
            let last = frames.submit(replacement.key(), vk::SubmitInfo::default())?;
            ensure!(last.key() == replacement.key());
            // Teardown supplies the final fence wait before observing test output.
            drop(frames);
            let ptr = device.map_memory(gpu.memory, 0, BYTE_COUNT, vk::MemoryMapFlags::empty())?;
            let words = std::array::from_fn::<_, 6, _>(|index| ptr.cast::<u32>().add(index).read());
            device.unmap_memory(gpu.memory);
            assert_eq!(
                words,
                [
                    0x1122_3300,
                    0x1122_3301,
                    0x1122_3302,
                    0x1122_3303,
                    0,
                    0x1122_3305
                ]
            );
        }
        Ok(())
    }

    #[test]
    fn eight_consecutive_begin_submit_poll_cycles_never_stall() -> Result<()> {
        unsafe {
            let entry = Entry::load().context("load Vulkan for the GPU test")?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let mut gpu = TestDevice {
                _entry: entry,
                instance,
                device: None,
                buffer: vk::Buffer::null(),
                memory: vk::DeviceMemory::null(),
                timeline: vk::Semaphore::null(),
            };
            let mut devices = gpu.instance.enumerate_physical_devices()?;
            devices.sort_by_key(|p| {
                gpu.instance.get_physical_device_properties(*p).device_type
                    != vk::PhysicalDeviceType::DISCRETE_GPU
            });
            let (physical, family) = devices
                .into_iter()
                .find_map(|p| {
                    let family = gpu
                        .instance
                        .get_physical_device_queue_family_properties(p)
                        .iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))?;
                    Some((p, family as u32))
                })
                .context("GPU test requires a graphics queue")?;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            gpu.device = Some(gpu.instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?);
            let device = gpu.device.as_ref().unwrap();
            let queue = device.get_device_queue(family, 0);
            let mut frames = FrameCommands::new(device, queue, family)?;
            // The owner's shape: begin(epoch) needs the previous receipt
            // complete, then submits; the previous receipt is polled, never waited.
            let mut previous: Option<SubmittedFrame> = None;
            for epoch in 0..8u32 {
                if let Some(receipt) = previous {
                    let mut done = false;
                    for _ in 0..5_000 {
                        if frames.is_complete(receipt)? {
                            done = true;
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    ensure!(done, "epoch {epoch}: previous fence never signalled");
                }
                let frame = frames
                    .begin(epoch)?
                    .with_context(|| format!("epoch {epoch}: bank still pending"))?;
                ensure!(frame.key().slot() == (epoch % 3) as usize);
                ensure!(frame.key().generation() == u64::from(epoch / 3) + 1);
                previous = Some(frames.submit(frame.key(), vk::SubmitInfo::default())?);
            }
            ensure!(frames.wait_complete(previous.unwrap(), 5_000_000_000)?);
        }
        Ok(())
    }
}
