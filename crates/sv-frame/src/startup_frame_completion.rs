//! Native frame-completion ledger and display-reset decision.
//!
//! Retail ELF VAs in comments; staged PE RVA = VA + 0x10000.
//!
//! The engine's completion state is a per-lane stamp `lane << 56 | counter`
//! (56-bit counter, `bzhi 56` at 08524D9F / 08BC0F1D):
//!   * E3BED00[lane] — last issued stamp (13 qwords, stored at 08524E8B,
//!     08BC100B, 000A8805, 000B491A).
//!   * E3BED70 — spin lock (sub_1050 / sub_1000) plus per-lane sequence dwords
//!     at +0x50.
//!   * E3BEDB0 — list of stamped command-storage blocks (+0x18 stamp), linked
//!     at 08524DD8 and reclaimed by 08524480 through `sub_70`.
//!   * E3BF118 — 16 x 32-byte EOP label array, written by the GPU end-of-pipe
//!     action patched at 08524E2C / 08BC0FA2 / 000A878A.
//!
//! Every label reader converges on two engine primitives: `sub_70` (is-stamp-
//! complete, 246 call sites) and `sub_255CC0` (wait-for-stamp, 12 call
//! sites). On PC the label array is never allocated (InitializeAgcDeviceState
//! is replaced), so `[E3BF118] == 0` identifies native ownership. In that case
//! this module answers both readers from a host ledger whose GPU half is one
//! Vulkan timeline semaphore per lane (value == engine counter) and serves the
//! empty-submission arm of the three ACB producers directly. A nonempty ACB
//! still carries console-encoded packets and is refused at its gate; native
//! recorders must issue their stamps through `issue_gpu` instead.

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use crate::startup_sync_owner::{PAUSE_LIMIT, PauseGuard, WAIT_SLICE, describe_stamp, pump_labels};

pub const LANES: usize = 16;
/// E3BED00 holds 13 published lanes (0851A0E1..0851A0F9).
pub const PUBLISHED_LANES: usize = 13;
/// Native-only lane for `FrameCommands::submit` recordings that carry no
/// engine lane (Z2). Outside the 13 published lanes: no engine reader loads
/// it, no E3BED00 slot exists for it, and no stock producer issues on it
/// (lanes 8..=12 are the aggregate ticket lanes, 13..=15 were unused).
/// Engine-lane frame submissions (`submit_engine_lane`, lane 0 for the
/// regular and world presents) hand their owners to that lane's stamp instead.
pub const FRAME_COMPLETION_LANE: usize = 13;
const COUNTER_MASK: u64 = (1 << 56) - 1;
fn label_base_rva() -> usize {
    sv_core::sym!("ReaderDeferredSkylineviceReaderDeferredRangesImageOperand1") + 0x10000
} // ELF E3BF118
fn last_stamp_rva() -> usize {
    sv_core::sym!("FrameCompletionLastStampRva") + 0x10000
} // ELF E3BED00

/// Stock 0x08524E40 / 0x08BC0FC1 / 0x000A87A5 nonempty gate.
pub fn acb_is_nonempty(dwords: u32) -> bool {
    dwords.wrapping_sub(0x10_0000) >= 0xfff0_0001
}

pub fn split(stamp: u64) -> (usize, u64) {
    ((stamp >> 56) as usize, stamp & COUNTER_MASK)
}

pub fn join(lane: usize, counter: u64) -> u64 {
    ((lane as u64) << 56) | (counter & COUNTER_MASK)
}

#[derive(Default)]
struct Lane {
    /// Last counter handed out on this lane, empty or GPU-backed.
    issued: u64,
    /// GPU-backed counters still pending, ascending.
    gpu: VecDeque<u64>,
    /// Owners kept until their counter completes (GPU last use).
    retained: Vec<(u64, Arc<dyn Send + Sync>)>,
    poisoned: bool,
}

impl Lane {
    /// Everything before the first pending GPU counter is complete: empty
    /// stamps complete in submission order with the preceding GPU work, as the
    /// in-order console EOP label would.
    fn completed(&self) -> u64 {
        self.gpu.front().map_or(self.issued, |first| first - 1)
    }
}

struct LedgerGpu {
    device: ash::Device,
    timelines: [vk::Semaphore; LANES],
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct GpuStamp {
    pub stamp: u64,
    pub semaphore: vk::Semaphore,
    /// Signal this timeline value in the submission that carries the work.
    pub value: u64,
}

pub(crate) struct CompletionLedger {
    lanes: [Lane; LANES],
    gpu: Option<LedgerGpu>,
    /// S1 LP 1.3.3: owners whose last lane completed. Their `Drop` (Vulkan
    /// destruction, tracker forget) runs after the ledger lock is released
    /// (`with_ledger`), never under it: a `Drop` that re-enters the ledger
    /// would deadlock on the non-reentrant mutex.
    graveyard: crate::lifetime::Graveyard,
    /// Test-only host timeline values per lane (no Vulkan device).
    #[cfg(test)]
    fake_signal: [u64; LANES],
}

impl Default for CompletionLedger {
    fn default() -> Self {
        Self {
            lanes: std::array::from_fn(|_| Lane::default()),
            gpu: None,
            graveyard: Default::default(),
            #[cfg(test)]
            fake_signal: [0; LANES],
        }
    }
}

impl CompletionLedger {
    /// # Safety
    /// `device` must have the timelineSemaphore feature enabled and outlive the
    /// ledger's GPU half (`release_timelines`).
    pub unsafe fn install_timelines(&mut self, device: &ash::Device) -> Result<()> {
        ensure!(self.gpu.is_none(), "completion timelines already installed");
        let mut timelines = [vk::Semaphore::null(); LANES];
        for (lane, timeline) in timelines.iter_mut().enumerate() {
            let mut kind = vk::SemaphoreTypeCreateInfo::default()
                .semaphore_type(vk::SemaphoreType::TIMELINE)
                .initial_value(self.lanes[lane].completed());
            match unsafe {
                device.create_semaphore(
                    &vk::SemaphoreCreateInfo::default().push_next(&mut kind),
                    None,
                )
            } {
                Ok(semaphore) => *timeline = semaphore,
                Err(error) => {
                    for made in timelines.iter().filter(|s| **s != vk::Semaphore::null()) {
                        unsafe { device.destroy_semaphore(*made, None) };
                    }
                    return Err(error).context("create completion timeline");
                }
            }
        }
        self.gpu = Some(LedgerGpu {
            device: device.clone(),
            timelines,
        });
        Ok(())
    }

    /// Waits for every pending GPU counter, drops retained owners and destroys
    /// the timelines. Call before the device is destroyed.
    pub unsafe fn release_timelines(&mut self) -> Result<()> {
        let Some(gpu) = self.gpu.as_ref() else {
            return Ok(());
        };
        for lane in 0..LANES {
            if let Some(&last) = self.lanes[lane].gpu.back() {
                let semaphores = [gpu.timelines[lane]];
                let values = [last];
                unsafe {
                    gpu.device.wait_semaphores(
                        &vk::SemaphoreWaitInfo::default()
                            .semaphores(&semaphores)
                            .values(&values),
                        u64::MAX,
                    )
                }
                .context("drain completion timeline")?;
            }
        }
        self.refresh()?;
        let gpu = self.gpu.take().context("missing timelines")?;
        for timeline in gpu.timelines {
            unsafe { gpu.device.destroy_semaphore(timeline, None) };
        }
        Ok(())
    }

    fn lane(&mut self, lane: usize) -> Result<&mut Lane> {
        ensure!(lane < LANES, "completion lane {lane} out of range");
        let lane = &mut self.lanes[lane];
        ensure!(!lane.poisoned, "completion lane failed earlier");
        Ok(lane)
    }

    /// Stock empty ACB arm: the producer already advanced E3BED00 by one and
    /// linked its blocks; no GPU work follows, so the stamp completes with the
    /// lane's preceding work.
    pub fn issue_empty(&mut self, lane: usize, counter: u64) -> Result<u64> {
        let state = self.lane(lane)?;
        ensure!(
            counter == state.issued + 1 && counter <= COUNTER_MASK,
            "lane {lane} stamp {counter:#x} does not follow ledger counter {:#x}",
            state.issued
        );
        state.issued = counter;
        Ok(join(lane, counter))
    }

    /// Native recorder submission. The caller signals `value` on `semaphore`
    /// in the queue submission that carries the work and publishes the stamp
    /// with `publish_last_stamp`. If the submission fails, call `fail_gpu`.
    pub fn issue_gpu(&mut self, lane: usize) -> Result<GpuStamp> {
        let semaphore = self
            .gpu
            .as_ref()
            .context("completion timelines not installed")?
            .timelines[lane.min(LANES - 1)];
        let state = self.lane(lane)?;
        let counter = state.issued + 1;
        ensure!(counter <= COUNTER_MASK, "lane {lane} counter exhausted");
        state.issued = counter;
        state.gpu.push_back(counter);
        Ok(GpuStamp {
            stamp: join(lane, counter),
            semaphore,
            value: counter,
        })
    }

    /// Allocate the next in-order engine counter only when the queue accepts it.
    /// Call under with_ledger, inside the native queue/producer sequencer.
    pub fn submit_gpu_after<T>(
        &mut self,
        previous: u64,
        submit: impl FnOnce(GpuStamp) -> Result<T>,
    ) -> Result<(GpuStamp, T)> {
        let (lane, counter) = split(previous);
        ensure!(lane < LANES, "invalid completion lane {lane}");
        let semaphore = self.gpu.as_ref().context("completion timelines not installed")?.timelines[lane];
        self.refresh()?;
        let state = self.lane(lane)?;
        ensure!(counter == state.issued,
            "lane {lane} engine counter {counter:#x} differs from ledger {:#x}", state.issued);
        let value = counter + 1;
        ensure!(value <= COUNTER_MASK, "lane {lane} counter exhausted");
        state.gpu.try_reserve(1)?;
        let stamp = GpuStamp { stamp: join(lane, value), semaphore, value };
        let result = submit(stamp)?;
        state.issued = value;
        state.gpu.push_back(value);
        Ok((stamp, result))
    }

    /// `submit_gpu_after` from the lane's current ledger counter, for native-only
    /// lanes that have no engine publication cell (FRAME_COMPLETION_LANE).
    pub fn submit_gpu_next<T>(
        &mut self,
        lane: usize,
        submit: impl FnOnce(GpuStamp) -> Result<T>,
    ) -> Result<(GpuStamp, T)> {
        ensure!(lane < LANES, "invalid completion lane {lane}");
        let previous = join(lane, self.lane(lane)?.issued);
        self.submit_gpu_after(previous, submit)
    }

    /// The device that owns the installed timelines.
    pub(crate) fn timeline_device(&self) -> Option<vk::Device> {
        self.gpu.as_ref().map(|gpu| gpu.device.handle())
    }

    /// Z2 hand-off: keep every owner until `stamp` completes. Infallible once
    /// the stamp is known: on an unknown stamp or a failed timeline read the
    /// owners are returned untouched, so the caller can keep them on its own
    /// fence instead of dropping GPU-used resources.
    pub(crate) fn retain_all(
        &mut self,
        stamp: u64,
        owners: Vec<Arc<dyn Send + Sync>>,
    ) -> std::result::Result<(), (Vec<Arc<dyn Send + Sync>>, anyhow::Error)> {
        let complete = match self.is_complete(stamp) {
            Ok(Some(complete)) => complete,
            Ok(None) => return Err((owners, anyhow::anyhow!("retain on unknown stamp {stamp:#x}"))),
            Err(error) => return Err((owners, error)),
        };
        let (lane, counter) = split(stamp);
        for owner in owners {
            if complete {
                self.graveyard.push(owner);
            } else {
                self.lanes[lane].retained.push((counter, owner));
            }
        }
        Ok(())
    }

    /// A GPU stamp that was never submitted can never signal; later stamps on
    /// that lane would wait forever. Poison the lane so readers refuse.
    pub fn fail_gpu(&mut self, stamp: u64) {
        let (lane, _) = split(stamp);
        if lane < LANES {
            self.lanes[lane].poisoned = true;
        }
    }

    pub fn refresh(&mut self) -> Result<()> {
        #[cfg(test)]
        if self.gpu.is_none() {
            for (lane, state) in self.lanes.iter_mut().enumerate() {
                while state.gpu.front().is_some_and(|c| *c <= self.fake_signal[lane]) {
                    state.gpu.pop_front();
                }
            }
        }
        if let Some(gpu) = self.gpu.as_ref() {
            for (lane, state) in self.lanes.iter_mut().enumerate() {
                if state.gpu.is_empty() {
                    continue;
                }
                let value = unsafe { gpu.device.get_semaphore_counter_value(gpu.timelines[lane]) }
                    .context("read completion timeline")?;
                while state.gpu.front().is_some_and(|c| *c <= value) {
                    state.gpu.pop_front();
                }
            }
        }
        for state in &mut self.lanes {
            let done = state.completed();
            let mut index = 0;
            while index < state.retained.len() {
                if state.retained[index].0 <= done {
                    let (_, owner) = state.retained.swap_remove(index);
                    self.graveyard.push(owner);
                } else {
                    index += 1;
                }
            }
        }
        Ok(())
    }

    /// Owners released by `refresh`/`retain`, to drop once the ledger lock is released.
    pub(crate) fn take_graveyard(&mut self) -> crate::lifetime::Graveyard {
        self.graveyard.take()
    }

    /// Test fake: a GPU-backed stamp signalled by [`Self::fake_signal`].
    #[cfg(test)]
    pub(crate) fn issue_fake(&mut self, lane: usize) -> u64 {
        let state = self.lane(lane).expect("lane");
        let counter = state.issued + 1;
        state.issued = counter;
        state.gpu.push_back(counter);
        join(lane, counter)
    }

    /// None: not a stamp this ledger issued (unknown producer).
    pub fn is_complete(&mut self, stamp: u64) -> Result<Option<bool>> {
        let (lane, counter) = split(stamp);
        if lane >= LANES || self.lanes[lane].poisoned || counter > self.lanes[lane].issued {
            return Ok(None);
        }
        self.refresh()?;
        Ok(Some(counter <= self.lanes[lane].completed()))
    }

    /// Stock sub_255CC0 result: label minus stamp after completion.
    pub fn completion_delta(&self, stamp: u64) -> u64 {
        let (lane, counter) = split(stamp);
        self.lanes[lane].completed().wrapping_sub(counter) & COUNTER_MASK
    }

    /// The timeline value that gates `stamp`, if any GPU work precedes it.
    fn gate(&self, stamp: u64) -> Option<(vk::Semaphore, u64)> {
        let (lane, counter) = split(stamp);
        let gpu = self.gpu.as_ref()?;
        let value = self.lanes[lane].gpu.iter().rev().find(|c| **c <= counter)?;
        Some((gpu.timelines[lane], *value))
    }

    pub fn retain(&mut self, stamp: u64, owner: Arc<dyn Send + Sync>) -> Result<()> {
        let complete = self
            .is_complete(stamp)?
            .context("retain on unknown stamp")?;
        if complete {
            // Already complete: release after the lock, like an expired retention.
            self.graveyard.push(owner);
        } else {
            let (lane, counter) = split(stamp);
            self.lanes[lane].retained.push((counter, owner));
        }
        Ok(())
    }
}

static LEDGER: Mutex<Option<CompletionLedger>> = Mutex::new(None);

struct LaneSnapshot {
    issued: u64,
    completed: u64,
    pending_gpu: usize,
    first: Option<u64>,
    last: Option<u64>,
    retained: usize,
    poisoned: bool,
}

impl Lane {
    fn snapshot(&self) -> Option<LaneSnapshot> {
        (self.issued != 0 || self.poisoned).then(|| LaneSnapshot {
            issued: self.issued,
            completed: self.completed(),
            pending_gpu: self.gpu.len(),
            first: self.gpu.front().copied(),
            last: self.gpu.back().copied(),
            retained: self.retained.len(),
            poisoned: self.poisoned,
        })
    }
}

fn describe_lanes(lanes: [Option<LaneSnapshot>; LANES]) -> String {
    use std::fmt::Write;
    let mut text = String::from("ledger=cached");
    for (index, lane) in lanes.into_iter().enumerate() {
        let Some(lane) = lane else { continue };
        let _ = write!(
            text,
            " [lane={index} issued={} completed={} pending_gpu={} first={:?} last={:?} retained={} poisoned={}]",
            lane.issued, lane.completed, lane.pending_gpu, lane.first, lane.last, lane.retained, lane.poisoned
        );
    }
    text
}

/// Watchdog witness. Copy only cached counters under the lock, without polling
/// timelines or touching owners. GPU signals may have advanced since refresh.
pub fn heartbeat_snapshot() -> String {
    use std::sync::TryLockError;
    let lanes = match LEDGER.try_lock() {
        Ok(guard) => guard.as_ref().map(|ledger| ledger.lanes.each_ref().map(Lane::snapshot)),
        Err(TryLockError::WouldBlock) => return "ledger=busy".into(),
        Err(TryLockError::Poisoned(error)) => {
            drop(error);
            return "ledger=poisoned".into();
        }
    };
    lanes.map_or_else(|| "ledger=uninstalled".into(), describe_lanes)
}

thread_local! {
    static LEDGER_HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The process ledger lock, marking this thread as its holder while alive.
struct LedgerGuard {
    guard: MutexGuard<'static, Option<CompletionLedger>>,
}

impl LedgerGuard {
    /// Release the lock, then drop the owners collected under it.
    fn release(mut self) {
        let dead = self.guard.as_mut().map(CompletionLedger::take_graveyard);
        drop(self);
        if let Some(dead) = dead {
            dead.bury();
        }
    }
}

impl std::ops::Deref for LedgerGuard {
    type Target = Option<CompletionLedger>;
    fn deref(&self) -> &Self::Target {
        &self.guard
    }
}

impl std::ops::DerefMut for LedgerGuard {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guard
    }
}

impl Drop for LedgerGuard {
    fn drop(&mut self) {
        LEDGER_HELD.with(|h| h.set(false));
    }
}

fn ledger() -> LedgerGuard {
    let guard = LEDGER.lock().unwrap_or_else(|e| e.into_inner());
    LEDGER_HELD.with(|h| h.set(true));
    LedgerGuard { guard }
}

/// True when this thread does not hold the process ledger lock (S1 LP 1.3.3:
/// lease `Drop` must observe this).
pub fn ledger_lock_free() -> bool {
    !LEDGER_HELD.with(std::cell::Cell::get)
}

pub(crate) fn with_ledger<T>(work: impl FnOnce(&mut CompletionLedger) -> Result<T>) -> Result<T> {
    let mut guard = ledger();
    let result = work(guard.get_or_insert_with(CompletionLedger::default));
    guard.release();
    result
}

/// Keep `owner` alive until `stamp` completes on its lane (S1 LP 1.3.2). A
/// resource used on several lanes is retained once per lane stamp.
pub fn retain_until(stamp: u64, owner: Arc<dyn Send + Sync>) -> Result<()> {
    with_ledger(|ledger| ledger.retain(stamp, owner))
}

/// Poll completion and release every owner whose last lane completed
/// (frame end, `pump_labels`). Drops run after the ledger lock is released.
pub fn refresh_completion() -> Result<()> {
    with_ledger(|ledger| ledger.refresh())
}

/// Observe engine completion without exposing the ledger or accepting a callback.
pub fn query_completion(stamp: u64) -> Result<Option<bool>> {
    with_ledger(|ledger| ledger.is_complete(stamp))
}

/// Bounded wait-for-stamp (the `sub_255CC0` equivalent without the title
/// image, watchdog pause or stock result write), for native waiters on any
/// thread. Waits outside the ledger lock in `WAIT_SLICE` slices on the gating
/// lane timeline and refreshes the ledger (releasing retained owners) after
/// each slice. `Ok(true)`: complete; `Ok(false)`: still pending at `timeout`.
pub fn wait_for_stamp(stamp: u64, timeout: std::time::Duration) -> Result<bool> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let gate = with_ledger(|ledger| match ledger.is_complete(stamp)? {
            None => bail!("stamp {stamp:#x} was not issued by a native producer"),
            Some(true) => Ok(None),
            Some(false) => Ok(Some(
                ledger
                    .gate(stamp)
                    .zip(ledger.gpu.as_ref().map(|gpu| gpu.device.clone())),
            )),
        })?;
        let Some(gate) = gate else { return Ok(true) };
        let now = std::time::Instant::now();
        if now >= deadline {
            return Ok(false);
        }
        let slice = (deadline - now).min(WAIT_SLICE);
        match gate {
            Some(((semaphore, value), device)) => {
                let semaphores = [semaphore];
                let values = [value];
                match unsafe {
                    device.wait_semaphores(
                        &vk::SemaphoreWaitInfo::default()
                            .semaphores(&semaphores)
                            .values(&values),
                        slice.as_nanos() as u64,
                    )
                } {
                    Ok(()) | Err(vk::Result::TIMEOUT) => {}
                    Err(error) => return Err(error).context("wait for completion timeline"),
                }
            }
            // No GPU half (host test fakes): poll.
            None => std::thread::sleep(slice.min(std::time::Duration::from_millis(1))),
        }
    }
}

/// Integration: call once from the native device stage after the logical
/// device exists (timelineSemaphore enabled).
///
/// # Safety
/// See `CompletionLedger::install_timelines`.
pub unsafe fn install_completion_timelines(device: &ash::Device) -> Result<()> {
    with_ledger(|ledger| unsafe { ledger.install_timelines(device) })
}

/// Native issuers publish the stamp where engine readers (08534EA0,
/// 03CF16F0, 0158DA20) load it.
///
/// # Safety
/// `image` is the mapped title image.
pub unsafe fn publish_last_stamp(image: *mut u8, stamp: u64) -> Result<()> {
    let (lane, _) = split(stamp);
    ensure!(lane < PUBLISHED_LANES, "lane {lane} has no E3BED00 slot");
    unsafe {
        image
            .add(last_stamp_rva() + 8 * lane)
            .cast::<u64>()
            .write_unaligned(stamp)
    };
    Ok(())
}

unsafe fn native_labels(image: *const u8) -> bool {
    unsafe { image.add(label_base_rva()).cast::<u64>().read_unaligned() == 0 }
}

/// 0 = stock, 1 = native answered, 2 = refuse at the focused trap.
fn bridge(stage: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice {stage} refused: {error:#}");
            2
        }
        Err(_) => {
            eprintln!("SkylineVice {stage} panicked");
            2
        }
    }
}

/// Entry hook of `sub_70` (is-stamp-complete). Writes the boolean result.
///
/// # Safety
/// `image` is the mapped title; `out` is the saved RAX slot of the thunk.
pub unsafe fn frame_completion_query(
    image: *const u8,
    stamp: u64,
    out: *mut u64,
) -> u32 {
    bridge("frame completion query", || {
        if !unsafe { native_labels(image) } {
            return Ok(0);
        }
        if let Some(retired) = crate::startup_lane_tickets::engine_reader(image, stamp, false)? {
            unsafe { out.write(u64::from(retired.is_some())) };
            return Ok(1);
        }
        let complete = with_ledger(|ledger| ledger.is_complete(stamp))?
            .with_context(|| format!("stamp {stamp:#x} was not issued by a native producer"))?;
        unsafe { out.write(u64::from(complete)) };
        Ok(1)
    })
}

/// Entry hook of `sub_255CC0` (wait-for-stamp). Blocks on the gating lane
/// timeline, then writes the stock label-minus-stamp result.
///
/// # Safety
/// As `frame_completion_query`.
pub unsafe fn frame_completion_wait(
    image: *const u8,
    stamp: u64,
    out: *mut u64,
) -> u32 {
    bridge("frame completion wait", || {
        if !unsafe { native_labels(image) } {
            return Ok(0);
        }
        // Aggregate wait: block outside the ledger lock; advance() waits for
        // each predecessor's physical stamp through this function's lane path.
        if let Some(cursor) = crate::startup_lane_tickets::engine_reader(image, stamp, true)? {
            let cursor = cursor.context("aggregate wait returned before retirement")?;
            unsafe { out.write(cursor) };
            return Ok(1);
        }
        loop {
            let (gate, device) = {
                let mut guard = ledger();
                let ledger = guard.get_or_insert_with(CompletionLedger::default);
                let step = (|| -> Result<Option<((vk::Semaphore, u64), ash::Device)>> {
                    match ledger.is_complete(stamp)? {
                        None => bail!("stamp {stamp:#x} was not issued by a native producer"),
                        Some(true) => {
                            unsafe { out.write(ledger.completion_delta(stamp)) };
                            Ok(None)
                        }
                        Some(false) => Ok(Some((
                            ledger
                                .gate(stamp)
                                .context("pending stamp without GPU gate")?,
                            ledger
                                .gpu
                                .as_ref()
                                .context("missing timelines")?
                                .device
                                .clone(),
                        ))),
                    }
                })();
                // Released owners drop after the lock (S1 LP 1.3.3).
                guard.release();
                match step? {
                    None => return Ok(1),
                    Some(next) => next,
                }
            };
            // Wait outside the lock so native submitters can make progress.
            // Bounded slices: the engine watchdog (30 s pump heartbeat) is
            // paused through its own guard cell while the GPU timeline is
            // pending, for at most PAUSE_LIMIT, so a hung GPU still ends in the
            // engine's kill with a diagnostic here instead of a silent hang.
            // The retire chain is RetireRetailFrameResultAndAdvance 0852235D
            // -> 02DE7C20 -> 00255CC0.
            let semaphores = [gate.0];
            let values = [gate.1];
            let started = std::time::Instant::now();
            let mut pause = unsafe { PauseGuard::new(image, PAUSE_LIMIT) };
            let mut logged = 0u64;
            loop {
                match unsafe {
                    device.wait_semaphores(
                        &vk::SemaphoreWaitInfo::default()
                            .semaphores(&semaphores)
                            .values(&values),
                        WAIT_SLICE.as_nanos() as u64,
                    )
                } {
                    Ok(()) => break,
                    Err(vk::Result::TIMEOUT) => {
                        let paused = pause.tick();
                        let secs = started.elapsed().as_secs();
                        if secs >= 2 && secs / 5 >= logged {
                            logged = secs / 5 + 1;
                            eprintln!(
                                "SkylineVice frame wait on {} pending for {secs}s (engine watchdog {})",
                                describe_stamp(stamp),
                                if paused { "paused" } else { "NOT paused" }
                            );
                        }
                    }
                    Err(error) => {
                        return Err(error).context("wait for completion timeline");
                    }
                }
            }
            drop(pause);
            let _ = pump_labels();
        }
    })
}

/// Empty-submission arm at 08524E17, 08BC0F85 and 000A876B, after the stock
/// stamp advance, list linking and lock release. 1 resumes after the console
/// EOP patch and submit (08524E80 / 08BC0FFC / 000A87F5), keeping the stock
/// E3BED00 store and ring release.
///
/// # Safety
/// `image` is the mapped title image.
pub unsafe fn frame_completion_empty(
    image: *const u8,
    lane: u64,
    counter: u64,
    dwords: u32,
) -> u32 {
    bridge("frame completion producer", || {
        if !unsafe { native_labels(image) } {
            return Ok(0);
        }
        ensure!(
            !acb_is_nonempty(dwords),
            "nonempty ACB ({dwords} dwords) on lane {lane}: console packets need a native recorder"
        );
        ensure!(lane < LANES as u64, "completion lane {lane} out of range");
        with_ledger(|ledger| ledger.issue_empty(lane as usize, counter))?;
        Ok(1)
    })
}

// ---------------------------------------------------------------------------
// Display reset decision at 044A2E83, before the destructive 044A2EB9 path.

static NATIVE_PRIMARY: AtomicU16 = AtomicU16::new(0);

/// Integration: publish the engine format byte of the native primary output
/// when the native device stage commits it (startup_output.rs, where
/// `context.primary_format` is set).
pub fn publish_native_primary_output(format: u8) {
    NATIVE_PRIMARY.store(0x100 | u16::from(format), Ordering::Release);
}

fn native_primary_format() -> Option<u8> {
    let value = NATIVE_PRIMARY.load(Ordering::Acquire);
    (value & 0x100 != 0).then_some(value as u8)
}

#[derive(Copy, Clone, Debug, Default)]
pub struct ResetCells {
    pub color_cell: u64,     // E7BBB58 RendererOutputColorTargetArray
    pub alt_cell: u64,       // E7BBB68 RendererAlternateOutputTargetArray
    pub secondary: u8,       // E7BBAAC
    pub format: u8,          // E7BBA94
    pub interval: u32,       // E3BE220 RetailAppPacingIntervalUsec
    pub mode: u8,            // E3BE228
    pub request: u8,         // E7BBB08 RetailAppSettingsControlByte
    pub committed_rate: u32, // E3BF2D4
    pub committed_hz: u32,   // E3BF2D8
    pub numerator: f32,      // 09C7C76C
}

impl ResetCells {
    unsafe fn read(image: *const u8) -> Self {
        let q = |rva: usize| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
        let d = |rva: usize| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let b = |rva: usize| unsafe { image.add(rva).read() };
        Self {
            color_cell: q(sv_core::sym!("WitnessR36C2WitnessG55") + 0x10000),
            alt_cell: q(sv_core::sym!("RendererAlternateOutputTargetArray") + 0x10000),
            secondary: b(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000),
            format: b(sv_core::sym!("RendererConfiguredPrimaryColorFormat") + 0x10000),
            interval: d(sv_core::sym!("RetailAppPacingIntervalUsec") + 0x10000),
            mode: b(sv_core::sym!("PrimAgcdirectArmStockOrderAndSteadyNoopImageOperand2") + 0x10000),
            request: b(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000),
            committed_rate: d(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000),
            committed_hz: d(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000),
            numerator: f32::from_bits(d(sv_core::sym!("FrameCompletionData09C7C76C") + 0x10000)),
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ResetDecision {
    /// Both legacy guest arrays exist: replay the stock decision.
    Stock,
    /// Native output matches the logical config and pacing is committed.
    NativeUnchanged,
    /// Same, with a rate request the regular finish pacing arm commits after
    /// its next accepted present (startup_frame_pacing::RegularPacing).
    NativeDeferredRate,
    Refuse(&'static str),
}

pub fn decide_display_reset(cells: ResetCells, native_format: Option<u8>) -> ResetDecision {
    if cells.color_cell != 0 && cells.alt_cell != 0 {
        return ResetDecision::Stock;
    }
    let Some(native_format) = native_format else {
        return ResetDecision::Refuse("no guest output arrays and no native primary output");
    };
    if cells.color_cell != 0 || cells.alt_cell != 0 {
        return ResetDecision::Refuse("guest output arrays alongside a native primary output");
    }
    if cells.secondary != 0 {
        return ResetDecision::Refuse(
            "secondary output requested: no native paired-output transaction",
        );
    }
    if cells.format != native_format {
        return ResetDecision::Refuse("primary format changed: no native recreate transaction");
    }
    // Stock 044A3204..044A3237: vcvtsi2ss / vdivss / vcvttss2si.
    let hz = cells.numerator / cells.interval as f32;
    if !hz.is_finite() || !(0.0..4_294_967_296.0).contains(&hz) {
        return ResetDecision::Refuse("invalid pacing interval");
    }
    if cells.committed_rate == u32::from(cells.request) && cells.committed_hz == hz as u32 {
        return ResetDecision::NativeUnchanged;
    }
    if cells.interval == 33_333 && cells.mode != 2 && matches!(cells.request, 2 | 0xff) {
        return ResetDecision::NativeDeferredRate;
    }
    ResetDecision::Refuse("unverified pacing change on native output")
}

/// 0 = stock decision, 1 = rejoin the camera tail at 044A3336, 2 = refuse.
///
/// # Safety
/// `image` is the mapped title image.
pub unsafe fn frame_display_reset(image: *const u8) -> u32 {
    bridge("display reset", || {
        match decide_display_reset(unsafe { ResetCells::read(image) }, native_primary_format()) {
            ResetDecision::Stock => Ok(0),
            ResetDecision::NativeUnchanged | ResetDecision::NativeDeferredRate => Ok(1),
            ResetDecision::Refuse(reason) => bail!("{reason}"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_snapshot_distinguishes_pending_and_empty_lanes() {
        let mut ledger = CompletionLedger::default();
        let snapshot = |ledger: &CompletionLedger| describe_lanes(ledger.lanes.each_ref().map(Lane::snapshot));
        assert_eq!(snapshot(&ledger), "ledger=cached");
        ledger.issue_empty(2, 1).unwrap();
        let first = ledger.issue_fake(2);
        ledger.issue_empty(2, 3).unwrap();
        ledger.issue_fake(2);
        ledger.retain(first, Arc::new(1u8)).unwrap();
        ledger.fake_signal[2] = 4;
        // The fake signal has advanced, but the witness must leave retirement to refresh.
        assert_eq!(
            snapshot(&ledger),
            "ledger=cached [lane=2 issued=4 completed=1 pending_gpu=2 first=Some(2) last=Some(4) retained=1 poisoned=false]"
        );
        ledger.refresh().unwrap();
        ledger.fail_gpu(join(3, 1));
        assert_eq!(
            snapshot(&ledger),
            "ledger=cached [lane=2 issued=4 completed=4 pending_gpu=0 first=None last=None retained=0 poisoned=false] \
             [lane=3 issued=0 completed=0 pending_gpu=0 first=None last=None retained=0 poisoned=true]"
        );
        ledger.take_graveyard().bury();
    }

    #[test]
    fn stock_gate_and_encoding() {
        assert!(!acb_is_nonempty(0));
        assert!(acb_is_nonempty(1));
        assert!(acb_is_nonempty(0xf_ffff));
        assert!(!acb_is_nonempty(0x10_0000));
        assert_eq!(split(join(3, 7)), (3, 7));
        assert_eq!(join(1, 1 << 56), 1 << 56); // bzhi 56 wraps the counter
    }

    #[test]
    fn empty_stamps_follow_lane_order() {
        let mut ledger = CompletionLedger::default();
        assert_eq!(ledger.is_complete(join(2, 0)).unwrap(), Some(true));
        assert_eq!(ledger.is_complete(join(2, 1)).unwrap(), None);
        assert!(ledger.issue_empty(2, 2).is_err());
        assert_eq!(ledger.issue_empty(2, 1).unwrap(), join(2, 1));
        assert_eq!(ledger.is_complete(join(2, 1)).unwrap(), Some(true));
        assert_eq!(ledger.completion_delta(join(2, 1)), 0);
        assert!(ledger.issue_gpu(2).is_err(), "no timelines installed");
        assert!(ledger.issue_empty(16, 1).is_err());
        ledger.fail_gpu(join(2, 2));
        assert_eq!(ledger.is_complete(join(2, 1)).unwrap(), None);
    }

    #[test]
    fn reset_decisions() {
        let steady = ResetCells {
            format: 0x1c,
            interval: 33_333,
            request: 2,
            committed_rate: 2,
            committed_hz: 30,
            numerator: 1_000_000.0,
            ..Default::default()
        };
        use ResetDecision::*;
        assert_eq!(decide_display_reset(steady, Some(0x1c)), NativeUnchanged);
        assert!(matches!(decide_display_reset(steady, None), Refuse(_)));
        assert_eq!(
            decide_display_reset(
                ResetCells {
                    color_cell: 1,
                    alt_cell: 1,
                    ..steady
                },
                None
            ),
            Stock
        );
        assert!(matches!(
            decide_display_reset(
                ResetCells {
                    color_cell: 1,
                    ..steady
                },
                Some(0x1c)
            ),
            Refuse(_)
        ));
        assert!(matches!(
            decide_display_reset(
                ResetCells {
                    secondary: 1,
                    ..steady
                },
                Some(0x1c)
            ),
            Refuse(_)
        ));
        assert!(matches!(
            decide_display_reset(
                ResetCells {
                    format: 0x1a,
                    ..steady
                },
                Some(0x1c)
            ),
            Refuse(_)
        ));
        let auto = ResetCells {
            request: 0xff,
            committed_rate: 17,
            ..steady
        };
        assert_eq!(decide_display_reset(auto, Some(0x1c)), NativeDeferredRate);
        assert!(matches!(
            decide_display_reset(ResetCells { mode: 2, ..auto }, Some(0x1c)),
            Refuse(_)
        ));
        assert!(matches!(
            decide_display_reset(
                ResetCells {
                    interval: 16_666,
                    ..auto
                },
                Some(0x1c)
            ),
            Refuse(_)
        ));
        assert!(matches!(
            decide_display_reset(
                ResetCells {
                    interval: 0,
                    ..steady
                },
                Some(0x1c)
            ),
            Refuse(_)
        ));
    }

    /// Real device: GPU-gated stamp, trailing empty stamp, retention to GPU
    /// last use, and the blocking reader export.
    #[test]
    fn vulkan_timeline_ledger() -> Result<()> {
        let _serial = tests_support::serial();
        use ash::Entry;
        let entry = unsafe { Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let result = (|| -> Result<()> {
            let physical = unsafe { instance.enumerate_physical_devices()? }
                .into_iter()
                .find(|p| {
                    let props = unsafe { instance.get_physical_device_properties(*p) };
                    props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU
                })
                .context("no discrete GPU")?;
            let props = unsafe { instance.get_physical_device_properties(physical) };
            let name = props.device_name_as_c_str()?.to_string_lossy().into_owned();
            eprintln!("ledger test device: {name}");
            let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .context("no compute queue")? as u32;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let mut timeline =
                vk::PhysicalDeviceTimelineSemaphoreFeatures::default().timeline_semaphore(true);
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut timeline),
                    None,
                )?
            };
            let run = (|| -> Result<()> {
                let queue = unsafe { device.get_device_queue(family, 0) };
                let mut kind = vk::SemaphoreTypeCreateInfo::default()
                    .semaphore_type(vk::SemaphoreType::TIMELINE)
                    .initial_value(0);
                let host = unsafe {
                    device.create_semaphore(
                        &vk::SemaphoreCreateInfo::default().push_next(&mut kind),
                        None,
                    )?
                };
                let mut ledger = CompletionLedger::default();
                unsafe { ledger.install_timelines(&device)? };
                ledger.issue_empty(1, 1)?;
                let gpu = ledger.issue_gpu(1)?;
                assert_eq!(gpu.stamp, join(1, 2));
                let trailing = ledger.issue_empty(1, 3)?;
                // Queue work that waits for the host, then signals the lane.
                let waits = [host];
                let wait_values = [1u64];
                let stages = [vk::PipelineStageFlags::ALL_COMMANDS];
                let signals = [gpu.semaphore];
                let signal_values = [gpu.value];
                let mut values = vk::TimelineSemaphoreSubmitInfo::default()
                    .wait_semaphore_values(&wait_values)
                    .signal_semaphore_values(&signal_values);
                let submit = vk::SubmitInfo::default()
                    .wait_semaphores(&waits)
                    .wait_dst_stage_mask(&stages)
                    .signal_semaphores(&signals)
                    .push_next(&mut values);
                unsafe { device.queue_submit(queue, &[submit], vk::Fence::null())? };
                let owner: Arc<dyn Send + Sync> = Arc::new(5u32);
                let weak = Arc::downgrade(&owner);
                ledger.retain(trailing, owner)?;
                assert_eq!(ledger.is_complete(join(1, 1))?, Some(true));
                assert_eq!(ledger.is_complete(gpu.stamp)?, Some(false));
                assert_eq!(ledger.is_complete(trailing)?, Some(false));
                assert!(
                    weak.upgrade().is_some(),
                    "owner retained before GPU last use"
                );
                // Install as the process ledger and exercise the blocking export.
                *ledger_slot() = Some(ledger);
                let label_image = vec![0u8; label_base_rva() + 8];
                let waiter = std::thread::spawn(move || {
                    let mut out = u64::MAX;
                    let status = unsafe {
                        frame_completion_wait(label_image.as_ptr(), trailing, &mut out)
                    };
                    (status, out)
                });
                std::thread::sleep(std::time::Duration::from_millis(50));
                assert!(
                    !waiter.is_finished(),
                    "reader returned before GPU completion"
                );
                unsafe {
                    device.signal_semaphore(
                        &vk::SemaphoreSignalInfo::default().semaphore(host).value(1),
                    )?
                };
                let (status, out) = waiter.join().unwrap();
                assert_eq!((status, out), (1, 0));
                let mut guard = ledger_slot();
                let ledger = guard.as_mut().unwrap();
                assert_eq!(ledger.is_complete(trailing)?, Some(true));
                assert!(weak.upgrade().is_none(), "owner released after completion");
                unsafe { ledger.release_timelines()? };
                *guard = None;
                unsafe { device.destroy_semaphore(host, None) };
                Ok(())
            })();
            unsafe {
                device.device_wait_idle()?;
                device.destroy_device(None);
            }
            run
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }

    fn ledger_slot() -> LedgerGuard {
        ledger()
    }

    #[test]
    fn cp1_stamp_issue_publish_and_lane_limit() {
        let mut ledger = CompletionLedger::default();
        // issue_empty completes at once.
        let empty = ledger.issue_empty(5, 1).unwrap();
        assert_eq!(ledger.is_complete(empty).unwrap(), Some(true));
        // A GPU stamp is pending until its (fake) timeline value is signalled.
        let gpu = ledger.issue_fake(5);
        assert_eq!(ledger.is_complete(gpu).unwrap(), Some(false));
        let trailing = ledger.issue_empty(5, 3).unwrap();
        assert_eq!(ledger.is_complete(trailing).unwrap(), Some(false), "empty stamps complete in lane order");
        ledger.fake_signal[5] = 2;
        assert_eq!(ledger.is_complete(gpu).unwrap(), Some(true));
        assert_eq!(ledger.is_complete(trailing).unwrap(), Some(true));
        // Lanes >= 13 have no E3BED00 slot: refused before any write.
        for lane in [PUBLISHED_LANES, LANES - 1] {
            assert!(unsafe { publish_last_stamp(std::ptr::null_mut(), join(lane, 1)) }.is_err());
        }
        // Lanes >= 16 are refused by the producers.
        assert!(ledger.issue_empty(LANES, 1).is_err());
    }

    #[test]
    fn cp2_sub70_and_sub255cc0_equivalents() {
        let mut ledger = CompletionLedger::default();
        let first = ledger.issue_fake(2);
        let second = ledger.issue_fake(2);
        // sub_70: is-stamp-complete.
        assert_eq!(ledger.is_complete(first).unwrap(), Some(false));
        assert_eq!(ledger.is_complete(join(2, 9)).unwrap(), None, "never issued");
        ledger.fake_signal[2] = 1;
        assert_eq!(ledger.is_complete(first).unwrap(), Some(true));
        assert_eq!(ledger.is_complete(second).unwrap(), Some(false));
        // sub_255CC0 result after completion: label minus stamp.
        assert_eq!(ledger.completion_delta(first), 0);
        ledger.fake_signal[2] = 2;
        ledger.refresh().unwrap();
        assert_eq!(ledger.completion_delta(first), 1);
        assert_eq!(ledger.completion_delta(second), 0);
        assert_eq!(ledger.gate(second), None, "no GPU half installed: no Vulkan gate");
    }

    #[test]
    fn retained_owners_leave_through_the_graveyard() {
        let mut ledger = CompletionLedger::default();
        let stamp = ledger.issue_fake(7);
        let owner: Arc<dyn Send + Sync> = Arc::new(1u8);
        let weak = Arc::downgrade(&owner);
        ledger.retain(stamp, owner).unwrap();
        ledger.fake_signal[7] = 1;
        ledger.refresh().unwrap();
        assert!(weak.upgrade().is_some(), "dropped only when the graveyard is buried");
        ledger.take_graveyard().bury();
        assert!(weak.upgrade().is_none());
        // Retain on a completed stamp also defers its drop.
        let done = ledger.issue_empty(7, 2).unwrap();
        let owner: Arc<dyn Send + Sync> = Arc::new(2u8);
        let weak = Arc::downgrade(&owner);
        ledger.retain(done, owner).unwrap();
        assert!(weak.upgrade().is_some());
        ledger.take_graveyard().bury();
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn retain_all_returns_owners_on_unknown_stamp() {
        let mut ledger = CompletionLedger::default();
        let owner: Arc<dyn Send + Sync> = Arc::new(3u8);
        let weak = Arc::downgrade(&owner);
        let (returned, _) = ledger.retain_all(join(FRAME_COMPLETION_LANE, 4), vec![owner]).unwrap_err();
        assert_eq!(returned.len(), 1, "owners come back, never dropped");
        drop(returned);
        assert!(weak.upgrade().is_none());
        let stamp = ledger.issue_fake(FRAME_COMPLETION_LANE);
        let owner: Arc<dyn Send + Sync> = Arc::new(4u8);
        let weak = Arc::downgrade(&owner);
        assert!(ledger.retain_all(stamp, vec![owner]).is_ok());
        ledger.take_graveyard().bury();
        assert!(weak.upgrade().is_some(), "retained until the stamp completes");
        ledger.fake_signal[FRAME_COMPLETION_LANE] = 1;
        ledger.refresh().unwrap();
        ledger.take_graveyard().bury();
        assert!(weak.upgrade().is_none());
    }

    /// Z2: owners handed to a frame stamp are released by its completion,
    /// observed from another thread, and a waiter on a third thread returns.
    #[test]
    fn handed_off_owners_release_on_stamp_completion_from_another_thread() {
        let _serial = tests_support::serial();
        let lane = FRAME_COMPLETION_LANE;
        let stamp = tests_support::process_issue_pending(lane);
        let owners: Vec<Arc<dyn Send + Sync>> = vec![Arc::new(1u8), Arc::new(2u16)];
        let weaks: Vec<_> = owners.iter().map(Arc::downgrade).collect();
        with_ledger(|ledger| ledger.retain_all(stamp, owners).map_err(|(_, error)| error)).unwrap();
        refresh_completion().unwrap();
        assert!(weaks.iter().all(|w| w.upgrade().is_some()), "pending stamp keeps owners");
        let waiter = std::thread::spawn(move || wait_for_stamp(stamp, std::time::Duration::from_secs(2)));
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            tests_support::process_complete(lane, stamp);
            tests_support::process_refresh();
        })
        .join()
        .unwrap();
        assert!(waiter.join().unwrap().unwrap(), "waiter sees the completion");
        assert!(weaks.iter().all(|w| w.upgrade().is_none()), "owners released by completion");
        let pending = tests_support::process_issue_pending(lane);
        assert!(!wait_for_stamp(pending, std::time::Duration::from_millis(30)).unwrap(), "bounded");
        tests_support::process_complete(lane, pending);
        assert!(wait_for_stamp(join(lane, 0x00ff_ffff), std::time::Duration::ZERO).is_err(), "never issued");
    }

    #[test]
    fn exports_stock_and_native() {
        let _process = tests_support::serial();
        let _serial = ledger_slot(); // keep other tests off the process ledger
        drop(_serial);
        let mut image = vec![0u8; label_base_rva() + 8];
        let mut out = 7u64;
        image[label_base_rva()] = 1; // legacy labels exist
        unsafe {
            assert_eq!(
                frame_completion_query(image.as_ptr(), 0, &mut out),
                0
            );
            assert_eq!(
                frame_completion_empty(image.as_ptr(), 4, 1, 0),
                0
            );
        }
        assert_eq!(out, 7);
        image[label_base_rva()] = 0;
        unsafe {
            assert_eq!(
                frame_completion_empty(image.as_ptr(), 4, 1, 3),
                2
            );
            assert_eq!(
                frame_completion_query(image.as_ptr(), join(4, 1), &mut out),
                2
            );
            assert_eq!(
                frame_completion_empty(image.as_ptr(), 4, 1, 0),
                1
            );
            assert_eq!(
                frame_completion_query(image.as_ptr(), join(4, 1), &mut out),
                1
            );
            assert_eq!(out, 1);
            assert_eq!(
                frame_completion_wait(image.as_ptr(), join(4, 1), &mut out),
                1
            );
            assert_eq!(out, 0);
        }
    }
}

/// Test fakes shared with `lifetime` tests (no Vulkan device).
#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;

    static SERIAL: Mutex<()> = Mutex::new(());

    /// Serialises tests that use the process ledger.
    pub(crate) fn serial() -> MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A private ledger with a host-driven fake timeline.
    #[derive(Default)]
    pub(crate) struct FakeLedger(CompletionLedger);

    impl FakeLedger {
        pub(crate) fn issue_pending(&mut self, lane: usize) -> u64 {
            self.0.issue_fake(lane)
        }
        pub(crate) fn issue_empty(&mut self, lane: usize) -> u64 {
            let next = self.0.lanes[lane].issued + 1;
            self.0.issue_empty(lane, next).unwrap()
        }
        pub(crate) fn complete(&mut self, lane: usize, stamp: u64) {
            let (_, counter) = split(stamp);
            self.0.fake_signal[lane] = self.0.fake_signal[lane].max(counter);
        }
        pub(crate) fn refresh(&mut self) {
            self.0.refresh().unwrap();
            self.0.take_graveyard().bury();
        }
    }

    pub(crate) fn retain_on(ledger: &mut FakeLedger, stamp: u64, owner: Arc<dyn Send + Sync>) {
        ledger.0.retain(stamp, owner).unwrap();
        ledger.0.take_graveyard().bury();
    }

    pub(crate) fn process_issue_pending(lane: usize) -> u64 {
        with_ledger(|l| Ok(l.issue_fake(lane))).unwrap()
    }

    pub(crate) fn process_retain(stamp: u64, owner: Arc<dyn Send + Sync>) {
        retain_until(stamp, owner).unwrap();
    }

    pub(crate) fn process_complete(lane: usize, stamp: u64) {
        let (_, counter) = split(stamp);
        with_ledger(|l| {
            l.fake_signal[lane] = l.fake_signal[lane].max(counter);
            Ok(())
        })
        .unwrap();
    }

    pub(crate) fn process_refresh() {
        refresh_completion().unwrap();
    }
}
