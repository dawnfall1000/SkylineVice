use std::fmt;
use std::num::NonZeroUsize;
use std::thread::{self, ThreadId};

#[path = "renderer_mode_zero.rs"]
pub(crate) mod mode_zero;

/// Logical dimensions from the title configuration or a native attachment view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Extent {
    width: u32,
    height: u32,
}

impl Extent {
    pub(crate) fn new(width: u32, height: u32) -> Result<Self, ContextError> {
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
pub(crate) struct Viewport {
    pub(crate) origin: [f32; 2],
    pub(crate) extent: [f32; 2],
    pub(crate) depth_range: [f32; 2],
}

impl Viewport {
    pub(crate) fn from_extent(extent: Option<Extent>) -> Self {
        Self {
            origin: [0.0, 0.0],
            extent: extent.map_or([0.0, 0.0], Extent::as_f32),
            depth_range: [0.0, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CpuDefaults {
    pub(crate) viewport: Viewport,
    /// The zero qword adjacent to the viewport at retail context +0x12200.
    pub(crate) adjacent_default: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AttachmentMetrics {
    pub(crate) extent: Extent,
    pub(crate) reciprocal: [f32; 2],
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
pub(crate) struct CpuState {
    pub(crate) defaults: CpuDefaults,
    pub(crate) attachments: Option<AttachmentMetrics>,
    pub(crate) viewport_needs_recording: bool,
}

/// Ties a context to a live guest renderer instance and one installation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WorkerContextKey {
    title_owner: NonZeroUsize,
    generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContextError {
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
pub(crate) struct RendererContextSlot {
    generation: u64,
    live: Option<LiveContext>,
}

impl RendererContextSlot {
    /// The bridge has verified the output request succeeded for `output_worker`.
    /// `title_owner` identifies the live renderer instance captured on entry.
    pub(crate) fn install(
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
    pub(crate) fn lower_cpu_defaults(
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
    pub(crate) fn set_attachment_extent(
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

    pub(crate) fn cpu_state(&self, key: WorkerContextKey) -> Result<CpuState, ContextError> {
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
    pub(crate) fn set_camera_viewport(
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
    pub(crate) fn mark_viewport_recorded(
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
    pub(crate) fn invalidate_recorded_viewport(
        &mut self,
        key: WorkerContextKey,
    ) -> Result<(), ContextError> {
        self.context_mut(key)?.recorded_viewport = None;
        Ok(())
    }

    /// The bridge quiesces external CPU and GPU users before retiring the owner.
    pub(crate) fn retire(&mut self, key: WorkerContextKey) -> Result<(), ContextError> {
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
