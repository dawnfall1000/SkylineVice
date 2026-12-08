"""Row-180 primary UINT16 three-lane root (cell 0E4B53C8): reader observation only.

r197: the root is created by the shared owners (02F3FB60 -> 08541E80 -> 053260E0 ->
025D58D0 return 0532612E, startup_prim_grid_roots), its views and cache by the raw-view
owner (0135DB40). Factory 025D1E02, views 025D1E59, prewarm 025D3E87/97/A7, map
06AAD200, unmap 0625AC17 and retire 064DFAAE run stock; they are only byte-checked here.
The one thunk is a log-once observation before the reader's stock `call 0021EC00`
at 025DAED6: 025DBE00's batch record has no native consumer yet. Never a trap.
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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_BRIDGE = b"skylinevice_row180_uint16_three_lane"
EXPORTS = (_BRIDGE,)

READER = (sym("Row180Uint16ThreeLaneGuardsAnchor8"), "e8253dc4fd")  # call 0021EC00, RDI = shell.
# Stock sites the shared owners now serve: checked, never patched here.
STOCK_SITES = (
    (sym("Row180Uint16ThreeLaneRoot"), "e859dd9600"),  # 025D1E02 call 02F3FB60
    (sym("Row180Uint16ThreeLaneStartupAnchor3"), "e852a38b01"),  # 025D1E59 call 03E8C1B0 (views)
    (sym("Row180Uint16ThreeLaneStartupAnchor4"), "e8747f0000"),  # 025D3E87 call 025DBE00 (prewarm)
    (sym("Row180Uint16ThreeLaneStartupAnchor5"), "e8647f0000"),
    (sym("Row180Uint16ThreeLaneStartupAnchor6"), "e8547f0000"),
    (sym("Row180Uint16ThreeLaneGuardsAnchor7"), "e8fb1389fa"),  # 06AAD200 call 0133E600 (map)
    (sym("Row180Uint16ThreeLaneRetireAnchor2"), "8b056859fd07"),  # 064DFAAE teardown
)
_ANCHORS = (
    (sym("Row180Uint16ThreeLaneAnchorsAnchor11"), "6a3968ff0000006888000000"),  # Factory stack arguments.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor12"), "4883c42084c07547"),  # Stack drop and AL test.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor13"), "48891d8835ee0bc605c535ee0b02c705bf35ee0b00000000"),
    (sym("Row180Uint16ThreeLaneAnchorsAnchor19"), "488dbb90000000498b54c740"),  # Reader lane view.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor20"), "488d3519a5ed0b01c9e8fa0e0000"),  # Reader 025DBE00.
    (sym("Row180Uint16ThreeLaneAnchorsAnchor21"), "84c0741d488b030fb7480c"),  # Map result use.
)


def _original_call(t):
    # Enter the original callee with the exact return word and stack layout.
    target = t.site + 5 + struct.unpack_from("<i", t.original, 1)[0]
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", target)


def reader_thunk(base, iat):
    """(image, shell) log-once bridge; its result is ignored, the stock call always follows."""
    elf, original = READER
    t = _Thunk(base, _pe(elf), original, {"bridge": iat})
    t.emit("4889fe")  # RSI = original RDI (shell) before the image base lands in RDI.
    t.image()
    t.call("bridge")
    t.restore()
    _original_call(t)
    return t.finish()


def install_row180_uint16_three_lane(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    """Byte-check the stock sites and append the reader observation thunk."""
    for elf, stock in (READER, *STOCK_SITES, *_ANCHORS):
        expected = bytes.fromhex(stock)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 primary UINT16 bytes at ELF {elf:#x}")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(reader_thunk(base, export_iat_rva(_BRIDGE)))
    app_retarget(_pe(READER[0]), READER[1], base, b"\xe9")
