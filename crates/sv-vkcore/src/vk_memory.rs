//! Device-scoped Vulkan memory sub-allocator (r398).
//!
//! The title creates thousands of small CPU-written native objects per frame
//! in world (prim_misc structured children: 1-2 elements of 64 bytes each).
//! One `VkDeviceMemory` per resource made every frame retirement run
//! thousands of `vkFreeMemory`/`vkUnmapMemory` calls (NVIDIA/WDDM
//! `NtGdiDdDDIUnlock2`, 12+ s per frame) and is bounded by
//! `maxMemoryAllocationCount` (4096 on the target driver).
//!
//! Design:
//! * One allocator per `VkDevice`, found through a process registry keyed by
//!   the raw device handle, so the existing `(device, memory properties)`
//!   creation helpers keep their signatures.
//! * Per (memory type index, resource tiling) pool, blocks of 64 MiB (or
//!   heap / 16 when smaller) allocated once. Linear resources (buffers) and
//!   optimal-tiling images never share a block, which satisfies
//!   `bufferImageGranularity` without padding.
//! * Inside a block, a best-fit free list ordered by size with coalescing on
//!   free ([`RangeAllocator`]).
//! * A dedicated `VkDeviceMemory` when `VkMemoryDedicatedRequirements` says
//!   prefers / requires, or the resource is at least half a block.
//! * Host-visible blocks are mapped once at creation and stay mapped; a
//!   sub-allocation's pointer is the block mapping plus its offset. In
//!   non-coherent types sub-allocations are placed and sized in
//!   `nonCoherentAtomSize` units so flush / invalidate ranges never cross
//!   into a neighbour.
//! * Freeing a range happens when the owning resource drops (its last lease;
//!   the Vulkan object is unused by then). Empty blocks are cached (two per
//!   pool), the rest freed. When the device's last sub-allocation drops, all
//!   cached blocks are freed and the device entry removed, so a device torn
//!   down after releasing its resources leaves nothing behind.
//!   [`retire_device`] is called by the renderer pool before `vkDestroyDevice`.
use anyhow::{Context, Result};
use ash::{Device, vk};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// Preferred block size.
pub const DEFAULT_BLOCK_BYTES: u64 = 64 << 20;
/// Empty blocks kept per pool for reuse before they are freed.
pub const EMPTY_BLOCKS_KEPT: usize = 2;
/// Spec maximum of `nonCoherentAtomSize`; used when the device registered no limits.
pub const DEFAULT_NON_COHERENT_ATOM: u64 = 256;
const BLOCK_ROUNDING: u64 = 1 << 20;

/// Whether a resource is linear (buffers, linear images) or non-linear
/// (optimal-tiling images). The two never share a block
/// (`bufferImageGranularity`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceTiling {
    Linear,
    Optimal,
}

// ---------------------------------------------------------------------------
// Pure range logic (GPU-free, unit tested)
// ---------------------------------------------------------------------------

pub fn align_up(value: u64, alignment: u64) -> u64 {
    if alignment <= 1 {
        value
    } else {
        value.div_ceil(alignment) * alignment
    }
}

pub fn align_down(value: u64, alignment: u64) -> u64 {
    if alignment <= 1 { value } else { value / alignment * alignment }
}

/// Block size for a heap: 64 MiB, or heap / 16 when smaller, in whole MiB
/// (at least 1 MiB), so it is a multiple of every `nonCoherentAtomSize`.
pub fn block_size_for_heap(heap_size: u64) -> u64 {
    let size = DEFAULT_BLOCK_BYTES.min(heap_size / 16);
    align_down(size, BLOCK_ROUNDING).max(BLOCK_ROUNDING)
}

/// Dedicated allocation when the driver prefers or requires it, or when the
/// resource takes at least half a block.
pub fn wants_dedicated(prefers: bool, requires: bool, size: u64, block_size: u64) -> bool {
    requires || prefers || size.saturating_mul(2) >= block_size
}

/// Size and alignment of a sub-allocation. In host-visible non-coherent
/// types both are rounded to `nonCoherentAtomSize` so flushes stay inside it.
pub fn placement(size: u64, alignment: u64, non_coherent_atom: Option<u64>) -> (u64, u64) {
    let alignment = alignment.max(1);
    match non_coherent_atom {
        Some(atom) if atom > 1 => (align_up(size.max(1), atom), alignment.max(atom)),
        _ => (size.max(1), alignment),
    }
}

/// Free-range allocator for one block: best fit by size, coalescing on free.
#[derive(Debug)]
pub struct RangeAllocator {
    size: u64,
    by_offset: BTreeMap<u64, u64>,
    by_size: BTreeSet<(u64, u64)>,
    used: u64,
    live: usize,
}

impl RangeAllocator {
    pub fn new(size: u64) -> Self {
        let mut ranges = Self {
            size,
            by_offset: BTreeMap::new(),
            by_size: BTreeSet::new(),
            used: 0,
            live: 0,
        };
        if size != 0 {
            ranges.insert_free(0, size);
        }
        ranges
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn used(&self) -> u64 {
        self.used
    }

    pub fn live(&self) -> usize {
        self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    pub fn free_ranges(&self) -> usize {
        self.by_offset.len()
    }

    pub fn largest_free(&self) -> u64 {
        self.by_size.iter().next_back().map_or(0, |&(size, _)| size)
    }

    fn insert_free(&mut self, offset: u64, size: u64) {
        self.by_offset.insert(offset, size);
        self.by_size.insert((size, offset));
    }

    fn remove_free(&mut self, offset: u64, size: u64) {
        self.by_offset.remove(&offset);
        self.by_size.remove(&(size, offset));
    }

    /// Returns the offset of a `size`-byte range aligned to `alignment`.
    pub fn allocate(&mut self, size: u64, alignment: u64) -> Option<u64> {
        if size == 0 || size > self.size {
            return None;
        }
        let fits = |offset: u64, free: u64| {
            let start = align_up(offset, alignment);
            start.checked_add(size).is_some_and(|end| end <= offset + free)
        };
        // Best fit among the smallest candidates; a range of size + alignment - 1
        // always fits, so the search is bounded.
        const CANDIDATES: usize = 8;
        let mut chosen = self
            .by_size
            .range((size, 0)..)
            .take(CANDIDATES)
            .find(|&&(free, offset)| fits(offset, free))
            .copied();
        if chosen.is_none() {
            let guaranteed = size.checked_add(alignment.saturating_sub(1))?;
            chosen = self
                .by_size
                .range((guaranteed, 0)..)
                .find(|&&(free, offset)| fits(offset, free))
                .copied();
        }
        let (free, offset) = chosen?;
        self.remove_free(offset, free);
        let start = align_up(offset, alignment);
        if start > offset {
            self.insert_free(offset, start - offset);
        }
        let end = start + size;
        if end < offset + free {
            self.insert_free(end, offset + free - end);
        }
        self.used += size;
        self.live += 1;
        Some(start)
    }

    /// Returns `[offset, offset + size)` and merges it with free neighbours.
    pub fn free(&mut self, offset: u64, size: u64) {
        debug_assert!(offset + size <= self.size);
        debug_assert!(self.live > 0);
        let mut start = offset;
        let mut end = offset + size;
        if let Some((&prev, &prev_size)) = self.by_offset.range(..offset).next_back() {
            debug_assert!(prev + prev_size <= offset, "double free of a sub-allocation");
            if prev + prev_size == offset {
                self.remove_free(prev, prev_size);
                start = prev;
            }
        }
        if let Some(&next_size) = self.by_offset.get(&end) {
            self.remove_free(end, next_size);
            end += next_size;
        }
        self.insert_free(start, end - start);
        self.used -= size;
        self.live -= 1;
    }
}

/// Blocks of one (memory type, tiling) pool.
#[derive(Debug, Default)]
pub struct Pool {
    blocks: Vec<(u64, RangeAllocator)>,
}

impl Pool {
    pub fn add_block(&mut self, id: u64, size: u64) {
        self.blocks.push((id, RangeAllocator::new(size)));
    }

    pub fn try_allocate(&mut self, size: u64, alignment: u64) -> Option<(u64, u64)> {
        self.blocks
            .iter_mut()
            .find_map(|(id, ranges)| ranges.allocate(size, alignment).map(|offset| (*id, offset)))
    }

    /// Frees the range; returns the block to release when the pool now holds
    /// more than `keep_empty` empty blocks.
    pub fn free(&mut self, block: u64, offset: u64, size: u64, keep_empty: usize) -> Option<u64> {
        let index = self.blocks.iter().position(|(id, _)| *id == block)?;
        self.blocks[index].1.free(offset, size);
        if !self.blocks[index].1.is_empty() {
            return None;
        }
        let empty = self.blocks.iter().filter(|(_, ranges)| ranges.is_empty()).count();
        if empty > keep_empty {
            Some(self.blocks.remove(index).0)
        } else {
            None
        }
    }

    /// Removes every block (device teardown); returns their ids.
    pub fn drain(&mut self) -> Vec<u64> {
        self.blocks.drain(..).map(|(id, _)| id).collect()
    }

    pub fn blocks(&self) -> usize {
        self.blocks.len()
    }

    pub fn live(&self) -> usize {
        self.blocks.iter().map(|(_, ranges)| ranges.live()).sum()
    }

    pub fn used(&self) -> u64 {
        self.blocks.iter().map(|(_, ranges)| ranges.used()).sum()
    }
}

// ---------------------------------------------------------------------------
// Device layer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PoolKey {
    type_index: u32,
    tiling: ResourceTiling,
    /// Blocks allocated with `VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT` are their own pool family:
    /// a buffer created with `SHADER_DEVICE_ADDRESS` usage may only be bound to such memory
    /// (VUID-vkBindBufferMemory-bufferDeviceAddress-03339), and existing blocks stay as they are.
    device_address: bool,
}

/// Whether the resource's memory must be allocated with `VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AddressMode {
    #[default]
    None,
    /// For buffers created with `VK_BUFFER_USAGE_SHADER_DEVICE_ADDRESS_BIT` (acceleration-structure
    /// storage, scratch and build inputs). Requires the `bufferDeviceAddress` feature.
    Device,
}

#[derive(Clone, Copy, Debug)]
struct DeviceLimits {
    non_coherent_atom: u64,
    buffer_image_granularity: u64,
    /// Device API >= 1.1: query `VkMemoryDedicatedRequirements`.
    requirements2: bool,
}

const DEFAULT_LIMITS: DeviceLimits = DeviceLimits {
    non_coherent_atom: DEFAULT_NON_COHERENT_ATOM,
    buffer_image_granularity: 1,
    requirements2: false,
};

struct BlockMemory {
    memory: vk::DeviceMemory,
    mapped: usize,
    size: u64,
    device_address: bool,
}

/// Snapshot of one device's allocator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryStats {
    pub blocks: usize,
    pub block_bytes: u64,
    pub live_suballocations: usize,
    pub suballocated_bytes: u64,
    pub dedicated: usize,
    pub dedicated_bytes: u64,
    /// `VkDeviceMemory` objects owned (blocks + dedicated), against
    /// `maxMemoryAllocationCount`.
    pub vk_allocations: usize,
    /// Blocks of the device-address pool family (subset of `blocks`).
    pub device_address_blocks: usize,
    /// The device's `bufferImageGranularity`; satisfied by keeping linear and
    /// optimal-tiling resources in separate pools.
    pub buffer_image_granularity: u64,
}

struct DeviceState {
    device: Device,
    epoch: u64,
    limits: DeviceLimits,
    pools: HashMap<PoolKey, Pool>,
    blocks: HashMap<u64, BlockMemory>,
    next_block: u64,
    dedicated: usize,
    dedicated_bytes: u64,
}

impl DeviceState {
    fn live(&self) -> usize {
        self.dedicated + self.pools.values().map(Pool::live).sum::<usize>()
    }

    unsafe fn free_block(&mut self, id: u64) {
        if let Some(block) = self.blocks.remove(&id) {
            unsafe {
                if block.mapped != 0 {
                    self.device.unmap_memory(block.memory);
                }
                self.device.free_memory(block.memory, None);
            }
        }
    }

    unsafe fn release_all_blocks(&mut self) {
        let ids: Vec<u64> = self.pools.values_mut().flat_map(Pool::drain).collect();
        for id in ids {
            unsafe { self.free_block(id) };
        }
        self.pools.clear();
    }

    fn stats(&self) -> MemoryStats {
        MemoryStats {
            blocks: self.blocks.len(),
            block_bytes: self.blocks.values().map(|b| b.size).sum(),
            live_suballocations: self.pools.values().map(Pool::live).sum(),
            suballocated_bytes: self.pools.values().map(Pool::used).sum(),
            dedicated: self.dedicated,
            dedicated_bytes: self.dedicated_bytes,
            vk_allocations: self.blocks.len() + self.dedicated,
            device_address_blocks: self.blocks.values().filter(|b| b.device_address).count(),
            buffer_image_granularity: self.limits.buffer_image_granularity,
        }
    }
}

#[derive(Default)]
struct Registry {
    devices: HashMap<u64, DeviceState>,
    limits: HashMap<u64, DeviceLimits>,
    next_epoch: u64,
}

fn registry() -> MutexGuard<'static, Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn device_key(device: &Device) -> u64 {
    use vk::Handle;
    device.handle().as_raw()
}

impl Registry {
    fn state(&mut self, device: &Device) -> &mut DeviceState {
        let key = device_key(device);
        let limits = self.limits.get(&key).copied().unwrap_or(DEFAULT_LIMITS);
        let next_epoch = &mut self.next_epoch;
        self.devices.entry(key).or_insert_with(|| {
            *next_epoch += 1;
            DeviceState {
                device: device.clone(),
                epoch: *next_epoch,
                limits,
                pools: HashMap::new(),
                blocks: HashMap::new(),
                next_block: 0,
                dedicated: 0,
                dedicated_bytes: 0,
            }
        })
    }

    fn remove_if_idle(&mut self, key: u64) {
        if self.devices.get(&key).is_some_and(|state| state.live() == 0) {
            if let Some(mut state) = self.devices.remove(&key) {
                unsafe { state.release_all_blocks() };
            }
        }
    }
}

/// Records the device limits the allocator needs. Called once after
/// `vkCreateDevice`; devices that never register use conservative defaults
/// (atom 256, no `VkMemoryDedicatedRequirements` query).
pub fn register_device(device: &Device, limits: &vk::PhysicalDeviceLimits, api_version: u32) {
    let mut registry = registry();
    let key = device_key(device);
    registry.limits.insert(
        key,
        DeviceLimits {
            non_coherent_atom: limits.non_coherent_atom_size.max(1),
            buffer_image_granularity: limits.buffer_image_granularity.max(1),
            requirements2: api_version >= vk::API_VERSION_1_1,
        },
    );
    // An idle entry created before registration picks the limits up on next use.
    registry.remove_if_idle(key);
}

/// Releases the device's allocator before `vkDestroyDevice`. Returns the
/// number of allocations still live (leaked past device retirement); their
/// later drops do not touch the destroyed device.
pub fn retire_device(device: &Device) -> usize {
    let mut registry = registry();
    let key = device_key(device);
    registry.limits.remove(&key);
    let Some(mut state) = registry.devices.remove(&key) else {
        return 0;
    };
    let live = state.live();
    if live == 0 {
        unsafe { state.release_all_blocks() };
    } else {
        eprintln!(
            "SkylineVice vk memory: device retired with {live} live allocations; {} blocks left to device teardown",
            state.blocks.len()
        );
    }
    live
}

pub fn stats(device: &Device) -> MemoryStats {
    registry()
        .devices
        .get(&device_key(device))
        .map(DeviceState::stats)
        .unwrap_or_default()
}

enum Placement {
    Block { key: PoolKey, block: u64 },
    Dedicated,
}

/// One bound memory range. Dropping it returns the range to its block (or
/// frees the dedicated memory); the resource bound to it must already be
/// destroyed or unused.
pub struct MemoryAllocation {
    device_key: u64,
    epoch: u64,
    memory: vk::DeviceMemory,
    offset: u64,
    size: u64,
    /// Bytes of the backing `VkDeviceMemory` (block or dedicated).
    memory_size: u64,
    mapped: usize,
    coherent: bool,
    atom: u64,
    placement: Placement,
    /// Creating call site (memory-growth report).
    site: (&'static str, u32),
}

/// Live allocation bytes per creating call site (memory-growth report).
static LIVE_SITES: std::sync::Mutex<Option<std::collections::HashMap<(&'static str, u32), (u64, u64)>>> =
    std::sync::Mutex::new(None);

fn live_site_add(site: (&'static str, u32), size: u64, sign: i64) {
    if let Ok(mut map) = LIVE_SITES.lock() {
        let e = map.get_or_insert_with(Default::default).entry(site).or_default();
        if sign > 0 {
            e.0 += 1;
            e.1 += size;
        } else {
            e.0 = e.0.saturating_sub(1);
            e.1 = e.1.saturating_sub(size);
        }
    }
}

/// Live device-memory allocation bytes by creating call site (buffers, images, acceleration
/// structures through this allocator), largest first.
pub fn live_memory_report(top: usize) -> String {
    let Ok(map) = LIVE_SITES.lock() else { return "memory registry poisoned".into() };
    let mut rows: Vec<_> = map.iter().flat_map(|m| m.iter()).filter(|(_, v)| v.0 != 0).map(|(k, v)| (*k, *v)).collect();
    rows.sort_by(|a, b| b.1.1.cmp(&a.1.1));
    let total: u64 = rows.iter().map(|r| r.1.1).sum();
    let mut out = format!("live allocations {} MiB in {} sites:", total >> 20, rows.len());
    for ((file, line), (count, bytes)) in rows.into_iter().take(top) {
        out.push_str(&format!(" [{file}:{line} x{count} {} MiB]", bytes >> 20));
    }
    out
}

impl MemoryAllocation {
    pub fn memory(&self) -> vk::DeviceMemory {
        self.memory
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn is_dedicated(&self) -> bool {
        matches!(self.placement, Placement::Dedicated)
    }

    pub fn is_coherent(&self) -> bool {
        self.coherent
    }

    /// Persistent host pointer to this allocation's first byte, for host-visible types.
    pub fn mapped(&self) -> Option<*mut u8> {
        (self.mapped != 0).then(|| (self.mapped as *mut u8).wrapping_add(self.offset as usize))
    }

    fn range(&self, offset: u64, len: u64) -> vk::MappedMemoryRange<'static> {
        let start = align_down(self.offset + offset, self.atom);
        let end = align_up(self.offset + offset + len, self.atom);
        let range = vk::MappedMemoryRange::default().memory(self.memory).offset(start);
        if end >= self.memory_size {
            range.size(vk::WHOLE_SIZE)
        } else {
            range.size(end - start)
        }
    }

    /// Makes host writes to `[offset, offset + len)` of this allocation available.
    ///
    /// # Safety
    /// `device` must own the allocation.
    pub unsafe fn flush(&self, device: &Device, offset: u64, len: u64) -> Result<()> {
        if self.coherent || len == 0 {
            return Ok(());
        }
        unsafe { device.flush_mapped_memory_ranges(&[self.range(offset, len)]) }
            .context("flush sub-allocated memory")
    }

    /// Makes device writes to `[offset, offset + len)` visible to host reads.
    ///
    /// # Safety
    /// `device` must own the allocation.
    pub unsafe fn invalidate(&self, device: &Device, offset: u64, len: u64) -> Result<()> {
        if self.coherent || len == 0 {
            return Ok(());
        }
        unsafe { device.invalidate_mapped_memory_ranges(&[self.range(offset, len)]) }
            .context("invalidate sub-allocated memory")
    }
}

impl Drop for MemoryAllocation {
    fn drop(&mut self) {
        live_site_add(self.site, self.size, -1);
        let mut registry = registry();
        let Some(state) = registry.devices.get_mut(&self.device_key) else {
            return;
        };
        if state.epoch != self.epoch {
            return;
        }
        match self.placement {
            Placement::Dedicated => unsafe {
                if self.mapped != 0 {
                    state.device.unmap_memory(self.memory);
                }
                state.device.free_memory(self.memory, None);
                state.dedicated -= 1;
                state.dedicated_bytes -= self.size;
            },
            Placement::Block { key, block } => {
                let release = state
                    .pools
                    .get_mut(&key)
                    .and_then(|pool| pool.free(block, self.offset, self.size, EMPTY_BLOCKS_KEPT));
                if let Some(id) = release {
                    unsafe { state.free_block(id) };
                }
            }
        }
        registry.remove_if_idle(self.device_key);
    }
}

/// Memory requirements plus the driver's dedicated-allocation preference.
#[derive(Clone, Copy, Debug)]
pub struct Requirements {
    pub requirements: vk::MemoryRequirements,
    pub prefers_dedicated: bool,
    pub requires_dedicated: bool,
}

fn uses_requirements2(device: &Device) -> bool {
    registry()
        .limits
        .get(&device_key(device))
        .is_some_and(|limits| limits.requirements2)
}

/// # Safety
/// `buffer` must be a live buffer of `device`.
pub unsafe fn buffer_requirements(device: &Device, buffer: vk::Buffer) -> Requirements {
    unsafe {
        if uses_requirements2(device) {
            let mut dedicated = vk::MemoryDedicatedRequirements::default();
            let mut out = vk::MemoryRequirements2::default().push_next(&mut dedicated);
            device.get_buffer_memory_requirements2(
                &vk::BufferMemoryRequirementsInfo2::default().buffer(buffer),
                &mut out,
            );
            let requirements = out.memory_requirements;
            Requirements {
                requirements,
                prefers_dedicated: dedicated.prefers_dedicated_allocation == vk::TRUE,
                requires_dedicated: dedicated.requires_dedicated_allocation == vk::TRUE,
            }
        } else {
            Requirements {
                requirements: device.get_buffer_memory_requirements(buffer),
                prefers_dedicated: false,
                requires_dedicated: false,
            }
        }
    }
}

/// # Safety
/// `image` must be a live, non-disjoint image of `device`.
pub unsafe fn image_requirements(device: &Device, image: vk::Image) -> Requirements {
    unsafe {
        if uses_requirements2(device) {
            let mut dedicated = vk::MemoryDedicatedRequirements::default();
            let mut out = vk::MemoryRequirements2::default().push_next(&mut dedicated);
            device.get_image_memory_requirements2(
                &vk::ImageMemoryRequirementsInfo2::default().image(image),
                &mut out,
            );
            let requirements = out.memory_requirements;
            Requirements {
                requirements,
                prefers_dedicated: dedicated.prefers_dedicated_allocation == vk::TRUE,
                requires_dedicated: dedicated.requires_dedicated_allocation == vk::TRUE,
            }
        } else {
            Requirements {
                requirements: device.get_image_memory_requirements(image),
                prefers_dedicated: false,
                requires_dedicated: false,
            }
        }
    }
}

/// What a dedicated allocation is dedicated to.
#[derive(Clone, Copy, Debug)]
pub enum DedicatedTarget {
    Buffer(vk::Buffer),
    Image(vk::Image),
}

/// Allocates memory for `target` from memory type `type_index`.
///
/// # Safety
/// `memory` must describe the physical device of `device`; `target` must be
/// a live resource of `device`; the device must outlive the allocation.
#[track_caller]
pub unsafe fn allocate(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    requirements: &Requirements,
    type_index: u32,
    tiling: ResourceTiling,
    target: DedicatedTarget,
    force_dedicated: bool,
) -> Result<MemoryAllocation> {
    unsafe {
        allocate_addressed(device, memory, requirements, type_index, tiling, target, force_dedicated, AddressMode::None)
    }
}

/// [`allocate`] with the memory's device-address mode. `AddressMode::Device` places the range in
/// the device-address pool family (or chains the flag on a dedicated allocation).
///
/// # Safety
/// See [`allocate`]; with `AddressMode::Device` the device has `bufferDeviceAddress` enabled.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub unsafe fn allocate_addressed(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    requirements: &Requirements,
    type_index: u32,
    tiling: ResourceTiling,
    target: DedicatedTarget,
    force_dedicated: bool,
    address: AddressMode,
) -> Result<MemoryAllocation> {
    let device_address = address == AddressMode::Device;
    let types = memory.memory_types_as_slice();
    let ty = *types
        .get(type_index as usize)
        .context("memory type index outside the device's memory types")?;
    let heap_size = memory
        .memory_heaps_as_slice()
        .get(ty.heap_index as usize)
        .map_or(DEFAULT_BLOCK_BYTES * 16, |heap| heap.size);
    let host_visible = ty.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE);
    let coherent = ty.property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
    let block_size = block_size_for_heap(heap_size);
    let req = requirements.requirements;
    let mut registry = registry();
    let device_key = device_key(device);
    let state = registry.state(device);
    let atom = state.limits.non_coherent_atom;
    let (size, alignment) =
        placement(req.size, req.alignment, (host_visible && !coherent).then_some(atom));
    let dedicated = force_dedicated
        || wants_dedicated(
            requirements.prefers_dedicated,
            requirements.requires_dedicated,
            size,
            block_size,
        );
    let epoch = state.epoch;
    let caller = std::panic::Location::caller();
    let site = (caller.file(), caller.line());
    live_site_add(site, size, 1);
    let allocation = |memory, offset, memory_size, mapped, placement| MemoryAllocation {
        device_key,
        epoch,
        memory,
        offset,
        size,
        memory_size,
        mapped,
        coherent,
        atom,
        placement,
        site,
    };
    if !dedicated {
        let key = PoolKey { type_index, tiling, device_address };
        let pool = state.pools.entry(key).or_default();
        let mut placed = pool.try_allocate(size, alignment);
        if placed.is_none() {
            match unsafe { create_block(&state.device, type_index, block_size, host_visible, device_address) } {
                Ok(block) => {
                    let id = state.next_block;
                    state.next_block += 1;
                    eprintln!(
                        "SkylineVice vk memory: block {id} type {type_index} {} MiB ({}, {:?}{})",
                        block_size >> 20,
                        if host_visible { "host-visible" } else { "device-local" },
                        tiling,
                        if device_address { ", device address" } else { "" },
                    );
                    state.blocks.insert(id, block);
                    // Memory-growth report every 25 blocks (which call sites own the live buffers).
                    if id % 25 == 0 && id != 0 {
                        eprintln!("SkylineVice vk memory: at block {id} {}", live_memory_report(14));
                    }
                    let pool = state.pools.get_mut(&key).expect("pool created above");
                    pool.add_block(id, block_size);
                    placed = pool.try_allocate(size, alignment);
                }
                Err(error) => {
                    eprintln!(
                        "SkylineVice vk memory: block of {} MiB in type {type_index} refused ({error:#}); using a dedicated allocation",
                        block_size >> 20
                    );
                    static REPORTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                    if !REPORTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        eprintln!("SkylineVice vk memory: at first refusal {} | {}", live_memory_report(25), crate::vk_buffers::live_buffer_report(10));
                    }
                }
            }
        }
        if let Some((block, offset)) = placed {
            let backing = &state.blocks[&block];
            return Ok(allocation(
                backing.memory,
                offset,
                backing.size,
                backing.mapped,
                Placement::Block { key, block },
            ));
        }
    }
    let mut dedicated_info = match target {
        DedicatedTarget::Buffer(buffer) => vk::MemoryDedicatedAllocateInfo::default().buffer(buffer),
        DedicatedTarget::Image(image) => vk::MemoryDedicatedAllocateInfo::default().image(image),
    };
    let mut address_flags = vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
    let mut allocate_info = vk::MemoryAllocateInfo::default()
        .allocation_size(req.size)
        .memory_type_index(type_index)
        .push_next(&mut dedicated_info);
    if device_address {
        allocate_info = allocate_info.push_next(&mut address_flags);
    }
    let device_memory = unsafe { state.device.allocate_memory(&allocate_info, None) }
    .context("allocate dedicated resource memory")?;
    let mapped = if host_visible {
        match unsafe {
            state
                .device
                .map_memory(device_memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
        } {
            Ok(pointer) => pointer as usize,
            Err(error) => {
                unsafe { state.device.free_memory(device_memory, None) };
                return Err(error).context("map dedicated resource memory");
            }
        }
    } else {
        0
    };
    state.dedicated += 1;
    state.dedicated_bytes += size;
    Ok(allocation(device_memory, 0, req.size, mapped, Placement::Dedicated))
}

unsafe fn create_block(
    device: &Device,
    type_index: u32,
    size: u64,
    host_visible: bool,
    device_address: bool,
) -> Result<BlockMemory> {
    unsafe {
        let mut address_flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let mut info = vk::MemoryAllocateInfo::default()
            .allocation_size(size)
            .memory_type_index(type_index);
        if device_address {
            info = info.push_next(&mut address_flags);
        }
        let memory = device.allocate_memory(&info, None).context("allocate memory block")?;
        let mapped = if host_visible {
            match device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()) {
                Ok(pointer) => pointer as usize,
                Err(error) => {
                    device.free_memory(memory, None);
                    return Err(error).context("map memory block");
                }
            }
        } else {
            0
        };
        Ok(BlockMemory { memory, mapped, size, device_address })
    }
}

/// Queries requirements, allocates from the type `select` picks and binds `buffer`.
///
/// # Safety
/// See [`allocate`].
#[track_caller]
pub unsafe fn allocate_buffer(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    buffer: vk::Buffer,
    select: impl FnOnce(&vk::MemoryRequirements) -> Result<u32>,
) -> Result<MemoryAllocation> {
    unsafe { allocate_buffer_addressed(device, memory, buffer, AddressMode::None, select) }
}

/// [`allocate_buffer`] for a buffer whose memory needs `address` (`AddressMode::Device` for every
/// buffer created with `SHADER_DEVICE_ADDRESS` usage).
///
/// # Safety
/// See [`allocate_addressed`].
#[track_caller]
pub unsafe fn allocate_buffer_addressed(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    buffer: vk::Buffer,
    address: AddressMode,
    select: impl FnOnce(&vk::MemoryRequirements) -> Result<u32>,
) -> Result<MemoryAllocation> {
    unsafe {
        let requirements = buffer_requirements(device, buffer);
        let type_index = select(&requirements.requirements)?;
        let allocation = allocate_addressed(
            device,
            memory,
            &requirements,
            type_index,
            ResourceTiling::Linear,
            DedicatedTarget::Buffer(buffer),
            false,
            address,
        )?;
        device
            .bind_buffer_memory(buffer, allocation.memory(), allocation.offset())
            .context("bind sub-allocated buffer memory")?;
        Ok(allocation)
    }
}

/// Queries requirements, allocates from the type `select` picks and binds `image`.
///
/// # Safety
/// See [`allocate`].
#[track_caller]
pub unsafe fn allocate_image(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    image: vk::Image,
    tiling: ResourceTiling,
    select: impl FnOnce(&vk::MemoryRequirements) -> Result<u32>,
) -> Result<MemoryAllocation> {
    unsafe {
        let requirements = image_requirements(device, image);
        let type_index = select(&requirements.requirements)?;
        let allocation = allocate(
            device,
            memory,
            &requirements,
            type_index,
            tiling,
            DedicatedTarget::Image(image),
            false,
        )?;
        device
            .bind_image_memory(image, allocation.memory(), allocation.offset())
            .context("bind sub-allocated image memory")?;
        Ok(allocation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocates_aligned_ranges_and_coalesces_on_free() {
        let mut ranges = RangeAllocator::new(1024);
        let a = ranges.allocate(100, 64).unwrap();
        let b = ranges.allocate(100, 64).unwrap();
        let c = ranges.allocate(100, 256).unwrap();
        assert_eq!(a % 64, 0);
        assert_eq!(b % 64, 0);
        assert_eq!(c % 256, 0);
        for (x, y) in [(a, b), (a, c), (b, c)] {
            assert!(x + 100 <= y || y + 100 <= x, "overlap {x} {y}");
        }
        assert_eq!(ranges.live(), 3);
        assert_eq!(ranges.used(), 300);
        ranges.free(b, 100);
        ranges.free(a, 100);
        ranges.free(c, 100);
        assert!(ranges.is_empty());
        assert_eq!(ranges.free_ranges(), 1);
        assert_eq!(ranges.largest_free(), 1024);
    }

    #[test]
    fn exhausts_then_reuses() {
        let mut ranges = RangeAllocator::new(256);
        let offsets: Vec<u64> = (0..4).map(|_| ranges.allocate(64, 64).unwrap()).collect();
        assert_eq!(offsets, vec![0, 64, 128, 192]);
        assert_eq!(ranges.allocate(1, 1), None);
        ranges.free(64, 64);
        assert_eq!(ranges.allocate(64, 64), Some(64));
        assert_eq!(ranges.allocate(0, 1), None);
        assert_eq!(ranges.allocate(512, 1), None);
    }

    #[test]
    fn best_fit_keeps_large_ranges_whole() {
        let mut ranges = RangeAllocator::new(4096);
        let a = ranges.allocate(1024, 1).unwrap();
        let _b = ranges.allocate(64, 1).unwrap();
        let c = ranges.allocate(2048, 1).unwrap();
        let _d = ranges.allocate(64, 1).unwrap();
        ranges.free(a, 1024);
        ranges.free(c, 2048);
        // Holes: [0,1024), [1088,3136) and the tail [3200,4096). Best fit takes the tail (896),
        // never the 2048 hole.
        let small = ranges.allocate(512, 1).unwrap();
        assert!(!(c..c + 2048).contains(&small), "best fit split the 2048 hole at {small}");
        assert!(ranges.largest_free() >= 2048);
    }

    #[test]
    fn fragmentation_with_interleaved_frees_recovers_fully() {
        let mut ranges = RangeAllocator::new(64 * 128);
        let live: Vec<u64> = (0..128).map(|_| ranges.allocate(64, 64).unwrap()).collect();
        for offset in live.iter().step_by(2) {
            ranges.free(*offset, 64);
        }
        assert_eq!(ranges.free_ranges(), 64);
        assert_eq!(ranges.largest_free(), 64);
        assert_eq!(ranges.allocate(128, 64), None, "no two adjacent free ranges");
        for offset in live.iter().skip(1).step_by(2) {
            ranges.free(*offset, 64);
        }
        assert_eq!(ranges.free_ranges(), 1);
        assert_eq!(ranges.allocate(64 * 128, 64), Some(0));
    }

    #[test]
    fn alignment_padding_is_returned() {
        let mut ranges = RangeAllocator::new(1024);
        let a = ranges.allocate(10, 1).unwrap();
        let b = ranges.allocate(10, 256).unwrap();
        assert_eq!((a, b), (0, 256));
        ranges.free(a, 10);
        ranges.free(b, 10);
        assert_eq!(ranges.free_ranges(), 1);
        assert_eq!(ranges.used(), 0);
    }

    #[test]
    fn non_coherent_placement_rounds_to_atom() {
        assert_eq!(placement(64, 16, Some(256)), (256, 256));
        assert_eq!(placement(300, 512, Some(64)), (320, 512));
        assert_eq!(placement(64, 16, None), (64, 16));
        assert_eq!(placement(0, 0, None), (1, 1));
    }

    #[test]
    fn dedicated_threshold() {
        let block = block_size_for_heap(8 << 30);
        assert_eq!(block, DEFAULT_BLOCK_BYTES);
        assert!(!wants_dedicated(false, false, 64, block));
        assert!(!wants_dedicated(false, false, block / 2 - 1, block));
        assert!(wants_dedicated(false, false, block / 2, block));
        assert!(wants_dedicated(true, false, 64, block));
        assert!(wants_dedicated(false, true, 64, block));
    }

    #[test]
    fn small_heaps_get_smaller_blocks() {
        assert_eq!(block_size_for_heap(256 << 20), 16 << 20);
        assert_eq!(block_size_for_heap(300 << 20), 18 << 20);
        assert_eq!(block_size_for_heap(1 << 20), 1 << 20);
    }

    #[test]
    fn pool_adds_blocks_and_caches_two_empty() {
        let mut pool = Pool::default();
        assert_eq!(pool.try_allocate(64, 64), None);
        let mut placed = Vec::new();
        for id in 0..4 {
            pool.add_block(id, 128);
            placed.push(pool.try_allocate(128, 64).unwrap());
        }
        assert_eq!(pool.blocks(), 4);
        assert_eq!(pool.live(), 4);
        let released: Vec<Option<u64>> = placed
            .iter()
            .map(|&(block, offset)| pool.free(block, offset, 128, EMPTY_BLOCKS_KEPT))
            .collect();
        assert_eq!(released, vec![None, None, Some(2), Some(3)]);
        assert_eq!(pool.blocks(), 2);
        assert_eq!(pool.try_allocate(64, 64), Some((0, 0)));
        assert_eq!(pool.drain(), vec![0, 1]);
    }

    #[test]
    fn linear_and_optimal_resources_never_share_a_block() {
        // bufferImageGranularity is satisfied by pool separation: the two keys
        // select distinct pools and therefore distinct blocks.
        let mut pools: HashMap<PoolKey, Pool> = HashMap::new();
        let linear = PoolKey { type_index: 3, tiling: ResourceTiling::Linear, device_address: false };
        let optimal = PoolKey { type_index: 3, tiling: ResourceTiling::Optimal, device_address: false };
        assert_ne!(linear, optimal);
        pools.entry(linear).or_default().add_block(0, 1024);
        assert_eq!(pools.entry(optimal).or_default().try_allocate(64, 64), None);
        pools.get_mut(&optimal).unwrap().add_block(1, 1024);
        assert_eq!(pools.get_mut(&linear).unwrap().try_allocate(64, 64), Some((0, 0)));
        assert_eq!(pools.get_mut(&optimal).unwrap().try_allocate(64, 64), Some((1, 0)));
    }

    #[test]
    fn device_address_buffers_get_their_own_pool_family() {
        // A SHADER_DEVICE_ADDRESS buffer may only be bound to memory allocated with the
        // DEVICE_ADDRESS flag (VUID-vkBindBufferMemory-bufferDeviceAddress-03339): the address
        // bit is part of the pool key, so such a buffer never lands in an ordinary block.
        let mut pools: HashMap<PoolKey, Pool> = HashMap::new();
        let plain = PoolKey { type_index: 1, tiling: ResourceTiling::Linear, device_address: false };
        let addressed = PoolKey { device_address: true, ..plain };
        assert_ne!(plain, addressed);
        assert_eq!(AddressMode::default(), AddressMode::None);
        pools.entry(plain).or_default().add_block(0, 1024);
        assert_eq!(pools.entry(addressed).or_default().try_allocate(64, 64), None);
        pools.get_mut(&addressed).unwrap().add_block(1, 1024);
        assert_eq!(pools.get_mut(&addressed).unwrap().try_allocate(64, 64), Some((1, 0)));
        assert_eq!(pools.get_mut(&plain).unwrap().try_allocate(64, 64), Some((0, 0)));
    }

    #[test]
    fn churn_of_small_objects_stays_in_one_block() {
        // The in-world pattern: thousands of 64-128 byte objects created and
        // retired per frame reuse the same block without growth.
        let mut pool = Pool::default();
        pool.add_block(0, DEFAULT_BLOCK_BYTES);
        let mut live = std::collections::VecDeque::new();
        for frame in 0..200u64 {
            for i in 0..2000u64 {
                let size = 64 * (1 + (frame + i) % 2);
                let (block, offset) = pool.try_allocate(size, 64).expect("fits in one block");
                assert_eq!(block, 0);
                live.push_back((offset, size));
            }
            while live.len() > 4000 {
                let (offset, size) = live.pop_front().unwrap();
                assert_eq!(pool.free(0, offset, size, EMPTY_BLOCKS_KEPT), None);
            }
        }
        assert_eq!(pool.blocks(), 1);
        while let Some((offset, size)) = live.pop_front() {
            pool.free(0, offset, size, EMPTY_BLOCKS_KEPT);
        }
        assert_eq!(pool.live(), 0);
        assert_eq!(pool.used(), 0);
    }
}
