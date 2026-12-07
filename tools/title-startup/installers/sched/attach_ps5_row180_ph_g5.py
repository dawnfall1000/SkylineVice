"""Checked row 180 post-hair G5 cuts (ledger C15, C20, C22, C24, C25, C27, C29).

One producer cut per stock constructor call (39 distinct ELF call sites, see
`_CUTS`): each is a JMP detour that saves the original register frame and
calls `skylinevice_row180_ph_g5_cut(image, site, frame, rbp, rbx, r13)`. The
owner admits only when the enclosing return word ([rbp+8]), every register,
every stack argument and the cold guest cell match the pinned recipe. Results:
0 replays the stock call with its original return word and stack arguments;
1 (native) and 3 (native allocation failed) resume after the call with RAX = 0,
so the stock store publishes null exactly as a failed stock factory does;
4 (record) resumes after the call with the saved RAX, which the owner set to a
native engine root record built by the shared grid-root owner (readback ring
shells of 03A6DB80, enclosing return word 03A6DBD9); anything else is a focused
UD2.

Guest cells stay null for admitted owners. Every direct RIP load of a withheld
cell outside the producer span (`_READS`) is guarded by
`skylinevice_row180_ph_g5_status` and traps while native ownership or its
tombstone exists. The stock teardown loads (`_TEARDOWN`) call
`skylinevice_row180_ph_g5_retire(image, cell)` and replay the load (null).
053B9DD0 retires withheld shell slots by the incoming shell identity before
replaying the original destructor. Address-of uses (LEA) of the cells and the
two array-pointer reloads in the 0C59FDF8/0C59FE00 release loops are not guarded;
see target/handoff-ph-g5.md for the residual list.

Run as a script for a byte-check preflight: it applies the installer to an
in-memory copy of a PE with placeholder IAT slots and writes a JSON report.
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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "cut": b"skylinevice_row180_ph_g5_cut",
    "retire": b"skylinevice_row180_ph_g5_retire",
    "retire_shell": b"skylinevice_row180_ph_g5_retire_shell",
    "status": b"skylinevice_row180_ph_g5_status",
}
EXPORTS = tuple(_SYMBOLS.values())

# (ELF call site, original `call rel32`). Same set as ROWS in
# startup_row180_ph_g5.rs (checked by test_ps5_row180_ph_g5.py).
_CUTS = (
    (sym("Row180PhG5CutsAnchor6"), "e850cbffff"),
    (sym("Row189ResourcesRoot"), "e8a5240000"),
    (sym("Row189ResourcesRoot2"), "e873240000"),
    (sym("Row189ResourcesRoot3"), "e848240000"),
    (sym("Row180PhG5CutsAnchor10"), "e898130000"),
    (sym("Row180PhG5CutsAnchor11"), "e8d695d8fe"),
    (sym("Row180PhG5CutsAnchor12"), "e81d130000"),
    (sym("Row180PhG5CutsAnchor13"), "e8c284effe"),
    (sym("Row180PhG5CutsAnchor14"), "e83795d8fe"),
    (sym("Row180PhG5CutsAnchor15"), "e850120000"),
    (sym("Row180PhG5CutsAnchor16"), "e88794d8fe"),
    (sym("Row180PhG5CutsAnchor17"), "e8ce110000"),
    (sym("Row180PhG5CutsAnchor18"), "e86f83effe"),
    (sym("Row180PhG5CutsAnchor19"), "e8ea93d8fe"),
    (sym("CallKeyedTextureFromDepthWrapper"), "e815000000"),
    (sym("Row180PhG5CutsAnchor21"), "e84efaffff"),
    (sym("Row180PhG5CutsAnchor22"), "e85caab3fd"),
    (sym("Row180PhG5CutsAnchor23"), "e8e86b25fc"),
    (sym("Row180PhG5CutsAnchor24"), "e8b16b25fc"),
    (sym("Row180PhG5CutsAnchor25"), "e87a6b25fc"),
    (sym("Row180PhG5CutsAnchor26"), "e8b6edfdfa"),
    (sym("Row180PhG5CutsAnchor27"), "e897edfdfa"),
    (sym("Row180PhG5CutsAnchor28"), "e878edfdfa"),
    (sym("Row180PhG5CutsAnchor29"), "e877dc14fb"),
    (sym("Row180PhG5CutsAnchor30"), "e858dc14fb"),
    (sym("Row180PhG5CutsAnchor31"), "e867a23efd"),
    (sym("Row180PhG5CutsAnchor32"), "e8fda13efd"),
    (sym("Row180PhG5CutsAnchor33"), "e88ba13efd"),
    (sym("Row180PhG5CutsAnchor34"), "e819a13efd"),
    (sym("Row180PhG5CutsAnchor35"), "e8a7a03efd"),
    (sym("Row180PhG5CutsAnchor36"), "e835a03efd"),
    (sym("Row180PhG5CutsAnchor37"), "e880d20ffc"),
    (sym("Row180PhG5CutsAnchor38"), "e848d20ffc"),
    (sym("Row180PhG5CutsAnchor39"), "e8d412fffa"),
    (sym("Row180PhG5CutsAnchor40"), "e84b54e8fa"),
    (sym("Row180PhG5CutsAnchor41"), "e82354e8fa"),
    (sym("Row180PhG5CutsAnchor42"), "e82112fffa"),
    (sym("Row180PhG5CutsAnchor43"), "e8e811fffa"),
    (sym("Row180PhG5CutsAnchor44"), "e87d11fffa"),
)
CUT_SITES = [site for site, _ in _CUTS]

# (ELF load, original bytes, guest cell): every direct RIP qword load of a
# withheld cell outside the producer spans, from a whole-image scan of the
# executable PT_LOAD. Replayed on the stock arm; native ownership traps.
_READS = (
    (sym("Row180PhG5ReadsAnchor45"), "488b15aaa74e0c", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5ReadsAnchor47"), "488b1564a74e0c", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5ReadsAnchor49"), "488b152ca74e0c", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5ReadsAnchor51"), "488b0581a64e0c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor53"), "488b054ca64e0c", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor55"), "2e488b0d76a54e0c", sym("Row180PhG5ReadsGlobal56")),
    (sym("Row180PhG5ReadsAnchor57"), "2e488b0d44a54e0c", sym("Row180PhG5ReadsGlobal58")),
    (sym("Row180PhG5ReadsAnchor59"), "488b0581a34e0c", sym("Row180PhG5ReadsGlobal56")),
    (sym("Row180PhG5ReadsAnchor61"), "488b0541a34e0c", sym("Row180PhG5ReadsGlobal58")),
    (sym("Row180PhG5ReadsAnchor63"), "488b0578874e0c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor65"), "488b0521874e0c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor67"), "488b15b1844e0c", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5ReadsAnchor69"), "488b157c844e0c", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5ReadsAnchor71"), "488b050e844e0c", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5ReadsAnchor73"), "488b055d834e0c", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5ReadsAnchor75"), "488b0d6d824e0c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor77"), "488b05f3814e0c", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor79"), "488b0553814e0c", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor81"), "488b0da6804e0c", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5ReadsAnchor83"), "488b05fc7f4e0c", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5ReadsAnchor85"), "488b0d3e7f4e0c", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5ReadsAnchor87"), "488b0d767e4e0c", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5ReadsAnchor89"), "488b15157c4e0c", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5ReadsAnchor91"), "488b15da7b4e0c", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5ReadsAnchor93"), "488b15a67b4e0c", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5ReadsAnchor95"), "488b153b7b4e0c", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor97"), "488b15ff7a4e0c", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor99"), "488b0dfd8a340c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor101"), "488b0daf8a340c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor103"), "488b05338a340c", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor105"), "488b05f889340c", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor107"), "488b159989340c", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor109"), "488b151f89340c", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor111"), "488b15b4a7240c", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor113"), "488b159ea7240c", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor115"), "488b158a2cc80b", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor117"), "488b15452cc80b", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor119"), "46488b0d6236c70b", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5ReadsAnchor121"), "46488b0d1836c70b", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5ReadsAnchor123"), "46488b0dce35c70b", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5ReadsAnchor125"), "488b152b0ec70b", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor127"), "488b15ec0dc70b", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor129"), "488b15a23da40b", sym("Row180PhG5ReadsGlobal130")),
    (sym("Row180PhG5ReadsAnchor131"), "488b155f3da40b", sym("Row180PhG5ReadsGlobal130")),
    (sym("Row180PhG5ReadsAnchor133"), "488b05f71dc90a", sym("Row180PhG5ReadsGlobal134")),
    (sym("Row180PhG5ReadsAnchor135"), "488b15f81cc90a", sym("Row180PhG5ReadsGlobal134")),
    (sym("Row180PhG5ReadsAnchor137"), "4c8b259109c90a", sym("Row180PhG5ReadsGlobal134")),
    (sym("Row180PhG5ReadsAnchor139"), "4c8b358209c90a", sym("Row180PhG5ReadsGlobal140")),
    (sym("Row180PhG5ReadsAnchor141"), "2e488b0dd0e4a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor143"), "2e488b0d84e4a70b", sym("Row180PhG5ReadsGlobal144")),
    (sym("Row180PhG5ReadsAnchor145"), "2e488b0d38e4a70b", sym("Row180PhG5ReadsGlobal146")),
    (sym("Row180PhG5ReadsAnchor147"), "40488b0dece3a70b", sym("Row180PhG5ReadsGlobal148")),
    (sym("Row180PhG5ReadsAnchor149"), "488b0d87e3a70b", sym("Row180PhG5ReadsGlobal150")),
    (sym("Row180PhG5ReadsAnchor151"), "488b0516dda70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor153"), "488b05cbdca70b", sym("Row180PhG5ReadsGlobal144")),
    (sym("Row180PhG5ReadsAnchor155"), "488b055fdaa70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor157"), "488b15e3d7a70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor159"), "488b05a3d7a70b", sym("Row180PhG5ReadsGlobal148")),
    (sym("Row180PhG5ReadsAnchor161"), "488b3583d5a70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor163"), "488b35acd1a70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor165"), "488b05eca3a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor167"), "488b059aa3a70b", sym("Row180PhG5ReadsGlobal144")),
    (sym("Row180PhG5ReadsAnchor169"), "488b052ea1a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor171"), "488b15a89ea70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor173"), "488b05689ea70b", sym("Row180PhG5ReadsGlobal148")),
    (sym("Row180PhG5ReadsAnchor175"), "488b356d9ba70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor177"), "488b053a59a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor179"), "488b05ef58a70b", sym("Row180PhG5ReadsGlobal144")),
    (sym("Row180PhG5ReadsAnchor181"), "488b058356a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor183"), "488b051f54a70b", sym("Row180PhG5ReadsGlobal148")),
    (sym("Row180PhG5ReadsAnchor185"), "488b158453a70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor187"), "488b35a851a70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor189"), "488b05c248a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor191"), "488b057c48a70b", sym("Row180PhG5ReadsGlobal144")),
    (sym("Row180PhG5ReadsAnchor193"), "488b052648a70b", sym("Row180PhG5ReadsGlobal146")),
    (sym("Row180PhG5ReadsAnchor195"), "488b05c145a70b", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5ReadsAnchor197"), "488b05f441a70b", sym("Row180PhG5ReadsGlobal148")),
    (sym("Row180PhG5ReadsAnchor199"), "488b057e41a70b", sym("Row180PhG5ReadsGlobal150")),
    (sym("Row180PhG5ReadsAnchor201"), "488b15e040a70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor203"), "488b350d3fa70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor205"), "488b35a53ba70b", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5ReadsAnchor207"), "488b0d97f5f20a", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor209"), "488b0d48f5f20a", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5ReadsAnchor211"), "488b05ccf4f20a", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor213"), "488b0590f4f20a", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5ReadsAnchor215"), "488b1533f4f20a", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor217"), "488b15b6f3f20a", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5ReadsAnchor219"), "488b0d80c7d708", sym("Row180PhG5ReadsGlobal220")),
    (sym("Row180PhG5ReadsAnchor221"), "488b0d3ac7d708", sym("Row180PhG5ReadsGlobal222")),
    (sym("Row180PhG5ReadsAnchor223"), "488b0dfbc6d708", sym("Row180PhG5ReadsGlobal224")),
    (sym("Row180PhG5ReadsAnchor225"), "488b0dbcc6d708", sym("Row180PhG5ReadsGlobal226")),
    (sym("Row180PhG5ReadsAnchor227"), "488b0d7dc6d708", sym("Row180PhG5ReadsGlobal228")),
    (sym("Row180PhG5ReadsAnchor229"), "488b0d3ec6d708", sym("Row180PhG5ReadsGlobal230")),
    (sym("Row180PhG5ReadsAnchor231"), "43488b0dcac5d708", sym("Row180PhG5ReadsGlobal220")),
    (sym("Row180PhG5ReadsAnchor233"), "43488b0d83c5d708", sym("Row180PhG5ReadsGlobal222")),
    (sym("Row180PhG5ReadsAnchor235"), "43488b0d3cc5d708", sym("Row180PhG5ReadsGlobal224")),
    (sym("Row180PhG5ReadsAnchor237"), "43488b0df5c4d708", sym("Row180PhG5ReadsGlobal226")),
    (sym("Row180PhG5ReadsAnchor239"), "43488b0daec4d708", sym("Row180PhG5ReadsGlobal228")),
    (sym("Row180PhG5ReadsAnchor241"), "43488b0d67c4d708", sym("Row180PhG5ReadsGlobal230")),
    (sym("Row180PhG5ReadsAnchor243"), "488b1584941e09", sym("Row180PhG5ReadsGlobal130")),
    (sym("Row180PhG5ReadsAnchor245"), "488b1530941e09", sym("Row180PhG5ReadsGlobal130")),
    (sym("Row180PhG5ReadsAnchor247"), "488b3562ff8506", sym("Row180PhG5ReadsGlobal248")),
    (sym("Row180PhG5ReadsAnchor249"), "488b05ebb3a305", sym("Row180PhG5ReadsGlobal134")),
)

# Stock teardown loads: retire the cell's native resources, then replay the
# load (which reads the null the guest always held, so the stock release is
# skipped by its own null test; 00C95770 and 01BCDF60 also test RDI).
_TEARDOWN = (
    (sym("Row180PhG5TeardownAnchor251"), "488b3d4626a805", sym("Row180PhG5ReadsGlobal220")),
    (sym("Row180PhG5TeardownAnchor253"), "488b3d1d26a805", sym("Row180PhG5ReadsGlobal222")),
    (sym("Row180PhG5TeardownAnchor255"), "488b3d0926a805", sym("Row180PhG5ReadsGlobal224")),
    (sym("Row180PhG5TeardownAnchor257"), "488b3df525a805", sym("Row180PhG5ReadsGlobal226")),
    (sym("Row180PhG5TeardownAnchor259"), "488b3de125a805", sym("Row180PhG5ReadsGlobal228")),
    (sym("Row180PhG5TeardownAnchor261"), "488b3dcd25a805", sym("Row180PhG5ReadsGlobal230")),
    (sym("Row180PhG5TeardownAnchor263"), "488b3dd3bfe905", sym("Row180PhG5ReadsGlobal130")),
    (sym("Row180PhG5TeardownAnchor265"), "4c8b35cb9df104", sym("Row180PhG5TeardownGlobal266")),
    (sym("Row180PhG5TeardownAnchor267"), "488b3d389df104", sym("Row180PhG5TeardownGlobal268")),
    (sym("Row180PhG5TeardownAnchor269"), "4c8b35dc9cf104", sym("Row180PhG5TeardownGlobal270")),
    (sym("Row180PhG5TeardownAnchor271"), "488b3db99cf104", sym("Row180PhG5TeardownGlobal272")),
    (sym("Row180PhG5TeardownAnchor273"), "488b3d2a9cf104", sym("Row180PhG5TeardownGlobal274")),
    (sym("Row180PhG5TeardownAnchor275"), "4c8b35e69cf104", sym("Row180PhG5TeardownGlobal276")),
    (sym("Row180PhG5TeardownAnchor277"), "488b3d4c9cf104", sym("Row180PhG5TeardownGlobal278")),
    (sym("Row180PhG5TeardownAnchor279"), "4c8b35f09bf104", sym("Row180PhG5TeardownGlobal280")),
    (sym("Row180PhG5TeardownAnchor281"), "488b3dcd9bf104", sym("Row180PhG5TeardownGlobal282")),
    (sym("Row180PhG5TeardownAnchor283"), "488b3d419bf104", sym("Row180PhG5TeardownGlobal284")),
    (sym("Row180PhG5TeardownAnchor285"), "488b3da0370c06", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5TeardownAnchor287"), "4c8b35dfa29006", sym("Row180PhG5ReadsGlobal142")),
    (sym("Row180PhG5TeardownAnchor289"), "4c8b3582a29006", sym("Row180PhG5ReadsGlobal144")),
    (sym("Row180PhG5TeardownAnchor291"), "4c8b352ca29006", sym("Row180PhG5ReadsGlobal146")),
    (sym("Row180PhG5TeardownAnchor293"), "488b3dd6a19006", sym("Row180PhG5ReadsGlobal148")),
    (sym("Row180PhG5TeardownAnchor295"), "488b3dc2a19006", sym("Row180PhG5ReadsGlobal150")),
    (sym("Row180PhG5TeardownAnchor297"), "488b3d6ea19006", sym("Row180PhG5ReadsGlobal158")),
    (sym("Row180PhG5TeardownAnchor299"), "488b3d5aa19006", sym("Row180PhG5TeardownGlobal300")),
    (sym("Row180PhG5TeardownAnchor301"), "488b3d46a19006", sym("Row180PhG5TeardownGlobal302")),
    (sym("Row180PhG5TeardownAnchor303"), "488b3daaea0b06", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5TeardownAnchor305"), "488b1d46ea0b06", sym("Row180PhG5ReadsGlobal56")),
    (sym("Row180PhG5TeardownAnchor307"), "488b1df0e90b06", sym("Row180PhG5ReadsGlobal58")),
    (sym("Row180PhG5TeardownAnchor309"), "488b3d72e90b06", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5TeardownAnchor311"), "488b3d5ee90b06", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5TeardownAnchor313"), "488b3d4ae90b06", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5TeardownAnchor315"), "488b3d46e90b06", sym("Row180PhG5ReadsGlobal108")),
    (sym("Row180PhG5TeardownAnchor317"), "488b3d6e079a05", sym("Row180PhG5ReadsGlobal140")),
    (sym("Row180PhG5TeardownAnchor319"), "488b3d5a079a05", sym("Row180PhG5ReadsGlobal134")),
    (sym("Row180PhG5TeardownAnchor321"), "488b3da5d27706", sym("Row180PhG5ReadsGlobal248")),
    (sym("Row180PhG5TeardownAnchor323"), "488b3d99d27706", sym("Row180PhG5TeardownGlobal324")),
)

# Check-only windows: callee prologues, the enclosing call sites that define
# the admitted return words, and the stock failure arms.
_ANCHORS = (
    (sym("CreateRetailTypedDisplayGridBuffer"), "554889e541574156"),
    (sym("CreateRetailStructuredBufferWithEmbeddedView"), "554889e541574156"),
    (sym("PrimRawviewRaw"), "554889e541574156"),
    (sym("CreateRetailBufferSampledViewAlias"), "554889e541574156"),
    (sym("PrimKeyedtargetTexture"), "554889e541574156"),
    (sym("Row180PhG5AnchorsAnchor330"), "554889e50fb6420d"),
    (sym("CreateRetailTypedBufferTripleShell"), "554889e541574156"),
    (sym("Row180PhG5AnchorsAnchor332"), "554889e541574156"),
    (sym("Row180PhG5AnchorsAnchor333"), "554889e5bf9dafd9"),
    (sym("Row180PhG5AnchorsAnchor334"), "554889e541574156"),
    (sym("Row180PhG5AnchorsAnchor335"), "554889e541574156"),
    (sym("RunRetailModeTwoGeometryInitializer"), "554889e541574156"),
    (sym("Row180PhG5AnchorsAnchor337"), "554889e541574156"),
    (sym("Row180PhG5AnchorsAnchor338"), "e8a169eaff"),  # -> 0637DDB0, return word 064D740F
    (sym("Row180PhG5AnchorsAnchor339"), "e8354efffa"),  # -> 014CCE00, return word 064D7FCB
    (sym("Row180PhG5AnchorsAnchor340"), "e8427ffaff"),  # -> 064801E0, return word 064D829E
    (sym("Row180PhG5AnchorsAnchor341"), "e8ba52edfb"),  # -> 025D4490, return word 066FF1D6
    (sym("Row180PhG5AnchorsAnchor342"), "e8f1f50a00"),  # -> 025D3360, return word 02523D6F
    (sym("Row180PhG5AnchorsAnchor343"), "e87a2c15fc"),  # -> 025D3360, return word 064806E6
    (sym("Row180PhG5AnchorsAnchor344"), "554889e541574156"),  # C16 cascade-lighting owner builder
    (sym("Row180PhG5AnchorsAnchor345"), "e8e9c8c3ff"),  # -> 025D3360, return word 02996A77 (r17 survey 1)
    (sym("Row180PhG5AnchorsAnchor346"), "e89a6e3401"),  # -> 0386AB80, return word 02523CE6
    (sym("Row180PhG5AnchorsAnchor347"), "e866faffff"),  # -> 0386A650, return word 0386ABEA
    (sym("CallRetailModeTwoGeometryInitializer"), "e8639dfeff"),  # -> 064D2A90, return word 064E8D2D (row completion)
    (sym("Row180PhG5AnchorsAnchor349"), "e828030000"),  # -> 04091160, return word 04090E38
    (sym("Row180PhG5AnchorsAnchor350"), "e8c5020000"),  # -> 04091160, return word 04090E9B
    (sym("Row180PhG5AnchorsAnchor351"), "554889e541574156"),
    (sym("CreateRetailTextureBacking"), "554889e541574156"),
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41"),  # null-root raw view diagnostic (original failure path)
    (sym("AssertRetailDisplayGridViewDescriptorFailure"), "cd414531e4e949fdffff"),  # raw view pool diagnostic
    (sym("PrimMiscAnchorsAnchor22"), "cd41"),  # structured root view failure
)

# The three inner roots of 025D3360 are also cut by the row 189 template
# installer (attach_ps5_row189_resources, other return words). When a JMP is
# already installed there (staged PEs), the G5 detour chains: its stock arm
# restores the frame and jumps to that existing thunk instead of replaying the
# call. Install this module AFTER install_row189_resources.
_CHAINABLE = frozenset((sym("Row189ResourcesRoot"), sym("Row189ResourcesRoot2"), sym("Row189ResourcesRoot3")))

# Corruption-test samples (tests/preflight).
_SHELL_DESTROY = (sym("DestroyGridTripleViewsBeforeRoots"), "554889e55350")  # rbp frame; push rbx; push rax
_SAMPLES = (sym("Row180PhG5CutsAnchor29"), sym("Row180PhG5TeardownAnchor315"), sym("Row180PhG5TeardownAnchor297"), sym("Row180PhG5ReadsAnchor141"), _SHELL_DESTROY[0])


def detour_count():
    return len(_CUTS) + len(_READS) + len(_TEARDOWN) + 1


def sample_windows():
    return _SAMPLES


def install_row180_ph_g5(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append byte-checked detours using the SysV image/site/frame ABI."""
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 G5 bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def by_cell(t, cell, name):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", cell))
        t.call(name)

    for site, original in _ANCHORS:
        check(site, original)

    chained = []
    for site, original in _CUTS:
        chain = None
        if site in _CHAINABLE:
            current = read_bytes(_pe(site), 5)
            if current[0] == 0xE9:
                original = current.hex()
                chain = _pe(site) + 5 + struct.unpack_from("<i", current, 1)[0]
                chained.append((site, chain))
        t = begin(site, original)
        # RDX = saved-register frame (spill pointer), then the SysV arguments:
        # RDI image, ESI site, RCX = original RBP, R8 = RBX (shell), R9 = R13 (index).
        t.emit("488b942400020000")
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit("4889e9")
        t.emit("4989d8")
        t.emit("4d89e9")
        t.call("cut")
        t.emit("83f801")
        t.rel("0f84", "native")
        t.emit("83f803")
        t.rel("0f84", "native")
        t.emit("83f804")
        t.rel("0f84", "record")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        if chain is not None:
            t.rel("e9", chain)  # existing detour owns the stock continuation
        else:
            # Original return word and stack arguments, not a call from the thunk.
            stock = _StockCall(t.base + len(t.code))
            stock.stock_call(site, t.original)
            t.emit(stock.code)
        t.at("native")
        t.restore()
        t.emit("b800000000")  # the stock store publishes a null guest object
        t.resume()
        # 4: the shared grid-root owner wrote a native engine root record into the
        # saved RAX (spill + 0x40); the stock store and its views keep that record.
        t.at("record")
        t.restore()
        t.resume()
        fragment.extend(t.finish())

    for site, original, cell in _TEARDOWN:
        t = begin(site, original)
        by_cell(t, cell, "retire")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(len(t.original) - 4, len(t.original))
        fragment.extend(t.finish())

    for site, original, cell in _READS:
        t = begin(site, original)
        by_cell(t, cell, "status")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(len(t.original) - 4, len(t.original))
        fragment.extend(t.finish())

    t = begin(*_SHELL_DESTROY)
    t.emit("4889fe")  # RSI = original RDI (shell), before RDI gets the image base.
    t.image()
    t.call("retire_shell")
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    sites = sorted((site, len(bytes.fromhex(original))) for site, original, *_ in patches)
    sites = [(s - 0x10000, n) for s, n in sites]
    for (a, size), (b, _) in zip(sites, sites[1:]):
        if a + size > b:
            raise ValueError(f"Overlapping row 180 G5 detours at ELF {a:#010x}")
    if len({site for site, _ in sites}) != len(patches):
        raise ValueError("Duplicate row 180 G5 detour site")

    # Complete all byte/branch checks before changing either output.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    install_row180_ph_g5.chained = chained
    return len(patches)


def _preflight():
    import argparse
    import hashlib
    import json
    from pathlib import Path

    parser = argparse.ArgumentParser(description="Byte-check the row 180 G5 installer.")
    parser.add_argument("input", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    data = bytearray(args.input.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8)
                for i in range(count)]

    def file_offset(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return raw + rva - va
        raise ValueError(f"No file-backed section for {rva:#x}")

    def read_bytes(rva, size):
        at = file_offset(rva, size)
        return bytes(data[at:at + size])

    retargets = []

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected app instructions at {site:#x}")
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(
            len(expected), b"\x90")
        retargets.append({"pe_rva": f"{site:#x}", "elf": f"{site - 0x10000:#010x}",
                          "original": original, "thunk_rva": f"{target:#x}"})

    scene_rva = 0x20000000
    names = list(EXPORTS)
    scene_code = bytearray()
    patched = install_row180_ph_g5(
        scene_code, scene_rva, lambda name: 0x30000000 + 8 * names.index(name),
        app_retarget, read_bytes)
    report = {
        "input": str(args.input),
        "input_sha256": hashlib.sha256(args.input.read_bytes()).hexdigest(),
        "anchors": len(_ANCHORS),
        "cuts": len(_CUTS),
        "teardown_loads": len(_TEARDOWN),
        "reader_guards": len(_READS),
        "detours": patched,
        "chained_to_existing_detours": [
            {"elf": f"{site:#010x}", "existing_thunk_rva": f"{rva:#x}"}
            for site, rva in install_row180_ph_g5.chained],
        "fragment_bytes": len(scene_code),
        "fragment_sha256": hashlib.sha256(scene_code).hexdigest(),
        "exports": [name.decode() for name in EXPORTS],
        "retargets": retargets,
    }
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(f"verified {len(_ANCHORS)} anchors and {patched} detours "
          f"({len(_CUTS)} cuts, {len(_TEARDOWN)} teardown, {len(_READS)} readers); "
          f"fragment {len(scene_code)} bytes")


if __name__ == "__main__":
    _preflight()
