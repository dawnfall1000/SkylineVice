"""UI video frame-texture quad offline checks: byte preflight and executable x64 thunks.

Does not launch retail.exe. The Rust owner and its RTX/Vulkan pixel fixture are
`cargo test --lib bink_ui_frame` in the arena-host crate.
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

import installers.ui.attach_ps5_bink_ui_frame as bink
import installers.ui.attach_ps5_ui_composite as comp
from installers.symbols import sym
from tests.ui.test_ps5_prim_menugaps import ELF, PES, elf_reader, pe_reader
from tests.ui.test_ps5_ui_composite import Fixture

SHIFT = bink.SHIFT

# Continuations the thunks jump to, and the stock evidence they rely on.
CONTINUATIONS = {
    sym("ResumeRetailUiVideoFallbackStateStores"): "38881c220100742c",   # cmp [rax+1221Ch], cl
    sym("ResumeRetailUiVideoFallbackHdrTest"): "803dda2b5e090175",       # cmp g_retailHdrOutputEnable, 1
    sym("DrawRetailBinkScriptTexturedQuad") + 6: "41564155",             # push r14; push r13
    sym("ResumeRetailUiVideoLayerDirtyFlagTest"): "8b9010210100",        # inline push of the bound target
    sym("ResumeRetailUiVideoLayerDirtyArm"): "c4c17a1044240c418b7c2430e8e381fcff",
    sym("ResumeRetailUiVideoLayerCleanArm"): "c4c17a1044240c418b7c2430e8bb81fcff",
    sym("ReturnRetailUiVideoFrameTextureDraw"): "4889dfbe01000000e88fd1f5fa",  # camera restore
    sym("ReturnRetailScriptDefaultTextureQuad"): "0fb74338",
}
CALLS = {  # call site -> callee (rel32), so the return words are site + 5
    0x051D993F: sym("DrawRetailBinkScriptTexturedQuad"),
    0x06E3A5AC: sym("DrawRetailBinkScriptTexturedQuad"),
    0x05210B48: 0x051D8D30,
    0x05210B70: 0x051D8D30,
    sym("PopRetailUiVideoLayerTarget"): sym("PopRendererStateStack"),
}
VIDEO_ROWS = ("video_layer_peek", "video_layer_pop")


def windows():
    out = {va: original for va, original in bink.SITES}
    out.update({va: original for name, va, original, *_ in comp.SITES if name in VIDEO_ROWS})
    out.update(CONTINUATIONS)
    return out


def preflight():
    ws = windows()
    readers = [(ELF.name, elf_reader())]
    readers += [(n, pe_reader(p)) for n, p in PES.items() if p.exists()]
    for name, read in readers:
        for va, expected in ws.items():
            raw = bytes.fromhex(expected)
            assert read(va, len(raw)) == raw, (name, hex(va), expected, read(va, len(raw)).hex())
        for site, callee in CALLS.items():
            code = read(site, 5)
            assert code[0] == 0xE8 and site + 5 + struct.unpack("<i", code[1:])[0] == callee, (name, hex(site))
        assert sym("ReturnRetailUiVideoFrameTextureDraw") == 0x051D993F + 5
        assert sym("ReturnRetailScriptDefaultTextureQuad") == 0x06E3A5AC + 5
    # The 051D8DFC..051D8FD3 range the state cut skips holds only context stores
    # and hook-guarded calls: every E8 in it is the `call 0` behind 0A3E9CC0.
    read = elf_reader()
    lo, hi = sym("ResumeRetailUiVideoFallbackStateStores"), sym("ResumeRetailUiVideoFallbackHdrTest")
    span = read(lo, hi - lo)
    hooked = 0
    for at in range(2, len(span) - 5):
        if span[at] == 0xE8 and lo + at + 5 + struct.unpack("<i", span[at + 1:at + 5])[0] == 0:
            # `cmp [0A3E9CC0],0; jz short` skips the call when the hook is null.
            assert span[at - 2] == 0x74 and span[at - 10:at - 8] == b"\x48\x83", hex(lo + at)
            hooked += 1
    calls = [lo + at for at in range(len(span) - 5) if span[at] == 0xE8]
    assert hooked == 5 and len(calls) == 5, [hex(c) for c in calls]
    # No two installed windows overlap, with each other or with any composite row.
    spans = sorted((va, va + len(bytes.fromhex(o))) for va, o in bink.SITES)
    spans += [(va, va + len(bytes.fromhex(o))) for _, va, o, *_ in comp.SITES]
    spans.sort()
    for (a0, a1), (b0, _) in zip(spans, spans[1:]):
        assert a1 <= b0, (hex(a0), hex(b0))
    print(f"byte preflight: {len(ws)} windows and {len(CALLS)} call edges verified on {[n for n, _ in readers]}")


class BinkFixture(Fixture):
    EXTRA = ("r14", "x0", "x1", "x2", "x3", "g_rdi", "g_rsi", "g_rdx", "g_ret", "f_rbp", "f_r14", "y0", "y3")

    def __init__(self):
        super().__init__()
        start = max(self.cells.values()) + 8
        for i, name in enumerate(self.EXTRA):
            self.cells[name] = start + 8 * i
        c = self.cells
        self.script(self.HARNESS, [
            ("5355565741544155415641574881ec88000000", None),
            ("488925", c["rsp"]),
            ("488b05", c["rax"]), ("488b1d", c["rbx"]), ("488b0d", c["rcx"]), ("488b15", c["rdx"]),
            ("488b35", c["rsi"]), ("488b3d", c["rdi"]), ("4c8b05", c["r8"]), ("4c8b0d", c["r9"]), ("488b2d", c["rbp"]),
            ("4c8b35", c["r14"]),
            ("c5fa7e05", c["x0"]), ("c5fa7e0d", c["x1"]), ("c5fa7e15", c["x2"]), ("c5fa7e1d", c["x3"]),
            ("4c8d15", self.EXIT), ("4152", None),
            ("e9", self.CODE),
        ])

    def entry_spy(self):
        """Record the export arguments and what they point at (entry thunk only)."""
        c = self.cells
        regs = ("48893d", "488935", "488915", "48890d", "4c8905", "4c890d")
        self.script(self.SPY, [(op, c[f"a{i}"]) for i, op in enumerate(regs)] + [
            ("488b4120", None), ("488905", c["g_rdi"]),
            ("488b4128", None), ("488905", c["g_rsi"]),
            ("488b4130", None), ("488905", c["g_rdx"]),
            ("488b81d0000000", None), ("488905", c["g_ret"]),
            ("498b01", None), ("488905", c["f_rbp"]),
            ("498b4108", None), ("488905", c["f_r14"]),
            ("498b00", None), ("488905", c["y0"]),
            ("498b4060", None), ("488905", c["y3"]),
            ("ff05", c["native"]), ("8b05", c["status"]), ("c3", None)])

    def invoke(self, **regs):
        for name in ("r14", "x0", "x1", "x2", "x3"):
            self.cell(name, regs.pop(name, 0))
        for name in self.EXTRA[5:]:
            self.cell(name, 0)
        result = super().invoke(**regs)
        result.update({name: self.cell(name) for name in self.EXTRA[5:]})
        return result


def _with_tls(fx, build):
    def tls_block(t):
        t.emit("488b05")
        t.rel("", fx.TLSB + 0x100)  # cell holding the fake TLS block address
    old = bink._tls_block
    bink._tls_block = tls_block
    try:
        return build()
    finally:
        bink._tls_block = old


def thunk_fixture():
    fx = BinkFixture()
    ok = 0
    try:
        tls = fx.base + fx.TLSB + 0x1340
        live = fx.base + fx.DATA + 0x10000
        fx.word(fx.TLSB + 0x100, fx.base + fx.TLSB)

        # 051D8DF5 state cut.
        va, original = bink.STATE_SITE
        t = bink.build_state(fx.CODE, fx.IAT)
        fx.put(fx.CODE, t.finish())
        fx.stub(va + SHIFT + len(bytes.fromhex(original)), 4)  # stock continuation 051D8DFC
        fx.stub(bink.STATE_NATIVE + SHIFT, 5)                  # native continuation 051D8FD3
        fx.word(fx.TLSB + comp.CTX_SLOT, live)
        r = fx.invoke(rax=tls)
        assert r["native"] == 0 and r["marker"] == 4 and r["traps"] == 0, r
        fx.word(fx.TLSB + comp.CTX_SLOT, 0)
        fx.cell("status", 1)
        r = fx.invoke(rax=tls, rdx=0x1234)
        assert r["native"] == 1 and r["marker"] == 5 and r["traps"] == 0, r
        assert r["args"][1] == bink.OP_STATE and r["args"][2] == tls and r["args"][0] == fx.base, r
        for status in (0, 2):
            fx.cell("status", status)
            r = fx.invoke(rax=tls)
            assert r["traps"] == 1 and r["marker"] == 0, (status, r)
        ok += 1

        # 081A8A40 entry.
        va, original = bink.ENTRY_SITE
        t = _with_tls(fx, lambda: bink.build_entry(fx.CODE, fx.IAT))
        fx.put(fx.CODE, t.finish())
        fx.stub(va + SHIFT + len(bytes.fromhex(original)), 1)  # stock prologue continuation
        fx.entry_spy()
        x = [struct.unpack("<Q", struct.pack("<ff", 10.0 + i, 20.0 + i))[0] for i in range(4)]
        call = dict(rdi=0x0D, rsi=0x80FFFFFF, rdx=0xA000, rbp=0xB000, r14=0xC000,
                    x0=x[0], x1=x[1], x2=x[2], x3=x[3])
        for ctx, status in ((0, 1), (live, 1)):
            fx.word(fx.TLSB + comp.CTX_SLOT, ctx)
            fx.cell("status", status)
            r = fx.invoke(**call)
            assert r["native"] == 1 and r["traps"] == 0 and r["marker"] == 0 and r["stock_hits"] == 0, r
            a = r["args"]
            assert a[0] == fx.base and a[1] == bink.OP_DRAW and a[2] == tls, r
            assert a[4] % 32 == 0 and a[5] % 16 == 0, r
            assert (r["g_rdi"], r["g_rsi"], r["g_rdx"]) == (0x0D, 0x80FFFFFF, 0xA000), r
            assert r["g_ret"] == fx.base + fx.EXIT, r  # the caller's return word
            assert (r["f_rbp"], r["f_r14"]) == (0xB000, 0xC000), r
            assert (r["y0"], r["y3"]) == (x[0], x[3]), r
        fx.cell("status", 0)
        r = fx.invoke(**call)
        assert r["native"] == 1 and r["marker"] == 1 and r["traps"] == 0, r  # stock prologue replayed
        fx.cell("status", 2)
        r = fx.invoke(**call)
        assert r["traps"] == 1 and r["marker"] == 0, r
        ok += 1

        # 05210900 composite rows.
        for row in comp.SITES:
            name, va, original, kind, extra = row
            if name not in VIDEO_ROWS:
                continue
            t = comp.build(fx.CODE, row, fx.IAT)
            callee = extra.get("callee")
            if callee is not None:
                t.fixups = [(o, fx.STOCK if d == callee + SHIFT else d) for o, d in t.fixups]
            fx.put(fx.CODE, t.finish())
            n = len(bytes.fromhex(original))
            fx.stub(va + SHIFT + n, 1)
            for key, ident in (("clean", 2), ("dirty", 3)):
                if key in extra:
                    fx.stub(extra[key] + SHIFT, ident)
            # restore the default spy for the composite export
            regs = ("48893d", "488935", "488915", "48890d", "4c8905", "4c890d")
            fx.script(fx.SPY, [(op, fx.cells[f"a{i}"]) for i, op in enumerate(regs)]
                      + [("ff05", fx.cells["native"]), ("8b05", fx.cells["status"]), ("c3", None)])
            if kind == "video_peek":
                fx.word(fx.TLSB + comp.CTX_SLOT, live)
                for flag, marker in ((0, 2), (1, 1)):  # stock: clear -> 05210B64, set -> 05210AC4
                    fx.put(live - fx.base + 0x1222C, bytes([flag]))
                    r = fx.invoke(rax=tls)
                    assert r["native"] == 0 and r["marker"] == marker and r["traps"] == 0, (flag, r)
                fx.word(fx.TLSB + comp.CTX_SLOT, 0)
                for status, marker in ((0, 2), (1, 3)):
                    fx.cell("status", status)
                    r = fx.invoke(rax=tls)
                    assert r["native"] == 1 and r["args"][1] == comp.OP_PEEK_PUSH and r["marker"] == marker, (status, r)
                fx.cell("status", 2)
                r = fx.invoke(rax=tls)
                assert r["traps"] == 1 and r["marker"] == 0, r
            else:
                fx.cell("status", 0)
                r = fx.invoke(rdi=live)
                assert r["native"] == 0 and r["stock_hits"] == 1 and r["stock_ret"] == fx.base + va + SHIFT + 5, r
                r = fx.invoke(rdi=0)
                assert r["native"] == 1 and r["args"][1] == comp.OP_POP and r["marker"] == 1, r
                fx.cell("status", 2)
                r = fx.invoke(rdi=0)
                assert r["traps"] == 1 and r["marker"] == 0, r
            ok += 1
    finally:
        fx.close()
    print(f"x64 ABI: {ok} thunks (live replay, native operands, saved GPR/YMM/frame words, rejoins, refusal UD2) verified")


if __name__ == "__main__":
    preflight()
    thunk_fixture()
