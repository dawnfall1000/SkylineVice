//! r405: the title's texture alias pool as the console T32 descriptor heap.
//!
//! Stock `InitializeAgcDeviceState` (08517CA0) creates the texture alias pool (base
//! `[0E3BEC30]`, stride 0x20, count `[0E3BEC44]`, free list `u32 [base + count*stride + 4*i]`)
//! and publishes it as the console descriptor heap: `[0E7911F8] = [0E3BEC30]` (0851A4F1 /
//! 0851A516) and `[0E3840F8] = [0E7BBAF4]` (0851A4F8 / 0851A51D). Every stock view factory pops a
//! 32-byte slot and stores its address at `view+0x18`; every stock heap-index reader computes
//! `(view+0x18 - [0E7911F8]) >> 5` (`014C42AE`, `0148E620`, `00DC746B`, `0148C140`, ...), and the
//! shaders index runtime T# tables with that dense index.
//!
//! Native views therefore take a real slot of the same pool with the stock pop and give it back
//! with the stock push (mirrored here instruction for instruction, under the title's own pool lock
//! `0E3BEC60`), and write a 32-byte token header into the slot instead of a console T#. Nothing in
//! Rust memory is ever published to the title.
//!
//! Stock pop, `CreateRetailNormalizedTextureView` 01BCAE33..01BCAEA9:
//! `head == count` -> `int 41` (exhausted); lock; `slot = base + head*stride`;
//! `head = list[head]`; `in_use += 1`; `if in_use > peak { peak = in_use }`; unlock.
//! Stock push, `ReleaseRetailInlineImageDescriptor` 01BCBACA..01BCBB66:
//! slot outside `[base, base + stride*count)` -> buffer pool or `int 41`; lock;
//! `i = (slot - base) / stride`; `memset(slot, 0, stride)`; `list[i] = head`; `head = i`;
//! `in_use -= 1`; unlock.

use anyhow::{Result, bail, ensure};

/// Token header written into a native slot (the 32 bytes stock fills with a T#).
pub const TOKEN_MAGIC: u32 = 0x3146_5854; // "TXF1"
pub const SLOT_BYTES: usize = 0x20;
/// Stock heap-index shift (`shr rdx, 5` at 014C42B5).
pub const HEAP_SHIFT: u32 = 5;

/// Header layout inside the slot: magic u32 +0, role u32 +4, registry id u64 +8,
/// generation u64 +16, view record u64 +24.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenHeader {
    pub magic: u32,
    pub role: u32,
    pub id: u64,
    pub generation: u64,
    pub record: u64,
}

impl TokenHeader {
    pub fn to_bytes(&self) -> [u8; SLOT_BYTES] {
        let mut b = [0u8; SLOT_BYTES];
        b[0..4].copy_from_slice(&self.magic.to_le_bytes());
        b[4..8].copy_from_slice(&self.role.to_le_bytes());
        b[8..16].copy_from_slice(&self.id.to_le_bytes());
        b[16..24].copy_from_slice(&self.generation.to_le_bytes());
        b[24..32].copy_from_slice(&self.record.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8; SLOT_BYTES]) -> Self {
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let u64_at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        Self { magic: u32_at(0), role: u32_at(4), id: u64_at(8), generation: u64_at(16), record: u64_at(24) }
    }
}

/// The stock heap index of a slot address (`(addr - [0E7911F8]) >> 5`, truncated to u32 like the
/// stock `mov [rbx+0Ch], edx`).
pub fn heap_index(slot: usize, heap_base: usize) -> u32 {
    (slot.wrapping_sub(heap_base) >> HEAP_SHIFT) as u32
}

/// Inverse of [`heap_index`] inside a heap of `count` slots: `None` outside the heap.
pub fn slot_of_index(index: u32, heap_base: usize, count: u32) -> Option<usize> {
    (heap_base != 0 && index < count).then(|| heap_base + ((index as usize) << HEAP_SHIFT))
}

/// Pool cells (ELF VAs) of the texture alias pool, plus its lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolCells {
    pub base: usize,
    pub stride: usize,
    pub count: usize,
    pub in_use: usize,
    pub peak: usize,
    pub head: usize,
    pub lock: usize,
}

impl PoolCells {
    pub fn texture() -> Self {
        use sv_core::sym;
        Self {
            base: sym!("TextureAliasSlabBase"),
            stride: sym!("TextureAliasSlabStride"),
            count: sym!("PrimTexfamilyTexturePoolEnd"),
            in_use: sym!("TextureAliasPoolInUse"),
            peak: sym!("TextureAliasPoolPeak"),
            head: sym!("g_texAliasPoolFreeListHead"),
            lock: sym!("TextureAliasSlabLock"),
        }
    }
}

/// Named refusal of a pool operation (exhaustion is stock's `int 41` at 01BCB387).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeapRefusal(pub String);

impl std::fmt::Display for HeapRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for HeapRefusal {}

/// Guest access for the pool mirror: cells by ELF VA, slab memory by absolute address.
pub trait PoolGuest {
    fn cell_u32(&self, va: usize) -> u32;
    fn cell_u64(&self, va: usize) -> u64;
    fn set_u32(&mut self, va: usize, value: u32);
    fn load_u32(&self, at: usize) -> u32;
    fn store_u32(&mut self, at: usize, value: u32);
    fn store_bytes(&mut self, at: usize, bytes: &[u8]);
    fn zero(&mut self, at: usize, len: usize);
    /// The title pool lock (`PedSamplerStockReplayCall(&TextureAliasSlabLock)`, 00001050).
    fn lock(&mut self, lock_va: usize) -> Result<()>;
    /// `FrameEndDeferredMutationUnlock(&TextureAliasSlabLock)`, 00001000.
    fn unlock(&mut self, lock_va: usize);
}

/// Pop one slot exactly as stock 01BCAE33..01BCAEA9; returns `(index, slot address)`.
/// The exhaustion test is repeated under the lock (stock tests it once before locking).
pub fn pop(g: &mut impl PoolGuest, c: &PoolCells) -> Result<(u32, usize)> {
    let base = g.cell_u64(c.base) as usize;
    if base == 0 {
        bail!(HeapRefusal(format!("texture alias pool [{:08X}] does not exist (device stage not run)", c.base)));
    }
    fn exhausted(g: &impl PoolGuest, c: &PoolCells) -> Option<HeapRefusal> {
        let (head, count) = (g.cell_u32(c.head), g.cell_u32(c.count));
        (head == count).then(|| HeapRefusal(format!(
            "texture alias pool exhausted: head [{:08X}] == count [{:08X}] = {count} (stock int 41 at 01BCB387)",
            c.head, c.count)))
    }
    if let Some(e) = exhausted(g, c) {
        bail!(e);
    }
    g.lock(c.lock)?;
    if let Some(e) = exhausted(g, c) {
        g.unlock(c.lock);
        bail!(e);
    }
    let head = g.cell_u32(c.head);
    let stride = g.cell_u32(c.stride);
    let count = g.cell_u32(c.count);
    let offset = head.wrapping_mul(stride) as usize; // 01BCAE76 imul eax, ecx (32-bit)
    let list = base + count.wrapping_mul(stride) as usize; // 01BCAE6F imul edx, [stride+4]
    let next = g.load_u32(list + 4 * head as usize);
    g.set_u32(c.head, next);
    let in_use = g.cell_u32(c.in_use).wrapping_add(1);
    g.set_u32(c.in_use, in_use);
    if in_use > g.cell_u32(c.peak) {
        g.set_u32(c.peak, in_use); // 01BCB1D7
    }
    g.unlock(c.lock);
    Ok((head, base + offset))
}

/// Push `slot` back exactly as stock 01BCBACA..01BCBB66; returns its index. A slot outside the
/// texture pool or not on a stride boundary is refused by name (stock would test the buffer pool
/// and `int 41`).
pub fn push(g: &mut impl PoolGuest, c: &PoolCells, slot: usize) -> Result<u32> {
    let base = g.cell_u64(c.base) as usize;
    let stride = g.cell_u32(c.stride) as usize;
    let count = g.cell_u32(c.count) as usize;
    ensure!(
        base != 0 && stride != 0 && slot >= base && slot < base + stride * count && (slot - base) % stride == 0,
        HeapRefusal(format!("slot {slot:#x} is not a texture alias pool slot (base {base:#x}, stride {stride:#x}, count {count})"))
    );
    g.lock(c.lock)?;
    let index = ((slot - base) / stride) as u32; // 01BCBB11 div rcx
    let clear = if stride != 16 && stride == 32 { 32 } else { stride }; // 01BCBB17..01BCBB22
    g.zero(slot, clear);
    let list = base + (g.cell_u32(c.count).wrapping_mul(stride as u32)) as usize;
    let head = g.cell_u32(c.head);
    g.store_u32(list + 4 * index as usize, head); // 01BCBB55
    g.set_u32(c.head, index); // 01BCBB59
    g.set_u32(c.in_use, g.cell_u32(c.in_use).wrapping_sub(1)); // 01BCBB60
    g.unlock(c.lock);
    Ok(index)
}

/// Write the token header into a popped slot.
pub fn write_header(g: &mut impl PoolGuest, slot: usize, header: &TokenHeader) {
    g.store_bytes(slot, &header.to_bytes());
}

/// Owner of a native slot: the engine view record whose descriptor word holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotOwner {
    pub record: usize,
    /// Dense heap index (`(slot - base) >> 5`).
    pub index: u32,
    pub id: u64,
    pub generation: u64,
    /// `true`: the slot is the body word (`+0x20`) of a colour/depth target record, which no
    /// stock path releases; `false`: the `+0x18` descriptor word stock releases (01BCBAB0, the
    /// inlined destructor copies).
    pub body: bool,
}

/// Native slots of one title image. `live`: the view record has a native view in the registry.
/// `orphans`: the native view was retired (its backing went away) while the engine record still
/// holds the slot word; the slot stays allocated until the stock or native release of that word.
#[derive(Default, Debug)]
pub struct SlotRegistry {
    live: std::collections::HashMap<usize, SlotOwner>,
    orphans: std::collections::HashMap<usize, SlotOwner>,
    /// record -> slot (a record publishes one descriptor word).
    by_record: std::collections::HashMap<usize, usize>,
}

impl SlotRegistry {
    /// A slot fresh from the pool. A slot the registry still has live is a pool double free.
    pub fn claim(&mut self, slot: usize, owner: SlotOwner) -> Result<()> {
        if let Some(prior) = self.live.get(&slot) {
            bail!(HeapRefusal(format!(
                "texture alias pool returned slot {slot:#x} still live for record {:#x} (double free in the pool)",
                prior.record
            )));
        }
        // An orphan the stock destructor already released (002F2630 / 002EF1A0 pushes the word
        // without a native callback): the pool handed it out again, so it is free.
        if let Some(stale) = self.orphans.remove(&slot) {
            if self.by_record.get(&stale.record) == Some(&slot) {
                self.by_record.remove(&stale.record);
            }
        }
        self.live.insert(slot, owner);
        self.by_record.insert(owner.record, slot);
        Ok(())
    }

    /// The slot `record` holds: `(slot, owner, live)`.
    pub fn of_record(&self, record: usize) -> Option<(usize, SlotOwner, bool)> {
        let slot = *self.by_record.get(&record)?;
        self.live.get(&slot).map(|o| (slot, *o, true)).or_else(|| self.orphans.get(&slot).map(|o| (slot, *o, false)))
    }

    pub fn live(&self, slot: usize) -> Option<SlotOwner> {
        self.live.get(&slot).copied()
    }

    pub fn orphan(&self, slot: usize) -> Option<SlotOwner> {
        self.orphans.get(&slot).copied()
    }

    /// Live slot of `record` becomes an orphan (native view retired, engine word untouched).
    pub fn orphan_live(&mut self, slot: usize, record: usize) -> bool {
        match self.live.get(&slot) {
            Some(o) if o.record == record => {
                let o = self.live.remove(&slot).unwrap();
                self.orphans.insert(slot, o);
                true
            }
            _ => false,
        }
    }

    /// Remove `slot` (live or orphan) owned by `record`; `None` if it is not this record's.
    pub fn take(&mut self, slot: usize, record: usize) -> Option<SlotOwner> {
        for map in [&mut self.live, &mut self.orphans] {
            if map.get(&slot).is_some_and(|o| o.record == record) {
                if self.by_record.get(&record) == Some(&slot) {
                    self.by_record.remove(&record);
                }
                return map.remove(&slot);
            }
        }
        None
    }

    pub fn live_len(&self) -> usize {
        self.live.len()
    }

    pub fn orphan_len(&self) -> usize {
        self.orphans.len()
    }

    pub fn clear(&mut self) {
        self.live.clear();
        self.orphans.clear();
        self.by_record.clear();
    }
}

/// Pop a slot, write its token header and register it as live for `record`.
pub fn mint(
    g: &mut impl PoolGuest, c: &PoolCells, reg: &mut SlotRegistry, record: usize, role: u32, id: u64,
    generation: u64, body: bool,
) -> Result<(usize, SlotOwner)> {
    let (index, slot) = pop(g, c)?;
    let owner = SlotOwner { record, index, id, generation, body };
    if let Err(e) = reg.claim(slot, owner) {
        // Leave the slot with its current owner; nothing is written into it.
        return Err(e);
    }
    write_header(g, slot, &TokenHeader { magic: TOKEN_MAGIC, role, id, generation, record: record as u64 });
    Ok((slot, owner))
}

/// Give `record`'s slot back through the stock push, exactly once. A slot the registry does not
/// hold for `record` (already released, or another record's) is refused by name.
pub fn release(g: &mut impl PoolGuest, c: &PoolCells, reg: &mut SlotRegistry, slot: usize, record: usize) -> Result<SlotOwner> {
    let Some(owner) = reg.take(slot, record) else {
        bail!(HeapRefusal(format!("slot {slot:#x} is not a native slot of record {record:#x} (double release refused)")));
    };
    push(g, c, slot)?;
    Ok(owner)
}

/// The live title: cells at `image + 0x10000 + VA`, the stock lock helpers with prologue receipts.
pub struct LivePool {
    pub image: usize,
}

const PE: usize = 0x10000;
type LockFn = unsafe extern "sysv64" fn(usize);

impl LivePool {
    fn at(&self, va: usize) -> usize {
        self.image + PE + va
    }

    fn helper(&self, va: usize, prologue: &[u8; 8]) -> Result<LockFn> {
        let at = self.at(va);
        // SAFETY: title text inside the mapped image.
        let bytes = unsafe { (at as *const [u8; 8]).read_unaligned() };
        ensure!(&bytes == prologue, "unexpected stock pool lock helper at ELF {va:08X}: {bytes:02x?}");
        // SAFETY: verified stock SysV function taking the lock address.
        Ok(unsafe { std::mem::transmute::<usize, LockFn>(at) })
    }
}

/// Prologue receipts (retail ELF, also checked by `startup_frame_end_deferred`).
const LOCK_PROLOGUE: [u8; 8] = *b"\x55\x48\x89\xe5\x41\x57\x41\x56";
const UNLOCK_PROLOGUE: [u8; 8] = *b"\x48\x8b\x07\x4c\x8b\x47\x08\xff";

impl PoolGuest for LivePool {
    fn cell_u32(&self, va: usize) -> u32 {
        // SAFETY: title data cell.
        unsafe { (self.at(va) as *const u32).read_unaligned() }
    }
    fn cell_u64(&self, va: usize) -> u64 {
        // SAFETY: title data cell.
        unsafe { (self.at(va) as *const u64).read_unaligned() }
    }
    fn set_u32(&mut self, va: usize, value: u32) {
        // SAFETY: title data cell.
        unsafe { (self.at(va) as *mut u32).write_unaligned(value) }
    }
    fn load_u32(&self, at: usize) -> u32 {
        // SAFETY: inside the pool slab (bounds derived from the pool cells).
        unsafe { (at as *const u32).read_unaligned() }
    }
    fn store_u32(&mut self, at: usize, value: u32) {
        // SAFETY: inside the pool slab.
        unsafe { (at as *mut u32).write_unaligned(value) }
    }
    fn store_bytes(&mut self, at: usize, bytes: &[u8]) {
        // SAFETY: a popped slot of the pool slab.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) }
    }
    fn zero(&mut self, at: usize, len: usize) {
        // SAFETY: a slot of the pool slab.
        unsafe { std::ptr::write_bytes(at as *mut u8, 0, len) }
    }
    fn lock(&mut self, lock_va: usize) -> Result<()> {
        let lock = self.helper(sv_core::sym!("PedSamplerStockReplayCall"), &LOCK_PROLOGUE)?;
        // SAFETY: the stock recursive lock on the stock lock object, on a title thread.
        unsafe { lock(self.at(lock_va)) };
        Ok(())
    }
    fn unlock(&mut self, lock_va: usize) {
        if let Ok(unlock) = self.helper(sv_core::sym!("FrameEndDeferredMutationUnlock"), &UNLOCK_PROLOGUE) {
            // SAFETY: as above; pairs with `lock`.
            unsafe { unlock(self.at(lock_va)) };
        }
    }
}

/// Console heap cells published by the device stage (`[0E7911F8]`, `[0E3840F8]`).
pub fn live_heap(image: usize) -> (usize, u32) {
    let at = |va: usize| image + PE + va;
    // SAFETY: title data cells.
    unsafe {
        (
            (at(sv_core::sym!("ConsoleDescriptorHeapBase_T32")) as *const u64).read_unaligned() as usize,
            (at(sv_core::sym!("ConsoleDescriptorHeapCount_T32")) as *const u32).read_unaligned(),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Synthetic pool built with the stock layout (0851A3B4..0851A447).
    pub(crate) struct Synthetic {
        pub cells: HashMap<usize, u64>,
        pub mem: Vec<u8>,
        pub at: usize,
        pub locks: i32,
        pub lock_calls: u32,
    }

    pub(crate) fn cells() -> PoolCells {
        PoolCells { base: 0x0E3B_EC30, stride: 0x0E3B_EC40, count: 0x0E3B_EC44, in_use: 0x0E3B_EC48,
            peak: 0x0E3B_EC4C, head: 0x0E3B_EC50, lock: 0x0E3B_EC60 }
    }

    impl Synthetic {
        pub(crate) fn new(n: u32) -> Self {
            let at = 0x7000_0000;
            let mut s = Self { cells: HashMap::new(), mem: vec![0xcd; n as usize * 36], at, locks: 0, lock_calls: 0 };
            let c = cells();
            s.cells.insert(c.base, at as u64);
            s.cells.insert(c.stride, 0x20);
            s.cells.insert(c.count, u64::from(n));
            s.cells.insert(c.in_use, 0);
            s.cells.insert(c.peak, 0);
            s.cells.insert(c.head, 0);
            s.mem[..n as usize * 32].fill(0);
            for i in 0..n {
                s.store_u32(at + n as usize * 32 + 4 * i as usize, i + 1);
            }
            s
        }
        pub(crate) fn slot_bytes(&self, slot: usize) -> [u8; 32] {
            let o = slot - self.at;
            self.mem[o..o + 32].try_into().unwrap()
        }
    }

    impl PoolGuest for Synthetic {
        fn cell_u32(&self, va: usize) -> u32 {
            *self.cells.get(&va).unwrap_or(&0) as u32
        }
        fn cell_u64(&self, va: usize) -> u64 {
            *self.cells.get(&va).unwrap_or(&0)
        }
        fn set_u32(&mut self, va: usize, value: u32) {
            self.cells.insert(va, u64::from(value));
        }
        fn load_u32(&self, at: usize) -> u32 {
            let o = at - self.at;
            u32::from_le_bytes(self.mem[o..o + 4].try_into().unwrap())
        }
        fn store_u32(&mut self, at: usize, value: u32) {
            let o = at - self.at;
            self.mem[o..o + 4].copy_from_slice(&value.to_le_bytes());
        }
        fn store_bytes(&mut self, at: usize, bytes: &[u8]) {
            let o = at - self.at;
            self.mem[o..o + bytes.len()].copy_from_slice(bytes);
        }
        fn zero(&mut self, at: usize, len: usize) {
            let o = at - self.at;
            self.mem[o..o + len].fill(0);
        }
        fn lock(&mut self, lock_va: usize) -> Result<()> {
            assert_eq!(lock_va, 0x0E3B_EC60, "stock lock object TextureAliasSlabLock");
            self.locks += 1;
            self.lock_calls += 1;
            Ok(())
        }
        fn unlock(&mut self, _lock_va: usize) {
            self.locks -= 1;
        }
    }

    /// Independent restatement of the stock pop (decompiled 01BCADB0 lines 152..170).
    fn stock_pop(g: &mut Synthetic) -> Option<usize> {
        let c = cells();
        let (head, count) = (g.cell_u32(c.head), g.cell_u32(c.count));
        if head == count {
            return None;
        }
        let v12 = head * 0x20;
        let base = g.cell_u64(c.base) as usize;
        let next = g.load_u32(base + (count * 0x20) as usize + 4 * head as usize);
        g.set_u32(c.head, next);
        let v13 = g.cell_u32(c.in_use) + 1;
        g.set_u32(c.in_use, v13);
        if v13 > g.cell_u32(c.peak) {
            g.set_u32(c.peak, v13);
        }
        Some(v12 as usize + base)
    }

    #[test]
    fn pop_and_push_mirror_the_stock_pool() {
        let c = cells();
        let mut ours = Synthetic::new(8);
        let mut stock = Synthetic::new(8);
        for want in 0..3u32 {
            let (i, slot) = pop(&mut ours, &c).unwrap();
            assert_eq!(i, want);
            assert_eq!(Some(slot), stock_pop(&mut stock));
            assert_eq!(slot, ours.at + 32 * want as usize);
        }
        assert_eq!(ours.cells, stock.cells, "head/in_use/peak identical to stock");
        assert_eq!((ours.cell_u32(c.in_use), ours.cell_u32(c.peak)), (3, 3));
        // push slot 1 (stock 01BCBAB0): memset, list[1] = head, head = 1, in_use - 1; peak unchanged.
        let slot1 = ours.at + 32;
        ours.store_bytes(slot1, &[0xAA; 32]);
        assert_eq!(push(&mut ours, &c, slot1).unwrap(), 1);
        assert_eq!(ours.slot_bytes(slot1), [0; 32], "stock memset");
        assert_eq!(ours.load_u32(ours.at + 8 * 32 + 4), 3, "list[1] = old head");
        assert_eq!((ours.cell_u32(c.head), ours.cell_u32(c.in_use), ours.cell_u32(c.peak)), (1, 2, 3));
        assert_eq!(pop(&mut ours, &c).unwrap(), (1, slot1), "LIFO like stock");
        assert_eq!(pop(&mut ours, &c).unwrap().0, 3);
        assert_eq!(ours.locks, 0, "every lock paired with its unlock");
        assert_eq!(ours.lock_calls, 6, "one lock per pop (5) and push (1)");
    }

    #[test]
    fn exhaustion_and_foreign_slots_are_refused_by_name() {
        let c = cells();
        let mut g = Synthetic::new(2);
        pop(&mut g, &c).unwrap();
        pop(&mut g, &c).unwrap();
        let e = pop(&mut g, &c).unwrap_err();
        assert!(e.downcast_ref::<HeapRefusal>().is_some() && format!("{e}").contains("exhausted"), "{e}");
        assert_eq!(g.locks, 0);
        for bad in [g.at - 32, g.at + 2 * 32, g.at + 16] {
            let e = push(&mut g, &c, bad).unwrap_err();
            assert!(format!("{e}").contains("not a texture alias pool slot"), "{e}");
        }
        let mut none = Synthetic::new(2);
        none.cells.insert(c.base, 0);
        assert!(format!("{}", pop(&mut none, &c).unwrap_err()).contains("does not exist"));
    }

    #[test]
    fn token_header_layout_in_the_slot() {
        let mut g = Synthetic::new(4);
        let (_, slot) = pop(&mut g, &cells()).unwrap();
        let h = TokenHeader { magic: TOKEN_MAGIC, role: 2, id: 0x1122_3344_5566_7788, generation: 9, record: 0xdead_beef_0000 };
        write_header(&mut g, slot, &h);
        let b = g.slot_bytes(slot);
        assert_eq!(&b[0..4], b"TXF1");
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 2);
        assert_eq!(u64::from_le_bytes(b[8..16].try_into().unwrap()), 0x1122_3344_5566_7788);
        assert_eq!(u64::from_le_bytes(b[16..24].try_into().unwrap()), 9);
        assert_eq!(u64::from_le_bytes(b[24..32].try_into().unwrap()), 0xdead_beef_0000);
        assert_eq!(TokenHeader::from_bytes(&b), h);
    }

    #[test]
    fn index_and_slot_follow_the_stock_formula() {
        let base = 0x7000_0000usize;
        for i in [0u32, 1, 2, 131071] {
            let slot = slot_of_index(i, base, 131072).unwrap();
            assert_eq!(slot, base + 32 * i as usize);
            // mov rdx,[view+18h]; sub rdx,[0E7911F8]; shr rdx,5
            assert_eq!(heap_index(slot, base), ((slot - base) >> 5) as u32);
            assert_eq!(heap_index(slot, base), i);
        }
        assert_eq!(slot_of_index(131072, base, 131072), None);
        assert_eq!(slot_of_index(0, 0, 131072), None, "heap not published");
    }

    #[test]
    fn registry_mints_resolves_and_refuses_double_release() {
        let c = cells();
        let mut g = Synthetic::new(4);
        let mut reg = SlotRegistry::default();
        let (a, oa) = mint(&mut g, &c, &mut reg, 0x1000, 0, 1, 7, false).unwrap();
        let (b, ob) = mint(&mut g, &c, &mut reg, 0x2000, 2, 2, 7, true).unwrap();
        assert_eq!((oa.index, ob.index), (0, 1));
        assert_eq!(reg.live(a).map(|o| o.record), Some(0x1000));
        assert_eq!(reg.of_record(0x2000).map(|(s, o, live)| (s, o.body, live)), Some((b, true, true)));
        assert_eq!(TokenHeader::from_bytes(&g.slot_bytes(b)).record, 0x2000);
        assert_eq!(heap_index(b, g.at), 1);
        // Wrong record: refused, nothing pushed.
        assert!(format!("{}", release(&mut g, &c, &mut reg, a, 0x2000).unwrap_err()).contains("double release refused"));
        assert_eq!(g.cell_u32(c.in_use), 2);
        release(&mut g, &c, &mut reg, a, 0x1000).unwrap();
        assert_eq!((g.cell_u32(c.in_use), g.cell_u32(c.head)), (1, 0));
        assert_eq!(g.slot_bytes(a), [0; 32], "stock push clears the header");
        let e = release(&mut g, &c, &mut reg, a, 0x1000).unwrap_err();
        assert!(e.downcast_ref::<HeapRefusal>().is_some() && format!("{e}").contains("double release refused"), "{e}");
        assert_eq!((g.cell_u32(c.in_use), g.cell_u32(c.head)), (1, 0), "pool untouched by the refused release");
        // Orphan: retired natively, released later by its record word.
        assert!(reg.orphan_live(b, 0x2000));
        assert_eq!((reg.live(b), reg.orphan(b).map(|o| o.record)), (None, Some(0x2000)));
        assert_eq!(reg.of_record(0x2000).map(|(s, _, live)| (s, live)), Some((b, false)));
        release(&mut g, &c, &mut reg, b, 0x2000).unwrap();
        assert_eq!(g.cell_u32(c.in_use), 0);
        // An orphan whose word stock already pushed is dropped when the pool hands it out again.
        let (d, _) = mint(&mut g, &c, &mut reg, 0x3000, 0, 3, 8, false).unwrap();
        assert!(reg.orphan_live(d, 0x3000));
        push(&mut g, &c, d).unwrap(); // stock 002F2630 inline push, no native callback
        let (e2, _) = mint(&mut g, &c, &mut reg, 0x4000, 0, 4, 8, false).unwrap();
        assert_eq!(e2, d);
        assert_eq!((reg.orphan(d), reg.live(d).map(|o| o.record)), (None, Some(0x4000)));
        assert_eq!(reg.of_record(0x3000), None, "stale orphan forgotten");
        assert_eq!((reg.live_len(), reg.orphan_len()), (1, 0));
        // A pool double free (slot pushed twice) is detected at the next mint.
        push(&mut g, &c, e2).unwrap();
        push(&mut g, &c, e2).unwrap();
        mint(&mut g, &c, &mut reg, 0x5000, 0, 5, 8, false).unwrap_err();
    }

    #[test]
    fn symbol_cells_are_the_stock_addresses() {
        assert_eq!(PoolCells::texture(), cells());
        assert_eq!(sv_core::sym!("ConsoleDescriptorHeapBase_T32"), 0x0E79_11F8);
        assert_eq!(sv_core::sym!("ConsoleDescriptorHeapCount_T32"), 0x0E38_40F8);
        assert_eq!(sv_core::sym!("PedSamplerStockReplayCall"), 0x1050);
        assert_eq!(sv_core::sym!("FrameEndDeferredMutationUnlock"), 0x1000);
    }
}
