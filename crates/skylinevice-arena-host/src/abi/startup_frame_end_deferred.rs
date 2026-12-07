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
//!    0x0E7911B0, then releases both. Unclaimed stock interns can leave a
//!    non-zero pending capacity; empty frames must not invent promotions.
//! 2. **Deferred release ring** (0x02DE7CB0..0x02DE7D2E). Engine objects whose
//!    last reference drops during a frame are queued at the producer cursor
//!    0x0E3B53A4 of the 4096-entry ring 0x0E3B53B0 (lock 0x0E3B5380). Each
//!    frame end advances the consumer 0x0E3B53A0 over the previous frame's
//!    entries, calling each object's vtable slot 2, then pushes a null marker.
//! 3. **Submit-stamp retire ring** (0x02DE7C29..0x02DE7C83). A two-entry ring
//!    `0x0E3BD3C0[2]`, retire cursor 0x0E3BD3D8 and push cursor 0x0E3BD3DC.
//!    Native frames carry no console submit stamp; only stock drains
//!    (0x0113D5B5, 0x0113E135, 0x064DAAD3, 0x0852FA75) push the `-1` marker.
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

// PE RVAs (ELF VA + 0x10000).
static SHARED: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RenderConfigurationSharedCache") + 0x10000
});
static PENDING: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RenderConfigurationPendingCache") + 0x10000
});
static MUTATION_LOCK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RenderConfigurationCacheMutationLock") + 0x10000
    });
static GATE: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RenderConfigurationCacheReaderGate") + 0x10000
});
static WRITER_WAKE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RenderConfigurationCacheWriterGateCompanion") + 0x10000
    });
static BUCKET_ALLOCATOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RenderConfigurationBucketAllocator") + 0x10000
    });
static RING_LOCK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("FrameRingLockFrameRingLockImageOperand1") + 0x10000
    });
static RING_CONSUMER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("OutputInitializeFramePublicationImageOperand14") + 0x10000
    });
static RING_PRODUCER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("OutputInitializeFramePublicationImageOperand15") + 0x10000
    });
static RING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredReleaseRing") + 0x10000);
const RING_MASK: u32 = 0xfff;
static STAMPS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailSubmitStampRing") + 0x10000);
static STAMP_RETIRED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("FrameRetireStampReaderSequence") + 0x10000
    });
static STAMP_PUSHED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailSubmitStampPushed") + 0x10000);

// Stock helpers, called with their stock arguments. Prologue receipts from the
// retail ELF guard against a different or patched image.
static LOCK: std::sync::LazyLock<(usize, [u8; 8])> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("PedSamplerStockReplayCall") + 0x10000,
        *b"\x55\x48\x89\xe5\x41\x57\x41\x56",
    )
});
static UNLOCK: std::sync::LazyLock<(usize, [u8; 8])> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("FrameEndDeferredMutationUnlock") + 0x10000,
        *b"\x48\x8b\x07\x4c\x8b\x47\x08\xff",
    )
});
static GROW: std::sync::LazyLock<(usize, [u8; 8])> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("GrowRenderConfigurationBuckets") + 0x10000,
        *b"\x55\x48\x89\xe5\x41\x57\x41\x56",
    )
});
static WAIT: std::sync::LazyLock<(usize, [u8; 8])> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("RetailCountingSemaphoreWaitSlowPath") + 0x10000,
        *b"\x55\x48\x89\xe5\x41\x57\x41\x56",
    )
});
static RELEASE_WRITER: std::sync::LazyLock<(usize, [u8; 8])> = std::sync::LazyLock::new(|| {
    (
        sv_core::sym!("ReleaseExclusiveReaderGate") + 0x10000,
        *b"\x55\x48\x89\xe5\x41\x57\x41\x56",
    )
});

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
    let table = unsafe { image.add(*SHARED).cast::<Table>() };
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
    let gate = unsafe { AtomicU32::from_ptr(image.add(*GATE).cast()) };
    let wake_ptr = unsafe { image.add(*WRITER_WAKE) };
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
    let lock: Lock = unsafe { stock(image, *LOCK)? };
    let unlock: Lock = unsafe { stock(image, *UNLOCK)? };
    let grow: Grow = unsafe { stock(image, *GROW)? };
    let wait: Wait = unsafe { stock(image, *WAIT)? };
    let release: Lock = unsafe { stock(image, *RELEASE_WRITER)? };
    let pending = unsafe { image.add(*PENDING).cast::<Table>() };
    // Cheap common case: nothing interned since the last frame end. Reading
    // the capacity without the lock is what stock 0x08522494 does after the
    // gate; a racing insert is promoted at the next frame end.
    if unsafe { pending.cast::<u32>().read() } == 0 {
        let result = Ok(0);
        trace_promotion(&result);
        return result;
    }
    unsafe { acquire_writer(image, wait) };
    unsafe { lock(image.add(*MUTATION_LOCK)) };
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
            let allocator = unsafe {
                image
                    .add(*BUCKET_ALLOCATOR)
                    .cast::<usize>()
                    .read_unaligned()
            };
            ensure!(
                allocator != 0,
                "missing render-configuration bucket allocator"
            );
            let free: Free = unsafe {
                std::mem::transmute::<usize, Free>(((allocator as *const usize).read() as *const usize).add(2).read())
            };
            unsafe { free(allocator, entries.addr()) };
            unsafe { pending.write(Table { capacity: 0, count: 0, entries: std::ptr::null_mut() }) };
        }
        Ok(promoted)
    })();
    unsafe { unlock(image.add(*MUTATION_LOCK)) };
    unsafe { release(image.add(*GATE)) };
    trace_promotion(&result);
    result
}

fn trace_promotion(result: &Result<u32>) {
    if crate::startup_witness_trace::enabled() {
        static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let call = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if !matches!(result, Ok(0)) || call <= 4 || call.is_power_of_two() {
            match result {
                Ok(count) => crate::startup_witness_trace::emit(
                    "g1",
                    sv_core::sym!("PromoteRenderConfigurationsAtFrameEnd_inline") as u32,
                    "render_config_promote",
                    format_args!("call={call} promoted={count}"),
                ),
                Err(error) => crate::startup_witness_trace::emit(
                    "g1",
                    sv_core::sym!("PromoteRenderConfigurationsAtFrameEnd_inline") as u32,
                    "render_config_promote",
                    format_args!("call={call} error={error:#}"),
                ),
            }
        }
    }
}

/// The stock two-entry submit-stamp ring holds only drain markers (or never
/// written entries) and is not ahead by more than one entry. Native frames
/// retire through their own queue receipts; any other value is a stock
/// console submit stamp that native completion cannot answer.
pub(crate) unsafe fn stamp_ring_is_native(image: *const u8) -> bool {
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    word(*STAMP_PUSHED).wrapping_sub(word(*STAMP_RETIRED)) <= 1
        && [qword(*STAMPS), qword(*STAMPS + 8)]
            .iter()
            .all(|&s| s == 0 || s == u64::MAX)
}

/// Deferred CPU release after a genuine native presentation. The title still
/// owns each object and its final-release ABI, including installed primitive
/// destructor cuts. The renderer owns the previous frame's fence.
#[must_use = "run the deferred release pump after leaving the frame owner borrow"]
pub(crate) struct DeferredReleases {
    image: *mut u8,
    epoch: u32,
    lock: Lock,
    unlock: Lock,
}

impl DeferredReleases {
    /// Validate the two stock lock calls before publishing the successor.
    /// The caller then releases its frame borrow before invoking `run`.
    pub(crate) unsafe fn new(image: *mut u8, epoch: u32) -> Result<Self> {
        Ok(Self {
            image,
            epoch,
            lock: unsafe { stock(image, *LOCK)? },
            unlock: unsafe { stock(image, *UNLOCK)? },
        })
    }

    /// Drain through the *previous* marker, then append this frame's marker
    /// (ELF 0x02DE7CB0..0x02DE7D2E). In particular, work enqueued by a release
    /// callback belongs before the new marker, not after it. Don't refuse a
    /// full producer ring before draining the entries that would make room.
    ///
    /// # Safety
    /// Run on the serialized title render callback after frame advance and
    /// after the previous recording's native fence, outside the frame borrow.
    pub(crate) unsafe fn run(self) -> Result<u32> {
        let image = self.image;
        let lock = unsafe { image.add(*RING_LOCK) };
        let consumer = unsafe { image.add(*RING_CONSUMER).cast::<u32>() };
        let producer = unsafe { image.add(*RING_PRODUCER).cast::<u32>() };
        let slot = |index: u32| unsafe { image.add(*RING + 8 * index as usize).cast::<usize>() };
        let witness = crate::startup_witness_trace::enabled();
        for released in 0..RING_MASK {
            // Enqueuers publish the producer index before the object word,
            // under this lock. Read the slot and advance the cursor as a unit.
            // No title callback runs with the ring lock held.
            unsafe { (self.lock)(lock) };
            let step: Result<_> = (|| {
                let (read, write) = unsafe { (consumer.read(), producer.read()) };
                ensure!(read <= RING_MASK && write <= RING_MASK && read != write,
                    "invalid deferred release ring at epoch {}: consumer {read}, producer {write}", self.epoch);
                let next = (read + 1) & RING_MASK;
                let object = unsafe { slot(next).read() };
                if object == 0 {
                    let marker = (write + 1) & RING_MASK;
                    ensure!(marker != next,
                        "deferred release ring overflow at epoch {}: consumer {next}, producer {write}", self.epoch);
                    unsafe {
                        consumer.write(next);
                        producer.write(marker);
                        slot(marker).write(0);
                    }
                    Ok((next, marker, None))
                } else {
                    ensure!(next != write, "deferred release ring has no preceding frame marker at epoch {}: consumer {read}, producer {write}", self.epoch);
                    let (vtable, target) = release_slot_two(image, object).with_context(|| {
                        format!(
                            "deferred release epoch {} cursor {next:#x}/{write:#x} object {object:#x}",
                            self.epoch,
                        )
                    })?;
                    unsafe { consumer.write(next) };
                    Ok((next, write, Some((object, vtable, target))))
                }
            })();
            unsafe { (self.unlock)(lock) };
            let (read, write, entry) = step?;
            let Some((object, vtable, target)) = entry else {
                if witness {
                    static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                    let run = RUNS.fetch_add(1, Ordering::Relaxed) + 1;
                    if released != 0 || run <= 4 || run.is_power_of_two() {
                        crate::startup_witness_trace::emit(
                            "g1",
                            sv_core::sym!("DrainRetailPreviousDeferredReleaseMarker") as u32,
                            "deferred_release_run",
                            format_args!(
                                "run={run} released={released} epoch={} consumer={read:#x} producer={write:#x}",
                                self.epoch
                            ),
                        );
                    }
                }
                return Ok(released);
            };
            if witness && crate::startup_witness_trace::first(
                "deferred_release_vtbl_target",
                crate::startup_witness_trace::key_of(&format!("{vtable:x}:{target:x}")),
            ) {
                let base = image as usize;
                let elf = crate::startup_witness_trace::elf_va;
                crate::startup_witness_trace::emit(
                    "g1",
                    sv_core::sym!("WitnessR25WitnessGenDeferredCpuRingCallback22") as u32,
                    "deferred_release_object",
                    format_args!(
                        "epoch={} consumer={read:#x} producer={write:#x} object={object:#x} vtable={:08X} slot2={:08X}",
                        self.epoch,
                        elf(base, vtable),
                        elf(base, target)
                    ),
                );
            }
            let callback = unsafe { std::mem::transmute::<usize, Release>(target) };
            unsafe { callback(object) };
        }
        anyhow::bail!("deferred release ring has no frame marker at epoch {}", self.epoch)
    }
}

/// Confirm the vptr and slot are readable and that slot 2 enters original
/// retail text (possibly through its installed entry detour). This validates
/// dispatch shape, not the class's GPU/resource lifetime contract.
fn release_slot_two(image: *mut u8, object: usize) -> Result<(usize, usize)> {
    use crate::startup_title_memory::read_title_memory;
    fn read_pointer(address: usize) -> Result<usize> {
        let mut bytes = [0; size_of::<usize>()];
        read_title_memory(address as *const u8, &mut bytes)?;
        Ok(usize::from_le_bytes(bytes))
    }
    let vtable = read_pointer(object)?;
    let slot = vtable.checked_add(0x10).ok_or_else(|| anyhow::anyhow!("invalid deferred release vptr"))?;
    let target = read_pointer(slot)?;
    // Retail ELF's executable PT_LOAD: [0, 0x08f692dc), mapped at PE +0x10000.
    ensure!(
        target
            .checked_sub(image as usize)
            .is_some_and(|rva| (0x10000
                ..sv_core::sym!("RetailExecutableLoadLastByte") + 0x10000 + 1)
                .contains(&rva)),
        "deferred release object {object:#x}, vtable {vtable:#x}, slot-2 target {target:#x} outside retail code"
    );
    Ok((vtable, target))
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
