"""Dedicated primary UINT16 row-180 startup/cache cuts and first-use guards."""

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

_BRIDGE = b"skylinevice_row180_uint16_three_lane"
EXPORTS = (_BRIDGE,)

_ROOT = sym("Row180Uint16ThreeLaneRoot")
_STARTUP = (
    (_ROOT, "e859dd9600"),
    (sym("Row180Uint16ThreeLaneStartupAnchor3"), "e852a38b01"),
    (sym("Row180Uint16ThreeLaneStartupAnchor4"), "e8747f0000"),
    (sym("Row180Uint16ThreeLaneStartupAnchor5"), "e8647f0000"),
    (sym("Row180Uint16ThreeLaneStartupAnchor6"), "e8547f0000"),
)
_GUARDS = (
    (sym("Row180Uint16ThreeLaneGuardsAnchor7"), "e8fb1389fa"),  # Before stock map and its root-0 read on success.
    (sym("Row180Uint16ThreeLaneGuardsAnchor8"), "e8253dc4fd"),  # Before selector and legacy binder/batch publication.
)
_RETIRE = (sym("Row180Uint16ThreeLaneRetireAnchor2"), "8b056859fd07")
_ANCHORS = (
    (sym("Row180StrideTwoRow180StrideTwoAnchor9"), "e8440010fc"),  # Row caller.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor10"), "e8eddaffff"),  # Factory caller.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor11"), "6a3968ff0000006888000000"),  # Pre-CALL stack arguments.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor12"), "4883c42084c07547"),  # Stack drop and AL test.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor13"), "48891d8835ee0bc605c535ee0b02c705bf35ee0b00000000"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor14"), "ebd9"),  # Keep original shell and scalar publication.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor15"), "4c8d3db015ee0b4c8d65b831c9488b055315ee0b"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor16"), "4c89e74c89fe4889da31c9"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor17"), "4c89e74c89fe4c89f231c9"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor18"), "488b15e515ee0b"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor19"), "488dbb90000000498b54c740"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor20"), "488d3519a5ed0b01c9e8fa0e0000"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor21"), "84c0741d488b030fb7480c"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor22"), "85c00f85f1140000"),
)


def _original_call(t):
    # Enter the original callee with the exact return word and stack layout.
    target = t.site + 5 + struct.unpack_from("<i", t.original, 1)[0]
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", target)


def install_row180_uint16_three_lane(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    """Append checked thunks without patching shared root or binder bodies."""
    specs = (*_STARTUP, *_GUARDS, _RETIRE)
    for elf, stock in (*specs, *_ANCHORS):
        expected = bytes.fromhex(stock)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 primary UINT16 bytes at ELF {elf:#x}")

    iats = {"bridge": export_iat_rva(_BRIDGE)}
    base = scene_code_rva + len(scene_code)
    fragment, pending = bytearray(), []
    for elf, stock in specs:
        t = _Thunk(base + len(fragment), _pe(elf), stock, iats)
        pending.append((t.site, stock, t.base, b"\xe9"))
        # SysV ABI: (image, site, _SAVE spill, original RBP, original RBX).
        t.emit(b"\xbe" + struct.pack("<I", elf))
        t.emit("488b9424000200004889e94989d8")
        t.image()
        t.call("bridge")
        if (elf, stock) in _STARTUP:
            if elf == _ROOT:
                t.emit("83f803")
                t.rel("0f84", "false")
            t.emit("83f801")
            t.rel("0f85", "reject")
            t.restore()
            if elf == _ROOT:
                t.emit("b001")  # Keep the original AL consumer and stack cleanup.
            t.resume()
            if elf == _ROOT:
                t.at("false")
                t.restore()
                t.emit("b000")  # Original caller diagnostics run and may publish the shell.
                t.resume()
        else:
            t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            if (elf, stock) == _RETIRE:
                t.replay(2, 6)
            else:
                _original_call(t)
        fragment.extend(t.finish())
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(fragment)
