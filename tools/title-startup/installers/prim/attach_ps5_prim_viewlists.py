"""Row-252 native view registry drain, without taking existing placement cuts.

Install alongside attach_ps5_row252_placement (which owns 0852FEF2/FAC6).
The entry guard admits one job per image, preserving both stock callers and
all original stack/return state. Commit after existing per-slot placement
and before stock reports ready, including jobs with no physical rows.
All constants are ELF VAs; _pe applies the staging bias.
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "begin": b"skylinevice_begin_viewlists",
    "finish": b"skylinevice_finish_viewlists",
    "reset": b"skylinevice_invalidate_viewlists",
}
EXPORTS = tuple(_SYMBOLS.values())

ENTRY = (sym("PrimViewlistsEntryAnchor2"), "554889e54157")                # push rbp; mov rbp,rsp; push r15
FINISH = (sym("PublishTransientRendererReady"), "c6056735e50501")             # ready = 1 (all paths)
RESET = (sym("PrimViewlistsResetAnchor4"), "48833d6224ea0500")            # cmp qword [slot_count], 0
STOCK_FAILURE = sym("PrimViewlistsStockFailure")                          # stock fatal rebuild INT 41; UD2
CUTS = (ENTRY, FINISH, RESET)
ANCHORS = (
    (sym("CallRetailTransientSlotDrain"), "e81a31e003"),                    # scheduler path
    (sym("PrimViewlistsAnchorsAnchor6"), "e849000000"),                    # reset redrain
    (sym("SkipEmptyStockPhysicalSlot"), "0f844c0d0000"),                  # physical empty branch
    (sym("PrimViewlistsAnchorsAnchor8"), "0fb77612488b74f2f8"),            # one-based backing ID into table
    (sym("PrimViewlistsAnchorsAnchor9"), "4c8b35ca1dea05"),                 # sampled
    (sym("PrimTextureviewAnchorsAnchor16"), "4c8b35c217ea05"),                 # storage
    (sym("PrimViewlistsAnchorsAnchor11"), "4c8b3dd513ea05"),                 # final
    (sym("PrimViewlistsAnchorsAnchor12"), "488b05be93eb01"),                # stock canary pointer
    (STOCK_FAILURE, "cd410f0b"),
)


def install_prim_viewlists(scene_code, scene_code_rva, export_iat_rva,
                           app_retarget, read_instructions):
    for elf, stock in (*CUTS, *ANCHORS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row-252 viewlists bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    code = bytearray()
    patches = []
    for (elf, stock), key, replay in (
        (ENTRY, "begin", ()), (FINISH, "finish", (2, 7)), (RESET, "reset", (3, 8)),
    ):
        thunk = _Thunk(base + len(code), _pe(elf), stock, iats)
        patches.append((_pe(elf), stock, thunk.base, b"\xe9"))
        thunk.image()
        thunk.call(key)
        thunk.emit("85c0")                        # test eax,eax
        if key == "finish":
            thunk.rel("0f84", "commit")
            thunk.emit("83f803")                  # rebuild/device failure
            thunk.rel("0f85", "reject")           # missing placement or contract error
            thunk.restore()
            thunk.resume(STOCK_FAILURE)
            thunk.at("commit")
        else:
            thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(*replay)                       # stock writes/flags remain authoritative
        code.extend(thunk.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
