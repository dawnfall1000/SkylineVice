"""Scalar user-data producer cuts for the two verified ShallowWaterSim callers."""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_water_scalar_range",)
WRITER = sym("WaterScalarRangeWriter")
CALLS = {
    sym("WaterScalarRangeCallsSite2"): "e8fa957cfa",  # v27, rsi = rbp-0x3c, 1 dword at offset 0
    sym("WaterScalarRangeCallsSite3"): "e82a7e48fe",  # v39, rsi = rbp-0x2110, 2 dwords at offset 0
}


def install_water_scalar_range(scene_code, scene_code_rva, export_iat_rva,
                               app_retarget, read_instructions):
    for elf, raw in CALLS.items():
        if read_instructions(_pe(elf), 5) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected water scalar call at ELF {elf:#010x}")
    if read_instructions(_pe(WRITER), 8) != bytes.fromhex("554889e541574156"):
        raise ValueError(f"Unexpected graphics scalar writer at ELF {WRITER:#010x}")
    iats = {"write": export_iat_rva(EXPORTS[0])}
    for elf, raw in CALLS.items():
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(elf), raw, iats)
        t.emit("4189c889d14889f24889fe")  # shift RDI, RSI, EDX, ECX right by one
        t.image()
        t.call("write")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "stock")
        t.restore()
        t.emit("c3")                 # original return address from replaced call
        t.at("stock")
        t.restore()
        t.rel("e9", _pe(WRITER))      # tail replay, retains the original return
        fragment = t.finish()
        fragment.extend(b"\xeb\xfc")  # debugger skip cannot fall into another thunk
        app_retarget(_pe(elf), raw, base, b"\xe8")
        scene_code.extend(fragment)
