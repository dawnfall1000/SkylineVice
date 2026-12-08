"""Native libSceAmpr provider: point the title's AMPR / APR-execution PLT entries at the arena.

r152. The title's AppApr lanes and its streaming allocator are stock title code. Every
console operation they perform goes through 23 PLT entries (20 libSceAmpr, 3 libkernel APR
execution: submit, submit-and-get-result, wait). Each entry's `jmp [GOT]` (Kyty's binding)
becomes `jmp .svtext` -> `jmp [IAT]` of the arena export, so every caller (the title's
stubs 002ED3A0/002ED3B0 and 04387680..043879A0; a full rel32 scan of the text finds no
other reference) reaches `sv_stream_bridge::ampr_provider` with its original SysV
arguments. Kyty's GOT slots for these NIDs are no longer reached; the Kyty bridge rebinds
them to a logging trap. libkernel APR path resolution (w5fcCG+t31g, C+Khtbbx2g8,
ApkYaHb8Sek) stays with the executing base.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import struct

from installers.symbols import sym

PE_SHIFT = 0x10000

# (PLT symbol, NID, arena export, GOT slot ELF VA)
PLT = (
    ("Plt_sceAmprCommandBufferConstructor", "8aI7R7WaOlc", b"skylinevice_ampr_command_buffer_constructor", 0x0a3eb370),
    ("Plt_sceAmprCommandBufferDestructor", "GuchCTefuZw", b"skylinevice_ampr_command_buffer_destructor", 0x0a3eb378),
    ("Plt_sceAmprCommandBufferReset", "baQO9ez2gL4", b"skylinevice_ampr_command_buffer_reset", 0x0a3eb380),
    ("Plt_sceAmprCommandBufferSetBuffer", "N-FSPA4S3nI", b"skylinevice_ampr_command_buffer_set_buffer", 0x0a3eb388),
    ("Plt_sceAmprCommandBufferGetBufferBaseAddress", "RPCAhx-aabE", b"skylinevice_ampr_command_buffer_get_buffer_base_address", 0x0a3eb390),
    ("Plt_sceAmprCommandBufferGetCurrentOffset", "GnxKOHEawhk", b"skylinevice_ampr_command_buffer_get_current_offset", 0x0a3eb398),
    ("Plt_sceAmprCommandBufferWaitOnCounter", "cQb8Zr8Q0Y0", b"skylinevice_ampr_command_buffer_wait_on_counter", 0x0a3eb3a0),
    ("Plt_sceAmprCommandBufferWriteAddress", "j0+3uJMxYJY", b"skylinevice_ampr_command_buffer_write_address", 0x0a3eb3a8),
    ("Plt_sceAmprCommandBufferWriteCounter", "jK+yuYCI7MA", b"skylinevice_ampr_command_buffer_write_counter", 0x0a3eb3b0),
    ("Plt_sceAmprAprCommandBufferConstructor", "a8uLzYY--tM", b"skylinevice_ampr_apr_command_buffer_constructor", 0x0a3eb3b8),
    ("Plt_sceAmprAprCommandBufferDestructor", "Qs1xtplKo0U", b"skylinevice_ampr_apr_command_buffer_destructor", 0x0a3eb3c0),
    ("Plt_sceAmprAprCommandBufferReadFile", "mQ16-QdKv7k", b"skylinevice_ampr_apr_command_buffer_read_file", 0x0a3eb3c8),
    ("Plt_sceAmprAmmCommandBufferConstructor", "EDq5bqCqYpA", b"skylinevice_ampr_amm_command_buffer_constructor", 0x0a3eb3d0),
    ("Plt_sceAmprAmmCommandBufferDestructor", "pvUFDOHilnE", b"skylinevice_ampr_amm_command_buffer_destructor", 0x0a3eb3d8),
    ("Plt_sceAmprAmmCommandBufferMapAsPrt", "ZJCgt+aPHAU", b"skylinevice_ampr_amm_command_buffer_map_as_prt", 0x0a3eb3e0),
    ("Plt_sceAmprAmmCommandBufferAllocatePaForPrt", "d3lKWPM6odc", b"skylinevice_ampr_amm_command_buffer_allocate_pa_for_prt", 0x0a3eb3e8),
    ("Plt_sceAmprAmmCommandBufferUnmapToPrt", "3A2X6OCHtnA", b"skylinevice_ampr_amm_command_buffer_unmap_to_prt", 0x0a3eb3f0),
    ("Plt_sceAmprAmmGetVirtualAddressRanges", "wkQR9+xTFKY", b"skylinevice_ampr_amm_get_virtual_address_ranges", 0x0a3eb3f8),
    ("Plt_sceAmprAmmGiveDirectMemory", "Q07J7XpvhrU", b"skylinevice_ampr_amm_give_direct_memory", 0x0a3eb400),
    ("Plt_sceAmprAmmSubmitCommandBuffer", "lwS-7y3jcBI", b"skylinevice_ampr_amm_submit_command_buffer", 0x0a3eb408),
    ("Plt_sceKernelAprSubmitCommandBuffer", "eE4Szl8sil8", b"skylinevice_ampr_kernel_apr_submit_command_buffer", 0x0a3eb310),
    ("Plt_sceKernelAprSubmitCommandBufferAndGetResult", "ASoW5WE-UPo", b"skylinevice_ampr_kernel_apr_submit_command_buffer_and_get_result", 0x0a3eb318),
    ("Plt_sceKernelAprWaitCommandBuffer", "rqwFKI4PAiM", b"skylinevice_ampr_kernel_apr_wait_command_buffer", 0x0a3eb320),
)
EXPORTS = tuple(export for _, _, export, _ in PLT)


def install_native_ampr(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Retarget each PLT entry (checked `ff 25 <GOT>`) to a `.svtext` `jmp [iat]` thunk."""
    for name, nid, export, got in PLT:
        va = sym(name)
        stock = read_bytes(va + PE_SHIFT, 16)
        if stock[:2] != b"\xff\x25" or va + 6 + struct.unpack_from("<i", stock, 2)[0] != got \
                or stock[6] != 0x68 or stock[11] != 0xE9:
            raise ValueError(f"Unexpected PLT entry for {nid} at ELF {va:#x}: {stock.hex()}")
        thunk = scene_code_rva + len(scene_code)
        scene_code.extend(b"\xff\x25" + struct.pack("<i", export_iat_rva(export) - (thunk + 6)))
        app_retarget(va + PE_SHIFT, stock[:6].hex(), thunk, b"\xe9")
