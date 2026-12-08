"""GPU-free x64 fixture for the checked spline-bake thunk at ELF 0287118D."""
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.post import attach_ps5_row179_post_effects as edge
from tests.ui.test_ps5_ui_composite import Fixture
from tests.prim.test_ps5_prim_texfamily import readers

SITE = 0x0287118D
NEXT = 0x028711AC + 0x10000
STOCK = 0x02871195 + 0x10000
BYTES = bytes.fromhex("49837c2408007417")
TLS_PATTERN = bytes.fromhex("65488b0425580000008b0d")


def main():
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("elf", type=Path)
    cli.add_argument("stock_pe", type=Path)
    args = cli.parse_args()
    elf, pe = readers(args.elf.read_bytes(), args.stock_pe.read_bytes())
    assert elf(SITE + 0x10000, len(BYTES)) == BYTES
    assert pe(SITE + 0x10000, len(BYTES)) == BYTES
    fx = Fixture()
    try:
        iats = {name: fx.IAT + 8*i for i, name in enumerate(edge.EXPORTS)}
        code, sites = bytearray(), {}
        scene = 0x03500000
        edge.install_row179_post_effects(code, scene, iats.__getitem__,
            lambda at, before, where, op: sites.update({at: (before, where, op)}))
        before, at, opcode = sites[SITE + 0x10000]
        assert bytes.fromhex(before) == BYTES and opcode == b"\xe9"
        start = at - scene
        end = min((t - scene for _, t, _ in sites.values() if t > at), default=len(code))
        thunk = bytearray(code[start:end])
        lo = thunk.index(TLS_PATTERN)
        assert thunk[lo+15:lo+19] == bytes.fromhex("488b04c8")
        # Stub only the loader TLS array/index trio. Execute the real +1318
        # load, seventh argument, return-status branches, and register restore.
        thunk[lo:lo+19] = fx.rip(at+lo, "488b05", fx.TLSB) + b"\x90" * 12
        fx.put(at, thunk)
        fx.put(fx.CODE, fx.rip(fx.CODE, "e9", at))
        # Refusal rows catch the original emitted UD2 on the relocated page.
        import ctypes as C
        handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
        @handler_type
        def handler(p):
            ip = C.c_uint64.from_address(p[1] + 0xF8)
            code = C.c_uint32.from_address(p[0]).value
            if code != 0xC000001D:
                print(f"fixture exception {code:#x} RVA {ip.value-fx.base:#x}", flush=True)
                return 0
            if not fx.base + at <= ip.value < fx.base + at + len(thunk):
                return 0
            assert C.string_at(ip.value, 2) == b"\x0f\x0b"
            fx.traps.append(ip.value)
            ip.value = fx.base + fx.EXIT
            return -1
        veh = fx.k.AddVectoredExceptionHandler(1, handler)
        assert veh
        try:
            selector = fx.SPY + 0x200
            sel_status, flags_before = fx.DATA+0x200, fx.DATA+0x208
            ctx_arg, stack_mod = fx.DATA+0x210, fx.DATA+0x218
            fx.word(iats[edge._SPLINE_BAKE], fx.base+selector)
            fx.word(iats[edge._SPLINE_RECORD], fx.base+fx.SPY)
            fx.script(selector, [("8b05", sel_status), ("c3", None)])
            args = ("48893d", "488935", "488915", "48890d", "4c8905", "4c890d")
            fx.script(fx.SPY, [(op, fx.cells[f"a{i}"]) for i, op in enumerate(args)] + [
                ("488b442408", None), ("488905", ctx_arg),
                ("4889e083e00f", None), ("488905", stack_mod),
                ("ff05", fx.cells["native"]), ("8b05", fx.cells["status"]), ("c3", None)])
            for dest, ident in ((NEXT, 1), (STOCK, 2)):
                stub = fx.SPY + 0x300 + ident*0x40
                fx.stub(stub, ident)
                fx.put(dest, fx.rip(dest, "e9", stub))
            tls, shell, recipe, queue = (fx.TLSB+0x200, fx.DATA+0x500, fx.DATA+0x600, fx.DATA+0x700)
            frame = fx.DATA+0xc00
            fx.word(fx.TLSB, fx.base + tls)
            fx.word(recipe, fx.base + shell)
            # Win64 fixture saves callee-preserved regs; enter the thunk at
            # stock's 16-byte-aligned interior-site depth, without a return pop.
            fx.script(fx.HARNESS, [("5355565741544155415641574881ec88000000", None),
                ("488925", fx.cells["rsp"]), ("488b1d", fx.cells["rbx"]),
                ("488d2d", frame), ("4c8d25", shell), ("4c8d3d", recipe),
                ("448b2d", fx.cells["rcx"]), ("4531d2f9", None),
                ("9c58", None), ("488905", flags_before), ("e9", fx.CODE)])
            for selected, status, legacy, stock_view, n, marker, traps, calls in (
                (0, 0, 0, 0, 2, 1, 0, 0), (0, 0, 0, 1, 2, 2, 0, 0),
                (1, 1, 0, 0, 2, 1, 0, 1), (1, 1, 0, 0, 3, 1, 0, 1),
                (1, 1, 0, 0, 4, 1, 0, 1), (1, 2, 0, 0, 2, 0, 1, 1),
                (1, 2, 0x1234, 0, 2, 0, 1, 1), (2, 0, 0, 0, 2, 0, 1, 0),
            ):
                fx.word(sel_status, selected)
                fx.cell("status", status)
                fx.word(shell+8, stock_view)
                fx.word(tls+0x1318, legacy)

                r = fx.invoke(rbx=fx.base+queue, rcx=n)
                assert (r["marker"], r["traps"], r["native"]) == (marker, traps, calls), r
                if calls:
                    assert r["args"] == [fx.base, fx.base+queue, fx.base+shell, fx.base+recipe, n, fx.base+frame-0xc8], r
                    assert fx.word(ctx_arg) == legacy and fx.word(stack_mod) == 8
                if marker and selected == 1:
                    assert r["flags"] == fx.word(flags_before), r
                if marker and selected == 0:
                    assert bool(r["flags"] & 0x40) == (stock_view == 0), r
            print("spline bake: 8 x64 stock/native/refusal rows passed; seven arguments and restore verified")
        finally:
            fx.k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
            fx.k.RemoveVectoredExceptionHandler(veh)
    finally:
        fx.close()


if __name__ == "__main__":
    main()
