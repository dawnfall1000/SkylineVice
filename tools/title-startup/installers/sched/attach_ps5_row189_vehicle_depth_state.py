"""Checked row 189 vehicle interior color-state witness (stock IDs only).

The native MapColorKey decoder can lower KEY, but no row 189 owner supplies
both the warmup and the runtime draw yet. This optional hook only validates
RDI before tail-calling the original interner. Do not remove the AX store or
route either stock reader to an unpopulated slot on the strength of this hook.
"""

from installers.symbols import sym
import struct

EXPORTS = ()
_PE_SHIFT = 0x10000
CALL = sym("Row189VehicleDepthStateCall")
STORE = sym("Row189VehicleDepthStateStore")
INTERNER = sym("Row189VehicleDepthStateInterner")
STATE_GLOBAL = sym("Row189VehicleDepthStateStateGlobal")
WARMUP_READ = sym("Row189VehicleDepthStateWarmupRead")
RUNTIME_READ = sym("Row189VehicleDepthStateRuntimeRead")

_RT0 = bytes.fromhex("01 02 02 05 02 02 05 03")
_DEFAULT = bytes.fromhex("00 02 01 01 02 01 01 0f")
KEY = bytes.fromhex("00 01 00 00") + _RT0 + _DEFAULT * 7
_STOCK_CALL = "e8cd0570fd"
_CHECKS = (
    (sym("Row189RestVehicleChecksAnchor50"), bytes.fromhex(
        "c4e27d19056c930306c5fc100d5cd90206488d7dac8905ba55e806"
        "c70700010000c5fc114724c5fc114f04")),
    (sym("Row189VehicleDepthStateChecksAnchor8"), b"vehicleinteriordepthbounds\0"),
    (sym("Row189RestVehicleChecksTable56"), KEY[4:36]),
    (sym("ArenaAttachTable452"), _DEFAULT),
    (CALL, bytes.fromhex(_STOCK_CALL)),
    (STORE, bytes.fromhex("668905a255e806")),
    (WARMUP_READ, bytes.fromhex("440fb7254b55e806")),
    (RUNTIME_READ, bytes.fromhex("0fb70df9a6880766398828220100740e"
                                  "668988282201008088b223010020")),
    (INTERNER, bytes.fromhex("554889e54156534c8d35a255030d")),
)


def _build_check(base, stock_target):
    # The replaced E8 supplies the original return. Preserve RFLAGS and all
    # registers and tail-jump; the stock callee then sees the original RSP.
    code = bytearray(b"\x9c")  # pushfq
    reject_fixups = []
    for offset in range(0, len(KEY), 4):
        code += bytes((0x81, 0x7f, offset)) + KEY[offset:offset + 4]
        code += b"\x0f\x85"  # jne reject
        reject_fixups.append(len(code))
        code += b"\0" * 4
    code += b"\x9d\xe9"  # popfq; jmp original interner
    code += struct.pack("<i", stock_target - (base + len(code) + 4))
    reject = len(code)
    code += b"\x9d\x0f\x0b"  # popfq; ud2 at this producer
    for at in reject_fixups:
        struct.pack_into("<i", code, at, reject - at - 4)
    return code


def install_row189_vehicle_depth_state(scene_code, scene_code_rva,
                                       app_retarget, read_instructions):
    """Append the checked thunk; leave declarations, stores and readers stock."""
    for elf, expected in _CHECKS:
        rva = elf + _PE_SHIFT
        if read_instructions(rva, len(expected)) != expected:
            raise ValueError(f"Unexpected row 189 vehicle depth-state bytes at PE {rva:#x}")
    base = scene_code_rva + len(scene_code)
    code = _build_check(base, INTERNER + _PE_SHIFT)
    app_retarget(CALL + _PE_SHIFT, _STOCK_CALL, base, b"\xe8")
    scene_code.extend(code)
