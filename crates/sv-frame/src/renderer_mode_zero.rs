use std::num::NonZeroUsize;
use std::thread::{self, ThreadId};

use anyhow::{Context, Result, ensure};

use super::{RendererContextSlot, WorkerContextKey};
use crate::startup_frame_commands::FrameCommands;

const WORKER_COUNT: usize = 4;
const RECORD_STRIDE: usize = 0x40;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeZeroWorkerKey {
    ordinal: usize,
    record: NonZeroUsize,
    incarnation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeZeroCallbackKey {
    worker: ModeZeroWorkerKey,
    request: NonZeroUsize,
    owner: NonZeroUsize,
    sequence: u64,
}

enum WorkerPhase {
    Reserved,
    Attached(ThreadId),
    Detached,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkerLane {
    Primary,
    Companion,
}

struct ModeZeroLane {
    cpu: RendererContextSlot,
    cpu_key: Option<WorkerContextKey>,
    commands: Option<FrameCommands>,
}

impl ModeZeroLane {
    fn new(generation: u64) -> Self {
        Self {
            cpu: RendererContextSlot {
                generation: generation - 1,
                live: None,
            },
            cpu_key: None,
            commands: None,
        }
    }

    fn attach(&mut self, thread: ThreadId, record: NonZeroUsize) -> Result<()> {
        self.cpu_key = Some(self.cpu.install(thread, record)?);
        Ok(())
    }

    fn detach(&mut self) -> Result<()> {
        self.cpu.retire(self.key()?)?;
        self.cpu_key = None;
        Ok(())
    }

    fn key(&self) -> Result<WorkerContextKey> {
        self.cpu_key.context("mode-zero lane is not attached")
    }
}

struct ModeZeroWorker {
    key: ModeZeroWorkerKey,
    phase: WorkerPhase,
    primary: ModeZeroLane,
    // This lane belongs to this exact primary incarnation and runs on its child.
    companion: Option<ModeZeroLane>,
    sequence: u64,
    callback: Option<ModeZeroCallbackKey>,
}

/// The scheduler's four mode-zero slots. The bridge synchronizes access and
/// keeps this pool alive through title worker shutdown and Vulkan retirement.
pub struct ModeZeroWorkerPool {
    record_base: NonZeroUsize,
    scheduler: ThreadId,
    incarnation: u64,
    workers: [Option<ModeZeroWorker>; WORKER_COUNT],
}

impl ModeZeroWorkerPool {
    /// Call on the title scheduler before the first constructor at 0x08BD1488.
    pub fn new(record_base: NonZeroUsize) -> Self {
        Self {
            record_base,
            scheduler: thread::current().id(),
            incarnation: 0,
            workers: std::array::from_fn(|_| None),
        }
    }

    /// Reserves the original no-companion route.
    pub fn reserve(
        &mut self,
        ordinal: u32,
        record: NonZeroUsize,
    ) -> Result<ModeZeroWorkerKey> {
        self.reserve_mode(ordinal, record, 0)
    }

    /// Reserves the primary and, for the verified mode 1, its companion.
    pub fn reserve_mode(
        &mut self,
        ordinal: u32,
        record: NonZeroUsize,
        mode: u8,
    ) -> Result<ModeZeroWorkerKey> {
        self.check_scheduler()?;
        ensure!(mode <= 1, "unsupported mode-zero companion mode");
        let ordinal = ordinal as usize;
        ensure!(
            ordinal < WORKER_COUNT,
            "mode-zero worker index out of range"
        );
        ensure!(
            self.record_base.get().checked_add(ordinal * RECORD_STRIDE) == Some(record.get()),
            "mode-zero worker record does not match its ordinal"
        );
        ensure!(
            self.workers[ordinal].is_none(),
            "mode-zero worker is already reserved"
        );
        let incarnation = self
            .incarnation
            .checked_add(1)
            .context("mode-zero worker incarnations exhausted")?;
        let primary_generation = incarnation
            .checked_mul(2)
            .context("mode-zero lane generations exhausted")?;
        let key = ModeZeroWorkerKey {
            ordinal,
            record,
            incarnation,
        };
        self.workers[ordinal] = Some(ModeZeroWorker {
            key,
            phase: WorkerPhase::Reserved,
            primary: ModeZeroLane::new(primary_generation),
            companion: (mode == 1).then(|| ModeZeroLane::new(primary_generation + 1)),
            sequence: 0,
            callback: None,
        });
        self.incarnation = incarnation;
        Ok(key)
    }

    /// Call from the real child after its title TLS role and ordinal are set.
    pub fn attach(
        &mut self,
        ordinal: u32,
        record: NonZeroUsize,
    ) -> Result<ModeZeroWorkerKey> {
        let current = thread::current().id();
        ensure!(
            current != self.scheduler,
            "mode-zero worker requires its child thread"
        );
        ensure!(
            !self.workers.iter().flatten().any(|worker| matches!(
                worker.phase,
                WorkerPhase::Attached(thread) if thread == current
            )),
            "title thread already owns a mode-zero worker"
        );
        let worker = self
            .workers
            .get_mut(ordinal as usize)
            .and_then(Option::as_mut)
            .filter(|worker| worker.key.record == record)
            .context("mode-zero worker reservation missing")?;
        ensure!(
            matches!(worker.phase, WorkerPhase::Reserved),
            "mode-zero worker cannot attach"
        );
        worker.primary.attach(current, record)?;
        if let Some(companion) = worker.companion.as_mut() {
            if let Err(error) = companion.attach(current, record) {
                worker.primary.detach()?;
                return Err(error);
            }
        }
        worker.phase = WorkerPhase::Attached(current);
        Ok(worker.key)
    }

    /// Call after the original request wait/dequeue and ownership acquisition.
    /// `request` is the real dequeued pointer and `owner` is its first qword.
    pub fn begin_callback(
        &mut self,
        key: ModeZeroWorkerKey,
        request: NonZeroUsize,
        owner: NonZeroUsize,
    ) -> Result<ModeZeroCallbackKey> {
        let worker = self.attached(key)?;
        ensure!(
            worker.callback.is_none(),
            "mode-zero callback is already active"
        );
        let sequence = worker
            .sequence
            .checked_add(1)
            .context("mode-zero callback sequences exhausted")?;
        for lane in worker.lanes_mut() {
            lane.cpu.invalidate_recorded_viewport(lane.key()?)?;
        }
        let callback = ModeZeroCallbackKey {
            worker: key,
            request,
            owner,
            sequence,
        };
        worker.sequence = sequence;
        worker.callback = Some(callback);
        Ok(callback)
    }

    /// The recorder uses this context for the active job's logical producers.
    pub fn cpu(
        &mut self,
        callback: ModeZeroCallbackKey,
        lane: WorkerLane,
    ) -> Result<(&mut RendererContextSlot, WorkerContextKey)> {
        let lane = self.active_callback(callback)?.lane_mut(lane)?;
        let key = lane.key()?;
        Ok((&mut lane.cpu, key))
    }

    /// Adopt this child's real recorder at its first GPU producer. The bridge
    /// keeps its Vulkan device and queue alive through retirement.
    pub fn install_commands(
        &mut self,
        callback: ModeZeroCallbackKey,
        lane: WorkerLane,
        commands: FrameCommands,
    ) -> Result<()> {
        let lane = self.active_callback(callback)?.lane_mut(lane)?;
        ensure!(
            lane.commands.is_none(),
            "mode-zero commands already installed"
        );
        ensure!(
            commands.active().is_none(),
            "mode-zero command owner is already recording"
        );
        lane.commands = Some(commands);
        Ok(())
    }

    /// Retains the same per-child command owner across callbacks. Graphics
    /// queue synchronization and submitted resource lifetimes are the bridge's.
    pub fn commands(
        &mut self,
        callback: ModeZeroCallbackKey,
        lane: WorkerLane,
    ) -> Result<&mut FrameCommands> {
        self.active_callback(callback)?
            .lane_mut(lane)?
            .commands
            .as_mut()
            .context("mode-zero command owner missing")
    }

    /// Ends CPU callback ownership. Submitted command storage remains owned by
    /// the slot, and original event signals are still the bridge's responsibility.
    pub fn finish_callback(&mut self, callback: ModeZeroCallbackKey) -> Result<()> {
        let worker = self.active_callback(callback)?;
        ensure!(
            worker.lanes_mut().all(|lane| lane
                .commands
                .as_ref()
                .and_then(FrameCommands::active)
                .is_none()),
            "mode-zero callback still has an active command recording"
        );
        worker.callback = None;
        Ok(())
    }

    /// Call on child exit after the final callback and before thread teardown.
    pub fn detach(&mut self, key: ModeZeroWorkerKey) -> Result<()> {
        let worker = self.attached(key)?;
        ensure!(
            worker.callback.is_none(),
            "mode-zero worker still has an active callback"
        );
        if let Some(companion) = worker.companion.as_mut() {
            companion.detach()?;
        }
        worker.primary.detach()?;
        worker.phase = WorkerPhase::Detached;
        Ok(())
    }

    /// Only call if this reservation never launched a thread.
    pub fn cancel_unlaunched(&mut self, key: ModeZeroWorkerKey) -> Result<()> {
        self.check_scheduler()?;
        ensure!(
            matches!(self.worker_mut(key)?.phase, WorkerPhase::Reserved),
            "mode-zero worker has already attached"
        );
        self.workers[key.ordinal] = None;
        Ok(())
    }

    /// The original join owner has the slot and record, while the child's
    /// incarnation key has already left TLS. Resolve it from the live slot.
    pub fn retire_record_after_join(
        &mut self,
        ordinal: u32,
        record: NonZeroUsize,
    ) -> Result<[Option<FrameCommands>; 2]> {
        let key = self
            .workers
            .get(ordinal as usize)
            .context("mode-zero worker index out of range")?
            .as_ref()
            .context("mode-zero worker reservation missing")?
            .key;
        ensure!(key.record == record, "mode-zero retirement record mismatch");
        self.retire_after_join(key)
    }

    /// Call from the shutdown owner after the original join. Destroy returned
    /// recorders outside the pool lock in companion then primary order, after
    /// fulfilling queue dependencies. FrameCommands drains its real fences.
    pub fn retire_after_join(
        &mut self,
        key: ModeZeroWorkerKey,
    ) -> Result<[Option<FrameCommands>; 2]> {
        let worker = self.worker_mut(key)?;
        ensure!(
            matches!(worker.phase, WorkerPhase::Detached),
            "mode-zero child has not detached"
        );
        let commands = [
            worker
                .companion
                .as_mut()
                .and_then(|lane| lane.commands.take()),
            worker.primary.commands.take(),
        ];
        self.workers[key.ordinal] = None;
        Ok(commands)
    }

    fn check_scheduler(&self) -> Result<()> {
        ensure!(
            thread::current().id() == self.scheduler,
            "mode-zero scheduler thread changed"
        );
        Ok(())
    }

    fn worker_mut(&mut self, key: ModeZeroWorkerKey) -> Result<&mut ModeZeroWorker> {
        self.workers[key.ordinal]
            .as_mut()
            .filter(|worker| worker.key == key)
            .context("mode-zero worker key is stale")
    }

    fn attached(&mut self, key: ModeZeroWorkerKey) -> Result<&mut ModeZeroWorker> {
        let worker = self.worker_mut(key)?;
        let WorkerPhase::Attached(thread) = worker.phase else {
            anyhow::bail!("mode-zero worker is not attached");
        };
        ensure!(
            thread == thread::current().id(),
            "mode-zero worker thread changed"
        );
        Ok(worker)
    }

    fn active_callback(&mut self, callback: ModeZeroCallbackKey) -> Result<&mut ModeZeroWorker> {
        let worker = self.attached(callback.worker)?;
        ensure!(
            worker.callback == Some(callback),
            "mode-zero callback key is stale"
        );
        Ok(worker)
    }
}

impl ModeZeroWorker {
    fn lane_mut(&mut self, lane: WorkerLane) -> Result<&mut ModeZeroLane> {
        match lane {
            WorkerLane::Primary => Ok(&mut self.primary),
            WorkerLane::Companion => self
                .companion
                .as_mut()
                .context("mode-zero companion is absent"),
        }
    }

    fn lanes_mut(&mut self) -> impl Iterator<Item = &mut ModeZeroLane> {
        std::iter::once(&mut self.primary).chain(self.companion.iter_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer_context::ContextError;

    fn address(value: usize) -> NonZeroUsize {
        NonZeroUsize::new(value).unwrap()
    }

    #[test]
    fn reservations_use_the_original_bank_stride_and_fresh_incarnations() {
        let mut pool = ModeZeroWorkerPool::new(address(0x1000));
        assert!(pool.reserve(4, address(0x1100)).is_err());
        assert!(pool.reserve(1, address(0x1000)).is_err());
        let first = pool.reserve(1, address(0x1040)).unwrap();
        assert!(pool.reserve(1, address(0x1040)).is_err());
        assert!(pool.attach(1, address(0x1040)).is_err());
        assert!(pool.retire_after_join(first).is_err());
        pool.cancel_unlaunched(first).unwrap();
        let second = pool.reserve(1, address(0x1040)).unwrap();
        assert_ne!(first, second);
        assert!(pool.cancel_unlaunched(first).is_err());
        pool.cancel_unlaunched(second).unwrap();
    }

    #[test]
    fn joined_record_retires_only_the_matching_detached_worker_once() {
        for mode in [0, 1] {
            let record = address(0x10c0);
            let mut pool = ModeZeroWorkerPool::new(address(0x1000));
            let key = pool.reserve_mode(3, record, mode).unwrap();
            assert!(pool.retire_record_after_join(3, record).is_err());
            let mut pool = thread::spawn(move || {
                assert_eq!(pool.attach(3, record).unwrap(), key);
                assert!(pool.retire_record_after_join(3, record).is_err());
                pool.detach(key).unwrap();
                pool
            })
            .join()
            .unwrap();

            assert!(pool.retire_record_after_join(4, record).is_err());
            assert!(pool.retire_record_after_join(2, record).is_err());
            assert!(pool.retire_record_after_join(3, address(0x1080)).is_err());
            let commands = pool.retire_record_after_join(3, record).unwrap();
            assert!(commands.iter().all(Option::is_none));
            assert!(pool.retire_record_after_join(3, record).is_err());
            let next = pool.reserve_mode(3, record, mode).unwrap();
            assert_ne!(key, next);
            pool.cancel_unlaunched(next).unwrap();
        }
    }

    #[test]
    fn child_owns_callback_state_until_finish_and_detach() {
        let mut pool = ModeZeroWorkerPool::new(address(0x1000));
        let first = pool.reserve(0, address(0x1000)).unwrap();
        let second = pool.reserve(1, address(0x1040)).unwrap();
        let mut pool = thread::spawn(move || {
            assert!(pool.reserve(2, address(0x1080)).is_err());
            assert_eq!(pool.attach(0, address(0x1000)).unwrap(), first);
            assert!(pool.attach(1, address(0x1040)).is_err());
            let callback = pool.begin_callback(first, address(1), address(2)).unwrap();
            let (cpu, key) = pool.cpu(callback, WorkerLane::Primary).unwrap();
            assert_eq!(cpu.cpu_state(key), Err(ContextError::DefaultsPending));
            assert!(pool.cpu(callback, WorkerLane::Companion).is_err());
            assert!(pool.commands(callback, WorkerLane::Primary).is_err());
            assert!(pool.detach(first).is_err());
            assert!(pool.begin_callback(first, address(1), address(2)).is_err());
            assert!(pool.begin_callback(second, address(1), address(2)).is_err());
            pool.finish_callback(callback).unwrap();
            let next = pool.begin_callback(first, address(1), address(2)).unwrap();
            assert_ne!(next, callback);
            assert!(pool.finish_callback(callback).is_err());
            pool.finish_callback(next).unwrap();
            pool.detach(first).unwrap();
            pool
        })
        .join()
        .unwrap();
        assert!(
            pool.retire_after_join(first)
                .unwrap()
                .iter()
                .all(Option::is_none)
        );
        assert!(pool.retire_after_join(first).is_err());
        pool.cancel_unlaunched(second).unwrap();
    }

    #[test]
    fn selected_companion_owns_independent_state_for_the_same_child() {
        let record = address(0x1000);
        let mut pool = ModeZeroWorkerPool::new(record);
        assert!(pool.reserve_mode(0, record, 2).is_err());
        let worker = pool.reserve_mode(0, record, 1).unwrap();

        let mut pool = thread::spawn(move || {
            assert_eq!(pool.attach(0, record).unwrap(), worker);
            let callback = pool.begin_callback(worker, address(1), address(2)).unwrap();
            let (primary, primary_key) = pool.cpu(callback, WorkerLane::Primary).unwrap();
            let extent = crate::renderer_context::Extent::new(1, 1).unwrap();
            primary.lower_cpu_defaults(primary_key, extent).unwrap();
            let (companion, companion_key) = pool.cpu(callback, WorkerLane::Companion).unwrap();
            assert_ne!(primary_key, companion_key);
            assert_eq!(
                companion.cpu_state(primary_key),
                Err(ContextError::StaleOwner)
            );
            assert_eq!(
                companion.cpu_state(companion_key),
                Err(ContextError::DefaultsPending)
            );
            pool.finish_callback(callback).unwrap();
            pool.detach(worker).unwrap();
            pool
        })
        .join()
        .unwrap();

        assert!(
            pool.retire_after_join(worker)
                .unwrap()
                .iter()
                .all(Option::is_none)
        );
        let next = pool.reserve_mode(0, record, 1).unwrap();
        assert_ne!(worker, next);
        pool.cancel_unlaunched(next).unwrap();
    }
}
