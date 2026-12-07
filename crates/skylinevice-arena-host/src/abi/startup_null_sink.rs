//! Opt-in discovery null sink: a discovery aid, never a replacement.
//!
//! Many engine readers fault because a console-side initializer that the PC
//! runtime never runs left a pointer null. For discovery boots this module
//! lets startup continue past such readers and records who touches the
//! backing memory, which names the producer or consumer that still needs a
//! native owner.
//!
//! * `SKYLINEVICE_NULL_SINK=1` enables the general sink. `SKYLINEVICE_NULL_SINK_ENABLED`
//!   reads 1 and the survey debugger (`tools/title-startup/ps5-survey.js`)
//!   backs null-base faults with debuggee memory, writes the producing cell
//!   (a RIP-relative global or a struct field), and registers the block in
//!   the `SKYLINEVICE_NULL_SINKS` ring.
//! * `SKYLINEVICE_AGC_SINK=<agc-cells.tsv>` (optional, also works alone)
//!   backs every `sink=yes` row (`cell_elf`, `size_bytes`) with zeroed host
//!   memory at DLL initialisation.
//!
//! Every range is armed with `PAGE_GUARD`. A vectored handler records each
//! distinct (range, RIP) pair once; a reporter thread prints the records,
//! picks up newly registered ring entries and re-arms every range about once
//! per second so later accessor sites keep being recorded. Content written
//! into a sink is console-format data that nothing on PC consumes.
//!
//! Limits: a kernel-mode access to a guarded page (a buffer passed to a
//! syscall) fails that syscall with `STATUS_GUARD_PAGE_VIOLATION` instead of
//! raising an exception. Off by default; never part of a normal boot.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

const PE_SHIFT: usize = 0x10000;
const PAGE: usize = 0x1000;
const MAX_RANGES: usize = 512;
const MAX_TOUCHES: usize = 16384;
const SEEN_SLOTS: usize = 16384;
const SEEN_PROBES: usize = 64;
const STATUS_GUARD_PAGE_VIOLATION: u32 = 0x8000_0001;
const CONTINUE_EXECUTION: i32 = -1;
const CONTINUE_SEARCH: i32 = 0;

/// Ring capacity of `SKYLINEVICE_NULL_SINKS`.
pub const NULL_SINK_RING_ENTRIES: usize = 256;
/// `kind` values: TSV seed (cell is an ELF VA), RIP-relative global cell and
/// struct field (cell is the runtime address the debugger wrote).
pub const KIND_SEED: u64 = 0;
pub const KIND_GLOBAL: u64 = 1;
pub const KIND_FIELD: u64 = 2;

/// One debugger registration, 40 bytes: `{cell, base, len, site_elf, kind}`.
#[repr(C)]
pub struct NullSinkEntry {
    pub cell: AtomicU64,
    pub base: AtomicU64,
    pub len: AtomicU64,
    pub site_elf: AtomicU64,
    pub kind: AtomicU64,
}

impl NullSinkEntry {
    const ZERO: Self = Self {
        cell: AtomicU64::new(0),
        base: AtomicU64::new(0),
        len: AtomicU64::new(0),
        site_elf: AtomicU64::new(0),
        kind: AtomicU64::new(0),
    };
}

/// Layout the debugger writes: `count` at +0, entry `i` at `+8 + 40*i`.
/// Writers fill the entry first, then store `count = i + 1`.
#[repr(C)]
pub struct NullSinkRing {
    pub count: AtomicU64,
    pub entries: [NullSinkEntry; NULL_SINK_RING_ENTRIES],
}

impl NullSinkRing {
    pub const fn new() -> Self {
        Self { count: AtomicU64::new(0), entries: [NullSinkEntry::ZERO; NULL_SINK_RING_ENTRIES] }
    }
}

/// 1 when `SKYLINEVICE_NULL_SINK=1` armed the sink; the survey debugger reads it.
#[unsafe(no_mangle)]
pub static SKYLINEVICE_NULL_SINK_ENABLED: AtomicU32 = AtomicU32::new(0);

/// Debugger-written registration ring (see [`NullSinkRing`]).
#[unsafe(no_mangle)]
pub static SKYLINEVICE_NULL_SINKS: NullSinkRing = NullSinkRing::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Range {
    cell: usize,
    base: usize,
    len: usize,
    site_elf: usize,
    kind: u64,
}

// Range table: written only by DLL init and then the reporter thread, read by
// the handler. Entries are published before RANGE_COUNT and never modified.
static RANGE_COUNT: AtomicUsize = AtomicUsize::new(0);
static RANGE_CELL: [AtomicUsize; MAX_RANGES] = [const { AtomicUsize::new(0) }; MAX_RANGES];
static RANGE_BASE: [AtomicUsize; MAX_RANGES] = [const { AtomicUsize::new(0) }; MAX_RANGES];
static RANGE_LEN: [AtomicUsize; MAX_RANGES] = [const { AtomicUsize::new(0) }; MAX_RANGES];
static RANGE_SITE: [AtomicUsize; MAX_RANGES] = [const { AtomicUsize::new(0) }; MAX_RANGES];
static RANGE_KIND: [AtomicU64; MAX_RANGES] = [const { AtomicU64::new(0) }; MAX_RANGES];
static IMAGE: AtomicUsize = AtomicUsize::new(0);

// Fixed-size touch log written from the handler (no allocation, no locks).
static TOUCH_NEXT: AtomicUsize = AtomicUsize::new(0);
static TOUCH_DONE: [AtomicU32; MAX_TOUCHES] = [const { AtomicU32::new(0) }; MAX_TOUCHES];
static TOUCH_RANGE: [AtomicUsize; MAX_TOUCHES] = [const { AtomicUsize::new(0) }; MAX_TOUCHES];
static TOUCH_OFFSET: [AtomicUsize; MAX_TOUCHES] = [const { AtomicUsize::new(0) }; MAX_TOUCHES];
static TOUCH_RIP: [AtomicUsize; MAX_TOUCHES] = [const { AtomicUsize::new(0) }; MAX_TOUCHES];
static TOUCH_ACCESS: [AtomicUsize; MAX_TOUCHES] = [const { AtomicUsize::new(0) }; MAX_TOUCHES];
static TOUCH_TID: [AtomicU32; MAX_TOUCHES] = [const { AtomicU32::new(0) }; MAX_TOUCHES];
static TOUCH_DROPPED: AtomicUsize = AtomicUsize::new(0);

// Distinct (range, rip) set: open addressing, CAS insert, 0 = empty.
static SEEN: [AtomicU64; SEEN_SLOTS] = [const { AtomicU64::new(0) }; SEEN_SLOTS];

fn publish(range: Range) -> Option<usize> {
    let index = RANGE_COUNT.load(Ordering::Relaxed);
    if index >= MAX_RANGES || range.base == 0 || range.len == 0 {
        return None;
    }
    RANGE_CELL[index].store(range.cell, Ordering::Relaxed);
    RANGE_BASE[index].store(range.base, Ordering::Relaxed);
    RANGE_LEN[index].store(range.len, Ordering::Relaxed);
    RANGE_SITE[index].store(range.site_elf, Ordering::Relaxed);
    RANGE_KIND[index].store(range.kind, Ordering::Relaxed);
    RANGE_COUNT.store(index + 1, Ordering::Release);
    Some(index)
}

fn range(index: usize) -> Range {
    Range {
        cell: RANGE_CELL[index].load(Ordering::Relaxed),
        base: RANGE_BASE[index].load(Ordering::Relaxed),
        len: RANGE_LEN[index].load(Ordering::Relaxed),
        site_elf: RANGE_SITE[index].load(Ordering::Relaxed),
        kind: RANGE_KIND[index].load(Ordering::Relaxed),
    }
}

/// Returns the index of the published range containing `address`.
fn find_range(address: usize) -> Option<usize> {
    let count = RANGE_COUNT.load(Ordering::Acquire);
    (0..count).find(|&index| {
        let base = RANGE_BASE[index].load(Ordering::Relaxed);
        address >= base && address - base < RANGE_LEN[index].load(Ordering::Relaxed)
    })
}

fn seen_key(range: usize, rip: usize) -> u64 {
    ((range as u64 + 1) << 48) | (rip as u64 & 0xFFFF_FFFF_FFFF)
}

/// True exactly once per key; bounded probing, lock-free. A full table
/// reports false so the handler stops logging rather than spinning.
fn first_sighting(key: u64) -> bool {
    let mut slot = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 50) as usize % SEEN_SLOTS;
    for _ in 0..SEEN_PROBES {
        match SEEN[slot].compare_exchange(0, key, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return true,
            Err(existing) if existing == key => return false,
            Err(_) => slot = (slot + 1) % SEEN_SLOTS,
        }
    }
    false
}

/// New, well-formed ring entries in `[*taken, count)`; advances `*taken`.
fn take_ring(ring: &NullSinkRing, taken: &mut usize) -> Vec<Range> {
    let count = (ring.count.load(Ordering::Acquire) as usize).min(NULL_SINK_RING_ENTRIES);
    let mut out = Vec::new();
    while *taken < count {
        let entry = &ring.entries[*taken];
        *taken += 1;
        let range = Range {
            cell: entry.cell.load(Ordering::Relaxed) as usize,
            base: entry.base.load(Ordering::Relaxed) as usize,
            len: entry.len.load(Ordering::Relaxed) as usize,
            site_elf: entry.site_elf.load(Ordering::Relaxed) as usize,
            kind: entry.kind.load(Ordering::Relaxed),
        };
        if range.base != 0 && range.len != 0 {
            out.push(range);
        }
    }
    out
}

#[used]
#[unsafe(link_section = ".CRT$XCU")]
static INSTALL: extern "C" fn() = install;

extern "C" fn install() {
    let general = std::env::var("SKYLINEVICE_NULL_SINK").is_ok_and(|v| v.trim() == "1");
    let tsv = std::env::var_os("SKYLINEVICE_AGC_SINK");
    if !general && tsv.is_none() {
        return;
    }
    // SAFETY: GetModuleHandleW(null) is the title executable.
    let image = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    IMAGE.store(image, Ordering::Relaxed);
    let mut armed = Vec::new();
    if let Some(path) = tsv {
        match std::fs::read_to_string(&path) {
            Ok(text) => armed = seed(image, &parse(&text)),
            Err(error) => eprintln!("SkylineVice null sink: cannot read {}: {error}", path.to_string_lossy()),
        }
    }
    if !general && RANGE_COUNT.load(Ordering::Acquire) == 0 {
        return;
    }
    // SAFETY: handler is a plain function with the documented signature.
    unsafe { AddVectoredExceptionHandler(1, handler) };
    let _ = std::thread::Builder::new().name("sv-null-sink".into()).spawn(report);
    if general {
        SKYLINEVICE_NULL_SINK_ENABLED.store(1, Ordering::Release);
    }
    eprintln!(
        "SkylineVice null sink armed (discovery only, debugger sinks {}): {} seeded cells {}",
        if general { "on" } else { "off" },
        armed.len(),
        armed.join(" ")
    );
}

/// `VirtualAlloc` blocks start on the 64 KiB allocation granularity.
const ALLOC_GRANULARITY: usize = 0x10000;

fn seed(image: usize, rows: &[SeedRow]) -> Vec<String> {
    // SAFETY: `image` is the mapped title PE.
    let image_len = unsafe { size_of_image(image) };
    let mut armed = Vec::new();
    for &SeedRow { cell, size, align } in rows {
        if align > ALLOC_GRANULARITY {
            eprintln!("SkylineVice null sink: skipped cell {cell:08X} (align {align:#x} exceeds allocation granularity)");
            continue;
        }
        let slot = image + PE_SHIFT + cell;
        if cell + PE_SHIFT + 8 > image_len || RANGE_COUNT.load(Ordering::Relaxed) >= MAX_RANGES {
            eprintln!("SkylineVice null sink: skipped cell {cell:08X} (outside image or range table full)");
            continue;
        }
        // SAFETY: `slot` lies inside the mapped title image (checked above).
        let current = unsafe { (slot as *const usize).read_volatile() };
        if current != 0 {
            eprintln!("SkylineVice null sink: cell {cell:08X} already holds {current:#x}; left untouched");
            continue;
        }
        let len = size.div_ceil(PAGE).max(1) * PAGE;
        // SAFETY: fresh private allocation; PAGE_GUARD is cleared per page on touch.
        let base = unsafe {
            VirtualAlloc(std::ptr::null_mut(), len, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE | PAGE_GUARD)
        } as usize;
        if base == 0 {
            eprintln!("SkylineVice null sink: allocation of {len:#x} bytes for {cell:08X} failed");
            continue;
        }
        publish(Range { cell, base, len, site_elf: 0, kind: KIND_SEED });
        // SAFETY: the cell is a pointer-sized title global the skipped initializer would publish.
        unsafe { (slot as *mut usize).write_volatile(base) };
        armed.push(format!("{cell:08X}:{len:#x}"));
    }
    armed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SeedRow {
    cell: usize,
    size: usize,
    align: usize,
}

/// Hex with or without `0x`/`0X` and leading zeros (`E3BF120`, `0E3BF120`).
fn parse_hex(raw: &str) -> Option<usize> {
    let raw = raw.trim();
    let digits = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")).unwrap_or(raw);
    if digits.is_empty() {
        return None;
    }
    usize::from_str_radix(digits, 16).ok()
}

/// `0x`-prefixed hex or plain decimal.
fn parse_size(raw: &str) -> Option<usize> {
    let raw = raw.trim();
    if raw.starts_with("0x") || raw.starts_with("0X") { parse_hex(raw) } else { raw.parse().ok() }
}

/// Rows marked `sink=yes` with a positive size. `align` is optional (default
/// 8) and must be a power of two; rows with a malformed align are dropped.
fn parse(text: &str) -> Vec<SeedRow> {
    let mut lines = text.lines();
    let Some(header) = lines.next() else { return Vec::new() };
    let cols: Vec<&str> = header.split('\t').collect();
    let find = |name: &str| cols.iter().position(|c| c.trim() == name);
    let align_col = find("align");
    let (Some(cell), Some(size), Some(sink)) = (find("cell_elf"), find("size_bytes"), find("sink")) else {
        eprintln!("SkylineVice null sink: TSV needs cell_elf, size_bytes and sink columns");
        return Vec::new();
    };
    lines
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.get(sink)?.trim() != "yes" {
                return None;
            }
            let cell = parse_hex(f.get(cell)?)?;
            let size = parse_size(f.get(size)?)?;
            let align = match align_col.and_then(|c| f.get(c)).map(|a| a.trim()) {
                None | Some("") | Some("-") => 8,
                Some(raw) => parse_size(raw)?,
            };
            (size > 0 && align.is_power_of_two()).then_some(SeedRow { cell, size, align })
        })
        .collect()
}

unsafe extern "system" fn handler(info: *mut ExceptionPointers) -> i32 {
    // SAFETY: the OS passes valid exception pointers.
    let record = unsafe { &*(*info).record };
    if record.code != STATUS_GUARD_PAGE_VIOLATION || record.parameters < 2 {
        return CONTINUE_SEARCH;
    }
    let address = record.information[1];
    let Some(index) = find_range(address) else { return CONTINUE_SEARCH };
    if first_sighting(seen_key(index, record.address)) {
        let slot = TOUCH_NEXT.fetch_add(1, Ordering::Relaxed);
        if slot < MAX_TOUCHES {
            TOUCH_RANGE[slot].store(index, Ordering::Relaxed);
            TOUCH_OFFSET[slot].store(address - RANGE_BASE[index].load(Ordering::Relaxed), Ordering::Relaxed);
            TOUCH_RIP[slot].store(record.address, Ordering::Relaxed);
            TOUCH_ACCESS[slot].store(record.information[0], Ordering::Relaxed);
            // SAFETY: plain kernel32 query.
            TOUCH_TID[slot].store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
            TOUCH_DONE[slot].store(1, Ordering::Release);
        } else {
            TOUCH_DROPPED.fetch_add(1, Ordering::Relaxed);
        }
    }
    // The OS already cleared PAGE_GUARD on this page; retry the access.
    CONTINUE_EXECUTION
}

fn elf_label(image: usize, address: usize) -> String {
    let rva = address.wrapping_sub(image);
    if address >= image && rva >= PE_SHIFT && rva < 0x2000_0000 {
        format!("ELF {:08X}", rva - PE_SHIFT)
    } else {
        format!("host {address:#x}")
    }
}

fn cell_label(image: usize, range: &Range) -> String {
    match range.kind {
        KIND_SEED => format!("{:08X}", range.cell),
        KIND_GLOBAL => match elf_label(image, range.cell) {
            label if label.starts_with("ELF ") => label[4..].to_string(),
            label => label,
        },
        _ => format!("field@{:#x}", range.cell),
    }
}

fn arm(range: &Range) -> bool {
    let mut old = 0u32;
    // SAFETY: the range is a committed private block owned by the sink.
    unsafe { VirtualProtect(range.base as *mut _, range.len, PAGE_READWRITE | PAGE_GUARD, &mut old) != 0 }
}

fn report() {
    let image = IMAGE.load(Ordering::Relaxed);
    let mut next = 0;
    let mut taken = 0;
    let mut ticks = 0u32;
    let mut dropped_reported = 0;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(250));
        for new in take_ring(&SKYLINEVICE_NULL_SINKS, &mut taken) {
            match publish(new) {
                Some(index) => {
                    let ok = arm(&new);
                    eprintln!(
                        "SkylineVice null sink registered #{index}: cell {} kind {} block {:#x}+{:#x} site ELF {:08X}{}",
                        cell_label(image, &new),
                        match new.kind { KIND_GLOBAL => "global", KIND_FIELD => "field", _ => "seed" },
                        new.base,
                        new.len,
                        new.site_elf,
                        if ok { "" } else { " (guard failed)" }
                    );
                }
                None => eprintln!("SkylineVice null sink: range table full; block {:#x} unguarded", new.base),
            }
        }
        while next < MAX_TOUCHES && TOUCH_DONE[next].load(Ordering::Acquire) == 1 {
            let index = TOUCH_RANGE[next].load(Ordering::Relaxed);
            let r = range(index);
            eprintln!(
                "SkylineVice null sink touch: cell {} (+{:#x}) {} at {} tid {}",
                cell_label(image, &r),
                TOUCH_OFFSET[next].load(Ordering::Relaxed),
                match TOUCH_ACCESS[next].load(Ordering::Relaxed) { 0 => "read", 1 => "write", _ => "execute" },
                elf_label(image, TOUCH_RIP[next].load(Ordering::Relaxed)),
                TOUCH_TID[next].load(Ordering::Relaxed)
            );
            next += 1;
        }
        let dropped = TOUCH_DROPPED.load(Ordering::Relaxed);
        if dropped != dropped_reported {
            eprintln!("SkylineVice null sink: touch log full, {dropped} distinct touches dropped");
            dropped_reported = dropped;
        }
        ticks += 1;
        if ticks % 4 == 0 {
            for index in 0..RANGE_COUNT.load(Ordering::Acquire) {
                arm(&range(index));
            }
        }
    }
}

/// `SizeOfImage` from the PE optional header.
unsafe fn size_of_image(image: usize) -> usize {
    // SAFETY: `image` is a mapped PE module.
    unsafe {
        let nt = image + (((image + 0x3c) as *const u32).read_unaligned() as usize);
        ((nt + 0x50) as *const u32).read_unaligned() as usize
    }
}

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    nested: *mut ExceptionRecord,
    address: usize,
    parameters: u32,
    information: [usize; 15],
}

#[repr(C)]
struct ExceptionPointers {
    record: *mut ExceptionRecord,
    context: *mut core::ffi::c_void,
}

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_GUARD: u32 = 0x100;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut core::ffi::c_void;
    fn VirtualAlloc(address: *mut core::ffi::c_void, size: usize, kind: u32, protect: u32) -> *mut core::ffi::c_void;
    fn VirtualProtect(address: *mut core::ffi::c_void, size: usize, protect: u32, old: *mut u32) -> i32;
    fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32) -> *mut core::ffi::c_void;
    fn GetCurrentThreadId() -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_sink_rows_with_sizes() {
        let tsv = "cell_elf\tsize_bytes\talign\tsink\n0E3BF118\t0x200\t8\tyes\n0E3BECD0\t0x800\t16\tno\n0E3BF120\t384\t8\tyes\n0E7911A0\t-\t8\tyes\n";
        let row = |cell, size, align| SeedRow { cell, size, align };
        assert_eq!(parse(tsv), vec![row(0x0E3B_F118, 0x200, 8), row(0x0E3B_F120, 384, 8)]);
        assert!(parse("cell_elf\tsink\n0E3BF118\tyes\n").is_empty());
    }

    /// Header and sink rows of target/wk-r68-agcsink/agc-cells.tsv (CRLF),
    /// plus 7-digit cells, an uppercase prefix and a malformed align.
    #[test]
    fn parses_agc_census_tsv() {
        let tsv = "cell_elf\tsize_bytes\talign\tkind\tcontent\tnative_owner\tsink\treaders\tnote\r\n\
0E3BF118\t0x200\t0x80\tpointer to allocated block\tGPU memory: EOP label lanes\tsv-frame\tno\tWaitForRendererStamp\tvtbl[0]\r\n\
0E3BF120\t0x180\t0x80\tpointer to allocated block\tdescriptor records\t-\tyes\tInitializeChildAggregateLaneRecord\talloc 851A144\r\n\
0E3BF138\t0x88\t0x4\tpointer to allocated block\tCPU-templated\t-\tyes\t-\t-\r\n\
0E3BEE18\t0x700\t0x80\tpointer to allocated block\tGPU label banks\t-\tyes\t-\t-\r\n\
E3BF140\t0X40\t\tpointer\t-\t-\tyes\t-\t-\r\n\
E3BF148\t64\t0x30\tpointer\t-\t-\tyes\t-\t-\r\n";
        let row = |cell, size, align| SeedRow { cell, size, align };
        assert_eq!(
            parse(tsv),
            vec![
                row(0x0E3B_F120, 0x180, 0x80),
                row(0x0E3B_F138, 0x88, 0x4),
                row(0x0E3B_EE18, 0x700, 0x80),
                row(0x0E3B_F140, 0x40, 8),
            ]
        );
        assert_eq!(parse_hex("E3BF120"), Some(0x0E3B_F120));
        assert_eq!(parse_hex("0x"), None);
    }

    #[test]
    fn ring_layout_matches_debugger_offsets() {
        assert_eq!(std::mem::size_of::<NullSinkEntry>(), 40);
        assert_eq!(std::mem::offset_of!(NullSinkRing, entries), 8);
        assert_eq!(std::mem::size_of::<NullSinkRing>(), 8 + 40 * NULL_SINK_RING_ENTRIES);
    }

    #[test]
    fn ring_registration_publishes_new_entries_once() {
        let ring = NullSinkRing::new();
        let mut taken = 0;
        assert!(take_ring(&ring, &mut taken).is_empty());
        let fill = |i: usize, cell: u64, base: u64, len: u64, kind: u64| {
            let e = &ring.entries[i];
            e.cell.store(cell, Ordering::Relaxed);
            e.base.store(base, Ordering::Relaxed);
            e.len.store(len, Ordering::Relaxed);
            e.site_elf.store(0x14C_A5DB, Ordering::Relaxed);
            e.kind.store(kind, Ordering::Relaxed);
        };
        fill(0, 0x1000, 0x7000_0000, 0x10_0000, KIND_GLOBAL);
        fill(1, 0x2000, 0, 0x1000, KIND_FIELD); // malformed: skipped
        fill(2, 0x3000, 0x7100_0000, 0x1000, KIND_FIELD);
        ring.count.store(2, Ordering::Release);
        let first = take_ring(&ring, &mut taken);
        assert_eq!(first.len(), 1);
        assert_eq!(taken, 2);
        ring.count.store(3, Ordering::Release);
        let second = take_ring(&ring, &mut taken);
        assert_eq!(second, vec![Range { cell: 0x3000, base: 0x7100_0000, len: 0x1000, site_elf: 0x14C_A5DB, kind: KIND_FIELD }]);
        ring.count.store(u64::MAX, Ordering::Release); // clamps to capacity
        assert!(take_ring(&ring, &mut taken).iter().all(|r| r.base != 0));
        assert_eq!(taken, NULL_SINK_RING_ENTRIES);

        // Publish and find within the global range table.
        let index = publish(first[0]).unwrap();
        assert_eq!(find_range(0x7000_0000 + 0xFFFF), Some(index));
        assert_eq!(find_range(0x7000_0000 + 0x10_0000), None);
        assert_eq!(range(index), first[0]);
        assert!(publish(Range { base: 0, ..first[0] }).is_none());
    }

    #[test]
    fn distinct_range_rip_pairs_are_seen_once() {
        let a = seen_key(3, 0x7FF6_1234_5678);
        let b = seen_key(4, 0x7FF6_1234_5678);
        assert_ne!(a, b);
        assert!(first_sighting(a));
        assert!(!first_sighting(a));
        assert!(first_sighting(b));
    }
}
