"""r57 terrain page pass: callsite cuts at the six BindCpuStructuredBuffer calls of 0091F1A0.

`0091F1A0` (per terrain page record, called at 0354C631) binds the tile rows (handle word_C36C29A,
hash fc4cc2ef, stride 0x80) and the page constants (word_C36C29C, hash 5ca7cb60, stride 0x174)
through `00933580(ctx, handle, ptr, size, stride)`. Each cut publishes the engine arguments to
`skylinevice_terrain_cpu_bind(image, ctx, handle, ptr, size, stride)` and then tail-replays the
stock `00933580` with the original registers and return address (the CPU record stays stock).
Status 2 from the export is a focused UD2 at the site.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_terrain_cpu_bind",)
BINDER = sym("TerrainCpuBindsBinder")
CALLS = {
    sym("TerrainCpuBindsCallsSite2"): "e8f0420100",  # rows, null item:      rdx=[0C36F590], ecx=0x80, r8d=0x80
    sym("TerrainCpuBindsCallsSite3"): "e8ae420100",  # rows, item:           rdx=[item+D10], ecx=[item+CDC]<<7, r8d=0x80
    sym("TerrainCpuBindsCallsSite4"): "e876420100",  # rows, null item (profiled)
    sym("TerrainCpuBindsCallsSite5"): "e8c8410100",  # rows, item (profiled)
    sym("TerrainCpuBindsCallsSite6"): "e843420100",  # constants, null item: rdx=[0C36F588], ecx=r8d=0x174
    sym("TerrainCpuBindsCallsSite7"): "e895410100",  # constants, item:      rdx=[item+D08], ecx=r8d=0x174
}


def install_terrain_cpu_binds(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_instructions):
    for elf, raw in CALLS.items():
        if read_instructions(_pe(elf), 5) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected terrain structured bind call at ELF {elf:#010x}")
    # 00933580: test esi, esi; je; push rbp; mov rbp, rsp
    if read_instructions(_pe(BINDER), 8) != bytes.fromhex("85f67438554889e5"):
        raise ValueError(f"Unexpected structured CPU binder at ELF {BINDER:#010x}")
    iats = {"bind": export_iat_rva(EXPORTS[0])}
    for elf, raw in CALLS.items():
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(elf), raw, iats)
        # (ctx, handle, ptr, size, stride) -> (image, ctx, handle, ptr, size, stride)
        t.emit("4d89c1")  # mov r9, r8
        t.emit("4989c8")  # mov r8, rcx
        t.emit("4889d1")  # mov rcx, rdx
        t.emit("4889f2")  # mov rdx, rsi
        t.emit("4889fe")  # mov rsi, rdi
        t.image()
        t.call("bind")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.rel("e9", _pe(BINDER))  # tail replay, retains the original return
        fragment = t.finish()
        fragment.extend(b"\xeb\xfc")  # debugger skip cannot fall into another thunk
        app_retarget(_pe(elf), raw, base, b"\xe8")
        scene_code.extend(fragment)
