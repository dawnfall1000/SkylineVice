"""Checked retail transient ownership, admission and retirement cuts."""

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
from installers.prim.attach_ps5_txd_views import _move


_EXPORTS = {
    "publish_pair": b"skylinevice_publish_scene_transient_half_pair",
    "retire_pair": b"skylinevice_retire_scene_transient_half_pair",
    "fence": b"skylinevice_quiesce_regular_transient_handoff",
    "coverage": b"skylinevice_report_transient_planner_coverage",
    "retire": b"skylinevice_retire_unlinked_transient_texture",
}
EXPORTS = tuple(_EXPORTS.values())

_A9_AA = {
    "publish": b"skylinevice_publish_transient_a9_aa",
    "retire": b"skylinevice_retire_transient_a9_aa",
    "native": b"skylinevice_transient_a9_aa_native",
}
A9_AA_EXPORTS = tuple(_A9_AA.values())


def _install(cuts, exports, scene_code, scene_code_rva, export_iat_rva,
             app_retarget, read_bytes):
    iats = {key: export_iat_rva(name) for key, name in exports.items()}
    start = scene_code_rva + len(scene_code)
    fragment = bytearray()
    patches = []
    for elf, original, emit in cuts:
        expected = bytes.fromhex(original)
        site = _pe(elf)
        if read_bytes(site, len(expected)) != expected:
            raise ValueError(f"Unexpected transient instructions at ELF {elf:#x}")
        thunk = _Thunk(start + len(fragment), site, original, iats)
        emit(thunk)
        fragment.extend(thunk.finish())
        patches.append((site, original, thunk.base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)


def _call_replay(thunk, symbol, *, boolean=False, setup=b"", relocation=()):
    thunk.emit(setup)
    thunk.image()
    thunk.call(symbol)
    thunk.emit("84c0" if boolean else "83f801")
    thunk.rel("0f84" if boolean else "0f87", "reject")
    thunk.restore()
    thunk.replay(*relocation)


def _publish_pair(ordinal):
    def emit(thunk):
        # RAX is the stock view wrapper after its original global store.
        setup = bytes.fromhex("4889c2488d8db6feffff4c8d45a0be")
        _call_replay(thunk, "publish_pair", boolean=True,
                     setup=setup + struct.pack("<I", ordinal))
    return emit


def _retire(register, relocation=()):
    def emit(thunk):
        _call_replay(thunk, "retire", boolean=True, setup=_move("rsi", register),
                     relocation=relocation)
    return emit


def _planner_coverage(thunk):
    # Stock has already collected the real list pointers under its lock.
    thunk.emit("4889d14889f24889fe")  # RCX=count, RDX=records, RSI=slot.
    thunk.image()
    thunk.call("coverage")
    # The validated subset does not own every selected view rebuild and use.
    # Empty stock lists bypass this call site and keep their original result.
    thunk.rel("e9", "reject")


def _reset(thunk):
    # The captured nonempty mode still owns console residency in this code.
    # Keep the stock zero-slot store, including the preceding CMP flags.
    thunk.rel("488b05", _pe(sym("RetailTransientRendererSlotCount")))
    thunk.emit("4885c0")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.replay(2, 7)


def install_transient_transition(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_bytes):
    cuts = (
        (sym("TransientTransitionCutsAnchor2"), "c4c1781107", _publish_pair(0)),
        (sym("TransientTransitionCutsAnchor3"), "66b8010066899da8feffff", _publish_pair(1)),
        (sym("TransientTransitionCutsAnchor4"), "488b1d6639a305",
         lambda t: _call_replay(t, "retire_pair", boolean=True, relocation=(3, 7))),
        # DB88 retries at D616, so this overwrite is only the first MOV.
        (sym("TransientTransitionCutsAnchor5"), "bb03000000", lambda t: _call_replay(t, "fence")),
        # Both hooks see the real backing after the title unlocks the list.
        (sym("TransientTransitionCutsAnchor6"), "4889dfe835000000", _retire("rbx", (4, 8))),
        (sym("TransientTransitionCutsAnchor7"), "498b45004c89ef", _retire("r13")),
    )
    _install(cuts, _EXPORTS, scene_code, scene_code_rva, export_iat_rva,
             app_retarget, read_bytes)


def install_transient_a9_aa(scene_code, scene_code_rva, export_iat_rva,
                            app_retarget, read_bytes):
    """Install the seven-image bank when the combined batch enables it."""
    def guard(thunk):
        thunk.test_mask("native")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(1, 5)

    cuts = (
        (sym("reference___stack_chk_guard_40c3ef8"), "488b05a9603206",
         lambda t: _call_replay(t, "publish", setup=_move("rsi", "rbx"), relocation=(3, 7))),
        (sym("RetireRetailA9AaTransientBank"), "554889e55350",
         lambda t: _call_replay(t, "retire", setup=_move("rsi", "rdi"))),
        (sym("GuardRetailA9AaLegacyUse"), "e8d746a602", guard),
    )
    _install(cuts, _A9_AA, scene_code, scene_code_rva, export_iat_rva,
             app_retarget, read_bytes)
