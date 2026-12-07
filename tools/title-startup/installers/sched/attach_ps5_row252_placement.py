"""Checked retail row 252 native transient placement and its reset cut.

Takes over two cuts from ``attach_ps5_transient_transition.install_transient_transition``:
``0852FEF2`` (coverage report that always rejected) and ``0852FAC6`` (reset
guard). Remove both from that installer before adding this one; each RVA
must have exactly one detour.

Planner cut ``0852FEF2 [e8290d0000] -> 08530C20``: live-ins are the stock
drain's ``RDI=slot, RSI=scratch records (0x18 stride), RDX=count``. The thunk
calls ``skylinevice_place_transient_slot(image, slot, rows, count)``:

* 1: native placement published; restore and rejoin ``08530BC3``, the slot
  loop continuation after the stock final-view unlock (``08530BBE``). This
  skips the stock planner, the legacy table walk at ``0852FF57`` and the
  deferred/final view drains ``08530137..08530BBE`` for this slot only.
* 3: native allocation/device failure; ``INT 41`` (the planner-NULL assertion
  class at ``0852FEFC``) in the thunk, then a terminal UD2 loop.
  The survey stops at the marked INT41 instead of skipping into a legacy drain.
* anything else: focused terminal ``UD2``, tagged for the survey.

The stock planner itself stays fenced by ``attach_ps5_arena.py``
(``LEGACY_TRANSIENT_PLANNER`` UD2 at its entry); this cut never calls it.

Reset cut ``0852FAC6 [c6058b46e50500]`` (``mov byte [0E384158], 0`` in
``0852FA50``): calls ``skylinevice_reset_transient_placement(image)``; 0/1
restore flags and registers, replay the store and rejoin ``0852FACD`` (its
``JE`` consumes the flags of ``0852FABE``); 2 traps.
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

_SYMBOLS = {
    "place": b"skylinevice_place_transient_slot",
    "reset": b"skylinevice_reset_transient_placement",
}
EXPORTS = tuple(_SYMBOLS.values())

PLANNER = (sym("renderer_call_plan_transient_resources"), "e8290d0000")
RESET = (sym("Row252PlacementResetAnchor3"), "c6058b46e50500")
REJOIN = sym("Row252PlacementRejoin")
CUTS = (PLANNER, RESET)

# ABI and continuation anchors. Never part of a patch window.
ANCHORS = (
    (sym("MenuWitnessR63WindPlannerIngress"), "4c89e64c89fa488b7b18"),          # RSI=scratch RDX=count RDI=[rbx+18] slot
    (sym("Row252PlacementAnchorsAnchor5"), "4885c07502cd41"),                # stock NULL assertion
    (sym("Row252PlacementAnchorsAnchor6"), "4c8b3dfb1fea05"),                # reacquire physical pool 0E3D1F00
    (sym("PrimViewlistsAnchorsAnchor8"), "0fb77612488b74f2f8"),            # legacy descriptor ID/table 0E7BBC58
    (sym("PrimViewlistsAnchorsAnchor9"), "4c8b35ca1dea05"),                # deferred views 0E3D1F08
    (sym("PrimTextureviewAnchorsAnchor16"), "4c8b35c217ea05"),                # deferred views 0E3D1F10
    (sym("PrimViewlistsAnchorsAnchor11"), "4c8b3dd513ea05"),                # final views 0E3D1F18
    (sym("Row252PlacementAnchorsAnchor11"), "4c89f7e83d04adf7"),              # final-view unlock
    (REJOIN, "4c8b353613ea05488b055713ea05488b5318ffc2"),
    (sym("PrimViewlistsResetAnchor4"), "48833d6224ea0500"),              # CMP [0E3D1F28], 0 (flags for JE)
    (sym("Row252PlacementAnchorsAnchor13"), "0f849d020000"),
    (sym("Row252PlacementAnchorsAnchor14"), "488b05f421ea05"),                # unmap reads [0E3D1F38] (native leaves 0)
    # w2-18: the placement success jump bypasses these directory/alias loads too.
    (sym("Row252PlacementAnchorsAnchor15"), "488b1509bd2806"),                # renderer resource registry
    (sym("Row252PlacementAnchorsAnchor16"), "4c8b250de9e805"),                # aggregate table, first F08 branch
    (sym("Row252PlacementAnchorsAnchor17"), "4c8b253ce8e805"),                # aggregate table, second F08 branch
)


def install_row252_placement(scene_code, scene_code_rva, export_iat_rva,
                             app_retarget, read_instructions):
    """Append both thunks after checking every patch and anchor window."""
    for site, stock in (*ANCHORS, *CUTS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 252 bytes at ELF {site:#010x}")

    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []

    def begin(site, stock):
        entry = base + len(fragment)
        patches.append((_pe(site), stock, entry, b"\xe9"))
        return _Thunk(entry, _pe(site), stock, iats)

    t = begin(*PLANNER)
    t.emit("4889d14889f24889fe")  # RCX=count, RDX=records, RSI=slot
    t.image()
    t.call("place")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f803")
    t.rel("0f85", "invalid")
    # Allocation failure (3): keep the stock assertion class, but do not
    # jump to stock INT41: skipping that instruction enters the legacy drain.
    t.restore()
    t.emit("31c0cd410f0bebfc")  # NULL, INT41, terminal UD2/backedge
    t.at("native")
    t.restore()
    t.resume(REJOIN)
    t.at("invalid")
    t.restore()
    t.emit("0f0bebfc52323532")  # terminal UD2/backedge plus survey tag R252
    fragment.extend(t.finish())

    t = begin(*RESET)
    t.image()
    t.call("reset")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.restore()
    t.replay(2, 7)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
