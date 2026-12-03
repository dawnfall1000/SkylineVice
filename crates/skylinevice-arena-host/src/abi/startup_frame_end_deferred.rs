//! Console-free deferred CPU work of the stock frame end
//! (`FinalizeRetailPrimaryOutputFrame`, ELF 0x08521F70), served natively for
//! every native frame-end owner (first frame, regular wrapper 0x01A1E599 and
//! the third copy 0x06F70B41). Package r24-g1.
//!
//! Three stock duties remain after the console flip/submit is lowered:
//!
//! 1. **Render-configuration promotion** (ELF 0x0852239A..0x085226CF and
//!    0x085230AE..0x085230D5). `InternRenderConfiguration` (0x025263C0) and its
//!    alternate entry (0x0252DC90) insert new records into the pending cache
//!    `{u32 capacity 0x0E3B5328, u32 count 0x0E3B532C, entries 0x0E3B5330}`
//!    under the mutation lock 0x0E3B5340, while readers of the shared cache
//!    `{0x0E3B5318, 0x0E3B531C, 0x0E3B5320}` hold the reader gate 0x0E3B5360.
//!    Every stock frame end takes the gate exclusively, assigns each pending
//!    `key -> record` into the shared cache (growing it through
//!    `GrowRenderConfigurationBuckets` 0x0252EEB0 at the 75% load point),
//!    clears and frees the pending table through the bucket allocator
//!    0x0E7911B0, then releases both. Unclaimed (stock-replayed) interns on the
//!    menu path therefore leave a non-zero pending capacity at every frame end.
//! 2. **Deferred release ring** (0x02DE7CB0..0x02DE7D2E). Engine objects whose
//!    last reference drops during a frame are queued at the producer cursor
//!    0x0E3B53A4 of the 4096-entry ring 0x0E3B53B0 (lock 0x0E3B5380). Each
//!    frame end advances the consumer 0x0E3B53A0 over the previous frame's
//!    entries, calling each object's vtable slot 2, then pushes a null marker.
//! 3. **Submit-stamp retire ring** (0x02DE7C29..0x02DE7C83). A two-entry ring
//!    `0x0E3BD3C0[2]`, retire cursor 0x0E3BD3D8 and push cursor 0x0E3BD3DC.
//!    Native frames carry no console submit stamp; only stock drains
//!    (0x0113D5B5, 0x0113E135, 0x064DAAD3, 0x0852FA75) push the `-1` marker.
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

// PE RVAs (ELF VA + 0x10000).
const SHARED: usize = 0x0e3c_5318;
const PENDING: usize = 0x0e3c_5328;
const MUTATION_LOCK: usize = 0x0e3c_5340;
const GATE: usize = 0x0e3c_5360;
const WRITER_WAKE: usize = 0x0e3c_5370;
const BUCKET_ALLOCATOR: usize = 0x0e7a_11b0;
const RING_CONSUMER: usize = 0x0e3c_53a0;
const RING_PRODUCER: usize = 0x0e3c_53a4;
const RING: usize = 0x0e3c_53b0;
const RING_MASK: u32 = 0xfff;
const STAMPS: usize = 0x0e3c_d3c0;
const STAMP_RETIRED: usize = 0x0e3c_d3d8;
const STAMP_PUSHED: usize = 0x0e3c_d3dc;

// Stock helpers, called with their stock arguments. Prologue receipts from the
// retail ELF guard against a different or patched image.
const LOCK: (usize, [u8; 8]) = (0x0001_1050, *b"\x55\x48\x89\xe5\x41\x57\x41\x56");
const UNLOCK: (usize, [u8; 8]) = (0x0001_1000, *b"\x48\x8b\x07\x4c\x8b\x47\x08\xff");
const GROW: (usize, [u8; 8]) = (0x0253_eeb0, *b"\x55\x48\x89\xe5\x41\x57\x41\x56");
const WAIT: (usize, [u8; 8]) = (0x00e9_c1f0, *b"\x55\x48\x89\xe5\x41\x57\x41\x56");
const RELEASE_WRITER: (usize, [u8; 8]) = (0x017b_de80, *b"\x55\x48\x89\xe5\x41\x57\x41\x56");

type Lock = unsafe extern "sysv64" fn(*mut u8);
type Grow = unsafe extern "sysv64" fn(*mut u8, u32);
type Wait = unsafe extern "sysv64" fn(*mut u8, u32, *mut i64) -> bool;
type Free = unsafe extern "sysv64" fn(usize, usize);
type Release = unsafe extern "sysv64" fn(usize);

unsafe fn stock<T: Copy>(image: *mut u8, (rva, prologue): (usize, [u8; 8])) -> Result<T> {
    let at = unsafe { image.add(rva) };
    ensure!(
        unsafe { at.cast::<[u8; 8]>().read_unaligned() } == prologue,
        "unexpected stock frame-end helper at PE RVA {rva:#x}"
    );
    Ok(unsafe { std::mem::transmute_copy::<*mut u8, T>(&at) })
}

/// Stock bucket index of 0x08522501..0x08522540 and 0x025264FD..0x0252652C.
pub(crate) fn bucket(key: u64, capacity: u32) -> u32 {
    let x = (key ^ (key >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    let x = (x ^ (x >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    (((x >> 33) as u32) ^ (x as u32)) & capacity.wrapping_sub(1)
}

/// 0x08522589: `imul eax,cap,75 ; imul rax,0x51EB851F ; shr 37` grows when the
/// count reaches exactly this value.
pub(crate) fn grow_threshold(capacity: u32) -> u32 {
    ((u64::from(capacity.wrapping_mul(75)) * 0x51eb_851f) >> 37) as u32
}

#[repr(C)]
struct Table {
    capacity: u32,
    count: u32,
    entries: *mut [u64; 2],
}

/// Assign `key -> value` into the shared cache (stock 0x085224EF..0x0852261A).
unsafe fn assign(image: *mut u8, grow: Grow, key: u64, value: u64) -> Result<()> {
    let table = unsafe { image.add(SHARED).cast::<Table>() };
    for _ in 0..64 {
        let Table { capacity, count, entries } = unsafe { table.read() };
        if capacity != 0 {
            ensure!(capacity.is_power_of_two() && !entries.is_null(),
                "invalid shared render-configuration table");
            let mut index = bucket(key, capacity);
            loop {
                let slot = unsafe { &mut *entries.add(index as usize) };
                if slot[0] == key {
                    slot[1] = value;
                    return Ok(());
                }
                if slot[0] == 0 {
                    if count != grow_threshold(capacity) {
                        slot[0] = key;
                        unsafe { (*table).count = count + 1 };
                        slot[1] = value;
                        return Ok(());
                    }
                    break;
                }
                index = (index + 1) & (capacity - 1);
            }
        }
        // 0x0852259F: grow to twice the capacity, then probe again.
        unsafe { grow(table.cast(), capacity.wrapping_add(capacity)) };
    }
    anyhow::bail!("shared render-configuration table did not accept key {key:#x}")
}

/// Exclusive acquisition of the cache reader gate (0x0852239A..0x08522481).
unsafe fn acquire_writer(image: *mut u8, wait: Wait) {
    let gate = unsafe { AtomicU32::from_ptr(image.add(GATE).cast()) };
    let wake_ptr = unsafe { image.add(WRITER_WAKE) };
    let wake = unsafe { AtomicI64::from_ptr(wake_ptr.cast()) };
    let mut value = gate.load(Ordering::Relaxed);
    loop {
        if value & 0x0100_00ff == 0 {
            match gate.compare_exchange(value, value | 0x0100_0000, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => return,
                Err(now) => value = now,
            }
            continue;
        }
        // Register one waiting writer; the last releasing reader posts a wake.
        if let Err(now) = gate.compare_exchange(value, value + 0x10000, Ordering::AcqRel, Ordering::Relaxed) {
            value = now;
            continue;
        }
        const ONE: i64 = 1 << 32;
        let mut spins = (wake.load(Ordering::Relaxed) as u32 >> 7) & 0xff_ffff;
        let mut taken = false;
        let mut current = wake.load(Ordering::Relaxed);
        while spins != 0 {
            if current >= ONE {
                match wake.compare_exchange(current, current - ONE, Ordering::AcqRel, Ordering::Relaxed) {
                    Ok(_) => { taken = true; break; }
                    Err(now) => current = now,
                }
            } else {
                std::hint::spin_loop();
                current = wake.load(Ordering::Relaxed);
            }
            spins -= 1;
        }
        if !taken {
            let mut observed = wake.load(Ordering::Relaxed);
            loop {
                if observed >= ONE {
                    match wake.compare_exchange(observed, observed - ONE, Ordering::AcqRel, Ordering::Relaxed) {
                        Ok(_) => break,
                        Err(now) => observed = now,
                    }
                } else if unsafe { wait(wake_ptr, 1, &mut observed) } {
                    break;
                }
            }
        }
        value = gate.load(Ordering::Relaxed);
    }
}

/// Promote every pending render-configuration record into the shared cache
/// exactly as the stock frame end does. Call outside any `WORKER_CONTEXT`
/// borrow (the stock allocator and lock helpers are opaque title code).
///
/// # Safety
/// Run on the title render thread at the native frame end, with the pinned image.
pub(crate) unsafe fn promote_render_configurations(image: *mut u8) -> Result<u32> {
    let lock: Lock = unsafe { stock(image, LOCK)? };
    let unlock: Lock = unsafe { stock(image, UNLOCK)? };
    let grow: Grow = unsafe { stock(image, GROW)? };
    let wait: Wait = unsafe { stock(image, WAIT)? };
    let release: Lock = unsafe { stock(image, RELEASE_WRITER)? };
    let pending = unsafe { image.add(PENDING).cast::<Table>() };
    // Cheap common case: nothing interned since the last frame end. Reading
    // the capacity without the lock is what stock 0x08522494 does after the
    // gate; a racing insert is promoted at the next frame end.
    if unsafe { pending.read().capacity } == 0 {
        return Ok(0);
    }
    unsafe { acquire_writer(image, wait) };
    unsafe { lock(image.add(MUTATION_LOCK)) };
    let result = (|| -> Result<u32> {
        let Table { capacity, entries, .. } = unsafe { pending.read() };
        let mut promoted = 0;
        if capacity != 0 {
            ensure!(!entries.is_null(), "pending render-configuration table has no entries");
            for index in 0..capacity as usize {
                let [key, value] = unsafe { entries.add(index).read() };
                if key != 0 {
                    unsafe { assign(image, grow, key, value)? };
                    promoted += 1;
                }
            }
            // 0x0852268B: zero keys until the live count reaches zero.
            let mut count = unsafe { (*pending).count };
            let mut index = 0;
            while count != 0 && index < capacity as usize {
                let slot = unsafe { &mut *entries.add(index) };
                if slot[0] != 0 {
                    count -= 1;
                    slot[0] = 0;
                    unsafe { (*pending).count = count };
                }
                index += 1;
            }
            ensure!(count == 0, "pending render-configuration count exceeds its keys");
            // 0x085230AE: the bucket allocator's slot-2 free, then clear.
            let allocator = unsafe { image.add(BUCKET_ALLOCATOR).cast::<usize>().read_unaligned() };
            ensure!(allocator != 0, "missing render-configuration bucket allocator");
            let free: Free = unsafe {
                std::mem::transmute::<usize, Free>(((allocator as *const usize).read() as *const usize).add(2).read())
            };
            unsafe { free(allocator, entries.addr()) };
            unsafe { pending.write(Table { capacity: 0, count: 0, entries: std::ptr::null_mut() }) };
        }
        Ok(promoted)
    })();
    unsafe { unlock(image.add(MUTATION_LOCK)) };
    unsafe { release(image.add(GATE)) };
    if crate::startup_witness_trace::enabled() {
        static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let call = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if call <= 16 || call.is_power_of_two() {
            let outcome = match &result { Ok(n) => format!("promoted={n}"), Err(e) => format!("error={e:#}") };
            crate::startup_witness_trace::emit("g1", 0x0852_239A, "render_config_promote", format_args!("call={call} {outcome}"));
        }
    }
    result
}

/// The stock two-entry submit-stamp ring holds only drain markers (or never
/// written entries) and is not ahead by more than one entry. Native frames
/// retire through their own queue receipts; any other value is a stock
/// console submit stamp that native completion cannot answer.
pub(crate) unsafe fn stamp_ring_is_native(image: *const u8) -> bool {
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    word(STAMP_PUSHED).wrapping_sub(word(STAMP_RETIRED)) <= 1
        && [qword(STAMPS), qword(STAMPS + 8)].iter().all(|&s| s == 0 || s == u64::MAX)
}

/// The stock deferred-release pump that follows a native frame advance.
#[must_use = "run the deferred release pump after leaving the frame owner borrow"]
pub(crate) struct DeferredReleases {
    image: *mut u8,
}

impl DeferredReleases {
    /// Push the next frame marker under the ring lock (0x02DE7CEE..0x02DE7D2E).
    /// The ring lock is held by the caller.
    ///
    /// # Safety
    /// `image` is the pinned title image and the ring lock is held.
    pub(crate) unsafe fn push_marker(image: *mut u8) -> Result<Self> {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let consumer = word(RING_CONSUMER);
        let producer = word(RING_PRODUCER);
        ensure!(consumer <= RING_MASK && producer <= RING_MASK, "invalid deferred release ring cursors");
        let next = (producer + 1) & RING_MASK;
        // 0x02DE7D64 traps on overflow.
        ensure!(next != consumer, "deferred release ring overflow: consumer {consumer}, producer {producer}");
        unsafe {
            image.add(RING_PRODUCER).cast::<u32>().write_unaligned(next);
            image.add(RING + 8 * next as usize).cast::<u64>().write_unaligned(0);
        }
        Ok(Self { image })
    }

    /// Release the previous frame's queued engine objects through their stock
    /// vtable slot 2 (0x02DE7CB0..0x02DE7CEC). Returns the release count.
    ///
    /// # Safety
    /// Run on the render thread after the frame advance, outside any native
    /// frame-owner borrow; the previous native frame has completed.
    pub(crate) unsafe fn run(self) -> u32 {
        let image = self.image;
        let consumer = unsafe { image.add(RING_CONSUMER).cast::<u32>() };
        let mut released = 0;
        loop {
            let next = (unsafe { consumer.read_unaligned() }.wrapping_add(1)) & RING_MASK;
            unsafe { consumer.write_unaligned(next) };
            let object = unsafe { image.add(RING + 8 * next as usize).cast::<usize>().read_unaligned() };
            if object == 0 {
                if crate::startup_witness_trace::enabled() {
                    static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                    let run = RUNS.fetch_add(1, Ordering::Relaxed) + 1;
                    if released != 0 || run <= 4 || run.is_power_of_two() {
                        crate::startup_witness_trace::emit("g1", 0x02DE_7CB0, "deferred_release_run", format_args!("run={run} released={released}"));
                    }
                }
                return released;
            }
            let vtable = unsafe { (object as *const usize).read() };
            let callback: Release = unsafe { std::mem::transmute::<usize, Release>((vtable as *const usize).add(2).read()) };
            if crate::startup_witness_trace::enabled() && crate::startup_witness_trace::first("deferred_release_vtbl", vtable as u64) {
                let base = image as usize;
                crate::startup_witness_trace::emit("g1", 0x02DE_7CD6, "deferred_release_object", format_args!(
                    "object={object:#x} vtable={:08X} slot2={:08X}",
                    crate::startup_witness_trace::elf_va(base, vtable),
                    crate::startup_witness_trace::elf_va(base, callback as usize)));
            }
            unsafe { callback(object) };
            released += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grow_threshold_matches_stock_reciprocal() {
        for capacity in [0u32, 1, 32, 64, 4096, 0x0100_0000] {
            assert_eq!(grow_threshold(capacity), capacity.wrapping_mul(75) / 100);
        }
    }

    #[test]
    fn bucket_masks_to_capacity() {
        for key in [1u64, 0xdead_beef, u64::MAX] {
            assert!(bucket(key, 32) < 32);
        }
        // Stock folds the high and low halves after the second multiply.
        let x = (5u64 ^ (5 >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        let x = (x ^ (x >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        assert_eq!(bucket(5, 64), (((x >> 33) as u32) ^ (x as u32)) & 63);
    }
}
