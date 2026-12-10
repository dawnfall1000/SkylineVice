//! The title's two legacy descriptor pools (r145), created by the native
//! device stage exactly as stock `InitializeAgcDeviceState` (08517CA0) does at
//! ELF `0851A3B4..0851A4DB`, which never runs here.
//!
//! They are plain CPU tables with an intrusive free list. Stock pops and frees
//! them in 26 functions (streamed textures 00C77xxx..00C94xxx, placement
//! 01356D80 / 002EF1A0, streamed buffers 00AC46D0, the view factories
//! 01BCADB0 / 014CA270 / 0135E150 / 01375960, transient drain 0852FE10, ...).
//! Without them every first pop sees "exhausted" (`head == count`) and the
//! title asserts (`int 0x41` at 00C82A04, boot r145b1). Per AGENTS.md "Let the
//! game's code run" the pools simply exist; native owners stay keyed by the
//! engine object; their own descriptor words are slots of the texture pool (r405).
//!
//! Stock layout per pool (`N` = capacity word, `S` = stride):
//! `base = alloc(N*(S+4), align)`, `memset(base, 0, N*S)`, head = 0, stride = S,
//! count = N, in use = 0, free list `u32 [base + N*S + 4*i] = i + 1` (an empty
//! pool therefore has `head == count`). The peak word is only raised by pops.
//! The buffer pool base is mirrored to `[0E7911A0]` (0851A4D4). r405: the texture pool is the
//! console T32 descriptor heap: `[0E7911F8] = base`, `[0E3840F8] = [0E7BBAF4]` (0851A4F1..0851A51D),
//! published right after both pools exist; native texture views take real slots of it
//! (`sv_prim::startup_descriptor_heap`).
//!
//! Memory: allocated through the title allocator `005D0100` (the same call
//! stock makes at 0851A3E1 / 0851A46F, on the same renderer worker, at the same
//! point of device initialisation), because the title's renderer shutdown
//! `08532030` (reached from 06F6807C -> 084E4DA0 -> tail jump 084E5998) frees
//! both bases through the title free `003A4CA0` at 08534192 / 085341AE before
//! zeroing the cells. Memory from any other allocator must never reach that
//! free. Not replicated: the default slot pops (0851A64B..) and the 0x800-byte
//! sampler table `[0E3BECD0]`; the native defaults own those and the cells stay
//! null as before.

use anyhow::{Result, ensure};

/// Largest capacity admitted (stock live values: 131072 / 196608).
pub(crate) const CAPACITY_LIMIT: u32 = 1 << 20;

/// One pool's cells (ELF VAs) and stock constants.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PoolSpec {
    pub name: &'static str,
    /// u32 capacity configuration word (`0E7BBAF4` / `0E7BBAF8`).
    pub capacity: usize,
    /// qword total bytes `N * (stride + 4)`.
    pub total: usize,
    /// qword slab base.
    pub base: usize,
    /// u32 free-list head.
    pub head: usize,
    /// u32 stride.
    pub stride_cell: usize,
    /// u32 count (== head when exhausted).
    pub count: usize,
    /// u32 slots in use.
    pub in_use: usize,
    pub stride: u32,
    pub align: usize,
    /// Optional qword mirror of the base (`0E7911A0` for the buffer pool).
    pub mirror: Option<usize>,
}

impl PoolSpec {
    /// Texture alias pool, ELF 0851A3B4..0851A447.
    pub(crate) fn texture() -> Self {
        use sv_core::sym;
        Self {
            name: "texture alias pool",
            capacity: sym!("TextureAliasPoolCapacityConfig"),
            total: sym!("TextureAliasSlabTotalBytes"),
            base: sym!("TextureAliasSlabBase"),
            head: sym!("g_texAliasPoolFreeListHead"),
            stride_cell: sym!("TextureAliasSlabStride"),
            count: sym!("PrimTexfamilyTexturePoolEnd"),
            in_use: sym!("TextureAliasPoolInUse"),
            stride: 0x20,
            align: 0x20,
            mirror: None,
        }
    }

    /// Buffer descriptor pool, ELF 0851A449..0851A4DB.
    pub(crate) fn buffer() -> Self {
        use sv_core::sym;
        Self {
            name: "buffer descriptor pool",
            capacity: sym!("LegacyBufferDescriptorPoolCapacityConfig"),
            total: sym!("AgcAggregateDescriptorTableTotalBytes"),
            base: sym!("AgcAggregateDescriptorTableBase"),
            head: sym!("g_LegacyBufferDescriptorPoolFreeIndex"),
            stride_cell: sym!("AgcAggregateDescriptorTableStride"),
            count: sym!("PrimTexfamilyBufferPoolEnd"),
            in_use: sym!("LegacyBufferDescriptorPoolInUse"),
            stride: 0x10,
            align: 0x10,
            mirror: Some(sym!("LegacyBufferDescriptorTableBaseMirror")),
        }
    }
}

/// Guest memory and the title allocator, addressed by ELF VA for cells and by
/// absolute address for the slab.
pub(crate) trait PoolGuest {
    fn cell_u32(&self, va: usize) -> u32;
    fn cell_u64(&self, va: usize) -> u64;
    fn set_u32(&mut self, va: usize, value: u32);
    fn set_u64(&mut self, va: usize, value: u64);
    /// `005D0100(size, align)`; 0 on failure.
    fn alloc(&mut self, size: usize, align: usize) -> usize;
    /// Zero `len` bytes at absolute `at`.
    fn zero(&mut self, at: usize, len: usize);
    /// Store u32 at absolute `at`.
    fn store_u32(&mut self, at: usize, value: u32);
    /// `[start, end)` of the title's AMPR streaming range (stock `[0E546058]`), if published.
    fn streaming_window(&self) -> Option<(usize, usize)>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuiltPool {
    pub base: usize,
    pub count: u32,
    pub bytes: usize,
}

/// Build one pool exactly as stock does. Refuses by name when the capacity is
/// 0 or above [`CAPACITY_LIMIT`], when the base cell is already populated, when
/// the title allocator fails or returns misaligned memory, or when the memory
/// lies inside the streaming window.
pub(crate) fn build_pool(guest: &mut impl PoolGuest, spec: &PoolSpec) -> Result<BuiltPool> {
    let name = spec.name;
    let count = guest.cell_u32(spec.capacity);
    ensure!(
        count != 0 && count <= CAPACITY_LIMIT,
        "{name}: capacity [{:08X}] = {count} (admitted 1..={CAPACITY_LIMIT})",
        spec.capacity
    );
    let existing = guest.cell_u64(spec.base);
    ensure!(existing == 0, "{name}: base [{:08X}] is already {existing:#x}", spec.base);
    let n = count as usize;
    let stride = spec.stride as usize;
    let bytes = n * (stride + 4);
    // 0851A3DA / 0851A468: total bytes stored before the allocation.
    guest.set_u64(spec.total, bytes as u64);
    let base = guest.alloc(bytes, spec.align);
    ensure!(base != 0, "{name}: title allocator 005D0100 returned null for {bytes:#x} bytes");
    ensure!(base % spec.align == 0, "{name}: title allocation {base:#x} is not {:#x}-aligned", spec.align);
    if let Some((start, end)) = guest.streaming_window() {
        ensure!(
            base + bytes <= start || base >= end,
            "{name}: slab {base:#x}+{bytes:#x} lies inside the streaming window {start:#x}..{end:#x}"
        );
    }
    guest.set_u64(spec.base, base as u64);
    guest.zero(base, n * stride);
    guest.set_u32(spec.head, 0);
    guest.set_u32(spec.stride_cell, spec.stride);
    guest.set_u32(spec.count, count);
    guest.set_u32(spec.in_use, 0);
    let list = base + n * stride;
    for i in 0..n {
        guest.store_u32(list + 4 * i, (i + 1) as u32);
    }
    if let Some(mirror) = spec.mirror {
        guest.set_u64(mirror, base as u64);
    }
    Ok(BuiltPool { base, count, bytes })
}

/// Live guest: `pe_base` is the title's PE base (cell = pe_base + 0x10000 + VA).
pub(crate) struct LiveGuest {
    pub pe_base: usize,
}

impl LiveGuest {
    fn at(&self, va: usize) -> usize {
        self.pe_base + 0x10000 + va
    }
}

impl PoolGuest for LiveGuest {
    fn cell_u32(&self, va: usize) -> u32 {
        // SAFETY: title data cells inside the mapped image.
        unsafe { (self.at(va) as *const u32).read_unaligned() }
    }
    fn cell_u64(&self, va: usize) -> u64 {
        // SAFETY: as above.
        unsafe { (self.at(va) as *const u64).read_unaligned() }
    }
    fn set_u32(&mut self, va: usize, value: u32) {
        // SAFETY: as above.
        unsafe { (self.at(va) as *mut u32).write_unaligned(value) }
    }
    fn set_u64(&mut self, va: usize, value: u64) {
        // SAFETY: as above.
        unsafe { (self.at(va) as *mut u64).write_unaligned(value) }
    }
    fn alloc(&mut self, size: usize, align: usize) -> usize {
        // SAFETY: the title allocator, called on the renderer worker exactly
        // where stock InitializeAgcDeviceState calls it (0851A3E1/0851A46F).
        unsafe {
            let alloc = std::mem::transmute::<usize, unsafe extern "sysv64" fn(usize, usize) -> usize>(
                self.at(sv_core::sym!("RetailTitleAlignedAlloc")),
            );
            alloc(size, align)
        }
    }
    fn zero(&mut self, at: usize, len: usize) {
        // SAFETY: inside the allocation just returned.
        unsafe { std::ptr::write_bytes(at as *mut u8, 0, len) }
    }
    fn store_u32(&mut self, at: usize, value: u32) {
        // SAFETY: inside the allocation just returned.
        unsafe { (at as *mut u32).write_unaligned(value) }
    }
    fn streaming_window(&self) -> Option<(usize, usize)> {
        let start = self.cell_u64(sv_core::sym!("RendererAmprOwnerRangeBase")) as usize;
        (start != 0).then(|| (start, start + STREAMING_WINDOW_BYTES))
    }
}

/// Size of the title's AMPR streaming range `[base, base + 0x617000000)`; the
/// base is the stock `[0E546058]` (r152: the native AMPR provider's window).
pub(crate) const STREAMING_WINDOW_BYTES: usize = 0x6_1700_0000;

/// Console T32 descriptor heap cells (r405): the texture alias pool IS the heap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HeapSpec {
    /// qword `ConsoleDescriptorHeapBase_T32` (`0E7911F8`).
    pub base: usize,
    /// u32 `ConsoleDescriptorHeapCount_T32` (`0E3840F8`).
    pub count: usize,
}

impl HeapSpec {
    pub(crate) fn t32() -> Self {
        use sv_core::sym;
        Self { base: sym!("ConsoleDescriptorHeapBase_T32"), count: sym!("ConsoleDescriptorHeapCount_T32") }
    }
}

/// Stock 0851A4F1..0851A51D: `[0E7911F8] = [0E3BEC30]` (qword) and `[0E3840F8] = [0E7BBAF4]`
/// (dword), right after both pools exist. Refused by name when a cell is already populated.
pub(crate) fn publish_t32_heap(guest: &mut impl PoolGuest, texture: &PoolSpec, heap: &HeapSpec) -> Result<(usize, u32)> {
    let base = guest.cell_u64(texture.base);
    let count = guest.cell_u32(texture.capacity);
    ensure!(base != 0, "console T32 heap: texture alias pool [{:08X}] does not exist", texture.base);
    let (old_base, old_count) = (guest.cell_u64(heap.base), guest.cell_u32(heap.count));
    ensure!(
        old_base == 0 && old_count == 0,
        "console T32 heap: [{:08X}] = {old_base:#x} / [{:08X}] = {old_count} already published",
        heap.base, heap.count
    );
    guest.set_u64(heap.base, base);
    guest.set_u32(heap.count, count);
    Ok((base as usize, count))
}

/// Create both pools (texture first, as stock), publish the T32 heap cells, and log one line.
pub(crate) fn create_legacy_descriptor_pools(guest: &mut impl PoolGuest) -> Result<(BuiltPool, BuiltPool)> {
    let texture_spec = PoolSpec::texture();
    let texture = build_pool(guest, &texture_spec)?;
    let buffer = build_pool(guest, &PoolSpec::buffer())?;
    let (heap_base, heap_count) = publish_t32_heap(guest, &texture_spec, &HeapSpec::t32())?;
    sv_core::startup_guard_log::log_now(&format!(
        "SkylineVice legacy descriptor pools created (stock 0851A3B4..0851A51D, title allocator 005D0100): texture alias base {:#x} count {} ({:#x} bytes, published as console T32 heap 0E7911F8 = {heap_base:#x} / 0E3840F8 = {heap_count}), buffer descriptor base {:#x} count {} ({:#x} bytes, mirrored to 0E7911A0)",
        texture.base, texture.count, texture.bytes, buffer.base, buffer.count, buffer.bytes
    ));
    Ok((texture, buffer))
}

/// Run the title's own packet-size cache `CacheDcbEventPacketSizes` (ELF 03E47C10, r261) once.
/// Stock calls it from `InitializeAgcDeviceState` (08517CA0), which never runs here; it takes no
/// arguments, touches no console context and only calls ten `sceAgc*GetSize` imports, so the stock
/// code simply runs. It is the only writer of the nine packet-size words that 58 title functions
/// read for command-space reservation. No guard on the values.
///
/// # Safety
/// `pe_base` must be the attached title image base with Kyty's AGC imports bound, called on the
/// renderer worker before any title frame code runs.
pub(crate) unsafe fn cache_dcb_event_packet_sizes(pe_base: usize) {
    let at = |va: usize| pe_base + 0x10000 + va;
    // SAFETY: stock function, SysV ABI, no arguments (prologue verified by the symbol row).
    unsafe {
        let run = std::mem::transmute::<usize, unsafe extern "sysv64" fn()>(at(sv_core::sym!("CacheDcbEventPacketSizes")));
        run();
    }
    // SAFETY: title data cells inside the mapped image.
    let u16_at = |va: usize| unsafe { (at(va) as *const u16).read_unaligned() };
    sv_core::startup_guard_log::log_now(&format!(
        "SkylineVice AGC packet sizes cached by title CacheDcbEventPacketSizes (03E47C10): EventWrite7={} EventWrite15={} EventWrite16={} StallParser={} AcquireMem={} CondExec={} Jump={} QueueEndOfPipeAction={} Rewind={}",
        u16_at(sv_core::sym!("DcbEventWriteSizeType7")), u16_at(sv_core::sym!("DcbEventWriteSizeType15")),
        u16_at(sv_core::sym!("DcbEventWriteSizeType16")), u16_at(sv_core::sym!("DcbStallCommandBufferParserSize")),
        u16_at(sv_core::sym!("DcbAcquireMemPacketSize")), u16_at(sv_core::sym!("DcbCondExecPacketSize")),
        u16_at(sv_core::sym!("DcbJumpPacketSize")), u16_at(sv_core::sym!("DcbQueueEndOfPipeActionSize")),
        u16_at(sv_core::sym!("DcbRewindPacketSize"))
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Fake image: cells by VA, slab memory in a Vec at a fake address.
    struct Fake {
        cells: HashMap<usize, u64>,
        heap: Vec<u8>,
        heap_at: usize,
        next: usize,
        fail: bool,
        window: Option<(usize, usize)>,
    }

    impl Fake {
        fn new() -> Self {
            Self { cells: HashMap::new(), heap: vec![0xcd; 0x80_0000], heap_at: 0x7000_0000, next: 0, fail: false, window: None }
        }
        fn u32_at(&self, at: usize) -> u32 {
            let o = at - self.heap_at;
            u32::from_le_bytes(self.heap[o..o + 4].try_into().unwrap())
        }
    }

    impl PoolGuest for Fake {
        fn cell_u32(&self, va: usize) -> u32 {
            *self.cells.get(&va).unwrap_or(&0) as u32
        }
        fn cell_u64(&self, va: usize) -> u64 {
            *self.cells.get(&va).unwrap_or(&0)
        }
        fn set_u32(&mut self, va: usize, value: u32) {
            self.cells.insert(va, u64::from(value));
        }
        fn set_u64(&mut self, va: usize, value: u64) {
            self.cells.insert(va, value);
        }
        fn alloc(&mut self, size: usize, align: usize) -> usize {
            if self.fail {
                return 0;
            }
            let at = (self.heap_at + self.next).next_multiple_of(align);
            self.next = at + size - self.heap_at;
            assert!(self.next <= self.heap.len());
            at
        }
        fn zero(&mut self, at: usize, len: usize) {
            let o = at - self.heap_at;
            self.heap[o..o + len].fill(0);
        }
        fn store_u32(&mut self, at: usize, value: u32) {
            let o = at - self.heap_at;
            self.heap[o..o + 4].copy_from_slice(&value.to_le_bytes());
        }
        fn streaming_window(&self) -> Option<(usize, usize)> {
            self.window
        }
    }

    /// Independent ELF literals (0851A3B4..0851A4DB).
    fn texture() -> PoolSpec {
        PoolSpec {
            name: "texture alias pool",
            capacity: 0x0E7B_BAF4,
            total: 0x0E3B_EC38,
            base: 0x0E3B_EC30,
            head: 0x0E3B_EC50,
            stride_cell: 0x0E3B_EC40,
            count: 0x0E3B_EC44,
            in_use: 0x0E3B_EC48,
            stride: 0x20,
            align: 0x20,
            mirror: None,
        }
    }

    fn buffer() -> PoolSpec {
        PoolSpec {
            name: "buffer descriptor pool",
            capacity: 0x0E7B_BAF8,
            total: 0x0E3B_EC88,
            base: 0x0E3B_EC80,
            head: 0x0E3B_ECA0,
            stride_cell: 0x0E3B_EC90,
            count: 0x0E3B_EC94,
            in_use: 0x0E3B_EC98,
            stride: 0x10,
            align: 0x10,
            mirror: Some(0x0E79_11A0),
        }
    }

    /// Stock pop (00C82613..00C82676): exhausted when head == count; slot
    /// address = base + stride * head; head = list[head]; in use += 1.
    fn pop(g: &mut Fake, s: &PoolSpec) -> Option<(u32, usize)> {
        let head = g.cell_u32(s.head);
        if head == g.cell_u32(s.count) {
            return None;
        }
        let base = g.cell_u64(s.base) as usize;
        let stride = g.cell_u32(s.stride_cell) as usize;
        let list = base + stride * g.cell_u32(s.count) as usize;
        let next = g.u32_at(list + 4 * head as usize);
        g.set_u32(s.head, next);
        g.set_u32(s.in_use, g.cell_u32(s.in_use) + 1);
        Some((head, base + stride * head as usize))
    }

    /// Stock free: list[slot] = head; head = slot; in use -= 1.
    fn free(g: &mut Fake, s: &PoolSpec, slot: u32) {
        let base = g.cell_u64(s.base) as usize;
        let stride = g.cell_u32(s.stride_cell) as usize;
        let list = base + stride * g.cell_u32(s.count) as usize;
        let head = g.cell_u32(s.head);
        g.store_u32(list + 4 * slot as usize, head);
        g.set_u32(s.head, slot);
        g.set_u32(s.in_use, g.cell_u32(s.in_use) - 1);
    }

    #[test]
    fn pools_match_the_stock_layout_and_pop_like_stock() {
        let mut g = Fake::new();
        g.set_u32(0x0E7B_BAF4, 1000);
        g.set_u32(0x0E7B_BAF8, 1500);
        for (spec, n, stride) in [(texture(), 1000usize, 32usize), (buffer(), 1500, 16)] {
            let built = build_pool(&mut g, &spec).unwrap();
            assert_eq!(built.count as usize, n);
            assert_eq!(built.bytes, n * (stride + 4));
            assert_eq!(g.cell_u64(spec.total) as usize, n * (stride + 4));
            assert_eq!(g.cell_u64(spec.base) as usize, built.base);
            assert_eq!(built.base % spec.align, 0);
            assert_eq!(g.cell_u32(spec.head), 0);
            assert_eq!(g.cell_u32(spec.stride_cell) as usize, stride);
            assert_eq!(g.cell_u32(spec.count) as usize, n);
            assert_eq!(g.cell_u32(spec.in_use), 0);
            let o = built.base - g.heap_at;
            assert!(g.heap[o..o + n * stride].iter().all(|&b| b == 0), "slots zeroed");
            let list = built.base + n * stride;
            for i in 0..n {
                assert_eq!(g.u32_at(list + 4 * i), i as u32 + 1);
            }
            if let Some(mirror) = spec.mirror {
                assert_eq!(g.cell_u64(mirror) as usize, built.base);
            }
            for want in 0..3u32 {
                let (slot, at) = pop(&mut g, &spec).unwrap();
                assert_eq!(slot, want);
                assert_eq!(at, built.base + stride * want as usize);
            }
            assert_eq!(g.cell_u32(spec.in_use), 3);
            free(&mut g, &spec, 1);
            assert_eq!(pop(&mut g, &spec).unwrap().0, 1, "a freed slot is popped next");
            assert_eq!(pop(&mut g, &spec).unwrap().0, 3);
        }
    }

    #[test]
    fn last_pop_exhausts_like_stock() {
        let mut g = Fake::new();
        g.set_u32(0x0E7B_BAF4, 2);
        build_pool(&mut g, &texture()).unwrap();
        assert_eq!(pop(&mut g, &texture()).unwrap().0, 0);
        assert_eq!(pop(&mut g, &texture()).unwrap().0, 1);
        assert!(pop(&mut g, &texture()).is_none(), "head == count: stock int 41");
    }

    #[test]
    fn zero_or_oversized_capacity_is_refused_by_name() {
        for n in [0u32, CAPACITY_LIMIT + 1] {
            let mut g = Fake::new();
            g.set_u32(0x0E7B_BAF8, n);
            let e = format!("{:#}", build_pool(&mut g, &buffer()).unwrap_err());
            assert!(e.contains("buffer descriptor pool") && e.contains("0E7BBAF8"), "{e}");
            assert_eq!(g.cell_u64(0x0E3B_EC80), 0, "nothing published");
        }
        let mut g = Fake::new();
        g.set_u32(0x0E7B_BAF4, CAPACITY_LIMIT);
        g.heap = vec![0; CAPACITY_LIMIT as usize * 36 + 0x40];
        build_pool(&mut g, &texture()).unwrap();
    }

    #[test]
    fn allocator_failure_window_and_repeat_are_refused() {
        let mut g = Fake::new();
        g.set_u32(0x0E7B_BAF4, 8);
        g.fail = true;
        assert!(format!("{:#}", build_pool(&mut g, &texture()).unwrap_err()).contains("005D0100"));
        assert_eq!(g.cell_u64(0x0E3B_EC30), 0);
        g.fail = false;
        g.window = Some((g.heap_at, g.heap_at + 0x1000));
        assert!(format!("{:#}", build_pool(&mut g, &texture()).unwrap_err()).contains("streaming window"));
        g.window = None;
        build_pool(&mut g, &texture()).unwrap();
        assert!(format!("{:#}", build_pool(&mut g, &texture()).unwrap_err()).contains("already"));
    }

    #[test]
    fn t32_heap_is_published_like_stock_after_both_pools() {
        let mut g = Fake::new();
        g.set_u32(0x0E7B_BAF4, 1000);
        g.set_u32(0x0E7B_BAF8, 1500);
        let heap = HeapSpec { base: 0x0E79_11F8, count: 0x0E38_40F8 };
        assert!(publish_t32_heap(&mut g, &texture(), &heap).is_err(), "no pool yet");
        let built = build_pool(&mut g, &texture()).unwrap();
        build_pool(&mut g, &buffer()).unwrap();
        // 0851A4F1 mov rcx,[0E3BEC30]; 0851A4F8 mov edx,[0E7BBAF4]; 0851A516 / 0851A51D stores.
        assert_eq!(publish_t32_heap(&mut g, &texture(), &heap).unwrap(), (built.base, 1000));
        assert_eq!(g.cell_u64(0x0E79_11F8) as usize, built.base);
        assert_eq!(g.cell_u32(0x0E38_40F8), 1000);
        assert_eq!(g.cell_u64(0x0E79_11A0), g.cell_u64(0x0E3B_EC80), "buffer mirror unchanged");
        let e = format!("{:#}", publish_t32_heap(&mut g, &texture(), &heap).unwrap_err());
        assert!(e.contains("already published"), "{e}");
        let t = HeapSpec::t32();
        assert_eq!((t.base, t.count), (0x0E79_11F8, 0x0E38_40F8));
    }

    #[test]
    fn symbol_specs_name_the_stock_cells() {
        let (t, b) = (PoolSpec::texture(), PoolSpec::buffer());
        let (lt, lb) = (texture(), buffer());
        for (x, y) in [(t, lt), (b, lb)] {
            assert_eq!(
                (x.capacity, x.total, x.base, x.head, x.stride_cell, x.count, x.in_use, x.stride, x.align, x.mirror),
                (y.capacity, y.total, y.base, y.head, y.stride_cell, y.count, y.in_use, y.stride, y.align, y.mirror)
            );
        }
        assert_eq!(sv_core::sym!("RetailTitleAlignedAlloc"), 0x005D_0100);
        assert_eq!(sv_core::sym!("RendererAmprOwnerRangeBase"), 0x0E54_6058);
    }
}
