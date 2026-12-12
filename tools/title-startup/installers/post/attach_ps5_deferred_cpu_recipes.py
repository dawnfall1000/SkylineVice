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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "fixed": b"skylinevice_capture_deferred_fixed_state",
    "select": b"skylinevice_deferred_cpu_selectors",
    "recipes": b"skylinevice_prepare_deferred_cpu_recipes",
    "guard": b"skylinevice_guard_deferred_cpu_recipe",
    "retire": b"skylinevice_retire_deferred_cpu_recipes",
    "lookup": b"skylinevice_draw_deferred_lookup_group",
    "append_clear": b"skylinevice_dispatch_particle_append_clear",
}
EXPORTS = tuple(_SYMBOLS.values())

_FIXED_SITES = {
    0: (sym("DeferredCpuRecipesFixedSitesSite4"), sym("DeferredCpuRecipesFixedSitesSite5"), sym("DeferredCpuRecipesFixedSitesSite6"), sym("DeferredCpuRecipesFixedSitesSite7"), sym("DeferredCpuRecipesFixedSitesSite8"),
        sym("DeferredCpuRecipesFixedSitesSite9"), sym("DeferredCpuRecipesFixedSitesSite10"), sym("DeferredCpuRecipesFixedSitesSite11"), sym("DeferredCpuRecipesFixedSitesSite12"), sym("DeferredCpuRecipesFixedSitesSite13"),
        sym("DeferredCpuRecipesFixedSitesSite14"), sym("DeferredCpuRecipesFixedSitesSite15")),
    1: (sym("DeferredCpuRecipesFixedSitesSite16"),),
    2: (sym("DeferredCpuRecipesFixedSitesSite17"), sym("DeferredCpuRecipesFixedSitesSite18"), sym("DeferredCpuRecipesFixedSitesSite19"), sym("DeferredCpuRecipesFixedSitesSite20"), sym("DeferredCpuRecipesFixedSitesSite21"),
        sym("DeferredCpuRecipesFixedSitesSite22"), sym("DeferredCpuRecipesFixedSitesSite23"), sym("DeferredCpuRecipesFixedSitesSite24"), sym("DeferredCpuRecipesFixedSitesSite25"), sym("DeferredCpuRecipesFixedSitesSite26"), sym("DeferredCpuRecipesFixedSitesSite27")),
}
_FIXED_CALLEES = (sym("DeferredCpuRecipesFixedCalleesSite1"), sym("DeferredCpuRecipesFixedCalleesSite2"), sym("Row189VehicleDepthStateInterner"))


def _imm(op, value):
    return bytes.fromhex(op) + struct.pack("<I", value)


def _call(site, target):
    return (b"\xe8" + struct.pack("<i", target - site - 5)).hex()


# 06F684C0: the stock predicates select each group and the original flush
# publishes its ready byte. Only the null-context drawing region is replaced.
_LOOKUP_GROUPS = (
    (0x06F6A433, 0x06F6AE0A),
    (0x06F6AE43, 0x06F6B1E7),
    (0x06F6B220, 0x06F6B5AD),
    (0x06F6B5E6, 0x06F6B987),
)
_PRIMARY = "488b98d8ffffff"  # mov rbx,[rax-28h], rax = guest TLS
_BIND_ROWS = 0x01208090     # all four stock calls target this entry cut


def _lookup_group(base, iats, group, site, flush):
    t = _Thunk(base, _pe(site), _PRIMARY, iats)
    t.emit("488378d800")  # cmp qword [rax-28h],0
    t.rel("0f85", "live")
    t.restore()
    t.emit(_PRIMARY)
    # The original call site has aligned RSP and ESI=1. Preserve guest TLS
    # across BindRetailRotatingFrameConstantRows, which may overwrite RAX.
    t.emit("4883ec1048890424")  # sub rsp,16; mov [rsp],rax
    t.emit("4889df")            # mov rdi,rbx
    t.rel("e8", _pe(_BIND_ROWS))
    t.emit("488b1424")          # mov rdx,[rsp]
    t.image()
    t.emit(_imm("be", group))
    t.call("lookup")
    t.emit("4883c41083f801")    # add rsp,16; cmp eax,1
    t.rel("0f84", _pe(flush))
    t.emit("0f0b")              # no ready publication on failure
    t.at("live")
    t.restore()
    t.replay()
    return t.finish()


_APPEND_CLEAR = 0x06F6D282
_APPEND_READ = "448bb010210100"  # mov r14d,[rax+12110h]
_APPEND_REJOIN = 0x06F6D3D8     # after the 8 x 1 x 1 dispatch


def _particle_append_clear(base, iats):
    t = _Thunk(base, _pe(_APPEND_CLEAR), _APPEND_READ, iats)
    t.emit("4885c0")  # test rax,rax
    t.rel("0f85", "live")
    t.image()
    t.call("append_clear")
    t.emit("83f801")
    t.rel("0f85", "reject")  # _Thunk restores the original machine state before UD2
    t.restore()
    t.resume(_APPEND_REJOIN)
    t.at("live")
    t.restore()
    t.replay()
    return t.finish()


def install_deferred_cpu_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    for group, (site, flush) in enumerate(_LOOKUP_GROUPS):
        base = scene_code_rva + len(scene_code)
        scene_code.extend(_lookup_group(base, iats, group, site, flush))
        app_retarget(_pe(site), _PRIMARY, base, b"\xe9")

    base = scene_code_rva + len(scene_code)
    scene_code.extend(_particle_append_clear(base, iats))
    app_retarget(_pe(_APPEND_CLEAR), _APPEND_READ, base, b"\xe9")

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
    select(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor28"), "488b3da965ec08", 0, sym("DeferredCpuRecipesDeferredCpuRecipesSite29"), rip=True,
           live=lambda t: t.emit("bf00000000"))
    select(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor30"), "488b0d9065ec08", 1, sym("DeferredCpuRecipesDeferredCpuRecipesSite31"), rip=True,
           live=lambda t: t.rel("488d3d", _pe(sym("DeferredCpuRecipesDeferredCpuRecipesTable56"))))
    select(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor32"), "0fb78bf80c0000", 2, sym("DeferredCpuRecipesDeferredCpuRecipesSite33"),
           live=lambda t: t.rel("8a05", _pe(sym("DeferredCpuRecipesDeferredCpuRecipesGlobal57"))))
    select(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor34"), "0fb78bf80c0000", 3, sym("DeferredCpuRecipesDeferredCpuRecipesSite35"), receiver=bytes.fromhex("4c89f2"))
    select(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor36"), "0fb783f80c0000", 4, sym("DeferredCpuRecipesDeferredCpuRecipesSite37"), receiver=bytes.fromhex("4c89f2"))
    select(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor38"), "4c8b0d903cec08", 5, sym("DeferredCpuRecipesDeferredCpuRecipesSite39"), rip=True,
           live=lambda t: t.emit("bf7b2956bcbe03000000"))

    def recipe(site, stock, stage, rejoin, args, *, rip=False, live=None):
        install(site, stock, "recipes", _imm("be", stage) + bytes.fromhex(args),
                replay=(3, 7) if rip else (), rejoin=rejoin, live_out=live)

    # Stage zero starts before the first wrapper read. Native scene titles
    # identify views and cannot supply [rax+13h]. Stock fallback replays
    # mov al,[rax+13h]; mov [rbx+17h],al; mov [rbx+18h],r15.
    recipe(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor40") - 10, "8a40138843174c897b18", 0, sym("DeferredCpuRecipesDeferredCpuRecipesSite41"), "4889d9",
           live=lambda t: t.rel("488b0d", _pe(sym("PrimTextureviewGuardSlot"))))
    recipe(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor42"), "498b96680c0000", 1, sym("DeferredCpuRecipesDeferredCpuRecipesSite43"), "4889da4889f94189c04589e1")
    # The stock suffix stores RAX as the final recipe pointer. Native
    # publication keeps the stock cell empty, not the pre-hook layout pointer.
    recipe(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor44"), "0fb683f57f0000", 2, sym("DeferredCpuRecipesDeferredCpuRecipesSite45"), "4889da4c89f94589e9",
           live=lambda t: t.emit("b800000000"))
    recipe(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor46"), "488b05cfe44709", 3, sym("Row180PostdrainAnchorsAnchor32"), "4889d9", rip=True)

    # Declaration guards at 019850E6 and 06F6A4A5 et al. are owned by the
    # companion declaration fragment. These are the tiled runtime PSO reads.
    for site, stock in (
        (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor49"), "4c8d3585635d05"), (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor50"), "488d052d615d05"),
        (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor51"), "488d0d9a5f5d05"), (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor52"), "488d05155e5d05"),
        (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor53"), "488d0d815c5d05"), (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor54"), "488d05f05a5d05"),
        (sym("DeferredCpuRecipesDeferredCpuRecipesAnchor55"), "488d0d60595d05"),
    ):
        install(site, stock, "guard", _imm("be", site), replay=(3, 7))

    install(sym("DeferredCpuRecipesDeferredCpuRecipesAnchor48"), "4c8b35fd312207", "retire", replay=(3, 7))
