"""Lower the verified owner groups of retail scene-target retirement (ELF VAs)."""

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


import hashlib
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.post.attach_ps5_transient_transition import _install

_EXPORTS = {"retire_scene": b"skylinevice_retire_startup_scene_group"}
EXPORTS = tuple(_EXPORTS.values())

# First instruction, original bytes, stock rejoin after successful retirement,
# and flag-free native-path replay of previous-group null stores omitted by
# the jump. The remaining originals are still in place for cold stock replay.
# 8074 rejoins at the null TEST of the final sampled alias; RDI must be zero.
CUTS = (
    (0x064E6DC5, "488b1d4436a305", 0x064E6E85, ((0x0BF1A400, False),), ""),
    (0x064E71B1, "488b1d8832a305", 0x064E727E, (), "bb00000000"),
    (0x064E7485, "488b1ddc2fa305", 0x064E74F4, (), "bb00000000"),
    (0x064E78BC, "488b3d35332107", 0x064E79FF, ((0x0BF1A618, False),), "bb00000000"),
    (0x064E8074, "488b1d3523a305", 0x064E8102,
     ((0x0BF1A4D8, True), (0x0BF1A4D0, True)), "b800000000bf00000000"),
    # The reconstruction primary is unpublished before the four aliases.
    # Keep the native image alive here until the alias group retires.
    (0x064E70D1, "488b1d5033a305", 0x064E7137, ((0x0BF1A5D0, False),), ""),
    # Packed tinted-shadow pair (companion 0BF1A408, primary 0BF1A400). Stock
    # would pass the native CPU record to the engine free and its virtual
    # destructor. Native rejoin is the primary-slot retirement cut above
    # (064E6DC5); the skipped stock store is RetailSceneColorAttachment (0BF1A3A0).
    (0x064E6D05, "488b1dfc36a305", 0x064E6DC5, ((0x0BF1A3A0, False),), ""),
)


def _emit(rejoin, neighbor_stores, registers):
    def emit(thunk: _Thunk):
        thunk.emit(b"\xbe" + struct.pack("<I", thunk.site - 0x10000))
        thunk.image()
        thunk.call("retire_scene")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.rel("0f82", "stock")
        thunk.restore()
        thunk.emit(registers)
        for cell, via_rax in neighbor_stores:
            if via_rax:
                thunk.rel("488905", cell + 0x10000)
            else:
                thunk.rel("48c705", cell + 0x10000 - 4)
                thunk.emit("00000000")
        thunk.resume(rejoin)
        thunk.at("stock")
        thunk.restore()
        thunk.replay(3, 7)
    return emit


# Check the stock continuation bodies too: the native rejoin must not silently
# bypass a different installer's instrumentation or an overlapping new owner.
_SPAN_DIGESTS = (
    '99448a9d68790319731850050603245dd1c3c029d13ac4651dca7d8b6b93ca17',
    '5f3931c8295e805e7109def204321ca5ac77a9993b54b7034781d9b318b61d04',
    'fc6167b21a88af3f6c0b5f3aec91844386b84e73960267184896a90495d4eee6',
    '8303ee15e5646e2f24abd10c23df2426b805d08bc3f2905113f1277b10f308a1',
    '1aa852cf733dc4a01b1157bbd66fa1a4ba3e98ed784fa132e5b552afde498f7a',
    'eb62bdabec4a8feda4185f2880ff3e32b3989a26eb3ec1baf6aeac619c0e5485',
    'ef895a655aa3151848950900fa4303fdce0c2ff04ac6edb418a696e54dac68f7',
)


def install_scene_retire(scene_code, scene_code_rva, export_iat_rva,
                         app_retarget, read_bytes):
    for (site, _, join, *_), digest in zip(CUTS, _SPAN_DIGESTS, strict=True):
        if hashlib.sha256(read_bytes(site + 0x10000, join - site)).hexdigest() != digest:
            raise ValueError(f'Scene retirement span mismatch at ELF {site:#x}')
    _install(tuple((site, original, _emit(join, stores, registers))
                   for site, original, join, stores, registers in CUTS),
             _EXPORTS, scene_code, scene_code_rva, export_iat_rva,
             app_retarget, read_bytes)
