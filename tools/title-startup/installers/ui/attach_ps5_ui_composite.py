"""Package 12b: the title's absent per-thread render state (TLS-0x28), the ordered
menu pass's alternate composite (018E484E) and the fade fallback (05251F00).

The ELF/PE windows are byte-checked by ``attach_ps5_arena.app_retarget``. Every
hook is a *call-site or entry* hook that admits only a null TLS-0x28 context; a
live context replays the original bytes, so unrelated callers are unchanged.
The one export is ``skylinevice_thread_render_state(image, op, p0..p3)``
(``startup_ui_composite.rs``): 0/1 = handled, 2 = refused (focused UD2).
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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.prim.attach_ps5_txd_views import _move

SHIFT = 0x10000
EXPORT = b"skylinevice_thread_render_state"
EXPORTS = (EXPORT,)

TLS_INDEX = 0x0F621028  # PE RVA of the translated title TLS index cell
CTX_SLOT = 0x1318  # TLS block + 0x1340 (fs:0) - 0x28
SECONDARY_OUTPUT = 0x0E7BBAAC  # ELF VA, RendererConfiguredSecondaryOutputEnable

OP_RANGE, OP_TAKE_DIRTY, OP_PEEK_PUSH, OP_POP, OP_BIND, OP_FADE, OP_COMPOSITE = range(7)


# (name, ELF VA, original bytes, kind, extra)
#   skip    : reg==0 -> native op, resume at `rejoin`; else stock replay
#   call    : like skip, but the stock replay is the original call
SITES = (
    # 018E4F80 -> 011F5120(TLS-0x28, 0xB8): range boundary of the legacy command context.
    ("range_b8", 0x018E5027, "e8f40091ff", "call", dict(reg="rdi", callee=0x011F5120, op=OP_RANGE, args="range")),
    # 018E4600(0): inline `if (flag == 1) flag = 0` on +0x1222C, both occurrences.
    ("dirty_pre", 0x018E47B4, "80bf2c22010001", "skip", dict(reg="rdi", op=OP_TAKE_DIRTY, rejoin=0x018E47C4)),
    ("dirty_post", 0x018E4816, "80b82c22010001", "skip", dict(reg="rax", op=OP_TAKE_DIRTY, rejoin=0x018E4826)),
    # 018E47ED / 018E488A -> 011DA9C0(ctx): restore of the pushed target binding.
    ("restore_call", 0x018E47ED, "e8ce618fff", "call", dict(reg="rdi", callee=0x011DA9C0, op=OP_POP, args=None)),
    ("restore_tail", 0x018E488A, "e931618fff", "tail", dict(reg="rdi", callee=0x011DA9C0, op=OP_POP)),
    # 018E4430(0, ..): flag read + 0648E6C0 push (direct arm; the weak arm calls address 0).
    ("peek_push_direct", 0x018E44DF, "80bf2c22010000", "peek", dict(reg="rdi", clean=0x018E44E8, dirty=0x018E44CB)),
    # 018E4430 -> 053084E0(ctx, has, &color, depth, prepare): bind of the alternate output.
    ("bind_output", 0x018E45CC, "e80f3fa203", "call", dict(reg="rdi", callee=0x053084E0, op=OP_BIND, args="bind53")),
    # 018E484E -> 02F5F0C0: HDR composite (late-im selector 5), never the SDR D213 arm.
    ("composite_alt", 0x018E484E, "e86da86701", "composite", dict(callee=0x02F5F0C0)),
    # 05251F00 fallback, direct arm.
    ("fade_flag", 0x052520A1, "8a832c220100", "fade_flag", dict(reg="rbx", clean=0x05252231, dirty=0x0525212C)),
    ("fade_bind_a", 0x05252171, "e8ca9bf9fb", "call", dict(reg="rdi", callee=0x011EBD40, op=OP_BIND, args="bind_fade", rejoin=0x0525219C)),
    ("fade_bind_b", 0x0525227D, "e8be9af9fb", "call", dict(reg="rdi", callee=0x011EBD40, op=OP_BIND, args="bind_fade", rejoin=0x052522A8)),
    ("fade_restore", 0x052521D5, "e8e687f8fb", "call", dict(reg="rdi", callee=0x011DA9C0, op=OP_POP, args=None)),
    # 08C10070 entry: every caller (52521B1, 52522B9, 52523B1) with a null context.
    ("fade_draw", 0x08C10070, "554889e54157", "entry", dict()),
)
OWNED = frozenset(va for _, va, *_ in SITES)

TEST = {"rdi": "4885ff", "rax": "4885c0", "rbx": "4885db"}


def _exact_call(t, callee):
    # Tail transfer with the original call's exact stack and return PC.
    t.emit("50")
    t.rel("488d05", t.site + 5)
    t.emit("48870424")
    t.rel("e9", callee + SHIFT)


def _args(t, op, kind):
    """Load (image, op, p0, p1, p2) while the original registers are still live."""
    if kind == "range":
        t.emit(_move("rdx", "rsi"))  # p0 = range id (esi at the call)
    elif kind == "bind53":
        # p0 = &color slot (rdx), p1 = depth (rcx), p2 = has | (prepare << 1)
        t.emit("4489c0" "83e001" "01c0" "83e601" "09f0" "4189c0")
    elif kind == "bind_fade":
        t.emit("31c9")  # p1 = no depth (stock 011EB9D0(ctx, 0, 1, 0))
        t.emit("41b805000000")  # p2 = has color | mark dirty (flag stores at 05252189)
    t.emit(b"\xbe" + struct.pack("<I", op))
    t.image()


def _tls_context(t):
    """RAX = title TLS block, ZF/branch: stock when TLS-0x28 is live."""
    t.emit("65488b042558000000")
    t.rel("8b0d", TLS_INDEX)
    t.emit("488b04c8")
    t.emit("4883b8" + struct.pack("<I", CTX_SLOT).hex() + "00")  # cmp qword [rax+0x1318],0
    t.rel("0f85", "stock")


def build(base, row, iat):
    name, va, original, kind, extra = row
    t = _Thunk(base, va + SHIFT, original, {"state": iat})
    if kind in ("skip", "call", "tail", "peek", "fade_flag"):
        t.emit(TEST[extra["reg"]])
        t.rel("0f85", "stock")
    if kind in ("skip", "call", "tail"):
        _args(t, extra["op"], extra.get("args"))
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.restore()
        if kind == "tail":
            t.emit("c3")  # the stock tail jump would return to our caller
        else:
            t.resume(extra.get("rejoin"))
    elif kind in ("peek", "fade_flag"):
        t.emit(b"\xbe" + struct.pack("<I", OP_PEEK_PUSH))
        t.image()
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.emit("89c0")  # zero-extend the u32 result
        t.keep_result()
        t.restore()
        t.emit("85c0")
        t.rel("0f84", extra["clean"] + SHIFT)
        if kind == "peek":
            t.resume(extra["dirty"])
        else:
            # Stock re-tests RendererConfiguredSecondaryOutputEnable at 05252105 and
            # then branches at 0525212C; both operands are rejoined natively.
            t.emit("803d")
            t.rel("", SECONDARY_OUTPUT + SHIFT - 1)  # trailing imm8 follows the rel32
            t.emit("01")
            t.rel("e9", extra["dirty"] + SHIFT)
    elif kind == "entry":
        _tls_context(t)
        t.emit("488d9040130000")  # p0 = TLS + 0x1340
        t.emit(b"\xbe" + struct.pack("<I", OP_FADE))
        t.image()
        t.call("state")
        t.emit("83f802")
        t.rel("0f84", "reject")
        t.restore()
        t.emit("c3")  # stock fade returns to the 5251F00 arm or its tail-jump caller
    elif kind == "composite":
        _tls_context(t)
        t.emit(_move("rdx", "rdi") + _move("rcx", "rsi") + bytes.fromhex("4c8d8040130000"))
        t.emit(b"\xbe" + struct.pack("<I", OP_COMPOSITE))
        t.image()
        t.call("state")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume()
    else:
        raise ValueError(kind)
    t.at("stock")
    t.restore()
    if kind in ("call", "composite"):
        _exact_call(t, extra["callee"])
    elif kind == "tail":
        t.rel("e9", extra["callee"] + SHIFT)
    else:
        t.replay()
    return t


def install_ui_composite(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iat = export_iat_rva(EXPORT)
    for row in SITES:
        t = build(scene_code_rva + len(scene_code), row, iat)
        scene_code.extend(t.finish())
        app_retarget(t.site, row[2], t.base, b"\xe9")
