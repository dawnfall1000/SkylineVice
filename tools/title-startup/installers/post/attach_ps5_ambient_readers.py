"""Ambient A8/Sky consumer frontiers; default OFF, no native-success path.

These are guards until native pass owners use the Rust typed reader. Stock
indirect calls are tail-replayed so the original return word and stack survive.
"""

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


import struct
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_ambient_reader_guard", b"skylinevice_ambient_list_access")
LIST = (0x02D75983, "488b05aefb330a488b5008")  # load list alias, then unconditionally deref +8
LIST_JOIN = 0x02D759CC  # no-args handoff: the existing args bridge still runs here
# A8's remaining +A0 bind is behind the corresponding +188 access call.
# D0B5520 is already accessed before the Classify arm even in mode 1.
# The two +98 calls select D0B5520 only on opposite D0B5604 predicates.
WINDOWS = (
    (0x02D75AA4, "ff9088010000"),
    (0x062F417A, "ff9088010000"),
    (0x02D75B0E, "ff90b8020000"),
    (0x02D76098, "ff9098000000"),
    (0x02D76156, "ff9098000000"),
)


def guard_thunk(base, site, original, iat):
    t = _Thunk(base, _pe(site), original, {"guard": iat})
    t.emit(b"\xbe" + struct.pack("<I", site))  # SysV RSI = exact ELF site
    t.image()
    t.call("guard")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    # FF /2 CALL r/m64 -> FF /4 JMP r/m64. The preceding E8 pushed
    # site+5, so restore the stock return site+6 without changing flags.
    t.emit("488d6424f8")  # lea rsp,[rsp-8]
    t.emit("48890424")    # save incoming RAX
    t.rel("488d05", _pe(site) + len(t.original))
    t.emit("4889442408")  # replace the E8 return word
    t.emit("58")          # restore incoming RAX (vtable)
    t.emit(bytes([0xFF, 0xA0]) + t.original[2:])
    return t.finish()


def list_access_thunk(base, iat):
    site, original = LIST
    t = _Thunk(base, _pe(site), original, {"access": iat})
    t.emit("4c89e6")  # live R12 = render context for access bookkeeping
    t.image()
    t.call("access")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.resume(LIST_JOIN)
    t.at("stock")
    t.restore()
    t.replay(3, 7)
    return t.finish()


def install_ambient_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, enable=False):
    if not enable:
        return 0
    for site, original in (*WINDOWS, LIST):
        raw = bytes.fromhex(original)
        if read_bytes(_pe(site), len(raw)) != raw:
            raise ValueError(f"Unexpected ambient reader window at ELF {site:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    pending, fragment = [], bytearray()
    for site, original in WINDOWS:
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(guard_thunk(entry, site, original, iat))
        pending.append((_pe(site), original, entry, b"\xe8"))
    site, original = LIST
    entry = scene_code_rva + len(scene_code) + len(fragment)
    fragment.extend(list_access_thunk(entry, export_iat_rva(EXPORTS[1])))
    pending.append((_pe(site), original, entry, b"\xe9"))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(pending)
