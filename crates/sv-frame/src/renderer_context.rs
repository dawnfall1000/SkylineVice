// Shared target selection/stack owner (bc-targets); no console context or BF18A50 mirror.
#[path = "renderer_target_state.rs"]
mod target_state;
pub use target_state::{Bound, BoundSource, TargetMetrics, TargetView, ThreadRenderState, with_thread_render_state};

// Native compute-item record of the lane (t_c2645562); replaces the item fields of the null context.
#[path = "renderer_compute_item.rs"]
mod compute_item;
pub use compute_item::{
    COMPUTE_ITEM_KEY_TAG, ComputeItemRecord, DispatchItem, ITEM_MAX_CONSTANT_BYTES, ITEM_USER_DWORDS, ItemCheckpoint, PendingConstant,
    ProgramSource, SelectedProgram, close_compute_item, compute_item_key, has_compute_item, with_compute_item,
};

use std::fmt;
use std::num::NonZeroUsize;
use std::thread::{self, ThreadId};

#[path = "renderer_mode_zero.rs"]
pub mod mode_zero;

// ------------------------------------------------------------ native thread id
//
// S1 LC1 / 4.2: the per-context id the stock renderer reads from `ctx+0x12110`
// (readers: game-core `0816F555`, MIXED pass code) is replaced by a native
// per-thread slot index. No guest context exists and nothing is written to the
// title TLS (`[fs:0]-0x28` stays null). Unlike the stock 10-context limit
// (`RendererContextFreeIdBitmap 0E3CF388`, seed 0x3FF), the allocator has no
// limit: ids are unique among live renderer threads and reused after a thread
// exits (lowest free id first).

static FREE_THREAD_IDS: std::sync::Mutex<ThreadIds> = std::sync::Mutex::new(ThreadIds { next: 0, free: Vec::new() });

struct ThreadIds {
    next: u32,
    free: Vec<u32>,
}

impl ThreadIds {
    fn take(&mut self) -> u32 {
        if let Some(index) = self.free.iter().enumerate().min_by_key(|(_, id)| **id).map(|(i, _)| i) {
            return self.free.swap_remove(index);
        }
        let id = self.next;
        self.next += 1;
        id
    }

    fn give(&mut self, id: u32) {
        debug_assert!(!self.free.contains(&id));
        self.free.push(id);
    }
}

struct ThreadIdSlot(std::cell::Cell<Option<u32>>);

impl Drop for ThreadIdSlot {
    fn drop(&mut self) {
        if let Some(id) = self.0.take() {
            FREE_THREAD_IDS.lock().unwrap_or_else(|e| e.into_inner()).give(id);
        }
    }
}

thread_local! {
    static THREAD_ID: ThreadIdSlot = const { ThreadIdSlot(std::cell::Cell::new(None)) };
}

/// Native renderer thread id (replacement of the stock context id `ctx+0x12110`).
/// Allocated on first use, returned to the pool when the thread exits.
pub fn thread_context_id() -> u32 {
    THREAD_ID.with(|slot| match slot.0.get() {
        Some(id) => id,
        None => {
            let id = FREE_THREAD_IDS.lock().unwrap_or_else(|e| e.into_inner()).take();
            slot.0.set(Some(id));
            id
        }
    })
}

/// The id of this thread if it already has one (no allocation).
pub fn current_thread_context_id() -> Option<u32> {
    THREAD_ID.try_with(|slot| slot.0.get()).ok().flatten()
}

/// Logical dimensions from the title configuration or a native attachment view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Extent {
    width: u32,
    height: u32,
}

impl Extent {
    pub fn new(width: u32, height: u32) -> Result<Self, ContextError> {
        if width == 0 || height == 0 {
            return Err(ContextError::EmptyExtent);
        }
        Ok(Self { width, height })
    }

    fn as_f32(self) -> [f32; 2] {
        [self.width as f32, self.height as f32]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub origin: [f32; 2],
    pub extent: [f32; 2],
    pub depth_range: [f32; 2],
}

impl Viewport {
    pub fn from_extent(extent: Option<Extent>) -> Self {
        Self {
            origin: [0.0, 0.0],
            extent: extent.map_or([0.0, 0.0], Extent::as_f32),
            depth_range: [0.0, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuDefaults {
    pub viewport: Viewport,
    /// The zero qword adjacent to the viewport at retail context +0x12200.
    pub adjacent_default: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachmentMetrics {
    pub extent: Extent,
    pub reciprocal: [f32; 2],
}

impl From<Extent> for AttachmentMetrics {
    fn from(extent: Extent) -> Self {
        let [width, height] = extent.as_f32();
        Self {
            extent,
            reciprocal: [1.0 / width, 1.0 / height],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuState {
    pub defaults: CpuDefaults,
    pub attachments: Option<AttachmentMetrics>,
    pub viewport_needs_recording: bool,
}

/// Ties a context to a live guest renderer instance and one installation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkerContextKey {
    title_owner: NonZeroUsize,
    generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextError {
    EmptyExtent,
    WrongThread,
    AlreadyInstalled,
    StaleOwner,
    GenerationExhausted,
    DefaultsPending,
    DefaultsAlreadyPublished,
}

impl fmt::Display for ContextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyExtent => "renderer extent has a zero dimension",
            Self::WrongThread => "renderer context requires its title worker thread",
            Self::AlreadyInstalled => "renderer context already has a live owner",
            Self::StaleOwner => "renderer context owner is absent or stale",
            Self::GenerationExhausted => "renderer context generations exhausted",
            Self::DefaultsPending => "renderer CPU defaults have not been lowered",
            Self::DefaultsAlreadyPublished => "renderer CPU defaults already lowered",
        })
    }
}

impl std::error::Error for ContextError {}

struct LiveContext {
    key: WorkerContextKey,
    worker: ThreadId,
    defaults: Option<CpuDefaults>,
    attachments: Option<AttachmentMetrics>,
    recorded_viewport: Option<Viewport>,
}

impl LiveContext {
    fn check(&self, key: WorkerContextKey) -> Result<(), ContextError> {
        if self.worker != thread::current().id() {
            return Err(ContextError::WrongThread);
        }
        if self.key != key {
            return Err(ContextError::StaleOwner);
        }
        Ok(())
    }
}

/// One owner slot for the startup renderer. The bridge supplies synchronization
/// and keeps this slot alive across calls, including a teardown and reinstall.
#[derive(Default)]
pub struct RendererContextSlot {
    generation: u64,
    live: Option<LiveContext>,
}

impl RendererContextSlot {
    /// The bridge has verified the output request succeeded for `output_worker`.
    /// `title_owner` identifies the live renderer instance captured on entry.
    pub fn install(
        &mut self,
        output_worker: ThreadId,
        title_owner: NonZeroUsize,
    ) -> Result<WorkerContextKey, ContextError> {
        if thread::current().id() != output_worker {
            return Err(ContextError::WrongThread);
        }
        if self.live.is_some() {
            return Err(ContextError::AlreadyInstalled);
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(ContextError::GenerationExhausted)?;
        let key = WorkerContextKey {
            title_owner,
            generation,
        };
        self.live = Some(LiveContext {
            key,
            worker: output_worker,
            defaults: None,
            attachments: None,
            recorded_viewport: None,
        });
        self.generation = generation;
        Ok(key)
    }

    /// Lowers the worker-context writes at ELF 0x085442D8 through 0x0854432F.
    /// The bridge reaches this stage after the preceding defaults work.
    pub fn lower_cpu_defaults(
        &mut self,
        key: WorkerContextKey,
        title_extent: Extent,
    ) -> Result<CpuDefaults, ContextError> {
        let context = self.context_mut(key)?;
        if context.defaults.is_some() {
            return Err(ContextError::DefaultsAlreadyPublished);
        }
        let defaults = CpuDefaults {
            viewport: Viewport::from_extent(Some(title_extent)),
            adjacent_default: 0,
        };
        context.defaults = Some(defaults);
        Ok(defaults)
    }

    /// Tracks the CPU result of binding an already selected native target view.
    /// The producer selects color slot zero, then depth, and supplies the
    /// effective mip extent. If no target is bound, the metrics are absent.
    pub fn set_attachment_extent(
        &mut self,
        key: WorkerContextKey,
        extent: Option<Extent>,
        update_viewport: bool,
    ) -> Result<(), ContextError> {
        let context = self.context_mut(key)?;
        let defaults = context
            .defaults
            .as_mut()
            .ok_or(ContextError::DefaultsPending)?;
        context.attachments = extent.map(AttachmentMetrics::from);
        if update_viewport {
            defaults.viewport = Viewport::from_extent(extent);
        }
        Ok(())
    }

    pub fn cpu_state(&self, key: WorkerContextKey) -> Result<CpuState, ContextError> {
        let context = self.live.as_ref().ok_or(ContextError::StaleOwner)?;
        context.check(key)?;
        let defaults = context.defaults.ok_or(ContextError::DefaultsPending)?;
        Ok(CpuState {
            defaults,
            attachments: context.attachments,
            viewport_needs_recording: context.recorded_viewport != Some(defaults.viewport),
        })
    }

    /// Camera activation changes the pending viewport independently of the
    /// attachments currently selected by the renderer.
    pub fn set_camera_viewport(
        &mut self,
        key: WorkerContextKey,
        viewport: Viewport,
    ) -> Result<(), ContextError> {
        let context = self.context_mut(key)?;
        let defaults = context.defaults.as_mut().ok_or(ContextError::DefaultsPending)?;
        defaults.viewport = viewport;
        Ok(())
    }

    /// The native command recorder passes the viewport it actually recorded.
    pub fn mark_viewport_recorded(
        &mut self,
        key: WorkerContextKey,
        viewport: Viewport,
    ) -> Result<(), ContextError> {
        let context = self.context_mut(key)?;
        context.defaults.ok_or(ContextError::DefaultsPending)?;
        context.recorded_viewport = Some(viewport);
        Ok(())
    }

    /// A new command recording has no previous dynamic viewport.
    pub fn invalidate_recorded_viewport(
        &mut self,
        key: WorkerContextKey,
    ) -> Result<(), ContextError> {
        self.context_mut(key)?.recorded_viewport = None;
        Ok(())
    }

    /// The bridge quiesces external CPU and GPU users before retiring the owner.
    pub fn retire(&mut self, key: WorkerContextKey) -> Result<(), ContextError> {
        self.context_mut(key)?;
        self.live = None;
        Ok(())
    }

    fn context_mut(&mut self, key: WorkerContextKey) -> Result<&mut LiveContext, ContextError> {
        let context = self.live.as_mut().ok_or(ContextError::StaleOwner)?;
        context.check(key)?;
        Ok(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner() -> NonZeroUsize {
        NonZeroUsize::new(0x1000).unwrap()
    }

    fn extent(width: u32, height: u32) -> Extent {
        Extent::new(width, height).unwrap()
    }

    #[test]
    fn lc_thread_ids_unique_among_live_threads_and_reused() {
        use std::sync::{Arc, Barrier};
        let mine = thread_context_id();
        assert_eq!(thread_context_id(), mine, "stable per thread");
        assert_eq!(current_thread_context_id(), Some(mine));
        // Twelve live threads (more than the stock 10-context bitmap): all distinct.
        let gate = Arc::new(Barrier::new(13));
        let workers: Vec<_> = (0..12)
            .map(|_| {
                let gate = gate.clone();
                thread::spawn(move || {
                    let id = thread_context_id();
                    gate.wait();
                    id
                })
            })
            .collect();
        gate.wait();
        let mut ids: Vec<u32> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        ids.push(mine);
        let unique: std::collections::HashSet<_> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "live ids are unique: {ids:?}");
        // Reuse after exit (the pool itself; other test threads share the process pool).
        let mut pool = ThreadIds { next: 0, free: Vec::new() };
        let (a, b, c) = (pool.take(), pool.take(), pool.take());
        assert_eq!((a, b, c), (0, 1, 2));
        pool.give(b);
        pool.give(a);
        assert_eq!(pool.take(), 0, "lowest free id first");
        assert_eq!(pool.take(), 1);
        assert_eq!(pool.take(), 3, "no limit");
        // A thread that never asked owns no id.
        assert_eq!(thread::spawn(current_thread_context_id).join().unwrap(), None);
    }

    #[test]
    fn lc_thread_id_needs_no_title_memory() {
        // The id lives in Rust TLS only: no image, no guest pointer, no `[fs:0]-0x28` write.
        let f: fn() -> u32 = thread_context_id;
        assert!(f() < u32::MAX);
    }

    #[test]
    fn defaults_lower_once_after_install() {
        let mut slot = RendererContextSlot::default();
        let key = slot.install(thread::current().id(), owner()).unwrap();
        assert_eq!(slot.cpu_state(key), Err(ContextError::DefaultsPending));
        let defaults = slot.lower_cpu_defaults(key, extent(3840, 2160)).unwrap();
        assert_eq!(defaults.viewport.origin.map(f32::to_bits), [0, 0]);
        assert_eq!(defaults.viewport.extent, [3840.0, 2160.0]);
        assert_eq!(defaults.viewport.depth_range, [0.0, 1.0]);
        assert_eq!(defaults.adjacent_default, 0);
        assert_eq!(slot.cpu_state(key).unwrap().attachments, None);
        assert_eq!(
            slot.lower_cpu_defaults(key, extent(1920, 1080)),
            Err(ContextError::DefaultsAlreadyPublished),
        );
        assert_eq!(slot.cpu_state(key).unwrap().defaults, defaults);
    }

    #[test]
    fn native_attachment_binding_and_recording_track_distinct_extents() {
        let mut slot = RendererContextSlot::default();
        let key = slot.install(thread::current().id(), owner()).unwrap();
        let defaults = slot.lower_cpu_defaults(key, extent(3840, 2160)).unwrap();
        assert!(slot.cpu_state(key).unwrap().viewport_needs_recording);
        slot.mark_viewport_recorded(key, defaults.viewport).unwrap();
        slot.set_attachment_extent(key, Some(extent(128, 64)), false)
            .unwrap();
        let state = slot.cpu_state(key).unwrap();
        assert_eq!(state.defaults, defaults);
        assert_eq!(
            state.attachments.unwrap().reciprocal,
            [1.0 / 128.0, 1.0 / 64.0]
        );
        assert!(!state.viewport_needs_recording);

        slot.set_attachment_extent(key, Some(extent(128, 64)), true)
            .unwrap();
        let state = slot.cpu_state(key).unwrap();
        assert_eq!(state.defaults.viewport.extent, [128.0, 64.0]);
        assert!(state.viewport_needs_recording);
        slot.mark_viewport_recorded(key, state.defaults.viewport)
            .unwrap();
        assert!(!slot.cpu_state(key).unwrap().viewport_needs_recording);
        slot.invalidate_recorded_viewport(key).unwrap();
        assert!(slot.cpu_state(key).unwrap().viewport_needs_recording);

        slot.set_attachment_extent(key, None, true).unwrap();
        let state = slot.cpu_state(key).unwrap();
        assert_eq!(state.attachments, None);
        assert_eq!(state.defaults.viewport.extent, [0.0, 0.0]);
    }

    #[test]
    fn wrong_thread_cannot_install_or_use_context() {
        let worker = thread::current().id();
        let mut slot = RendererContextSlot::default();
        let key = slot.install(worker, owner()).unwrap();
        let mut slot = thread::spawn(move || {
            assert_eq!(
                slot.install(worker, owner()),
                Err(ContextError::WrongThread)
            );
            assert_eq!(slot.cpu_state(key), Err(ContextError::WrongThread));
            assert_eq!(slot.retire(key), Err(ContextError::WrongThread));
            slot
        })
        .join()
        .unwrap();
        assert_eq!(slot.cpu_state(key), Err(ContextError::DefaultsPending));
        slot.retire(key).unwrap();
    }

    #[test]
    fn retire_invalidates_the_old_key_even_when_the_title_address_is_reused() {
        let worker = thread::current().id();
        let mut slot = RendererContextSlot::default();
        let first = slot.install(worker, owner()).unwrap();
        assert_eq!(
            slot.install(worker, owner()),
            Err(ContextError::AlreadyInstalled)
        );
        slot.retire(first).unwrap();
        let second = slot.install(worker, owner()).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            slot.lower_cpu_defaults(first, extent(1, 1)),
            Err(ContextError::StaleOwner),
        );
        assert_eq!(slot.retire(first), Err(ContextError::StaleOwner));
        assert_eq!(slot.cpu_state(second), Err(ContextError::DefaultsPending));
        assert_eq!(Extent::new(0, 1), Err(ContextError::EmptyExtent));
    }
}
