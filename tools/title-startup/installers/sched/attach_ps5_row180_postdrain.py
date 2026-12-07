"""Post-drain seeded vertex roots: one producer entry, keyed bind/retire guards."""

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

EXPORTS = (b"skylinevice_row180_postdrain_vertex", b"skylinevice_row180_postdrain_frontier")
ENTRY = (sym("InitializeRetailCountStrideBufferBacking"), "554889e541574156")
RETIRE = (sym("ReleaseCameraConstantResourceRecordBacking"), "488d0519ed0c07")
READERS = (
    (sym("Row180PostdrainReadersAnchor3"),"488d0da7d6470b"), (sym("Row180PostdrainReadersAnchor4"),"488d0de9ee7008"),
    (sym("Row180PostdrainReadersAnchor5"),"488d0df7ed7008"), (sym("Row180PostdrainReadersAnchor6"),"488d154a8cd907"),
    (sym("Row180PostdrainReadersAnchor7"),"488d05e78bd907"), (sym("Row180PostdrainReadersAnchor8"),"488d157a8bd907"),
    (sym("Row180PostdrainReadersAnchor9"),"488d0dc4de470b"), (sym("Row180PostdrainReadersAnchor10"),"488d0d0cf77008"),
    (sym("Row180PostdrainReadersAnchor11"),"488d0d23f67008"), (sym("Row180PostdrainReadersAnchor12"),"488d158dbed607"),
    (sym("Row180PostdrainReadersAnchor13"),"488d052abed607"), (sym("Row180PostdrainReadersAnchor14"),"488d15bdbdd607"),
    (sym("Row180PostdrainReadersAnchor15"),"488d0d1e24080b"), (sym("Row180PostdrainReadersAnchor16"),"488d157810b708"),
    (sym("Row180PostdrainReadersAnchor17"),"488d15f3473008"), (sym("Row180PostdrainReadersAnchor18"),"488d058b473008"),
    (sym("Row180PostdrainReadersAnchor19"),"488d15d7463008"), (sym("Row180PostdrainReadersAnchor20"),"488d15a46e2f08"),
    (sym("Row180PostdrainReadersAnchor21"),"488d1561502f08"), (sym("Row180PostdrainReadersAnchor22"),"488d15aa406b05"),
    (sym("Row180PostdrainReadersAnchor23"),"488d1567715d05"),
)
# No inlined reset may replace a shell while the native registry still owns it.
RESET = ((sym("Row180PostdrainResetAnchor24"),"c5fc110d0fb69c05", sym("Row180PostdrainResetGlobal25")),
         (sym("Row180PostdrainResetAnchor26"),"c5fc110dc7bd9c05", sym("Row180PostdrainResetGlobal27")),
         (sym("Row180PostdrainResetAnchor28"),"c5fc110580b26b05", sym("Row180DescriptorBanksRow180DescriptorBanksGlobal36")))
ANCHORS = (
    (sym("Row180Mode2BuffersRow180Mode2BuffersAnchor147"),"e8578005fc"), (sym("Row180PostdrainAnchorsAnchor31"),"e8ac466f00e8470b6f00"),
    (sym("Row180PostdrainAnchorsAnchor32"),"e8b307cd01"), (sym("Row180PostdrainAnchorsAnchor33"),"e99d000000"),
    (sym("Row180PostdrainAnchorsAnchor34"),"e858e7ffff"), (sym("Row180PostdrainAnchorsAnchor35"),"e8d0210000"),
    (sym("Row180PostdrainAnchorsAnchor36"),"e831f3a1fe"),
)
CUTS = (ENTRY, RETIRE, *READERS, *((a, b) for a,b,_ in RESET))


def vertex_thunk(t):
    t.emit("488bb424000200004889ea")  # RSI = _SAVE pointer, RDX = guest RBP
    t.image()
    t.call("vertex")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f84", "return")
    t.emit("83f803")
    t.rel("0f85", "reject")
    t.emit("31c0")  # native allocation failure returns original false
    t.at("return")
    t.keep_result()
    t.restore()
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()


def frontier_thunk(t, retire, shell, rip_instruction):
    if shell is None:
        t.emit("4889fe")  # retiring engine shell in guest RDI
    else:
        t.rel("488d35", _pe(shell))
    t.image()
    t.emit("ba01000000" if retire else "31d2")
    t.call("frontier")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(len(t.original)-4, len(t.original)) if rip_instruction else t.replay()


def install_row180_postdrain(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, *, enable=False):
    # Opt in only after reader/recorder integration; the conditional bind stops
    # are not a completed native bind pipeline.
    if not enable:
        return
    for va, raw in (*CUTS, *ANCHORS):
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(va), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 post-drain bytes at ELF {va:#010x}")
    iats = {k: export_iat_rva(v) for k,v in zip(("vertex", "frontier"), EXPORTS, strict=True)}
    code, patches = bytearray(), []
    for va, raw in CUTS:
        base = scene_code_rva + len(scene_code) + len(code)
        t = _Thunk(base, _pe(va), raw, iats)
        if va == ENTRY[0]:
            vertex_thunk(t)
        else:
            resets = {a: root for a,_,root in RESET}
            if va == RETIRE[0]:
                frontier_thunk(t, True, None, True)
            elif va in resets:
                frontier_thunk(t, True, resets[va], True)
            else:
                shell = va + len(t.original) + int.from_bytes(t.original[-4:], 'little', signed=True)
                frontier_thunk(t, False, shell, True)
        code.extend(t.finish())
        patches.append((_pe(va), raw, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
