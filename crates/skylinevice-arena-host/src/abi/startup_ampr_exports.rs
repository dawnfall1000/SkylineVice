//! Native libSceAmpr provider exports (r152). The installer
//! `installers/stream/attach_ps5_native_ampr.py` points each of the title's
//! 22 libSceAmpr / libkernel APR-execution PLT entries at one of these
//! through `.svtext` (`jmp [iat]`), so the title's own stubs and lane
//! methods call them with their original SysV arguments. Kyty's libAmpr no
//! longer executes for the title. Implementation:
//! `sv_stream_bridge::ampr_provider`.
use sv_stream_bridge::ampr_provider::{PROVIDER, kernel_result};

fn p() -> &'static sv_stream_bridge::ampr_provider::AmprProvider {
    &PROVIDER
}

/// 8aI7R7WaOlc sceAmprCommandBufferConstructor
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_constructor(cb: u64) -> i32 {
    p().constructor(cb)
}

/// GuchCTefuZw sceAmprCommandBufferDestructor
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_destructor(cb: u64) -> i32 {
    p().destructor(cb)
}

/// baQO9ez2gL4 sceAmprCommandBufferReset
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_reset(cb: u64) -> i32 {
    p().reset(cb)
}

/// N-FSPA4S3nI sceAmprCommandBufferSetBuffer
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_set_buffer(cb: u64, buffer: u64, size: u32) -> i32 {
    p().set_buffer(cb, buffer, size)
}

/// RPCAhx-aabE sceAmprCommandBufferGetBufferBaseAddress
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_get_buffer_base_address(cb: u64) -> u64 {
    p().buffer_base(cb)
}

/// GnxKOHEawhk sceAmprCommandBufferGetCurrentOffset
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_get_current_offset(cb: u64) -> u64 {
    p().current_offset(cb)
}

/// cQb8Zr8Q0Y0 sceAmprCommandBufferWaitOnCounter_04_00
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_wait_on_counter(
    cb: u64,
    index: u8,
    access: u8,
    value: u64,
    compare: u8,
    mask_op: u8,
    mask: u64,
    flush: u8,
) -> i32 {
    p().wait_on_counter(cb, index, access, value, compare, mask_op, mask, flush)
}

/// j0+3uJMxYJY sceAmprCommandBufferWriteAddress_04_00
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_write_address(cb: u64, address: u64, value: u64, _flags: u32) -> i32 {
    p().write_address(cb, address, value)
}

/// jK+yuYCI7MA sceAmprCommandBufferWriteCounter_04_00
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_command_buffer_write_counter(
    cb: u64,
    index: u8,
    access: u8,
    value: u64,
    operation: u8,
    mode: u32,
) -> i32 {
    p().write_counter(cb, index, access, value, operation, mode)
}

/// a8uLzYY--tM sceAmprAprCommandBufferConstructor
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_apr_command_buffer_constructor(cb: u64, state0: u64, state1: u64) -> i32 {
    p().apr_constructor(cb, state0, state1)
}

/// Qs1xtplKo0U sceAmprAprCommandBufferDestructor (reference: no-op)
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_apr_command_buffer_destructor(_cb: u64) -> i32 {
    0
}

/// mQ16-QdKv7k sceAmprAprCommandBufferReadFile
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_apr_command_buffer_read_file(
    cb: u64,
    _reserved0: u64,
    _reserved1: u64,
    file_id: u32,
    destination: u64,
    size: u64,
    file_offset: u64,
) -> i32 {
    p().read_file(cb, file_id, destination, size, file_offset)
}

/// EDq5bqCqYpA sceAmprAmmCommandBufferConstructor (reference: no-op)
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_command_buffer_constructor(_cb: u64) -> i32 {
    0
}

/// pvUFDOHilnE sceAmprAmmCommandBufferDestructor (reference: no-op)
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_command_buffer_destructor(_cb: u64) -> i32 {
    0
}

/// ZJCgt+aPHAU sceAmprAmmCommandBufferMapAsPrt
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_command_buffer_map_as_prt(cb: u64, va: u64, size: u64) -> i32 {
    p().map_as_prt(cb, va, size)
}

/// d3lKWPM6odc sceAmprAmmCommandBufferAllocatePaForPrt
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_command_buffer_allocate_pa_for_prt(
    cb: u64,
    va: u64,
    size: u64,
    kind: i32,
    prot: i32,
) -> i32 {
    p().allocate_pa_for_prt(cb, va, size, kind, prot)
}

/// 3A2X6OCHtnA sceAmprAmmCommandBufferUnmapToPrt
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_command_buffer_unmap_to_prt(cb: u64, va: u64, size: u64) -> i32 {
    p().unmap_to_prt(cb, va, size)
}

/// wkQR9+xTFKY sceAmprAmmGetVirtualAddressRanges
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_get_virtual_address_ranges(start: u64, end: u64, multimap_start: u64, multimap_end: u64) {
    p().virtual_address_ranges(start, end, multimap_start, multimap_end)
}

/// Q07J7XpvhrU sceAmprAmmGiveDirectMemory
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_give_direct_memory(
    search_start: i64,
    search_end: i64,
    size: u64,
    align: u64,
    usage: i32,
    offset: u64,
) -> i32 {
    p().give_direct_memory(search_start, search_end, size, align, usage, offset)
}

/// lwS-7y3jcBI sceAmprAmmSubmitCommandBuffer
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_amm_submit_command_buffer(base: u64, bytes: u32, priority: u32) -> i32 {
    p().amm_submit(base, bytes, priority)
}

/// eE4Szl8sil8 sceKernelAprSubmitCommandBuffer (kernel result: -1 + errno)
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_kernel_apr_submit_command_buffer(cb: u64, priority: u32) -> i32 {
    kernel_result(p().apr_submit(cb, priority, 0, 0))
}

/// ASoW5WE-UPo sceKernelAprSubmitCommandBufferAndGetResult
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_kernel_apr_submit_command_buffer_and_get_result(
    cb: u64,
    priority: u32,
    result: u64,
    out_id: u64,
) -> i32 {
    kernel_result(p().apr_submit(cb, priority, result, out_id))
}

/// rqwFKI4PAiM sceKernelAprWaitCommandBuffer
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ampr_kernel_apr_wait_command_buffer(id: u32) -> i32 {
    kernel_result(p().apr_wait(id))
}
