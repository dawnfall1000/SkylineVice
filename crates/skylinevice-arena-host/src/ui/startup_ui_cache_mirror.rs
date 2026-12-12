//! Native owner of the retail UI mesh-cache pages (ELF VAs; PE RVA = VA + 0x10000).
//!
//! Primitive: the retail Scaleform mesh cache (`02978xxx` allocator, filled by
//! `02FE2440` on the miss at `0051563F`) places every cache entry inside a
//! page. The draw at `01A211CF..01A2122F` binds the page's V#/index *record*
//! (`[[entry+60]+60]` vertex, `[[entry+68]+60]` index, base address at
//! `record+18`) plus the entry's byte offsets (`entry+70` through `ctx+123C8`,
//! `entry+80>>1` as first index). The lowered indexed reader
//! (`startup_reader_draws`, `startup_ui_menu_graphics::stream_zero`) resolves
//! those records through `startup_reader_chokes`; with no native owner the
//! index record classifies as a stock console index object and the draw stops.
//!
//! This owner keeps the title's CPU cache stock (conversion, placement,
//! accounting, eviction all run unchanged) and mirrors the finished entry
//! ranges into one persistently mapped Vulkan buffer per page record:
//!
//! * `publish_after_miss` (tap op 7 at `02FE2B29`, with the stock success
//!   result in AL and batch from `[RBP-0x170]`) copies the converted vertex
//!   bytes and the already-rebased UINT16 indices from the CPU page into the
//!   mirror at the same page offsets, so stream offset and first index keep
//!   their engine meaning. Nothing is converted here, so the stock conversion
//!   (`02FE28F3`), the rebasing (`02FE2956`) and the generator branch
//!   (`02FE2496`) are all covered by one site.
//! * `reader_resolver` serves the page record as `NativeBinding::Buffer` to
//!   every reader that classifies it. Unregistered records are not claimed.
//! * `withdraw_on_retire` (tap op 8 at `02979DE0`, RDI = entry) drops the
//!   entry's ranges when the title retires the cache entry.
//!
//! Lifetime: the buffer is shared by `Arc`; each resolution hands the reader a
//! clone as its lease, which a recording retains until its fence. The generic
//! reader leases the whole page, so any write to a leased page needs a fresh
//! buffer, including reuse of a range that the CPU cache has retired.
//!
//! Lock order: renderer pool (`with_startup_device`) first, then `PAGES`. The
//! resolver takes only `PAGES`. No engine call is made with either held.
//!
//! Unproven (see target/handoff-r23-p5.md): the page teardown path. Every
//! resolution re-checks `record+18` against the registered base, so a recycled
//! record address with another base is refused rather than aliased.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use ash::vk;

use crate::{
    startup_reader_chokes::{self as chokes, Lease, NativeBinding},
    vk_buffers::OwnedBuffer,
};

const ENTRY_INDEX_COUNT: usize = 0x5C;
const ENTRY_VERTEX_PAGE: usize = 0x60;
const ENTRY_INDEX_PAGE: usize = 0x68;
const ENTRY_VERTEX_OFFSET: usize = 0x70;
const ENTRY_VERTEX_BYTES: usize = 0x78;
const ENTRY_INDEX_OFFSET: usize = 0x80;
const ENTRY_INDEX_BYTES: usize = 0x88;
const PAGE_RECORD: usize = 0x60;
const RECORD_BASE: usize = 0x18;
const RECORD_ELEMENT: usize = 0x0C;
const BATCH_ENTRY: usize = 0x20;
const F_RAX: usize = 8;
/// The allocator's byte offsets are `(handle << 4) & 0x0FFF_FFF0`.
const MAX_PAGE_BYTES: u64 = 0x1000_0000;
const MIN_CAPACITY: u64 = 1 << 20;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

struct Mirror {
    // Keeps the buffer and its mapping alive; only `ptr` writes under PAGES.
    _buffer: OwnedBuffer,
    handle: vk::Buffer,
    ptr: *mut u8,
    capacity: u64,
}
// SAFETY: the mapping is written only while PAGES is held and only in ranges no
// outstanding lease can read (copy-on-write otherwise); handles are plain ids.
unsafe impl Send for Mirror {}
unsafe impl Sync for Mirror {}

impl Mirror {
    unsafe fn allocate(
        device: &ash::Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        capacity: u64,
    ) -> Result<Arc<Self>> {
        let usage = vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER;
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                capacity,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?
        };
        let ptr = unsafe { buffer.map_coherent()? };
        let handle = buffer.handle();
        Ok(Arc::new(Self {
            _buffer: buffer,
            handle,
            ptr,
            capacity,
        }))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Range {
    offset: u64,
    len: u64,
}
impl Range {
    fn overlaps(self, other: Range) -> bool {
        self.offset < other.offset + other.len && other.offset < self.offset + self.len
    }
}

struct Page {
    /// CPU base of the page (`record+18`), the identity check on resolution.
    base: usize,
    mirror: Arc<Mirror>,
    ranges: Vec<Range>,
}

static PAGES: Mutex<Option<HashMap<(usize, usize), Page>>> = Mutex::new(None);

unsafe fn cpu(base: usize, range: Range) -> &'static [u8] {
    unsafe { std::slice::from_raw_parts((base + range.offset as usize) as *const u8, range.len as usize) }
}

unsafe fn fill(mirror: &Mirror, base: usize, range: Range) {
    unsafe {
        std::ptr::copy_nonoverlapping(
            (base + range.offset as usize) as *const u8,
            mirror.ptr.add(range.offset as usize),
            range.len as usize,
        )
    }
}

fn capacity_for(end: u64) -> u64 {
    end.max(MIN_CAPACITY).next_power_of_two().min(MAX_PAGE_BYTES)
}

/// Make `range` of the page at `record` current in the mirror.
unsafe fn sync_range(
    device: &ash::Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    pages: &mut HashMap<(usize, usize), Page>,
    key: (usize, usize),
    base: usize,
    range: Range,
) -> Result<()> {
    ensure!(range.len != 0, "empty UI cache range");
    let end = range
        .offset
        .checked_add(range.len)
        .filter(|end| *end <= MAX_PAGE_BYTES)
        .context("UI cache range leaves the allocator page")?;
    if pages.get(&key).is_some_and(|page| page.base != base) {
        pages.remove(&key); // recycled record address: never alias the old page
    }
    if !pages.contains_key(&key) {
        let mirror = unsafe { Mirror::allocate(device, memory, capacity_for(end))? };
        pages.insert(key, Page { base, mirror, ranges: Vec::new() });
    }
    let page = pages.get_mut(&key).context("UI cache page vanished")?;
    let identical = page.ranges.contains(&range)
        && unsafe { std::slice::from_raw_parts(page.mirror.ptr.add(range.offset as usize), range.len as usize) == cpu(base, range) };
    if identical {
        return Ok(());
    }
    let leased = Arc::strong_count(&page.mirror) > 1;
    let grow = end > page.mirror.capacity;
    if grow || leased {
        // A retired range can be reused before the frame that read it has
        // completed. Never write into a buffer still held by a reader.
        let capacity = if grow { capacity_for(end) } else { page.mirror.capacity };
        let fresh = unsafe { Mirror::allocate(device, memory, capacity)? };
        page.ranges.retain(|r| !r.overlaps(range));
        for kept in &page.ranges {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    page.mirror.ptr.add(kept.offset as usize),
                    fresh.ptr.add(kept.offset as usize),
                    kept.len as usize,
                );
            }
        }
        page.mirror = fresh;
    } else {
        page.ranges.retain(|r| !r.overlaps(range));
    }
    unsafe { fill(&page.mirror, base, range) };
    page.ranges.push(range);
    Ok(())
}

struct Entry {
    vertex_record: usize,
    vertex_base: usize,
    vertex: Range,
    index_record: usize,
    index_base: usize,
    index: Range,
}

unsafe fn read_entry(entry: usize) -> Result<Entry> {
    unsafe {
        let ptr = |at: usize| -> Result<usize> {
            let value: usize = rd(at);
            ensure!(value != 0 && value % 8 == 0, "UI cache entry word {at:#x} is not a pointer");
            Ok(value)
        };
        let vertex_record = ptr(ptr(entry + ENTRY_VERTEX_PAGE)? + PAGE_RECORD)?;
        let index_record = ptr(ptr(entry + ENTRY_INDEX_PAGE)? + PAGE_RECORD)?;
        let vertex = Range {
            offset: rd(entry + ENTRY_VERTEX_OFFSET),
            len: rd(entry + ENTRY_VERTEX_BYTES),
        };
        let index = Range {
            offset: rd(entry + ENTRY_INDEX_OFFSET),
            len: rd(entry + ENTRY_INDEX_BYTES),
        };
        let count: u32 = rd(entry + ENTRY_INDEX_COUNT);
        ensure!(
            count != 0 && index.len == u64::from(count) * 2 && index.offset % 2 == 0,
            "UI cache entry index range is not {count} UINT16 words"
        );
        ensure!(
            rd::<u16>(index_record + RECORD_ELEMENT) & 0x0FFF == 2,
            "UI cache index record is not UINT16"
        );
        let vertex_base: usize = rd(vertex_record + RECORD_BASE);
        let index_base: usize = rd(index_record + RECORD_BASE);
        ensure!(vertex_base != 0 && index_base != 0, "UI cache page record has no CPU base");
        Ok(Entry {
            vertex_record,
            vertex_base,
            vertex,
            index_record,
            index_base,
            index,
        })
    }
}

/// Tap op 7 at `02FE2B29`. `batch` is the packer's saved RDX at
/// `[RBP-0x170]`; `regs[8]` is the stock result register (AL).
pub(crate) unsafe fn publish_after_miss(image: usize, regs: *const usize, batch: usize) -> Result<()> {
    unsafe {
        if *regs.add(F_RAX) as u8 == 0 || batch == 0 {
            return Ok(()); // stock failure path
        }
        let entry: usize = rd(batch + BATCH_ENTRY);
        if entry == 0 {
            return Ok(());
        }
        let e = read_entry(entry)?;
        chokes::register_resolver(reader_resolver)?;
        crate::vk_device::with_startup_device(|instance, physical, device| {
            let memory = instance.get_physical_device_memory_properties(physical);
            let mut pages = PAGES.lock().ok().context("UI cache mirror poisoned")?;
            let pages = pages.get_or_insert_with(Default::default);
            sync_range(device, &memory, pages, (image, e.vertex_record), e.vertex_base, e.vertex)?;
            sync_range(device, &memory, pages, (image, e.index_record), e.index_base, e.index)
        })
    }
}

/// Tap op 8 at `02979DE0` (RDI = entry about to be retired).
pub(crate) unsafe fn withdraw_on_retire(image: usize, entry: usize) -> Result<()> {
    unsafe {
        if entry == 0 {
            return Ok(());
        }
        let Ok(e) = read_entry(entry) else {
            return Ok(()); // never published, or already torn down
        };
        let mut pages = PAGES.lock().ok().context("UI cache mirror poisoned")?;
        let Some(pages) = pages.as_mut() else { return Ok(()) };
        for (record, base, range) in [
            (e.vertex_record, e.vertex_base, e.vertex),
            (e.index_record, e.index_base, e.index),
        ] {
            let key = (image, record);
            if let Some(page) = pages.get_mut(&key).filter(|page| page.base == base) {
                page.ranges.retain(|r| *r != range);
                if page.ranges.is_empty() {
                    // Detach the identity immediately; outstanding recordings
                    // own their Arc independently of the guest cache.
                    pages.remove(&key);
                }
            }
        }
        Ok(())
    }
}

/// r78: the native Scaleform draw (`startup_sf_hal_draw`, null console
/// context at `01A211E2`/`01A21269`). Makes both ranges of the drawn cache
/// entry current at the draw point and returns the page buffers with their
/// leases. A range written after its op-7 publication (the alternate prepare
/// `005163F0` and the stock conversion share `02FE2440`) is copied again here;
/// a page still leased by an in-flight recording gets a fresh buffer instead
/// (`sync_range`), so the GPU never reads a range the CPU cache has reused.
pub(crate) unsafe fn draw_entry(image: usize, entry: usize) -> Result<(Lease, vk::Buffer, Lease, vk::Buffer)> {
    unsafe {
        let e = read_entry(entry)?;
        chokes::register_resolver(reader_resolver)?;
        crate::vk_device::with_startup_device(|instance, physical, device| {
            let memory = instance.get_physical_device_memory_properties(physical);
            let mut pages = PAGES.lock().ok().context("UI cache mirror poisoned")?;
            let pages = pages.get_or_insert_with(Default::default);
            sync_range(device, &memory, pages, (image, e.vertex_record), e.vertex_base, e.vertex)?;
            sync_range(device, &memory, pages, (image, e.index_record), e.index_base, e.index)?;
            let vertex = pages.get(&(image, e.vertex_record)).context("UI vertex page vanished")?;
            let index = pages.get(&(image, e.index_record)).context("UI index page vanished")?;
            let (vl, vb): (Lease, _) = (vertex.mirror.clone(), vertex.mirror.handle);
            let (il, ib): (Lease, _) = (index.mirror.clone(), index.mirror.handle);
            Ok((vl, vb, il, ib))
        })
    }
}

/// Reader-choke resolver (registered by the first publication).
pub(crate) fn reader_resolver(image: usize, record: usize) -> Option<NativeBinding> {
    let pages = PAGES.lock().ok()?;
    let page = pages.as_ref()?.get(&(image, record))?;
    if unsafe { rd::<usize>(record + RECORD_BASE) } != page.base {
        return None;
    }
    let lease: Lease = page.mirror.clone();
    Some(NativeBinding::Buffer {
        owner: "ui_cache_mirror",
        buffer: page.mirror.handle,
        offset: 0,
        range: page.mirror.capacity,
        element_stride: None,
        shader_offset: 0,
        format: None,
        lease,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_is_a_clamped_power_of_two() {
        assert_eq!(capacity_for(1), MIN_CAPACITY);
        assert_eq!(capacity_for(MIN_CAPACITY + 1), 2 * MIN_CAPACITY);
        assert_eq!(capacity_for(u64::MAX >> 8), MAX_PAGE_BYTES);
    }

    #[test]
    fn ranges_overlap_only_when_they_share_bytes() {
        let a = Range { offset: 16, len: 16 };
        assert!(a.overlaps(Range { offset: 31, len: 4 }));
        assert!(!a.overlaps(Range { offset: 32, len: 4 }));
        assert!(!a.overlaps(Range { offset: 0, len: 16 }));
    }

    #[test]
    fn entry_with_a_foreign_index_width_is_refused() {
        // entry: count 3 but index bytes 8 -> refused before any page is touched
        let mut entry = [0usize; 0x20];
        let record = [0usize; 8];
        let page = {
            let mut p = [0usize; 16];
            p[PAGE_RECORD / 8] = record.as_ptr() as usize;
            p
        };
        entry[ENTRY_VERTEX_PAGE / 8] = page.as_ptr() as usize;
        entry[ENTRY_INDEX_PAGE / 8] = page.as_ptr() as usize;
        entry[ENTRY_INDEX_BYTES / 8] = 8;
        entry[ENTRY_INDEX_COUNT / 8] = 3;
        assert!(unsafe { read_entry(entry.as_ptr() as usize) }.is_err());
    }
}
