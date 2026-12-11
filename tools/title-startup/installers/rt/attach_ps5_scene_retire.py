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


from installers.symbols import sym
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
    (sym("ReadRetailSceneFullSizeTailGroupForRetirement"), "488b1d4436a305", sym("SceneRetireCutsSite2"), ((sym("RetailPackedSceneColorPrimary"), False),), ""),
    (sym("SceneRetireCutsAnchor3"), "488b1d8832a305", sym("SceneRetireCutsSite4"), (), "bb00000000"),
    (sym("ReadRetailSceneTailBufferCompanionForRetirement"), "488b1ddc2fa305", sym("SceneRetireCutsSite6"), (), "bb00000000"),
    (sym("SceneRetireCutsAnchor7"), "488b3d35332107", sym("SceneRetireCutsSite8"), ((sym("g_retailSceneTailColorAttachmentThird"), False),), "bb00000000"),
    (sym("SceneRetireCutsAnchor9"), "488b1d3523a305", sym("SceneRetireCutsSite10"),
     ((sym("g_retailSceneTailTextureA4D0Companion"), True), (sym("g_retailSceneTailTextureA4D0"), True)), "b800000000bf00000000"),
    # The reconstruction primary is unpublished before the four aliases.
    # Keep the native image alive here until the alias group retires.
    (sym("SceneRetireCutsAnchor11"), "488b1d5033a305", sym("SceneRetireCutsSite12"), ((sym("g_retailSceneRg16Attachment"), False),), ""),
    # Packed tinted-shadow pair (companion 0BF1A408, primary 0BF1A400). Stock
    # would pass the native CPU record to the engine free and its virtual
    # destructor. Native rejoin is the primary-slot retirement cut above
    # (064E6DC5); the skipped stock store is RetailSceneColorAttachment (0BF1A3A0).
    (sym("SceneRetireCutsAnchor13"), "488b1dfc36a305", sym("ReadRetailSceneFullSizeTailGroupForRetirement"), ((sym("RetailSceneColorAttachment"), False),), ""),
    # Scene13 sampled R32_FLOAT + writable companion. Overwrite exactly one
    # complete 7-byte MOV, not the carrier's 16-byte fingerprint (which splits
    # the next 11-byte store). Cold replay resumes at that store, 064E713E.
    # Native service replays it BEFORE alias/root unpublication under the lock.
    # RBX is zero at the original 71B1 join; preserve that continuation contract.
    (sym("SceneRetireCutsSite12"), "488b1df232a305", sym("SceneRetireCutsAnchor3"), (), "bb00000000"),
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
    '86191e9d036553310c798895df3c30acd5f0c9dfa34220e621ebaefec57f4ce5',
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
