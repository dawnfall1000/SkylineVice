"""Keep the retail Fx settings call in its original engine callback.

ELF 017519DE prepares a staged edit before the stock pending check; the
original CALL at 01751A26 and its original return PC drive application.
No alternate updater or renderer feature switches.
"""
from installers.symbols import sym
import struct

EXPORT = b"skylinevice_retail_quality_tick"
UPDATE_RETURN = sym("QualityLiveUpdateReturn")
GATE = sym("QualityLiveGate")
APPLY_CALL = sym("QualityLiveApplyCall")
CLEAR = sym("QualityLiveClear")
HOLDER = sym("QualityLiveHolder")
VTABLE = sym("QualityLiveVtable")
CMP_PENDING = bytes.fromhex("80bbf022000001")
ANCHORS = {
    GATE: CMP_PENDING.hex(),
    APPLY_CALL: "e8351b8202",
    UPDATE_RETURN: "ebd3cccccc",
    CLEAR: "c683f022000000",
    sym("QualityLiveAnchorsSite7"): "488db3a80e00004889df31d2",
    sym("QualityLiveAnchorsSite8"): "554889e55350",
    sym("QualityLiveAnchorsSite9"): "554889e5",
}


def owner_guard(base, code, emit_rip, reject_if, *, color=False):
    """Authenticate the actual app against holder+8, then the retail vptr.

    RBX is the updater's receiver (or color record app+0xC18 in 03F71250).
    R10/R11 are scratch and no guest call or dereference of an unknown
    receiver is needed. Call only *after* exact return-word comparison.
    """
    emit_rip(base, b"\x4c\x8b\x15", HOLDER)
    code.extend(bytes.fromhex("4d85d2"))
    reject_if(0x74)
    if color:
        code.extend(bytes.fromhex("4c8d9be8f3ffff4d395a08"))  # r11 = rbx-0xc18
    else:
        code.extend(bytes.fromhex("49395a08"))
    reject_if(0x75)
    emit_rip(base, b"\x4c\x8d\x15", VTABLE)
    code.extend(bytes.fromhex("4d3913" if color else "4c3913"))
    reject_if(0x75)


def install(scene_code, scene_rva, export_rva, read_instructions, retarget):
    for rva, expected in ANCHORS.items():
        if read_instructions(rva, len(expected) // 2).hex() != expected:
            raise ValueError(f"unexpected recurring quality bytes at PE RVA {rva:#x}")

    for site, replay, join, phase in (
        (GATE, CMP_PENDING, GATE + len(CMP_PENDING), 0),
        (UPDATE_RETURN, b"", CLEAR, 1),
    ):
        base = scene_rva + len(scene_code)
        code = bytearray(bytes.fromhex("504883ec084889de"))  # preserve RAX, align call, RSI=RBX
        def relative(op, target):
            code.extend(op + struct.pack("<i", target - (base + len(code) + len(op) + 4)))
        relative(b"\x48\x8d\x3d", 0)  # RDI=image base
        code.extend(b"\xba" + struct.pack("<I", phase))
        relative(b"\xff\x15", export_rva)
        code.extend(bytes.fromhex("4883c40858"))
        code.extend(replay)
        relative(b"\xe9", join)
        retarget(site, ANCHORS[site], base, b"\xe9")
        scene_code.extend(code)
