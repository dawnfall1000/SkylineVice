"""Checked row 180 post-hair G5 cuts after cut rework phase 2 (p2/phg45).

Only C25 keeps producer cuts (8 call sites, enclosing return word 064E8D2D):
`startup_c25_post_admission` (another family) refuses unless the eight C25
cells are null and owned by G5. Each cut is a JMP detour that saves the
original register frame and calls `skylinevice_row180_ph_g5_cut(image, site,
frame, rbp, rbx, r13)`; 0 replays the stock call with its original return
word and stack arguments, 1 (native) and 3 (native allocation failed) resume
after the call with RAX = 0, anything else is a focused UD2. The C25 teardown
loads (`_TEARDOWN`) retire the cell and replay the load.

Every other former G5 producer (C15, C20, C22, C24, C27, C29 and the 025D3360
triple callers) runs stock through the shared primitive owners. Their teardown
loads and the reader guards whose continuation stays on the CPU are gone; the
reader guards in front of a console continuation (AGC import or the legacy
context fs:[0]-0x28; static scan target/wk-p2-phg45/sites.tsv) stay and
`skylinevice_row180_ph_g5_status` answers them from the record in the cell.
053B9DD0 (triple destructor) keeps one hook that ends the CS 1409 water
readback receipts of the destroyed ring shell.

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
    (sym("Row180PhG5ReadsAnchor249"), "488b05ebb3a305", sym("Row180PhG5ReadsGlobal134")),
)

# Stock teardown loads: retire the cell's native resources, then replay the
# load (which reads the null the guest always held, so the stock release is
# skipped by its own null test; 00C95770 and 01BCDF60 also test RDI).
_TEARDOWN = (
    (sym("Row180PhG5TeardownAnchor285"), "488b3da0370c06", sym("Row180PhG5ReadsGlobal100")),
    (sym("Row180PhG5TeardownAnchor303"), "488b3daaea0b06", sym("Row180PhG5ReadsGlobal104")),
    (sym("Row180PhG5TeardownAnchor305"), "488b1d46ea0b06", sym("Row180PhG5ReadsGlobal56")),
    (sym("Row180PhG5TeardownAnchor307"), "488b1df0e90b06", sym("Row180PhG5ReadsGlobal58")),
    (sym("Row180PhG5TeardownAnchor309"), "488b3d72e90b06", sym("Row180PhG5ReadsGlobal120")),
    (sym("Row180PhG5TeardownAnchor311"), "488b3d5ee90b06", sym("Row180PhG5ReadsGlobal122")),
    (sym("Row180PhG5TeardownAnchor313"), "488b3d4ae90b06", sym("Row180PhG5ReadsGlobal124")),
    (sym("Row180PhG5TeardownAnchor315"), "488b3d46e90b06", sym("Row180PhG5ReadsGlobal108")),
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

# Corruption-test samples (tests/preflight).
_SHELL_DESTROY = (sym("DestroyGridTripleViewsBeforeRoots"), "554889e55350")  # rbp frame; push rbx; push rax
_SAMPLES = (sym("Row180PhG5CutsAnchor37"), sym("Row180PhG5TeardownAnchor315"), sym("Row180PhG5ReadsAnchor141"), _SHELL_DESTROY[0])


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

    for site, original in _CUTS:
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
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        # Original return word and stack arguments, not a call from the thunk.
        stock = _StockCall(t.base + len(t.code))
        stock.stock_call(site, t.original)
        t.emit(stock.code)
        t.at("native")
        t.restore()
        t.emit("b800000000")  # the stock store publishes a null guest object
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
    install_row180_ph_g5.chained = []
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
