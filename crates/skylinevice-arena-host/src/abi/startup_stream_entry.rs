//! Guest entry points that inject the arena's archive transaction lock.
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_header_reads;
use crate::startup_stream_scratch;
use crate::startup_texture_io::{self, TextureScatterSpan};

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_begin_startup_header_reads(
    count: u32,
    estimate: u64,
    flush: u32,
    wait: u32,
) -> bool {
    startup_header_reads::begin_startup_header_reads(&ARCHIVE_STARTUP, count, estimate, flush, wait)
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_append_startup_header_read(
    image: *const u8,
    file: *const u8,
    offset: u64,
    destination: *mut u8,
    bytes: u64,
) -> bool {
    unsafe { startup_header_reads::append_startup_header_read(&ARCHIVE_STARTUP, image, file, offset, destination, bytes) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_header_reads() -> i32 {
    startup_header_reads::finish_startup_header_reads(&ARCHIVE_STARTUP)
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_startup_stream_scratch(
    image: *const u8,
    pool: *const u8,
    credits: u32,
) -> i32 {
    unsafe { startup_stream_scratch::begin_startup_stream_scratch(&ARCHIVE_STARTUP, image, pool, credits) }
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_alloc_startup_stream_scratch(
    image: *const u8,
    allocator: *mut u8,
    bytes: u64,
    node: *const u8,
) -> usize {
    unsafe { startup_stream_scratch::alloc_startup_stream_scratch(&ARCHIVE_STARTUP, image, allocator, bytes, node) }
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_release_startup_stream_scratch(
    allocator: *const u8,
    address: usize,
    bytes: u64,
    node: *const u8,
) -> i32 {
    unsafe { startup_stream_scratch::release_startup_stream_scratch(&ARCHIVE_STARTUP, allocator, address, bytes, node) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_stream_scratch() -> i32 {
    startup_stream_scratch::finish_startup_stream_scratch(&ARCHIVE_STARTUP)
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_scratch_stage_seven(
    image: *const u8,
    pool: *const u8,
) -> i32 {
    unsafe { startup_stream_scratch::startup_scratch_stage_seven(&ARCHIVE_STARTUP, image, pool) }
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_scratch_promote_small_row(
    image: *const u8,
    node: *const u8,
    index: usize,
) -> i32 {
    unsafe { startup_stream_scratch::startup_scratch_promote_small_row(&ARCHIVE_STARTUP, image, node, index) }
}

/// # Safety
/// The pinned title call must satisfy the underlying stream operation ABI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_read_startup_texture_scatter(
    node: *const u8,
    file: *const u8,
    offset: u64,
    job: *const u8,
    spans: *const TextureScatterSpan,
    image: *const u8,
) -> i32 {
    unsafe { startup_texture_io::read_startup_texture_scatter(&ARCHIVE_STARTUP, node, file, offset, job, spans, image) }
}

/// # Safety
/// From 08AE51A5, pass the checked image and live R15/RCX primary pool nodes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_startup_scratch_exchange(
    image: *const u8,
    left: *const u8,
    right: *const u8,
) -> i32 {
    unsafe { startup_stream_scratch::begin_startup_scratch_exchange(image, left, right) }
}

/// # Safety
/// From 08AE523D, pass the same pointers after executing the stock exchange.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_startup_scratch_exchange(
    image: *const u8,
    left: *const u8,
    right: *const u8,
) -> i32 {
    unsafe { startup_stream_scratch::finish_startup_scratch_exchange(image, left, right) }
}

/// # Safety
/// The bridge supplies the current worker-owned node from the relocation call
/// at 08AE5506, before its descriptor set can move to another owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_resource_staging(node: *const u8) -> i32 {
    unsafe { startup_stream_scratch::startup_resource_staging(node) }
}
