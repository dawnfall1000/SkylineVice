"""Opcode-checked mode-two synthesized buffer producers and their readers."""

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

_PREPARE = b"skylinevice_prepare_row180_synthesized_buffer"
_HALF_PRESENT = b"skylinevice_row180_synthesized_half_present"
_RETIRE = b"skylinevice_retire_row180_synthesized_buffer"
_NATIVE = b"skylinevice_row180_synthesized_native_mask"
EXPORTS = (_PREPARE, _HALF_PRESENT, _RETIRE, _NATIVE)

_FACTORIES = (
    (0x066FEFC4, "e8c7a9dcfa", 0),
    (0x066FEFF9, "e8a2dadcfa", 1),
    (0x066FF052, "e839a9dcfa", 2),
    (0x066FF07A, "e821dadcfa", 3),
    (0x066FF159, "e832a8dcfa", 4),
)

# The original destruction order drops the half root, both explicit view
# publications, then their separate backings.
_RETIREMENT = (
    (0x064DC42A, "488b3de7efc805", 4),
    (0x064DC446, "488b3dabf6ba05", 1),
    (0x064DC462, "488b3d9ff6ba05", 3),
    (0x064DC47E, "488b3d6bf6ba05", 0),
    (0x064DC49A, "488b3d5ff6ba05", 2),
)

_READS = (
    (0x001ADAFE, "488b0df3dfed0b", 1),
    (0x001ADBA7, "488b0d5adfed0b", 3),
    (0x0091D24B, "488b0da6e8760b", 1),
    (0x0091D2E2, "488b0d1fe8760b", 3),
    (0x0091D374, "488b0d8de7760b", 3),
    (0x0092F0A5, "488b0d4cca750b", 1),
    (0x0092F13C, "488b0dc5c9750b", 3),
    (0x0092F22E, "488b0dd3c8750b", 3),
    (0x06340048, "488b0da9bad405", 1),
    (0x063400B5, "488b0d4cbad405", 3),
    (0x0634A102, "488b0def19d405", 1),
    (0x0634A1DB, "488b052619d405", 3),
    (0x06350A8A, "488b0d87a9e105", 4),
    (0x0653AA63, "488b0d9e10b505", 3),
    (0x0654027D, "488b0584b8b405", 3),
)


def install_row180_synthesized_buffers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "half_present": export_iat_rva(_HALF_PRESENT),
        "retire": export_iat_rva(_RETIRE),
        "native": export_iat_rva(_NATIVE),
    }
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected row 180 synthesized buffer bytes at ELF {site:#x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    check(0x064D898D, "bf02000000e819652200")
    check(0x066FEEDB, "83ff020f8561080000")
    check(0x066FF08D, "0f85d6000000")
    check(0x06350A85, "4885c97514")
    check(0x06350A9E, "6685c0744c")

    for site, original, member in _FACTORIES:
        thunk = begin(site, original)
        thunk.emit("488bb424000200004889ea")  # RSI saved arguments, RDX original RBP.
        thunk.emit(b"\xb9" + struct.pack("<I", member))
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")
        thunk.emit("31c0")
        thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        fragment.extend(thunk.finish())

    # A retained half-float root satisfies the genuine null-slot predicate.
    thunk = begin(0x066FF086, "4c392d8bc3a605")
    thunk.emit("4889ee")  # RSI original RBP.
    thunk.image()
    thunk.call("half_present")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.resume(0x066FF169)
    thunk.at("stock")
    thunk.restore()
    thunk.replay(3, 7)
    fragment.extend(thunk.finish())

    for site, original, member in _RETIREMENT:
        thunk = begin(site, original)
        thunk.emit(b"\xbe" + struct.pack("<I", member))
        thunk.image()
        thunk.call("retire")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for site, original, member in _READS:
        thunk = begin(site, original)
        # Preserve flags and the red zone. A stock bind needs no host call.
        thunk.code = bytearray.fromhex("488d6424809c50")
        if member == 4:
            # The original owner+290 predicate already selected the fallback.
            # An absent semantic reaches the stock no-bind branch.
            thunk.emit("6685c0")
            thunk.rel("0f84", "stock")
        thunk.test_mask("native", 1 << member)
        thunk.rel("0f84", "stock")
        thunk.emit("0f0b")
        thunk.at("stock")
        thunk.emit("589d488da42480000000")
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
