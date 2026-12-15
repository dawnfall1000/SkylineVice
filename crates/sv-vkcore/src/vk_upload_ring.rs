//! Raw streaming uploads on the renderer's graphics queue (Vulkan 1.3).
//!
//! Integration: construct `UploadQueue` with the renderer's existing instance,
//! device and graphics queue. `UploadQueue::arena` provides a clonable producer
//! for producers. Fill a write lease completely, then pass the filled lease
//! and native destination to `UploadQueue::submit`. Poll with `collect`. Keep the batch on rejection for retry or cancellation.
//!
//! The renderer serializes access to its graphics queue and submits consumers
//! on that same queue after the upload, with scopes matching the actual uses.
//! All exclusive targets must already belong to this family. Queue-family
//! transfers, prior work on other queues and cross-queue consumers require
//! renderer-owned semaphore dependencies and matching release/acquire
//! barriers before or after this queue's submissions.
//! Copy completion retires staging and command buffers. The renderer holds
//! the destination through its separate final consumer completion using its
//! existing resource retirement path.
use ash::{vk, Device, Instance};
use std::fmt;
use std::ops::Range;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static NEXT_QUEUE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadError {
    Invalid(&'static str),
    Backpressure,
    Vulkan(vk::Result),
}

impl From<vk::Result> for UploadError {
    fn from(error: vk::Result) -> Self {
        Self::Vulkan(error)
    }
}

impl fmt::Display for UploadError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => out.write_str(reason),
            Self::Backpressure => out.write_str("streaming upload budget is occupied"),
            Self::Vulkan(error) => write!(out, "Vulkan streaming upload: {error}"),
        }
    }
}

impl std::error::Error for UploadError {}

pub type Result<T> = std::result::Result<T, UploadError>;

#[derive(Clone, Copy)]
pub struct UploadLimits {
    pub bytes: u64,
    pub leases: usize,
    pub batches: u32,
    pub copies_per_batch: usize,
}

struct FreeRanges {
    spans: Vec<Range<u64>>,
    live: usize,
}

struct Mapping {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    base: NonNull<u8>,
    capacity: u64,
    atom: u64,
    coherent: bool,
    max_leases: usize,
    free: Mutex<FreeRanges>,
}

// Pointers are only exposed through unique leases. Atom-aligned allocation
// prevents a noncoherent flush from touching any neighboring slice in use.
unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}

impl Drop for Mapping {
    fn drop(&mut self) {
        unsafe {
            self.device.unmap_memory(self.memory);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

#[derive(Clone)]
pub struct UploadArena(Arc<Mapping>);

impl UploadArena {
    /// Alignment applies to the Vulkan buffer offset. Windows buffered
    /// overlapped reads may write directly to the resulting pointer.
    pub fn reserve(&self, bytes: usize, alignment: u64) -> Result<WriteLease> {
        let map = &self.0;
        if bytes == 0 || !alignment.is_power_of_two() {
            return Err(UploadError::Invalid("invalid staging length or alignment"));
        }
        let length = (bytes as u64)
            .checked_next_multiple_of(map.atom)
            .filter(|&length| length <= map.capacity)
            .ok_or(UploadError::Invalid(
                "staging request exceeds arena capacity",
            ))?;
        let alignment = alignment.max(map.atom).max(4);
        let mut free = map.free.lock().unwrap();
        if free.live == map.max_leases {
            return Err(UploadError::Backpressure);
        }
        let (index, start) = free
            .spans
            .iter()
            .enumerate()
            .find_map(|(index, span)| {
                let start = span.start.checked_next_multiple_of(alignment)?;
                (start.checked_add(length)? <= span.end).then_some((index, start))
            })
            .ok_or(UploadError::Backpressure)?;
        let end = start + length;
        let span = free.spans[index].clone();
        if start == span.start {
            if end == span.end {
                free.spans.remove(index);
            } else {
                free.spans[index].start = end;
            }
        } else {
            free.spans[index].end = start;
            if end != span.end {
                free.spans.insert(index + 1, end..span.end);
            }
        }
        free.live += 1;
        Ok(WriteLease(Slice {
            map: Arc::clone(map),
            start,
            length,
            bytes,
        }))
    }
}

struct Slice {
    map: Arc<Mapping>,
    start: u64,
    length: u64,
    bytes: usize,
}

impl Drop for Slice {
    fn drop(&mut self) {
        let mut free = self.map.free.lock().unwrap();
        let mut span = self.start..self.start + self.length;
        let mut at = free.spans.partition_point(|entry| entry.start < span.start);
        if at > 0 && free.spans[at - 1].end == span.start {
            at -= 1;
            span.start = free.spans.remove(at).start;
        }
        if at < free.spans.len() && free.spans[at].start == span.end {
            span.end = free.spans.remove(at).end;
        }
        free.spans.insert(at, span);
        free.live -= 1;
    }
}

pub struct WriteLease(Slice);
pub struct FilledLease(Slice);

impl FilledLease {
    /// Expose a filled slice to a same-device graphics recording. The caller
    /// owns image transitions and must retain this lease until submission
    /// completes (the upload queue's own timeline does not cover this use).
    pub fn flush_for_recording(&self, device: &Device) -> Result<(vk::Buffer, u64)> {
        let slice = &self.0;
        let map = &slice.map;
        if device.handle() != map.device.handle() {
            return Err(UploadError::Invalid("foreign upload slice device"));
        }
        if !map.coherent {
            // Every lease occupies disjoint whole noncoherent atoms.
            unsafe {
                device.flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                    .memory(map.memory)
                    .offset(slice.start)
                    .size(slice.length)])?;
            }
        }
        Ok((map.buffer, slice.start))
    }
}

impl fmt::Debug for WriteLease {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("WriteLease")
            .field("bytes", &self.len())
            .finish_non_exhaustive()
    }
}
impl WriteLease {
    pub fn len(&self) -> usize {
        self.0.bytes
    }

    /// The pointer remains stable while this lease is owned. The caller must
    /// keep the lease in the operation until completion is reaped, including
    /// a failed or cancelled read, and must avoid concurrent pointer access.
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        unsafe { self.0.map.base.as_ptr().add(self.0.start as usize) }
    }

    pub fn fill(mut self, bytes: &[u8]) -> Result<FilledLease> {
        if bytes.len() != self.len() {
            return Err(UploadError::Invalid("staging write length mismatch"));
        }
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.as_mut_ptr(), bytes.len()) };
        Ok(FilledLease(self.0))
    }

    /// # Safety
    /// All `len()` bytes must be initialized and all access through the
    /// pointer, including kernel writes, must have finished and been reaped.
    pub unsafe fn assume_filled(self) -> FilledLease {
        FilledLease(self.0)
    }
}

#[derive(Clone, Copy)]
pub struct AccessScope {
    pub stages: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

impl AccessScope {
    pub const NONE: Self = Self {
        stages: vk::PipelineStageFlags2::NONE,
        access: vk::AccessFlags2::NONE,
    };
}

/// Keeps the resource and its backing memory alive during the copy. A
/// consumer must retain its own clone through that consumer's GPU last use.
pub type DestinationOwner = Arc<dyn Send + Sync>;

pub struct BufferTarget {
    pub buffer: vk::Buffer,
    pub capacity: u64,
    pub offset: u64,
    pub before: AccessScope,
    pub after: AccessScope,
    pub owner: DestinationOwner,
}

/// One full, tightly packed color mip. 2D images may have consecutive
/// array layers. 3D images always have one layer and shrink their mip depth.
pub struct ImageTarget {
    pub image: vk::Image,
    pub format: vk::Format,
    pub base_extent: vk::Extent3D,
    pub mip_levels: u32,
    pub array_layers: u32,
    pub mip: u32,
    pub first_layer: u32,
    pub layer_count: u32,
    pub old_layout: vk::ImageLayout,
    pub new_layout: vk::ImageLayout,
    pub before: AccessScope,
    pub after: AccessScope,
    pub owner: DestinationOwner,
}

pub enum UploadCopy {
    Buffer(FilledLease, BufferTarget),
    Image(FilledLease, ImageTarget),
    /// Tight staging for a rectangular region of one color mip.
    ImageRect(FilledLease, ImageTarget, vk::Rect2D),
}

impl UploadCopy {
    fn source(&self) -> &Slice {
        match self {
            Self::Buffer(source, _) | Self::Image(source, _) | Self::ImageRect(source, _, _) => {
                &source.0
            }
        }
    }

    fn overlaps(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Buffer(a, first), Self::Buffer(b, second)) => {
                first.buffer == second.buffer
                    && first.offset < second.offset + b.0.bytes as u64
                    && second.offset < first.offset + a.0.bytes as u64
            }
            (
                Self::Image(_, first) | Self::ImageRect(_, first, _),
                Self::Image(_, second) | Self::ImageRect(_, second, _),
            ) => {
                first.image == second.image
                    && first.mip == second.mip
                    && first.first_layer < second.first_layer + second.layer_count
                    && second.first_layer < first.first_layer + first.layer_count
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UploadPoint {
    queue_id: u64,
    value: u64,
}

#[cfg(any(test, feature = "test-support"))]
impl UploadPoint {
    pub fn value(self) -> u64 {
        self.value
    }
}

/// Read-only snapshot for a batch of producer receipts. This does not
/// retire any staging storage or establish the consumer's last use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UploadProgress {
    pub submitted: usize,
    pub completed: usize,
}

fn progress_at(points: &[UploadPoint], id: u64, submitted: u64, completed: u64) -> Option<UploadProgress> {
    points.iter().all(|p| p.queue_id == id && p.value != 0 && p.value <= submitted).then(|| UploadProgress {
        submitted: points.len(),
        completed: points.iter().filter(|p| p.value <= completed).count(),
    })
}

#[test]
fn upload_progress_rejects_foreign_or_unsubmitted_receipts() {
    let points = [3, 1, 2].map(|value| UploadPoint { queue_id: 7, value });
    assert_eq!(progress_at(&points, 7, 3, 2), Some(UploadProgress { submitted: 3, completed: 2 }));
    assert_eq!(progress_at(&points, 8, 3, 3), None);
    assert_eq!(progress_at(&points, 7, 2, 2), None);
    assert_eq!(progress_at(&[UploadPoint { queue_id: 7, value: 0 }], 7, 3, 3), None);
}

struct Flight {
    command: vk::CommandBuffer,
    value: u64,
    copies: Vec<UploadCopy>,
}

struct Barriers {
    buffers: Vec<vk::BufferMemoryBarrier2<'static>>,
    images: Vec<vk::ImageMemoryBarrier2<'static>>,
}

impl Barriers {
    fn new(capacity: usize) -> Self {
        Self {
            buffers: Vec::with_capacity(capacity),
            images: Vec::with_capacity(capacity),
        }
    }

    fn clear(&mut self) {
        self.buffers.clear();
        self.images.clear();
    }

    unsafe fn record(&self, device: &Device, command: vk::CommandBuffer) {
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default()
                    .buffer_memory_barriers(&self.buffers)
                    .image_memory_barriers(&self.images),
            )
        }
    }
}

pub struct UploadQueue {
    arena: UploadArena,
    queue: vk::Queue,
    pool: vk::CommandPool,
    timeline: vk::Semaphore,
    id: u64,
    submitted: u64,
    completed: u64,
    copy_limit: usize,
    flights: Vec<Flight>,
    flushes: Vec<vk::MappedMemoryRange<'static>>,
    before: Barriers,
    after: Barriers,
}

// Retry only after draining pending copies or retiring an actual flight.
// An unrelated outstanding write lease cannot be reclaimed by this queue.
fn retry_backpressure<Q, T>(
    queue: &mut Q,
    mut attempt: impl FnMut(&mut Q) -> Result<T>,
    mut make_progress: impl FnMut(&mut Q) -> Result<bool>,
) -> Result<T> {
    loop {
        match attempt(queue) {
            Err(UploadError::Backpressure) if make_progress(queue)? => continue,
            result => return result,
        }
    }
}

impl UploadQueue {
    /// # Safety
    /// The instance/device must refer to the same physical device and remain
    /// live through teardown of this queue, all arena clones and every lease.
    /// The device must enable Vulkan 1.3 synchronization2 and timeline
    /// semaphores. The queue is a live graphics queue from the given family
    /// and device. Externally serialize its use with other renderer operations.
    pub unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        queue: vk::Queue,
        family: u32,
        limits: UploadLimits,
    ) -> Result<Self> {
        if limits.bytes == 0
            || limits.bytes > isize::MAX as u64
            || limits.leases == 0
            || limits.leases == usize::MAX
            || limits.batches == 0
            || limits.copies_per_batch == 0
            || limits.copies_per_batch > limits.leases
        {
            return Err(UploadError::Invalid("invalid streaming upload limits"));
        }
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        if queue == vk::Queue::null()
            || !families
                .get(family as usize)
                .is_some_and(|p| p.queue_flags.contains(vk::QueueFlags::GRAPHICS))
        {
            return Err(UploadError::Invalid("streaming needs a graphics queue"));
        }
        let mut timeline_limits = vk::PhysicalDeviceTimelineSemaphoreProperties::default();
        unsafe {
            instance.get_physical_device_properties2(
                physical,
                &mut vk::PhysicalDeviceProperties2::default().push_next(&mut timeline_limits),
            );
        }
        if u64::from(limits.batches) > timeline_limits.max_timeline_semaphore_value_difference {
            return Err(UploadError::Invalid(
                "upload batches exceed timeline counter range",
            ));
        }
        let id = NEXT_QUEUE_ID
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| UploadError::Invalid("upload queue identity exhausted"))?;
        let mapping = unsafe { Mapping::new(instance, physical, device, limits)? };
        let pool = unsafe {
            device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(family)
                    .flags(
                        vk::CommandPoolCreateFlags::TRANSIENT
                            | vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
                    ),
                None,
            )?
        };
        let submission = (|| unsafe {
            let commands = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(limits.batches),
            )?;
            let mut ty =
                vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
            let timeline = device
                .create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut ty), None)?;
            Ok::<_, vk::Result>((commands, timeline))
        })();
        let (commands, timeline) = match submission {
            Ok(resources) => resources,
            Err(error) => {
                unsafe { device.destroy_command_pool(pool, None) };
                return Err(error.into());
            }
        };
        let flights = commands
            .into_iter()
            .map(|command| Flight {
                command,
                value: 0,
                copies: Vec::with_capacity(limits.copies_per_batch),
            })
            .collect();

        Ok(Self {
            arena: UploadArena(Arc::new(mapping)),
            queue,
            pool,
            timeline,
            id,
            submitted: 0,
            completed: 0,
            copy_limit: limits.copies_per_batch,
            flights,
            flushes: Vec::with_capacity(limits.copies_per_batch),
            before: Barriers::new(limits.copies_per_batch),
            after: Barriers::new(limits.copies_per_batch),
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn timeline(&self) -> vk::Semaphore {
        self.timeline
    }

    pub fn arena(&self) -> UploadArena {
        self.arena.clone()
    }

    /// Maximum copies accepted by one submission.
    pub fn copy_limit(&self) -> usize {
        self.copy_limit
    }

    /// Submit one batch, waiting for the oldest flight if all command slots
    /// are occupied. A rejected batch retains its leases for the retry.
    ///
    /// # Safety
    /// The requirements of [`Self::submit`] apply for the entire call.
    pub unsafe fn submit_bounded(&mut self, copies: &mut Vec<UploadCopy>) -> Result<UploadPoint> {
        retry_backpressure(
            self,
            |queue| unsafe { queue.submit(copies) },
            Self::wait_for_oldest,
        )
    }

    /// Reserve the next staging slice in a stream of independent copies.
    /// Full batches and batches occupying needed staging space are submitted
    /// here. Submit the final nonempty batch before recording its consumers.
    /// An error does not roll back batches already accepted by the queue.
    ///
    /// # Safety
    /// The caller satisfies [`Self::submit`] for every pending copy and keeps
    /// all destinations fresh and disjoint across batches, including aliases.
    /// Serialize the queue throughout the stream and keep destination owners
    /// alive until their last consumer completes.
    pub unsafe fn reserve_batch(
        &mut self,
        copies: &mut Vec<UploadCopy>,
        bytes: usize,
        alignment: u64,
    ) -> Result<WriteLease> {
        if copies.len() >= self.copy_limit {
            unsafe { self.submit_bounded(copies)? };
        }
        retry_backpressure(
            self,
            |queue| queue.arena.reserve(bytes, alignment),
            |queue| {
                if copies.is_empty() {
                    queue.wait_for_oldest()
                } else {
                    unsafe { queue.submit_bounded(copies)? };
                    Ok(true)
                }
            },
        )
    }

    /// Return completed units to their staging and command budgets without
    /// waiting. Upload completion is independent of the destination's last use.
    pub fn collect(&mut self) -> Result<()> {
        if self.completed == self.submitted {
            return Ok(());
        }
        let device = &self.arena.0.device;
        self.completed = unsafe { device.get_semaphore_counter_value(self.timeline) }
            .inspect_err(|e| crate::vk_diag::note_result(*e))?;
        for flight in &mut self.flights {
            if flight.value <= self.completed {
                flight.copies.clear();
            }
        }
        Ok(())
    }

    /// Wait for staging capacity backed by a real earlier submission.
    /// False means there is no outstanding upload that can free capacity.
    pub fn wait_for_oldest(&mut self) -> Result<bool> {
        let Some(value) = self
            .flights
            .iter()
            .filter(|flight| !flight.copies.is_empty())
            .map(|flight| flight.value)
            .min()
        else {
            return Ok(false);
        };
        let semaphores = [self.timeline];
        let values = [value];
        let wait = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);
        unsafe { self.arena.0.device.wait_semaphores(&wait, u64::MAX) }
            .inspect_err(|e| crate::vk_diag::note_result(*e))?;
        self.collect()?;
        Ok(true)
    }

    /// Compare a receipt against the last completion sampled by `collect`.
    pub fn is_complete(&self, point: UploadPoint) -> bool {
        point.queue_id == self.id && point.value <= self.completed
    }

    pub(crate) fn progress(&self, points: &[UploadPoint]) -> Result<Option<UploadProgress>> {
        let completed = if self.completed == self.submitted {
            self.completed
        } else {
            // SAFETY: this queue owns the live timeline for the entire query.
            unsafe { self.arena.0.device.get_semaphore_counter_value(self.timeline) }
                .inspect_err(|e| crate::vk_diag::note_result(*e))?
        };
        Ok(progress_at(points, self.id, self.submitted, completed))
    }

    /// A successful submit drains the batch. An error leaves its leases and
    /// owners intact. Drop the rejected copies to cancel them.
    ///
    /// # Safety
    /// Caller holds exclusive access to the Vulkan queue for the submit.
    /// Each destination and the claimed descriptor must match a live,
    /// bound, unprotected TRANSFER_DST resource on this device. Images
    /// must be single-sample 2D or 3D color images. Regions (including aliases)
    /// must not overlap inside this batch. The caller establishes relevant
    /// ownership, prior-use scopes, layouts and the future consumer scopes and
    /// retains destination ownership through all uses after this copy.
    pub unsafe fn submit(&mut self, copies: &mut Vec<UploadCopy>) -> Result<UploadPoint> {
        if copies.is_empty() || copies.len() > self.copy_limit {
            return Err(UploadError::Invalid("invalid streaming upload batch size"));
        }
        let map = &self.arena.0;
        for copy in copies.iter() {
            if !Arc::ptr_eq(map, &copy.source().map) {
                return Err(UploadError::Invalid(
                    "lease belongs to another upload queue",
                ));
            }
            copy.validate()?;
        }
        for (index, copy) in copies.iter().enumerate() {
            if copies[..index].iter().any(|other| copy.overlaps(other)) {
                return Err(UploadError::Invalid("upload batch destinations overlap"));
            }
        }
        let flight = self
            .flights
            .iter_mut()
            .find(|flight| flight.copies.is_empty())
            .ok_or(UploadError::Backpressure)?;
        let value = self
            .submitted
            .checked_add(1)
            .ok_or(UploadError::Invalid("upload timeline exhausted"))?;

        let device = &map.device;
        let command = flight.command;
        self.before.clear();
        self.after.clear();
        for copy in copies.iter() {
            copy.barriers(&mut self.before, &mut self.after);
        }
        unsafe {
            if !map.coherent {
                self.flushes.clear();
                self.flushes.extend(copies.iter().map(|copy| {
                    let source = copy.source();
                    vk::MappedMemoryRange::default()
                        .memory(map.memory)
                        .offset(source.start)
                        .size(source.length)
                }));
                device.flush_mapped_memory_ranges(&self.flushes)?;
            }
            device.reset_command_buffer(command, vk::CommandBufferResetFlags::empty())?;
            device.begin_command_buffer(
                command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?; #[allow(unused_unsafe)] unsafe { crate::vk_diag::mark_begin(command) };
            // Queue submission makes preceding host writes available (after
            // any required noncoherent flush). The barriers below deal with
            // the destination's GPU dependencies and image layouts.
            self.before.record(device, command);
            for copy in copies.iter() {
                copy.record(device, command, map.buffer);
            }
            self.after.record(device, command);
            device.end_command_buffer(command)?;
            let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(command)];
            let signals = [vk::SemaphoreSubmitInfo::default()
                .semaphore(self.timeline)
                .value(value)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            device.queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default()
                    .command_buffer_infos(&commands)
                    .signal_semaphore_infos(&signals)],
                vk::Fence::null(),
            )
            .inspect_err(|e| crate::vk_diag::note_result(*e))?;
        }
        flight.copies.append(copies);
        flight.value = value;
        self.submitted = value;
        Ok(UploadPoint {
            queue_id: self.id,
            value,
        })
    }
}

impl Drop for UploadQueue {
    fn drop(&mut self) {
        let device = &self.arena.0.device;
        if self.submitted != self.completed {
            // Shutdown only. Pending command buffers and their resource
            // owners must outlive the last submitted batch.
            let semaphores = [self.timeline];
            let values = [self.submitted];
            let wait = vk::SemaphoreWaitInfo::default()
                .semaphores(&semaphores)
                .values(&values);
            let result = unsafe { device.wait_semaphores(&wait, u64::MAX) };
            crate::vk_diag::note(&result);
            if !matches!(result, Ok(()) | Err(vk::Result::ERROR_DEVICE_LOST)) {
                // Vulkan could not prove completion. Preserve the in-use
                // objects even if shutdown runs out of host memory.
                std::mem::forget(std::mem::take(&mut self.flights));
                return;
            }
        }
        unsafe {
            device.destroy_command_pool(self.pool, None);
            device.destroy_semaphore(self.timeline, None);
        }
    }
}

impl Mapping {
    unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        limits: UploadLimits,
    ) -> Result<Self> {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let atom = properties.limits.non_coherent_atom_size;
        let capacity = limits.bytes / atom * atom;
        if capacity == 0 {
            return Err(UploadError::Invalid(
                "staging budget smaller than a memory atom",
            ));
        }
        let memory_properties = unsafe { instance.get_physical_device_memory_properties(physical) };
        let buffer = unsafe {
            device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(capacity)
                    .usage(vk::BufferUsageFlags::TRANSFER_SRC)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?
        };
        let requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
        let memory_type = (0..memory_properties.memory_type_count)
            .filter(|&index| requirements.memory_type_bits & (1 << index) != 0)
            .map(|index| {
                (
                    index,
                    memory_properties.memory_types[index as usize].property_flags,
                )
            })
            .filter(|(_, flags)| flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE))
            .min_by_key(|(_, flags)| {
                (
                    flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL),
                    !flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT),
                    !flags.contains(vk::MemoryPropertyFlags::HOST_CACHED),
                )
            });
        let Some((memory_type, flags)) = memory_type else {
            unsafe { device.destroy_buffer(buffer, None) };
            return Err(UploadError::Invalid(
                "no host-visible Vulkan staging memory",
            ));
        };
        let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(buffer);
        let allocation = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(memory_type)
                    .push_next(&mut dedicated),
                None,
            )
        };
        let memory = match allocation {
            Ok(memory) => memory,
            Err(error) => {
                unsafe { device.destroy_buffer(buffer, None) };
                return Err(error.into());
            }
        };
        let mapped = unsafe {
            device
                .bind_buffer_memory(buffer, memory, 0)
                .and_then(|()| device.map_memory(memory, 0, capacity, vk::MemoryMapFlags::empty()))
        };
        let base = match mapped {
            Ok(base) => {
                NonNull::new(base.cast::<u8>()).expect("Vulkan returned a null mapped address")
            }
            Err(error) => {
                unsafe {
                    device.destroy_buffer(buffer, None);
                    device.free_memory(memory, None);
                }
                return Err(error.into());
            }
        };
        let mut spans = Vec::with_capacity(limits.leases + 1);
        spans.push(0..capacity);
        Ok(Self {
            device: device.clone(),
            buffer,
            memory,
            base,
            capacity,
            atom,
            coherent: flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT),
            max_leases: limits.leases,
            free: Mutex::new(FreeRanges { spans, live: 0 }),
        })
    }
}

impl ImageTarget {
    fn mip_extent(&self) -> vk::Extent3D {
        image_mip_extent(self.base_extent, self.mip)
    }

    pub fn rect_layout(&self, rect: vk::Rect2D) -> Result<(usize, u64)> {
        self.staging_layout()?;
        let mip = self.mip_extent();
        let (bw, bh, _) =
            texel_block(self.format).ok_or(UploadError::Invalid("unsupported raw image format"))?;
        let x = u32::try_from(rect.offset.x).ok();
        let y = u32::try_from(rect.offset.y).ok();
        let (w, h) = (rect.extent.width, rect.extent.height);
        let fits = |offset: Option<u32>, len: u32, bound: u32, block: u32| {
            offset.is_some_and(|o| {
                o.is_multiple_of(block)
                    && len > 0
                    && o.checked_add(len).is_some_and(|end| {
                        end <= bound && (end == bound || len.is_multiple_of(block))
                    })
            })
        };
        if mip.depth != 1
            || self.layer_count != 1
            || !fits(x, w, mip.width, bw)
            || !fits(y, h, mip.height, bh)
        {
            return Err(UploadError::Invalid("invalid color mip rectangle"));
        }
        packed_image_layout(
            self.format,
            vk::Extent3D {
                width: w,
                height: h,
                depth: 1,
            },
            1,
        )
    }

    /// The exact payload length and required staging-offset alignment for
    /// this mip and layer range. Compute these before issuing the read.
    pub fn staging_layout(&self) -> Result<(usize, u64)> {
        let dimension = self
            .base_extent
            .width
            .max(self.base_extent.height)
            .max(self.base_extent.depth);
        if self.base_extent.width == 0
            || self.base_extent.height == 0
            || self.base_extent.depth == 0
            || (self.base_extent.depth > 1 && self.array_layers != 1)
            || self.mip_levels > u32::BITS - dimension.leading_zeros()
            || self.mip >= self.mip_levels
            || self.layer_count == 0
            || !self
                .first_layer
                .checked_add(self.layer_count)
                .is_some_and(|end| end <= self.array_layers)
        {
            return Err(UploadError::Invalid("invalid image mip or layer range"));
        }
        packed_image_layout(self.format, self.mip_extent(), self.layer_count)
    }
}

pub fn image_mip_extent(base: vk::Extent3D, mip: u32) -> vk::Extent3D {
    let shrink = |dimension: u32| dimension.checked_shr(mip).unwrap_or(0).max(1);
    vk::Extent3D {
        width: shrink(base.width),
        height: shrink(base.height),
        depth: shrink(base.depth),
    }
}

pub fn packed_image_layout(
    format: vk::Format,
    extent: vk::Extent3D,
    layers: u32,
) -> Result<(usize, u64)> {
    let (block_width, block_height, block_bytes) =
        texel_block(format).ok_or(UploadError::Invalid("unsupported raw image format"))?;
    let columns = u64::from(extent.width.div_ceil(block_width));
    let rows = u64::from(extent.height.div_ceil(block_height));
    let bytes = columns
        .checked_mul(rows)
        .and_then(|blocks| blocks.checked_mul(block_bytes))
        .and_then(|bytes| bytes.checked_mul(u64::from(extent.depth)))
        .and_then(|bytes| bytes.checked_mul(u64::from(layers)))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .ok_or(UploadError::Invalid("raw image size overflow"))?;
    Ok((bytes, block_bytes))
}

pub fn texel_block(format: vk::Format) -> Option<(u32, u32, u64)> {
    use vk::Format as F;
    Some(match format {
        F::R8_UNORM | F::R8_SNORM | F::R8_UINT | F::R8_SINT => (1, 1, 1),
        F::R8G8_UNORM
        | F::R8G8_SNORM
        | F::R8G8_UINT
        | F::R8G8_SINT
        | F::R16_UNORM
        | F::R16_UINT
        | F::R16_SFLOAT => (1, 1, 2),
        F::R8G8B8A8_UNORM
        | F::R8G8B8A8_SRGB
        | F::R8G8B8A8_SNORM
        | F::R8G8B8A8_UINT
        | F::B8G8R8A8_UNORM
        | F::B8G8R8A8_SRGB
        | F::A2B10G10R10_UNORM_PACK32
        | F::A2R10G10B10_UNORM_PACK32
        | F::B10G11R11_UFLOAT_PACK32
        | F::E5B9G9R9_UFLOAT_PACK32
        | F::R16G16_UNORM
        | F::R16G16_SFLOAT
        | F::R32_SFLOAT
        | F::R32_UINT => (1, 1, 4),
        F::R16G16B16A16_UNORM | F::R16G16B16A16_SFLOAT | F::R32G32_SFLOAT => (1, 1, 8),
        F::R32G32B32A32_SFLOAT => (1, 1, 16),
        F::BC1_RGB_UNORM_BLOCK
        | F::BC1_RGB_SRGB_BLOCK
        | F::BC1_RGBA_UNORM_BLOCK
        | F::BC1_RGBA_SRGB_BLOCK
        | F::BC4_UNORM_BLOCK
        | F::BC4_SNORM_BLOCK => (4, 4, 8),
        F::BC2_UNORM_BLOCK
        | F::BC2_SRGB_BLOCK
        | F::BC3_UNORM_BLOCK
        | F::BC3_SRGB_BLOCK
        | F::BC5_UNORM_BLOCK
        | F::BC5_SNORM_BLOCK
        | F::BC6H_UFLOAT_BLOCK
        | F::BC6H_SFLOAT_BLOCK
        | F::BC7_UNORM_BLOCK
        | F::BC7_SRGB_BLOCK => (4, 4, 16),
        _ => return None,
    })
}

const COPY_WRITE: AccessScope = AccessScope {
    stages: vk::PipelineStageFlags2::COPY,
    access: vk::AccessFlags2::TRANSFER_WRITE,
};

fn validate_scopes(before: AccessScope, after: AccessScope) -> Result<()> {
    if (before.stages.is_empty() && !before.access.is_empty()) || after.stages.is_empty() {
        return Err(UploadError::Invalid("missing upload dependency stage"));
    }
    Ok(())
}

impl UploadCopy {
    fn validate(&self) -> Result<()> {
        match self {
            Self::Buffer(source, target) => {
                if target.buffer == vk::Buffer::null()
                    || target.buffer == source.0.map.buffer
                    || !target
                        .offset
                        .checked_add(source.0.bytes as u64)
                        .is_some_and(|end| end <= target.capacity)
                {
                    return Err(UploadError::Invalid("invalid buffer upload range"));
                }
                validate_scopes(target.before, target.after)
            }
            Self::Image(source, target) | Self::ImageRect(source, target, _) => {
                let (bytes, alignment) = match self {
                    Self::ImageRect(_, _, rect) => target.rect_layout(*rect)?,
                    _ => target.staging_layout()?,
                };
                if target.image == vk::Image::null()
                    || bytes != source.0.bytes
                    || !source.0.start.is_multiple_of(alignment)
                    || matches!(
                        target.new_layout,
                        vk::ImageLayout::UNDEFINED | vk::ImageLayout::PREINITIALIZED
                    )
                {
                    return Err(UploadError::Invalid("invalid image copy payload or layout"));
                }
                validate_scopes(target.before, target.after)
            }
        }
    }

    fn barriers(&self, before: &mut Barriers, after: &mut Barriers) {
        match self {
            Self::Buffer(source, target) => {
                let barrier = vk::BufferMemoryBarrier2::default()
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(target.buffer)
                    .offset(target.offset)
                    .size(source.0.bytes as u64);
                before.buffers.push(
                    barrier
                        .src_stage_mask(target.before.stages)
                        .src_access_mask(target.before.access)
                        .dst_stage_mask(COPY_WRITE.stages)
                        .dst_access_mask(COPY_WRITE.access),
                );
                after.buffers.push(
                    barrier
                        .src_stage_mask(COPY_WRITE.stages)
                        .src_access_mask(COPY_WRITE.access)
                        .dst_stage_mask(target.after.stages)
                        .dst_access_mask(target.after.access),
                );
            }
            Self::Image(_, target) | Self::ImageRect(_, target, _) => {
                let barrier = vk::ImageMemoryBarrier2::default()
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(target.image)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .base_mip_level(target.mip)
                            .level_count(1)
                            .base_array_layer(target.first_layer)
                            .layer_count(target.layer_count),
                    );
                let during = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
                before.images.push(
                    barrier
                        .old_layout(target.old_layout)
                        .new_layout(during)
                        .src_stage_mask(target.before.stages)
                        .src_access_mask(target.before.access)
                        .dst_stage_mask(COPY_WRITE.stages)
                        .dst_access_mask(COPY_WRITE.access),
                );
                after.images.push(
                    barrier
                        .old_layout(during)
                        .new_layout(target.new_layout)
                        .src_stage_mask(COPY_WRITE.stages)
                        .src_access_mask(COPY_WRITE.access)
                        .dst_stage_mask(target.after.stages)
                        .dst_access_mask(target.after.access),
                );
            }
        }
    }

    unsafe fn record(&self, device: &Device, command: vk::CommandBuffer, staging: vk::Buffer) {
        match self {
            Self::Buffer(source, target) => unsafe {
                device.cmd_copy_buffer(
                    command,
                    staging,
                    target.buffer,
                    &[vk::BufferCopy::default()
                        .src_offset(source.0.start)
                        .dst_offset(target.offset)
                        .size(source.0.bytes as u64)],
                );
            },
            Self::Image(source, target) | Self::ImageRect(source, target, _) => unsafe {
                let layers = vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .mip_level(target.mip)
                    .base_array_layer(target.first_layer)
                    .layer_count(target.layer_count);
                let (offset, extent) = match self {
                    Self::ImageRect(_, _, rect) => (
                        vk::Offset3D {
                            x: rect.offset.x,
                            y: rect.offset.y,
                            z: 0,
                        },
                        vk::Extent3D {
                            width: rect.extent.width,
                            height: rect.extent.height,
                            depth: 1,
                        },
                    ),
                    _ => (vk::Offset3D::default(), target.mip_extent()),
                };
                device.cmd_copy_buffer_to_image(
                    command,
                    staging,
                    target.image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[vk::BufferImageCopy::default()
                        .buffer_offset(source.0.start)
                        .image_subresource(layers)
                        .image_offset(offset)
                        .image_extent(extent)],
                );
            },
        }
    }
}

#[cfg(test)]
mod bounded_tests {
    use super::*;

    #[test]
    fn retries_only_after_progress_and_stops_when_nothing_can_retire() {
        let mut attempts = 0;
        let mut flights = 2;
        let result = retry_backpressure(
            &mut flights,
            |_| {
                attempts += 1;
                Err::<(), _>(UploadError::Backpressure)
            },
            |remaining| {
                if *remaining == 0 {
                    return Ok(false);
                }
                *remaining -= 1;
                Ok(true)
            },
        );
        assert_eq!(result, Err(UploadError::Backpressure));
        assert_eq!(attempts, 3);
    }

    #[test]
    fn propagates_non_pressure_errors_and_wait_failures() {
        let bad = UploadError::Invalid("invalid length");
        let result = retry_backpressure(&mut (), |_| Err::<(), _>(bad), |_| panic!("unexpected wait"));
        assert_eq!(result, Err(bad));
        let lost = UploadError::Vulkan(vk::Result::ERROR_DEVICE_LOST);
        let result = retry_backpressure(
            &mut (),
            |_| Err::<(), _>(UploadError::Backpressure),
            |_| Err(lost),
        );
        assert_eq!(result, Err(lost));
    }

    #[test]
    fn returns_the_first_successful_retry() {
        let result = retry_backpressure(
            &mut false,
            |ready| if *ready { Ok(7) } else { Err(UploadError::Backpressure) },
            |ready| {
                assert!(!*ready);
                *ready = true;
                Ok(true)
            },
        );
        assert_eq!(result, Ok(7));
    }
}
