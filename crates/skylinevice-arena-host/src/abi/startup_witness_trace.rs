//! Round-25 witness trace (diagnostic only, package r25-w1).
//!
//! Off unless `SKYLINEVICE_TRACE_WITNESS=1`. When on, native owners print one
//! line per first-seen key in the format of `tools/boot/r25-witness.cdb`:
//!
//! `R25W pkg=<r24 package> site=<ELF VA> tag=<name> k=v ...`
//!
//! `tools/boot/r25_witness_parse.py` joins these lines with the CDB witness
//! lines by `(pkg, site)`. Nothing here changes an owner's decision; each call
//! site checks [`enabled`] first, so the normal frame path pays one relaxed
//! load. Lines are formatted before the single write so that concurrent
//! stderr writers (providers, CDB) cannot split them.
use std::cell::Cell;
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use sv_frame::startup_frame_commands::FrameGeneration;

/// First N calls across all title threads, without locking or growing a set.
/// Once the budget is used, sampling costs only relaxed loads.
pub(crate) fn sample(counter: &AtomicU32, limit: u32) -> Option<u32> {
    if !enabled() || counter.load(Ordering::Relaxed) >= limit {
        return None;
    }
    counter
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            (n < limit).then_some(n + 1)
        })
        .ok()
        .map(|n| n + 1)
}

/// Match the OS thread ID printed by CDB, not Rust's logical ThreadId.
#[cfg(windows)]
pub(crate) fn tid() -> u32 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    unsafe { GetCurrentThreadId() }
}

/// Native begin decision, before the stock success tail (not the outer AL).
/// Safety: `image` must be the same mapped retail image admitted by frame begin.
pub(crate) unsafe fn regular_begin(image: *const u8, status: i32) {
    static READY: AtomicU32 = AtomicU32::new(0);
    static BUSY: AtomicU32 = AtomicU32::new(0);
    static REFUSED: AtomicU32 = AtomicU32::new(0);
    // Preserve the first rare busy/refused input even after many successful frames.
    let (counter, budget) = match status {
        1 => (&READY, 24),
        0 => (&BUSY, 8),
        _ => (&REFUSED, 4),
    };
    let Some(hit) = sample(counter, budget) else {
        return;
    };
    let tid = tid();
    // A hard error traps in the thunk; it never produces an outer AL result.
    // The attach supplies the fixed retail image even on that path.
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    emit(
        "g2",
        0x0113_C928,
        "regular_begin_result",
        format_args!(
            "tid={tid:x} hit={hit:x} phase=owner_return status={status} sample_limit={budget} requested_epoch={} title_slot={} w7BBAAC={:x} w7BB960={:x} w3BEB40={:x} w3B5328={:x} w3B532C={:x} w3B5360={:x} w3BD3D8={:x} w3BD3DC={:x}",
            word(0x0e7c_b964),
            word(0x0e7c_b968),
            word(0x0e7c_baac),
            word(0x0e7c_b960),
            word(0x0e3c_eb40),
            word(0x0e3c_5328),
            word(0x0e3c_532c),
            word(0x0e3c_5360),
            word(0x0e3c_d3d8),
            word(0x0e3c_d3dc),
        ),
    );
}

/// Report first pending and eventual completion for the same recording receipt.
/// No extra Vulkan query or poll delay; repeated misses only bump a TLS counter.
pub(crate) fn regular_predecessor_poll(epoch: u32, key: FrameGeneration, complete: bool) {
    if !enabled() {
        return;
    }
    thread_local! {
        static PENDING: Cell<Option<(FrameGeneration, Instant, u32)>> = const { Cell::new(None) };
    }
    let event = PENDING.with(|pending| match (pending.take(), complete) {
        (Some((previous, since, polls)), true) if previous == key => {
            Some(("retired", polls, since.elapsed().as_micros()))
        }
        (_, true) => None,
        (Some((previous, since, polls)), false) if previous == key => {
            pending.set(Some((key, since, polls.saturating_add(1))));
            None
        }
        (_, false) => {
            pending.set(Some((key, Instant::now(), 1)));
            Some(("pending", 1, 0))
        }
    });
    if let Some((result, busy_polls, observed_wait_us)) = event {
        let tid = tid();
        emit(
            "t2",
            0x0198_86AF,
            "regular_predecessor_fence",
            format_args!(
                "tid={tid:x} requested_epoch={epoch} predecessor_epoch={} bank={} generation={} result={result} busy_polls={busy_polls} observed_wait_us={observed_wait_us}",
                key.epoch(), key.slot(), key.generation(),
            ),
        );
    }
}

pub(crate) fn heap_slab_claim(hint: usize, bytes: usize, kind: u32) -> Option<(u32, u32)> {
    static SAMPLES: AtomicU32 = AtomicU32::new(0);
    let hit = sample(&SAMPLES, 16)?;
    let tid = tid();
    emit(
        "g14",
        0x0847_EC62,
        "heap_slab_claim",
        format_args!("tid={tid:x} hit={hit:x} rbx={bytes:016x} r14d={kind:x} qAAF1C00={hint:016x}"),
    );
    Some((hit, tid))
}

/// The widened return-chain guard already proved the legacy receiver was null.
/// The old debugger `caller` was RSP[0], a spill, not a return address.
pub(crate) fn ordered_viewport(
    image: usize,
    parent_return: usize,
    receiver: usize,
    descriptor: usize,
) {
    static SAMPLES: AtomicU32 = AtomicU32::new(0);
    let Some(hit) = sample(&SAMPLES, 2) else {
        return;
    };
    let tid = tid();
    let parent_rva = parent_return - image;
    emit(
        "g10",
        0x0051_2C2A,
        "ordered_viewport",
        format_args!(
            "tid={tid:x} hit={hit:x} rcx=0 parent_rva={parent_rva:x} receiver={receiver:016x} descriptor={descriptor:016x}"
        ),
    );
}

/// Upper bound on distinct keys remembered per tag.
const KEYS_PER_TAG: usize = 256;

static STATE: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 off, 2 on
static SEEN: Mutex<Option<HashMap<&'static str, Vec<u64>>>> = Mutex::new(None);

/// True when `SKYLINEVICE_TRACE_WITNESS=1` (read once).
#[inline]
pub(crate) fn enabled() -> bool {
    match STATE.load(Ordering::Relaxed) {
        2 => true,
        1 => false,
        _ => {
            let on = std::env::var_os("SKYLINEVICE_TRACE_WITNESS").is_some_and(|v| v == "1");
            STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
    }
}

/// True the first time `(tag, key)` is seen, while fewer than
/// [`KEYS_PER_TAG`] keys are remembered for `tag`.
pub(crate) fn first(tag: &'static str, key: u64) -> bool {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let keys = seen
        .get_or_insert_with(HashMap::new)
        .entry(tag)
        .or_default();
    if keys.len() >= KEYS_PER_TAG || keys.contains(&key) {
        return false;
    }
    keys.push(key);
    true
}

/// Stable 64-bit key for a `Debug` value (FNV-1a over its text).
pub(crate) fn key_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Emit one witness line. `site` is an ELF VA (0 for owner-level rows).
pub(crate) fn emit(pkg: &str, site: u32, tag: &str, fields: std::fmt::Arguments<'_>) {
    let line = format!("R25W pkg={pkg} site={site:08X} tag={tag} src=native {fields}\n");
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// Convert an absolute guest address to an ELF VA (PE RVA - 0x10000), or 0
/// when it is outside the first 4 GiB of the image.
pub(crate) fn elf_va(image: usize, address: usize) -> u32 {
    address
        .checked_sub(image + 0x10000)
        .filter(|&va| va < 0x1_0000_0000)
        .map_or(0, |va| va as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_is_once_per_key_and_bounded() {
        assert!(first("unit-a", 1));
        assert!(!first("unit-a", 1));
        assert!(first("unit-a", 2));
        for k in 3..(KEYS_PER_TAG as u64 + 10) {
            first("unit-b", k);
        }
        assert!(!first("unit-b", 100_000));
    }

    #[test]
    fn elf_va_is_relative_to_the_elf_base() {
        assert_eq!(
            elf_va(0x1_4000_0000, 0x1_4001_0000 + 0x0113_C928),
            0x0113_C928
        );
        assert_eq!(elf_va(0x1_4000_0000, 0x1000), 0);
    }
}
