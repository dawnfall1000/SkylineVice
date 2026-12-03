"""Checked deferred CPU selectors and recipe publication for row 180."""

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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "fixed": b"skylinevice_capture_deferred_fixed_state",
    "select": b"skylinevice_deferred_cpu_selectors",
    "recipes": b"skylinevice_prepare_deferred_cpu_recipes",
    "guard": b"skylinevice_guard_deferred_cpu_recipe",
    "retire": b"skylinevice_retire_deferred_cpu_recipes",
}
EXPORTS = tuple(_SYMBOLS.values())

_FIXED_SITES = {
    0: (0x02F32F6E, 0x02F32FF5, 0x02F33032, 0x02F33045, 0x02F330DF,
        0x02F331C0, 0x02F3328C, 0x02F3331F, 0x02F3334C, 0x02F33378,
        0x02F333D1, 0x0252C4D3),
    1: (0x02F32F9B,),
    2: (0x02F32FCC, 0x02F330A8, 0x02F33141, 0x02F33162, 0x02F3317C,
        0x02F33224, 0x02F332D4, 0x02F3342F, 0x02529857, 0x02529ADD, 0x02529AFD),
}
_FIXED_CALLEES = (0x02F34430, 0x02F35720, 0x0135D470)


def _imm(op, value):
    return bytes.fromhex(op) + struct.pack("<I", value)


def _call(site, target):
    return (b"\xe8" + struct.pack("<i", target - site - 5)).hex()


def install_deferred_cpu_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(site, stock, symbol, arguments=b"", *, replay=(), rejoin=None, live_out=None):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(site), stock, iats)
        t.emit(arguments)
        t.image()
        t.call(symbol)
        t.emit("83f801")
        t.rel("0f87", "reject")
        if rejoin is not None:
            t.rel("0f82", "stock")
            t.restore()
            if live_out is not None:
                live_out(t)
            t.resume(rejoin)
            t.at("stock")
        t.restore()
        t.replay(*replay)
        code = t.finish()
        app_retarget(_pe(site), stock, base, b"\xe9")
        scene_code.extend(code)

    for kind, sites in _FIXED_SITES.items():
        for site in sites:
            install(site, _call(site, _FIXED_CALLEES[kind]), "fixed",
                    bytes.fromhex("4889fa") + _imm("be", site) + _imm("b9", kind), replay=(1, 5))

    def select(site, stock, stage, rejoin, *, receiver=b"", rip=False, live=None):
        install(site, stock, "select", _imm("be", stage) + receiver,
                replay=(3, 7) if rip else (), rejoin=rejoin, live_out=live)

    # Enter the existing CPU body when the mounted owner supplies the declaration.
    # Preserve the independent 02522950 resource setup and original stock fallback.
    select(0x02529420, "488b3da965ec08", 0, 0x02529430, rip=True,
           live=lambda t: t.emit("bf00000000"))
    select(0x02529439, "488b0d9065ec08", 1, 0x02529494, rip=True,
           live=lambda t: t.rel("488d3d", _pe(0x09C56743)))
    select(0x02522B06, "0fb78bf80c0000", 2, 0x02522B30,
           live=lambda t: t.rel("8a05", _pe(0x0A912A58)))
    select(0x02529538, "0fb78bf80c0000", 3, 0x02529566, receiver=bytes.fromhex("4c89f2"))
    select(0x02529949, "0fb783f80c0000", 4, 0x02529A29, receiver=bytes.fromhex("4c89f2"))
    select(0x0252BD49, "4c8b0d903cec08", 5, 0x0252BFC8, rip=True,
           live=lambda t: t.emit("bf7b2956bcbe03000000"))

    def recipe(site, stock, stage, rejoin, args, *, rip=False, live=None):
        install(site, stock, "recipes", _imm("be", stage) + bytes.fromhex(args),
                replay=(3, 7) if rip else (), rejoin=rejoin, live_out=live)

    # Skip only the stock PSO-key interners. All authored CPU state and all
    # callers' native TLS initialization/teardown stay in stock order.
    recipe(0x0253089C, "498b8424680c0000", 0, 0x02530A08, "4889d9",
           live=lambda t: t.rel("488b0d", _pe(0x0A3E9FA8)))
    recipe(0x0252987F, "498b96680c0000", 1, 0x025298D2, "4889da4889f94189c04589e1")
    # The stock suffix stores RAX as the final recipe pointer. Native
    # publication keeps the stock cell empty, not the pre-hook layout pointer.
    recipe(0x02529B57, "0fb683f57f0000", 2, 0x02529CB3, "4889da4c89f94589e9",
           live=lambda t: t.emit("b800000000"))
    recipe(0x0252C542, "488b05cfe44709", 3, 0x0252C748, "4889d9", rip=True)

    # Declaration guards at 019850E6 and 06F6A4A5 et al. are owned by the
    # companion declaration fragment. These are the tiled runtime PSO reads.
    for site, stock in (
        (0x063D4B4C, "4c8d3585635d05"), (0x063D4DA4, "488d052d615d05"),
        (0x063D4F37, "488d0d9a5f5d05"), (0x063D50BC, "488d05155e5d05"),
        (0x063D5250, "488d0d815c5d05"), (0x063D53E1, "488d05f05a5d05"),
        (0x063D5571, "488d0d60595d05"),
    ):
        install(site, stock, "guard", _imm("be", site), replay=(3, 7))

    install(0x064DCEEC, "4c8b35fd312207", "retire", replay=(3, 7))
