"""Package 12b offline checks: byte preflight, executable x64 thunk fixture, scratch attach.

Does not launch retail.exe. The Rust state machine and the RTX 5080 pixel fixture
are `cargo test --lib composite` in the integrated arena-host crate
(set SKYLINEVICE_UI_FIXTURE_FXDB to target/ps5-fxdb-mounted-input.bin).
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


import argparse
import ctypes as C
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import installers.ui.attach_ps5_ui_composite as comp
from tests.ui.test_ps5_prim_menugaps import ELF, HERE, PES, ROOT, elf_reader, pe_reader

SHIFT = comp.SHIFT

# Keep full relative-branch spans for executing these stock gates in isolation.
HDR_POST_RANGE_GATE = "807dd00075148a055073ed0c0a055274ed0ca8010f858d000000"
HDR_UI_GATE = "807dd6007427f645d5017521"

# Rejoin / continuation windows the thunks depend on (ELF VA, bytes).
CONTINUATIONS = {
    0x018E4750: HDR_POST_RANGE_GATE,
    0x018E4826: HDR_UI_GATE,        # after the post-range flag clear
    0x018E4832: "803d7372ed0c017554",  # live secondary source selection
    0x02F5F3ED: "803dc0c7850b01",      # HDR shader selection needs exactly 1
    0x018E502C: "48631d",          # after 011F5120: movsxd rbx, [..]
    0x018E612F: "488b03483b45d0",  # 018E4F80 stack-guard epilogue (body-cut rejoin, RBX = guard slot)
    0x018E4F94: "488b1d",          # mov rbx, [stack guard slot] (RBX live until 018E612F)
    0x018E47C4: "807dd700",        # after the pre-range flag clear
    0x018E47F2: "e9d4feffff",      # after 011DA9C0 in the walker
    0x018E4853: "807dd700",        # after the alternate composite
    0x018E44CB: "b301eb1b",        # mov bl,1 (flag was set)
    0x018E44E8: "31db8a05",        # xor ebx,ebx (flag was clear)
    0x018E45D1: "e98ffeffff",      # after 053084E0
    0x0525219C: "8a055e73d505",    # after fade bind A + flag stores
    0x052522A8: "8a055272d505",    # after fade bind B + flag stores
    0x0525212C: "0f843a020000",    # je 0525236C on SecondaryOutputEnable == 1
    0x05252105: "803da099560901",  # cmp byte [SecondaryOutputEnable], 1
    0x05252231: "803d7498560901",  # clean arm: cmp byte [Sec], 1
    0x052521DA: "e9df000000",      # after 011DA9C0 in the fade tail
    # Stock evidence for the lowered semantics.
    0x018E44A8: "80b82c22010001",  # weak arm (kept stock: preceded by `call 0`)
    0x05251F93: "80b82c22010001",  # weak arm of 05251F00 (kept as UD2 frontier)
    0x018E4F80: "554889e54157",    # callee of 018E46CB, not hooked
    0x0648E6C0: "8b8710210100",    # 648E6C0 entry (push), reached only via the hooked arm
    0x011DA9C0: "554889e54157",
}


def windows():
    out = {va: orig for _, va, orig, *_ in comp.SITES}
    out.update(CONTINUATIONS)
    return out


def preflight():
    ws = windows()
    for name, read in [(ELF.name, elf_reader()), *((n, pe_reader(p)) for n, p in PES.items())]:
        for va, expected in ws.items():
            raw = bytes.fromhex(expected)
            actual = read(va, len(raw))
            assert actual == raw, (name, hex(va), expected, actual.hex())
    # Control-flow identity of each stock call and of the one rip-relative compare.
    for _, va, orig, kind, extra in comp.SITES:
        if kind in ("call", "composite", "tail"):
            target = va + 5 + struct.unpack("<i", bytes.fromhex(orig)[1:])[0]
            assert target == extra["callee"], (hex(va), hex(target))
    sec = 0x05252105 + 7 + struct.unpack("<i", bytes.fromhex(CONTINUATIONS[0x05252105])[2:6])[0]
    assert sec == comp.SECONDARY_OUTPUT, hex(sec)
    # Entry window is one whole-instruction span (push rbp; mov rbp,rsp; push r15).
    assert bytes.fromhex(dict((r[1], r[2]) for r in comp.SITES)[0x08C10070]) == bytes.fromhex("554889e54157")
    # No two windows overlap and none touches the PE hooks of the ring package.
    spans = sorted((va, va + len(bytes.fromhex(o))) for _, va, o, *_ in comp.SITES)
    for (a0, a1), (b0, b1) in zip(spans, spans[1:]):
        assert a1 <= b0, (hex(a0), hex(b0))
    print(f"byte preflight: {len(ws)} windows verified on the ELF and both staged PEs")


class Fixture:
    SIZE = 0x0E800000
    CODE, IAT, SPY, STOCK, HARNESS, EXIT, DATA, TLSB = (0x01A00000 + i * 0x1000 for i in range(8))

    def __init__(self):
        self.k = k = C.WinDLL("kernel32")
        k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
        k.VirtualAlloc.restype = C.c_void_p
        k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
        self.base = k.VirtualAlloc(None, self.SIZE, 0x3000, 0x40)
        assert self.base
        self.cells = {n: self.DATA + 8 * i for i, n in enumerate(
            ("rsp", "marker", "flags", "stock_hits", "stock_rax", "stock_ret", "status", "native", "a0", "a1", "a2", "a3",
             "a4", "a5", "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "rbp"))}
        self.traps = []
        handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

        @handler_type
        def handler(p):
            ip = C.c_uint64.from_address(p[1] + 0xF8)
            if (C.c_uint32.from_address(p[0]).value != 0xC000001D
                    or not self.base + self.CODE <= ip.value < self.base + self.CODE + 0x1000
                    or C.string_at(ip.value, 2) != b"\x0f\x0b"):
                return 0
            self.traps.append(ip.value)
            ip.value = self.base + self.EXIT
            return -1

        self.handler = handler
        k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, handler_type]
        k.AddVectoredExceptionHandler.restype = C.c_void_p
        self.veh = k.AddVectoredExceptionHandler(1, handler)
        assert self.veh
        self._build_stubs()

    def close(self):
        self.k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
        self.k.RemoveVectoredExceptionHandler(self.veh)
        self.k.VirtualFree(self.base, 0, 0x8000)

    # -- memory helpers -------------------------------------------------
    def put(self, rva, value):
        b = bytes.fromhex(value) if isinstance(value, str) else bytes(value)
        C.memmove(self.base + rva, b, len(b))

    def word(self, rva, value=None):
        cell = C.c_uint64.from_address(self.base + rva)
        if value is not None:
            cell.value = value
        return cell.value

    def cell(self, name, value=None):
        return self.word(self.cells[name], value)

    @staticmethod
    def rip(start, op, dest):
        a = bytes.fromhex(op)
        return a + struct.pack("<i", dest - start - len(a) - 4)

    def script(self, start, pairs):
        buf = bytearray()
        for op, dest in pairs:
            buf += bytes.fromhex(op) if dest is None else self.rip(start + len(buf), op, dest)
        self.put(start, buf)

    def stub(self, rva, ident):
        """Resume target: record flags and identity, then leave the harness."""
        self.script(rva, [("9c58", None), ("488905", self.cells["flags"]),
                          ("c705", None), ])  # placeholder replaced below
        code = bytearray(bytes.fromhex("9c58"))
        code += self.rip(rva + len(code), "488905", self.cells["flags"])
        # mov dword [rip+marker], imm32
        disp = self.cells["marker"] - (rva + len(code) + 6 + 4)
        code += bytes.fromhex("c705") + struct.pack("<i", disp) + struct.pack("<I", ident)
        code += self.rip(rva + len(code), "e9", self.EXIT)
        self.put(rva, code)

    def _build_stubs(self):
        c = self.cells
        self.word(self.IAT, self.base + self.SPY)
        regs = ("48893d", "488935", "488915", "48890d", "4c8905", "4c890d")
        self.script(self.SPY, [(op, c[f"a{i}"]) for i, op in enumerate(regs)]
                    + [("ff05", c["native"]), ("8b05", c["status"]), ("c3", None)])
        self.script(self.STOCK, [("ff05", c["stock_hits"]), ("488905", c["stock_rax"]), ("488b0424", None),
                                 ("488905", c["stock_ret"]), ("c3", None)])
        self.script(self.EXIT, [("488b25", c["rsp"]), ("4881c488000000415f415e415d415c5f5e5d5bc3", None)])
        self.script(self.HARNESS, [
            ("53555657415441554156415741", None) if False else ("5355565741544155415641574881ec88000000", None),
            ("488925", c["rsp"]),
            ("488b05", c["rax"]), ("488b1d", c["rbx"]), ("488b0d", c["rcx"]), ("488b15", c["rdx"]),
            ("488b35", c["rsi"]), ("488b3d", c["rdi"]), ("4c8b05", c["r8"]), ("4c8b0d", c["r9"]), ("488b2d", c["rbp"]),
            ("4c8d15", self.EXIT), ("4152", None),  # return address for the thunks that end in `ret`
            ("e9", self.CODE),
        ])
        self.run = C.CFUNCTYPE(None)(self.base + self.HARNESS)

    # -- scenario runner ---------------------------------------------------
    def invoke(self, **regs):
        for name in ("rax", "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "rbp"):
            self.cell(name, regs.get(name, 0))
        for name in ("marker", "flags", "stock_hits", "stock_rax", "stock_ret", "native", "a0", "a1", "a2", "a3", "a4", "a5"):
            self.cell(name, 0)
        before = len(self.traps)
        self.run()
        return dict(
            traps=len(self.traps) - before,
            native=self.cell("native"),
            marker=self.cell("marker") & 0xFFFFFFFF,
            flags=self.cell("flags"),
            stock_hits=self.cell("stock_hits"),
            stock_ret=self.cell("stock_ret"),
            args=[self.cell(f"a{i}") for i in range(6)],
        )


def hdr_gate_fixture():
    """Execute original x64 gate bytes; stub only the intervening dirty clear."""
    fx = Fixture()
    try:
        frame = fx.DATA + 0x200
        fx.put(0x018E4750 + SHIFT, HDR_POST_RANGE_GATE)
        fx.put(0x018E4826 + SHIFT, HDR_UI_GATE)
        fx.script(fx.CODE, [("e9", 0x018E4750 + SHIFT)])
        fx.script(0x018E47F7 + SHIFT, [("e9", 0x018E4826 + SHIFT)])
        for va, marker in ((0x018E476A, 1), (0x018E4853, 2), (0x018E4832, 3)):
            fx.stub(va + SHIFT, marker)
        cases = (
            # walk mode, UI predicate, cached secondary, live secondary, HDR, result
            (0, 1, 0, 0, 0, 1),  # retained SDR: no post-range path or composite
            (0, 1, 0, 0, 1, 3),  # primary HDR: reaches source selection
            (0, 0, 0, 0, 1, 2),  # HDR without ordered UI composite work
            (0, 1, 1, 1, 0, 2),  # secondary alone permits tail but not the call
            (1, 1, 0, 0, 1, 1),  # other walk mode
        )
        for mode, ui, cached, secondary, hdr, want in cases:
            for offset, value in ((-0x30, mode), (-0x2a, ui), (-0x2b, cached)):
                fx.put(frame + offset, bytes([value]))
            fx.put(comp.SECONDARY_OUTPUT + SHIFT, bytes([secondary]))
            fx.put(0x0E7BBBB4 + SHIFT, bytes([hdr]))
            r = fx.invoke(rbp=fx.base + frame)
            assert r["marker"] == want and r["traps"] == 0, (mode, ui, cached, secondary, hdr, r)
        print(f"x64 original output gates: {len(cases)} cases verified (retained SDR skips source selection)")
    finally:
        fx.close()


def _fixture_tls(fx, row, build):
    """Replace only the three Windows-TLS instructions of the verified D213 bridge."""
    def tls_context(t, *, require_absent=True):
        t.emit("488b05")
        t.rel("", fx.TLSB + 0x100)  # cell holding the fake TLS block address
        if require_absent:
            t.emit("4883b8" + struct.pack("<I", comp.CTX_SLOT).hex() + "00")
            t.rel("0f85", "stock")
    old = comp._tls_context
    comp._tls_context = tls_context
    try:
        return build()
    finally:
        comp._tls_context = old


def thunk_fixture():
    fx = Fixture()
    ok = 0
    try:
        data = fx.base + fx.DATA + 0x10000  # a readable "legacy context" for the stock replays
        live = data  # nonzero context pointer
        sec_cell = comp.SECONDARY_OUTPUT + SHIFT
        for row in comp.SITES:
            name, va, original, kind, extra = row
            if kind == "video_peek":
                continue  # RAX-relative TLS window; exercised by test_ps5_bink_ui_frame.py
            site = va + SHIFT
            n = len(bytes.fromhex(original))
            callee = extra.get("callee")
            t = _fixture_tls(fx, row, lambda: comp.build(fx.CODE, row, fx.IAT))
            fixups = list(t.fixups)
            if callee is not None:
                t.fixups = [(o, fx.STOCK if d == callee + SHIFT else d) for o, d in fixups]
            fx.put(fx.CODE, t.finish())
            # Resume stubs.
            rejoin = extra.get("rejoin")
            resume = (rejoin if rejoin is not None else va + n) + SHIFT
            ids = {site + n: 4, resume: 1}
            for key, ident in (("clean", 2), ("dirty", 3)):
                if key in extra:
                    ids[extra[key] + SHIFT] = ident
            for rva, ident in ids.items():
                fx.stub(rva, ident)
            fx.word(fx.TLSB, 0)
            fx.word(fx.TLSB + 0x100, fx.base + fx.TLSB)  # fake TLS block address
            fx.word(fx.TLSB + comp.CTX_SLOT, 0)
            fx.put(sec_cell, b"\x00")
            reg = extra.get("reg")

            def run(status=0, ctx=0, **kw):
                fx.cell("status", status)
                fx.word(fx.TLSB + comp.CTX_SLOT, ctx)
                regs = dict(kw)
                if reg:
                    regs[reg] = ctx
                return fx.invoke(**regs)

            if kind == "entry" or kind == "composite":
                ctx_live = fx.base + fx.DATA + 0x10000
                # Fade asks its owner even with a live context; alternate composite does not.
                r = run(status=1, ctx=ctx_live, rdi=0x1111, rsi=0)
                assert r["native"] == (1 if kind == "entry" else 0) and r["traps"] == 0, (name, r)
                if kind == "entry":
                    assert r["marker"] == 1 and r["stock_hits"] == 0, (name, r)
                    r = run(status=0, ctx=ctx_live)
                    assert r["native"] == 1 and r["marker"] == 0 and r["traps"] == 0, (name, r)
                else:
                    assert r["stock_hits"] == 1 and r["stock_ret"] == fx.base + site + 5, (name, r)
                # Null context -> native with the title TLS pointer in the documented slot.
                r = run(status=0 if kind == "entry" else 1, ctx=0, rdi=0x2222, rsi=0x3333)
                tls = fx.base + fx.TLSB + 0x1340
                assert r["native"] == 1 and r["traps"] == 0 and r["marker"] == (0 if kind == "entry" else 1), (name, r)
                if kind == "entry":
                    assert r["args"][1] == comp.OP_FADE and r["args"][2] == tls, (name, r)
                    assert r["marker"] == 0  # `ret` returned straight to the harness, no resume stub
                else:
                    assert r["args"][1] == comp.OP_COMPOSITE and r["args"][2:5] == [0x2222, 0x3333, tls], (name, r)
                # Refusal -> focused UD2 and no continuation.
                r = run(status=2, ctx=0)
                assert r["traps"] == 1 and r["marker"] == 0, (name, r)
                ok += 1
                continue

            if kind == "body_cut":
                # Live context: the RIP-relative compare replays and falls through (no native call).
                r = run(ctx=live)
                assert r["native"] == 0 and r["traps"] == 0 and r["marker"] == 4, (name, r)
                # Absent context: native body with the TLS pointer, then the epilogue rejoin.
                r = run(status=0, ctx=0, rbx=0x5151)
                tls = fx.base + fx.TLSB + 0x1340
                assert r["native"] == 1 and r["traps"] == 0 and r["marker"] == 1, (name, r)
                assert r["args"][1] == extra["op"] and r["args"][2] == tls, (name, r)
                r = run(status=2, ctx=0)
                assert r["traps"] == 1 and r["marker"] == 0, (name, r)
                ok += 1
                continue

            if kind == "ctx_refuse":
                # Live context: original instruction replayed, native never called.
                r = run(ctx=live, rax=live)
                assert r["native"] == 0 and r["traps"] == 0 and r["marker"] in (1, 2, 3, 4), (name, r)
                # Absent context: documented operation, then the focused UD2 (no continuation).
                frame = fx.base + fx.DATA + 0x20000
                r = run(status=0, ctx=0, rax=0, rbp=frame)
                tls = fx.base + fx.TLSB + 0x1340
                assert r["native"] == 1 and r["traps"] == 1 and r["marker"] == 0, (name, r)
                assert r["args"][1] == extra["op"] and r["args"][2] == tls, (name, r)
                if "flags_rbp" in extra:
                    assert r["args"][3] == frame + extra["flags_rbp"], (name, r)
                if "arg" in extra:
                    assert r["args"][3] == extra["arg"], (name, r)
                ok += 1
                continue

            # Every register-tested site: live context replays the original instruction(s).
            r = run(ctx=live, rsi=0x0B8, rdx=live + 0x40, rcx=0, r8=0)
            assert r["native"] == 0 and r["traps"] == 0, (name, r)
            if kind in ("call", "tail"):
                assert r["stock_hits"] == 1, (name, r)
                if kind == "call":
                    assert r["stock_ret"] == fx.base + site + 5, (name, r)
            else:
                assert r["marker"] in (1, 2, 3, 4), (name, r)  # stubs of nearby windows overlap in the fixture

            # Null context -> native; arguments are the documented operation.
            if kind in ("skip", "call", "tail"):
                r = run(status=0, ctx=0, rsi=0x0B8, rdx=0x77, rcx=0x66, r8=1)
                assert r["native"] == 1 and r["traps"] == 0 and r["stock_hits"] == 0, (name, r)
                assert r["args"][1] == extra["op"], (name, r)
                if extra.get("args") == "range":
                    assert r["args"][2] == 0x0B8, (name, r)
                if extra.get("args") == "bind53":
                    # p0 = &color slot, p1 = depth object, p2 = has | (prepare << 1)
                    r = run(status=0, ctx=0, rsi=1, rdx=0x77, rcx=0x66, r8=1)
                    assert r["args"][2:5] == [0x77, 0x66, 3], (name, r)
                    r = run(status=0, ctx=0, rsi=0, rdx=0x77, rcx=0x66, r8=0)
                    assert r["args"][4] == 0, (name, r)
                if extra.get("args") == "bind_fade":
                    assert r["args"][2:5] == [0x77, 0, 5], (name, r)
                if kind == "tail":
                    assert r["marker"] == 0  # the thunk returned to our caller itself
                else:
                    assert r["marker"] == 1, (name, r)
                r = run(status=2, ctx=0)
                assert r["traps"] == 1 and r["marker"] == 0, (name, r)
            else:  # peek / fade_flag
                for status, marker in ((0, 2), (1, 3)):
                    r = run(status=status, ctx=0)
                    assert r["native"] == 1 and r["args"][1] == comp.OP_PEEK_PUSH, (name, r)
                    assert r["marker"] == marker and r["traps"] == 0, (name, r)
                if kind == "fade_flag":
                    # The dirty arm rejoins at 0525212C with ZF = (SecondaryOutputEnable == 1).
                    for value, zf in ((0, 0), (1, 1)):
                        fx.put(sec_cell, bytes([value]))
                        r = run(status=1, ctx=0)
                        assert bool(r["flags"] & 0x40) == bool(zf), (name, value, r)
                    fx.put(sec_cell, b"\x00")
                r = run(status=2, ctx=0)
                assert r["traps"] == 1 and r["marker"] == 0, (name, r)
            ok += 1
    finally:
        fx.close()
    print(f"x64 ABI: {ok} thunks (live-context replay, null-context native args, rejoin target, ZF, refusal UD2) verified")


def integrated_attach(dll=None):
    scratch = Path.home() / "AppData/Local/hermes/cache/scratch"
    with tempfile.TemporaryDirectory(prefix="ui-composite-", dir=scratch) as root:
        root = Path(root)
        text = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
        import_line = "from installers.ui.attach_ps5_prim_menugaps import install_ordered_viewport_guard\n"
        name_line = "        b\"skylinevice_publish_ordered_ui_viewport\",\n"
        assert text.count(import_line) == text.count(name_line) == 1
        context_import = "from installers.ui.attach_ps5_ui_context import EXPORTS as UI_CONTEXT, install_ui_context\n"
        if context_import not in text:
            text = text.replace(import_line, import_line + context_import)
            text = text.replace(name_line, name_line + "        *UI_CONTEXT,\n")
            start = text.index("    install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget)")
            end = text.index("    # This one stock sentinel", start)
            text = text[:start] + (
                "    install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget, ui_context=True)\n"
                "    install_ui_context(scene_code, scene_code_rva, export_iat_rva, app_retarget)\n\n") + text[end:]
        script, output = root / "attach-integrated.py", root / "retail-ui-composite.exe"
        script.write_text(text, encoding="utf-8")
        env = os.environ.copy()
        env["PYTHONPATH"] = str(HERE)
        subprocess.run([sys.executable, "-c",
                        "import sys; p=sys.argv.pop(1); sys.argv.pop(0); __file__=sys.argv[0]; "
                        "exec(compile(open(p, encoding='utf-8').read(), __file__, 'exec'))",
                        str(script), str(HERE / "installers/abi/attach_ps5_arena.py"), str(PES["ps5-boot-current"]), str(output)],
                       env=env, cwd=ROOT, check=True)
        read = pe_reader(output)
        for _, va, orig, *_ in comp.SITES:
            assert read(va, 1) == b"\xe9", hex(va)
        # The weak-arm frontier of 05251F93 stays a (UD2) frontier, never a composite hook.
        assert read(0x05251F93, 1) == b"\xe9"
        imports = subprocess.check_output(["llvm-readobj", "--coff-imports", str(output)], text=True)
        assert comp.EXPORT.decode() in imports
        if dll:
            exports = subprocess.check_output(["llvm-readobj", "--coff-exports", str(dll)], text=True)
            names = set(re.findall(r"Name: (skylinevice_\w+)", exports))
            titles = set(re.findall(r"Symbol: (skylinevice_\w+)", imports))
            assert comp.EXPORT.decode() in names, "DLL lacks skylinevice_thread_render_state"
            assert titles and not titles - names, sorted(titles - names)
            print(f"all {len(titles)} skylinevice imports match the DLL")
        print("full staged attach: composite windows patched without overlap; export imported; title not executed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--integrate", action="store_true")
    parser.add_argument("--dll", type=Path)
    args = parser.parse_args()
    preflight()
    hdr_gate_fixture()
    thunk_fixture()
    if args.integrate or args.dll:
        integrated_attach(args.dll)
