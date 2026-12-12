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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_row180_synthesized_buffer"
_HALF_PRESENT = b"skylinevice_row180_synthesized_half_present"
_RETIRE = b"skylinevice_retire_row180_synthesized_buffer"
_NATIVE = b"skylinevice_row180_synthesized_native_mask"
_VIEW_RECORD = b"skylinevice_row180_synthesized_view_record"
EXPORTS = (_PREPARE, _HALF_PRESENT, _RETIRE, _NATIVE, _VIEW_RECORD)

_FACTORIES = (
    (sym("Row180SynthesizedBuffersFactoriesAnchor1"), "e8c7a9dcfa", 0),
    (sym("Row180SynthesizedBuffersFactoriesAnchor2"), "e8a2dadcfa", 1),
    (sym("Row180SynthesizedBuffersFactoriesAnchor3"), "e839a9dcfa", 2),
    (sym("Row180SynthesizedBuffersFactoriesAnchor4"), "e821dadcfa", 3),
    (sym("Row180SynthesizedBuffersFactoriesAnchor5"), "e832a8dcfa", 4),
)

# The original destruction order drops the half root, both explicit view
# publications, then their separate backings.
_RETIREMENT = (
    (sym("Row180SynthesizedBuffersRetirementAnchor6"), "488b3de7efc805", 4),
    (sym("Row180SynthesizedBuffersRetirementAnchor7"), "488b3dabf6ba05", 1),
    (sym("Row180SynthesizedBuffersRetirementAnchor8"), "488b3d9ff6ba05", 3),
    (sym("Row180SynthesizedBuffersRetirementAnchor9"), "488b3d6bf6ba05", 0),
    (sym("Row180SynthesizedBuffersRetirementAnchor10"), "488b3d5ff6ba05", 2),
)

_READS = (
    (sym("Row180SynthesizedBuffersReadsAnchor11"), "488b0df3dfed0b", 1),
    (sym("Row180SynthesizedBuffersReadsAnchor12"), "488b0d5adfed0b", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor13"), "488b0da6e8760b", 1),
    (sym("Row180SynthesizedBuffersReadsAnchor14"), "488b0d1fe8760b", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor15"), "488b0d8de7760b", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor16"), "488b0d4cca750b", 1),
    (sym("Row180SynthesizedBuffersReadsAnchor17"), "488b0dc5c9750b", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor18"), "488b0dd3c8750b", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor19"), "488b0da9bad405", 1),
    (sym("Row180SynthesizedBuffersReadsAnchor20"), "488b0d4cbad405", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor21"), "488b0def19d405", 1),
    (sym("Row180SynthesizedBuffersReadsAnchor22"), "488b052619d405", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor23"), "488b0d87a9e105", 4),
    (sym("Row180SynthesizedBuffersReadsAnchor24"), "488b0d9e10b505", 3),
    (sym("Row180SynthesizedBuffersReadsAnchor25"), "488b0584b8b405", 3),
)


def install_row180_synthesized_buffers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "half_present": export_iat_rva(_HALF_PRESENT),
        "retire": export_iat_rva(_RETIRE),
        "native": export_iat_rva(_NATIVE),
        "view_record": export_iat_rva(_VIEW_RECORD),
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

    check(sym("Row180C26AnchorsAnchor18"), "bf02000000e819652200")
    check(sym("Row180SynthesizedBuffersRow180SynthesizedBuffersAnchor27"), "83ff020f8561080000")
    check(sym("Row180SynthesizedBuffersRow180SynthesizedBuffersAnchor28"), "0f85d6000000")
    check(sym("Row180SynthesizedBuffersRow180SynthesizedBuffersAnchor29"), "4885c97514")
    check(sym("Row180SynthesizedBuffersRow180SynthesizedBuffersAnchor30"), "6685c0744c")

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
    thunk = begin(sym("Row180SynthesizedBuffersThunkAnchor31"), "4c392d8bc3a605")
    thunk.emit("4889ee")  # RSI original RBP.
    thunk.image()
    thunk.call("half_present")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.resume(sym("Row180SynthesizedBuffersRow180SynthesizedBuffersSite32"))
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
        if member in (1, 3):
            # Replace only the C0 load. Stock still compares, publishes and releases.
            thunk.test_mask("native", 1 << member)
            thunk.rel("0f84", "stock")
            thunk.image()
            thunk.emit(b"\xbe" + struct.pack("<I", member))
            thunk.call("view_record")
            thunk.emit("4885c0")
            thunk.rel("0f84", "reject")
            if original.startswith("488b05"):
                thunk.keep_result()
            elif original.startswith("488b0d"):
                # _SAVE stores the spill pointer at rsp+200h, RCX at spill+38h.
                thunk.emit("4c8b9c240002000049894338")
            else:
                raise ValueError(f"Unknown synthesized view load at ELF {site:#x}")
            thunk.restore()
            thunk.resume()
            thunk.at("stock")
            thunk.restore()
            thunk.replay(3, 7)
            fragment.extend(thunk.finish())
            continue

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
