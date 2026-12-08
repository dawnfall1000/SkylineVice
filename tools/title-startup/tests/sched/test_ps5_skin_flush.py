"""GPU-free executable check for the shared ped skin flush entry detour."""
import argparse
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.sched import attach_ps5_skin_flush as edge
from tests.prim.test_ps5_prim_texfamily import readers
from tests.ui.test_ps5_ui_composite import Fixture

# Independent ELF disassembly literals, not sourced from the installer/table.
ENTRY = 0x00267740
STOCK = bytes.fromhex("554889e54157")
CALLS = ((0x0113C987, "e8b4ad12ff", "4183ff05"),
         (0x05308CBB, "e880eaf5fa", "48833df80f0e0500"),
         (0x06F6F760, "e8db7f2ff9", "48833d53a5470300"))
SHIFT = 0x10000


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("elf", type=Path)
    p.add_argument("stock_pe", type=Path)
    a = p.parse_args()
    elf, pe = readers(a.elf.read_bytes(), a.stock_pe.read_bytes())
    assert elf(ENTRY+SHIFT, len(STOCK)) == pe(ENTRY+SHIFT, len(STOCK)) == STOCK
    for at, call, after in CALLS:
        raw = bytes.fromhex(call + after)
        assert elf(at+SHIFT, len(raw)) == pe(at+SHIFT, len(raw)) == raw
        assert at + 5 + struct.unpack_from("<i", raw, 1)[0] == ENTRY
    for at, raw in ((0x267d3b,"bb88000000"), (0x267e2d,"bb44000000")):
        assert elf(at+SHIFT, 5) == bytes.fromhex(raw)

    f = Fixture()
    try:
        sites, thunk = [], bytearray()
        edge.install_skin_flush(thunk, f.CODE, lambda n: f.IAT if n == edge.EXPORT else None,
            lambda *row: sites.append(row))
        assert sites == [(ENTRY+SHIFT, STOCK.hex(), f.CODE, b"\xe9")]
        tls = thunk.index(bytes.fromhex("65488b0425580000008b0d"))
        assert thunk[tls+15:tls+19] == bytes.fromhex("488b04c8")
        thunk[tls:tls+19] = f.rip(f.CODE+tls, "488b05", f.TLSB) + b"\x90"*12
        assert thunk[-11:-5] == STOCK
        assert f.CODE + len(thunk) + struct.unpack_from("<i", thunk, len(thunk)-4)[0] == ENTRY+SHIFT+6
        f.put(f.CODE, thunk)
        f.word(f.TLSB, f.base+f.TLSB+0x200)
        # Undo the exact replayed prologue, then record the original caller's return.
        resume = ENTRY+SHIFT+len(STOCK)
        f.script(resume, [("415f5d", None), ("e9", f.STOCK)])
        for legacy, status, native, stock, traps in ((0x7654, 0, 0, 1, 0), (0, 1, 1, 0, 0), (0, 0, 1, 0, 1)):
            f.word(f.TLSB+0x200+0x1318, legacy)
            f.cell("status", status)
            r = f.invoke(rax=0x1432, rdi=0x9876)
            assert (r['native'], r['stock_hits'], r['traps']) == (native, stock, traps), r
            if stock:
                assert r['stock_ret'] == f.base + f.EXIT and f.cell('stock_rax') == 0x1432
            if native:
                assert r['args'][0] == f.base
        print("skin flush: ELF/PE entry, 3 caller continuations, 2 copy literals, and 3 x64 paths passed")
    finally:
        f.close()


if __name__ == "__main__":
    main()
