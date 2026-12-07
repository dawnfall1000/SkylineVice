"""Row 180 billboard readers after tail B (null `0BF20EA8`, unbuilt `0BF20EB0`).

Five checked detours (ELF VA; PE RVA = VA + 0x10000). Every detour asks the one
export `skylinevice_row180_billboard_reader(image, site, a, b, c, d)`; 0 replays
the stock instructions, 1 is native, anything else hits a focused UD2.

* 02524170 entry (AppendRetailGraphicsRecipeStageRows wrapper). The single
  choke point of the 16 pass lookups in 02523E90 and the 4 in 02524220. Only a
  null effect in RDI (the tail B state) leaves the fast path; every real effect
  replays the prologue without saving state. Native: `ret` (the recipe-warm
  request is recorded from the retained FXDB effect).
* 0134F931 `mov rax,[0BF20EA8]` in the frame job 0134EF90. Native only for an
  empty frame (count `[0BF2AF84] == 0` in R14D): rejoin 0134FB9C.
* 06349DF5 (063487D0 draw translator) and 063F5A13 (063F4480, flag gated by
  `[0BDB7AE3]`): the pass bind into a console command context has no native
  emitter yet, so a reached bind traps instead of dereferencing null.
* 0699E79E `call 02C286B0` (0699D430 retire): skipped while tail B is native;
  the stock destructor reads the uninitialised `[block+0x28]` of the
  never-built parameter block. The free and the null store stay.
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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _SAVE

_SYMBOLS = {"reader": b"skylinevice_row180_billboard_reader"}
EXPORTS = tuple(_SYMBOLS.values())

WARM = (sym("Row180BillboardReadersWarmAnchor2"), "554889e541574156")
BIND = (sym("Row180BillboardReadersBindAnchor3"), "488b057015bd0a")
DRAW = (sym("Row180BillboardReadersDrawAnchor4"), "488b05ac70bd05")
AS_BIND = (sym("Row180BillboardReadersAsBindAnchor5"), "488b058eb4b205")
RETIRE = (sym("Row180BillboardReadersRetireAnchor6"), "e80d9f28fc")
WINDOWS = (WARM, BIND, DRAW, AS_BIND, RETIRE)

_REJOIN_BIND_EMPTY = sym("Row180BillboardReadersRejoinBindEmpty")

# Byte-checked context: the instructions around every window and the gates the
# classification relies on (see target/handoff-billboard-readers.md).
ANCHORS = (
    (sym("FrameJobBillboardRootGate"), "48833d4ab7bd0a00"),      # cmp [0BF2AF40],0   (root gate)
    (sym("Row180BillboardReadersAnchorsAnchor8"), "448b3581b7bd0a"),        # mov r14d,[0BF2AF84] (count)
    (sym("Row180BillboardReadersAnchorsAnchor9"), "440fb6253db7bd0a"),      # movzx r12d,[0BF2AF48] (selector)
    (sym("Row180BillboardReadersAnchorsAnchor10"), "b90f090000488b90680c00"),  # stock continuation of BIND
    (sym("Row180BillboardReadersRejoinBindEmpty"), "4181c6ff030000"),        # add r14d,3FF (reservation, kept)
    (sym("Row180BillboardReadersAnchorsAnchor12"), "0fb68d40ffffff"),        # movzx ecx,[rbp-0C0] (selector)
    (sym("Row180BillboardReadersAnchorsAnchor13"), "bf0f090000"),
    (sym("Row180BillboardReadersAnchorsAnchor14"), "803de0209c0500"),        # cmp [0BDB7AE3],0
    (sym("Row180BillboardReadersAnchorsAnchor15"), "0f8443030000"),          # je (gate of AS_BIND)
    (sym("Row180BillboardReadersAnchorsAnchor16"), "0fb60db5b4b205"),        # movzx ecx,[0BF20ED6]
    (sym("Row180BillboardReadersAnchorsAnchor17"), "488b1d1a275805"),        # mov rbx,[0BF20EB0]
    (sym("Row180BillboardReadersAnchorsAnchor18"), "be40000000"),            # mov esi,40 (free size, kept)
    (sym("Row180BillboardReadersAnchorsAnchor19"), "48c705f526580500000000"),  # mov [0BF20EB0],0 (kept)
    (sym("Row180BillboardReadersAnchorsAnchor20"), "e897cf0106"),            # call 08541150
    (sym("Row180BillboardReadersAnchorsAnchor21"), "415541545348"),
    (sym("Row180BillboardReadersAnchorsAnchor22"), "4883ec18"),
    (sym("Row180BillboardReadersAnchorsAnchor23"), "498b5c2408"),
    (sym("Row180BillboardReadersAnchorsAnchor24"), "e894560ffc"),            # call 02524220 (startup, 0642E6F0)
    (sym("Row180BillboardReadersAnchorsAnchor25"), "e80b8a56fe"),            # call 02524220 (03FBB0F0)
    (sym("Row180BillboardReadersAnchorsAnchor26"), "e8a65756fe"),            # call 02523E90 (03FBCC50)
    (sym("Row180BillboardReadersAnchorsAnchor27"), "e8805756fe"),
    (sym("Row180BillboardReadersAnchorsAnchor28"), "488b1dada7b205"),        # mov rbx,[0BF20EB0] (left stock)
)

# register shuffles executed after the spill, before the image argument
_SETUP_WARM = "4d89c1" "4989c8" "89d1" "89f2" "be01000000"  # r9=r8 r8=rcx ecx=edx edx=esi esi=1
_SETUP_BIND = "be02000000" "4489e2" "4489f1"                # esi=2 edx=r12d ecx=r14d
_SETUP_DRAW = "be03000000" "0fb69540ffffff"                 # esi=3 edx=byte[rbp-0C0]
_SETUP_AS = "be04000000"
_SETUP_RETIRE = "be05000000"


def install_row180_billboard_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for site, original in (*WINDOWS, *ANCHORS):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 billboard reader bytes at ELF {site:#010x}")
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(site, original):
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def ask(t, setup):
        t.emit(setup)
        t.image()
        t.call("reader")
        t.emit("83f801")

    # 02524170 entry: native `ret` only for the null tail B effect.
    t = begin(*WARM)
    t.code = bytearray()                    # fast path runs before any spill
    t.emit("4885ff")
    t.rel("0f85", "fast")
    t.emit(_SAVE)
    ask(t, _SETUP_WARM)
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.at("fast")
    t.replay()
    fragment.extend(t.finish())

    # 0134F931: empty frame skips the pass bind.
    t = begin(*BIND)
    ask(t, _SETUP_BIND)
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.resume(_REJOIN_BIND_EMPTY)
    t.at("stock")
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    # Console command-context binds: stock or trap, never null.
    for window, setup in ((DRAW, _SETUP_DRAW), (AS_BIND, _SETUP_AS)):
        t = begin(*window)
        ask(t, setup)
        t.rel("0f82", "stock")     # status 0: stock replay
        t.rel("e9", "reject")      # 1 and above: focused UD2
        t.at("stock")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    # 0699E79E: skip the destructor of the never-built block.
    t = begin(*RETIRE)
    ask(t, _SETUP_RETIRE)
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.resume()
    t.at("stock")
    t.restore()
    original = _StockCall(t.base + len(t.code))
    original.stock_call(RETIRE[0], t.original)
    t.emit(original.code)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
