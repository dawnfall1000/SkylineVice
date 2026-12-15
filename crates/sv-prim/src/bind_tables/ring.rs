//! S3 §2.4 / CN-A / CN-B: the frame-owned, persistently mapped upload ring.
//!
//! * Slices are bump-allocated from host-visible pages. Every slice offset is aligned to
//!   `max(16, minStorageBufferOffsetAlignment, minUniformBufferOffsetAlignment,
//!   minTexelBufferOffsetAlignment)` so one slice may be bound as any of those descriptors.
//! * Pages used while a recording is open are retired together with that recording at
//!   [`FrameRing::end_frame`] under a timeline value; [`FrameRing::retire`] moves completed
//!   pages to the free list, but reuse also waits for all external page leases to go away.
//!   Native bind slots (including a clean camera's K constant) can persist
//!   past a recording. Their lease pins the bytes, not just the Vulkan allocation: a page
//!   must not be overwritten while a later recording can still reference an old slice.
//! * Host-coherent memory is preferred (no flush). With a non-coherent type
//!   [`FrameRing::flush_ranges`] returns the written ranges aligned to `nonCoherentAtomSize`
//!   for `vkFlushMappedMemoryRanges` before submit. Host writes are made visible to the
//!   device by the submit itself (implicit host-write guarantee); no barrier per publish.
//! * The ring is the only state shared between contexts: the owner wraps it in a mutex
//!   ([`SharedRing`]); the bind tables themselves take no locks.

use std::collections::VecDeque;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::startup_reader_chokes::Lease;
use crate::startup_reader_draws::BufferSlice;

/// Default page: 1 MiB (constants publish ≤ 0x7FC per row; CN-B streams take 128 KiB each).
pub const DEFAULT_PAGE_BYTES: u64 = 1 << 20;

/// Device limits the ring honours (Vulkan limits chapter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingLimits {
    pub min_storage_buffer_offset_alignment: u64,
    pub min_uniform_buffer_offset_alignment: u64,
    pub min_texel_buffer_offset_alignment: u64,
    pub non_coherent_atom_size: u64,
}

impl RingLimits {
    pub fn from_limits(limits: &vk::PhysicalDeviceLimits) -> Self {
        RingLimits {
            min_storage_buffer_offset_alignment: limits.min_storage_buffer_offset_alignment,
            min_uniform_buffer_offset_alignment: limits.min_uniform_buffer_offset_alignment,
            min_texel_buffer_offset_alignment: limits.min_texel_buffer_offset_alignment,
            non_coherent_atom_size: limits.non_coherent_atom_size,
        }
    }

    /// Alignment of every slice offset (all limits are powers of two).
    pub fn slice_align(&self) -> u64 {
        16u64
            .max(self.min_storage_buffer_offset_alignment)
            .max(self.min_uniform_buffer_offset_alignment)
            .max(self.min_texel_buffer_offset_alignment)
            .next_power_of_two()
    }
}

/// One persistently mapped page.
pub struct RingPage {
    pub buffer: vk::Buffer,
    /// For `vkFlushMappedMemoryRanges` (non-coherent pages only).
    pub memory: vk::DeviceMemory,
    /// Offset of the buffer inside `memory` (flush ranges are memory offsets).
    pub memory_offset: u64,
    pub mapped: NonNull<u8>,
    pub size: u64,
    pub coherent: bool,
    /// Keeps the buffer and memory alive (dropped last by every slice).
    pub lease: Lease,
}

// SAFETY: the mapped pointer is owned by the page's lease; access is serialised by the ring owner.
unsafe impl Send for RingPage {}

/// Page source: the Vulkan owner in production, a heap fake in tests.
pub trait RingMemory: Send {
    fn allocate(&mut self, size: u64) -> Result<RingPage>;
}

/// A sub-range of a ring page, written by the CPU. Its lease pins the bytes against recycling,
/// including when a persistent bind slot carries the slice into a later recording.
#[derive(Clone)]
pub struct RingSlice {
    pub buffer: vk::Buffer,
    pub offset: u64,
    pub range: u64,
    ptr: usize,
    /// Ring allocation generation (monotonic, never 0).
    pub generation: u64,
    pub lease: Lease,
}

impl RingSlice {
    /// CPU address of byte 0 of the slice (persistently mapped).
    pub fn cpu_ptr(&self) -> *mut u8 {
        self.ptr as *mut u8
    }

    /// # Safety
    /// The caller must not modify this slice concurrently. Keeping the slice alive pins its
    /// page even after the original recording retires.
    pub unsafe fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr as *const u8, self.range as usize) }
    }

    pub fn buffer_slice(&self) -> BufferSlice {
        BufferSlice { buffer: self.buffer, offset: self.offset, range: self.range, lease: self.lease.clone() }
    }
}

impl std::fmt::Debug for RingSlice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RingSlice({:?}+{:#x}..+{:#x} generation {})", self.buffer, self.offset, self.range, self.generation)
    }
}

struct ActivePage {
    page: RingPage,
    cursor: u64,
}

/// Frame-owned upload ring (see module docs).
pub struct FrameRing {
    memory: Box<dyn RingMemory>,
    limits: RingLimits,
    page_bytes: u64,
    free: Vec<RingPage>,
    active: Vec<ActivePage>,
    in_flight: VecDeque<(u64, Vec<RingPage>)>,
    next_gen: u64,
    pinned_warning_logged: bool,
}

pub type SharedRing = Mutex<FrameRing>;

fn align_up(v: u64, a: u64) -> u64 {
    v.div_ceil(a) * a
}

impl FrameRing {
    pub fn new(memory: Box<dyn RingMemory>, limits: RingLimits, page_bytes: u64) -> Self {
        FrameRing {
            memory,
            limits,
            page_bytes: page_bytes.max(limits.slice_align()),
            free: Vec::new(),
            active: Vec::new(),
            in_flight: VecDeque::new(),
            next_gen: 1,
            pinned_warning_logged: false,
        }
    }

    pub fn limits(&self) -> RingLimits {
        self.limits
    }

    pub fn slice_align(&self) -> u64 {
        self.limits.slice_align()
    }

    /// Full buffer creation size for a slice of this recording. A retained lease
    /// can outlive the recording, so require a match among the active pages.
    pub fn active_buffer_size(&self, slice: &RingSlice) -> Result<u64> {
        let active = self.active.iter().rev()
            .find(|a| a.page.buffer == slice.buffer && Arc::ptr_eq(&a.page.lease, &slice.lease))
            .context("ring slice does not belong to an active page")?;
        let end = slice.offset.checked_add(slice.range).context("ring slice range overflow")?;
        ensure!(slice.range != 0 && end <= active.cursor && end <= active.page.size,
            "ring slice outside allocated page range");
        ensure!((active.page.mapped.as_ptr() as usize).checked_add(usize::try_from(slice.offset)?) == Some(slice.ptr),
            "ring slice offset does not match mapped address");
        Ok(active.page.size)
    }

    /// Reserve `bytes` (> 0) at an offset aligned to `max(align, slice_align)`.
    pub fn alloc(&mut self, bytes: u64, align: u64) -> Result<RingSlice> {
        ensure!(bytes != 0, "empty ring allocation");
        let align = align.max(1).next_power_of_two().max(self.limits.slice_align());
        let fits = |a: &ActivePage| align_up(a.cursor, align).checked_add(bytes).is_some_and(|end| end <= a.page.size);
        if !self.active.last().is_some_and(fits) {
            let page = self.take_page(bytes)?;
            self.active.push(ActivePage { page, cursor: 0 });
        }
        let active = self.active.last_mut().context("ring has no active page")?;
        let offset = align_up(active.cursor, align);
        active.cursor = offset + bytes;
        let generation = self.next_gen;
        self.next_gen += 1;
        Ok(RingSlice {
            buffer: active.page.buffer,
            offset,
            range: bytes,
            ptr: active.page.mapped.as_ptr() as usize + offset as usize,
            generation,
            lease: active.page.lease.clone(),
        })
    }

    /// Copy `data` now (copy-at-publish) into a slice of `max(len, min_range)` bytes, zero-padded.
    pub fn write(&mut self, data: &[u8], min_range: u64) -> Result<RingSlice> {
        let range = (data.len() as u64).max(min_range).max(1);
        let slice = self.alloc(range, 16)?;
        // SAFETY: the slice is a fresh, exclusively owned range of a mapped page.
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), slice.cpu_ptr(), data.len());
            std::ptr::write_bytes(slice.cpu_ptr().add(data.len()), 0, (range as usize) - data.len());
        }
        Ok(slice)
    }

    fn take_page(&mut self, need: u64) -> Result<RingPage> {
        let align = self.limits.slice_align();
        // A fence only retires one use. BindTables / descriptor snapshots / recorded work
        // can still lease this page for a later use. `get_mut` requires both exclusive strong
        // ownership and no weak references (which could otherwise upgrade during reuse).
        // Do not use make_mut: copying the owner does not copy its mapped GPU allocation.
        let mut pinned_pages = 0usize;
        let mut pinned_bytes = 0u64;
        if let Some(i) = self.free.iter_mut().position(|p| {
            if Arc::get_mut(&mut p.lease).is_none() {
                pinned_pages += 1;
                pinned_bytes = pinned_bytes.saturating_add(p.size);
                false
            } else {
                p.size >= need
            }
        }) {
            return Ok(self.free.swap_remove(i));
        }
        // A persistent slot pins its whole page. Make sustained retention visible, without
        // dropping constants, guessing camera state, waiting on the CPU, or refusing work.
        if pinned_bytes >= 64 * 1024 * 1024 && !self.pinned_warning_logged {
            self.pinned_warning_logged = true;
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice constant ring: {pinned_pages} fence-retired pages ({pinned_bytes} bytes) pinned by live leases; allocating another page to preserve bound constants"
            ));
        }
        let size = align_up(need.max(self.page_bytes), align);
        let page = self.memory.allocate(size)?;
        ensure!(page.size >= size, "ring page allocator returned {} bytes for {size}", page.size);
        Ok(page)
    }

    /// The recording that used the active pages closes; they are reusable once `timeline`
    /// is reported complete and no slice or consumer still leases the page.
    pub fn end_frame(&mut self, timeline: u64) {
        if self.active.is_empty() {
            return;
        }
        let pages = self.active.drain(..).map(|a| a.page).collect();
        self.in_flight.push_back((timeline, pages));
    }

    /// Move every page whose recording timeline value is `<= completed` to the retired list.
    /// `take_page` additionally checks live leases before reusing its bytes.
    pub fn retire(&mut self, completed: u64) {
        while self.in_flight.front().is_some_and(|(t, _)| *t <= completed) {
            if let Some((_, pages)) = self.in_flight.pop_front() {
                self.free.extend(pages);
            }
        }
    }

    /// Written ranges of the active non-coherent pages, aligned to `nonCoherentAtomSize`
    /// (clamped to the page). Empty for host-coherent memory.
    pub fn flush_ranges(&self) -> Vec<vk::MappedMemoryRange<'static>> {
        let atom = self.limits.non_coherent_atom_size.max(1);
        self.active
            .iter()
            .filter(|a| !a.page.coherent && a.cursor != 0)
            .map(|a| {
                let start = a.page.memory_offset / atom * atom;
                let end = align_up(a.page.memory_offset + a.cursor, atom);
                // VUID-VkMappedMemoryRange-size-01390: a multiple of the atom, or the rest of the allocation.
                let size = if end > a.page.memory_offset + a.page.size { vk::WHOLE_SIZE } else { end - start };
                vk::MappedMemoryRange::default().memory(a.page.memory).offset(start).size(size)
            })
            .collect()
    }

    /// Pages waiting for their recording's fence (diagnostics/tests).
    pub fn in_flight_pages(&self) -> usize {
        self.in_flight.iter().map(|(_, p)| p.len()).sum()
    }

    /// Retired pages, including pages still pinned by a persistent bind slot or consumer.
    pub fn free_pages(&self) -> usize {
        self.free.len()
    }
}

// ------------------------------------------------------------------ Vulkan page owner

struct VkPage {
    device: ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}

impl Drop for VkPage {
    fn drop(&mut self) {
        // SAFETY: the last lease is gone; a page is reused only after its fence and after
        // every external slice/consumer has released it.
        unsafe {
            self.device.unmap_memory(self.memory);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

/// Host-visible pages (`HOST_VISIBLE | HOST_COHERENT` preferred, plain `HOST_VISIBLE` with
/// flushes otherwise), usable as uniform/storage/texel/vertex/index/indirect/transfer source.
pub struct VkRingMemory {
    device: ash::Device,
    memory_properties: vk::PhysicalDeviceMemoryProperties,
}

impl VkRingMemory {
    pub const USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
        vk::BufferUsageFlags::UNIFORM_BUFFER.as_raw()
            | vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
            | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER.as_raw()
            | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER.as_raw()
            | vk::BufferUsageFlags::VERTEX_BUFFER.as_raw()
            | vk::BufferUsageFlags::INDEX_BUFFER.as_raw()
            | vk::BufferUsageFlags::INDIRECT_BUFFER.as_raw()
            | vk::BufferUsageFlags::TRANSFER_SRC.as_raw(),
    );

    pub fn new(device: ash::Device, memory_properties: vk::PhysicalDeviceMemoryProperties) -> Self {
        VkRingMemory { device, memory_properties }
    }

    fn memory_type(&self, bits: u32) -> Option<(u32, bool)> {
        let types = &self.memory_properties.memory_types[..self.memory_properties.memory_type_count as usize];
        let find = |want: vk::MemoryPropertyFlags| {
            types.iter().enumerate().find(|(i, t)| bits & (1 << i) != 0 && t.property_flags.contains(want)).map(|(i, _)| i as u32)
        };
        find(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)
            .map(|i| (i, true))
            .or_else(|| find(vk::MemoryPropertyFlags::HOST_VISIBLE).map(|i| (i, false)))
    }
}

impl RingMemory for VkRingMemory {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        let d = &self.device;
        // SAFETY: plain object creation on a live device; every failure path frees what it made.
        unsafe {
            let buffer = d
                .create_buffer(&vk::BufferCreateInfo::default().size(size).usage(Self::USAGE).sharing_mode(vk::SharingMode::EXCLUSIVE), None)
                .context("create ring page buffer")?;
            let req = d.get_buffer_memory_requirements(buffer);
            let Some((type_index, coherent)) = self.memory_type(req.memory_type_bits) else {
                d.destroy_buffer(buffer, None);
                anyhow::bail!("no host-visible memory type for the upload ring");
            };
            let memory = match d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(type_index), None) {
                Ok(m) => m,
                Err(e) => {
                    d.destroy_buffer(buffer, None);
                    return Err(e).context("allocate ring page memory");
                }
            };
            let mapped = d
                .bind_buffer_memory(buffer, memory, 0)
                .and_then(|_| d.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()));
            let mapped = match mapped {
                Ok(p) => p,
                Err(e) => {
                    d.destroy_buffer(buffer, None);
                    d.free_memory(memory, None);
                    return Err(e).context("bind/map ring page");
                }
            };
            let mapped = NonNull::new(mapped.cast::<u8>()).context("ring page mapped at null")?;
            let lease: Lease = Arc::new(VkPage { device: d.clone(), buffer, memory });
            Ok(RingPage { buffer, memory, memory_offset: 0, mapped, size, coherent, lease })
        }
    }
}

// ------------------------------------------------------------------ heap fake (tests)

#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    /// Heap pages with fake buffer handles; `allocated` counts real allocations.
    pub struct HeapMemory {
        pub allocated: Arc<std::sync::atomic::AtomicUsize>,
        pub coherent: bool,
    }

    struct HeapPage(#[allow(dead_code)] Box<[u128]>);

    impl RingMemory for HeapMemory {
        fn allocate(&mut self, size: u64) -> Result<RingPage> {
            let n = self.allocated.fetch_add(1, std::sync::atomic::Ordering::SeqCst) as u64 + 1;
            let mut block = vec![0u128; size.div_ceil(16) as usize].into_boxed_slice();
            let mapped = NonNull::new(block.as_mut_ptr().cast::<u8>()).unwrap();
            Ok(RingPage {
                buffer: vk::Handle::from_raw(0x1000 + n),
                memory: vk::Handle::from_raw(0x2000 + n),
                memory_offset: 0,
                mapped,
                size,
                coherent: self.coherent,
                lease: Arc::new(HeapPage(block)),
            })
        }
    }

    pub fn limits(align: u64) -> RingLimits {
        RingLimits {
            min_storage_buffer_offset_alignment: align,
            min_uniform_buffer_offset_alignment: 64,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 64,
        }
    }

    pub fn ring(align: u64, page: u64) -> (FrameRing, Arc<std::sync::atomic::AtomicUsize>) {
        let allocated = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mem = HeapMemory { allocated: allocated.clone(), coherent: true };
        (FrameRing::new(Box::new(mem), limits(align), page), allocated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_buffer_size_follows_the_leased_page_until_frame_end() -> Result<()> {
        let (mut ring, _) = fake::ring(64, 256);
        let first = ring.alloc(17, 16)?;
        let tail = ring.alloc(8, 16)?;
        let second = ring.alloc(257, 16)?;
        assert_eq!(ring.active_buffer_size(&first)?, 256);
        assert_eq!(ring.active_buffer_size(&second)?, 320);
        assert_eq!(ring.active_buffer_size(&tail)?, 256);
        ring.end_frame(1);
        assert!(ring.active_buffer_size(&first).is_err());
        ring.retire(1);
        assert!(ring.active_buffer_size(&second).is_err());
        Ok(())
    }

    #[test]
    fn active_buffer_size_rejects_mismatched_page_and_invalid_ranges() -> Result<()> {
        let (mut ring, _) = fake::ring(64, 256);
        let first = ring.alloc(64, 16)?;
        let mut slice = ring.alloc(32, 16)?;
        let other = ring.alloc(256, 16)?;
        assert_eq!(ring.active_buffer_size(&slice)?, 256);
        assert!(ring.active_buffer_size(&RingSlice { lease: other.lease.clone(), ..slice.clone() }).is_err());
        assert!(ring.active_buffer_size(&RingSlice { buffer: other.buffer, ..slice.clone() }).is_err());
        assert!(ring.active_buffer_size(&RingSlice { offset: first.offset, ..slice.clone() }).is_err());
        for range in [0, 33, 256, u64::MAX] {
            slice.range = range;
            assert!(ring.active_buffer_size(&slice).is_err());
        }
        Ok(())
    }
}
