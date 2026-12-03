"""Typed Scaleform taps in the ordinary prepared-batch route (ELF VAs)."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_sf_publish",)
# op IDs 7/8 belong to the cache owner. None = replay an instruction window.
SITES = (
    (0x01A2043B, "e870340000", 0x01A238B0),  # material selector (ESI)
    (0x01A22184, "e877d4ffff", 0x01A1F600),  # normalized solid colour (RCX)
    (0x01A206D7, "488b0f488b5118", None),    # 2D clip rows in the parent scratch
    (0x01A20BC4, "488b0f488b5118", None),    # generated UV rows in the same scratch
    (0x01A204F2, "e829280000", 0x01A22D20),  # texture wrapper (RDI)
    (0x01A21276, "e8b5cc66fe", 0x0008DF30),  # publish just for this draw
    (0x01A2127B, "4d8bbe18210100", None),    # clear unconsumed receipt and replay
    (0x01A204F7, "410fb6cf498b4628", None),  # completed B slot (op 9)
)
OP_IDS = (0, 1, 2, 3, 4, 5, 6, 9)
WINDOWS = tuple((va, raw) for va, raw, _ in SITES)
ANCHORS = (
    (0x005128DD, "e8bed65001"),           # viewport parent / return 005128E2
    (0x00513FC3, "e8d8bf5001"),           # ordered parent / return 00513FC8
    (0x01A22ECB, "4f8964fd40"),           # B slot publication
    (0x01A22FCD, "49c7809800000000000000"), # consume the four authored words
)


def install_sf_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in WINDOWS + ANCHORS:
        if read_instructions(_pe(va), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected Scaleform publication window at ELF {va:#010x}")
    iats = {"bridge": export_iat_rva(EXPORTS[0])}
    fragment = bytearray()
    patches = []
    for op, (va, raw, callee) in zip(OP_IDS, SITES, strict=True):
        entry = scene_code_rva + len(scene_code) + len(fragment)
        t = _Thunk(entry, _pe(va), raw, iats)
        t.image()
        t.emit(b"\xbe" + op.to_bytes(4, "little"))   # ESI = operation
        t.emit("488b9424000200004889e9")             # RDX = saved frame; RCX = title RBP
        t.call("bridge")
        t.restore()
        if callee is None:
            t.replay()
        else:
            # Replay the CALL as a tail transfer with the exact original guest
            # return word; callees still see the original stack args and RAX.
            t.emit("50")
            t.rel("488d05", _pe(va) + 5)
            t.emit("48870424")
            t.rel("e9", _pe(callee))
        fragment.extend(t.finish())
        patches.append((_pe(va), raw, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
