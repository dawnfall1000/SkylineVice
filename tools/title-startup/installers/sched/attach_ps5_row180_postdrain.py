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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_postdrain_vertex", b"skylinevice_row180_postdrain_frontier")
ENTRY = (0x02C1F370, "554889e541574156")
RETIRE = (0x0330C590, "488d0519ed0c07")
READERS = (
    (0x009321D2,"488d0da7d6470b"), (0x036A0990,"488d0de9ee7008"),
    (0x036A0A82,"488d0df7ed7008"), (0x04016C2F,"488d154a8cd907"),
    (0x04016C92,"488d05e78bd907"), (0x04016CFF,"488d157a8bd907"),
    (0x00932245,"488d0dc4de470b"), (0x036A09FD,"488d0d0cf77008"),
    (0x036A0AE6,"488d0d23f67008"), (0x0404427C,"488d158dbed607"),
    (0x040442DF,"488d052abed607"), (0x0404434C,"488d15bdbdd607"),
    (0x00928A3B,"488d0d1e24080b"), (0x02E39DE1,"488d157810b708"),
    (0x036A6666,"488d15f3473008"), (0x036A66CE,"488d058b473008"),
    (0x036A6782,"488d15d7463008"), (0x036B3FB5,"488d15a46e2f08"),
    (0x036B5DF8,"488d1561502f08"), (0x062F6DAF,"488d15aa406b05"),
    (0x063D3CF2,"488d1567715d05"),
)
# No inlined reset may replace a shell while the native registry still owns it.
RESET = ((0x063E4271,"c5fc110d0fb69c05", 0x0BDAF880),
         (0x063E4349,"c5fc110dc7bd9c05", 0x0BDB0110),
         (0x062EFBE0,"c5fc110580b26b05", 0x0B9AAE60))
ANCHORS = (
    (0x064D3CC4,"e8578005fc"), (0x0252C4DF,"e8ac466f00e8470b6f00"),
    (0x0252C748,"e8b307cd01"), (0x041FCF5E,"e99d000000"),
    (0x02C20C13,"e858e7ffff"), (0x02C1D19B,"e8d0210000"),
    (0x0420003A,"e831f3a1fe"),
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
