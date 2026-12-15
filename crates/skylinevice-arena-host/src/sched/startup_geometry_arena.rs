use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

use crate::vk_device::lock_renderer_pool;
use crate::startup_frame_commands::{
    FrameCommands, FrameGeneration, SubmissionState, current_recording, submission_state,
};

const BANK_ALIGNMENT: u64 = 64 * 1024;
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
static LIVE_ARENA: Mutex<Option<Weak<GeometryArena>>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RangeBank {
    First = 0,
    Second = 1,
}

pub(crate) struct GeometryArena {
    storage: MappedStorage,
    origin: usize,
    buffer_origin: u64,
    banks: [Range<u64>; 2],
    generation: u64,
    storage_alignment: u64,
    storage_limit: u64,
    slots: Mutex<Vec<Weak<GeometrySlot>>>,
}

impl GeometryArena {
    /// Stage the two reserved capacities on the startup renderer device. The
    /// caller owns publication and must retain this Arc through stock CPU use.
    pub(crate) fn open() -> Result<Arc<Self>> {
        let mut live = LIVE_ARENA
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry arena registry poisoned"))?;
        ensure!(live.is_none(), "prior geometry arena is still owned");
        let pool = lock_renderer_pool()?;
        let pool = pool
            .as_ref()
            .context("missing geometry arena renderer device")?;
        let banks = pool
            .startup_ranges
            .clone()
            .context("missing geometry arena range budgets")?;
        ensure!(
            banks[0].start == 0
                && banks[0].end > 0
                && banks[1].start == banks[0].end
                && banks[1].end > banks[1].start
                && banks.iter().all(|bank| bank.end % BANK_ALIGNMENT == 0),
            "unexpected geometry arena range budgets: {banks:?}"
        );
        let logical_size = banks[1].end;
        let buffer_size = logical_size
            .checked_add(BANK_ALIGNMENT - 1)
            .context("geometry buffer size overflow")?;
        let instance = &pool.owner.instance;
        let physical = pool.physical;
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut storage = MappedStorage::new(&pool.device, &memory, buffer_size)?;
        let alignment = BANK_ALIGNMENT as usize;
        let padding = storage.address.wrapping_neg() & (alignment - 1);
        let origin = storage
            .address
            .checked_add(padding)
            .context("geometry pointer overflow")?;
        origin
            .checked_add(usize::try_from(logical_size)?)
            .context("geometry extent overflow")?;
        let generation = NEXT_GENERATION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .map_err(|_| anyhow::anyhow!("geometry arena generations exhausted"))?;
        storage.registered = true;
        let arena = Arc::new(Self {
            storage,
            origin,
            buffer_origin: padding as u64,
            banks,
            generation,
            storage_alignment: limits.min_storage_buffer_offset_alignment.max(1),
            storage_limit: u64::from(limits.max_storage_buffer_range),
            slots: Mutex::new(Vec::new()),
        });
        *live = Some(Arc::downgrade(&arena));
        Ok(arena)
    }

    /// Includes a staged arena. Use the layout's publication state to decide
    /// whether a stock client may access these addresses.
    pub(crate) fn current() -> Result<Option<Arc<Self>>> {
        let live = LIVE_ARENA
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry arena registry poisoned"))?;
        Ok(live.as_ref().and_then(Weak::upgrade))
    }

    pub(crate) fn base(&self, bank: RangeBank) -> usize {
        self.origin + self.banks[bank as usize].start as usize
    }

    pub(crate) fn capacity(&self, bank: RangeBank) -> u64 {
        let bank = &self.banks[bank as usize];
        bank.end - bank.start
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn slice(
        self: &Arc<Self>,
        bank: RangeBank,
        offset: u64,
        length: u64,
    ) -> Result<GeometrySlice> {
        let bank = &self.banks[bank as usize];
        let start = bank
            .start
            .checked_add(offset)
            .context("geometry slice offset overflow")?;
        let end = start
            .checked_add(length)
            .context("geometry slice extent overflow")?;
        ensure!(
            start < end && end <= bank.end,
            "geometry slice is outside its bank"
        );
        Ok(GeometrySlice {
            arena: self.clone(),
            range: start..end,
        })
    }

    pub(crate) fn resolve(self: &Arc<Self>, address: usize, length: u64) -> Result<GeometrySlice> {
        let offset = address
            .checked_sub(self.origin)
            .context("address below geometry arena")? as u64;
        let bank = if offset < self.banks[1].start {
            RangeBank::First
        } else {
            RangeBank::Second
        };
        self.slice(bank, offset - self.banks[bank as usize].start, length)
    }

    /// Register the actual reuse unit, such as a whole rotating class slot.
    /// All GPU consumers of any part of that slot must share this owner.
    pub(crate) fn slot(self: &Arc<Self>, span: &GeometrySlice) -> Result<Arc<GeometrySlot>> {
        ensure!(
            Arc::ptr_eq(self, &span.arena),
            "geometry slice belongs to another arena"
        );
        let mut slots = self
            .slots
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry slot registry poisoned"))?;
        slots.retain(|known| known.strong_count() != 0);
        for known in slots.iter().filter_map(Weak::upgrade) {
            if known.span.range == span.range {
                return Ok(known);
            }
            ensure!(
                span.range.end <= known.span.range.start
                    || known.span.range.end <= span.range.start,
                "overlapping geometry slot registration",
            );
        }
        let slot = Arc::new(GeometrySlot {
            span: span.clone(),
            access: Mutex::new(SlotAccess::default()),
        });
        slots.push(Arc::downgrade(&slot));
        Ok(slot)
    }
}

#[derive(Clone)]
pub(crate) struct GeometrySlice {
    arena: Arc<GeometryArena>,
    range: Range<u64>,
}

impl GeometrySlice {
    /// Title CPU pointer. Its user must serialize external CPU accesses and
    /// retain this slice or its layout owner. For reuse, hold CpuGeometryAccess.
    pub(crate) fn address(&self) -> usize {
        self.arena.origin + self.range.start as usize
    }

    pub(crate) fn length(&self) -> u64 {
        self.range.end - self.range.start
    }

    pub(crate) fn storage_info(&self, device: vk::Device) -> Result<vk::DescriptorBufferInfo> {
        let arena = &self.arena;
        ensure!(arena.storage.device.handle() == device, "geometry storage device changed");
        let offset = arena.buffer_origin.checked_add(self.range.start)
            .context("geometry buffer offset overflow")?;
        let length = self.length();
        ensure!(
            offset % arena.storage_alignment == 0 && length <= arena.storage_limit,
            "geometry binding {offset:#x}+{length:#x} violates storage descriptor limits"
        );
        Ok(vk::DescriptorBufferInfo::default()
            .buffer(arena.storage.buffer)
            .offset(offset)
            .range(length))
    }
}

#[derive(Default)]
struct SlotAccess {
    generation: u64,
    cpu_active: bool,
    published: bool,
    gpu: Weak<GeometryGpuUse>,
}

pub(crate) struct GeometrySlot {
    span: GeometrySlice,
    access: Mutex<SlotAccess>,
}

impl GeometrySlot {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, SlotAccess>> {
        self.access
            .lock()
            .map_err(|_| anyhow::anyhow!("geometry slot poisoned"))
    }

    /// Atomically gate a stock rotation before any one cursor is reset.
    /// Acquire in common arena-offset order and return guards in input order.
    pub(crate) fn try_begin_cpu_batch(
        slots: &[Arc<Self>],
    ) -> Result<Option<Vec<CpuGeometryAccess>>> {
        let mut order: Vec<_> = (0..slots.len()).collect();
        order.sort_unstable_by_key(|&index| {
            let span = &slots[index].span;
            (span.arena.generation(), span.range.start)
        });
        ensure!(
            order
                .windows(2)
                .all(|pair| !Arc::ptr_eq(&slots[pair[0]], &slots[pair[1]])),
            "duplicate slot in geometry rotation"
        );
        let mut locked = Vec::with_capacity(order.len());
        for index in order {
            let access = slots[index].lock()?;
            if access.cpu_active || access.gpu.strong_count() != 0 {
                return Ok(None);
            }
            ensure!(
                access.generation != u64::MAX,
                "geometry slot generation exhausted"
            );
            locked.push((index, access));
        }
        let mut writes = Vec::with_capacity(slots.len());
        for (index, mut access) in locked {
            access.generation += 1;
            access.cpu_active = true;
            access.published = false;
            writes.push((
                index,
                CpuGeometryAccess {
                    slot: slots[index].clone(),
                    finished: false,
                },
            ));
        }
        writes.sort_unstable_by_key(|&(index, _)| index);
        Ok(Some(writes.into_iter().map(|(_, access)| access).collect()))
    }

    /// Z2: why this slot cannot start a CPU phase now. `None`: free. Holder
    /// states are read from the frame-submission registry at call time.
    pub(crate) fn blocker(&self) -> Result<Option<SlotBlocker>> {
        let access = self.lock()?;
        let base = self.span.address();
        if access.cpu_active {
            return Ok(Some(SlotBlocker { base, cpu_active: true, holders: Vec::new() }));
        }
        let Some(lease) = access.gpu.upgrade() else { return Ok(None) };
        let holders = lease.holders.snapshot(submission_state);
        drop(lease);
        Ok(Some(SlotBlocker { base, cpu_active: false, holders }))
    }

    /// Start a real CPU access phase after the prior frame leases are retired.
    /// Busy leaves the old generation intact. Hold the returned guard across
    /// the actual writes and any stock pointer publication for this phase.
    pub(crate) fn try_begin_cpu_access(self: &Arc<Self>) -> Result<Option<CpuGeometryAccess>> {
        let mut access = self.lock()?;
        if access.cpu_active || access.gpu.strong_count() != 0 {
            return Ok(None);
        }
        access.generation = access
            .generation
            .checked_add(1)
            .context("geometry slot generation exhausted")?;
        access.cpu_active = true;
        access.published = false;
        Ok(Some(CpuGeometryAccess {
            slot: self.clone(),
            finished: false,
        }))
    }
}

pub(crate) struct CpuGeometryAccess {
    slot: Arc<GeometrySlot>,
    finished: bool,
}

impl CpuGeometryAccess {
    pub(crate) fn span(&self) -> &GeometrySlice {
        &self.slot.span
    }

    /// Coherent backing keeps these host writes visible at the subsequent
    /// queue submission. Call only once all external CPU writers have joined.
    pub(crate) fn finish(mut self) -> Result<GeometrySlotGeneration> {
        let mut access = self.slot.lock()?;
        access.cpu_active = false;
        access.published = true;
        self.finished = true;
        Ok(GeometrySlotGeneration {
            slot: self.slot.clone(),
            generation: access.generation,
        })
    }
}

impl Drop for CpuGeometryAccess {
    fn drop(&mut self) {
        if !self.finished {
            if let Ok(mut access) = self.slot.lock() {
                access.cpu_active = false;
            }
        }
    }
}

#[derive(Clone)]
pub(crate) struct GeometrySlotGeneration {
    slot: Arc<GeometrySlot>,
    generation: u64,
}

pub(crate) struct GeometryGpuUse {
    _slot: Arc<GeometrySlot>,
    /// Z2 lease holder identity: the recordings that retained this lease.
    holders: HolderLog,
}

/// One recording that retained a lease, with its state when observed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LeaseHolder {
    pub(crate) frame: FrameGeneration,
    pub(crate) state: SubmissionState,
}

/// Why a rotation target is busy (`GeometrySlot::blocker`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SlotBlocker {
    pub(crate) base: usize,
    pub(crate) cpu_active: bool,
    pub(crate) holders: Vec<LeaseHolder>,
}

/// Bounded record of the recording generations that retained one lease. The
/// stamp of each is resolved through the frame-submission registry, which the
/// submit hand-off fills: the lease is also retained wrapped (instance records
/// inside a `NativeBinding` lease), where no per-owner submit callback reaches it.
#[derive(Default)]
pub(crate) struct HolderLog(Mutex<Vec<FrameGeneration>>);

const HOLDER_HISTORY: usize = 16;

impl HolderLog {
    /// Record `frame`, dropping released and the oldest entries past the cap.
    pub(crate) fn note(&self, frame: FrameGeneration, state: impl Fn(FrameGeneration) -> SubmissionState) {
        let mut frames = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if frames.contains(&frame) {
            return;
        }
        frames.retain(|known| state(*known) != SubmissionState::Released);
        if frames.len() >= HOLDER_HISTORY {
            frames.remove(0);
        }
        frames.push(frame);
    }

    /// Holders that may still use the lease on the GPU.
    pub(crate) fn snapshot(&self, state: impl Fn(FrameGeneration) -> SubmissionState) -> Vec<LeaseHolder> {
        let frames = self.0.lock().unwrap_or_else(|e| e.into_inner());
        frames
            .iter()
            .map(|&frame| LeaseHolder { frame, state: state(frame) })
            .filter(|holder| holder.state != SubmissionState::Released)
            .collect()
    }
}

impl GeometrySlotGeneration {
    /// Return the real storage binding and retain it until abort or the
    /// actual frame fence retires. The selected engine consumer must record
    /// any GPU-to-GPU or GPU-to-host dependencies for its accesses.
    pub(crate) fn retain_storage_binding(
        &self,
        span: &GeometrySlice,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<vk::DescriptorBufferInfo> {
        let whole = &self.slot.span;
        let arena = &whole.arena;
        ensure!(
            Arc::ptr_eq(arena, &span.arena)
                && span.range.start >= whole.range.start
                && span.range.end <= whole.range.end,
            "geometry binding outside its registered slot"
        );
        let info = span.storage_info(arena.storage.device.handle())?;
        let lease = self.gpu_use()?;
        lease.holders.note(frame, submission_state);
        commands.retain(frame, lease)?;
        Ok(info)
    }

    pub(crate) fn gpu_use(&self) -> Result<Arc<GeometryGpuUse>> {
        let mut access = self.slot.lock()?;
        ensure!(
            access.published && !access.cpu_active && access.generation == self.generation,
            "stale or unpublished geometry slot generation"
        );
        let lease = access.gpu.upgrade().unwrap_or_else(|| {
            let lease = Arc::new(GeometryGpuUse {
                _slot: self.slot.clone(),
                holders: HolderLog::default(),
            });
            access.gpu = Arc::downgrade(&lease);
            lease
        });
        // Handed out while a recording is open on this thread: that recording
        // retains it (directly or inside a binding lease).
        if let Some(frame) = current_recording() {
            lease.holders.note(frame, submission_state);
        }
        Ok(lease)
    }
}

struct MappedStorage {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    address: usize,
    registered: bool,
}

impl MappedStorage {
    fn new(
        device: &Device,
        properties: &vk::PhysicalDeviceMemoryProperties,
        size: u64,
    ) -> Result<Self> {
        let mut storage = Self {
            device: device.clone(),
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            address: 0,
            registered: false,
        };
        unsafe {
            storage.buffer = device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(vk::BufferUsageFlags::STORAGE_BUFFER)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .context("create shared geometry Vulkan buffer")?;
            let requirements = device.get_buffer_memory_requirements(storage.buffer);
            let required =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let forbidden =
                vk::MemoryPropertyFlags::PROTECTED | vk::MemoryPropertyFlags::LAZILY_ALLOCATED;
            let mut candidates: Vec<_> = (0..properties.memory_type_count)
                .filter(|&index| {
                    let flags = properties.memory_types[index as usize].property_flags;
                    requirements.memory_type_bits & (1 << index) != 0
                        && flags.contains(required)
                        && !flags.intersects(forbidden)
                })
                .collect();
            // The observed stock paths read links and write records in place.
            // Prefer cached host memory, with no second device-local allocation
            // when a compatible host heap is available.
            candidates.sort_by_key(|&index| {
                let flags = properties.memory_types[index as usize].property_flags;
                (
                    !flags.contains(vk::MemoryPropertyFlags::HOST_CACHED),
                    flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL),
                )
            });
            let mut last_error = None;
            for index in candidates {
                let mut dedicated =
                    vk::MemoryDedicatedAllocateInfo::default().buffer(storage.buffer);
                let allocation = vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index)
                    .push_next(&mut dedicated);
                match device.allocate_memory(&allocation, None) {
                    Ok(memory) => {
                        storage.memory = memory;
                        break;
                    }
                    Err(error) => last_error = Some(error),
                }
            }
            if let Some(error) = last_error.filter(|_| storage.memory == vk::DeviceMemory::null()) {
                return Err(error).context("allocate host-coherent geometry arena");
            }
            ensure!(
                storage.memory != vk::DeviceMemory::null(),
                "no host-coherent memory type for the geometry arena"
            );
            device
                .bind_buffer_memory(storage.buffer, storage.memory, 0)
                .context("bind shared geometry storage")?;
            storage.address = device
                .map_memory(
                    storage.memory,
                    0,
                    vk::WHOLE_SIZE,
                    vk::MemoryMapFlags::empty(),
                )
                .context("map shared geometry storage")? as usize;
        }
        Ok(storage)
    }
}

impl Drop for MappedStorage {
    fn drop(&mut self) {
        unsafe {
            if self.address != 0 {
                self.device.unmap_memory(self.memory);
            }
            if self.buffer != vk::Buffer::null() {
                self.device.destroy_buffer(self.buffer, None);
            }
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }

        // Keep the reservation registered until Vulkan storage is gone.
        if self.registered {
            if let Ok(mut live) = LIVE_ARENA.lock() {
                *live = None;
            }
        }
    }
}

#[cfg(test)]
mod geometry_arena_tests {
    use super::*;

    #[test]
    fn geometry_arena_holder_log_names_live_holders_only() {
        let a = FrameGeneration::synthetic(9, 1);
        let b = FrameGeneration::synthetic(9, 2);
        let state = |frame: FrameGeneration| match frame.generation() {
            1 => SubmissionState::Submitted(Some(0x0d00_0000_0000_0001)),
            2 => SubmissionState::Recording,
            _ => SubmissionState::Released,
        };
        let log = HolderLog::default();
        log.note(a, state);
        log.note(a, state);
        log.note(b, state);
        assert_eq!(log.snapshot(state), vec![
            LeaseHolder { frame: a, state: state(a) },
            LeaseHolder { frame: b, state: SubmissionState::Recording },
        ]);
        // Released holders are pruned and never reported.
        let released = |_| SubmissionState::Released;
        assert!(log.snapshot(released).is_empty());
        log.note(FrameGeneration::synthetic(9, 3), released);
        assert_eq!(log.0.lock().unwrap().len(), 1);
        for generation in 10..10 + HOLDER_HISTORY as u64 + 4 {
            log.note(FrameGeneration::synthetic(9, generation), |_| SubmissionState::Recording);
        }
        assert_eq!(log.0.lock().unwrap().len(), HOLDER_HISTORY, "bounded");
    }
}
