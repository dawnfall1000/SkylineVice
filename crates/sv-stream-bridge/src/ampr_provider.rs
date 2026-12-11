//! Native libSceAmpr provider for the title (r152).
//!
//! The title's streaming allocator, its AppApr lanes and every recorder of
//! residency and read commands are stock title code. Under that code this
//! module serves the console boundary: the AMPR virtual range, AMM and APR
//! command buffers, their counters and submissions, residency (commit and
//! decommit inside one reserved window) and APR file reads (native overlapped
//! I/O on a bounded IOCP).
//!
//! Reference for the ABI, argument meaning, return codes, counter semantics
//! and the ordering between an AMM buffer and the APR buffer that waits on
//! its counter: KytyPS5 `src/libs/libAmpr.cpp` (pinned d3e3251 + patches).
//! Storage and I/O are ours. File identity and path resolution stay with the
//! executing base (see [`AprFiles`]).
//!
//! No unified-memory behaviour: the window is ordinary process memory that
//! residency commands commit and decommit. Native GPU consumers copy or
//! upload from committed pages at their title hooks.

use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadDestination, ReadOutcome, RequestId};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// SCE kernel error codes the reference returns (`libs/errno.h`).
pub mod err {
    pub const OK: i32 = 0;
    pub const EPERM: i32 = 0x8002_0001_u32 as i32;
    pub const ENOENT: i32 = 0x8002_0002_u32 as i32;
    pub const ESRCH: i32 = 0x8002_0003_u32 as i32;
    pub const EIO: i32 = 0x8002_0005_u32 as i32;
    pub const ENOMEM: i32 = 0x8002_000C_u32 as i32;
    pub const EFAULT: i32 = 0x8002_000E_u32 as i32;
    pub const EBUSY: i32 = 0x8002_0010_u32 as i32;
    pub const EINVAL: i32 = 0x8002_0016_u32 as i32;
}

/// The title's AMPR span (`[base, base + 0x617000000)`, range tests at
/// 00095AFD / 000C73CE / 002ED3CA).
pub const LOGICAL_BYTES: u64 = 0x6_1700_0000;
/// The window base is aligned to the largest power of two below the span (2^34).
pub const WINDOW_ALIGNMENT: u64 = 1 << (63 - LOGICAL_BYTES.leading_zeros());
/// The title's GiveDirectMemory size argument at 085443C3.
pub const RETAIL_CONTRIBUTION_BYTES: u64 = 0x1_85C0_0000;
/// AMM page (reference `AMM_PAGE_SIZE`, `IsAmmMemoryRange`).
pub const AMM_PAGE: u64 = 0x4000;

// Command buffer object (reference COMMAND_BUFFER_*).
const CB_TYPE: u64 = 0x00;
const CB_OFFSET: u64 = 0x04;
const CB_NUM: u64 = 0x08;
const CB_SIZE: u64 = 0x0c;
const CB_DATA: u64 = 0x10;
const CB_HEADER: u64 = 0x18;
const APR_MAP_STATE: u64 = 0x18;
const APR_SG_STATE: u64 = 0x20;
const CB_SIZE_MAX: u32 = 64 * 1024 * 1024;
const APR_TYPE_GATHER_SCATTER_VALID: u32 = 0x0001_0000;
const APR_TYPE_MAP_ACTIVE: u32 = 0x0002_0000;
const APR_MAX_READ_LENGTH: u64 = 0x1_0000_0000;
const APR_MAX_FILE_OFFSET: u64 = 0x100_0000_0000;
const APR_MAX_APP_ADDRESS: u64 = 0xf000_0000_0000;
const AMM_MAP_AS_PRT_RECORD: u64 = 0x0c;

/// IOCP bounds and the largest single overlapped request of a split read.
const IOCP_MAX_REQUESTS: usize = 64;
const IOCP_MAX_BYTES: usize = 256 * 1024 * 1024;
const READ_CHUNK: u64 = 16 * 1024 * 1024;

// ---------------------------------------------------------------- host memory

#[repr(C)]
struct MemoryBasicInformation {
    base_address: *mut c_void,
    allocation_base: *mut c_void,
    allocation_protect: u32,
    partition_id: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_DECOMMIT: u32 = 0x4000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
const PAGE_GUARD: u32 = 0x100;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualAlloc(address: *mut c_void, bytes: usize, kind: u32, protect: u32) -> *mut c_void;
    fn VirtualFree(address: *mut c_void, bytes: usize, kind: u32) -> i32;
    fn VirtualQuery(address: *const c_void, info: *mut MemoryBasicInformation, length: usize) -> usize;
    fn GetLastError() -> u32;
}

/// Committed, writable host memory for the whole span (the reference's
/// `IsValidGuestRange(.., write)`).
///
/// VirtualQuery derives `RegionSize` by walking page-table state from the queried page to the
/// end of the region, so on a multi-GiB guest heap each call costs milliseconds; the AMPR
/// command path validates every command-buffer header, which put whole seconds of VirtualQuery
/// on the render thread during world streaming (boot r401b samples). Positive answers are
/// therefore remembered per 64 KiB granule. Granules only ever leave the cache through
/// [`forget_writable`], which the window's decommit calls; guest heap granules handed to the
/// title stay committed for the process lifetime (the base never decommits title heap).
pub fn writable(address: u64, bytes: u64) -> bool {
    if address == 0 || address.checked_add(bytes).is_none() {
        return false;
    }
    let end = address + bytes;
    let first = address >> GRANULE_SHIFT;
    let last = (end - 1) >> GRANULE_SHIFT;
    if let Ok(known) = WRITABLE_GRANULES.lock() {
        if (first..=last).all(|g| known.contains(&g)) {
            return true;
        }
    }
    if !query_writable(address, end) {
        return false;
    }
    if let Ok(mut known) = WRITABLE_GRANULES.lock() {
        if known.len() > (1 << 20) {
            known.clear();
        }
        // Only granules the queried span covered completely are known to be writable.
        let full_first = (address + GRANULE - 1) >> GRANULE_SHIFT;
        let full_last_excl = end >> GRANULE_SHIFT;
        for g in full_first..full_last_excl {
            known.insert(g);
        }
        // A partially covered granule is remembered only if the whole granule checks out.
        for g in [first, last] {
            if !known.contains(&g) && query_writable(g << GRANULE_SHIFT, (g + 1) << GRANULE_SHIFT) {
                known.insert(g);
            }
        }
    }
    true
}

const GRANULE_SHIFT: u32 = 16;
const GRANULE: u64 = 1 << GRANULE_SHIFT;
static WRITABLE_GRANULES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<u64>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashSet::new()));

/// Drop cached writability for `[address, address + bytes)` (called before a decommit).
pub fn forget_writable(address: u64, bytes: u64) {
    if bytes == 0 {
        return;
    }
    if let Ok(mut known) = WRITABLE_GRANULES.lock() {
        for g in (address >> GRANULE_SHIFT)..=((address + bytes - 1) >> GRANULE_SHIFT) {
            known.remove(&g);
        }
    }
}

fn query_writable(address: u64, end: u64) -> bool {
    let mut at = address;
    while at < end {
        let mut info = std::mem::MaybeUninit::<MemoryBasicInformation>::zeroed();
        let got = unsafe {
            VirtualQuery(at as *const c_void, info.as_mut_ptr(), size_of::<MemoryBasicInformation>())
        };
        if got == 0 {
            return false;
        }
        let info = unsafe { info.assume_init() };
        let protect = info.protect & 0xff;
        if info.state != MEM_COMMIT
            || info.protect & PAGE_GUARD != 0
            || !matches!(protect, PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
        {
            return false;
        }
        let region_end = (info.base_address as u64).saturating_add(info.region_size as u64);
        if region_end <= at {
            return false;
        }
        at = region_end;
    }
    true
}

unsafe fn read_u32(address: u64) -> u32 {
    unsafe { (address as *const u32).read_unaligned() }
}
unsafe fn read_u64(address: u64) -> u64 {
    unsafe { (address as *const u64).read_unaligned() }
}
unsafe fn write_u32(address: u64, value: u32) {
    unsafe { (address as *mut u32).write_unaligned(value) }
}
unsafe fn write_u64(address: u64, value: u64) {
    unsafe { (address as *mut u64).write_unaligned(value) }
}

/// The single reserved AMPR window. Residency commits and decommits AMM
/// pages inside it; the reservation itself costs address space only.
pub struct Window {
    allocation: usize,
    base: u64,
    /// One bit per AMM page: committed.
    committed: Vec<u64>,
    committed_bytes: u64,
}

// The reservation is owned by its provider; access is serialized by its mutex.
unsafe impl Send for Window {}

impl Window {
    /// Reserve `LOGICAL_BYTES` at a `WINDOW_ALIGNMENT`-aligned base
    /// (over-reserved; the slack is never committed).
    pub fn reserve() -> Result<Self, u32> {
        let reserve_bytes = (LOGICAL_BYTES + WINDOW_ALIGNMENT - 0x1_0000) as usize;
        let allocation = unsafe { VirtualAlloc(std::ptr::null_mut(), reserve_bytes, MEM_RESERVE, PAGE_NOACCESS) };
        if allocation.is_null() {
            return Err(unsafe { GetLastError() });
        }
        let start = allocation as u64;
        let base = start.div_ceil(WINDOW_ALIGNMENT) * WINDOW_ALIGNMENT;
        debug_assert!(base - start + LOGICAL_BYTES <= reserve_bytes as u64);
        let pages = (LOGICAL_BYTES / AMM_PAGE) as usize;
        Ok(Self {
            allocation: allocation as usize,
            base,
            committed: vec![0; pages.div_ceil(64)],
            committed_bytes: 0,
        })
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn end(&self) -> u64 {
        self.base + LOGICAL_BYTES
    }

    pub fn committed_bytes(&self) -> u64 {
        self.committed_bytes
    }

    /// AMM-page aligned, nonempty and inside the window (the reference's
    /// `IsAmmMemoryRange` over our window).
    pub fn contains(&self, va: u64, size: u64) -> bool {
        size != 0
            && (va | size) & (AMM_PAGE - 1) == 0
            && va >= self.base
            && va < self.end()
            && size <= self.end() - va
    }

    fn page(&self, va: u64) -> usize {
        ((va - self.base) / AMM_PAGE) as usize
    }

    pub fn is_committed(&self, va: u64) -> bool {
        if va < self.base || va >= self.end() {
            return false;
        }
        let page = self.page(va);
        self.committed[page / 64] & (1 << (page % 64)) != 0
    }

    fn set(&mut self, page: usize, on: bool) {
        let bit = 1u64 << (page % 64);
        if on {
            self.committed[page / 64] |= bit;
        } else {
            self.committed[page / 64] &= !bit;
        }
    }

    /// Runs `[first, last)` of pages in the range whose state is `committed`.
    fn runs(&self, va: u64, size: u64, committed: bool) -> Vec<(usize, usize)> {
        let first = self.page(va);
        let last = first + (size / AMM_PAGE) as usize;
        let mut runs = Vec::new();
        let mut page = first;
        while page < last {
            let word = self.committed[page / 64];
            // Skip whole words in the wrong state.
            if page % 64 == 0 && page + 64 <= last && (word == 0 || word == u64::MAX) && (word != 0) != committed {
                page += 64;
                continue;
            }
            let on = word & (1 << (page % 64)) != 0;
            if on != committed {
                page += 1;
                continue;
            }
            let start = page;
            while page < last && (self.committed[page / 64] & (1 << (page % 64)) != 0) == committed {
                page += 1;
            }
            runs.push((start, page));
        }
        runs
    }

    /// AllocatePaForPrt: commit every unbacked page read/write. Fresh pages
    /// read as zero; already backed pages keep their content.
    pub fn back(&mut self, va: u64, size: u64) -> Result<(), i32> {
        if !self.contains(va, size) {
            return Err(err::EINVAL);
        }
        for (start, end) in self.runs(va, size, false) {
            let address = self.base + start as u64 * AMM_PAGE;
            let bytes = (end - start) as u64 * AMM_PAGE;
            let got = unsafe { VirtualAlloc(address as *mut c_void, bytes as usize, MEM_COMMIT, PAGE_READWRITE) };
            if got as u64 != address {
                sv_core::startup_guard_log::log_now(&format!(
                    "SkylineVice AMPR commit {address:#x}+{bytes:#x} failed: {}",
                    unsafe { GetLastError() }
                ));
                return Err(err::ENOMEM);
            }
            for page in start..end {
                self.set(page, true);
            }
            self.committed_bytes += bytes;
        }
        Ok(())
    }

    /// UnmapToPrt / MapAsPrt: return the range to the unbacked PRT state.
    pub fn unback(&mut self, va: u64, size: u64) -> Result<(), i32> {
        if !self.contains(va, size) {
            return Err(err::EINVAL);
        }
        for (start, end) in self.runs(va, size, true) {
            let address = self.base + start as u64 * AMM_PAGE;
            let bytes = (end - start) as u64 * AMM_PAGE;
            forget_writable(address, bytes);
            if unsafe { VirtualFree(address as *mut c_void, bytes as usize, MEM_DECOMMIT) } == 0 {
                return Err(err::EFAULT);
            }
            for page in start..end {
                self.set(page, false);
            }
            self.committed_bytes -= bytes;
        }
        Ok(())
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        forget_writable(self.base, self.end() - self.base);
        unsafe { VirtualFree(self.allocation as *mut c_void, 0, MEM_RELEASE) };
    }
}

// ---------------------------------------------------------------- commands

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadOp {
    pub file_id: u32,
    pub destination: u64,
    pub size: u64,
    pub file_offset: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Residency {
    /// MapAsPrt / UnmapToPrt: unbacked PRT state.
    Unback,
    /// AllocatePaForPrt.
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Read(ReadOp),
    WriteAddress { address: u64, value: u64 },
    WriteCounter { index: u8, value: u32 },
    WaitCounter { index: u8, value: u64, compare: u8 },
    Residency { kind: Residency, va: u64, size: u64 },
}

#[derive(Clone, Copy, Debug)]
struct Recorded {
    offset: u64,
    op: Op,
}

#[derive(Clone, Default)]
struct BufferState {
    buffer: u64,
    size: u64,
    write_offset: u64,
    commands: Vec<Recorded>,
}

#[derive(Default)]
struct Buffers {
    states: HashMap<u64, BufferState>,
    /// Buffer base -> command buffer object (AMM submits pass the base).
    aliases: HashMap<u64, u64>,
}

impl Buffers {
    fn erase(&mut self, cb: u64) {
        self.states.remove(&cb);
        self.aliases.retain(|&buffer, &mut owner| buffer != cb && owner != cb);
    }

    fn state(&mut self, cb: u64) -> Option<&mut BufferState> {
        if !self.states.contains_key(&cb) {
            if !writable(cb, CB_HEADER) {
                return None;
            }
            let loaded = unsafe {
                BufferState {
                    buffer: read_u64(cb + CB_DATA),
                    size: u64::from(read_u32(cb + CB_SIZE)),
                    write_offset: u64::from(read_u32(cb + CB_OFFSET)),
                    commands: Vec::new(),
                }
            };
            self.states.insert(cb, loaded);
        }
        self.states.get_mut(&cb)
    }

    /// Reference `WriteCommandBufferPointers`: rewrite the guest header and
    /// drop recorded commands.
    fn rebind(&mut self, cb: u64, buffer: u64, size: u64) {
        unsafe {
            write_u64(cb + CB_DATA, buffer);
            write_u32(cb + CB_SIZE, size as u32);
            write_u32(cb + CB_OFFSET, 0);
        }
        self.states.insert(cb, BufferState { buffer, size, write_offset: 0, commands: Vec::new() });
        self.aliases.retain(|_, &mut owner| owner != cb);
        if buffer != 0 && buffer != cb {
            self.aliases.insert(buffer, cb);
        }
    }

    /// Append one record (reference `AppendCommandRecord`): zero or copy the
    /// record bytes at the write offset, advance offset and count.
    fn append(&mut self, cb: u64, op: Op, size: u64, record: &[u8]) -> i32 {
        let Some(state) = self.state(cb) else {
            return err::EFAULT;
        };
        if state.buffer == 0 {
            return err::EPERM;
        }
        if size > state.size || state.write_offset > state.size - size {
            return err::EBUSY;
        }
        if !writable(state.buffer, state.size) {
            return err::EFAULT;
        }
        let at = state.buffer + state.write_offset;
        unsafe {
            std::ptr::write_bytes(at as *mut u8, 0, size as usize);
            let copy = record.len().min(size as usize);
            std::ptr::copy_nonoverlapping(record.as_ptr(), at as *mut u8, copy);
        }
        state.commands.push(Recorded { offset: state.write_offset, op });
        state.write_offset += size;
        unsafe {
            write_u32(cb + CB_OFFSET, state.write_offset as u32);
            let num = read_u32(cb + CB_NUM);
            write_u32(cb + CB_NUM, num.wrapping_add(1));
        }
        err::OK
    }

    fn resolve(&self, cb: u64) -> u64 {
        self.aliases.get(&cb).copied().unwrap_or(cb)
    }
}

fn write_address_record_size(value: u64) -> u64 {
    if value <= 3 {
        8
    } else if value < 1 << 34 {
        12
    } else {
        16
    }
}

fn wait_on_counter_size(access: u8, value: u64, compare: u8, mask_op: u8, mask: u64, flush: u8) -> Option<u64> {
    if access > 7 || compare > 6 || mask_op > 1 || flush > 1 {
        return None;
    }
    if mask_op != 0 {
        let operands = value | mask;
        return Some(if operands <= 0xffff { 8 } else if operands <= u64::from(u32::MAX) { 12 } else { 20 });
    }
    if access == 1 && value <= 0xff {
        return Some(4);
    }
    Some(if value <= u64::from(u32::MAX) { 8 } else { 12 })
}

fn write_counter_size(index: u8, access: u8, value: u64, operation: u8) -> Option<u64> {
    if index >= 128 || access > 7 || operation > 4 {
        return None;
    }
    if access == 1 && operation == 0 && (value as u32) < 0x1000 {
        return Some(4);
    }
    Some(if access == 0 && value > u64::from(u32::MAX) { 12 } else { 8 })
}

fn counter_record(size: u64, header: u32, high: u32) -> Vec<u8> {
    let extra = (size / 4).saturating_sub(1) as u32;
    let mut record = Vec::with_capacity(8);
    record.extend_from_slice(&(header | (extra << 8)).to_le_bytes());
    record.extend_from_slice(&high.to_le_bytes());
    record
}

fn wait_satisfied(value: u64, wait: u64, compare: u8) -> bool {
    let sign = 1u64 << 31;
    match compare {
        0 => value == wait,
        1 => value > wait,
        2 => value < wait,
        3 => value != wait,
        4 => (value.wrapping_sub(wait) & sign) == 0,
        5 => (value ^ sign) > (wait ^ sign),
        _ => (value ^ sign) < (wait ^ sign),
    }
}

// ---------------------------------------------------------------- files

/// One APR file as the base reports it.
pub struct AprFile {
    pub size: u64,
    /// A dedicated overlapped handle (FILE_FLAG_OVERLAPPED, unassociated)
    /// and the file's byte 0 inside it, when the bytes are stored raw.
    pub handle: Option<(std::fs::File, u64)>,
}

/// File identity and host storage. Path resolution and the package file
/// system belong to the executing base.
pub trait AprFiles: Send {
    fn open(&mut self, file_id: u32) -> Result<AprFile, i32>;
    /// Synchronous read for a file the base cannot hand over as a raw
    /// overlapped range (compressed package member). Returns bytes read.
    fn read_fallback(&mut self, file_id: u32, offset: u64, destination: *mut u8, size: u64) -> Result<u64, i32>;
}

/// The KytyPS5 bridge (`tools/kyty/bridge/sv_kyty_bridge.cpp`) over Kyty's
/// APR registry and package file system.
pub struct BridgeFiles;

impl AprFiles for BridgeFiles {
    fn open(&mut self, file_id: u32) -> Result<AprFile, i32> {
        use std::os::windows::io::FromRawHandle;
        type Size = unsafe extern "C" fn(u32, *mut u64) -> u32;
        type Open = unsafe extern "C" fn(u32, u64, *mut u64) -> *mut c_void;
        let size_fn = sv_core::startup_core_win32::provider_export(c"libkernel.prx", c"skylinevice_apr_file_size_nid_no_patch");
        if size_fn.is_null() {
            return Err(err::ENOENT);
        }
        let size_fn: Size = unsafe { std::mem::transmute(size_fn) };
        let mut size = 0u64;
        if unsafe { size_fn(file_id, &mut size) } == 0 {
            return Err(err::ENOENT);
        }
        let open_fn = sv_core::startup_core_win32::provider_export(
            c"libkernel.prx",
            c"skylinevice_open_registered_apr_backing_range_nid_no_patch",
        );
        let mut handle = None;
        if !open_fn.is_null() {
            let open_fn: Open = unsafe { std::mem::transmute(open_fn) };
            let mut base = 0u64;
            let raw = unsafe { open_fn(file_id, size, &mut base) };
            if !raw.is_null() {
                handle = Some((unsafe { std::fs::File::from_raw_handle(raw) }, base));
            }
        }
        Ok(AprFile { size, handle })
    }

    fn read_fallback(&mut self, file_id: u32, offset: u64, destination: *mut u8, size: u64) -> Result<u64, i32> {
        type Read = unsafe extern "C" fn(u32, u64, *mut u8, u64, *mut u64) -> i32;
        let read_fn = sv_core::startup_core_win32::provider_export(c"libkernel.prx", c"skylinevice_read_apr_file_nid_no_patch");
        if read_fn.is_null() {
            return Err(err::EIO);
        }
        let read_fn: Read = unsafe { std::mem::transmute(read_fn) };
        let mut read = 0u64;
        match unsafe { read_fn(file_id, offset, destination, size, &mut read) } {
            0 => Ok(read),
            error => Err(error),
        }
    }
}

/// A span of title memory the reader writes into. The engine keeps the
/// span's residency fixed until the completion is reaped.
struct GuestSpan {
    address: usize,
    bytes: usize,
}

// Raw title memory; exclusivity is the APR command ordering (see above).
unsafe impl ReadDestination for GuestSpan {
    fn writable_len(&self) -> usize {
        self.bytes
    }
    fn writable_ptr(&mut self) -> *mut u8 {
        self.address as *mut u8
    }
}

struct OpenFile {
    size: u64,
    archive: Option<(Archive, u64)>,
}

struct ReadState {
    files: Box<dyn AprFiles>,
    reader: Option<IocpReader<GuestSpan>>,
    open: HashMap<u32, OpenFile>,
}

impl ReadState {
    fn file(&mut self, file_id: u32) -> Result<(u64, Option<(Archive, u64)>), i32> {
        if !self.open.contains_key(&file_id) {
            let file = self.files.open(file_id)?;
            let archive = match (file.handle, self.reader()) {
                (Some((handle, base)), Ok(reader)) => match unsafe { reader.register_overlapped(handle) } {
                    Ok(archive) => Some((archive, base)),
                    Err(error) => {
                        sv_core::startup_guard_log::observe_once("AMPR overlapped file", u64::from(file_id), || {
                            format!("file {file_id:#x}: IOCP association failed ({error}); synchronous base reads")
                        });
                        None
                    }
                },
                _ => None,
            };
            self.open.insert(file_id, OpenFile { size: file.size, archive });
        }
        let file = &self.open[&file_id];
        Ok((file.size, file.archive.clone()))
    }

    fn reader(&mut self) -> Result<&mut IocpReader<GuestSpan>, i32> {
        if self.reader.is_none() {
            let reader = IocpReader::new(Limits { max_requests: IOCP_MAX_REQUESTS, max_bytes: IOCP_MAX_BYTES })
                .map_err(|_| err::EIO)?;
            self.reader = Some(reader);
        }
        Ok(self.reader.as_mut().unwrap())
    }

    /// Reap one completion. Complete, short and end-of-file reads keep the
    /// transferred prefix (reference: partial reads return OK); a failed or
    /// cancelled read is EIO.
    fn reap_one(&mut self, owners: &mut HashMap<RequestId, u64>, failure: &mut Option<(i32, u64)>) {
        let Ok(reader) = self.reader() else { return };
        match reader.wait_completion() {
            Ok(Some(done)) => {
                let owner = owners.remove(&done.id).unwrap_or(0);
                if matches!(done.outcome, ReadOutcome::Failed(_) | ReadOutcome::Cancelled) && failure.is_none() {
                    *failure = Some((err::EIO, owner));
                }
            }
            Ok(None) => {}
            Err(_) => {
                if failure.is_none() {
                    *failure = Some((err::EIO, 0));
                }
                owners.clear();
            }
        }
    }

    /// Execute a run of reads; every issued read is reaped before return.
    fn execute(&mut self, reads: &[(u64, ReadOp)]) -> Result<(), (i32, u64)> {
        let mut owners: HashMap<RequestId, u64> = HashMap::new();
        let mut failure: Option<(i32, u64)> = None;
        'reads: for &(record, op) in reads {
            let (size, archive) = match self.file(op.file_id) {
                Ok(file) => file,
                Err(error) => {
                    failure = Some((error, record));
                    break;
                }
            };
            if op.file_offset >= size {
                continue;
            }
            let readable = op.size.min(size - op.file_offset);
            if !writable(op.destination, readable) {
                failure = Some((err::EFAULT, record));
                break;
            }
            match archive {
                Some((archive, base)) => {
                    let mut done = 0u64;
                    while done < readable {
                        let len = (readable - done).min(READ_CHUNK);
                        let span = GuestSpan { address: (op.destination + done) as usize, bytes: len as usize };
                        let reader = match self.reader() {
                            Ok(reader) => reader,
                            Err(error) => {
                                failure = Some((error, record));
                                break 'reads;
                            }
                        };
                        match reader.read_into(&archive, base + op.file_offset + done, len as usize, span) {
                            Ok(id) => {
                                owners.insert(id, record);
                                done += len;
                            }
                            Err(error) if error.error.kind() == io::ErrorKind::WouldBlock && !owners.is_empty() => {
                                self.reap_one(&mut owners, &mut failure);
                            }
                            Err(_) => {
                                failure = Some((err::EIO, record));
                                break 'reads;
                            }
                        }
                    }
                }
                None => {
                    if let Err(error) =
                        self.files.read_fallback(op.file_id, op.file_offset, op.destination as *mut u8, readable)
                    {
                        failure = Some((error, record));
                        break;
                    }
                }
            }
        }
        while !owners.is_empty() {
            self.reap_one(&mut owners, &mut failure);
        }
        failure.map_or(Ok(()), Err)
    }
}

// ---------------------------------------------------------------- engines

struct Submission {
    commands: Vec<Recorded>,
    cursor: usize,
    result: u64,
    id: u32,
}

struct Queues {
    queues: Vec<VecDeque<Submission>>,
    stop: bool,
}

struct Engine {
    queue: Arc<(Mutex<Queues>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Engine {
    fn new(name: &str, priorities: usize, shared: Arc<Shared>, reads: Option<ReadState>) -> Self {
        let queue = Arc::new((
            Mutex::new(Queues { queues: (0..priorities).map(|_| VecDeque::new()).collect(), stop: false }),
            Condvar::new(),
        ));
        let worker_queue = Arc::clone(&queue);
        let worker = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || run(&worker_queue, &shared, reads))
            .expect("AMPR engine thread");
        Self { queue, worker: Some(worker) }
    }

    fn submit(&self, priority: usize, submission: Submission) {
        let (queues, wake) = &*self.queue;
        queues.lock().unwrap().queues[priority].push_back(submission);
        wake.notify_one();
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let (queues, wake) = &*self.queue;
        queues.lock().unwrap().stop = true;
        wake.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Reference `CommandEngine::Run`: the first queue (lowest priority value)
/// whose head is not blocked on an unsatisfied wait advances. Reads of one
/// submission are issued together up to the next non-read command and all
/// reaped before it runs, so later commands (counters, WriteAddress) never
/// overtake the data.
fn run(queue: &(Mutex<Queues>, Condvar), shared: &Shared, mut reads: Option<ReadState>) {
    let (queues, wake) = queue;
    let mut guard = queues.lock().unwrap();
    loop {
        if guard.stop {
            return;
        }
        let mut ready = None;
        let mut pending = false;
        for (index, queue) in guard.queues.iter().enumerate() {
            let Some(head) = queue.front() else { continue };
            pending = true;
            if let Some(Recorded { op: Op::WaitCounter { index: counter, value, compare }, .. }) = head.commands.get(head.cursor) {
                let current = u64::from(shared.counters[usize::from(*counter)].load(Ordering::Acquire));
                if !wait_satisfied(current, *value, *compare) {
                    continue;
                }
            }
            ready = Some(index);
            break;
        }
        let Some(index) = ready else {
            guard = if pending {
                wake.wait_timeout(guard, Duration::from_micros(100)).unwrap().0
            } else {
                wake.wait(guard).unwrap()
            };
            continue;
        };
        let head = guard.queues[index].front_mut().unwrap();
        let start = head.cursor;
        let mut end = start;
        let batch: Vec<Recorded> = if matches!(head.commands.get(start).map(|c| c.op), Some(Op::Read(_))) {
            // Consecutive reads with pairwise disjoint destinations.
            let mut taken: Vec<(u64, u64)> = Vec::new();
            while let Some(Recorded { op: Op::Read(read), .. }) = head.commands.get(end) {
                let range = (read.destination, read.destination.saturating_add(read.size));
                if taken.iter().any(|&(a, b)| range.0 < b && a < range.1) {
                    break;
                }
                taken.push(range);
                end += 1;
            }
            head.commands[start..end].to_vec()
        } else if start < head.commands.len() {
            end = start + 1;
            vec![head.commands[start]]
        } else {
            Vec::new()
        };
        drop(guard);

        let result = match batch.first().map(|c| c.op) {
            None => Ok(()),
            Some(Op::Read(_)) => {
                let ops: Vec<(u64, ReadOp)> = batch
                    .iter()
                    .filter_map(|c| match c.op {
                        Op::Read(read) => Some((c.offset, read)),
                        _ => None,
                    })
                    .collect();
                match reads.as_mut() {
                    Some(state) => state.execute(&ops),
                    None => Err((err::EINVAL, ops[0].0)),
                }
            }
            Some(_) => shared.execute(batch[0].op).map_err(|error| (error, batch[0].offset)),
        };

        guard = queues.lock().unwrap();
        let head = guard.queues[index].front_mut().unwrap();
        head.cursor = end;
        let complete = result.is_err() || head.cursor >= head.commands.len();
        if complete {
            let head = guard.queues[index].pop_front().unwrap();
            let (code, offset) = result.err().unwrap_or((err::OK, 0));
            if code != err::OK {
                sv_core::startup_guard_log::observe_once("AMPR command failure", code as u32 as u64, || {
                    format!("submission failed with {:#x} at record offset {offset:#x}", code as u32)
                });
            }
            if head.result != 0 {
                unsafe {
                    write_u32(head.result, code as u32);
                    write_u32(head.result + 4, offset as u32);
                }
            }
            shared.complete_submission(head.id);
        }
    }
}

// ---------------------------------------------------------------- provider

struct Shared {
    buffers: Mutex<Buffers>,
    counters: [AtomicU32; 256],
    window: Mutex<Option<Window>>,
    budget: AtomicU64,
    over_budget: AtomicBool,
    submissions: Mutex<HashMap<u32, bool>>,
    submission_done: Condvar,
    next_submission: AtomicU32,
}

impl Shared {
    fn with_window<T>(&self, work: impl FnOnce(&mut Window) -> T) -> Result<T, i32> {
        let mut window = self.window.lock().unwrap();
        if window.is_none() {
            match Window::reserve() {
                Ok(reserved) => {
                    sv_core::startup_guard_log::log_now(&format!(
                        "SkylineVice native AMPR window base={:#x} size={LOGICAL_BYTES:#x}",
                        reserved.base()
                    ));
                    *window = Some(reserved);
                }
                Err(code) => {
                    sv_core::startup_guard_log::log_now(&format!(
                        "SkylineVice native AMPR window reservation failed: {code}"
                    ));
                    return Err(err::ENOMEM);
                }
            }
        }
        Ok(work(window.as_mut().unwrap()))
    }

    fn execute(&self, op: Op) -> Result<(), i32> {
        match op {
            Op::WriteAddress { address, value } => {
                unsafe { (*(address as *const AtomicU64)).store(value, Ordering::Release) };
                Ok(())
            }
            Op::WriteCounter { index, value } => {
                self.counters[usize::from(index)].store(value, Ordering::Release);
                Ok(())
            }
            Op::WaitCounter { .. } | Op::Read(_) => Ok(()),
            Op::Residency { kind, va, size } => {
                let committed = self.with_window(|window| {
                    match kind {
                        Residency::Back => window.back(va, size),
                        Residency::Unback => window.unback(va, size),
                    }
                    .map(|()| window.committed_bytes())
                })??;
                let budget = self.budget.load(Ordering::Relaxed);
                if budget != 0 && committed > budget && !self.over_budget.swap(true, Ordering::Relaxed) {
                    sv_core::startup_guard_log::log_now(&format!(
                        "SkylineVice native AMPR committed {committed:#x} bytes, above the title's contribution {budget:#x} (observed once)"
                    ));
                }
                Ok(())
            }
        }
    }

    fn allocate_submission(&self) -> u32 {
        let mut id = self.next_submission.fetch_add(1, Ordering::Relaxed);
        if id == 0 {
            id = self.next_submission.fetch_add(1, Ordering::Relaxed);
        }
        self.submissions.lock().unwrap().insert(id, false);
        id
    }

    fn complete_submission(&self, id: u32) {
        if id == 0 {
            return;
        }
        if let Some(done) = self.submissions.lock().unwrap().get_mut(&id) {
            *done = true;
        }
        self.submission_done.notify_all();
    }
}

/// The provider: command-buffer recording on the caller's thread, execution
/// on one AMM and one APR engine thread.
pub struct AmprProvider {
    shared: Arc<Shared>,
    amm: Engine,
    apr: Engine,
}

impl AmprProvider {
    pub fn new(files: Box<dyn AprFiles>) -> Self {
        let shared = Arc::new(Shared {
            buffers: Mutex::new(Buffers::default()),
            counters: std::array::from_fn(|_| AtomicU32::new(0)),
            window: Mutex::new(None),
            budget: AtomicU64::new(0),
            over_budget: AtomicBool::new(false),
            submissions: Mutex::new(HashMap::new()),
            submission_done: Condvar::new(),
            next_submission: AtomicU32::new(1),
        });
        let reads = ReadState { files, reader: None, open: HashMap::new() };
        Self {
            amm: Engine::new("ampr-amm", 3, Arc::clone(&shared), None),
            apr: Engine::new("ampr-apr", 7, Arc::clone(&shared), Some(reads)),
            shared,
        }
    }

    pub fn window_base(&self) -> Result<u64, i32> {
        self.shared.with_window(|window| window.base())
    }

    pub fn is_committed(&self, va: u64) -> bool {
        self.shared.window.lock().unwrap().as_ref().is_some_and(|window| window.is_committed(va))
    }

    pub fn counter(&self, index: u8) -> u32 {
        self.shared.counters[usize::from(index)].load(Ordering::Acquire)
    }

    pub fn budget(&self) -> u64 {
        self.shared.budget.load(Ordering::Relaxed)
    }

    // ---- sceAmprCommandBuffer*

    /// 8aI7R7WaOlc: zero the 0x18-byte header and forget native state.
    pub fn constructor(&self, cb: u64) -> i32 {
        if cb == 0 {
            return err::OK;
        }
        if !writable(cb, CB_HEADER) {
            return err::EFAULT;
        }
        unsafe { std::ptr::write_bytes(cb as *mut u8, 0, CB_HEADER as usize) };
        self.shared.buffers.lock().unwrap().erase(cb);
        err::OK
    }

    /// GuchCTefuZw.
    pub fn destructor(&self, cb: u64) -> i32 {
        if cb != 0 {
            self.shared.buffers.lock().unwrap().erase(cb);
        }
        err::OK
    }

    /// a8uLzYY--tM: zero the two reserved state qwords (defaults cb+0x18, cb+0x20).
    pub fn apr_constructor(&self, cb: u64, state0: u64, state1: u64) -> i32 {
        if cb == 0 {
            return err::OK;
        }
        let state0 = if state0 == 0 { cb + APR_MAP_STATE } else { state0 };
        let state1 = if state1 == 0 { cb + APR_SG_STATE } else { state1 };
        for state in [state0, state1] {
            if !writable(state, 8) {
                return err::EFAULT;
            }
        }
        unsafe {
            write_u64(state0, 0);
            write_u64(state1, 0);
        }
        err::OK
    }

    /// N-FSPA4S3nI.
    pub fn set_buffer(&self, cb: u64, buffer: u64, size: u32) -> i32 {
        if cb == 0 {
            return err::EINVAL;
        }
        if !writable(cb, CB_HEADER) {
            return err::EFAULT;
        }
        if buffer == 0 || buffer & 3 != 0 || size == 0 || size > CB_SIZE_MAX || size & 3 != 0 {
            return err::EINVAL;
        }
        if unsafe { read_u64(cb + CB_DATA) } != 0 {
            return err::EBUSY;
        }
        self.shared.buffers.lock().unwrap().rebind(cb, buffer, u64::from(size));
        unsafe { write_u32(cb + CB_NUM, 0) };
        err::OK
    }

    /// baQO9ez2gL4.
    pub fn reset(&self, cb: u64) -> i32 {
        if cb == 0 {
            return err::EPERM;
        }
        let mut buffers = self.shared.buffers.lock().unwrap();
        let Some(state) = buffers.state(cb) else {
            return err::EFAULT;
        };
        if state.buffer == 0 {
            return err::EPERM;
        }
        let (buffer, size) = (state.buffer, state.size);
        buffers.rebind(cb, buffer, size);
        unsafe { write_u32(cb + CB_NUM, 0) };
        err::OK
    }

    /// RPCAhx-aabE.
    pub fn buffer_base(&self, cb: u64) -> u64 {
        if cb == 0 || !writable(cb, CB_HEADER) {
            return 0;
        }
        unsafe { read_u64(cb + CB_DATA) }
    }

    /// GnxKOHEawhk: nonzero exactly when commands were recorded since the
    /// last SetBuffer/Reset.
    pub fn current_offset(&self, cb: u64) -> u64 {
        if cb == 0 || !writable(cb, CB_HEADER) {
            return 0;
        }
        u64::from(unsafe { read_u32(cb + CB_OFFSET) })
    }

    /// cQb8Zr8Q0Y0 (`_04_00`).
    #[allow(clippy::too_many_arguments)]
    pub fn wait_on_counter(&self, cb: u64, index: u8, access: u8, value: u64, compare: u8, mask_op: u8, mask: u64, flush: u8) -> i32 {
        let Some(size) = wait_on_counter_size(access, value, compare, mask_op, mask, flush) else {
            return err::EINVAL;
        };
        if cb == 0 {
            return err::EINVAL;
        }
        if access != 1 || mask_op != 0 || flush != 0 || value > u64::from(u32::MAX) {
            unsupported("WaitOnCounter", format!("access {access} mask_op {mask_op} flush {flush} value {value:#x}"));
            return err::EINVAL;
        }
        let operand = value as u32;
        let header = (u32::from(index) << 24) | ((operand & 0xff) << 16) | (u32::from(compare) << 13) | 2;
        let record = counter_record(size, header, operand >> 8);
        self.shared.buffers.lock().unwrap().append(cb, Op::WaitCounter { index, value, compare }, size, &record)
    }

    /// j0+3uJMxYJY (`_04_00`).
    pub fn write_address(&self, cb: u64, address: u64, value: u64) -> i32 {
        if cb == 0 || address == 0 || address & 7 != 0 {
            return err::EINVAL;
        }
        let size = write_address_record_size(value);
        self.shared.buffers.lock().unwrap().append(cb, Op::WriteAddress { address, value }, size, &[])
    }

    /// jK+yuYCI7MA (`_04_00`).
    pub fn write_counter(&self, cb: u64, index: u8, access: u8, value: u64, operation: u8, mode: u32) -> i32 {
        let Some(size) = write_counter_size(index, access, value, operation) else {
            return err::EINVAL;
        };
        if cb == 0 || mode > 1 {
            return err::EINVAL;
        }
        if !writable(cb, CB_HEADER) {
            return err::EFAULT;
        }
        if unsafe { read_u32(cb + CB_TYPE) } & APR_TYPE_MAP_ACTIVE != 0 {
            return err::EPERM;
        }
        if access != 1 || operation != 0 || mode != 0 {
            unsupported("WriteCounter", format!("access {access} operation {operation} mode {mode}"));
            return err::EINVAL;
        }
        let operand = value as u32;
        let header = (u32::from(index) << 24) | ((operand & 0xfff) << 12) | 6;
        let record = counter_record(size, header, operand >> 12);
        self.shared.buffers.lock().unwrap().append(cb, Op::WriteCounter { index, value: operand }, size, &record)
    }

    /// mQ16-QdKv7k: one 0x17 read record.
    pub fn read_file(&self, cb: u64, file_id: u32, destination: u64, size: u64, file_offset: u64) -> i32 {
        if cb == 0
            || size == 0
            || size > APR_MAX_READ_LENGTH
            || destination > APR_MAX_APP_ADDRESS
            || APR_MAX_APP_ADDRESS - destination < size
            || file_offset >= APR_MAX_FILE_OFFSET
        {
            return err::EINVAL;
        }
        let record_size = if file_offset >> 32 != 0 { 0x18 } else { 0x14 };
        let op = Op::Read(ReadOp { file_id, destination, size, file_offset });
        let mut buffers = self.shared.buffers.lock().unwrap();
        let result = buffers.append(cb, op, record_size, &[0x17]);
        if result == err::OK {
            unsafe { write_u32(cb + CB_TYPE, read_u32(cb + CB_TYPE) | APR_TYPE_GATHER_SCATTER_VALID) };
        }
        result
    }

    fn window_range(&self, va: u64, size: u64) -> Result<bool, i32> {
        self.shared.with_window(|window| window.contains(va, size))
    }

    /// ZJCgt+aPHAU: whole-range PRT setup; leaves the range unbacked.
    pub fn map_as_prt(&self, cb: u64, va: u64, size: u64) -> i32 {
        if cb == 0 || !matches!(self.window_range(va, size), Ok(true)) {
            return err::EINVAL;
        }
        let op = Op::Residency { kind: Residency::Unback, va, size };
        self.shared.buffers.lock().unwrap().append(cb, op, AMM_MAP_AS_PRT_RECORD, &[])
    }

    /// d3lKWPM6odc.
    pub fn allocate_pa_for_prt(&self, cb: u64, va: u64, size: u64, kind: i32, prot: i32) -> i32 {
        if cb == 0 || !matches!(self.window_range(va, size), Ok(true)) || !(11..=20).contains(&kind) || prot & !0x3f3 != 0 {
            return err::EINVAL;
        }
        let prot = prot | ((prot >> 1) & 0x141);
        let words = [
            0x326u32 | (kind as u32) << 27 | (prot as u32) << 12,
            (va >> 14) as u32,
            0x4000_0000 | ((size >> 12) as u32 & 0x1fff_fffc) | ((va >> 46) & 3) as u32,
            0x3fb,
        ];
        let record: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let op = Op::Residency { kind: Residency::Back, va, size };
        self.shared.buffers.lock().unwrap().append(cb, op, 16, &record)
    }

    /// 3A2X6OCHtnA.
    pub fn unmap_to_prt(&self, cb: u64, va: u64, size: u64) -> i32 {
        if cb == 0 || !matches!(self.window_range(va, size), Ok(true)) {
            return err::EINVAL;
        }
        let words = [0x228u32, (va >> 14) as u32, ((size >> 14) << 5) as u32 | ((va >> 46) & 3) as u32];
        let record: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let op = Op::Residency { kind: Residency::Unback, va, size };
        self.shared.buffers.lock().unwrap().append(cb, op, 12, &record)
    }

    /// wkQR9+xTFKY: the window; the multimap range is empty.
    pub fn virtual_address_ranges(&self, start: u64, end: u64, multimap_start: u64, multimap_end: u64) {
        let Ok(base) = self.window_base() else { return };
        let limit = base + LOGICAL_BYTES;
        for (out, value) in [(start, base), (end, limit), (multimap_start, limit), (multimap_end, limit)] {
            if out != 0 && writable(out, 8) {
                unsafe { write_u64(out, value) };
            }
        }
    }

    /// Q07J7XpvhrU: record the contribution as the backing budget.
    pub fn give_direct_memory(&self, search_start: i64, _search_end: i64, size: u64, align: u64, usage: i32, offset: u64) -> i32 {
        const BLOCK: u64 = 0x20_0000;
        if offset == 0 || size == 0 || size & (BLOCK - 1) != 0 || align & (BLOCK - 1) != 0 || !matches!(usage, 0 | 1) {
            return err::EINVAL;
        }
        if !writable(offset, 8) {
            return err::EFAULT;
        }
        self.shared.budget.store(size, Ordering::Relaxed);
        unsafe { write_u64(offset, search_start.max(0) as u64) };
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice native AMPR backing budget {size:#x} bytes (usage {usage})"
        ));
        err::OK
    }

    fn take_commands(&self, cb: u64, end: Option<u64>) -> Result<Vec<Recorded>, i32> {
        let mut buffers = self.shared.buffers.lock().unwrap();
        let cb = buffers.resolve(cb);
        let state = buffers.state(cb).ok_or(err::EFAULT)?;
        let end = end.unwrap_or(state.write_offset);
        if end == 0 || end > state.write_offset {
            return Err(err::EINVAL);
        }
        Ok(state.commands.iter().copied().filter(|command| command.offset < end).collect())
    }

    /// lwS-7y3jcBI: submit the recorded AMM commands below `bytes`.
    pub fn amm_submit(&self, base: u64, bytes: u32, priority: u32) -> i32 {
        if base == 0 || priority > 2 {
            return err::EINVAL;
        }
        match self.take_commands(base, Some(u64::from(bytes))) {
            Ok(commands) => {
                self.amm.submit(priority as usize, Submission { commands, cursor: 0, result: 0, id: 0 });
                err::OK
            }
            Err(error) => error,
        }
    }

    /// eE4Szl8sil8 / ASoW5WE-UPo: SCE result (kernel wrappers turn errors
    /// into -1 plus errno).
    pub fn apr_submit(&self, cb: u64, priority: u32, result: u64, out_id: u64) -> i32 {
        if cb == 0 || priority > 6 {
            return err::EINVAL;
        }
        if (result != 0 && !writable(result, 8)) || (out_id != 0 && !writable(out_id, 4)) {
            return err::EFAULT;
        }
        let commands = match self.take_commands(cb, None) {
            Ok(commands) => commands,
            Err(error) => return error,
        };
        let id = if out_id != 0 { self.shared.allocate_submission() } else { 0 };
        if out_id != 0 {
            unsafe { write_u32(out_id, id) };
        }
        self.apr.submit(priority as usize, Submission { commands, cursor: 0, result, id });
        err::OK
    }

    /// rqwFKI4PAiM.
    pub fn apr_wait(&self, id: u32) -> i32 {
        let mut submissions = self.shared.submissions.lock().unwrap();
        if !submissions.contains_key(&id) {
            return err::ESRCH;
        }
        while submissions.get(&id) == Some(&false) {
            submissions = self.shared.submission_done.wait(submissions).unwrap();
        }
        submissions.remove(&id);
        err::OK
    }
}

fn unsupported(what: &str, detail: String) {
    sv_core::startup_guard_log::observe_once("AMPR unsupported operand", what.len() as u64, || {
        format!("{what} with {detail}: the reference does not implement it; refused with EINVAL")
    });
}

/// The process provider used by the arena exports.
pub static PROVIDER: std::sync::LazyLock<AmprProvider> =
    std::sync::LazyLock::new(|| AmprProvider::new(Box::new(BridgeFiles)));

/// Set the base's thread errno (`__error`, libkernel 9BcDykPmo1I) for a
/// kernel-style -1 return, as the reference's `KernelSyscallResult` does.
pub fn set_errno_from(code: i32) {
    type ErrorAddr = unsafe extern "sysv64" fn() -> *mut i32;
    let entry = sv_core::startup_core_win32::provider_export(c"libkernel.prx", c"9BcDykPmo1I");
    if entry.is_null() {
        return;
    }
    let error_addr: ErrorAddr = unsafe { std::mem::transmute(entry) };
    let slot = unsafe { error_addr() };
    if !slot.is_null() {
        unsafe { slot.write((code as u32 & 0xffff) as i32) };
    }
}

/// Reference `KernelSyscallResult`.
pub fn kernel_result(code: i32) -> i32 {
    if code >= 0 {
        return code;
    }
    set_errno_from(code);
    -1
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;
    use std::time::Instant;

    struct TestFiles(HashMap<u32, PathBuf>);

    impl AprFiles for TestFiles {
        fn open(&mut self, file_id: u32) -> Result<AprFile, i32> {
            let path = self.0.get(&file_id).ok_or(err::ENOENT)?;
            let size = std::fs::metadata(path).map_err(|_| err::ENOENT)?.len();
            let file = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(0x4000_0000) // FILE_FLAG_OVERLAPPED
                .open(path)
                .map_err(|_| err::ENOENT)?;
            Ok(AprFile { size, handle: Some((file, 0)) })
        }
        fn read_fallback(&mut self, _: u32, _: u64, _: *mut u8, _: u64) -> Result<u64, i32> {
            Err(err::EIO)
        }
    }

    fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sv-ampr-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.bin");
        std::fs::File::create(&path).unwrap().write_all(bytes).unwrap();
        path
    }

    fn provider(files: &[(u32, PathBuf)]) -> AmprProvider {
        AmprProvider::new(Box::new(TestFiles(files.iter().cloned().collect())))
    }

    /// A title-side command buffer object (header + reserved state) and its buffer.
    struct Cb {
        object: Box<[u64; 8]>,
        buffer: Vec<u32>,
    }

    impl Cb {
        fn new(p: &AmprProvider) -> Self {
            let mut cb = Self { object: Box::new([0xdead_beef; 8]), buffer: vec![0; 0x400] };
            assert_eq!(p.constructor(cb.at()), err::OK);
            assert_eq!(p.set_buffer(cb.at(), cb.buffer.as_mut_ptr() as u64, 0x1000), err::OK);
            cb
        }
        fn at(&mut self) -> u64 {
            self.object.as_mut_ptr() as u64
        }
        fn base(&mut self) -> u64 {
            self.buffer.as_mut_ptr() as u64
        }
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Submit the AMM buffer with a trailing counter write and wait for it.
    fn run_amm(p: &AmprProvider, cb: &mut Cb, counter: u8, value: u32) {
        assert_eq!(p.write_counter(cb.at(), counter, 1, u64::from(value), 0, 0), err::OK);
        let bytes = p.current_offset(cb.at()) as u32;
        assert_eq!(p.amm_submit(cb.base(), bytes, 0), err::OK);
        until("AMM counter", || p.counter(counter) == value);
        assert_eq!(p.reset(cb.at()), err::OK);
    }

    #[test]
    fn buffer_lifecycle_tracks_the_recorded_offset() {
        let p = provider(&[]);
        let mut cb = Cb::new(&p);
        assert_eq!(p.buffer_base(cb.at()), cb.base());
        assert_eq!(p.current_offset(cb.at()), 0);
        let mut flag = 0u64;
        assert_eq!(p.write_address(cb.at(), &raw mut flag as u64, 2), err::OK);
        assert_eq!(p.current_offset(cb.at()), 8);
        assert_eq!(cb.object[1] as u32, 1, "one recorded command");
        assert_eq!(p.wait_on_counter(cb.at(), 3, 1, 0x1234, 0, 0, 0, 0), err::OK);
        assert_eq!(p.current_offset(cb.at()), 16);
        assert_eq!(p.reset(cb.at()), err::OK);
        assert_eq!(p.current_offset(cb.at()), 0);
        assert_eq!(cb.object[1] as u32, 0);
        assert_eq!(p.buffer_base(cb.at()), cb.base());
        // SetBuffer on a bound buffer, bad arguments, unbound reset.
        let base = cb.base();
        assert_eq!(p.set_buffer(cb.at(), base, 0x1000), err::EBUSY);
        assert_eq!(p.set_buffer(0, base, 0x1000), err::EINVAL);
        let mut other = Box::new([0u64; 4]);
        assert_eq!(p.constructor(other.as_mut_ptr() as u64), err::OK);
        assert_eq!(p.set_buffer(other.as_mut_ptr() as u64, base + 1, 0x100), err::EINVAL);
        assert_eq!(p.reset(other.as_mut_ptr() as u64), err::EPERM);
        assert_eq!(p.write_address(other.as_mut_ptr() as u64, &raw mut flag as u64, 2), err::EPERM);
        // A full buffer refuses the record.
        let mut small = Box::new([0u64; 4]);
        let mut words = vec![0u32; 4];
        assert_eq!(p.constructor(small.as_mut_ptr() as u64), err::OK);
        assert_eq!(p.set_buffer(small.as_mut_ptr() as u64, words.as_mut_ptr() as u64, 12), err::OK);
        assert_eq!(p.write_address(small.as_mut_ptr() as u64, &raw mut flag as u64, 2), err::OK);
        assert_eq!(p.write_address(small.as_mut_ptr() as u64, &raw mut flag as u64, 2), err::EBUSY);
    }

    #[test]
    fn residency_runs_in_recorded_order_and_rebacked_pages_are_zero() {
        let p = provider(&[]);
        let mut cb = Cb::new(&p);
        let v = p.window_base().unwrap() + 0x1_0000 * 7;
        // The live release pieces at 4 KiB offsets are not AMM pages: the
        // reference rejects them by name.
        assert_eq!(p.allocate_pa_for_prt(cb.at(), v, 0xC000, 12, 0xF2), err::OK);
        assert_eq!(p.unmap_to_prt(cb.at(), v + 0x5000, 0x7000), err::EINVAL);
        assert_eq!(p.unmap_to_prt(cb.at(), v, 0x5000), err::EINVAL);
        run_amm(&p, &mut cb, 1, 1);
        assert!(p.is_committed(v) && p.is_committed(v + 0x8000));
        unsafe { std::ptr::write_bytes(v as *mut u8, 0xA5, 0xC000) };
        // The same sequence on AMM pages: unback the tail, then the head.
        assert_eq!(p.unmap_to_prt(cb.at(), v + 0x4000, 0x8000), err::OK);
        assert_eq!(p.unmap_to_prt(cb.at(), v, 0x4000), err::OK);
        run_amm(&p, &mut cb, 1, 2);
        assert!(!p.is_committed(v) && !p.is_committed(v + 0x8000));
        assert!(!writable(v, 0x4000));
        // Back again: fresh pages read as zero.
        assert_eq!(p.allocate_pa_for_prt(cb.at(), v, 0xC000, 12, 0xF2), err::OK);
        run_amm(&p, &mut cb, 1, 3);
        let bytes = unsafe { std::slice::from_raw_parts(v as *const u8, 0xC000) };
        assert!(bytes.iter().all(|&b| b == 0));
        // Backing an already backed page keeps its content.
        unsafe { (v as *mut u8).write(7) };
        assert_eq!(p.allocate_pa_for_prt(cb.at(), v, 0x4000, 12, 0xF2), err::OK);
        run_amm(&p, &mut cb, 1, 4);
        assert_eq!(unsafe { (v as *const u8).read() }, 7);
        // Recorded order: back then unback in one buffer ends unbacked.
        assert_eq!(p.allocate_pa_for_prt(cb.at(), v + 0x10000, 0x4000, 12, 0xF2), err::OK);
        assert_eq!(p.unmap_to_prt(cb.at(), v + 0x10000, 0x4000), err::OK);
        run_amm(&p, &mut cb, 1, 5);
        assert!(!p.is_committed(v + 0x10000));
    }

    #[test]
    fn ranges_outside_the_window_are_rejected() {
        let p = provider(&[]);
        let mut cb = Cb::new(&p);
        let base = p.window_base().unwrap();
        assert_eq!(base % WINDOW_ALIGNMENT, 0);
        let (mut start, mut end, mut m0, mut m1) = (0u64, 0u64, 0u64, 0u64);
        p.virtual_address_ranges(&raw mut start as u64, &raw mut end as u64, &raw mut m0 as u64, &raw mut m1 as u64);
        assert_eq!((start, end, m0, m1), (base, base + LOGICAL_BYTES, end, end));
        assert_eq!(p.allocate_pa_for_prt(cb.at(), base - AMM_PAGE, AMM_PAGE, 12, 0xF2), err::EINVAL);
        assert_eq!(p.allocate_pa_for_prt(cb.at(), base + LOGICAL_BYTES - AMM_PAGE, 2 * AMM_PAGE, 12, 0xF2), err::EINVAL);
        assert_eq!(p.unmap_to_prt(cb.at(), base + LOGICAL_BYTES, AMM_PAGE), err::EINVAL);
        assert_eq!(p.map_as_prt(cb.at(), base, LOGICAL_BYTES), err::OK);
        assert_eq!(p.allocate_pa_for_prt(cb.at(), base, AMM_PAGE, 10, 0xF2), err::EINVAL, "type");
        assert_eq!(p.allocate_pa_for_prt(cb.at(), base, AMM_PAGE, 12, 0x4), err::EINVAL, "prot");
        assert_eq!(p.current_offset(cb.at()), AMM_MAP_AS_PRT_RECORD);
        // Contribution: the stock stage arguments.
        let mut offset = u64::MAX;
        assert_eq!(p.give_direct_memory(0, 0x4_0000_0000, RETAIL_CONTRIBUTION_BYTES, 0x20_0000, 1, &raw mut offset as u64), err::OK);
        assert_eq!(p.budget(), RETAIL_CONTRIBUTION_BYTES);
        assert_eq!(p.give_direct_memory(0, 0, 0x1000, 0, 1, &raw mut offset as u64), err::EINVAL);
    }

    #[test]
    fn apr_read_waits_for_the_amm_counter_and_completes_after_reap() {
        let data: Vec<u8> = (0..0x80_0000u32).map(|i| (i * 7 + i / 251) as u8).collect();
        let path = temp_file("dep", &data);
        let p = provider(&[(5, path)]);
        let mut amm = Cb::new(&p);
        let mut apr = Cb::new(&p);
        let v = p.window_base().unwrap() + 0x100_0000;
        let mut flag = Box::new(0u64);
        let flag_at = &raw mut *flag as u64;
        let apr_at = apr.at();
        assert_eq!(p.apr_constructor(apr_at, 0, 0), err::OK);
        assert_eq!(p.wait_on_counter(apr_at, 9, 1, 1, 0, 0, 0, 0), err::OK);
        assert_eq!(p.read_file(apr_at, 5, v, 0x80_0000, 0), err::OK);
        assert_eq!(p.write_address(apr_at, flag_at, 2), err::OK);
        let mut result = [u32::MAX; 2];
        let mut id = 0u32;
        assert_eq!(p.apr_submit(apr_at, 2, result.as_mut_ptr() as u64, &raw mut id as u64), err::OK);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(unsafe { (flag_at as *const u64).read_volatile() }, 0, "APR ran before its AMM counter");
        // Back the destination, then release the APR buffer through the counter.
        assert_eq!(p.allocate_pa_for_prt(amm.at(), v, 0x80_0000, 12, 0xF2), err::OK);
        assert_eq!(p.write_counter(amm.at(), 9, 1, 1, 0, 0), err::OK);
        let bytes = p.current_offset(amm.at()) as u32;
        assert_eq!(p.amm_submit(amm.base(), bytes, 0), err::OK);
        until("lane completion", || unsafe { (flag_at as *const u64).read_volatile() } == 2);
        // The completion is visible only with every byte in place.
        let landed = unsafe { std::slice::from_raw_parts(v as *const u8, data.len()) };
        assert!(landed == &data[..]);
        assert_eq!(p.apr_wait(id), err::OK);
        assert_eq!(result, [0, 0]);
        assert_eq!(p.apr_wait(id), err::ESRCH);
    }

    #[test]
    fn apr_reads_keep_offset_short_read_and_eof_semantics() {
        let data: Vec<u8> = (0..0x3000u32).map(|i| (i % 253) as u8).collect();
        let path = temp_file("short", &data);
        let p = provider(&[(1, path)]);
        let mut apr = Cb::new(&p);
        let mut dest = vec![0xEEu8; 0x2000];
        let at = dest.as_mut_ptr() as u64;
        let cb = apr.at();
        assert_eq!(p.read_file(cb, 1, at, 0x200, 0x100), err::OK);
        assert_eq!(p.read_file(cb, 1, at + 0x400, 0x400, 0x2F00), err::OK);
        assert_eq!(p.read_file(cb, 1, at + 0x1000, 0x100, 0x4000), err::OK);
        let mut result = [u32::MAX; 2];
        let mut id = 0u32;
        assert_eq!(p.apr_submit(cb, 0, result.as_mut_ptr() as u64, &raw mut id as u64), err::OK);
        assert_eq!(p.apr_wait(id), err::OK);
        assert_eq!(result, [0, 0], "short and EOF reads are not errors");
        assert_eq!(&dest[..0x200], &data[0x100..0x300]);
        assert_eq!(&dest[0x400..0x500], &data[0x2F00..0x3000], "short read keeps its prefix");
        assert!(dest[0x500..0x800].iter().all(|&b| b == 0xEE), "nothing past the file end");
        assert!(dest[0x1000..0x1100].iter().all(|&b| b == 0xEE), "EOF read transfers nothing");
        // An unknown file fails the submission at its record.
        assert_eq!(p.reset(cb), err::OK);
        assert_eq!(p.read_file(cb, 1, at, 0x10, 0), err::OK);
        assert_eq!(p.read_file(cb, 99, at, 0x10, 0), err::OK);
        assert_eq!(p.apr_submit(cb, 0, result.as_mut_ptr() as u64, &raw mut id as u64), err::OK);
        assert_eq!(p.apr_wait(id), err::OK);
        assert_eq!(result, [err::ENOENT as u32, 0x14]);
    }

    #[test]
    fn a_read_into_an_unbacked_window_page_faults() {
        let path = temp_file("fault", &[1u8; 0x100]);
        let p = provider(&[(2, path)]);
        let mut apr = Cb::new(&p);
        let v = p.window_base().unwrap() + 0x20_0000;
        let cb = apr.at();
        assert_eq!(p.read_file(cb, 2, v, 0x100, 0), err::OK);
        let mut result = [u32::MAX; 2];
        let mut id = 0u32;
        assert_eq!(p.apr_submit(cb, 0, result.as_mut_ptr() as u64, &raw mut id as u64), err::OK);
        assert_eq!(p.apr_wait(id), err::OK);
        assert_eq!(result, [err::EFAULT as u32, 0]);
        assert_eq!(p.apr_submit(0, 0, 0, 0), err::EINVAL);
        assert_eq!(p.apr_submit(cb, 7, 0, 0), err::EINVAL);
        assert_eq!(p.amm_submit(apr.base(), 0, 0), err::EINVAL);
    }

    #[test]
    fn record_encodings_follow_the_reference() {
        assert_eq!(wait_on_counter_size(1, 0xff, 0, 0, 0, 0), Some(4));
        assert_eq!(wait_on_counter_size(1, 0x100, 0, 0, 0, 0), Some(8));
        assert_eq!(wait_on_counter_size(8, 1, 0, 0, 0, 0), None);
        assert_eq!(write_counter_size(1, 1, 0xfff, 0), Some(4));
        assert_eq!(write_counter_size(1, 1, 0x1000, 0), Some(8));
        assert_eq!(write_counter_size(128, 1, 1, 0), None);
        assert_eq!(write_address_record_size(2), 8);
        assert_eq!(write_address_record_size(4), 12);
        assert_eq!(write_address_record_size(1 << 34), 16);
        assert!(wait_satisfied(2, 2, 0) && !wait_satisfied(1, 2, 0));
        assert!(wait_satisfied(3, 2, 4) && !wait_satisfied(1, 2, 4));
        let record = counter_record(8, 0x0500_0006, 0x12);
        assert_eq!(record, [0x06, 0x01, 0x00, 0x05, 0x12, 0, 0, 0]);
    }
}
